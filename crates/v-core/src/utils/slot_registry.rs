use std::{collections::HashMap, hash::Hash, sync::Arc};

use parking_lot::Mutex;
use scc::HashMap as SccHashMap;
use v_async_runtime::{AsyncRuntime, OneshotReceiver, OneshotSender, RuntimeOneshotSender};
use v_verified_core::registry_slot::{SlotEffect, SlotEvent, SlotMachine};

use crate::DefaultRuntime;

/// Trait implemented by active handles managed by a [`SlotRegistry`].
pub trait SlotHandle: Send + Sync {
    /// Lightweight cloneable reference published into the lock-free read-index.
    type Ref: Clone + Send + Sync;

    /// Projects the owned handle into a cloneable reference for the read-index.
    fn to_ref(&self) -> Self::Ref;

    /// Returns `true` if this handle has reached a terminal state.
    fn is_terminal(&self) -> bool;

    /// Returns `true` if a cached reference from the read-index has reached a terminal state.
    fn is_ref_terminal(r: &Self::Ref) -> bool;
}

type WaiterTx<R> = RuntimeOneshotSender<DefaultRuntime, Option<R>>;
type WaiterRx<R> = <<DefaultRuntime as AsyncRuntime>::OneshotChannel<Option<R>> as v_async_runtime::OneshotChannel<Option<R>>>::Receiver;

struct SlotEntry<H: SlotHandle> {
    machine: SlotMachine,
    active: Option<Arc<H>>,
    waiters: Vec<WaiterTx<H::Ref>>,
}

impl<H: SlotHandle> SlotEntry<H> {
    const fn new() -> Self {
        Self {
            machine: SlotMachine::new(),
            active: None,
            waiters: Vec::new(),
        }
    }
}

enum RequestOutcome<R: Send> {
    Active(R),
    Wait(WaiterRx<R>),
    StartActivation { generation: u64 },
}

/// Single-writer coordinator owning all [`SlotMachine`] instances for a registry.
/// Never held across `.await`; all transitions are driven by `v_verified_core::registry_slot`.
struct SlotCoordinator<K, H: SlotHandle> {
    slots: HashMap<K, SlotEntry<H>>,
}

impl<K, H> SlotCoordinator<K, H>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
{
    fn new() -> Self {
        Self {
            slots: HashMap::new(),
        }
    }

    fn request(
        &mut self,
        key: &K,
        read_index: &SccHashMap<K, H::Ref>,
    ) -> RequestOutcome<H::Ref> {
        let entry = self
            .slots
            .entry(key.clone())
            .or_insert_with(SlotEntry::new);
        let active_is_terminal = entry.active.as_ref().is_none_or(|h| h.is_terminal());

        let step = entry.machine.step(SlotEvent::Request { active_is_terminal });
        entry.machine = step.machine;

        match step.effect {
            SlotEffect::ReturnActive { .. } => {
                if let Some(handle) = &entry.active {
                    return RequestOutcome::Active(handle.to_ref());
                }
                let retry = entry.machine.step(SlotEvent::Request {
                    active_is_terminal: true,
                });
                entry.machine = retry.machine;
                let generation = match retry.effect {
                    SlotEffect::StartActivation { generation } => generation,
                    _ => 0,
                };
                let _ = read_index.remove_sync(key);
                RequestOutcome::StartActivation { generation }
            }
            SlotEffect::EnqueueWaiter { .. } => {
                let (tx, rx) = DefaultRuntime::new_oneshot::<Option<H::Ref>>();
                entry.waiters.push(tx);
                RequestOutcome::Wait(rx)
            }
            SlotEffect::StartActivation { generation } => {
                entry.active = None;
                let _ = read_index.remove_sync(key);
                RequestOutcome::StartActivation { generation }
            }
            SlotEffect::None
            | SlotEffect::PublishAndWake { .. }
            | SlotEffect::FailWaiters { .. }
            | SlotEffect::RemoveFromIndex { .. } => {
                unreachable!("Request event only emits ReturnActive, EnqueueWaiter, or StartActivation")
            }
        }
    }

    fn activation_succeeded(
        &mut self,
        key: &K,
        generation: u64,
        handle: H,
        read_index: &SccHashMap<K, H::Ref>,
    ) -> H::Ref {
        let item_ref = handle.to_ref();
        let Some(entry) = self.slots.get_mut(key) else {
            return item_ref;
        };

        let step = entry
            .machine
            .step(SlotEvent::ActivationSucceeded { generation });
        entry.machine = step.machine;

        if matches!(step.effect, SlotEffect::PublishAndWake { .. }) {
            entry.active = Some(Arc::new(handle));
            let _ = read_index.upsert_sync(key.clone(), item_ref.clone());
            for waiter in entry.waiters.drain(..) {
                let _ = waiter.send(Some(item_ref.clone()));
            }
        }

        item_ref
    }

    fn activation_failed(&mut self, key: &K, generation: u64) {
        let Some(entry) = self.slots.get_mut(key) else {
            return;
        };

        let step = entry
            .machine
            .step(SlotEvent::ActivationFailed { generation });
        entry.machine = step.machine;

        if matches!(step.effect, SlotEffect::FailWaiters { .. }) {
            for waiter in entry.waiters.drain(..) {
                let _ = waiter.send(None);
            }
            self.slots.remove(key);
        }
    }

    fn remove_if_stopped(&mut self, key: &K, read_index: &SccHashMap<K, H::Ref>) -> Option<H> {
        let entry = self.slots.get_mut(key)?;
        let active_is_terminal = entry.active.as_ref().is_none_or(|h| h.is_terminal());

        let step = entry
            .machine
            .step(SlotEvent::RemoveIfStopped { active_is_terminal });
        entry.machine = step.machine;

        if matches!(step.effect, SlotEffect::RemoveFromIndex { .. }) {
            let handle = entry.active.take();
            let _ = read_index.remove_sync(key);
            self.slots.remove(key);
            return handle.and_then(Arc::into_inner);
        }

        None
    }

    fn snapshot_active(&self) -> Vec<Arc<H>> {
        self.slots
            .values()
            .filter_map(|entry| entry.active.clone())
            .collect()
    }
}

struct ActivationGuard<'a, K, H>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
{
    coordinator: &'a Mutex<SlotCoordinator<K, H>>,
    key: K,
    generation: u64,
    armed: bool,
}

impl<'a, K, H> ActivationGuard<'a, K, H>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
{
    const fn new(coordinator: &'a Mutex<SlotCoordinator<K, H>>, key: K, generation: u64) -> Self {
        Self {
            coordinator,
            key,
            generation,
            armed: true,
        }
    }

    const fn disarm(&mut self) {
        self.armed = false;
    }
}

impl<K, H> Drop for ActivationGuard<'_, K, H>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
{
    fn drop(&mut self) {
        if self.armed {
            self.coordinator
                .lock()
                .activation_failed(&self.key, self.generation);
        }
    }
}

/// Generic Single-Writer Coordinator + lock-free `scc::HashMap` read-index registry
/// backed by the Lean-verified [`SlotMachine`].
pub struct SlotRegistry<K, H>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
{
    read_index: SccHashMap<K, H::Ref>,
    coordinator: Mutex<SlotCoordinator<K, H>>,
}

impl<K, H> Default for SlotRegistry<K, H>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<K, H> SlotRegistry<K, H>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
{
    /// Creates an empty [`SlotRegistry`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            read_index: SccHashMap::new(),
            coordinator: Mutex::new(SlotCoordinator::new()),
        }
    }

    /// Returns a live reference for `key`, activating it with `activator` if absent or terminal.
    ///
    /// Hot path reads directly from `read_index` with zero coordinator lock overhead.
    pub async fn get_or_init<F, Fut, E>(
        &self,
        key: &K,
        activator: F,
        cancelled_err: impl Fn() -> E,
    ) -> Result<H::Ref, E>
    where
        F: FnOnce(K) -> Fut + Send,
        Fut: Future<Output = Result<H, E>> + Send,
    {
        if let Some(item_ref) = self.get_fast(key) {
            return Ok(item_ref);
        }

        let mut activator = Some(activator);

        loop {
            let outcome = self.coordinator.lock().request(key, &self.read_index);
            match outcome {
                RequestOutcome::Active(item_ref) => return Ok(item_ref),
                RequestOutcome::Wait(rx) => {
                    if let Ok(Some(item_ref)) = rx.recv().await {
                        return Ok(item_ref);
                    }
                }
                RequestOutcome::StartActivation { generation } => {
                    let Some(act) = activator.take() else {
                        self.coordinator.lock().activation_failed(key, generation);
                        return Err(cancelled_err());
                    };

                    let mut guard =
                        ActivationGuard::new(&self.coordinator, key.clone(), generation);
                    let result = act(key.clone()).await;
                    guard.disarm();

                    match result {
                        Ok(handle) => {
                            let item_ref = self.coordinator.lock().activation_succeeded(
                                key,
                                generation,
                                handle,
                                &self.read_index,
                            );
                            return Ok(item_ref);
                        }
                        Err(err) => {
                            self.coordinator.lock().activation_failed(key, generation);
                            return Err(err);
                        }
                    }
                }
            }
        }
    }

    #[allow(clippy::significant_drop_tightening)]
    fn get_fast(&self, key: &K) -> Option<H::Ref> {
        let entry = self.read_index.get_sync(key)?;
        let item_ref = entry.get();
        if H::is_ref_terminal(item_ref) {
            return None;
        }
        Some(item_ref.clone())
    }

    /// Removes `key` from both the coordinator and read-index if its active handle is terminal.
    pub fn remove_if_stopped(&self, key: &K) -> Option<H> {
        self.coordinator
            .lock()
            .remove_if_stopped(key, &self.read_index)
    }

    /// Returns a consistent snapshot of all currently active handles.
    #[must_use]
    pub fn snapshot_active(&self) -> Vec<Arc<H>> {
        self.coordinator.lock().snapshot_active()
    }
}

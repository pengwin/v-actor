use std::{collections::HashMap, sync::Arc, time::Duration};

use parking_lot::Mutex;
use scc::HashMap as SccHashMap;

use v_async_runtime::{AsyncRuntime, OneshotReceiver, OneshotSender, RuntimeOneshotSender};
use v_verified_core::registry_slot::{SlotEffect, SlotEvent, SlotMachine};

use crate::{
    DefaultRuntime, actor_task::ActorTaskHandle, context::ActorRef, utils::TasksLocalSet,
    virtual_actor::VirtualActor,
};

use super::ActorActivationError;

type WaiterTx<A> = RuntimeOneshotSender<DefaultRuntime, Option<ActorRef<A>>>;

struct SlotEntry<A: VirtualActor> {
    machine: SlotMachine,
    active: Option<Arc<ActorTaskHandle<A>>>,
    waiters: Vec<WaiterTx<A>>,
}

impl<A: VirtualActor> SlotEntry<A> {
    const fn new() -> Self {
        Self {
            machine: SlotMachine::new(),
            active: None,
            waiters: Vec::new(),
        }
    }
}

enum RequestOutcome<A: VirtualActor> {
    Active(ActorRef<A>),
    Wait(
        <<DefaultRuntime as AsyncRuntime>::OneshotChannel<Option<ActorRef<A>>> as v_async_runtime::OneshotChannel<Option<ActorRef<A>>>>::Receiver,
    ),
    StartActivation { generation: u64 },
}

/// Single-writer coordinator owning all [`SlotMachine`] instances for an actor type.
/// Never held across `.await`; all transitions are driven by `v_verified_core::registry_slot`.
struct RegistryCoordinator<A: VirtualActor> {
    slots: HashMap<A::Id, SlotEntry<A>>,
}

impl<A: VirtualActor> RegistryCoordinator<A> {
    fn new() -> Self {
        Self {
            slots: HashMap::new(),
        }
    }

    fn request(
        &mut self,
        id: &A::Id,
        read_index: &SccHashMap<A::Id, ActorRef<A>>,
    ) -> RequestOutcome<A> {
        let entry = self
            .slots
            .entry(id.clone())
            .or_insert_with(SlotEntry::new);
        let active_is_terminal = entry
            .active
            .as_ref()
            .is_none_or(|handle| handle.is_terminal());

        let step = entry.machine.step(SlotEvent::Request { active_is_terminal });
        entry.machine = step.machine;

        match step.effect {
            SlotEffect::ReturnActive { .. } => {
                if let Some(handle) = &entry.active {
                    let actor_ref = handle.actor_ref().clone();
                    return RequestOutcome::Active(actor_ref);
                }
                // Defensive fallback if active handle is unexpectedly missing.
                let retry = entry.machine.step(SlotEvent::Request {
                    active_is_terminal: true,
                });
                entry.machine = retry.machine;
                let generation = match retry.effect {
                    SlotEffect::StartActivation { generation } => generation,
                    _ => 0,
                };
                let _ = read_index.remove_sync(id);
                RequestOutcome::StartActivation { generation }
            }
            SlotEffect::EnqueueWaiter { .. } => {
                let (tx, rx) = DefaultRuntime::new_oneshot::<Option<ActorRef<A>>>();
                entry.waiters.push(tx);
                RequestOutcome::Wait(rx)
            }
            SlotEffect::StartActivation { generation } => {
                entry.active = None;
                let _ = read_index.remove_sync(id);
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
        id: &A::Id,
        generation: u64,
        handle: ActorTaskHandle<A>,
        read_index: &SccHashMap<A::Id, ActorRef<A>>,
    ) -> ActorRef<A> {
        let actor_ref = handle.actor_ref().clone();
        let Some(entry) = self.slots.get_mut(id) else {
            return actor_ref;
        };

        let step = entry
            .machine
            .step(SlotEvent::ActivationSucceeded { generation });
        entry.machine = step.machine;

        if matches!(step.effect, SlotEffect::PublishAndWake { .. }) {
            entry.active = Some(Arc::new(handle));
            let _ = read_index.upsert_sync(id.clone(), actor_ref.clone());
            for waiter in entry.waiters.drain(..) {
                let _ = waiter.send(Some(actor_ref.clone()));
            }
        }

        actor_ref
    }

    fn activation_failed(&mut self, id: &A::Id, generation: u64) {
        let Some(entry) = self.slots.get_mut(id) else {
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
            self.slots.remove(id);
        }
    }

    fn remove_if_stopped(
        &mut self,
        id: &A::Id,
        read_index: &SccHashMap<A::Id, ActorRef<A>>,
    ) -> Option<ActorTaskHandle<A>> {
        let entry = self.slots.get_mut(id)?;
        let active_is_terminal = entry
            .active
            .as_ref()
            .is_none_or(|handle| handle.is_terminal());

        let step = entry
            .machine
            .step(SlotEvent::RemoveIfStopped { active_is_terminal });
        entry.machine = step.machine;

        if matches!(step.effect, SlotEffect::RemoveFromIndex { .. }) {
            let handle = entry.active.take();
            let _ = read_index.remove_sync(id);
            self.slots.remove(id);
            return handle.and_then(Arc::into_inner);
        }

        None
    }

    fn snapshot_active(&self) -> Vec<Arc<ActorTaskHandle<A>>> {
        self.slots
            .values()
            .filter_map(|entry| entry.active.clone())
            .collect()
    }
}

struct ActivationGuard<'a, A: VirtualActor> {
    coordinator: &'a Mutex<RegistryCoordinator<A>>,
    id: A::Id,
    generation: u64,
    armed: bool,
}

impl<'a, A: VirtualActor> ActivationGuard<'a, A> {
    const fn new(
        coordinator: &'a Mutex<RegistryCoordinator<A>>,
        id: A::Id,
        generation: u64,
    ) -> Self {
        Self {
            coordinator,
            id,
            generation,
            armed: true,
        }
    }

    const fn disarm(&mut self) {
        self.armed = false;
    }
}

impl<A: VirtualActor> Drop for ActivationGuard<'_, A> {
    fn drop(&mut self) {
        if self.armed {
            self.coordinator
                .lock()
                .activation_failed(&self.id, self.generation);
        }
    }
}

pub struct ActorRegistry<A>
where
    A: VirtualActor,
{
    /// Lock-free read-only index updated exclusively by the single-writer coordinator.
    read_index: SccHashMap<A::Id, ActorRef<A>>,
    /// Single-writer coordinator executing verified [`SlotMachine`] transitions.
    coordinator: Mutex<RegistryCoordinator<A>>,
}

impl<A> ActorRegistry<A>
where
    A: VirtualActor,
{
    pub fn new() -> Self {
        Self {
            read_index: SccHashMap::new(),
            coordinator: Mutex::new(RegistryCoordinator::new()),
        }
    }

    pub async fn get_or_init<F, Fut>(
        &self,
        id: &A::Id,
        activator: F,
    ) -> Result<ActorRef<A>, ActorActivationError>
    where
        F: FnOnce(A::Id) -> Fut + Send,
        Fut: Future<Output = Result<ActorTaskHandle<A>, ActorActivationError>> + Send,
    {
        // Hot path: lock-free lookup in read_index with zero coordinator overhead.
        if let Some(actor_ref) = self.get_fast(id) {
            return Ok(actor_ref);
        }

        let mut activator = Some(activator);

        loop {
            let outcome = self.coordinator.lock().request(id, &self.read_index);
            match outcome {
                RequestOutcome::Active(actor_ref) => return Ok(actor_ref),
                RequestOutcome::Wait(rx) => {
                    if let Ok(Some(actor_ref)) = rx.recv().await {
                        return Ok(actor_ref);
                    }
                    // In-flight activation failed or was cancelled; loop to try activating.
                }
                RequestOutcome::StartActivation { generation } => {
                    let Some(act) = activator.take() else {
                        self.coordinator.lock().activation_failed(id, generation);
                        return Err(ActorActivationError::ExecutorStopped);
                    };

                    let mut guard =
                        ActivationGuard::new(&self.coordinator, id.clone(), generation);
                    let result = act(id.clone()).await;
                    guard.disarm();

                    match result {
                        Ok(handle) => {
                            let actor_ref = self.coordinator.lock().activation_succeeded(
                                id,
                                generation,
                                handle,
                                &self.read_index,
                            );
                            return Ok(actor_ref);
                        }
                        Err(err) => {
                            self.coordinator.lock().activation_failed(id, generation);
                            return Err(err);
                        }
                    }
                }
            }
        }
    }

    #[allow(clippy::significant_drop_tightening)]
    fn get_fast(&self, id: &A::Id) -> Option<ActorRef<A>> {
        let entry = self.read_index.get_sync(id)?;
        let actor_ref = entry.get();
        if actor_ref.is_terminal() {
            return None;
        }
        Some(actor_ref.clone())
    }

    pub fn remove_if_stopped(&self, id: &A::Id) -> Option<ActorTaskHandle<A>> {
        self.coordinator
            .lock()
            .remove_if_stopped(id, &self.read_index)
    }

    pub fn shutdown_gracefully(&self, waiters: &mut TasksLocalSet) {
        let handles = self.coordinator.lock().snapshot_active();
        for handle in handles {
            waiters.add_fut(async move {
                handle.shutdown_gracefully(true).await;
                true
            });
        }
    }

    pub fn wait_shutdown(&self, waiters: &mut TasksLocalSet, timeout: Duration) {
        let handles = self.coordinator.lock().snapshot_active();
        for handle in handles {
            waiters.add_fut(async move { handle.wait_shutdown(timeout).await });
        }
    }
}

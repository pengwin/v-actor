use std::{collections::HashMap, hash::Hash, sync::Arc};

use scc::HashMap as SccHashMap;
use v_async_runtime::{AsyncRuntime, OneshotSender, RuntimeOneshotSender};
use v_verified_core::{
    lifecycle::InstancePhase,
    registry_slot::{SlotEffect, SlotEvent, SlotMachine},
};

use crate::DefaultRuntime;

use super::SlotHandle;

type WaiterTx<R> = RuntimeOneshotSender<DefaultRuntime, Option<R>>;
pub type WaiterRx<R> = <<DefaultRuntime as AsyncRuntime>::OneshotChannel<Option<R>> as v_async_runtime::OneshotChannel<Option<R>>>::Receiver;

struct SlotEntry<H: SlotHandle> {
    machine: SlotMachine,
    /// The instance the slot tracks: set as soon as an activation creates it, cleared only
    /// when the machine starts a new activation or removes the slot.
    instance: Option<Arc<H>>,
    waiters: Vec<WaiterTx<H::Ref>>,
}

impl<H: SlotHandle> SlotEntry<H> {
    const fn new() -> Self {
        Self {
            machine: SlotMachine::new(),
            instance: None,
            waiters: Vec::new(),
        }
    }

    fn phase(&self) -> InstancePhase {
        self.instance
            .as_ref()
            .map_or(InstancePhase::Released, |handle| handle.phase())
    }

    fn step(&mut self, event: SlotEvent) -> SlotEffect {
        let step = self.machine.step(event);
        self.machine = step.machine;
        step.effect
    }

    fn wake(&mut self, item_ref: Option<&H::Ref>) {
        for waiter in self.waiters.drain(..) {
            let _ = waiter.send(item_ref.cloned());
        }
    }
}

/// What a caller of [`SlotCoordinator::request`] has to do next.
pub enum RequestOutcome<H: SlotHandle> {
    /// The instance is live: use it.
    Active(H::Ref),
    /// An activation is in flight: wait for its result, then request again unless it
    /// delivered a reference.
    Wait(WaiterRx<H::Ref>),
    /// The instance is stopping: wait until it is released, then request again.
    AwaitRelease(Arc<H>),
    /// Activate the key as `generation`.
    StartActivation { generation: u64 },
}

/// Single-writer coordinator owning all [`SlotMachine`] instances for a registry.
///
/// Never held across `.await`. It takes no decisions of its own: every transition comes
/// from `v_verified_core::registry_slot`, and this type only executes the effects.
pub struct SlotCoordinator<K, H: SlotHandle> {
    slots: HashMap<K, SlotEntry<H>>,
}

impl<K, H> SlotCoordinator<K, H>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
{
    pub fn new() -> Self {
        Self {
            slots: HashMap::new(),
        }
    }

    pub fn request(&mut self, key: &K, read_index: &SccHashMap<K, H::Ref>) -> RequestOutcome<H> {
        let entry = self.slots.entry(key.clone()).or_insert_with(SlotEntry::new);
        let active = entry.phase();

        match (entry.step(SlotEvent::Request { active }), &entry.instance) {
            (SlotEffect::ReturnActive { .. }, Some(handle)) => {
                RequestOutcome::Active(handle.to_ref())
            }
            (SlotEffect::AwaitRelease { .. }, Some(handle)) => {
                let _ = read_index.remove_sync(key);
                RequestOutcome::AwaitRelease(Arc::clone(handle))
            }
            (SlotEffect::EnqueueWaiter { .. }, _) => {
                let (tx, rx) = DefaultRuntime::new_oneshot::<Option<H::Ref>>();
                entry.waiters.push(tx);
                RequestOutcome::Wait(rx)
            }
            (SlotEffect::StartActivation { generation }, _) => {
                entry.instance = None;
                let _ = read_index.remove_sync(key);
                RequestOutcome::StartActivation { generation }
            }
            (
                SlotEffect::None
                | SlotEffect::ReturnActive { .. }
                | SlotEffect::AwaitRelease { .. }
                | SlotEffect::PublishAndWake { .. }
                | SlotEffect::FailWaiters { .. }
                | SlotEffect::StopAndFailWaiters { .. }
                | SlotEffect::RemoveFromIndex { .. },
                _,
            ) => {
                unreachable!(
                    "a request returns or awaits the tracked instance, enqueues a waiter or starts an activation"
                )
            }
        }
    }

    /// Hands the instance created by activation `generation` to the slot. Returns `None`
    /// when that activation is no longer the current one.
    pub fn attach(&mut self, key: &K, generation: u64, handle: H) -> Option<Arc<H>> {
        let entry = self.slots.get_mut(key)?;
        let was_attached = entry.machine.state.is_attached_activation();
        let _ = entry.step(SlotEvent::InstanceAttached { generation });
        if was_attached || !entry.machine.state.is_attached_activation() {
            return None;
        }
        let handle = Arc::new(handle);
        entry.instance = Some(Arc::clone(&handle));
        Some(handle)
    }

    /// Completes activation `generation`. `handle` is the instance of an activation that did
    /// not attach one earlier.
    pub fn activation_succeeded(
        &mut self,
        key: &K,
        generation: u64,
        handle: Option<H>,
        read_index: &SccHashMap<K, H::Ref>,
    ) -> Option<H::Ref> {
        let entry = self.slots.get_mut(key)?;
        if handle.is_none() && entry.instance.is_none() {
            // The activator reported an attached instance but never attached one.
            return None;
        }
        let effect = entry.step(SlotEvent::ActivationSucceeded { generation });
        if !matches!(effect, SlotEffect::PublishAndWake { .. }) {
            return None;
        }
        if let Some(handle) = handle {
            entry.instance = Some(Arc::new(handle));
        }
        Self::publish(entry, key, read_index)
    }

    pub fn activation_failed(&mut self, key: &K, generation: u64) {
        let Some(entry) = self.slots.get_mut(key) else {
            return;
        };
        match entry.step(SlotEvent::ActivationFailed { generation }) {
            SlotEffect::FailWaiters { .. } => {
                entry.wake(None);
                self.slots.remove(key);
            }
            SlotEffect::StopAndFailWaiters { .. } => {
                if let Some(handle) = &entry.instance {
                    handle.stop();
                }
                entry.wake(None);
            }
            _ => {}
        }
    }

    /// The caller driving activation `generation` went away. An instance that already
    /// exists stays and is published; the activation is not undone.
    pub fn activation_abandoned(
        &mut self,
        key: &K,
        generation: u64,
        read_index: &SccHashMap<K, H::Ref>,
    ) {
        let Some(entry) = self.slots.get_mut(key) else {
            return;
        };
        match entry.step(SlotEvent::ActivationAbandoned { generation }) {
            SlotEffect::PublishAndWake { .. } => {
                let _ = Self::publish(entry, key, read_index);
            }
            SlotEffect::FailWaiters { .. } => {
                entry.wake(None);
                self.slots.remove(key);
            }
            _ => {}
        }
    }

    fn publish(
        entry: &mut SlotEntry<H>,
        key: &K,
        read_index: &SccHashMap<K, H::Ref>,
    ) -> Option<H::Ref> {
        let item_ref = entry.instance.as_ref().map(|handle| handle.to_ref());
        if let Some(item_ref) = &item_ref {
            let _ = read_index.upsert_sync(key.clone(), item_ref.clone());
        }
        entry.wake(item_ref.as_ref());
        item_ref
    }

    pub fn remove_if_stopped(&mut self, key: &K, read_index: &SccHashMap<K, H::Ref>) -> Option<H> {
        let entry = self.slots.get_mut(key)?;
        let active = entry.phase();

        if matches!(
            entry.step(SlotEvent::RemoveIfStopped { active }),
            SlotEffect::RemoveFromIndex { .. }
        ) {
            let handle = entry.instance.take();
            let _ = read_index.remove_sync(key);
            self.slots.remove(key);
            return handle.and_then(Arc::into_inner);
        }

        None
    }

    pub fn snapshot_active(&self) -> Vec<Arc<H>> {
        self.slots
            .values()
            .filter_map(|entry| entry.instance.clone())
            .collect()
    }
}

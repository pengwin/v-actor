use std::{collections::HashMap, hash::Hash, sync::Arc};

use scc::HashMap as SccHashMap;
use v_async_runtime::{AsyncRuntime, OneshotSender, RuntimeOneshotSender};
use v_verified_core::{
    lifecycle::InstancePhase,
    registry_slot::{
        DriverEvent, IndexAction, InstanceAction, Reply, SlotMachine, SlotPlan, WaiterAction,
    },
};

use crate::DefaultRuntime;

use super::SlotHandle;

type WaiterTx<R> = RuntimeOneshotSender<DefaultRuntime, Option<R>>;
pub type WaiterRx<R> = <<DefaultRuntime as AsyncRuntime>::OneshotChannel<Option<R>> as v_async_runtime::OneshotChannel<Option<R>>>::Receiver;

struct SlotEntry<H: SlotHandle> {
    machine: SlotMachine,
    /// The instance the slot tracks.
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

    fn wake(&mut self, item_ref: Option<&H::Ref>) {
        for waiter in self.waiters.drain(..) {
            let _ = waiter.send(item_ref.cloned());
        }
    }
}

/// What executing a [`SlotPlan`] left behind for the caller.
struct Executed<H: SlotHandle> {
    reply: Reply,
    /// The instance the slot tracks after the plan.
    instance: Option<Arc<H>>,
    /// The instance the slot stopped tracking.
    forgotten: Option<Arc<H>>,
    /// Whether the offered instance is now the tracked one.
    adopted: bool,
    /// Where the caller waits when it was enqueued.
    waiter: Option<WaiterRx<H::Ref>>,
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
/// Never held across `.await`. It takes no decisions of its own: for every event
/// `v_verified_core::registry_slot` returns a [`SlotPlan`], and [`SlotCoordinator::execute`]
/// carries it out field by field.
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

    /// Plans `event` for the slot of `key` and executes the plan. `offered` is the instance
    /// that comes with the event; the plan says whether the slot takes it.
    fn execute(
        &mut self,
        key: &K,
        event: impl FnOnce(InstancePhase) -> DriverEvent,
        offered: Option<H>,
        read_index: &SccHashMap<K, H::Ref>,
    ) -> Option<Executed<H>> {
        let entry = self.slots.get_mut(key)?;
        let plan: SlotPlan = entry.machine.plan(event(entry.phase()));
        entry.machine = plan.machine;

        let (forgotten, adopted) = match plan.instance {
            InstanceAction::Keep => (None, false),
            InstanceAction::Forget => (entry.instance.take(), false),
            InstanceAction::Adopt => {
                entry.instance = offered.map(Arc::new);
                (None, true)
            }
        };
        if plan.stop_instance
            && let Some(handle) = &entry.instance
        {
            handle.stop();
        }
        let item_ref = entry.instance.as_ref().map(|handle| handle.to_ref());
        match (plan.index, &item_ref) {
            (IndexAction::Publish, Some(item_ref)) => {
                let _ = read_index.upsert_sync(key.clone(), item_ref.clone());
            }
            (IndexAction::Unpublish, _) => {
                let _ = read_index.remove_sync(key);
            }
            (IndexAction::Keep | IndexAction::Publish, _) => {}
        }
        let waiter = match plan.waiters {
            WaiterAction::Keep => None,
            WaiterAction::Enqueue => {
                let (tx, rx) = DefaultRuntime::new_oneshot::<Option<H::Ref>>();
                entry.waiters.push(tx);
                Some(rx)
            }
            WaiterAction::WakeWithInstance => {
                entry.wake(item_ref.as_ref());
                None
            }
            WaiterAction::WakeEmpty => {
                entry.wake(None);
                None
            }
        };
        let instance = entry.instance.clone();
        if plan.drop_slot {
            self.slots.remove(key);
        }

        Some(Executed {
            reply: plan.reply,
            instance,
            forgotten,
            adopted,
            waiter,
        })
    }

    pub fn request(&mut self, key: &K, read_index: &SccHashMap<K, H::Ref>) -> RequestOutcome<H> {
        if !self.slots.contains_key(key) {
            self.slots.insert(key.clone(), SlotEntry::new());
        }
        let executed = self.execute(
            key,
            |active| DriverEvent::Request { active },
            None,
            read_index,
        );
        match executed {
            Some(Executed {
                reply: Reply::Active,
                instance: Some(handle),
                ..
            }) => RequestOutcome::Active(handle.to_ref()),
            Some(Executed {
                reply: Reply::AwaitRelease,
                instance: Some(handle),
                ..
            }) => RequestOutcome::AwaitRelease(handle),
            Some(Executed {
                reply: Reply::Wait,
                waiter: Some(rx),
                ..
            }) => RequestOutcome::Wait(rx),
            Some(Executed {
                reply: Reply::Activate { generation },
                ..
            }) => RequestOutcome::StartActivation { generation },
            _ => unreachable!(
                "a request returns or awaits the tracked instance, enqueues a waiter or starts an activation"
            ),
        }
    }

    /// Hands the instance created by activation `generation` to the slot. Returns `None`
    /// when that activation is no longer the current one.
    pub fn attach(
        &mut self,
        key: &K,
        generation: u64,
        handle: H,
        read_index: &SccHashMap<K, H::Ref>,
    ) -> Option<Arc<H>> {
        let executed = self.execute(
            key,
            |_| DriverEvent::Attach { generation },
            Some(handle),
            read_index,
        )?;
        executed.instance.filter(|_| executed.adopted)
    }

    /// Completes activation `generation`. `handle` is the instance of an activation that did
    /// not attach one earlier. Returns `None` when the activation did not produce the
    /// tracked instance of the key.
    pub fn activation_succeeded(
        &mut self,
        key: &K,
        generation: u64,
        handle: Option<H>,
        read_index: &SccHashMap<K, H::Ref>,
    ) -> Option<H::Ref> {
        let brings_instance = handle.is_some();
        let executed = self.execute(
            key,
            |_| DriverEvent::Succeeded {
                generation,
                brings_instance,
            },
            handle,
            read_index,
        )?;
        match executed.reply {
            Reply::Active => executed.instance.map(|handle| handle.to_ref()),
            _ => None,
        }
    }

    /// Activation `generation` failed. An instance it attached is stopped and stays tracked.
    pub fn activation_failed(
        &mut self,
        key: &K,
        generation: u64,
        read_index: &SccHashMap<K, H::Ref>,
    ) {
        let _ = self.execute(
            key,
            |_| DriverEvent::Failed { generation },
            None,
            read_index,
        );
    }

    /// The caller driving activation `generation` went away. An instance that already
    /// exists stays and is published; the activation is not undone.
    pub fn activation_abandoned(
        &mut self,
        key: &K,
        generation: u64,
        read_index: &SccHashMap<K, H::Ref>,
    ) {
        let _ = self.execute(
            key,
            |_| DriverEvent::Abandoned { generation },
            None,
            read_index,
        );
    }

    pub fn remove_if_stopped(&mut self, key: &K, read_index: &SccHashMap<K, H::Ref>) -> Option<H> {
        let executed = self.execute(
            key,
            |active| DriverEvent::RemoveIfStopped { active },
            None,
            read_index,
        )?;
        executed.forgotten.and_then(Arc::into_inner)
    }

    pub fn snapshot_active(&self) -> Vec<Arc<H>> {
        self.slots
            .values()
            .filter_map(|entry| entry.instance.clone())
            .collect()
    }
}

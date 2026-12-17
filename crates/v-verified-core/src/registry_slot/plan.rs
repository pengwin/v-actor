use crate::lifecycle::InstancePhase;

use super::{SlotEffect, SlotEvent, SlotMachine, SlotState};

/// What happened to a slot, as its driver observes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriverEvent {
    /// A caller requested a reference.
    Request {
        /// Phase of the tracked instance; [`InstancePhase::Released`] when none is tracked.
        active: InstancePhase,
    },
    /// The activation `generation` created its instance and hands it to the slot.
    Attach {
        /// Generation identifier of the activation.
        generation: u64,
    },
    /// The activation `generation` succeeded.
    Succeeded {
        /// Generation identifier of the activation.
        generation: u64,
        /// The activator hands its instance over only now, with the result.
        brings_instance: bool,
    },
    /// The activation `generation` failed.
    Failed {
        /// Generation identifier of the activation.
        generation: u64,
    },
    /// The caller driving the activation `generation` went away.
    Abandoned {
        /// Generation identifier of the activation.
        generation: u64,
    },
    /// GC or a caller asked to remove the slot.
    RemoveIfStopped {
        /// Phase of the tracked instance; [`InstancePhase::Released`] when none is tracked.
        active: InstancePhase,
    },
}

/// What the caller that produced the event is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    /// Nothing to tell.
    None,
    /// Use the tracked instance.
    Active,
    /// Wait for the activation in flight.
    Wait,
    /// Wait until the tracked instance is released, then ask again.
    AwaitRelease,
    /// Activate the key as `generation`.
    Activate {
        /// Generation identifier of the new activation.
        generation: u64,
    },
}

/// What the driver does with the instance the slot tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceAction {
    /// Nothing; an instance offered with the event is not taken.
    Keep,
    /// Stop tracking the instance.
    Forget,
    /// Start tracking the instance offered with the event.
    Adopt,
}

/// What the driver does with the lock-free read index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexAction {
    /// Nothing.
    Keep,
    /// Publish a reference to the tracked instance.
    Publish,
    /// Remove the reference.
    Unpublish,
}

/// What the driver does with the callers waiting for the activation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaiterAction {
    /// Nothing.
    Keep,
    /// Add the caller to the waiters.
    Enqueue,
    /// Wake all waiters with a reference to the tracked instance.
    WakeWithInstance,
    /// Wake all waiters without a reference: they ask again.
    WakeEmpty,
}

/// Everything the driver has to do for one event. The driver executes a plan field by
/// field and decides nothing itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotPlan {
    /// The slot after the event.
    pub machine: SlotMachine,
    /// What to tell the caller.
    pub reply: Reply,
    /// What to do with the tracked instance.
    pub instance: InstanceAction,
    /// Whether to ask the tracked instance to stop.
    pub stop_instance: bool,
    /// What to do with the read index.
    pub index: IndexAction,
    /// What to do with the waiters.
    pub waiters: WaiterAction,
    /// Whether to drop the slot: it is `Absent` and nothing refers to it.
    pub drop_slot: bool,
}

impl SlotPlan {
    /// A plan that only keeps `machine`: nothing to do, nothing to tell.
    #[must_use]
    pub const fn quiet(machine: SlotMachine) -> Self {
        Self {
            machine,
            reply: Reply::None,
            instance: InstanceAction::Keep,
            stop_instance: false,
            index: IndexAction::Keep,
            waiters: WaiterAction::Keep,
            drop_slot: false,
        }
    }

    const fn reply(self, reply: Reply) -> Self {
        Self { reply, ..self }
    }

    const fn instance(self, instance: InstanceAction) -> Self {
        Self { instance, ..self }
    }

    const fn index(self, index: IndexAction) -> Self {
        Self { index, ..self }
    }

    const fn waiters(self, waiters: WaiterAction) -> Self {
        Self { waiters, ..self }
    }

    const fn stopping_instance(self) -> Self {
        Self {
            stop_instance: true,
            ..self
        }
    }

    const fn dropping_slot(self) -> Self {
        Self {
            drop_slot: true,
            ..self
        }
    }

    /// The slot is gone: its waiters ask again.
    const fn cleared(machine: SlotMachine) -> Self {
        Self::quiet(machine)
            .waiters(WaiterAction::WakeEmpty)
            .dropping_slot()
    }

    /// The tracked instance is the result of the activation.
    const fn published(machine: SlotMachine) -> Self {
        Self::quiet(machine)
            .index(IndexAction::Publish)
            .waiters(WaiterAction::WakeWithInstance)
    }
}

impl SlotState {
    /// Whether a slot in this state tracks an instance: it is active, or its activation
    /// already created one.
    #[must_use]
    pub const fn tracks_instance(&self) -> bool {
        match self {
            Self::Absent => false,
            Self::Activating {
                generation: _,
                waiters: _,
                attached,
            } => *attached,
            Self::Active { generation: _ } => true,
        }
    }
}

impl SlotMachine {
    /// Plans everything the driver does for `event`.
    #[must_use]
    pub const fn plan(self, event: DriverEvent) -> SlotPlan {
        match event {
            DriverEvent::Request { active } => self.plan_request(active),
            DriverEvent::Attach { generation } => self.plan_attach(generation),
            DriverEvent::Succeeded {
                generation,
                brings_instance,
            } => self.plan_succeeded(generation, brings_instance),
            DriverEvent::Failed { generation } => self.plan_failed(generation),
            DriverEvent::Abandoned { generation } => self.plan_abandoned(generation),
            DriverEvent::RemoveIfStopped { active } => self.plan_remove(active),
        }
    }

    const fn plan_request(self, active: InstancePhase) -> SlotPlan {
        let step = self.step(SlotEvent::Request { active });
        let plan = SlotPlan::quiet(step.machine);
        match step.effect {
            SlotEffect::ReturnActive { generation: _ } => plan.reply(Reply::Active),
            SlotEffect::AwaitRelease { generation: _ } => plan
                .reply(Reply::AwaitRelease)
                .index(IndexAction::Unpublish),
            SlotEffect::EnqueueWaiter { generation: _ } => {
                plan.reply(Reply::Wait).waiters(WaiterAction::Enqueue)
            }
            SlotEffect::StartActivation { generation } => plan
                .reply(Reply::Activate { generation })
                .instance(InstanceAction::Forget)
                .index(IndexAction::Unpublish),
            _ => plan,
        }
    }

    const fn plan_attach(self, generation: u64) -> SlotPlan {
        let step = self.step(SlotEvent::InstanceAttached { generation });
        let plan = SlotPlan::quiet(step.machine);
        if step.machine.state.is_attached_activation() && !self.state.is_attached_activation() {
            plan.instance(InstanceAction::Adopt)
        } else {
            plan
        }
    }

    const fn plan_succeeded(self, generation: u64, brings_instance: bool) -> SlotPlan {
        match self.state {
            SlotState::Activating {
                generation: current,
                waiters: _,
                attached,
            } if current == generation => {
                if attached {
                    let step = self.step(SlotEvent::ActivationSucceeded { generation });
                    SlotPlan::published(step.machine).reply(Reply::Active)
                } else if brings_instance {
                    let attached = self.step(SlotEvent::InstanceAttached { generation });
                    let step = attached
                        .machine
                        .step(SlotEvent::ActivationSucceeded { generation });
                    SlotPlan::published(step.machine)
                        .reply(Reply::Active)
                        .instance(InstanceAction::Adopt)
                } else {
                    // Success without an instance is a failure.
                    self.plan_failed(generation)
                }
            }
            _ => SlotPlan::quiet(self),
        }
    }

    const fn plan_failed(self, generation: u64) -> SlotPlan {
        let step = self.step(SlotEvent::ActivationFailed { generation });
        match step.effect {
            SlotEffect::FailWaiters {
                generation: _,
                waiters: _,
            } => SlotPlan::cleared(step.machine),
            SlotEffect::StopAndFailWaiters {
                generation: _,
                waiters: _,
            } => SlotPlan::quiet(step.machine)
                .stopping_instance()
                .waiters(WaiterAction::WakeEmpty),
            _ => SlotPlan::quiet(step.machine),
        }
    }

    const fn plan_abandoned(self, generation: u64) -> SlotPlan {
        let step = self.step(SlotEvent::ActivationAbandoned { generation });
        match step.effect {
            SlotEffect::PublishAndWake {
                generation: _,
                waiters: _,
            } => SlotPlan::published(step.machine),
            SlotEffect::FailWaiters {
                generation: _,
                waiters: _,
            } => SlotPlan::cleared(step.machine),
            _ => SlotPlan::quiet(step.machine),
        }
    }

    const fn plan_remove(self, active: InstancePhase) -> SlotPlan {
        let step = self.step(SlotEvent::RemoveIfStopped { active });
        match step.effect {
            SlotEffect::RemoveFromIndex { generation: _ } => SlotPlan::quiet(step.machine)
                .instance(InstanceAction::Forget)
                .index(IndexAction::Unpublish)
                .dropping_slot(),
            _ => SlotPlan::quiet(step.machine),
        }
    }
}

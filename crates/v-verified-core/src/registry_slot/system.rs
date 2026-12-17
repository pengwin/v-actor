use crate::lifecycle::{InstancePhase, LifecycleEvent, LifecycleFlags};

use super::{DriverEvent, IndexAction, InstanceAction, SlotMachine, SlotPlan, SlotState};

/// The instance a slot tracks, with the lifecycle flags only that instance changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackedInstance {
    /// Generation of the activation that created the instance.
    pub generation: u64,
    /// Lifecycle flags of the instance.
    pub flags: LifecycleFlags,
}

/// What can happen to a slot and its instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemEvent {
    /// A caller requested an actor reference.
    Request,
    /// The in-flight activation `generation` created its instance.
    Attach {
        /// Generation identifier of the activation.
        generation: u64,
    },
    /// The in-flight activation `generation` succeeded.
    ActivationSucceeded {
        /// Generation identifier of the activation.
        generation: u64,
        /// The activator hands its instance over only now, with the result.
        brings_instance: bool,
    },
    /// The in-flight activation `generation` failed.
    ActivationFailed {
        /// Generation identifier of the activation.
        generation: u64,
    },
    /// The caller driving the activation `generation` went away.
    ActivationAbandoned {
        /// Generation identifier of the activation.
        generation: u64,
    },
    /// GC asked to remove the slot.
    RemoveIfStopped,
    /// The tracked instance moved on in its lifecycle: it started, was stopped, finished.
    Lifecycle(LifecycleEvent),
}

/// Result of [`SlotSystem::step`]: the next state and the plan that produced it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemStep {
    /// The slot and its instance after the event.
    pub system: SlotSystem,
    /// The plan the driver executed; `None` for an event of the instance itself.
    pub plan: Option<SlotPlan>,
}

/// A slot together with the instance it tracks.
///
/// [`SlotMachine`] is told the phase of its instance by whoever drives it. Here the phase is
/// read from the flags of the instance itself, so the model has no outside input that could
/// misreport it. `leaked` records the one thing that must never happen: the slot letting go of
/// an instance that still exists, which is what allows a second instance of the same id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotSystem {
    /// The slot state machine.
    pub machine: SlotMachine,
    /// The instance the slot tracks.
    pub instance: Option<TrackedInstance>,
    /// Whether the slot ever stopped tracking an instance that was not released.
    pub leaked: bool,
    /// Whether the lock-free read index holds a reference for the key.
    pub published: bool,
}

impl SlotSystem {
    /// Creates an empty slot that tracks no instance.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            machine: SlotMachine::new(),
            instance: None,
            leaked: false,
            published: false,
        }
    }

    /// Phase of the tracked instance, [`InstancePhase::Released`] when there is none.
    #[must_use]
    pub const fn phase(&self) -> InstancePhase {
        match self.instance {
            None => InstancePhase::Released,
            Some(instance) => instance.flags.resolve().phase(),
        }
    }

    /// Whether the tracked instance still exists: its task has not finished and its context
    /// was not dropped. This reads the flags themselves and not [`SlotSystem::phase`], so it
    /// does not depend on how states are classified for the slot.
    #[must_use]
    pub const fn instance_exists(&self) -> bool {
        match self.instance {
            None => false,
            Some(instance) => !instance
                .flags
                .intersects(LifecycleFlags::FINISHED.union(LifecycleFlags::CONTEXT_DROPPED)),
        }
    }

    /// The event the slot machine is told for `event`; `None` for an event of the instance.
    const fn driver_event(&self, event: SystemEvent) -> Option<DriverEvent> {
        match event {
            SystemEvent::Request => Some(DriverEvent::Request {
                active: self.phase(),
            }),
            SystemEvent::Attach { generation } => Some(DriverEvent::Attach { generation }),
            SystemEvent::ActivationSucceeded {
                generation,
                brings_instance,
            } => Some(DriverEvent::Succeeded {
                generation,
                brings_instance,
            }),
            SystemEvent::ActivationFailed { generation } => {
                Some(DriverEvent::Failed { generation })
            }
            SystemEvent::ActivationAbandoned { generation } => {
                Some(DriverEvent::Abandoned { generation })
            }
            SystemEvent::RemoveIfStopped => Some(DriverEvent::RemoveIfStopped {
                active: self.phase(),
            }),
            SystemEvent::Lifecycle(_) => None,
        }
    }

    /// Generation of the activation `event` belongs to, for an instance it may bring.
    const fn offered_generation(event: SystemEvent) -> u64 {
        match event {
            SystemEvent::Attach { generation }
            | SystemEvent::ActivationSucceeded {
                generation,
                brings_instance: _,
            } => generation,
            _ => 0,
        }
    }

    /// Executes `plan` the way the driver does: instance first, then the stop request, then
    /// the slot itself.
    const fn execute(self, plan: SlotPlan, offered_generation: u64) -> Self {
        let (instance, leaked) = match plan.instance {
            InstanceAction::Keep => (self.instance, self.leaked),
            InstanceAction::Forget => (None, self.leaked || self.instance_exists()),
            InstanceAction::Adopt => (
                Some(TrackedInstance {
                    generation: offered_generation,
                    flags: LifecycleFlags::new(),
                }),
                self.leaked || self.instance_exists(),
            ),
        };
        let instance = match (plan.stop_instance, instance) {
            (true, Some(tracked)) => Some(TrackedInstance {
                generation: tracked.generation,
                flags: tracked.flags.apply_event(LifecycleEvent::Stop),
            }),
            (_, other) => other,
        };
        let machine = if plan.drop_slot {
            // The driver drops the slot; the next request starts from a new machine.
            SlotMachine::new()
        } else {
            plan.machine
        };
        let published = match plan.index {
            IndexAction::Keep => self.published,
            // The driver publishes a reference to the tracked instance, if there is one.
            IndexAction::Publish => instance.is_some(),
            IndexAction::Unpublish => false,
        };
        Self {
            machine,
            instance,
            leaked,
            published,
        }
    }

    /// Applies `event` to the instance flags, if an instance is tracked.
    const fn apply_lifecycle(self, event: LifecycleEvent) -> Self {
        match self.instance {
            None => self,
            Some(instance) => Self {
                machine: self.machine,
                instance: Some(TrackedInstance {
                    generation: instance.generation,
                    flags: instance.flags.apply_event(event),
                }),
                leaked: self.leaked,
                published: self.published,
            },
        }
    }

    /// Executes one transition of the slot and its instance.
    #[must_use]
    pub const fn step(self, event: SystemEvent) -> SystemStep {
        match event {
            SystemEvent::Lifecycle(lifecycle_event) => SystemStep {
                system: self.apply_lifecycle(lifecycle_event),
                plan: None,
            },
            _ => match self.driver_event(event) {
                None => SystemStep {
                    system: self,
                    plan: None,
                },
                Some(driver_event) => {
                    let plan = self.machine.plan(driver_event);
                    SystemStep {
                        system: self.execute(plan, Self::offered_generation(event)),
                        plan: Some(plan),
                    }
                }
            },
        }
    }

    /// Whether the slot and the instance agree: the slot tracks an instance exactly in the
    /// states that say so.
    #[must_use]
    pub const fn is_consistent(&self) -> bool {
        self.instance.is_some() == self.machine.state.tracks_instance()
            && (!self.published
                || matches!(self.machine.state, SlotState::Active { generation: _ }))
    }
}

impl Default for SlotSystem {
    fn default() -> Self {
        Self::new()
    }
}

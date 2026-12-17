use crate::lifecycle::{InstancePhase, LifecycleEvent, LifecycleFlags};

use super::{SlotEffect, SlotEvent, SlotMachine};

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
}

impl SlotSystem {
    /// Creates an empty slot that tracks no instance.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            machine: SlotMachine::new(),
            instance: None,
            leaked: false,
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

    /// Stops tracking the current instance; a leak if it still exists.
    const fn forget_instance(self, machine: SlotMachine) -> Self {
        let leaked = self.leaked || self.instance_exists();
        Self {
            machine,
            instance: None,
            leaked,
        }
    }

    const fn with_machine(self, machine: SlotMachine) -> Self {
        Self {
            machine,
            instance: self.instance,
            leaked: self.leaked,
        }
    }

    /// Applies `event` to the instance flags, if an instance is tracked.
    const fn apply_lifecycle(self, machine: SlotMachine, event: LifecycleEvent) -> Self {
        match self.instance {
            None => self.with_machine(machine),
            Some(instance) => Self {
                machine,
                instance: Some(TrackedInstance {
                    generation: instance.generation,
                    flags: instance.flags.apply_event(event),
                }),
                leaked: self.leaked,
            },
        }
    }

    /// Executes one transition of the slot and its instance.
    #[must_use]
    pub const fn step(self, event: SystemEvent) -> Self {
        match event {
            SystemEvent::Request => {
                let step = self.machine.step(SlotEvent::Request {
                    active: self.phase(),
                });
                match step.effect {
                    SlotEffect::StartActivation { generation: _ } => {
                        self.forget_instance(step.machine)
                    }
                    _ => self.with_machine(step.machine),
                }
            }
            SystemEvent::Attach { generation } => {
                let step = self
                    .machine
                    .step(SlotEvent::InstanceAttached { generation });
                if step.machine.state.is_attached_activation()
                    && !self.machine.state.is_attached_activation()
                {
                    let forgotten = self.forget_instance(step.machine);
                    Self {
                        machine: forgotten.machine,
                        instance: Some(TrackedInstance {
                            generation,
                            flags: LifecycleFlags::new(),
                        }),
                        leaked: forgotten.leaked,
                    }
                } else {
                    self.with_machine(step.machine)
                }
            }
            SystemEvent::ActivationSucceeded { generation } => {
                let step = self
                    .machine
                    .step(SlotEvent::ActivationSucceeded { generation });
                self.with_machine(step.machine)
            }
            SystemEvent::ActivationFailed { generation } => {
                let step = self
                    .machine
                    .step(SlotEvent::ActivationFailed { generation });
                match step.effect {
                    SlotEffect::StopAndFailWaiters {
                        generation: _,
                        waiters: _,
                    } => self.apply_lifecycle(step.machine, LifecycleEvent::Stop),
                    _ => self.with_machine(step.machine),
                }
            }
            SystemEvent::ActivationAbandoned { generation } => {
                let step = self
                    .machine
                    .step(SlotEvent::ActivationAbandoned { generation });
                self.with_machine(step.machine)
            }
            SystemEvent::RemoveIfStopped => {
                let step = self.machine.step(SlotEvent::RemoveIfStopped {
                    active: self.phase(),
                });
                match step.effect {
                    SlotEffect::RemoveFromIndex { generation: _ } => {
                        self.forget_instance(step.machine)
                    }
                    _ => self.with_machine(step.machine),
                }
            }
            SystemEvent::Lifecycle(lifecycle_event) => {
                self.apply_lifecycle(self.machine, lifecycle_event)
            }
        }
    }
}

impl Default for SlotSystem {
    fn default() -> Self {
        Self::new()
    }
}

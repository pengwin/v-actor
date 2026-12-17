use crate::lifecycle::InstancePhase;

use super::{SlotEffect, SlotEvent, SlotState};

/// Pure Sans-IO state machine for a single virtual actor slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotMachine {
    /// Current state of the slot.
    pub state: SlotState,
    /// Next generation identifier to assign on activation.
    pub next_generation: u64,
}

/// Output of a single [`SlotMachine::step`] transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotStep {
    /// Updated state machine after the transition.
    pub machine: SlotMachine,
    /// Effect to be executed by the registry IO driver.
    pub effect: SlotEffect,
}

impl SlotMachine {
    /// Creates a new empty [`SlotMachine`] in [`SlotState::Absent`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: SlotState::Absent,
            next_generation: 0,
        }
    }

    /// Executes one deterministic state transition for `event`.
    #[must_use]
    pub const fn step(self, event: SlotEvent) -> SlotStep {
        match event {
            SlotEvent::Request { active } => self.on_request(active),
            SlotEvent::InstanceAttached { generation } => self.on_instance_attached(generation),
            SlotEvent::ActivationSucceeded { generation } => {
                self.on_activation_succeeded(generation)
            }
            SlotEvent::ActivationFailed { generation } => self.on_activation_failed(generation),
            SlotEvent::ActivationAbandoned { generation } => {
                self.on_activation_abandoned(generation)
            }
            SlotEvent::RemoveIfStopped { active } => self.on_remove_if_stopped(active),
        }
    }

    const fn start_fresh_activation(self) -> SlotStep {
        let generation = self.next_generation;
        let next_generation = self.next_generation.wrapping_add(1);
        SlotStep {
            machine: Self {
                state: SlotState::Activating {
                    generation,
                    waiters: 1,
                    attached: false,
                },
                next_generation,
            },
            effect: SlotEffect::StartActivation { generation },
        }
    }

    const fn unchanged(self) -> SlotStep {
        SlotStep {
            machine: self,
            effect: SlotEffect::None,
        }
    }

    const fn with_state(self, state: SlotState, effect: SlotEffect) -> SlotStep {
        SlotStep {
            machine: Self {
                state,
                next_generation: self.next_generation,
            },
            effect,
        }
    }

    const fn on_request(self, active: InstancePhase) -> SlotStep {
        match self.state {
            SlotState::Absent => self.start_fresh_activation(),
            SlotState::Activating {
                generation,
                waiters,
                attached,
            } => self.with_state(
                SlotState::Activating {
                    generation,
                    waiters: waiters.saturating_add(1),
                    attached,
                },
                SlotEffect::EnqueueWaiter { generation },
            ),
            SlotState::Active { generation } => match active {
                InstancePhase::Live => SlotStep {
                    machine: self,
                    effect: SlotEffect::ReturnActive { generation },
                },
                InstancePhase::Stopping => SlotStep {
                    machine: self,
                    effect: SlotEffect::AwaitRelease { generation },
                },
                InstancePhase::Released => self.start_fresh_activation(),
            },
        }
    }

    const fn on_instance_attached(self, generation: u64) -> SlotStep {
        match self.state {
            SlotState::Activating {
                generation: current,
                waiters,
                attached: false,
            } if current == generation => self.with_state(
                SlotState::Activating {
                    generation,
                    waiters,
                    attached: true,
                },
                SlotEffect::None,
            ),
            _ => self.unchanged(),
        }
    }

    const fn on_activation_succeeded(self, generation: u64) -> SlotStep {
        match self.state {
            SlotState::Activating {
                generation: current,
                waiters,
                attached: _,
            } if current == generation => self.with_state(
                SlotState::Active { generation },
                SlotEffect::PublishAndWake {
                    generation,
                    waiters,
                },
            ),
            _ => self.unchanged(),
        }
    }

    /// A failed activation frees the slot only when no instance was created. Otherwise the
    /// instance is stopped and stays tracked, so the id is not activated again before it is
    /// released.
    const fn on_activation_failed(self, generation: u64) -> SlotStep {
        match self.state {
            SlotState::Activating {
                generation: current,
                waiters,
                attached,
            } if current == generation => {
                if attached {
                    self.with_state(
                        SlotState::Active { generation },
                        SlotEffect::StopAndFailWaiters {
                            generation,
                            waiters,
                        },
                    )
                } else {
                    self.with_state(
                        SlotState::Absent,
                        SlotEffect::FailWaiters {
                            generation,
                            waiters,
                        },
                    )
                }
            }
            _ => self.unchanged(),
        }
    }

    /// The caller left, the activation goes on: an instance that already exists becomes the
    /// active one and is published to the waiters.
    const fn on_activation_abandoned(self, generation: u64) -> SlotStep {
        match self.state {
            SlotState::Activating {
                generation: current,
                waiters,
                attached,
            } if current == generation => {
                if attached {
                    self.with_state(
                        SlotState::Active { generation },
                        SlotEffect::PublishAndWake {
                            generation,
                            waiters,
                        },
                    )
                } else {
                    self.with_state(
                        SlotState::Absent,
                        SlotEffect::FailWaiters {
                            generation,
                            waiters,
                        },
                    )
                }
            }
            _ => self.unchanged(),
        }
    }

    const fn on_remove_if_stopped(self, active: InstancePhase) -> SlotStep {
        match self.state {
            SlotState::Active { generation } => match active {
                InstancePhase::Released => self.with_state(
                    SlotState::Absent,
                    SlotEffect::RemoveFromIndex { generation },
                ),
                InstancePhase::Live | InstancePhase::Stopping => self.unchanged(),
            },
            SlotState::Absent | SlotState::Activating { .. } => self.unchanged(),
        }
    }
}

impl Default for SlotMachine {
    fn default() -> Self {
        Self::new()
    }
}

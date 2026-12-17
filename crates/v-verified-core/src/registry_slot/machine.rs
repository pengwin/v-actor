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
            SlotEvent::Request { active_is_terminal } => self.on_request(active_is_terminal),
            SlotEvent::ActivationSucceeded { generation } => {
                self.on_activation_succeeded(generation)
            }
            SlotEvent::ActivationFailed { generation } => self.on_activation_failed(generation),
            SlotEvent::RemoveIfStopped { active_is_terminal } => {
                self.on_remove_if_stopped(active_is_terminal)
            }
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
                },
                next_generation,
            },
            effect: SlotEffect::StartActivation { generation },
        }
    }

    const fn on_request(self, active_is_terminal: bool) -> SlotStep {
        match self.state {
            SlotState::Absent => self.start_fresh_activation(),
            SlotState::Activating {
                generation,
                waiters,
            } => {
                let next_waiters = waiters.saturating_add(1);
                SlotStep {
                    machine: Self {
                        state: SlotState::Activating {
                            generation,
                            waiters: next_waiters,
                        },
                        next_generation: self.next_generation,
                    },
                    effect: SlotEffect::EnqueueWaiter { generation },
                }
            }
            SlotState::Active { generation } => {
                if active_is_terminal {
                    self.start_fresh_activation()
                } else {
                    SlotStep {
                        machine: self,
                        effect: SlotEffect::ReturnActive { generation },
                    }
                }
            }
        }
    }

    const fn on_activation_succeeded(self, generation: u64) -> SlotStep {
        match self.state {
            SlotState::Activating {
                generation: current,
                waiters,
            } if current == generation => SlotStep {
                machine: Self {
                    state: SlotState::Active { generation },
                    next_generation: self.next_generation,
                },
                effect: SlotEffect::PublishAndWake {
                    generation,
                    waiters,
                },
            },
            _ => SlotStep {
                machine: self,
                effect: SlotEffect::None,
            },
        }
    }

    const fn on_activation_failed(self, generation: u64) -> SlotStep {
        match self.state {
            SlotState::Activating {
                generation: current,
                waiters,
            } if current == generation => SlotStep {
                machine: Self {
                    state: SlotState::Absent,
                    next_generation: self.next_generation,
                },
                effect: SlotEffect::FailWaiters {
                    generation,
                    waiters,
                },
            },
            _ => SlotStep {
                machine: self,
                effect: SlotEffect::None,
            },
        }
    }

    const fn on_remove_if_stopped(self, active_is_terminal: bool) -> SlotStep {
        match self.state {
            SlotState::Active { generation } if active_is_terminal => SlotStep {
                machine: Self {
                    state: SlotState::Absent,
                    next_generation: self.next_generation,
                },
                effect: SlotEffect::RemoveFromIndex { generation },
            },
            SlotState::Absent | SlotState::Activating { .. } | SlotState::Active { .. } => {
                SlotStep {
                    machine: self,
                    effect: SlotEffect::None,
                }
            }
        }
    }
}

impl Default for SlotMachine {
    fn default() -> Self {
        Self::new()
    }
}

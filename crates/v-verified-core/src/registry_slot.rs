//! Pure Sans-IO activation slot state machine extracted from `v-core`'s
//! `ActorRegistry` for formal verification in Lean 4 via Aeneas.

/// State of a single virtual actor ID slot in the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotState {
    /// No actor instance is currently active or activating for this ID.
    Absent,
    /// An activation for generation `generation` is currently in flight,
    /// with `waiters` callers awaiting its result.
    Activating {
        /// Monotonic generation identifier for the in-flight activation.
        generation: u64,
        /// Number of callers waiting for this activation to complete.
        waiters: usize,
    },
    /// An actor instance of generation `generation` is registered and active.
    Active {
        /// Monotonic generation identifier of the active actor instance.
        generation: u64,
    },
}

/// Input event driving [`SlotMachine::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotEvent {
    /// A caller requested an actor reference.
    /// `active_is_terminal` reports whether the currently stored active handle
    /// (if any) has already reached a terminal lifecycle state.
    Request {
        /// Whether the currently active actor handle is terminal.
        active_is_terminal: bool,
    },
    /// The in-flight activation for `generation` succeeded.
    ActivationSucceeded {
        /// Generation identifier of the completed activation.
        generation: u64,
    },
    /// The in-flight activation for `generation` failed or was cancelled.
    ActivationFailed {
        /// Generation identifier of the failed activation.
        generation: u64,
    },
    /// GC or caller requested removing the slot if the actor is stopped.
    RemoveIfStopped {
        /// Whether the currently active actor handle is terminal.
        active_is_terminal: bool,
    },
}

/// Side effect emitted by [`SlotMachine::step`] for the IO driver to execute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotEffect {
    /// No IO action required.
    None,
    /// Return the already-active actor reference for `generation`.
    ReturnActive {
        /// Generation identifier of the active actor.
        generation: u64,
    },
    /// Enqueue the caller as a waiter on the in-flight activation for `generation`.
    EnqueueWaiter {
        /// Generation identifier of the in-flight activation.
        generation: u64,
    },
    /// Start a new activation for `generation` (caller drives activation and awaits it).
    StartActivation {
        /// Generation identifier of the newly started activation.
        generation: u64,
    },
    /// Publish the activated actor to the read-index and wake all `waiters` with `Ok`.
    PublishAndWake {
        /// Generation identifier of the newly active actor.
        generation: u64,
        /// Number of waiters to wake.
        waiters: usize,
    },
    /// Wake all `waiters` with `Err` and leave the slot absent.
    FailWaiters {
        /// Generation identifier of the failed activation.
        generation: u64,
        /// Number of waiters to wake.
        waiters: usize,
    },
    /// Remove the stopped actor of `generation` from the read-index and drop its handle.
    RemoveFromIndex {
        /// Generation identifier of the removed actor.
        generation: u64,
    },
}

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

#[cfg(test)]
mod tests {
    use super::{SlotEffect, SlotEvent, SlotMachine, SlotState};

    #[test]
    fn test_activation_coalesces_concurrent_requests() {
        let m = SlotMachine::new();

        let s1 = m.step(SlotEvent::Request {
            active_is_terminal: false,
        });
        assert_eq!(s1.effect, SlotEffect::StartActivation { generation: 0 });
        assert_eq!(
            s1.machine.state,
            SlotState::Activating {
                generation: 0,
                waiters: 1
            }
        );

        let s2 = s1.machine.step(SlotEvent::Request {
            active_is_terminal: false,
        });
        assert_eq!(s2.effect, SlotEffect::EnqueueWaiter { generation: 0 });
        assert_eq!(
            s2.machine.state,
            SlotState::Activating {
                generation: 0,
                waiters: 2
            }
        );

        // GC removal while activating must be ignored!
        let s3 = s2.machine.step(SlotEvent::RemoveIfStopped {
            active_is_terminal: true,
        });
        assert_eq!(s3.effect, SlotEffect::None);
        assert_eq!(s3.machine, s2.machine);

        let s4 = s3
            .machine
            .step(SlotEvent::ActivationSucceeded { generation: 0 });
        assert_eq!(
            s4.effect,
            SlotEffect::PublishAndWake {
                generation: 0,
                waiters: 2
            }
        );
        assert_eq!(s4.machine.state, SlotState::Active { generation: 0 });
    }

    #[test]
    fn test_stale_completion_ignored_and_reactivation_increments_generation() {
        let m = SlotMachine::new();
        let s1 = m.step(SlotEvent::Request {
            active_is_terminal: false,
        });
        let s2 = s1
            .machine
            .step(SlotEvent::ActivationSucceeded { generation: 0 });

        // Stale failure for generation 0 is ignored now that it is Active
        let s3 = s2
            .machine
            .step(SlotEvent::ActivationFailed { generation: 0 });
        assert_eq!(s3.effect, SlotEffect::None);
        assert_eq!(s3.machine, s2.machine);

        // Request when terminal starts generation 1
        let s4 = s3.machine.step(SlotEvent::Request {
            active_is_terminal: true,
        });
        assert_eq!(s4.effect, SlotEffect::StartActivation { generation: 1 });
        assert_eq!(s4.machine.next_generation, 2);
    }
}

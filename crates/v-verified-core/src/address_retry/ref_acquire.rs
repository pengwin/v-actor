/// State of acquiring a live `ActorRef` with at most one registry retry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefAcquireState {
    /// Checking the cached `ActorRef`.
    CheckCached,
    /// Checking the first reference fetched from the registry.
    FetchedFirst,
    /// Checking the retry reference fetched from the registry.
    FetchedRetry,
    /// Acquisition has terminated.
    Done,
}

/// Effect emitted by [`RefAcquireMachine::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefAcquireEffect {
    /// Use the current non-terminal `ActorRef` (`update_cache == true` means swap cache).
    UseRef {
        /// Whether the local address cache should be updated with this reference.
        update_cache: bool,
    },
    /// Fetch a fresh `ActorRef` from the runtime registry.
    FetchFromRegistry,
    /// Fail acquisition because the fetched reference is still terminal.
    FailHandleDropped,
}

/// Pure Sans-IO state machine for `LocalActorAddress::get_actor_ref`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefAcquireMachine {
    /// Current acquisition stage.
    pub state: RefAcquireState,
}

/// Output of one [`RefAcquireMachine::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefAcquireStep {
    /// Next machine state.
    pub machine: RefAcquireMachine,
    /// Effect to execute.
    pub effect: RefAcquireEffect,
}

impl RefAcquireMachine {
    /// Creates a new [`RefAcquireMachine`] starting at [`RefAcquireState::CheckCached`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: RefAcquireState::CheckCached,
        }
    }

    /// Advances the acquisition machine given whether the currently inspected `ActorRef` is terminal.
    #[must_use]
    pub const fn step(self, ref_is_terminal: bool) -> RefAcquireStep {
        match self.state {
            RefAcquireState::CheckCached => {
                if ref_is_terminal {
                    RefAcquireStep {
                        machine: Self {
                            state: RefAcquireState::FetchedFirst,
                        },
                        effect: RefAcquireEffect::FetchFromRegistry,
                    }
                } else {
                    RefAcquireStep {
                        machine: Self {
                            state: RefAcquireState::Done,
                        },
                        effect: RefAcquireEffect::UseRef {
                            update_cache: false,
                        },
                    }
                }
            }
            RefAcquireState::FetchedFirst => {
                if ref_is_terminal {
                    RefAcquireStep {
                        machine: Self {
                            state: RefAcquireState::FetchedRetry,
                        },
                        effect: RefAcquireEffect::FetchFromRegistry,
                    }
                } else {
                    RefAcquireStep {
                        machine: Self {
                            state: RefAcquireState::Done,
                        },
                        effect: RefAcquireEffect::UseRef { update_cache: true },
                    }
                }
            }
            RefAcquireState::FetchedRetry => {
                if ref_is_terminal {
                    RefAcquireStep {
                        machine: Self {
                            state: RefAcquireState::Done,
                        },
                        effect: RefAcquireEffect::FailHandleDropped,
                    }
                } else {
                    RefAcquireStep {
                        machine: Self {
                            state: RefAcquireState::Done,
                        },
                        effect: RefAcquireEffect::UseRef { update_cache: true },
                    }
                }
            }
            RefAcquireState::Done => RefAcquireStep {
                machine: self,
                effect: RefAcquireEffect::FailHandleDropped,
            },
        }
    }
}

impl Default for RefAcquireMachine {
    fn default() -> Self {
        Self::new()
    }
}

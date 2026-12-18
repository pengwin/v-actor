/// Where the instance of an id is, as its directory entry knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryState {
    /// No instance.
    Absent,
    /// The instance `generation` is being activated on `shard`.
    Activating {
        /// Shard that hosts the instance.
        shard: u32,
        /// Generation of the instance.
        generation: u64,
    },
    /// The instance `generation` runs on `shard` and takes requests.
    Active {
        /// Shard that hosts the instance.
        shard: u32,
        /// Generation of the instance.
        generation: u64,
    },
    /// The instance `generation` on `from` is stopping; the next one starts on `to` once it
    /// is released.
    Migrating {
        /// Shard that hosts the stopping instance.
        from: u32,
        /// Shard that hosts the next instance.
        to: u32,
        /// Generation of the stopping instance.
        generation: u64,
    },
    /// The instance `generation` on `shard` is stopping, and no next one is planned.
    Deactivating {
        /// Shard that hosts the stopping instance.
        shard: u32,
        /// Generation of the stopping instance.
        generation: u64,
    },
}

/// What reaches the directory entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryEvent {
    /// A caller wants the instance. `placement` is the shard a new instance would go to; the
    /// placement strategy picks it, and any shard is correct.
    Request {
        /// Shard for a new instance.
        placement: u32,
    },
    /// The host reports that the instance `generation` finished its activation.
    Activated {
        /// Generation of the instance.
        generation: u64,
    },
    /// The host reports that the instance `generation` no longer exists: its activation
    /// failed, it stopped, or its task ended.
    Released {
        /// Generation of the instance.
        generation: u64,
    },
    /// The balancer asks to move the instance to shard `to`.
    Migrate {
        /// Shard for the next instance.
        to: u32,
    },
    /// The instance is to stop, without a next one: it is idle, or the shard shuts down.
    Deactivate,
}

/// What the owner of the entry does for an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectoryEffect {
    /// Nothing.
    None,
    /// Ask `shard` to create and activate the instance `generation`.
    Activate {
        /// Shard that hosts the new instance.
        shard: u32,
        /// Generation of the new instance.
        generation: u64,
    },
    /// Send the request to the instance `generation` on `shard`.
    Route {
        /// Shard that hosts the instance.
        shard: u32,
        /// Generation of the instance.
        generation: u64,
    },
    /// Park the request until the entry is active again.
    Wait,
    /// Ask `shard` to stop the instance `generation`.
    Stop {
        /// Shard that hosts the instance.
        shard: u32,
        /// Generation of the instance.
        generation: u64,
    },
    /// Send the parked requests to the instance `generation` on `shard`.
    WakeWaiters {
        /// Shard that hosts the instance.
        shard: u32,
        /// Generation of the instance.
        generation: u64,
    },
    /// Fail the parked requests: the activation failed.
    FailWaiters,
    /// Hand the parked requests back to be requested again: the entry is free.
    RetryWaiters,
}

/// Directory entry of one id, changed by its owner shard only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectoryEntry {
    /// Where the instance is.
    pub state: DirectoryState,
    /// Generation of the next instance.
    pub next_generation: u64,
}

/// Result of [`DirectoryEntry::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectoryStep {
    /// The entry after the event.
    pub entry: DirectoryEntry,
    /// What the owner does.
    pub effect: DirectoryEffect,
}

impl DirectoryEntry {
    /// Creates an entry without an instance.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: DirectoryState::Absent,
            next_generation: 0,
        }
    }

    /// Executes one transition for `event`.
    #[must_use]
    pub const fn step(self, event: DirectoryEvent) -> DirectoryStep {
        match event {
            DirectoryEvent::Request { placement } => self.on_request(placement),
            DirectoryEvent::Activated { generation } => self.on_activated(generation),
            DirectoryEvent::Released { generation } => self.on_released(generation),
            DirectoryEvent::Migrate { to } => self.on_migrate(to),
            DirectoryEvent::Deactivate => self.on_deactivate(),
        }
    }

    const fn unchanged(self) -> DirectoryStep {
        DirectoryStep {
            entry: self,
            effect: DirectoryEffect::None,
        }
    }

    const fn with_state(self, state: DirectoryState, effect: DirectoryEffect) -> DirectoryStep {
        DirectoryStep {
            entry: Self {
                state,
                next_generation: self.next_generation,
            },
            effect,
        }
    }

    /// Starts the next instance on `shard`.
    const fn activate(self, shard: u32) -> DirectoryStep {
        let generation = self.next_generation;
        DirectoryStep {
            entry: Self {
                state: DirectoryState::Activating { shard, generation },
                next_generation: generation.wrapping_add(1),
            },
            effect: DirectoryEffect::Activate { shard, generation },
        }
    }

    const fn on_request(self, placement: u32) -> DirectoryStep {
        match self.state {
            DirectoryState::Absent => self.activate(placement),
            DirectoryState::Active { shard, generation } => DirectoryStep {
                entry: self,
                effect: DirectoryEffect::Route { shard, generation },
            },
            DirectoryState::Activating {
                shard: _,
                generation: _,
            }
            | DirectoryState::Migrating {
                from: _,
                to: _,
                generation: _,
            }
            | DirectoryState::Deactivating {
                shard: _,
                generation: _,
            } => DirectoryStep {
                entry: self,
                effect: DirectoryEffect::Wait,
            },
        }
    }

    const fn on_activated(self, generation: u64) -> DirectoryStep {
        match self.state {
            DirectoryState::Activating {
                shard,
                generation: current,
            } if current == generation => self.with_state(
                DirectoryState::Active { shard, generation },
                DirectoryEffect::WakeWaiters { shard, generation },
            ),
            _ => self.unchanged(),
        }
    }

    /// A released instance frees the entry. Only a migration starts the next instance, and
    /// only now, so the two never exist at once.
    const fn on_released(self, generation: u64) -> DirectoryStep {
        match self.state {
            DirectoryState::Activating {
                shard: _,
                generation: current,
            } if current == generation => {
                self.with_state(DirectoryState::Absent, DirectoryEffect::FailWaiters)
            }
            DirectoryState::Active {
                shard: _,
                generation: current,
            } if current == generation => {
                self.with_state(DirectoryState::Absent, DirectoryEffect::None)
            }
            DirectoryState::Migrating {
                from: _,
                to,
                generation: current,
            } if current == generation => self.activate(to),
            DirectoryState::Deactivating {
                shard: _,
                generation: current,
            } if current == generation => {
                self.with_state(DirectoryState::Absent, DirectoryEffect::RetryWaiters)
            }
            _ => self.unchanged(),
        }
    }

    const fn on_migrate(self, to: u32) -> DirectoryStep {
        match self.state {
            DirectoryState::Active { shard, generation } if shard != to => self.with_state(
                DirectoryState::Migrating {
                    from: shard,
                    to,
                    generation,
                },
                DirectoryEffect::Stop { shard, generation },
            ),
            _ => self.unchanged(),
        }
    }

    const fn on_deactivate(self) -> DirectoryStep {
        match self.state {
            DirectoryState::Active { shard, generation } => self.with_state(
                DirectoryState::Deactivating { shard, generation },
                DirectoryEffect::Stop { shard, generation },
            ),
            _ => self.unchanged(),
        }
    }
}

impl Default for DirectoryEntry {
    fn default() -> Self {
        Self::new()
    }
}

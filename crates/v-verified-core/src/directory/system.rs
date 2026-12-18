use super::{DirectoryEffect, DirectoryEntry, DirectoryEvent};

/// The latest instance of the id, on the shard that hosts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostedInstance {
    /// Shard that hosts the instance.
    pub shard: u32,
    /// Generation of the instance.
    pub generation: u64,
    /// Whether the instance still exists.
    pub exists: bool,
    /// Whether the entry asked the host to stop it.
    pub stop_requested: bool,
}

/// What can happen to the entry, the instance and the messages between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemEvent {
    /// A caller wants the instance; a new one would go to `placement`.
    Request {
        /// Shard for a new instance.
        placement: u32,
    },
    /// The balancer asks to move the instance to `to`.
    Migrate {
        /// Shard for the next instance.
        to: u32,
    },
    /// The instance is to stop without a next one.
    Deactivate,
    /// The instance finished its activation, and its host tells the entry.
    HostActivated,
    /// The instance ends, for any reason, whether or not it was asked to: its activation
    /// fails, it stops, or its task ends. Its host sends `Released` to the entry.
    HostReleased,
    /// The `Released` message of the host reaches the entry.
    DeliverReleased,
}

/// Result of [`DirectorySystem::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemStep {
    /// The system after the event.
    pub system: DirectorySystem,
    /// What the entry did; `None` for an event of the host only.
    pub effect: Option<DirectoryEffect>,
}

/// A directory entry together with the instance it places and the `Released` message on its
/// way from the host to the entry.
///
/// The host owns the instance: it decides when the instance ends, and the entry learns it
/// only from the message, as late as the message comes. `doubled` records an activation
/// started while an instance existed, and `misrouted` a request or stop sent to anything but
/// the instance the entry tracks: the two things that must never happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectorySystem {
    /// The directory entry.
    pub entry: DirectoryEntry,
    /// The latest instance.
    pub instance: Option<HostedInstance>,
    /// Generation of the instance whose `Released` message is on its way.
    pub released_in_flight: Option<u64>,
    /// Whether an activation ever started while an instance existed.
    pub doubled: bool,
    /// Whether a request or a stop ever went to anything but the tracked instance.
    pub misrouted: bool,
}

impl DirectorySystem {
    /// Creates an entry without an instance.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entry: DirectoryEntry::new(),
            instance: None,
            released_in_flight: None,
            doubled: false,
            misrouted: false,
        }
    }

    /// Whether `effect` targets the instance the system holds.
    const fn targets_instance(&self, shard: u32, generation: u64) -> bool {
        match self.instance {
            None => false,
            Some(instance) => instance.shard == shard && instance.generation == generation,
        }
    }

    /// Whether an instance exists.
    #[must_use]
    pub const fn instance_exists(&self) -> bool {
        match self.instance {
            None => false,
            Some(instance) => instance.exists,
        }
    }

    /// Executes `effect` the way the owner and the hosts do.
    const fn execute(self, entry: DirectoryEntry, effect: DirectoryEffect) -> Self {
        match effect {
            DirectoryEffect::Activate { shard, generation } => Self {
                entry,
                instance: Some(HostedInstance {
                    shard,
                    generation,
                    exists: true,
                    stop_requested: false,
                }),
                released_in_flight: self.released_in_flight,
                doubled: self.doubled || self.instance_exists(),
                misrouted: self.misrouted,
            },
            DirectoryEffect::Route { shard, generation }
            | DirectoryEffect::WakeWaiters { shard, generation } => Self {
                entry,
                instance: self.instance,
                released_in_flight: self.released_in_flight,
                doubled: self.doubled,
                misrouted: self.misrouted || !self.targets_instance(shard, generation),
            },
            DirectoryEffect::Stop { shard, generation } => {
                let targets = self.targets_instance(shard, generation);
                let instance = match self.instance {
                    Some(instance) if targets => Some(HostedInstance {
                        shard: instance.shard,
                        generation: instance.generation,
                        exists: instance.exists,
                        stop_requested: true,
                    }),
                    other => other,
                };
                Self {
                    entry,
                    instance,
                    released_in_flight: self.released_in_flight,
                    doubled: self.doubled,
                    misrouted: self.misrouted || !targets,
                }
            }
            DirectoryEffect::None
            | DirectoryEffect::Wait
            | DirectoryEffect::FailWaiters
            | DirectoryEffect::RetryWaiters => Self {
                entry,
                instance: self.instance,
                released_in_flight: self.released_in_flight,
                doubled: self.doubled,
                misrouted: self.misrouted,
            },
        }
    }

    /// Steps the entry with `event` and executes what it decides.
    const fn deliver(self, event: DirectoryEvent) -> SystemStep {
        let step = self.entry.step(event);
        SystemStep {
            system: self.execute(step.entry, step.effect),
            effect: Some(step.effect),
        }
    }

    const fn unchanged(self) -> SystemStep {
        SystemStep {
            system: self,
            effect: None,
        }
    }

    /// The host reports a finished activation, of an instance that exists.
    const fn host_activated(self) -> SystemStep {
        match self.instance {
            Some(instance) if instance.exists => self.deliver(DirectoryEvent::Activated {
                generation: instance.generation,
            }),
            _ => self.unchanged(),
        }
    }

    /// The instance ends; the message about it leaves the host.
    const fn host_released(self) -> SystemStep {
        match self.instance {
            Some(instance) if instance.exists => SystemStep {
                system: Self {
                    entry: self.entry,
                    instance: Some(HostedInstance {
                        shard: instance.shard,
                        generation: instance.generation,
                        exists: false,
                        stop_requested: instance.stop_requested,
                    }),
                    released_in_flight: Some(instance.generation),
                    doubled: self.doubled,
                    misrouted: self.misrouted,
                },
                effect: None,
            },
            _ => self.unchanged(),
        }
    }

    /// The `Released` message reaches the entry.
    const fn deliver_released(self) -> SystemStep {
        match self.released_in_flight {
            Some(generation) => {
                let delivered = Self {
                    entry: self.entry,
                    instance: self.instance,
                    released_in_flight: None,
                    doubled: self.doubled,
                    misrouted: self.misrouted,
                };
                delivered.deliver(DirectoryEvent::Released { generation })
            }
            None => self.unchanged(),
        }
    }

    /// Executes one transition of the system.
    #[must_use]
    pub const fn step(self, event: SystemEvent) -> SystemStep {
        match event {
            SystemEvent::Request { placement } => {
                self.deliver(DirectoryEvent::Request { placement })
            }
            SystemEvent::Migrate { to } => self.deliver(DirectoryEvent::Migrate { to }),
            SystemEvent::Deactivate => self.deliver(DirectoryEvent::Deactivate),
            SystemEvent::HostActivated => self.host_activated(),
            SystemEvent::HostReleased => self.host_released(),
            SystemEvent::DeliverReleased => self.deliver_released(),
        }
    }
}

impl Default for DirectorySystem {
    fn default() -> Self {
        Self::new()
    }
}

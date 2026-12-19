use v_verified_core::directory::{DirectoryEffect, DirectoryEntry, DirectoryEvent, HostedInstance};

use super::{RemoteActivation, RemoteEvent, RemoteStep, RemoteSystem};

impl RemoteSystem {
    /// Creates an entry without an instance and an empty network.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entry: DirectoryEntry::new(),
            instance: None,
            activation: None,
            activated_in_flight: None,
            released_in_flight: None,
            doubled: false,
            misrouted: false,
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

    /// Whether `shard` and `generation` name the latest instance.
    const fn targets_instance(&self, shard: u32, generation: u64) -> bool {
        match self.instance {
            None => false,
            Some(instance) => instance.shard == shard && instance.generation == generation,
        }
    }

    const fn unchanged(self) -> RemoteStep {
        RemoteStep {
            system: self,
            effect: None,
        }
    }

    /// The system with other copies of the host messages on the network.
    const fn with_in_flight(self, activated: Option<u64>, released: Option<u64>) -> RemoteStep {
        RemoteStep {
            system: Self {
                entry: self.entry,
                instance: self.instance,
                activation: self.activation,
                activated_in_flight: activated,
                released_in_flight: released,
                doubled: self.doubled,
                misrouted: self.misrouted,
            },
            effect: None,
        }
    }

    /// Executes `effect` of the owner the way the network and the hosts do.
    const fn execute(self, entry: DirectoryEntry, effect: DirectoryEffect) -> Self {
        match effect {
            DirectoryEffect::Activate { shard, generation } => Self {
                entry,
                instance: self.instance,
                activation: Some(RemoteActivation {
                    shard,
                    generation,
                    delivered: false,
                }),
                activated_in_flight: self.activated_in_flight,
                released_in_flight: self.released_in_flight,
                doubled: self.doubled,
                misrouted: self.misrouted,
            },
            DirectoryEffect::Route { shard, generation }
            | DirectoryEffect::WakeWaiters { shard, generation } => Self {
                entry,
                instance: self.instance,
                activation: self.activation,
                activated_in_flight: self.activated_in_flight,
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
                    activation: self.activation,
                    activated_in_flight: self.activated_in_flight,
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
                activation: self.activation,
                activated_in_flight: self.activated_in_flight,
                released_in_flight: self.released_in_flight,
                doubled: self.doubled,
                misrouted: self.misrouted,
            },
        }
    }

    /// Steps the entry with `event` and executes what it decides.
    const fn deliver(self, event: DirectoryEvent) -> RemoteStep {
        let step = self.entry.step(event);
        RemoteStep {
            system: self.execute(step.entry, step.effect),
            effect: Some(step.effect),
        }
    }

    /// A copy of the latest `Activate` reaches its host. The first creates the instance;
    /// the host has seen the generation for every later one. The copies of host messages
    /// about the previous instance are left out from now on.
    const fn deliver_activation(self) -> RemoteStep {
        match self.activation {
            Some(activation) if !activation.delivered => RemoteStep {
                system: Self {
                    entry: self.entry,
                    instance: Some(HostedInstance {
                        shard: activation.shard,
                        generation: activation.generation,
                        exists: true,
                        stop_requested: false,
                    }),
                    activation: Some(RemoteActivation {
                        shard: activation.shard,
                        generation: activation.generation,
                        delivered: true,
                    }),
                    activated_in_flight: None,
                    released_in_flight: None,
                    doubled: self.doubled || self.instance_exists(),
                    misrouted: self.misrouted,
                },
                effect: None,
            },
            _ => self.unchanged(),
        }
    }

    /// The instance finished its activation; its host starts to send `Activated`.
    const fn host_activated(self) -> RemoteStep {
        match self.instance {
            Some(instance) if instance.exists => {
                let released = self.released_in_flight;
                self.with_in_flight(Some(instance.generation), released)
            }
            _ => self.unchanged(),
        }
    }

    /// A copy of `Activated` reaches the owner; the others stay on the network.
    const fn deliver_activated(self) -> RemoteStep {
        match self.activated_in_flight {
            Some(generation) => self.deliver(DirectoryEvent::Activated { generation }),
            None => self.unchanged(),
        }
    }

    /// The host stops sending `Activated`, and the copies on the network are lost.
    const fn drop_activated(self) -> RemoteStep {
        let released = self.released_in_flight;
        self.with_in_flight(None, released)
    }

    /// The instance ends; its host starts to send `Released`.
    const fn host_released(self) -> RemoteStep {
        match self.instance {
            Some(instance) if instance.exists => RemoteStep {
                system: Self {
                    entry: self.entry,
                    instance: Some(HostedInstance {
                        shard: instance.shard,
                        generation: instance.generation,
                        exists: false,
                        stop_requested: instance.stop_requested,
                    }),
                    activation: self.activation,
                    activated_in_flight: self.activated_in_flight,
                    released_in_flight: Some(instance.generation),
                    doubled: self.doubled,
                    misrouted: self.misrouted,
                },
                effect: None,
            },
            _ => self.unchanged(),
        }
    }

    /// A copy of `Released` reaches the owner; the others stay on the network.
    const fn deliver_released(self) -> RemoteStep {
        match self.released_in_flight {
            Some(generation) => self.deliver(DirectoryEvent::Released { generation }),
            None => self.unchanged(),
        }
    }

    /// The host stops sending `Released`, and the copies on the network are lost.
    const fn drop_released(self) -> RemoteStep {
        let activated = self.activated_in_flight;
        self.with_in_flight(activated, None)
    }

    /// Executes one transition of the system.
    #[must_use]
    pub const fn step(self, event: RemoteEvent) -> RemoteStep {
        match event {
            RemoteEvent::Request { placement } => {
                self.deliver(DirectoryEvent::Request { placement })
            }
            RemoteEvent::Migrate { to } => self.deliver(DirectoryEvent::Migrate { to }),
            RemoteEvent::Deactivate => self.deliver(DirectoryEvent::Deactivate),
            RemoteEvent::DeliverActivation => self.deliver_activation(),
            RemoteEvent::HostActivated => self.host_activated(),
            RemoteEvent::DeliverActivated => self.deliver_activated(),
            RemoteEvent::DropActivated => self.drop_activated(),
            RemoteEvent::HostReleased => self.host_released(),
            RemoteEvent::DeliverReleased => self.deliver_released(),
            RemoteEvent::DropReleased => self.drop_released(),
        }
    }
}

impl Default for RemoteSystem {
    fn default() -> Self {
        Self::new()
    }
}

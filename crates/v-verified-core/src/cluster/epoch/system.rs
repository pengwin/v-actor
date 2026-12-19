use crate::directory::{DirectoryEffect, DirectoryEntry, DirectoryEvent, DirectoryState};

use super::{EpochActivation, EpochEvent, EpochInstance, EpochStep, EpochSystem};

impl EpochSystem {
    /// Creates the first epoch: its owner serves an entry without an instance, and the network
    /// is empty.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            epoch: 0,
            owner: 0,
            serving: true,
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

    /// Whether `shard` and `generation` name anything but the latest instance.
    const fn misses_instance(&self, shard: u32, generation: u64) -> bool {
        match self.instance {
            None => true,
            Some(instance) => instance.shard != shard || instance.generation != generation,
        }
    }

    const fn unchanged(self) -> EpochStep {
        EpochStep {
            system: self,
            effect: None,
        }
    }

    /// The system with another latest instance and other copies of host messages.
    const fn with_host(
        self,
        instance: Option<EpochInstance>,
        activated: Option<u64>,
        released: Option<u64>,
    ) -> EpochStep {
        EpochStep {
            system: Self {
                epoch: self.epoch,
                owner: self.owner,
                serving: self.serving,
                entry: self.entry,
                instance,
                activation: self.activation,
                activated_in_flight: activated,
                released_in_flight: released,
                doubled: self.doubled,
                misrouted: self.misrouted,
            },
            effect: None,
        }
    }

    /// Starts the epoch after the current one with `owner`, which rebuilds the entry. Host
    /// messages in flight were addressed to the previous owner and are lost.
    const fn next_epoch(
        self,
        owner: u32,
        instance: Option<EpochInstance>,
        activation: Option<EpochActivation>,
    ) -> EpochStep {
        EpochStep {
            system: Self {
                epoch: self.epoch.wrapping_add(1),
                owner,
                serving: false,
                entry: DirectoryEntry::new(),
                instance,
                activation,
                activated_in_flight: None,
                released_in_flight: None,
                doubled: self.doubled,
                misrouted: self.misrouted,
            },
            effect: None,
        }
    }

    /// The previous owner stopped serving, and consensus commits the next epoch. No host has
    /// answered the new owner yet.
    const fn reassign(self, owner: u32) -> EpochStep {
        let instance = match self.instance {
            Some(instance) => Some(EpochInstance {
                shard: instance.shard,
                generation: instance.generation,
                exists: instance.exists,
                stop_requested: instance.stop_requested,
                activated: instance.activated,
                reported: false,
            }),
            None => None,
        };
        self.next_epoch(owner, instance, self.activation)
    }

    /// The lease of the node of `shard` expired, and consensus removes it in the next epoch:
    /// its instance ends without `Released`, an `Activate` on its way to it is lost, and it
    /// counts as having answered that it runs nothing.
    const fn host_down(self, shard: u32, owner: u32) -> EpochStep {
        let instance = match self.instance {
            Some(instance) => Some(EpochInstance {
                shard: instance.shard,
                generation: instance.generation,
                exists: instance.exists && instance.shard != shard,
                stop_requested: instance.stop_requested,
                activated: instance.activated,
                reported: instance.shard == shard,
            }),
            None => None,
        };
        let activation = match self.activation {
            Some(activation) if activation.shard == shard => None,
            other => other,
        };
        self.next_epoch(owner, instance, activation)
    }

    /// The host of `shard` answers the rebuilding owner. From now on it reports to that owner
    /// and refuses an `Activate` of an earlier epoch.
    const fn host_reply(self, shard: u32) -> EpochStep {
        if self.serving {
            self.unchanged()
        } else {
            self.fence(shard)
        }
    }

    /// The host of `shard` answered: it reports to the owner and fences an `Activate` of an
    /// earlier epoch.
    const fn fence(self, shard: u32) -> EpochStep {
        let instance = match self.instance {
            Some(instance) if instance.shard == shard => Some(EpochInstance {
                shard: instance.shard,
                generation: instance.generation,
                exists: instance.exists,
                stop_requested: instance.stop_requested,
                activated: instance.activated,
                reported: true,
            }),
            other => other,
        };
        let activation = match self.activation {
            Some(activation) if activation.shard == shard && activation.epoch != self.epoch => {
                Some(EpochActivation {
                    shard: activation.shard,
                    generation: activation.generation,
                    epoch: activation.epoch,
                    delivered: activation.delivered,
                    fenced: true,
                })
            }
            other => other,
        };
        EpochStep {
            system: self.with_owner(self.entry, instance, activation, self.misrouted),
            effect: None,
        }
    }

    /// The entry the owner rebuilds from the answers: an instance reported as existing and
    /// activated is active, one reported as existing only is activating, and without one the
    /// entry is absent and starts from `next_generation`.
    const fn rebuilt_entry(&self, next_generation: u64) -> DirectoryEntry {
        let released = self.released_in_flight.is_some();
        match self.instance {
            Some(instance) if instance.exists || released => {
                let shard = instance.shard;
                let generation = instance.generation;
                let state = if instance.activated {
                    DirectoryState::Active { shard, generation }
                } else {
                    DirectoryState::Activating { shard, generation }
                };
                DirectoryEntry {
                    state,
                    next_generation: generation.wrapping_add(1),
                }
            }
            _ => DirectoryEntry {
                state: DirectoryState::Absent,
                next_generation,
            },
        }
    }

    /// Whether the owner may serve: the host of the latest instance answered, and an
    /// `Activate` that may still create an instance is fenced.
    const fn rebuild_ready(&self) -> bool {
        let instance_reported = match self.instance {
            Some(instance) => instance.reported,
            None => true,
        };
        let activation_settled = match self.activation {
            Some(activation) => activation.delivered || activation.fenced,
            None => true,
        };
        instance_reported && activation_settled
    }

    /// The owner rebuilt the entry and serves; the requests it parked meanwhile ask again.
    const fn rebuild_done(self, next_generation: u64) -> EpochStep {
        if self.serving || !self.rebuild_ready() {
            self.unchanged()
        } else {
            self.serve(next_generation)
        }
    }

    /// The owner starts to serve the rebuilt entry.
    const fn serve(self, next_generation: u64) -> EpochStep {
        EpochStep {
            system: Self {
                epoch: self.epoch,
                owner: self.owner,
                serving: true,
                entry: self.rebuilt_entry(next_generation),
                instance: self.instance,
                activation: self.activation,
                activated_in_flight: self.activated_in_flight,
                released_in_flight: self.released_in_flight,
                doubled: self.doubled,
                misrouted: self.misrouted,
            },
            effect: Some(DirectoryEffect::RetryWaiters),
        }
    }

    /// The system with another entry, latest instance and activation.
    const fn with_owner(
        self,
        entry: DirectoryEntry,
        instance: Option<EpochInstance>,
        activation: Option<EpochActivation>,
        misrouted: bool,
    ) -> Self {
        Self {
            epoch: self.epoch,
            owner: self.owner,
            serving: self.serving,
            entry,
            instance,
            activation,
            activated_in_flight: self.activated_in_flight,
            released_in_flight: self.released_in_flight,
            doubled: self.doubled,
            misrouted,
        }
    }

    /// Executes `effect` of the serving owner the way the network and the hosts do.
    const fn execute(self, entry: DirectoryEntry, effect: DirectoryEffect) -> Self {
        match effect {
            DirectoryEffect::Activate { shard, generation } => {
                let activation = Some(EpochActivation {
                    shard,
                    generation,
                    epoch: self.epoch,
                    delivered: false,
                    fenced: false,
                });
                self.with_owner(entry, self.instance, activation, self.misrouted)
            }
            DirectoryEffect::Route { shard, generation }
            | DirectoryEffect::WakeWaiters { shard, generation } => {
                let misrouted = self.misrouted || self.misses_instance(shard, generation);
                self.with_owner(entry, self.instance, self.activation, misrouted)
            }
            DirectoryEffect::Stop { shard, generation } => {
                let misses = self.misses_instance(shard, generation);
                let instance = match self.instance {
                    Some(instance) if !misses => Some(EpochInstance {
                        shard: instance.shard,
                        generation: instance.generation,
                        exists: instance.exists,
                        stop_requested: true,
                        activated: instance.activated,
                        reported: instance.reported,
                    }),
                    other => other,
                };
                let misrouted = self.misrouted || misses;
                self.with_owner(entry, instance, self.activation, misrouted)
            }
            DirectoryEffect::None
            | DirectoryEffect::Wait
            | DirectoryEffect::FailWaiters
            | DirectoryEffect::RetryWaiters => {
                self.with_owner(entry, self.instance, self.activation, self.misrouted)
            }
        }
    }

    /// Steps the entry with `event` and executes what it decides. An owner that does not
    /// serve yet parks requests and ignores the balancer.
    const fn deliver(self, event: DirectoryEvent) -> EpochStep {
        if self.serving {
            let step = self.entry.step(event);
            EpochStep {
                system: self.execute(step.entry, step.effect),
                effect: Some(step.effect),
            }
        } else {
            match event {
                DirectoryEvent::Request { placement: _ } => EpochStep {
                    system: self,
                    effect: Some(DirectoryEffect::Wait),
                },
                DirectoryEvent::Activated { generation: _ }
                | DirectoryEvent::Released { generation: _ }
                | DirectoryEvent::Migrate { to: _ }
                | DirectoryEvent::Deactivate => self.unchanged(),
            }
        }
    }

    /// A copy of the latest `Activate` reaches its host. The first copy creates the instance,
    /// unless the host is fenced against its epoch; the host has seen the generation for every
    /// later one. The copies of host messages about the previous instance are left out from
    /// now on.
    const fn deliver_activation(self) -> EpochStep {
        match self.activation {
            Some(activation) if !activation.delivered && !activation.fenced => EpochStep {
                system: Self {
                    epoch: self.epoch,
                    owner: self.owner,
                    serving: self.serving,
                    entry: self.entry,
                    instance: Some(EpochInstance {
                        shard: activation.shard,
                        generation: activation.generation,
                        exists: true,
                        stop_requested: false,
                        activated: false,
                        reported: activation.epoch == self.epoch,
                    }),
                    activation: Some(EpochActivation {
                        shard: activation.shard,
                        generation: activation.generation,
                        epoch: activation.epoch,
                        delivered: true,
                        fenced: false,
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

    /// The instance finished its activation. A reporting host sends `Activated` to a serving
    /// owner and adds it to its answer for a rebuilding one; anything else is lost.
    const fn host_activated(self) -> EpochStep {
        match self.instance {
            Some(instance) if instance.exists => {
                let activated = if instance.reported && self.serving {
                    Some(instance.generation)
                } else {
                    self.activated_in_flight
                };
                let released = self.released_in_flight;
                self.with_host(
                    Some(EpochInstance {
                        shard: instance.shard,
                        generation: instance.generation,
                        exists: true,
                        stop_requested: instance.stop_requested,
                        activated: true,
                        reported: instance.reported,
                    }),
                    activated,
                    released,
                )
            }
            _ => self.unchanged(),
        }
    }

    /// The instance ends. A reporting host sends `Released`, which reaches the owner once it
    /// serves; the `Released` of a host that has not answered the owner is lost.
    const fn host_released(self) -> EpochStep {
        match self.instance {
            Some(instance) if instance.exists => {
                let released = if instance.reported {
                    Some(instance.generation)
                } else {
                    self.released_in_flight
                };
                let activated = self.activated_in_flight;
                self.with_host(
                    Some(EpochInstance {
                        shard: instance.shard,
                        generation: instance.generation,
                        exists: false,
                        stop_requested: instance.stop_requested,
                        activated: instance.activated,
                        reported: instance.reported,
                    }),
                    activated,
                    released,
                )
            }
            _ => self.unchanged(),
        }
    }

    /// A copy of `Activated` reaches the serving owner; the others stay on the network.
    const fn deliver_activated(self) -> EpochStep {
        match self.activated_in_flight {
            Some(generation) => self.deliver(DirectoryEvent::Activated { generation }),
            None => self.unchanged(),
        }
    }

    /// A copy of `Released` reaches the serving owner; the others stay on the network.
    const fn deliver_released(self) -> EpochStep {
        match self.released_in_flight {
            Some(generation) => self.deliver(DirectoryEvent::Released { generation }),
            None => self.unchanged(),
        }
    }

    /// The serving owner acknowledged `Activated` or `Released`: the host stops sending it,
    /// and the copies on the network are lost.
    const fn acknowledge(self, activated: bool) -> EpochStep {
        let instance = self.instance;
        if !self.serving {
            self.unchanged()
        } else if activated {
            let released = self.released_in_flight;
            self.with_host(instance, None, released)
        } else {
            let activated_copies = self.activated_in_flight;
            self.with_host(instance, activated_copies, None)
        }
    }

    /// Executes one transition of the system.
    #[must_use]
    pub const fn step(self, event: EpochEvent) -> EpochStep {
        match event {
            EpochEvent::Reassign { owner } => self.reassign(owner),
            EpochEvent::HostDown { shard, owner } => self.host_down(shard, owner),
            EpochEvent::HostReply { shard } => self.host_reply(shard),
            EpochEvent::RebuildDone { next_generation } => self.rebuild_done(next_generation),
            EpochEvent::Request { placement } => {
                self.deliver(DirectoryEvent::Request { placement })
            }
            EpochEvent::Migrate { to } => self.deliver(DirectoryEvent::Migrate { to }),
            EpochEvent::Deactivate => self.deliver(DirectoryEvent::Deactivate),
            EpochEvent::DeliverActivation => self.deliver_activation(),
            EpochEvent::HostActivated => self.host_activated(),
            EpochEvent::DeliverActivated => self.deliver_activated(),
            EpochEvent::DropActivated => self.acknowledge(true),
            EpochEvent::HostReleased => self.host_released(),
            EpochEvent::DeliverReleased => self.deliver_released(),
            EpochEvent::DropReleased => self.acknowledge(false),
        }
    }
}

impl Default for EpochSystem {
    fn default() -> Self {
        Self::new()
    }
}

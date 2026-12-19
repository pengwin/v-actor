use v_verified_core::directory::DirectoryEvent;

use super::{EpochInstance, EpochStep, EpochSystem};

impl EpochSystem {
    /// The instance finished its activation. A reporting host sends `Activated` to a serving
    /// owner and adds it to its answer for a rebuilding one; a host that has not answered sends
    /// it to the lame duck, if there is one.
    pub(super) const fn host_activated(self) -> EpochStep {
        match self.instance {
            Some(instance) if instance.exists => {
                let activated = if instance.reported && self.serving {
                    Some(instance.generation)
                } else {
                    self.activated_in_flight
                };
                let released = self.released_in_flight;
                let lame = if instance.reported {
                    self.lame
                } else {
                    Self::lame_hears_activated(self.lame, instance.generation)
                };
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
                    lame,
                )
            }
            _ => self.unchanged(),
        }
    }

    /// The instance ends. A reporting host sends `Released`, which reaches the owner once it
    /// serves; a host that has not answered the owner sends it to the lame duck, if there is
    /// one.
    pub(super) const fn host_released(self) -> EpochStep {
        match self.instance {
            Some(instance) if instance.exists => {
                let released = if instance.reported {
                    Some(instance.generation)
                } else {
                    self.released_in_flight
                };
                let activated = self.activated_in_flight;
                let lame = if instance.reported {
                    self.lame
                } else {
                    Self::lame_hears_released(self.lame, instance.generation)
                };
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
                    lame,
                )
            }
            _ => self.unchanged(),
        }
    }

    /// A copy of `Activated` reaches the serving owner; the others stay on the network.
    pub(super) const fn deliver_activated(self) -> EpochStep {
        match self.activated_in_flight {
            Some(generation) => self.deliver(DirectoryEvent::Activated { generation }),
            None => self.unchanged(),
        }
    }

    /// A copy of `Released` reaches the serving owner; the others stay on the network.
    pub(super) const fn deliver_released(self) -> EpochStep {
        match self.released_in_flight {
            Some(generation) => self.deliver(DirectoryEvent::Released { generation }),
            None => self.unchanged(),
        }
    }

    /// The serving owner acknowledged `Activated` or `Released`: the host stops sending it,
    /// and the copies on the network are lost.
    pub(super) const fn acknowledge(self, activated: bool) -> EpochStep {
        let instance = self.instance;
        if !self.serving {
            self.unchanged()
        } else if activated {
            let released = self.released_in_flight;
            self.with_host(instance, None, released, self.lame)
        } else {
            let activated_copies = self.activated_in_flight;
            self.with_host(instance, activated_copies, None, self.lame)
        }
    }
}

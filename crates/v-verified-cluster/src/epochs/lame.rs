use v_verified_core::directory::{DirectoryEffect, DirectoryEntry, DirectoryEvent};

use super::{EpochActivation, EpochInstance, EpochStep, EpochSystem, LameDuck};

impl EpochSystem {
    /// `lame` without the host messages on their way to it: a new instance was created, and
    /// the copies about the previous one are left out.
    pub(super) const fn lame_forgets(lame: Option<LameDuck>) -> Option<LameDuck> {
        match lame {
            Some(lame) => Some(LameDuck {
                epoch: lame.epoch,
                entry: lame.entry,
                activated_in_flight: None,
                released_in_flight: None,
            }),
            None => None,
        }
    }

    /// `lame` with copies of `Activated` for `generation` on their way to it.
    pub(super) const fn lame_hears_activated(
        lame: Option<LameDuck>,
        generation: u64,
    ) -> Option<LameDuck> {
        match lame {
            Some(lame) => Some(LameDuck {
                epoch: lame.epoch,
                entry: lame.entry,
                activated_in_flight: Some(generation),
                released_in_flight: lame.released_in_flight,
            }),
            None => None,
        }
    }

    /// `lame` with copies of `Released` for `generation` on their way to it.
    pub(super) const fn lame_hears_released(
        lame: Option<LameDuck>,
        generation: u64,
    ) -> Option<LameDuck> {
        match lame {
            Some(lame) => Some(LameDuck {
                epoch: lame.epoch,
                entry: lame.entry,
                activated_in_flight: lame.activated_in_flight,
                released_in_flight: Some(generation),
            }),
            None => None,
        }
    }

    /// The system with another lame duck, latest instance and activation.
    const fn with_lame(
        self,
        lame: Option<LameDuck>,
        instance: Option<EpochInstance>,
        activation: Option<EpochActivation>,
        misrouted: bool,
    ) -> Self {
        Self {
            epoch: self.epoch,
            owner: self.owner,
            serving: self.serving,
            entry: self.entry,
            instance,
            activation,
            activated_in_flight: self.activated_in_flight,
            released_in_flight: self.released_in_flight,
            doubled: self.doubled,
            misrouted,
            lame,
        }
    }

    /// Executes `effect` of the lame duck `lame`, whose entry is now `entry`, the way the
    /// network and the hosts do. Its `Activate` carries its own epoch, so a host that answered
    /// the current owner refuses it.
    const fn lame_execute(
        self,
        lame: LameDuck,
        entry: DirectoryEntry,
        effect: DirectoryEffect,
    ) -> Self {
        let next = Some(LameDuck {
            epoch: lame.epoch,
            entry,
            activated_in_flight: lame.activated_in_flight,
            released_in_flight: lame.released_in_flight,
        });
        match effect {
            DirectoryEffect::Activate { shard, generation } => {
                let activation = Some(EpochActivation {
                    shard,
                    generation,
                    epoch: lame.epoch,
                    delivered: false,
                    fenced: false,
                });
                self.with_lame(next, self.instance, activation, self.misrouted)
            }
            DirectoryEffect::Route { shard, generation }
            | DirectoryEffect::WakeWaiters { shard, generation } => {
                let misrouted = self.misrouted || self.misses_instance(shard, generation);
                self.with_lame(next, self.instance, self.activation, misrouted)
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
                self.with_lame(next, instance, self.activation, misrouted)
            }
            DirectoryEffect::None
            | DirectoryEffect::Wait
            | DirectoryEffect::FailWaiters
            | DirectoryEffect::RetryWaiters => {
                self.with_lame(next, self.instance, self.activation, self.misrouted)
            }
        }
    }

    /// Steps the entry of the lame duck with `event` and executes what it decides. Without a
    /// lame duck, or once the current owner serves, nothing happens.
    pub(super) const fn lame_deliver(self, event: DirectoryEvent) -> EpochStep {
        match self.lame {
            Some(lame) if !self.serving => {
                let step = lame.entry.step(event);
                EpochStep {
                    system: self.lame_execute(lame, step.entry, step.effect),
                    effect: Some(step.effect),
                }
            }
            _ => self.unchanged(),
        }
    }

    /// A copy of `Activated` reaches the lame duck; the others stay on the network.
    pub(super) const fn lame_deliver_activated(self) -> EpochStep {
        match self.lame {
            Some(LameDuck {
                epoch: _,
                entry: _,
                activated_in_flight: Some(generation),
                released_in_flight: _,
            }) => self.lame_deliver(DirectoryEvent::Activated { generation }),
            _ => self.unchanged(),
        }
    }

    /// A copy of `Released` reaches the lame duck; the others stay on the network.
    pub(super) const fn lame_deliver_released(self) -> EpochStep {
        match self.lame {
            Some(LameDuck {
                epoch: _,
                entry: _,
                activated_in_flight: _,
                released_in_flight: Some(generation),
            }) => self.lame_deliver(DirectoryEvent::Released { generation }),
            _ => self.unchanged(),
        }
    }

    /// The lame duck applied the current epoch and stops serving.
    pub(super) const fn lame_applies(self) -> EpochStep {
        let instance = self.instance;
        let activation = self.activation;
        let misrouted = self.misrouted;
        EpochStep {
            system: self.with_lame(None, instance, activation, misrouted),
            effect: None,
        }
    }
}

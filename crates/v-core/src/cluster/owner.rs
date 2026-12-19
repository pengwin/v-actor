use event_listener::{Event, EventListener};
use parking_lot::Mutex;
use v_verified_core::directory::{DirectoryEffect, DirectoryEntry, DirectoryEvent, DirectoryState};

/// What the caller that stepped an owned entry does next. A shard is the index of a node in
/// the configuration of the owner.
pub enum Next {
    /// Use the instance `generation` on `shard`.
    Route { shard: u32, generation: u64 },
    /// Send `Activate` for `generation` to `shard`, and report the answer. Every caller that
    /// waits for the activation sends a copy; the host creates the instance only once.
    Activate { shard: u32, generation: u64 },
    /// Send `Stop` for `generation` to `shard`.
    Stop { shard: u32, generation: u64 },
    /// Ask `shard` to answer once the instance `generation` is gone, and report it.
    AwaitRelease { shard: u32, generation: u64 },
    /// Wait for the entry to change.
    AwaitChange(EventListener),
    /// The entry was dropped for a new epoch: the caller asks the owner again.
    Retired,
    /// Nothing to do.
    Idle,
}

/// The directory entry of one id on its owner node.
///
/// The owner knows of the instance only what the entry knows: its node and generation.
/// Whoever steps the entry executes its effect, and a caller that has to wait asks the host
/// itself and reports the answer. An answer names the generation it is about, so a late or
/// repeated one changes nothing. An entry belongs to one epoch of the membership: a new epoch
/// retires it, and the owner rebuilds a new one.
pub struct OwnerEntry {
    epoch: u64,
    machine: Mutex<Machine>,
    changed: Event,
}

struct Machine {
    entry: DirectoryEntry,
    retired: bool,
}

impl OwnerEntry {
    /// An entry of `epoch` that starts from `entry`.
    pub fn new(epoch: u64, entry: DirectoryEntry) -> Self {
        Self {
            epoch,
            machine: Mutex::new(Machine {
                entry,
                retired: false,
            }),
            changed: Event::new(),
        }
    }

    /// An entry of `epoch` without an instance. Its first generation is `epoch << 32`, above
    /// every generation of an earlier epoch while an owner uses fewer than 2^32 per epoch.
    pub fn absent(epoch: u64) -> Self {
        Self::new(
            epoch,
            DirectoryEntry {
                state: DirectoryState::Absent,
                next_generation: epoch << 32,
            },
        )
    }

    /// An entry of `epoch` rebuilt from the instance `generation` a host reported on
    /// `shard`: active once it finished its activation, else activating. The next instance
    /// gets the generation after it.
    pub fn rebuilt(epoch: u64, shard: u32, generation: u64, activated: bool) -> Self {
        let state = if activated {
            DirectoryState::Active { shard, generation }
        } else {
            DirectoryState::Activating { shard, generation }
        };
        Self::new(
            epoch,
            DirectoryEntry {
                state,
                next_generation: generation.wrapping_add(1),
            },
        )
    }

    /// The epoch of the entry: the owner sends it with what it asks of the hosts.
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Drops the entry for a new epoch: every caller it parks asks the owner again.
    pub fn retire(&self) {
        self.machine.lock().retired = true;
        self.changed.notify(usize::MAX);
    }

    /// The shard of the instance `generation`, when the entry tracks it as activated: active,
    /// or stopping.
    pub fn activated(&self, generation: u64) -> Option<u32> {
        let state = self.machine.lock().entry.state;
        match state {
            DirectoryState::Active {
                shard,
                generation: current,
            }
            | DirectoryState::Migrating {
                from: shard,
                to: _,
                generation: current,
            }
            | DirectoryState::Deactivating {
                shard,
                generation: current,
            } if current == generation => Some(shard),
            _ => None,
        }
    }

    /// What a caller does to see an instance that starts or stops through, without asking
    /// for anything.
    pub fn progress(&self) -> Next {
        let machine = self.machine.lock();
        if machine.retired {
            return Next::Retired;
        }
        match machine.entry.state {
            DirectoryState::Absent
            | DirectoryState::Active {
                shard: _,
                generation: _,
            } => Next::Idle,
            state => self.wait(state),
        }
    }

    /// Steps the entry with `event`.
    pub fn step(&self, event: DirectoryEvent) -> Next {
        self.step_with_effect(event).0
    }

    /// Reports that the instance `generation` is gone. Returns what to do next, and whether
    /// this ended its activation: the entry was activating that generation.
    pub fn released(&self, generation: u64) -> (Next, bool) {
        let (next, effect) = self.step_with_effect(DirectoryEvent::Released { generation });
        (next, matches!(effect, DirectoryEffect::FailWaiters))
    }

    fn step_with_effect(&self, event: DirectoryEvent) -> (Next, DirectoryEffect) {
        let mut machine = self.machine.lock();
        if machine.retired {
            return (Next::Retired, DirectoryEffect::None);
        }
        let step = machine.entry.step(event);
        machine.entry = step.entry;
        // A parked caller listens before the lock is released, so it sees every later change.
        let next = match step.effect {
            DirectoryEffect::Activate { shard, generation } => Next::Activate { shard, generation },
            DirectoryEffect::Route { shard, generation } => Next::Route { shard, generation },
            DirectoryEffect::Stop { shard, generation } => Next::Stop { shard, generation },
            DirectoryEffect::Wait => self.wait(machine.entry.state),
            DirectoryEffect::WakeWaiters {
                shard: _,
                generation: _,
            }
            | DirectoryEffect::FailWaiters
            | DirectoryEffect::RetryWaiters => {
                self.changed.notify(usize::MAX);
                Next::Idle
            }
            DirectoryEffect::None => Next::Idle,
        };
        drop(machine);
        (next, step.effect)
    }

    /// What a caller the entry parks does: it asks the host about the instance it waits on.
    fn wait(&self, state: DirectoryState) -> Next {
        match state {
            DirectoryState::Activating { shard, generation } => {
                Next::Activate { shard, generation }
            }
            DirectoryState::Migrating {
                from: shard,
                to: _,
                generation,
            }
            | DirectoryState::Deactivating { shard, generation } => {
                Next::AwaitRelease { shard, generation }
            }
            DirectoryState::Absent
            | DirectoryState::Active {
                shard: _,
                generation: _,
            } => Next::AwaitChange(self.changed.listen()),
        }
    }
}

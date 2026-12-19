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
    /// Nothing to do.
    Idle,
}

/// The directory entry of one id on its owner node.
///
/// The owner knows of the instance only what the entry knows: its node and generation.
/// Whoever steps the entry executes its effect, and a caller that has to wait asks the host
/// itself and reports the answer. An answer names the generation it is about, so a late or
/// repeated one changes nothing.
pub struct OwnerEntry {
    machine: Mutex<DirectoryEntry>,
    changed: Event,
}

impl OwnerEntry {
    pub fn new() -> Self {
        Self {
            machine: Mutex::new(DirectoryEntry::new()),
            changed: Event::new(),
        }
    }

    /// The shard of the instance `generation`, when the entry tracks it as activated: active,
    /// or stopping.
    pub fn activated(&self, generation: u64) -> Option<u32> {
        let state = self.machine.lock().state;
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
        match machine.state {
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
        let step = machine.step(event);
        *machine = step.entry;
        // A parked caller listens before the lock is released, so it sees every later change.
        let next = match step.effect {
            DirectoryEffect::Activate { shard, generation } => Next::Activate { shard, generation },
            DirectoryEffect::Route { shard, generation } => Next::Route { shard, generation },
            DirectoryEffect::Stop { shard, generation } => Next::Stop { shard, generation },
            DirectoryEffect::Wait => self.wait(machine.state),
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

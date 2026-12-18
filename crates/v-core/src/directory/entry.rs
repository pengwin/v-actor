use std::sync::Arc;

use event_listener::{Event, EventListener};
use parking_lot::Mutex;
use v_verified_core::directory::{DirectoryEffect, DirectoryEntry, DirectoryEvent, DirectoryState};

use crate::{
    actor_task::{ActorSpawnContext, ActorTaskHandle},
    context::ActorRef,
    virtual_actor::VirtualActor,
};

/// The instance the entry tracks.
pub struct Hosted<A: VirtualActor> {
    pub generation: u64,
    pub handle: Arc<ActorTaskHandle<A>>,
}

/// What the caller that stepped the entry does next.
pub enum Next<A: VirtualActor> {
    /// Use the instance `generation` on `shard`.
    Route {
        shard: u32,
        generation: u64,
        actor_ref: ActorRef<A>,
    },
    /// Start the prepared instance `generation` on `shard`.
    Start(Start<A>),
    /// Wait until the instance `generation` has started or is gone.
    AwaitStart {
        generation: u64,
        actor_ref: ActorRef<A>,
    },
    /// Wait until the instance `generation` is gone.
    AwaitRelease {
        generation: u64,
        actor_ref: ActorRef<A>,
    },
    /// Wait for the entry to change.
    AwaitChange(EventListener),
    /// Nothing to do.
    Idle,
}

/// A prepared instance the caller starts.
pub struct Start<A: VirtualActor> {
    pub shard: u32,
    pub generation: u64,
    pub handle: Arc<ActorTaskHandle<A>>,
    pub spawn_ctx: ActorSpawnContext<A>,
}

/// The directory entry of one id and the instance it tracks.
///
/// Whoever steps the entry executes its effect: the caller that gets `Activate` starts the
/// instance, and a caller that has to wait observes the instance itself and reports what
/// happened to it. A report names the generation it is about, so a late or repeated one
/// changes nothing.
pub struct Entry<A: VirtualActor> {
    cell: Mutex<Cell<A>>,
    changed: Event,
}

struct Cell<A: VirtualActor> {
    machine: DirectoryEntry,
    hosted: Option<Hosted<A>>,
}

impl<A: VirtualActor> Entry<A> {
    pub fn new() -> Self {
        Self {
            cell: Mutex::new(Cell {
                machine: DirectoryEntry::new(),
                hosted: None,
            }),
            changed: Event::new(),
        }
    }

    /// Where the instance runs, while it is active.
    pub fn active_shard(&self) -> Option<u32> {
        let state = self.cell.lock().machine.state;
        match state {
            DirectoryState::Active {
                shard,
                generation: _,
            } => Some(shard),
            _ => None,
        }
    }

    /// What a caller does to see an instance that starts or stops through, without asking
    /// for anything.
    pub fn progress(&self) -> Next<A> {
        let cell = self.cell.lock();
        match cell.machine.state {
            DirectoryState::Absent
            | DirectoryState::Active {
                shard: _,
                generation: _,
            } => Next::Idle,
            _ => cell.wait(&self.changed),
        }
    }

    /// Steps the entry with `event`. `prepare` creates the instance when the entry decides to
    /// start one; it runs under the lock of the entry, so the instance is tracked before
    /// anybody else looks at the entry.
    pub fn step<P>(&self, event: DirectoryEvent, prepare: P) -> Next<A>
    where
        P: FnOnce(u32) -> (ActorTaskHandle<A>, ActorSpawnContext<A>),
    {
        let mut cell = self.cell.lock();
        let step = cell.machine.step(event);
        cell.machine = step.entry;
        let next = match step.effect {
            DirectoryEffect::Activate { shard, generation } => {
                let (handle, spawn_ctx) = prepare(shard);
                let handle = Arc::new(handle);
                cell.hosted = Some(Hosted {
                    generation,
                    handle: Arc::clone(&handle),
                });
                Next::Start(Start {
                    shard,
                    generation,
                    handle,
                    spawn_ctx,
                })
            }
            DirectoryEffect::Route { shard, generation } => cell.route(shard, generation),
            DirectoryEffect::Wait => cell.wait(&self.changed),
            DirectoryEffect::Stop {
                shard: _,
                generation,
            } => {
                if let Some(hosted) = cell.hosted.as_ref().filter(|h| h.generation == generation) {
                    hosted.handle.actor_ref().graceful_shutdown();
                }
                Next::Idle
            }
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
        if matches!(cell.machine.state, DirectoryState::Absent) {
            cell.hosted = None;
        }
        drop(cell);
        next
    }
}

impl<A: VirtualActor> Cell<A> {
    fn hosted_ref(&self, generation: u64) -> Option<ActorRef<A>> {
        self.hosted
            .as_ref()
            .filter(|hosted| hosted.generation == generation)
            .map(|hosted| hosted.handle.actor_ref().clone())
    }

    fn route(&self, shard: u32, generation: u64) -> Next<A> {
        self.hosted_ref(generation)
            .map_or(Next::Idle, |actor_ref| Next::Route {
                shard,
                generation,
                actor_ref,
            })
    }

    /// What a caller the entry parks waits for: the instance it waits on is tracked, so the
    /// caller watches it and reports what happens to it.
    fn wait(&self, changed: &Event) -> Next<A> {
        let (generation, starting) = match self.machine.state {
            DirectoryState::Activating {
                shard: _,
                generation,
            } => (generation, true),
            DirectoryState::Migrating {
                from: _,
                to: _,
                generation,
            }
            | DirectoryState::Deactivating {
                shard: _,
                generation,
            } => (generation, false),
            DirectoryState::Absent
            | DirectoryState::Active {
                shard: _,
                generation: _,
            } => return Next::AwaitChange(changed.listen()),
        };
        match self.hosted_ref(generation) {
            Some(actor_ref) if starting => Next::AwaitStart {
                generation,
                actor_ref,
            },
            Some(actor_ref) => Next::AwaitRelease {
                generation,
                actor_ref,
            },
            None => Next::AwaitChange(changed.listen()),
        }
    }
}

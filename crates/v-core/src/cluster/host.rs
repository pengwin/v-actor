use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::{Arc, OnceLock, Weak},
};

use parking_lot::{Mutex, RwLock};

use crate::{
    actor_task::{ActorSpawnContext, ActorTaskHandle, SpawnContextFactory},
    context::{ActorLifecycleState, ActorRef, MessageContext, RequestContext},
    executor::{ExecutorName, ExecutorRef},
    mailbox::MailboxSenderError,
    message::{FromMessage, Message},
    runtime::RuntimeRef,
    utils::Promise,
    virtual_actor::{MessageSendError, VirtualActor},
};

use super::{DirectoryReply, HostedReply, Lease};

/// The barrier of a host that has not applied a membership yet: it refuses every owner.
const CLOSED: u64 = u64::MAX;

/// An instance a host runs, as it reports it to a rebuilding owner.
pub struct Report<Id> {
    pub id: Id,
    pub generation: u64,
    pub activated: bool,
}

/// The instances of one actor type that this node hosts, at most one per id.
///
/// A host creates an instance only for a generation of the id it has not seen: every later
/// copy of the same `Activate`, and a late copy of an earlier one, creates nothing and is
/// answered with what became of that generation. Its barrier is the epoch of the latest
/// rebuild it answered: it refuses `Activate`, `Stop` and `Watch` of owners of earlier epochs.
/// Admitting an instance holds the barrier for reading, and a rebuild raises it and reports
/// the instances under the write lock, so every instance created for an earlier epoch is in
/// the report and none is created after it.
pub struct Host<A: VirtualActor> {
    shards: Box<[ExecutorName]>,
    factory: Box<dyn SpawnContextFactory<A>>,
    runtime_ref: RuntimeRef,
    slots: scc::HashMap<A::Id, Arc<Slot<A>>>,
    lease: OnceLock<Lease>,
    barrier: RwLock<u64>,
}

/// What a host knows of one id: the latest generation it saw, and the instance of it.
struct Slot<A: VirtualActor> {
    cell: Mutex<SlotCell<A>>,
}

struct SlotCell<A: VirtualActor> {
    seen: Option<u64>,
    instance: Option<(u64, Arc<ActorTaskHandle<A>>)>,
}

/// What an `Activate` finds in a slot.
enum Admission<A: VirtualActor> {
    /// A generation not seen before: the caller starts this instance.
    Create(Arc<ActorTaskHandle<A>>, ActorSpawnContext<A>),
    /// The instance of the generation was created by an earlier copy.
    Existing(ActorRef<A>),
    /// The node is fenced and created the instance of the generation earlier: it is ending.
    Ending(ActorRef<A>),
    /// The generation is older than the latest one, so its instance is gone.
    Gone,
}

impl<A: VirtualActor> Host<A> {
    pub fn new(
        shards: Box<[ExecutorName]>,
        factory: Box<dyn SpawnContextFactory<A>>,
        runtime_ref: RuntimeRef,
    ) -> Self {
        Self {
            shards,
            factory,
            runtime_ref,
            slots: scc::HashMap::new(),
            lease: OnceLock::new(),
            barrier: RwLock::new(0),
        }
    }

    /// Makes the host act only while `lease` is held, and stop every instance when the node
    /// fences itself. Returns `false` when it follows a lease already.
    pub fn follow(host: &Arc<Self>, lease: Lease) -> bool
    where
        A: 'static,
    {
        let weak: Weak<Self> = Arc::downgrade(host);
        lease.on_fence(Box::new(move || {
            if let Some(host) = weak.upgrade() {
                host.stop_all();
            }
        }));
        let weak: Weak<Self> = Arc::downgrade(host);
        lease.on_drain(Box::new(move || {
            let instances = weak
                .upgrade()
                .map_or_else(Vec::new, |host| host.instances());
            Box::pin(async move {
                for actor_ref in instances {
                    actor_ref.wait_for_finish().await;
                }
            })
        }));
        host.lease.set(lease).is_ok()
    }

    /// Whether the node may act: it follows no lease, or holds the one it follows.
    pub fn acting(&self) -> bool {
        self.lease.get().is_none_or(Lease::is_held)
    }

    /// The latest instance of every id.
    fn instances(&self) -> Vec<ActorRef<A>> {
        let mut instances = Vec::new();
        self.slots.iter_sync(|_, slot| {
            instances.extend(slot.current());
            true
        });
        instances
    }

    /// Asks every instance to stop once it handled what it accepted.
    pub fn stop_all(&self) {
        let instances = self.instances();
        for actor_ref in &instances {
            actor_ref.graceful_shutdown();
        }
        tracing::info!(
            stopped = instances.len(),
            "fenced: stopping hosted instances"
        );
    }

    /// Refuses every owner until the node applied a membership: [`Host::raise`] or a rebuild
    /// opens the host again.
    pub fn close(&self) {
        *self.barrier.write() = CLOSED;
    }

    /// Refuses owners of epochs earlier than `epoch` from now on.
    pub fn raise(&self, epoch: u64) {
        let mut barrier = self.barrier.write();
        if *barrier == CLOSED || epoch > *barrier {
            *barrier = epoch;
        }
    }

    /// Answers the rebuild of an owner of `epoch`: raises the barrier to `epoch` and reports
    /// every instance that still exists. Returns the barrier instead when a later rebuild was
    /// answered already.
    pub fn rebuild(&self, epoch: u64) -> Result<Vec<Report<A::Id>>, u64> {
        let mut barrier = self.barrier.write();
        if *barrier != CLOSED && epoch < *barrier {
            return Err(*barrier);
        }
        *barrier = epoch;
        let mut reports = Vec::new();
        self.slots.iter_sync(|id, slot| {
            if let Some((generation, actor_ref)) = slot.latest() {
                let state = actor_ref.lifecycle_state();
                if !state.is_released() {
                    reports.push(Report {
                        id: id.clone(),
                        generation,
                        activated: state != ActorLifecycleState::Starting,
                    });
                }
            }
            true
        });
        drop(barrier);
        Ok(reports)
    }

    /// The barrier when `epoch` is below it.
    fn stale(&self, epoch: u64) -> Option<DirectoryReply> {
        let barrier = *self.barrier.read();
        (epoch < barrier).then_some(DirectoryReply::StaleEpoch { barrier })
    }

    /// Carries out `Activate` for `generation`: creates and starts the instance for a new
    /// generation, and answers once the instance started or is gone.
    pub async fn activate(&self, id: &A::Id, generation: u64, epoch: u64) -> DirectoryReply {
        let slot = self.slot(id);
        let admission = match self.admit(&slot, id, generation, epoch) {
            Ok(admission) => admission,
            Err(barrier) => return DirectoryReply::StaleEpoch { barrier },
        };
        match admission {
            Admission::Create(handle, spawn_ctx) => {
                self.start(id, generation, &handle, spawn_ctx).await
            }
            Admission::Existing(actor_ref) => {
                if actor_ref.wait_for_start().await {
                    DirectoryReply::Activated { generation }
                } else {
                    actor_ref.wait_for_finish().await;
                    DirectoryReply::Released { generation }
                }
            }
            Admission::Ending(actor_ref) => {
                actor_ref.wait_for_finish().await;
                DirectoryReply::Released { generation }
            }
            Admission::Gone => DirectoryReply::Released { generation },
        }
    }

    /// Admits `Activate` for `generation` from an owner of `epoch` into `slot`, or returns the
    /// barrier that refuses it.
    // The barrier stays read-locked while the slot admits the instance: a rebuild raises it
    // under the write lock and reports the slots, so it sees every instance admitted for an
    // earlier epoch, and none is admitted for one after it.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "the barrier guard must cover the admission"
    )]
    fn admit(
        &self,
        slot: &Slot<A>,
        id: &A::Id,
        generation: u64,
        epoch: u64,
    ) -> Result<Admission<A>, u64> {
        let barrier = self.barrier.read();
        if epoch < *barrier {
            return Err(*barrier);
        }
        let admission = if self.acting() {
            slot.admit(generation, || {
                ExecutorRef::prepare(
                    id,
                    &self.factory,
                    &RequestContext::default(),
                    &self.runtime_ref,
                )
            })
        } else {
            // A fenced node creates nothing: the generation counts as seen and gone, so a
            // later copy of the `Activate` creates nothing either.
            slot.refuse(generation)
                .map_or(Admission::Gone, Admission::Ending)
        };
        drop(barrier);
        Ok(admission)
    }

    /// Carries out `Stop` for `generation`: asks the instance to stop once it handled what
    /// it accepted.
    pub fn stop(&self, id: &A::Id, generation: u64, epoch: u64) -> DirectoryReply {
        if let Some(stale) = self.stale(epoch) {
            return stale;
        }
        if let Some(actor_ref) = self.instance(id, generation) {
            actor_ref.graceful_shutdown();
        }
        DirectoryReply::Done
    }

    /// Carries out `Watch` for `generation`: answers once its instance no longer exists.
    pub async fn watch(&self, id: &A::Id, generation: u64, epoch: u64) -> DirectoryReply {
        if let Some(stale) = self.stale(epoch) {
            return stale;
        }
        let slot = self.slot(id);
        let (seen, instance) = slot.lookup(generation);
        match instance {
            Some(actor_ref) => {
                actor_ref.wait_for_finish().await;
                DirectoryReply::Released { generation }
            }
            None if seen => DirectoryReply::Released { generation },
            None => DirectoryReply::Failed {
                reason: format!("generation {generation} was never activated here"),
            },
        }
    }

    /// The instance `generation` of `id`, while this node hosts it.
    pub fn instance(&self, id: &A::Id, generation: u64) -> Option<ActorRef<A>> {
        self.slots
            .read_sync(id, |_, slot| slot.lookup(generation).1)
            .flatten()
    }

    /// Puts `message` into the mailbox of the instance `generation` of `id` and, when
    /// `wait_reply` is set, waits for its reply. A message the instance does not take because
    /// it is gone or stopping bounces back to the sender.
    pub async fn deliver<M>(
        &self,
        id: &A::Id,
        generation: u64,
        message: M,
        wait_reply: bool,
    ) -> HostedReply<Option<M::Result>>
    where
        M: Message,
        A::Envelope: FromMessage<M>,
    {
        // A fenced node hands no message to an instance: the sender asks the owner again.
        let Some(actor_ref) = self.instance(id, generation).filter(|_| self.acting()) else {
            return HostedReply::Bounced;
        };
        let context: MessageContext<M> = message.into();
        if !wait_reply {
            return match actor_ref.send((context, None)).await {
                Ok(()) => HostedReply::Handled(None),
                Err(err) => Self::refused(&err.error),
            };
        }
        let (tx, rx) = Promise::new();
        if let Err(err) = actor_ref.send((context, Some(tx.into()))).await {
            return Self::refused(&err.error);
        }
        match rx.wait().await {
            Ok(Ok(result)) => HostedReply::Handled(Some(result)),
            Ok(Err(err)) => HostedReply::Processing(err),
            Err(err) => HostedReply::Failed(err.to_string()),
        }
    }

    fn refused<R>(error: &MessageSendError) -> HostedReply<R> {
        if matches!(
            error,
            MessageSendError::MailboxSendError(
                MailboxSenderError::ActorStopped(_) | MailboxSenderError::SenderError(_)
            )
        ) {
            HostedReply::Bounced
        } else {
            HostedReply::Failed(error.to_string())
        }
    }

    /// Starts a prepared instance on its local shard. An instance that fails to start is
    /// stopped, and reported gone only once it is.
    async fn start(
        &self,
        id: &A::Id,
        generation: u64,
        handle: &ActorTaskHandle<A>,
        spawn_ctx: ActorSpawnContext<A>,
    ) -> DirectoryReply {
        let request_ctx = RequestContext::default();
        let name = self.shard(id);
        let started = match self.runtime_ref.get_executor(name, &request_ctx).await {
            Ok(executor) => executor
                .start(handle, spawn_ctx, &request_ctx, &self.runtime_ref)
                .await
                .map_err(|err| err.to_string()),
            Err(err) => {
                drop(spawn_ctx);
                Err(err.to_string())
            }
        };
        match started {
            Ok(()) => DirectoryReply::Activated { generation },
            Err(reason) => {
                tracing::warn!(%reason, generation, "activation failed");
                let actor_ref = handle.actor_ref().clone();
                actor_ref.stop();
                actor_ref.wait_for_finish().await;
                DirectoryReply::Released { generation }
            }
        }
    }

    /// The local shard of `id`, picked by its hash.
    fn shard(&self, id: &A::Id) -> &ExecutorName {
        let mut hasher = DefaultHasher::new();
        id.hash(&mut hasher);
        let shards = self.shards.len() as u64;
        let index = usize::try_from(hasher.finish() % shards).unwrap_or(0);
        &self.shards[index]
    }

    fn slot(&self, id: &A::Id) -> Arc<Slot<A>> {
        if let Some(slot) = self.slots.read_sync(id, |_, slot| Arc::clone(slot)) {
            return slot;
        }
        Arc::clone(
            self.slots
                .entry_sync(id.clone())
                .or_insert_with(|| {
                    Arc::new(Slot {
                        cell: Mutex::new(SlotCell {
                            seen: None,
                            instance: None,
                        }),
                    })
                })
                .get(),
        )
    }
}

impl<A: VirtualActor> Slot<A> {
    /// Records `generation` and creates its instance with `prepare` if it was not seen;
    /// `prepare` runs under the lock, so the instance is tracked before anybody else looks.
    fn admit<P>(&self, generation: u64, prepare: P) -> Admission<A>
    where
        P: FnOnce() -> (ActorTaskHandle<A>, ActorSpawnContext<A>),
    {
        let mut cell = self.cell.lock();
        if cell.seen.is_none_or(|seen| generation > seen) {
            let (handle, spawn_ctx) = prepare();
            let handle = Arc::new(handle);
            cell.seen = Some(generation);
            cell.instance = Some((generation, Arc::clone(&handle)));
            return Admission::Create(handle, spawn_ctx);
        }
        match &cell.instance {
            Some((current, handle)) if *current == generation => {
                Admission::Existing(handle.actor_ref().clone())
            }
            _ => Admission::Gone,
        }
    }

    /// Records `generation` as seen without creating an instance; returns the instance of
    /// `generation` if an earlier copy created it.
    fn refuse(&self, generation: u64) -> Option<ActorRef<A>> {
        let mut cell = self.cell.lock();
        if cell.seen.is_none_or(|seen| generation > seen) {
            cell.seen = Some(generation);
        }
        cell.instance
            .as_ref()
            .filter(|(current, _)| *current == generation)
            .map(|(_, handle)| handle.actor_ref().clone())
    }

    /// The latest instance with its generation, if this node still has it.
    fn latest(&self) -> Option<(u64, ActorRef<A>)> {
        self.cell
            .lock()
            .instance
            .as_ref()
            .map(|(generation, handle)| (*generation, handle.actor_ref().clone()))
    }

    /// The latest instance, if this node still has it.
    fn current(&self) -> Option<ActorRef<A>> {
        self.cell
            .lock()
            .instance
            .as_ref()
            .map(|(_, handle)| handle.actor_ref().clone())
    }

    /// Whether `generation` was seen, and its instance if this node still has it.
    fn lookup(&self, generation: u64) -> (bool, Option<ActorRef<A>>) {
        let cell = self.cell.lock();
        let seen = cell.seen.is_some_and(|seen| generation <= seen);
        let instance = cell
            .instance
            .as_ref()
            .filter(|(current, _)| *current == generation)
            .map(|(_, handle)| handle.actor_ref().clone());
        drop(cell);
        (seen, instance)
    }
}

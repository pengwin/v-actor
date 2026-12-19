use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::{Arc, OnceLock, Weak},
};

use parking_lot::Mutex;

use crate::{
    actor_task::{ActorSpawnContext, ActorTaskHandle, SpawnContextFactory},
    context::{ActorRef, MessageContext, RequestContext},
    executor::{ExecutorName, ExecutorRef},
    mailbox::MailboxSenderError,
    message::{FromMessage, Message},
    runtime::RuntimeRef,
    utils::Promise,
    virtual_actor::{MessageSendError, VirtualActor},
};

use super::{DirectoryReply, HostedReply, Lease};

/// The instances of one actor type that this node hosts, at most one per id.
///
/// A host creates an instance only for a generation of the id it has not seen: every later
/// copy of the same `Activate`, and a late copy of an earlier one, creates nothing and is
/// answered with what became of that generation.
pub struct Host<A: VirtualActor> {
    shards: Box<[ExecutorName]>,
    factory: Box<dyn SpawnContextFactory<A>>,
    runtime_ref: RuntimeRef,
    slots: scc::HashMap<A::Id, Arc<Slot<A>>>,
    lease: OnceLock<Lease>,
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
        host.lease.set(lease).is_ok()
    }

    /// Whether the node may act: it follows no lease, or holds the one it follows.
    pub fn acting(&self) -> bool {
        self.lease.get().is_none_or(Lease::is_held)
    }

    /// Asks every instance to stop once it handled what it accepted.
    pub fn stop_all(&self) {
        let mut stopped = 0_usize;
        self.slots.iter_sync(|_, slot| {
            if let Some(actor_ref) = slot.current() {
                actor_ref.graceful_shutdown();
                stopped += 1;
            }
            true
        });
        tracing::info!(stopped, "fenced: stopping hosted instances");
    }

    /// Carries out `Activate` for `generation`: creates and starts the instance for a new
    /// generation, and answers once the instance started or is gone.
    pub async fn activate(&self, id: &A::Id, generation: u64) -> DirectoryReply {
        let slot = self.slot(id);
        if !self.acting() {
            // A fenced node creates nothing: the generation counts as seen and gone, so a later
            // copy of the `Activate` creates nothing either.
            if let Some(actor_ref) = slot.refuse(generation) {
                actor_ref.wait_for_finish().await;
            }
            return DirectoryReply::Released { generation };
        }
        let admission = slot.admit(generation, || {
            ExecutorRef::prepare(
                id,
                &self.factory,
                &RequestContext::default(),
                &self.runtime_ref,
            )
        });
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
            Admission::Gone => DirectoryReply::Released { generation },
        }
    }

    /// Carries out `Stop` for `generation`: asks the instance to stop once it handled what
    /// it accepted.
    pub fn stop(&self, id: &A::Id, generation: u64) {
        if let Some(actor_ref) = self.instance(id, generation) {
            actor_ref.graceful_shutdown();
        }
    }

    /// Carries out `Watch` for `generation`: answers once its instance no longer exists.
    pub async fn watch(&self, id: &A::Id, generation: u64) -> DirectoryReply {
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
        let Some(actor_ref) = self.instance(id, generation) else {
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

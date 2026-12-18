use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

use v_verified_core::directory::DirectoryEvent;

use crate::{
    actor::{ActorEnvelope, ActorFactory, ActorRunnerParameters},
    actor_task::{SpawnContextBuilder, SpawnContextFactory},
    context::{ActorRef, RequestContext},
    executor::{ExecutorName, ExecutorRef},
    message::HandleBy,
    runtime::RuntimeRef,
    virtual_actor::VirtualActor,
};

use super::{
    DirectoryAddress, DirectoryError,
    entry::{Entry, Next, Start},
};

/// Where an instance runs: its shard and its generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    /// Shard of the instance.
    pub shard: u32,
    /// Generation of the instance; each instance of an id has a new one.
    pub generation: u64,
}

/// A directory of the actors of one type, placed on shards and moved between them.
///
/// Every shard is an executor of the runtime. A new instance goes to the shard the hash of
/// its id picks; [`ShardedDirectory::migrate`] moves it to another. Cloning gives another
/// handle to the same directory.
pub struct ShardedDirectory<A: VirtualActor> {
    shared: Arc<Shared<A>>,
}

struct Shared<A: VirtualActor> {
    shards: Box<[ExecutorName]>,
    factory: Box<dyn SpawnContextFactory<A>>,
    entries: scc::HashMap<A::Id, Arc<Entry<A>>>,
    runtime_ref: RuntimeRef,
}

impl<A: VirtualActor> Clone for ShardedDirectory<A> {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<A: VirtualActor> ShardedDirectory<A> {
    /// Creates a directory whose shards are the executors `shards` of the runtime, with
    /// instances made by the factory of `params`.
    ///
    /// # Errors
    ///
    /// Returns [`DirectoryError::NoShards`] without shards, or when there are more than
    /// `u32::MAX` of them.
    pub fn new<F>(
        runtime_ref: &RuntimeRef,
        shards: Vec<ExecutorName>,
        params: ActorRunnerParameters<F>,
    ) -> Result<Self, DirectoryError>
    where
        F: ActorFactory,
        F::Actor: crate::actor::Actor<VirtualActor = A>,
        ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
    {
        if shards.is_empty() || u32::try_from(shards.len()).is_err() {
            return Err(DirectoryError::NoShards);
        }
        Ok(Self {
            shared: Arc::new(Shared {
                shards: shards.into_boxed_slice(),
                factory: Box::new(SpawnContextBuilder::<F>::new(params)),
                entries: scc::HashMap::new(),
                runtime_ref: runtime_ref.clone(),
            }),
        })
    }

    /// Number of shards.
    #[must_use]
    pub fn shards(&self) -> u32 {
        u32::try_from(self.shared.shards.len()).unwrap_or(u32::MAX)
    }

    /// The shard a new instance of `id` goes to.
    #[must_use]
    pub fn home_shard(&self, id: &A::Id) -> u32 {
        let mut hasher = DefaultHasher::new();
        id.hash(&mut hasher);
        let shards = u64::from(self.shards());
        u32::try_from(hasher.finish() % shards).unwrap_or(0)
    }

    /// The shard of the instance of `id`, while it is active.
    #[must_use]
    pub fn active_shard(&self, id: &A::Id) -> Option<u32> {
        self.shared
            .entries
            .read_sync(id, |_, entry| entry.active_shard())
            .flatten()
    }

    /// An address that sends to `id` through this directory.
    #[must_use]
    pub fn address(&self, id: &A::Id) -> DirectoryAddress<A> {
        DirectoryAddress::new(id.clone(), self.clone())
    }

    /// The instance of `id`, started first when there is none.
    ///
    /// # Errors
    ///
    /// Returns an error when the instance cannot be started on its shard.
    pub async fn resolve(&self, id: &A::Id) -> Result<(Placement, ActorRef<A>), DirectoryError> {
        let entry = self.entry(id);
        let placement = self.home_shard(id);
        loop {
            let next = self.step(&entry, id, DirectoryEvent::Request { placement });
            if let Next::Route {
                shard,
                generation,
                actor_ref,
            } = next
            {
                return Ok((Placement { shard, generation }, actor_ref));
            }
            self.execute(&entry, id, next).await?;
        }
    }

    /// Moves the instance of `id` to shard `to`: stops it gracefully, waits until it handled
    /// what it accepted and is gone, and starts the next instance on `to`. Returns once the
    /// instance runs on `to`, or at once when `id` has no active instance on another shard.
    ///
    /// # Errors
    ///
    /// Returns an error for a shard out of range, or when the next instance cannot be started.
    pub async fn migrate(&self, id: &A::Id, to: u32) -> Result<(), DirectoryError> {
        if to >= self.shards() {
            return Err(DirectoryError::ShardOutOfRange {
                shard: to,
                shards: self.shards(),
            });
        }
        let entry = self.entry(id);
        let next = self.step(&entry, id, DirectoryEvent::Migrate { to });
        self.execute(&entry, id, next).await?;
        self.settle(&entry, id).await
    }

    /// Stops the instance of `id` gracefully and waits until it is gone.
    ///
    /// # Errors
    ///
    /// Returns an error when an instance the directory waited on could not be started.
    pub async fn deactivate(&self, id: &A::Id) -> Result<(), DirectoryError> {
        let entry = self.entry(id);
        let next = self.step(&entry, id, DirectoryEvent::Deactivate);
        self.execute(&entry, id, next).await?;
        self.settle(&entry, id).await
    }

    /// Reports that the instance `generation` of `id`, which `actor_ref` refers to, is gone,
    /// once it is.
    ///
    /// # Errors
    ///
    /// Returns an error when the entry starts the next instance and that fails.
    pub(super) async fn released(
        &self,
        id: &A::Id,
        generation: u64,
        actor_ref: &ActorRef<A>,
    ) -> Result<(), DirectoryError> {
        actor_ref.wait_for_finish().await;
        let entry = self.entry(id);
        let next = self.step(&entry, id, DirectoryEvent::Released { generation });
        self.execute(&entry, id, next).await
    }

    /// Drives the entry until nothing is in progress: an instance that starts or stops is
    /// watched until it ran or is gone.
    async fn settle(&self, entry: &Entry<A>, id: &A::Id) -> Result<(), DirectoryError> {
        loop {
            let next = entry.progress();
            if matches!(next, Next::Idle) {
                return Ok(());
            }
            self.execute(entry, id, next).await?;
        }
    }

    fn entry(&self, id: &A::Id) -> Arc<Entry<A>> {
        if let Some(entry) = self
            .shared
            .entries
            .read_sync(id, |_, entry| Arc::clone(entry))
        {
            return entry;
        }
        Arc::clone(
            self.shared
                .entries
                .entry_sync(id.clone())
                .or_insert_with(|| Arc::new(Entry::new()))
                .get(),
        )
    }

    fn step(&self, entry: &Entry<A>, id: &A::Id, event: DirectoryEvent) -> Next<A> {
        let shared = &self.shared;
        entry.step(event, |_| {
            crate::executor::ExecutorRef::prepare(
                id,
                &shared.factory,
                &RequestContext::default(),
                &shared.runtime_ref,
            )
        })
    }

    /// Executes what the entry decided, and reports what happened to the instance.
    async fn execute(
        &self,
        entry: &Entry<A>,
        id: &A::Id,
        next: Next<A>,
    ) -> Result<(), DirectoryError> {
        match next {
            Next::Route {
                shard: _,
                generation: _,
                actor_ref: _,
            }
            | Next::Idle => Ok(()),
            Next::Start(start) => self.start(entry, id, start).await,
            Next::AwaitStart {
                generation,
                actor_ref,
            } => {
                if actor_ref.wait_for_start().await {
                    self.step(entry, id, DirectoryEvent::Activated { generation });
                    Ok(())
                } else {
                    actor_ref.wait_for_finish().await;
                    let next = self.step(entry, id, DirectoryEvent::Released { generation });
                    Box::pin(self.execute(entry, id, next)).await
                }
            }
            Next::AwaitRelease {
                generation,
                actor_ref,
            } => {
                actor_ref.wait_for_finish().await;
                let next = self.step(entry, id, DirectoryEvent::Released { generation });
                Box::pin(self.execute(entry, id, next)).await
            }
            Next::AwaitChange(listener) => {
                listener.await;
                Ok(())
            }
        }
    }

    /// Starts a prepared instance on its shard. An instance that fails to start is stopped,
    /// and the entry learns it is gone only once it is.
    async fn start(
        &self,
        entry: &Entry<A>,
        id: &A::Id,
        start: Start<A>,
    ) -> Result<(), DirectoryError> {
        let Start {
            shard,
            generation,
            handle,
            spawn_ctx,
        } = start;
        let shared = &self.shared;
        let request_ctx = RequestContext::default();
        let started = match self.executor(shard, &request_ctx).await {
            Ok(executor) => executor
                .start(&handle, spawn_ctx, &request_ctx, &shared.runtime_ref)
                .await
                .map_err(DirectoryError::from),
            Err(err) => {
                drop(spawn_ctx);
                Err(err)
            }
        };
        match started {
            Ok(()) => {
                self.step(entry, id, DirectoryEvent::Activated { generation });
                Ok(())
            }
            Err(err) => {
                let actor_ref = handle.actor_ref().clone();
                actor_ref.stop();
                actor_ref.wait_for_finish().await;
                let next = self.step(entry, id, DirectoryEvent::Released { generation });
                Box::pin(self.execute(entry, id, next)).await?;
                Err(err)
            }
        }
    }

    async fn executor(
        &self,
        shard: u32,
        request_ctx: &RequestContext,
    ) -> Result<ExecutorRef, DirectoryError> {
        let shards = self.shards();
        let name = usize::try_from(shard)
            .ok()
            .and_then(|index| self.shared.shards.get(index))
            .ok_or(DirectoryError::ShardOutOfRange { shard, shards })?;
        Ok(self
            .shared
            .runtime_ref
            .get_executor(name, request_ctx)
            .await?)
    }
}

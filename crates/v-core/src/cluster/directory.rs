use std::{sync::Arc, time::Duration};

use v_async_runtime::AsyncRuntime;
use v_verified_core::directory::DirectoryEvent;

use crate::{
    DefaultRuntime,
    actor::{ActorEnvelope, ActorFactory, ActorRunnerParameters},
    actor_task::SpawnContextBuilder,
    context::ActorRef,
    executor::ExecutorName,
    message::{FromMessage, HandleBy, Message},
    runtime::RuntimeRef,
    virtual_actor::VirtualActor,
};

use super::{
    ClusterAddress, ClusterConfig, ClusterError, ClusterNode, Codec, DirectoryClient,
    DirectoryCommand, DirectoryReply, DirectoryRequest, HostedReply, Lease, MessageClient, NodeId,
    host::Host,
    owner::{Next, OwnerEntry},
};

/// First pause before a request that got no answer is sent again.
const RETRY_FIRST: Duration = Duration::from_millis(5);
/// Longest pause between two copies of a request.
const RETRY_MAX: Duration = Duration::from_millis(500);

/// Where an instance runs in the cluster: its host node and its generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterPlacement {
    /// The node that hosts the instance.
    pub node: NodeId,
    /// Generation of the instance; each instance of an id has a new one.
    pub generation: u64,
}

/// The directory of the actors of one type on one node of a static cluster.
///
/// Every node runs one for the type. As the owner of the ids that hash to it, it keeps their
/// directory entries, the state machine `v_verified_core::directory::DirectoryEntry`, and
/// places, moves and stops their instances on any node; as a host, it runs the instances the
/// owners ask for on its local shards. The two talk by the protocol of
/// `v_verified_core::cluster::RemoteSystem`, for which Lean proves that an id never has two
/// instances and nothing goes to an instance the entry does not track, however the network
/// delays, loses or repeats the messages. Requests to the local node take no network.
pub struct ClusterDirectory<A: VirtualActor> {
    shared: Arc<Shared<A>>,
}

struct Shared<A: VirtualActor> {
    config: Arc<ClusterConfig>,
    encode_id: fn(&A::Id) -> Result<Vec<u8>, ClusterError>,
    decode_id: fn(&[u8]) -> Result<A::Id, ClusterError>,
    client: Arc<dyn DirectoryClient>,
    owned: scc::HashMap<A::Id, Arc<OwnerEntry>>,
    host: Arc<Host<A>>,
}

impl<A: VirtualActor> Clone for ClusterDirectory<A> {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<A: VirtualActor> ClusterDirectory<A> {
    /// Creates the directory of this node, as `config` names it, whose instances run on the
    /// local executors `shards` and are made by the factory of `params`; `client` reaches the
    /// other nodes, and ids travel encoded by `codec`, the codec of the transport.
    ///
    /// # Errors
    ///
    /// Returns [`ClusterError::NoShards`] without local shards.
    pub fn new<F, K>(
        runtime_ref: &RuntimeRef,
        config: Arc<ClusterConfig>,
        client: Arc<dyn DirectoryClient>,
        shards: Vec<ExecutorName>,
        params: ActorRunnerParameters<F>,
        _codec: K,
    ) -> Result<Self, ClusterError>
    where
        K: Codec,
        F: ActorFactory,
        F::Actor: crate::actor::Actor<VirtualActor = A>,
        ActorEnvelope<F::Actor>: HandleBy<F::Actor>,
    {
        if shards.is_empty() {
            return Err(ClusterError::NoShards);
        }
        let host = Arc::new(Host::new(
            shards.into_boxed_slice(),
            Box::new(SpawnContextBuilder::<F>::new(params)),
            runtime_ref.clone(),
        ));
        Ok(Self {
            shared: Arc::new(Shared {
                config,
                encode_id: |id| K::encode(id),
                decode_id: |bytes| K::decode(bytes),
                client,
                owned: scc::HashMap::new(),
                host,
            }),
        })
    }

    /// Makes the directory act only while the node holds `lease`: without it, it refuses to
    /// own ids and to create instances, and when the node fences itself it stops every
    /// instance it hosts. A directory follows one lease; a second one is ignored.
    #[must_use]
    pub fn with_lease(self, lease: Lease) -> Self {
        if !Host::follow(&self.shared.host, lease) {
            tracing::warn!(actor = %A::name(), "the directory follows a lease already");
        }
        self
    }

    /// The configuration of the cluster.
    #[must_use]
    pub fn config(&self) -> &ClusterConfig {
        &self.shared.config
    }

    /// Where the instance of `id` runs, started first when there is none. A new instance goes
    /// to this node.
    ///
    /// # Errors
    ///
    /// Returns an error when the id cannot be serialized, or the owner cannot place the
    /// instance.
    pub async fn resolve(&self, id: &A::Id) -> Result<ClusterPlacement, ClusterError> {
        self.resolve_after(id, None).await
    }

    /// Like [`ClusterDirectory::resolve`], once the instance `stale`, which refused a message,
    /// is gone.
    pub(super) async fn resolve_after(
        &self,
        id: &A::Id,
        stale: Option<u64>,
    ) -> Result<ClusterPlacement, ClusterError> {
        let command = DirectoryCommand::Resolve {
            placement: self.config().local().clone(),
            stale,
        };
        match self.ask_owner(id, command).await? {
            DirectoryReply::Placement { node, generation } => {
                Ok(ClusterPlacement { node, generation })
            }
            other => Err(Self::unexpected(other)),
        }
    }

    /// Moves the instance of `id` to the node `to`, and returns once it runs there, or at once
    /// when `id` has no active instance on another node.
    ///
    /// # Errors
    ///
    /// Returns an error for an unknown node, or when the next instance cannot be started.
    pub async fn migrate(&self, id: &A::Id, to: &NodeId) -> Result<(), ClusterError> {
        let command = DirectoryCommand::Migrate { to: to.clone() };
        match self.ask_owner(id, command).await? {
            DirectoryReply::Done => Ok(()),
            other => Err(Self::unexpected(other)),
        }
    }

    /// Stops the instance of `id` gracefully and returns once it is gone.
    ///
    /// # Errors
    ///
    /// Returns an error when the owner cannot carry it out.
    pub async fn deactivate(&self, id: &A::Id) -> Result<(), ClusterError> {
        match self.ask_owner(id, DirectoryCommand::Deactivate).await? {
            DirectoryReply::Done => Ok(()),
            other => Err(Self::unexpected(other)),
        }
    }

    /// Decodes an id that came from another node.
    pub(super) fn decode_id(&self, bytes: &[u8]) -> Result<A::Id, ClusterError> {
        (self.shared.decode_id)(bytes)
    }

    /// The instance `generation` of `id`, while this node hosts it.
    #[must_use]
    pub fn hosted(&self, id: &A::Id, generation: u64) -> Option<ActorRef<A>> {
        self.shared.host.instance(id, generation)
    }

    /// Delivers `message` to the instance `generation` of `id` on this node, for a sender on
    /// any node.
    pub async fn deliver_hosted<M>(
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
        self.shared
            .host
            .deliver(id, generation, message, wait_reply)
            .await
    }

    /// An address that sends to `id` from this node; `client` reaches instances on other
    /// nodes.
    #[must_use]
    pub fn address<C: MessageClient>(&self, id: &A::Id, client: Arc<C>) -> ClusterAddress<A, C> {
        ClusterAddress::new(id.clone(), self.clone(), client)
    }

    /// Carries out a request of the protocol that reached this node.
    pub async fn handle(&self, id: A::Id, command: DirectoryCommand) -> DirectoryReply {
        let owner_command = matches!(
            command,
            DirectoryCommand::Resolve { .. }
                | DirectoryCommand::Migrate { .. }
                | DirectoryCommand::Deactivate
        );
        if owner_command && !self.shared.host.acting() {
            return DirectoryReply::Failed {
                reason: ClusterError::Fenced(self.config().local().clone()).to_string(),
            };
        }
        if owner_command && !self.owns(&id) {
            return DirectoryReply::Failed {
                reason: format!("{} does not own the id", self.config().local()),
            };
        }
        let host = &self.shared.host;
        let result = match command {
            DirectoryCommand::Resolve { placement, stale } => self
                .owner_resolve(&id, &placement, stale)
                .await
                .map(|placement| DirectoryReply::Placement {
                    node: placement.node,
                    generation: placement.generation,
                }),
            DirectoryCommand::Migrate { to } => self
                .owner_migrate(&id, &to)
                .await
                .map(|()| DirectoryReply::Done),
            DirectoryCommand::Deactivate => self
                .owner_deactivate(&id)
                .await
                .map(|()| DirectoryReply::Done),
            DirectoryCommand::Activate { generation } => Ok(host.activate(&id, generation).await),
            DirectoryCommand::Stop { generation } => {
                host.stop(&id, generation);
                Ok(DirectoryReply::Done)
            }
            DirectoryCommand::Watch { generation } => Ok(host.watch(&id, generation).await),
        };
        result.unwrap_or_else(|err| DirectoryReply::Failed {
            reason: err.to_string(),
        })
    }

    fn owns(&self, id: &A::Id) -> bool {
        self.config()
            .owner::<A>(id)
            .is_ok_and(|owner| self.config().is_local(&owner.id))
    }

    /// Sends `command` about `id` to the owner of `id`.
    async fn ask_owner(
        &self,
        id: &A::Id,
        command: DirectoryCommand,
    ) -> Result<DirectoryReply, ClusterError> {
        let owner = self.config().owner::<A>(id)?.clone();
        match self.call(&owner, id, command, true).await? {
            DirectoryReply::Failed { reason } => Err(ClusterError::Remote(reason)),
            reply => Ok(reply),
        }
    }

    /// Sends `command` about `id` to `node` until it answers. The local node is called
    /// directly.
    ///
    /// An incompatible node ends a request of a waiter to an owner at once (`fail_fast`): the
    /// caller gets the error and nothing changed. An effect the owner executes on a host is sent
    /// again instead, because the entry waits for its answer; it goes through once the node is
    /// redeployed.
    async fn call(
        &self,
        node: &ClusterNode,
        id: &A::Id,
        command: DirectoryCommand,
        fail_fast: bool,
    ) -> Result<DirectoryReply, ClusterError> {
        if self.config().is_local(&node.id) {
            return Ok(Box::pin(self.handle(id.clone(), command)).await);
        }
        let request = DirectoryRequest {
            actor: A::name(),
            id: (self.shared.encode_id)(id)?,
            command,
        };
        let mut pause = RETRY_FIRST;
        loop {
            // A fenced node sends nothing more: not even an owner's effect retried until now.
            if !self.shared.host.acting() {
                return Err(ClusterError::Fenced(self.config().local().clone()));
            }
            match self.shared.client.call(node, &request).await {
                Ok(reply) => return Ok(reply),
                Err(err @ ClusterError::Incompatible { .. }) => {
                    tracing::error!(node = %node.id, %err, "node is incompatible");
                    if fail_fast {
                        return Err(err);
                    }
                    DefaultRuntime::sleep(RETRY_MAX).await;
                }
                Err(err) => {
                    tracing::debug!(node = %node.id, %err, "directory request sent again");
                    DefaultRuntime::sleep(pause).await;
                    pause = (pause * 2).min(RETRY_MAX);
                }
            }
        }
    }

    fn owned(&self, id: &A::Id) -> Arc<OwnerEntry> {
        let owned = &self.shared.owned;
        if let Some(entry) = owned.read_sync(id, |_, entry| Arc::clone(entry)) {
            return entry;
        }
        Arc::clone(
            owned
                .entry_sync(id.clone())
                .or_insert_with(|| Arc::new(OwnerEntry::new()))
                .get(),
        )
    }

    /// The shard of `node`: its index in the configuration.
    fn shard_of(&self, node: &NodeId) -> Result<u32, ClusterError> {
        self.config()
            .nodes()
            .iter()
            .position(|candidate| candidate.id == *node)
            .and_then(|index| u32::try_from(index).ok())
            .ok_or_else(|| ClusterError::UnknownNode(node.clone()))
    }

    /// The node of `shard`.
    fn node_of(&self, shard: u32) -> Result<&ClusterNode, ClusterError> {
        usize::try_from(shard)
            .ok()
            .and_then(|index| self.config().nodes().get(index))
            .ok_or(ClusterError::UnknownShard(shard))
    }

    fn unexpected(reply: DirectoryReply) -> ClusterError {
        match reply {
            DirectoryReply::Failed { reason } => ClusterError::Remote(reason),
            other => ClusterError::UnexpectedReply(format!("{other:?}")),
        }
    }

    async fn owner_resolve(
        &self,
        id: &A::Id,
        placement: &NodeId,
        stale: Option<u64>,
    ) -> Result<ClusterPlacement, ClusterError> {
        let placement = self.shard_of(placement)?;
        let entry = self.owned(id);
        if let Some(generation) = stale
            && let Some(shard) = entry.activated(generation)
        {
            self.execute(&entry, id, Next::AwaitRelease { shard, generation })
                .await?;
        }
        loop {
            match entry.step(DirectoryEvent::Request { placement }) {
                Next::Route { shard, generation } => {
                    return Ok(ClusterPlacement {
                        node: self.node_of(shard)?.id.clone(),
                        generation,
                    });
                }
                next => self.execute(&entry, id, next).await?,
            }
        }
    }

    async fn owner_migrate(&self, id: &A::Id, to: &NodeId) -> Result<(), ClusterError> {
        let to = self.shard_of(to)?;
        let entry = self.owned(id);
        let next = entry.step(DirectoryEvent::Migrate { to });
        self.execute(&entry, id, next).await?;
        self.settle(&entry, id).await
    }

    async fn owner_deactivate(&self, id: &A::Id) -> Result<(), ClusterError> {
        let entry = self.owned(id);
        let next = entry.step(DirectoryEvent::Deactivate);
        self.execute(&entry, id, next).await?;
        self.settle(&entry, id).await
    }

    /// Drives the entry until nothing is in progress.
    async fn settle(&self, entry: &OwnerEntry, id: &A::Id) -> Result<(), ClusterError> {
        loop {
            let next = entry.progress();
            if matches!(next, Next::Idle) {
                return Ok(());
            }
            self.execute(entry, id, next).await?;
        }
    }

    /// Executes what the entry decided, and steps it with what the hosts answer.
    async fn execute(
        &self,
        entry: &OwnerEntry,
        id: &A::Id,
        next: Next,
    ) -> Result<(), ClusterError> {
        match next {
            Next::Route { .. } | Next::Idle => Ok(()),
            Next::Activate { shard, generation } => {
                let node = self.node_of(shard)?;
                match self
                    .call(node, id, DirectoryCommand::Activate { generation }, false)
                    .await?
                {
                    DirectoryReply::Activated { generation } => {
                        entry.step(DirectoryEvent::Activated { generation });
                        Ok(())
                    }
                    // A late copy finds an instance that already ended; only the answer that
                    // ends the activation is a failure.
                    DirectoryReply::Released { generation } => {
                        let (next, failed) = entry.released(generation);
                        Box::pin(self.execute(entry, id, next)).await?;
                        if failed {
                            return Err(ClusterError::ActivationFailed {
                                node: node.id.clone(),
                                generation,
                            });
                        }
                        Ok(())
                    }
                    other => Err(Self::unexpected(other)),
                }
            }
            Next::Stop { shard, generation } => {
                let node = self.node_of(shard)?;
                match self
                    .call(node, id, DirectoryCommand::Stop { generation }, false)
                    .await?
                {
                    DirectoryReply::Done => Ok(()),
                    other => Err(Self::unexpected(other)),
                }
            }
            Next::AwaitRelease { shard, generation } => {
                let node = self.node_of(shard)?;
                match self
                    .call(node, id, DirectoryCommand::Watch { generation }, false)
                    .await?
                {
                    DirectoryReply::Released { generation } => {
                        let (next, _) = entry.released(generation);
                        Box::pin(self.execute(entry, id, next)).await
                    }
                    other => Err(Self::unexpected(other)),
                }
            }
            Next::AwaitChange(listener) => {
                listener.await;
                Ok(())
            }
        }
    }
}

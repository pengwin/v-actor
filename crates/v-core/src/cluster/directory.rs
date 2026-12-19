use std::{sync::Arc, time::Duration};

use v_async_runtime::AsyncRuntime;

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
    DirectoryCommand, DirectoryReply, DirectoryRequest, HostedInstance, HostedReply, Lease,
    Membership, MembershipEvent, MembershipListener, MessageClient, NodeId, epochs::Epochs,
    hash::key_hash, host::Host,
};

/// First pause before a request that got no answer is sent again.
pub const RETRY_FIRST: Duration = Duration::from_millis(5);
/// Longest pause between two copies of a request.
pub const RETRY_MAX: Duration = Duration::from_millis(500);

/// Where an instance runs in the cluster: its host node and its generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterPlacement {
    /// The node that hosts the instance.
    pub node: NodeId,
    /// Generation of the instance; each instance of an id has a new one.
    pub generation: u64,
}

/// The directory of the actors of one type on one node of the cluster.
///
/// Every node runs one for the type. As the owner of the ids that hash to it, it keeps their
/// directory entries, the state machine `v_verified_core::directory::DirectoryEntry`, and
/// places, moves and stops their instances on any node; as a host, it runs the instances the
/// owners ask for on its local shards. The two talk by the protocol of
/// `v_verified_core::cluster::RemoteSystem`, for which Lean proves that an id never has two
/// instances and nothing goes to an instance the entry does not track, however the network
/// delays, loses or repeats the messages. Requests to the local node take no network.
///
/// In a static cluster every configured node is a member and owners never change. A directory
/// that follows the membership ([`ClusterDirectory::with_lease`] and
/// [`ClusterDirectory::apply`]) owns the ids that hash to it among the members of the current
/// epoch, and rebuilds its entries from the reports of every member at the start of each epoch,
/// by the protocol of `v_verified_core::cluster::epoch::EpochSystem`: messages carry the epoch
/// of the sender, and a host that answered the rebuild of an epoch refuses what owners of
/// earlier epochs ask.
pub struct ClusterDirectory<A: VirtualActor> {
    pub(super) shared: Arc<Shared<A>>,
}

/// What the clones of a directory share.
pub struct Shared<A: VirtualActor> {
    pub config: Arc<ClusterConfig>,
    pub encode_id: fn(&A::Id) -> Result<Vec<u8>, ClusterError>,
    pub decode_id: fn(&[u8]) -> Result<A::Id, ClusterError>,
    pub client: Arc<dyn DirectoryClient>,
    pub epochs: Epochs<A::Id>,
    pub host: Arc<Host<A>>,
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
        let epochs = Epochs::fixed(config.local().clone(), config.nodes());
        Ok(Self {
            shared: Arc::new(Shared {
                config,
                encode_id: |id| K::encode(id),
                decode_id: |bytes| K::decode(bytes),
                client,
                epochs,
                host,
            }),
        })
    }

    /// Makes the directory follow the membership of the node that holds `lease`: it owns and
    /// hosts nothing until it applied a membership that includes the node, acts only while the
    /// node holds the lease, and when the node fences itself it stops every instance it hosts
    /// and drops its entries. The node rejoins only once those instances ended. Hand it every
    /// [`MembershipEvent`] of the node through [`ClusterDirectory::membership_listener`]. A
    /// directory follows one lease; a second one is ignored.
    #[must_use]
    pub fn with_lease(self, lease: Lease) -> Self {
        if Host::follow(&self.shared.host, lease) {
            self.shared.epochs.await_membership();
            self.shared.host.close();
        } else {
            tracing::warn!(actor = %A::name(), "the directory follows a lease already");
        }
        self
    }

    /// Applies an event of the membership of the node: a new epoch, in which the directory
    /// rebuilds what it owns before it serves, a fence or a rejoin.
    pub fn apply(&self, event: &MembershipEvent) {
        match event {
            MembershipEvent::Changed(membership) => self.apply_membership(membership),
            MembershipEvent::Fenced { .. } => self.shared.epochs.fence(),
            MembershipEvent::Rejoined(_) => self.shared.epochs.rejoin(),
        }
    }

    fn apply_membership(&self, membership: &Membership) {
        if self.shared.epochs.apply(membership) {
            // The host refuses owners of earlier epochs from now on: refusing more than the
            // protocol needs only makes them ask again.
            self.shared.host.raise(membership.epoch);
            tracing::debug!(actor = %A::name(), epoch = membership.epoch, "membership applied");
        }
    }

    /// A listener that hands every event of the membership to the directory, for the cluster
    /// actor of the node.
    #[must_use]
    pub fn membership_listener(&self) -> MembershipListener
    where
        A: 'static,
    {
        let directory = self.clone();
        Arc::new(move |event| {
            directory.apply(&event);
            Box::pin(async {})
        })
    }

    /// The membership epoch the directory applied; 0 in a static cluster.
    #[must_use]
    pub fn epoch(&self) -> u64 {
        self.shared.epochs.epoch()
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

    /// Carries out a request of the protocol that reached this node, with its id still
    /// encoded.
    pub async fn handle_request(&self, request: DirectoryRequest) -> DirectoryReply {
        if request.command == DirectoryCommand::Rebuild {
            return self.rebuild_reply(request.epoch);
        }
        match self.decode_id(&request.id) {
            Ok(id) => self.handle(id, request.epoch, request.command).await,
            Err(err) => DirectoryReply::Failed {
                reason: format!("bad id: {err}"),
            },
        }
    }

    /// Carries out a request of the protocol about `id` from a sender in `epoch` that reached
    /// this node.
    pub async fn handle(&self, id: A::Id, epoch: u64, command: DirectoryCommand) -> DirectoryReply {
        let host = &self.shared.host;
        match command {
            DirectoryCommand::Resolve { .. }
            | DirectoryCommand::Migrate { .. }
            | DirectoryCommand::Deactivate => self.serve_owner(&id, epoch, command).await,
            DirectoryCommand::Activate { generation } => {
                host.activate(&id, generation, epoch).await
            }
            DirectoryCommand::Stop { generation } => host.stop(&id, generation, epoch),
            DirectoryCommand::Watch { generation } => host.watch(&id, generation, epoch).await,
            DirectoryCommand::Rebuild => self.rebuild_reply(epoch),
        }
    }

    /// What the host answers an owner of `epoch` that rebuilds: every instance it runs.
    pub(super) fn rebuild_reply(&self, epoch: u64) -> DirectoryReply {
        match self.shared.host.rebuild(epoch) {
            Ok(reports) => {
                let mut instances = Vec::with_capacity(reports.len());
                for report in reports {
                    match (self.shared.encode_id)(&report.id) {
                        Ok(id) => instances.push(HostedInstance {
                            id,
                            generation: report.generation,
                            activated: report.activated,
                        }),
                        Err(err) => {
                            return DirectoryReply::Failed {
                                reason: err.to_string(),
                            };
                        }
                    }
                }
                DirectoryReply::Rebuilt { instances }
            }
            Err(barrier) => DirectoryReply::StaleEpoch { barrier },
        }
    }

    /// Sends `command` about `id` to `node` until it answers, in `epoch`. The local node is
    /// called directly.
    ///
    /// An incompatible node ends a request of a waiter to an owner at once (`fail_fast`): the
    /// caller gets the error and nothing changed. An effect the owner executes on a host is sent
    /// again instead, because the entry waits for its answer; it goes through once the node is
    /// redeployed.
    pub(super) async fn call(
        &self,
        node: &ClusterNode,
        id: &A::Id,
        epoch: u64,
        command: DirectoryCommand,
        fail_fast: bool,
    ) -> Result<DirectoryReply, ClusterError> {
        if self.config().is_local(&node.id) {
            return Ok(Box::pin(self.handle(id.clone(), epoch, command)).await);
        }
        let request = DirectoryRequest {
            actor: A::name(),
            id: (self.shared.encode_id)(id)?,
            epoch,
            command,
        };
        let mut pause = RETRY_FIRST;
        loop {
            // A fenced node sends nothing more: not even an owner's effect retried until now.
            if !self.shared.host.acting() {
                return Err(ClusterError::Fenced(self.config().local().clone()));
            }
            // Nor does a request of an epoch the node left: its entry is retired, and the node
            // it waits for may be gone for good.
            if epoch < self.shared.epochs.epoch() {
                return Err(ClusterError::NotReady);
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

    /// The hash of the key of `id`, by which owners are chosen.
    pub(super) fn key(id: &A::Id) -> Result<u64, ClusterError> {
        let bytes =
            serde_json::to_vec(id).map_err(|err| ClusterError::Serialization(err.to_string()))?;
        Ok(key_hash(A::name().as_str(), &bytes))
    }

    /// The shard of `node`: its index in the configuration.
    pub(super) fn shard_of(&self, node: &NodeId) -> Result<u32, ClusterError> {
        self.config()
            .nodes()
            .iter()
            .position(|candidate| candidate.id == *node)
            .and_then(|index| u32::try_from(index).ok())
            .ok_or_else(|| ClusterError::UnknownNode(node.clone()))
    }

    /// The node of `shard`.
    pub(super) fn node_of(&self, shard: u32) -> Result<&ClusterNode, ClusterError> {
        usize::try_from(shard)
            .ok()
            .and_then(|index| self.config().nodes().get(index))
            .ok_or(ClusterError::UnknownShard(shard))
    }

    pub(super) fn unexpected(reply: DirectoryReply) -> ClusterError {
        match reply {
            DirectoryReply::Failed { reason } => ClusterError::Remote(reason),
            other => ClusterError::UnexpectedReply(format!("{other:?}")),
        }
    }
}

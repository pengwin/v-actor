use std::sync::Arc;

use v_core::{
    cluster::{Lease, MembershipConsensusFactory, RaftClient},
    runtime::RuntimeRef,
};

/// Builds the [`RaftClient`] of a transport for the runtime of the node.
pub type RaftClientFactory = Arc<dyn Fn(&RuntimeRef) -> Arc<dyn RaftClient> + Send + Sync>;

/// How the cluster actor starts the consensus on membership: the consensus itself, the client
/// of the transport it talks to other nodes through, and the lease of the node it keeps.
#[derive(Clone)]
pub struct MembershipSetup {
    /// Starts the consensus.
    pub consensus: Arc<dyn MembershipConsensusFactory>,
    /// The client of the transport.
    pub client: RaftClientFactory,
    /// The lease of the node, which the directories follow.
    pub lease: Lease,
}

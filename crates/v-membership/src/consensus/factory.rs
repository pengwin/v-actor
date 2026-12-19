use std::{rc::Rc, sync::Arc};

use v_core::{
    cluster::{
        ClusterConfig, ClusterError, Lease, MembershipConsensus, MembershipConsensusFactory,
        MembershipListener, RaftClient,
    },
    utils::BoxedFuture,
};

use crate::{
    log::MemoryLog, network::RaftPeers, state_machine::MembershipStateMachine, types::Raft,
};

use super::{RaftMembership, RaftSettings, membership::Parts};

/// Starts the [`RaftMembership`] of a node; give it to the cluster actor through the transport
/// (`TcpCluster::with_membership`).
#[derive(Debug, Clone, Default)]
pub struct RaftMembershipFactory {
    settings: RaftSettings,
}

impl RaftMembershipFactory {
    /// A factory with `settings`.
    #[must_use]
    pub const fn new(settings: RaftSettings) -> Self {
        Self { settings }
    }
}

fn millis(duration: std::time::Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

impl MembershipConsensusFactory for RaftMembershipFactory {
    fn start(
        &self,
        config: Arc<ClusterConfig>,
        client: Arc<dyn RaftClient>,
        lease: Lease,
        listener: MembershipListener,
    ) -> BoxedFuture<'static, Result<Box<dyn MembershipConsensus>, ClusterError>> {
        let settings = self.settings.clone();
        Box::pin(async move {
            let failed = |err: &dyn std::fmt::Display| ClusterError::Membership(err.to_string());
            let raft_config = openraft::Config {
                cluster_name: format!("v-actor-{:016x}", config.fingerprint()),
                heartbeat_interval: millis(settings.heartbeat),
                election_timeout_min: millis(settings.election_timeout.0),
                election_timeout_max: millis(settings.election_timeout.1),
                ..openraft::Config::default()
            }
            .validate()
            .map_err(|err| failed(&err))?;
            let machine = Rc::new(MembershipStateMachine::new());
            let peers = RaftPeers::new(client);
            let raft = Raft::new(
                config.local().clone(),
                Arc::new(raft_config),
                peers.clone(),
                Rc::new(MemoryLog::default()),
                Rc::clone(&machine),
            )
            .await
            .map_err(|err| failed(&err))?;
            let consensus = RaftMembership::new(Parts {
                config,
                settings,
                raft,
                peers,
                machine,
                lease,
                listener,
            })?;
            Ok(Box::new(consensus) as Box<dyn MembershipConsensus>)
        })
    }
}

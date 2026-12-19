use std::{sync::Arc, time::Duration};

use rstest::{fixture, rstest};
use test_log::test;

use v_core::{
    cluster::{ClusterConfig, ClusterNode, NodeId, PeerState, PeerStatus},
    registry::ActorActivationError,
    transport::TransportEndpoint,
};
use v_runtime::{
    VRuntime, VRuntimeBuilder,
    actors::{
        cluster::{ClusterVirtualActor, DescribeCluster, PeerChanged},
        gc::GcAddrProvider,
    },
};

const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

#[fixture]
fn config() -> Arc<ClusterConfig> {
    let nodes = ["node-a", "node-b", "node-c"]
        .into_iter()
        .map(|id| ClusterNode {
            id: NodeId::new(id),
            endpoint: TransportEndpoint::from(("tcp", id)),
        })
        .collect();
    Arc::new(ClusterConfig::new(NodeId::new("node-a"), nodes).unwrap_or_else(|err| panic!("{err}")))
}

#[fixture]
fn runtime(config: Arc<ClusterConfig>) -> VRuntime {
    VRuntimeBuilder::default()
        .with_cluster(config)
        .build("node-a")
}

/// What a transport reports for `node` once connected.
#[fixture]
fn connected(#[default("node-c")] node: &str) -> PeerStatus {
    PeerStatus {
        node: NodeId::new(node),
        state: PeerState::Connected,
        reconnects: 1,
        failures: 0,
        in_flight: 0,
    }
}

#[rstest]
#[test(tokio::test)]
async fn the_cluster_actor_describes_the_configuration_and_the_reported_peers(
    config: Arc<ClusterConfig>,
    runtime: VRuntime,
    connected: PeerStatus,
    #[from(connected)]
    #[with("node-b")]
    reported_b: PeerStatus,
) -> Result<(), Box<dyn std::error::Error>> {
    let address = runtime.weak().addr::<ClusterVirtualActor>(&()).await?;

    let before = address.send(DescribeCluster.into()).await?;
    address.send(PeerChanged(connected.clone()).into()).await?;
    address.send(PeerChanged(reported_b.clone()).into()).await?;
    address.send(PeerChanged(connected.clone()).into()).await?;
    let after = address.send(DescribeCluster.into()).await?;

    assert_eq!(before.local.as_str(), "node-a");
    assert_eq!(before.nodes, config.nodes());
    assert_eq!(before.fingerprint, config.fingerprint());
    assert_eq!(before.peers, Vec::new());
    assert_eq!(after.peers, vec![reported_b, connected]);
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;
    Ok(())
}

/// The cluster actor is registered the ordinary way, pinned: its type gets no garbage
/// collector, so an idle instance is never stopped.
#[rstest]
#[test(tokio::test)]
async fn the_cluster_actor_is_pinned(runtime: VRuntime) -> Result<(), Box<dyn std::error::Error>> {
    let collector = runtime.weak().gc_addr::<ClusterVirtualActor>();

    assert!(matches!(
        collector,
        Err(ActorActivationError::ActorNotFound(_))
    ));

    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;
    Ok(())
}

use proptest::prelude::*;
use rstest::{fixture, rstest};

use std::time::Duration;

use super::{ClusterConfig, ClusterError, ClusterNode, LeaseSettings, NodeId};
use v_core::transport::TransportEndpoint;

#[fixture]
fn nodes() -> Vec<ClusterNode> {
    ["node-a", "node-b", "node-c"]
        .into_iter()
        .map(|id| ClusterNode {
            id: NodeId::new(id),
            endpoint: TransportEndpoint::from(("http", id)),
        })
        .collect()
}

#[fixture]
fn config(nodes: Vec<ClusterNode>) -> ClusterConfig {
    ClusterConfig::new(NodeId::new("node-b"), nodes).unwrap_or_else(|err| panic!("{err}"))
}

#[rstest]
fn test_config_knows_the_local_node(config: ClusterConfig) {
    assert_eq!(config.local().as_str(), "node-b");
    assert!(config.is_local(&NodeId::new("node-b")));
    assert!(!config.is_local(&NodeId::new("node-a")));
    assert_eq!(config.nodes().len(), 3);
    assert!(config.node(&NodeId::new("node-c")).is_some());
    assert!(config.node(&NodeId::new("node-d")).is_none());
}

#[rstest]
fn test_config_needs_nodes() {
    assert!(matches!(
        ClusterConfig::new(NodeId::new("node-a"), Vec::new()),
        Err(ClusterError::NoNodes)
    ));
}

#[rstest]
fn test_config_rejects_a_node_listed_twice(nodes: Vec<ClusterNode>) {
    let twice = nodes.iter().chain(nodes.first()).cloned().collect();
    assert!(matches!(
        ClusterConfig::new(NodeId::new("node-a"), twice),
        Err(ClusterError::DuplicateNode(id)) if id.as_str() == "node-a"
    ));
}

#[rstest]
fn test_config_rejects_an_unknown_local_node(nodes: Vec<ClusterNode>) {
    assert!(matches!(
        ClusterConfig::new(NodeId::new("node-d"), nodes),
        Err(ClusterError::UnknownLocalNode(id)) if id.as_str() == "node-d"
    ));
}

/// Keys spread evenly: each of three nodes owns a third of 30 000 keys, give or take 5 %.
#[rstest]
fn test_keys_spread_evenly(config: ClusterConfig) {
    let mut owned = [0_u32; 3];
    for key in 0..30_000_u64 {
        let owner = config.owner_of_hash(super::key_hash("counter", key.to_string().as_bytes()));
        if let Some(index) = config.nodes().iter().position(|node| node.id == owner.id) {
            owned[index] += 1;
        }
    }
    for count in owned {
        assert!((9_500..=10_500).contains(&count), "{owned:?}");
    }
}

proptest! {
    /// The owner does not depend on the order of the nodes in the configuration, so nodes
    /// whose configurations list the same nodes differently still agree.
    #[test]
    fn prop_owner_does_not_depend_on_node_order(key in any::<u64>(), rotation in 0_usize..3) {
        let mut listed = nodes();
        listed.rotate_left(rotation);
        let rotated = ClusterConfig::new(NodeId::new("node-a"), listed);
        prop_assert!(rotated.is_ok());
        let original = config(nodes());
        if let Ok(rotated) = rotated {
            prop_assert_eq!(&rotated.owner_of_hash(key).id, &original.owner_of_hash(key).id);
        }
    }

    /// Without one node only the keys that node owned move; every other key keeps its owner.
    #[test]
    fn prop_only_keys_of_a_removed_node_move(key in any::<u64>(), removed in 0_usize..3) {
        let full = config(nodes());
        let mut fewer = nodes();
        let gone = fewer.remove(removed).id;
        let local = fewer.first().map(|node| node.id.clone());
        prop_assert!(local.is_some());
        if let Some(Ok(smaller)) = local.map(|local| ClusterConfig::new(local, fewer)) {
            let before = &full.owner_of_hash(key).id;
            if *before != gone {
                prop_assert_eq!(&smaller.owner_of_hash(key).id, before);
            }
        }
    }
}

/// Every node of one configuration computes the same fingerprint, whatever its list order;
/// the value is pinned because nodes of different builds compare it.
#[rstest]
#[case("node-a", false)]
#[case("node-b", false)]
#[case("node-c", true)]
fn test_fingerprint_is_shared_by_every_node(
    mut nodes: Vec<ClusterNode>,
    #[case] local: &str,
    #[case] reversed: bool,
) {
    if reversed {
        nodes.reverse();
    }
    assert_eq!(
        ClusterConfig::new(NodeId::new(local), nodes)
            .map(|config| config.fingerprint())
            .ok(),
        Some(0xe5d4_22f0_dd99_e735)
    );
}

/// A different endpoint, transport or member changes the fingerprint.
#[rstest]
#[case(0, "http", "elsewhere")]
#[case(1, "tcp", "node-b")]
#[case(2, "http", "node-d")]
fn test_fingerprint_changes_with_the_members(
    config: ClusterConfig,
    mut nodes: Vec<ClusterNode>,
    #[case] index: usize,
    #[case] transport: &str,
    #[case] endpoint: &str,
) {
    nodes[index].endpoint = TransportEndpoint::from((transport, endpoint));
    assert_ne!(
        ClusterConfig::new(NodeId::new("node-b"), nodes)
            .map(|changed| changed.fingerprint())
            .ok(),
        Some(config.fingerprint())
    );
}

/// The nodes of the `config` fixture and `node-0`, which sorts first.
#[fixture]
fn four_nodes(mut nodes: Vec<ClusterNode>) -> Result<ClusterConfig, ClusterError> {
    nodes.push(ClusterNode {
        id: NodeId::new("node-0"),
        endpoint: TransportEndpoint::from(("http", "node-0")),
    });
    ClusterConfig::new(NodeId::new("node-b"), nodes)
}

/// Without a choice, the first three nodes by id vote.
#[rstest]
fn test_the_first_nodes_vote_by_default(four_nodes: Result<ClusterConfig, ClusterError>) {
    assert_eq!(
        four_nodes.map(|config| config.voters().to_vec()).ok(),
        Some(["node-0", "node-a", "node-b"].map(NodeId::new).to_vec())
    );
}

/// The chosen voters are kept in id order, and change the fingerprint.
#[rstest]
fn test_chosen_voters_are_sorted_and_change_the_fingerprint(config: ClusterConfig) {
    let fingerprint = config.fingerprint();
    let chosen = config.with_voters(vec![NodeId::new("node-c"), NodeId::new("node-a")]);

    let chosen = chosen.unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        chosen.voters(),
        ["node-a", "node-c"].map(NodeId::new).as_slice()
    );
    assert!(chosen.is_voter(&NodeId::new("node-c")));
    assert!(!chosen.is_voter(&NodeId::new("node-b")));
    assert_ne!(chosen.fingerprint(), fingerprint);
}

/// Voters must be nodes of the cluster, each listed once, and at least one.
#[rstest]
#[case::none(&[])]
#[case::twice(&["node-a", "node-a"])]
#[case::unknown(&["node-a", "node-d"])]
fn test_config_rejects_invalid_voters(config: ClusterConfig, #[case] voters: &[&str]) {
    assert!(matches!(
        config.with_voters(voters.iter().map(|id| NodeId::new(id)).collect()),
        Err(ClusterError::InvalidVoters(_))
    ));
}

/// Lease settings other than the default ones.
#[fixture]
fn other_lease() -> Result<LeaseSettings, ClusterError> {
    LeaseSettings::new(
        Duration::from_secs(5),
        Duration::from_millis(500),
        Duration::from_secs(1),
    )
}

/// Other lease settings change the fingerprint, so nodes that time leases differently refuse
/// each other.
#[rstest]
fn test_lease_settings_change_the_fingerprint(
    config: ClusterConfig,
    other_lease: Result<LeaseSettings, ClusterError>,
) {
    let fingerprint = config.fingerprint();

    let changed = other_lease.map(|settings| config.with_lease(settings).fingerprint());
    assert!(changed.is_ok_and(|changed| changed != fingerprint));
}

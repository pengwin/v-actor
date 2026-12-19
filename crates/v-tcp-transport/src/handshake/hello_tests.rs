use rstest::{fixture, rstest};
use v_core::{
    cluster::{ClusterConfig, ClusterNode, NodeId},
    transport::TransportEndpoint,
};

use super::{CODEC, Hello, Identity, MAGIC, PROTOCOL_VERSION};

#[fixture]
fn config() -> ClusterConfig {
    let nodes = ["node-a", "node-b"]
        .into_iter()
        .map(|id| ClusterNode {
            id: NodeId::new(id),
            endpoint: TransportEndpoint::from(("tcp", id)),
        })
        .collect();
    ClusterConfig::new(NodeId::new("node-a"), nodes).unwrap_or_else(|err| panic!("{err}"))
}

#[fixture]
fn server(config: ClusterConfig) -> Identity {
    Identity::new(&config)
}

/// The `Hello` node `b` of the same configuration sends.
#[fixture]
fn hello(config: ClusterConfig) -> Hello {
    Hello {
        magic: MAGIC,
        version: PROTOCOL_VERSION,
        codec: CODEC.to_owned(),
        node: NodeId::new("node-b"),
        cluster: config.fingerprint(),
    }
}

#[rstest]
fn test_a_member_of_the_same_cluster_is_welcome(server: Identity, hello: Hello) {
    assert_eq!(server.check(&hello), Ok(()));
    assert_eq!(server.check(&server.hello()), Ok(()));
}

/// Every field of the `Hello` that differs is refused, with the field in the reason.
#[rstest]
#[case::magic(Hello { magic: *b"HTTP", ..hello(config()) }, "magic")]
#[case::version(Hello { version: PROTOCOL_VERSION + 1, ..hello(config()) }, "version")]
#[case::codec(Hello { codec: "rkyv".to_owned(), ..hello(config()) }, "codec")]
#[case::stranger(Hello { node: NodeId::new("node-x"), ..hello(config()) }, "no member")]
#[case::cluster(Hello { cluster: 7, ..hello(config()) }, "configuration")]
fn test_a_different_hello_is_refused(server: Identity, #[case] hello: Hello, #[case] reason: &str) {
    let refused = server.check(&hello);
    assert!(
        refused
            .as_ref()
            .is_err_and(|refused| refused.contains(reason)),
        "{refused:?}"
    );
}

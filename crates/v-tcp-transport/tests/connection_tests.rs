#![allow(missing_docs, clippy::future_not_send)]
#![recursion_limit = "256"]

//! Two nodes of a cluster on local ports, each with its own runtime and the pinned actors of
//! the transport: the handshake, requests and their answers, the peer actor that opens the
//! connection again after the server restarted, its backoff and status, and the listener
//! actor that closes the connections of a stopped node.

use std::{
    error::Error,
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};

use rstest::{fixture, rstest};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinSet,
};

use v_core::{
    cluster::{
        ClusterConfig, ClusterError, ClusterNode, ClusterRegistry, DirectoryClient,
        DirectoryCommand, DirectoryReply, DirectoryRequest, NodeId, PeerState, PeerStatus,
    },
    transport::TransportEndpoint,
    virtual_actor::ActorName,
};
use v_runtime::{
    VRuntime, VRuntimeBuilder,
    actors::{
        cluster::{ClusterVirtualActor, DescribeCluster},
        gc::GcAddrProvider,
    },
};
use v_tcp_transport::{
    GetListenerStatus, GetPeerStatus, HelloReply, ListenerStatus, ListenerVirtualActor,
    PeerVirtualActor, TcpCluster, TcpClusterClient,
};

type TestResult = Result<(), Box<dyn Error>>;

/// Endpoint of the nodes that only connect and are never dialled.
const NOWHERE: &str = "127.0.0.1:1";

/// Upper bound for what a test waits for: a shutdown, a reconnect.
const PATIENCE: Duration = Duration::from_secs(10);

/// A node of a cluster: its runtime, with the pinned actors of the transport.
struct Node {
    transport: TcpCluster,
    runtime: VRuntime,
}

impl Node {
    /// Node `local` of the cluster of `names`, in which `server` listens at `address` and
    /// every other node nowhere.
    fn new(local: &str, names: &[&str], address: SocketAddr) -> Result<Self, Box<dyn Error>> {
        let members = names
            .iter()
            .map(|name| ClusterNode {
                id: NodeId::new(name),
                endpoint: TransportEndpoint::from((
                    "tcp",
                    if *name == "server" {
                        address.to_string()
                    } else {
                        NOWHERE.to_owned()
                    }
                    .as_str(),
                )),
            })
            .collect();
        let config = Arc::new(ClusterConfig::new(NodeId::new(local), members)?);
        let transport = TcpCluster::new(config);
        let runtime = transport.install(VRuntimeBuilder::default()).build(local);
        Ok(Self { transport, runtime })
    }

    /// Serves an empty registry: every directory request is answered with a failure, which
    /// is enough to see a request travel there and back.
    async fn serve(&self, listener: TcpListener) -> Result<SocketAddr, ClusterError> {
        self.transport
            .server()
            .start(&self.runtime.weak(), listener, ClusterRegistry::default())
            .await
    }

    fn client(&self) -> TcpClusterClient {
        self.transport.client(&self.runtime.weak())
    }

    async fn peer(&self, node: &str) -> Result<PeerStatus, Box<dyn Error>> {
        Ok(self
            .runtime
            .weak()
            .local_addr::<PeerVirtualActor>(&NodeId::new(node))?
            .send_local(GetPeerStatus.into())
            .await?)
    }

    async fn listener(&self) -> Result<ListenerStatus, Box<dyn Error>> {
        Ok(self
            .runtime
            .weak()
            .local_addr::<ListenerVirtualActor>(&())?
            .send_local(GetListenerStatus.into())
            .await?)
    }

    async fn stop(self) -> TestResult {
        self.runtime.shutdown(PATIENCE).await?;
        Ok(())
    }
}

/// Node `server` serving at `address`, and node `client` with its client.
struct Pair {
    address: SocketAddr,
    server: Node,
    client: Node,
    sender: Arc<TcpClusterClient>,
}

impl Pair {
    async fn start(address: SocketAddr) -> Result<Self, Box<dyn Error>> {
        let listener = TcpListener::bind(address).await?;
        let address = listener.local_addr()?;
        let server = Node::new("server", &["server", "client"], address)?;
        server.serve(listener).await?;
        let client = Node::new("client", &["server", "client"], address)?;
        let sender = Arc::new(client.client());
        Ok(Self {
            address,
            server,
            client,
            sender,
        })
    }

    /// The server as a node of the cluster.
    fn node(&self) -> ClusterNode {
        ClusterNode {
            id: NodeId::new("server"),
            endpoint: TransportEndpoint::from(("tcp", self.address.to_string().as_str())),
        }
    }

    /// Stops the server node; its listener closes the connections.
    async fn stop_server(&self) -> TestResult {
        self.server.runtime.shutdown(PATIENCE).await?;
        Ok(())
    }

    /// Starts a new server node on the same port.
    async fn restart_server(&mut self) -> TestResult {
        let listener = TcpListener::bind(self.address).await?;
        self.server = Node::new("server", &["server", "client"], self.address)?;
        self.server.serve(listener).await?;
        Ok(())
    }

    /// Node `local` of the cluster of `names`, which may not be the cluster of the server.
    fn stranger(&self, local: &str, names: &[&str]) -> Result<Node, Box<dyn Error>> {
        Node::new(local, names, self.address)
    }

    async fn stop(self) -> TestResult {
        self.client.stop().await?;
        self.server.stop().await
    }
}

#[fixture]
fn request() -> DirectoryRequest {
    DirectoryRequest {
        actor: ActorName::new("Missing"),
        id: vec![1, 2, 3],
        epoch: 0,
        command: DirectoryCommand::Deactivate,
    }
}

#[fixture]
async fn pair() -> Pair {
    Pair::start(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .unwrap_or_else(|err| panic!("nodes: {err}"))
}

#[fixture]
fn calls() -> JoinSet<Result<DirectoryReply, ClusterError>> {
    JoinSet::new()
}

#[fixture]
fn received() -> Vec<u8> {
    Vec::new()
}

/// Once a request went through, both sides report the connection: the peer actor of the
/// client, the cluster actor it reports to, and the listener actor of the server. Their types
/// are pinned, so no garbage collector would stop them for being idle.
#[rstest]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn both_nodes_report_the_connection(
    request: DirectoryRequest,
    #[future(awt)] pair: Pair,
) -> TestResult {
    let before = pair.client.peer("server").await?;
    let reply = pair.sender.call(&pair.node(), &request).await?;
    let peer = pair.client.peer("server").await?;
    let listener = pair.server.listener().await?;
    let cluster = pair
        .client
        .runtime
        .weak()
        .local_addr::<ClusterVirtualActor>(&())?
        .send_local(DescribeCluster.into())
        .await?;
    let collectors = (
        pair.client
            .runtime
            .weak()
            .gc_addr::<PeerVirtualActor>()
            .is_ok(),
        pair.server
            .runtime
            .weak()
            .gc_addr::<ListenerVirtualActor>()
            .is_ok(),
    );

    assert_eq!(collectors, (false, false));
    assert_eq!(before.state, PeerState::Idle);
    assert!(matches!(reply, DirectoryReply::Failed { .. }), "{reply:?}");
    assert_eq!(peer.state, PeerState::Connected);
    assert_eq!((peer.reconnects, peer.failures, peer.in_flight), (0, 0, 0));
    assert_eq!(listener.address, Some(pair.address));
    assert_eq!(listener.peers, vec![NodeId::new("client")]);
    assert_eq!(cluster.local.as_str(), "client");
    assert_eq!(cluster.peers, vec![peer]);
    pair.stop().await
}

/// The server goes away: requests fail, the peer actor backs off, and once the server is
/// back on the same port it connects again with a new handshake.
#[rstest]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_peer_actor_connects_again_after_the_server_restarted(
    request: DirectoryRequest,
    #[future(awt)] mut pair: Pair,
) -> TestResult {
    pair.sender.call(&pair.node(), &request).await?;
    pair.stop_server().await?;
    let while_down = pair.sender.call(&pair.node(), &request).await;
    let backing_off = pair.client.peer("server").await?;
    pair.restart_server().await?;
    let started = Instant::now();
    let after_restart = loop {
        match pair.sender.call(&pair.node(), &request).await {
            Ok(reply) => break reply,
            Err(err) if started.elapsed() > PATIENCE => return Err(err.into()),
            Err(_) => tokio::time::sleep(Duration::from_millis(5)).await,
        }
    };
    let reconnected = pair.client.peer("server").await?;

    assert!(
        matches!(while_down, Err(ClusterError::Transport(_))),
        "{while_down:?}"
    );
    assert!(
        matches!(backing_off.state, PeerState::Backoff { .. }),
        "{backing_off:?}"
    );
    assert!(backing_off.failures >= 1, "{backing_off:?}");
    assert!(
        matches!(after_restart, DirectoryReply::Failed { .. }),
        "{after_restart:?}"
    );
    assert_eq!(reconnected.state, PeerState::Connected);
    assert_eq!(reconnected.reconnects, 1);
    pair.stop().await
}

/// Without a server the first attempt fails and starts a pause, during which requests fail
/// at once with the same error instead of trying again.
#[rstest]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn requests_fail_at_once_while_the_peer_actor_backs_off(
    request: DirectoryRequest,
    #[future(awt)] pair: Pair,
) -> TestResult {
    pair.stop_server().await?;

    let first = pair.sender.call(&pair.node(), &request).await;
    let started = Instant::now();
    let second = pair.sender.call(&pair.node(), &request).await;
    let elapsed = started.elapsed();
    let status = pair.client.peer("server").await?;

    assert!(
        matches!(first, Err(ClusterError::Transport(_))),
        "{first:?}"
    );
    assert!(
        matches!(second, Err(ClusterError::Transport(_))),
        "{second:?}"
    );
    assert!(elapsed < Duration::from_millis(5), "{elapsed:?}");
    assert_eq!(status.failures, 1, "{status:?}");
    assert!(
        matches!(status.state, PeerState::Backoff { retry_in_ms, .. } if retry_in_ms <= 13),
        "{status:?}"
    );
    pair.stop().await
}

/// When the client node stops, its peer actor closes the connection and the server's
/// listener no longer lists it.
#[rstest]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stopped_node_closes_its_connections(
    request: DirectoryRequest,
    #[future(awt)] pair: Pair,
) -> TestResult {
    pair.sender.call(&pair.node(), &request).await?;
    let connected = pair.server.listener().await?;

    pair.client.stop().await?;
    let started = Instant::now();
    let mut listener = pair.server.listener().await?;
    while !listener.peers.is_empty() && started.elapsed() < PATIENCE {
        tokio::time::sleep(Duration::from_millis(5)).await;
        listener = pair.server.listener().await?;
    }

    assert_eq!(connected.peers, vec![NodeId::new("client")]);
    assert_eq!(listener.peers, Vec::new());
    pair.server.stop().await
}

/// Many requests in flight on one connection at once each get their own answer.
#[rstest]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_requests_share_one_connection(
    request: DirectoryRequest,
    #[future(awt)] pair: Pair,
    mut calls: JoinSet<Result<DirectoryReply, ClusterError>>,
) -> TestResult {
    (0..200)
        .map(|_| (Arc::clone(&pair.sender), pair.node(), request.clone()))
        .for_each(|(client, node, request)| {
            calls.spawn(async move { client.call(&node, &request).await });
        });

    let mut answered = 0;
    while let Some(reply) = calls.join_next().await {
        if matches!(reply??, DirectoryReply::Failed { .. }) {
            answered += 1;
        }
    }

    assert_eq!(answered, 200);
    assert_eq!(pair.client.peer("server").await?.reconnects, 0);
    pair.stop().await
}

/// A node of another cluster configuration, or no member of the server's, is refused with
/// [`ClusterError::Incompatible`]; its peer actor reports it, and fails the next request at
/// once instead of saying hello again.
#[rstest]
#[case::stranger("intruder", &["server", "intruder"], "no member")]
#[case::other_members("client", &["server", "client", "third"], "configuration")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_node_of_another_cluster_is_refused(
    request: DirectoryRequest,
    #[future(awt)] pair: Pair,
    #[case] local: &str,
    #[case] names: &[&str],
    #[case] reason: &str,
) -> TestResult {
    let stranger = pair.stranger(local, names)?;
    let refused = stranger.client().call(&pair.node(), &request).await;
    let again = stranger.client().call(&pair.node(), &request).await;
    let status = stranger.peer("server").await?;

    for result in [&refused, &again] {
        assert!(
            matches!(
                result,
                Err(ClusterError::Incompatible { node, reason: why })
                    if node.as_str() == "server" && why.contains(reason)
            ),
            "{result:?}"
        );
    }
    assert!(
        matches!(&status.state, PeerState::Incompatible { reason: why } if why.contains(reason)),
        "{status:?}"
    );
    assert_eq!(status.failures, 1);
    stranger.stop().await?;
    pair.stop().await
}

/// Bytes on the wire that do not open with a valid `Hello` get a `Rejected` hello reply, and
/// the server closes the connection. The frames are written out byte by byte, which pins the
/// layout: a 17-byte little-endian header (length, request id, kind, route) and a postcard
/// payload.
#[rstest]
#[case::request_first(
    &[13, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    "expected a hello"
)]
#[case::wrong_magic(
    &[35, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0, 0,
      b'H', b'T', b'T', b'P', 1, 8, b'p', b'o', b's', b't', b'c', b'a', b'r', b'd',
      6, b'c', b'l', b'i', b'e', b'n', b't', 0],
    "magic"
)]
#[case::wrong_version(
    &[35, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0, 0,
      b'V', b'A', b'C', b'T', 4, 8, b'p', b'o', b's', b't', b'c', b'a', b'r', b'd',
      6, b'c', b'l', b'i', b'e', b'n', b't', 0],
    "version"
)]
#[case::wrong_codec(
    &[31, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0, 0,
      b'V', b'A', b'C', b'T', 3, 4, b'r', b'k', b'y', b'v',
      6, b'c', b'l', b'i', b'e', b'n', b't', 0],
    "codec"
)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_connection_without_a_valid_hello_is_rejected_and_closed(
    #[future(awt)] pair: Pair,
    mut received: Vec<u8>,
    #[case] sent: &[u8],
    #[case] reason: &str,
) -> TestResult {
    let mut stream = TcpStream::connect(pair.address).await?;
    stream.write_all(sent).await?;
    tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut received)).await??;

    assert!(received.len() > 17, "{received:?}");
    assert_eq!(received[12], 6, "a hello reply");
    let reply = postcard::from_bytes::<HelloReply>(&received[17..])?;
    assert!(
        matches!(&reply, HelloReply::Rejected { reason: why } if why.contains(reason)),
        "{reply:?}"
    );
    pair.stop().await
}

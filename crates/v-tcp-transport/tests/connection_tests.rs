#![allow(missing_docs)]

//! The client against a real server on a local port: the handshake, requests and their
//! answers, and a restart of the server, after which the client connects and says hello again.

use std::{net::SocketAddr, sync::Arc, time::Duration};

use rstest::{fixture, rstest};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
    task::{JoinHandle, JoinSet},
};

use v_core::{
    cluster::{
        ClusterConfig, ClusterError, ClusterNode, ClusterRegistry, DirectoryClient,
        DirectoryCommand, DirectoryReply, DirectoryRequest, NodeId,
    },
    transport::TransportEndpoint,
    virtual_actor::ActorName,
};
use v_tcp_transport::{HelloReply, TcpClusterClient, TcpClusterServer};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Endpoint of the nodes that only connect and are never dialled.
const NOWHERE: &str = "127.0.0.1:1";

/// Node `server` of the cluster `{server, client}`, whose registry has no directories: every
/// directory request is answered with a failure, which is enough to see a request travel
/// there and back. `client` is the client of the other node.
struct Server {
    address: SocketAddr,
    client: Arc<TcpClusterClient>,
    stop: oneshot::Sender<()>,
    task: JoinHandle<std::io::Result<()>>,
}

impl Server {
    async fn start(address: SocketAddr) -> Result<Self, Box<dyn std::error::Error>> {
        let listener = TcpListener::bind(address).await?;
        let address = listener.local_addr()?;
        let members = vec![
            ClusterNode {
                id: NodeId::new("server"),
                endpoint: TransportEndpoint::from(("tcp", address.to_string().as_str())),
            },
            ClusterNode {
                id: NodeId::new("client"),
                endpoint: TransportEndpoint::from(("tcp", NOWHERE)),
            },
        ];
        let config = ClusterConfig::new(NodeId::new("server"), members.clone())?;
        let client = ClusterConfig::new(NodeId::new("client"), members)?;
        let (stop, stopped) = oneshot::channel();
        let task = tokio::spawn(TcpClusterServer::new(&config).serve_until(
            listener,
            ClusterRegistry::default(),
            async {
                let _ = stopped.await;
            },
        ));
        Ok(Self {
            address,
            client: Arc::new(TcpClusterClient::new(&client)),
            stop,
            task,
        })
    }

    /// The nodes `names`; `server` is this server, the others listen nowhere.
    fn members(&self, names: &[&str]) -> Vec<ClusterNode> {
        names
            .iter()
            .map(|name| ClusterNode {
                id: NodeId::new(name),
                endpoint: TransportEndpoint::from((
                    "tcp",
                    if *name == "server" {
                        self.address.to_string()
                    } else {
                        NOWHERE.to_owned()
                    }
                    .as_str(),
                )),
            })
            .collect()
    }

    /// The client of the node `local` in the cluster of `names`, which may not be the
    /// server's cluster.
    fn client_of(&self, local: &str, names: &[&str]) -> Result<TcpClusterClient, ClusterError> {
        let config = ClusterConfig::new(NodeId::new(local), self.members(names))?;
        Ok(TcpClusterClient::new(&config))
    }

    /// The server as a node of the cluster.
    fn node(&self) -> ClusterNode {
        ClusterNode {
            id: NodeId::new("server"),
            endpoint: TransportEndpoint::from(("tcp", self.address.to_string().as_str())),
        }
    }

    /// Stops the server and closes its connections; returns the address it listened on.
    async fn stop(self) -> Result<SocketAddr, Box<dyn std::error::Error>> {
        let _ = self.stop.send(());
        self.task.await??;
        Ok(self.address)
    }
}

#[fixture]
fn request() -> DirectoryRequest {
    DirectoryRequest {
        actor: ActorName::new("Missing"),
        id: vec![1, 2, 3],
        command: DirectoryCommand::Deactivate,
    }
}

#[fixture]
async fn server() -> Server {
    Server::start(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .unwrap_or_else(|err| panic!("server: {err}"))
}

#[fixture]
fn calls() -> JoinSet<Result<DirectoryReply, ClusterError>> {
    JoinSet::new()
}

#[fixture]
fn received() -> Vec<u8> {
    Vec::new()
}

#[rstest]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn requests_are_answered_and_survive_a_restart_of_the_server(
    request: DirectoryRequest,
    #[future(awt)] server: Server,
) -> TestResult {
    let (node, client) = (server.node(), Arc::clone(&server.client));

    let first = client.call(&node, &request).await?;
    let address = server.stop().await?;
    tokio::time::sleep(Duration::from_millis(20)).await;
    let while_down = client.call(&node, &request).await;
    let restarted = Server::start(address).await?;
    let after_restart = client.call(&node, &request).await?;

    assert!(matches!(first, DirectoryReply::Failed { .. }), "{first:?}");
    assert!(
        matches!(while_down, Err(ClusterError::Transport(_))),
        "{while_down:?}"
    );
    assert!(
        matches!(after_restart, DirectoryReply::Failed { .. }),
        "{after_restart:?}"
    );
    restarted.stop().await?;
    Ok(())
}

/// Many requests in flight on one connection at once each get their own answer.
#[rstest]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_requests_share_one_connection(
    request: DirectoryRequest,
    #[future(awt)] server: Server,
    mut calls: JoinSet<Result<DirectoryReply, ClusterError>>,
) -> TestResult {
    (0..200)
        .map(|_| (Arc::clone(&server.client), server.node(), request.clone()))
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
    server.stop().await?;
    Ok(())
}

/// A node of another cluster configuration, or no member of the server's, is refused with
/// [`ClusterError::Incompatible`], which the cluster does not send again.
#[rstest]
#[case::stranger("intruder", &["server", "intruder"], "no member")]
#[case::other_members("client", &["server", "client", "third"], "configuration")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_node_of_another_cluster_is_refused(
    request: DirectoryRequest,
    #[future(awt)] server: Server,
    #[case] local: &str,
    #[case] names: &[&str],
    #[case] reason: &str,
) -> TestResult {
    let refused = server
        .client_of(local, names)?
        .call(&server.node(), &request)
        .await;

    assert!(
        matches!(
            &refused,
            Err(ClusterError::Incompatible { node, reason: why })
                if node.as_str() == "server" && why.contains(reason)
        ),
        "{refused:?}"
    );
    server.stop().await?;
    Ok(())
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
      b'V', b'A', b'C', b'T', 2, 8, b'p', b'o', b's', b't', b'c', b'a', b'r', b'd',
      6, b'c', b'l', b'i', b'e', b'n', b't', 0],
    "version"
)]
#[case::wrong_codec(
    &[31, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0, 0,
      b'V', b'A', b'C', b'T', 1, 4, b'r', b'k', b'y', b'v',
      6, b'c', b'l', b'i', b'e', b'n', b't', 0],
    "codec"
)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_connection_without_a_valid_hello_is_rejected_and_closed(
    #[future(awt)] server: Server,
    mut received: Vec<u8>,
    #[case] sent: &[u8],
    #[case] reason: &str,
) -> TestResult {
    let mut stream = TcpStream::connect(server.address).await?;
    stream.write_all(sent).await?;
    tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut received)).await??;

    assert!(received.len() > 17, "{received:?}");
    assert_eq!(received[12], 6, "a hello reply");
    let reply = postcard::from_bytes::<HelloReply>(&received[17..])?;
    assert!(
        matches!(&reply, HelloReply::Rejected { reason: why } if why.contains(reason)),
        "{reply:?}"
    );
    server.stop().await?;
    Ok(())
}

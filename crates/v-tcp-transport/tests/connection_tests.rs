#![allow(missing_docs)]

//! The client against a real server on a local port: requests are answered, and after the
//! server went away and came back on the same port, the client connects again.

use std::{net::SocketAddr, sync::Arc, time::Duration};

use rstest::{fixture, rstest};
use tokio::{
    net::TcpListener,
    sync::oneshot,
    task::{JoinHandle, JoinSet},
};

use v_core::{
    cluster::{
        ClusterError, ClusterNode, ClusterRegistry, DirectoryClient, DirectoryCommand,
        DirectoryReply, DirectoryRequest, NodeId,
    },
    transport::TransportEndpoint,
    virtual_actor::ActorName,
};
use v_tcp_transport::{TcpClusterClient, TcpClusterServer};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A server whose registry has no directories: every directory request is answered with a
/// failure, which is enough to see a request travel there and back.
struct Server {
    address: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<std::io::Result<()>>,
}

impl Server {
    async fn start(address: SocketAddr) -> std::io::Result<Self> {
        let listener = TcpListener::bind(address).await?;
        let address = listener.local_addr()?;
        let (stop, stopped) = oneshot::channel();
        let task = tokio::spawn(TcpClusterServer::default().serve_until(
            listener,
            ClusterRegistry::default(),
            async {
                let _ = stopped.await;
            },
        ));
        Ok(Self {
            address,
            stop,
            task,
        })
    }

    /// The server as a node of a cluster.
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
fn client() -> Arc<TcpClusterClient> {
    Arc::new(TcpClusterClient::new())
}

#[rstest]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn requests_are_answered_and_survive_a_restart_of_the_server(
    request: DirectoryRequest,
    #[future(awt)] server: Server,
    client: Arc<TcpClusterClient>,
) -> TestResult {
    let node = server.node();

    let first = client.call(&node, &request).await?;
    let address = server.stop().await?;
    tokio::time::sleep(Duration::from_millis(20)).await;
    let while_down = client.call(&node, &request).await;
    let restarted = Server::start(address).await?;
    let after_restart = client.call(&node, &request).await?;

    assert!(matches!(first, DirectoryReply::Failed { .. }), "{first:?}");
    assert!(while_down.is_err(), "{while_down:?}");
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
    client: Arc<TcpClusterClient>,
    mut calls: JoinSet<Result<DirectoryReply, ClusterError>>,
) -> TestResult {
    (0..200)
        .map(|_| (Arc::clone(&client), server.node(), request.clone()))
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

#[fixture]
fn calls() -> JoinSet<Result<DirectoryReply, ClusterError>> {
    JoinSet::new()
}

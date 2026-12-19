use std::net::SocketAddr;

use tokio::net::TcpListener;
use v_actor_derive::Message;
use v_core::cluster::{ClusterError, ClusterRegistry, NodeId};

use crate::TcpClusterServer;

/// Starts serving: `server` accepts connections on `listener` and serves the directories of
/// `registry`. Answers the address it listens at.
#[derive(Message)]
#[v_core]
#[result(Result<SocketAddr, ClusterError>)]
pub struct Serve {
    /// Bound on the runtime the connections run on.
    pub listener: TcpListener,
    /// The server, with its message routes registered.
    pub server: TcpClusterServer,
    /// The directories of the local node.
    pub registry: ClusterRegistry,
}

/// What the listener serves, for observability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenerStatus {
    /// The address it listens at, once it serves.
    pub address: Option<SocketAddr>,
    /// The peers connected after their handshake, one entry per connection.
    pub peers: Vec<NodeId>,
}

/// Asks for the [`ListenerStatus`].
#[derive(Message)]
#[v_core]
#[result(ListenerStatus)]
pub struct GetListenerStatus;

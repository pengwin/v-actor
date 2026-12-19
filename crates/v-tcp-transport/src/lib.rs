//! Binary TCP transport between the nodes of a static cluster.
//!
//! Every pair of nodes shares one persistent TCP connection with `TCP_NODELAY`, over which
//! any number of requests are in flight at once: each frame carries the id of its request,
//! and answers come back in any order. Frames have a fixed header and a payload encoded with
//! postcard; actor messages are routed by a number derived from the actor and message names
//! instead of a path. One writer task per connection writes every frame that queued up while
//! it was busy with one vectored write. The transport plays the roles of the HTTP transports
//! in a cluster: [`TcpClusterClient`] is the [`v_core::cluster::DirectoryClient`] and
//! [`v_core::cluster::MessageClient`], and [`TcpClusterServer`] serves a node.
//!
//! The parts with a life of their own are pinned actors on the runtime executor, registered by
//! [`TcpCluster::install`]: a [`PeerActor`] per other node owns the connection to it (opens
//! it, says hello, opens it again with backoff, closes it on shutdown, reports its status),
//! and the [`ListenerActor`] owns the accept loop and the inbound connections. Requests and
//! answers do not pass through them: clients write frames straight into the connection.
//!
//! Every connection opens with a handshake: the node that connects sends a [`Hello`] with the
//! protocol version, the codec, its id and the fingerprint of its cluster configuration, and
//! the server answers with a [`HelloReply`]. Nodes that differ in any of these refuse each
//! other with [`v_core::cluster::ClusterError::Incompatible`] instead of misreading frames.

#![recursion_limit = "256"]

mod client;
mod codec;
mod handshake;
mod listener;
mod peer;
mod server;
mod setup;
mod wire;

pub use client::TcpClusterClient;
pub use codec::PostcardCodec;
pub use handshake::{CODEC, Hello, HelloReply, MAGIC, PROTOCOL_VERSION, Welcome};
pub use listener::{
    GetListenerStatus, ListenerActor, ListenerActorFactory, ListenerStatus, ListenerVirtualActor,
    Serve,
};
pub use peer::{
    BACKOFF_FIRST, BACKOFF_MAX, Connect, ConnectionLost, GetPeerStatus, INCOMPATIBLE_RETRY,
    PeerActor, PeerActorFactory, PeerConnection, PeerVirtualActor, Reconnect, backoff,
};
pub use server::TcpClusterServer;
pub use setup::{RaftClientLayer, TcpCluster};
pub use wire::route_id;

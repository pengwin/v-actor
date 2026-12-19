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

mod client;
mod codec;
mod server;
mod wire;

pub use client::TcpClusterClient;
pub use codec::PostcardCodec;
pub use server::TcpClusterServer;
pub use wire::route_id;

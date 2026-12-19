//! The client side: one multiplexed connection to every other node.

mod cluster_client;
mod connection;

pub use cluster_client::TcpClusterClient;
pub use connection::Connection;

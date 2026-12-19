//! The server side: the directory protocol and messages to the instances a node hosts.

mod cluster_server;
mod route;

pub use cluster_server::{Inbound, TcpClusterServer};

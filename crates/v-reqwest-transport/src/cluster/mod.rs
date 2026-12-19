//! Client side of a static cluster node: the directory protocol and messages to instances on
//! other nodes, over HTTP.

mod client;

pub use client::ReqwestClusterClient;

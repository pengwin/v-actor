//! Raft messages between nodes: what goes on the wire and the openraft network over a
//! [`v_core::cluster::RaftClient`].

mod peers;
mod wire;

pub use peers::RaftPeers;
pub use wire::{AppendReply, ChangeError, RaftRequest, RaftResponse};

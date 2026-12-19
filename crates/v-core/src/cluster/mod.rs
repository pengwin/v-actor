//! Static cluster of nodes: who they are and which node owns the directory entry of an id.
//!
//! A [`ClusterConfig`] lists every node of the cluster with the endpoint it is reached at,
//! and names the local one. The list is fixed for the life of the cluster: nodes neither
//! join nor leave. The owner of an id is the node that keeps its directory entry; every node
//! computes it alone and gets the same answer, since [`ClusterConfig::owner`] depends only on
//! the actor type, the serialized id and the set of node ids, through a hash that is the same
//! on every platform and in every build.

mod config;
#[cfg(test)]
mod config_tests;
mod error;
mod hash;
#[cfg(test)]
mod hash_tests;

pub use config::{ClusterConfig, ClusterNode, NodeId};
pub use error::ClusterError;
pub use hash::{key_hash, rendezvous_score};

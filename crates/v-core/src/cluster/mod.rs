//! Static cluster of nodes: placement of virtual actors on any node through owner nodes.
//!
//! A [`ClusterConfig`] lists every node of the cluster with the endpoint it is reached at,
//! and names the local one. The list is fixed for the life of the cluster: nodes neither
//! join nor leave. The owner of an id is the node that keeps its directory entry; every node
//! computes it alone and gets the same answer, since [`ClusterConfig::owner`] depends only on
//! the actor type, the serialized id and the set of node ids, through a hash that is the same
//! on every platform and in every build.
//!
//! Which of the nodes take part at a time is the [`Membership`], decided by consensus among
//! the voters of the configuration through a [`MembershipConsensus`]; the directory does not
//! follow it yet. A member acts only while it holds its [`Lease`]: a directory given the lease
//! refuses to own and to host without it, and stops its instances when the node fences itself.
//!
//! [`ClusterDirectory`] is the directory of one actor type on one node: the owner of the ids
//! that hash to the node, and the host of the instances the owners place on it. Owners and
//! hosts talk by the protocol of `v_verified_core::cluster::RemoteSystem` through a
//! [`DirectoryClient`]; [`ClusterAddress`] sends to an id from any node through a
//! [`MessageClient`]. [`ClusterRegistry`] gives a server transport the directories of a node.

mod address;
mod client;
mod codec;
mod config;
#[cfg(test)]
mod config_tests;
mod directory;
mod error;
mod hash;
#[cfg(test)]
mod hash_tests;
mod host;
mod lease;
mod lease_settings;
#[cfg(test)]
mod lease_tests;
mod membership;
mod owner;
mod peer;
mod protocol;
mod registry;

pub use address::ClusterAddress;
pub use client::{DirectoryClient, MessageClient};
pub use codec::{Codec, JsonCodec};
pub use config::{ClusterConfig, ClusterNode, DEFAULT_VOTERS, MAX_VOTERS, NodeId};
pub use directory::{ClusterDirectory, ClusterPlacement};
pub use error::ClusterError;
pub use hash::{key_hash, rendezvous_score};
pub use lease::{FenceHook, Lease, LeaseState};
pub use lease_settings::LeaseSettings;
pub use membership::{
    Member, Membership, MembershipConsensus, MembershipConsensusFactory, MembershipEvent,
    MembershipListener, MembershipStatus, RaftClient, RaftInbox,
};
pub use peer::{PeerState, PeerStatus};
pub use protocol::{
    DirectoryCommand, DirectoryReply, DirectoryRequest, HostedMessage, HostedReply,
};
pub use registry::ClusterRegistry;

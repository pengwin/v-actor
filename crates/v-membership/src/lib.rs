//! Consensus on the membership of a v-actor cluster, through Raft ([openraft]).
//!
//! Consensus decides only which nodes take part in the cluster and which of them vote: a small
//! fixed set of voters from the configuration, the other nodes learners that follow without
//! voting. Every committed change starts a new epoch ([`v_core::cluster::Membership`]). No
//! activation of an actor goes through consensus.
//!
//! [`RaftMembershipFactory`] starts the consensus of a node for its cluster actor, which owns
//! it: the core of openraft runs on the executor thread of the cluster actor (the
//! `single-threaded` runtime of openraft spawns its tasks with `spawn_local` there). The log
//! and the state machine are kept in memory: a node that restarts comes back with nothing and
//! joins again as a new incarnation, and a cluster that restarts as a whole starts again from
//! its configuration. Messages between nodes go through the [`v_core::cluster::RaftClient`]
//! of a transport, encoded with postcard.

// Openraft runs here with its `single-threaded` runtime on the executor thread of the cluster
// actor, whose futures are `!Send` by design: the storage and the state machine are shared
// through `Rc`, as in v-runtime, which allows this lint for the same reason.
#![allow(clippy::future_not_send)]

mod consensus;
mod lease;
mod log;
mod network;
mod state_machine;
mod types;

pub use consensus::{RaftMembership, RaftMembershipFactory, RaftSettings};
pub use lease::LeaderLeases;
pub use network::{RaftRequest, RaftResponse};
pub use types::{MembershipCommand, MembershipTypes};

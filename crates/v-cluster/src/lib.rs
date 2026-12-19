//! Cluster runtime of v-actor: nodes and their configuration, owners of ids and the directory
//! protocol between owners and hosts, membership epochs and leases. `v-core` stays the
//! single-node core this crate builds on.

// The same exceptions as `v-core`, whose code this was: futures of generic actors are not `Send`
// for every actor type, and some methods stay non-const to keep their signatures free to change.
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::missing_const_for_fn)]
#![allow(clippy::future_not_send)]

mod cluster;

pub use cluster::*;

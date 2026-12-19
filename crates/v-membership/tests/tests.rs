#![allow(missing_docs, clippy::future_not_send)]
#![recursion_limit = "256"]

//! Nodes of a cluster on local ports, each with its own runtime and the TCP transport, whose
//! cluster actors agree on membership through Raft and keep leases.

#[path = "membership/nodes.rs"]
mod nodes;

#[path = "membership/membership_tests.rs"]
mod membership_tests;

#[path = "membership/lease_tests.rs"]
mod lease_tests;

#[path = "membership/clocks.rs"]
mod clocks;

#[path = "membership/lease_timing_tests.rs"]
mod lease_timing_tests;

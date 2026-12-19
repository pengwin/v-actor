//! Leases of the members as the leader keeps them, without I/O: which members it may remove.

mod leader_leases;
#[cfg(test)]
mod leader_leases_tests;

pub use leader_leases::LeaderLeases;

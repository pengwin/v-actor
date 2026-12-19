//! The benchmark groups: activation of actors, throughput of one actor, actors placed through
//! a directory, messages between cluster nodes by transport, plain tokio baseline.

mod activation;
mod baseline;
mod directory;
mod raw_actor;
mod remote;
mod suite;
mod throughput;

pub use suite::run;

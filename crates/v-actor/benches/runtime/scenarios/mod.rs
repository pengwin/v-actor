//! The benchmark groups: activation of actors, throughput of one actor, actors placed through
//! a directory, plain tokio baseline.

mod activation;
mod baseline;
mod directory;
mod raw_actor;
mod suite;
mod throughput;

pub use suite::run;

//! The benchmark groups: activation of actors, throughput of one actor, plain tokio baseline.

mod activation;
mod baseline;
mod raw_actor;
mod suite;
mod throughput;

pub use suite::run;

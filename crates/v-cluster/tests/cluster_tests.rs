#![cfg(test)]
#![allow(missing_docs)]
#![recursion_limit = "256"]
#![allow(clippy::future_not_send)]

mod actors;

#[path = "cluster/memory_net.rs"]
mod memory_net;

#[path = "cluster/test_cluster.rs"]
mod test_cluster;

#[path = "cluster/cluster_directory.rs"]
mod cluster_directory;

#[path = "cluster/cluster_epochs.rs"]
mod cluster_epochs;

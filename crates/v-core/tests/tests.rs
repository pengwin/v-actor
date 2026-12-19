#![cfg(test)]
#![allow(missing_docs)]
#![recursion_limit = "256"]
#![allow(clippy::future_not_send)]

mod actors;

#[path = "executor/round_robbin_executor_test.rs"]
mod round_robbin_executor_test;

#[path = "executor/single_threaded_executor_test.rs"]
mod single_threaded_executor;

#[path = "registry/virtual_actor_registry.rs"]
mod virtual_actor_registry;

#[path = "registry/single_instance.rs"]
mod single_instance;

#[path = "address/local_address.rs"]
mod local_address;

#[path = "address/addr.rs"]
mod addr;

#[path = "mailbox/mod.rs"]
mod mailbox;

#[path = "directory/sharded_directory.rs"]
mod sharded_directory;

#[path = "cluster/memory_net.rs"]
mod memory_net;

#[path = "cluster/test_cluster.rs"]
mod test_cluster;

#[path = "cluster/cluster_directory.rs"]
mod cluster_directory;

#[path = "cluster/cluster_epochs.rs"]
mod cluster_epochs;

//! Tests of the built-in runtime actors.

#[path = "gc/gc_actor_test.rs"]
mod gc_actor_test;

#[path = "gc/garbage_collector_test.rs"]
mod garbage_collector_test;

#[path = "node/node_actor_test.rs"]
mod node_actor_test;

#[path = "cluster/cluster_actor_test.rs"]
mod cluster_actor_test;

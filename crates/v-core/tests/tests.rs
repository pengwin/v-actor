#![allow(missing_docs)]

mod actors;

#[path = "executor/single_threaded_executor_test.rs"]
mod single_threaded_executor;

#[path = "registry/virtual_actor_registry.rs"]
mod virtual_actor_registry;

#[path = "local_address/tests.rs"]
mod local_address;

#[path = "mailbox/mod.rs"]
mod mailbox;

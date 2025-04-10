#![allow(missing_docs)]

mod actors;

#[path = "executor/single_threaded_executor_test.rs"]
mod single_threaded_executor;

#[path = "registry/virtual_actor_registry.rs"]
mod virtual_actor_registry;

#[path = "mailbox/mod.rs"]
mod mailbox;

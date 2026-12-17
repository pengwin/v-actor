#![allow(missing_docs)]
#![allow(clippy::future_not_send)]
#![recursion_limit = "256"]

mod test_actors;

#[path = "builder/builder_test.rs"]
mod builder;

#[path = "actors/mod.rs"]
mod actors;

//! V-Runtime crate. Contains actor runtime and related actors.

// Lints
#![allow(clippy::missing_const_for_fn)]

pub mod actors;
mod builder;
mod on_activation;
mod v_runtime;

pub use builder::{ActorRegistryBuilder, VRuntimeBuilder};
pub use v_runtime::VRuntime;

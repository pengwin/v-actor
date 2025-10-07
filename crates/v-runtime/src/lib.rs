//! V-Runtime crate. Contains actor runtime and related actors.

#![recursion_limit = "256"]
// Lints
#![allow(clippy::missing_const_for_fn)]
#![allow(clippy::future_not_send)]

pub mod actors;
mod builder;
mod node_name;
mod on_activation;
mod v_runtime;

pub use v_core::runtime::*; // re-export v-core runtime

pub use builder::{ActorRegistryBuilder, VRuntimeBuilder};
pub use node_name::{NodeName, acr_str_literal, name_literal};
pub use v_runtime::VRuntime;

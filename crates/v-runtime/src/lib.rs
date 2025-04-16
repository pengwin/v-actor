//! V-Runtime crate. Contains actor runtime and related actors.

pub mod actors;
mod builder;
mod on_activation;
mod v_runtime;

pub use builder::VRuntimeBuilder;
pub use v_runtime::VRuntime;

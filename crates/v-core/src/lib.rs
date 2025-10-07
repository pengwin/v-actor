//! `v-core`: Core primitives for the `v-actor` framework
//!
//! This crate provides the fundamental abstractions and utilities used by the `v-actor` ecosystem.
//! It is not intended to be used directly by end-users and re-exported by `v-actor` crate.

// Allow lints
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::missing_const_for_fn)]
#![allow(clippy::future_not_send)]

// Re-exported modules
pub mod actor;
pub mod actor_handle;
pub mod address;
pub mod context;
pub mod executor;
pub mod mailbox;
pub mod message;
pub mod placement;
pub mod registry;
pub mod runtime;
pub mod transport;
pub mod utils;
pub mod virtual_actor;

// Internal modules
mod actor_runner;

/// Default async runtime
pub type DefaultRuntime = v_tokio_runtime::TokioRuntime;

// Re-export modules

/// Version of the crate
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

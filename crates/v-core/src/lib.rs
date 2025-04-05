//! `v-core`: Core primitives for the `v-actor` framework
//!
//! This crate provides the fundamental abstractions and utilities used by the `v-actor` ecosystem.
//! It is not intended to be used directly by end-users and re-exported by `v-actor` crate.

// Allow lints
#![allow(clippy::module_name_repetitions)]

// Re-exported modules
pub mod actor;
pub mod context;
pub mod executor;
pub mod mailbox;
pub mod message;
pub mod registry;
pub mod runtime;
pub mod virtual_actor;

// Internal modules
mod actor_runner;
mod utils;

// Re-export modules

/// Version of the crate
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {

    #[test]
    const fn test_actor() {
        // TODO: Implement actual actor tests
    }
}

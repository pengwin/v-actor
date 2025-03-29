//! `v-core`: Core primitives for the `v-actor` framework
//!
//! This crate provides the fundamental abstractions and utilities used by the `v-actor` ecosystem.
//! It is not intended to be used directly by end-users and re-exported by `v-actor` crate.

// Allow lints
#![allow(clippy::module_name_repetitions)]

// Modules
pub mod actor;

// Re-export modules

/// Version of the crate
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {
        assert_eq!(2 + 2, 4);
    }
}

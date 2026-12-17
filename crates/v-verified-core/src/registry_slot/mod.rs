//! Activation slot state machine of a single virtual actor id.
//!
//! Extracted from the `ActorRegistry` of `v-core` for formal verification in Lean 4 via Aeneas.

mod machine;
#[cfg(test)]
mod machine_tests;
mod slot;

pub use machine::*;
pub use slot::*;

//! Round-robin index scheduling core.
//!
//! Extracted from `v-core` for formal verification in Lean 4 via Aeneas.

mod scheduler;
#[cfg(test)]
mod scheduler_tests;
mod step;
#[cfg(test)]
mod step_tests;

pub use scheduler::*;
pub use step::*;

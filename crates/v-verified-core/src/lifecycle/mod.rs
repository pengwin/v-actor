//! Actor lifecycle state, its monotonic flag set and the mailbox send and retry policy.
//!
//! Extracted from `v-core` for formal verification in Lean 4 via Aeneas.

mod flags;
#[cfg(test)]
mod flags_tests;
mod send_policy;
#[cfg(test)]
mod send_policy_tests;
mod state;
#[cfg(test)]
mod state_tests;

pub use flags::*;
pub use send_policy::*;
pub use state::*;

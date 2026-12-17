//! Activation slot state machine of a single virtual actor id.
//!
//! `SlotSystem` pairs the slot with the instance it tracks and states the guarantee the slot
//! exists for: an id never has two instances.
//!
//! Extracted from the `ActorRegistry` of `v-core` for formal verification in Lean 4 via Aeneas.

mod machine;
#[cfg(test)]
mod machine_tests;
mod slot;
mod system;
#[cfg(test)]
mod system_tests;

pub use machine::*;
pub use slot::*;
pub use system::*;

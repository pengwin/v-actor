//! Activation slot state machine of a single virtual actor id.
//!
//! `SlotPlan` spells out everything the driver does for an event, so the driver decides nothing.
//! `SlotPlan::audit` checks what the driver observed against what the model guarantees.
//! `SlotSystem` pairs the slot with the instance it tracks and states the guarantee the slot
//! exists for: an id never has two instances.
//!
//! Extracted from the `ActorRegistry` of `v-core` for formal verification in Lean 4 via Aeneas.

mod audit;
#[cfg(test)]
mod audit_tests;
mod machine;
#[cfg(test)]
mod machine_tests;
mod plan;
#[cfg(test)]
mod plan_tests;
mod slot;
mod system;
#[cfg(test)]
mod system_tests;

pub use audit::*;
pub use machine::*;
pub use plan::*;
pub use slot::*;
pub use system::*;

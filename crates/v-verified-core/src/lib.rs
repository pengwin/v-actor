//! Pure Sans-IO state machines and core algorithms extracted from `v-core`
//! for formal verification in Lean 4 via Aeneas.

pub mod address_retry;
pub mod cluster;
pub mod directory;
pub mod executor_start;
pub mod lifecycle;
pub mod poll;
pub mod registry_slot;
pub mod round_robin;
pub mod shutdown;

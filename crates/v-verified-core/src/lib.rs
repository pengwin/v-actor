//! Pure Sans-IO state machines and core algorithms extracted from `v-core`
//! for formal verification in Lean 4 via Aeneas.

/// Pure actor lifecycle state machine and mailbox send/retry policy.
pub mod lifecycle;
/// Pure Sans-IO virtual actor activation slot state machine.
pub mod registry_slot;
/// Pure round-robin index scheduling core.
pub mod round_robin;

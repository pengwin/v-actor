//! Pure Sans-IO state machines and core algorithms extracted from `v-core`
//! for formal verification in Lean 4 via Aeneas.

/// Pure Sans-IO actor reference acquisition and retry state machine.
pub mod address_retry;
/// Pure Sans-IO executor startup race resolution and mailbox capacity validation.
pub mod executor_start;
/// Pure actor lifecycle state machine and mailbox send/retry policy.
pub mod lifecycle;
/// Pure Sans-IO polling budget state machine.
pub mod poll;
/// Pure Sans-IO virtual actor activation slot state machine.
pub mod registry_slot;
/// Pure round-robin index scheduling core.
pub mod round_robin;
/// Pure Sans-IO runtime shutdown orchestrator and wait tally.
pub mod shutdown;

//! Garbage collection policy: idle detection and eviction decisions.

mod observation;
mod policy;
#[cfg(test)]
mod policy_tests;

pub use observation::*;
pub use policy::*;

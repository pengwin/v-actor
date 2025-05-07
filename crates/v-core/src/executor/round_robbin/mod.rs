//! Round-robbin executor
//!
//! This module contains the implementation of the round-robbin executor.
//! It distributes the tasks between n threads in a round-robbin fashion.

mod executor;
mod factory;
mod orchestrator_actor;
mod params;

/// re-export
pub use executor::RoundRobbinExecutor;
pub use factory::RoundRobbinExecutorFactory;
pub use params::RoundRobbinExecutorParams;

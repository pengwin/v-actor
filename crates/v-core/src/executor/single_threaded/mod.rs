//! Single-threaded executor module
//!
//! This module contains the single-threaded executor for the actor.
//! It is responsible for executing the actors in a single thread.

mod executor;
mod factory;
mod params;

pub use executor::SingleThreadedExecutor;
/// re-export
pub use params::SingleThreadedExecutorParams;

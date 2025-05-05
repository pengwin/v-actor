//! Single-threaded executor module
//! 
//! This module contains the single-threaded executor for the actor.
//! It is responsible for executing the actors in a single thread.

mod params;
mod executor;
mod factory;

/// re-export
pub use params::SingleThreadedExecutorParams;
pub use executor::SingleThreadedExecutor;
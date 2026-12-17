//! Abstraction of an executor that runs tasks on the current thread.

mod error;
mod executor_trait;
mod handler;
mod spawner;

pub use error::LocalTaskHandleError;
pub use executor_trait::*;
pub use handler::LocalTaskHandle;
pub use spawner::LocalSpawner;

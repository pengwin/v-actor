//! Abstraction of an executor that runs a future on a dedicated thread.

mod error;
mod executor_trait;

pub use self::error::ThreadExecutorError;
pub use executor_trait::*;

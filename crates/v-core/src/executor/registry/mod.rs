//! Registry that starts executors on demand.

mod builder;
mod error;
mod executor_registry;
mod types;

pub use builder::ExecutorRegistryBuilder;
pub use error::ExecutorsRegistryError;
pub use executor_registry::*;

//! This module contains the executor for the actor.

mod error;
mod executor_trait;
mod factory;
mod handle;
mod join_handle;
mod name_type;
pub mod registry;
pub mod round_robbin;
pub mod single_threaded;

pub use error::ExecutorError;
pub use executor_trait::*;
pub use factory::{BoxedExecutorFactory, ExecutorFactory};
pub use handle::*;
pub use join_handle::ExecutorJoinHandle;
pub use name_type::{ExecutorName, name_literal};

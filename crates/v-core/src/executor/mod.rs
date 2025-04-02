//! This module contains the executor for the actor.

mod error;
mod handler;
mod single_threaded_executor;
mod types;
mod join_handle;

use v_core_runtime::Runtime;

pub use error::ExecutorError;

pub use handler::*;
pub use single_threaded_executor::*;
pub use join_handle::ExecutorJoinHandle;


/// Actor executor trait.
pub trait Executor<R: Runtime>: Send {
    /// Starts the executor.
    fn start(&mut self) -> impl Future<Output = Result<(ExecutorHandler<R>, ExecutorJoinHandle<R>), ExecutorError>>;
}

//! This module contains the executor for the actor.

mod error;
mod handle;
mod join_handle;
mod single_threaded_executor;
mod types;

use v_async_runtime::AsyncRuntime;

pub use error::ExecutorError;

pub use handle::*;
pub use join_handle::ExecutorJoinHandle;
pub use single_threaded_executor::*;

use crate::context::RuntimeContext;

/// Actor executor trait.
pub trait Executor<R: AsyncRuntime>: Send {
    /// Starts the executor.
    fn start(
        &mut self,
        context: &RuntimeContext<R>,
    ) -> impl Future<Output = Result<(ExecutorHandle<R>, ExecutorJoinHandle<R>), ExecutorError>>;
}

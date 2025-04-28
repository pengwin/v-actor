//! This module contains the executor for the actor.

mod error;
mod handle;
mod join_handle;
mod single_threaded_executor;
mod types;

/// exported mods
pub mod registry;

use v_async_runtime::AsyncRuntime;

pub use error::ExecutorError;

pub use handle::*;
pub use join_handle::ExecutorJoinHandle;
pub use single_threaded_executor::{SingleThreadedExecutor, SingleThreadedExecutorParams};
pub use types::ExecutorName;

use crate::{context::RuntimeContext, utils::BoxedSendFuture};

/// Type alias for the result of starting an executor.
pub type ResultFuture<'a, R> =
    BoxedSendFuture<'a, Result<(ExecutorHandle<R>, ExecutorJoinHandle<R>), ExecutorError>>;

/// Actor executor trait.
pub trait Executor<R: AsyncRuntime>: Send {
    /// Starts the executor.
    fn start<'async_trait>(
        &'async_trait self,
        context: &'async_trait RuntimeContext<R>,
    ) -> ResultFuture<'async_trait, R>
    where
        Self: 'async_trait;
}

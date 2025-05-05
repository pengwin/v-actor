//! This module contains the executor for the actor.

mod error;
mod handle;
mod join_handle;
mod types;
mod factory;

/// exported mods
pub mod registry;
pub mod single_threaded;

use v_async_runtime::AsyncRuntime;

pub use error::ExecutorError;

pub use handle::*;
pub use join_handle::ExecutorJoinHandle;
pub use types::ExecutorName;
pub use factory::{ExecutorFactory, BoxedExecutorFactory};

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

//! This module contains the executor for the actor.

mod error;
mod factory;
mod handle;
mod join_handle;
mod name_type;
mod types;

/// exported mods
pub mod registry;
pub mod round_robbin;
pub mod single_threaded;

use v_async_runtime::AsyncRuntime;

pub use error::ExecutorError;

pub use factory::{BoxedExecutorFactory, ExecutorFactory};
pub use handle::*;
pub use join_handle::ExecutorJoinHandle;
pub use name_type::{ExecutorName, name_literal};

use crate::{
    context::{RequestContext, RuntimeContext},
    utils::BoxedSendFuture,
};

/// Type alias for the result of starting an executor.
pub type ResultFuture<'a, R> =
    BoxedSendFuture<'a, Result<(ExecutorHandle<R>, ExecutorJoinHandle<R>), ExecutorError>>;

/// Actor executor trait.
pub trait Executor<R: AsyncRuntime>: Send {
    /// Starts the executor.
    fn start<'async_trait>(
        &'async_trait self,
        request_context: &'async_trait RequestContext<R>,
        context: &'async_trait RuntimeContext<R>,
    ) -> ResultFuture<'async_trait, R>
    where
        Self: 'async_trait;
}

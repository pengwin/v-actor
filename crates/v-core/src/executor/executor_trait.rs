use super::{ExecutorError, ExecutorHandle, ExecutorJoinHandle};
use crate::{context::RequestContext, runtime::RuntimeRef, utils::BoxedSendFuture};

/// Type alias for the result of starting an executor.
pub type ResultFuture<'a> =
    BoxedSendFuture<'a, Result<(ExecutorHandle, ExecutorJoinHandle), ExecutorError>>;

/// Actor executor trait.
pub trait Executor: Send {
    /// Starts the executor.
    fn start<'async_trait>(
        &'async_trait self,
        request_context: &'async_trait RequestContext,
        context: &'async_trait RuntimeRef,
    ) -> ResultFuture<'async_trait>
    where
        Self: 'async_trait;
}

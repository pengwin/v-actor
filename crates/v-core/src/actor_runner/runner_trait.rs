use v_async_runtime::AsyncRuntime;

use crate::utils::BoxedFuture;

use super::error::ActorRunnerError;

/// Represents entity which can be used to run virtual actor on the executor.
pub trait VirtualActorRunner<R: AsyncRuntime>: Send {
    /// Runs the . Returns a future which can be send to executor.
    fn run<'async_trait>(
        &'async_trait mut self,
    ) -> BoxedFuture<'async_trait, Result<(), ActorRunnerError>>
    where
        Self: 'async_trait;
}

use futures_lite::future::BoxedLocal;
use v_async_runtime::AsyncRuntime;

use crate::context::ActorContext;

use super::error::ActorRunnerError;

/// Represents entity which can be used to run virtual actor on the executor.
pub trait VirtualActorRunner<R: AsyncRuntime>: Send {
    /// Runs the . Returns a future which can be send to executor.
    fn run(&mut self, ctx: ActorContext<R>) -> BoxedLocal<Result<(), ActorRunnerError>>;
}

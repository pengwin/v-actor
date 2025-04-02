use futures_lite::future::BoxedLocal;
use v_core_runtime::Runtime;

use super::error::ActorRunnerError;

/// Represents entity which can be used to run virtual actor on the executor.
pub trait VirtualActorRunner<R: Runtime>: Send {
    /// Runs the . Returns a future which can be send to executor.
    fn run(&mut self) -> BoxedLocal<Result<(), ActorRunnerError>>;
}

use v_async_runtime::AsyncRuntime;
use v_core::{local_address::LocalActorAddress, virtual_actor::VirtualActor};
use v_runtime::VRuntime;

use super::errors::ActorRuntimeError;

/// The state of the transport layer.
pub struct TransportState<R: AsyncRuntime> {
    /// The runtime used by the transport layer.
    runtime: VRuntime<R>,
}

impl<R: AsyncRuntime> Clone for TransportState<R> {
    fn clone(&self) -> Self {
        Self {
            runtime: self.runtime.clone(),
        }
    }
}

impl<R: AsyncRuntime> TransportState<R> {
    /// Creates a new [`TransportState`] with the given runtime.
    pub fn new(runtime: &VRuntime<R>) -> Self {
        Self {
            runtime: runtime.clone(),
        }
    }

    /// Returns an actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    #[allow(clippy::result_large_err)]
    pub fn addr<A>(&self, id: &A::Id) -> Result<LocalActorAddress<R, A>, ActorRuntimeError>
    where
        A: VirtualActor,
    {
        let res = self.runtime.local_addr::<A>(id)?;
        Ok(res)
    }
}

use v_async_runtime::AsyncRuntime;
use v_core::{address::LocalActorAddress, virtual_actor::VirtualActor};
use v_runtime::VRuntime;

use super::errors::ActorRuntimeError;

/// The state of the transport layer.
pub struct TransportState {
    /// The runtime used by the transport layer.
    runtime: VRuntime,
}

impl Clone for TransportState {
    fn clone(&self) -> Self {
        Self {
            runtime: self.runtime.clone(),
        }
    }
}

impl TransportState {
    /// Creates a new [`TransportState`] with the given runtime.
    #[must_use]
    pub fn new(runtime: &VRuntime) -> Self {
        Self {
            runtime: runtime.clone(),
        }
    }

    /// Returns an actor address for the given actor id.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub fn addr<A>(&self, id: &A::Id) -> Result<LocalActorAddress< A>, ActorRuntimeError>
    where
        A: VirtualActor,
    {
        let res = self.runtime.local_addr::<A>(id)?;
        Ok(res)
    }
}

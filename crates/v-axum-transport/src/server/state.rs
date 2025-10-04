use v_core::{
    address::LocalActorAddress,
    message::MessageName,
    virtual_actor::{ActorAddressError, VirtualActor},
};
use v_runtime::VRuntime;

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
    pub fn addr<A>(
        &self,
        id: &A::Id,
        message_name: &MessageName,
    ) -> Result<LocalActorAddress<A>, ActorAddressError>
    where
        A: VirtualActor,
    {
        let res = self
            .runtime
            .local_addr::<A>(id)
            .map_err(|e| ActorAddressError::from_activation_err::<A>(id, message_name, e))?;
        Ok(res)
    }
}

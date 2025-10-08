use v_core::{
    address::LocalActorAddress,
    message::MessageName,
    runtime::RuntimeRef,
    virtual_actor::{ActorAddressError, VirtualActor},
};
use v_runtime::VRuntime;

/// The state of the transport layer.
#[derive(Clone)]
pub struct TransportState {
    /// The runtime context used by the transport layer.
    ctx: RuntimeRef,
}

impl TransportState {
    /// Creates a new [`TransportState`] with the given runtime.
    #[must_use]
    pub fn new(handle: &VRuntime) -> Self {
        Self {
            ctx: handle.weak(),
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
            .ctx
            .local_addr::<A>(id)
            .map_err(|e| ActorAddressError::from_activation_err::<A>(id, message_name, e))?;
        Ok(res)
    }
}

use v_core::{
    address::LocalActorAddress,
    context::{Handle},
    runtime::RuntimeContext,
    message::MessageName,
    virtual_actor::{ActorAddressError, VirtualActor},
};

/// The state of the transport layer.
#[derive(Clone)]
pub struct TransportState {
    /// The runtime context used by the transport layer.
    ctx: RuntimeContext,
}

impl TransportState {
    /// Creates a new [`TransportState`] with the given runtime.
    #[must_use]
    pub fn new<H: Handle<Context = RuntimeContext>>(handle: &H) -> Self {
        Self {
            ctx: handle.create_context(),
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

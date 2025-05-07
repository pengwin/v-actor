use v_async_runtime::AsyncRuntime;

use crate::{
    address::ActorAddress, registry::ActorActivationError, utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

/// Actor placement strategy trait
pub trait ActorPlacementStrategy<R: AsyncRuntime, A: VirtualActor>: Send + Sync {
    /// Activate actor address
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    /// See [`ActorAddressError`]
    fn activate_actor<'a>(
        &'a self,
        id: &'a A::Id,
    ) -> BoxedSendFuture<'a, Result<ActorAddress<R, A>, ActorActivationError>>
    where
        Self: 'a;
}

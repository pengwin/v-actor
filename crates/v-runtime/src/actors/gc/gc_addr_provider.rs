use v_async_runtime::AsyncRuntime;
use v_core::{
    context::{ActorContext, RuntimeContext},
    registry::ActorActivationError,
    virtual_actor::VirtualActor,
};

use crate::VRuntime;

use super::{GcAddr, virtual_actor::GcVirtualActor};

/// Provider trait for [`GcAddrProvider`]
pub trait GcAddrProvider<R: AsyncRuntime> {
    /// Returns the address of the garbage collector actor.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    fn gc_addr<A: VirtualActor>(&self) -> Result<GcAddr<R, A>, ActorActivationError>;
}

impl<R: AsyncRuntime> GcAddrProvider<R> for VRuntime<R> {
    fn gc_addr<A: VirtualActor>(&self) -> Result<GcAddr<R, A>, ActorActivationError> {
        let local_addr = self.addr::<GcVirtualActor>(A::name().to_string())?;
        Ok(GcAddr::<R, A>::new(local_addr))
    }
}

impl<R: AsyncRuntime> GcAddrProvider<R> for ActorContext<R> {
    fn gc_addr<A: VirtualActor>(&self) -> Result<GcAddr<R, A>, ActorActivationError> {
        let local_addr = self.addr::<GcVirtualActor>(A::name().to_string(), None)?;
        Ok(GcAddr::<R, A>::new(local_addr))
    }
}

impl<R: AsyncRuntime> GcAddrProvider<R> for RuntimeContext<R> {
    fn gc_addr<A: VirtualActor>(&self) -> Result<GcAddr<R, A>, ActorActivationError> {
        let local_addr = self.addr::<GcVirtualActor>(A::name().to_string(), None)?;
        Ok(GcAddr::<R, A>::new(local_addr))
    }
}

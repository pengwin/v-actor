use v_async_runtime::AsyncRuntime;
use v_core::{
    context::RuntimeContext, registry::ActorActivationError, virtual_actor::VirtualActor,
};

use crate::VRuntime;

use super::{GcAddr, virtual_actor::GcVirtualActor};

/// Provider trait for [`GcAddrProvider`]
pub trait GcAddrProvider {
    /// Returns the address of the garbage collector actor.
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    fn gc_addr<A: VirtualActor>(&self) -> Result<GcAddr< A>, ActorActivationError>;
}

impl GcAddrProvider for VRuntime {
    fn gc_addr<A: VirtualActor>(&self) -> Result<GcAddr< A>, ActorActivationError> {
        let local_addr = self.local_addr::<GcVirtualActor<A>>(&A::name())?;
        Ok(GcAddr::< A>::new(local_addr))
    }
}

impl GcAddrProvider for RuntimeContext {
    fn gc_addr<A: VirtualActor>(&self) -> Result<GcAddr< A>, ActorActivationError> {
        let local_addr = self.local_addr::<GcVirtualActor<A>>(&A::name())?;
        Ok(GcAddr::< A>::new(local_addr))
    }
}

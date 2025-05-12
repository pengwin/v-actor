use v_async_runtime::AsyncRuntime;

use crate::{
    message::HandleBy,
    virtual_actor::{ActorName, VirtualActor},
};

use super::ActorWithId;

type ActorId<A> = <A as VirtualActor>::Id;

/// Trait for [`VirtualActor`] implementation
pub trait Actor<R: AsyncRuntime>:
    ActorWithId<R, ActorId<Self::VirtualActor>> + Sized + 'static
where
    <Self::VirtualActor as VirtualActor>::Envelope<R>: HandleBy<R, Self>,
{
    /// The implemented [`VirtualActor`] type
    type VirtualActor: VirtualActor;

    /// The name of the actor
    fn name() -> ActorName;

    /// Executes this on actor shutdown
    fn on_shutdown(&mut self) -> impl Future<Output = ()> {
        std::future::ready(())
    }
}

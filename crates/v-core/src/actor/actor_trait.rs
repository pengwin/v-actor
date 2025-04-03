use v_async_runtime::AsyncRuntime;

use crate::{
    message::HandleBy,
    virtual_actor::{ActorName, VirtualActor},
};

use super::{ActorFactory, ActorWithId};

type ActorId<A> = <A as VirtualActor>::Id;

/// Trait for [`VirtualActor`] implementation
pub trait Actor<R: AsyncRuntime>:
    ActorWithId<R, ActorId<Self::VirtualActor>> + Sized + 'static
where
    <Self::VirtualActor as VirtualActor>::Envelope<R>: HandleBy<R, Self>,
{
    /// The implemented [`VirtualActor`] type
    type VirtualActor: VirtualActor;
    /// The factory type used to create the actor
    type Factory: ActorFactory<R, Actor = Self>;

    /// The name of the actor
    fn name() -> ActorName;
}

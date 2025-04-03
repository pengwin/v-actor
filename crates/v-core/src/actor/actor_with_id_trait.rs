use v_async_runtime::AsyncRuntime;

use crate::{
    message::HandleBy,
    virtual_actor::{ActorId, VirtualActor},
};

use super::Actor;

/// Trait for [Actor] with [`ActorId`]
pub trait ActorWithId<R: AsyncRuntime, I: ActorId> {
    /// The Id of the actor
    fn id(&self) -> &I;
}

impl<T, R, A> ActorWithId<R, ()> for T
where
    T: Actor<R, VirtualActor = A>,
    <A as VirtualActor>::Envelope<R>: HandleBy<R, Self>,
    A: VirtualActor<Id = ()>,
    R: AsyncRuntime,
{
    fn id(&self) -> &() {
        &()
    }
}

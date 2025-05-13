use v_async_runtime::AsyncRuntime;

use crate::{
    message::HandleBy,
    virtual_actor::{ActorId, VirtualActor},
};

use super::Actor;

/// Trait for [Actor] with [`ActorId`]
pub trait ActorWithId< I: ActorId> {
    /// The Id of the actor
    fn id(&self) -> &I;
}

impl<T, A> ActorWithId< ()> for T
where
    T: Actor< VirtualActor = A>,
    <A as VirtualActor>::Envelope: HandleBy< Self>,
    A: VirtualActor<Id = ()>,
    
{
    fn id(&self) -> &() {
        &()
    }
}

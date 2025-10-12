use crate::{
    actor::{Actor, ActorParameters},
    runtime::RuntimeRef,
    virtual_actor::VirtualActor,
};

use super::context::ActorContext;

/// Trait for creating an [`ActorContext`] for a given actor type
pub trait ActorWithContext<A: Actor> {
    /// Creates a new [`ActorContext`] for this actor type
    fn new_ctx(
        id: &<A::VirtualActor as VirtualActor>::Id,
        params: &ActorParameters,
        runtime: &RuntimeRef,
    ) -> ActorContext<A::VirtualActor> {
        ActorContext::<A::VirtualActor>::new::<A>(id, params, runtime)
    }
}

/// blanket impl for all actors
impl<T> ActorWithContext<T> for T where T: Actor {}

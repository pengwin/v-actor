use std::marker::PhantomData;

use v_async_runtime::AsyncRuntime;
use v_core::virtual_actor::{ActorName, VirtualActor};

use super::envelope::GcActorEnvelope;

/// Garbage collects unused actors.
pub struct GcVirtualActor<A: VirtualActor> {
    _a: PhantomData<A>,
}

impl<A: VirtualActor> VirtualActor for GcVirtualActor<A> {
    type Id = ActorName;

    fn name() -> ActorName {
        ActorName::from(format!("{}<{}>", stringify!(GcVirtualActor), A::name()))
    }

    type Envelope<R: AsyncRuntime> = GcActorEnvelope<R, A>;
}

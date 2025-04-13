use std::marker::PhantomData;

use v_async_runtime::AsyncRuntime;
use v_core::virtual_actor::{ActorName, VirtualActor};

use super::envelope::GcActorEnvelope;

/// Garbage collects unused actors.
pub struct GcVirtualActor<A: VirtualActor> {
    _a: PhantomData<fn(A) -> A>,
}

impl<A: VirtualActor> VirtualActor for GcVirtualActor<A> {
    type Id = ();

    fn name() -> ActorName {
        format!("GcVirtualActor<{}>", A::name()).into()
    }

    type Envelope<R: AsyncRuntime> = GcActorEnvelope<R, A>;
}

use v_async_runtime::AsyncRuntime;
use v_core::virtual_actor::{ActorName, VirtualActor};

use super::envelope::GcActorEnvelope;

/// Garbage collects unused actors.
pub struct GcVirtualActor;

impl VirtualActor for GcVirtualActor {
    type Id = String;

    fn name() -> ActorName {
        stringify!(GcVirtualActor)
    }

    type Envelope<R: AsyncRuntime> = GcActorEnvelope<R>;
}

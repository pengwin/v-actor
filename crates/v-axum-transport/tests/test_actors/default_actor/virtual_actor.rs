use v_async_runtime::AsyncRuntime;
use v_core::{message::DefaultEnvelope, virtual_actor::{name_literal, ActorName, VirtualActor}};

pub struct DefaultVirtualActor;

impl VirtualActor for DefaultVirtualActor {
    type Id = ();

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = name_literal!(stringify!(DefaultVirtualActor));
        ACTOR_NAME.clone()
    }

    type Envelope<R: AsyncRuntime> = DefaultEnvelope<R>;
}

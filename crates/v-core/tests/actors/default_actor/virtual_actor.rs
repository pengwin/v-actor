use v_async_runtime::AsyncRuntime;
use v_core::{
    message::DefaultEnvelope,
    virtual_actor::{ActorName, VirtualActor},
};

pub struct DefaultVirtualActor;

impl VirtualActor for DefaultVirtualActor {
    type Id = ();

    fn name() -> ActorName {
        stringify!(DefaultVirtualActor).into()
    }

    type Envelope<R: AsyncRuntime> = DefaultEnvelope<R>;
}

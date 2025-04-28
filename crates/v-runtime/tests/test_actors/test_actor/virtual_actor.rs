use v_async_runtime::AsyncRuntime;
use v_core::virtual_actor::{ActorName, VirtualActor};

use super::envelop::TestEnvelope;

pub struct TestVirtualActor;

impl VirtualActor for TestVirtualActor {
    type Id = u8;

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = ActorName(arcstr::literal!(stringify!(TestVirtualActor)));
        ACTOR_NAME.clone()
    }

    type Envelope<R: AsyncRuntime> = TestEnvelope<R>;
}

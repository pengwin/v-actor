use v_async_runtime::AsyncRuntime;

use crate::virtual_actor::{ActorName, VirtualActor};

use super::envelope::ActorSpawnerEnvelope;

/// Virtual actor for the actor spawner.
pub struct VirtualActorSpawner;

impl VirtualActor for VirtualActorSpawner {
    type Id = String;

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = ActorName(arcstr::literal!(stringify!(VirtualActorSpawner)));
        ACTOR_NAME.clone()
    }

    type Envelope<R: AsyncRuntime> = ActorSpawnerEnvelope<R>;
}

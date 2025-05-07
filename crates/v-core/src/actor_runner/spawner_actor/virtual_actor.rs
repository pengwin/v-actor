use v_async_runtime::AsyncRuntime;

use crate::{
    executor::ExecutorName,
    virtual_actor::{ActorName, VirtualActor, name_literal},
};

use super::envelope::ActorSpawnerEnvelope;

/// Virtual actor for the actor spawner.
pub struct VirtualActorSpawner;

impl VirtualActor for VirtualActorSpawner {
    type Id = ExecutorName;

    fn name() -> ActorName {
        static ACTOR_NAME: ActorName = name_literal!(stringify!(VirtualActorSpawner));
        ACTOR_NAME.clone()
    }

    type Envelope<R: AsyncRuntime> = ActorSpawnerEnvelope<R>;
}

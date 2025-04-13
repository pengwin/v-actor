use v_async_runtime::AsyncRuntime;

use crate::virtual_actor::{ActorName, VirtualActor};

use super::envelope::ActorSpawnerEnvelope;

/// Virtual actor for the actor spawner.
pub struct VirtualActorSpawner;

impl VirtualActor for VirtualActorSpawner {
    type Id = String;

    fn name() -> ActorName {
        stringify!(ActorSpawner).into()
    }

    type Envelope<R: AsyncRuntime> = ActorSpawnerEnvelope<R>;
}

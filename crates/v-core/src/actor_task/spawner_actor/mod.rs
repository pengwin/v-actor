mod actor;
mod actor_factory;
mod envelope;
mod messages;
mod types;
mod virtual_actor;

use v_async_runtime::AsyncRuntime;

use actor_factory::ActorSpawnerFactory;
use types::Spawner;

pub use actor::ActorSpawner;
/// exports
pub use messages::SpawnActorMessage;
pub use virtual_actor::VirtualActorSpawner;

use crate::{
    actor::{ActorParameters, ActorRunnerParameters},
    context::{ActorContext, RequestContext},
    executor::ExecutorName,
};

use super::spawn_context::{ActorSpawnContext, SpawnContextBuilder};

/// Creates a spawn context for [`ActorSpawner`] actor.
pub fn new_actor_spawner_ctx(
    executor_name: &ExecutorName,
    spawner: &Spawner,
    spawner_parameters: ActorParameters,
    spawner_request_context: &RequestContext,
    spawner_context: ActorContext<VirtualActorSpawner>,
) -> ActorSpawnContext<VirtualActorSpawner> {
    let factory = ActorSpawnerFactory::new(spawner);
    let params = ActorRunnerParameters::new(spawner_parameters, factory);
    let builder = SpawnContextBuilder::<ActorSpawnerFactory>::new(params);
    builder.package_with_context(executor_name, spawner_request_context, spawner_context)
}

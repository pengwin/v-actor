mod actor;
mod actor_factory;
mod envelope;
mod messages;
mod types;
mod virtual_actor;

use actor::ActorSpawner;
use v_async_runtime::AsyncRuntime;

use actor_factory::ActorSpawnerFactory;
use types::Spawner;

/// exports
pub use messages::SpawnActorMessage;
pub use virtual_actor::VirtualActorSpawner;

use crate::{
    actor::{ActorParameters, ActorRunnerParameters},
    context::ActorContext,
    executor::ExecutorName,
};

use super::{
    bundle::{VirtualActorBundle, VirtualActorBundleFactory},
    bundle_factory::ActorBundlerFactory,
};

/// Creates a bundle for [`ActorSpawner`] actor.
pub fn new_actor_spawner_bundle<R: AsyncRuntime>(
    executor_name: ExecutorName,
    spawner: &Spawner<R>,
    actor_context: ActorContext<R>,
    spawner_parameters: ActorParameters,
) -> VirtualActorBundle<R, VirtualActorSpawner> {
    let factory = ActorSpawnerFactory::<R>::new(spawner);
    let params = ActorRunnerParameters {
        parameters: spawner_parameters,
        factory,
    };
    let packager = ActorBundlerFactory::<R, ActorSpawner<R>>::new(params);
    packager.create(executor_name.to_string(), actor_context)
}

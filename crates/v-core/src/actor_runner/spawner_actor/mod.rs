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
    context::{Context, RequestContext},
    executor::ExecutorName,
};

use super::{bundle::VirtualActorBundle, bundle_factory::ActorBundlerFactory};

/// Creates a bundle for [`ActorSpawner`] actor.
pub fn new_actor_spawner_bundle<R: AsyncRuntime>(
    executor_name: &ExecutorName,
    spawner: &Spawner<R>,
    spawner_parameters: ActorParameters,
    spawner_request_context: &RequestContext<R>,
    spawner_context: Context<R>,
) -> VirtualActorBundle<R, VirtualActorSpawner> {
    let factory = ActorSpawnerFactory::<R>::new(spawner);
    let params = ActorRunnerParameters::new(spawner_parameters, factory);
    let packager = ActorBundlerFactory::<R, ActorSpawnerFactory<R>>::new(params);
    packager.package_with_context(executor_name, spawner_request_context, spawner_context)
}

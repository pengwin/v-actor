//! This module contains the garbage collection (GC) actor for virtual actors.

mod actor;
mod actor_stats;
mod envelope;
mod factory;
mod garbage_collector;
mod gc_addr;
mod gc_addr_provider;
mod messages;
mod virtual_actor;

// Exports
pub use actor::GcActor;
pub use actor_stats::ActorStatsView;
pub use envelope::GcActorEnvelope;
pub use garbage_collector::GarbageCollectorForActor;
pub use gc_addr::GcAddr;
pub use gc_addr_provider::GcAddrProvider;
pub use messages::{AddActorMessage, GcActorsMessage, GetStatsMessage};
pub use virtual_actor::GcVirtualActor;

use factory::GcActorFactory;

use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{ActorFactory, ActorParameters, ActorRunnerParameters, FactoryVirtualActor},
    executor::ExecutorName,
    registry::RegistryBuilder,
    virtual_actor::VirtualActor,
};

/// Extension trait for [`RegistryBuilder`] to register the GC actor.
pub trait ActorRegistryBuilderExt<R: AsyncRuntime> {
    /// Registers the GC actor with the given executor name and parameters.
    #[must_use]
    fn register_gc<F: ActorFactory<R>>(
        self,
        executor_name: ExecutorName,
        actor_params: &ActorRunnerParameters<R, F>,
    ) -> Self;
}

impl<R: AsyncRuntime> ActorRegistryBuilderExt<R> for RegistryBuilder<R> {
    fn register_gc<F: ActorFactory<R>>(
        self,
        executor_name: ExecutorName,
        actor_params: &ActorRunnerParameters<R, F>,
    ) -> Self {
        register_gc_actor::<R, FactoryVirtualActor<R, F>>(
            executor_name,
            self,
            &actor_params.parameters,
        )
    }
}

/// Registers the GC actor with the given executor name and parameters.
fn register_gc_actor<R: AsyncRuntime, A: VirtualActor>(
    executor_name: ExecutorName,
    builder: RegistryBuilder<R>,
    actor_params: &ActorParameters,
) -> RegistryBuilder<R> {
    let (Some(idle_timeout), Some(gc_period)) = (actor_params.idle_timeout, actor_params.gc_period)
    else {
        return builder;
    };

    let gc_params = ActorRunnerParameters::new(
        ActorParameters {
            idle_timeout: None,
            ..Default::default()
        },
        GcActorFactory::new(idle_timeout, gc_period),
    );
    builder.register_with_parameters::<GcActorFactory<R, A>, _>(executor_name, gc_params, None)
}

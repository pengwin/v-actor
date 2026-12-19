use super::factory::GcActorFactory;
use v_core::{
    actor::{ActorFactory, ActorParameters, ActorRunnerParameters, FactoryVirtualActor, Lifetime},
    executor::ExecutorName,
    registry::RegistryBuilder,
    virtual_actor::VirtualActor,
};

/// Extension trait for [`RegistryBuilder`] to register the GC actor.
pub trait ActorRegistryBuilderExt {
    /// Registers the GC actor with the given executor name and parameters.
    #[must_use]
    fn register_gc<F: ActorFactory>(
        self,
        executor_name: ExecutorName,
        actor_params: &ActorRunnerParameters<F>,
    ) -> Self;
}

impl ActorRegistryBuilderExt for RegistryBuilder {
    fn register_gc<F: ActorFactory>(
        self,
        executor_name: ExecutorName,
        actor_params: &ActorRunnerParameters<F>,
    ) -> Self {
        register_gc_actor::<FactoryVirtualActor<F>>(executor_name, self, &actor_params.parameters)
    }
}

/// Registers the GC actor with the given executor name and parameters.
fn register_gc_actor<A: VirtualActor>(
    executor_name: ExecutorName,
    builder: RegistryBuilder,
    actor_params: &ActorParameters,
) -> RegistryBuilder {
    let Lifetime::Collected {
        idle_timeout,
        gc_period,
    } = actor_params.lifetime
    else {
        return builder;
    };

    let gc_params = ActorRunnerParameters::new(
        ActorParameters::default().pinned(),
        GcActorFactory::new(idle_timeout, gc_period),
    );
    builder.register_with_parameters::<GcActorFactory<A>, _>(executor_name, gc_params, None)
}

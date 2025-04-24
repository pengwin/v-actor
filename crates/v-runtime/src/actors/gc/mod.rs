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
pub use garbage_collector::GarbageCollector;
pub use gc_addr::GcAddr;
pub use gc_addr_provider::GcAddrProvider;
pub use messages::{
    AddActorMessage, AddAnyActorMessage, GcActorsMessage, GetAnyStatsMessage, GetStatsMessage,
};
pub use virtual_actor::GcVirtualActor;

use factory::GcActorFactory;

use v_async_runtime::AsyncRuntime;
use v_core::{
    actor::{ActorParameters, ActorRunnerParameters},
    executor::ExecutorName,
    registry::RegistryBuilder,
};

/// Registers the GC actor with the given executor name and parameters.
#[must_use]
pub fn register_gc_actor<R: AsyncRuntime>(
    executor_name: ExecutorName,
    builder: RegistryBuilder<R>,
) -> RegistryBuilder<R> {
    let gc_params = ActorRunnerParameters {
        factory: GcActorFactory::default(),
        parameters: ActorParameters {
            idle_timeout: None,
            ..Default::default()
        },
    };
    builder.register_with_parameters::<GcActor<R>>(executor_name, gc_params, None)
}

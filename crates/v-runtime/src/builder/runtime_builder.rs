use crate::{NodeName, actors::node::NodeActorFactory, v_runtime::VRuntime};
use v_core::{
    actor::{ActorParameters, ActorRunnerParameters},
    executor::{
        BoxedExecutorFactory, ExecutorName, name_literal, registry::ExecutorRegistryBuilder,
    },
    registry::RegistryBuilder,
    transport::{ServerTransport, ZeroServerTransport},
};

use super::actor_registry_builder::ActorRegistryBuilder;
use super::node_builder::NodeBuilder;

pub static RUNTIME_EXECUTOR_NAME: ExecutorName = name_literal!("V-Runtime::Executor");

/// V Runtime Builder
pub struct VRuntimeBuilder<S: ServerTransport = ZeroServerTransport> {
    executor_registry: ExecutorRegistryBuilder,
    actor_registry: RegistryBuilder,
    node_builder: NodeBuilder<S>,
}

impl Default for VRuntimeBuilder<ZeroServerTransport> {
    fn default() -> Self {
        let executor_registry =
            ExecutorRegistryBuilder::default().register(RUNTIME_EXECUTOR_NAME.clone());
        let actor_registry = RegistryBuilder::default();
        let node_builder = NodeBuilder::new(ZeroServerTransport);
        Self {
            executor_registry,
            actor_registry,
            node_builder,
        }
    }
}

impl VRuntimeBuilder<ZeroServerTransport> {
    /// Build the [`VRuntime`]
    #[must_use]
    pub fn build<N>(self, name: N) -> VRuntime
    where
        N: Into<NodeName>,
    {
        let (runtime, _) = self.build_transport(name);
        runtime
    }
}

impl<S: ServerTransport> VRuntimeBuilder<S> {
    /// Registers actors for the given executor factory
    #[must_use]
    pub fn with_executor<F, C>(self, executor_factory: F, configurator: C) -> Self
    where
        F: Into<BoxedExecutorFactory>,
        C: FnOnce(ActorRegistryBuilder<S>) -> ActorRegistryBuilder<S>,
    {
        let factory = executor_factory.into();
        let executor_name = factory.name();
        let builder =
            ActorRegistryBuilder::new(executor_name, self.actor_registry, self.node_builder);
        let builder = configurator(builder);
        let (actor_registry, node_builder) = builder.into();
        Self {
            executor_registry: self.executor_registry.register(factory),
            actor_registry,
            node_builder,
        }
    }

    /// Registers actors for the given executor factory
    #[must_use]
    pub fn with_transport<S2: ServerTransport>(self, transport: S2) -> VRuntimeBuilder<S2> {
        VRuntimeBuilder {
            executor_registry: self.executor_registry,
            actor_registry: self.actor_registry,
            node_builder: NodeBuilder::new(transport),
        }
    }

    /// Build the [`VRuntime`]
    #[must_use]
    pub fn build_transport<N>(self, name: N) -> (VRuntime, S::WithRuntime)
    where
        N: Into<NodeName>,
    {
        let node_name = name.into();
        let mut node_builder = self.node_builder;
        let actor_registry = add_node_actor(self.actor_registry, &node_name, &mut node_builder);
        let runtime = VRuntime::new(node_name, self.executor_registry, actor_registry);
        let runtime_ref = runtime.weak();
        (runtime, node_builder.with_runtime(&runtime_ref))
    }
}

fn add_node_actor<S: ServerTransport>(
    builder: RegistryBuilder,
    node_name: &NodeName,
    node_builder: &mut NodeBuilder<S>,
) -> RegistryBuilder {
    let actor_parameters = ActorParameters {
        gc_period: None,
        mailbox_size: 1024,
        idle_timeout: None,
        ..Default::default()
    };
    let params = ActorRunnerParameters::<NodeActorFactory> {
        parameters: actor_parameters,
        placement_strategy: None,
        factory: node_builder.node_actor_factory(node_name),
    };
    node_builder.register_actor::<NodeActorFactory>();
    builder.register_with_parameters(RUNTIME_EXECUTOR_NAME.clone(), params, None)
}

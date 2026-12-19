use std::sync::Arc;

use crate::{
    NodeName,
    actors::cluster::{ClusterActorFactory, MembershipSetup},
    v_runtime::VRuntime,
};
use v_cluster::ClusterConfig;
use v_core::{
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

    /// Registers actors on the executor of the runtime itself, where the node and GC actors
    /// run, instead of on an executor of their own. They are registered as on any executor;
    /// how long they live comes from their [`v_core::actor::Lifetime`].
    #[must_use]
    pub fn with_runtime_actors<C>(self, configurator: C) -> Self
    where
        C: FnOnce(ActorRegistryBuilder<S>) -> ActorRegistryBuilder<S>,
    {
        let builder = ActorRegistryBuilder::new(
            &RUNTIME_EXECUTOR_NAME,
            self.actor_registry,
            self.node_builder,
        );
        let (actor_registry, node_builder) = configurator(builder).into();
        Self {
            executor_registry: self.executor_registry,
            actor_registry,
            node_builder,
        }
    }

    /// Registers the [`ClusterActor`](crate::actors::cluster::ClusterActor) of the local node
    /// of `config` on the executor of the runtime; it is pinned.
    #[must_use]
    pub fn with_cluster(self, config: Arc<ClusterConfig>) -> Self {
        self.with_runtime_actors(|registry| registry.register(ClusterActorFactory::new(config)))
    }

    /// Registers the [`ClusterActor`](crate::actors::cluster::ClusterActor) of the local node
    /// of `config` with the consensus on membership of `membership`; it is pinned, and starts
    /// the consensus when it is created.
    #[must_use]
    pub fn with_cluster_membership(
        self,
        config: Arc<ClusterConfig>,
        membership: MembershipSetup,
    ) -> Self {
        self.with_runtime_actors(|registry| {
            registry.register(ClusterActorFactory::new(config).with_membership(membership))
        })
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

    fn into_parts(self) -> (ExecutorRegistryBuilder, RegistryBuilder, NodeBuilder<S>) {
        (
            self.executor_registry,
            self.actor_registry,
            self.node_builder,
        )
    }

    /// Build the [`VRuntime`]
    #[must_use]
    pub fn build_transport<N>(self, name: N) -> (VRuntime, S::WithRuntime)
    where
        N: Into<NodeName>,
    {
        let node_name = name.into();
        let factory = self.node_builder.node_actor_factory(&node_name);
        let (executor_registry, actor_registry, node_builder) = self
            .with_runtime_actors(|registry| registry.register(factory))
            .into_parts();
        let runtime = VRuntime::new(node_name, executor_registry, actor_registry);
        let runtime_ref = runtime.weak();
        (runtime, node_builder.with_runtime(&runtime_ref))
    }
}

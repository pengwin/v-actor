use v_core::{
    actor::{Actor, ActorFactory, FactoryVirtualActor},
    runtime::RuntimeRef,
    transport::ServerTransport,
    virtual_actor::VirtualActor,
};

use crate::NodeName;
use crate::actors::node::NodeActorFactory;
use crate::actors::node::RegisteredActor;

pub trait ActorRegistration: 'static {
    fn registered_actor(&self) -> RegisteredActor;
}

struct ActorRegistrationImpl<F>
where
    F: ActorFactory,
{
    _f: std::marker::PhantomData<fn(F) -> F>,
}

impl<F> Default for ActorRegistrationImpl<F>
where
    F: ActorFactory,
{
    fn default() -> Self {
        Self {
            _f: std::marker::PhantomData,
        }
    }
}

impl<F> ActorRegistration for ActorRegistrationImpl<F>
where
    F: ActorFactory,
{
    fn registered_actor(&self) -> RegisteredActor {
        let v_actor_name = <F::Actor as Actor>::VirtualActor::name();
        let la_actor_name = <F::Actor as Actor>::name();
        RegisteredActor {
            virtual_actor_name: v_actor_name,
            local_actor_name: la_actor_name,
        }
    }
}

/// Builder for node
pub struct NodeBuilder<T: ServerTransport> {
    transport: T,
    actors: Vec<Box<dyn ActorRegistration>>,
}

impl<T: ServerTransport> NodeBuilder<T> {
    /// Create a new [`NodeBuilder`]
    #[must_use]
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            actors: Vec::new(),
        }
    }
}

impl<T: ServerTransport> NodeBuilder<T> {
    /// Register an actor to be exposed by the `NodeActor`
    pub fn register_actor<F>(&mut self)
    where
        F: ActorFactory,
    {
        let reg = ActorRegistrationImpl::<F>::default();
        self.transport.register_actor::<FactoryVirtualActor<F>>();
        self.actors.push(Box::new(reg));
    }

    pub fn node_actor_factory(&self, node_name: &NodeName) -> NodeActorFactory {
        let actors = self.actors.iter().map(|x| x.registered_actor()).collect();
        let endpoints = self.transport.endpoints().to_vec();
        NodeActorFactory::new(node_name.clone(), actors, endpoints)
    }

    pub(crate) fn with_runtime(self, runtime: &RuntimeRef) -> T::WithRuntime {
        self.transport.with_runtime(runtime)
    }
}

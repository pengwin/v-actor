use tokio::runtime::Handle;
use v_core::{
    actor::{ActorFactory, ActorFactoryError, ActorParameters},
    runtime::RuntimeRef,
};

use super::actor::ListenerActor;

/// Factory of the [`ListenerActor`] of a node.
#[derive(Clone)]
pub struct ListenerActorFactory {
    io: Handle,
}

impl ListenerActorFactory {
    /// Creates the factory; the listener and its connections run on `io`.
    #[must_use]
    pub const fn new(io: Handle) -> Self {
        Self { io }
    }
}

impl ActorFactory for ListenerActorFactory {
    type Actor = ListenerActor;

    async fn create(&self, (): (), _: &RuntimeRef) -> Result<ListenerActor, ActorFactoryError> {
        Ok(ListenerActor::new(self.io.clone()))
    }

    fn parameters(&self) -> ActorParameters {
        ActorParameters {
            gc_period: None,
            idle_timeout: None,
            ..ActorParameters::default()
        }
    }
}

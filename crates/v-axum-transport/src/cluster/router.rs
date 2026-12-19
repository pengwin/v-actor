use axum::{Router, routing::post};
use v_cluster::ClusterRegistry;
use v_core::{
    message::{FromMessage, Message},
    transport::TransportRegistry,
    virtual_actor::VirtualActor,
};

use crate::utils::{CLUSTER_DIRECTORY_URI, cluster_message_uri};

use super::handler::{directory_handler, message_handler};

/// Builds the routes a cluster node serves: the directory protocol, and messages to the
/// instances it hosts for every actor type registered with [`ClusterRouter::register`].
pub struct ClusterRouter {
    router: Router<ClusterRegistry>,
}

impl Default for ClusterRouter {
    fn default() -> Self {
        Self {
            router: Router::new().route(CLUSTER_DIRECTORY_URI, post(directory_handler)),
        }
    }
}

impl ClusterRouter {
    /// Adds the message routes of the actor type `A`.
    #[must_use]
    pub fn register<A: VirtualActor>(mut self) -> Self {
        self.register_actor::<A>();
        self
    }

    /// The router, serving the directories of `registry`.
    pub fn build(self, registry: ClusterRegistry) -> Router {
        self.router.with_state(registry)
    }
}

impl TransportRegistry for ClusterRouter {
    fn register_message<A, M>(&mut self)
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage<M>,
    {
        let router = std::mem::take(&mut self.router);
        self.router = router
            .route(
                &cluster_message_uri::<A, M>(true),
                post(message_handler::<A, M, true>),
            )
            .route(
                &cluster_message_uri::<A, M>(false),
                post(message_handler::<A, M, false>),
            );
    }
}

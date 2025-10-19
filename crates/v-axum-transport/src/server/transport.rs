use axum::routing::post;
use v_core::{
    message::FromMessage,
    prelude::{Message, RuntimeRef, TransportEndpoint, TransportRegistry, VirtualActor},
    transport::ServerTransport,
};

use crate::{
    server::{
        TransportState,
        handler::{dispatch_message_handler, send_message_handler},
    },
    utils::{actor_dispatch_uri, actor_send_uri},
};

/// Axum server transport
pub struct AxumServerTransport {
    endpoints: [TransportEndpoint; 1],
    router: Option<axum::Router<TransportState>>,
}

impl AxumServerTransport {
    /// Creates a new [`AxumServerTransport`] with the given router.
    #[must_use]
    pub fn new(address: &str, router: axum::Router<TransportState>) -> Self {
        let endpoints = [("axum", address).into()];
        let router = Some(router);
        Self { endpoints, router }
    }
}

impl TransportRegistry for AxumServerTransport {
    fn register_message<A, M>(&mut self)
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        <A as VirtualActor>::Envelope: FromMessage<M>,
    {
        let Some(mut router) = self.router.take() else {
            return;
        };

        router = router
            .route(
                &actor_send_uri::<A, M>(),
                post(send_message_handler::<A, M>),
            )
            .route(
                &actor_dispatch_uri::<A, M>(),
                post(dispatch_message_handler::<A, M>),
            );
        self.router = Some(router);
    }
}

impl ServerTransport for AxumServerTransport {
    type WithRuntime = axum::Router<()>;

    fn endpoints(&self) -> &[TransportEndpoint] {
        &self.endpoints
    }

    #[allow(clippy::expect_used)]
    fn with_runtime(self, runtime_ref: &RuntimeRef) -> Self::WithRuntime {
        let state = TransportState::new(runtime_ref.clone());
        let router = self.router.expect("Router should be set");
        router.with_state(state)
    }
}

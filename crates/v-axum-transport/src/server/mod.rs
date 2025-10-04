//! Server side based on axum

mod handler;
mod models;
mod state;

// re-export
pub use models::{ActorMessageDto, DispatchMessageResponse, SendMessageResponse};
pub use state::TransportState;

/// Utility functions for the axum transport layer
pub mod utils {
    pub use crate::utils::{actor_dispatch_uri, actor_send_uri};
}

use axum::routing::post;
use handler::{dispatch_message_handler, send_message_handler};

use v_core::{
    message::{FromMessage, Message, MessageEnvelope},
    transport::TransportRegistry,
    virtual_actor::VirtualActor,
};
use v_runtime::VRuntime;

use crate::utils::{actor_dispatch_uri, actor_send_uri};

/// This trait provides an extension for the [`axum::Router`] to register virtual actors.
pub trait VTransportRouterExt {
    /// Registers a virtual actor with the router.
    /// This method is used to expose the actor to the transport layer.
    /// It is a no-op if the actor is already registered.
    #[must_use]
    fn expose_actor<A: VirtualActor>(self) -> Self;
}

/// This trait provides an extension for the [`axum::Router`] to register virtual actors.
pub trait VTransportRouterStateExt<S>: VTransportRouterExt {
    /// Registers state for the router with the given runtime.
    fn with_runtime(self, runtime: &VRuntime) -> S;
}

impl VTransportRouterExt for axum::Router<TransportState> {
    fn expose_actor<A: VirtualActor>(self) -> Self {
        let registry = RouterTransportRegistry { router: self };
        A::Envelope::register_remotes::<_, A>(registry).router
    }
}

struct RouterTransportRegistry {
    router: axum::Router<TransportState>,
}

impl TransportRegistry for RouterTransportRegistry {
    fn register<A, M>(self) -> Self
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        <A as VirtualActor>::Envelope: FromMessage<M>,
    {
        let router = self
            .router
            .route(
                &actor_send_uri::<A, M>(),
                post(send_message_handler::<A, M>),
            )
            .route(
                &actor_dispatch_uri::<A, M>(),
                post(dispatch_message_handler::<A, M>),
            );

        Self { router }
    }
}

impl VTransportRouterStateExt<axum::Router<()>> for axum::Router<TransportState> {
    fn with_runtime(self, runtime: &VRuntime) -> axum::Router<()> {
        let state = TransportState::new(runtime);
        self.with_state(state)
    }
}

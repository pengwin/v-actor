//! Server side based on axum

mod errors;
mod handler;
mod models;
mod state;

// re-export
pub use errors::ActorRuntimeError;
pub use models::{ActorMessageDto, DispatchMessageResponse, SendMessageResponse};
pub use state::TransportState;

use axum::routing::post;
use handler::{dispatch_message_handler, send_message_handler};
use v_async_runtime::AsyncRuntime;
use v_core::{
    message::{FromMessage, Message, MessageEnvelope},
    transport::TransportRegistry,
    virtual_actor::VirtualActor,
};
use v_runtime::VRuntime;

use crate::utils::{actor_dispatch_uri, actor_send_uri};

/// This trait provides an extension for the [`axum::Router`] to register virtual actors.
pub trait VTransportRouterExt<R: AsyncRuntime> {
    /// Registers a virtual actor with the router.
    /// This method is used to expose the actor to the transport layer.
    /// It is a no-op if the actor is already registered.
    #[must_use]
    fn expose_actor<A: VirtualActor>(self) -> Self;
}

/// This trait provides an extension for the [`axum::Router`] to register virtual actors.
pub trait VTransportRouterStateExt<R: AsyncRuntime, S>: VTransportRouterExt<R> {
    /// Registers state for the router with the given runtime.
    fn with_runtime(self, runtime: &VRuntime<R>) -> S;
}

impl<R: AsyncRuntime> VTransportRouterExt<R> for axum::Router<TransportState<R>> {
    fn expose_actor<A: VirtualActor>(self) -> Self {
        let registry = RouterTransportRegistry { router: self };
        A::Envelope::<R>::register_remotes::<_, A>(registry).router
    }
}

struct RouterTransportRegistry<R: AsyncRuntime> {
    router: axum::Router<TransportState<R>>,
}

impl<R: AsyncRuntime> TransportRegistry<R> for RouterTransportRegistry<R> {
    fn register<A, M>(self) -> Self
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        <A as VirtualActor>::Envelope<R>: FromMessage<R, M>,
    {
        let router = self
            .router
            .route(
                &actor_send_uri::<R, A, M>(),
                post(send_message_handler::<R, A, M>),
            )
            .route(
                &actor_dispatch_uri::<R, A, M>(),
                post(dispatch_message_handler::<R, A, M>),
            );

        Self { router }
    }
}

impl<R: AsyncRuntime> VTransportRouterStateExt<R, axum::Router<()>>
    for axum::Router<TransportState<R>>
{
    fn with_runtime(self, runtime: &VRuntime<R>) -> axum::Router<()> {
        let state = TransportState::new(runtime);
        self.with_state(state)
    }
}

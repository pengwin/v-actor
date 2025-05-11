//! Client side based on reqwest

use std::marker::PhantomData;

use axum::{
    Router,
    body::Body,
    http::{self, Request},
    routing::RouterIntoService,
};
use http_body_util::BodyExt;
use tower::{Service, ServiceExt};
use v_async_runtime::AsyncRuntime;
use v_core::{
    context::MessageContext,
    message::{FromMessage, Message},
    virtual_actor::VirtualActor,
};

use crate::{
    server::{ActorMessageDto, DispatchMessageResponse, SendMessageResponse},
    utils::{actor_dispatch_uri, actor_send_uri},
};

/// Axum client based on sending messages directly to router.
/// Used for testing purposes.
pub struct AxumServiceClient<R: AsyncRuntime> {
    _r: PhantomData<fn(R) -> R>,
    service: RouterIntoService<Body>,
}

impl<R: AsyncRuntime> AxumServiceClient<R> {
    /// Creates a new client transport.
    ///
    /// # Errors
    ///
    /// Returns an error if the client could not be created.
    #[must_use]
    pub fn new(router: Router) -> Self {
        Self {
            _r: PhantomData,
            service: router.into_service(),
        }
    }

    /// Sends a message to the actor.
    ///
    /// # Errors
    ///
    /// Returns an error if the message could not be sent.
    pub async fn send<A, M>(
        &mut self,
        id: &A::Id,
        message: MessageContext<R, M>,
    ) -> Result<M::Result, Box<dyn std::error::Error>>
    where
        A: VirtualActor,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope<R>: FromMessage<R, M>,
    {
        let request_dto = ActorMessageDto {
            id,
            message: message.message,
        };
        let request_body = serde_json::to_vec(&request_dto)?;

        let uri = actor_send_uri::<R, A, M>();
        let request = Request::builder()
            .uri(&uri)
            .header(http::header::CONTENT_TYPE, mime::APPLICATION_JSON.as_ref())
            .method(http::Method::POST)
            .body(Body::from(request_body))?;

        let response = ServiceExt::<Request<Body>>::ready(&mut self.service)
            .await?
            .call(request)
            .await?;

        if !response.status().is_success() {
            return Err(format!(
                "Failed to send message: StatusCode: {}",
                response.status().as_u16(),
            )
            .into());
        }

        let body = response.into_body().collect().await?.to_bytes();
        let body: SendMessageResponse<M::Result> = serde_json::from_slice(&body)?;

        let result = body.payload?;
        Ok(result)
    }

    /// Dispatches a message to the actor.
    ///
    /// # Errors
    ///
    /// Returns an error if the message could not be sent.
    pub async fn dispatch<A, M>(
        &mut self,
        id: &A::Id,
        message: MessageContext<R, M>,
    ) -> Result<(), Box<dyn std::error::Error>>
    where
        A: VirtualActor,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
        A::Envelope<R>: FromMessage<R, M>,
    {
        let request_dto = ActorMessageDto {
            id,
            message: message.message,
        };
        let request_body = serde_json::to_vec(&request_dto)?;

        let uri = actor_dispatch_uri::<R, A, M>();
        let request = Request::builder()
            .uri(&uri)
            .header(http::header::CONTENT_TYPE, mime::APPLICATION_JSON.as_ref())
            .method(http::Method::POST)
            .body(Body::from(request_body))?;

        let response = ServiceExt::<Request<Body>>::ready(&mut self.service)
            .await?
            .call(request)
            .await?;

        if !response.status().is_success() {
            return Err(format!(
                "Failed to send message: StatusCode: {}",
                response.status().as_u16(),
            )
            .into());
        }

        let body = response.into_body().collect().await?.to_bytes();
        let body: DispatchMessageResponse = serde_json::from_slice(&body)?;

        if let Some(error) = body.error {
            return Err(Box::new(error));
        }

        Ok(())
    }
}

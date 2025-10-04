//! Client side based on reqwest

use axum::{
    Router,
    body::Body,
    http::{self, Request},
    routing::RouterIntoService,
};
use http_body_util::BodyExt;
use tower::{Service, ServiceExt};

use v_core::{
    context::MessageContext,
    message::{FromMessage, Message},
    virtual_actor::VirtualActor,
};

use crate::{
    client::error::AxumClientTransportError,
    server::{ActorMessageDto, DispatchMessageResponse, SendMessageResponse},
    utils::{actor_dispatch_uri, actor_send_uri},
};

/// Axum client based on sending messages directly to router.
/// Used for testing purposes.
pub struct AxumServiceClient {
    service: RouterIntoService<Body>,
}

impl AxumServiceClient {
    /// Creates a new client transport.
    ///
    /// # Errors
    ///
    /// Returns an error if the client could not be created.
    #[must_use]
    pub fn new(router: Router) -> Self {
        Self {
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
        message: MessageContext<M>,
    ) -> Result<M::Result, AxumClientTransportError>
    where
        A: VirtualActor,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage<M>,
    {
        let request_dto = ActorMessageDto {
            id,
            message: message.message,
        };
        let request_body = serde_json::to_vec(&request_dto)
            .map_err(|e| AxumClientTransportError::RequestBodySerialization(format!("{e:?}")))?;

        let uri = actor_send_uri::<A, M>();
        let request = Request::builder()
            .uri(&uri)
            .header(http::header::CONTENT_TYPE, mime::APPLICATION_JSON.as_ref())
            .method(http::Method::POST)
            .body(Body::from(request_body))
            .map_err(|e| AxumClientTransportError::RequestBuildError(format!("{e:?}")))?;

        let response = ServiceExt::<Request<Body>>::ready(&mut self.service)
            .await
            .map_err(|e| AxumClientTransportError::ServiceNotReady(format!("{e:?}")))?
            .call(request)
            .await
            .map_err(|e| AxumClientTransportError::ResponseReceiveError(format!("{e:?}")))?;

        if !response.status().is_success() {
            let status_code = response.status().as_u16();
            let body = response
                .into_body()
                .collect()
                .await
                .map_err(|e| AxumClientTransportError::BodyCollectError(format!("{e:?}")))?
                .to_bytes();
            let message = String::from_utf8_lossy(&body).to_string();

            return Err(AxumClientTransportError::HttpError {
                status_code,
                message,
            });
        }

        let body = response
            .into_body()
            .collect()
            .await
            .map_err(|e| AxumClientTransportError::BodyCollectError(format!("{e:?}")))?
            .to_bytes();
        let body: SendMessageResponse<M::Result> = serde_json::from_slice(&body)
            .map_err(|e| AxumClientTransportError::ResponseDeserialization(format!("{e:?}")))?;

        match body.payload {
            Ok(payload) => Ok(payload),
            Err(err) => Err(AxumClientTransportError::RemoteError(err)),
        }
    }

    /// Dispatches a message to the actor.
    ///
    /// # Errors
    ///
    /// Returns an error if the message could not be sent.
    pub async fn dispatch<A, M>(
        &mut self,
        id: &A::Id,
        message: MessageContext<M>,
    ) -> Result<(), AxumClientTransportError>
    where
        A: VirtualActor,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
        A::Envelope: FromMessage<M>,
    {
        let request_dto = ActorMessageDto {
            id,
            message: message.message,
        };
        let request_body = serde_json::to_vec(&request_dto)
            .map_err(|e| AxumClientTransportError::RequestBodySerialization(format!("{e:?}")))?;

        let uri = actor_dispatch_uri::<A, M>();
        let request = Request::builder()
            .uri(&uri)
            .header(http::header::CONTENT_TYPE, mime::APPLICATION_JSON.as_ref())
            .method(http::Method::POST)
            .body(Body::from(request_body))
            .map_err(|e| AxumClientTransportError::RequestBuildError(format!("{e:?}")))?;

        let response = ServiceExt::<Request<Body>>::ready(&mut self.service)
            .await
            .map_err(|e| AxumClientTransportError::ServiceNotReady(format!("{e:?}")))?
            .call(request)
            .await
            .map_err(|e| AxumClientTransportError::ResponseReceiveError(format!("{e:?}")))?;

        if !response.status().is_success() {
            let status_code = response.status().as_u16();
            let body = response
                .into_body()
                .collect()
                .await
                .map_err(|e| AxumClientTransportError::BodyCollectError(format!("{e:?}")))?
                .to_bytes();
            let message = String::from_utf8_lossy(&body).to_string();

            return Err(AxumClientTransportError::HttpError {
                status_code,
                message,
            });
        }

        let body = response
            .into_body()
            .collect()
            .await
            .map_err(|e| AxumClientTransportError::BodyCollectError(format!("{e:?}")))?
            .to_bytes();
        let body: DispatchMessageResponse = serde_json::from_slice(&body)
            .map_err(|e| AxumClientTransportError::ResponseDeserialization(format!("{e:?}")))?;

        if let Some(error) = body.error {
            return Err(AxumClientTransportError::RemoteError(error));
        }

        Ok(())
    }
}

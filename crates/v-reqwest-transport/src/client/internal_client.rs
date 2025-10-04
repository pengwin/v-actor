//! Client side based on reqwest

use v_axum_transport::server::{ActorMessageDto, DispatchMessageResponse, SendMessageResponse};
use v_core::{
    context::MessageContext,
    message::{FromMessage, Message},
    virtual_actor::VirtualActor,
};

use crate::{
    client::error::ReqwestClientTransportError,
    utils::{actor_dispatch_uri, actor_send_uri},
};

/// Axum client based on sending messages directly to router.
/// Used for testing purposes.
pub struct ReqwestClient {
    base_url: reqwest::Url,
    client: reqwest::Client,
}

impl ReqwestClient {
    /// Creates a new client transport.
    ///
    /// # Errors
    ///
    /// Returns an error if the client could not be created.
    #[must_use]
    pub const fn new(base_url: reqwest::Url, client: reqwest::Client) -> Self {
        Self { base_url, client }
    }
    /// Sends a message to the actor.
    ///
    /// # Errors
    ///
    /// Returns an error if the message could not be sent.
    pub async fn send<A, M>(
        &self,
        id: &A::Id,
        message: MessageContext<M>,
    ) -> Result<M::Result, ReqwestClientTransportError>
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
        let url = actor_send_uri::<A, M>(&self.base_url);
        let response = self
            .client
            .post(url)
            .json(&request_dto)
            .send()
            .await
            .map_err(|e| ReqwestClientTransportError::ReqwestError(format!("{e:?}")))?;

        if !response.status().is_success() {
            let status_code = response.status().as_u16();
            let body = response
                .bytes()
                .await
                .map_err(|e| ReqwestClientTransportError::BodyCollectError(format!("{e:?}")))?;
            let message = String::from_utf8_lossy(&body).to_string();

            return Err(ReqwestClientTransportError::HttpError {
                status_code,
                message,
            });
        }

        let body: SendMessageResponse<M::Result> = response
            .json()
            .await
            .map_err(|e| ReqwestClientTransportError::ResponseDeserialization(format!("{e:?}")))?;

        match body.payload {
            Ok(payload) => Ok(payload),
            Err(err) => Err(ReqwestClientTransportError::RemoteError(err)),
        }
    }

    /// Dispatches a message to the actor.
    ///
    /// # Errors
    ///
    /// Returns an error if the message could not be sent.
    pub async fn dispatch<A, M>(
        &self,
        id: &A::Id,
        message: MessageContext<M>,
    ) -> Result<(), ReqwestClientTransportError>
    where
        A: VirtualActor,
        M: Message + Send + serde::Serialize + serde::de::DeserializeOwned + 'static,
        A::Envelope: FromMessage<M>,
    {
        let request_dto = ActorMessageDto {
            id,
            message: message.message,
        };
        let url = actor_dispatch_uri::<A, M>(&self.base_url);
        let response = self
            .client
            .post(url)
            .json(&request_dto)
            .send()
            .await
            .map_err(|e| ReqwestClientTransportError::ReqwestError(format!("{e:?}")))?;

        if !response.status().is_success() {
            let status_code = response.status().as_u16();
            let body = response
                .bytes()
                .await
                .map_err(|e| ReqwestClientTransportError::BodyCollectError(format!("{e:?}")))?;
            let message = String::from_utf8_lossy(&body).to_string();

            return Err(ReqwestClientTransportError::HttpError {
                status_code,
                message,
            });
        }

        let body: DispatchMessageResponse = response
            .json()
            .await
            .map_err(|e| ReqwestClientTransportError::ResponseDeserialization(format!("{e:?}")))?;

        if let Some(error) = body.error {
            return Err(ReqwestClientTransportError::RemoteError(error));
        }

        Ok(())
    }
}

use std::{future, sync::Arc};

use reqwest::Url;

use v_core::{
    registry::ActorActivationError, transport::ClientTransport, utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

use super::{internal_client::ReqwestClient, remote_addr::ReqwestActorAddr};

/// Client transport for Axum.
/// Use [`axum::Router`] to create a new client transport.
/// Only for testing purposes.
pub struct ReqwestClientTransport {
    inner_client: Arc<ReqwestClient>,
}

impl ReqwestClientTransport {
    /// Creates a new client transport with the given base URL and client.
    #[must_use]
    pub fn new_with_client(base_url: Url, client: reqwest::Client) -> Self {
        Self {
            inner_client: Arc::new(ReqwestClient::new(base_url, client)),
        }
    }

    /// Creates a new client transport with the given base URL and client with defaults
    ///
    /// # Errors
    ///
    /// Returns an error if the client could not be created.
    pub fn new_with_url(base_url: Url) -> Result<Self, Box<dyn std::error::Error>> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()?;
        Ok(Self::new_with_client(base_url, client))
    }

    // Creates a new client transport with the parsing url and client with defaults
    ///
    /// # Errors
    ///
    /// Returns an error if the client could not be created.
    pub fn new(base_url: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let base_url = Url::parse(base_url)?;
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()?;
        Ok(Self::new_with_client(base_url, client))
    }
}

impl ClientTransport for ReqwestClientTransport {
    type Addr<A: VirtualActor> = ReqwestActorAddr<A>;

    fn addr<'a, A: VirtualActor>(
        &'a self,
        id: &'a A::Id,
    ) -> BoxedSendFuture<'a, Result<Self::Addr<A>, ActorActivationError>>
    where
        Self: 'a,
    {
        let addr = ReqwestActorAddr::new(id, &self.inner_client);
        Box::pin(future::ready(Ok(addr)))
    }

    fn from_endpoint<E: Into<v_core::transport::TransportEndpoint>>(
        endpoint: E,
    ) -> Result<Self, Box<dyn std::error::Error>>
    where
        Self: Sized,
    {
        let endpoint = endpoint.into();
        Self::new(&endpoint.endpoint)
    }
}

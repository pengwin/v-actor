use std::{future, sync::Arc};

use axum::Router;
use tokio::sync::Mutex;

use v_core::{
    registry::ActorActivationError,
    transport::{ClientTransport, TransportEndpoint},
    utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

use super::{internal_client::AxumServiceClient, remote_addr::AxumActorAddr};

/// Client transport for Axum.
/// Use [`axum::Router`] to create a new client transport.
/// Only for testing purposes.
pub struct AxumClientTransport {
    inner_client: Arc<Mutex<AxumServiceClient>>,
}

impl AxumClientTransport {
    /// Creates a new client transport.
    ///
    /// # Errors
    ///
    /// Returns an error if the client could not be created.
    #[must_use]
    pub fn new(router: Router) -> Self {
        Self {
            inner_client: Arc::new(Mutex::new(AxumServiceClient::new(router))),
        }
    }
}

impl ClientTransport for AxumClientTransport {
    type Addr<A: VirtualActor> = AxumActorAddr<A>;

    fn from_endpoint<E: Into<TransportEndpoint>>(_: E) -> Result<Self, Box<dyn std::error::Error>>
    where
        Self: Sized,
    {
        unimplemented!("AxumClientTransport does not support from_endpoint");
    }

    fn addr<'a, A: VirtualActor>(
        &'a self,
        id: &'a A::Id,
    ) -> BoxedSendFuture<'a, Result<Self::Addr<A>, ActorActivationError>>
    where
        Self: 'a,
    {
        let addr = AxumActorAddr::new(id, &self.inner_client);
        Box::pin(future::ready(Ok(addr)))
    }
}

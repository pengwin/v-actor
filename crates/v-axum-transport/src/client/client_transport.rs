use std::sync::Arc;

use axum::Router;
use tokio::sync::Mutex;
use v_async_runtime::AsyncRuntime;
use v_core::virtual_actor::VirtualActor;

use super::{internal_client::AxumServiceClient, remote_addr::AxumActorAddr};

/// Client transport for Axum.
/// Use [`axum::Router`] to create a new client transport.
/// Only for testing purposes.
pub struct AxumClientTransport<R: AsyncRuntime> {
    inner_client: Arc<Mutex<AxumServiceClient<R>>>,
}

impl<R: AsyncRuntime> AxumClientTransport<R> {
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

    /// Returns the [`VirtualActorAddress`] for the given actor id.
    pub fn addr<A: VirtualActor>(&self, id: &A::Id) -> AxumActorAddr<R, A> {
        AxumActorAddr::new(id, &self.inner_client)
    }
}

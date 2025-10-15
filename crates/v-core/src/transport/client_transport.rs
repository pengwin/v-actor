use crate::{
    registry::ActorActivationError, transport::TransportEndpoint, utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

use super::RemoteActorAddr;

/// Client transport
pub trait ClientTransport: Send + Sync {
    /// The type of the client transport
    type Addr<A: VirtualActor>: RemoteActorAddr<A>;

    /// Create transport from endpoint
    ///
    /// # Errors
    ///
    /// Returns an error if the transport could not be created.
    fn from_endpoint<E: Into<TransportEndpoint>>(
        endpoint: E,
    ) -> Result<Self, Box<dyn std::error::Error>>
    where
        Self: Sized;

    /// Return actor addr
    fn addr<'a, A: VirtualActor>(
        &'a self,
        id: &'a A::Id,
    ) -> BoxedSendFuture<'a, Result<Self::Addr<A>, ActorActivationError>>
    where
        Self: 'a;
}

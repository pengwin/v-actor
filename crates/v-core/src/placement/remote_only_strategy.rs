use std::{marker::PhantomData, sync::Arc};

use v_async_runtime::AsyncRuntime;

use crate::{
    address::ActorAddress, registry::ActorActivationError, transport::ClientTransport,
    utils::BoxedSendFuture, virtual_actor::VirtualActor,
};

use super::ActorPlacementStrategy;

/// Actor placement strategy that only spawns actors on the remote node
pub struct RemoteOnlyPlacementStrategy< T: ClientTransport> {
    remote: Arc<T>,
}

impl< T: ClientTransport> RemoteOnlyPlacementStrategy< T> {
    /// Creates a new [`RemoteOnlyPlacementStrategy`]
    #[must_use]
    pub fn new(remote: Arc<T>) -> Self {
        Self {
            
            remote,
        }
    }
}

impl< T: ClientTransport, A: VirtualActor> ActorPlacementStrategy< A>
    for RemoteOnlyPlacementStrategy< T>
{
    fn activate_actor<'a>(
        &'a self,
        id: &'a A::Id,
    ) -> BoxedSendFuture<'a, Result<ActorAddress< A>, ActorActivationError>>
    where
        Self: 'a,
    {
        let remote = self.remote.clone();
        Box::pin(async move {
            let addr = remote.addr::<A>(id).await?;
            Ok(ActorAddress::new(addr))
        })
    }
}

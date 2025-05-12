use std::{marker::PhantomData, sync::Arc};

use v_async_runtime::AsyncRuntime;

use crate::{
    address::ActorAddress, registry::ActorActivationError, transport::ClientTransport,
    utils::BoxedSendFuture, virtual_actor::VirtualActor,
};

use super::ActorPlacementStrategy;

/// Actor placement strategy that only spawns actors on the remote node
pub struct RemoteOnlyPlacementStrategy<R: AsyncRuntime, T: ClientTransport<R>> {
    _r: PhantomData<fn(R) -> R>,
    remote: Arc<T>,
}

impl<R: AsyncRuntime, T: ClientTransport<R>> RemoteOnlyPlacementStrategy<R, T> {
    /// Creates a new [`RemoteOnlyPlacementStrategy`]
    #[must_use]
    pub fn new(remote: Arc<T>) -> Self {
        Self {
            _r: PhantomData,
            remote,
        }
    }
}

impl<R: AsyncRuntime, T: ClientTransport<R>, A: VirtualActor> ActorPlacementStrategy<R, A>
    for RemoteOnlyPlacementStrategy<R, T>
{
    fn activate_actor<'a>(
        &'a self,
        id: &'a A::Id,
    ) -> BoxedSendFuture<'a, Result<ActorAddress<R, A>, ActorActivationError>>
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

use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use crate::{
    address::ActorAddress, context::RuntimeContext, message::MessageEnvelope,
    registry::ActorActivationError, transport::ClientTransport, utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

use super::{ActorPlacementStrategy, LocalOnlyPlacementStrategy, RemoteOnlyPlacementStrategy};

/// Actor placement strategy that controls where to activate actor
pub struct LocalOrRemotePlacementStrategy<R: AsyncRuntime, T: ClientTransport<R>> {
    inner: Or<R, T>,
}

enum Or<R: AsyncRuntime, T: ClientTransport<R>> {
    Local(LocalOnlyPlacementStrategy<R>),
    Remote(RemoteOnlyPlacementStrategy<R, T>),
}

impl<R: AsyncRuntime, T: ClientTransport<R>> LocalOrRemotePlacementStrategy<R, T> {
    /// Creates a new [`LocalOrRemotePlacementStrategy`] for actor
    #[must_use]
    pub fn for_actor<A: VirtualActor>(ctx: RuntimeContext<R>, transport: Arc<T>) -> Self {
        let has_remotes = <A::Envelope<R> as MessageEnvelope<R>>::has_remote_messages::<A>();
        if has_remotes {
            Self::new_remote(transport)
        } else {
            Self::new_local(ctx)
        }
    }

    /// Creates a new [`LocalOrRemotePlacementStrategy`] for actor
    #[must_use]
    pub fn new_local(ctx: RuntimeContext<R>) -> Self {
        let inner = Or::Local(LocalOnlyPlacementStrategy::new(ctx));
        Self { inner }
    }

    /// Creates a new [`LocalOrRemotePlacementStrategy`] for actor
    #[must_use]
    pub fn new_remote(transport: Arc<T>) -> Self {
        let inner = Or::Remote(RemoteOnlyPlacementStrategy::new(transport));
        Self { inner }
    }
}

impl<R: AsyncRuntime, A: VirtualActor, T: ClientTransport<R>> ActorPlacementStrategy<R, A>
    for LocalOrRemotePlacementStrategy<R, T>
{
    fn activate_actor<'a>(
        &'a self,
        id: &'a A::Id,
    ) -> BoxedSendFuture<'a, Result<ActorAddress<R, A>, ActorActivationError>>
    where
        Self: 'a,
    {
        Box::pin(async {
            match &self.inner {
                Or::Local(local) => local.activate_actor(id).await,
                Or::Remote(remote) => remote.activate_actor(id).await,
            }
        })
    }
}

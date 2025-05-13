use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use crate::{
    address::ActorAddress, context::RuntimeContext, message::MessageEnvelope,
    registry::ActorActivationError, transport::ClientTransport, utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

use super::{ActorPlacementStrategy, LocalOnlyPlacementStrategy, RemoteOnlyPlacementStrategy};

/// Actor placement strategy that controls where to activate actor
pub struct LocalOrRemotePlacementStrategy<T: ClientTransport> {
    inner: Or<T>,
}

enum Or<T: ClientTransport> {
    Local(LocalOnlyPlacementStrategy),
    Remote(RemoteOnlyPlacementStrategy<T>),
}

impl< T: ClientTransport> LocalOrRemotePlacementStrategy< T> {
    /// Creates a new [`LocalOrRemotePlacementStrategy`] for actor
    #[must_use]
    pub fn for_actor<A: VirtualActor>(ctx: RuntimeContext, transport: Arc<T>) -> Self {
        let has_remotes = <A::Envelope as MessageEnvelope>::has_remote_messages::<A>();
        if has_remotes {
            Self::new_remote(transport)
        } else {
            Self::new_local(ctx)
        }
    }

    /// Creates a new [`LocalOrRemotePlacementStrategy`] for actor
    #[must_use]
    pub fn new_local(ctx: RuntimeContext) -> Self {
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

impl< A: VirtualActor, T: ClientTransport> ActorPlacementStrategy< A>
    for LocalOrRemotePlacementStrategy< T>
{
    fn activate_actor<'a>(
        &'a self,
        id: &'a A::Id,
    ) -> BoxedSendFuture<'a, Result<ActorAddress< A>, ActorActivationError>>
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

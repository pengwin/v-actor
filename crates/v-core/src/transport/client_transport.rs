use v_async_runtime::AsyncRuntime;

use crate::{registry::ActorActivationError, utils::BoxedSendFuture, virtual_actor::VirtualActor};

use super::RemoteActorAddr;

/// Client transport
pub trait ClientTransport<R>: Send + Sync
where
    R: AsyncRuntime,
{
    /// The type of the client transport
    type Addr<A: VirtualActor>: RemoteActorAddr<R, A>;

    /// Return actor addr
    fn addr<'a, A: VirtualActor>(
        &'a self,
        id: &'a A::Id,
    ) -> BoxedSendFuture<'a, Result<Self::Addr<A>, ActorActivationError>>
    where
        Self: 'a;
}

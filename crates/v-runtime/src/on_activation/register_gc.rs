use std::sync::Arc;

use v_async_runtime::{AsyncRuntime, OnceCellAsync};
use v_core::{
    context::{RequestContext, RuntimeContext, WeakContext},
    registry::{ActorActivationError, OnActorActivation, OnActorActivationCallback},
    utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

use crate::actors::gc::{GcAddr, GcAddrProvider};

pub struct RegisterGcCallback<R: AsyncRuntime, A: VirtualActor> {
    addr: DefaultRuntime::OnceCellAsync<Option<GcAddr<R, A>>>,
}

impl<R: AsyncRuntime, A: VirtualActor> Default for RegisterGcCallback<R, A> {
    fn default() -> Self {
        Self {
            addr: DefaultRuntime::OnceCellAsync::default(),
        }
    }
}

#[allow(clippy::from_over_into)]
impl<R: AsyncRuntime, A: VirtualActor> Into<OnActorActivation<R, A>> for RegisterGcCallback<R, A> {
    fn into(self) -> OnActorActivation<R, A> {
        Some(Arc::new(self))
    }
}

impl<R: AsyncRuntime, A: VirtualActor> RegisterGcCallback<R, A> {
    async fn call_inner(
        &self,
        id: &A::Id,
        weak_ctx: &WeakContext<R>,
        request_ctx: &RequestContext<R>,
        runtime_ctx: &RuntimeContext<R>,
    ) {
        let ctx = runtime_ctx.clone();
        let addr = self
            .addr
            .get_or_init(move || async move { Self::init_addr(&ctx) })
            .await;
        let Some(addr) = addr else {
            return;
        };

        if let Err(err) = addr.add_actor(id, weak_ctx, request_ctx).await {
            tracing::error!("Failed to notify GC: {err:?}");
        }
    }

    fn init_addr(runtime_ctx: &RuntimeContext<R>) -> Option<GcAddr<R, A>> {
        match runtime_ctx.gc_addr::<A>() {
            Ok(addr) => Some(addr),
            Err(ActorActivationError::ActorNotFound(_)) => None,
            Err(err) => panic!("Failed to get GcActor address: {err:?}"),
        }
    }
}

impl<R: AsyncRuntime, A: VirtualActor> OnActorActivationCallback<R, A>
    for RegisterGcCallback<R, A>
{
    fn call<'async_trait>(
        &'async_trait self,
        id: &'async_trait A::Id,
        weak_ctx: &'async_trait WeakContext<R>,
        request_ctx: &'async_trait RequestContext<R>,
        runtime_ctx: &'async_trait RuntimeContext<R>,
    ) -> BoxedSendFuture<'async_trait, ()>
    where
        Self: 'async_trait,
    {
        let fut = self.call_inner(id, weak_ctx, request_ctx, runtime_ctx);
        Box::pin(fut)
    }
}

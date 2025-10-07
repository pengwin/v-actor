use std::sync::Arc;

use v_async_runtime::{OnceCellAsync, RuntimeOnceCellAsync};
use v_core::{
    DefaultRuntime,
    context::{RequestContext, WeakContext},
    runtime::RuntimeContext,
    registry::{ActorActivationError, OnActorActivation, OnActorActivationCallback},
    utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

use crate::actors::gc::{GcAddr, GcAddrProvider};

pub struct RegisterGcCallback<A: VirtualActor> {
    addr: RuntimeOnceCellAsync<DefaultRuntime, Option<GcAddr<A>>>,
}

impl<A: VirtualActor> Default for RegisterGcCallback<A> {
    fn default() -> Self {
        Self {
            addr: RuntimeOnceCellAsync::<DefaultRuntime, Option<GcAddr<A>>>::default(),
        }
    }
}

#[allow(clippy::from_over_into)]
impl<A: VirtualActor> Into<OnActorActivation<A>> for RegisterGcCallback<A> {
    fn into(self) -> OnActorActivation<A> {
        Some(Arc::new(self))
    }
}

impl<A: VirtualActor> RegisterGcCallback<A> {
    async fn call_inner(
        &self,
        id: &A::Id,
        weak_ctx: &WeakContext,
        request_ctx: &RequestContext,
        runtime_ctx: &RuntimeContext,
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

    fn init_addr(runtime_ctx: &RuntimeContext) -> Option<GcAddr<A>> {
        match runtime_ctx.gc_addr::<A>() {
            Ok(addr) => Some(addr),
            Err(ActorActivationError::ActorNotFound(_)) => None,
            Err(err) => panic!("Failed to get GcActor address: {err:?}"),
        }
    }
}

impl<A: VirtualActor> OnActorActivationCallback<A> for RegisterGcCallback<A> {
    fn call<'async_trait>(
        &'async_trait self,
        id: &'async_trait A::Id,
        weak_ctx: &'async_trait WeakContext,
        request_ctx: &'async_trait RequestContext,
        runtime_ctx: &'async_trait RuntimeContext,
    ) -> BoxedSendFuture<'async_trait, ()>
    where
        Self: 'async_trait,
    {
        let fut = self.call_inner(id, weak_ctx, request_ctx, runtime_ctx);
        Box::pin(fut)
    }
}

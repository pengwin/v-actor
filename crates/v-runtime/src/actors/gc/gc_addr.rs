use std::{collections::HashMap, marker::PhantomData};

use v_async_runtime::AsyncRuntime;
use v_core::{
    address::LocalActorAddress,
    context::{MessageContext, RequestContext, WeakContext},
    virtual_actor::{ActorAddressError, VirtualActor},
};

use super::{
    ActorStatsView,
    messages::{AddActorMessage, GcActorsMessage, GetStatsMessage},
    virtual_actor::GcVirtualActor,
};

/// Address for Garbage collector actor
pub struct GcAddr<R: AsyncRuntime, A: VirtualActor> {
    _a: PhantomData<fn(A) -> A>,
    inner: LocalActorAddress<R, GcVirtualActor<A>>,
}

impl<R: AsyncRuntime, A: VirtualActor> GcAddr<R, A> {
    /// Creates a new address for the garbage collector actor
    #[must_use]
    pub fn new(inner: LocalActorAddress<R, GcVirtualActor<A>>) -> Self {
        Self {
            _a: PhantomData,
            inner,
        }
    }

    /// Adds an actor to the garbage collector
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub async fn add_actor(
        &self,
        id: &A::Id,
        weak_ctx: &WeakContext<R>,
        request_ctx: &RequestContext<R>,
    ) -> Result<(), ActorAddressError> {
        let msg = MessageContext {
            message: AddActorMessage::<R, A> {
                id: id.clone(),
                weak_ctx: weak_ctx.clone(),
                start_gc: true,
            },
            request_context: RequestContext {
                request_span: tracing::Span::current(),
                request_cancellation_token: request_ctx.request_cancellation_token.clone(),
            },
        };
        self.inner.dispatch_local(msg).await
    }

    /// Gets the stats of the garbage collector
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub async fn get_stats(
        &self,
        request_ctx: &RequestContext<R>,
    ) -> Result<HashMap<A::Id, ActorStatsView>, ActorAddressError> {
        let msg = MessageContext {
            message: GetStatsMessage::<R, A>::default(),
            request_context: RequestContext {
                request_span: tracing::Span::current(),
                request_cancellation_token: request_ctx.request_cancellation_token.clone(),
            },
        };
        self.inner.send_local(msg).await
    }

    /// Schedules garbage collection
    ///
    /// # Errors
    ///
    /// Returns an error if the actor was not activated
    pub async fn gc_actors(
        &self,
        request_ctx: &RequestContext<R>,
    ) -> Result<(), ActorAddressError> {
        let msg = MessageContext {
            message: GcActorsMessage { start_gc: true },
            request_context: RequestContext {
                request_span: tracing::Span::current(),
                request_cancellation_token: request_ctx.request_cancellation_token.clone(),
            },
        };
        self.inner.dispatch_local(msg).await
    }
}

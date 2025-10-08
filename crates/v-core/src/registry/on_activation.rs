use std::sync::Arc;

use crate::{
    context::{RequestContext, WeakActorContext},
    runtime::RuntimeRef,
    utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

/// Callback function to be called when the actor is activated.
pub trait OnActorActivationCallback<A: VirtualActor>: Send + Sync {
    /// Called when the actor is activated.
    fn call<'async_trait>(
        &'async_trait self,
        id: &'async_trait A::Id,
        weak_ctx: &'async_trait WeakActorContext<A>,
        request_ctx: &'async_trait RequestContext,
        runtime_ref: &'async_trait RuntimeRef,
    ) -> BoxedSendFuture<'async_trait, ()>
    where
        Self: 'async_trait;
}

/// Callback wrapper for [`OnActivationCallbackTrait`]
pub type OnActorActivation<A> = Option<Arc<dyn OnActorActivationCallback<A>>>;

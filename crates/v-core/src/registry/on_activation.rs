use std::sync::Arc;

use v_async_runtime::AsyncRuntime;

use crate::{
    context::{RequestContext, RuntimeContext, WeakContext},
    utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

/// Callback function to be called when the actor is activated.
pub trait OnActorActivationCallback<R: AsyncRuntime, A: VirtualActor>: Send + Sync {
    /// Called when the actor is activated.
    fn call<'async_trait>(
        &'async_trait self,
        id: &'async_trait A::Id,
        weak_ctx: &'async_trait WeakContext<R>,
        request_ctx: &'async_trait RequestContext<R>,
        runtime_ctx: &'async_trait RuntimeContext<R>,
    ) -> BoxedSendFuture<'async_trait, ()>
    where
        Self: 'async_trait;
}

/// Callback wrapper for [`OnActivationCallbackTrait`]
pub type OnActorActivation<R, A> = Option<Arc<dyn OnActorActivationCallback<R, A>>>;

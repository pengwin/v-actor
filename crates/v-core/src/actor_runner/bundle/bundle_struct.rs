use v_async_runtime::AsyncRuntime;

use crate::{
    actor_runner::runner_trait::VirtualActorRunner,
    context::{RequestContext, WeakActorContext},
    utils::Promise,
    virtual_actor::VirtualActor,
};

/// Represents a bundle which can be used to run virtual actor on the executor.
/// It contains the mailbox callback which can be resolved to get mailbox sender
/// and actor runner.
pub struct VirtualActorBundle<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// The promise which can be resolved to get [`WeakActorContext`].
    pub ctx_promise: Promise<R, WeakActorContext<R, A>>,
    /// Request ctx
    pub request_ctx: RequestContext<R>,
    /// The run package to run the actual actor on the executor.
    pub runner: Box<dyn VirtualActorRunner<R>>,
}

impl<R, A> VirtualActorBundle<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new virtual actor bundle.
    ///
    /// # Arguments
    ///
    /// * `ctx_promise` - The promise which can be resolved to get [`WeakActorContext`].
    /// * `runner` - The run package to run the actual actor on the executor.
    pub fn new(
        ctx_promise: Promise<R, WeakActorContext<R, A>>,
        request_ctx: &RequestContext<R>,
        runner: Box<dyn VirtualActorRunner<R>>,
    ) -> Self {
        Self {
            request_ctx: request_ctx.clone(),
            ctx_promise,
            runner,
        }
    }
}

use crate::{
    actor_task::task_trait::VirtualActorTask,
    context::{RequestContext, WeakActorContext},
    utils::Promise,
    virtual_actor::VirtualActor,
};

/// Represents a context which can be used to run virtual actor on the executor.
/// It contains the mailbox callback which can be resolved to get mailbox sender
/// and actor runner.
pub struct ActorSpawnContext<A>
where
    A: VirtualActor,
{
    /// The promise which can be resolved to get [`WeakActorContext`].
    pub ctx_promise: Promise<WeakActorContext<A>>,
    /// Request ctx
    pub request_ctx: RequestContext,
    /// The run package to run the actual actor on the executor.
    pub runner: Box<dyn VirtualActorTask>,
}

impl<A> ActorSpawnContext<A>
where
    A: VirtualActor,
{
    /// Creates a new [`ActorSpawnContext`].
    ///
    /// # Arguments
    ///
    /// * `ctx_promise` - The promise which can be resolved to get [`WeakActorContext`].
    /// * `runner` - The run package to run the actual actor on the executor.
    pub fn new(
        ctx_promise: Promise<WeakActorContext<A>>,
        request_ctx: &RequestContext,
        runner: Box<dyn VirtualActorTask>,
    ) -> Self {
        Self {
            request_ctx: request_ctx.clone(),
            ctx_promise,
            runner,
        }
    }
}

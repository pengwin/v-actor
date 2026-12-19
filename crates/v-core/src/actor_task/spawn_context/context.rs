use crate::{
    actor_task::task_trait::VirtualActorTask, context::RequestContext, virtual_actor::VirtualActor,
};

/// Represents a context which can be used to run virtual actor on the executor.
/// It contains the mailbox callback which can be resolved to get mailbox sender
/// and actor runner.
pub struct ActorSpawnContext<A>
where
    A: VirtualActor,
{
    _a: std::marker::PhantomData<fn(A) -> A>,
    /// Request ctx
    pub request_ctx: RequestContext,
    /// The run package to run the actual actor on the executor.
    pub(crate) runner: Box<dyn VirtualActorTask>,
}

impl<A> ActorSpawnContext<A>
where
    A: VirtualActor,
{
    /// Creates a new [`ActorSpawnContext`].
    ///
    /// # Arguments
    ///
    /// * `ctx_promise` - The promise which can be resolved to get [`ActorRef`].
    /// * `runner` - The run package to run the actual actor on the executor.
    #[must_use]
    pub fn new(request_ctx: &RequestContext, runner: Box<dyn VirtualActorTask>) -> Self {
        Self {
            _a: std::marker::PhantomData,
            request_ctx: request_ctx.clone(),
            runner,
        }
    }
}

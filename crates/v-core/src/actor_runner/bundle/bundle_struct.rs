use v_async_runtime::AsyncRuntime;

use crate::{
    actor_runner::runner_trait::VirtualActorRunner, mailbox::MailboxTx, utils::Promise,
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
    /// The mailbox promise which can be resolved to get mailbox sender.
    pub mailbox_promise: Promise<R, MailboxTx<R, A>>,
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
    /// * `mailbox_promise` - The mailbox promise which can be awaited to get mailbox sender.
    /// * `runner` - The run package to run the actual actor on the executor.
    pub fn new(
        mailbox_promise: Promise<R, MailboxTx<R, A>>,
        runner: Box<dyn VirtualActorRunner<R>>,
    ) -> Self {
        Self {
            mailbox_promise,
            runner,
        }
    }
}

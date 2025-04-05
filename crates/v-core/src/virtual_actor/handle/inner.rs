use v_async_runtime::AsyncRuntime;

use crate::{
    mailbox::MailboxTx,
    message::{FromMessage, Message},
    utils::Promise,
    virtual_actor::{MessageSendError, VirtualActor},
};

use super::{ActorTaskJoinHandle, Envelope};

pub struct Inner<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    mailbox_tx: MailboxTx<R, A>,
    task: Option<ActorTaskJoinHandle<R>>,
}

impl<R, A> Inner<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new actor handle from the mailbox sender.
    pub const fn new(mailbox_tx: MailboxTx<R, A>, task: Option<ActorTaskJoinHandle<R>>) -> Self {
        Self { mailbox_tx, task }
    }

    pub async fn dispatch_envelope(
        &self,
        envelope: Envelope<R, A>,
    ) -> Result<(), MessageSendError> {
        self.mailbox_tx.send_envelope(envelope).await?;
        Ok(())
    }

    pub async fn dispatch<M: Message>(&self, msg: M) -> Result<(), MessageSendError>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        self.mailbox_tx.send(msg, None).await?;
        Ok(())
    }

    pub async fn send<M: Message>(&self, msg: M) -> Result<M::Result, MessageSendError>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        let (tx, rx) = Promise::<R, M::Result>::new();
        self.mailbox_tx.send(msg, Some(tx)).await?;
        let response = rx.wait().await?;
        Ok(response)
    }

    pub fn is_finished(&self) -> Option<bool> {
        self.task.as_ref().map(ActorTaskJoinHandle::is_finished)
    }

    pub const fn take_task(&mut self) -> Option<ActorTaskJoinHandle<R>> {
        self.task.take()
    }
}

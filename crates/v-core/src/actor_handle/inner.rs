use std::time::Duration;

use v_async_runtime::AsyncRuntime;

use crate::{
    context::{MessageContext, WeakActorContext},
    mailbox::{ActorStoppedReasons, MailboxSenderError},
    message::{FromMessage, Message},
    utils::{ErrWithData, Promise},
    virtual_actor::{ActorName, MessageSendError, VirtualActor},
};

use super::{ActorTaskJoinHandle, Envelope};

pub struct Inner<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    pub id: A::Id,
    // Underlying local actor name for which handle was created
    pub actor_name: ActorName,
    weak_ctx: WeakActorContext<R, A>,
    task: Option<ActorTaskJoinHandle<R>>,
}

impl<R, A> Inner<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    /// Creates a new actor handle from the mailbox sender.
    pub const fn new(
        id: A::Id,
        actor_name: ActorName,
        ctx: WeakActorContext<R, A>,
        task: Option<ActorTaskJoinHandle<R>>,
    ) -> Self {
        Self {
            id,
            actor_name,
            weak_ctx: ctx,
            task,
        }
    }

    pub async fn send<E>(
        &self,
        envelope: E,
    ) -> Result<(), ErrWithData<A::Envelope<R>, MessageSendError>>
    where
        E: Into<A::Envelope<R>>,
    {
        let Some(ctx) = self.weak_ctx.upgrade() else {
            let err = MessageSendError::MailboxSendError(MailboxSenderError::ActorStopped(
                ActorStoppedReasons::ActorContextDropped,
            ));
            return Err((Some(envelope.into()), err).into());
        };

        ctx.mailbox()
            .send(envelope, &self.weak_ctx)
            .await
            .map_err(ErrWithData::into_self)
    }

    pub async fn dispatch_message<M: Message>(
        &self,
        msg: MessageContext<R, M>,
    ) -> Result<(), ErrWithData<MessageContext<R, M>, MessageSendError>>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        self.send((msg, None))
            .await
            .map_err(MessageSendError::map_with_data::<R, A, M>)?;
        Ok(())
    }

    pub async fn send_message<M: Message>(
        &self,
        msg: MessageContext<R, M>,
    ) -> Result<M::Result, ErrWithData<MessageContext<R, M>, MessageSendError>>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        let (tx, rx) = Promise::new();
        self.send((msg, Some(tx.into())))
            .await
            .map_err(MessageSendError::map_with_data::<R, A, M>)?;
        let response = rx
            .wait()
            .await
            .map_err(ErrWithData::from_err)?
            .map_err(ErrWithData::from_err)?;
        Ok(response)
    }

    pub fn is_graceful_stopped(&self) -> bool {
        let Some(ctx) = self.weak_ctx.upgrade() else {
            return true;
        };
        ctx.ctx().is_graceful_stopped()
    }

    pub fn is_finished(&self) -> bool {
        let Some(ctx) = self.weak_ctx.upgrade() else {
            return true;
        };

        if ctx.ctx().is_finished() {
            return true;
        }

        self.task
            .as_ref()
            .is_some_and(ActorTaskJoinHandle::is_finished)
    }

    pub fn weak_ctx(&self) -> &WeakActorContext<R, A> {
        &self.weak_ctx
    }

    pub(crate) async fn wait_for_finish(&self) {
        let Some(ctx) = self.weak_ctx.upgrade() else {
            return;
        };
        ctx.wait_for_finish().await;
    }

    pub(crate) async fn wait_shutdown(&self, timeout: Duration) -> bool {
        let Some(task) = &self.task else {
            return true;
        };
        let poll_interval = Duration::from_millis(1);
        task.wait_for_finish(poll_interval, timeout).await
    }

    pub(crate) async fn shutdown_gracefully(&self, with_wait: bool) {
        if let Some(ctx) = self.weak_ctx.upgrade() {
            ctx.graceful_shutdown();
            if with_wait {
                ctx.wait_for_finish().await;
            }
        }
    }
}

impl<R, A> Drop for Inner<R, A>
where
    R: AsyncRuntime,
    A: VirtualActor,
{
    fn drop(&mut self) {
        let Some(ctx) = self.weak_ctx.upgrade() else {
            return;
        };
        ctx.stop();
    }
}

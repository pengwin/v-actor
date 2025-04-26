use std::time::Duration;

use v_async_runtime::AsyncRuntime;

use crate::{
    context::WeakActorContext,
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
    // Underlying local actor name for which handle was created
    actor_name: ActorName,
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
        actor_name: ActorName,
        ctx: WeakActorContext<R, A>,
        task: Option<ActorTaskJoinHandle<R>>,
    ) -> Self {
        Self {
            actor_name,
            weak_ctx: ctx,
            task,
        }
    }

    pub async fn dispatch<M: Message>(&self, msg: M) -> Result<(), ErrWithData<M, MessageSendError>>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        let Some(ctx) = self.weak_ctx.upgrade() else {
            return Err(Self::actor_stopped_err(msg));
        };
        ctx.mailbox()
            .send(msg, None, &self.weak_ctx)
            .await
            .map_err(ErrWithData::into_self)?;
        Ok(())
    }

    pub async fn send<M: Message>(
        &self,
        msg: M,
    ) -> Result<M::Result, ErrWithData<M, MessageSendError>>
    where
        Envelope<R, A>: FromMessage<R, M>,
    {
        let Some(ctx) = self.weak_ctx.upgrade() else {
            return Err(Self::actor_stopped_err(msg));
        };
        let (tx, rx) = Promise::new();
        ctx.mailbox()
            .send(msg, Some(tx.into()), &self.weak_ctx)
            .await
            .map_err(ErrWithData::into_self)?;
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

    #[allow(clippy::missing_const_for_fn)]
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

    pub(crate) async fn shutdown_gracefully(&self) {
        if let Some(ctx) = self.weak_ctx.upgrade() {
            ctx.graceful_shutdown();
            ctx.wait_for_finish().await;
        }
    }

    pub(crate) const fn name(&self) -> ActorName {
        self.actor_name
    }

    fn actor_stopped_err<M: Message>(msg: M) -> ErrWithData<M, MessageSendError> {
        let err = MessageSendError::MailboxSendError(MailboxSenderError::ActorStopped(
            ActorStoppedReasons::ActorContextDropped,
        ));
        (Some(msg), err).into()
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

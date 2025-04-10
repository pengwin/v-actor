use std::panic::AssertUnwindSafe;

use futures_lite::{FutureExt, future::BoxedLocal};
use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{
        Actor, ActorEnvelope, ActorFactory, ActorFactoryType, ActorId, ActorMailboxTx,
        ActorVirtualRef,
    },
    actor_runner::runner_trait::VirtualActorRunner,
    context::ActorContext,
    mailbox::new_mailbox,
    message::HandleBy,
    utils::{Promise, PromiseResolver},
};

use super::error::ActorRunnerError;

pub struct ActorRunner<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    inner: Option<Inner<R, LA>>,
}

impl<R, LA> ActorRunner<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    pub fn new(
        id: ActorId<R, LA>,
        mailbox_size: usize,
        factory: &ActorFactoryType<R, LA>,
        ctx: ActorContext<R>,
    ) -> (Promise<R, ActorMailboxTx<R, LA>>, Self) {
        let (promise, inner) = Inner::new(id, mailbox_size, factory, ctx);
        (promise, Self { inner: Some(inner) })
    }

    fn run_inner(&mut self) -> BoxedLocal<Result<(), ActorRunnerError>> {
        self.inner
            .take()
            .map_or_else(Self::actor_already_started_err, |r| r.run_actor())
    }

    fn actor_already_started_err() -> BoxedLocal<Result<(), ActorRunnerError>> {
        Box::pin(async {
            Err(ActorRunnerError::AlreadyStarted(
                "ActorRunner is already started".to_owned(),
            ))
        })
    }
}

impl<R, LA> VirtualActorRunner<R> for ActorRunner<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    fn run(&mut self) -> BoxedLocal<Result<(), ActorRunnerError>> {
        self.run_inner()
    }
}

struct Inner<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    id: ActorId<R, LA>,
    mailbox_size: usize,
    mbox_promise_resolver: PromiseResolver<R, ActorMailboxTx<R, LA>>,
    factory: ActorFactoryType<R, LA>,
    ctx: ActorContext<R>,
}

impl<R, LA> Inner<R, LA>
where
    R: AsyncRuntime,
    LA: Actor<R>,
    ActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    pub fn new(
        id: ActorId<R, LA>,
        mailbox_size: usize,
        factory: &ActorFactoryType<R, LA>,
        ctx: ActorContext<R>,
    ) -> (Promise<R, ActorMailboxTx<R, LA>>, Self) {
        let (mbox_promise_resolver, mbox_promise) = Promise::<R, ActorMailboxTx<R, LA>>::new();

        (
            mbox_promise,
            Self {
                id,
                mailbox_size,
                mbox_promise_resolver,
                factory: factory.clone(),
                ctx,
            },
        )
    }

    fn run_actor(self) -> BoxedLocal<Result<(), ActorRunnerError>> {
        Box::pin(async move {
            let ctx = self.ctx.clone();
            let fut = AssertUnwindSafe(self.run_inner());
            let res = fut.catch_unwind().await;

            let res = match res {
                Ok(res) => res,
                Err(err) => return Err(ActorRunnerError::from(err)),
            };

            ctx.set_finished();
            ctx.notify_finish();
            res
        })
    }

    async fn run_inner(self) -> Result<(), ActorRunnerError> {
        let mut local_actor = self.factory.create(self.id.clone()).await;

        let (mbox_tx, mut mbox_rx) =
            new_mailbox::<R, ActorVirtualRef<R, LA>>(self.mailbox_size);

        self.mbox_promise_resolver
            .resolve(mbox_tx)
            .map_err(ActorRunnerError::MailboxPromiseResolve)?;

        while let Some(envelope) = mbox_rx.recv(&self.ctx).await {
            let handle_res = envelope.handle_by(&mut local_actor, &self.ctx).await;
            if let Err(err) = handle_res {
                return Err(ActorRunnerError::MessageProcessingError(err));
            }
        }

        Ok(())
    }
}

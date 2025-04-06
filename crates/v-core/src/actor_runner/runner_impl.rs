use futures_lite::future::BoxedLocal;
use v_async_runtime::AsyncRuntime;

use crate::{
    actor::{
        Actor, ActorEnvelope, ActorFactory, ActorFactoryType, ActorId, ActorMailboxTx,
        ActorVirtualRef,
    },
    actor_runner::runner_trait::VirtualActorRunner,
    mailbox::new_mailbox,
    message::HandleBy,
    context::ActorContext,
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
    ) -> (Promise<R, ActorMailboxTx<R, LA>>, Self) {
        let (promise, inner) = Inner::new(id, mailbox_size, factory);
        (promise, Self { inner: Some(inner) })
    }

    fn run_inner(&mut self, ctx: ActorContext<R>) -> BoxedLocal<Result<(), ActorRunnerError>> {
        self.inner
            .take()
            .map_or_else(Self::actor_already_started_err, |r| r.run_actor(ctx))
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
    fn run(&mut self, ctx: ActorContext<R>) -> BoxedLocal<Result<(), ActorRunnerError>> {
        self.run_inner(ctx)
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
    ) -> (Promise<R, ActorMailboxTx<R, LA>>, Self) {
        let (mbox_promise_resolver, mbox_promise) = Promise::<R, ActorMailboxTx<R, LA>>::new();

        (
            mbox_promise,
            Self {
                id,
                mailbox_size,
                mbox_promise_resolver,
                factory: factory.clone(),
            },
        )
    }

    fn run_actor(self, ctx: ActorContext<R>) -> BoxedLocal<Result<(), ActorRunnerError>> {
        Box::pin(self.run_inner(ctx))
    }

    async fn run_inner(self, ctx: ActorContext<R>) -> Result<(), ActorRunnerError> {
        let mut local_actor = self.factory.create(self.id.clone()).await;

        let (mbox_tx, mut mbox_rx) = new_mailbox::<R, ActorVirtualRef<R, LA>>(self.mailbox_size);

        self.mbox_promise_resolver
            .resolve(mbox_tx)
            .map_err(ActorRunnerError::MailboxPromiseResolve)?;

        while let Some(envelope) = mbox_rx.recv(&ctx).await {
            let handle_res = envelope.handle_by(&mut local_actor, &ctx).await;
            if let Err(err) = handle_res {
                return Err(ActorRunnerError::MessageProcessingError(err));
            }
        }

        Ok(())
    }
}

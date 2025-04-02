use futures_lite::future::BoxedLocal;
use v_core_runtime::Runtime;

use crate::{
    actor::{
        Actor, ActorFactory, ActorMailboxTx, ActorVirtualRef, LocalActorEnvelope,
        LocalActorFactoryType, LocalActorId,
    },
    actor_runner::runner_trait::VirtualActorRunner,
    mailbox::new_mailbox,
    message::HandleBy,
    utils::{Promise, PromiseResolver},
};

use super::error::ActorRunnerError;

pub struct ActorRunner<R, LA>
where
    R: Runtime,
    LA: Actor<R>,
    LocalActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    inner: Option<Inner<R, LA>>,
}

impl<R, LA> ActorRunner<R, LA>
where
    R: Runtime,
    LA: Actor<R>,
    LocalActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    pub fn new(
        id: LocalActorId<R, LA>,
        mailbox_size: usize,
        factory: &LocalActorFactoryType<R, LA>,
    ) -> (Promise<R, ActorMailboxTx<R, LA>>, Self) {
        let (promise, inner) = Inner::new(id, mailbox_size, factory);
        (promise, Self { inner: Some(inner) })
    }

    fn run_inner(&mut self) -> BoxedLocal<Result<(), ActorRunnerError>> {
        self.inner
            .take()
            .map_or_else(Self::actor_already_started_err, Inner::run_actor)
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
    R: Runtime,
    LA: Actor<R>,
    LocalActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    fn run(&mut self) -> BoxedLocal<Result<(), ActorRunnerError>> {
        self.run_inner()
    }
}

struct Inner<R, LA>
where
    R: Runtime,
    LA: Actor<R>,
    LocalActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    id: LocalActorId<R, LA>,
    mailbox_size: usize,
    mbox_promise_resolver: PromiseResolver<R, ActorMailboxTx<R, LA>>,
    factory: LocalActorFactoryType<R, LA>,
}

impl<R, LA> Inner<R, LA>
where
    R: Runtime,
    LA: Actor<R>,
    LocalActorEnvelope<R, LA>: HandleBy<R, LA>,
{
    pub fn new(
        id: LocalActorId<R, LA>,
        mailbox_size: usize,
        factory: &LocalActorFactoryType<R, LA>,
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

    fn run_actor(self) -> BoxedLocal<Result<(), ActorRunnerError>> {
        Box::pin(self.run_inner())
    }

    async fn run_inner(self) -> Result<(), ActorRunnerError> {
        let mut local_actor = self.factory.create(self.id).await;

        let (mbox_tx, mut mbox_rx) = new_mailbox::<R, ActorVirtualRef<R, LA>>(self.mailbox_size);

        self.mbox_promise_resolver
            .resolve(mbox_tx)
            .map_err(ActorRunnerError::MailboxPromiseResolve)?;

        while let Some(envelope) = mbox_rx.recv().await {
            let handle_res = envelope.handle_by(&mut local_actor).await;
            if let Err(err) = handle_res {
                return Err(ActorRunnerError::MessageRespondError(err));
            }
        }

        Ok(())
    }
}

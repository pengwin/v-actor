use std::sync::Arc;

use arc_swap::ArcSwap;

use v_async_runtime::{OnceCellAsync, Runtime};

use crate::{
    actor_runner::{SpawnActorMessage, VirtualActorBundleFactory, VirtualActorSpawner}, executor::types::SpawnerMailboxPromise, mailbox::MailboxTx, utils::Promise, virtual_actor::{ActorHandle, VirtualActor}
};

use super::errors::ActorSpawnError;

type PromiseSpawnerMailboxRx<R> = Promise<R, SpawnerMailboxPromise<R>>;
type OptionPromiseRx<R> = Option<PromiseSpawnerMailboxRx<R>>;
type ArcPromiseRx<R> = Arc<OptionPromiseRx<R>>;
type ArcSwapPromiseRx<R> = ArcSwap<OptionPromiseRx<R>>;

pub struct Inner<R: Runtime> {
    spawner_mbox_promise: Arc<ArcSwapPromiseRx<R>>,
    spawner_mailbox: R::OnceCellAsync<ActorHandle<R, VirtualActorSpawner>>,
}

impl<R> Inner<R>
where
    R: Runtime,
{
    pub fn new(lazy_rx: Promise<R, SpawnerMailboxPromise<R>>) -> Self {
        Self {
            spawner_mbox_promise: Arc::new(ArcSwap::new(Arc::new(Some(lazy_rx)))),
            spawner_mailbox: Default::default(),
        }
    }

    pub async fn spawn<A, P>(
        &self,
        id: A::Id,
        bundle_factory: &P,
    ) -> Result<ActorHandle<R, A>, ActorSpawnError>
    where
        A: VirtualActor,
        P: VirtualActorBundleFactory<R, A>,
    {
        let bundle = bundle_factory.create(id);
        let spawn_message = SpawnActorMessage::<R>::new(bundle.runner);
        let spawner = self.get_mailbox().await?;
        spawner.send(spawn_message).await?;
        let mailbox = bundle
            .mailbox_promise
            .wait()
            .await
            .map_err(ActorSpawnError::actor_mbox)?;
        Ok(ActorHandle::new(mailbox))
    }

    async fn get_mailbox(&self) -> Result<&ActorHandle<R, VirtualActorSpawner>, ActorSpawnError> {
        let lazy_swap_rx = self.spawner_mbox_promise.clone();
        let spawner_mailbox = self
            .spawner_mailbox
            .get_or_try_init(|| async move { Self::init_spawner_handler(lazy_swap_rx).await })
            .await?;

        Ok(spawner_mailbox)
    }

    async fn init_spawner_handler(
        spawner_mbox_promise: Arc<ArcSwapPromiseRx<R>>,
    ) -> Result<ActorHandle<R, VirtualActorSpawner>, ActorSpawnError> {
        let mailbox = Self::wait_mailbox(spawner_mbox_promise).await?;
        Ok(ActorHandle::new(mailbox))
    }

    async fn wait_mailbox(
        spawner_mbox_promise: Arc<ArcSwapPromiseRx<R>>,
    ) -> Result<MailboxTx<R, VirtualActorSpawner>, ActorSpawnError> {
        let promise_spawner_mbox = Self::take_mbox_promise(&spawner_mbox_promise)?;
        let mbox_rx = promise_spawner_mbox
            .wait()
            .await
            .map_err(ActorSpawnError::spawner_mbox)?;
        let mbox = mbox_rx
            .wait()
            .await
            .map_err(ActorSpawnError::spawner_mbox)?;
        Ok(mbox)
    }

    fn take_mbox_promise(
        spawner_mbox_promise: &ArcSwapPromiseRx<R>,
    ) -> Result<PromiseSpawnerMailboxRx<R>, ActorSpawnError> {
        // replace value in arc swap with None to get old value
        let old_arc: ArcPromiseRx<R> = spawner_mbox_promise.swap(Arc::new(None));
        // unwrap old value
        let old_tx = Arc::<_>::into_inner(old_arc).ok_or_else(|| {
            ActorSpawnError::ResolveSpawnerMailbox("Unable to get mailbox from arc swap".to_owned())
        })?;
        // check the old value
        old_tx.ok_or_else(|| {
            ActorSpawnError::ResolveSpawnerMailbox("spawner mailbox is empty".to_owned())
        })
    }
}

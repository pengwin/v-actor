use crate::{actor_runner::VirtualActorSpawner, mailbox::MailboxTx, utils::Promise};

pub type SpawnerMailboxTx<R> = MailboxTx<R, VirtualActorSpawner>;
pub type SpawnerMailboxPromise<R> = Promise<R, SpawnerMailboxTx<R>>;

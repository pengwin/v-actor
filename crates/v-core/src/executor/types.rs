use crate::{actor_runner::VirtualActorSpawner, mailbox::MailboxTx, utils::Promise};

/// Type for the executor name
pub type ExecutorName = &'static str;

pub type SpawnerMailboxTx<R> = MailboxTx<R, VirtualActorSpawner>;
pub type SpawnerMailboxPromise<R> = Promise<R, SpawnerMailboxTx<R>>;

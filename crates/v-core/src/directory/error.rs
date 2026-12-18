use crate::{
    executor::{ActorSpawnError, registry::ExecutorsRegistryError},
    message::MessageProcessingError,
    utils::PromiseError,
    virtual_actor::MessageSendError,
};

/// Errors of the directory and of sending through it.
#[derive(Debug, thiserror::Error)]
pub enum DirectoryError {
    /// The directory has no shard to place an actor on.
    #[error("The directory has no shards")]
    NoShards,
    /// A migration named a shard the directory does not have.
    #[error("Shard {shard} is out of range of {shards} shards")]
    ShardOutOfRange {
        /// The shard asked for.
        shard: u32,
        /// Number of shards.
        shards: u32,
    },
    /// The executor of a shard could not be found or started.
    #[error("Shard executor error: {0}")]
    Executor(#[from] ExecutorsRegistryError),
    /// The instance could not be started on its shard.
    #[error("Activation failed: {0}")]
    Activation(#[from] ActorSpawnError),
    /// The message could not be put into the mailbox.
    #[error("Send failed: {0}")]
    Send(#[from] MessageSendError),
    /// The reply did not come back.
    #[error("Reply failed: {0}")]
    Reply(#[from] PromiseError),
    /// The actor failed to handle the message.
    #[error("Message processing failed: {0}")]
    Processing(#[from] MessageProcessingError),
}

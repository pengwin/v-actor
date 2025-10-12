use crate::{actor_task::ActorRunnerError, virtual_actor::MessageSendError};

/// [`Actor`] spawn errors
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum ActorSpawnError {
    /// Cancelled
    #[error("Cancelled")]
    Cancelled,
    /// Cancelled
    #[error("Runtime is dropped")]
    RuntimeIsDropped,
    /// Unable to get spawner mailbox
    #[error("Unable to get spawner mailbox: {0}")]
    ResolveSpawnerMailbox(String),
    /// Unable to get actor mailbox
    #[error("Wait actor to start timeout")]
    ActorStartTimeout,
    /// unable to send spawner envelope
    #[error("Unable to send spawner envelope: {0}")]
    SendSpawnerMessage(#[from] MessageSendError),
    /// Actor unexpectedly finished without errors
    #[error("Actor unexpectedly finished without errors")]
    ActorFinishedWithoutError,
    /// Wait start error
    #[error("WaitStartError")]
    WaitStartError,
    /// Actor finished with errors
    #[error("Actor finished with errors: {0}")]
    ActorFinishedWithError(#[from] ActorRunnerError),
}

use v_async_runtime::MpscSenderError;

use crate::{
    context::MessageContext,
    message::{FromMessage, Message},
    utils::{ErrWithData, PromiseError},
    virtual_actor::VirtualActor,
};

/// Reasons for actor stopping
#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ActorStoppedReasons {
    /// Actor context dropped
    ActorContextDropped,
    /// Graceful cancellation requested
    GracefulCancellationRequested,
    /// Actor task is finished
    ActorTaskFinished,
}

impl From<v_verified_core::lifecycle::SendRejectReason> for ActorStoppedReasons {
    fn from(reason: v_verified_core::lifecycle::SendRejectReason) -> Self {
        match reason {
            v_verified_core::lifecycle::SendRejectReason::ContextDropped => {
                Self::ActorContextDropped
            }
            v_verified_core::lifecycle::SendRejectReason::GracefulCancellationRequested => {
                Self::GracefulCancellationRequested
            }
            v_verified_core::lifecycle::SendRejectReason::TaskFinished => Self::ActorTaskFinished,
        }
    }
}

impl From<&ActorStoppedReasons> for v_verified_core::lifecycle::SendRejectReason {
    fn from(reason: &ActorStoppedReasons) -> Self {
        match reason {
            ActorStoppedReasons::ActorContextDropped => Self::ContextDropped,
            ActorStoppedReasons::GracefulCancellationRequested => {
                Self::GracefulCancellationRequested
            }
            ActorStoppedReasons::ActorTaskFinished => Self::TaskFinished,
        }
    }
}

/// Mailbox sender error
#[derive(Debug, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum MailboxSenderError {
    /// Underlying sender error
    #[error("Channel error: {0}")]
    SenderError(#[from] MpscSenderError),
    /// Sending cancelled
    #[error("Sending cancelled")]
    SendingCancelled,
    /// Underlying sender error
    #[error("Actor stopped. Reason: {0:?}")]
    ActorStopped(ActorStoppedReasons),
    /// Waiting for result promise error
    #[error("Waiting for result error: {0}")]
    PromiseError(#[from] PromiseError),
}

impl MailboxSenderError {
    pub(crate) fn map_with_data<A, M>(
        e: ErrWithData<A::Envelope, Self>,
    ) -> ErrWithData<MessageContext<M>, Self>
    where
        A: VirtualActor,
        M: Message,
        A::Envelope: FromMessage<M>,
    {
        let msg = e
            .data
            .map(|e| e.try_into().ok())
            .and_then(|e| e.map(|(msg, _)| msg));
        ErrWithData::new(e.error, msg)
    }
}

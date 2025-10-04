use serde::{Deserialize, Serialize};
use v_core::{transport::TransportErrorTrait, virtual_actor::ActorAddressError};

#[derive(Debug, thiserror::Error, Serialize, Deserialize)]
pub enum ReqwestClientTransportError {
    #[error("Reqwest error: {0}")]
    ReqwestError(String),
    #[error("Response deserialization error: {0}")]
    ResponseDeserialization(String),
    #[error("Http error: StatusCode: [{status_code}], Message: {message}")]
    HttpError { status_code: u16, message: String },
    #[error("Reqwest body collect error: {0}")]
    BodyCollectError(String),
    #[error("Remote actor error: {0:?}")]
    RemoteError(ActorAddressError),
    #[error("Response receive error: {0}")]
    ResponseReceiveError(String),
}

impl TransportErrorTrait for ReqwestClientTransportError {
    fn try_as_remote_error(self) -> Result<ActorAddressError, Self> {
        if let Self::RemoteError(err) = self {
            Ok(err)
        } else {
            Err(self)
        }
    }
}

use serde::{Serialize, de::DeserializeOwned};

use crate::virtual_actor::ActorAddressError;

/// A trait for serializable transport errors that can be converted to `ActorAddressError` in case of error from remote actor.
pub trait TransportErrorTrait:
    std::error::Error + Send + Sync + Serialize + DeserializeOwned + 'static
{
    /// Try to convert the error to `ActorAddressError`.
    /// 
    /// # Errors
    /// 
    /// Returns `Err(self)` if the error cannot be converted to `ActorAddressError`.
    fn try_as_remote_error(self) -> Result<ActorAddressError, Self>;
}

use super::ClusterError;

/// How a transport encodes actor ids and messages between nodes.
///
/// Every node of a cluster uses the same codec. The owner of an id does not depend on it:
/// owners are always computed from the JSON form of the id.
pub trait Codec: Copy + Send + Sync + 'static {
    /// Encodes `value`.
    ///
    /// # Errors
    ///
    /// Returns an error when `value` cannot be encoded.
    fn encode<T: serde::Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, ClusterError>;

    /// Decodes a value from `bytes`.
    ///
    /// # Errors
    ///
    /// Returns an error when `bytes` do not hold a value of type `T`.
    fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, ClusterError>;
}

/// JSON, the codec of the HTTP transport.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonCodec;

impl Codec for JsonCodec {
    fn encode<T: serde::Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, ClusterError> {
        serde_json::to_vec(value).map_err(|err| ClusterError::Serialization(err.to_string()))
    }

    fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, ClusterError> {
        serde_json::from_slice(bytes).map_err(|err| ClusterError::Serialization(err.to_string()))
    }
}

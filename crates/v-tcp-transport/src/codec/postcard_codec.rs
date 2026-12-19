use v_core::cluster::{ClusterError, Codec};

/// postcard: a compact binary form of the serde data model, without field names.
#[derive(Debug, Clone, Copy, Default)]
pub struct PostcardCodec;

impl Codec for PostcardCodec {
    fn encode<T: serde::Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, ClusterError> {
        postcard::to_allocvec(value).map_err(|err| ClusterError::Serialization(err.to_string()))
    }

    fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, ClusterError> {
        postcard::from_bytes(bytes).map_err(|err| ClusterError::Serialization(err.to_string()))
    }
}

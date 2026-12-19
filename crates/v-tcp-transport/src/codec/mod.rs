//! The codec of the TCP transport: postcard over the serde types of the actors.

mod postcard_codec;

pub use postcard_codec::PostcardCodec;

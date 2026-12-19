//! The handshake that opens every connection: who connects, and whether both ends can talk.

mod hello;
#[cfg(test)]
mod hello_tests;

pub use hello::{
    CODEC, HANDSHAKE_TIMEOUT, Hello, HelloReply, Identity, MAGIC, PROTOCOL_VERSION, Welcome,
};

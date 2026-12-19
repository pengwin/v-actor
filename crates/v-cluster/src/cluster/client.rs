use v_core::{
    message::{FromMessage, Message},
    utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

use super::{ClusterError, ClusterNode, Codec, DirectoryReply, DirectoryRequest, HostedReply};

/// Sends directory requests to other nodes. A failed call may or may not have reached the
/// node: the protocol tolerates both, and the caller sends the request again.
pub trait DirectoryClient: Send + Sync + 'static {
    /// Sends `request` to `node` and waits for its answer.
    fn call<'a>(
        &'a self,
        node: &'a ClusterNode,
        request: &'a DirectoryRequest,
    ) -> BoxedSendFuture<'a, Result<DirectoryReply, ClusterError>>;
}

/// Sends messages to an instance on another node.
pub trait MessageClient: Send + Sync + 'static {
    /// How messages are encoded for this client.
    type Codec: Codec;

    /// Sends `message`, encoded by [`MessageClient::Codec`], to the instance `generation` of `id` on `node` and waits for the
    /// reply, or only until it was accepted when `wait_reply` is false.
    fn deliver<'a, A, M>(
        &'a self,
        node: &'a ClusterNode,
        id: &'a A::Id,
        generation: u64,
        message: &'a [u8],
        wait_reply: bool,
    ) -> BoxedSendFuture<'a, Result<HostedReply<Option<M::Result>>, ClusterError>>
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage<M>;
}

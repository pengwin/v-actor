use std::marker::PhantomData;

use bytes::Bytes;
use v_cluster::{ClusterRegistry, HostedReply};
use v_core::{
    message::{FromMessage, Message},
    utils::BoxedSendFuture,
    virtual_actor::{ActorName, VirtualActor},
};

/// Delivers the messages of one type to the instances of one actor type a node hosts.
pub trait Route: Send + Sync + 'static {
    /// Names of the actor and message type, to tell two routes with the same id apart.
    fn names(&self) -> (ActorName, String);

    /// Decodes `payload`, delivers the message and returns the encoded answer.
    fn handle<'a>(
        &'a self,
        registry: &'a ClusterRegistry,
        payload: Bytes,
        wait_reply: bool,
    ) -> BoxedSendFuture<'a, Vec<u8>>;
}

/// The route of the messages `M` of the actor type `A`.
pub struct MessageRoute<A, M> {
    _types: PhantomData<fn() -> (A, M)>,
}

impl<A, M> MessageRoute<A, M> {
    pub const fn new() -> Self {
        Self {
            _types: PhantomData,
        }
    }
}

impl<A, M> Route for MessageRoute<A, M>
where
    A: VirtualActor,
    M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    A::Envelope: FromMessage<M>,
{
    fn names(&self) -> (ActorName, String) {
        (A::name(), M::name().as_str().to_owned())
    }

    fn handle<'a>(
        &'a self,
        registry: &'a ClusterRegistry,
        payload: Bytes,
        wait_reply: bool,
    ) -> BoxedSendFuture<'a, Vec<u8>> {
        Box::pin(async move {
            let reply = match decode::<A, M>(&payload) {
                Ok((id, generation, message)) => match registry.directory::<A>() {
                    Some(directory) => {
                        directory
                            .deliver_hosted(&id, generation, message, wait_reply)
                            .await
                    }
                    None => HostedReply::Failed(format!("actor {} is not here", A::name())),
                },
                Err(err) => HostedReply::Failed(format!("bad message: {err}")),
            };
            postcard::to_allocvec(&reply).unwrap_or_else(|err| {
                let failed = HostedReply::<()>::Failed(format!("reply not encoded: {err}"));
                postcard::to_allocvec(&failed).unwrap_or_default()
            })
        })
    }
}

/// Splits a message payload into the id, the generation and the message.
fn decode<A, M>(payload: &[u8]) -> Result<(A::Id, u64, M), postcard::Error>
where
    A: VirtualActor,
    M: serde::de::DeserializeOwned,
{
    let ((id, generation), message) = postcard::take_from_bytes::<(A::Id, u64)>(payload)?;
    Ok((id, generation, postcard::from_bytes(message)?))
}

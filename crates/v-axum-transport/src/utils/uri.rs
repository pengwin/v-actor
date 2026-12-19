use v_core::{
    message::{FromMessage, Message},
    virtual_actor::VirtualActor,
};

/// Url for the send message endpoint
#[must_use]
pub fn actor_send_uri<A, M>() -> String
where
    A: VirtualActor,
    A::Envelope: FromMessage<M>,
    M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    <A as VirtualActor>::Envelope: FromMessage<M>,
{
    format!("/actor/{}/send/{}", A::name(), M::name())
}

/// Url for the dispatch message endpoint
#[must_use]
pub fn actor_dispatch_uri<A, M>() -> String
where
    A: VirtualActor,
    A::Envelope: FromMessage<M>,
    M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
    <A as VirtualActor>::Envelope: FromMessage<M>,
{
    format!("/actor/{}/dispatch/{}", A::name(), M::name())
}

/// Url of the directory protocol of a cluster node.
pub const CLUSTER_DIRECTORY_URI: &str = "/cluster/directory";

/// Url for messages to an instance a cluster node hosts; `wait_reply` selects the endpoint
/// that answers with the reply of the actor instead of once the message was accepted.
#[must_use]
pub fn cluster_message_uri<A, M>(wait_reply: bool) -> String
where
    A: VirtualActor,
    M: Message,
{
    let kind = if wait_reply { "ask" } else { "tell" };
    format!("/cluster/actor/{}/{kind}/{}", A::name(), M::name())
}

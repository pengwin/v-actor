use axum::{Json, extract::State};
use v_cluster::{ClusterRegistry, DirectoryReply, DirectoryRequest, HostedMessage, HostedReply};
use v_core::{
    message::{FromMessage, Message},
    virtual_actor::VirtualActor,
};

/// Hands a request of the directory protocol to the directory of its actor type.
pub async fn directory_handler(
    State(registry): State<ClusterRegistry>,
    Json(request): Json<DirectoryRequest>,
) -> Json<DirectoryReply> {
    Json(registry.handle(request).await)
}

/// Delivers a message to an instance this node hosts; `WAIT_REPLY` selects whether the answer
/// carries the reply of the actor.
pub async fn message_handler<A, M, const WAIT_REPLY: bool>(
    State(registry): State<ClusterRegistry>,
    Json(hosted): Json<HostedMessage<A::Id, M>>,
) -> Json<HostedReply<Option<M::Result>>>
where
    A: VirtualActor,
    M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    A::Envelope: FromMessage<M>,
{
    let Some(directory) = registry.directory::<A>() else {
        return Json(HostedReply::Failed(format!(
            "actor {} is not in the cluster",
            A::name()
        )));
    };
    Json(
        directory
            .deliver_hosted(&hosted.id, hosted.generation, hosted.message, WAIT_REPLY)
            .await,
    )
}

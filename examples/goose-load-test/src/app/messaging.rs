use goose::prelude::*;

use v_actor::{
    message::FromMessage,
    prelude::{Message, VirtualActor},
    transport::servers::axum_server::{
        ActorMessageDto,
        utils::{actor_dispatch_uri, actor_send_uri},
    },
};

#[allow(clippy::future_not_send)]
pub async fn send_message<A, M>(id: &A::Id, message: M, user: &mut GooseUser) -> TransactionResult
where
    A: VirtualActor,
    A::Envelope: FromMessage<M>,
    M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    <A as VirtualActor>::Envelope: FromMessage<M>,
{
    let envelope = ActorMessageDto::<A::Id, M>::new_send::<A, _>(id, message);
    let path = actor_send_uri::<A, M>();
    let _ = user.post_json(&path, &envelope).await?;
    Ok(())
}

#[allow(clippy::future_not_send)]
pub async fn dispatch_message<A, M>(
    id: &A::Id,
    message: M,
    user: &mut GooseUser,
) -> TransactionResult
where
    A: VirtualActor,
    A::Envelope: FromMessage<M>,
    M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
    M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
    <A as VirtualActor>::Envelope: FromMessage<M>,
{
    let envelope = ActorMessageDto::<A::Id, M>::new_dispatch::<A, _>(id, message);
    let path = actor_dispatch_uri::<A, M>();
    let _ = user.post_json(&path, &envelope).await?;
    Ok(())
}

#![allow(missing_docs)]
#![allow(clippy::unwrap_used)]
#![allow(clippy::multiple_crate_versions)]

use goose::prelude::*;

use v_actor::{
    message::FromMessage,
    prelude::{Message, VirtualActor},
    transport::servers::axum_server::{
        ActorMessageDto,
        utils::{actor_dispatch_uri, actor_send_uri},
    },
};

use shared_actors::test_actor::{AddStateMessage, IncrementMessage, TestVirtualActor};

const BASE_URL: &str = "http://localhost:5001";

#[allow(clippy::future_not_send)]
async fn send_message<A, M>(id: &A::Id, message: M, user: &mut GooseUser) -> TransactionResult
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
async fn dispatch_message<A, M>(id: &A::Id, message: M, user: &mut GooseUser) -> TransactionResult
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

async fn send_actor_activation_scenario(user: &mut GooseUser) -> TransactionResult {
    let iteration = user.get_iterations();
    let hash = user.load_test_hash;
    let scenario_name = stringify!(send_actor_activation_scenario);

    let id = format!("test-actor-id-{scenario_name}-{iteration}-{hash}");

    send_message::<TestVirtualActor, AddStateMessage>(&id, AddStateMessage { value: 1 }, user)
        .await?;

    Ok(())
}

async fn send_same_actor_scenario(user: &mut GooseUser) -> TransactionResult {
    let hash = user.load_test_hash;
    let scenario_name = stringify!(send_same_actor_scenario);

    let id = format!("test-actor-id-{scenario_name}-{hash}");

    send_message::<TestVirtualActor, IncrementMessage>(&id, IncrementMessage, user).await?;

    Ok(())
}

async fn dispatch_same_actor_scenario(user: &mut GooseUser) -> TransactionResult {
    let hash = user.load_test_hash;
    let scenario_name = stringify!(dispatch_same_actor_scenario);

    let id = format!("test-actor-id-{scenario_name}-{hash}");

    dispatch_message::<TestVirtualActor, IncrementMessage>(&id, IncrementMessage, user).await?;

    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), GooseError> {
    GooseAttack::initialize()?
        .set_scheduler(GooseScheduler::Serial)
        .register_scenario(
            Scenario::new("Axum Transport Load Test: Multiple actor activations")
                .set_host(BASE_URL)
                .register_transaction(transaction!(send_actor_activation_scenario))
                .set_weight(1)?,
        )
        .register_scenario(
            Scenario::new("Axum Transport Load Test: Send to same actor multiple messages")
                .set_host(BASE_URL)
                .register_transaction(transaction!(send_same_actor_scenario))
                .set_weight(2)?,
        )
        .register_scenario(
            Scenario::new("Axum Transport Load Test: Dispatch to same actor multiple messages")
                .set_host(BASE_URL)
                .register_transaction(transaction!(dispatch_same_actor_scenario))
                .set_weight(3)?,
        )
        .execute()
        .await?;

    Ok(())
}

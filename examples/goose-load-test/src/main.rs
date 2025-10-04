#![allow(missing_docs)]
#![allow(clippy::unwrap_used)]

use goose::prelude::*;

use v_actor::transport::servers::axum_server::{ActorMessageDto, utils::{actor_send_uri, actor_dispatch_uri}};

use shared_actors::test_actor::{AddStateMessage, IncrementMessage, TestVirtualActor};

const BASE_URL: &str = "http://localhost:5001";

async fn send_actor_activation_scenario(user: &mut GooseUser) -> TransactionResult {
    let iteration = user.get_iterations();
    let hash = user.load_test_hash;
    let scenario_name = stringify!(send_actor_activation_scenario);

    let id = format!("test-actor-id-{scenario_name}-{iteration}-{hash}");

    let envelope = ActorMessageDto::<String, AddStateMessage>::new_send::<TestVirtualActor, _>(
        &id,
        AddStateMessage { value: 1 },
    );

    let path = actor_send_uri::<TestVirtualActor, AddStateMessage>();

    let _ = user.post_json(&path, &envelope).await?;

    Ok(())
}

async fn send_same_actor_scenario(user: &mut GooseUser) -> TransactionResult {
    let hash = user.load_test_hash;
    let scenario_name = stringify!(send_same_actor_scenario);

    let id = format!("test-actor-id-{scenario_name}-{hash}");

    let envelope = ActorMessageDto::<String, IncrementMessage>::new_send::<TestVirtualActor, _>(
        &id,
        IncrementMessage,
    );

    let path = actor_send_uri::<TestVirtualActor, IncrementMessage>();

    let _ = user.post_json(&path, &envelope).await?;

    Ok(())
}

async fn dispatch_same_actor_scenario(user: &mut GooseUser) -> TransactionResult {
    let hash = user.load_test_hash;
    let scenario_name = stringify!(dispatch_same_actor_scenario);

    let id = format!("test-actor-id-{scenario_name}-{hash}");

    let envelope = ActorMessageDto::<String, IncrementMessage>::new_dispatch::<TestVirtualActor, _>(
        &id,
        IncrementMessage,
    );

    let path = actor_dispatch_uri::<TestVirtualActor, IncrementMessage>();

    let _ = user.post_json(&path, &envelope).await?;

    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), GooseError> {
    GooseAttack::initialize()?
        .register_scenario(
            Scenario::new("Axum Transport Load Test: Multiple actor activations")
                .set_host(BASE_URL)
                .register_transaction(transaction!(send_actor_activation_scenario))
        )
        .register_scenario(
            Scenario::new("Axum Transport Load Test: Send to same actor multiple messages")
                .set_host(BASE_URL)
                .register_transaction(transaction!(send_same_actor_scenario)),
        )
        .register_scenario(
            Scenario::new("Axum Transport Load Test: Dispatch to same actor multiple messages")
                .set_host(BASE_URL)
                .register_transaction(transaction!(dispatch_same_actor_scenario)),
        )
        .execute()
        .await?;

    Ok(())
}

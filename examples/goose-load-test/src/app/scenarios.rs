use goose::prelude::*;

use shared_actors::test_actor::{AddStateMessage, IncrementMessage, TestVirtualActor};

use super::{dispatch_message, send_message};

pub async fn send_actor_activation_scenario(user: &mut GooseUser) -> TransactionResult {
    let iteration = user.get_iterations();
    let hash = user.load_test_hash;
    let scenario_name = stringify!(send_actor_activation_scenario);

    let id = format!("test-actor-id-{scenario_name}-{iteration}-{hash}");

    send_message::<TestVirtualActor, AddStateMessage>(&id, AddStateMessage { value: 1 }, user)
        .await?;

    Ok(())
}

pub async fn send_same_actor_scenario(user: &mut GooseUser) -> TransactionResult {
    let hash = user.load_test_hash;
    let scenario_name = stringify!(send_same_actor_scenario);

    let id = format!("test-actor-id-{scenario_name}-{hash}");

    send_message::<TestVirtualActor, IncrementMessage>(&id, IncrementMessage, user).await?;

    Ok(())
}

pub async fn dispatch_same_actor_scenario(user: &mut GooseUser) -> TransactionResult {
    let hash = user.load_test_hash;
    let scenario_name = stringify!(dispatch_same_actor_scenario);

    let id = format!("test-actor-id-{scenario_name}-{hash}");

    dispatch_message::<TestVirtualActor, IncrementMessage>(&id, IncrementMessage, user).await?;

    Ok(())
}

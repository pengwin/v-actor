use goose::prelude::*;

use super::{
    dispatch_same_actor_scenario, send_actor_activation_scenario, send_same_actor_scenario,
};

const BASE_URL: &str = "http://localhost:5001";

/// Runs the load test scenarios against the example server.
#[tokio::main]
pub async fn run() -> Result<(), GooseError> {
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

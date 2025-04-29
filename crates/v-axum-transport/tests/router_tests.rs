#![allow(missing_docs)]

#[path = "test_actors/mod.rs"]
mod test_actors;

use axum::Router;

use googletest::prelude::{assert_that, eq};

use test_actors::{
    default_actor::{DefaultActor, DefaultVirtualActor},
    test_actor::{IncrementMessage, TestActorFactory, TestVirtualActor},
};

use v_axum_transport::server::{VTransportRouterExt, VTransportRouterStateExt};

use v_core::actor::DefaultActorFactory;
use v_tokio_runtime::TokioRuntime;

#[tokio::test]
async fn should_register_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime = v_runtime::VRuntimeBuilder::<v_tokio_runtime::TokioRuntime>::default()
        .with_executor("test_executor", |builder| {
            builder
                .register(TestActorFactory)
                .register(DefaultActorFactory::<TokioRuntime, DefaultActor>::default())
        })
        .build();

    let local_addr = runtime.addr::<TestVirtualActor>(&42)?;

    local_addr.dispatch_local(IncrementMessage).await?;
    local_addr.dispatch_local(IncrementMessage).await?;

    // act
    let router = Router::new()
        .expose_actor::<TestVirtualActor>()
        .expose_actor::<DefaultVirtualActor>()
        .with_runtime(&runtime);

    let mut client = v_axum_transport::client::ClientTransport::<TokioRuntime>::new(router);
    client
        .dispatch::<TestVirtualActor, _>(&42, IncrementMessage)
        .await?;
    let test_actor_response = client
        .send::<TestVirtualActor, _>(&42, IncrementMessage)
        .await?;
    client.send::<DefaultVirtualActor, _>(&(), ()).await?;

    // assert
    assert_that!(test_actor_response, eq(4));

    // cleanup
    runtime.shutdown().await;
    drop(runtime);

    Ok(())
}

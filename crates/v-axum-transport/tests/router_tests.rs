#![allow(missing_docs)]

#[path = "test_actors/mod.rs"]
mod test_actors;

use axum::Router;

use googletest::prelude::{assert_that, eq};

use test_actors::{
    default_actor::{DefaultActor, DefaultVirtualActor},
    test_actor::{IncrementMessage, TestActorFactory, TestVirtualActor},
};

use v_axum_transport::{
    client::AxumClientTransport,
    server::{VTransportRouterExt, VTransportRouterStateExt},
};

use v_core::actor::DefaultActorFactory;
use v_core::transport::{ClientTransport, RemoteActorAddr};
use v_runtime::VRuntime;
use v_tokio_runtime::TokioRuntime;

#[tokio::test]
async fn should_register_actor() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let (runtime, transport) = create_axum_node();

    let local_addr = runtime.local_addr::<TestVirtualActor>(&42)?;

    local_addr.dispatch_local(IncrementMessage).await?;
    local_addr.dispatch_local(IncrementMessage).await?;

    // act
    let addr = transport.addr::<TestVirtualActor>(&42).await?;
    addr.dispatch(IncrementMessage).await?;
    let response = addr.send(IncrementMessage).await?;

    // send message to default actor
    let addr = transport.addr::<DefaultVirtualActor>(&()).await?;
    addr.send(()).await?;

    // assert
    assert_that!(response, eq(4));

    // cleanup
    runtime.shutdown().await;
    drop(runtime);

    Ok(())
}

fn create_axum_node() -> (VRuntime<TokioRuntime>, AxumClientTransport<TokioRuntime>) {
    let runtime = v_runtime::VRuntimeBuilder::<v_tokio_runtime::TokioRuntime>::default()
        .with_executor("test_executor", |builder| {
            builder
                .register(TestActorFactory)
                .register(DefaultActorFactory::<TokioRuntime, DefaultActor>::default())
        })
        .build();

    let router = Router::new()
        .expose_actor::<TestVirtualActor>()
        .expose_actor::<DefaultVirtualActor>()
        .with_runtime(&runtime);

    let transport = AxumClientTransport::<TokioRuntime>::new(router);
    (runtime, transport)
}

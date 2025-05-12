#![allow(missing_docs)]

#[path = "test_actors/mod.rs"]
mod test_actors;

use std::time::Duration;

use axum::Router;
use tokio::net::TcpListener;

use googletest::prelude::{assert_that, eq};
use test_log::test;

use test_actors::{
    default_actor::{DefaultActor, DefaultVirtualActor},
    remote_actor::{CalculateMessage, RemoteActorFactory, RemoteVirtualActor, SetStateMessage},
    test_actor::{IncrementMessage, TestActorFactory, TestVirtualActor},
};

use v_axum_transport::server::{VTransportRouterExt, VTransportRouterStateExt};

use v_core::{
    actor::DefaultActorFactory,
    transport::{ClientTransport, RemoteActorAddr},
};
use v_reqwest_transport::client::ReqwestClientTransport;
use v_tokio_runtime::TokioRuntime;

#[allow(clippy::expect_used)]
#[test(tokio::test)]
async fn should_send_reqwest_with_axum() -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let runtime = v_runtime::VRuntimeBuilder::<v_tokio_runtime::TokioRuntime>::default()
        .with_executor("test_executor", |builder| {
            builder
                .register(TestActorFactory)
                .register(RemoteActorFactory)
                .register(DefaultActorFactory::<TokioRuntime, DefaultActor>::default())
        })
        .build("test_node");

    let router = Router::new()
        .expose_actor::<TestVirtualActor>()
        .expose_actor::<RemoteVirtualActor>()
        .expose_actor::<DefaultVirtualActor>()
        .with_runtime(&runtime);

    let listener = TcpListener::bind("0.0.0.0:0").await?;
    let server_addr = listener.local_addr()?;

    let url = format!("http://{server_addr}");

    // set state of actors
    let local_addr = runtime.local_addr::<TestVirtualActor>(&42)?;
    local_addr.dispatch_local(IncrementMessage.into()).await?;

    let remote_addr = runtime.local_addr::<RemoteVirtualActor>(&42)?;
    remote_addr
        .dispatch_local(SetStateMessage { value: 42 }.into())
        .await?;

    tokio::spawn(async move {
        axum::serve(listener, router)
            .await
            .expect("Failed to start server");
    });

    let reqwest_transport = ReqwestClientTransport::<TokioRuntime>::new(&url)?;
    let test_addr = reqwest_transport.addr::<TestVirtualActor>(&42).await?;
    let remote_addr = reqwest_transport.addr::<RemoteVirtualActor>(&42).await?;
    let default_addr = reqwest_transport.addr::<DefaultVirtualActor>(&()).await?;

    // act
    default_addr.dispatch(()).await?;
    let test_result = test_addr.send(IncrementMessage).await?;
    let remote_result = remote_addr.send(CalculateMessage { value: 2 }).await?;

    // assert
    assert_that!(test_result, eq(2));
    assert_that!(remote_result, eq(84));

    // cleanup
    runtime.shutdown(Duration::from_millis(1)).await;
    drop(runtime);

    Ok(())
}

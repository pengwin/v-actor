#![allow(missing_docs)]
#![allow(clippy::future_not_send)]
#![recursion_limit = "256"]

#[path = "test_actors/mod.rs"]
mod test_actors;

use std::time::Duration;

use axum::Router;
use tokio::net::TcpListener;

use googletest::prelude::{assert_that, eq};
use rstest::{fixture, rstest};
use test_log::test;

use test_actors::{
    default_actor::{DefaultActor, DefaultVirtualActor},
    remote_actor::{CalculateMessage, RemoteActorFactory, RemoteVirtualActor, SetStateMessage},
    test_actor::{IncrementMessage, TestActorFactory, TestVirtualActor},
};

use v_axum_transport::server::VTransportRouterExt;

use v_core::{
    actor::DefaultActorFactory,
    transport::{ClientTransport, RemoteActorAddr},
};
use v_reqwest_transport::client::ReqwestClientTransport;
use v_runtime::VRuntime;

/// Upper bound for the graceful shutdown that ends a test. Shutdown returns as soon as the
/// actors have stopped, so the bound only decides when a stuck shutdown is reported; a tight
/// one fails whenever the machine is busy.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

/// A node listening on a free local port, and a client transport pointed at it.
struct Node {
    listener: TcpListener,
    runtime: VRuntime,
    router: Router,
    client: ReqwestClientTransport,
}

#[fixture]
async fn node() -> Result<Node, Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}", listener.local_addr()?);

    let (runtime, router) = v_runtime::VRuntimeBuilder::default()
        .with_transport(Router::new().into_axum_transport(&url))
        .with_executor("test_executor", |builder| {
            builder
                .register(TestActorFactory)
                .register(RemoteActorFactory)
                .register(DefaultActorFactory::<DefaultActor>::default())
        })
        .build_transport("test_node");
    let client = ReqwestClientTransport::new(&url)?;
    Ok(Node {
        listener,
        runtime,
        router,
        client,
    })
}

#[rstest]
#[allow(clippy::expect_used)]
#[test(tokio::test)]
async fn should_send_reqwest_with_axum(
    #[future(awt)] node: Result<Node, Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    // arrange
    let Node {
        listener,
        runtime,
        router,
        client: reqwest_transport,
    } = node?;
    let runtime_ref = runtime.weak();

    // set state of actors
    let local_addr = runtime_ref.local_addr::<TestVirtualActor>(&42)?;
    local_addr.dispatch_local(IncrementMessage.into()).await?;

    let remote_addr = runtime_ref.local_addr::<RemoteVirtualActor>(&42)?;
    remote_addr
        .dispatch_local(SetStateMessage { value: 42 }.into())
        .await?;

    tokio::spawn(async move {
        axum::serve(listener, router)
            .await
            .expect("Failed to start server");
    });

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
    runtime.shutdown(SHUTDOWN_TIMEOUT).await?;

    Ok(())
}

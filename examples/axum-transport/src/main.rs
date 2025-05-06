#![allow(missing_docs)]
#![allow(clippy::multiple_crate_versions)]

mod actors;

use actors::test_actor::{IncrementMessage, TestActorFactory, TestVirtualActor};
use tokio::net::TcpListener;
use axum::Router;

use v_actor::async_runtime::TokioRuntime;
use v_actor::transport::servers::axum_server::{VTransportRouterExt, VTransportRouterStateExt};

#[allow(clippy::print_stdout)]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let runtime = v_actor::prelude::VRuntimeBuilder::<TokioRuntime>::default()
        .with_executor("test_executor", |builder| {
            builder
                .register(TestActorFactory)
        })
        .build();

    let router = Router::new()
        .expose_actor::<TestVirtualActor>()
        .with_runtime(&runtime);

    let listener = TcpListener::bind("127.0.0.1:5001").await?;
    let server_addr = listener.local_addr()?;

    let url = format!("http://{server_addr}");

    println!("Server listening on {url}");

    // set state of actors
    let local_addr = runtime.local_addr::<TestVirtualActor>(&42)?;
    local_addr.dispatch_local(IncrementMessage).await?;
    
    axum::serve(listener, router).await?;

    Ok(())
}

#![allow(missing_docs)]

mod actors;
mod server;

use std::time::Duration;

use axum::Router;

use tokio::net::TcpListener;
use tokio::signal;

use v_actor::{
    runtime::actors::node::NodeVirtualActor,
    transport::servers::axum_server::{VTransportRouterExt, VTransportRouterStateExt},
};

use actors::test_actor::TestActor;

use server::{trace_layer::RouterTraceLayerExt, tracing::init_tracing};
use shared_actors::test_actor::TestVirtualActor;

#[allow(clippy::print_stdout)]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Suppress panic messages
    std::panic::set_hook(Box::new(|_| {}));

    let node_name = std::env::var("NODE_NAME").unwrap_or_else(|_| "test_node".to_string());
    let enable_jaeger = std::env::var("ENABLE_JAEGER").is_ok();

    let (_guard, otlp_tracer) = init_tracing(&node_name, enable_jaeger)?;

    let endpoint: v_actor::prelude::TransportEndpoint = ("axum", "http://localhost:5001").into();

    let runtime = v_actor::prelude::VRuntimeBuilder::default()
        .with_executor("test_executor", |builder| builder.register(TestActor::new))
        .add_transport(endpoint)
        .build(node_name);

    let router = Router::new()
        .expose_actor::<TestVirtualActor>()
        .expose_actor::<NodeVirtualActor>()
        .with_runtime(&runtime)
        .add_trace_layer(false);

    let listener = TcpListener::bind("127.0.0.1:5001").await?;
    let server_addr = listener.local_addr()?;

    let url = format!("http://{server_addr}");

    tracing::info!("Server listening on {url}");

    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let res = shutdown_signal().await;
            if let Err(e) = res {
                tracing::error!("Error while waiting for shutdown signal: {e}");
            }
        })
        .await?;

    tracing::info!("Shutting down server");
    runtime.shutdown(Duration::from_secs(10)).await?;

    // flush traces
    if let Some(otlp_tracer) = otlp_tracer {
        tracing::info!("Shutting down tracing");
        otlp_tracer.shutdown()?;
    }

    Ok(())
}

async fn shutdown_signal() -> Result<(), Box<dyn std::error::Error>> {
    let ctrl_c = async {
        signal::ctrl_c().await?;
        Result::<(), Box<dyn std::error::Error>>::Ok(())
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())?
            .recv()
            .await;
        Result::<(), Box<dyn std::error::Error>>::Ok(())
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => Ok(()),
        () = terminate => Ok(()),
    }
}

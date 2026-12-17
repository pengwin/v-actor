use std::time::Duration;

use tokio::net::TcpListener;

use v_actor::transport::servers::axum_server::VTransportRouterExt;

use crate::actors::test_actor::TestActor;
use crate::server::{trace_layer::RouterTraceLayerExt, tracing::init_tracing};

use super::wait_for_shutdown_signal;

/// Starts the actor runtime behind an axum server and runs it until a shutdown signal arrives.
#[tokio::main]
pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Suppress panic messages
    std::panic::set_hook(Box::new(|_| {}));

    let node_name = std::env::var("NODE_NAME").unwrap_or_else(|_| "test_node".to_string());
    let enable_jaeger = std::env::var("ENABLE_JAEGER").is_ok();

    let (_guard, otlp_tracer) = init_tracing(&node_name, enable_jaeger)?;

    let listener = TcpListener::bind("127.0.0.1:5001").await?;
    let server_addr = listener.local_addr()?;

    let url = format!("http://{server_addr}");

    let (runtime, router) = v_actor::prelude::VRuntimeBuilder::default()
        .with_transport(axum::Router::new().into_axum_transport(&url))
        .with_executor("test_executor", |builder| builder.register(TestActor::new))
        .build_transport(node_name);

    let router = router.add_trace_layer(false);

    tracing::info!("Server listening on {url}");

    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let res = wait_for_shutdown_signal().await;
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

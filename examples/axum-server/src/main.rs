#![allow(missing_docs)]

mod actors;
mod server;

use std::time::Duration;

use tokio::net::TcpListener;
use tokio::signal;

use v_actor::transport::servers::axum_server::VTransportRouterExt;

use actors::test_actor::TestActor;

use server::{trace_layer::RouterTraceLayerExt, tracing::init_tracing};

#[allow(clippy::print_stdout)]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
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
    let terminate = std::future::pending::<Result<(), Box<dyn std::error::Error>>>();

    tokio::select! {
        _ = ctrl_c => Ok(()),
        _ = terminate => Ok(()),
    }
}

#![allow(missing_docs)]
#![allow(clippy::multiple_crate_versions)]

mod actors;

use axum::Router;
use tokio::net::TcpListener;

use tokio::signal;
use tracing_appender::non_blocking::{NonBlockingBuilder, WorkerGuard};
use tracing_subscriber::layer::SubscriberExt;

use tracing_subscriber::util::SubscriberInitExt;
use v_actor::async_runtime::TokioRuntime;
use v_actor::transport::servers::axum_server::{VTransportRouterExt, VTransportRouterStateExt};

use shared_actors::test_actor::TestVirtualActor;

use actors::test_actor::TestActorFactory;

#[allow(clippy::print_stdout)]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let node_name = std::env::var("NODE_NAME").unwrap_or_else(|_| "test_node".to_string());

    let _guard = init_tracing();

    let runtime = v_actor::prelude::VRuntimeBuilder::<TokioRuntime>::default()
        .with_executor("test_executor", |builder| {
            builder.register(TestActorFactory)
        })
        .build(node_name);

    let router = Router::new()
        .expose_actor::<TestVirtualActor>()
        .with_runtime(&runtime);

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
    runtime.shutdown().await;

    Ok(())
}

fn init_tracing() -> WorkerGuard {
    let (non_blocking, guard) = NonBlockingBuilder::default()
        .buffered_lines_limit(128_000)
        .lossy(true)
        .finish(std::io::stdout());

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,tower_http=debug,axum::rejection=trace".into()),
        )
        .with(tracing_subscriber::fmt::layer().with_writer(non_blocking))
        .init();

    guard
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
        _ = terminate => Ok(()),
    }
}

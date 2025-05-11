#![allow(missing_docs)]
#![allow(clippy::multiple_crate_versions)]

mod actors;

use std::time::Duration;

use axum::Router;

use opentelemetry_sdk::trace::SdkTracerProvider;
use tokio::net::TcpListener;
use tokio::signal;

use tracing_subscriber::Layer;
use v_actor::async_runtime::TokioRuntime;
use v_actor::transport::servers::axum_server::{VTransportRouterExt, VTransportRouterStateExt};

use actors::test_actor::TestActor;

use shared_actors::test_actor::TestVirtualActor;

#[allow(clippy::print_stdout)]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let node_name = std::env::var("NODE_NAME").unwrap_or_else(|_| "test_node".to_string());

    let (_guard, otlp_tracer) = init_tracing(&node_name)?;

    let runtime = v_actor::prelude::VRuntimeBuilder::<TokioRuntime>::default()
        .with_executor(("test_executor", 10), |builder| {
            builder.register(TestActor::new)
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
    runtime.shutdown(Duration::from_secs(10)).await;

    // flush traces
    otlp_tracer.shutdown()?;

    Ok(())
}

use tracing_appender::non_blocking::WorkerGuard;

fn init_tracing(
    node_name: &str,
) -> Result<(WorkerGuard, SdkTracerProvider), Box<dyn std::error::Error>> {
    use opentelemetry::global;
    use opentelemetry::trace::TracerProvider as _;
    use opentelemetry_jaeger_propagator::propagator::Propagator as JaegerPropagator;
    use opentelemetry_sdk::trace::SdkTracerProvider;
    use tracing_appender::non_blocking::NonBlockingBuilder;
    use tracing_subscriber::EnvFilter;
    use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt};

    global::set_text_map_propagator(JaegerPropagator::default());

    let otlp_exporter = opentelemetry_otlp::SpanExporter::builder().with_tonic();

    let provider = SdkTracerProvider::builder()
        .with_batch_exporter(otlp_exporter.build()?)
        .with_resource(resource(node_name))
        .build();
    let tracer = provider.tracer(node_name.to_string());

    // Create a tracing layer with the configured tracer
    let telemetry = tracing_opentelemetry::layer().with_tracer(tracer);

    let (non_blocking, guard) = NonBlockingBuilder::default()
        .buffered_lines_limit(128_000)
        .lossy(true)
        .finish(std::io::stdout());

    let tracing_filter = "info,tower_http=debug,axum::rejection=trace";

    let multiplexed_layer = fmt::layer().with_writer(non_blocking).and_then(telemetry);

    tracing_subscriber::registry()
        .with(multiplexed_layer)
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| tracing_filter.into()))
        .try_init()?;

    Ok((guard, provider))
}

use opentelemetry::KeyValue;
use opentelemetry_sdk::Resource;
use opentelemetry_semantic_conventions::{SCHEMA_URL, attribute::SERVICE_VERSION};

// Create a Resource that captures information about the entity for which telemetry is recorded.
fn resource(node_name: &str) -> Resource {
    Resource::builder()
        .with_service_name(node_name.to_string())
        .with_schema_url(
            [
                KeyValue::new(SERVICE_VERSION, env!("CARGO_PKG_VERSION")),
                KeyValue::new("deployment.environment.name", "localhost"),
            ],
            SCHEMA_URL,
        )
        .build()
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

use std::env;

use tracing_appender::non_blocking::{NonBlockingBuilder, WorkerGuard};

use opentelemetry::KeyValue;
use opentelemetry::global;
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_jaeger_propagator::propagator::Propagator as JaegerPropagator;
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::trace::SdkTracerProvider;
use opentelemetry_semantic_conventions::{SCHEMA_URL, attribute::SERVICE_VERSION};

use tracing_subscriber::EnvFilter;
use tracing_subscriber::Layer;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt};

pub fn init_tracing(
    node_name: &str,
    tracing_enabled: bool,
) -> Result<(WorkerGuard, Option<SdkTracerProvider>), Box<dyn std::error::Error>> {
    let provider = if tracing_enabled {
        global::set_text_map_propagator(JaegerPropagator::default());

        let otlp_exporter = opentelemetry_otlp::SpanExporter::builder().with_tonic();

        let provider = SdkTracerProvider::builder()
            .with_batch_exporter(otlp_exporter.build()?)
            .with_resource(resource(node_name))
            .build();
        
        Some(provider)
    } else {
        None
    };

    let (non_blocking, guard) = NonBlockingBuilder::default()
        .buffered_lines_limit(128_000)
        .lossy(true)
        .finish(std::io::stdout());

    let tracing_filter = "info,tower_http=debug,axum::rejection=trace";

    let fmt_layer = fmt::layer().with_writer(non_blocking);
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| tracing_filter.into());

    if let Some(ref provider) = provider {
        let tracer = provider.tracer(node_name.to_string());
        let telemetry = tracing_opentelemetry::layer().with_tracer(tracer);
        
        tracing_subscriber::registry()
            .with(fmt_layer.and_then(telemetry))
            .with(env_filter)
            .try_init()?;
    } else {
        tracing_subscriber::registry()
            .with(fmt_layer)
            .with(env_filter)
            .try_init()?;
    }

    Ok((guard, provider))
}



// Create a Resource that captures information about the entity for which telemetry is recorded.
pub fn resource(node_name: &str) -> Resource {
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

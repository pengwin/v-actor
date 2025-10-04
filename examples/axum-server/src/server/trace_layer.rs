use std::time::Duration;

use axum::{
    Router,
    body::Bytes,
    extract::MatchedPath,
    http::{HeaderMap, Request},
    response::Response,
};

use tower_http::{classify::ServerErrorsFailureClass, trace::TraceLayer};
use tracing::Span;

pub trait RouterTraceLayerExt {
    fn add_trace_layer(self, enabled: bool) -> Self;
}

impl RouterTraceLayerExt for Router {
    fn add_trace_layer(self, enabled: bool) -> Self {
        if !enabled {
            return self;
        }
        add_trace_layer(self)
    }
}

fn add_trace_layer(router: Router) -> Router {
    let trace_layer = TraceLayer::new_for_http()
        .make_span_with(|request: &Request<_>| {
            // Log the matched route's path (with placeholders not filled in).
            // Use request.uri() or OriginalUri if you want the real path.
            let matched_path = request
                .extensions()
                .get::<MatchedPath>()
                .map(MatchedPath::as_str);

            tracing::info_span!(
                "http_request",
                method = ?request.method(),
                matched_path,
                some_other_field = tracing::field::Empty,
            )
        })
        .on_request(|_request: &Request<_>, _span: &Span| {
            // You can use `_span.record("some_other_field", value)` in one of these
            // closures to attach a value to the initially empty field in the info_span
            // created above.
        })
        .on_response(|_response: &Response, _latency: Duration, _span: &Span| {
            // ...
        })
        .on_body_chunk(|_chunk: &Bytes, _latency: Duration, _span: &Span| {
            // ...
        })
        .on_eos(
            |_trailers: Option<&HeaderMap>, _stream_duration: Duration, _span: &Span| {
                // ...
            },
        )
        .on_failure(
            |_error: ServerErrorsFailureClass, _latency: Duration, _span: &Span| {
                // ...
            },
        );

    router.layer(trace_layer)
}

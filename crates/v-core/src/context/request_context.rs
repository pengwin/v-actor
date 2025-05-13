use crate::utils::CancellationToken;

/// Request context
pub struct RequestContext {
    /// Request span
    pub request_span: tracing::Span,
    /// Request cancellation token
    pub request_cancellation_token: Option<CancellationToken>,
}

impl Default for RequestContext {
    fn default() -> Self {
        let span = tracing::info_span!(
            "actor_request",
            virtual_actor = tracing::field::Empty,
            actor = tracing::field::Empty,
            message = tracing::field::Empty,
            actor_id = tracing::field::Empty,
            message_id = tracing::field::Empty
        );

        Self {
            request_span: span,
            request_cancellation_token: None,
        }
    }
}

impl Clone for RequestContext {
    fn clone(&self) -> Self {
        Self {
            request_span: self.request_span.clone(),
            request_cancellation_token: self.request_cancellation_token.clone(),
        }
    }
}

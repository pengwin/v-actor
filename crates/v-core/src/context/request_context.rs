use v_async_runtime::AsyncRuntime;

use crate::utils::CancellationToken;


/// Request context
pub struct RequestContext<R>
where
    R: AsyncRuntime,
{
    /// Request span
    pub request_span: tracing::Span,
    /// Request cancellation token
    pub request_cancellation_token: Option<CancellationToken<R>>,
}

impl<R> Default for RequestContext<R>
where
    R: AsyncRuntime,
{
    fn default() -> Self {
        Self {
            request_span: tracing::info_span!("request"),
            request_cancellation_token: None,
        }
    }
}

impl<R> Clone for RequestContext<R>
where
    R: AsyncRuntime,
{
    fn clone(&self) -> Self {
        Self {
            request_span: self.request_span.clone(),
            request_cancellation_token: self.request_cancellation_token.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use v_tokio_runtime::TokioRuntime;

    #[test]
    fn test_request_context_is_send() {
        fn assert_send<T: Send>() {}
        assert_send::<&RequestContext<TokioRuntime>>();
    }
}

use v_async_runtime::{AsyncRuntime, CancellationToken as CancellationTokenTrait};

use crate::DefaultRuntime;

/// Cancellation tokens for runtime
pub struct CancellationToken<R: AsyncRuntime> {
    /// The inner cancellation token.
    token: <DefaultRuntime as AsyncRuntime>::CancellationToken,
}

impl<R: AsyncRuntime> Clone for CancellationToken<R> {
    fn clone(&self) -> Self {
        Self {
            token: self.token.clone(),
        }
    }
}

impl<R: AsyncRuntime> Default for CancellationToken<R> {
    fn default() -> Self {
        Self {
            token: DefaultRuntime::new_cancellation_token(),
        }
    }
}

impl<R: AsyncRuntime> CancellationToken<R> {
    /// Cancels the token.
    pub fn cancel(&self) {
        self.token.cancel();
    }

    /// Returns true if the token has been cancelled.
    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    /// Returns a cancellation token that will be cancelled when this token is cancelled.
    pub async fn wait(&self) {
        self.token.wait().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use v_tokio_runtime::TokioRuntime;

    #[test]
    fn should_be_canceled_after_cancel() {
        let token = CancellationToken::<TokioRuntime>::default();

        assert!(!token.is_cancelled());

        token.cancel();
        assert!(token.is_cancelled());
    }
}

use v_async_runtime::{AsyncRuntime, CancellationToken as CancellationTokenTrait};

use crate::DefaultRuntime;

/// Cancellation tokens for runtime
pub struct CancellationToken {
    /// The inner cancellation token.
    token: <DefaultRuntime as AsyncRuntime>::CancellationToken,
}

impl Clone for CancellationToken {
    fn clone(&self) -> Self {
        Self {
            token: self.token.clone(),
        }
    }
}

impl Default for CancellationToken {
    fn default() -> Self {
        Self {
            token: DefaultRuntime::new_cancellation_token(),
        }
    }
}

impl CancellationToken {
    /// Cancels the token.
    pub fn cancel(&self) {
        self.token.cancel();
    }

    /// Returns true if the token has been cancelled.
    #[must_use]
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
    use super::CancellationToken;

    #[test]
    fn should_be_canceled_after_cancel() {
        let token = CancellationToken::default();

        assert!(!token.is_cancelled());

        token.cancel();
        assert!(token.is_cancelled());
    }
}

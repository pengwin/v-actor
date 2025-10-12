use v_async_runtime::{
    AsyncRuntime, CancellationHandle as CancellationHandleTrait,
    CancellationToken as CancellationTokenTrait,
};

use crate::DefaultRuntime;

type DefaultCancellationHandle = <DefaultRuntime as AsyncRuntime>::CancellationHandle;
type DefaultCancellationToken =
    <DefaultCancellationHandle as CancellationHandleTrait>::CancellationToken;

/// Cancellation handle
pub struct CancellationHandle {
    /// The inner cancellation handle.
    handle: DefaultCancellationHandle,
}

impl Default for CancellationHandle {
    fn default() -> Self {
        let handle = DefaultRuntime::new_cancellation_handle();
        Self { handle }
    }
}

impl Drop for CancellationHandle {
    fn drop(&mut self) {
        self.handle.cancel();
    }
}

impl CancellationHandle {
    /// Cancels the token.
    pub fn cancel(&self) {
        self.handle.cancel();
    }

    /// Is cancelled
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.handle.is_cancelled()
    }

    /// Creates a child cancellation token that will be cancelled when this handle is cancelled.
    #[must_use]
    pub fn cancellation_token(&self) -> CancellationToken {
        let token = self.handle.cancellation_token();
        CancellationToken { token }
    }
}

/// Cancellation tokens for runtime
pub struct CancellationToken {
    /// The inner cancellation token.
    token: DefaultCancellationToken,
}

impl Clone for CancellationToken {
    fn clone(&self) -> Self {
        Self {
            token: self.token.clone(),
        }
    }
}

impl CancellationToken {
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
    use super::CancellationHandle;

    #[test]
    fn should_be_canceled_after_cancel() {
        let handle = CancellationHandle::default();
        let token = handle.cancellation_token();

        assert!(!token.is_cancelled());

        handle.cancel();
        assert!(token.is_cancelled());
    }

    #[test]
    fn should_be_canceled_after_drop() {
        let handle = CancellationHandle::default();
        let token = handle.cancellation_token();

        assert!(!token.is_cancelled());

        drop(handle);

        assert!(token.is_cancelled());
    }
}

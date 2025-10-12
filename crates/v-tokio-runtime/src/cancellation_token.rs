use tokio_util::sync::CancellationToken;

use v_async_runtime::{CancellationHandle, CancellationToken as CancellationTokenTrait};

pub struct TokioCancellationHandle {
    /// The inner cancellation token.
    inner: CancellationToken,
}

impl CancellationHandle for TokioCancellationHandle {
    fn cancel(&self) {
        self.inner.cancel();
    }

    type CancellationToken = TokioCancellationToken;

    fn cancellation_token(&self) -> Self::CancellationToken {
        TokioCancellationToken {
            inner: self.inner.child_token(),
        }
    }
    
    fn is_cancelled(&self) -> bool {
        self.inner.is_cancelled()
    }
}

impl Default for TokioCancellationHandle {
    fn default() -> Self {
        let inner = CancellationToken::new();
        Self { inner }
    }
}

pub struct TokioCancellationToken {
    /// The inner cancellation token.
    inner: CancellationToken,
}

impl Clone for TokioCancellationToken {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl CancellationTokenTrait for TokioCancellationToken {
    fn is_cancelled(&self) -> bool {
        self.inner.is_cancelled()
    }

    async fn wait(&self) {
        self.inner.cancelled().await;
    }
}

use tokio_util::sync::CancellationToken;

use v_async_runtime::CancellationToken as CancellationTokenTrait;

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
    fn cancel(&self) {
        self.inner.cancel();
    }

    fn is_cancelled(&self) -> bool {
        self.inner.is_cancelled()
    }

    async fn wait(&self) {
        self.inner.cancelled().await;
    }
}


impl TokioCancellationToken {
    /// Creates a new cancellation token.
    pub(crate) fn new() -> Self {
        Self {
            inner: CancellationToken::new(),
        }
    }
}
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use async_channel::{Receiver, Sender, bounded};

/// Cancellation handle
pub struct CancellationHandle {
    cancel_on_drop: bool,
    is_cancelled: Arc<AtomicBool>,
    rx: Receiver<()>,
    tx: Sender<()>,
}

impl Default for CancellationHandle {
    fn default() -> Self {
        let (tx, rx) = bounded(1);
        let is_cancelled = Arc::new(AtomicBool::new(false));
        Self {
            is_cancelled,
            rx,
            tx,
            cancel_on_drop: true,
        }
    }
}

impl Drop for CancellationHandle {
    fn drop(&mut self) {
        if !self.cancel_on_drop {
            return;
        }
        self.cancel();
    }
}

impl CancellationHandle {
    /// Creates a cancellation handle that does not cancel on drop.
    #[must_use]
    pub fn without_cancel_on_drop() -> Self {
        let mut result = Self::default();
        result.cancel_on_drop = false;
        result
    }

    /// Cancels the token.
    pub fn cancel(&self) {
        if self.is_cancelled() {
            return;
        }
        let _ = self.tx.force_send(());
        self.tx.close();
        self.is_cancelled.store(true, Ordering::Release);
    }

    /// Is cancelled
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.is_cancelled.load(Ordering::Acquire)
    }

    /// Creates a child cancellation token that will be cancelled when this handle is cancelled.
    #[must_use]
    pub fn cancellation_token(&self) -> CancellationToken {
        let rx = self.rx.clone();
        let is_cancelled = self.is_cancelled.clone();
        CancellationToken { is_cancelled, rx }
    }
}

/// Cancellation tokens for runtime
pub struct CancellationToken {
    is_cancelled: Arc<AtomicBool>,
    rx: Receiver<()>,
}

impl Clone for CancellationToken {
    fn clone(&self) -> Self {
        Self {
            is_cancelled: self.is_cancelled.clone(),
            rx: self.rx.clone(),
        }
    }
}

impl CancellationToken {
    /// Returns true if the token has been cancelled.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.is_cancelled.load(Ordering::Acquire)
    }

    /// Returns a cancellation token that will be cancelled when this token is cancelled.
    #[must_use]
    pub async fn wait(&self) -> bool {
        if self.is_cancelled() {
            return true;
        }
        match self.rx.recv().await {
            Ok(()) => true,
            Err(_) => self.is_cancelled(),
        }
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

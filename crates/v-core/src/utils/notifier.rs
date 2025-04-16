use std::sync::atomic::{AtomicBool, Ordering};

use v_async_runtime::{AsyncRuntime, Notify};

/// Represents a notifier which can be used to notify a task
pub struct Notifier<R: AsyncRuntime> {
    notify: R::Notify,
    is_notified: AtomicBool,
}

impl<R: AsyncRuntime> Default for Notifier<R> {
    fn default() -> Self {
        Self {
            notify: R::new_notify(),
            is_notified: AtomicBool::new(false),
        }
    }
}

impl<R: AsyncRuntime> Notifier<R> {
    /// Notifies awaiters
    pub fn notify(&self) {
        self.notify.notify();
        self.is_notified.store(true, Ordering::SeqCst);
    }

    /// Waits for the notifier to be notified
    pub async fn wait(&self) {
        if self.is_notified() {
            return;
        }
        self.notify.wait().await;
    }

    /// Checks if the notifier has been notified
    pub fn is_notified(&self) -> bool {
        self.is_notified.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use v_tokio_runtime::TokioRuntime;

    #[tokio::test]
    async fn test_notifier() {
        let notifier = Notifier::<TokioRuntime>::default();
        notifier.notify();
        assert!(notifier.is_notified());
    }

    #[tokio::test]
    async fn test_wait_notifier() {
        let notifier = Arc::new(Notifier::<TokioRuntime>::default());
        let notifier_clone = notifier.clone();
        tokio::spawn(async move {
            notifier_clone.notify();
        });
        notifier.wait().await;
        assert!(notifier.is_notified());
    }

    #[tokio::test]
    async fn test_notifier_wait_after() {
        let notifier = Arc::new(Notifier::<TokioRuntime>::default());
        let notifier_clone = notifier.clone();
        notifier_clone.notify();
        notifier.wait().await;
        assert!(notifier.is_notified());
    }
}

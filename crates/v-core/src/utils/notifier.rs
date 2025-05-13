use std::sync::atomic::{AtomicBool, Ordering};

use v_async_runtime::{AsyncRuntime, Notify};

use crate::DefaultRuntime;

/// Represents a notifier which can be used to notify a task
pub struct Notifier<R: AsyncRuntime> {
    notify: <DefaultRuntime as AsyncRuntime>::Notify,
    is_notified: AtomicBool,
}

impl<R: AsyncRuntime> Default for Notifier<R> {
    fn default() -> Self {
        Self {
            notify: DefaultRuntime::new_notify(),
            is_notified: AtomicBool::new(false),
        }
    }
}

impl<R: AsyncRuntime> Notifier<R> {
    /// Notifies awaiters
    pub fn notify(&self) {
        self.is_notified.store(true, Ordering::Release); // Set the notified flag
        self.notify.notify(); // notify all waiters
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
        self.is_notified.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use test_log::test;

    use super::*;
    use futures_lite::FutureExt;
    use v_tokio_runtime::TokioRuntime;

    #[test(tokio::test)]
    async fn test_notifier() {
        let notifier = Notifier::<TokioRuntime>::default();
        notifier.notify();
        assert!(notifier.is_notified());
    }

    #[test(tokio::test)]
    async fn test_wait_notifier() {
        let notifier = Arc::new(Notifier::<TokioRuntime>::default());
        let notifier_clone = notifier.clone();
        tokio::spawn(async move {
            notifier_clone.notify();
        });
        notifier.wait().await;
        assert!(notifier.is_notified());
    }

    #[test(tokio::test)]
    async fn test_notifier_wait_after() {
        let notifier = Arc::new(Notifier::<TokioRuntime>::default());
        let notifier_clone = notifier.clone();
        notifier_clone.notify();
        notifier.wait().await;
        assert!(notifier.is_notified());
    }

    #[test]
    fn test_notifier_wait_multiple_threads() -> Result<(), Box<dyn std::error::Error>> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(11)
            .enable_time()
            .build()?;

        let notifier = Arc::new(Notifier::<TokioRuntime>::default());

        let mut tasks = Vec::new();

        for _ in 0..10 {
            let notifier_clone = notifier.clone();
            let task = rt.spawn(async move {
                notifier_clone.wait().await;
            });
            tasks.push(task);
        }

        rt.spawn(async move {
            notifier.notify();
        });

        rt.block_on(
            async {
                for task in tasks {
                    let task = task.await;
                    if let Err(err) = task {
                        tracing::error!("Task failed: {err:?}");
                    }
                }
                Ok(())
            }
            .or(async {
                tokio::time::sleep(Duration::from_secs(1)).await;
                Err("Timeout to wait for tasks")
            }),
        )?;

        Ok(())
    }
}

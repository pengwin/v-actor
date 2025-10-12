use crate::{utils::{CancellationHandle, CancellationToken}};

/// Represents a notifier which can be used to wait for a notification
/// Created by [`NotifierHandle`]
pub struct Notifier {
    notify: CancellationToken,
}

impl Notifier {
    /// Waits for the notifier to be notified
    pub async fn wait(&self) {
        if self.is_notified() {
            return;
        }
        self.notify.wait().await;
    }

    /// Checks if the notifier has been notified
    #[must_use]
    pub fn is_notified(&self) -> bool {
        self.notify.is_cancelled()
    }
}

/// Represents a notifier which can be used to notify a task
#[derive(Default)]
pub struct NotifierHandle {
    notify: CancellationHandle,
}

impl NotifierHandle {
    /// Notifies awaiters
    pub fn notify(&self) {
        self.notify.cancel(); // notify all waiters
    }

    /// Notifier instance
    #[must_use]
    pub fn notifier(&self) -> Notifier {
        Notifier {
            notify: self.notify.cancellation_token(),
        }
    }

    /// Checks if the notifier has been notified
    #[must_use]
    pub fn is_notified(&self) -> bool {
        self.notify.is_cancelled()
    }
}

impl Drop for NotifierHandle {
    fn drop(&mut self) {
        self.notify.cancel();
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use test_log::test;

    use super::*;
    use futures_lite::FutureExt;

    #[test(tokio::test)]
    async fn test_notifier() {
        let handle = NotifierHandle::default();
        handle.notify();
        assert!(handle.is_notified());
    }

    #[test(tokio::test)]
    async fn test_wait_notifier() {
        let handle = Arc::new(NotifierHandle::default());
        let notifier = handle.notifier();
        let handle_clone = handle.clone();
        tokio::spawn(async move {
            handle_clone.notify();
        });
        notifier.wait().await;
        assert!(notifier.is_notified());
        drop(handle); // prevent drop above
    }

    #[test(tokio::test)]
    async fn test_notifier_wait_after() {
        let handle =  NotifierHandle::default();
        let notifier = handle.notifier();
        handle.notify();
        notifier.wait().await;
        assert!(notifier.is_notified());
    }

    #[test]
    fn test_notifier_wait_multiple_threads() -> Result<(), Box<dyn std::error::Error>> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(11)
            .enable_time()
            .build()?;

        let handle = Arc::new(NotifierHandle::default());

        let mut tasks = Vec::new();

        for _ in 0..10 {
            let notifier_clone = handle.notifier();
            let task = rt.spawn(async move {
                notifier_clone.wait().await;
            });
            tasks.push(task);
        }

        let handle_clone = handle.clone();
        rt.spawn(async move {
            handle_clone.notify();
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

        drop(handle);
        Ok(())
    }
}

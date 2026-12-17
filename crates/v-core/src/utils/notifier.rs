use crate::utils::{CancellationHandle, CancellationToken};

/// Represents a notifier which can be used to wait for a notification
/// Created by [`NotifierHandle`]
pub struct Notifier {
    notify: CancellationToken,
}

impl Notifier {
    /// Waits for the notifier to be notified
    #[must_use]
    pub async fn wait(&self) -> bool {
        if self.is_notified() {
            return true;
        }
        self.notify.wait().await
    }

    /// Checks if the notifier has been notified
    #[must_use]
    pub fn is_notified(&self) -> bool {
        self.notify.is_cancelled()
    }
}

/// Represents a notifier which can be used to notify a task
pub struct NotifierHandle {
    notify: CancellationHandle,
}

impl Default for NotifierHandle {
    fn default() -> Self {
        Self {
            notify: CancellationHandle::without_cancel_on_drop(),
        }
    }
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

#[cfg(test)]
mod tests {
    use googletest::prelude::{assert_that, eq};
    use std::{sync::Arc, time::Duration};

    use rstest::{fixture, rstest};

    use test_log::test;

    use super::*;
    use futures_lite::FutureExt;

    #[fixture]
    fn handle() -> NotifierHandle {
        NotifierHandle::default()
    }

    #[fixture]
    fn shared_handle() -> Arc<NotifierHandle> {
        Arc::new(NotifierHandle::default())
    }

    #[rstest]
    #[test(tokio::test)]
    async fn test_notifier(handle: NotifierHandle) {
        assert_that!(handle.is_notified(), eq(false));
        handle.notify();
        assert_that!(handle.is_notified(), eq(true));
    }

    #[rstest]
    #[test(tokio::test)]
    async fn should_not_notify_on_drop(handle: NotifierHandle) {
        let notifier = handle.notifier();
        drop(handle);
        assert_that!(notifier.is_notified(), eq(false));
    }

    #[rstest]
    #[test(tokio::test)]
    async fn test_wait_notifier(#[from(shared_handle)] handle: Arc<NotifierHandle>) {
        let notifier = handle.notifier();
        let handle_clone = handle.clone();
        tokio::spawn(async move {
            handle_clone.notify();
        });
        let wait_res = notifier.wait().await;
        assert_that!(wait_res, eq(true));
        assert_that!(notifier.is_notified(), eq(true));
        drop(handle); // prevent drop above
    }

    #[rstest]
    #[test(tokio::test)]
    async fn test_notifier_wait_after(handle: NotifierHandle) {
        let notifier = handle.notifier();
        handle.notify();
        let _ = notifier.wait().await;
        assert_that!(notifier.is_notified(), eq(true));
    }

    #[rstest]
    #[test]
    fn test_notifier_wait_multiple_threads(
        #[from(shared_handle)] handle: Arc<NotifierHandle>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(11)
            .enable_time()
            .build()?;

        let mut tasks = Vec::new();

        for _ in 0..10 {
            let notifier_clone = handle.notifier();
            let task = rt.spawn(async move {
                let _ = notifier_clone.wait().await;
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

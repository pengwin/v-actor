use v_async_runtime::Notify;

pub struct TokioNotify {
    notify: tokio::sync::Notify,
}

impl Default for TokioNotify {
    fn default() -> Self {
        Self {
            notify: tokio::sync::Notify::new(),
        }
    }
}

impl Notify for TokioNotify {
    fn notify(&self) {
        self.notify.notify_one();
    }

    async fn wait(&self) {
        self.notify.notified().await;
    }
}

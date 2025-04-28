/// Trait for Notification
pub trait Notify: Send + Sync {
    /// Notify the waiting tasks.
    fn notify(&self);
    /// Waits for the notification.
    fn wait(&self) -> impl Future<Output = ()> + Send;
}

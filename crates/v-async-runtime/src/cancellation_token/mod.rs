/// A cancellation token is a handle that can be used to cancel an operation.
pub trait CancellationToken: Send + Sync + Clone {
    /// Cancels the token.
    fn cancel(&self);

    /// Returns true if the token has been cancelled.
    fn is_cancelled(&self) -> bool;

    /// Returns a cancellation token that will be cancelled when this token is cancelled.
    fn wait(&self) -> impl Future<Output = ()> + Send;
}

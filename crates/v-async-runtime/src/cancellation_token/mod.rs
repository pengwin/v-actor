/// A handle that can be used to cancel an operation.
pub trait CancellationHandle: Send + Sync {
    /// The associated cancellation token type.
    type CancellationToken: CancellationToken;

    /// Cancels the token.
    fn cancel(&self);

    /// Is cancelled
    fn is_cancelled(&self) -> bool;

    /// Creates a child cancellation token that will be cancelled when this handle is cancelled.
    fn cancellation_token(&self) -> Self::CancellationToken;
}

/// A cancellation token is a handle that can be used to cancel an operation.
pub trait CancellationToken: Clone + Send + Sync {
    /// Returns true if the token has been cancelled.
    fn is_cancelled(&self) -> bool;

    /// Returns a cancellation token that will be cancelled when this token is cancelled.
    fn wait(&self) -> impl Future<Output = ()> + Send;
}

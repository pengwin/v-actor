use std::pin::Pin;

/// Boxed Future with lifetime
pub type BoxedFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

/// Boxed Future with lifetime and Send
pub type BoxedSendFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

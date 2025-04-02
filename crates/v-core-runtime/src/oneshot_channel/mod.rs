mod errors;

pub use errors::OneshotReceiverError;
pub use errors::OneshotSenderError;

/// Abstraction for a oneshot channel.
pub trait OneshotChannel<T: Send> {
    /// The type of the sender used to send messages.
    type Sender: OneshotSender<T>;
    /// The type of the receiver used to receive messages.
    type Receiver: OneshotReceiver<T>;

    /// Creates a new oneshot channel.
    fn channel() -> (Self::Sender, Self::Receiver);
}

/// Abstraction for a oneshot channel sender.
pub trait OneshotSender<T: Send>: Send + Sync {
    /// Sends a value to the channel.
    ///
    /// # Errors
    ///
    /// Returns an error if the channel is closed or if the value cannot be sent.
    fn send(self, value: T) -> Result<(), OneshotSenderError>;
}

/// Abstraction for a oneshot channel receiver.
pub trait OneshotReceiver<T: Send>: Send + Sync {
    /// Receives a value from the channel.
    ///
    /// # Errors
    ///
    /// Returns an error if the channel is closed or if the value cannot be received.
    fn recv(self) -> impl Future<Output = Result<T, OneshotReceiverError>> + Send;

    /// Try to receive a value from the channel. Result is not a future
    ///
    /// # Results
    /// 
    /// Returns `Ok(Some(value))` if a value is received, `Ok(None)` if the channel is empty, and `Err` if the channel is closed.
    /// 
    /// # Errors
    /// 
    /// Returns an error if the channel is closed or if the value cannot be received.
    fn try_recv(self) -> Result<Option<T>, OneshotReceiverError>;
}

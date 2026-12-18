use super::{MpscSenderError, MpscTryReceiverError};
/// Multiple-producer, single-consumer channel sender trait.
pub trait MpscSender<T: Send>: Clone + Send + Sync {
    /// Sends a data to the channel.
    fn send(&self, value: T) -> impl Future<Output = Result<(), (T, MpscSenderError)>> + Send;

    /// Sends a data to the channel if it has room now, without waiting.
    ///
    /// # Errors
    ///
    /// Returns the value back when the channel is full or closed.
    fn try_send(&self, value: T) -> Result<(), T>;

    /// Sends a data to the channel unless `cancel` completes first.
    ///
    /// The value is never lost: when the send is cancelled it comes back with
    /// [`MpscSenderError::Cancelled`]. Nothing is sent once `cancel` has completed.
    fn send_until<C>(
        &self,
        value: T,
        cancel: C,
    ) -> impl Future<Output = Result<(), (T, MpscSenderError)>> + Send
    where
        C: Future<Output = ()> + Send;
}

/// Multiple-producer, single-consumer channel receiver trait.
pub trait MpscReceiver<T: Send>: Send {
    /// Receives a data from the channel.
    ///
    /// # Returns
    ///
    /// Returns `None` if the channel is closed.
    fn recv(&mut self) -> impl Future<Output = Option<T>> + Send;

    /// Tries to receive a data from the channel.
    ///
    /// # Errors
    ///
    /// Returns `Err(MpscTryReceiverError::Empty)` if the channel is empty.
    /// Returns `Err(MpscTryReceiverError::Closed)` if the channel is closed.
    /// Returns `Err(MpscTryReceiverError::ChannelError)` if the underlying channel error occurs.
    fn try_recv(&mut self) -> Result<T, MpscTryReceiverError>;

    /// Closes the channel to new values; the values already in it can still be received.
    fn close(&mut self);
}

/// Multiple-producer, single-consumer channel trait.
pub trait MpscChannel<T: Send> {
    /// The sender type of the channel.
    type Sender: MpscSender<T>;
    /// The receiver type of the channel.
    type Receiver: MpscReceiver<T>;
    /// Creates a new channel with the given size.
    fn channel(size: usize) -> (Self::Sender, Self::Receiver);
}

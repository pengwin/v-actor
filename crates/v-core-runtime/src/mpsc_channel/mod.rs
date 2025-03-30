mod errors;

pub use errors::MpscSenderError;


/// Multiple-producer, single-consumer channel sender trait.
pub trait MpscSender<T: Send>: Clone + Send + Sync {
    /// Sends a data to the channel.
    fn send(&self, value: T) -> impl Future<Output = Result<(), MpscSenderError>> + Send;
}

/// Multiple-producer, single-consumer channel receiver trait.
pub trait MpscReceiver<T: Send>: Send {
    /// Receives a data from the channel.
    /// 
    /// # Returns
    /// 
    /// Returns `None` if the channel is closed.
    fn recv(&mut self) -> impl Future<Output = Option<T>> + Send;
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

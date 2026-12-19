use bytes::BytesMut;
use tokio::{io::AsyncReadExt, net::tcp::OwnedReadHalf};

use super::{Frame, decode};

/// Room the read buffer starts with; frames are taken out of it without copying.
const READ_BUFFER: usize = 64 * 1024;

/// Reads frames from one connection.
pub struct FrameReader {
    half: OwnedReadHalf,
    buf: BytesMut,
}

impl FrameReader {
    pub fn new(half: OwnedReadHalf) -> Self {
        Self {
            half,
            buf: BytesMut::with_capacity(READ_BUFFER),
        }
    }

    /// The next frame, or `None` once the peer closed the connection.
    ///
    /// # Errors
    ///
    /// Returns an error when the connection fails or carries something that is no frame.
    pub async fn next(&mut self) -> std::io::Result<Option<Frame>> {
        loop {
            if let Some(frame) = decode(&mut self.buf)? {
                return Ok(Some(frame));
            }
            if self.buf.capacity() - self.buf.len() < READ_BUFFER / 4 {
                self.buf.reserve(READ_BUFFER);
            }
            if self.half.read_buf(&mut self.buf).await? == 0 {
                return Ok(None);
            }
        }
    }
}

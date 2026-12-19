use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use parking_lot::Mutex;
use tokio::{
    net::TcpStream,
    sync::{mpsc, oneshot},
};
use v_core::cluster::ClusterError;

use crate::wire::{Frame, FrameReader, Header, Kind, encode_with, spawn_writer};

/// How long a request may wait for its answer. A node answers `Watch` only once an instance
/// ended, after it handled what it accepted, so this bounds a graceful stop as well.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Requests sent and not answered yet, by request id.
type Pending = Mutex<HashMap<u64, oneshot::Sender<Frame>>>;

/// One connection to a node, shared by every request to it.
pub struct Connection {
    frames: mpsc::UnboundedSender<Vec<u8>>,
    pending: Arc<Pending>,
    alive: Arc<AtomicBool>,
    next_id: AtomicU64,
}

impl Connection {
    /// Connects to `address` and starts the tasks that write requests and hand answers to
    /// whoever waits for them.
    pub async fn open(address: &str) -> std::io::Result<Self> {
        let stream = TcpStream::connect(address).await?;
        stream.set_nodelay(true)?;
        let (read, write) = stream.into_split();
        let (frames, queued) = mpsc::unbounded_channel();
        spawn_writer(write, queued);
        let pending: Arc<Pending> = Arc::new(Mutex::new(HashMap::with_capacity(64)));
        let alive = Arc::new(AtomicBool::new(true));
        let reader_pending = Arc::clone(&pending);
        let reader_alive = Arc::clone(&alive);
        tokio::spawn(async move {
            let mut reader = FrameReader::new(read);
            loop {
                match reader.next().await {
                    Ok(Some(frame)) => {
                        let waiter = reader_pending.lock().remove(&frame.header.id);
                        if let Some(waiter) = waiter {
                            let _ = waiter.send(frame);
                        }
                    }
                    Ok(None) => break,
                    Err(err) => {
                        tracing::debug!(%err, "connection closed while reading");
                        break;
                    }
                }
            }
            // A request registered after this sees the connection dead; one registered before
            // loses its waiter here and fails.
            reader_alive.store(false, Ordering::SeqCst);
            reader_pending.lock().clear();
        });
        Ok(Self {
            frames,
            pending,
            alive,
            next_id: AtomicU64::new(0),
        })
    }

    /// Whether the connection can still carry requests.
    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst) && !self.frames.is_closed()
    }

    /// Sends a request of `kind` on `route` whose payload `fill` encodes, and waits for the
    /// answer.
    pub async fn request(
        &self,
        kind: Kind,
        route: u32,
        fill: impl FnOnce(Vec<u8>) -> Result<Vec<u8>, ClusterError>,
    ) -> Result<Frame, ClusterError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let frame = encode_with(Header { id, kind, route }, fill)?;
        let (waiter, answer) = oneshot::channel();
        self.pending.lock().insert(id, waiter);
        if !self.alive.load(Ordering::SeqCst) || self.frames.send(frame).is_err() {
            self.pending.lock().remove(&id);
            return Err(closed());
        }
        match tokio::time::timeout(REQUEST_TIMEOUT, answer).await {
            Ok(Ok(frame)) => Ok(frame),
            Ok(Err(_)) => Err(closed()),
            Err(_) => {
                self.pending.lock().remove(&id);
                Err(ClusterError::Transport("request timed out".to_owned()))
            }
        }
    }
}

fn closed() -> ClusterError {
    ClusterError::Transport("connection closed".to_owned())
}

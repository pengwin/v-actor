use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use parking_lot::Mutex;
use tokio::{
    io::AsyncWriteExt,
    net::TcpStream,
    sync::{Notify, mpsc, oneshot},
    task::AbortHandle,
};
use v_core::cluster::{ClusterError, ClusterNode};

use crate::{
    handshake::{HANDSHAKE_TIMEOUT, HelloReply, Identity},
    wire::{Frame, FrameReader, Header, Kind, encode_with, spawn_writer},
};

/// How long a request may wait for its answer. A node answers `Watch` only once an instance
/// ended, after it handled what it accepted, so this bounds a graceful stop as well.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Requests sent and not answered yet, by request id.
type Pending = Mutex<HashMap<u64, oneshot::Sender<Frame>>>;

/// One connection to a node, shared by every request to it.
///
/// Requests go straight to the writer task and answers straight from the reader task to the
/// one waiting; the peer actor that opened the connection only watches over its life.
pub struct Connection {
    frames: mpsc::UnboundedSender<Vec<u8>>,
    pending: Arc<Pending>,
    alive: Arc<AtomicBool>,
    closed: Arc<Notify>,
    tasks: [AbortHandle; 2],
    next_id: AtomicU64,
    routes: HashSet<u32>,
}

impl Connection {
    /// Connects to `node`, says hello as `identity`, and once the node welcomed it starts the
    /// tasks that write requests and hand answers to whoever waits for them.
    ///
    /// # Errors
    ///
    /// Returns [`ClusterError::Incompatible`] when the node refused the handshake or is not the
    /// node of the configuration, and [`ClusterError::Transport`] when it cannot be reached or
    /// does not answer in time.
    pub async fn open(node: &ClusterNode, identity: &Identity) -> Result<Self, ClusterError> {
        let transport = |err: &dyn std::fmt::Display| {
            ClusterError::Transport(format!("cannot reach {}: {err}", node.id))
        };
        let stream = TcpStream::connect(&node.endpoint.endpoint)
            .await
            .map_err(|err| transport(&err))?;
        stream.set_nodelay(true).map_err(|err| transport(&err))?;
        let (read, mut write) = stream.into_split();
        let mut reader = FrameReader::new(read);
        let hello = encode_with(
            Header {
                id: 0,
                kind: Kind::Hello,
                route: 0,
            },
            |buf| postcard::to_extend(&identity.hello(), buf),
        )
        .map_err(|err| ClusterError::Serialization(err.to_string()))?;
        let reply = async {
            write.write_all(&hello).await?;
            reader.next().await
        };
        let frame = tokio::time::timeout(HANDSHAKE_TIMEOUT, reply)
            .await
            .map_err(|_| transport(&"no answer to the handshake"))?
            .map_err(|err| transport(&err))?
            .ok_or_else(|| transport(&"closed during the handshake"))?;
        let incompatible = |reason: String| ClusterError::Incompatible {
            node: node.id.clone(),
            reason,
        };
        if frame.header.kind != Kind::HelloReply {
            return Err(incompatible(format!(
                "answered the handshake with {:?}",
                frame.header.kind
            )));
        }
        let welcome = match postcard::from_bytes::<HelloReply>(&frame.payload) {
            Ok(HelloReply::Welcome(welcome)) => welcome,
            Ok(HelloReply::Rejected { reason }) => return Err(incompatible(reason)),
            Err(err) => return Err(incompatible(format!("unreadable handshake: {err}"))),
        };
        if welcome.node != node.id {
            return Err(incompatible(format!(
                "{} answers at {}",
                welcome.node, node.endpoint.endpoint
            )));
        }
        Ok(Self::start(
            reader,
            write,
            welcome.routes.into_iter().collect(),
        ))
    }

    fn start(
        mut reader: FrameReader,
        write: tokio::net::tcp::OwnedWriteHalf,
        routes: HashSet<u32>,
    ) -> Self {
        let (frames, queued) = mpsc::unbounded_channel();
        let writer = spawn_writer(write, queued).abort_handle();
        let pending: Arc<Pending> = Arc::new(Mutex::new(HashMap::with_capacity(64)));
        let alive = Arc::new(AtomicBool::new(true));
        let closed = Arc::new(Notify::new());
        let reader_pending = Arc::clone(&pending);
        let reader_alive = Arc::clone(&alive);
        let reader_closed = Arc::clone(&closed);
        let reader = tokio::spawn(async move {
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
            reader_closed.notify_waiters();
        })
        .abort_handle();
        Self {
            frames,
            pending,
            alive,
            closed,
            tasks: [reader, writer],
            next_id: AtomicU64::new(0),
            routes,
        }
    }

    /// Waits until the connection failed or was closed.
    pub async fn closed(&self) {
        loop {
            let notified = self.closed.notified();
            if !self.is_alive() {
                return;
            }
            notified.await;
        }
    }

    /// Closes the connection: requests waiting for an answer fail, and new ones are refused.
    pub fn close(&self) {
        self.alive.store(false, Ordering::SeqCst);
        for task in &self.tasks {
            task.abort();
        }
        self.pending.lock().clear();
        self.closed.notify_waiters();
    }

    /// Requests sent and not answered yet.
    pub fn in_flight(&self) -> usize {
        self.pending.lock().len()
    }

    /// Whether the connection can still carry requests.
    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst) && !self.frames.is_closed()
    }

    /// Whether the node delivers the messages of `route`.
    pub fn serves(&self, route: u32) -> bool {
        self.routes.contains(&route)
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

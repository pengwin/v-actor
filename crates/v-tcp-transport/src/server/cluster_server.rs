use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use parking_lot::Mutex;

use futures_lite::FutureExt;
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{mpsc, watch},
};
use v_cluster::{
    ClusterConfig, ClusterError, ClusterRegistry, DirectoryReply, DirectoryRequest, NodeId,
    RaftInbox,
};
use v_core::{
    message::{FromMessage, Message},
    runtime::RuntimeRef,
    transport::TransportRegistry,
    virtual_actor::VirtualActor,
};
use v_runtime::actors::cluster::{ClusterVirtualActor, GetRaftInbox};

use crate::{
    handshake::{HANDSHAKE_TIMEOUT, Hello, HelloReply, Identity, Welcome},
    listener::{ListenerVirtualActor, Serve},
    wire::{Frame, FrameReader, Header, Kind, encode_with, route_id, spawn_writer},
};

use super::route::{MessageRoute, Route};

/// Serves a cluster node over TCP: the directory protocol for every directory of its
/// registry, and the messages of every actor type registered with
/// [`TcpClusterServer::register`].
///
/// A connection starts with the handshake: the first frame must be a `Hello` of a member of
/// the same cluster configuration, protocol version and codec, or the server answers
/// `Rejected` and closes it. Every request after it runs in a task of its own, so a long one,
/// such as a `Watch` that waits for an instance to end, holds up nothing else on the
/// connection.
pub struct TcpClusterServer {
    identity: Identity,
    routes: HashMap<u32, Arc<dyn Route>>,
    raft: Option<Arc<dyn RaftInbox>>,
}

/// The peers connected to a server after their handshake, by connection.
pub type Inbound = Mutex<HashMap<u64, NodeId>>;

/// What every connection of a server shares.
struct Served {
    identity: Identity,
    routes: HashMap<u32, Arc<dyn Route>>,
    raft: Option<Arc<dyn RaftInbox>>,
    inbound: Arc<Inbound>,
    next_connection: AtomicU64,
}

/// Removes a connection from the inbound peers when it ends, however it ends.
struct InboundGuard<'a> {
    inbound: &'a Inbound,
    connection: u64,
}

impl Drop for InboundGuard<'_> {
    fn drop(&mut self) {
        self.inbound.lock().remove(&self.connection);
    }
}

impl TcpClusterServer {
    /// Creates the server of the local node of `config`, without message routes.
    #[must_use]
    pub fn new(config: &ClusterConfig) -> Self {
        Self {
            identity: Identity::new(config),
            routes: HashMap::new(),
            raft: None,
        }
    }

    /// Serves through the listener actor of `runtime`, whose builder installed a
    /// [`crate::TcpCluster`]: accepts connections on `listener` and serves the directories of
    /// `registry` until the runtime stops. Returns the address it listens at. When the cluster
    /// actor runs a consensus on membership, its messages from other nodes go to it.
    ///
    /// # Errors
    ///
    /// Returns an error when the runtime has no listener actor or it serves already.
    pub async fn start(
        mut self,
        runtime: &RuntimeRef,
        listener: TcpListener,
        registry: ClusterRegistry,
    ) -> Result<SocketAddr, ClusterError> {
        if let Ok(cluster) = runtime.local_addr::<ClusterVirtualActor>(&()) {
            self.raft = cluster.send_local(GetRaftInbox.into()).await.ok().flatten();
        }
        let actor = |err: &dyn std::fmt::Display| {
            ClusterError::Transport(format!("no listener actor: {err}"))
        };
        runtime
            .local_addr::<ListenerVirtualActor>(&())
            .map_err(|err| actor(&err))?
            .send_local(
                Serve {
                    listener,
                    server: self,
                    registry,
                }
                .into(),
            )
            .await
            .map_err(|err| actor(&err))?
    }

    /// Adds the message routes of the actor type `A`.
    #[must_use]
    pub fn register<A: VirtualActor>(mut self) -> Self {
        self.register_actor::<A>();
        self
    }

    /// Accepts connections on `listener` and serves the directories of `registry` until
    /// `shutdown` completes or accepting fails. Then it stops reading requests; those it
    /// already took still get their answers before the connections close. The peers that
    /// passed the handshake are in `inbound` while they stay connected.
    ///
    /// # Errors
    ///
    /// Returns the error of a failed accept.
    pub(crate) async fn serve_until(
        self,
        listener: TcpListener,
        registry: ClusterRegistry,
        shutdown: impl Future<Output = ()>,
        inbound: Arc<Inbound>,
    ) -> std::io::Result<()> {
        let served = Arc::new(Served {
            identity: self.identity,
            routes: self.routes,
            raft: self.raft,
            inbound,
            next_connection: AtomicU64::new(0),
        });
        let (stop, stopped) = watch::channel(());
        let accept = async {
            loop {
                let (stream, _) = listener.accept().await?;
                let served = Arc::clone(&served);
                let registry = registry.clone();
                let mut stopped = stopped.clone();
                tokio::spawn(async move {
                    let serving = serve_connection(stream, &served, &registry);
                    let closed = async {
                        let _ = stopped.changed().await;
                        Ok(())
                    };
                    if let Err(err) = serving.or(closed).await {
                        tracing::debug!(%err, "connection closed");
                    }
                });
            }
        };
        let result = accept
            .or(async {
                shutdown.await;
                Ok(())
            })
            .await;
        let _ = stop.send(());
        result
    }
}

impl TransportRegistry for TcpClusterServer {
    fn register_message<A, M>(&mut self)
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage<M>,
    {
        let route: Arc<dyn Route> = Arc::new(MessageRoute::<A, M>::new());
        let id = route_id(A::name().as_str(), M::name().as_str());
        if let Some(existing) = self.routes.get(&id)
            && existing.names() != route.names()
        {
            tracing::error!(
                route = id,
                first = ?existing.names(),
                second = ?route.names(),
                "two message types share a route; the second is not served"
            );
            return;
        }
        self.routes.insert(id, route);
    }
}

async fn serve_connection(
    stream: TcpStream,
    served: &Arc<Served>,
    registry: &ClusterRegistry,
) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    let (read, write) = stream.into_split();
    let (frames, queued) = mpsc::unbounded_channel();
    spawn_writer(write, queued);
    let mut reader = FrameReader::new(read);
    let Ok(first) = tokio::time::timeout(HANDSHAKE_TIMEOUT, reader.next()).await else {
        tracing::debug!("no hello in time");
        return Ok(());
    };
    let Some(first) = first? else {
        return Ok(());
    };
    let reply = greet(&first, served);
    let welcome = matches!(reply, HelloReply::Welcome(_));
    if let HelloReply::Rejected { reason } = &reply {
        tracing::warn!(local = %served.identity.node(), %reason, "handshake refused");
    }
    let header = Header {
        id: first.header.id,
        kind: Kind::HelloReply,
        route: 0,
    };
    if let Ok(frame) = encode_with(header, |buf| postcard::to_extend(&reply, buf)) {
        let _ = frames.send(frame);
    }
    let peer = postcard::from_bytes::<Hello>(&first.payload).map(|hello| hello.node);
    let connection = served.next_connection.fetch_add(1, Ordering::Relaxed);
    let _registered = match (welcome, peer) {
        (true, Ok(peer)) => {
            served.inbound.lock().insert(connection, peer);
            Some(InboundGuard {
                inbound: &served.inbound,
                connection,
            })
        }
        _ => None,
    };
    if !welcome {
        // The writer sends the answer and closes its side; reading until the other side closes
        // too keeps unread bytes from turning the close into a reset that loses the answer.
        drop(frames);
        let drain = async { while let Ok(Some(_)) = reader.next().await {} };
        let _ = tokio::time::timeout(HANDSHAKE_TIMEOUT, drain).await;
        return Ok(());
    }
    while let Some(frame) = reader.next().await? {
        let frames = frames.clone();
        let served = Arc::clone(served);
        let registry = registry.clone();
        tokio::spawn(async move {
            if let Some(answer) = answer(frame, &served, &registry).await {
                let _ = frames.send(answer);
            }
        });
    }
    Ok(())
}

/// The answer to the first frame of a connection.
fn greet(first: &Frame, served: &Served) -> HelloReply {
    if first.header.kind != Kind::Hello {
        return HelloReply::Rejected {
            reason: format!("expected a hello, got {:?}", first.header.kind),
        };
    }
    let checked = postcard::from_bytes::<Hello>(&first.payload)
        .map_err(|err| format!("unreadable hello: {err}"))
        .and_then(|hello| served.identity.check(&hello));
    match checked {
        Ok(()) => {
            let mut routes: Vec<u32> = served.routes.keys().copied().collect();
            routes.sort_unstable();
            HelloReply::Welcome(Welcome {
                node: served.identity.node().clone(),
                routes,
            })
        }
        Err(reason) => HelloReply::Rejected { reason },
    }
}

/// The answer frame to a request frame; `None` for a frame that is no request.
async fn answer(frame: Frame, served: &Served, registry: &ClusterRegistry) -> Option<Vec<u8>> {
    let Frame { header, payload } = frame;
    let (kind, body) = match header.kind {
        Kind::Directory => {
            let reply = match postcard::from_bytes::<DirectoryRequest>(&payload) {
                Ok(request) => registry.handle(request).await,
                Err(err) => DirectoryReply::Failed {
                    reason: format!("bad request: {err}"),
                },
            };
            (Kind::DirectoryReply, postcard::to_allocvec(&reply).ok()?)
        }
        Kind::Ask | Kind::Tell => {
            let wait_reply = header.kind == Kind::Ask;
            let body = match served.routes.get(&header.route) {
                Some(route) => route.handle(registry, payload, wait_reply).await,
                None => postcard::to_allocvec(&v_cluster::HostedReply::<()>::Failed(format!(
                    "no route {}",
                    header.route
                )))
                .ok()?,
            };
            (Kind::MessageReply, body)
        }
        Kind::Raft => {
            let reply: Result<Vec<u8>, String> = match &served.raft {
                Some(inbox) => inbox
                    .deliver(payload.to_vec())
                    .await
                    .map_err(|err| err.to_string()),
                None => Err("the node runs no consensus on membership".to_owned()),
            };
            (Kind::RaftReply, postcard::to_allocvec(&reply).ok()?)
        }
        Kind::DirectoryReply
        | Kind::MessageReply
        | Kind::Hello
        | Kind::HelloReply
        | Kind::RaftReply => {
            return None;
        }
    };
    let header = Header {
        id: header.id,
        kind,
        route: header.route,
    };
    encode_with(header, |mut buf| {
        buf.extend_from_slice(&body);
        Ok::<_, std::convert::Infallible>(buf)
    })
    .ok()
}

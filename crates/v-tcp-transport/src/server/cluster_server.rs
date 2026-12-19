use std::{collections::HashMap, sync::Arc};

use futures_lite::FutureExt;
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{mpsc, watch},
};
use v_core::{
    cluster::{ClusterRegistry, DirectoryReply, DirectoryRequest},
    message::{FromMessage, Message},
    transport::TransportRegistry,
    virtual_actor::VirtualActor,
};

use crate::wire::{Frame, FrameReader, Header, Kind, encode_with, route_id, spawn_writer};

use super::route::{MessageRoute, Route};

/// Serves a cluster node over TCP: the directory protocol for every directory of its
/// registry, and the messages of every actor type registered with
/// [`TcpClusterServer::register`].
///
/// Every request runs in a task of its own, so a long one, such as a `Watch` that waits for an
/// instance to end, holds up nothing else on the connection.
#[derive(Default)]
pub struct TcpClusterServer {
    routes: HashMap<u32, Arc<dyn Route>>,
}

impl TcpClusterServer {
    /// Adds the message routes of the actor type `A`.
    #[must_use]
    pub fn register<A: VirtualActor>(mut self) -> Self {
        self.register_actor::<A>();
        self
    }

    /// Accepts connections on `listener` and serves the directories of `registry`, until
    /// accepting fails.
    ///
    /// # Errors
    ///
    /// Returns the error of a failed accept.
    pub async fn serve(
        self,
        listener: TcpListener,
        registry: ClusterRegistry,
    ) -> std::io::Result<()> {
        self.serve_until(listener, registry, std::future::pending())
            .await
    }

    /// Like [`TcpClusterServer::serve`], until `shutdown` completes; then every connection is
    /// closed, and requests on them fail on the other side.
    ///
    /// # Errors
    ///
    /// Returns the error of a failed accept.
    pub async fn serve_until(
        self,
        listener: TcpListener,
        registry: ClusterRegistry,
        shutdown: impl Future<Output = ()>,
    ) -> std::io::Result<()> {
        let routes = Arc::new(self.routes);
        let (stop, stopped) = watch::channel(());
        let accept = async {
            loop {
                let (stream, _) = listener.accept().await?;
                let routes = Arc::clone(&routes);
                let registry = registry.clone();
                let mut stopped = stopped.clone();
                tokio::spawn(async move {
                    let served = serve_connection(stream, &routes, &registry);
                    let closed = async {
                        let _ = stopped.changed().await;
                        Ok(())
                    };
                    if let Err(err) = served.or(closed).await {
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
    routes: &Arc<HashMap<u32, Arc<dyn Route>>>,
    registry: &ClusterRegistry,
) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    let (read, write) = stream.into_split();
    let (frames, queued) = mpsc::unbounded_channel();
    spawn_writer(write, queued);
    let mut reader = FrameReader::new(read);
    while let Some(frame) = reader.next().await? {
        let frames = frames.clone();
        let routes = Arc::clone(routes);
        let registry = registry.clone();
        tokio::spawn(async move {
            if let Some(answer) = answer(frame, &routes, &registry).await {
                let _ = frames.send(answer);
            }
        });
    }
    Ok(())
}

/// The answer frame to a request frame; `None` for a frame that is no request.
async fn answer(
    frame: Frame,
    routes: &HashMap<u32, Arc<dyn Route>>,
    registry: &ClusterRegistry,
) -> Option<Vec<u8>> {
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
            let body = match routes.get(&header.route) {
                Some(route) => route.handle(registry, payload, wait_reply).await,
                None => postcard::to_allocvec(&v_core::cluster::HostedReply::<()>::Failed(
                    format!("no route {}", header.route),
                ))
                .ok()?,
            };
            (Kind::MessageReply, body)
        }
        Kind::DirectoryReply | Kind::MessageReply => return None,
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

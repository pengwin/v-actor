use std::{net::SocketAddr, sync::Arc, time::Duration};

use tokio::{runtime::Handle, sync::oneshot, task::JoinHandle};
use v_cluster::ClusterError;
use v_core::{
    actor::Actor,
    context::{ActorContext, MessageContext},
    message::{Message, MessageHandler},
    virtual_actor::ActorName,
};

use crate::server::Inbound;

use super::{
    messages::{GetListenerStatus, ListenerStatus, Serve},
    virtual_actor::ListenerVirtualActor,
};

/// How long a stopping listener waits for the requests it took to be answered.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(5);

/// The accept loop that runs.
struct Serving {
    address: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<std::io::Result<()>>,
    inbound: Arc<Inbound>,
}

/// Owns the server side of the TCP transport of a node: the accept loop, and through it every
/// inbound connection, from its handshake to its close.
///
/// The accept loop and the connections run on the I/O runtime; requests run in tasks of
/// their own there, so a long `Watch` holds up nothing. The actor starts them on [`Serve`],
/// reports the connected peers on [`GetListenerStatus`] and, when the runtime stops, stops
/// accepting and reading, lets the requests it took finish, and closes the connections.
pub struct ListenerActor {
    io: Handle,
    serving: Option<Serving>,
}

impl ListenerActor {
    pub(crate) const fn new(io: Handle) -> Self {
        Self { io, serving: None }
    }
}

impl Actor for ListenerActor {
    type VirtualActor = ListenerVirtualActor;

    fn name() -> ActorName {
        static NAME: ActorName = v_core::prelude::actor_name_literal!("ListenerActor");
        NAME.clone()
    }

    async fn on_shutdown(&mut self) {
        if let Some(serving) = self.serving.take() {
            let _ = serving.stop.send(());
            match tokio::time::timeout(DRAIN_TIMEOUT, serving.task).await {
                Ok(Ok(Err(err))) => tracing::warn!(%err, "listener failed"),
                Err(_) => tracing::warn!("listener did not drain in time"),
                _ => {}
            }
        }
    }
}

impl MessageHandler<Serve> for ListenerActor {
    async fn handle(
        &mut self,
        message: MessageContext<Serve>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <Serve as Message>::Result {
        if let Some(serving) = &self.serving {
            return Err(ClusterError::Transport(format!(
                "already serving at {}",
                serving.address
            )));
        }
        let Serve {
            listener,
            server,
            registry,
        } = message.message;
        let address = listener
            .local_addr()
            .map_err(|err| ClusterError::Transport(err.to_string()))?;
        let (stop, stopped) = oneshot::channel();
        let inbound = Arc::new(Inbound::default());
        let task = self.io.spawn(server.serve_until(
            listener,
            registry,
            async {
                let _ = stopped.await;
            },
            Arc::clone(&inbound),
        ));
        tracing::debug!(%address, "serving");
        self.serving = Some(Serving {
            address,
            stop,
            task,
            inbound,
        });
        Ok(address)
    }
}

impl MessageHandler<GetListenerStatus> for ListenerActor {
    async fn handle(
        &mut self,
        _: MessageContext<GetListenerStatus>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <GetListenerStatus as Message>::Result {
        let Some(serving) = &self.serving else {
            return ListenerStatus {
                address: None,
                peers: Vec::new(),
            };
        };
        let mut peers: Vec<_> = serving.inbound.lock().values().cloned().collect();
        peers.sort_by(|left, right| left.as_str().cmp(right.as_str()));
        ListenerStatus {
            address: Some(serving.address),
            peers,
        }
    }
}

use std::{
    sync::Arc,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use tokio::runtime::Handle;
use v_cluster::{ClusterError, ClusterNode, NodeId, PeerState, PeerStatus};
use v_core::{
    actor::{Actor, ActorWithId},
    context::{ActorContext, MessageContext},
    message::{Message, MessageHandler},
    virtual_actor::ActorName,
};
use v_runtime::actors::cluster::{ClusterVirtualActor, PeerChanged};

use crate::{client::Connection, handshake::Identity};

use super::{
    backoff::backoff,
    messages::{Connect, ConnectionLost, GetPeerStatus, PeerConnection, Reconnect},
    virtual_actor::PeerVirtualActor,
};

/// Why the last attempt to reach the peer failed.
#[derive(Clone)]
enum Failure {
    Transport(String),
    Incompatible(String),
}

/// Owns the life of the connection from the local node to one peer.
///
/// It opens the connection and says hello on the first [`Connect`], hands the open connection
/// to clients, which then send on it without the actor, notices when it fails, and opens it
/// again after a pause that doubles with every failure ([`backoff`]). While it waits, a
/// [`Connect`] fails at once with the last error, so callers do not pile up on a peer that is
/// down. A peer that refused the handshake is tried at the longest pause. Every change is
/// reported to the cluster actor, when the runtime has one, and [`GetPeerStatus`] tells it.
/// When the runtime stops, so does the actor, and it closes the connection.
pub struct PeerActor {
    node: ClusterNode,
    identity: Arc<Identity>,
    io: Handle,
    connection: Option<Arc<Connection>>,
    epoch: u64,
    failures: u32,
    failure: Option<Failure>,
    retry_at: Option<Instant>,
    reconnect_scheduled: bool,
    stopped: bool,
}

impl PeerActor {
    pub(crate) const fn new(node: ClusterNode, identity: Arc<Identity>, io: Handle) -> Self {
        Self {
            node,
            identity,
            io,
            connection: None,
            epoch: 0,
            failures: 0,
            failure: None,
            retry_at: None,
            reconnect_scheduled: false,
            stopped: false,
        }
    }

    fn status(&self) -> PeerStatus {
        let live = self
            .connection
            .as_ref()
            .filter(|connection| connection.is_alive());
        let state = match (live, &self.failure) {
            _ if self.stopped => PeerState::Stopped,
            (Some(_), _) => PeerState::Connected,
            (None, Some(Failure::Incompatible(reason))) => PeerState::Incompatible {
                reason: reason.clone(),
            },
            (None, Some(Failure::Transport(reason))) => PeerState::Backoff {
                reason: reason.clone(),
                retry_in_ms: self.retry_at.map_or(0, |at| {
                    u64::try_from(at.saturating_duration_since(Instant::now()).as_millis())
                        .unwrap_or(u64::MAX)
                }),
            },
            (None, None) => PeerState::Idle,
        };
        PeerStatus {
            node: self.node.id.clone(),
            state,
            reconnects: self.epoch.saturating_sub(1),
            failures: self.failures,
            in_flight: live.map_or(0, |connection| connection.in_flight()),
        }
    }

    /// Tells the cluster actor, if the runtime has one.
    async fn report(&self, ctx: &ActorContext<PeerVirtualActor>) {
        if let Ok(cluster) = ctx.runtime_ref().local_addr::<ClusterVirtualActor>(&()) {
            let _ = cluster
                .dispatch_local(PeerChanged(self.status()).into())
                .await;
        }
    }

    fn error(&self, failure: &Failure) -> ClusterError {
        match failure {
            Failure::Transport(reason) => ClusterError::Transport(reason.clone()),
            Failure::Incompatible(reason) => ClusterError::Incompatible {
                node: self.node.id.clone(),
                reason: reason.clone(),
            },
        }
    }

    /// The open connection, or a new one unless the pause after the last failure lasts.
    async fn connect(
        &mut self,
        ctx: &ActorContext<PeerVirtualActor>,
    ) -> Result<Arc<Connection>, ClusterError> {
        if let Some(connection) = self.connection.as_ref().filter(|c| c.is_alive()) {
            return Ok(Arc::clone(connection));
        }
        if self.stopped {
            return Err(ClusterError::Transport(format!(
                "{} is stopped",
                self.node.id
            )));
        }
        if let (Some(failure), Some(at)) = (&self.failure, self.retry_at)
            && Instant::now() < at
        {
            return Err(self.error(failure));
        }
        let (node, identity) = (self.node.clone(), Arc::clone(&self.identity));
        // The connection and its tasks live on the I/O runtime, not on the executor thread
        // the actor runs on.
        let opened = self
            .io
            .spawn(async move { Connection::open(&node, &identity).await })
            .await
            .unwrap_or_else(|err| Err(ClusterError::Transport(err.to_string())));
        match opened {
            Ok(connection) => {
                let connection = Arc::new(connection);
                self.connected(ctx, Arc::clone(&connection));
                self.report(ctx).await;
                Ok(connection)
            }
            Err(err) => {
                self.failed(ctx, &err);
                self.report(ctx).await;
                Err(err)
            }
        }
    }

    fn connected(&mut self, ctx: &ActorContext<PeerVirtualActor>, connection: Arc<Connection>) {
        self.epoch += 1;
        self.failures = 0;
        self.failure = None;
        self.retry_at = None;
        self.connection = Some(Arc::clone(&connection));
        tracing::debug!(peer = %self.node.id, epoch = self.epoch, "connected");
        let epoch = self.epoch;
        let peer = ctx
            .runtime_ref()
            .local_addr::<PeerVirtualActor>(&self.node.id);
        self.io.spawn(async move {
            connection.closed().await;
            if let Ok(peer) = peer {
                let _ = peer.dispatch_local(ConnectionLost { epoch }.into()).await;
            }
        });
    }

    fn failed(&mut self, ctx: &ActorContext<PeerVirtualActor>, err: &ClusterError) {
        let incompatible = matches!(err, ClusterError::Incompatible { .. });
        let failure = match err {
            ClusterError::Incompatible { reason, .. } => Failure::Incompatible(reason.clone()),
            other => Failure::Transport(other.to_string()),
        };
        self.failures = self.failures.saturating_add(1);
        let pause = backoff(self.failures, incompatible, seed());
        self.failure = Some(failure);
        self.retry_at = Some(Instant::now() + pause);
        if incompatible {
            tracing::error!(peer = %self.node.id, %err, "peer is incompatible");
        } else {
            tracing::debug!(peer = %self.node.id, %err, ?pause, "peer unreachable");
        }
        if !self.reconnect_scheduled {
            self.reconnect_scheduled = true;
            ctx.schedule_dispatch(Reconnect.into(), pause);
        }
    }
}

/// Jitter for [`backoff`]: the clock is enough to spread nodes apart.
fn seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| u64::from(since.subsec_nanos()))
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        >> 11
}

impl ActorWithId<NodeId> for PeerActor {
    fn id(&self) -> &NodeId {
        &self.node.id
    }
}

impl Actor for PeerActor {
    type VirtualActor = PeerVirtualActor;

    fn name() -> ActorName {
        static NAME: ActorName = v_core::prelude::actor_name_literal!("PeerActor");
        NAME.clone()
    }

    async fn on_shutdown(&mut self) {
        self.stopped = true;
        if let Some(connection) = self.connection.take() {
            connection.close();
        }
    }
}

impl MessageHandler<Connect> for PeerActor {
    async fn handle(
        &mut self,
        _: MessageContext<Connect>,
        ctx: &ActorContext<Self::VirtualActor>,
    ) -> <Connect as Message>::Result {
        self.connect(ctx).await.map(PeerConnection)
    }
}

impl MessageHandler<Reconnect> for PeerActor {
    async fn handle(
        &mut self,
        _: MessageContext<Reconnect>,
        ctx: &ActorContext<Self::VirtualActor>,
    ) -> <Reconnect as Message>::Result {
        self.reconnect_scheduled = false;
        if self.failure.is_some() {
            let _ = self.connect(ctx).await;
        }
    }
}

impl MessageHandler<ConnectionLost> for PeerActor {
    async fn handle(
        &mut self,
        message: MessageContext<ConnectionLost>,
        ctx: &ActorContext<Self::VirtualActor>,
    ) -> <ConnectionLost as Message>::Result {
        if message.message.epoch != self.epoch || self.stopped {
            return;
        }
        tracing::debug!(peer = %self.node.id, epoch = self.epoch, "connection lost");
        self.connection = None;
        // Open it again at once: the peer may only have dropped the connection; if it is
        // down, the failure starts the pauses.
        let _ = self.connect(ctx).await;
    }
}

impl MessageHandler<GetPeerStatus> for PeerActor {
    async fn handle(
        &mut self,
        _: MessageContext<GetPeerStatus>,
        _: &ActorContext<Self::VirtualActor>,
    ) -> <GetPeerStatus as Message>::Result {
        self.status()
    }
}

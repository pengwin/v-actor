use std::{collections::HashMap, sync::Arc};

use parking_lot::Mutex;
use v_core::{
    cluster::{
        ClusterError, ClusterNode, DirectoryClient, DirectoryReply, DirectoryRequest, HostedReply,
        MessageClient, NodeId, RaftClient,
    },
    message::{FromMessage, Message},
    runtime::RuntimeRef,
    utils::BoxedSendFuture,
    virtual_actor::VirtualActor,
};

use crate::{
    PostcardCodec,
    peer::{Connect, PeerConnection, PeerVirtualActor},
    wire::{Frame, Kind, route_id},
};

use super::connection::Connection;

/// Reaches the other nodes of a cluster over TCP, at the endpoints of their configuration.
///
/// An endpoint is `host:port`. The connection to every node belongs to its peer actor
/// ([`PeerVirtualActor`]), which opens it with a handshake, opens it again after it failed
/// and closes it when the runtime stops. The client keeps the open connections and sends on
/// them directly; only when one is missing or failed does it ask the actor. As with the HTTP
/// client, the cluster sends a failed directory request again but never a failed message; a
/// node that refused the handshake is [`ClusterError::Incompatible`].
pub struct TcpClusterClient {
    runtime: RuntimeRef,
    connections: Mutex<HashMap<NodeId, Arc<Connection>>>,
}

impl TcpClusterClient {
    /// Creates the client of the node of `runtime`, whose builder installed a
    /// [`crate::TcpCluster`].
    #[must_use]
    pub fn new(runtime: &RuntimeRef) -> Self {
        Self {
            runtime: runtime.clone(),
            connections: Mutex::new(HashMap::new()),
        }
    }

    async fn connection(&self, node: &ClusterNode) -> Result<Arc<Connection>, ClusterError> {
        let open = self.connections.lock().get(&node.id).cloned();
        if let Some(connection) = open.filter(|connection| connection.is_alive()) {
            return Ok(connection);
        }
        let unreachable = |err: &dyn std::fmt::Display| {
            ClusterError::Transport(format!("no peer actor for {}: {err}", node.id))
        };
        let PeerConnection(connection) = self
            .runtime
            .local_addr::<PeerVirtualActor>(&node.id)
            .map_err(|err| unreachable(&err))?
            .send_local(Connect.into())
            .await
            .map_err(|err| unreachable(&err))??;
        self.connections
            .lock()
            .insert(node.id.clone(), Arc::clone(&connection));
        Ok(connection)
    }

    async fn request(
        &self,
        node: &ClusterNode,
        kind: Kind,
        route: u32,
        fill: impl FnOnce(Vec<u8>) -> Result<Vec<u8>, ClusterError>,
    ) -> Result<Frame, ClusterError> {
        let connection = self.connection(node).await?;
        if matches!(kind, Kind::Ask | Kind::Tell) && !connection.serves(route) {
            return Err(ClusterError::Delivery(format!(
                "{} delivers no messages of route {route}",
                node.id
            )));
        }
        connection.request(kind, route, fill).await
    }
}

fn encoding(err: &postcard::Error) -> ClusterError {
    ClusterError::Serialization(err.to_string())
}

impl DirectoryClient for TcpClusterClient {
    fn call<'a>(
        &'a self,
        node: &'a ClusterNode,
        request: &'a DirectoryRequest,
    ) -> BoxedSendFuture<'a, Result<DirectoryReply, ClusterError>> {
        Box::pin(async move {
            let frame = self
                .request(node, Kind::Directory, 0, |buf| {
                    postcard::to_extend(request, buf).map_err(|err| encoding(&err))
                })
                .await?;
            postcard::from_bytes(&frame.payload).map_err(|err| encoding(&err))
        })
    }
}

impl MessageClient for TcpClusterClient {
    type Codec = PostcardCodec;

    fn deliver<'a, A, M>(
        &'a self,
        node: &'a ClusterNode,
        id: &'a A::Id,
        generation: u64,
        message: &'a [u8],
        wait_reply: bool,
    ) -> BoxedSendFuture<'a, Result<HostedReply<Option<M::Result>>, ClusterError>>
    where
        A: VirtualActor,
        M: Message + serde::Serialize + serde::de::DeserializeOwned + 'static,
        M::Result: Send + serde::Serialize + serde::de::DeserializeOwned,
        A::Envelope: FromMessage<M>,
    {
        Box::pin(async move {
            let kind = if wait_reply { Kind::Ask } else { Kind::Tell };
            let route = route_id(A::name().as_str(), M::name().as_str());
            let frame = self
                .request(node, kind, route, |buf| {
                    // The id and the generation, then the message, encoded already.
                    let mut buf = postcard::to_extend(&(id, generation), buf)
                        .map_err(|err| encoding(&err))?;
                    buf.extend_from_slice(message);
                    Ok(buf)
                })
                .await?;
            postcard::from_bytes(&frame.payload).map_err(|err| encoding(&err))
        })
    }
}

impl RaftClient for TcpClusterClient {
    fn raft_call<'a>(
        &'a self,
        node: &'a ClusterNode,
        request: Vec<u8>,
    ) -> BoxedSendFuture<'a, Result<Vec<u8>, ClusterError>> {
        Box::pin(async move {
            let frame = self
                .request(node, Kind::Raft, 0, |mut buf| {
                    buf.extend_from_slice(&request);
                    Ok(buf)
                })
                .await?;
            postcard::from_bytes::<Result<Vec<u8>, String>>(&frame.payload)
                .map_err(|err| encoding(&err))?
                .map_err(ClusterError::Membership)
        })
    }
}

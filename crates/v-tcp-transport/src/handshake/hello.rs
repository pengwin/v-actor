use std::{collections::HashSet, time::Duration};

use v_core::cluster::{ClusterConfig, NodeId};

/// First bytes of every `Hello`, so a stray client of another protocol is told apart from a
/// node of another version.
pub const MAGIC: [u8; 4] = *b"VACT";

/// Version of the frames and of what they carry. Nodes talk only with the same version.
pub const PROTOCOL_VERSION: u16 = 2;

/// Name of the codec of the payloads.
pub const CODEC: &str = "postcard";

/// How long either side waits for the other's part of the handshake.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

/// The first frame of a connection, from the node that opened it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Hello {
    /// [`MAGIC`].
    pub magic: [u8; 4],
    /// [`PROTOCOL_VERSION`] of the sender.
    pub version: u16,
    /// [`CODEC`] of the sender.
    pub codec: String,
    /// Id of the sender.
    pub node: NodeId,
    /// [`ClusterConfig::fingerprint`] of the sender.
    pub cluster: u64,
}

/// What the server says to a [`Hello`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HelloReply {
    /// Both can talk; requests may follow.
    Welcome(Welcome),
    /// They cannot; the server closes the connection after this frame.
    Rejected {
        /// Why, for the log of the sender.
        reason: String,
    },
}

/// A successful handshake.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Welcome {
    /// Id of the server, so the sender sees it reached the node it meant.
    pub node: NodeId,
    /// Routes of the messages the server delivers, so the sender fails a message no route
    /// takes without sending it.
    pub routes: Vec<u32>,
}

/// What a node needs to know of its cluster to say hello and to check one.
#[derive(Debug, Clone)]
pub struct Identity {
    node: NodeId,
    cluster: u64,
    members: HashSet<NodeId>,
}

impl Identity {
    pub fn new(config: &ClusterConfig) -> Self {
        Self {
            node: config.local().clone(),
            cluster: config.fingerprint(),
            members: config.nodes().iter().map(|node| node.id.clone()).collect(),
        }
    }

    pub const fn node(&self) -> &NodeId {
        &self.node
    }

    /// The `Hello` of this node.
    pub fn hello(&self) -> Hello {
        Hello {
            magic: MAGIC,
            version: PROTOCOL_VERSION,
            codec: CODEC.to_owned(),
            node: self.node.clone(),
            cluster: self.cluster,
        }
    }

    /// Whether this node talks with the sender of `hello`; the error is the reason it does not.
    ///
    /// # Errors
    ///
    /// Returns why, for a different magic, version, codec or cluster configuration, or a
    /// sender that is no member of the cluster.
    pub fn check(&self, hello: &Hello) -> Result<(), String> {
        if hello.magic != MAGIC {
            return Err(format!("not a v-actor node (magic {:02x?})", hello.magic));
        }
        if hello.version != PROTOCOL_VERSION {
            return Err(format!(
                "protocol version {} instead of {PROTOCOL_VERSION}",
                hello.version
            ));
        }
        if hello.codec != CODEC {
            return Err(format!("codec {} instead of {CODEC}", hello.codec));
        }
        if !self.members.contains(&hello.node) {
            return Err(format!("{} is no member of the cluster", hello.node));
        }
        if hello.cluster != self.cluster {
            return Err(format!(
                "cluster configuration {:016x} instead of {:016x}",
                hello.cluster, self.cluster
            ));
        }
        Ok(())
    }
}

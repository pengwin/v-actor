use std::{any::Any, sync::Arc};

use crate::{
    utils::BoxedSendFuture,
    virtual_actor::{ActorName, VirtualActor},
};

use super::{ClusterDirectory, DirectoryReply, DirectoryRequest};

/// The directories of every actor type a node runs in the cluster, by actor name, for the
/// server transport that hands them the requests of other nodes.
#[derive(Clone, Default)]
pub struct ClusterRegistry {
    directories: Arc<scc::HashMap<ActorName, Registered>>,
}

struct Registered {
    endpoint: Arc<dyn DirectoryEndpoint>,
    typed: Arc<dyn Any + Send + Sync>,
}

/// A directory that takes requests whose id is still serialized.
trait DirectoryEndpoint: Send + Sync + 'static {
    fn handle(&self, request: DirectoryRequest) -> BoxedSendFuture<'_, DirectoryReply>;
}

impl<A: VirtualActor> DirectoryEndpoint for ClusterDirectory<A> {
    fn handle(&self, request: DirectoryRequest) -> BoxedSendFuture<'_, DirectoryReply> {
        Box::pin(async move {
            match serde_json::from_value::<A::Id>(request.id) {
                Ok(id) => Self::handle(self, id, request.command).await,
                Err(err) => DirectoryReply::Failed {
                    reason: format!("bad id: {err}"),
                },
            }
        })
    }
}

impl ClusterRegistry {
    /// Adds the directory of the actor type `A`, replacing an earlier one.
    pub fn register<A: VirtualActor>(&self, directory: &ClusterDirectory<A>) {
        let registered = Registered {
            endpoint: Arc::new(directory.clone()),
            typed: Arc::new(directory.clone()),
        };
        let _ = self.directories.upsert_sync(A::name(), registered);
    }

    /// The directory of the actor type `A`, if it was registered.
    #[must_use]
    pub fn directory<A: VirtualActor>(&self) -> Option<ClusterDirectory<A>> {
        self.directories
            .read_sync(&A::name(), |_, registered| {
                Arc::clone(&registered.typed)
                    .downcast::<ClusterDirectory<A>>()
                    .ok()
                    .map(|directory| (*directory).clone())
            })
            .flatten()
    }

    /// Hands `request` to the directory of its actor type.
    pub async fn handle(&self, request: DirectoryRequest) -> DirectoryReply {
        let endpoint = self.directories.read_sync(&request.actor, |_, registered| {
            Arc::clone(&registered.endpoint)
        });
        match endpoint {
            Some(endpoint) => endpoint.handle(request).await,
            None => DirectoryReply::Failed {
                reason: format!("actor {} is not in the cluster", request.actor),
            },
        }
    }
}

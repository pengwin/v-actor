use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use futures_lite::future;
use v_async_runtime::AsyncRuntime;
use v_verified_core::directory::DirectoryEvent;

use v_core::{DefaultRuntime, virtual_actor::VirtualActor};

use super::{
    ClusterDirectory, ClusterError, ClusterPlacement, DirectoryCommand, DirectoryReply, NodeId,
    directory::{RETRY_FIRST, RETRY_MAX},
    epochs::Admission,
    owner::{Next, OwnerEntry},
};

/// Longest time an owner parks a request while another caller rebuilds; the sender then asks
/// again.
const PARK_MAX: Duration = Duration::from_secs(1);

impl<A: VirtualActor> ClusterDirectory<A> {
    /// Sends `command` about `id` to the owner of `id` in the epoch of the node, and asks
    /// again, in a later epoch when the answer names one, until the owner carries it out.
    pub(super) async fn ask_owner(
        &self,
        id: &A::Id,
        command: DirectoryCommand,
    ) -> Result<DirectoryReply, ClusterError> {
        let key = Self::key(id)?;
        let epochs = &self.shared.epochs;
        let deadline = Instant::now() + self.config().lease().removal_after() * 4;
        let mut pause = RETRY_FIRST;
        loop {
            let owner = epochs
                .owner(key)
                .map_err(|_| ClusterError::Fenced(self.config().local().clone()))?;
            let later = match owner {
                Some((epoch, owner)) => {
                    // A request of an epoch the node left meanwhile is sent again in the next.
                    let reply = match self.call(&owner, id, epoch, command.clone(), true).await {
                        Err(ClusterError::NotReady) => DirectoryReply::NotYet,
                        reply => reply?,
                    };
                    match reply {
                        DirectoryReply::NotOwner { epoch: later } if later > epoch => Some(later),
                        DirectoryReply::NotOwner { .. } | DirectoryReply::NotYet => None,
                        DirectoryReply::Failed { reason } => {
                            return Err(ClusterError::Remote(reason));
                        }
                        reply => return Ok(reply),
                    }
                }
                None => None,
            };
            if Instant::now() > deadline {
                return Err(ClusterError::NotOwner {
                    epoch: later.unwrap_or_else(|| epochs.epoch()),
                });
            }
            // Wait for the next view, but no longer than the pause: an owner that is not ready
            // may be ready without a new epoch.
            let listener = epochs.listen();
            if later.is_none_or(|later| epochs.epoch() < later) {
                future::or(listener, DefaultRuntime::sleep(pause)).await;
                pause = (pause * 2).min(RETRY_MAX);
            }
        }
    }

    /// Carries out an owner command about `id` from a sender in `epoch`, once the node serves
    /// as the owner of `id`.
    pub(super) async fn serve_owner(
        &self,
        id: &A::Id,
        epoch: u64,
        command: DirectoryCommand,
    ) -> DirectoryReply {
        let key = match Self::key(id) {
            Ok(key) => key,
            Err(err) => {
                return DirectoryReply::Failed {
                    reason: err.to_string(),
                };
            }
        };
        let parked_until = Instant::now() + PARK_MAX;
        let serving = loop {
            match self.shared.epochs.admit(key, epoch) {
                Admission::Serve(serving) => break serving,
                Admission::Drive(rebuilt, members) => self.rebuild(rebuilt, &members).await,
                Admission::Wait(listener) => {
                    let left = parked_until.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return DirectoryReply::NotYet;
                    }
                    future::or(listener, DefaultRuntime::sleep(left)).await;
                }
                Admission::NotOwner(epoch) => return DirectoryReply::NotOwner { epoch },
                // A fenced owner is removed soon; the sender asks the next one.
                Admission::NotReady | Admission::Fenced => return DirectoryReply::NotYet,
            }
        };
        let result = match command {
            DirectoryCommand::Resolve { placement, stale } => self
                .owner_resolve(id, serving, &placement, stale)
                .await
                .map(|placement| DirectoryReply::Placement {
                    node: placement.node,
                    generation: placement.generation,
                }),
            DirectoryCommand::Migrate { to } => self
                .owner_migrate(id, serving, &to)
                .await
                .map(|()| DirectoryReply::Done),
            DirectoryCommand::Deactivate => self
                .owner_deactivate(id, serving)
                .await
                .map(|()| DirectoryReply::Done),
            other => Err(ClusterError::UnexpectedReply(format!(
                "{other:?} is no owner command"
            ))),
        };
        match result {
            Ok(reply) => reply,
            Err(ClusterError::NotOwner { epoch }) => DirectoryReply::NotOwner { epoch },
            Err(ClusterError::NotReady) => DirectoryReply::NotYet,
            Err(err) => DirectoryReply::Failed {
                reason: err.to_string(),
            },
        }
    }

    /// The entry of `id` while the node serves in `epoch`.
    fn entry(&self, id: &A::Id, epoch: u64) -> Result<Arc<OwnerEntry>, ClusterError> {
        self.shared
            .epochs
            .entry(id, epoch)
            .ok_or(ClusterError::NotReady)
    }

    async fn owner_resolve(
        &self,
        id: &A::Id,
        epoch: u64,
        placement: &NodeId,
        stale: Option<u64>,
    ) -> Result<ClusterPlacement, ClusterError> {
        // A new instance goes to a member only: the owner hosts it when the sender is none.
        let member = self.shared.epochs.is_member(epoch, placement);
        let placement = if member.ok_or(ClusterError::NotReady)? {
            self.shard_of(placement)?
        } else {
            self.shard_of(self.config().local())?
        };
        let entry = self.entry(id, epoch)?;
        if let Some(generation) = stale
            && let Some(shard) = entry.activated(generation)
        {
            self.execute(&entry, id, Next::AwaitRelease { shard, generation })
                .await?;
        }
        loop {
            match entry.step(DirectoryEvent::Request { placement }) {
                Next::Route { shard, generation } => {
                    return Ok(ClusterPlacement {
                        node: self.node_of(shard)?.id.clone(),
                        generation,
                    });
                }
                next => self.execute(&entry, id, next).await?,
            }
        }
    }

    async fn owner_migrate(&self, id: &A::Id, epoch: u64, to: &NodeId) -> Result<(), ClusterError> {
        let member = self.shared.epochs.is_member(epoch, to);
        if !member.ok_or(ClusterError::NotReady)? {
            return Err(ClusterError::UnknownNode(to.clone()));
        }
        let to = self.shard_of(to)?;
        let entry = self.entry(id, epoch)?;
        let next = entry.step(DirectoryEvent::Migrate { to });
        self.execute(&entry, id, next).await?;
        self.settle(&entry, id).await
    }

    async fn owner_deactivate(&self, id: &A::Id, epoch: u64) -> Result<(), ClusterError> {
        let entry = self.entry(id, epoch)?;
        let next = entry.step(DirectoryEvent::Deactivate);
        self.execute(&entry, id, next).await?;
        self.settle(&entry, id).await
    }

    /// Drives the entry until nothing is in progress.
    async fn settle(&self, entry: &OwnerEntry, id: &A::Id) -> Result<(), ClusterError> {
        loop {
            let next = entry.progress();
            if matches!(next, Next::Idle) {
                return Ok(());
            }
            self.execute(entry, id, next).await?;
        }
    }

    /// Executes what the entry decided, and steps it with what the hosts answer. What the
    /// owner asks of a host carries the epoch of the entry.
    async fn execute(
        &self,
        entry: &OwnerEntry,
        id: &A::Id,
        next: Next,
    ) -> Result<(), ClusterError> {
        let epoch = entry.epoch();
        match next {
            Next::Route { .. } | Next::Idle => Ok(()),
            Next::Retired => Err(ClusterError::NotReady),
            Next::Activate { shard, generation } => {
                let node = self.node_of(shard)?;
                let command = DirectoryCommand::Activate { generation };
                match self.call(node, id, epoch, command, false).await? {
                    DirectoryReply::Activated { generation } => {
                        entry.step(DirectoryEvent::Activated { generation });
                        Ok(())
                    }
                    // A late copy finds an instance that already ended; only the answer that
                    // ends the activation is a failure.
                    DirectoryReply::Released { generation } => {
                        let (next, failed) = entry.released(generation);
                        Box::pin(self.execute(entry, id, next)).await?;
                        if failed {
                            return Err(ClusterError::ActivationFailed {
                                node: node.id.clone(),
                                generation,
                            });
                        }
                        Ok(())
                    }
                    other => Err(self.refused(epoch, other)),
                }
            }
            Next::Stop { shard, generation } => {
                let node = self.node_of(shard)?;
                let command = DirectoryCommand::Stop { generation };
                match self.call(node, id, epoch, command, false).await? {
                    DirectoryReply::Done => Ok(()),
                    other => Err(self.refused(epoch, other)),
                }
            }
            Next::AwaitRelease { shard, generation } => {
                let node = self.node_of(shard)?;
                let command = DirectoryCommand::Watch { generation };
                match self.call(node, id, epoch, command, false).await? {
                    DirectoryReply::Released { generation } => {
                        let (next, _) = entry.released(generation);
                        Box::pin(self.execute(entry, id, next)).await
                    }
                    other => Err(self.refused(epoch, other)),
                }
            }
            Next::AwaitChange(listener) => {
                listener.await;
                Ok(())
            }
        }
    }

    /// The error for an answer of a host to the owner in `epoch` that the entry cannot take. A
    /// host that answered a later rebuild tells the owner that it fell behind: it stops serving
    /// until it applied that epoch.
    fn refused(&self, epoch: u64, reply: DirectoryReply) -> ClusterError {
        match reply {
            // A host that has not joined yet refuses every owner for now.
            DirectoryReply::StaleEpoch { barrier: u64::MAX } => ClusterError::NotReady,
            DirectoryReply::StaleEpoch { barrier } => {
                self.shared.epochs.fall_behind(epoch);
                ClusterError::NotOwner { epoch: barrier }
            }
            other => Self::unexpected(other),
        }
    }
}

use std::collections::HashMap;

use v_async_runtime::AsyncRuntime;

use v_core::{DefaultRuntime, virtual_actor::VirtualActor};

use super::{
    ClusterDirectory, ClusterNode, DirectoryCommand, DirectoryReply, DirectoryRequest,
    directory::{RETRY_FIRST, RETRY_MAX},
    epochs::Epochs,
    owner::OwnerEntry,
};

/// An instance a member reported: its shard, generation and whether it finished its activation.
struct Found {
    shard: u32,
    generation: u64,
    activated: bool,
}

/// Lets the next caller drive the rebuild of `epoch` unless this one finished it, also when
/// the caller is dropped halfway.
struct Driving<'a, Id: Eq + std::hash::Hash + Clone> {
    epochs: &'a Epochs<Id>,
    epoch: u64,
    finished: bool,
}

impl<Id: Eq + std::hash::Hash + Clone> Drop for Driving<'_, Id> {
    fn drop(&mut self) {
        if !self.finished {
            self.epochs.abandon(self.epoch);
        }
    }
}

impl<A: VirtualActor> ClusterDirectory<A> {
    /// Rebuilds the entries the node owns in `epoch` from the reports of every member, and
    /// serves once all of them answered. Every member that answers refuses owners of earlier
    /// epochs from then on, so no instance appears that the reports miss. An instance reported
    /// as activated is active, one still starting is activating, and an id without one gets a
    /// fresh entry on its first request.
    pub(super) async fn rebuild(&self, epoch: u64, members: &[ClusterNode]) {
        let epochs = &self.shared.epochs;
        let mut driving = Driving {
            epochs,
            epoch,
            finished: false,
        };
        let mut found: HashMap<A::Id, Found> = HashMap::new();
        for member in members {
            let Ok(shard) = self.shard_of(&member.id) else {
                tracing::warn!(node = %member.id, "a member is no node of the configuration");
                continue;
            };
            let Some(instances) = self.ask_rebuild(member, epoch).await else {
                return;
            };
            for (id, generation, activated) in instances {
                let owned = Self::key(&id).is_ok_and(|key| epochs.owns(key, epoch));
                if !owned {
                    continue;
                }
                let report = Found {
                    shard,
                    generation,
                    activated,
                };
                // An older owner may have moved the instance while the members answered: one
                // reported an instance that ended before the next one started on another. The
                // latest generation is the one that may still exist.
                if found
                    .get(&id)
                    .is_none_or(|known| known.generation < generation)
                {
                    found.insert(id, report);
                }
            }
        }
        let entries = found
            .into_iter()
            .map(|(id, report)| {
                let entry =
                    OwnerEntry::rebuilt(epoch, report.shard, report.generation, report.activated);
                (id, entry)
            })
            .collect();
        driving.finished = epochs.finish(epoch, entries);
        tracing::debug!(actor = %A::name(), epoch, served = driving.finished, "rebuilt");
    }

    /// Asks `member` what it runs, until it answers or the view leaves `epoch`. `None` when
    /// the rebuild ends without its answer.
    async fn ask_rebuild(
        &self,
        member: &ClusterNode,
        epoch: u64,
    ) -> Option<Vec<(A::Id, u64, bool)>> {
        let epochs = &self.shared.epochs;
        let request = DirectoryRequest {
            actor: A::name(),
            id: Vec::new(),
            epoch,
            command: DirectoryCommand::Rebuild,
        };
        let mut pause = RETRY_FIRST;
        loop {
            if epochs.epoch() != epoch || !self.shared.host.acting() {
                return None;
            }
            let reply = if self.config().is_local(&member.id) {
                Ok(self.rebuild_reply(epoch))
            } else {
                self.shared.client.call(member, &request).await
            };
            match reply {
                Ok(DirectoryReply::Rebuilt { instances }) => {
                    let mut decoded = Vec::with_capacity(instances.len());
                    for instance in instances {
                        match self.decode_id(&instance.id) {
                            Ok(id) => decoded.push((id, instance.generation, instance.activated)),
                            Err(err) => tracing::error!(node = %member.id, %err, "bad id"),
                        }
                    }
                    return Some(decoded);
                }
                Ok(DirectoryReply::StaleEpoch { barrier }) => {
                    tracing::debug!(node = %member.id, barrier, epoch, "rebuild of a later epoch");
                    epochs.fall_behind(epoch);
                    return None;
                }
                Ok(other) => tracing::debug!(node = %member.id, ?other, "rebuild asked again"),
                Err(err) => tracing::debug!(node = %member.id, %err, "rebuild asked again"),
            }
            DefaultRuntime::sleep(pause).await;
            pause = (pause * 2).min(RETRY_MAX);
        }
    }
}

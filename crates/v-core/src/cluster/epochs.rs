use std::{collections::HashMap, hash::Hash, sync::Arc};

use event_listener::{Event, EventListener};
use parking_lot::Mutex;

use super::{ClusterNode, Membership, NodeId, hash::rendezvous_score, owner::OwnerEntry};

/// Where the directory of a node stands in the membership.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Serves as the owner of the ids that hash to the node in the epoch.
    Serving,
    /// Rebuilds its entries for the epoch from what the hosts report; `driven` once a caller
    /// drives the rebuild.
    Rebuilding {
        /// Whether a caller drives the rebuild.
        driven: bool,
    },
    /// Has not applied a membership yet.
    Unknown,
    /// The node is no member of the epoch.
    Outside,
    /// A host answered the rebuild of a later epoch: the node waits until it applies it.
    Behind,
    /// The node fenced itself and has not rejoined yet.
    Fenced,
}

/// What an owner request finds in the view, for the owner of the id hashed to a key.
pub enum Admission {
    /// The node owns the id and serves in the epoch.
    Serve(u64),
    /// The node owns the id and rebuilds its entries for the epoch: the caller drives the
    /// rebuild, asking every member.
    Drive(u64, Arc<[ClusterNode]>),
    /// Another caller drives the rebuild; this one waits for it to finish.
    Wait(EventListener),
    /// The node does not own the id in the epoch.
    NotOwner(u64),
    /// The node cannot answer yet: it has not applied the epoch of the sender, or waits to
    /// apply a later one.
    NotReady,
    /// The node fenced itself.
    Fenced,
}

/// The membership as the directory of one actor type sees it, with the owner entries of the
/// epoch.
///
/// The owner of an id is the member with the highest rendezvous score for its key. Every new
/// epoch, and a fence, retires every entry: an owner that keeps an id rebuilds its entry from
/// the reports of every member, as `v_verified_core::cluster::epoch::EpochSystem` requires,
/// before it serves again. Entries are created and retired under the lock of the view, so no
/// entry of an earlier epoch is ever served in a later one.
pub struct Epochs<Id> {
    local: NodeId,
    view: Mutex<View<Id>>,
    changed: Event,
}

struct View<Id> {
    epoch: u64,
    members: Arc<[ClusterNode]>,
    phase: Phase,
    fenced: Option<u64>,
    entries: HashMap<Id, Arc<OwnerEntry>>,
}

impl<Id: Eq + Hash + Clone> Epochs<Id> {
    /// The view of a static cluster: epoch 0, every node of `nodes` a member, serving.
    pub fn fixed(local: NodeId, nodes: &[ClusterNode]) -> Self {
        Self {
            local,
            view: Mutex::new(View {
                epoch: 0,
                members: nodes.into(),
                phase: Phase::Serving,
                fenced: None,
                entries: HashMap::new(),
            }),
            changed: Event::new(),
        }
    }

    /// Forgets the static view: the directory serves only once it applied a membership.
    pub fn await_membership(&self) {
        let mut view = self.view.lock();
        view.epoch = 0;
        view.members = Arc::from([]);
        view.phase = Phase::Unknown;
        Self::retire(&mut view);
        drop(view);
        self.changed.notify(usize::MAX);
    }

    /// The epoch of the view.
    pub fn epoch(&self) -> u64 {
        self.view.lock().epoch
    }

    /// The phase of the view.
    #[cfg(test)]
    pub fn phase(&self) -> Phase {
        self.view.lock().phase
    }

    /// A listener that fires at the next change of the view.
    pub fn listen(&self) -> EventListener {
        self.changed.listen()
    }

    /// Applies `membership` when its epoch is later than the view's. Returns whether it did.
    pub fn apply(&self, membership: &Membership) -> bool {
        let mut view = self.view.lock();
        if view.phase != Phase::Unknown && membership.epoch <= view.epoch {
            return false;
        }
        view.epoch = membership.epoch;
        view.members = membership
            .members
            .iter()
            .map(|member| member.node.clone())
            .collect();
        view.phase = Self::entered(&view, &self.local);
        Self::retire(&mut view);
        drop(view);
        self.changed.notify(usize::MAX);
        true
    }

    /// The node fenced itself: it owns nothing until it rejoined in a later epoch.
    pub fn fence(&self) {
        let mut view = self.view.lock();
        view.fenced = Some(view.epoch);
        view.phase = Phase::Fenced;
        Self::retire(&mut view);
        drop(view);
        self.changed.notify(usize::MAX);
    }

    /// The node rejoined: it rebuilds once its view is later than the epoch it fenced in.
    pub fn rejoin(&self) {
        let mut view = self.view.lock();
        let fenced_in = view.fenced.take();
        if fenced_in.is_some_and(|epoch| view.epoch > epoch) {
            view.phase = Self::entered(&view, &self.local);
        } else {
            view.phase = Phase::Behind;
        }
        drop(view);
        self.changed.notify(usize::MAX);
    }

    /// A host answered the rebuild of a later epoch than `epoch`: the node stops serving in
    /// `epoch` until it applied the later one.
    pub fn fall_behind(&self, epoch: u64) {
        let mut view = self.view.lock();
        if view.epoch == epoch && view.phase != Phase::Fenced {
            view.phase = Phase::Behind;
            Self::retire(&mut view);
            drop(view);
            self.changed.notify(usize::MAX);
        }
    }

    /// The phase a node enters in a new epoch.
    fn entered(view: &View<Id>, local: &NodeId) -> Phase {
        if view.fenced.is_some() {
            Phase::Fenced
        } else if view.members.iter().any(|member| member.id == *local) {
            Phase::Rebuilding { driven: false }
        } else {
            Phase::Outside
        }
    }

    fn retire(view: &mut View<Id>) {
        for (_, entry) in view.entries.drain() {
            entry.retire();
        }
    }

    /// The owner of `key` among `members`.
    fn owner_among(members: &[ClusterNode], key: u64) -> Option<&ClusterNode> {
        members.iter().max_by(|left, right| {
            rendezvous_score(left.id.as_str(), key)
                .cmp(&rendezvous_score(right.id.as_str(), key))
                // Ties are broken by the node id, so the answer does not depend on the order.
                .then_with(|| left.id.as_str().cmp(right.id.as_str()))
        })
    }

    /// The epoch of the view and the owner of `key` in it, for a caller. `None` while the
    /// view has no members.
    pub fn owner(&self, key: u64) -> Result<Option<(u64, ClusterNode)>, Phase> {
        let view = self.view.lock();
        if view.phase == Phase::Fenced {
            return Err(Phase::Fenced);
        }
        Ok(Self::owner_among(&view.members, key).map(|owner| (view.epoch, owner.clone())))
    }

    /// Whether `node` is a member of the epoch `epoch`; `None` once the view left it.
    pub fn is_member(&self, epoch: u64, node: &NodeId) -> Option<bool> {
        let view = self.view.lock();
        (view.epoch == epoch).then(|| view.members.iter().any(|member| member.id == *node))
    }

    /// What an owner request about the id of `key` from a sender in `sender_epoch` does.
    pub fn admit(&self, key: u64, sender_epoch: u64) -> Admission {
        let mut view = self.view.lock();
        match view.phase {
            Phase::Fenced => return Admission::Fenced,
            Phase::Unknown | Phase::Behind => return Admission::NotReady,
            Phase::Serving | Phase::Rebuilding { .. } | Phase::Outside => {}
        }
        if sender_epoch > view.epoch {
            return Admission::NotReady;
        }
        let owns =
            Self::owner_among(&view.members, key).is_some_and(|owner| owner.id == self.local);
        if !owns {
            return Admission::NotOwner(view.epoch);
        }
        match view.phase {
            Phase::Rebuilding { driven: false } => {
                view.phase = Phase::Rebuilding { driven: true };
                Admission::Drive(view.epoch, Arc::clone(&view.members))
            }
            Phase::Rebuilding { driven: true } => Admission::Wait(self.changed.listen()),
            _ => Admission::Serve(view.epoch),
        }
    }

    /// The entry of `id` while the node serves in `epoch`, created without an instance when
    /// there is none.
    pub fn entry(&self, id: &Id, epoch: u64) -> Option<Arc<OwnerEntry>> {
        let mut view = self.view.lock();
        if view.epoch != epoch || view.phase != Phase::Serving {
            return None;
        }
        Some(Arc::clone(
            view.entries
                .entry(id.clone())
                .or_insert_with(|| Arc::new(OwnerEntry::absent(epoch))),
        ))
    }

    /// Whether the node owns `key` in the epoch `epoch` of the view.
    pub fn owns(&self, key: u64, epoch: u64) -> bool {
        let view = self.view.lock();
        view.epoch == epoch
            && Self::owner_among(&view.members, key).is_some_and(|owner| owner.id == self.local)
    }

    /// The rebuild of `epoch` is done with `entries`: the node serves, unless the view moved
    /// on. Returns whether it serves.
    pub fn finish(&self, epoch: u64, entries: Vec<(Id, OwnerEntry)>) -> bool {
        let mut view = self.view.lock();
        if view.epoch != epoch || view.phase != (Phase::Rebuilding { driven: true }) {
            return false;
        }
        view.entries = entries
            .into_iter()
            .map(|(id, entry)| (id, Arc::new(entry)))
            .collect();
        view.phase = Phase::Serving;
        drop(view);
        self.changed.notify(usize::MAX);
        true
    }

    /// The caller that drove the rebuild of `epoch` gave up: the next caller drives it.
    pub fn abandon(&self, epoch: u64) {
        let mut view = self.view.lock();
        if view.epoch == epoch && view.phase == (Phase::Rebuilding { driven: true }) {
            view.phase = Phase::Rebuilding { driven: false };
            drop(view);
            self.changed.notify(usize::MAX);
        }
    }
}

use v_verified_core::directory::{DirectoryEffect, DirectoryEntry};

/// The latest instance of the id, as its host knows it.
// Four independent facts of the host about the instance; an enum of their combinations would
// only obscure the model and its proof.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpochInstance {
    /// Shard that hosts the instance.
    pub shard: u32,
    /// Generation of the instance.
    pub generation: u64,
    /// Whether the instance still exists.
    pub exists: bool,
    /// Whether an owner asked the instance to stop.
    pub stop_requested: bool,
    /// Whether the instance finished its activation.
    pub activated: bool,
    /// Whether the host reports to the owner of the current epoch: it answered the owner, or it
    /// created the instance for an activation of the current epoch. Until then what the host
    /// sends goes to an earlier owner, which no longer serves, and is lost.
    pub reported: bool,
}

/// The latest `Activate` an owner sent, with every copy of it on the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpochActivation {
    /// Host shard that is to create the instance.
    pub shard: u32,
    /// Generation of the instance.
    pub generation: u64,
    /// Epoch of the owner that sent it.
    pub epoch: u64,
    /// Whether a copy reached the host and created the instance. The host remembers the
    /// generation, so every later copy creates nothing.
    pub delivered: bool,
    /// Whether the host answered the owner of a later epoch than the sender's before a copy
    /// reached it. It refuses every copy from then on.
    pub fenced: bool,
}

/// An owner of an earlier epoch that still serves while the current owner rebuilds.
///
/// There is at most one: owners of epochs that never served executed nothing, so the lame duck
/// is the last owner that served.
///
/// It has not applied the current epoch yet. It steps its entry, sends
/// `Activate` tagged with its own epoch and stops, and hears `Activated` and `Released` from
/// hosts that have not answered the current owner. Once the current owner serves, every host
/// answered it and refuses whatever the earlier owner sends, so it is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LameDuck {
    /// The epoch the earlier owner serves in.
    pub epoch: u64,
    /// Its directory entry.
    pub entry: DirectoryEntry,
    /// Generation in the copies of `Activated` on their way to it.
    pub activated_in_flight: Option<u64>,
    /// Generation in the copies of `Released` on their way to it.
    pub released_in_flight: Option<u64>,
}

/// What can happen to membership, the owner, the hosts and the messages between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpochEvent {
    /// Consensus commits the next epoch with `owner` as the owner of the partition of the id;
    /// it may be the current owner. A serving owner keeps serving its entry as a lame duck until
    /// it applies the epoch; one that was still rebuilding never serves.
    Reassign {
        /// Owner node of the next epoch.
        owner: u32,
    },
    /// Consensus removes the node of `shard` and commits the next epoch with `owner` as the
    /// owner. The node is removed only after its lease expired: its instances are gone, what is
    /// in flight to it is lost, and it counts as having answered that it runs nothing.
    HostDown {
        /// Shard of the removed node.
        shard: u32,
        /// Owner node of the next epoch.
        owner: u32,
    },
    /// The host of `shard` answers the owner of the current epoch with what it runs of the id.
    /// From now on it reports to that owner and refuses activations of earlier epochs.
    HostReply {
        /// Shard of the answering host.
        shard: u32,
    },
    /// The owner finished rebuilding the entry from the answers and starts to serve.
    /// `next_generation` is the first generation it uses if it found no instance.
    RebuildDone {
        /// First generation of the owner when no instance is reported.
        next_generation: u64,
    },
    /// A caller asks the owner for the instance; a new one would go to `placement`.
    Request {
        /// Host shard for a new instance.
        placement: u32,
    },
    /// The balancer asks the owner to move the instance to `to`.
    Migrate {
        /// Host shard for the next instance.
        to: u32,
    },
    /// The owner is to stop the instance without a next one.
    Deactivate,
    /// A copy of the latest `Activate` reaches its host.
    DeliverActivation,
    /// The instance finished its activation. A host that reports to the serving owner sends
    /// `Activated` until the owner acknowledges it; to a rebuilding owner it adds it to its
    /// answer.
    HostActivated,
    /// A copy of `Activated` reaches the serving owner. More copies may follow.
    DeliverActivated,
    /// The serving owner acknowledged `Activated`; the copies on the network are lost.
    DropActivated,
    /// The instance ends, for any reason. A host that reports to the owner sends `Released`
    /// until the owner acknowledges it, once the owner serves.
    HostReleased,
    /// A copy of `Released` reaches the serving owner. More copies may follow.
    DeliverReleased,
    /// The serving owner acknowledged `Released`; the copies on the network are lost.
    DropReleased,
    /// A caller asks the lame duck for the instance; a new one would go to `placement`.
    LameRequest {
        /// Host shard for a new instance.
        placement: u32,
    },
    /// The balancer asks the lame duck to move the instance to `to`.
    LameMigrate {
        /// Host shard for the next instance.
        to: u32,
    },
    /// The lame duck is to stop the instance without a next one.
    LameDeactivate,
    /// A copy of `Activated` reaches the lame duck.
    LameDeliverActivated,
    /// A copy of `Released` reaches the lame duck.
    LameDeliverReleased,
    /// The lame duck applied the current epoch and stops serving.
    LameApplies,
}

/// Result of [`EpochSystem::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpochStep {
    /// The system after the event.
    pub system: EpochSystem,
    /// What the owner did; `None` for an event of membership, the hosts or the network only.
    pub effect: Option<DirectoryEffect>,
}

/// The membership epoch, the directory entry on its owner, the latest instance and activation,
/// and the copies of host messages on their way to the owner.
///
/// Every new epoch drops the entry and the host messages in flight: they were addressed to the
/// previous owner. Copies of messages about an earlier instance are left out, as in
/// [`crate::cluster::RemoteSystem`]. `doubled` records an instance created while another
/// existed, and `misrouted` a request, a wake-up or a stop sent to anything but the latest
/// instance: the two things that must never happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpochSystem {
    /// The current membership epoch.
    pub epoch: u64,
    /// Owner node of the partition of the id in the current epoch.
    pub owner: u32,
    /// Whether the owner rebuilt the entry and serves; it rebuilds from the start of an epoch.
    pub serving: bool,
    /// The directory entry on the owner; meaningful only while it serves.
    pub entry: DirectoryEntry,
    /// The latest instance.
    pub instance: Option<EpochInstance>,
    /// The latest `Activate` an owner sent.
    pub activation: Option<EpochActivation>,
    /// Generation in the copies of `Activated` on their way to the owner.
    pub activated_in_flight: Option<u64>,
    /// Generation in the copies of `Released` on their way to the owner.
    pub released_in_flight: Option<u64>,
    /// Whether an instance was ever created while another existed.
    pub doubled: bool,
    /// Whether a request, a wake-up or a stop ever went to anything but the latest instance.
    pub misrouted: bool,
    /// An owner of an earlier epoch that still serves, while the current owner rebuilds.
    pub lame: Option<LameDuck>,
}

use v_verified_core::directory::{DirectoryEffect, DirectoryEntry, HostedInstance};

/// The latest `Activate` the owner sent, with every copy of it on the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoteActivation {
    /// Host shard that is to create the instance.
    pub shard: u32,
    /// Generation of the instance.
    pub generation: u64,
    /// Whether a copy reached the host. The host remembers the generation, so every later
    /// copy finds it seen and creates nothing.
    pub delivered: bool,
}

/// What can happen to the owner, the hosts and the messages between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteEvent {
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
    /// The instance finished its activation, and its host sends `Activated` until the owner
    /// acknowledges it.
    HostActivated,
    /// A copy of `Activated` reaches the owner. More copies may follow.
    DeliverActivated,
    /// The host got the acknowledgement of `Activated` and sends no more copies; the copies
    /// on the network are lost.
    DropActivated,
    /// The instance ends, for any reason. Its host sends `Released` until the owner
    /// acknowledges it.
    HostReleased,
    /// A copy of `Released` reaches the owner. More copies may follow.
    DeliverReleased,
    /// The host got the acknowledgement of `Released` and sends no more copies; the copies on
    /// the network are lost.
    DropReleased,
}

/// Result of [`RemoteSystem::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoteStep {
    /// The system after the event.
    pub system: RemoteSystem,
    /// What the owner did; `None` for an event of the hosts or the network only.
    pub effect: Option<DirectoryEffect>,
}

/// The directory entry of an id on its owner node, the latest instance on its host node and
/// the copies of the messages between them.
///
/// Copies of a message about an earlier instance are left out: the generation they carry is
/// not the one of the entry, so the owner ignores them, and a host has seen the generation of
/// an earlier `Activate`. `doubled` records an instance created while another existed, and
/// `misrouted` a request, a wake-up or a stop sent to anything but the latest instance: the
/// two things that must never happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoteSystem {
    /// The directory entry on the owner node.
    pub entry: DirectoryEntry,
    /// The latest instance.
    pub instance: Option<HostedInstance>,
    /// The latest `Activate` the owner sent.
    pub activation: Option<RemoteActivation>,
    /// Generation in the copies of `Activated` on their way to the owner.
    pub activated_in_flight: Option<u64>,
    /// Generation in the copies of `Released` on their way to the owner.
    pub released_in_flight: Option<u64>,
    /// Whether an instance was ever created while another existed.
    pub doubled: bool,
    /// Whether a request, a wake-up or a stop ever went to anything but the latest instance.
    pub misrouted: bool,
}

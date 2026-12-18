use super::{DirectoryEffect, DirectoryEntry, DirectoryEvent};

/// The messages an instance has accepted and not yet handled, by sequence number of the
/// sender: `first` up to, without, `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mailbox {
    /// Sequence number of the oldest message in the mailbox.
    pub first: u64,
    /// Sequence number the next accepted message gets.
    pub end: u64,
}

impl Mailbox {
    /// Whether the mailbox holds no message.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.first == self.end
    }
}

/// The latest instance of the id with its mailbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MailboxInstance {
    /// Shard that hosts the instance.
    pub shard: u32,
    /// Generation of the instance.
    pub generation: u64,
    /// Whether the instance still exists.
    pub exists: bool,
    /// Whether the entry asked to stop it. A stopping instance accepts no new message and
    /// handles those it accepted before it ends.
    pub stopping: bool,
    /// The accepted messages.
    pub mailbox: Mailbox,
}

/// Where the message the sender is sending is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transit {
    /// At the sender: not asked for yet, or handed back to be sent again.
    AtSender,
    /// Parked at the entry until it routes it.
    Parked,
    /// On its way to the instance `generation` on `shard`.
    Routed {
        /// Shard the message goes to.
        shard: u32,
        /// Generation of the instance it goes to.
        generation: u64,
    },
}

/// What can happen to the sender, the entry, the instance and the messages between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryEvent {
    /// The sender asks the entry where to send its message; a new instance would go to
    /// `placement`.
    Send {
        /// Shard for a new instance.
        placement: u32,
    },
    /// The routed message reaches its shard.
    Arrive,
    /// The instance handles the oldest message of its mailbox.
    Handle,
    /// The balancer asks to move the instance to `to`.
    Migrate {
        /// Shard for the next instance.
        to: u32,
    },
    /// The instance is to stop without a next one.
    Deactivate,
    /// The instance finished its activation, and its host tells the entry.
    HostActivated,
    /// The instance ends once its mailbox is empty, asked to or not, and its host sends
    /// `Released` to the entry.
    HostReleased,
    /// The `Released` message reaches the entry.
    DeliverReleased,
}

/// A directory entry with its latest instance, its mailbox and one sender of messages.
///
/// The sender sends its messages in order, one after the other: the next message leaves only
/// once the instance accepted the previous one, and a message handed back is sent again before
/// any later one. Other senders do not change what happens to the messages of this one: they
/// only interleave their own messages with them. [`RoutingFaults`] and [`DeliveryFaults`]
/// record what must never happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeliverySystem {
    /// The directory entry.
    pub entry: DirectoryEntry,
    /// The latest instance.
    pub instance: Option<MailboxInstance>,
    /// Generation of the instance whose `Released` message is on its way.
    pub released_in_flight: Option<u64>,
    /// Sequence number of the message the sender is sending.
    pub next_to_send: u64,
    /// Where that message is.
    pub transit: Transit,
    /// Sequence number of the message the sender expects to be handled next.
    pub next_to_handle: u64,
    /// What went wrong in placing the instance and routing to it.
    pub routing: RoutingFaults,
    /// What went wrong with the messages.
    pub delivery: DeliveryFaults,
}

/// What must never happen to the instance and the routing to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoutingFaults {
    /// Whether an activation ever started while an instance existed.
    pub doubled: bool,
    /// Whether a message or a stop ever went to anything but the tracked instance.
    pub misrouted: bool,
}

/// What must never happen to the messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeliveryFaults {
    /// Whether accepted messages were ever left unhandled for a new instance.
    pub lost: bool,
    /// Whether a message was ever handled out of order.
    pub out_of_order: bool,
}

/// Result of [`DeliverySystem::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeliveryStep {
    /// The system after the event.
    pub system: DeliverySystem,
    /// What the entry did; `None` for an event without the entry.
    pub effect: Option<DirectoryEffect>,
}

impl DeliverySystem {
    /// Creates an entry without an instance and a sender about to send its first message.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entry: DirectoryEntry::new(),
            instance: None,
            released_in_flight: None,
            next_to_send: 0,
            transit: Transit::AtSender,
            next_to_handle: 0,
            routing: RoutingFaults {
                doubled: false,
                misrouted: false,
            },
            delivery: DeliveryFaults {
                lost: false,
                out_of_order: false,
            },
        }
    }

    /// Whether an instance exists.
    #[must_use]
    pub const fn instance_exists(&self) -> bool {
        match self.instance {
            None => false,
            Some(instance) => instance.exists,
        }
    }

    const fn targets_instance(&self, shard: u32, generation: u64) -> bool {
        match self.instance {
            None => false,
            Some(instance) => instance.shard == shard && instance.generation == generation,
        }
    }

    const fn with_instance(self, instance: Option<MailboxInstance>) -> Self {
        Self { instance, ..self }
    }

    const fn with_transit(self, transit: Transit) -> Self {
        Self { transit, ..self }
    }

    /// A parked message goes to the instance `generation` on `shard`.
    const fn wake(self, shard: u32, generation: u64) -> Self {
        let transit = match self.transit {
            Transit::Parked => Transit::Routed { shard, generation },
            other => other,
        };
        Self {
            transit,
            routing: RoutingFaults {
                doubled: self.routing.doubled,
                misrouted: self.routing.misrouted || !self.targets_instance(shard, generation),
            },
            ..self
        }
    }

    /// A parked message goes back to the sender, to be sent again.
    const fn hand_back(self) -> Self {
        let transit = match self.transit {
            Transit::Parked => Transit::AtSender,
            other => other,
        };
        Self { transit, ..self }
    }

    /// Executes `effect` the way the owner, the hosts and the sender do.
    const fn execute(self, entry: DirectoryEntry, effect: DirectoryEffect) -> Self {
        let system = Self { entry, ..self };
        match effect {
            DirectoryEffect::Activate { shard, generation } => Self {
                instance: Some(MailboxInstance {
                    shard,
                    generation,
                    exists: true,
                    stopping: false,
                    mailbox: Mailbox {
                        first: system.next_to_send,
                        end: system.next_to_send,
                    },
                }),
                routing: RoutingFaults {
                    doubled: system.routing.doubled || system.instance_exists(),
                    misrouted: system.routing.misrouted,
                },
                delivery: DeliveryFaults {
                    lost: system.delivery.lost || system.next_to_handle != system.next_to_send,
                    out_of_order: system.delivery.out_of_order,
                },
                ..system
            },
            DirectoryEffect::Route { shard, generation }
            | DirectoryEffect::WakeWaiters { shard, generation } => system.wake(shard, generation),
            DirectoryEffect::Stop { shard, generation } => {
                let targets = system.targets_instance(shard, generation);
                let instance = match system.instance {
                    Some(instance) if targets => Some(MailboxInstance {
                        stopping: true,
                        ..instance
                    }),
                    other => other,
                };
                Self {
                    instance,
                    routing: RoutingFaults {
                        doubled: system.routing.doubled,
                        misrouted: system.routing.misrouted || !targets,
                    },
                    ..system
                }
            }
            DirectoryEffect::FailWaiters | DirectoryEffect::RetryWaiters => system.hand_back(),
            DirectoryEffect::None | DirectoryEffect::Wait => system,
        }
    }

    /// Steps the entry with `event` and executes what it decides.
    const fn deliver(self, event: DirectoryEvent) -> DeliveryStep {
        let step = self.entry.step(event);
        DeliveryStep {
            system: self.execute(step.entry, step.effect),
            effect: Some(step.effect),
        }
    }

    const fn without_effect(self) -> DeliveryStep {
        DeliveryStep {
            system: self,
            effect: None,
        }
    }

    /// The sender asks the entry for its message; the entry routes it or parks it.
    const fn send(self, placement: u32) -> DeliveryStep {
        match self.transit {
            Transit::AtSender => self
                .with_transit(Transit::Parked)
                .deliver(DirectoryEvent::Request { placement }),
            Transit::Parked
            | Transit::Routed {
                shard: _,
                generation: _,
            } => self.without_effect(),
        }
    }

    /// The routed message reaches its shard. An instance that exists and is not stopping
    /// accepts it, and the sender moves on to its next message; otherwise it goes back to the
    /// sender.
    const fn arrive(self) -> DeliveryStep {
        match self.transit {
            Transit::Routed { shard, generation } => match self.instance {
                Some(instance)
                    if instance.exists
                        && !instance.stopping
                        && instance.shard == shard
                        && instance.generation == generation =>
                {
                    let accepted = MailboxInstance {
                        mailbox: Mailbox {
                            first: instance.mailbox.first,
                            end: self.next_to_send.wrapping_add(1),
                        },
                        ..instance
                    };
                    Self {
                        next_to_send: self.next_to_send.wrapping_add(1),
                        delivery: DeliveryFaults {
                            lost: self.delivery.lost || instance.mailbox.end != self.next_to_send,
                            out_of_order: self.delivery.out_of_order,
                        },
                        ..self.with_instance(Some(accepted))
                    }
                    .with_transit(Transit::AtSender)
                    .without_effect()
                }
                _ => self.with_transit(Transit::AtSender).without_effect(),
            },
            Transit::AtSender | Transit::Parked => self.without_effect(),
        }
    }

    /// The instance handles the oldest message it accepted.
    const fn handle(self) -> DeliveryStep {
        match self.instance {
            Some(instance) if instance.exists && !instance.mailbox.is_empty() => {
                let handled = MailboxInstance {
                    mailbox: Mailbox {
                        first: instance.mailbox.first.wrapping_add(1),
                        end: instance.mailbox.end,
                    },
                    ..instance
                };
                Self {
                    next_to_handle: self.next_to_handle.wrapping_add(1),
                    delivery: DeliveryFaults {
                        lost: self.delivery.lost,
                        out_of_order: self.delivery.out_of_order
                            || instance.mailbox.first != self.next_to_handle,
                    },
                    ..self.with_instance(Some(handled))
                }
                .without_effect()
            }
            _ => self.without_effect(),
        }
    }

    /// The host reports a finished activation, of an instance that exists.
    const fn host_activated(self) -> DeliveryStep {
        match self.instance {
            Some(instance) if instance.exists => self.deliver(DirectoryEvent::Activated {
                generation: instance.generation,
            }),
            _ => self.without_effect(),
        }
    }

    /// The instance ends once it handled every message it accepted.
    const fn host_released(self) -> DeliveryStep {
        match self.instance {
            Some(instance) if instance.exists && instance.mailbox.is_empty() => Self {
                released_in_flight: Some(instance.generation),
                ..self.with_instance(Some(MailboxInstance {
                    exists: false,
                    ..instance
                }))
            }
            .without_effect(),
            _ => self.without_effect(),
        }
    }

    /// The `Released` message reaches the entry.
    const fn deliver_released(self) -> DeliveryStep {
        match self.released_in_flight {
            Some(generation) => Self {
                released_in_flight: None,
                ..self
            }
            .deliver(DirectoryEvent::Released { generation }),
            None => self.without_effect(),
        }
    }

    /// Executes one transition of the system.
    #[must_use]
    pub const fn step(self, event: DeliveryEvent) -> DeliveryStep {
        match event {
            DeliveryEvent::Send { placement } => self.send(placement),
            DeliveryEvent::Arrive => self.arrive(),
            DeliveryEvent::Handle => self.handle(),
            DeliveryEvent::Migrate { to } => self.deliver(DirectoryEvent::Migrate { to }),
            DeliveryEvent::Deactivate => self.deliver(DirectoryEvent::Deactivate),
            DeliveryEvent::HostActivated => self.host_activated(),
            DeliveryEvent::HostReleased => self.host_released(),
            DeliveryEvent::DeliverReleased => self.deliver_released(),
        }
    }
}

impl Default for DeliverySystem {
    fn default() -> Self {
        Self::new()
    }
}

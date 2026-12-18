use super::{
    DeliveryFaults, DirectoryEffect, DirectoryEntry, DirectoryEvent, Mailbox, MailboxInstance,
    RoutingFaults,
};

/// How many messages wait where, over all senders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InFlight {
    /// At their senders: not sent yet, or handed back to be sent again.
    pub at_senders: u64,
    /// Parked at the entry until it routes them.
    pub parked: u64,
    /// On their way to the instance the entry tracks.
    pub routed: u64,
    /// On their way to an instance the entry no longer tracks.
    pub stale: u64,
}

/// What can happen to the senders, the entry, the instance and the messages between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedEvent {
    /// A sender has a new message.
    Produce,
    /// A sender asks the entry where to send one of its messages; a new instance would go to
    /// `placement`.
    Send {
        /// Shard for a new instance.
        placement: u32,
    },
    /// A message routed to the tracked instance reaches its shard.
    Arrive,
    /// A message routed to an instance the entry no longer tracks reaches its shard.
    ArriveStale,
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
    /// The instance ends once its mailbox is empty, and its host sends `Released`.
    HostReleased,
    /// The `Released` message reaches the entry.
    DeliverReleased,
}

/// One virtual mailbox for any number of senders: the directory entry of an id, its latest
/// instance with the mailbox, and every message on its way, from any sender, in any order.
///
/// The mailbox gives every message it accepts the next ticket, `accepted`, and the instance
/// handles the message with ticket `handled` next. Two flags of [`DeliveryFaults`] record
/// what must never happen: `lost`, a new instance started while accepted messages were not
/// handled, or a ticket skipped; `out_of_order`, a message handled out of the order the
/// mailbox accepted it in. So the messages are handled exactly in the order they were
/// accepted, whichever sender sent them and whatever instance accepted them: a message whose
/// acceptance was over before another was sent is handled first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SharedMailboxSystem {
    /// The directory entry.
    pub entry: DirectoryEntry,
    /// The latest instance.
    pub instance: Option<MailboxInstance>,
    /// Generation of the instance whose `Released` message is on its way.
    pub released_in_flight: Option<u64>,
    /// Ticket of the next message the mailbox accepts.
    pub accepted: u64,
    /// Ticket of the next message to handle.
    pub handled: u64,
    /// Where the messages not accepted yet are.
    pub in_flight: InFlight,
    /// What went wrong in placing the instance and routing to it.
    pub routing: RoutingFaults,
    /// What went wrong with the messages.
    pub delivery: DeliveryFaults,
}

/// Result of [`SharedMailboxSystem::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SharedStep {
    /// The system after the event.
    pub system: SharedMailboxSystem,
    /// What the entry did; `None` for an event without the entry.
    pub effect: Option<DirectoryEffect>,
}

impl SharedMailboxSystem {
    /// Creates an entry without an instance and without messages.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entry: DirectoryEntry::new(),
            instance: None,
            released_in_flight: None,
            accepted: 0,
            handled: 0,
            in_flight: InFlight {
                at_senders: 0,
                parked: 0,
                routed: 0,
                stale: 0,
            },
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

    const fn with_in_flight(self, in_flight: InFlight) -> Self {
        Self { in_flight, ..self }
    }

    const fn misrouted_unless(self, shard: u32, generation: u64) -> RoutingFaults {
        RoutingFaults {
            doubled: self.routing.doubled,
            misrouted: self.routing.misrouted || !self.targets_instance(shard, generation),
        }
    }

    /// Executes `effect` the way the owner, the hosts and the senders do. `asking` is whether
    /// one parked message asked the entry; a route sends that one on.
    const fn execute(self, entry: DirectoryEntry, effect: DirectoryEffect, asking: bool) -> Self {
        let system = Self { entry, ..self };
        let f = system.in_flight;
        match effect {
            DirectoryEffect::Activate { shard, generation } => Self {
                instance: Some(MailboxInstance {
                    shard,
                    generation,
                    exists: true,
                    stopping: false,
                    mailbox: Mailbox {
                        first: system.accepted,
                        end: system.accepted,
                    },
                }),
                // Messages on their way to the old instance stay meant for it.
                in_flight: InFlight {
                    at_senders: f.at_senders,
                    parked: f.parked,
                    routed: 0,
                    stale: f.stale.wrapping_add(f.routed),
                },
                routing: RoutingFaults {
                    doubled: system.routing.doubled || system.instance_exists(),
                    misrouted: system.routing.misrouted,
                },
                delivery: DeliveryFaults {
                    lost: system.delivery.lost || system.handled != system.accepted,
                    out_of_order: system.delivery.out_of_order,
                },
                ..system
            },
            DirectoryEffect::Route { shard, generation } => {
                let in_flight = if asking && f.parked != 0 {
                    InFlight {
                        at_senders: f.at_senders,
                        parked: f.parked.wrapping_sub(1),
                        routed: f.routed.wrapping_add(1),
                        stale: f.stale,
                    }
                } else {
                    f
                };
                Self {
                    in_flight,
                    routing: system.misrouted_unless(shard, generation),
                    ..system
                }
            }
            DirectoryEffect::WakeWaiters { shard, generation } => Self {
                in_flight: InFlight {
                    at_senders: f.at_senders,
                    parked: 0,
                    routed: f.routed.wrapping_add(f.parked),
                    stale: f.stale,
                },
                routing: system.misrouted_unless(shard, generation),
                ..system
            },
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
                    routing: system.misrouted_unless(shard, generation),
                    ..system
                }
            }
            DirectoryEffect::FailWaiters | DirectoryEffect::RetryWaiters => {
                system.with_in_flight(InFlight {
                    at_senders: f.at_senders.wrapping_add(f.parked),
                    parked: 0,
                    routed: f.routed,
                    stale: f.stale,
                })
            }
            DirectoryEffect::None | DirectoryEffect::Wait => system,
        }
    }

    const fn deliver(self, event: DirectoryEvent, asking: bool) -> SharedStep {
        let step = self.entry.step(event);
        SharedStep {
            system: self.execute(step.entry, step.effect, asking),
            effect: Some(step.effect),
        }
    }

    const fn without_effect(self) -> SharedStep {
        SharedStep {
            system: self,
            effect: None,
        }
    }

    /// A message goes back to its sender, to be sent again.
    const fn bounce(self, in_flight: InFlight) -> SharedStep {
        self.with_in_flight(InFlight {
            at_senders: in_flight.at_senders.wrapping_add(1),
            ..in_flight
        })
        .without_effect()
    }

    /// A sender asks the entry for one of its messages, which waits parked until routed.
    const fn send(self, placement: u32) -> SharedStep {
        let f = self.in_flight;
        if f.at_senders == 0 {
            return self.without_effect();
        }
        self.with_in_flight(InFlight {
            at_senders: f.at_senders.wrapping_sub(1),
            parked: f.parked.wrapping_add(1),
            routed: f.routed,
            stale: f.stale,
        })
        .deliver(DirectoryEvent::Request { placement }, true)
    }

    /// A message routed to the tracked instance arrives. An instance that exists and is not
    /// stopping accepts it with the next ticket; otherwise it goes back to its sender.
    const fn arrive(self) -> SharedStep {
        let f = self.in_flight;
        if f.routed == 0 {
            return self.without_effect();
        }
        let in_flight = InFlight {
            at_senders: f.at_senders,
            parked: f.parked,
            routed: f.routed.wrapping_sub(1),
            stale: f.stale,
        };
        match self.instance {
            Some(instance) if instance.exists && !instance.stopping => {
                let accepted = MailboxInstance {
                    mailbox: Mailbox {
                        first: instance.mailbox.first,
                        end: self.accepted.wrapping_add(1),
                    },
                    ..instance
                };
                Self {
                    instance: Some(accepted),
                    accepted: self.accepted.wrapping_add(1),
                    in_flight,
                    delivery: DeliveryFaults {
                        lost: self.delivery.lost || instance.mailbox.end != self.accepted,
                        out_of_order: self.delivery.out_of_order,
                    },
                    ..self
                }
                .without_effect()
            }
            _ => self.bounce(in_flight),
        }
    }

    /// A message routed to an instance the entry no longer tracks arrives: that instance is
    /// stopping or gone, so it goes back to its sender.
    const fn arrive_stale(self) -> SharedStep {
        let f = self.in_flight;
        if f.stale == 0 {
            return self.without_effect();
        }
        self.bounce(InFlight {
            at_senders: f.at_senders,
            parked: f.parked,
            routed: f.routed,
            stale: f.stale.wrapping_sub(1),
        })
    }

    /// The instance handles the oldest message it accepted.
    const fn handle(self) -> SharedStep {
        match self.instance {
            Some(instance) if instance.exists && !instance.mailbox.is_empty() => Self {
                instance: Some(MailboxInstance {
                    mailbox: Mailbox {
                        first: instance.mailbox.first.wrapping_add(1),
                        end: instance.mailbox.end,
                    },
                    ..instance
                }),
                handled: self.handled.wrapping_add(1),
                delivery: DeliveryFaults {
                    lost: self.delivery.lost,
                    out_of_order: self.delivery.out_of_order
                        || instance.mailbox.first != self.handled,
                },
                ..self
            }
            .without_effect(),
            _ => self.without_effect(),
        }
    }

    /// The host reports a finished activation, of an instance that exists.
    const fn host_activated(self) -> SharedStep {
        match self.instance {
            Some(instance) if instance.exists => self.deliver(
                DirectoryEvent::Activated {
                    generation: instance.generation,
                },
                false,
            ),
            _ => self.without_effect(),
        }
    }

    /// The instance ends once it handled every message it accepted.
    const fn host_released(self) -> SharedStep {
        match self.instance {
            Some(instance) if instance.exists && instance.mailbox.is_empty() => Self {
                instance: Some(MailboxInstance {
                    exists: false,
                    ..instance
                }),
                released_in_flight: Some(instance.generation),
                ..self
            }
            .without_effect(),
            _ => self.without_effect(),
        }
    }

    /// The `Released` message reaches the entry.
    const fn deliver_released(self) -> SharedStep {
        match self.released_in_flight {
            Some(generation) => Self {
                released_in_flight: None,
                ..self
            }
            .deliver(DirectoryEvent::Released { generation }, false),
            None => self.without_effect(),
        }
    }

    /// Executes one transition of the system.
    #[must_use]
    pub const fn step(self, event: SharedEvent) -> SharedStep {
        match event {
            SharedEvent::Produce => {
                let f = self.in_flight;
                self.with_in_flight(InFlight {
                    at_senders: f.at_senders.wrapping_add(1),
                    ..f
                })
                .without_effect()
            }
            SharedEvent::Send { placement } => self.send(placement),
            SharedEvent::Arrive => self.arrive(),
            SharedEvent::ArriveStale => self.arrive_stale(),
            SharedEvent::Handle => self.handle(),
            SharedEvent::Migrate { to } => self.deliver(DirectoryEvent::Migrate { to }, false),
            SharedEvent::Deactivate => self.deliver(DirectoryEvent::Deactivate, false),
            SharedEvent::HostActivated => self.host_activated(),
            SharedEvent::HostReleased => self.host_released(),
            SharedEvent::DeliverReleased => self.deliver_released(),
        }
    }
}

impl Default for SharedMailboxSystem {
    fn default() -> Self {
        Self::new()
    }
}

use crate::{context::WeakActorContext, mailbox::MailboxRx, virtual_actor::VirtualActor};

use super::{Actor, ActorFactory};

/// Type alias to get [`VirtualActor`] type from the [`Actor`] type
pub type ActorVirtualRef< LA> = <LA as Actor>::VirtualActor;

/// Type alias for [`WeakActorContext`] for [`VirtualActor`] type from the [`Actor`] type
pub type LocalWeakActorContext< LA> = WeakActorContext< ActorVirtualRef< LA>>;

/// Type alias for [`MailboxRx`] for [`VirtualActor`] type from the [`Actor`] type
pub type LocalActorMailboxRx< LA> = MailboxRx< ActorVirtualRef< LA>>;

/// Type alias to get [`Envelope`] type for the [`VirtualActor`] type from the [`Actor`] type
pub type ActorEnvelope< LA> = <<LA as Actor>::VirtualActor as VirtualActor>::Envelope;

/// Type alias to get [`ActorId`] type for the [`VirtualActor`] type from the [`Actor`] type
pub type ActorId< LA> = <<LA as Actor>::VirtualActor as VirtualActor>::Id;

/// Type alias to get [`Actor`] type from the [`ActorFactory`] type
pub type FactoryActor< F> = <F as ActorFactory>::Actor;

/// Type alias to get [`VirtualActor`] from the [`ActorFactory`] type
pub type FactoryVirtualActor< F> = <FactoryActor< F> as Actor>::VirtualActor;

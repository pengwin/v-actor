use crate::{
    mailbox::{MailboxRx, MailboxTx},
    virtual_actor::VirtualActor,
};

use super::Actor;

/// Type alias to get [`VirtualActor`] type from the [`Actor`] type
pub type ActorVirtualRef<R, LA> = <LA as Actor<R>>::VirtualActor;

/// Type alias for [`MailboxTx`] for [`VirtualActor`] type from the [`Actor`] type
pub type ActorMailboxTx<R, LA> = MailboxTx<R, ActorVirtualRef<R, LA>>;

/// Type alias for [`MailboxRx`] for [`VirtualActor`] type from the [`Actor`] type
pub type LocalActorMailboxRx<R, LA> = MailboxRx<R, ActorVirtualRef<R, LA>>;

/// Type alias to get [`Envelope`] type for the [`VirtualActor`] type from the [`Actor`] type
pub type LocalActorEnvelope<R, LA> = <<LA as Actor<R>>::VirtualActor as VirtualActor>::Envelope<R>;

/// Type alias to get [`ActorId`] type for the [`VirtualActor`] type from the [`Actor`] type
pub type LocalActorId<R, LA> = <<LA as Actor<R>>::VirtualActor as VirtualActor>::Id;

/// Type alias to get [`ActorFactory`] type for the [`Actor`] type
pub type LocalActorFactoryType<R, LA> = <LA as Actor<R>>::Factory;

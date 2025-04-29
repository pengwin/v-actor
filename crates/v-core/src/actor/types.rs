use crate::{context::WeakActorContext, mailbox::MailboxRx, virtual_actor::VirtualActor};

use super::{Actor, ActorFactory};

/// Type alias to get [`VirtualActor`] type from the [`Actor`] type
pub type ActorVirtualRef<R, LA> = <LA as Actor<R>>::VirtualActor;

/// Type alias for [`WeakActorContext`] for [`VirtualActor`] type from the [`Actor`] type
pub type LocalWeakActorContext<R, LA> = WeakActorContext<R, ActorVirtualRef<R, LA>>;

/// Type alias for [`MailboxRx`] for [`VirtualActor`] type from the [`Actor`] type
pub type LocalActorMailboxRx<R, LA> = MailboxRx<R, ActorVirtualRef<R, LA>>;

/// Type alias to get [`Envelope`] type for the [`VirtualActor`] type from the [`Actor`] type
pub type ActorEnvelope<R, LA> = <<LA as Actor<R>>::VirtualActor as VirtualActor>::Envelope<R>;

/// Type alias to get [`ActorId`] type for the [`VirtualActor`] type from the [`Actor`] type
pub type ActorId<R, LA> = <<LA as Actor<R>>::VirtualActor as VirtualActor>::Id;

/// Type alias to get [`Actor`] type from the [`ActorFactory`] type
pub type FactoryActor<R, F> = <F as ActorFactory<R>>::Actor;

/// Type alias to get [`VirtualActor`] from the [`ActorFactory`] type
pub type FactoryVirtualActor<R, F> = <FactoryActor<R, F> as Actor<R>>::VirtualActor;

//! Stateful test actor and its factory.

mod actor;
mod factory;
mod messages;
mod virtual_actor;

pub use messages::*;

pub use actor::TestActor;
pub use factory::TestActorFactory;
pub use virtual_actor::TestVirtualActor;

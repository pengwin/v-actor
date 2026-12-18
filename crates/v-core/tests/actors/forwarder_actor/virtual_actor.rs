use v_actor_derive::VirtualActor;

use super::messages::ForwardMessage;

#[derive(VirtualActor)]
#[v_core]
#[message(ForwardMessage)]
#[id(u8)]
pub struct ForwarderVirtualActor;

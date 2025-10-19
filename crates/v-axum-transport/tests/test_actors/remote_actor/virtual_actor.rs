use v_actor_derive::VirtualActor;

use super::messages::{CalculateMessage, SetStateMessage};

#[derive(VirtualActor)]
#[id(u8)]
#[v_core]
#[remote_message(CalculateMessage)]
#[remote_message(SetStateMessage)]
pub struct RemoteVirtualActor;

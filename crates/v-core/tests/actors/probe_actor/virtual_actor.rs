use v_actor_derive::VirtualActor;

use super::messages::{InstanceNumberMessage, StopAndHoldMessage};

#[derive(VirtualActor)]
#[v_core]
#[message(InstanceNumberMessage)]
#[message(StopAndHoldMessage)]
#[id(u8)]
pub struct ProbeVirtualActor;

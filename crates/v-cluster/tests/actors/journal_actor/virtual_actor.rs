use v_actor_derive::VirtualActor;

use super::messages::{AppendMessage, ThreadNameMessage};

#[derive(VirtualActor)]
#[v_core]
#[message(AppendMessage)]
#[message(ThreadNameMessage)]
#[id(u8)]
pub struct JournalVirtualActor;

use v_actor_derive::VirtualActor;

use super::messages::{AppendMessage, ThreadNameMessage};

#[derive(VirtualActor)]
#[v_core]
#[remote_message(AppendMessage)]
#[remote_message(ThreadNameMessage)]
#[id(u8)]
pub struct JournalVirtualActor;

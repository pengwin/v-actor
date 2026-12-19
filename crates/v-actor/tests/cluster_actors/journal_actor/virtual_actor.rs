use v_actor::prelude::VirtualActor;

use super::messages::{AppendMessage, ThreadNameMessage};

#[derive(VirtualActor)]
#[remote_message(AppendMessage)]
#[remote_message(ThreadNameMessage)]
#[id(u8)]
pub struct JournalVirtualActor;

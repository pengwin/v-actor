use parking_lot::Mutex;

use crate::{mailbox::MailboxRx, virtual_actor::VirtualActor};

/// Thread-safe container for taking the mailbox receiver
pub struct RxTakeContainer<A: VirtualActor> {
    mailbox_rx: Mutex<Option<MailboxRx<A>>>,
}

impl<A: VirtualActor> RxTakeContainer<A> {
    pub fn new(mailbox_rx: MailboxRx<A>) -> Self {
        Self {
            mailbox_rx: Mutex::new(Some(mailbox_rx)),
        }
    }

    pub fn take(&self) -> Option<MailboxRx<A>> {
        self.mailbox_rx.lock().take()
    }
}

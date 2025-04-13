use v_core::message::Message;

/// Message to garbage collect actors.
pub struct GcActorsMessage;

impl Message for GcActorsMessage {
    type Result = ();

    fn name() -> v_core::message::MessageName {
        stringify!(GcActorsMessage)
    }
}

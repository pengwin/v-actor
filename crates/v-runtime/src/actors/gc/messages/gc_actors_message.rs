use v_core::message::{Message, MessageName, name_literal};

/// Message to garbage collect actors.
pub struct GcActorsMessage {
    /// Start next garbage collection.
    pub start_gc: bool,
}

impl Message for GcActorsMessage {
    type Result = ();

    fn name() -> MessageName {
        static MESSAGE_NAME: MessageName = name_literal!(stringify!(GcActorsMessage));
        MESSAGE_NAME.clone()
    }
}

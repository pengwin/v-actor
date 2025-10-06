//! Virtual actor runtime

#![allow(clippy::multiple_crate_versions)]

// re-export
pub use v_core::*;
pub use v_runtime as runtime;

/// Async runtime
pub mod async_runtime {
    pub use v_async_runtime::AsyncRuntime;
    pub use v_core::DefaultRuntime;
}

/// Actor transport
pub mod transport {
    pub use v_core::transport::*;

    /// Client transports
    pub mod clients {
        pub use v_axum_transport::client as axum_client;
        pub use v_reqwest_transport::client as reqwest_client;
    }

    /// Server transports
    pub mod servers {
        pub use v_axum_transport::server as axum_server;
    }
}

/// Prelude
pub mod prelude {
    // async runtime
    pub use v_async_runtime::AsyncRuntime;
    pub use v_core::DefaultRuntime;

    // derive marco
    pub use v_actor_derive::Actor;
    pub use v_actor_derive::Message;
    pub use v_actor_derive::VirtualActor;

    // virtual actor
    pub use v_core::virtual_actor::ActorName;
    pub use v_core::virtual_actor::VirtualActor;
    pub use v_core::virtual_actor::name_literal as actor_name_literal;

    // actor
    pub use v_core::actor::Actor;
    pub use v_core::actor::ActorFactory;
    pub use v_core::actor::ActorId;
    pub use v_core::actor::ActorWithId;

    // actor message
    pub use v_core::message::DefaultEnvelope;
    pub use v_core::message::EnvelopeTuple;
    pub use v_core::message::HandleBy;
    pub use v_core::message::Message;
    pub use v_core::message::MessageEnvelope;
    pub use v_core::message::MessageHandler;
    pub use v_core::message::MessageName;
    pub use v_core::message::Responder;
    pub use v_core::message::name_literal as message_name_literal;

    // actor context
    pub use v_core::context::ActorContext;
    pub use v_core::context::ActorExecutionContext;
    pub use v_core::context::MessageContext;
    pub use v_core::context::RequestContext;

    // transport
    pub use v_core::transport::RemoteActorAddr;
    pub use v_core::transport::TransportRegistry;

    // runtime
    pub use v_runtime::VRuntimeBuilder;

    /// Actor errors
    pub mod errors {
        pub use v_core::actor::ActorFactoryError;
        pub use v_core::message::MessageProcessingError;
        pub use v_core::virtual_actor::ActorAddressError;
    }
}

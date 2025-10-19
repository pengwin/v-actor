//! `v-core`: Core primitives for the `v-actor` framework
//!
//! This crate provides the fundamental abstractions and utilities used by the `v-actor` ecosystem.
//! It is not intended to be used directly by end-users and re-exported by `v-actor` crate.

// Allow lints
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::missing_const_for_fn)]
#![allow(clippy::future_not_send)]

/// Prelude
pub mod prelude {
    // async runtime
    pub use super::DefaultRuntime;

    // virtual actor
    pub use super::virtual_actor::ActorName;
    pub use super::virtual_actor::VirtualActor;
    pub use super::virtual_actor::name_literal as actor_name_literal;

    // actor
    pub use super::actor::Actor;
    pub use super::actor::ActorFactory;
    pub use super::actor::ActorId;
    pub use super::actor::ActorWithId;

    // actor message
    pub use super::message::DefaultEnvelope;
    pub use super::message::EnvelopeTuple;
    pub use super::message::HandleBy;
    pub use super::message::Message;
    pub use super::message::MessageEnvelope;
    pub use super::message::MessageHandler;
    pub use super::message::MessageName;
    pub use super::message::Responder;
    pub use super::message::name_literal as message_name_literal;

    // actor context
    pub use super::context::ActorContext;
    pub use super::context::MessageContext;
    pub use super::context::RequestContext;

    // transport
    pub use super::transport::RemoteActorAddr;
    pub use super::transport::TransportEndpoint;
    pub use super::transport::TransportRegistry;

    // runtime
    pub use super::runtime::RuntimeRef;

    /// Actor errors
    pub mod errors {
        pub use super::super::actor::ActorFactoryError;
        pub use super::super::message::MessageProcessingError;
        pub use super::super::virtual_actor::ActorAddressError;
    }
}

// Re-exported modules
pub mod actor;
pub mod address;
pub mod context;
pub mod executor;
pub mod mailbox;
pub mod message;
pub mod placement;
pub mod registry;
pub mod runtime;
pub mod transport;
pub mod utils;
pub mod virtual_actor;

// Internal modules
mod actor_task;

/// Default async runtime
pub type DefaultRuntime = v_tokio_runtime::TokioRuntime;

// Re-export modules

/// Version of the crate
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

//! Virtual actor runtime

// re-export
pub use v_cluster as cluster;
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
        pub use v_reqwest_transport::cluster as reqwest_cluster;
    }

    /// Binary TCP transport between cluster nodes
    pub mod tcp {
        pub use v_tcp_transport::*;
    }

    /// Server transports
    pub mod servers {
        pub use v_axum_transport::cluster as axum_cluster;
        pub use v_axum_transport::server as axum_server;
    }
}

/// Prelude
pub mod prelude {

    // re-export core prelude
    pub use v_core::prelude::*;

    // async runtime
    pub use v_async_runtime::AsyncRuntime;

    // derive marco
    pub use v_actor_derive::Actor;
    pub use v_actor_derive::Message;
    pub use v_actor_derive::VirtualActor;

    // runtime
    pub use v_runtime::VRuntimeBuilder;
}

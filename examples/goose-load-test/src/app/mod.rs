//! Application entry: load test scenarios and the messages they send.

mod messaging;
mod run;
mod scenarios;

pub use messaging::{dispatch_message, send_message};
pub use run::run;
pub use scenarios::{
    dispatch_same_actor_scenario, send_actor_activation_scenario, send_same_actor_scenario,
};

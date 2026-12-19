//! The state machine of membership: the members, the voters, the learners and the epoch.

mod machine;
mod state;
#[cfg(test)]
mod state_tests;

pub use machine::MembershipStateMachine;
pub use state::MembershipState;

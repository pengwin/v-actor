//! Orchestrator actor that distributes spawns between executors.

mod actor;
mod factory;

pub use factory::RoundRobbinOrchestratorFactory;

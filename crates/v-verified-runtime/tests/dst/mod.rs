//! Simulation model of the actor slots and the two drivers that exercise it.

mod model;
mod ops;
mod seeded;

pub use model::*;
pub use ops::SimOp;
pub use seeded::SeededSimulation;

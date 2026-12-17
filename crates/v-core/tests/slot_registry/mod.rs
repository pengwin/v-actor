//! Harness that drives the real `SlotRegistry` with scripted instances.

mod fake;
mod ops;
mod world;

pub use ops::RegistryOp;
pub use world::World;

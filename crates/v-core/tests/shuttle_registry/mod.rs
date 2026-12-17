//! Harness that runs the real `SlotRegistry` on primitives the shuttle scheduler controls.

mod backend;
mod instance;
mod race;

pub use race::{Activator, Race};

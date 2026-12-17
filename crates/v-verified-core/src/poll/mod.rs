//! Polling budget state machine that bounds wait loops.

mod budget;
#[cfg(test)]
mod budget_tests;

pub use budget::*;

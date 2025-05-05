//! Abstractions and structures for actor placement strategy.

mod strategy_trait;
mod local_only_strategy;

pub use strategy_trait::ActorPlacementStrategy;
pub use local_only_strategy::LocalOnlyPlacementStrategy;
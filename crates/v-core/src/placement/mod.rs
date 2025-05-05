//! Abstractions and structures for actor placement strategy.

mod local_only_strategy;
mod strategy_trait;

pub use local_only_strategy::LocalOnlyPlacementStrategy;
pub use strategy_trait::ActorPlacementStrategy;

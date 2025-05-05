//! Abstractions and structures for actor placement strategy.

mod local_only_strategy;
mod remote_only_strategy;
mod local_or_remote_strategy;
mod round_robbin_strategy;
mod strategy_trait;

pub use local_only_strategy::LocalOnlyPlacementStrategy;
pub use remote_only_strategy::RemoteOnlyPlacementStrategy;
pub use local_or_remote_strategy::LocalOrRemotePlacementStrategy;
pub use round_robbin_strategy::RoundRobbinPlacement;

pub use strategy_trait::ActorPlacementStrategy;

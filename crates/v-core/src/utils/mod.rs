//! Module contains various utility functions and types used throughout the library.

mod boxed_future;
mod cancellation;
#[cfg(test)]
mod cancellation_tests;
mod error_with_data;
#[cfg(test)]
mod loom_backend;
#[cfg(test)]
mod loom_primitives;
mod name_type;
mod notifier;
mod panic_utils;
mod poll;
mod promise;
mod slot_backend;
mod slot_coordinator;
mod slot_registry;
#[cfg(test)]
mod slot_registry_loom_tests;
mod swappable;
#[cfg(test)]
mod swappable_tests;
mod tasks_set;

pub use boxed_future::{BoxedFuture, BoxedSendFuture};
pub use cancellation::{CancellationHandle, CancellationToken};
pub use error_with_data::ErrWithData;
#[cfg(test)]
pub use loom_primitives::{LoomListener, LoomSignal};
pub use notifier::{Notifier, NotifierHandle};
pub use panic_utils::unwrap_panic_message;
pub use poll::poll_until_finished;
pub use promise::*;
pub use slot_backend::{
    DefaultBackend, RuntimeWaiters, SlotBackend, SlotIndex, SlotLock, SlotWaiters,
};
pub use slot_registry::{Activated, Activation, SlotFailure, SlotHandle, SlotRegistry};
pub use swappable::Swappable;
pub use tasks_set::{TasksLocalSet, TasksLocalSetWaitResult};

pub use arcstr::ArcStr;
pub use arcstr::literal as acr_str_literal;
pub use name_type::name_type;

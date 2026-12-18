//! Actor types under measurement: one behaviour behind many distinct virtual actor types.

mod factory;
mod message;
mod relay;
mod types;
mod worker;

pub use factory::{Gc, WorkerFactory};
pub use message::Touch;
pub use relay::{Drive, RelayFactory, RelayType};
pub use types::{Single, TYPE_COUNT, WARM_UP_TYPE, register_all, touch};
pub use worker::Worker;

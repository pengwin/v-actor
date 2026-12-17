use std::{
    ops::Range,
    sync::Arc,
    time::{Duration, Instant},
};

use tokio::task::JoinSet;

use v_actor::{
    prelude::{RuntimeRef, VRuntimeBuilder},
    runtime::VRuntime,
};

use crate::actors::{Gc, TYPE_COUNT, WARM_UP_TYPE, register_all, touch};

use super::{BenchResult, Caller, SHUTDOWN_TIMEOUT, join_all, share};

/// Id of the actors that only warm up a type; measured ids count up from zero.
const WARM_UP_ID: u64 = u64::MAX;

/// A running actor node with every benchmark type registered.
pub struct Node {
    runtime: VRuntime,
}

impl Node {
    /// Starts a node whose actors run on `threads` executor threads. The executors are
    /// running when this returns; no measured type was activated yet.
    pub async fn start(threads: usize, gc: Gc) -> BenchResult<Self> {
        let runtime = VRuntimeBuilder::default()
            .with_executor(("bench", threads), |builder| register_all(builder, gc))
            .build("bench-node");
        touch(&runtime.weak(), WARM_UP_TYPE, WARM_UP_ID).await?;
        Ok(Self { runtime })
    }

    pub fn weak(&self) -> RuntimeRef {
        self.runtime.weak()
    }

    /// Activates one actor of each of the first `types` types, which also starts the
    /// garbage collector of each type.
    pub async fn warm_up_types(&self, types: usize) -> BenchResult<()> {
        for type_index in 0..types.min(TYPE_COUNT) {
            touch(&self.weak(), type_index, WARM_UP_ID).await?;
        }
        Ok(())
    }

    /// Activates the actors `ids`, dealt in turn to the first `types` types, with `in_flight`
    /// callers each starting one actor at a time. Returns the time until the last one replied.
    pub async fn activate(
        &self,
        ids: Range<u64>,
        types: usize,
        in_flight: u64,
    ) -> BenchResult<Duration> {
        let runtime = Arc::new(self.weak());
        let total = ids.end - ids.start;
        let started = Instant::now();
        let mut tasks = JoinSet::new();
        for caller in 0..in_flight {
            let runtime = Arc::clone(&runtime);
            let first = ids.start + caller;
            let count = share(total, in_flight, caller);
            tasks.spawn(async move {
                for step in 0..count {
                    let id = first + step * in_flight;
                    let type_index = usize::try_from(id)? % types;
                    touch(&runtime, type_index, id).await?;
                }
                Ok(())
            });
        }
        join_all(tasks).await?;
        Ok(started.elapsed())
    }

    /// Stops the actors and the executors. Blocks: the shutdown future is not `Send`.
    pub fn stop(self, caller: &Caller) -> BenchResult<()> {
        Ok(caller.block_on(self.runtime.shutdown(SHUTDOWN_TIMEOUT))?)
    }
}

use std::time::{Duration, Instant};

use criterion::{Criterion, Throughput};
use tokio::task::JoinSet;

use crate::harness::{BenchResult, Caller, join_all, share};

use super::raw_actor::{RawActor, RawExecutor};

/// Starts of hand-written tokio actors, one at a time, each until its first reply.
pub fn activation(criterion: &mut Criterion, caller: &Caller) {
    const BATCH: u64 = 1024;
    let mut group = criterion.benchmark_group("baseline/activation");
    group.throughput(Throughput::Elements(BATCH));
    group.bench_function("one_by_one", |bencher| {
        bencher.iter_custom(|iterations| {
            caller.run(async move {
                let mut elapsed = Duration::ZERO;
                for _ in 0..iterations {
                    elapsed += tokio::spawn(start_batch(BATCH)).await??;
                }
                Ok(elapsed)
            })
        });
    });
    group.finish();
}

async fn start_batch(actors: u64) -> BenchResult<Duration> {
    let executor = RawExecutor::start()?;
    executor.spawn()?.ask().await?;
    let mut alive = Vec::new();
    let started = Instant::now();
    for _ in 0..actors {
        let actor = executor.spawn()?;
        actor.ask().await?;
        alive.push(actor);
    }
    let elapsed = started.elapsed();
    drop(alive);
    executor.stop()?;
    Ok(elapsed)
}

/// Throughput of one hand-written tokio actor with the same callers as a v-actor.
pub fn throughput(criterion: &mut Criterion, caller: &Caller) {
    let mut group = criterion.benchmark_group("baseline/throughput");
    group.throughput(Throughput::Elements(1));
    for (name, callers, wait_reply) in [
        ("ask/1", 1, true),
        ("ask/16", 16, true),
        ("ask/256", 256, true),
        ("tell/1", 1, false),
        ("tell/4", 4, false),
    ] {
        group.bench_function(name, |bencher| {
            bencher.iter_custom(|messages| {
                caller.run(async move {
                    let executor = RawExecutor::start()?;
                    let elapsed =
                        send_all(executor.spawn()?, messages, callers, wait_reply).await?;
                    executor.stop()?;
                    Ok(elapsed)
                })
            });
        });
    }
    group.finish();
}

async fn send_all(
    actor: RawActor,
    messages: u64,
    callers: u64,
    wait_reply: bool,
) -> BenchResult<Duration> {
    actor.ask().await?;
    let started = Instant::now();
    let mut tasks = JoinSet::new();
    for index in 0..callers {
        let actor = actor.clone();
        let count = share(messages, callers, index);
        tasks.spawn(async move {
            for _ in 0..count {
                if wait_reply {
                    actor.ask().await?;
                } else {
                    actor.tell().await?;
                }
            }
            Ok(())
        });
    }
    join_all(tasks).await?;
    if !wait_reply {
        actor.ask().await?;
    }
    Ok(started.elapsed())
}

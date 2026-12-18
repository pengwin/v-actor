//! Actors placed on shards through `ShardedDirectory`, against the round-robin executor.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use criterion::{BenchmarkId, Criterion, SamplingMode, Throughput};
use tokio::task::JoinSet;

use v_actor::{
    directory::{DirectoryAddress, ShardedDirectory},
    executor::ExecutorName,
    prelude::VRuntimeBuilder,
    runtime::VRuntime,
};

use crate::{
    actors::{Drive, Gc, RelayFactory, RelayType, Single, Touch, WorkerFactory},
    harness::{BenchResult, Caller, SHUTDOWN_TIMEOUT, join_all, share},
};

/// Callers that start actors at the same time, as in `activation/concurrent`.
const IN_FLIGHT: u64 = 64;

/// Id kept out of the measurements; it starts every shard executor.
const WARM_UP_ID: u64 = u64::MAX;

type Address = Arc<DirectoryAddress<Single>>;

/// A runtime whose executors are the shards of a directory of one actor type.
struct ShardNode {
    runtime: VRuntime,
    names: Vec<ExecutorName>,
    directory: ShardedDirectory<Single>,
}

impl ShardNode {
    /// Starts `shards` single-threaded executors and a directory over them. Every executor
    /// runs when this returns.
    async fn start(shards: u32) -> BenchResult<Self> {
        let names: Vec<ExecutorName> = (0..shards)
            .map(|shard| format!("shard-{shard}").into())
            .collect();
        let runtime = names
            .iter()
            .fold(VRuntimeBuilder::default(), |builder, name| {
                builder.with_executor(name.clone(), |registry| registry)
            })
            .build("bench-shards");
        let directory = ShardedDirectory::new(
            &runtime.weak(),
            names.clone(),
            WorkerFactory::<Single>::new(Gc::On).into(),
        )?;
        directory.resolve(&WARM_UP_ID).await?;
        for shard in 0..shards {
            directory.migrate(&WARM_UP_ID, shard).await?;
        }
        Ok(Self {
            runtime,
            names,
            directory,
        })
    }

    /// Activates the actors `0..total` with `in_flight` callers, each starting one actor at a
    /// time. Returns the time until the last one replied.
    async fn activate(&self, total: u64, in_flight: u64) -> BenchResult<Duration> {
        let started = Instant::now();
        let mut tasks = JoinSet::new();
        for caller in 0..in_flight {
            let directory = self.directory.clone();
            let count = share(total, in_flight, caller);
            tasks.spawn(async move {
                for step in 0..count {
                    let id = caller + step * in_flight;
                    directory.address(&id).ask(Touch).await?;
                }
                Ok(())
            });
        }
        join_all(tasks).await?;
        Ok(started.elapsed())
    }

    /// Stops the actors and the executors. Blocks: the shutdown future is not `Send`.
    fn stop(self, caller: &Caller) -> BenchResult<()> {
        Ok(caller.block_on(self.runtime.shutdown(SHUTDOWN_TIMEOUT))?)
    }
}

/// Rate of starts under concurrent callers, by the number of shards. Compare with
/// `activation/concurrent/one_type`, where the round-robin executor places the actors.
pub fn concurrent_starts(criterion: &mut Criterion, caller: &Caller) {
    const ACTORS: u64 = 8192;
    let mut group = criterion.benchmark_group("directory/concurrent_starts");
    group
        .sample_size(20)
        .sampling_mode(SamplingMode::Flat)
        .throughput(Throughput::Elements(ACTORS));
    for shards in [1, 2, 4, 8] {
        group.bench_function(BenchmarkId::from_parameter(shards), |bencher| {
            bencher.iter_custom(|iterations| {
                let mut elapsed = Duration::ZERO;
                for _ in 0..iterations {
                    let node = caller.run(ShardNode::start(shards));
                    elapsed += caller.run(node.activate(ACTORS, IN_FLIGHT));
                    Caller::ok(node.stop(caller));
                }
                elapsed
            });
        });
    }
    group.finish();
}

/// Request and reply through a directory address. Compare with `throughput/ask`.
pub fn ask(criterion: &mut Criterion, caller: &Caller) {
    let node = caller.run(ShardNode::start(1));
    ask_group(criterion, caller, &node);
    Caller::ok(node.stop(caller));
}

fn ask_group(criterion: &mut Criterion, caller: &Caller, node: &ShardNode) {
    let mut group = criterion.benchmark_group("directory/ask");
    group.throughput(Throughput::Elements(1));
    for callers in [1, 16, 256] {
        group.bench_function(BenchmarkId::from_parameter(callers), |bencher| {
            bencher.iter_custom(|messages| {
                let address = Arc::new(node.directory.address(&0));
                caller.run(ask_all(address, messages, callers))
            });
        });
    }
    group.finish();
}

async fn ask_all(address: Address, messages: u64, callers: u64) -> BenchResult<Duration> {
    address.ask(Touch).await?;
    let started = Instant::now();
    let mut tasks = JoinSet::new();
    for index in 0..callers {
        let address = Arc::clone(&address);
        let count = share(messages, callers, index);
        tasks.spawn(async move {
            for _ in 0..count {
                address.ask(Touch).await?;
            }
            Ok(())
        });
    }
    join_all(tasks).await?;
    Ok(started.elapsed())
}

/// Messages without a reply through a directory address, until the actor handled the last.
/// Compare with `throughput/tell`.
pub fn tell(criterion: &mut Criterion, caller: &Caller) {
    let node = caller.run(ShardNode::start(1));
    tell_group(criterion, caller, &node);
    Caller::ok(node.stop(caller));
}

fn tell_group(criterion: &mut Criterion, caller: &Caller, node: &ShardNode) {
    let mut group = criterion.benchmark_group("directory/tell");
    group.throughput(Throughput::Elements(1));
    for producers in [1, 4] {
        group.bench_function(BenchmarkId::from_parameter(producers), |bencher| {
            bencher.iter_custom(|messages| {
                let address = Arc::new(node.directory.address(&0));
                caller.run(tell_all(address, messages, producers))
            });
        });
    }
    group.finish();
}

async fn tell_all(address: Address, messages: u64, producers: u64) -> BenchResult<Duration> {
    let before = address.ask(Touch).await?;
    let started = Instant::now();
    let mut tasks = JoinSet::new();
    for index in 0..producers {
        let address = Arc::clone(&address);
        let count = share(messages, producers, index);
        tasks.spawn(async move {
            for _ in 0..count {
                address.tell(Touch).await?;
            }
            Ok(())
        });
    }
    join_all(tasks).await?;
    // The mailbox is a queue: the reply to a message sent last means all others are handled.
    let after = address.ask(Touch).await?;
    let elapsed = started.elapsed();
    if after - before != messages + 1 {
        return Err(format!("sent {messages} messages, handled {}", after - before - 1).into());
    }
    Ok(elapsed)
}

/// One migration of an actor between two shards: graceful stop, release, start on the other.
/// `idle` moves an actor nobody sends to; `under_load` moves one while four producers tell it
/// messages, which the old instance drains before it ends.
pub fn migration(criterion: &mut Criterion, caller: &Caller) {
    let mut group = criterion.benchmark_group("directory/migration");
    group.throughput(Throughput::Elements(1));
    for producers in [0, 4] {
        let name = if producers == 0 { "idle" } else { "under_load" };
        group.bench_function(name, |bencher| {
            bencher.iter_custom(|migrations| {
                let node = caller.run(ShardNode::start(2));
                let elapsed = caller.run(migrate_all(&node, migrations, producers));
                Caller::ok(node.stop(caller));
                elapsed
            });
        });
    }
    group.finish();
}

async fn migrate_all(node: &ShardNode, migrations: u64, producers: u64) -> BenchResult<Duration> {
    node.directory.address(&0).ask(Touch).await?;
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut tasks = JoinSet::new();
    for _ in 0..producers {
        let address = node.directory.address(&0);
        let stop = Arc::clone(&stop);
        tasks.spawn(async move {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                address.tell(Touch).await?;
            }
            Ok(())
        });
    }
    let started = Instant::now();
    for step in 0..migrations {
        node.directory.migrate(&0, u32::from(step % 2 == 0)).await?;
    }
    let elapsed = started.elapsed();
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    join_all(tasks).await?;
    Ok(elapsed)
}

/// Asks from inside actors: relays on one shard ask worker actors, each relay its own worker,
/// placed on the same shard as the relays or on the other one. `1` is the latency of one
/// relay, `16` the rate of sixteen at once.
pub fn actor_ask(criterion: &mut Criterion, caller: &Caller) {
    let node = caller.run(ShardNode::start(2));
    actor_ask_group(criterion, caller, &node);
    Caller::ok(node.stop(caller));
}

fn actor_ask_group(criterion: &mut Criterion, caller: &Caller, node: &ShardNode) {
    let relays = Caller::ok(
        ShardedDirectory::<RelayType>::new(
            &node.runtime.weak(),
            node.names.clone(),
            RelayFactory {
                workers: node.directory.clone(),
            }
            .into(),
        )
        .map_err(Into::into),
    );
    let mut group = criterion.benchmark_group("directory/actor_ask");
    group.throughput(Throughput::Elements(1));
    for (name, worker_shard) in [("same_shard", 0), ("other_shard", 1)] {
        for pairs in [1, 16] {
            let relays = relays.clone();
            group.bench_function(BenchmarkId::new(name, pairs), |bencher| {
                bencher.iter_custom(|messages| {
                    caller.run(drive_all(node, &relays, worker_shard, pairs, messages))
                });
            });
        }
    }
    group.finish();
}

async fn drive_all(
    node: &ShardNode,
    relays: &ShardedDirectory<RelayType>,
    worker_shard: u32,
    pairs: u64,
    messages: u64,
) -> BenchResult<Duration> {
    for pair in 0..pairs {
        relays.resolve(&pair).await?;
        relays.migrate(&pair, 0).await?;
        node.directory.resolve(&pair).await?;
        node.directory.migrate(&pair, worker_shard).await?;
    }
    let started = Instant::now();
    let mut tasks = JoinSet::new();
    for pair in 0..pairs {
        let relay = relays.address(&pair);
        let count = share(messages, pairs, pair);
        tasks.spawn(async move {
            if count > 0
                && relay
                    .ask(Drive {
                        target: pair,
                        count,
                    })
                    .await?
                    == 0
            {
                return Err("an ask from the relay failed".into());
            }
            Ok(())
        });
    }
    join_all(tasks).await?;
    Ok(started.elapsed())
}

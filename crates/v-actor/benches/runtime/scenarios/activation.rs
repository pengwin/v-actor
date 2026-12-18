use std::time::Duration;

use criterion::{BenchmarkId, Criterion, SamplingMode, Throughput};

use crate::{
    actors::{Gc, TYPE_COUNT},
    harness::{BenchResult, Caller, Node},
};

/// Callers that start actors at the same time in the concurrent benchmarks.
const IN_FLIGHT: u64 = 64;

/// One batch of activations on a fresh node.
#[derive(Clone, Copy)]
struct Batch {
    actors: u64,
    types: usize,
    in_flight: u64,
    threads: usize,
    gc: Gc,
    /// Whether each type already has an actor, and so a garbage collector, before the batch.
    warm: bool,
}

impl Batch {
    /// Runs the batch `iterations` times, each on its own node so that the number of live
    /// actors does not depend on how often criterion repeats the measurement. Starting and
    /// stopping the node is not measured.
    fn run(self, caller: &Caller, iterations: u64) -> BenchResult<Duration> {
        let mut elapsed = Duration::ZERO;
        for _ in 0..iterations {
            let node = caller.block_on(Node::start(self.threads, self.gc))?;
            elapsed += caller.block_on(async {
                if self.warm {
                    node.warm_up_types(self.types).await?;
                }
                node.activate(0..self.actors, self.types, self.in_flight)
                    .await
            })?;
            node.stop(caller)?;
        }
        Ok(elapsed)
    }
}

const fn types_label(types: usize) -> &'static str {
    if types == 1 { "one_type" } else { "64_types" }
}

/// Latency of a start: one caller, one actor at a time.
pub fn one_by_one(criterion: &mut Criterion, caller: &Caller) {
    let mut group = criterion.benchmark_group("activation/one_by_one");
    group.sample_size(20).sampling_mode(SamplingMode::Flat);
    for (name, types, gc) in [
        ("one_type", 1, Gc::On),
        ("64_types", TYPE_COUNT, Gc::On),
        ("one_type_without_gc", 1, Gc::Off),
    ] {
        let batch = Batch {
            actors: 1024,
            types,
            in_flight: 1,
            threads: 1,
            gc,
            warm: true,
        };
        group.throughput(Throughput::Elements(batch.actors));
        group.bench_function(name, |bencher| {
            bencher.iter_custom(|iterations| Caller::ok(batch.run(caller, iterations)));
        });
    }
    group.finish();
}

/// Rate of starts under concurrent callers, by the number of executor threads.
pub fn concurrent(criterion: &mut Criterion, caller: &Caller) {
    let mut group = criterion.benchmark_group("activation/concurrent");
    group.sample_size(20).sampling_mode(SamplingMode::Flat);
    for types in [1, TYPE_COUNT] {
        for threads in [1, 2, 4, 8] {
            let batch = Batch {
                actors: 8192,
                types,
                in_flight: IN_FLIGHT,
                threads,
                gc: Gc::On,
                warm: true,
            };
            group.throughput(Throughput::Elements(batch.actors));
            group.bench_function(BenchmarkId::new(types_label(types), threads), |bencher| {
                bencher.iter_custom(|iterations| Caller::ok(batch.run(caller, iterations)));
            });
        }
    }
    group.finish();
}

/// The first actor of each of 64 types, against 64 actors of one type. The first activation
/// of a type also starts its garbage collector actor.
pub fn first_of_type(criterion: &mut Criterion, caller: &Caller) {
    let mut group = criterion.benchmark_group("activation/first_of_type");
    group.sample_size(20).sampling_mode(SamplingMode::Flat);
    for (name, types, gc) in [
        ("one_type", 1, Gc::On),
        ("64_types", TYPE_COUNT, Gc::On),
        ("64_types_without_gc", TYPE_COUNT, Gc::Off),
    ] {
        let batch = Batch {
            actors: 64,
            types,
            in_flight: 1,
            threads: 1,
            gc,
            warm: false,
        };
        group.throughput(Throughput::Elements(batch.actors));
        group.bench_function(name, |bencher| {
            bencher.iter_custom(|iterations| Caller::ok(batch.run(caller, iterations)));
        });
    }
    group.finish();
}

/// Starts on a node that already holds many live actors of the type. The node is kept
/// between the batches of one sample, so a sample adds a few thousand actors to the population.
pub fn populated(criterion: &mut Criterion, caller: &Caller) {
    const BATCH: u64 = 1024;
    let mut group = criterion.benchmark_group("activation/populated");
    group
        .sample_size(10)
        .sampling_mode(SamplingMode::Flat)
        .warm_up_time(Duration::from_millis(200))
        .measurement_time(Duration::from_secs(1))
        .throughput(Throughput::Elements(BATCH));
    for population in [0, 10_000, 100_000] {
        group.bench_function(BenchmarkId::from_parameter(population), |bencher| {
            bencher.iter_custom(|iterations| {
                let node = caller.run(Node::start(1, Gc::On));
                let measured = population..population + iterations * BATCH;
                let elapsed = caller.run(async {
                    node.activate(0..population, 1, IN_FLIGHT).await?;
                    node.activate(measured, 1, IN_FLIGHT).await
                });
                Caller::ok(node.stop(caller));
                elapsed
            });
        });
    }
    group.finish();
}

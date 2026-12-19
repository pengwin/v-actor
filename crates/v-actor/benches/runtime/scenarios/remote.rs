//! Messages and directory requests between two nodes of a static cluster on localhost, by
//! transport. The instance runs on node `a`; node `b` sends, so every message crosses the
//! network.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use criterion::{BenchmarkId, Criterion, Throughput};
use parking_lot::Mutex;
use tokio::{net::TcpListener, task::JoinSet};

use v_actor::{
    cluster::{
        ClusterAddress, ClusterConfig, ClusterDirectory, ClusterNode, ClusterRegistry, JsonCodec,
        MessageClient, NodeId,
    },
    executor::ExecutorName,
    prelude::VRuntimeBuilder,
    runtime::VRuntime,
    transport::{
        TransportEndpoint, clients::reqwest_cluster::ReqwestClusterClient,
        servers::axum_cluster::ClusterRouter,
    },
};

use crate::{
    actors::{Gc, Remote, Touch, WorkerFactory},
    harness::{BenchResult, Caller, SHUTDOWN_TIMEOUT, join_all, share},
};

/// Concurrent senders in the throughput benchmark.
const SENDERS: u64 = 64;

/// The transports under comparison.
#[derive(Clone, Copy)]
pub enum Wire {
    Http,
}

impl Wire {
    const ALL: [Self; 1] = [Self::Http];

    const fn name(self) -> &'static str {
        match self {
            Self::Http => "http",
        }
    }
}

/// Two cluster nodes, `a` and `b`, each with one executor and an HTTP server on a local port.
struct Pair<C: MessageClient> {
    runtimes: Vec<VRuntime>,
    directories: Vec<ClusterDirectory<Remote>>,
    client: Arc<C>,
    /// Id of the measured actor; its owner is node `a`.
    id: u64,
}

impl Pair<ReqwestClusterClient> {
    async fn http() -> BenchResult<Self> {
        let mut listeners = Vec::new();
        let mut members = Vec::new();
        for name in ["a", "b"] {
            let listener = TcpListener::bind("127.0.0.1:0").await?;
            let url = format!("http://{}", listener.local_addr()?);
            members.push(ClusterNode {
                id: NodeId::new(name),
                endpoint: TransportEndpoint::from(("http", url.as_str())),
            });
            listeners.push(listener);
        }
        let client = Arc::new(ReqwestClusterClient::new()?);
        let mut runtimes = Vec::new();
        let mut directories = Vec::new();
        for (member, listener) in members.iter().zip(listeners) {
            let shard: ExecutorName = format!("{}-shard", member.id).into();
            let runtime = VRuntimeBuilder::default()
                .with_executor(shard.clone(), |registry| registry)
                .build("bench-cluster");
            let directory = ClusterDirectory::new(
                &runtime.weak(),
                Arc::new(ClusterConfig::new(member.id.clone(), members.clone())?),
                Arc::clone(&client) as _,
                vec![shard],
                WorkerFactory::<Remote>::new(Gc::On).into(),
                JsonCodec,
            )?;
            let registry = ClusterRegistry::default();
            registry.register(&directory);
            let router = ClusterRouter::default()
                .register::<Remote>()
                .build(registry);
            tokio::spawn(async move { axum::serve(listener, router).await });
            runtimes.push(runtime);
            directories.push(directory);
        }
        let mut pair = Self {
            runtimes,
            directories,
            client,
            id: 0,
        };
        pair.place().await?;
        Ok(pair)
    }
}

impl<C: MessageClient> Pair<C> {
    /// Picks an id that node `a` owns and starts its instance there, so a request from `b`
    /// crosses the network once.
    async fn place(&mut self) -> BenchResult<()> {
        let config = self.directories[0].config();
        self.id = (0..u64::MAX)
            .find(|id| {
                config
                    .owner::<Remote>(id)
                    .is_ok_and(|owner| owner.id.as_str() == "a")
            })
            .unwrap_or(0);
        self.directories[0]
            .address(&self.id, Arc::clone(&self.client))
            .ask(Touch)
            .await?;
        Ok(())
    }

    /// An address on node `b`.
    fn sender(&self) -> Arc<ClusterAddress<Remote, C>> {
        Arc::new(self.directories[1].address(&self.id, Arc::clone(&self.client)))
    }

    fn stop(self, caller: &Caller) -> BenchResult<()> {
        for runtime in self.runtimes {
            caller.block_on(runtime.shutdown(SHUTDOWN_TIMEOUT))?;
        }
        Ok(())
    }
}

/// Latencies of single requests, for the percentiles criterion does not report.
#[derive(Default)]
struct Latencies {
    nanos: Mutex<Vec<u64>>,
}

impl Latencies {
    fn record(&self, elapsed: Duration) {
        let nanos = u64::try_from(elapsed.as_nanos()).unwrap_or(u64::MAX);
        self.nanos.lock().push(nanos);
    }

    fn report(&self, name: &str) {
        let mut nanos = std::mem::take(&mut *self.nanos.lock());
        if nanos.is_empty() {
            return;
        }
        nanos.sort_unstable();
        let at = |quantile: usize| nanos[(nanos.len() - 1) * quantile / 100];
        eprintln!(
            "{name}: p50 {:.1} µs, p99 {:.1} µs over {} requests",
            Duration::from_nanos(at(50)).as_secs_f64() * 1e6,
            Duration::from_nanos(at(99)).as_secs_f64() * 1e6,
            nanos.len()
        );
    }
}

/// One request at a time from node `b` to the instance on node `a`: the time per request is
/// the round trip through the transport and the actor.
pub fn ask_latency(criterion: &mut Criterion, caller: &Caller) {
    let mut group = criterion.benchmark_group("remote/ask_latency");
    group.throughput(Throughput::Elements(1));
    for wire in Wire::ALL {
        let pair = match wire {
            Wire::Http => caller.run(Pair::http()),
        };
        let latencies = Latencies::default();
        group.bench_function(BenchmarkId::from_parameter(wire.name()), |bencher| {
            bencher.iter_custom(|messages| {
                let address = pair.sender();
                caller.run(async {
                    address.ask(Touch).await?;
                    let mut total = Duration::ZERO;
                    for _ in 0..messages {
                        let started = Instant::now();
                        address.ask(Touch).await?;
                        let elapsed = started.elapsed();
                        latencies.record(elapsed);
                        total += elapsed;
                    }
                    Ok(total)
                })
            });
        });
        latencies.report(&format!("remote/ask_latency/{}", wire.name()));
        Caller::ok(pair.stop(caller));
    }
    group.finish();
}

/// Requests from many senders on node `b` at once to the instance on node `a`.
pub fn ask_throughput(criterion: &mut Criterion, caller: &Caller) {
    let mut group = criterion.benchmark_group("remote/ask_throughput");
    group.throughput(Throughput::Elements(1));
    for wire in Wire::ALL {
        let pair = match wire {
            Wire::Http => caller.run(Pair::http()),
        };
        group.bench_function(BenchmarkId::from_parameter(wire.name()), |bencher| {
            bencher.iter_custom(|messages| {
                let senders: Vec<_> = (0..SENDERS).map(|_| pair.sender()).collect();
                caller.run(async move {
                    for sender in &senders {
                        sender.ask(Touch).await?;
                    }
                    let started = Instant::now();
                    let mut tasks = JoinSet::new();
                    for (index, sender) in (0..).zip(senders) {
                        let count = share(messages, SENDERS, index);
                        tasks.spawn(async move {
                            for _ in 0..count {
                                sender.ask(Touch).await?;
                            }
                            Ok(())
                        });
                    }
                    join_all(tasks).await?;
                    Ok(started.elapsed())
                })
            });
        });
        Caller::ok(pair.stop(caller));
    }
    group.finish();
}

/// One directory request at a time: node `b` asks the owner `a` where the active instance
/// runs, a round trip of the directory protocol.
pub fn directory_latency(criterion: &mut Criterion, caller: &Caller) {
    let mut group = criterion.benchmark_group("remote/directory_latency");
    group.throughput(Throughput::Elements(1));
    for wire in Wire::ALL {
        let pair = match wire {
            Wire::Http => caller.run(Pair::http()),
        };
        let latencies = Latencies::default();
        group.bench_function(BenchmarkId::from_parameter(wire.name()), |bencher| {
            bencher.iter_custom(|requests| {
                let directory = pair.directories[1].clone();
                caller.run(async {
                    let mut total = Duration::ZERO;
                    for _ in 0..requests {
                        let started = Instant::now();
                        directory.resolve(&pair.id).await?;
                        let elapsed = started.elapsed();
                        latencies.record(elapsed);
                        total += elapsed;
                    }
                    Ok(total)
                })
            });
        });
        latencies.report(&format!("remote/directory_latency/{}", wire.name()));
        Caller::ok(pair.stop(caller));
    }
    group.finish();
}

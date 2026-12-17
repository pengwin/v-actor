use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use criterion::{BenchmarkId, Criterion, Throughput};
use tokio::task::JoinSet;

use v_actor::address::LocalActorAddress;

use crate::{
    actors::{Gc, Single, Touch},
    harness::{BenchResult, Caller, Node, join_all, share},
};

type Address = Arc<LocalActorAddress<Single>>;

/// Request and reply: every caller waits for the answer before it sends the next message.
pub fn ask(criterion: &mut Criterion, caller: &Caller) {
    let node = caller.run(Node::start(1, Gc::On));
    ask_group(criterion, caller, &node);
    Caller::ok(node.stop(caller));
}

fn ask_group(criterion: &mut Criterion, caller: &Caller, node: &Node) {
    let mut group = criterion.benchmark_group("throughput/ask");
    group.throughput(Throughput::Elements(1));
    for callers in [1, 16, 256] {
        group.bench_function(BenchmarkId::from_parameter(callers), |bencher| {
            let runtime = node.weak();
            bencher.iter_custom(|messages| {
                let address = runtime.local_addr::<Single>(&0).map(Arc::new);
                caller.run(async move { ask_all(address?, messages, callers).await })
            });
        });
    }
    group.finish();
}

async fn ask_all(address: Address, messages: u64, callers: u64) -> BenchResult<Duration> {
    address.send_local(Touch.into()).await?;
    let started = Instant::now();
    let mut tasks = JoinSet::new();
    for index in 0..callers {
        let address = Arc::clone(&address);
        let count = share(messages, callers, index);
        tasks.spawn(async move {
            for _ in 0..count {
                address.send_local(Touch.into()).await?;
            }
            Ok(())
        });
    }
    join_all(tasks).await?;
    Ok(started.elapsed())
}

/// Messages without a reply. The time runs until the actor has handled the last one.
pub fn tell(criterion: &mut Criterion, caller: &Caller) {
    let node = caller.run(Node::start(1, Gc::On));
    tell_group(criterion, caller, &node);
    Caller::ok(node.stop(caller));
}

fn tell_group(criterion: &mut Criterion, caller: &Caller, node: &Node) {
    let mut group = criterion.benchmark_group("throughput/tell");
    group.throughput(Throughput::Elements(1));
    for producers in [1, 4] {
        group.bench_function(BenchmarkId::from_parameter(producers), |bencher| {
            let runtime = node.weak();
            bencher.iter_custom(|messages| {
                let address = runtime.local_addr::<Single>(&0).map(Arc::new);
                caller.run(async move { tell_all(address?, messages, producers).await })
            });
        });
    }
    group.finish();
}

async fn tell_all(address: Address, messages: u64, producers: u64) -> BenchResult<Duration> {
    let before = address.send_local(Touch.into()).await?;
    let started = Instant::now();
    let mut tasks = JoinSet::new();
    for index in 0..producers {
        let address = Arc::clone(&address);
        let count = share(messages, producers, index);
        tasks.spawn(async move {
            for _ in 0..count {
                address.dispatch_local(Touch.into()).await?;
            }
            Ok(())
        });
    }
    join_all(tasks).await?;
    // The mailbox is a queue: the reply to a message sent last means all others are handled.
    let after = address.send_local(Touch.into()).await?;
    let elapsed = started.elapsed();
    if after - before != messages + 1 {
        return Err(format!("sent {messages} messages, handled {}", after - before - 1).into());
    }
    Ok(elapsed)
}

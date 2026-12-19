use std::{sync::Arc, time::Duration};

use rstest::{fixture, rstest};
use test_log::test;
use tokio::task::JoinSet;

use v_core::{
    actor::{ActorParameters, ActorRunnerParameters},
    directory::{DirectoryError, ShardedDirectory},
    executor::{
        ExecutorName, registry::ExecutorRegistryBuilder,
        single_threaded::SingleThreadedExecutorParams,
    },
    registry::RegistryBuilder,
    runtime::{Runtime, RuntimeConfig},
};

use crate::actors::forwarder_actor::{
    ForwardMessage, ForwarderActorFactory, ForwarderVirtualActor,
};
use crate::actors::journal_actor::{
    AppendMessage, Journal, JournalActorFactory, JournalVirtualActor, ThreadNameMessage,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SHARDS: u32 = 4;

/// A runtime with four single-threaded executors, the shards, and a directory of journal
/// actors over them.
struct Scene {
    runtime: Runtime,
    directory: ShardedDirectory<JournalVirtualActor>,
    forwarders: ShardedDirectory<ForwarderVirtualActor>,
    journal: Arc<Journal>,
}

#[fixture]
fn shard_names() -> Vec<ExecutorName> {
    (0..SHARDS)
        .map(|shard| format!("shard-{shard}").into())
        .collect()
}

#[fixture]
fn scene(shard_names: Vec<ExecutorName>) -> Scene {
    let journal = Arc::new(Journal::default());
    let executors = shard_names
        .iter()
        .fold(ExecutorRegistryBuilder::default(), |builder, name| {
            builder.register(SingleThreadedExecutorParams {
                name: name.clone(),
                stack_size: None,
                start_queue_limit: 64,
            })
        })
        .build();
    let runtime = Runtime::new(
        tracing::Span::none(),
        RuntimeConfig {
            task_start_timeout: Duration::from_secs(5),
            actor_shutdown_timeout: Duration::from_secs(5),
        },
        RegistryBuilder::default().build(),
        executors,
    );
    let params = ActorRunnerParameters::new(
        ActorParameters {
            mailbox_size: 16,
            lifetime: v_core::actor::Lifetime::Pinned,
            ..Default::default()
        },
        JournalActorFactory {
            journal: Arc::clone(&journal),
        },
    );
    let directory = ShardedDirectory::new(&runtime.weak(), shard_names.clone(), params)
        .unwrap_or_else(|err| panic!("directory: {err}"));
    let forwarders = ShardedDirectory::new(
        &runtime.weak(),
        shard_names,
        ActorRunnerParameters::new(
            ActorParameters {
                mailbox_size: 16,
                lifetime: v_core::actor::Lifetime::Pinned,
                ..Default::default()
            },
            ForwarderActorFactory {
                journals: directory.clone(),
            },
        ),
    )
    .unwrap_or_else(|err| panic!("forwarders: {err}"));
    Scene {
        runtime,
        directory,
        forwarders,
        journal,
    }
}

/// Senders that write into the journal at the same time.
#[fixture]
fn senders() -> u32 {
    8
}

/// Messages each sender writes.
#[fixture]
fn per_sender() -> u64 {
    2_000
}

/// What the journal holds for every sender in the end.
#[fixture]
fn expected(per_sender: u64) -> Vec<u64> {
    (0..per_sender).collect()
}

/// Rounds of a causal chain: each writes one message directly and one through a forwarder.
#[fixture]
fn rounds() -> u64 {
    300
}

/// What the journal holds for every chain in the end: both messages of every round, in turn.
#[fixture]
fn expected_chain(rounds: u64) -> Vec<u64> {
    (0..rounds * 2).collect()
}

/// The sender tasks of a test.
#[fixture]
fn tasks() -> JoinSet<Result<(), DirectoryError>> {
    JoinSet::new()
}

/// Migrations the balancer makes while the senders write.
#[fixture]
fn migrations() -> u32 {
    40
}

#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn places_a_new_instance_on_the_home_shard_of_its_id(scene: Scene) -> TestResult {
    let address = scene.directory.address(&7);

    let thread = address.ask(ThreadNameMessage).await?;

    let home = scene.directory.home_shard(&7);
    assert_eq!(thread, format!("shard-{home}"));
    assert_eq!(scene.directory.active_shard(&7), Some(home));
    scene.runtime.shutdown(Duration::from_secs(5)).await?;
    Ok(())
}

#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn migration_moves_the_instance_to_another_shard(scene: Scene) -> TestResult {
    let address = scene.directory.address(&7);
    address.ask(ThreadNameMessage).await?;
    let to = (scene.directory.home_shard(&7) + 1) % SHARDS;

    scene.directory.migrate(&7, to).await?;
    let thread = address.ask(ThreadNameMessage).await?;

    assert_eq!(thread, format!("shard-{to}"));
    assert_eq!(scene.directory.active_shard(&7), Some(to));
    assert_eq!(scene.journal.constructed(), 2);
    assert_eq!(scene.journal.max_live(), 1);
    scene.runtime.shutdown(Duration::from_secs(5)).await?;
    Ok(())
}

#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn deactivated_instance_comes_back_on_the_next_message(scene: Scene) -> TestResult {
    let address = scene.directory.address(&7);
    address.ask(ThreadNameMessage).await?;

    scene.directory.deactivate(&7).await?;
    let inactive = scene.directory.active_shard(&7);
    address.ask(ThreadNameMessage).await?;

    assert_eq!(inactive, None);
    assert_eq!(scene.journal.constructed(), 2);
    assert_eq!(scene.journal.max_live(), 1);
    scene.runtime.shutdown(Duration::from_secs(5)).await?;
    Ok(())
}

/// Senders write numbered messages while a balancer moves the actor around the shards: every
/// message is handled once, the messages of each sender in the order they were sent, and the
/// actor never has two instances.
#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn migration_under_load_loses_nothing_and_keeps_order(
    scene: Scene,
    senders: u32,
    per_sender: u64,
    expected: Vec<u64>,
    migrations: u32,
    mut tasks: JoinSet<Result<(), DirectoryError>>,
) -> TestResult {
    for sender in 0..senders {
        let address = scene.directory.address(&7);
        tasks.spawn(async move {
            for sequence in 0..per_sender {
                address.tell(AppendMessage { sender, sequence }).await?;
            }
            address.ask(ThreadNameMessage).await?;
            Ok::<(), DirectoryError>(())
        });
    }
    let directory = scene.directory.clone();
    let balancer = tokio::spawn(async move {
        for step in 0..migrations {
            tokio::time::sleep(Duration::from_millis(1)).await;
            directory.migrate(&7, step % SHARDS).await?;
        }
        Ok::<(), DirectoryError>(())
    });

    while let Some(result) = tasks.join_next().await {
        result??;
    }
    balancer.await??;

    for sender in 0..senders {
        assert_eq!(
            scene.journal.sequences_of(sender),
            expected,
            "sender {sender}"
        );
    }
    assert_eq!(scene.journal.max_live(), 1);
    assert!(scene.journal.threads().len() > 1, "the actor never moved");
    scene.runtime.shutdown(Duration::from_secs(5)).await?;
    Ok(())
}

/// Many callers send the first messages of an id at once: one instance starts.
#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn concurrent_first_messages_start_one_instance(
    scene: Scene,
    senders: u32,
    mut tasks: JoinSet<Result<(), DirectoryError>>,
) -> TestResult {
    for sender in 0..senders {
        let address = scene.directory.address(&7);
        tasks.spawn(async move {
            address
                .ask(AppendMessage {
                    sender,
                    sequence: 0,
                })
                .await?;
            Ok(())
        });
    }

    while let Some(result) = tasks.join_next().await {
        result??;
    }

    assert_eq!(scene.journal.constructed(), 1);
    scene.runtime.shutdown(Duration::from_secs(5)).await?;
    Ok(())
}

/// Causal chains across shards: a sender writes message `2k` into the journal itself, then
/// asks its forwarder, an actor on another shard, to write `2k + 1`, and waits for it before
/// round `k + 1`. Each message is accepted before the next one of the chain is sent, by
/// whichever path, so the journal must hold every chain exactly in order, while a balancer
/// keeps moving the journal and the forwarders around the shards.
#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn causal_chains_through_other_actors_keep_their_order(
    scene: Scene,
    senders: u32,
    rounds: u64,
    expected_chain: Vec<u64>,
    migrations: u32,
    mut tasks: JoinSet<Result<(), DirectoryError>>,
) -> TestResult {
    for sender in 0..senders {
        let journal = scene.directory.address(&7);
        let forwarder = scene.forwarders.address(&u8::try_from(sender)?);
        tasks.spawn(async move {
            for round in 0..rounds {
                journal
                    .tell(AppendMessage {
                        sender,
                        sequence: round * 2,
                    })
                    .await?;
                let forwarded = forwarder
                    .ask(ForwardMessage {
                        journal: 7,
                        sender,
                        sequence: round * 2 + 1,
                    })
                    .await?;
                assert!(forwarded, "the forwarder could not write round {round}");
            }
            Ok(())
        });
    }
    let journals = scene.directory.clone();
    let forwarders = scene.forwarders.clone();
    let balancer = tokio::spawn(async move {
        for step in 0..migrations {
            tokio::time::sleep(Duration::from_millis(1)).await;
            journals.migrate(&7, step % SHARDS).await?;
            let forwarder = u8::try_from(step % senders).unwrap_or(0);
            forwarders.migrate(&forwarder, (step + 1) % SHARDS).await?;
        }
        Ok::<(), DirectoryError>(())
    });

    while let Some(result) = tasks.join_next().await {
        result??;
    }
    balancer.await??;
    // The last message of every chain is a tell from a forwarder: its ask returns once the
    // journal accepted that message, not once it handled it. An ask sent now goes through the
    // same mailbox after all of them, so its reply means every chain was handled.
    scene.directory.address(&7).ask(ThreadNameMessage).await?;

    for sender in 0..senders {
        assert_eq!(
            scene.journal.sequences_of(sender),
            expected_chain,
            "chain {sender}"
        );
    }
    assert_eq!(scene.journal.max_live(), 1);
    assert!(scene.journal.threads().len() > 1, "the journal never moved");
    scene.runtime.shutdown(Duration::from_secs(5)).await?;
    Ok(())
}

/// Senders write while the journal is deactivated again and again: every deactivation drains
/// the instance, the next message starts a new one, and nothing is lost or reordered.
#[rstest]
#[test(tokio::test(flavor = "multi_thread", worker_threads = 4))]
async fn deactivation_under_load_loses_nothing_and_keeps_order(
    scene: Scene,
    senders: u32,
    per_sender: u64,
    expected: Vec<u64>,
    migrations: u32,
    mut tasks: JoinSet<Result<(), DirectoryError>>,
) -> TestResult {
    for sender in 0..senders {
        let address = scene.directory.address(&7);
        tasks.spawn(async move {
            for sequence in 0..per_sender {
                address.tell(AppendMessage { sender, sequence }).await?;
            }
            address.ask(ThreadNameMessage).await?;
            Ok(())
        });
    }
    let directory = scene.directory.clone();
    let deactivator = tokio::spawn(async move {
        for _ in 0..migrations {
            tokio::time::sleep(Duration::from_millis(1)).await;
            directory.deactivate(&7).await?;
        }
        Ok::<(), DirectoryError>(())
    });

    while let Some(result) = tasks.join_next().await {
        result??;
    }
    deactivator.await??;

    for sender in 0..senders {
        assert_eq!(
            scene.journal.sequences_of(sender),
            expected,
            "sender {sender}"
        );
    }
    assert_eq!(scene.journal.max_live(), 1);
    assert!(
        scene.journal.constructed() > 1,
        "the journal was never deactivated"
    );
    scene.runtime.shutdown(Duration::from_secs(5)).await?;
    Ok(())
}

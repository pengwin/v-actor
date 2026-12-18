use std::thread::JoinHandle;

use tokio::{
    sync::{mpsc, oneshot},
    task::LocalSet,
};

use crate::harness::BenchResult;

/// The same mailbox size a v-actor gets by default.
const MAILBOX_SIZE: usize = 65_535;

/// A message of the hand-written actor; `None` when nobody waits for the reply.
pub type RawTouch = Option<oneshot::Sender<u64>>;

/// A hand-written tokio actor: a task that owns its state and reads a channel.
#[derive(Clone)]
pub struct RawActor {
    mailbox: mpsc::Sender<RawTouch>,
}

impl RawActor {
    pub async fn ask(&self) -> BenchResult<u64> {
        let (reply, answer) = oneshot::channel();
        self.mailbox.send(Some(reply)).await?;
        Ok(answer.await?)
    }

    pub async fn tell(&self) -> BenchResult<()> {
        Ok(self.mailbox.send(None).await?)
    }
}

/// One thread with a local task set, the shape of a single-threaded v-actor executor.
pub struct RawExecutor {
    spawner: mpsc::UnboundedSender<mpsc::Receiver<RawTouch>>,
    thread: JoinHandle<()>,
}

impl RawExecutor {
    pub fn start() -> BenchResult<Self> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let (spawner, mut requests) = mpsc::unbounded_channel();
        let thread = std::thread::Builder::new()
            .name("raw-executor".to_owned())
            .spawn(move || {
                LocalSet::new().block_on(&runtime, async move {
                    while let Some(mailbox) = requests.recv().await {
                        tokio::task::spawn_local(serve(mailbox));
                    }
                });
            })?;
        Ok(Self { spawner, thread })
    }

    pub fn spawn(&self) -> BenchResult<RawActor> {
        let (mailbox, messages) = mpsc::channel(MAILBOX_SIZE);
        self.spawner.send(messages)?;
        Ok(RawActor { mailbox })
    }

    pub fn stop(self) -> BenchResult<()> {
        drop(self.spawner);
        self.thread
            .join()
            .map_err(|_| "the raw executor panicked".into())
    }
}

async fn serve(mut mailbox: mpsc::Receiver<RawTouch>) {
    let mut touched = 0;
    while let Some(reply) = mailbox.recv().await {
        touched += 1;
        if let Some(reply) = reply {
            // The caller may have gone away; nobody needs the answer then.
            let _ = reply.send(touched);
        }
    }
}

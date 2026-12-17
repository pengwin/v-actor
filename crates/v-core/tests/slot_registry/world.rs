use std::{future::Future, pin::Pin, sync::Arc};

use futures_lite::future::{block_on, poll_once};
use tokio::sync::oneshot;
use v_core::utils::{Activated, SlotFailure, SlotRegistry};
use v_verified_core::lifecycle::InstancePhase;

use super::{
    RegistryOp,
    fake::{FakeHandle, Instance, Ledger},
};

const KEY: u8 = 1;

#[derive(Debug)]
enum Failure {
    Activator,
    Slot(SlotFailure),
}

type Answer = Result<Arc<Instance>, Failure>;

struct PendingRequest {
    future: Pin<Box<dyn Future<Output = Answer> + Send>>,
    /// Tells the activator of this request how its activation ends.
    gate: Option<oneshot::Sender<bool>>,
}

/// The real registry, the callers that are waiting on it, and the instances it started.
pub struct World {
    registry: Arc<SlotRegistry<u8, FakeHandle>>,
    ledger: Arc<Ledger>,
    pending: Vec<PendingRequest>,
}

impl World {
    pub fn new() -> Self {
        Self {
            registry: Arc::new(SlotRegistry::new()),
            ledger: Arc::new(Ledger::default()),
            pending: Vec::new(),
        }
    }

    /// Applies the operations one by one and checks the invariants after each.
    pub fn run(&mut self, ops: &[RegistryOp]) {
        for op in ops {
            self.apply(*op);
            self.poll_pending();
            self.assert_invariants();
        }
    }

    /// Lets everything in flight come to an end, then checks that the key still works.
    pub fn settle(&mut self) {
        for _ in 0..8 {
            for request in &mut self.pending {
                if let Some(gate) = request.gate.take() {
                    let _ = gate.send(true);
                }
            }
            self.ledger.finish_stopping();
            self.poll_pending();
            self.assert_invariants();
        }
        assert!(self.pending.is_empty(), "a caller was left waiting forever");

        self.request(true);
        if let Some(gate) = self.pending.first_mut().and_then(|r| r.gate.take()) {
            let _ = gate.send(true);
        }
        let Some(mut request) = self.pending.pop() else {
            panic!("the request was not registered");
        };
        let answer = block_on(poll_once(request.future.as_mut()));
        let Some(Ok(instance)) = answer else {
            panic!("the key cannot be activated any more");
        };
        assert_eq!(instance.phase(), InstancePhase::Live);
        self.assert_invariants();
    }

    fn apply(&mut self, op: RegistryOp) {
        match op {
            RegistryOp::Request { attach_early } => self.request(attach_early),
            RegistryOp::Complete { pick, succeed } => {
                let gated = self.pending.iter_mut().filter(|r| r.gate.is_some());
                let count = gated.count();
                if count > 0 {
                    let gate = self
                        .pending
                        .iter_mut()
                        .filter(|r| r.gate.is_some())
                        .nth(pick % count)
                        .and_then(|r| r.gate.take());
                    if let Some(gate) = gate {
                        let _ = gate.send(succeed);
                    }
                }
            }
            RegistryOp::Cancel { pick } => {
                if !self.pending.is_empty() {
                    let idx = pick % self.pending.len();
                    drop(self.pending.swap_remove(idx));
                }
            }
            RegistryOp::Stop => self.ledger.stop_all(),
            RegistryOp::Finish => self.ledger.finish_stopping(),
            RegistryOp::Remove => drop(self.registry.remove_if_stopped(&KEY)),
        }
    }

    fn request(&mut self, attach_early: bool) {
        let (gate, outcome) = oneshot::channel::<bool>();
        let registry = Arc::clone(&self.registry);
        let ledger = Arc::clone(&self.ledger);
        let future = async move {
            registry
                .get_or_init(
                    &KEY,
                    move |_, activation| async move {
                        let attached = attach_early
                            && activation.attach(FakeHandle::create(&ledger)).is_some();
                        match (outcome.await.unwrap_or(false), attached) {
                            (false, _) => Err(Failure::Activator),
                            (true, true) => Ok(Activated::Attached),
                            (true, false) => Ok(Activated::Handle(FakeHandle::create(&ledger))),
                        }
                    },
                    Failure::Slot,
                )
                .await
        };
        self.pending.push(PendingRequest {
            future: Box::pin(future),
            gate: Some(gate),
        });
    }

    /// Polls every waiting caller until none of them makes progress.
    fn poll_pending(&mut self) {
        loop {
            let before = self.pending.len();
            self.pending.retain_mut(|request| {
                let answer = block_on(poll_once(request.future.as_mut()));
                // The scripted instances never give up waiting, so no caller may be told
                // that the previous instance is still stopping.
                assert!(
                    !matches!(
                        answer,
                        Some(Err(Failure::Slot(SlotFailure::InstanceStillStopping)))
                    ),
                    "a caller gave up on an instance that was still stopping"
                );
                answer.is_none()
            });
            if self.pending.len() == before {
                break;
            }
        }
    }

    fn assert_invariants(&self) {
        assert!(
            self.ledger.max_existing() <= 1,
            "two instances of one key existed at the same time"
        );
        assert_eq!(
            self.registry.model_violations(),
            0,
            "the registry diverged from its model"
        );
        assert!(
            !self.ledger.leaked(),
            "the registry dropped an instance that still exists"
        );
    }
}

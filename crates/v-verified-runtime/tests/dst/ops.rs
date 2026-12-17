use std::collections::HashMap;

use proptest::prelude::*;

use v_verified_core::{
    address_retry::{RefAcquireEffect, RefAcquireMachine},
    lifecycle::{
        ActorLifecycleState, LifecycleEvent, RetryAction, SendDecision, check_send, decide_retry,
    },
    poll::{PollBudget, PollDecision},
    registry_slot::{SlotEffect, SlotEvent, SlotState},
    round_robin::{RoundRobin, step_index},
};
use v_verified_runtime::gc::{ActorObservation, GcAction, TrackedActor, evaluate_gc_actor};

use super::{SimulatedInstance, SimulatedSlot};

#[derive(Debug, Clone)]
pub enum SimOp {
    Request {
        id: usize,
        advance_ms: u64,
    },
    CompleteActivation {
        id: usize,
        pick: usize,
        succeed: bool,
    },
    ProcessMessage {
        id: usize,
    },
    Lifecycle {
        id: usize,
        event_idx: usize,
    },
    GcTick {
        id: usize,
        advance_ms: u64,
    },
    RemoveIfStopped {
        id: usize,
    },
    PollCheck {
        wait_us: u64,
        interval_us: u64,
        finish_at: u64,
    },
}

impl SimOp {
    /// Strategy generating one arbitrary operation.
    pub fn strategy() -> impl Strategy<Value = Self> {
        prop_oneof![
            (0usize..4, 0u64..80).prop_map(|(id, advance_ms)| Self::Request { id, advance_ms }),
            (0usize..4, 0usize..8, any::<bool>())
                .prop_map(|(id, pick, succeed)| { Self::CompleteActivation { id, pick, succeed } }),
            (0usize..4).prop_map(|id| Self::ProcessMessage { id }),
            (0usize..4, 0usize..4).prop_map(|(id, event_idx)| Self::Lifecycle { id, event_idx }),
            (0usize..4, 0u64..150).prop_map(|(id, advance_ms)| Self::GcTick { id, advance_ms }),
            (0usize..4).prop_map(|id| Self::RemoveIfStopped { id }),
            (0u64..500, 0u64..50, 0u64..20).prop_map(|(wait_us, interval_us, finish_at)| {
                Self::PollCheck {
                    wait_us,
                    interval_us,
                    finish_at,
                }
            }),
        ]
    }
}

/// A fixed sequence of operations, as proptest generates and shrinks it.
pub struct ScriptedSimulation {
    ops: Vec<SimOp>,
}

impl ScriptedSimulation {
    pub const fn new(ops: Vec<SimOp>) -> Self {
        Self { ops }
    }

    /// Applies the operations in order and checks the cross-machine invariants after each one.
    #[allow(clippy::too_many_lines)]
    pub fn run(&self) {
        let mut slots: HashMap<usize, SimulatedSlot> =
            (0..4).map(|id| (id, SimulatedSlot::new())).collect();
        let mut now_ms: u64 = 1_000;
        let idle_timeout_ms: u64 = 100;
        let Ok(mut rr) = RoundRobin::new(4) else {
            panic!("RoundRobin::new(4) must succeed");
        };

        for op in &self.ops {
            match *op {
                SimOp::Request { id, advance_ms } => {
                    now_ms = now_ms.saturating_add(advance_ms);
                    let Some(entry) = slots.get_mut(&id) else {
                        panic!("slot id must exist");
                    };
                    let active_is_terminal = entry
                        .active
                        .as_ref()
                        .is_none_or(|inst| inst.state().is_terminal());
                    let acq = RefAcquireMachine::new().step(active_is_terminal);
                    if active_is_terminal {
                        assert_eq!(acq.effect, RefAcquireEffect::FetchFromRegistry);
                    }
                    let step = entry.slot.step(SlotEvent::Request { active_is_terminal });
                    entry.slot = step.machine;
                    match step.effect {
                        SlotEffect::StartActivation { generation } => {
                            entry.active = None;
                            entry.read_index_gen = None;
                            entry.in_flight_gens.push(generation);
                            assert!(rr.next_slot().is_some());
                            assert!(step_index(id, 4).is_some());
                        }
                        SlotEffect::EnqueueWaiter { generation } => {
                            assert!(entry.in_flight_gens.contains(&generation));
                        }
                        SlotEffect::ReturnActive { generation } => {
                            if let Some(inst) = &mut entry.active {
                                assert_eq!(inst.generation, generation);
                                match check_send(inst.state()) {
                                    SendDecision::Allow => {
                                        assert!(!inst.state().is_terminal());
                                        inst.sent = inst.sent.saturating_add(1);
                                    }
                                    SendDecision::RejectCancelled => {
                                        assert_eq!(inst.state(), ActorLifecycleState::Stopped);
                                    }
                                    SendDecision::RejectStopped(reason) => {
                                        let retry = decide_retry(reason, inst.state());
                                        if inst.state().is_terminal() {
                                            assert_eq!(retry, RetryAction::RetryImmediately);
                                        }
                                    }
                                }
                            }
                        }
                        _ => panic!("unexpected effect from Request"),
                    }
                    entry.assert_invariants();
                }
                SimOp::CompleteActivation { id, pick, succeed } => {
                    let Some(entry) = slots.get_mut(&id) else {
                        panic!("slot id must exist");
                    };
                    if !entry.in_flight_gens.is_empty() {
                        let idx = pick % entry.in_flight_gens.len();
                        let generation = entry.in_flight_gens.swap_remove(idx);
                        if succeed {
                            let step = entry
                                .slot
                                .step(SlotEvent::ActivationSucceeded { generation });
                            entry.slot = step.machine;
                            if matches!(step.effect, SlotEffect::PublishAndWake { .. }) {
                                let mut inst = SimulatedInstance::new(generation);
                                inst.apply(LifecycleEvent::Start);
                                entry.active = Some(inst);
                                entry.read_index_gen = Some(generation);
                                entry.gc_tracker = Some(TrackedActor {
                                    sent_counter: 0,
                                    processed_counter: 0,
                                    last_activity_ms: now_ms,
                                });
                            }
                        } else {
                            let step = entry.slot.step(SlotEvent::ActivationFailed { generation });
                            entry.slot = step.machine;
                        }
                    }
                    entry.assert_invariants();
                }
                SimOp::ProcessMessage { id } => {
                    let Some(entry) = slots.get_mut(&id) else {
                        panic!("slot id must exist");
                    };
                    if let Some(inst) = &mut entry.active
                        && !inst.state().is_terminal()
                    {
                        inst.processed = inst.processed.saturating_add(1);
                    }
                    entry.assert_invariants();
                }
                SimOp::Lifecycle { id, event_idx } => {
                    let Some(entry) = slots.get_mut(&id) else {
                        panic!("slot id must exist");
                    };
                    if let Some(inst) = &mut entry.active {
                        let ev = match event_idx % 4 {
                            0 => LifecycleEvent::GracefulShutdown,
                            1 => LifecycleEvent::Stop,
                            2 => LifecycleEvent::Finish,
                            _ => LifecycleEvent::DropContext,
                        };
                        inst.apply(ev);
                    }
                    entry.assert_invariants();
                }
                SimOp::GcTick { id, advance_ms } => {
                    now_ms = now_ms.saturating_add(advance_ms);
                    let Some(entry) = slots.get_mut(&id) else {
                        panic!("slot id must exist");
                    };
                    if let Some(tracker) = entry.gc_tracker {
                        let obs = entry.active.as_ref().map_or(
                            ActorObservation {
                                is_terminal: true,
                                has_stats: false,
                                sent_messages: 0,
                                processed_messages: 0,
                            },
                            |inst| ActorObservation {
                                is_terminal: inst.state().is_terminal(),
                                has_stats: inst.state() != ActorLifecycleState::ContextDropped,
                                sent_messages: inst.sent,
                                processed_messages: inst.processed,
                            },
                        );
                        let gc_step = evaluate_gc_actor(tracker, obs, now_ms, idle_timeout_ms);
                        match gc_step.action {
                            GcAction::Remove => {
                                entry.gc_tracker = None;
                                let active_is_terminal = entry
                                    .active
                                    .as_ref()
                                    .is_none_or(|inst| inst.state().is_terminal());
                                let rm = entry
                                    .slot
                                    .step(SlotEvent::RemoveIfStopped { active_is_terminal });
                                entry.slot = rm.machine;
                                if matches!(rm.effect, SlotEffect::RemoveFromIndex { .. }) {
                                    entry.active = None;
                                    entry.read_index_gen = None;
                                }
                            }
                            GcAction::KeepActive => {
                                entry.gc_tracker = Some(gc_step.tracker);
                            }
                            GcAction::GracefulShutdown => {
                                if let Some(inst) = &mut entry.active {
                                    inst.apply(LifecycleEvent::GracefulShutdown);
                                }
                            }
                        }
                    }
                    entry.assert_invariants();
                }
                SimOp::RemoveIfStopped { id } => {
                    let Some(entry) = slots.get_mut(&id) else {
                        panic!("slot id must exist");
                    };
                    let active_is_terminal = entry
                        .active
                        .as_ref()
                        .is_none_or(|inst| inst.state().is_terminal());
                    let was_activating = matches!(entry.slot.state, SlotState::Activating { .. });
                    let rm = entry
                        .slot
                        .step(SlotEvent::RemoveIfStopped { active_is_terminal });
                    if was_activating {
                        assert_eq!(rm.effect, SlotEffect::None);
                        assert_eq!(rm.machine, entry.slot);
                    }
                    entry.slot = rm.machine;
                    if matches!(rm.effect, SlotEffect::RemoveFromIndex { .. }) {
                        entry.active = None;
                        entry.read_index_gen = None;
                    }
                    entry.assert_invariants();
                }
                SimOp::PollCheck {
                    wait_us,
                    interval_us,
                    finish_at,
                } => {
                    let mut budget = PollBudget::new(wait_us, interval_us);
                    let mut ticks = 0u64;
                    loop {
                        match budget.on_check(ticks >= finish_at) {
                            PollDecision::Finished | PollDecision::TimedOut => break,
                            PollDecision::Continue => {
                                ticks += 1;
                                assert!(ticks <= wait_us + 1);
                            }
                        }
                    }
                }
            }
        }
    }
}

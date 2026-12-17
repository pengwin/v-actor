//! Deterministic Simulation Tests (DST) exercising the composition of all
//! Sans-IO state machines across `v-verified-core` and `v-verified-runtime`.

use std::collections::HashMap;

use proptest::prelude::*;

use v_verified_core::{
    address_retry::{RefAcquireEffect, RefAcquireMachine},
    lifecycle::{
        ActorLifecycleState, LifecycleEvent, LifecycleFlags, RetryAction, SendDecision, check_send,
        decide_retry,
    },
    poll::{PollBudget, PollDecision},
    registry_slot::{SlotEffect, SlotEvent, SlotMachine, SlotState},
    round_robin::{RoundRobin, step_index},
    shutdown::{ShutdownAction, ShutdownMachine, ShutdownPhase, WaitTally},
};
use v_verified_runtime::gc::{
    ActorObservation, GcAction, GcPassSchedule, TrackedActor, evaluate_gc_actor, evaluate_gc_pass,
};

/// Minimal deterministic `SplitMix64` PRNG for seed-reproducible simulations.
struct Rng(u64);

impl Rng {
    const fn new(seed: u64) -> Self {
        Self(seed)
    }

    const fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    const fn next_usize(&mut self, bound: usize) -> usize {
        #[allow(clippy::cast_possible_truncation)]
        {
            (self.next_u64() as usize) % bound
        }
    }

    const fn next_bool(&mut self) -> bool {
        (self.next_u64() & 1) == 1
    }
}

#[derive(Clone, Copy)]
struct SimulatedInstance {
    generation: u64,
    flags: LifecycleFlags,
    sent: usize,
    processed: usize,
}

impl SimulatedInstance {
    const fn new(generation: u64) -> Self {
        Self {
            generation,
            flags: LifecycleFlags::new(),
            sent: 0,
            processed: 0,
        }
    }

    fn apply(&mut self, event: LifecycleEvent) {
        let was_terminal = self.flags.resolve().is_terminal();
        let via_bitor = self.flags | event.mask();
        self.flags = self.flags.apply_event(event);
        // Bitmask homomorphism invariant
        assert_eq!(via_bitor, self.flags);
        // Terminal monotonicity invariant
        if was_terminal {
            assert!(self.flags.resolve().is_terminal());
        }
    }

    const fn state(&self) -> ActorLifecycleState {
        self.flags.resolve()
    }
}

struct SimulatedSlot {
    slot: SlotMachine,
    in_flight_gens: Vec<u64>,
    active: Option<SimulatedInstance>,
    read_index_gen: Option<u64>,
    gc_tracker: Option<TrackedActor>,
}

impl SimulatedSlot {
    const fn new() -> Self {
        Self {
            slot: SlotMachine::new(),
            in_flight_gens: Vec::new(),
            active: None,
            read_index_gen: None,
            gc_tracker: None,
        }
    }

    fn assert_invariants(&self) {
        match self.slot.state {
            SlotState::Absent => {
                assert!(self.active.is_none());
                assert!(self.read_index_gen.is_none());
            }
            SlotState::Activating {
                generation,
                waiters,
            } => {
                assert!(waiters >= 1);
                assert!(self.active.is_none());
                assert!(self.read_index_gen.is_none());
                assert!(
                    self.in_flight_gens.contains(&generation),
                    "active generation must be in flight"
                );
            }
            SlotState::Active { generation } => {
                let inst = self.active;
                assert!(inst.is_some());
                if let Some(inst) = inst {
                    assert_eq!(inst.generation, generation);
                }
                assert_eq!(self.read_index_gen, Some(generation));
            }
        }
    }
}

#[allow(clippy::too_many_lines)]
fn run_simulation(seed: u64, steps: usize) {
    let mut rng = Rng::new(seed);
    let mut slots: HashMap<usize, SimulatedSlot> =
        (0..4).map(|id| (id, SimulatedSlot::new())).collect();
    let mut now_ms: u64 = 1_000;
    let idle_timeout_ms: u64 = 100;
    let Ok(mut rr) = RoundRobin::new(4) else {
        panic!("RoundRobin::new(4) must succeed");
    };

    for _ in 0..steps {
        now_ms = now_ms.saturating_add(u64::from(rng.next_bool()) * 35);
        let id = rng.next_usize(4);
        let action_kind = rng.next_usize(7);

        let Some(entry) = slots.get_mut(&id) else {
            panic!("slot id must exist");
        };

        match action_kind {
            // 0: Caller requests actor (with RefAcquireMachine + check_send + decide_retry)
            0 => {
                let active_is_terminal = entry
                    .active
                    .as_ref()
                    .is_none_or(|inst| inst.state().is_terminal());

                // Exercise RefAcquireMachine on cached status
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
                        // Ensure round-robin placement never panics
                        let slot_idx = rr.next_slot();
                        assert!(slot_idx.is_some());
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
            }
            // 1: Complete an in-flight activation (possibly stale!)
            1 => {
                if !entry.in_flight_gens.is_empty() {
                    let idx = rng.next_usize(entry.in_flight_gens.len());
                    let generation = entry.in_flight_gens.swap_remove(idx);
                    if rng.next_bool() {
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
            }
            // 2: Active actor processes a message
            2 => {
                if let Some(inst) = &mut entry.active
                    && !inst.state().is_terminal()
                {
                    inst.processed = inst.processed.saturating_add(1);
                }
            }
            // 3: Lifecycle event on active actor (GracefulShutdown / Stop / Finish / DropContext)
            3 => {
                if let Some(inst) = &mut entry.active {
                    let ev = match rng.next_usize(4) {
                        0 => LifecycleEvent::GracefulShutdown,
                        1 => LifecycleEvent::Stop,
                        2 => LifecycleEvent::Finish,
                        _ => LifecycleEvent::DropContext,
                    };
                    inst.apply(ev);
                }
            }
            // 4: GC pass tick for this slot
            4 => {
                let tracked_count = usize::from(entry.gc_tracker.is_some());
                let pass = evaluate_gc_pass(tracked_count, true);
                if let Some(tracker) = entry.gc_tracker {
                    assert_eq!(pass, GcPassSchedule::ScheduleNextTick);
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
                } else {
                    assert_eq!(pass, GcPassSchedule::StopCollection);
                }
            }
            // 5: Direct RemoveIfStopped race (including while Activating!)
            5 => {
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
            }
            // 6: PollBudget check (including interval_us == 0 edge case)
            _ => {
                let wait_us = rng.next_u64() % 500;
                let interval_us = rng.next_u64() % 50;
                let mut budget = PollBudget::new(wait_us, interval_us);
                let mut ticks = 0u64;
                loop {
                    let done = rng.next_usize(5) == 0;
                    match budget.on_check(done) {
                        PollDecision::Finished | PollDecision::TimedOut => break,
                        PollDecision::Continue => {
                            ticks += 1;
                            assert!(ticks <= wait_us + 1);
                        }
                    }
                }
            }
        }

        entry.assert_invariants();
    }

    // End-of-run ShutdownMachine + WaitTally verification
    let mut sm = ShutdownMachine::new();
    let mut phases = 0usize;
    let mut prev_failed = false;
    loop {
        let step = sm.step(prev_failed);
        sm = step.machine;
        phases += 1;
        if let ShutdownAction::Finish { .. } = step.action {
            assert_eq!(sm.phase, ShutdownPhase::Done);
            assert_eq!(phases, 6);
            break;
        }
        let mut tally = WaitTally::new(slots.len());
        for _ in 0..slots.len() {
            tally.record(rng.next_bool());
        }
        assert_eq!(tally.finished + tally.timed_out, tally.total);
        prev_failed = !tally.is_ok();
    }
}

#[derive(Debug, Clone)]
enum SimOp {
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

fn sim_op_strategy() -> impl Strategy<Value = SimOp> {
    prop_oneof![
        (0usize..4, 0u64..80).prop_map(|(id, advance_ms)| SimOp::Request { id, advance_ms }),
        (0usize..4, 0usize..8, any::<bool>())
            .prop_map(|(id, pick, succeed)| { SimOp::CompleteActivation { id, pick, succeed } }),
        (0usize..4).prop_map(|id| SimOp::ProcessMessage { id }),
        (0usize..4, 0usize..4).prop_map(|(id, event_idx)| SimOp::Lifecycle { id, event_idx }),
        (0usize..4, 0u64..150).prop_map(|(id, advance_ms)| SimOp::GcTick { id, advance_ms }),
        (0usize..4).prop_map(|id| SimOp::RemoveIfStopped { id }),
        (0u64..500, 0u64..50, 0u64..20).prop_map(|(wait_us, interval_us, finish_at)| {
            SimOp::PollCheck {
                wait_us,
                interval_us,
                finish_at,
            }
        }),
    ]
}

#[allow(clippy::too_many_lines)]
fn run_ops(ops: &[SimOp]) {
    let mut slots: HashMap<usize, SimulatedSlot> =
        (0..4).map(|id| (id, SimulatedSlot::new())).collect();
    let mut now_ms: u64 = 1_000;
    let idle_timeout_ms: u64 = 100;
    let Ok(mut rr) = RoundRobin::new(4) else {
        panic!("RoundRobin::new(4) must succeed");
    };

    for op in ops {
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

#[test]
fn dst_multi_machine_invariants_200_seeds() {
    for seed in 1u64..=200 {
        run_simulation(seed, 300);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn proptest_dst_shrinking_sequences(ops in prop::collection::vec(sim_op_strategy(), 1..120)) {
        run_ops(&ops);
    }
}

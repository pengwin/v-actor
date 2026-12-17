use std::collections::HashMap;

use v_verified_core::{
    address_retry::{RefAcquireEffect, RefAcquireMachine},
    lifecycle::{
        ActorLifecycleState, LifecycleEvent, RetryAction, SendDecision, check_send, decide_retry,
    },
    poll::{PollBudget, PollDecision},
    registry_slot::{SlotEffect, SlotEvent, SlotState},
    round_robin::{RoundRobin, step_index},
    shutdown::{ShutdownAction, ShutdownMachine, ShutdownPhase, WaitTally},
};
use v_verified_runtime::gc::{
    ActorObservation, GcAction, GcPassSchedule, TrackedActor, evaluate_gc_actor, evaluate_gc_pass,
};

use super::{Rng, SimulatedInstance, SimulatedSlot};

/// Random walk over all machines of four actor slots, driven by a seed.
pub struct SeededSimulation {
    rng: Rng,
}

impl SeededSimulation {
    pub const fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
        }
    }

    /// Runs `steps` random operations and checks the cross-machine invariants after each one.
    #[allow(clippy::too_many_lines)]
    pub fn run(self, steps: usize) {
        let mut rng = self.rng;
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
}

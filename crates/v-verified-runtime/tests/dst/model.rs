use v_verified_core::{
    lifecycle::{ActorLifecycleState, InstancePhase, LifecycleEvent, LifecycleFlags},
    registry_slot::{SlotEffect, SlotEvent, SlotMachine, SlotState},
};
use v_verified_runtime::gc::TrackedActor;

/// Minimal deterministic `SplitMix64` PRNG for seed-reproducible simulations.
pub struct Rng(pub u64);

impl Rng {
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub const fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub const fn next_usize(&mut self, bound: usize) -> usize {
        #[allow(clippy::cast_possible_truncation)]
        {
            (self.next_u64() as usize) % bound
        }
    }

    pub const fn next_bool(&mut self) -> bool {
        (self.next_u64() & 1) == 1
    }
}

#[derive(Clone, Copy)]
pub struct SimulatedInstance {
    pub generation: u64,
    pub flags: LifecycleFlags,
    pub sent: usize,
    pub processed: usize,
}

impl SimulatedInstance {
    pub const fn new(generation: u64) -> Self {
        Self {
            generation,
            flags: LifecycleFlags::new(),
            sent: 0,
            processed: 0,
        }
    }

    pub fn apply(&mut self, event: LifecycleEvent) {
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

    pub const fn state(&self) -> ActorLifecycleState {
        self.flags.resolve()
    }
}

pub struct SimulatedSlot {
    pub slot: SlotMachine,
    pub in_flight_gens: Vec<u64>,
    pub active: Option<SimulatedInstance>,
    pub read_index_gen: Option<u64>,
    pub gc_tracker: Option<TrackedActor>,
}

impl SimulatedSlot {
    pub const fn new() -> Self {
        Self {
            slot: SlotMachine::new(),
            in_flight_gens: Vec::new(),
            active: None,
            read_index_gen: None,
            gc_tracker: None,
        }
    }

    /// Phase of the tracked instance, as the registry driver reports it to the slot.
    pub fn phase(&self) -> InstancePhase {
        self.active
            .as_ref()
            .map_or(InstancePhase::Released, |inst| inst.state().phase())
    }

    const fn step(&mut self, event: SlotEvent) -> SlotEffect {
        let step = self.slot.step(event);
        self.slot = step.machine;
        step.effect
    }

    /// Stops tracking the instance. Letting go of one that still exists is the bug this
    /// simulation looks for: a second instance of the same id could start.
    fn forget_instance(&mut self) {
        // Read from the flags, not from the phase the slot was told.
        let exists = self.active.is_some_and(|inst| {
            !inst
                .flags
                .intersects(LifecycleFlags::FINISHED | LifecycleFlags::CONTEXT_DROPPED)
        });
        assert!(!exists, "the slot let go of an instance that still exists");
        self.active = None;
        self.read_index_gen = None;
    }

    fn attach_generation(&mut self, generation: u64) {
        let was_attached = self.slot.state.is_attached_activation();
        let _ = self.step(SlotEvent::InstanceAttached { generation });
        if !was_attached && self.slot.state.is_attached_activation() {
            assert!(self.active.is_none());
            self.active = Some(SimulatedInstance::new(generation));
        }
    }

    const fn publish(&mut self, generation: u64, now_ms: u64) {
        self.read_index_gen = Some(generation);
        self.gc_tracker = Some(TrackedActor {
            sent_counter: 0,
            processed_counter: 0,
            last_activity_ms: now_ms,
        });
    }

    /// A caller asks for the actor.
    pub fn request(&mut self) -> SlotEffect {
        let active = self.phase();
        let effect = self.step(SlotEvent::Request { active });
        match effect {
            SlotEffect::StartActivation { generation } => {
                self.forget_instance();
                self.in_flight_gens.push(generation);
            }
            SlotEffect::AwaitRelease { .. } => {
                assert_eq!(active, InstancePhase::Stopping);
                self.read_index_gen = None;
            }
            _ => {}
        }
        effect
    }

    /// An in-flight activation (possibly a stale one) creates its instance.
    pub fn attach(&mut self, pick: usize) {
        if self.in_flight_gens.is_empty() {
            return;
        }
        let generation = self.in_flight_gens[pick % self.in_flight_gens.len()];
        self.attach_generation(generation);
    }

    /// An in-flight activation (possibly a stale one) completes.
    pub fn complete(&mut self, pick: usize, succeed: bool, now_ms: u64) {
        if self.in_flight_gens.is_empty() {
            return;
        }
        let idx = pick % self.in_flight_gens.len();
        let generation = self.in_flight_gens.swap_remove(idx);
        if succeed {
            // An activator that did not attach its instance earlier returns it now.
            self.attach_generation(generation);
            let effect = self.step(SlotEvent::ActivationSucceeded { generation });
            if matches!(effect, SlotEffect::PublishAndWake { .. }) {
                if let Some(inst) = &mut self.active {
                    inst.apply(LifecycleEvent::Start);
                }
                self.publish(generation, now_ms);
            }
        } else {
            let effect = self.step(SlotEvent::ActivationFailed { generation });
            if matches!(effect, SlotEffect::StopAndFailWaiters { .. })
                && let Some(inst) = &mut self.active
            {
                inst.apply(LifecycleEvent::Stop);
            }
        }
    }

    /// The caller driving an in-flight activation (possibly a stale one) goes away.
    pub fn abandon(&mut self, pick: usize, now_ms: u64) {
        if self.in_flight_gens.is_empty() {
            return;
        }
        let idx = pick % self.in_flight_gens.len();
        let generation = self.in_flight_gens.swap_remove(idx);
        let effect = self.step(SlotEvent::ActivationAbandoned { generation });
        if matches!(effect, SlotEffect::PublishAndWake { .. }) {
            self.publish(generation, now_ms);
        }
    }

    /// GC or a caller asks to remove the slot.
    pub fn remove_if_stopped(&mut self) {
        let before = self.slot;
        let active = self.phase();
        let effect = self.step(SlotEvent::RemoveIfStopped { active });
        if matches!(before.state, SlotState::Activating { .. }) {
            assert_eq!(effect, SlotEffect::None);
            assert_eq!(before, self.slot);
        }
        if matches!(effect, SlotEffect::RemoveFromIndex { .. }) {
            self.forget_instance();
        }
    }

    pub fn assert_invariants(&self) {
        match self.slot.state {
            SlotState::Absent => {
                assert!(self.active.is_none());
                assert!(self.read_index_gen.is_none());
            }
            SlotState::Activating {
                generation,
                waiters,
                attached,
            } => {
                assert!(waiters >= 1);
                assert_eq!(self.active.is_some(), attached);
                if let Some(inst) = self.active {
                    assert_eq!(inst.generation, generation);
                }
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
                // A stopping or never published instance is not in the read index.
                if let Some(read_index_gen) = self.read_index_gen {
                    assert_eq!(read_index_gen, generation);
                }
            }
        }
    }
}

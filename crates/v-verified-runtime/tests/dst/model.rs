use v_verified_core::{
    lifecycle::{ActorLifecycleState, LifecycleEvent, LifecycleFlags},
    registry_slot::{SlotMachine, SlotState},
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

    pub fn assert_invariants(&self) {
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

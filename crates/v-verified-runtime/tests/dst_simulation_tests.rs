//! Deterministic Simulation Tests (DST) exercising the composition of all
//! Sans-IO state machines across `v-verified-core` and `v-verified-runtime`.

mod dst;

use proptest::prelude::*;
use rstest::rstest;

use dst::{SeededSimulation, SimOp};

#[rstest]
fn dst_multi_machine_invariants_200_seeds() {
    for seed in 1u64..=200 {
        SeededSimulation::run(seed, 300);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn proptest_dst_shrinking_sequences(ops in prop::collection::vec(SimOp::strategy(), 1..120)) {
        SimOp::run_all(&ops);
    }
}

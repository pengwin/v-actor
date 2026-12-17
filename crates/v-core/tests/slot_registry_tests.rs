//! Property tests of the real `SlotRegistry`: whatever callers, activators and instances
//! do, one key never has two instances that exist at the same time.

mod slot_registry;

use proptest::prelude::*;

use slot_registry::{RegistryOp, World};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn prop_one_key_never_has_two_instances(
        ops in prop::collection::vec(RegistryOp::strategy(), 1..60),
    ) {
        let mut world = World::new();
        world.run(&ops);
        world.settle();
    }
}

//! The real `SlotRegistry` under the shuttle scheduler: its lock and its read index are
//! shuttle primitives, so every critical section, every lock-free read and every
//! cancellation point can be reordered between threads.

mod shuttle_registry;

use rstest::rstest;

use shuttle_registry::{Activator, Race};

#[rstest]
#[case::returns_the_instance(Activator::Returns)]
#[case::attaches_the_instance(Activator::Attaches)]
#[case::attaches_then_fails(Activator::AttachesThenFails)]
fn shuttle_one_key_never_has_two_instances_on_any_schedule(#[case] activator: Activator) {
    shuttle::check_random(move || Race::new(activator).run(), 3000);
}

#[rstest]
#[case::returns_the_instance(Activator::Returns)]
#[case::attaches_the_instance(Activator::Attaches)]
#[case::attaches_then_fails(Activator::AttachesThenFails)]
fn shuttle_one_key_never_has_two_instances_on_adversarial_schedules(#[case] activator: Activator) {
    shuttle::check_pct(move || Race::new(activator).run(), 3000, 4);
}

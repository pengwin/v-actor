use std::sync::{Arc, Weak};

use rstest::{fixture, rstest};

use super::Swappable;

/// A swappable pointing at a value which the fixture keeps alive.
struct Held {
    strong: Arc<i32>,
    swappable: Swappable<i32>,
}

#[fixture]
fn held(#[default(10)] value: i32) -> Held {
    let strong = Arc::new(value);
    Held {
        swappable: Swappable::from(Arc::downgrade(&strong)),
        strong,
    }
}

#[fixture]
fn other() -> Arc<i32> {
    Arc::new(20)
}

#[fixture]
fn empty() -> Swappable<i32> {
    Swappable::default()
}

#[fixture]
fn dangling() -> Swappable<i32> {
    Swappable::from(Arc::downgrade(&Arc::new(10)))
}

#[rstest]
fn should_create_default_swappable(empty: Swappable<i32>) {
    assert_eq!(empty.map(|v| *v), None);
}

#[rstest]
fn should_map_live_value(held: Held) {
    assert_eq!(held.swappable.map(|v| *v), Some(10));
    assert_eq!(held.swappable.map(|v| v + 1), Some(11));
    assert_eq!(held.swappable.map(|v| *v >= 10), Some(true));
}

#[rstest]
fn should_handle_multiple_upgrades(held: Held) {
    let upgraded = [
        held.swappable.map(|v| *v),
        held.swappable.map(|v| *v),
        held.swappable.map(|v| *v),
    ];

    assert_eq!(upgraded, [Some(10); 3]);
}

#[rstest]
fn should_clone_swappable(held: Held) {
    let cloned = held.swappable.clone();

    assert_eq!(held.swappable.map(|v| *v), Some(10));
    assert_eq!(cloned.map(|v| *v), Some(10));
}

#[rstest]
fn should_convert_to_weak(held: Held) {
    let converted: Weak<i32> = held.swappable.into();

    assert_eq!(converted.upgrade(), Some(held.strong));
}

#[rstest]
fn should_return_none_when_value_dropped(held: Held) {
    let Held { strong, swappable } = held;
    assert_eq!(swappable.map(|v| *v), Some(10));

    drop(strong);

    assert_eq!(swappable.map(|v| *v), None);
}

#[rstest]
fn should_return_none_when_map_on_dropped_value(dangling: Swappable<i32>) {
    assert_eq!(dangling.map(|v| *v), None);
}

#[rstest]
fn should_swap_weak_reference(held: Held, other: Arc<i32>) {
    assert_eq!(held.swappable.map(|v| *v), Some(10));

    held.swappable.swap(Arc::downgrade(&other));

    assert_eq!(held.swappable.map(|v| *v), Some(20));
}

#[rstest]
fn should_swap_to_none(held: Held) {
    assert_eq!(held.swappable.map(|v| *v), Some(10));

    held.swappable.swap(Weak::<i32>::new());

    assert_eq!(held.swappable.map(|v| *v), None);
}

#[rstest]
fn should_maintain_consistency_across_clones_after_swap(held: Held, other: Arc<i32>) {
    let cloned = held.swappable.clone();
    assert_eq!(held.swappable.map(|v| *v), Some(10));
    assert_eq!(cloned.map(|v| *v), Some(10));

    held.swappable.swap(Arc::downgrade(&other));

    // Both see the new value since they share the inner lock.
    assert_eq!(held.swappable.map(|v| *v), Some(20));
    assert_eq!(cloned.map(|v| *v), Some(20));
}

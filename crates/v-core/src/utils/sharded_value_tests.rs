use std::{sync::Arc, thread};

use rstest::{fixture, rstest};

use super::ShardedValue;

#[fixture]
fn value() -> Arc<ShardedValue<u32>> {
    Arc::new(ShardedValue::new(&1))
}

#[rstest]
fn should_read_initial_value(value: Arc<ShardedValue<u32>>) {
    assert_eq!(value.read(|v| *v), 1);
}

#[rstest]
fn should_read_new_value_on_every_thread(value: Arc<ShardedValue<u32>>) {
    value.set(&2);

    let seen: Vec<u32> = (0..16)
        .map(|_| {
            let value = Arc::clone(&value);
            thread::spawn(move || value.read(|v| *v))
        })
        .collect::<Vec<_>>()
        .into_iter()
        .filter_map(|handle| handle.join().ok())
        .collect();

    assert_eq!(seen, vec![2; 16]);
}

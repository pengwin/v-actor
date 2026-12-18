use std::sync::{
    Arc, Weak,
    atomic::{AtomicUsize, Ordering},
};

use rstest::{fixture, rstest};

use super::{CancellationHandle, OnCancel};

#[fixture]
fn handle() -> CancellationHandle {
    CancellationHandle::default()
}

#[rstest]
fn should_be_canceled_after_cancel(handle: CancellationHandle) {
    let token = handle.cancellation_token();
    assert!(!token.is_cancelled());

    handle.cancel();

    assert!(token.is_cancelled());
}

#[rstest]
fn should_be_canceled_after_drop(handle: CancellationHandle) {
    let token = handle.cancellation_token();
    assert!(!token.is_cancelled());

    drop(handle);

    assert!(token.is_cancelled());
}

/// Counts how often it was cancelled.
#[derive(Default)]
struct Subscriber {
    cancelled: AtomicUsize,
}

impl Subscriber {
    fn weak(self: &Arc<Self>) -> Weak<dyn OnCancel> {
        Arc::downgrade(self) as Weak<Self>
    }
}

impl OnCancel for Subscriber {
    fn on_cancel(&self) {
        self.cancelled.fetch_add(1, Ordering::Relaxed);
    }
}

#[fixture]
fn subscriber() -> Arc<Subscriber> {
    Arc::new(Subscriber::default())
}

#[rstest]
fn should_cancel_a_subscriber_once(handle: CancellationHandle, subscriber: Arc<Subscriber>) {
    handle.cancellation_token().subscribe(subscriber.weak());
    assert_eq!(subscriber.cancelled.load(Ordering::Relaxed), 0);

    handle.cancel();
    handle.cancel();

    assert_eq!(subscriber.cancelled.load(Ordering::Relaxed), 1);
}

#[rstest]
fn should_cancel_a_late_subscriber_at_once(
    handle: CancellationHandle,
    subscriber: Arc<Subscriber>,
) {
    handle.cancel();

    handle.cancellation_token().subscribe(subscriber.weak());

    assert_eq!(subscriber.cancelled.load(Ordering::Relaxed), 1);
}

#[rstest]
fn should_cancel_subscribers_that_outlive_dropped_ones(
    handle: CancellationHandle,
    subscriber: Arc<Subscriber>,
) {
    let token = handle.cancellation_token();
    for _ in 0..1000 {
        token.subscribe(Arc::new(Subscriber::default()).weak());
    }
    token.subscribe(subscriber.weak());

    drop(handle);

    assert_eq!(subscriber.cancelled.load(Ordering::Relaxed), 1);
}

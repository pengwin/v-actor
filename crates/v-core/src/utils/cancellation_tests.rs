use rstest::{fixture, rstest};

use super::CancellationHandle;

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

use rstest::{fixture, rstest};

use super::{RefAcquireEffect, RefAcquireMachine, RefAcquireState};

#[fixture]
fn machine() -> RefAcquireMachine {
    RefAcquireMachine::new()
}

#[rstest]
fn test_cached_non_terminal_succeeds_immediately(machine: RefAcquireMachine) {
    let s = machine.step(false);

    assert_eq!(s.machine.state, RefAcquireState::Done);
    assert_eq!(
        s.effect,
        RefAcquireEffect::UseRef {
            update_cache: false
        }
    );
}

#[rstest]
#[case(false, RefAcquireEffect::UseRef { update_cache: true })]
#[case(true, RefAcquireEffect::FailHandleDropped)]
fn test_retry_outcome_follows_second_fetched_ref(
    machine: RefAcquireMachine,
    #[case] second_ref_is_terminal: bool,
    #[case] expected: RefAcquireEffect,
) {
    let s1 = machine.step(true);
    assert_eq!(s1.effect, RefAcquireEffect::FetchFromRegistry);
    let s2 = s1.machine.step(true);
    assert_eq!(s2.effect, RefAcquireEffect::FetchFromRegistry);

    let s3 = s2.machine.step(second_ref_is_terminal);

    assert_eq!(s3.machine.state, RefAcquireState::Done);
    assert_eq!(s3.effect, expected);
}

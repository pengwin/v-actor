use proptest::prelude::*;
use rstest::{fixture, rstest};

use crate::lifecycle::{InstancePhase, LifecycleEvent};

use super::{
    DriverEvent, Held, InstanceAction, Observed, SlotMachine, SlotPlan, SlotSystem, SlotViolation,
    SystemEvent,
};

/// The plan of a request for an active slot whose instance is released: forget it.
#[fixture]
fn forgetting() -> SlotPlan {
    [
        DriverEvent::Request {
            active: InstancePhase::Released,
        },
        DriverEvent::Succeeded {
            generation: 0,
            brings_instance: true,
        },
        DriverEvent::Request {
            active: InstancePhase::Released,
        },
    ]
    .into_iter()
    .fold(SlotPlan::quiet(SlotMachine::new()), |plan, event| {
        plan.machine.plan(event)
    })
}

/// The plan of an attach for an activation without an instance: adopt it.
#[fixture]
fn adopting() -> SlotPlan {
    SlotMachine::new()
        .plan(DriverEvent::Request {
            active: InstancePhase::Released,
        })
        .machine
        .plan(DriverEvent::Attach { generation: 0 })
}

#[rstest]
#[case::released(Some(InstancePhase::Released), None)]
#[case::nothing_tracked(None, None)]
#[case::live(Some(InstancePhase::Live), Some(SlotViolation::ForgotLiveInstance))]
#[case::stopping(Some(InstancePhase::Stopping), Some(SlotViolation::ForgotLiveInstance))]
fn test_forgetting_an_instance_that_exists_is_a_violation(
    forgetting: SlotPlan,
    #[case] forgotten: Option<InstancePhase>,
    #[case] violation: Option<SlotViolation>,
) {
    assert_eq!(forgetting.instance, InstanceAction::Forget);
    assert_eq!(
        forgetting.audit(Observed {
            tracked_before: forgotten.is_some(),
            forgotten,
            offered: false,
            after: Held {
                tracked: false,
                published: false,
            },
        }),
        violation
    );
}

#[rstest]
#[case::adopted(false, true, true, None)]
#[case::over_another(true, true, true, Some(SlotViolation::AdoptedOverInstance))]
#[case::nothing_offered(false, false, false, Some(SlotViolation::AdoptedNothing))]
#[case::not_stored(false, true, false, Some(SlotViolation::InstanceMismatch))]
fn test_adopting_takes_exactly_the_offered_instance(
    adopting: SlotPlan,
    #[case] tracked_before: bool,
    #[case] offered: bool,
    #[case] tracked_after: bool,
    #[case] violation: Option<SlotViolation>,
) {
    assert_eq!(adopting.instance, InstanceAction::Adopt);
    assert_eq!(
        adopting.audit(Observed {
            tracked_before,
            forgotten: None,
            offered,
            after: Held {
                tracked: tracked_after,
                published: false,
            },
        }),
        violation
    );
}

#[rstest]
fn test_a_reference_published_for_an_activating_slot_is_a_violation(adopting: SlotPlan) {
    assert_eq!(
        adopting.audit(Observed {
            tracked_before: false,
            forgotten: None,
            offered: true,
            after: Held {
                tracked: true,
                published: true,
            },
        }),
        Some(SlotViolation::PublishedWithoutActive)
    );
}

proptest! {
    /// The model itself never trips the audit the driver runs.
    #[test]
    fn prop_the_model_passes_its_own_audit(
        events in proptest::collection::vec(
            prop_oneof![
                Just(SystemEvent::Request),
                (0u64..4).prop_map(|generation| SystemEvent::Attach { generation }),
                (0u64..4, any::<bool>()).prop_map(|(generation, brings_instance)| {
                    SystemEvent::ActivationSucceeded { generation, brings_instance }
                }),
                (0u64..4).prop_map(|generation| SystemEvent::ActivationFailed { generation }),
                (0u64..4).prop_map(|generation| SystemEvent::ActivationAbandoned { generation }),
                Just(SystemEvent::RemoveIfStopped),
                Just(SystemEvent::Lifecycle(LifecycleEvent::Stop)),
                Just(SystemEvent::Lifecycle(LifecycleEvent::Finish)),
            ],
            0..64,
        )
    ) {
        let _ = events.into_iter().fold(SlotSystem::new(), |system, event| {
            let step = system.step(event);
            if let Some(plan) = step.plan {
                let forgotten = (plan.instance == InstanceAction::Forget)
                    .then(|| system.instance.map(|_| system.phase()))
                    .flatten();
                let observed = Observed {
                    tracked_before: system.instance.is_some(),
                    forgotten,
                    offered: matches!(
                        event,
                        SystemEvent::Attach { .. }
                            | SystemEvent::ActivationSucceeded { brings_instance: true, .. }
                    ),
                    after: Held {
                        tracked: step.system.instance.is_some(),
                        published: step.system.published,
                    },
                };
                assert_eq!(plan.audit(observed), None, "{event:?} from {system:?}");
            }
            step.system
        });
    }
}

use crate::lifecycle::InstancePhase;

use super::{InstanceAction, SlotPlan};

/// What the driver observed while it executed a [`SlotPlan`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observed {
    /// Whether the slot tracked an instance before the plan.
    pub tracked_before: bool,
    /// Phase of the instance the driver stopped tracking, read when it let go of it.
    pub forgotten: Option<InstancePhase>,
    /// Whether an instance came with the event.
    pub offered: bool,
    /// Whether the slot tracks an instance after the plan.
    pub tracked_after: bool,
}

/// A way the real registry can disagree with the model. The model is proved never to reach
/// any of them, so one of these at run time means the driver and the model have diverged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotViolation {
    /// The slot stopped tracking an instance that still exists: a second instance of the
    /// same id can now be started.
    ForgotLiveInstance,
    /// The slot took a new instance while it tracked another one.
    AdoptedOverInstance,
    /// The plan adopts an instance, and the event brought none.
    AdoptedNothing,
    /// The slot tracks an instance in a state that has none, or the other way round.
    InstanceMismatch,
}

impl SlotPlan {
    /// Checks what the driver observed against what the model guarantees for this plan.
    #[must_use]
    pub const fn audit(&self, observed: Observed) -> Option<SlotViolation> {
        match self.instance {
            InstanceAction::Keep => {}
            InstanceAction::Forget => match observed.forgotten {
                None | Some(InstancePhase::Released) => {}
                Some(InstancePhase::Live | InstancePhase::Stopping) => {
                    return Some(SlotViolation::ForgotLiveInstance);
                }
            },
            InstanceAction::Adopt => {
                if observed.tracked_before {
                    return Some(SlotViolation::AdoptedOverInstance);
                }
                if !observed.offered {
                    return Some(SlotViolation::AdoptedNothing);
                }
            }
        }
        if observed.tracked_after != self.machine.state.tracks_instance() {
            return Some(SlotViolation::InstanceMismatch);
        }
        None
    }
}

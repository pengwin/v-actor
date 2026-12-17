use crate::lifecycle::InstancePhase;

use super::{InstanceAction, SlotPlan, SlotState};

/// What the driver observed while it executed a [`SlotPlan`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observed {
    /// Whether the slot tracked an instance before the plan.
    pub tracked_before: bool,
    /// Phase of the instance the driver stopped tracking, read when it let go of it.
    pub forgotten: Option<InstancePhase>,
    /// Whether an instance came with the event.
    pub offered: bool,
    /// What the driver holds for the key after the plan.
    pub after: Held,
}

/// What the driver holds for a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    /// Whether the slot tracks an instance.
    pub tracked: bool,
    /// Whether the read index holds a reference for the key.
    pub published: bool,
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
    /// The read index holds a reference for a slot that is not active: the lock-free fast
    /// path could hand out an instance the slot does not track.
    PublishedWithoutActive,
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
        if observed.after.tracked != self.machine.state.tracks_instance() {
            return Some(SlotViolation::InstanceMismatch);
        }
        if observed.after.published
            && !matches!(self.machine.state, SlotState::Active { generation: _ })
        {
            return Some(SlotViolation::PublishedWithoutActive);
        }
        None
    }
}

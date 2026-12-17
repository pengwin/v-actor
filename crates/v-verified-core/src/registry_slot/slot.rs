use crate::lifecycle::InstancePhase;

/// State of a single virtual actor ID slot in the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotState {
    /// No actor instance is currently active or activating for this ID.
    Absent,
    /// An activation for generation `generation` is currently in flight,
    /// with `waiters` callers awaiting its result.
    Activating {
        /// Monotonic generation identifier for the in-flight activation.
        generation: u64,
        /// Number of callers waiting for this activation to complete.
        waiters: usize,
        /// Whether the instance of this activation already exists and is tracked by the slot.
        /// From then on the slot cannot become free before that instance is released.
        attached: bool,
    },
    /// An actor instance of generation `generation` is registered and active.
    Active {
        /// Monotonic generation identifier of the active actor instance.
        generation: u64,
    },
}

impl SlotState {
    /// Returns `true` while an activation is in flight and its instance is already tracked.
    #[must_use]
    pub const fn is_attached_activation(&self) -> bool {
        matches!(
            self,
            Self::Activating {
                generation: _,
                waiters: _,
                attached: true
            }
        )
    }
}

/// Input event driving [`SlotMachine::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotEvent {
    /// A caller requested an actor reference.
    Request {
        /// Phase of the instance the slot tracks; [`InstancePhase::Released`] when it tracks none.
        active: InstancePhase,
    },
    /// The instance of the in-flight activation `generation` was created and handed to the slot.
    InstanceAttached {
        /// Generation identifier of the in-flight activation.
        generation: u64,
    },
    /// The in-flight activation for `generation` succeeded.
    ActivationSucceeded {
        /// Generation identifier of the completed activation.
        generation: u64,
    },
    /// The in-flight activation for `generation` failed.
    ActivationFailed {
        /// Generation identifier of the failed activation.
        generation: u64,
    },
    /// The caller driving the activation for `generation` went away before it completed.
    ActivationAbandoned {
        /// Generation identifier of the abandoned activation.
        generation: u64,
    },
    /// GC or caller requested removing the slot if the actor is released.
    RemoveIfStopped {
        /// Phase of the instance the slot tracks; [`InstancePhase::Released`] when it tracks none.
        active: InstancePhase,
    },
}

/// Side effect emitted by [`SlotMachine::step`] for the IO driver to execute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotEffect {
    /// No IO action required.
    None,
    /// Return the already-active actor reference for `generation`.
    ReturnActive {
        /// Generation identifier of the active actor.
        generation: u64,
    },
    /// Enqueue the caller as a waiter on the in-flight activation for `generation`.
    EnqueueWaiter {
        /// Generation identifier of the in-flight activation.
        generation: u64,
    },
    /// The tracked instance of `generation` is stopping: wait until it is released, then
    /// request again. Starting a new instance now would run two instances of one id.
    AwaitRelease {
        /// Generation identifier of the stopping instance.
        generation: u64,
    },
    /// Start a new activation for `generation` (caller drives activation and awaits it).
    StartActivation {
        /// Generation identifier of the newly started activation.
        generation: u64,
    },
    /// Publish the activated actor to the read-index and wake all `waiters` with `Ok`.
    PublishAndWake {
        /// Generation identifier of the newly active actor.
        generation: u64,
        /// Number of waiters to wake.
        waiters: usize,
    },
    /// Wake all `waiters` with `Err` and leave the slot absent.
    FailWaiters {
        /// Generation identifier of the failed activation.
        generation: u64,
        /// Number of waiters to wake.
        waiters: usize,
    },
    /// The activation failed after its instance was created: stop that instance, keep
    /// tracking it until it is released, and wake all `waiters` to request again.
    StopAndFailWaiters {
        /// Generation identifier of the failed activation.
        generation: u64,
        /// Number of waiters to wake.
        waiters: usize,
    },
    /// Remove the stopped actor of `generation` from the read-index and drop its handle.
    RemoveFromIndex {
        /// Generation identifier of the removed actor.
        generation: u64,
    },
}

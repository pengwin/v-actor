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
    },
    /// An actor instance of generation `generation` is registered and active.
    Active {
        /// Monotonic generation identifier of the active actor instance.
        generation: u64,
    },
}

/// Input event driving [`SlotMachine::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotEvent {
    /// A caller requested an actor reference.
    /// `active_is_terminal` reports whether the currently stored active handle
    /// (if any) has already reached a terminal lifecycle state.
    Request {
        /// Whether the currently active actor handle is terminal.
        active_is_terminal: bool,
    },
    /// The in-flight activation for `generation` succeeded.
    ActivationSucceeded {
        /// Generation identifier of the completed activation.
        generation: u64,
    },
    /// The in-flight activation for `generation` failed or was cancelled.
    ActivationFailed {
        /// Generation identifier of the failed activation.
        generation: u64,
    },
    /// GC or caller requested removing the slot if the actor is stopped.
    RemoveIfStopped {
        /// Whether the currently active actor handle is terminal.
        active_is_terminal: bool,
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
    /// Remove the stopped actor of `generation` from the read-index and drop its handle.
    RemoveFromIndex {
        /// Generation identifier of the removed actor.
        generation: u64,
    },
}

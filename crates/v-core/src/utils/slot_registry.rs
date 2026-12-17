use std::{hash::Hash, sync::Arc};

use v_verified_core::lifecycle::InstancePhase;

use super::{
    DefaultBackend, SlotBackend, SlotIndex, SlotLock, SlotWaiters,
    slot_coordinator::{RequestOutcome, SlotCoordinator},
};

/// Trait implemented by the instances a [`SlotRegistry`] tracks.
pub trait SlotHandle: Send + Sync {
    /// Lightweight cloneable reference published into the lock-free read-index.
    type Ref: Clone + Send + Sync;

    /// Projects the owned handle into a cloneable reference for the read-index.
    fn to_ref(&self) -> Self::Ref;

    /// Phase of the instance. The key is activated again only after
    /// [`InstancePhase::Released`].
    fn phase(&self) -> InstancePhase;

    /// Phase of the instance behind a cached reference from the read-index.
    fn ref_phase(r: &Self::Ref) -> InstancePhase;

    /// Asks the instance to stop; called when its activation failed.
    fn stop(&self);

    /// Waits until the instance is released. Returns `false` when it gave up waiting.
    fn released(&self) -> impl Future<Output = bool> + Send;
}

/// Why [`SlotRegistry::get_or_init`] could not return a reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotFailure {
    /// The activation this call waited on did not complete, and this call had already
    /// used its own activator.
    ActivationCancelled,
    /// The previous instance was stopped but did not finish in time, so a new one must
    /// not start.
    InstanceStillStopping,
}

/// What an activator did with the instance it created.
pub enum Activated<H> {
    /// The instance was handed to the slot with [`Activation::attach`].
    Attached,
    /// The instance is returned here; nothing of it existed before the activator finished.
    Handle(H),
}

type Coordinator<K, H, B> =
    SlotCoordinator<K, H, <B as SlotBackend>::Waiters<<H as SlotHandle>::Ref>>;

struct Shared<K, H, B>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
    B: SlotBackend,
{
    read_index: B::Index<K, H::Ref>,
    coordinator: B::Lock<Coordinator<K, H, B>>,
}

impl<K, H, B> Shared<K, H, B>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
    B: SlotBackend,
{
    /// Runs one critical section of the coordinator.
    fn section<R>(
        &self,
        section: impl FnOnce(&mut Coordinator<K, H, B>, &B::Index<K, H::Ref>) -> R,
    ) -> R {
        self.coordinator
            .with(|coordinator| section(coordinator, &self.read_index))
    }
}

/// One activation of a key, given to the activator.
///
/// An activator that creates its instance before the activation is complete hands it over
/// with [`Activation::attach`] at once. From then on the slot tracks the instance whatever
/// happens to the activation: if it fails the instance is stopped, if the caller goes away
/// the instance stays, and in both cases the key is not activated again before the instance
/// is released.
pub struct Activation<K, H, B = DefaultBackend>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
    B: SlotBackend,
{
    shared: Arc<Shared<K, H, B>>,
    key: K,
    generation: u64,
}

impl<K, H, B> Activation<K, H, B>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
    B: SlotBackend,
{
    /// Hands the created instance to the slot. Returns `None` when this activation is no
    /// longer the current one of its key; the handle is dropped then.
    #[must_use]
    pub fn attach(&self, handle: H) -> Option<Arc<H>> {
        self.shared.section(|coordinator, read_index| {
            coordinator.attach(&self.key, self.generation, handle, read_index)
        })
    }
}

/// Tells the slot that the caller driving an activation went away.
struct ActivationGuard<K, H, B>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
    B: SlotBackend,
{
    shared: Arc<Shared<K, H, B>>,
    key: K,
    generation: u64,
    armed: bool,
}

impl<K, H, B> Drop for ActivationGuard<K, H, B>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
    B: SlotBackend,
{
    fn drop(&mut self) {
        if self.armed {
            self.shared.section(|coordinator, read_index| {
                coordinator.activation_abandoned(&self.key, self.generation, read_index);
            });
        }
    }
}

/// Generic Single-Writer Coordinator + lock-free read-index registry backed by the
/// Lean-verified `SlotMachine`. The lock and the index come from the [`SlotBackend`] `B`.
pub struct SlotRegistry<K, H, B = DefaultBackend>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
    B: SlotBackend,
{
    shared: Arc<Shared<K, H, B>>,
}

impl<K, H, B> Default for SlotRegistry<K, H, B>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
    B: SlotBackend,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<K, H, B> SlotRegistry<K, H, B>
where
    K: Eq + Hash + Clone,
    H: SlotHandle,
    B: SlotBackend,
{
    /// Creates an empty [`SlotRegistry`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Shared {
                read_index: <B::Index<K, H::Ref> as SlotIndex<K, H::Ref>>::new(),
                coordinator: <B::Lock<Coordinator<K, H, B>> as SlotLock<_>>::new(
                    SlotCoordinator::new(),
                ),
            }),
        }
    }

    /// Returns a live reference for `key`, activating it with `activator` if the key has no
    /// instance. A key whose instance is stopping is activated only after that instance is
    /// released: two instances of one key never exist at the same time.
    ///
    /// Hot path reads directly from `read_index` with zero coordinator lock overhead.
    ///
    /// # Errors
    ///
    /// Returns the error produced by `activator`, or `failure(..)` for a [`SlotFailure`].
    pub async fn get_or_init<F, Fut, E>(
        &self,
        key: &K,
        activator: F,
        failure: impl Fn(SlotFailure) -> E,
    ) -> Result<H::Ref, E>
    where
        F: FnOnce(K, Activation<K, H, B>) -> Fut + Send,
        Fut: Future<Output = Result<Activated<H>, E>> + Send,
    {
        if let Some(item_ref) = self.get_fast(key) {
            return Ok(item_ref);
        }

        let mut activator = Some(activator);

        loop {
            let outcome = self
                .shared
                .section(|coordinator, read_index| coordinator.request(key, read_index));
            match outcome {
                RequestOutcome::Active(item_ref) => return Ok(item_ref),
                RequestOutcome::Wait(rx) => {
                    let woken = <B::Waiters<H::Ref> as SlotWaiters<H::Ref>>::wait(rx).await;
                    if let Some(item_ref) = woken {
                        return Ok(item_ref);
                    }
                }
                RequestOutcome::AwaitRelease(handle) => {
                    if !handle.released().await {
                        return Err(failure(SlotFailure::InstanceStillStopping));
                    }
                }
                RequestOutcome::StartActivation { generation } => {
                    let Some(act) = activator.take() else {
                        self.shared.section(|coordinator, read_index| {
                            coordinator.activation_failed(key, generation, read_index);
                        });
                        return Err(failure(SlotFailure::ActivationCancelled));
                    };
                    return self.activate(key, generation, act, &failure).await;
                }
            }
        }
    }

    async fn activate<F, Fut, E>(
        &self,
        key: &K,
        generation: u64,
        activator: F,
        failure: &impl Fn(SlotFailure) -> E,
    ) -> Result<H::Ref, E>
    where
        F: FnOnce(K, Activation<K, H, B>) -> Fut + Send,
        Fut: Future<Output = Result<Activated<H>, E>> + Send,
    {
        let mut guard = ActivationGuard {
            shared: Arc::clone(&self.shared),
            key: key.clone(),
            generation,
            armed: true,
        };
        let activation = Activation {
            shared: Arc::clone(&self.shared),
            key: key.clone(),
            generation,
        };

        let result = activator(key.clone(), activation).await;
        guard.armed = false;

        match result {
            Ok(activated) => self
                .complete(key, generation, activated)
                .ok_or_else(|| failure(SlotFailure::ActivationCancelled)),
            Err(err) => {
                self.shared.section(|coordinator, read_index| {
                    coordinator.activation_failed(key, generation, read_index);
                });
                Err(err)
            }
        }
    }

    fn complete(&self, key: &K, generation: u64, activated: Activated<H>) -> Option<H::Ref> {
        let handle = match activated {
            Activated::Attached => None,
            Activated::Handle(handle) => Some(handle),
        };
        self.shared.section(|coordinator, read_index| {
            coordinator.activation_succeeded(key, generation, handle, read_index)
        })
    }

    fn get_fast(&self, key: &K) -> Option<H::Ref> {
        let item_ref = self.shared.read_index.get(key)?;
        match H::ref_phase(&item_ref) {
            InstancePhase::Live => Some(item_ref),
            InstancePhase::Stopping | InstancePhase::Released => None,
        }
    }

    /// Removes `key` from both the coordinator and read-index if its instance is released.
    pub fn remove_if_stopped(&self, key: &K) -> Option<H> {
        self.shared
            .section(|coordinator, read_index| coordinator.remove_if_stopped(key, read_index))
    }

    /// How many steps of this registry disagreed with its verified model. Always `0` unless
    /// the registry has a bug; debug builds panic on the first one.
    #[must_use]
    pub fn model_violations(&self) -> u64 {
        self.shared
            .section(|coordinator, _| coordinator.violations())
    }

    /// Returns a consistent snapshot of all instances the registry tracks.
    #[must_use]
    pub fn snapshot_active(&self) -> Vec<Arc<H>> {
        self.shared
            .section(|coordinator, _| coordinator.snapshot_active())
    }
}

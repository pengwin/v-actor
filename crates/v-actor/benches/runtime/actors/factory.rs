use std::marker::PhantomData;

use v_actor::{
    actor::ActorParameters,
    prelude::{Actor, ActorFactory, HandleBy, RuntimeRef, VirtualActor, errors::ActorFactoryError},
};

use super::Worker;

/// Whether the garbage collector tracks the actors, as it does by default.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Gc {
    On,
    Off,
}

/// Creates workers with the default actor parameters, optionally without garbage collection.
pub struct WorkerFactory<V> {
    gc: Gc,
    _virtual_actor: PhantomData<fn() -> V>,
}

impl<V> WorkerFactory<V> {
    pub const fn new(gc: Gc) -> Self {
        Self {
            gc,
            _virtual_actor: PhantomData,
        }
    }
}

impl<V> Clone for WorkerFactory<V> {
    fn clone(&self) -> Self {
        Self::new(self.gc)
    }
}

impl<V> ActorFactory for WorkerFactory<V>
where
    V: VirtualActor<Id = u64, Envelope: HandleBy<Worker<V>>>,
    Worker<V>: Actor<VirtualActor = V>,
{
    type Actor = Worker<V>;

    async fn create(&self, id: u64, _: &RuntimeRef) -> Result<Worker<V>, ActorFactoryError> {
        Ok(Worker::new(id))
    }

    fn parameters(&self) -> ActorParameters {
        let defaults = ActorParameters::default();
        ActorParameters {
            gc_period: defaults.gc_period.filter(|_| self.gc == Gc::On),
            ..defaults
        }
    }
}

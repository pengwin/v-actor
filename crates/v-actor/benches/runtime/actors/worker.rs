use std::marker::PhantomData;

use v_actor::prelude::ActorWithId;

/// The state and behaviour shared by every virtual actor type of the benchmarks. `types.rs`
/// implements the actor traits for each of them.
pub struct Worker<V> {
    id: u64,
    touched: u64,
    _virtual_actor: PhantomData<fn() -> V>,
}

impl<V> Worker<V> {
    pub const fn new(id: u64) -> Self {
        Self {
            id,
            touched: 0,
            _virtual_actor: PhantomData,
        }
    }

    pub const fn touch(&mut self) -> u64 {
        self.touched += 1;
        self.touched
    }
}

impl<V: 'static> ActorWithId<u64> for Worker<V> {
    fn id(&self) -> &u64 {
        &self.id
    }
}

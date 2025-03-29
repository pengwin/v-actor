use std::sync::Arc;

use serde::{Serialize, de::DeserializeOwned};

/// A trait that represents the ID of an actor.
pub trait ActorId:
    Clone + std::fmt::Debug + std::hash::Hash + Eq + Send + Sync + Serialize + DeserializeOwned
{
}

impl ActorId for () {}

impl ActorId for String {}
impl ActorId for Arc<str> {}
impl ActorId for Arc<[u8]> {}

impl ActorId for usize {}
impl ActorId for isize {}
impl ActorId for char {}

impl ActorId for u8 {}
impl ActorId for u16 {}
impl ActorId for u32 {}
impl ActorId for u64 {}
impl ActorId for u128 {}

impl ActorId for i8 {}
impl ActorId for i16 {}
impl ActorId for i32 {}
impl ActorId for i64 {}
impl ActorId for i128 {}

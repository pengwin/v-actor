//! A hash of actor keys that is the same on every node.
//!
//! `std`'s `DefaultHasher` may change between Rust releases and `Hash` implementations may
//! differ between platforms, so neither can decide placement in a cluster whose nodes may run
//! different builds. The key of an actor is hashed instead from bytes: the name of its type
//! and its id serialized as JSON, through 64-bit FNV-1a, and every node gets a score for a
//! key by mixing the key hash with the hash of the node id through the `SplitMix64`
//! finalizer. The owner is the node with the highest score (rendezvous hashing): it does not
//! depend on the order of the nodes in the configuration, and if a node leaves, only the
//! keys it owned move.

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Byte between the type name and the id, which a UTF-8 name never contains.
const SEPARATOR: u8 = 0xff;

fn fnv1a(state: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(state, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
    })
}

/// The `SplitMix64` finalizer: spreads every input bit over the whole output.
const fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Hash of the key of an actor: its type name `actor` and its serialized `id`.
#[must_use]
pub fn key_hash(actor: &str, id: &[u8]) -> u64 {
    let state = fnv1a(FNV_OFFSET, actor.as_bytes());
    fnv1a(fnv1a(state, &[SEPARATOR]), id)
}

/// Hash of a sequence of strings, each followed by a byte that no UTF-8 string contains.
#[must_use]
pub fn strings_hash<'a>(parts: impl IntoIterator<Item = &'a str>) -> u64 {
    parts.into_iter().fold(FNV_OFFSET, |hash, part| {
        fnv1a(fnv1a(hash, part.as_bytes()), &[SEPARATOR])
    })
}

/// Score of the node `node` for a key whose hash is `key`; the highest score owns the key.
#[must_use]
pub fn rendezvous_score(node: &str, key: u64) -> u64 {
    mix(fnv1a(FNV_OFFSET, node.as_bytes()) ^ mix(key))
}

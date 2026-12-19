use rstest::rstest;

use super::{key_hash, rendezvous_score};

/// The values are pinned and match an independent implementation of 64-bit FNV-1a: every node of a cluster, whatever build it runs, must place the
/// same key on the same node, so a change of the hash is a breaking change of the protocol.
#[rstest]
#[case("", b"", 0xaf64_724c_8602_eb6e)]
#[case("counter", b"\"a\"", 0x90a7_3fc0_566c_4221)]
#[case("counter", b"42", 0x16dd_b729_a2f7_9256)]
fn test_key_hash_is_pinned(#[case] actor: &str, #[case] id: &[u8], #[case] expected: u64) {
    assert_eq!(key_hash(actor, id), expected);
}

#[rstest]
#[case("node-a", 0, 0x8299_5e46_723a_0e5f)]
#[case("node-b", 0x0123_4567_89ab_cdef, 0xc380_5327_f9a4_e48c)]
fn test_rendezvous_score_is_pinned(#[case] node: &str, #[case] key: u64, #[case] expected: u64) {
    assert_eq!(rendezvous_score(node, key), expected);
}

/// The separator keeps the type name and the id apart: moving a byte from one to the other
/// gives another key.
#[rstest]
fn test_type_name_and_id_do_not_run_together() {
    assert_ne!(key_hash("ab", b"c"), key_hash("a", b"bc"));
}

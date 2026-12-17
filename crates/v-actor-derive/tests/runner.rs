#![allow(missing_docs)]

use rstest::{fixture, rstest};

use test_log::test;

#[fixture]
fn cases() -> trybuild::TestCases {
    trybuild::TestCases::new()
}

#[rstest]
#[test]
fn tests(#[from(cases)] t: trybuild::TestCases) {
    t.pass("tests/cases/virtual_actor/actor_name.rs");
    t.pass("tests/cases/virtual_actor/actor_id_default.rs");
    t.pass("tests/cases/virtual_actor/actor_id.rs");
    t.pass("tests/cases/virtual_actor/actor_v_core.rs");
    t.pass("tests/cases/virtual_actor/actor_id_attr.rs");
    t.pass("tests/cases/virtual_actor/actor_messages.rs");
    t.pass("tests/cases/virtual_actor/remote_messages.rs");
    t.pass("tests/cases/virtual_actor/actor_messages_with_generics.rs");
    t.pass("tests/cases/virtual_actor/actor_envelope_handle_by.rs");

    t.pass("tests/cases/actor/actor_name.rs");
    t.pass("tests/cases/actor/actor_id_default.rs");
    t.pass("tests/cases/actor/actor_id.rs");
    t.pass("tests/cases/actor/actor_id_attr.rs");
    t.pass("tests/cases/actor/actor_v_core.rs");

    t.pass("tests/cases/message/message_name.rs");
    t.pass("tests/cases/message/message_v_core.rs");
    t.pass("tests/cases/message/message_result_default.rs");
    t.pass("tests/cases/message/message_result.rs");
}

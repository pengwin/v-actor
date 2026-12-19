use bytes::BytesMut;
use rstest::{fixture, rstest};

use super::{Header, Kind, decode, encode_with, route_id};

#[fixture]
fn header() -> Header {
    Header {
        id: 0x0102_0304_0506_0708,
        kind: Kind::Ask,
        route: 0xdead_beef,
    }
}

/// A frame with the payload `payload`.
#[fixture]
fn frame(header: Header) -> Vec<u8> {
    encode_with(header, |mut buf| {
        buf.extend_from_slice(b"payload");
        Ok::<_, ()>(buf)
    })
    .unwrap_or_default()
}

/// What arrived from the connection so far.
#[fixture]
fn received() -> BytesMut {
    BytesMut::new()
}

#[rstest]
fn test_frame_round_trips(header: Header, frame: Vec<u8>, mut received: BytesMut) {
    received.extend_from_slice(&frame);

    let decoded = decode(&mut received).ok().flatten();

    assert!(decoded.is_some());
    if let Some(decoded) = decoded {
        assert_eq!(decoded.header, header);
        assert_eq!(&decoded.payload[..], b"payload");
    }
    assert!(received.is_empty());
}

/// A frame split anywhere is decoded only once all of it arrived, and the next one follows.
#[rstest]
#[case(1)]
#[case(4)]
#[case(17)]
#[case(23)]
fn test_partial_frames_wait_for_the_rest(
    frame: Vec<u8>,
    mut received: BytesMut,
    #[case] split: usize,
) {
    received.extend_from_slice(&frame[..split]);

    assert!(matches!(decode(&mut received), Ok(None)));
    received.extend_from_slice(&frame[split..]);
    received.extend_from_slice(&frame);
    assert!(matches!(decode(&mut received), Ok(Some(_))));
    assert!(matches!(decode(&mut received), Ok(Some(_))));
    assert!(matches!(decode(&mut received), Ok(None)));
}

#[rstest]
#[case(&[0, 0, 0, 0])]
#[case(&[0xff, 0xff, 0xff, 0xff])]
fn test_impossible_lengths_are_rejected(mut received: BytesMut, #[case] bytes: &[u8]) {
    received.extend_from_slice(bytes);
    assert!(decode(&mut received).is_err());
}

#[rstest]
fn test_unknown_kinds_are_rejected(mut frame: Vec<u8>, mut received: BytesMut) {
    frame[12] = 9;
    received.extend_from_slice(&frame);
    assert!(decode(&mut received).is_err());
}

/// Both ends of a connection compute routes and must agree; the names are not symmetric.
#[rstest]
#[case("JournalVirtualActor", "AppendMessage")]
#[case("JournalVirtualActor", "ThreadNameMessage")]
fn test_routes_depend_on_both_names(#[case] actor: &str, #[case] message: &str) {
    assert_eq!(route_id(actor, message), route_id(actor, message));
    assert_ne!(route_id(actor, message), route_id(message, actor));
}

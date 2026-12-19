use bytes::{Buf, Bytes, BytesMut};

/// Bytes of the header: length, request id, kind and route.
pub const HEADER_LEN: usize = 4 + 8 + 1 + 4;

/// Longest frame accepted, so a broken peer cannot make a node allocate without bound.
const MAX_FRAME: usize = 64 << 20;

/// What a frame carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A request of the directory protocol.
    Directory,
    /// The answer to a directory request.
    DirectoryReply,
    /// A message that waits for the reply of the actor.
    Ask,
    /// A message that waits only until the instance accepted it.
    Tell,
    /// The answer to an `Ask` or a `Tell`.
    MessageReply,
    /// The first frame of a connection, from the node that opened it.
    Hello,
    /// The answer to a `Hello`.
    HelloReply,
    /// A message of the consensus on membership.
    Raft,
    /// The answer to a `Raft` frame.
    RaftReply,
}

impl Kind {
    const fn to_u8(self) -> u8 {
        match self {
            Self::Directory => 0,
            Self::DirectoryReply => 1,
            Self::Ask => 2,
            Self::Tell => 3,
            Self::MessageReply => 4,
            Self::Hello => 5,
            Self::HelloReply => 6,
            Self::Raft => 7,
            Self::RaftReply => 8,
        }
    }

    const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Directory),
            1 => Some(Self::DirectoryReply),
            2 => Some(Self::Ask),
            3 => Some(Self::Tell),
            4 => Some(Self::MessageReply),
            5 => Some(Self::Hello),
            6 => Some(Self::HelloReply),
            7 => Some(Self::Raft),
            8 => Some(Self::RaftReply),
            _ => None,
        }
    }
}

/// The fixed part of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// Request id, chosen by the side that sends the request; the answer repeats it.
    pub id: u64,
    /// What the frame carries.
    pub kind: Kind,
    /// For a message, the [`route_id`] of its actor and message type; otherwise zero.
    pub route: u32,
}

/// A frame read from a connection.
#[derive(Debug)]
pub struct Frame {
    pub header: Header,
    pub payload: Bytes,
}

/// Builds a frame: the header, then the payload `fill` appends to the buffer it gets. The
/// length is written once the payload is known, so the payload is encoded straight into the
/// frame.
///
/// # Errors
///
/// Returns the error of `fill`.
pub fn encode_with<E>(
    header: Header,
    fill: impl FnOnce(Vec<u8>) -> Result<Vec<u8>, E>,
) -> Result<Vec<u8>, E> {
    let mut buf = Vec::with_capacity(HEADER_LEN + 64);
    buf.extend_from_slice(&[0; 4]);
    buf.extend_from_slice(&header.id.to_le_bytes());
    buf.push(header.kind.to_u8());
    buf.extend_from_slice(&header.route.to_le_bytes());
    let mut buf = fill(buf)?;
    let len = u32::try_from(buf.len() - 4).unwrap_or(u32::MAX);
    buf[..4].copy_from_slice(&len.to_le_bytes());
    Ok(buf)
}

/// Takes the next complete frame from the front of `buf`, if it holds one.
///
/// # Errors
///
/// Returns an error for a frame that is too long or of an unknown kind: the connection
/// cannot be read further.
pub fn decode(buf: &mut BytesMut) -> std::io::Result<Option<Frame>> {
    let Some(len) = buf.get(..4) else {
        return Ok(None);
    };
    let len = u32::from_le_bytes([len[0], len[1], len[2], len[3]]) as usize;
    if !(HEADER_LEN - 4..=MAX_FRAME).contains(&len) {
        return Err(invalid(format!("frame of {len} bytes")));
    }
    if buf.len() < 4 + len {
        buf.reserve(4 + len - buf.len());
        return Ok(None);
    }
    buf.advance(4);
    let mut frame = buf.split_to(len);
    let id = frame.get_u64_le();
    let kind = frame.get_u8();
    let route = frame.get_u32_le();
    let kind = Kind::from_u8(kind).ok_or_else(|| invalid(format!("frame kind {kind}")))?;
    Ok(Some(Frame {
        header: Header { id, kind, route },
        payload: frame.freeze(),
    }))
}

fn invalid(message: String) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, message)
}

/// The route of the messages `message` of the actor type `actor`.
///
/// It is 32-bit FNV-1a over both names. Both sides compute it, so no table is exchanged; the server rejects two message
/// types with the same route when they are registered.
#[must_use]
pub fn route_id(actor: &str, message: &str) -> u32 {
    const OFFSET: u32 = 0x811c_9dc5;
    const PRIME: u32 = 0x0100_0193;
    actor
        .bytes()
        .chain(std::iter::once(0xff))
        .chain(message.bytes())
        .fold(OFFSET, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(PRIME)
        })
}

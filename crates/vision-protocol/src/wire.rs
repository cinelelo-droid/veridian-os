//! Request decoding, response construction and byte packing.

use crate::{
    LABEL_MAGIC, MAX_ENCODED_BYTES, MAX_FRAGMENT_PAYLOAD, MAX_SESSIONS, OP_CANCEL, OP_DATA,
    OP_FINISH, OP_GET, OP_PING, OP_QUERY, OP_RUN, OP_START, PROTO_VERSION, RESPONSE_BIT,
    STATUS_OK,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtoError {
    BadMagic,
    BadVersion,
    ResponseBitSet,
    MissingResponseBit,
    BadOpcode,
    BadRequest,
    BadLength,
    Overflow,
    BadResult,
}

impl ProtoError {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BadMagic => "bad protocol magic",
            Self::BadVersion => "unsupported protocol version",
            Self::ResponseBitSet => "response bit set on a request",
            Self::MissingResponseBit => "missing response bit",
            Self::BadOpcode => "unknown opcode",
            Self::BadRequest => "malformed request",
            Self::BadLength => "invalid length",
            Self::Overflow => "arithmetic overflow",
            Self::BadResult => "malformed result payload",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataFragment {
    pub session: u32,
    pub index: u16,
    pub offset: u32,
    pub len: usize,
    pub data: [u8; MAX_FRAGMENT_PAYLOAD],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Start {
        total_len: u32,
    },
    Data(DataFragment),
    Finish {
        session: u32,
        total_len: u32,
        crc: u32,
        fragments: u32,
    },
    Run {
        session: u32,
        op: u8,
        params: [u64; 6],
        param_count: u8,
    },
    Query {
        session: u32,
    },
    Get {
        session: u32,
        offset: u32,
        max_len: u32,
    },
    Cancel {
        session: u32,
    },
    Ping,
}

pub fn label(op: u8, response: bool) -> u64 {
    LABEL_MAGIC
        | ((PROTO_VERSION as u64) << 8)
        | if response { RESPONSE_BIT } else { 0 }
        | (op as u64 & 0x7F)
}

pub fn decode_request(label_in: u64, words: &[u64; 8]) -> Result<Request, ProtoError> {
    if label_in & 0xFFFF_FFFF_FFFF_0000 != LABEL_MAGIC {
        return Err(ProtoError::BadMagic);
    }
    let version = ((label_in >> 8) & 0xFF) as u8;
    if version != PROTO_VERSION {
        return Err(ProtoError::BadVersion);
    }
    if label_in & RESPONSE_BIT != 0 {
        return Err(ProtoError::ResponseBitSet);
    }
    let op = (label_in & 0x7F) as u8;
    let session = words[0] as u32;
    match op {
        OP_START => {
            let total_len = words[0] as u32;
            if words[0] >> 32 != 0 || words[1..].iter().any(|&w| w != 0) {
                return Err(ProtoError::BadRequest);
            }
            if total_len == 0 || total_len > MAX_ENCODED_BYTES {
                return Err(ProtoError::BadLength);
            }
            Ok(Request::Start { total_len })
        }
        OP_DATA => {
            if session == 0 {
                return Err(ProtoError::BadRequest);
            }
            let index = ((words[0] >> 32) & 0xFFFF) as u16;
            let len = ((words[0] >> 48) & 0xFF) as usize;
            if words[0] >> 56 != 0 {
                return Err(ProtoError::BadRequest);
            }
            if words[1] >> 32 != 0 {
                return Err(ProtoError::BadRequest);
            }
            if len == 0 || len > MAX_FRAGMENT_PAYLOAD {
                return Err(ProtoError::BadLength);
            }
            let offset = words[1] as u32;
            offset
                .checked_add(len as u32)
                .ok_or(ProtoError::Overflow)?;
            let mut data = [0u8; MAX_FRAGMENT_PAYLOAD];
            let mut bytes = [0u8; 48];
            for (i, chunk) in words[2..8].iter().enumerate() {
                bytes[i * 8..(i + 1) * 8].copy_from_slice(&chunk.to_le_bytes());
            }
            data[..len].copy_from_slice(&bytes[..len]);
            Ok(Request::Data(DataFragment {
                session,
                index,
                offset,
                len,
                data,
            }))
        }
        OP_FINISH => {
            if session == 0 || words[0] >> 32 != 0 {
                return Err(ProtoError::BadRequest);
            }
            let total_len = words[1] as u32;
            let crc = words[2] as u32;
            let fragments = words[3] as u32;
            if words[1] >> 32 != 0
                || words[2] >> 32 != 0
                || words[3] >> 32 != 0
                || words[4..].iter().any(|&w| w != 0)
            {
                return Err(ProtoError::BadRequest);
            }
            Ok(Request::Finish {
                session,
                total_len,
                crc,
                fragments,
            })
        }
        OP_RUN => {
            if session == 0 || words[0] >> 32 != 0 {
                return Err(ProtoError::BadRequest);
            }
            let op_id = (words[1] & 0xFF) as u8;
            let param_count = ((words[1] >> 8) & 0xFF) as u8;
            if param_count > 6 {
                return Err(ProtoError::BadRequest);
            }
            let mut params = [0u64; 6];
            params.copy_from_slice(&words[2..8]);
            if params[param_count as usize..].iter().any(|&w| w != 0) {
                return Err(ProtoError::BadRequest);
            }
            Ok(Request::Run {
                session,
                op: op_id,
                params,
                param_count,
            })
        }
        OP_QUERY | OP_CANCEL => {
            if session == 0
                || words[0] >> 32 != 0
                || words[1..].iter().any(|&w| w != 0)
            {
                return Err(ProtoError::BadRequest);
            }
            if op == OP_QUERY {
                Ok(Request::Query { session })
            } else {
                Ok(Request::Cancel { session })
            }
        }
        OP_GET => {
            if session == 0 || words[0] >> 32 != 0 {
                return Err(ProtoError::BadRequest);
            }
            let offset = words[1] as u32;
            let max_len = words[2] as u32;
            if words[1] >> 32 != 0
                || words[2] >> 32 != 0
                || words[3..].iter().any(|&w| w != 0)
            {
                return Err(ProtoError::BadRequest);
            }
            if max_len == 0 || max_len > 4096 {
                return Err(ProtoError::BadLength);
            }
            Ok(Request::Get {
                session,
                offset,
                max_len,
            })
        }
        OP_PING => {
            if words.iter().any(|&w| w != 0) {
                return Err(ProtoError::BadRequest);
            }
            Ok(Request::Ping)
        }
        _ => Err(ProtoError::BadOpcode),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WireMessage {
    pub label: u64,
    pub words: [u64; 8],
}

impl WireMessage {
    pub const fn new(label: u64, words: [u64; 8]) -> Self {
        Self { label, words }
    }

    pub fn from_parts(label: u64, words: &[u64; 8]) -> Self {
        Self {
            label,
            words: *words,
        }
    }
}

pub fn pack_status_session(status: u16, session: u32) -> u64 {
    status as u64 | ((session as u64) << 16)
}

pub fn unpack_status_session(word: u64) -> (u16, u32) {
    ((word & 0xFFFF) as u16, ((word >> 16) & 0xFFFF_FFFF) as u32)
}

fn msg(op: u8, words: [u64; 8]) -> WireMessage {
    WireMessage::new(label(op, true), words)
}

pub fn start_ack(
    status: u16,
    session: u32,
    max_encoded: u32,
    max_fragment: u32,
    max_sessions: u32,
    max_result: u32,
) -> WireMessage {
    msg(
        OP_START,
        [
            pack_status_session(status, session),
            max_encoded as u64,
            max_fragment as u64,
            max_sessions as u64,
            max_result as u64,
            0,
            0,
            0,
        ],
    )
}

pub fn data_ack(status: u16, session: u32, received: u32, expected: u32, next_seq: u32) -> WireMessage {
    msg(
        OP_DATA,
        [
            pack_status_session(status, session),
            received as u64,
            expected as u64,
            next_seq as u64,
            0,
            0,
            0,
            0,
        ],
    )
}

pub fn finish_ack(
    status: u16,
    session: u32,
    width: u32,
    height: u32,
    format: u8,
    crc: u32,
) -> WireMessage {
    msg(
        OP_FINISH,
        [
            pack_status_session(status, session),
            width as u64,
            height as u64,
            format as u64,
            crc as u64,
            0,
            0,
            0,
        ],
    )
}

#[allow(clippy::too_many_arguments)]
pub fn run_ack(
    status: u16,
    session: u32,
    result_len: u32,
    op: u8,
    elapsed: u64,
    progress: u32,
    reserved: u32,
    session_count: u32,
) -> WireMessage {
    msg(
        OP_RUN,
        [
            pack_status_session(status, session),
            result_len as u64,
            op as u64,
            elapsed & 0xFFFF_FFFF,
            elapsed >> 32,
            progress as u64,
            reserved as u64,
            session_count as u64,
        ],
    )
}

#[allow(clippy::too_many_arguments)]
pub fn query_ack(
    status: u16,
    session: u32,
    state: u16,
    received: u32,
    expected: u32,
    result_len: u32,
    progress: u32,
    reserved: u32,
    session_count: u32,
) -> WireMessage {
    msg(
        OP_QUERY,
        [
            pack_status_session(status, session),
            state as u64,
            received as u64,
            expected as u64,
            result_len as u64,
            progress as u64,
            reserved as u64,
            session_count as u64,
        ],
    )
}

pub fn result_chunk(
    status: u16,
    session: u32,
    offset: u32,
    total: u32,
    data: &[u8; crate::PAYLOAD_BYTES],
    len: usize,
) -> WireMessage {
    let mut words = [0u64; 8];
    words[0] = pack_status_session(status, session);
    words[1] = offset as u64;
    words[2] = len.min(crate::PAYLOAD_BYTES) as u64;
    words[3] = total as u64;
    for i in 0..4 {
        let mut chunk = [0u8; 8];
        chunk.copy_from_slice(&data[i * 8..(i + 1) * 8]);
        words[4 + i] = u64::from_le_bytes(chunk);
    }
    msg(OP_GET, words)
}

pub fn cancel_ack(status: u16, session: u32) -> WireMessage {
    msg(OP_CANCEL, [pack_status_session(status, session), 0, 0, 0, 0, 0, 0, 0])
}

pub fn error_response(op: u8, status: u16, session: u32) -> WireMessage {
    msg(op, [pack_status_session(status, session), 0, 0, 0, 0, 0, 0, 0])
}

pub fn pong(server_boot: u64) -> WireMessage {
    msg(
        OP_PING,
        [
            STATUS_OK as u64,
            PROTO_VERSION as u64,
            MAX_ENCODED_BYTES as u64,
            MAX_FRAGMENT_PAYLOAD as u64,
            MAX_SESSIONS as u64,
            crate::MEMORY_BUDGET_BYTES as u64,
            server_boot,
            0,
        ],
    )
}

/// Decoded response used by the Ring 3 client and host tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Response {
    StartAck {
        status: u16,
        session: u32,
        max_encoded: u32,
        max_fragment: u32,
        max_sessions: u32,
        max_result: u32,
    },
    DataAck {
        status: u16,
        session: u32,
        received: u32,
        expected: u32,
        next_seq: u32,
    },
    FinishAck {
        status: u16,
        session: u32,
        width: u32,
        height: u32,
        format: u8,
        crc: u32,
    },
    RunAck {
        status: u16,
        session: u32,
        result_len: u32,
        op: u8,
        elapsed: u64,
        progress: u32,
        reserved: u32,
        session_count: u32,
    },
    QueryAck {
        status: u16,
        session: u32,
        state: u16,
        received: u32,
        expected: u32,
        result_len: u32,
        progress: u32,
        reserved: u32,
        session_count: u32,
    },
    Chunk {
        status: u16,
        session: u32,
        offset: u32,
        len: usize,
        total: u32,
        data: [u8; crate::PAYLOAD_BYTES],
    },
    CancelAck {
        status: u16,
        session: u32,
    },
    Pong {
        version: u8,
        max_encoded: u32,
        max_fragment: u32,
        max_sessions: u32,
        budget: u32,
        server_boot: u64,
    },
}

pub fn decode_response(label_in: u64, words: &[u64; 8]) -> Result<Response, ProtoError> {
    if label_in & 0xFFFF_FFFF_FFFF_0000 != LABEL_MAGIC {
        return Err(ProtoError::BadMagic);
    }
    if ((label_in >> 8) & 0xFF) as u8 != PROTO_VERSION {
        return Err(ProtoError::BadVersion);
    }
    if label_in & RESPONSE_BIT == 0 {
        return Err(ProtoError::MissingResponseBit);
    }
    let op = (label_in & 0x7F) as u8;
    let (status, session) = unpack_status_session(words[0]);
    match op {
        OP_START => Ok(Response::StartAck {
            status,
            session,
            max_encoded: words[1] as u32,
            max_fragment: words[2] as u32,
            max_sessions: words[3] as u32,
            max_result: words[4] as u32,
        }),
        OP_DATA => Ok(Response::DataAck {
            status,
            session,
            received: words[1] as u32,
            expected: words[2] as u32,
            next_seq: words[3] as u32,
        }),
        OP_FINISH => Ok(Response::FinishAck {
            status,
            session,
            width: words[1] as u32,
            height: words[2] as u32,
            format: words[3] as u8,
            crc: words[4] as u32,
        }),
        OP_RUN => Ok(Response::RunAck {
            status,
            session,
            result_len: words[1] as u32,
            op: words[2] as u8,
            elapsed: words[3] | (words[4] << 32),
            progress: words[5] as u32,
            reserved: words[6] as u32,
            session_count: words[7] as u32,
        }),
        OP_QUERY => Ok(Response::QueryAck {
            status,
            session,
            state: words[1] as u16,
            received: words[2] as u32,
            expected: words[3] as u32,
            result_len: words[4] as u32,
            progress: words[5] as u32,
            reserved: words[6] as u32,
            session_count: words[7] as u32,
        }),
        OP_GET => {
            let len = words[2] as usize;
            if len > crate::PAYLOAD_BYTES {
                return Err(ProtoError::BadLength);
            }
            let mut data = [0u8; crate::PAYLOAD_BYTES];
            let mut bytes = [0u8; crate::PAYLOAD_BYTES];
            for i in 0..4 {
                bytes[i * 8..(i + 1) * 8].copy_from_slice(&words[4 + i].to_le_bytes());
            }
            data[..len].copy_from_slice(&bytes[..len]);
            Ok(Response::Chunk {
                status,
                session,
                offset: words[1] as u32,
                len,
                total: words[3] as u32,
                data,
            })
        }
        OP_CANCEL => Ok(Response::CancelAck { status, session }),
        OP_PING => Ok(Response::Pong {
            version: words[1] as u8,
            max_encoded: words[2] as u32,
            max_fragment: words[3] as u32,
            max_sessions: words[4] as u32,
            budget: words[5] as u32,
            server_boot: words[6],
        }),
        _ => Err(ProtoError::BadOpcode),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start() -> [u64; 8] {
        [1234, 0, 0, 0, 0, 0, 0, 0]
    }

    #[test]
    fn requests_roundtrip_and_validate() {
        let req = decode_request(label(OP_START, false), &start()).unwrap();
        assert_eq!(req, Request::Start { total_len: 1234 });

        let mut w = [0u64; 8];
        w[0] = 7 | (3u64 << 32) | (5u64 << 48);
        w[1] = 96;
        w[2] = 0x0807_0605_0403_0201;
        let req = decode_request(label(OP_DATA, false), &w).unwrap();
        match req {
            Request::Data(f) => {
                assert_eq!(f.session, 7);
                assert_eq!(f.index, 3);
                assert_eq!(f.offset, 96);
                assert_eq!(f.len, 5);
                assert_eq!(&f.data[..5], &[1, 2, 3, 4, 5]);
            }
            _ => panic!("not data"),
        }

        let mut w = [0u64; 8];
        w[0] = 9;
        w[1] = 6 | (2 << 8);
        w[2] = 42;
        w[3] = 43;
        let req = decode_request(label(OP_RUN, false), &w).unwrap();
        match req {
            Request::Run {
                session,
                op,
                params,
                param_count,
            } => {
                assert_eq!((session, op, param_count), (9, 6, 2));
                assert_eq!(&params[..2], &[42, 43]);
            }
            _ => panic!("not run"),
        }
    }

    #[test]
    fn rejects_noncanonical_messages() {
        let mut w = start();
        w[7] = 1;
        assert_eq!(
            decode_request(label(OP_START, false), &w).unwrap_err(),
            ProtoError::BadRequest
        );
        let mut w = [0u64; 8];
        w[0] = 1 | (1u64 << 48); // len 1
        w[1] = 0;
        w[0] |= 1 << 56; // reserved
        assert!(decode_request(label(OP_DATA, false), &w).is_err());
        assert!(decode_request(label(OP_START, true), &start()).is_err());
        assert!(decode_request(0, &start()).is_err());
    }

    #[test]
    fn response_roundtrip() {
        let m = start_ack(STATUS_OK, 0x1234_5678, 100, 48, 3, 4096);
        match decode_response(m.label, &m.words).unwrap() {
            Response::StartAck {
                status,
                session,
                max_encoded,
                max_fragment,
                ..
            } => {
                assert_eq!(status, STATUS_OK);
                assert_eq!(session, 0x1234_5678);
                assert_eq!((max_encoded, max_fragment), (100, 48));
            }
            _ => panic!(),
        }
        let m = data_ack(crate::STATUS_SEQUENCE, 9, 10, 10, 2);
        match decode_response(m.label, &m.words).unwrap() {
            Response::DataAck {
                status,
                received,
                expected,
                next_seq,
                ..
            } => {
                assert_eq!(
                    (status, received, expected, next_seq),
                    (crate::STATUS_SEQUENCE, 10, 10, 2)
                );
            }
            _ => panic!(),
        }
        let data = [7u8; 32];
        let m = result_chunk(STATUS_OK, 9, 32, 64, &data, 32);
        match decode_response(m.label, &m.words).unwrap() {
            Response::Chunk { offset, len, total, data: d, .. } => {
                assert_eq!((offset, len, total), (32, 32, 64));
                assert_eq!(d, data);
            }
            _ => panic!(),
        }
    }
}

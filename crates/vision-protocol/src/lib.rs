//! Versioned wire protocol shared by the vision service and its Ring 3 client.
//!
//! The protocol is carried entirely in the existing 8-word IPC message plus
//! its 64-bit label and up to three capability transfers. There is no shared
//! memory and no pointer dereference across address spaces.
//!
//! ## Label layout
//! ```text
//! bits 63..16  "VISION" ASCII magic (0x564953494F4E)
//! bits 15..8   protocol version (currently 1)
//! bit  7       response flag
//! bits 6..0    opcode
//! ```
//!
//! ## Request/response
//! Every request is a message from the client to the service endpoint. The
//! service replies to the client-provided reply endpoint with a message whose
//! label has bit 7 set. Data fragments carry 48 payload bytes in words 2..7
//! plus a 16-byte header (session, fragment index, length, offset), which is
//! the maximum that fits in one IPC message after the opcode label.
//!
//! This crate performs no I/O and contains no allocation except result
//! decoders, which allocate only after every count has been bounds-checked.

#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod result;
pub mod wire;

pub use result::{
    BoxWire, CharWire, ComponentsWire, EdgesWire, LineWire, OcrWire, ProjectionsWire, StatsWire,
    ThresholdWire, WordWire, parse_components, parse_edges, parse_ocr, parse_projections,
    parse_stats, parse_threshold,
};
pub use wire::{
    DataFragment, ProtoError, Request, Response, WireMessage, data_ack, decode_request,
    cancel_ack, decode_response, error_response, finish_ack, label, pack_status_session, pong, query_ack,
    result_chunk, run_ack, start_ack, unpack_status_session,
};

pub const PROTO_VERSION: u8 = 1;
pub const LABEL_MAGIC: u64 = 0x5649_5349_4F4E_0000;
pub const MAGIC_SHIFT: u32 = 16;
pub const RESPONSE_BIT: u64 = 1 << 7;

pub const OP_START: u8 = 1;
pub const OP_DATA: u8 = 2;
pub const OP_FINISH: u8 = 3;
pub const OP_RUN: u8 = 4;
pub const OP_QUERY: u8 = 5;
pub const OP_GET: u8 = 6;
pub const OP_CANCEL: u8 = 7;
pub const OP_PING: u8 = 8;

/// Opcodes accepted by `OP_RUN`.
pub const RUN_STATS: u8 = 1;
pub const RUN_THRESHOLD: u8 = 2;
pub const RUN_COMPONENTS: u8 = 3;
pub const RUN_PROJECTIONS: u8 = 4;
pub const RUN_OCR: u8 = 5;
pub const RUN_EDGES: u8 = 6;

pub const STATUS_OK: u16 = 0;
pub const STATUS_BAD_LABEL: u16 = 1;
pub const STATUS_BAD_REQUEST: u16 = 2;
pub const STATUS_NO_SESSION: u16 = 3;
pub const STATUS_BAD_STATE: u16 = 4;
pub const STATUS_SEQUENCE: u16 = 5;
pub const STATUS_TOO_LARGE: u16 = 6;
pub const STATUS_BUDGET: u16 = 7;
pub const STATUS_DECODE: u16 = 8;
pub const STATUS_CRC: u16 = 9;
pub const STATUS_UNSUPPORTED_OP: u16 = 10;
pub const STATUS_BAD_PARAM: u16 = 11;
pub const STATUS_RESULT_RANGE: u16 = 12;
pub const STATUS_INTERNAL: u16 = 13;
pub const STATUS_TIMEOUT: u16 = 14;
pub const STATUS_LIMIT_CLIENTS: u16 = 15;
pub const STATUS_SESSION_EXISTS: u16 = 16;
pub const STATUS_BAD_FORMAT: u16 = 17;

pub fn status_name(status: u16) -> &'static str {
    match status {
        STATUS_OK => "OK",
        STATUS_BAD_LABEL => "BAD_LABEL",
        STATUS_BAD_REQUEST => "BAD_REQUEST",
        STATUS_NO_SESSION => "NO_SESSION",
        STATUS_BAD_STATE => "BAD_STATE",
        STATUS_SEQUENCE => "SEQUENCE",
        STATUS_TOO_LARGE => "TOO_LARGE",
        STATUS_BUDGET => "BUDGET",
        STATUS_DECODE => "DECODE",
        STATUS_CRC => "CRC",
        STATUS_UNSUPPORTED_OP => "UNSUPPORTED_OP",
        STATUS_BAD_PARAM => "BAD_PARAM",
        STATUS_RESULT_RANGE => "RESULT_RANGE",
        STATUS_INTERNAL => "INTERNAL",
        STATUS_TIMEOUT => "TIMEOUT",
        STATUS_LIMIT_CLIENTS => "LIMIT_CLIENTS",
        STATUS_SESSION_EXISTS => "SESSION_EXISTS",
        STATUS_BAD_FORMAT => "BAD_FORMAT",
        _ => "UNKNOWN_STATUS",
    }
}

// ── Limits shared by service and client ────────────────────────────────
pub const MAX_ENCODED_BYTES: u32 = 262_144;
pub const MAX_FRAGMENT_PAYLOAD: usize = 48;
pub const MAX_RESULT_BYTES: usize = 131_072;
pub const MAX_IMAGE_PIXELS: usize = 65_536;
pub const MAX_REGIONS: usize = 256;
pub const MAX_CHARS: usize = 2_048;
pub const MAX_TEXT_BYTES: usize = 8_192;
pub const MAX_SESSIONS: usize = 3;
pub const MAX_SESSIONS_PER_OWNER: usize = 2;
pub const MEMORY_BUDGET_BYTES: usize = 1_500_000;

pub const SESSION_STATE_EMPTY: u16 = 0;
pub const SESSION_STATE_RECEIVING: u16 = 1;
pub const SESSION_STATE_READY: u16 = 2;
pub const SESSION_STATE_RESULT: u16 = 3;
pub const SESSION_STATE_FAILED: u16 = 4;

pub fn state_name(state: u16) -> &'static str {
    match state {
        SESSION_STATE_EMPTY => "EMPTY",
        SESSION_STATE_RECEIVING => "RECEIVING",
        SESSION_STATE_READY => "READY",
        SESSION_STATE_RESULT => "RESULT",
        SESSION_STATE_FAILED => "FAILED",
        _ => "UNKNOWN_STATE",
    }
}

pub const PAYLOAD_BYTES: usize = 32;

/// CRC-32 (IEEE 802.3, reflected polynomial 0xEDB88320), incremental.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crc32 {
    state: u32,
}

impl Crc32 {
    pub const fn new() -> Self {
        Self { state: 0xFFFF_FFFF }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        let mut crc = self.state;
        for &b in bytes {
            crc ^= b as u32;
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        self.state = crc;
    }

    pub const fn finalize(self) -> u32 {
        !self.state
    }
}

impl Default for Crc32 {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_standard_vector() {
        let mut c = Crc32::new();
        c.update(b"123456789");
        assert_eq!(c.finalize(), 0xCBF4_3926);
    }
}

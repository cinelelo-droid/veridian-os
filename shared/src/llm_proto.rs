//! Versioned LLM service protocol (separate from the legacy `OP_PROCESS`
//! zero-copy vision path).
//!
//! All messages carry `MessageInfo.label = LLM_PROTO_LABEL`. `word[0]` packs
//! the operation, version and flags; `word[1]` packs the session and request
//! ids. Requests are pull-based: each request yields exactly one response, so
//! the kernel's synchronous endpoint provides natural backpressure.
//!
//! Requests (client -> service) transfer the client's response endpoint as a
//! capability. The service derives authority from the kernel-provided sender
//! TID and from the deposited capability, never from a client id in the
//! message body.

pub const LLM_PROTO_LABEL: u64 = 0x4C4C_4D31; // "LLM1"
pub const LLM_PROTO_VERSION: u32 = 1;

pub const LLM_OP_OPEN: u32 = 1;
pub const LLM_OP_PROMPT: u32 = 2;
pub const LLM_OP_START: u32 = 3;
pub const LLM_OP_NEXT: u32 = 4;
pub const LLM_OP_CANCEL: u32 = 5;
pub const LLM_OP_CLOSE: u32 = 6;

pub const LLM_OP_OPENED: u32 = 0x81;
pub const LLM_OP_PROMPT_ACK: u32 = 0x82;
pub const LLM_OP_TOKEN: u32 = 0x83;
pub const LLM_OP_DONE: u32 = 0x84;
pub const LLM_OP_ERROR: u32 = 0x85;
pub const LLM_OP_CANCELLED: u32 = 0x86;
pub const LLM_OP_CLOSED: u32 = 0x87;

/// Inline prompt bytes per PROMPT message (`words[3..8]`).
pub const LLM_PROMPT_CHUNK_BYTES: usize = 40;
/// Inline token/terminal text bytes per TOKEN/DONE message (`words[3..8]`).
pub const LLM_TEXT_BYTES: usize = 40;
/// Protocol-level prompt bound; the model may impose a smaller token bound.
pub const LLM_MAX_PROMPT_BYTES: usize = 512;

// Error codes. The detail word carries an optional numeric limit.
pub const LLM_ERR_BAD_REQUEST: u32 = 1;
pub const LLM_ERR_BAD_VERSION: u32 = 2;
pub const LLM_ERR_UNAUTHORIZED: u32 = 3;
pub const LLM_ERR_UNKNOWN_SESSION: u32 = 4;
pub const LLM_ERR_STALE_REQUEST: u32 = 5;
pub const LLM_ERR_SESSION_QUOTA: u32 = 6;
pub const LLM_ERR_NO_SLOTS: u32 = 7;
pub const LLM_ERR_PROMPT_TOO_LONG: u32 = 8;
pub const LLM_ERR_PROMPT_INCOMPLETE: u32 = 9;
pub const LLM_ERR_INVALID_UTF8: u32 = 10;
pub const LLM_ERR_CONTEXT_LIMIT: u32 = 11;
pub const LLM_ERR_TOKEN_LIMIT: u32 = 12;
pub const LLM_ERR_INVALID_PARAMS: u32 = 13;
pub const LLM_ERR_RESOURCE: u32 = 14;
pub const LLM_ERR_MODEL: u32 = 15;
pub const LLM_ERR_FINISHED: u32 = 16;
pub const LLM_ERR_INTERNAL: u32 = 17;

// Finish reasons in DONE.
pub const LLM_DONE_EOS: u32 = 1;
pub const LLM_DONE_TOKEN_LIMIT: u32 = 2;
pub const LLM_DONE_CONTEXT_LIMIT: u32 = 3;
pub const LLM_DONE_CANCELLED: u32 = 4;

pub const LLM_FLAG_IN_CALL: u32 = 1 << 0;
pub const LLM_FLAG_ACTIVE: u32 = 1 << 0;

#[inline]
pub const fn word0(op: u32, version: u32, flags: u32) -> u64 {
    (op as u64) | ((version as u64) << 8) | ((flags as u64) << 16)
}

#[inline]
pub const fn word0_op(word: u64) -> u32 {
    (word & 0xFF) as u32
}

#[inline]
pub const fn word0_version(word: u64) -> u32 {
    ((word >> 8) & 0xFF) as u32
}

#[inline]
pub const fn word0_flags(word: u64) -> u32 {
    ((word >> 16) & 0xFFFF_FFFF) as u32
}

#[inline]
pub const fn ids_word(session_id: u32, request_id: u32) -> u64 {
    (session_id as u64) | ((request_id as u64) << 32)
}

#[inline]
pub const fn ids_session(word: u64) -> u32 {
    (word & 0xFFFF_FFFF) as u32
}

#[inline]
pub const fn ids_request(word: u64) -> u32 {
    ((word >> 32) & 0xFFFF_FFFF) as u32
}

/// OPEN payload word 2: max_new in the low 32 bits, declared prompt bytes in
/// bits 32..48.
#[inline]
pub const fn open_limits_word(max_new: u32, prompt_bytes: u16) -> u64 {
    (max_new as u64) | ((prompt_bytes as u64) << 32)
}

#[inline]
pub const fn open_max_new(word: u64) -> u32 {
    (word & 0xFFFF_FFFF) as u32
}

#[inline]
pub const fn open_prompt_bytes(word: u64) -> u16 {
    ((word >> 32) & 0xFFFF) as u16
}

/// OPEN word 3: temperature f32 bits in the low 32 bits.
#[inline]
pub const fn open_temperature_word(temperature: f32) -> u64 {
    temperature.to_bits() as u64
}

#[inline]
pub const fn open_temperature(word: u64) -> f32 {
    f32::from_bits((word & 0xFFFF_FFFF) as u32)
}

#[inline]
pub const fn open_topk_word(top_k: u32) -> u64 {
    top_k as u64
}

#[inline]
pub const fn open_topk(word: u64) -> u32 {
    (word & 0xFFFF_FFFF) as u32
}

/// TOKEN word 2: token id, text length in bits 32..48, flags in 48..64.
#[inline]
pub const fn token_word(token_id: u32, text_len: u16, flags: u16) -> u64 {
    (token_id as u64) | ((text_len as u64) << 32) | ((flags as u64) << 48)
}

#[inline]
pub const fn token_id(word: u64) -> u32 {
    (word & 0xFFFF_FFFF) as u32
}

#[inline]
pub const fn token_text_len(word: u64) -> u16 {
    ((word >> 32) & 0xFFFF) as u16
}

/// DONE word 2: generated count, reason in bits 32..48, final text length
/// in bits 48..64. Final text occupies `words[3..8]`, like TOKEN.
#[inline]
pub const fn done_word(generated: u32, reason: u32, text_len: u16) -> u64 {
    (generated as u64) | ((reason as u64) << 32) | ((text_len as u64) << 48)
}

#[inline]
pub const fn done_generated(word: u64) -> u32 {
    (word & 0xFFFF_FFFF) as u32
}

#[inline]
pub const fn done_reason(word: u64) -> u32 {
    ((word >> 32) & 0xFFFF) as u32
}

#[inline]
pub const fn done_text_len(word: u64) -> u16 {
    ((word >> 48) & 0xFFFF) as u16
}

/// ERROR word 2: code, optional detail in bits 32..64.
#[inline]
pub const fn error_word(code: u32, detail: u32) -> u64 {
    (code as u64) | ((detail as u64) << 32)
}

#[inline]
pub const fn error_code(word: u64) -> u32 {
    (word & 0xFFFF_FFFF) as u32
}

#[inline]
pub const fn error_detail(word: u64) -> u32 {
    ((word >> 32) & 0xFFFF_FFFF) as u32
}

/// Pack up to 40 bytes into a message's `words[3..8]` without allocation.
pub fn put_text(words: &mut [u64; 8], text: &[u8]) -> usize {
    let n = core::cmp::min(text.len(), LLM_TEXT_BYTES);
    for (i, &byte) in text[..n].iter().enumerate() {
        let shift = (i % 8) * 8;
        words[3 + i / 8] |= (byte as u64) << shift;
    }
    n
}

/// Read up to 40 bytes from `words[3..8]`.
pub fn take_text(words: &[u64; 8], len: usize) -> [u8; LLM_TEXT_BYTES] {
    let mut out = [0u8; LLM_TEXT_BYTES];
    let n = core::cmp::min(len, LLM_TEXT_BYTES);
    for i in 0..n {
        let shift = (i % 8) * 8;
        out[i] = ((words[3 + i / 8] >> shift) & 0xFF) as u8;
    }
    out
}

/// OPEN's declared temperature/top-k words are followed by a 64-bit seed.
pub const LLM_OPEN_SEED_WORD: usize = 5;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn op_version_roundtrip() {
        let w = word0(LLM_OP_TOKEN, LLM_PROTO_VERSION, 0xABCD);
        assert_eq!(word0_op(w), LLM_OP_TOKEN);
        assert_eq!(word0_version(w), LLM_PROTO_VERSION);
        assert_eq!(word0_flags(w), 0xABCD);
    }

    #[test]
    fn ids_roundtrip() {
        let w = ids_word(0xDEAD_BEEF, 0x1234_5678);
        assert_eq!(ids_session(w), 0xDEAD_BEEF);
        assert_eq!(ids_request(w), 0x1234_5678);
    }

    #[test]
    fn text_pack_roundtrip() {
        let mut words = [0u64; 8];
        let text = b"hello, incremental tokens";
        let n = put_text(&mut words, text);
        assert_eq!(n, text.len());
        assert_eq!(&take_text(&words, n)[..n], text);
    }

    #[test]
    fn done_and_error_roundtrip() {
        let w = done_word(17, LLM_DONE_TOKEN_LIMIT, 3);
        assert_eq!(done_generated(w), 17);
        assert_eq!(done_reason(w), LLM_DONE_TOKEN_LIMIT);
        assert_eq!(done_text_len(w), 3);
        let w = error_word(LLM_ERR_CONTEXT_LIMIT, 256);
        assert_eq!(error_code(w), LLM_ERR_CONTEXT_LIMIT);
        assert_eq!(error_detail(w), 256);
    }

    #[test]
    fn open_limits_roundtrip() {
        let w = open_limits_word(64, 511);
        assert_eq!(open_max_new(w), 64);
        assert_eq!(open_prompt_bytes(w), 511);
        let w = open_temperature_word(0.75);
        assert_eq!(open_temperature(w), 0.75);
    }
}

//! Byte-level BPE tokenizer (`byte-bpe-v1`).
//!
//! Vocabulary layout is fixed by architecture v1:
//!   id 0 = `<bos>`, id 1 = `<eos>`, ids 2..=257 = the 256 single bytes,
//!   ids 258.. = merge results in rank order.
//! Merges are byte concatenations; encoding is deterministic and bounded.

use alloc::vec::Vec;

use crate::error::{LoadError, TokenError};
use crate::format::{MAX_TOKEN_BYTES, MAX_VOCAB};
use crate::util::try_vec;

pub const PRETOK_BYTE_CLASS_V1: u32 = 1;
pub const SPECIAL_BOS: &[u8] = b"<bos>";
pub const SPECIAL_EOS: &[u8] = b"<eos>";
pub const BASE_VOCAB: usize = 258;
pub const MAX_MERGES: usize = MAX_VOCAB - BASE_VOCAB;
const REPLACEMENT: [u8; 3] = [0xEF, 0xBF, 0xBD];

#[derive(Clone, Copy, Debug)]
struct Pair {
    left: u32,
    right: u32,
    result: u32,
}

#[derive(Debug)]
pub struct Tokenizer {
    tokens: Vec<Vec<u8>>,
    pairs: Vec<Pair>,
    bos_id: u32,
    eos_id: u32,
}

pub struct EncodeScratch {
    syms: Vec<u32>,
}

impl EncodeScratch {
    pub fn new(max_bytes: usize) -> Option<Self> {
        Some(Self {
            syms: try_vec(max_bytes.max(1), 0u32)?,
        })
    }

    pub fn capacity(&self) -> usize {
        self.syms.len()
    }
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, LoadError> {
    let s = bytes.get(offset..offset + 2).ok_or(LoadError::BadVocab)?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, LoadError> {
    let s = bytes.get(offset..offset + 4).ok_or(LoadError::BadVocab)?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn is_letter(b: u8) -> bool {
    b.is_ascii_alphabetic()
}

fn is_digit(b: u8) -> bool {
    b.is_ascii_digit()
}

fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn is_other(b: u8) -> bool {
    !is_letter(b) && !is_digit(b) && !is_space(b)
}

/// `byte-bpe-v1` pre-tokenization: ` ?[A-Za-z]+`, ` ?[0-9]+`,
/// ` ?[^\sA-Za-z0-9]+`, `\s+`. The leading space is consumed only when the
/// next byte begins a letter/digit/other run, matching the trainer.
fn next_chunk(input: &[u8], start: usize) -> (usize, usize) {
    let n = input.len();
    let mut i = start;
    if input[i] == b' ' && i + 1 < n {
        let next = input[i + 1];
        if is_letter(next) || is_digit(next) || is_other(next) {
            i += 1;
        }
    }
    if is_letter(input[i]) {
        while i < n && is_letter(input[i]) {
            i += 1;
        }
    } else if is_digit(input[i]) {
        while i < n && is_digit(input[i]) {
            i += 1;
        }
    } else if is_space(input[i]) {
        while i < n && is_space(input[i]) {
            i += 1;
        }
    } else {
        while i < n && is_other(input[i]) {
            i += 1;
        }
    }
    (start, i)
}

impl Tokenizer {
    pub fn parse(
        section: &[u8],
        expected_vocab: u32,
        bos_id: u32,
        eos_id: u32,
    ) -> Result<(Self, usize), LoadError> {
        let n_special = read_u32(section, 0)? as usize;
        let n_bytes = read_u32(section, 4)? as usize;
        let n_merges = read_u32(section, 8)? as usize;
        let pretok = read_u32(section, 12)?;
        if n_special != 2 || n_bytes != 256 || pretok != PRETOK_BYTE_CLASS_V1 {
            return Err(LoadError::BadVocab);
        }
        if n_merges > MAX_MERGES {
            return Err(LoadError::BadVocab);
        }
        let vocab = BASE_VOCAB
            .checked_add(n_merges)
            .ok_or(LoadError::Overflow { what: "vocab" })?;
        if vocab != expected_vocab as usize {
            return Err(LoadError::BadVocab);
        }
        if bos_id as usize >= vocab || eos_id as usize >= vocab {
            return Err(LoadError::BadVocab);
        }

        let mut pos = 16usize;
        let mut tokens: Vec<Vec<u8>> = Vec::new();
        tokens
            .try_reserve_exact(vocab)
            .map_err(|_| LoadError::OutOfMemory)?;
        for id in 0..vocab {
            let len = read_u16(section, pos)? as usize;
            pos += 2;
            if len == 0 || len > MAX_TOKEN_BYTES {
                return Err(LoadError::BadToken { id });
            }
            let bytes = section
                .get(pos..pos + len)
                .ok_or(LoadError::BadToken { id })?;
            pos += len;
            let mut copy: Vec<u8> = Vec::new();
            copy.try_reserve_exact(len)
                .map_err(|_| LoadError::OutOfMemory)?;
            copy.extend_from_slice(bytes);
            tokens.push(copy);
        }
        if tokens[0] != SPECIAL_BOS || tokens[1] != SPECIAL_EOS {
            return Err(LoadError::BadVocab);
        }
        if bos_id != 0 || eos_id != 1 {
            return Err(LoadError::BadVocab);
        }
        for b in 0..256usize {
            if tokens[2 + b].as_slice() != [b as u8] {
                return Err(LoadError::BadVocab);
            }
        }
        for (id, token) in tokens.iter().enumerate().skip(2) {
            if token.as_slice() == SPECIAL_BOS || token.as_slice() == SPECIAL_EOS {
                return Err(LoadError::BadToken { id });
            }
        }

        let mut pairs: Vec<Pair> = Vec::new();
        pairs
            .try_reserve_exact(n_merges)
            .map_err(|_| LoadError::OutOfMemory)?;
        for rank in 0..n_merges {
            let left = read_u32(section, pos)?;
            let right = read_u32(section, pos + 4)?;
            let result = read_u32(section, pos + 8)?;
            pos += 12;
            let expected_result = (BASE_VOCAB + rank) as u32;
            if result != expected_result || left as usize >= expected_result as usize
                || right as usize >= expected_result as usize
            {
                return Err(LoadError::BadMerges);
            }
            if left as usize >= tokens.len() || right as usize >= tokens.len() {
                return Err(LoadError::BadMerges);
            }
            let mut merged: Vec<u8> = Vec::new();
            let total = tokens[left as usize]
                .len()
                .checked_add(tokens[right as usize].len())
                .ok_or(LoadError::Overflow { what: "token merge" })?;
            if total > MAX_TOKEN_BYTES {
                return Err(LoadError::BadToken { id: result as usize });
            }
            merged
                .try_reserve_exact(total)
                .map_err(|_| LoadError::OutOfMemory)?;
            merged.extend_from_slice(&tokens[left as usize]);
            merged.extend_from_slice(&tokens[right as usize]);
            if merged != tokens[result as usize] {
                return Err(LoadError::BadMerges);
            }
            pairs.push(Pair {
                left,
                right,
                result,
            });
        }
        pairs.sort_unstable_by_key(|p| (p.left, p.right));
        for i in 1..pairs.len() {
            if pairs[i - 1].left == pairs[i].left && pairs[i - 1].right == pairs[i].right {
                return Err(LoadError::BadMerges);
            }
        }

        Ok((
            Self {
                tokens,
                pairs,
                bos_id,
                eos_id,
            },
            pos,
        ))
    }

    /// Build a tokenizer from explicit parts. Used by tests and host tools;
    /// validation is identical to the checkpoint path.
    pub fn from_parts(
        tokens: Vec<Vec<u8>>,
        merges: &[(u32, u32)],
        bos_id: u32,
        eos_id: u32,
    ) -> Result<Self, LoadError> {
        let n_merges = merges.len();
        if n_merges > MAX_MERGES || tokens.len() != BASE_VOCAB + n_merges {
            return Err(LoadError::BadVocab);
        }
        let mut section: Vec<u8> = Vec::new();
        section
            .try_reserve_exact(16 + tokens.len() * 4 + n_merges * 12)
            .map_err(|_| LoadError::OutOfMemory)?;
        section.extend_from_slice(&2u32.to_le_bytes());
        section.extend_from_slice(&256u32.to_le_bytes());
        section.extend_from_slice(&(n_merges as u32).to_le_bytes());
        section.extend_from_slice(&PRETOK_BYTE_CLASS_V1.to_le_bytes());
        for token in &tokens {
            if token.len() > MAX_TOKEN_BYTES || token.is_empty() {
                return Err(LoadError::BadVocab);
            }
            section.extend_from_slice(&(token.len() as u16).to_le_bytes());
            section.extend_from_slice(token);
        }
        for (rank, &(left, right)) in merges.iter().enumerate() {
            let result = (BASE_VOCAB + rank) as u32;
            section.extend_from_slice(&left.to_le_bytes());
            section.extend_from_slice(&right.to_le_bytes());
            section.extend_from_slice(&result.to_le_bytes());
        }
        let (tokenizer, consumed) =
            Self::parse(&section, tokens.len() as u32, bos_id, eos_id)?;
        if consumed != section.len() {
            return Err(LoadError::BadVocab);
        }
        Ok(tokenizer)
    }

    pub fn vocab_size(&self) -> usize {
        self.tokens.len()
    }

    pub fn bos_id(&self) -> u32 {
        self.bos_id
    }

    pub fn eos_id(&self) -> u32 {
        self.eos_id
    }

    pub fn merge_count(&self) -> usize {
        self.pairs.len()
    }

    /// Payload bytes copied into the heap for the vocabulary and pair table
    /// (excluding Vec headers and allocator overhead).
    pub fn heap_bytes(&self) -> usize {
        let tokens: usize = self.tokens.iter().map(|t| t.len()).sum();
        tokens + self.pairs.len() * core::mem::size_of::<Pair>()
    }

    pub fn token_bytes(&self, id: u32) -> Option<&[u8]> {
        self.tokens.get(id as usize).map(|v| v.as_slice())
    }

    pub fn is_special(&self, id: u32) -> bool {
        id == self.bos_id || id == self.eos_id
    }

    fn pair_result(&self, left: u32, right: u32) -> Option<u32> {
        let key = (left, right);
        self.pairs
            .binary_search_by_key(&key, |p| (p.left, p.right))
            .ok()
            .map(|i| self.pairs[i].result)
    }

    /// Encode arbitrary bytes. `out` must be large enough for the
    /// byte-level worst case (`input.len() + 1` when BOS is added).
    pub fn encode(
        &self,
        input: &[u8],
        out: &mut [u32],
        add_bos: bool,
        allow_special: bool,
        scratch: &mut EncodeScratch,
    ) -> Result<usize, TokenError> {
        let worst = input
            .len()
            .checked_add(usize::from(add_bos))
            .ok_or(TokenError::OutputTooSmall {
                need: usize::MAX,
                have: out.len(),
            })?;
        if out.len() < worst {
            return Err(TokenError::OutputTooSmall {
                need: worst,
                have: out.len(),
            });
        }
        if scratch.capacity() < input.len().max(1) {
            return Err(TokenError::OutputTooSmall {
                need: input.len().max(1),
                have: scratch.capacity(),
            });
        }
        let mut written = 0usize;
        if add_bos {
            out[written] = self.bos_id;
            written += 1;
        }
        let mut pos = 0usize;
        while pos < input.len() {
            if allow_special {
                if input[pos..].starts_with(SPECIAL_BOS) {
                    out[written] = self.bos_id;
                    written += 1;
                    pos += SPECIAL_BOS.len();
                    continue;
                }
                if input[pos..].starts_with(SPECIAL_EOS) {
                    out[written] = self.eos_id;
                    written += 1;
                    pos += SPECIAL_EOS.len();
                    continue;
                }
            }
            let mut next = input.len();
            if allow_special {
                for marker in [SPECIAL_BOS, SPECIAL_EOS] {
                    if let Some(rel) = find_subslice(&input[pos..], marker) {
                        if pos + rel < next {
                            next = pos + rel;
                        }
                    }
                }
            }
            let end = next.max(pos + 1).min(input.len());
            written = self.encode_regular(&input[pos..end], out, written, scratch)?;
            pos = end;
        }
        Ok(written)
    }

    pub fn encode_text(
        &self,
        text: &str,
        out: &mut [u32],
        add_bos: bool,
        scratch: &mut EncodeScratch,
    ) -> Result<usize, TokenError> {
        self.encode(text.as_bytes(), out, add_bos, false, scratch)
    }

    fn encode_regular(
        &self,
        chunk_input: &[u8],
        out: &mut [u32],
        mut written: usize,
        scratch: &mut EncodeScratch,
    ) -> Result<usize, TokenError> {
        let mut i = 0usize;
        while i < chunk_input.len() {
            let (start, end) = next_chunk(chunk_input, i);
            let chunk = &chunk_input[start..end];
            if chunk.len() > scratch.capacity() {
                return Err(TokenError::OutputTooSmall {
                    need: chunk.len(),
                    have: scratch.capacity(),
                });
            }
            for (k, &b) in chunk.iter().enumerate() {
                scratch.syms[k] = 2 + b as u32;
            }
            let mut len = chunk.len();
            while len >= 2 {
                let mut best: Option<(usize, u32)> = None;
                for j in 0..len - 1 {
                    if let Some(result) = self.pair_result(scratch.syms[j], scratch.syms[j + 1]) {
                        if best.map_or(true, |(_, r)| result < r) {
                            best = Some((j, result));
                        }
                    }
                }
                let Some((at, result)) = best else { break };
                scratch.syms.copy_within(at + 1..len, at);
                scratch.syms[at] = result;
                len -= 1;
            }
            if written + len > out.len() {
                return Err(TokenError::OutputTooSmall {
                    need: written + len,
                    have: out.len(),
                });
            }
            out[written..written + len].copy_from_slice(&scratch.syms[..len]);
            written += len;
            i = end;
        }
        Ok(written)
    }

    pub fn decode(&self, ids: &[u32], out: &mut [u8], skip_special: bool) -> Result<usize, TokenError> {
        let mut written = 0usize;
        for &id in ids {
            if self.is_special(id) && skip_special {
                continue;
            }
            let bytes = self
                .token_bytes(id)
                .ok_or(TokenError::UnknownToken { id })?;
            let need = written
                .checked_add(bytes.len())
                .ok_or(TokenError::OutputTooSmall {
                    need: usize::MAX,
                    have: out.len(),
                })?;
            if need > out.len() {
                return Err(TokenError::OutputTooSmall {
                    need,
                    have: out.len(),
                });
            }
            out[written..need].copy_from_slice(bytes);
            written = need;
        }
        Ok(written)
    }

    pub fn decode_alloc(&self, ids: &[u32], skip_special: bool) -> Result<Vec<u8>, TokenError> {
        let mut cap = 0usize;
        for &id in ids {
            if self.is_special(id) && skip_special {
                continue;
            }
            let n = self
                .token_bytes(id)
                .ok_or(TokenError::UnknownToken { id })?
                .len();
            cap = cap.checked_add(n).ok_or(TokenError::OutputTooSmall {
                need: usize::MAX,
                have: 0,
            })?;
        }
        let mut out = try_vec(cap, 0u8).ok_or(TokenError::OutputTooSmall { need: cap, have: 0 })?;
        let n = self.decode(ids, &mut out, skip_special)?;
        out.truncate(n);
        Ok(out)
    }
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Streaming UTF-8 decoder for token-by-token generation. Holds back an
/// incomplete trailing sequence; invalid bytes become U+FFFD.
pub struct Utf8Stream {
    pending: [u8; 4],
    pending_len: usize,
    total: u64,
}

impl Default for Utf8Stream {
    fn default() -> Self {
        Self::new()
    }
}

impl Utf8Stream {
    pub const fn new() -> Self {
        Self {
            pending: [0; 4],
            pending_len: 0,
            total: 0,
        }
    }

    pub fn reset(&mut self) {
        self.pending_len = 0;
        self.total = 0;
    }

    pub fn total_bytes(&self) -> u64 {
        self.total
    }

    pub fn has_pending(&self) -> bool {
        self.pending_len != 0
    }

    pub fn push(
        &mut self,
        tokenizer: &Tokenizer,
        id: u32,
        out: &mut [u8],
    ) -> Result<usize, TokenError> {
        let bytes = tokenizer
            .token_bytes(id)
            .ok_or(TokenError::UnknownToken { id })?;
        if tokenizer.is_special(id) {
            return Ok(0);
        }
        let mut buf = [0u8; MAX_TOKEN_BYTES + 4];
        let total = self.pending_len + bytes.len();
        if total > buf.len() {
            return Err(TokenError::OutputTooSmall {
                need: total,
                have: buf.len(),
            });
        }
        buf[..self.pending_len].copy_from_slice(&self.pending[..self.pending_len]);
        buf[self.pending_len..total].copy_from_slice(bytes);
        self.pending_len = 0;

        let mut consumed = 0usize;
        let mut emitted = 0usize;
        while consumed < total {
            match core::str::from_utf8(&buf[consumed..total]) {
                Ok(s) => {
                    let n = s.len();
                    if emitted + n > out.len() {
                        return Err(TokenError::OutputTooSmall {
                            need: emitted + n,
                            have: out.len(),
                        });
                    }
                    out[emitted..emitted + n].copy_from_slice(s.as_bytes());
                    emitted += n;
                    consumed = total;
                }
                Err(err) => {
                    let valid = err.valid_up_to();
                    if valid > 0 {
                        if emitted + valid > out.len() {
                            return Err(TokenError::OutputTooSmall {
                                need: emitted + valid,
                                have: out.len(),
                            });
                        }
                        out[emitted..emitted + valid]
                            .copy_from_slice(&buf[consumed..consumed + valid]);
                        emitted += valid;
                        consumed += valid;
                    }
                    match err.error_len() {
                        Some(n) => {
                            if emitted + REPLACEMENT.len() > out.len() {
                                return Err(TokenError::OutputTooSmall {
                                    need: emitted + REPLACEMENT.len(),
                                    have: out.len(),
                                });
                            }
                            out[emitted..emitted + REPLACEMENT.len()].copy_from_slice(&REPLACEMENT);
                            emitted += REPLACEMENT.len();
                            consumed += n.min(total - consumed);
                        }
                        None => {
                            let rest = total - consumed;
                            if rest > self.pending.len() {
                                return Err(TokenError::OutputTooSmall {
                                    need: rest,
                                    have: self.pending.len(),
                                });
                            }
                            self.pending[..rest].copy_from_slice(&buf[consumed..total]);
                            self.pending_len = rest;
                            consumed = total;
                        }
                    }
                }
            }
        }
        self.total += emitted as u64;
        Ok(emitted)
    }

    /// Flush any incomplete trailing bytes as U+FFFD.
    pub fn finish(&mut self, out: &mut [u8]) -> usize {
        if self.pending_len == 0 {
            return 0;
        }
        self.pending_len = 0;
        let n = REPLACEMENT.len().min(out.len());
        out[..n].copy_from_slice(&REPLACEMENT[..n]);
        self.total += n as u64;
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn byte_tokens() -> Vec<Vec<u8>> {
        let mut tokens = Vec::new();
        tokens.push(SPECIAL_BOS.to_vec());
        tokens.push(SPECIAL_EOS.to_vec());
        for b in 0..=255u8 {
            tokens.push(alloc::vec![b]);
        }
        tokens
    }

    fn tiny_tokenizer() -> Tokenizer {
        let mut tokens = byte_tokens();
        // "ab" -> 258, "abc" -> 259.
        tokens.push(b"ab".to_vec());
        tokens.push(b"abc".to_vec());
        Tokenizer::from_parts(tokens, &[(2 + 97, 2 + 98), (258, 2 + 99)], 0, 1).unwrap()
    }

    #[test]
    fn bytes_roundtrip_and_merges_apply_in_rank_order() {
        let tok = tiny_tokenizer();
        let mut scratch = EncodeScratch::new(16).unwrap();
        let mut ids = [0u32; 16];
        let n = tok.encode(b"abc", &mut ids, false, false, &mut scratch).unwrap();
        assert_eq!(&ids[..n], &[259]);

        let n = tok.encode(b"xabcx", &mut ids, false, false, &mut scratch).unwrap();
        assert_eq!(&ids[..n], &[2 + b'x' as u32, 259, 2 + b'x' as u32]);

        let mut out = [0u8; 16];
        let n = tok.decode(&ids[..n], &mut out, true).unwrap();
        assert_eq!(&out[..n], b"xabcx");
    }

    #[test]
    fn pre_tokenizer_keeps_leading_space_with_word() {
        let tok = tiny_tokenizer();
        let mut scratch = EncodeScratch::new(16).unwrap();
        let mut ids = [0u32; 16];
        let n = tok
            .encode(b" ab", &mut ids, false, false, &mut scratch)
            .unwrap();
        // space + "ab": the leading space cannot merge with 'a', so two tokens.
        assert_eq!(&ids[..n], &[2 + b' ' as u32, 258]);
    }

    #[test]
    fn special_tokens_are_recognised_only_when_enabled() {
        let tok = tiny_tokenizer();
        let mut scratch = EncodeScratch::new(32).unwrap();
        let mut ids = [0u32; 32];
        let n = tok
            .encode(b"x<bos>y", &mut ids, false, true, &mut scratch)
            .unwrap();
        assert_eq!(
            &ids[..n],
            &[2 + b'x' as u32, 0, 2 + b'y' as u32]
        );

        let n = tok
            .encode(b"<bos>", &mut ids, false, false, &mut scratch)
            .unwrap();
        assert!(n > 1);
        assert_eq!(ids[0], 2 + b'<' as u32);
    }

    #[test]
    fn bos_is_prepended() {
        let tok = tiny_tokenizer();
        let mut scratch = EncodeScratch::new(8).unwrap();
        let mut ids = [0u32; 8];
        let n = tok
            .encode(b"abc", &mut ids, true, false, &mut scratch)
            .unwrap();
        assert_eq!(&ids[..n], &[0, 259]);
    }

    #[test]
    fn utf8_stream_holds_partial_sequence() {
        let tok = tiny_tokenizer();
        let mut stream = Utf8Stream::new();
        let mut out = [0u8; 8];
        // Token id for byte 0xC3 alone.
        let c3 = 2 + 0xC3u32;
        let a9 = 2 + 0xA9u32;
        assert_eq!(stream.push(&tok, c3, &mut out).unwrap(), 0);
        assert!(stream.has_pending());
        let n = stream.push(&tok, a9, &mut out).unwrap();
        assert_eq!(&out[..n], "é".as_bytes());
        assert!(!stream.has_pending());
    }

    #[test]
    fn utf8_stream_replaces_invalid_byte() {
        let tok = tiny_tokenizer();
        let mut stream = Utf8Stream::new();
        let mut out = [0u8; 8];
        let ff = 2 + 0xFFu32;
        let n = stream.push(&tok, ff, &mut out).unwrap();
        assert_eq!(&out[..n], &REPLACEMENT);
    }

    #[test]
    fn utf8_stream_flush_replaces_incomplete_tail() {
        let tok = tiny_tokenizer();
        let mut stream = Utf8Stream::new();
        let mut out = [0u8; 8];
        let c3 = 2 + 0xC3u32;
        assert_eq!(stream.push(&tok, c3, &mut out).unwrap(), 0);
        let n = stream.finish(&mut out);
        assert_eq!(&out[..n], &REPLACEMENT);
    }

    #[test]
    fn output_bounds_are_reported() {
        let tok = tiny_tokenizer();
        let mut scratch = EncodeScratch::new(8).unwrap();
        let mut ids = [0u32; 2];
        let err = tok
            .encode(b"abcdef", &mut ids, false, false, &mut scratch)
            .unwrap_err();
        assert_eq!(
            err,
            TokenError::OutputTooSmall {
                need: 6,
                have: 2
            }
        );
    }

    #[test]
    fn invalid_merge_table_is_rejected() {
        let tokens = byte_tokens();
        let err = Tokenizer::from_parts(tokens, &[(2 + 97, 2 + 98)], 0, 1).unwrap_err();
        assert_eq!(err, LoadError::BadVocab);
    }
}

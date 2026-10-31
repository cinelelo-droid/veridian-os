//! Score-merge ("llama"/SentencePiece-style) tokenizer over a borrowed
//! GGUF vocab — the other half of the `tokenizer.ggml.*` surface: models
//! whose vocab ships `scores` (not `merges`) merge by best score, not by
//! merge rank. Encode: prepend the `▁` marker (llama.cpp's
//! add_dummy_prefix convention), map each char to its piece (spaces
//! become `▁`, chars absent from the vocab fall back to `<0xXX>` byte
//! tokens), then repeatedly merge the highest-scoring adjacent pair —
//! the leftmost one on ties, matching llama.cpp's strict-`>` scan.
//! Decode: byte tokens emit their byte, control/unknown/unused types are
//! skipped, normal pieces emit their bytes with `▁`→space.
//!
//! no_std, zero allocation: token strings + scores are borrowed, `syms`
//! and `out` are caller-provisioned.

use crate::error::TokenizerError;
use crate::vocab::VocabIndex;

/// `▁` (U+2581, the SentencePiece space marker) as UTF-8 bytes.
const SPIECE_UNDERLINE: &[u8] = b"\xe2\x96\x81";

/// GGML `token_type` codes this tokenizer's decode acts on.
mod token_type {
    pub const NORMAL: i32 = 1;
    pub const UNKNOWN: i32 = 2;
    pub const CONTROL: i32 = 3;
    pub const USER_DEFINED: i32 = 4;
    pub const UNUSED: i32 = 5;
    pub const BYTE: i32 = 6;
}

/// A borrowed score-merge vocabulary (GGUF `tokenizer.ggml.*` shape for
/// `tokenizer.ggml.model = "llama"`).
pub struct SpmVocab<'a> {
    tokens: &'a [&'a [u8]],
    scores: &'a [f32],
    token_types: Option<&'a [i32]>,
    index: VocabIndex<'a>,
    bos: Option<u32>,
    eos: Option<u32>,
}

impl<'a> SpmVocab<'a> {
    /// `scores[i]` is the merge score of token i; `token_types` (when
    /// present) marks BYTE/CONTROL/UNUSED pieces. Every slice must line
    /// up on the vocab length.
    pub fn new(
        tokens: &'a [&'a [u8]],
        scores: &'a [f32],
        token_types: Option<&'a [i32]>,
        index: VocabIndex<'a>,
        bos: Option<u32>,
        eos: Option<u32>,
    ) -> Result<Self, TokenizerError> {
        if tokens.is_empty() {
            return Err(TokenizerError::VocabEmpty);
        }
        if scores.len() != tokens.len() {
            return Err(TokenizerError::IndexInvalid);
        }
        if let Some(t) = token_types {
            if t.len() != tokens.len() {
                return Err(TokenizerError::IndexInvalid);
            }
        }
        if let VocabIndex::Sorted(idx) = &index {
            if idx.len() != tokens.len() {
                return Err(TokenizerError::IndexInvalid);
            }
            let mut prev: Option<&[u8]> = None;
            for &id in idx.iter() {
                if id as usize >= tokens.len() {
                    return Err(TokenizerError::IndexInvalid);
                }
                if let Some(p) = prev {
                    if p > tokens[id as usize] {
                        return Err(TokenizerError::IndexInvalid);
                    }
                }
                prev = Some(tokens[id as usize]);
            }
        }
        Ok(Self {
            tokens,
            scores,
            token_types,
            index,
            bos,
            eos,
        })
    }

    pub fn len(&self) -> usize {
        self.tokens.len()
    }
    pub fn bos(&self) -> Option<u32> {
        self.bos
    }
    pub fn eos(&self) -> Option<u32> {
        self.eos
    }
    pub fn token_str(&self, id: u32) -> Option<&'a [u8]> {
        self.tokens.get(id as usize).copied()
    }

    /// Token id for `bytes`, or `None`.
    pub fn find_token(&self, bytes: &[u8]) -> Option<u32> {
        match &self.index {
            VocabIndex::Linear => self
                .tokens
                .iter()
                .position(|&t| t == bytes)
                .map(|i| i as u32),
            VocabIndex::Sorted(idx) => idx
                .binary_search_by(|&id| self.tokens[id as usize].cmp(bytes))
                .ok()
                .map(|i| idx[i]),
        }
    }

    /// Token id of `a ++ b`, or `None` — allocation-free concat lookup.
    fn find_concat(&self, a: &[u8], b: &[u8]) -> Option<u32> {
        for (i, t) in self.tokens.iter().enumerate() {
            if t.len() == a.len() + b.len() && t.starts_with(a) && t.ends_with(b) {
                return Some(i as u32);
            }
        }
        None
    }
}

/// Encode + decode over an [`SpmVocab`].
pub struct SpmTokenizer<'a> {
    vocab: SpmVocab<'a>,
}

/// The `<0xNN>` byte-fallback token spelling (uppercase hex — the GGUF
/// llama vocab convention).
fn byte_token_spelling(b: u8, out: &mut [u8; 6]) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    *out = [b'<', b'0', b'x', HEX[(b >> 4) as usize], HEX[(b & 0xf) as usize], b'>'];
}

/// If `s` is exactly a `<0xNN>` spelling, decode its byte.
fn parse_byte_token(s: &[u8]) -> Option<u8> {
    if s.len() != 6 || !s.starts_with(b"<0x") || s[5] != b'>' {
        return None;
    }
    let hi = (s[3] as char).to_digit(16)?;
    let lo = (s[4] as char).to_digit(16)?;
    Some((hi * 16 + lo) as u8)
}

/// Length of the UTF-8 char starting at `bytes[0]` (1 on
/// continuation/invalid bytes — the caller then treats it as a lone
/// byte for the fallback path).
fn utf8_char_len(b0: u8) -> usize {
    if b0 < 0x80 {
        1
    } else if b0 >= 0xc0 && b0 < 0xe0 {
        2
    } else if b0 >= 0xe0 && b0 < 0xf0 {
        3
    } else if b0 >= 0xf0 {
        4
    } else {
        1
    }
}

impl<'a> SpmTokenizer<'a> {
    pub fn new(vocab: SpmVocab<'a>) -> Self {
        Self { vocab }
    }

    pub fn vocab(&self) -> &SpmVocab<'a> {
        &self.vocab
    }

    /// Encode `text` into `out` (BOS first when set and `add_bos`).
    /// `syms` must hold `text.len() + 1` symbols (worst case: one piece
    /// per input byte, plus the prepended `▁`). Returns ids written.
    pub fn encode_into(
        &self,
        text: &[u8],
        syms: &mut [u32],
        out: &mut [u32],
        add_bos: bool,
    ) -> Result<usize, TokenizerError> {
        // Worst-case symbol count: the dummy `▁` + one per input byte.
        if syms.len() < text.len() + 1 {
            return Err(TokenizerError::BufferTooSmall);
        }
        let mut n = 0usize;
        let push = |tok: u32, syms: &mut [u32], n: &mut usize| {
            syms[*n] = tok;
            *n += 1;
        };
        let underline = self
            .vocab
            .find_token(SPIECE_UNDERLINE)
            .ok_or(TokenizerError::ByteTokenMissing { byte: b' ' })?;
        push(underline, syms, &mut n);

        let mut i = 0usize;
        while i < text.len() {
            let b = text[i];
            if b == b' ' {
                push(underline, syms, &mut n);
                i += 1;
                continue;
            }
            let clen = utf8_char_len(b).min(text.len() - i);
            let chunk = &text[i..i + clen];
            if let Some(tok) = self.vocab.find_token(chunk) {
                push(tok, syms, &mut n);
                i += clen;
                continue;
            }
            // Byte fallback — each raw byte becomes its `<0xNN>` piece.
            for &bb in chunk {
                let mut sp = [0u8; 6];
                byte_token_spelling(bb, &mut sp);
                let tok = self
                    .vocab
                    .find_token(&sp)
                    .ok_or(TokenizerError::ByteTokenMissing { byte: bb })?;
                push(tok, syms, &mut n);
            }
            i += clen;
        }

        // Score-merge loop: the best adjacent pair (highest score of the
        // merged piece; leftmost wins ties) collapses, repeat to fixpoint.
        loop {
            let mut best: Option<(f32, u32, usize)> = None; // (score, merged, pos)
            for j in 0..n.saturating_sub(1) {
                let (a, b) = (syms[j] as usize, syms[j + 1] as usize);
                if a >= self.vocab.len() || b >= self.vocab.len() {
                    continue;
                }
                if let Some(m) =
                    self.vocab
                        .find_concat(self.vocab.tokens[a], self.vocab.tokens[b])
                {
                    let s = self.vocab.scores[m as usize];
                    if best.map_or(true, |(bs, _, _)| s > bs) {
                        best = Some((s, m, j));
                    }
                }
            }
            let Some((_, merged, j)) = best else { break };
            syms[j] = merged;
            syms.copy_within(j + 2..n, j + 1);
            n -= 1;
        }

        let mut out_len = 0usize;
        if add_bos {
            if let Some(bos) = self.vocab.bos() {
                if out_len >= out.len() {
                    return Err(TokenizerError::BufferTooSmall);
                }
                out[out_len] = bos;
                out_len += 1;
            }
        }
        if out_len + n > out.len() {
            return Err(TokenizerError::BufferTooSmall);
        }
        out[out_len..out_len + n].copy_from_slice(&syms[..n]);
        Ok(out_len + n)
    }

    /// Decode `ids` into `out` as raw bytes: BYTE pieces emit their
    /// byte, CONTROL/UNKNOWN/UNUSED pieces and BOS/EOS ids are skipped,
    /// everything else emits its string with `▁`→space. Returns bytes
    /// written.
    pub fn decode_into(&self, ids: &[u32], out: &mut [u8]) -> Result<usize, TokenizerError> {
        let mut len = 0usize;
        for &id in ids {
            let s = self
                .vocab
                .token_str(id)
                .ok_or(TokenizerError::TokenIdOutOfRange { id })?;
            let ty = self
                .vocab
                .token_types
                .and_then(|t| t.get(id as usize).copied())
                .unwrap_or(token_type::NORMAL);
            match ty {
                token_type::CONTROL | token_type::UNKNOWN | token_type::UNUSED => continue,
                token_type::BYTE => {
                    let b = parse_byte_token(s)
                        .ok_or(TokenizerError::TokenIdOutOfRange { id })?;
                    if len >= out.len() {
                        return Err(TokenizerError::BufferTooSmall);
                    }
                    out[len] = b;
                    len += 1;
                    continue;
                }
                token_type::NORMAL | token_type::USER_DEFINED => {}
                _ => continue,
            }
            if Some(id) == self.vocab.bos() || Some(id) == self.vocab.eos() {
                continue;
            }
            // Normal/user piece: `▁` decodes to a literal space.
            let mut i = 0usize;
            while i < s.len() {
                if s[i..].starts_with(SPIECE_UNDERLINE) {
                    if len >= out.len() {
                        return Err(TokenizerError::BufferTooSmall);
                    }
                    out[len] = b' ';
                    len += 1;
                    i += SPIECE_UNDERLINE.len();
                } else {
                    if len >= out.len() {
                        return Err(TokenizerError::BufferTooSmall);
                    }
                    out[len] = s[i];
                    len += 1;
                    i += 1;
                }
            }
        }
        Ok(len)
    }
}

//! The BPE encode/decode engine. Encode: pretokenize → each byte becomes its
//! byte-level token → repeatedly merge the lowest-rank adjacent pair (all
//! occurrences, left to right — the GPT-2 order). Decode: concatenate token
//! strings and un-encode the byte-level alphabet.

use crate::bytes::{byte_to_char, char_to_byte};
use crate::error::TokenizerError;
use crate::pretok::{piece_ranges, PretokenizerKind};
use crate::vocab::BpeVocab;

pub struct BpeTokenizer<'a> {
    vocab: BpeVocab<'a>,
    pretok: PretokenizerKind,
}

impl<'a> BpeTokenizer<'a> {
    pub fn new(vocab: BpeVocab<'a>, pretok: PretokenizerKind) -> Self {
        Self { vocab, pretok }
    }

    pub fn vocab(&self) -> &BpeVocab<'a> {
        &self.vocab
    }

    /// Encode `text` into `out`. `syms` is scratch (≥ the byte length of the
    /// largest pretokenized piece); `out` receives token ids and is where a
    /// BOS lands first when the vocab declares one. Returns ids written.
    pub fn encode_into(
        &self,
        text: &[u8],
        syms: &mut [u32],
        out: &mut [u32],
        add_bos: bool,
    ) -> Result<usize, TokenizerError> {
        let text = core::str::from_utf8(text).map_err(|_| TokenizerError::InvalidUtf8)?;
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

        let mut enc_err: Option<TokenizerError> = None;
        piece_ranges(text, self.pretok, |piece| {
            if enc_err.is_some() {
                return;
            }
            match self.encode_piece(piece, syms) {
                Ok(n) => {
                    if out_len + n > out.len() {
                        enc_err = Some(TokenizerError::BufferTooSmall);
                        return;
                    }
                    out[out_len..out_len + n].copy_from_slice(&syms[..n]);
                    out_len += n;
                }
                Err(e) => enc_err = Some(e),
            }
        });
        if let Some(e) = enc_err {
            return Err(e);
        }
        Ok(out_len)
    }

    /// Encode one pretokenized piece: map bytes to byte-level tokens, then run
    /// the merge loop. Returns symbol count in `syms`.
    fn encode_piece(&self, piece: &str, syms: &mut [u32]) -> Result<usize, TokenizerError> {
        let bytes = piece.as_bytes();
        if bytes.len() > syms.len() {
            return Err(TokenizerError::BufferTooSmall);
        }
        let mut tmp = [0u8; 4];
        let mut len = 0usize;
        for &b in bytes {
            let n = byte_to_char(b).encode_utf8(&mut tmp).len();
            let tok = self
                .vocab
                .find_token(&tmp[..n])
                .ok_or(TokenizerError::ByteTokenMissing { byte: b })?;
            syms[len] = tok;
            len += 1;
        }

        loop {
            // best pair = lowest merge rank among adjacent symbols
            let mut best: Option<(u32, usize)> = None; // (rank, pos)
            for i in 0..len.saturating_sub(1) {
                if let Some(rule) = self.vocab.find_merge(syms[i], syms[i + 1]) {
                    if best.map_or(true, |(r, _)| rule.rank < r) {
                        best = Some((rule.rank, i));
                    }
                }
            }
            let Some((_, pos)) = best else { break };
            let (l, r) = (syms[pos], syms[pos + 1]);
            let rule = self.vocab.find_merge(l, r).unwrap(); // just found it
            // merge every non-overlapping occurrence of (l, r), left to right
            let mut i = 0usize;
            let mut w = 0usize;
            while i < len {
                if i + 1 < len && syms[i] == l && syms[i + 1] == r {
                    syms[w] = rule.merged;
                    w += 1;
                    i += 2;
                } else {
                    syms[w] = syms[i];
                    w += 1;
                    i += 1;
                }
            }
            len = w;
        }
        Ok(len)
    }

    /// Decode `ids` into `out` (raw bytes; usually UTF-8 text). Tokens not in
    /// the byte alphabet (e.g. special `<|…|>` strings) pass through verbatim.
    /// Returns bytes written.
    pub fn decode_into(&self, ids: &[u32], out: &mut [u8]) -> Result<usize, TokenizerError> {
        let mut len = 0usize;
        for &id in ids {
            let s = self
                .vocab
                .token_str(id)
                .ok_or(TokenizerError::TokenIdOutOfRange { id })?;
            match core::str::from_utf8(s) {
                Ok(st) => {
                    for c in st.chars() {
                        if let Some(b) = char_to_byte(c) {
                            if len >= out.len() {
                                return Err(TokenizerError::BufferTooSmall);
                            }
                            out[len] = b;
                            len += 1;
                        } else {
                            let mut tmp = [0u8; 4];
                            let enc = c.encode_utf8(&mut tmp).as_bytes();
                            if len + enc.len() > out.len() {
                                return Err(TokenizerError::BufferTooSmall);
                            }
                            out[len..len + enc.len()].copy_from_slice(enc);
                            len += enc.len();
                        }
                    }
                }
                Err(_) => {
                    // token string isn't UTF-8 — emit raw bytes verbatim
                    if len + s.len() > out.len() {
                        return Err(TokenizerError::BufferTooSmall);
                    }
                    out[len..len + s.len()].copy_from_slice(s);
                    len += s.len();
                }
            }
        }
        Ok(len)
    }
}

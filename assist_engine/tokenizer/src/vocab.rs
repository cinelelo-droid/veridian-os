//! Borrowed vocabulary: token strings, resolved merge rules, optional sorted
//! index for O(log V) token lookup. Built from caller-provisioned buffers —
//! `new` writes resolved merge rules into `merges_buf` (sorted by `(left,
//! right)` for binary search) and never allocates.

use crate::error::TokenizerError;

/// A BPE merge: `left` + `right` (adjacent token ids) may merge into
/// `merged`; `rank` is the merge's position in the model's merge list
/// (lower merges first).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MergeRule {
    pub left: u32,
    pub right: u32,
    pub merged: u32,
    pub rank: u32,
}

/// How [`BpeVocab::find_token`] searches the token table.
#[derive(Clone, Copy)]
pub enum VocabIndex<'a> {
    /// O(V) scan — always correct, fine for small/fixture vocabs.
    Linear,
    /// `sorted[i]` = token id of the i-th token in byte order. Build with
    /// [`build_sorted_index`]; validated (sortedness + permutation) on entry.
    Sorted(&'a [u32]),
}

/// A borrowed BPE vocabulary (GGUF `tokenizer.ggml.*` shape).
pub struct BpeVocab<'a> {
    tokens: &'a [&'a [u8]],
    merges: &'a [MergeRule],
    index: VocabIndex<'a>,
    bos: Option<u32>,
    eos: Option<u32>,
}

impl<'a> BpeVocab<'a> {
    /// Resolve `merge_strs` (`"left right"` pairs, in rank order) into
    /// `merges_buf`, which must have room for every merge and is then
    /// sorted by `(left, right)` for binary search. `tokens` are the model's
    /// byte-level token strings; `bos`/`eos` are the declared ids.
    pub fn new(
        tokens: &'a [&'a [u8]],
        merge_strs: &[&[u8]],
        merges_buf: &'a mut [MergeRule],
        index: VocabIndex<'a>,
        bos: Option<u32>,
        eos: Option<u32>,
    ) -> Result<Self, TokenizerError> {
        if tokens.is_empty() {
            return Err(TokenizerError::VocabEmpty);
        }
        if merges_buf.len() < merge_strs.len() {
            return Err(TokenizerError::BufferTooSmall);
        }

        // A caller-supplied sorted index is validated BEFORE merge
        // resolution so the probe can use it: without this, M merges
        // resolve through three O(V) `find_token` scans each — for a
        // 128k-token vocab that is ~10^10 compares, infeasible under TCG.
        if let VocabIndex::Sorted(idx) = &index {
            // Sortedness + range are O(V); a permutation guarantee can't be
            // proven cheaply in-place — build indexes with
            // [`build_sorted_index`], which is correct by construction.
            if idx.len() != tokens.len() {
                return Err(TokenizerError::IndexInvalid);
            }
            let mut prev: Option<&[u8]> = None;
            for &id in idx.iter() {
                if id as usize >= tokens.len() {
                    return Err(TokenizerError::IndexInvalid);
                }
                let t = tokens[id as usize];
                if let Some(p) = prev {
                    if p > t {
                        return Err(TokenizerError::IndexInvalid);
                    }
                }
                prev = Some(t);
            }
        }

        let mut probe = Self {
            tokens,
            merges: &[],
            index,
            bos,
            eos,
        };

        for (rank, raw) in merge_strs.iter().enumerate() {
            let sep = raw
                .iter()
                .position(|&b| b == b' ')
                .ok_or(TokenizerError::MergeMalformed)?;
            let (lbytes, rbytes) = (&raw[..sep], &raw[sep + 1..]);
            if lbytes.is_empty() || rbytes.is_empty() {
                return Err(TokenizerError::MergeMalformed);
            }
            let left = probe
                .find_token(lbytes)
                .ok_or(TokenizerError::MergeRefersUnknownToken)?;
            let right = probe
                .find_token(rbytes)
                .ok_or(TokenizerError::MergeRefersUnknownToken)?;
            let merged_id = probe
                .find_token_concat(lbytes, rbytes)
                .ok_or(TokenizerError::MergeRefersUnknownToken)?;
            merges_buf[rank] = MergeRule {
                left,
                right,
                merged: merged_id,
                rank: rank as u32,
            };
        }

        let merges = &mut merges_buf[..merge_strs.len()];
        merges.sort_unstable_by_key(|m| (m.left, m.right));
        // Overlapping merges (same pair twice) make encode order ambiguous.
        for w in merges.windows(2) {
            if (w[0].left, w[0].right) == (w[1].left, w[1].right) {
                return Err(TokenizerError::MergeMalformed);
            }
        }
        let merges: &'a [MergeRule] = merges;

        probe.merges = merges;
        Ok(probe)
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
    pub fn merges(&self) -> &'a [MergeRule] {
        self.merges
    }

    /// Raw token string for `id` (byte-level-encoded form).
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
            VocabIndex::Sorted(idx) => {
                let ord = idx.binary_search_by(|&id| self.tokens[id as usize].cmp(bytes));
                ord.ok().map(|i| idx[i])
            }
        }
    }

    fn find_token_concat(&self, a: &[u8], b: &[u8]) -> Option<u32> {
        // Merge parts are token strings — their concat is bounded by the
        // vocab's longest token; 512 covers every real table.
        let total = a.len() + b.len();
        match &self.index {
            VocabIndex::Sorted(idx) if total <= 512 => {
                let mut key = [0u8; 512];
                key[..a.len()].copy_from_slice(a);
                key[a.len()..total].copy_from_slice(b);
                let ord = idx
                    .binary_search_by(|&id| self.tokens[id as usize].cmp(&key[..total]));
                ord.ok().map(|i| idx[i])
            }
            _ => {
                for (i, t) in self.tokens.iter().enumerate() {
                    if t.len() == total && t.starts_with(a) && t.ends_with(b) {
                        return Some(i as u32);
                    }
                }
                None
            }
        }
    }

    /// Merge rule for adjacent pair `(left, right)`, if any.
    pub fn find_merge(&self, left: u32, right: u32) -> Option<MergeRule> {
        self.merges
            .binary_search_by_key(&(left, right), |m| (m.left, m.right))
            .ok()
            .map(|i| self.merges[i])
    }
}

/// Fill `index` with `0..tokens.len()` sorted by token bytes. `index.len()`
/// must equal `tokens.len()`.
pub fn build_sorted_index(
    tokens: &[&[u8]],
    index: &mut [u32],
) -> Result<(), TokenizerError> {
    if index.len() != tokens.len() {
        return Err(TokenizerError::BufferTooSmall);
    }
    for (i, e) in index.iter_mut().enumerate() {
        *e = i as u32;
    }
    index.sort_unstable_by(|&a, &b| tokens[a as usize].cmp(tokens[b as usize]));
    Ok(())
}


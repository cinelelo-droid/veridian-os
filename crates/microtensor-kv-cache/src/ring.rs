use crate::error::KvCacheError;
use crate::layout::{KvLayout, KvShape};
use crate::planner::KvStorageType;
use crate::storage::KvElement;

/// A continuous, token-granular circular Key-Value cache.
/// Ideal for single agents with a fixed context window.
///
/// Write/visibility contract (F-KVCACHE-1-1, F-KVCACHE-1-2,
/// F-KVCACHE-1-5):
///
/// * `push_token` is a per-(layer, head) micro-write. One token is
///   `layers * kv_heads` slices, and they MUST arrive in strictly
///   lexicographic `(layer, head)` order — layer outer, head inner —
///   starting at `(0, 0)`. Any other coordinate is refused with
///   `PushOrderViolation`; a begun token cannot be abandoned except
///   via `clear()`.
/// * Once its first slice lands, a token is *in flight*: it occupies
///   the newest logical index (`len_tokens() - 1`) and is readable at
///   exactly the `(layer, head)` coordinates already pushed this
///   step. A read at a coordinate not yet pushed refuses
///   `SliceNotCommitted` rather than answering with stale bytes — so
///   a per-layer attention pass (`push (l, *)`, then read layer `l`)
///   sees the current token's own slice, while reads that would tear
///   across the write seam never silently succeed.
/// * Eviction is token-atomic: on a full ring the oldest token stops
///   answering the moment the in-flight push begins, and the
///   in-flight token takes the newest logical position. No logical
///   index ever returns one token's K/V beside another token's slice
///   of the same cell.
/// * `push_full_token` is the all-at-once arm. It refuses
///   `PushOrderViolation` while a per-slice token is in flight —
///   mixing the two arms mid-token is ambiguous by shape.
#[derive(Debug)]
pub struct RingKvCache<'a, T> {
    layout: KvLayout,
    keys: &'a mut [T],
    values: &'a mut [T],
    head_token: usize,
    /// Committed (fully written) token count. Readers addressing the
    /// in-flight token go through `len_tokens()`, which folds the
    /// in-flight index into the visible count.
    len_tokens: usize,
    /// Absolute index the next completed token gets — a monotonic
    /// counter that never saturates and never wraps short of
    /// usize::MAX (F-LLM-1-2); at usize::MAX itself the completing
    /// push is refused with `InvariantViolation` instead of wrapping
    /// or panicking (F-KVCACHE-1-11). Unlike `len_tokens`/`head_token`
    /// it stays unique across evictions, so wrap-allowed callers can
    /// derive RoPE `pos` from it.
    pos_head: usize,
    /// Slices of the in-flight token already pushed this step — the
    /// ordering cursor (F-KVCACHE-1-5). `0` means no token in flight;
    /// the next `push_token` must name coordinate
    /// `(inflight_slices / kv_heads, inflight_slices % kv_heads)`.
    inflight_slices: usize,
}

impl<'a, T: Copy + Default> RingKvCache<'a, T> {
    pub fn new(
        shape: KvShape,
        keys: &'a mut [T],
        values: &'a mut [T],
    ) -> Result<Self, KvCacheError> {
        let layout = KvLayout::new(shape)?;
        let req = KvLayout::required_len(shape)?;
        if keys.len() < req || values.len() < req {
            return Err(KvCacheError::BufferTooSmall);
        }
        Ok(Self {
            layout,
            keys,
            values,
            head_token: 0,
            len_tokens: 0,
            pos_head: 0,
            inflight_slices: 0,
        })
    }

    pub fn capacity_tokens(&self) -> usize {
        self.layout.shape.capacity_tokens
    }

    pub fn per_token_len(&self) -> usize {
        self.layout.shape.layers * self.layout.shape.kv_heads * self.layout.shape.head_dim
    }

    pub fn shape(&self) -> KvShape {
        self.layout.shape
    }

    /// Number of logical token positions a reader may address — the
    /// committed count plus the in-flight token while one exists. The
    /// last index then names the in-flight token, whose already-pushed
    /// (layer, head) slices are readable and whose unwritten slices
    /// refuse `SliceNotCommitted` (F-KVCACHE-1-1). Occupancy count —
    /// saturating: it stops at `capacity_tokens` once the ring is full
    /// while `head_token` keeps wrapping (m-G-2) — on a full ring the
    /// oldest token is evicted as the in-flight push begins, so the
    /// count never exceeds capacity. It is NEVER an absolute sequence index:
    /// wrap-allowed callers must not derive `pos` from this — the
    /// eviction-safe position is [`Self::pos_head`].
    pub fn len_tokens(&self) -> usize {
        if self.inflight_slices != 0 && self.len_tokens < self.capacity_tokens() {
            self.len_tokens + 1
        } else {
            self.len_tokens
        }
    }

    /// Absolute sequence index the next completed token gets — the
    /// monotonic position `len_tokens` can't provide under wrap
    /// (F-LLM-1-2). Readers needing the eviction position — RoPE
    /// `pos` — derive it from this; it counts completed token
    /// pushes, not stored slots.
    pub fn pos_head(&self) -> usize {
        self.pos_head
    }

    pub fn is_empty(&self) -> bool {
        self.len_tokens() == 0
    }

    /// Committed-window saturation: true once `len_tokens` (committed)
    /// has reached capacity. An in-flight token does not make a
    /// not-yet-full ring report full — its slot is already accounted
    /// for in `len_tokens()`.
    pub fn is_full(&self) -> bool {
        self.len_tokens == self.capacity_tokens()
    }

    pub fn clear(&mut self) {
        self.len_tokens = 0;
        self.head_token = 0;
        self.pos_head = 0;
        self.inflight_slices = 0;
    }

    /// Writes one (layer, head) slice of the current in-flight token.
    /// Pushes for a token must cover every slice in lexicographic
    /// `(layer, head)` order starting at `(0, 0)`; the last slice
    /// `(layers-1, kv_heads-1)` commits the token. Returns the
    /// physical slot the slice was written to.
    pub fn push_token(
        &mut self,
        layer: usize,
        head: usize,
        key: &[T],
        value: &[T],
    ) -> Result<usize, KvCacheError> {
        if layer >= self.layout.shape.layers {
            return Err(KvCacheError::LayerOutOfRange);
        }
        if head >= self.layout.shape.kv_heads {
            return Err(KvCacheError::HeadOutOfRange);
        }
        if key.len() != self.layout.shape.head_dim || value.len() != self.layout.shape.head_dim {
            return Err(KvCacheError::DimensionMismatch);
        }

        let kv_heads = self.layout.shape.kv_heads;
        if layer != self.inflight_slices / kv_heads || head != self.inflight_slices % kv_heads {
            return Err(KvCacheError::PushOrderViolation);
        }

        // The usize::MAX horizon refuses before any state moves — a
        // refused push never leaves written cells or a wedged
        // in-flight cursor behind.
        let next_pos = self
            .pos_head
            .checked_add(1)
            .ok_or(KvCacheError::InvariantViolation)?;

        let slot = self.head_token;
        let range = self.layout.vector_range(layer, head, slot)?;

        self.keys[range.clone()].copy_from_slice(key);
        self.values[range].copy_from_slice(value);

        self.inflight_slices += 1;
        if self.inflight_slices == self.layout.shape.layers * kv_heads {
            self.commit_token(next_pos);
        }

        Ok(slot)
    }

    /// Whole-token atomic write arm. Refuses `PushOrderViolation` if a
    /// per-slice `push_token` sequence is mid-flight. Returns the
    /// physical slot written.
    pub fn push_full_token(&mut self, keys: &[T], values: &[T]) -> Result<usize, KvCacheError> {
        if self.inflight_slices != 0 {
            return Err(KvCacheError::PushOrderViolation);
        }
        let expected_len = self.per_token_len();
        if keys.len() != expected_len || values.len() != expected_len {
            return Err(KvCacheError::TokenShapeMismatch);
        }

        // Same horizon refusal, before any state moves.
        let next_pos = self
            .pos_head
            .checked_add(1)
            .ok_or(KvCacheError::InvariantViolation)?;

        let slot = self.head_token;
        let shape = self.shape();
        let head_dim = shape.head_dim;

        for layer in 0..shape.layers {
            for head in 0..shape.kv_heads {
                let input_offset = (layer * shape.kv_heads + head) * head_dim;
                let input_range = input_offset..(input_offset + head_dim);
                let dest_range = self.layout.vector_range(layer, head, slot)?;

                self.keys[dest_range.clone()].copy_from_slice(&keys[input_range.clone()]);
                self.values[dest_range].copy_from_slice(&values[input_range]);
            }
        }

        self.commit_token(next_pos);

        Ok(slot)
    }

    /// Commit the token whose slices all landed: the committed count
    /// grows (saturating at capacity), the write head wraps, and the
    /// absolute position counter advances to `next_pos` — the value the
    /// caller checked before any state moved, so commit itself is
    /// infallible. On a full ring this completes the eviction the
    /// in-flight push already made visible.
    fn commit_token(&mut self, next_pos: usize) {
        if self.len_tokens < self.capacity_tokens() {
            self.len_tokens += 1;
        }
        self.head_token = (self.head_token + 1) % self.capacity_tokens();
        self.pos_head = next_pos;
        self.inflight_slices = 0;
    }

    fn logical_to_physical(
        &self,
        layer: usize,
        head: usize,
        logical_token_index: usize,
    ) -> Result<usize, KvCacheError> {
        if logical_token_index >= self.len_tokens() {
            return Err(KvCacheError::TokenOutOfRange);
        }
        if self.inflight_slices != 0 && logical_token_index == self.len_tokens() - 1 {
            // The in-flight token lives at the newest logical index.
            // Only its already-pushed (layer, head) slices may be
            // read — the rest refuse instead of leaking stale bytes
            // (F-KVCACHE-1-1).
            if layer >= self.layout.shape.layers {
                return Err(KvCacheError::LayerOutOfRange);
            }
            if head >= self.layout.shape.kv_heads {
                return Err(KvCacheError::HeadOutOfRange);
            }
            if layer * self.layout.shape.kv_heads + head >= self.inflight_slices {
                return Err(KvCacheError::SliceNotCommitted);
            }
            return Ok(self.head_token);
        }
        if self.len_tokens < self.capacity_tokens() {
            Ok(logical_token_index)
        } else {
            // Full ring. While a token is in flight the slot at
            // `head_token` is already the incoming token, so the
            // committed window starts one slot past it — the victim
            // is unreachable the moment its first slice is
            // overwritten (F-KVCACHE-1-2).
            let base = if self.inflight_slices != 0 {
                (self.head_token + 1) % self.capacity_tokens()
            } else {
                self.head_token
            };
            Ok((base + logical_token_index) % self.capacity_tokens())
        }
    }

    pub fn get_key(
        &self,
        layer: usize,
        head: usize,
        logical_token_index: usize,
    ) -> Result<&[T], KvCacheError> {
        let slot = self.logical_to_physical(layer, head, logical_token_index)?;
        let range = self.layout.vector_range(layer, head, slot)?;
        Ok(&self.keys[range])
    }

    pub fn get_value(
        &self,
        layer: usize,
        head: usize,
        logical_token_index: usize,
    ) -> Result<&[T], KvCacheError> {
        let slot = self.logical_to_physical(layer, head, logical_token_index)?;
        let range = self.layout.vector_range(layer, head, slot)?;
        Ok(&self.values[range])
    }

    /// Drives `pos_head` to a chosen value so tests can exercise the
    /// usize::MAX horizon refusal without 2^64 pushes.
    #[cfg(test)]
    pub fn force_pos_head_for_testing(&mut self, pos: usize) {
        self.pos_head = pos;
    }
}

impl<'a, T: KvElement> RingKvCache<'a, T> {
    pub fn storage_type(&self) -> KvStorageType {
        T::STORAGE_TYPE
    }

    pub fn bytes_per_element(&self) -> usize {
        T::BYTES_PER_ELEMENT
    }
}

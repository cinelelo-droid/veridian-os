use crate::error::KvCacheError;
use crate::layout::{KvLayout, KvShape};
use crate::planner::KvStorageType;
use crate::storage::KvElement;

/// A handle to one sequence slot. Carries the slot's mint epoch so a
/// handle that outlives its activation can never alias a recycled
/// slot (F-KVCACHE-1-3): `start_sequence`/`end_sequence` bump the
/// slot's `generation`, and every operation refuses a mismatched
/// handle with `InvalidSequence`. Obtain handles from
/// `start_sequence`/`fork_sequence_prefix`; `SequenceId` values
/// fabricated by hand only ever work when the caller copied the live
/// slot's generation out of `sequence_states` (host-owned memory) —
/// a `generation: 0` fabrication hits `resolve()`'s never-minted
/// sentinel and a copied post-end epoch answers `SequenceInactive`,
/// so no hand-made handle observes a resolved-but-inactive slot
/// (R-KVCACHE-R1-1).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SequenceId {
    pub slot: usize,
    pub generation: u64,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SequenceEvictionPolicy {
    StopWhenFull,
    SlidingWindow,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MultiSeqKvConfig {
    pub shape: KvShape,
    pub block_size: usize,
    pub max_sequences: usize,
    pub max_blocks_per_sequence: usize,
    pub total_physical_blocks: usize,
    pub eviction_policy: SequenceEvictionPolicy,
}

impl MultiSeqKvConfig {
    pub fn validate(&self) -> Result<(), KvCacheError> {
        if self.shape.layers == 0
            || self.shape.kv_heads == 0
            || self.shape.head_dim == 0
            || self.shape.capacity_tokens == 0
        {
            return Err(KvCacheError::InvalidShape);
        }
        if self.block_size == 0 {
            return Err(KvCacheError::InvalidMultiSeqConfig);
        }
        if self.shape.capacity_tokens % self.block_size != 0 {
            return Err(KvCacheError::InvalidMultiSeqConfig);
        }
        if self.max_sequences == 0 {
            return Err(KvCacheError::InvalidMultiSeqConfig);
        }
        if self.max_blocks_per_sequence == 0 {
            return Err(KvCacheError::InvalidMultiSeqConfig);
        }
        if self.max_blocks_per_sequence != self.shape.capacity_tokens / self.block_size {
            return Err(KvCacheError::InvalidMultiSeqConfig);
        }
        if self.total_physical_blocks == 0 {
            return Err(KvCacheError::InvalidMultiSeqConfig);
        }
        if self.total_physical_blocks < self.max_blocks_per_sequence {
            return Err(KvCacheError::InvalidMultiSeqConfig);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct SequenceState {
    /// Whether the sequence is currently usable — set at mint, cleared
    /// by `end_sequence()` immediately before its generation bump. The
    /// only flip therefore retires every live handle, so a handle that
    /// survives `resolve()` matched the live generation and always
    /// observes `active == true` — `resolve()` gates on the bit itself,
    /// so the `SequenceInactive` arms in the methods below are
    /// defense-in-depth, unreachable while that invariant holds
    /// (R-KVCACHE-REV-1-3). The single exception that gate now covers:
    /// a fabrication carrying a slot's CURRENT post-end epoch resolves
    /// on generation and is refused `SequenceInactive` inside
    /// `resolve()` — distinct from a never-minted `generation: 0`
    /// fabrication's `InvalidSequence` (R-KVCACHE-R1-1).
    pub active: bool,
    pub len_tokens: usize,
    pub head_token: usize,
    pub block_count: usize,
    /// Mint epoch of the slot's current/latest activation
    /// (F-KVCACHE-1-3). Bumped with wrapping add on every
    /// `start_sequence`/`end_sequence`; `u64` wrap is a 2^64-recycle
    /// horizon, unreachable on any real workload. Generation 0 is the
    /// never-minted sentinel — the first mint bumps the slot to 1, so
    /// `resolve()` refuses a gen-0 handle outright (R-KVCACHE-R1-1).
    pub generation: u64,
    /// Absolute index the next completed token of this sequence gets
    /// — the eviction-safe position `len_tokens` cannot provide once
    /// the sequence wraps (F-KVCACHE-1-6, same contract as
    /// `RingKvCache::pos_head`). A forked sequence starts at
    /// `prefix_tokens`, the position of the token after the shared
    /// prefix.
    pub pos_head: usize,
}

/// A multi-sequence Key-Value cache that dynamically allocates and isolates
/// physical blocks across multiple logical sequences.
pub struct MultiSeqKvCache<'a, T> {
    config: MultiSeqKvConfig,
    layout: KvLayout,
    keys: &'a mut [T],
    values: &'a mut [T],
    sequence_block_table: &'a mut [usize],
    sequence_states: &'a mut [SequenceState],
    free_block_stack: &'a mut [usize],
    free_block_count: usize,
    block_ref_counts: Option<&'a mut [u16]>,
}

impl<'a, T: Copy + Default> MultiSeqKvCache<'a, T> {
    pub fn new(
        config: MultiSeqKvConfig,
        keys: &'a mut [T],
        values: &'a mut [T],
        sequence_block_table: &'a mut [usize],
        sequence_states: &'a mut [SequenceState],
        free_block_stack: &'a mut [usize],
    ) -> Result<Self, KvCacheError> {
        Self::new_internal(
            config,
            keys,
            values,
            sequence_block_table,
            sequence_states,
            free_block_stack,
            None,
        )
    }

    /// Constructs the cache with reference counting enabled, unlocking the ability
    /// to share prefixes via `fork_sequence_prefix`.
    pub fn new_with_ref_counts(
        config: MultiSeqKvConfig,
        keys: &'a mut [T],
        values: &'a mut [T],
        sequence_block_table: &'a mut [usize],
        sequence_states: &'a mut [SequenceState],
        free_block_stack: &'a mut [usize],
        block_ref_counts: &'a mut [u16],
    ) -> Result<Self, KvCacheError> {
        Self::new_internal(
            config,
            keys,
            values,
            sequence_block_table,
            sequence_states,
            free_block_stack,
            Some(block_ref_counts),
        )
    }

    fn new_internal(
        config: MultiSeqKvConfig,
        keys: &'a mut [T],
        values: &'a mut [T],
        sequence_block_table: &'a mut [usize],
        sequence_states: &'a mut [SequenceState],
        free_block_stack: &'a mut [usize],
        mut block_ref_counts: Option<&'a mut [u16]>,
    ) -> Result<Self, KvCacheError> {
        config.validate()?;

        let per_token_len = config.shape.layers * config.shape.kv_heads * config.shape.head_dim;
        let physical_capacity_tokens = config
            .total_physical_blocks
            .checked_mul(config.block_size)
            .ok_or(KvCacheError::MemoryPlanOverflow)?;

        let mut layout_shape = config.shape;
        layout_shape.capacity_tokens = physical_capacity_tokens;
        let layout = KvLayout::new(layout_shape)?;

        let req_elements = physical_capacity_tokens
            .checked_mul(per_token_len)
            .ok_or(KvCacheError::MemoryPlanOverflow)?;

        if keys.len() < req_elements || values.len() < req_elements {
            return Err(KvCacheError::BufferTooSmall);
        }

        let required_table_len = config
            .max_sequences
            .checked_mul(config.max_blocks_per_sequence)
            .ok_or(KvCacheError::MemoryPlanOverflow)?;

        if sequence_block_table.len() < required_table_len {
            return Err(KvCacheError::BlockTableTooSmall);
        }

        if sequence_states.len() < config.max_sequences {
            return Err(KvCacheError::BufferTooSmall);
        }

        if free_block_stack.len() < config.total_physical_blocks {
            return Err(KvCacheError::BufferTooSmall);
        }

        if let Some(ref mut ref_counts) = block_ref_counts {
            if ref_counts.len() < config.total_physical_blocks {
                return Err(KvCacheError::BufferTooSmall);
            }
            for rc in ref_counts.iter_mut() {
                *rc = 0;
            }
        }

        for state in sequence_states.iter_mut() {
            *state = SequenceState::default();
        }

        for entry in sequence_block_table.iter_mut() {
            *entry = usize::MAX;
        }

        for i in 0..config.total_physical_blocks {
            free_block_stack[i] = i;
        }

        Ok(Self {
            config,
            layout,
            keys,
            values,
            sequence_block_table,
            sequence_states,
            free_block_stack,
            free_block_count: config.total_physical_blocks,
            block_ref_counts,
        })
    }

    pub fn config(&self) -> MultiSeqKvConfig {
        self.config
    }

    pub fn max_sequences(&self) -> usize {
        self.config.max_sequences
    }

    pub fn total_physical_blocks(&self) -> usize {
        self.config.total_physical_blocks
    }

    pub fn free_physical_blocks(&self) -> usize {
        self.free_block_count
    }

    pub fn active_sequences(&self) -> usize {
        self.sequence_states.iter().filter(|s| s.active).count()
    }

    /// Resolve a handle to its slot: out-of-range slots, stale
    /// generations, and generation 0 — the never-minted sentinel — all
    /// refuse `InvalidSequence` (a recycled slot never answers for a
    /// previous activation's handle, F-KVCACHE-1-3), while a generation
    /// match on an inactive slot refuses `SequenceInactive` — reachable
    /// only by a fabrication carrying the slot's current post-end
    /// epoch, so `resolve()` distinguishes never-minted from ended
    /// fabrications (R-KVCACHE-R1-1): the only `active = false` write rides a generation bump,
    /// and this gate re-checks the bit itself — so
    /// a resolved handle always observes `active == true` — and every
    /// `SequenceInactive` arm past this gate is belt-and-suspenders
    /// (R-KVCACHE-REV-1-3).
    fn resolve(&self, sequence_id: SequenceId) -> Result<usize, KvCacheError> {
        let sid = sequence_id.slot;
        if sid >= self.config.max_sequences {
            return Err(KvCacheError::InvalidSequence);
        }
        // Generation 0 is the never-minted sentinel — every mint is a
        // `checked_add` that refuses the u64::MAX horizon rather than
        // wrapping to 0 (R-KVCACHE-R2-2), so a gen-0 handle is always
        // a fabrication on a slot that was never activated; it refuses
        // `InvalidSequence` rather than resolving to an inactive slot.
        if sequence_id.generation == 0 {
            return Err(KvCacheError::InvalidSequence);
        }
        if sequence_id.generation != self.sequence_states[sid].generation {
            return Err(KvCacheError::InvalidSequence);
        }
        // The generation matched an inactive slot — only a fabrication
        // carrying the slot's current post-end epoch lands here; it
        // answers `SequenceInactive`, distinct from the never-minted
        // sentinel's `InvalidSequence` (R-KVCACHE-R1-1).
        if !self.sequence_states[sid].active {
            return Err(KvCacheError::SequenceInactive);
        }
        Ok(sid)
    }

    /// Activate a sequence slot and mint its authoritative handle.
    /// The slot's generation is bumped so every handle minted by an
    /// earlier activation goes stale the moment this returns.
    pub fn start_sequence(&mut self, slot: usize) -> Result<SequenceId, KvCacheError> {
        if slot >= self.config.max_sequences {
            return Err(KvCacheError::InvalidSequence);
        }
        if self.sequence_states[slot].active {
            return Err(KvCacheError::SequenceAlreadyActive);
        }

        // Never wrap to the never-minted sentinel: at the u64::MAX
        // horizon the slot refuses typed instead of minting a dead
        // epoch 0 (R-KVCACHE-R2-2). The slot stays inactive — the
        // refusal precedes every write below.
        let generation = self.sequence_states[slot]
            .generation
            .checked_add(1)
            .ok_or(KvCacheError::InvariantViolation)?;
        self.sequence_states[slot] = SequenceState {
            active: true,
            len_tokens: 0,
            head_token: 0,
            block_count: 0,
            generation,
            pos_head: 0,
        };

        Ok(SequenceId { slot, generation })
    }

    pub fn end_sequence(&mut self, sequence_id: SequenceId) -> Result<(), KvCacheError> {
        // Price the retiring bump before `clear_sequence` moves a
        // single byte — at the u64::MAX horizon the refusal is dry,
        // never a wrap into the never-minted sentinel (R-KVCACHE-R2-2).
        let sid = self.resolve(sequence_id)?;
        if self.sequence_states[sid].generation == u64::MAX {
            return Err(KvCacheError::InvariantViolation);
        }
        self.clear_sequence(sequence_id)?;
        self.sequence_states[sid].active = false;
        // Retire the handle's epoch: it stops resolving immediately,
        // before the slot is ever re-minted (F-KVCACHE-1-3).
        self.sequence_states[sid].generation = self.sequence_states[sid]
            .generation
            .checked_add(1)
            .ok_or(KvCacheError::InvariantViolation)?;
        Ok(())
    }

    pub fn clear_sequence(&mut self, sequence_id: SequenceId) -> Result<(), KvCacheError> {
        let sid = self.resolve(sequence_id)?;
        if !self.sequence_states[sid].active {
            return Err(KvCacheError::SequenceInactive);
        }

        let block_count = self.sequence_states[sid].block_count;
        let table_offset = sid * self.config.max_blocks_per_sequence;

        for i in 0..block_count {
            let p_block = self.sequence_block_table[table_offset + i];
            if p_block != usize::MAX {
                let mut return_to_pool = true;
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    if ref_counts[p_block] > 0 {
                        ref_counts[p_block] -= 1;
                    }
                    if ref_counts[p_block] > 0 {
                        return_to_pool = false;
                    }
                }
                if return_to_pool {
                    self.free_block_stack[self.free_block_count] = p_block;
                    self.free_block_count += 1;
                }
                self.sequence_block_table[table_offset + i] = usize::MAX;
            }
        }

        self.sequence_states[sid].len_tokens = 0;
        self.sequence_states[sid].head_token = 0;
        self.sequence_states[sid].block_count = 0;
        self.sequence_states[sid].pos_head = 0;

        Ok(())
    }

    pub fn ref_counts_enabled(&self) -> bool {
        self.block_ref_counts.is_some()
    }

    pub fn block_ref_count(&self, physical_block: usize) -> Result<u16, KvCacheError> {
        if physical_block >= self.config.total_physical_blocks {
            // A caller-supplied index out of range is an input error,
            // not broken internal state (F-KVCACHE-1-8).
            return Err(KvCacheError::BlockOutOfRange);
        }
        if let Some(ref ref_counts) = self.block_ref_counts {
            Ok(ref_counts[physical_block])
        } else {
            Err(KvCacheError::RefCountsUnavailable)
        }
    }

    /// Transactionally shares a block-aligned prefix from a `source`
    /// sequence to an inactive `target` sequence. Returns the target's
    /// minted handle.
    /// `prefix_tokens` must be nonzero and block-aligned; a fully-shared
    /// sequence is writable — pushes that wrap into shared blocks
    /// unshare them copy-on-write (F-KVCACHE-1-7). When the source is
    /// full and its wrapped head is not block-aligned, the logical
    /// prefix straddles physical block boundaries, so the fork copies it
    /// token-wise into fresh pool blocks instead of sharing a rotated
    /// window — `OutOfPhysicalBlocks` when the pool can't cover the
    /// copy (R-KVCACHE-REV-1-2). Every source table entry the fork
    /// consumes — and, for the copy leg, every block about to be
    /// popped — is bounded against the physical pool before any
    /// mutation runs: a corrupt entry answers `InvariantViolation`,
    /// never an unchecked `ref_counts` index or a half-written mint
    /// (R-KVCACHE-R1-2/-3). The bound lives inside the translation
    /// itself — the raw entry is checked before its product is formed
    /// (R-KVCACHE-R2-1) — the share leg's refcount pressure is counted
    /// for the whole set, duplicates included (R-KVCACHE-R2-3), and
    /// the target's mint epoch is priced before the mutation pass so
    /// a u64::MAX-horizon refusal never wraps to the sentinel
    /// (R-KVCACHE-R2-2).
    pub fn fork_sequence_prefix(
        &mut self,
        source: SequenceId,
        target_slot: usize,
        prefix_tokens: usize,
    ) -> Result<SequenceId, KvCacheError> {
        if !self.ref_counts_enabled() {
            return Err(KvCacheError::RefCountsUnavailable);
        }

        let sid = self.resolve(source)?;
        let tid = target_slot;

        if tid >= self.config.max_sequences {
            return Err(KvCacheError::InvalidSequence);
        }

        if !self.sequence_states[sid].active {
            return Err(KvCacheError::SequenceInactive);
        }

        if self.sequence_states[tid].active {
            return Err(KvCacheError::SequenceAlreadyActive);
        }

        if prefix_tokens == 0 {
            // An empty prefix would mint an active sequence sharing
            // nothing — a zero-token fork is refused, not silently
            // equivalent to `start_sequence` (F-KVCACHE-1-7).
            return Err(KvCacheError::EmptyPrefix);
        }

        if prefix_tokens > self.sequence_states[sid].len_tokens {
            return Err(KvCacheError::PrefixTooLong);
        }

        if prefix_tokens > self.config.shape.capacity_tokens {
            return Err(KvCacheError::PrefixTooLong);
        }

        if prefix_tokens % self.config.block_size != 0 {
            return Err(KvCacheError::PrefixLengthNotBlockAligned);
        }

        let blocks_to_share = prefix_tokens / self.config.block_size;
        let tgt_table_offset = tid * self.config.max_blocks_per_sequence;

        let src_is_full = self.sequence_states[sid].len_tokens == self.config.shape.capacity_tokens;
        let src_head = self.sequence_states[sid].head_token;

        // Whole blocks can be shared only when the source's logical
        // prefix lands on physical block boundaries — always true for
        // a partial source (its blocks hold tokens 0..len in order),
        // and for a full source only when its wrapped head is
        // block-aligned. A wrapped source with an unaligned head holds
        // its prefix straddling block boundaries, and sharing those
        // blocks would install a rotated window — that shape copies
        // the prefix token-wise into fresh pool blocks instead.
        let share_whole_blocks = !src_is_full || src_head % self.config.block_size == 0;

        // Validation pass — the block set the target will name is
        // derived from the source's logical→physical translation (the
        // same mapping the read path uses), and a copy fork refuses
        // dry before any mutation runs. Every translated slot is
        // bounded against the physical pool up front: a corrupt table
        // entry answers `InvariantViolation` here instead of reaching
        // `ref_counts` unchecked (R-KVCACHE-R1-2), so the share leg's
        // refcount bump below is never an out-of-range index.
        for i in 0..blocks_to_share {
            let slot =
                self.logical_to_physical_token_slot(source, i * self.config.block_size)?;
            let p_block = slot / self.config.block_size;
            if p_block >= self.config.total_physical_blocks {
                return Err(KvCacheError::InvariantViolation);
            }
            if share_whole_blocks {
                if let Some(ref ref_counts) = self.block_ref_counts {
                    // Compositional bound: the mutation leg bumps this
                    // cell once per occurrence in the share set — count
                    // the whole-leg increment so duplicate table
                    // entries naming one block refuse dry instead of
                    // wrapping the cell mid-leg (R-KVCACHE-R2-3).
                    let mut incoming = 0usize;
                    for j in 0..blocks_to_share {
                        let peer = self
                            .logical_to_physical_token_slot(source, j * self.config.block_size)?
                            / self.config.block_size;
                        if peer == p_block {
                            incoming += 1;
                        }
                    }
                    let incoming = u16::try_from(incoming)
                        .map_err(|_| KvCacheError::RefCountOverflow)?;
                    if ref_counts[p_block].checked_add(incoming).is_none() {
                        return Err(KvCacheError::RefCountOverflow);
                    }
                }
            }
        }
        if !share_whole_blocks && self.free_block_count < blocks_to_share {
            return Err(KvCacheError::OutOfPhysicalBlocks);
        }
        if !share_whole_blocks {
            // An unaligned source head spreads the prefix across
            // physical block boundaries the per-block probes above do
            // not revisit — bound every token's translated slot before
            // a single block pops, so a corrupt table entry refuses
            // dry instead of escaping as a mid-copy `TokenOutOfRange`
            // over popped blocks and a half-written unminted target
            // (R-KVCACHE-R1-3). The blocks about to be popped are
            // host memory too — bound the pop set so the copy leg's
            // per-pop refcount write is never an unchecked index
            // either.
            for token in 0..prefix_tokens {
                let slot = self.logical_to_physical_token_slot(source, token)?;
                if slot / self.config.block_size >= self.config.total_physical_blocks {
                    return Err(KvCacheError::InvariantViolation);
                }
            }
            for i in 0..blocks_to_share {
                if self.free_block_stack[self.free_block_count - 1 - i]
                    >= self.config.total_physical_blocks
                {
                    return Err(KvCacheError::InvariantViolation);
                }
            }
        }

        // The target mint's epoch is priced before the mutation pass —
        // at the u64::MAX horizon the refusal is dry, never a wrap to
        // the never-minted sentinel for a handle that could never
        // resolve (R-KVCACHE-R2-2).
        let target_generation = self.sequence_states[tid]
            .generation
            .checked_add(1)
            .ok_or(KvCacheError::InvariantViolation)?;

        // Mutation pass. Every table/stack index and arena range below
        // was covered by the validation pass, so no `?` in either leg
        // can fire on the state this call observed — the copy leg is
        // transactional (R-KVCACHE-R1-3).
        if share_whole_blocks {
            for i in 0..blocks_to_share {
                let slot = self
                    .logical_to_physical_token_slot(source, i * self.config.block_size)?;
                let p_block = slot / self.config.block_size;
                self.sequence_block_table[tgt_table_offset + i] = p_block;
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    ref_counts[p_block] += 1;
                }
            }
        } else {
            for i in 0..blocks_to_share {
                let p_block = self.free_block_stack[self.free_block_count - 1];
                self.free_block_count -= 1;
                self.sequence_block_table[tgt_table_offset + i] = p_block;
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    ref_counts[p_block] = 1;
                }
            }
            // The target owns its prefix blocks outright: copy each
            // logical token out of the source's translated slot so the
            // target's own blocks hold tokens 0..prefix contiguously.
            // Every slot/range below passed the validation pass above,
            // so these `?`s cannot fire on the state this call observed.
            for token in 0..prefix_tokens {
                let src_slot = self.logical_to_physical_token_slot(source, token)?;
                let dst_block =
                    self.sequence_block_table[tgt_table_offset + token / self.config.block_size];
                let dst_slot =
                    dst_block * self.config.block_size + token % self.config.block_size;
                for layer in 0..self.config.shape.layers {
                    for kv_head in 0..self.config.shape.kv_heads {
                        let src_range =
                            self.layout.vector_range(layer, kv_head, src_slot)?;
                        let dst_range =
                            self.layout.vector_range(layer, kv_head, dst_slot)?;
                        self.keys.copy_within(src_range.clone(), dst_range.start);
                        self.values.copy_within(src_range, dst_range.start);
                    }
                }
            }
        }

        self.sequence_states[tid] = SequenceState {
            active: true,
            len_tokens: prefix_tokens,
            head_token: prefix_tokens % self.config.shape.capacity_tokens,
            block_count: blocks_to_share,
            generation: target_generation,
            pos_head: prefix_tokens,
        };

        Ok(SequenceId {
            slot: tid,
            generation: target_generation,
        })
    }

    pub fn sequence_len(&self, sequence_id: SequenceId) -> Result<usize, KvCacheError> {
        let sid = self.resolve(sequence_id)?;
        if !self.sequence_states[sid].active {
            return Err(KvCacheError::SequenceInactive);
        }
        Ok(self.sequence_states[sid].len_tokens)
    }

    /// Absolute sequence index the next completed token of this
    /// sequence gets — the eviction-safe position `sequence_len`
    /// can't provide under wrap (F-KVCACHE-1-6).
    pub fn sequence_pos_head(&self, sequence_id: SequenceId) -> Result<usize, KvCacheError> {
        let sid = self.resolve(sequence_id)?;
        if !self.sequence_states[sid].active {
            return Err(KvCacheError::SequenceInactive);
        }
        Ok(self.sequence_states[sid].pos_head)
    }

    /// Live-handle probe: `resolve()` ⇒ `active`, so this answers
    /// `Ok(true)` for a live handle, `Err(InvalidSequence)` for a
    /// stale, out-of-range, or never-minted gen-0 fabrication, and
    /// `Err(SequenceInactive)` for a fabrication carrying an inactive
    /// slot's current post-end epoch — `Ok(false)` is contract surface,
    /// unobservable while the `SequenceState::active` invariant holds
    /// (R-KVCACHE-REV-1-3, R-KVCACHE-R1-1).
    pub fn sequence_is_active(&self, sequence_id: SequenceId) -> Result<bool, KvCacheError> {
        let sid = self.resolve(sequence_id)?;
        Ok(self.sequence_states[sid].active)
    }

    fn per_token_len(&self) -> usize {
        self.config.shape.layers * self.config.shape.kv_heads * self.config.shape.head_dim
    }

    pub fn push_full_token(
        &mut self,
        sequence_id: SequenceId,
        keys: &[T],
        values: &[T],
    ) -> Result<usize, KvCacheError> {
        let expected_len = self.per_token_len();
        if keys.len() != expected_len || values.len() != expected_len {
            return Err(KvCacheError::TokenShapeMismatch);
        }

        let sid = self.resolve(sequence_id)?;
        if !self.sequence_states[sid].active {
            return Err(KvCacheError::SequenceInactive);
        }

        let state = self.sequence_states[sid];
        let is_full = state.len_tokens == self.config.shape.capacity_tokens;

        if is_full && self.config.eviction_policy == SequenceEvictionPolicy::StopWhenFull {
            return Err(KvCacheError::SequenceFull);
        }

        // The absolute position the completing token takes — refused
        // at the usize::MAX horizon before any write happens.
        let next_pos = state
            .pos_head
            .checked_add(1)
            .ok_or(KvCacheError::InvariantViolation)?;

        let insert_slot = state.head_token;
        let logical_block_index = insert_slot / self.config.block_size;
        let offset_inside_block = insert_slot % self.config.block_size;

        let table_offset = sid * self.config.max_blocks_per_sequence;
        let table_idx = table_offset + logical_block_index;

        let mut physical_block_index = self.sequence_block_table[table_idx];

        let mut allocate_new_block = false;
        // Set when the mapped block is shared (a forked prefix): the
        // push unshares it copy-on-write into a fresh physical block
        // instead of dead-ending on SharedBlockWrite (F-KVCACHE-1-7).
        let mut copy_from_block: Option<usize> = None;

        if physical_block_index == usize::MAX {
            if self.free_block_count == 0 {
                return Err(KvCacheError::OutOfPhysicalBlocks);
            }
            allocate_new_block = true;
            physical_block_index = self.free_block_stack[self.free_block_count - 1];
        } else if let Some(ref ref_counts) = self.block_ref_counts {
            // Existing physical block: check if it's shared.
            if ref_counts[physical_block_index] > 1 {
                if self.free_block_count == 0 {
                    // Nothing left to unshare into — still a typed
                    // refusal, never a torn write.
                    return Err(KvCacheError::SharedBlockWrite);
                }
                copy_from_block = Some(physical_block_index);
                physical_block_index = self.free_block_stack[self.free_block_count - 1];
            }
        }

        if let Some(old_block) = copy_from_block {
            // Preserve the rest of the shared prefix block for this
            // sequence before the token slot is overwritten.
            let block_size = self.config.block_size;
            for layer in 0..self.config.shape.layers {
                for kv_head in 0..self.config.shape.kv_heads {
                    for inside in 0..block_size {
                        let src_range = self.layout.vector_range(
                            layer,
                            kv_head,
                            old_block * block_size + inside,
                        )?;
                        let dst_range = self.layout.vector_range(
                            layer,
                            kv_head,
                            physical_block_index * block_size + inside,
                        )?;
                        self.keys.copy_within(src_range.clone(), dst_range.start);
                        self.values.copy_within(src_range, dst_range.start);
                    }
                }
            }
        }

        let physical_slot = physical_block_index * self.config.block_size + offset_inside_block;
        let head_dim = self.config.shape.head_dim;

        for layer in 0..self.config.shape.layers {
            for kv_head in 0..self.config.shape.kv_heads {
                let input_offset = (layer * self.config.shape.kv_heads + kv_head) * head_dim;
                let input_range = input_offset..(input_offset + head_dim);

                let dest_range = self.layout.vector_range(layer, kv_head, physical_slot)?;

                self.keys[dest_range.clone()].copy_from_slice(&keys[input_range.clone()]);
                self.values[dest_range].copy_from_slice(&values[input_range]);
            }
        }

        let mut next_len = state.len_tokens;
        if next_len < self.config.shape.capacity_tokens {
            next_len += 1;
        }

        if let Some(old_block) = copy_from_block {
            // The fresh block replaces the shared table entry in
            // place: this sequence's ref on the shared block drops
            // and the fresh block is solely owned — `block_count`
            // is unchanged (F-KVCACHE-1-7).
            if let Some(ref mut ref_counts) = self.block_ref_counts {
                ref_counts[old_block] -= 1;
                ref_counts[physical_block_index] = 1;
            }
            self.free_block_count -= 1;
            self.sequence_block_table[table_idx] = physical_block_index;
        }

        if allocate_new_block {
            self.free_block_count -= 1;
            self.sequence_block_table[table_idx] = physical_block_index;
            self.sequence_states[sid].block_count += 1;
            if let Some(ref mut ref_counts) = self.block_ref_counts {
                ref_counts[physical_block_index] = 1;
            }
        }

        self.sequence_states[sid].len_tokens = next_len;
        self.sequence_states[sid].head_token =
            (state.head_token + 1) % self.config.shape.capacity_tokens;
        self.sequence_states[sid].pos_head = next_pos;

        // Physical slot, matching both siblings' return contract —
        // the old stored-count index diverged from it under wrap
        // (F-KVCACHE-1-4, same class as F-LLM-1-8).
        Ok(physical_slot)
    }

    fn logical_to_physical_token_slot(
        &self,
        sequence_id: SequenceId,
        logical_token_index: usize,
    ) -> Result<usize, KvCacheError> {
        let sid = self.resolve(sequence_id)?;
        if !self.sequence_states[sid].active {
            return Err(KvCacheError::SequenceInactive);
        }

        let state = self.sequence_states[sid];
        if logical_token_index >= state.len_tokens {
            return Err(KvCacheError::TokenOutOfRange);
        }

        let absolute_token = if state.len_tokens == self.config.shape.capacity_tokens {
            (state.head_token + logical_token_index) % self.config.shape.capacity_tokens
        } else {
            logical_token_index
        };

        let logical_block_index = absolute_token / self.config.block_size;
        let offset_inside_block = absolute_token % self.config.block_size;

        let table_offset = sid * self.config.max_blocks_per_sequence;
        let physical_block_index = self.sequence_block_table[table_offset + logical_block_index];

        if physical_block_index == usize::MAX {
            return Err(KvCacheError::BlockOutOfRange);
        }

        // Bound the RAW table entry, not the wrapped product: once the
        // entry is below the pool size, `* block_size + offset` cannot
        // overflow (`total * block_size` was `checked_mul`-validated at
        // construction). A corrupt entry answers `InvariantViolation`
        // here — no panic in debug, no aliased slot in release — for
        // the fork probes/mutations and the read verbs alike
        // (R-KVCACHE-R2-1).
        if physical_block_index >= self.config.total_physical_blocks {
            return Err(KvCacheError::InvariantViolation);
        }

        Ok(physical_block_index * self.config.block_size + offset_inside_block)
    }

    pub fn get_key(
        &self,
        sequence_id: SequenceId,
        layer: usize,
        kv_head: usize,
        logical_token_index: usize,
    ) -> Result<&[T], KvCacheError> {
        let physical_slot =
            self.logical_to_physical_token_slot(sequence_id, logical_token_index)?;
        let range = self.layout.vector_range(layer, kv_head, physical_slot)?;
        Ok(&self.keys[range])
    }

    pub fn get_value(
        &self,
        sequence_id: SequenceId,
        layer: usize,
        kv_head: usize,
        logical_token_index: usize,
    ) -> Result<&[T], KvCacheError> {
        let physical_slot =
            self.logical_to_physical_token_slot(sequence_id, logical_token_index)?;
        let range = self.layout.vector_range(layer, kv_head, physical_slot)?;
        Ok(&self.values[range])
    }

    /// Validates all internal invariants `O(N^2)`. Useful for Host-side debugging
    /// and smoke testing to ensure no blocks are leaked, double-freed, or incorrectly shared.
    pub fn validate_invariants(&self) -> Result<(), KvCacheError> {
        let mut allocated_blocks = 0;

        // 1. Verify inactive sequences are completely clean.
        // 2. Count actual active references for each sequence.
        for sid in 0..self.config.max_sequences {
            let state = self.sequence_states[sid];
            let table_offset = sid * self.config.max_blocks_per_sequence;

            if !state.active {
                if state.block_count != 0 || state.len_tokens != 0 || state.head_token != 0 {
                    return Err(KvCacheError::InvariantViolation);
                }
                for i in 0..self.config.max_blocks_per_sequence {
                    if self.sequence_block_table[table_offset + i] != usize::MAX {
                        return Err(KvCacheError::InvariantViolation);
                    }
                }
            } else {
                if state.len_tokens > self.config.shape.capacity_tokens {
                    return Err(KvCacheError::InvariantViolation);
                }
                if state.block_count > self.config.max_blocks_per_sequence {
                    return Err(KvCacheError::InvariantViolation);
                }
                if self.config.shape.capacity_tokens > 0
                    && state.head_token >= self.config.shape.capacity_tokens
                {
                    return Err(KvCacheError::InvariantViolation);
                }

                let mut actual_blocks = 0;
                for i in 0..self.config.max_blocks_per_sequence {
                    let p_block = self.sequence_block_table[table_offset + i];
                    if p_block != usize::MAX {
                        if p_block >= self.config.total_physical_blocks {
                            return Err(KvCacheError::InvariantViolation);
                        }
                        actual_blocks += 1;

                        if !self.ref_counts_enabled() {
                            allocated_blocks += 1;
                            // Check duplicate in same sequence or other sequences
                            for other_sid in 0..self.config.max_sequences {
                                let other_offset = other_sid * self.config.max_blocks_per_sequence;
                                for j in 0..self.config.max_blocks_per_sequence {
                                    if sid == other_sid && i == j {
                                        continue;
                                    }
                                    if self.sequence_block_table[other_offset + j] == p_block {
                                        return Err(KvCacheError::InvariantViolation);
                                    }
                                }
                            }
                        }

                        // Check not in free stack
                        for f in 0..self.free_block_count {
                            if self.free_block_stack[f] == p_block {
                                return Err(KvCacheError::InvariantViolation);
                            }
                        }
                    }
                }

                if actual_blocks != state.block_count {
                    return Err(KvCacheError::InvariantViolation);
                }
            }
        }

        if self.ref_counts_enabled() {
            let Some(ref_counts) = self.block_ref_counts.as_ref() else {
                return Err(KvCacheError::InvariantViolation);
            };
            for p_block in 0..self.config.total_physical_blocks {
                let mut actual_refs = 0;
                for sid in 0..self.config.max_sequences {
                    let table_offset = sid * self.config.max_blocks_per_sequence;
                    for i in 0..self.config.max_blocks_per_sequence {
                        if self.sequence_block_table[table_offset + i] == p_block {
                            actual_refs += 1;
                        }
                    }
                }
                if actual_refs != ref_counts[p_block] {
                    return Err(KvCacheError::InvariantViolation);
                }
                if ref_counts[p_block] > 0 {
                    allocated_blocks += 1;
                    // Already checked it's not in free stack above, but can also check here
                }
            }
        }

        if self.free_block_count + allocated_blocks != self.config.total_physical_blocks {
            return Err(KvCacheError::InvariantViolation);
        }

        // Check duplicates in free stack
        for i in 0..self.free_block_count {
            let p_block = self.free_block_stack[i];
            if p_block >= self.config.total_physical_blocks {
                return Err(KvCacheError::InvariantViolation);
            }
            for j in (i + 1)..self.free_block_count {
                if self.free_block_stack[j] == p_block {
                    return Err(KvCacheError::InvariantViolation);
                }
            }
        }

        Ok(())
    }

    #[cfg(test)]
    pub fn corrupt_state_for_testing(&mut self, action: u8) {
        match action {
            1 => {
                // duplicate block in a sequence
                if self.sequence_states[0].active && self.sequence_states[0].block_count > 0 {
                    let mut first_valid = usize::MAX;
                    for i in 0..self.config.max_blocks_per_sequence {
                        if self.sequence_block_table[i] != usize::MAX {
                            first_valid = self.sequence_block_table[i];
                            break;
                        }
                    }
                    if first_valid != usize::MAX {
                        for i in 0..self.config.max_blocks_per_sequence {
                            if self.sequence_block_table[i] == usize::MAX {
                                self.sequence_block_table[i] = first_valid;
                                break;
                            }
                        }
                    }
                }
            }
            2 => {
                // duplicate block in free stack
                if self.free_block_count > 0
                    && self.free_block_count < self.config.total_physical_blocks
                {
                    let first = self.free_block_stack[0];
                    self.free_block_stack[self.free_block_count] = first;
                    self.free_block_count += 1;
                }
            }
            3 => {
                // block both owned and free
                if self.free_block_count > 0 && self.sequence_states[0].active {
                    let first_free = self.free_block_stack[0];
                    for i in 0..self.config.max_blocks_per_sequence {
                        if self.sequence_block_table[i] == usize::MAX {
                            self.sequence_block_table[i] = first_free;
                            self.sequence_states[0].block_count += 1;
                            break;
                        }
                    }
                }
            }
            4 => {
                // physical block out of range
                if self.sequence_states[0].active {
                    for i in 0..self.config.max_blocks_per_sequence {
                        if self.sequence_block_table[i] != usize::MAX {
                            self.sequence_block_table[i] = self.config.total_physical_blocks + 100;
                            break;
                        }
                    }
                }
            }
            5 => {
                // bad block count
                if self.sequence_states[0].active {
                    self.sequence_states[0].block_count += 10;
                }
            }
            6 => {
                // len over capacity
                if self.sequence_states[0].active {
                    self.sequence_states[0].len_tokens = self.config.shape.capacity_tokens + 1;
                }
            }
            7 => {
                // bad head token
                if self.sequence_states[0].active {
                    self.sequence_states[0].head_token = self.config.shape.capacity_tokens + 1;
                }
            }
            8 => {
                // bad refcount
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    ref_counts[0] = ref_counts[0].wrapping_add(1);
                }
            }
            9 => {
                // shared block in free stack
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    if self.free_block_count < self.config.total_physical_blocks {
                        // find a block that is shared or used
                        let mut used_block = usize::MAX;
                        for i in 0..self.config.total_physical_blocks {
                            if ref_counts[i] > 0 {
                                used_block = i;
                                break;
                            }
                        }
                        if used_block != usize::MAX {
                            self.free_block_stack[self.free_block_count] = used_block;
                            self.free_block_count += 1;
                        }
                    }
                }
            }
            10 => {
                // zero refcount owned block
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    let mut used_block = usize::MAX;
                    for i in 0..self.config.total_physical_blocks {
                        if ref_counts[i] > 0 {
                            used_block = i;
                            break;
                        }
                    }
                    if used_block != usize::MAX {
                        ref_counts[used_block] = 0;
                    }
                }
            }
            11 => {
                // refcounted free block
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    if self.free_block_count > 0 {
                        let f = self.free_block_stack[0];
                        ref_counts[f] = 1;
                    }
                }
            }
            12 => {
                // MAX refcount
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    for i in 0..self.config.total_physical_blocks {
                        if ref_counts[i] > 0 {
                            ref_counts[i] = u16::MAX;
                            break;
                        }
                    }
                }
            }
            13 => {
                // out-of-range block in the free stack's pop tail —
                // the entry the copy-fork leg pops first
                if self.free_block_count > 0 {
                    self.free_block_stack[self.free_block_count - 1] =
                        self.config.total_physical_blocks + 100;
                }
            }
            14 => {
                // wrap-crafted table entry — `entry * block_size`
                // overflows usize, so the translated slot folds back
                // into range instead of sitting above the pool
                if self.sequence_states[0].active && self.config.block_size >= 2 {
                    for i in 0..self.config.max_blocks_per_sequence {
                        if self.sequence_block_table[i] != usize::MAX {
                            self.sequence_block_table[i] =
                                usize::MAX / self.config.block_size + 1;
                            break;
                        }
                    }
                }
            }
            15 => {
                // generation at the u64::MAX wrap horizon on every
                // inactive slot — mints must refuse, never wrap to 0
                for i in 0..self.config.max_sequences {
                    if !self.sequence_states[i].active {
                        self.sequence_states[i].generation = u64::MAX;
                    }
                }
            }
            16 => {
                // duplicate the sequence's first block into its second
                // table slot — a share set that bumps one cell twice
                if self.sequence_states[0].active
                    && self.config.max_blocks_per_sequence >= 2
                    && self.sequence_block_table[0] != usize::MAX
                {
                    self.sequence_block_table[1] = self.sequence_block_table[0];
                }
            }
            17 => {
                // near-MAX refcount on every used block — two shared
                // bumps short of overflow
                if let Some(ref mut ref_counts) = self.block_ref_counts {
                    for i in 0..self.config.total_physical_blocks {
                        if ref_counts[i] > 0 {
                            ref_counts[i] = u16::MAX - 1;
                        }
                    }
                }
            }
            18 => {
                // generation at the u64::MAX wrap horizon on the
                // ACTIVE slot 0 — the minted handle goes stale and a
                // fabricated MAX-epoch handle resolves; the retiring
                // bump must refuse before `clear_sequence` mutates
                if self.sequence_states[0].active {
                    self.sequence_states[0].generation = u64::MAX;
                }
            }
            _ => {}
        }
    }

    /// Drives a sequence's `pos_head` to a chosen value so tests can
    /// exercise the usize::MAX horizon refusal without 2^64 pushes.
    #[cfg(test)]
    pub fn force_seq_pos_head_for_testing(&mut self, sid: usize, pos: usize) {
        self.sequence_states[sid].pos_head = pos;
    }
}

impl<'a, T: KvElement> MultiSeqKvCache<'a, T> {
    pub fn storage_type(&self) -> KvStorageType {
        T::STORAGE_TYPE
    }

    pub fn bytes_per_element(&self) -> usize {
        T::BYTES_PER_ELEMENT
    }
}

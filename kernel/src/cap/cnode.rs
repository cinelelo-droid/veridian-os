//! # CNode — Capability Node
//!
//! A CNode is a table of capability slots that forms part of a thread's
//! "capability space" (CSpace).
//!
//! Uses a global static slot pool and a custom allocator to avoid dynamic allocation.
//! Wraps the global memory pool in a spin::Mutex and uses local interrupt disabling
//! to prevent deadlocks when accessed from interrupt contexts.

use super::capability::Capability;
use crate::arch::x86_64::interrupts::without_interrupts;
use crate::irqmutex::IrqMutex as Mutex;
use core::sync::atomic::{AtomicBool, Ordering};

const CNODE_POOL_SIZE: usize = 65536;

// ─── F-10: CDT-node → slot reverse index ──────────────────────────────
//
// `SYS_CNODE_REVOKE` used to find the slots of the caps a revoke killed by
// scanning EVERY slot of EVERY CNode under the global `CAP_SPACE` lock.
// The CDT links nodes to each other (parent / child / sibling) but not to
// the slot that holds each node's capability, so the slot side of the
// edge is kept here, next to the slots themselves: every slot lives in
// the one global pool below, and every slot write goes through
// `CNode::insert` / `CNode::remove` / `free_slots` under the pool lock,
// so the index is maintained atomically with the slot contents and is a
// pure function of them (it does not depend on CDT state).
//
// Per CDT node id `n` (< `CDT_SLOT_INDEX_NODES`):
//   * `refs[n]`  — number of pool slots whose cap carries `cdt_node == n`
//                  (any `cdt_gen`);
//   * `hint[n]`  — the most recently inserted holder still present, or
//                  `POOL_SLOT_NONE` once that holder left; trusted only
//                  when `refs[n] == 1` and re-verified against the slot.
// `cdt_slot_index_collect` resolves a revoked node set to pool slots in
// O(set) and reports "unknown" (caller falls back to the full sweep)
// whenever a node is held by more than one slot or its slot is unknown.
//
// `CDT_SLOT_INDEX_STALE` — "a cap whose CDT edge is dead may sit in some
// slot outside any revoked set". The old full sweep removed such caps as a
// side effect of every revoke; the indexed sweep only visits the revoked
// set, so while this flag is up the revoke path takes the full sweep
// (which clears it). Raised by: a CDT node freed while a slot still holds
// it (`cdt_slot_index_note_freed`, called by `CapDerivationTree::revoke`;
// `revoke_cap_in_slot_audited` restores it after sweeping its own set),
// a CDT re-`init`, an insert whose edge was not proven live
// (`cdt_slot_index_mark_stale` from the space.rs insert sites), and a cap
// carrying an out-of-range node id. Born raised: the first revoke after
// boot sweeps fully.

/// Node-id range the reverse index covers. Parity with
/// `cdt::MAX_CDT_NODES` (const-asserted in `space.rs`); kept local so
/// harnesses that mount this file without the CDT still build.
pub const CDT_SLOT_INDEX_NODES: usize = 12288;

/// F-10: buckets of the object-reference prefilter (`object_index_probe`).
/// A bucket counts the pool slots whose cap hashes `(cap_type, object_ref)`
/// into it; a zero bucket proves no slot names that object.
pub const OBJECT_INDEX_BUCKETS: usize = 16384;

fn object_bucket(cap: &Capability) -> usize {
    object_bucket_of(cap.cap_type as u8, cap.object_ref)
}

fn object_bucket_of(cap_type: u8, object_ref: u64) -> usize {
    let h = (object_ref ^ (u64::from(cap_type) << 56)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (h >> 50) as usize & (OBJECT_INDEX_BUCKETS - 1)
}

/// `hint` sentinel: slot unknown.
const POOL_SLOT_NONE: u32 = u32::MAX;

/// `cdt_node` value of a cap with no CDT edge (`capability::CDT_NODE_NONE`).
const NODE_NONE: u32 = u32::MAX;

static CDT_SLOT_INDEX_STALE: AtomicBool = AtomicBool::new(true);

/// F-10: may a dead-edge cap sit in a slot outside the revoked set?
pub fn cdt_slot_index_stale() -> bool {
    CDT_SLOT_INDEX_STALE.load(Ordering::Acquire)
}

/// F-10: raise the stale flag (see the module note above).
pub fn cdt_slot_index_mark_stale() {
    CDT_SLOT_INDEX_STALE.store(true, Ordering::Release);
}

/// F-10: set the stale flag to `v` — only the revoke sweep may lower it,
/// right after a full sweep or an indexed sweep that left every node of
/// its revoked set unreferenced. Caller holds `CAP_SPACE`.
pub fn cdt_slot_index_set_stale(v: bool) {
    CDT_SLOT_INDEX_STALE.store(v, Ordering::Release);
}

#[derive(Clone, Copy)]
struct SlotBlock {
    start: usize,
    len: usize,
    used: bool,
}

struct CNodeMemoryPool {
    slots: [Option<Capability>; CNODE_POOL_SIZE],
    blocks: [SlotBlock; 512],
    blocks_count: usize,
    initialized: bool,
    /// F-10 reverse index: slots holding each CDT node id.
    node_refs: [u32; CDT_SLOT_INDEX_NODES],
    /// F-10 reverse index: newest still-present holder (or NONE).
    node_hint: [u32; CDT_SLOT_INDEX_NODES],
    /// F-10 object prefilter: slots per `(cap_type, object_ref)` bucket.
    obj_refs: [u32; OBJECT_INDEX_BUCKETS],
    /// F-10 object prefilter: newest still-present holder (or NONE).
    obj_hint: [u32; OBJECT_INDEX_BUCKETS],
}

impl CNodeMemoryPool {
    /// F-10: account `cap` entering pool slot `at`.
    fn index_add(&mut self, cap: &Capability, at: usize) {
        let b = object_bucket(cap);
        self.obj_refs[b] = self.obj_refs[b].saturating_add(1);
        self.obj_hint[b] = at as u32;
        let n = cap.cdt_node;
        if n == NODE_NONE {
            return;
        }
        let idx = n as usize;
        if idx >= CDT_SLOT_INDEX_NODES {
            // An id the CDT can never hold is a dead edge by definition.
            cdt_slot_index_mark_stale();
            return;
        }
        self.node_refs[idx] = self.node_refs[idx].saturating_add(1);
        // Newest holder: a move (insert dest, then remove source) leaves
        // the hint on the surviving slot. Only trusted while refs == 1
        // and re-verified against the slot contents at collect time.
        self.node_hint[idx] = at as u32;
    }

    /// F-10: account `cap` leaving pool slot `at`.
    fn index_del(&mut self, cap: &Capability, at: usize) {
        let b = object_bucket(cap);
        self.obj_refs[b] = self.obj_refs[b].saturating_sub(1);
        if self.obj_refs[b] == 0 || self.obj_hint[b] == at as u32 {
            self.obj_hint[b] = POOL_SLOT_NONE;
        }
        let n = cap.cdt_node as usize;
        if cap.cdt_node == NODE_NONE || n >= CDT_SLOT_INDEX_NODES {
            return;
        }
        self.node_refs[n] = self.node_refs[n].saturating_sub(1);
        // Removing the hinted holder while another remains leaves the
        // survivor unknown (hint NONE -> the revoke path falls back to the
        // full sweep); removing any other holder keeps the hint valid.
        if self.node_refs[n] == 0 || self.node_hint[n] == at as u32 {
            self.node_hint[n] = POOL_SLOT_NONE;
        }
    }
}

static CNODE_POOL: Mutex<CNodeMemoryPool> = Mutex::new(CNodeMemoryPool {
    slots: [const { None }; CNODE_POOL_SIZE],
    blocks: [SlotBlock {
        start: 0,
        len: 0,
        used: false,
    }; 512],
    blocks_count: 0,
    initialized: false,
    node_refs: [0; CDT_SLOT_INDEX_NODES],
    node_hint: [POOL_SLOT_NONE; CDT_SLOT_INDEX_NODES],
    obj_refs: [0; OBJECT_INDEX_BUCKETS],
    obj_hint: [POOL_SLOT_NONE; OBJECT_INDEX_BUCKETS],
});

/// F-10: object-reference prefilter for the reclaim "is this object still
/// named by a live cap" scans. `None`: no pool slot holds a cap of
/// `cap_type` naming `object_ref` (the scan would return false). `Some(h)`:
/// some slot in the bucket may; `h` is the bucket's newest holder (a
/// candidate the caller must fully re-verify) or `None`.
pub fn object_index_probe(cap_type: u8, object_ref: u64) -> Option<Option<u32>> {
    let b = object_bucket_of(cap_type, object_ref);
    without_interrupts(|| {
        let pool = CNODE_POOL.lock();
        if pool.obj_refs[b] == 0 {
            None
        } else {
            let h = pool.obj_hint[b];
            Some((h != POOL_SLOT_NONE).then_some(h))
        }
    })
}

/// F-10: copy of the cap in pool slot `at` (for hint verification).
pub fn pool_slot_cap(at: u32) -> Option<Capability> {
    without_interrupts(|| CNODE_POOL.lock().slots.get(at as usize)?.clone())
}

/// F-10: after a CDT revoke freed `nodes`, raise the stale flag if any of
/// them is still held by a slot. One pool-lock hold for the whole set.
pub fn cdt_slot_index_note_freed(nodes: &[u32]) {
    let held = without_interrupts(|| {
        let pool = CNODE_POOL.lock();
        nodes
            .iter()
            .any(|&n| (n as usize) < CDT_SLOT_INDEX_NODES && pool.node_refs[n as usize] != 0)
    });
    if held {
        cdt_slot_index_mark_stale();
    }
}

/// F-10: are all of `nodes` unreferenced by every pool slot?
#[cfg_attr(not(test), allow(dead_code))]
pub fn cdt_slot_index_all_unreferenced(nodes: &[u32]) -> bool {
    without_interrupts(|| {
        let pool = CNODE_POOL.lock();
        nodes
            .iter()
            .all(|&n| (n as usize) >= CDT_SLOT_INDEX_NODES || pool.node_refs[n as usize] == 0)
    })
}

/// F-10 host-test probe: slots currently indexed as holding `node`.
#[cfg(test)]
pub fn test_cdt_slot_index_refs(node: u32) -> u32 {
    without_interrupts(|| {
        CNODE_POOL
            .lock()
            .node_refs
            .get(node as usize)
            .copied()
            .unwrap_or(0)
    })
}

/// F-10: resolve a revoked CDT node set to the pool slots holding it.
///
/// Writes one pool-slot index per held node into `out` and returns the
/// count, or `None` when the index cannot answer exactly — some node is
/// held by more than one slot, its slot is unknown, the hinted slot does
/// not hold it, or `out` is too small. `None` means "take the full sweep",
/// never "nothing to do". O(`nodes.len()`), one pool-lock hold.
pub fn cdt_slot_index_collect(nodes: &[u32], out: &mut [u32]) -> Option<usize> {
    without_interrupts(|| {
        let pool = CNODE_POOL.lock();
        let mut count = 0usize;
        for &n in nodes {
            let idx = n as usize;
            if idx >= CDT_SLOT_INDEX_NODES {
                continue;
            }
            match pool.node_refs[idx] {
                0 => {}
                1 => {
                    let at = pool.node_hint[idx];
                    if at == POOL_SLOT_NONE {
                        return None;
                    }
                    match pool.slots.get(at as usize) {
                        Some(Some(cap)) if cap.cdt_node == n => {}
                        _ => return None,
                    }
                    *out.get_mut(count)? = at;
                    count += 1;
                }
                _ => return None,
            }
        }
        Some(count)
    })
}

fn alloc_slots(len: usize) -> Option<usize> {
    without_interrupts(|| {
        let mut pool = CNODE_POOL.lock();
        if !pool.initialized {
            // SAFETY: Initing the first slot block to represent the whole pool
            pool.blocks[0] = SlotBlock {
                start: 0,
                len: CNODE_POOL_SIZE,
                used: false,
            };
            pool.blocks_count = 1;
            pool.initialized = true;
        }
        for i in 0..pool.blocks_count {
            let block = pool.blocks[i];
            if !block.used && block.len >= len {
                let start = block.start;
                let remaining = block.len - len;
                if remaining > 0 {
                    if pool.blocks_count >= 512 {
                        return None;
                    }
                    for j in (i + 1..pool.blocks_count).rev() {
                        pool.blocks[j + 1] = pool.blocks[j];
                    }
                    pool.blocks[i] = SlotBlock {
                        start,
                        len,
                        used: true,
                    };
                    pool.blocks[i + 1] = SlotBlock {
                        start: start + len,
                        len: remaining,
                        used: false,
                    };
                    pool.blocks_count += 1;
                } else {
                    pool.blocks[i].used = true;
                }
                return Some(start);
            }
        }
        None
    })
}

fn free_slots(start: usize) {
    without_interrupts(|| {
        let mut pool = CNODE_POOL.lock();
        for i in 0..pool.blocks_count {
            if pool.blocks[i].start == start && pool.blocks[i].used {
                pool.blocks[i].used = false;
                let len = pool.blocks[i].len;
                for k in 0..len {
                    // F-10: keep the reverse index exact for caps dropped
                    // with their CNode.
                    if let Some(cap) = pool.slots[start + k].take() {
                        pool.index_del(&cap, start + k);
                    }
                }
                // Coalesce adjacent free blocks
                let mut j = 0;
                while j < pool.blocks_count - 1 {
                    if !pool.blocks[j].used && !pool.blocks[j + 1].used {
                        pool.blocks[j].len += pool.blocks[j + 1].len;
                        for k in j + 1..pool.blocks_count - 1 {
                            pool.blocks[k] = pool.blocks[k + 1];
                        }
                        pool.blocks_count -= 1;
                    } else {
                        j += 1;
                    }
                }
                return;
            }
        }
    });
}

/// A Capability Node — a fixed-size table of capability slots.
pub struct CNode {
    /// Index in the global static CNODE_SLOTS_POOL.
    pool_index: usize,
    /// log2(number of slots). E.g., radix_bits=4 → 16 slots.
    radix_bits: u8,
    /// Guard value for radix tree lookup.
    guard: u64,
    /// Number of guard bits to match.
    guard_bits: u8,
}

impl CNode {
    /// Create a new CNode with 2^radix_bits slots.
    pub fn new(radix_bits: u8, guard: u64, guard_bits: u8) -> Option<Self> {
        // `checked_shl` returns `None` when `radix_bits >= usize::BITS`,
        // avoiding a shift-overflow panic on out-of-range `radix_bits`.
        let num_slots = 1usize.checked_shl(radix_bits as u32)?;
        let pool_index = alloc_slots(num_slots)?;

        Some(Self {
            pool_index,
            radix_bits,
            guard,
            guard_bits,
        })
    }

    /// F-10: first pool slot of this CNode (its slots are
    /// `pool_index .. pool_index + num_slots()`).
    #[inline]
    pub fn pool_index(&self) -> usize {
        self.pool_index
    }

    /// Number of slots in this CNode.
    #[inline]
    pub fn num_slots(&self) -> usize {
        1 << self.radix_bits
    }

    /// Radix width (log2 slot count).
    #[inline]
    pub fn radix_bits(&self) -> u8 {
        self.radix_bits
    }

    /// Guard value used for lookup.
    #[inline]
    pub fn guard(&self) -> u64 {
        self.guard
    }

    /// Number of guard bits consumed during lookup.
    #[inline]
    pub fn guard_bits(&self) -> u8 {
        self.guard_bits
    }

    /// Insert a capability at the given slot index.
    /// Returns the old capability if the slot was occupied.
    pub fn insert(&mut self, index: usize, cap: Capability) -> Option<Capability> {
        if index >= self.num_slots() {
            return None;
        }
        let at = self.pool_index + index;
        without_interrupts(|| {
            let mut pool = CNODE_POOL.lock();
            let old = pool.slots[at].take();
            if let Some(old) = old.as_ref() {
                pool.index_del(old, at);
            }
            pool.index_add(&cap, at);
            pool.slots[at] = Some(cap);
            old
        })
    }

    /// Remove and return the capability at the given slot index.
    pub fn remove(&mut self, index: usize) -> Option<Capability> {
        if index >= self.num_slots() {
            return None;
        }
        let at = self.pool_index + index;
        without_interrupts(|| {
            let mut pool = CNODE_POOL.lock();
            let old = pool.slots[at].take();
            if let Some(old) = old.as_ref() {
                pool.index_del(old, at);
            }
            old
        })
    }

    /// Get a copy of the capability at the given slot index.
    pub fn get(&self, index: usize) -> Option<Capability> {
        if index >= self.num_slots() {
            return None;
        }
        without_interrupts(|| CNODE_POOL.lock().slots[self.pool_index + index].clone())
    }

    /// Check if a slot is empty.
    pub fn is_empty(&self, index: usize) -> bool {
        if index >= self.num_slots() {
            return true;
        }
        without_interrupts(|| CNODE_POOL.lock().slots[self.pool_index + index].is_none())
    }
}

impl Drop for CNode {
    fn drop(&mut self) {
        free_slots(self.pool_index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Finding #7: `CNode::new` must reject a `radix_bits` that would cause
    /// `1usize << radix_bits` to overflow (radix_bits >= usize bit width).
    /// In debug the unchecked shift panics; the fix must return `None` instead.
    #[test]
    fn new_rejects_overflowing_radix_bits() {
        // 64 bits: shift by 64 is out-of-range for usize on 64-bit targets.
        assert!(
            CNode::new(64, 0, 0).is_none(),
            "CNode::new must reject radix_bits >= usize bit width"
        );
    }
}

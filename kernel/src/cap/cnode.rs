//! # CNode — Capability Node
//!
//! A CNode is a table of capability slots that forms part of a thread's
//! "capability space" (CSpace).
//!
//! Uses a global static slot pool and a custom allocator to avoid dynamic allocation.
//! Wraps the global memory pool in a spin::Mutex and uses local interrupt disabling
//! to prevent deadlocks when accessed from interrupt contexts.

use super::capability::{CapType, Capability};
use crate::arch::x86_64::interrupts::without_interrupts;
use spin::Mutex;

const CNODE_POOL_SIZE: usize = 65536;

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
});

/// R-21-2 test seam: order-monitor key for the pool mutex (host harness
/// only — the monitor registers private statics by address).
#[cfg(test)]
pub(crate) fn test_cnode_pool_monitor_key() -> usize {
    CNODE_POOL.monitor_key()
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
                    pool.slots[start + k] = None;
                }
                // Coalesce adjacent free blocks
                let mut j = 0;
                // F-CNODE-1-10: `j + 1 < n` — `blocks_count - 1` underflows
                // to `usize::MAX` on an empty block list and walks it.
                while j + 1 < pool.blocks_count {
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
    // a-class-rrc-corr (R-CLASS-REV-CORR-1-4): retiring a CNode's slots
    // is a capability mutation — the retire funnels here from `Drop` —
    // so both epochs seal it: the global content epoch, and the
    // IoPort-reachability epoch for the IoPort-bearing-root case.
    crate::cap::space::bump_cap_mutation_epoch();
    crate::cap::space::bump_ioport_mutation_epoch();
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
    /// `Err` when `index` is out of range so an out-of-bounds insert can
    /// never be mistaken for an empty-slot install (F-CNODE-1-7).
    pub fn insert(
        &mut self,
        index: usize,
        cap: Capability,
    ) -> Result<Option<Capability>, &'static str> {
        if index >= self.num_slots() {
            return Err("cnode slot index out of range");
        }
        // a-class-rrc-corr: the IoPort epoch keys on kind — an insert
        // bumps it when the installed or the evicted cap is IoPort.
        let installs_ioport = cap.cap_type == CapType::IoPort;
        let old = without_interrupts(|| {
            CNODE_POOL.lock().slots[self.pool_index + index].replace(cap)
        });
        crate::cap::space::bump_cap_mutation_epoch();
        if installs_ioport
            || old.as_ref().is_some_and(|c| c.cap_type == CapType::IoPort)
        {
            crate::cap::space::bump_ioport_mutation_epoch();
        }
        Ok(old)
    }

    /// Remove and return the capability at the given slot index.
    pub fn remove(&mut self, index: usize) -> Option<Capability> {
        if index >= self.num_slots() {
            return None;
        }
        let old = without_interrupts(|| {
            CNODE_POOL.lock().slots[self.pool_index + index].take()
        });
        if let Some(old_cap) = old.as_ref() {
            crate::cap::space::bump_cap_mutation_epoch();
            if old_cap.cap_type == CapType::IoPort {
                crate::cap::space::bump_ioport_mutation_epoch();
            }
        }
        old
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

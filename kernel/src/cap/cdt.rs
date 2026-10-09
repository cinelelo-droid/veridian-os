//! # Capability Derivation Tree (CDT)
//!
//! Tracks parent-child relationships between capabilities for delegation
//! and cascade revocation. When a capability is revoked, all of its
//! descendants in the CDT are also invalidated.
//!
//! Uses a static pre-allocated array to achieve zero-dynamic-allocation.

use spin::Mutex;

/// Global CDT instance.
// INVARIANT: every CDT mutation runs while CAP_SPACE is held. Node ids are
// reused immediately after revoke frees them; without this serialization a
// concurrent derive could alias a just-revoked id and a stale capability
// would survive the post-revoke sweep in space.rs. revoke_cap_in_slot also
// holds its guard across revoke+sweep for the same reason.
// Exceptions by design (F-CNODE-1-14): `cap::init` mints the first edges
// before CAP_SPACE exists (single-threaded boot) and `test_cdt` resets the
// global CDT for host-test fixtures — both are called out in their callers
// and neither can interpose inside a CAP_SPACE hold.
pub static CDT: Mutex<CapDerivationTree> = Mutex::new(CapDerivationTree::new());

/// Node identifier in the CDT.
pub type CdtNodeId = u32;

/// Sentinel value for "no node".
pub const CDT_NONE: CdtNodeId = u32::MAX;

/// Maximum number of CDT nodes.
///
/// G10 (ai/g10-cdt — bound-recorded): the ceiling's cost arithmetic,
/// measured under the full U4/U5/U6 fabric. `CdtEntry` is 20 B
/// (4×u32 + 2×bool) so the arena is `20·N + 16` bytes in `.data`
/// (const non-zero init — costs image AND resident RAM); `revoke()`'s
/// two worklists are `4·N` bytes on the caller's kernel stack — the
/// W4 redesign took them from `[u32; N]` to `[u16; N]` (node ids are
/// < u16::MAX for every N this arena can express; thread stacks are
/// `STACK_SIZE = 128 KiB`; no guard pages).
///
///   * `N=2048`: arena 40,976 B; worklists 16 KiB (12.5% of stack).
///   * `N=4096`: arena 81,936 B; worklists 16 KiB.
///   * `N=6144`: arena 122,896 B; worklists 24 KiB — the raise the
///     payload-window consumer prices.
///   * `N=8192`: worklists 32 KiB — the u16 worklists' quarter-stack
///     ceiling; the next raise needs a different worklist or guards.
///   * `N=16384`: worklists = 64 KiB — half the stack; impossible.
///
/// (Pre-redesign arithmetic for the same margins at `8·N`: N=4096 was
/// the largest raise, 8192 would already have broken the bound.)
///
/// Measured demand (u5-g10-measure TCG leg): ~484 nodes sustained,
/// ~554 peak with the transient demand-paging thread, ~10-13 per
/// spawned program, 49 for the whole 96 MiB 2 MiB-frame grant — the
/// arena sits ~24-27% used, and NO consumer is arena-bound: the
/// spawn pool is band-territory-bound (U11 raised it to 4 bands
/// at 3760..3888 by relocating the territory to the radix-top free
/// span — the arena was never the binding term) and grants are
/// untyped-store-bound (24,576-page store cap). The draft-era "dies inside SYS_RETYPE"
/// evidence ran under the old monolithic fabric whose dominant
/// consumer was the assistant's 4 KiB-granularity grant (the 5 MiB
/// declared grant ≈ 1,281 nodes); the hugepage ruling cut that to
/// 49.
///
/// W4 (KI-2): the payload-window consumer is the first arena-bound
/// draw — staging the 9.85 MiB bzImage pair mints one Frame cap per
/// 4 KiB page (2,723 nodes incl. the window CNode, plus the child's
/// own objects) — past the old margin, so the arena takes the
/// comment's own priced raise to 4,096 (+40,960 B static; revoke
/// worklists 32 KiB ≈ a quarter of the thread stack). The guest-RAM
/// zero legs mint at the pool's 2 MiB shape instead — this bound is
/// why `SYS_GMEM_MAP` admits a 21-bit frame as one PD-PS leaf;
/// per-page guest zeros at this size would want ~10.6 K nodes, past
/// the raise the stack margin permits.
///
/// W4-R2: the measured whole-run demand (~3.8 K live nodes at the
/// consumer's first mint — the staged payload plus every resident
/// domain's objects — then ~600 more through the zero legs) still
/// overflowed 4,096: `initrd_gpa` went leaf-aligned (~384 fewer 4 KiB
/// frames) AND the worklists took the u16 redesign (4 B/node — the
/// `8·N` margin class now reaches 8,192), so the arena raises to
/// 6,144 (+40,960 B static again; worklists 24 KiB ≤ quarter-stack).
pub const MAX_CDT_NODES: usize = 6144;

// corr F-W4BZ-REV-1: the u16 worklists in `revoke()` truncate node
// ids to u16 — the bound they rely on is enforced, not comment-
// asserted: a raise past 65,536 fails at compile time rather than
// silently aliasing node ids into wrong-subtree revokes.
const _: () = assert!(MAX_CDT_NODES <= 65536);

/// R-19-1: a CDT node whose generation reached `u32::MAX` is retired and
/// never returned to the free list. `CDT_NONE` is a *node id*, not a
/// generation; the two values do not share semantics.
const NODE_GEN_RETIRED: u32 = u32::MAX;

/// An entry in the CDT.
#[derive(Clone, Copy)]
struct CdtEntry {
    /// Parent node (or CDT_NONE if root).
    parent: CdtNodeId,
    /// First child node (or CDT_NONE if leaf).
    first_child: CdtNodeId,
    /// Next sibling (or CDT_NONE if last).
    next_sibling: CdtNodeId,
    /// R-19-1: epoch of the current (or last) occupant. Bumped on allocate,
    /// never on free.
    generation: u32,
    /// Whether this node is still valid (not revoked).
    valid: bool,
    /// Whether this slot is allocated.
    allocated: bool,
}

impl CdtEntry {
    const fn empty() -> Self {
        Self {
            parent: CDT_NONE,
            first_child: CDT_NONE,
            next_sibling: CDT_NONE,
            generation: 0,
            valid: false,
            allocated: false,
        }
    }
}

/// Capability Derivation Tree — tracks capability delegation chains.
pub struct CapDerivationTree {
    nodes: [CdtEntry; MAX_CDT_NODES],
    free_head: CdtNodeId,
    count: usize,
}

impl CapDerivationTree {
    /// Create an empty CDT.
    pub const fn new() -> Self {
        Self {
            nodes: [CdtEntry::empty(); MAX_CDT_NODES],
            free_head: CDT_NONE,
            count: 0,
        }
    }

    /// Initialize the CDT with pre-allocated capacity.
    ///
    /// Re-entrant by design (host-test fixtures reset the global CDT): the
    /// running generation of every entry is PRESERVED across the reset
    /// (F-CNODE-1-2). Generations only ever climb, so a (node, gen) stamp
    /// issued before an `init` can never be minted again — resetting to 0
    /// would let stale stamps re-validate as the node re-climbs to its old
    /// generation (a re-armable resurrection window).
    pub fn init(&mut self, capacity: usize) {
        let actual_cap = capacity.min(MAX_CDT_NODES);
        if actual_cap == 0 {
            // No slots to provision: leave the CDT empty and unusable rather
            // than underflowing the loop bound / index below.
            self.free_head = CDT_NONE;
            self.count = 0;
            return;
        }
        for i in 0..actual_cap {
            let generation = self.nodes[i].generation;
            self.nodes[i] = CdtEntry::empty();
            self.nodes[i].generation = generation;
        }
        // Build free list
        for i in 0..(actual_cap - 1) {
            self.nodes[i].next_sibling = (i + 1) as CdtNodeId;
        }
        self.nodes[actual_cap - 1].next_sibling = CDT_NONE;
        self.free_head = 0;
        self.count = 0;
    }

    /// Allocate a new root node (no parent).
    /// Returns `(node id, generation)`.
    pub fn create_root(&mut self) -> Option<(CdtNodeId, u32)> {
        let (id, generation) = self.alloc_node()?;
        self.nodes[id as usize].valid = true;
        self.nodes[id as usize].parent = CDT_NONE;
        Some((id, generation))
    }

    /// Derive a child node from a parent.
    /// Returns `(node id, generation)`.
    pub fn derive(&mut self, parent: CdtNodeId) -> Option<(CdtNodeId, u32)> {
        if parent == CDT_NONE || !self.is_allocated_valid(parent) {
            return None;
        }

        let (child, generation) = self.alloc_node()?;
        let parent_idx = parent as usize;
        let child_idx = child as usize;

        // Set up child
        self.nodes[child_idx].valid = true;
        self.nodes[child_idx].parent = parent;

        // Insert as first child of parent
        self.nodes[child_idx].next_sibling = self.nodes[parent_idx].first_child;
        self.nodes[parent_idx].first_child = child;

        Some((child, generation))
    }

    /// Revoke a node and all its descendants.
    pub fn revoke(&mut self, node: CdtNodeId) {
        if node == CDT_NONE {
            return;
        }
        let idx = node as usize;
        if idx >= MAX_CDT_NODES || !self.nodes[idx].allocated {
            return;
        }

        // Collect all descendants in post-order (children before parents)
        // using an iterative traversal with an explicit stack.
        // We use a fixed-size worklist to avoid dynamic allocation.
        // W4 (KI-2): the worklists are u16 — node ids never reach
        // `u16::MAX` while `MAX_CDT_NODES <= 65536` — halving the
        // stack cost is the priced redesign that lets the arena reach
        // 6,144 inside the same quarter-stack margin (G10).
        let mut to_visit = [0u16; MAX_CDT_NODES];
        to_visit[0] = node as u16;
        let mut to_visit_count = 1;

        let mut post_order = [0u16; MAX_CDT_NODES];
        let mut post_order_count = 0;

        while to_visit_count > 0 {
            to_visit_count -= 1;
            let current = to_visit[to_visit_count] as u32;
            let cur_idx = current as usize;
            if cur_idx >= MAX_CDT_NODES || !self.nodes[cur_idx].allocated {
                continue;
            }
            if post_order_count < MAX_CDT_NODES {
                post_order[post_order_count] = current as u16;
                post_order_count += 1;
            } else {
                // F-CNODE-1-6: unreachable while `count` bounds the subtree,
                // but a truncation would orphan live descendants — log
                // rather than swallow.
                crate::serial_println!(
                    "[CDT] revoke post-order worklist truncated at {}",
                    MAX_CDT_NODES
                );
            }

            // Push all children onto the visit stack
            let mut child = self.nodes[cur_idx].first_child;
            while child != CDT_NONE {
                let child_idx = child as usize;
                if child_idx >= MAX_CDT_NODES {
                    break;
                }
                if self.nodes[child_idx].allocated {
                    if to_visit_count < MAX_CDT_NODES {
                        to_visit[to_visit_count] = child as u16;
                        to_visit_count += 1;
                    } else {
                        // F-CNODE-1-6: same unreachable bound — a dropped
                        // child would survive the revoke silently.
                        crate::serial_println!(
                            "[CDT] revoke visit stack truncated at {}",
                            MAX_CDT_NODES
                        );
                    }
                }
                child = self.nodes[child_idx].next_sibling;
            }
        }

        // F-EXP-REV-1: capture the target's parent before the free
        // loop clears it — the phantom-ancestor collapse below walks
        // up from here.
        let mut ancestor = self.nodes[idx].parent;

        // Process in reverse order (post-order: children freed before parents)
        for i in (0..post_order_count).rev() {
            let revoked = post_order[i] as u32;
            let rev_idx = revoked as usize;
            if rev_idx >= MAX_CDT_NODES || !self.nodes[rev_idx].allocated {
                continue;
            }

            self.nodes[rev_idx].valid = false;

            let parent = self.nodes[rev_idx].parent;
            if parent != CDT_NONE {
                self.remove_from_parent(parent, revoked);
            }

            self.free_node(revoked);
        }

        // F-EXP-REV-1 phantom collapse: a deleted cap's edge stays
        // allocated-but-invalid (`mark_deleted`) while it anchors live
        // children. Once its last child dies — here, or on any later
        // revoke — the dead childless ancestor chain collapses upward
        // and the phantom node ids return to the free list. Bounded by
        // the parent chain (acyclic by construction); a live ancestor
        // stops the walk immediately.
        while ancestor != CDT_NONE {
            let anc_idx = ancestor as usize;
            if anc_idx >= MAX_CDT_NODES || !self.nodes[anc_idx].allocated {
                break;
            }
            let dead_phantom =
                !self.nodes[anc_idx].valid && self.nodes[anc_idx].first_child == CDT_NONE;
            if !dead_phantom {
                break;
            }
            let next = self.nodes[anc_idx].parent;
            if next != CDT_NONE {
                self.remove_from_parent(next, ancestor);
            }
            self.free_node(ancestor);
            ancestor = next;
        }
    }

    /// F-EXP-REV-1: tombstone a drained cap's edge without revoking it.
    /// The node stays allocated so its live children keep their parent
    /// anchor (delete is not revoke), but `valid` drops so the edge is
    /// dead to every (index,generation) lookup and, once childless, the
    /// phantom-collapse pass in `revoke` reclaims it.
    pub fn mark_deleted(&mut self, node: CdtNodeId) {
        if node == CDT_NONE {
            return;
        }
        let idx = node as usize;
        if idx < MAX_CDT_NODES && self.nodes[idx].allocated {
            self.nodes[idx].valid = false;
        }
    }

    /// F-EXP-REV-1: true while `node` anchors at least one live child
    /// edge. Deleting a capability must never kill its children (the
    /// seL4 delete ≠ revoke discipline): when a CNode is freed, a
    /// drained cap whose edge still has children leaves the edge in
    /// place as their parent anchor — the edge is freed only when
    /// childless.
    pub fn has_live_children(&self, node: CdtNodeId) -> bool {
        node != CDT_NONE
            && (node as usize) < MAX_CDT_NODES
            && self.nodes[node as usize].allocated
            && self.nodes[node as usize].first_child != CDT_NONE
    }

    /// R-19-1: check if `node` is a live, non-revoked, unrecycled CDT edge
    /// with the exact generation `gen`.
    pub fn is_valid_at(&self, node: CdtNodeId, generation: u32) -> bool {
        if node == CDT_NONE || generation == 0 {
            return false;
        }
        let idx = node as usize;
        idx < MAX_CDT_NODES
            && self.nodes[idx].allocated
            && self.nodes[idx].valid
            && self.nodes[idx].generation == generation
    }

    /// R-19-1: generation-blind allocation/validity check. Used only for
    /// structural CDT walks and internal derivation; cap-facing callers use
    /// `is_valid_at`.
    pub(crate) fn is_allocated_valid(&self, node: CdtNodeId) -> bool {
        if node == CDT_NONE {
            return false;
        }
        let idx = node as usize;
        idx < MAX_CDT_NODES && self.nodes[idx].allocated && self.nodes[idx].valid
    }

    /// Get the number of active nodes.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Number of nodes still available for capability derivation.
    pub fn available(&self) -> usize {
        MAX_CDT_NODES - self.count
    }

    /// Get the depth of a node (distance from root).
    pub fn depth(&self, node: CdtNodeId) -> usize {
        let mut d: usize = 0;
        let mut current = node;
        while current != CDT_NONE {
            let idx = current as usize;
            if idx >= MAX_CDT_NODES {
                break;
            }
            current = self.nodes[idx].parent;
            d += 1;
        }
        d.saturating_sub(1)
    }

    // ── Private helpers ─────────────────────────────────────────────

    fn alloc_node(&mut self) -> Option<(CdtNodeId, u32)> {
        // F-CS-1: park retired nodes queued at the free head BEFORE
        // judging exhaustion -- defensive depth, not a live-defect fix:
        // the premise is unreachable under single-init. No path queues
        // a `generation == NODE_GEN_RETIRED` node onto the free list --
        // `free_node`'s RETIRED arm clears links and never pushes,
        // `init` runs exactly once at boot (cap/mod.rs) before any
        // retirement exists and preserves generation rather than
        // resetting it, and a re-init on a populated CDT would corrupt
        // live `next_sibling` links anyway. The retired-head state the
        // loop guards against never reaches the free list; the loop is
        // honest dead-code hardening (the audit's F-CS-1 severity was
        // overstated -- no live starvation was reachable). Parked nodes
        // stay counted, permanently shrinking the arena.
        while self.free_head != CDT_NONE
            && self.nodes[self.free_head as usize].generation == NODE_GEN_RETIRED
        {
            let idx = self.free_head as usize;
            self.free_head = self.nodes[idx].next_sibling;
            self.nodes[idx].allocated = true;
            self.nodes[idx].valid = false;
            self.count += 1;
        }
        if self.free_head == CDT_NONE {
            // Out of static slots — the arena ceiling, reported with the
            // live count so the refusal is observable, never silent.
            crate::serial_println!(
                "[CDT] node arena exhausted used={}/{}",
                self.count,
                MAX_CDT_NODES
            );
            return None;
        }

        let id = self.free_head;
        let idx = id as usize;
        self.free_head = self.nodes[idx].next_sibling;
        let Some(next_gen) = self.nodes[idx].generation.checked_add(1) else {
            // F-CNODE-1-5: documented-dead arm — NODE_GEN_RETIRED entries
            // are retired above and generations only ever climb, so
            // `generation == u32::MAX` can never reach this point. Kept as
            // a drift witness for callers grepping the retirement shape.
            self.nodes[idx].generation = NODE_GEN_RETIRED;
            self.nodes[idx].allocated = true;
            self.nodes[idx].valid = false;
            self.count += 1;
            return None;
        };

        self.nodes[idx] = CdtEntry {
            parent: CDT_NONE,
            first_child: CDT_NONE,
            next_sibling: CDT_NONE,
            generation: next_gen,
            valid: false,
            allocated: true,
        };
        self.count += 1;
        Some((id, next_gen))
    }

    fn free_node(&mut self, node: CdtNodeId) {
        let idx = node as usize;
        if self.nodes[idx].generation == NODE_GEN_RETIRED {
            self.nodes[idx].allocated = false;
            self.nodes[idx].valid = false;
            // F-CNODE-1-11: clear the structural links too — a freed node
            // must not keep pointing at a live parent or child chain.
            self.nodes[idx].parent = CDT_NONE;
            self.nodes[idx].first_child = CDT_NONE;
            self.nodes[idx].next_sibling = CDT_NONE;
            // F-CFX-REV-4 (corr-w25-fix-capspace-rev): keep the ghost
            // counted -- park-convention parity with alloc_node's skip
            // loop. A retired node can never re-enter the arena, so
            // un-counting it here would inflate `available()` by
            // permanently-unreachable slots.
            return;
        }
        self.nodes[idx].allocated = false;
        self.nodes[idx].valid = false;
        self.nodes[idx].parent = CDT_NONE;
        self.nodes[idx].first_child = CDT_NONE;
        self.nodes[idx].next_sibling = self.free_head;
        self.free_head = node;
        self.count -= 1;
    }

    fn remove_from_parent(&mut self, parent: CdtNodeId, child: CdtNodeId) {
        let parent_idx = parent as usize;

        if self.nodes[parent_idx].first_child == child {
            self.nodes[parent_idx].first_child = self.nodes[child as usize].next_sibling;
            return;
        }

        let mut prev = self.nodes[parent_idx].first_child;
        while prev != CDT_NONE {
            let prev_idx = prev as usize;
            if self.nodes[prev_idx].next_sibling == child {
                self.nodes[prev_idx].next_sibling = self.nodes[child as usize].next_sibling;
                return;
            }
            prev = self.nodes[prev_idx].next_sibling;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Finding #5: `init(0)` must not panic. The previous loop bound
    /// `0..(actual_cap - 1)` and index `self.nodes[actual_cap - 1]`
    /// underflow / index out of bounds when capacity == 0.
    #[test]
    fn init_zero_capacity_does_not_panic() {
        let mut cdt = CapDerivationTree::new();
        cdt.init(0); // must not panic
        assert_eq!(cdt.count(), 0);
        assert_eq!(cdt.available(), MAX_CDT_NODES);
        // A zero-capacity init must leave the CDT unusable (no free slots).
        assert!(cdt.create_root().is_none(), "no free slots after init(0)");
    }

    /// Sanity: a normal init still works and can allocate a root.
    #[test]
    fn init_normal_capacity_works() {
        let mut cdt = CapDerivationTree::new();
        cdt.init(64);
        assert!(cdt.create_root().is_some());
    }
}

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
pub static CDT: Mutex<CapDerivationTree> = Mutex::new(CapDerivationTree::new());

/// Node identifier in the CDT.
pub type CdtNodeId = u32;

/// Sentinel value for "no node".
pub const CDT_NONE: CdtNodeId = u32::MAX;

/// Maximum number of CDT nodes.
///
/// Sized to parity with the frame-object registry
/// (`space::MAX_REGISTRY_FRAMES` = 12288) so every live frame object can
/// hold a capability edge. The ADR-0005 agent-memory grant model banks
/// one frame cap per provisioned 4 KiB page (one live cap ⇒ one CDT
/// node), so the default profile's 16 MiB LLM heap (4096 pages) + 2 MiB
/// vision heap + LLM worker stacks need ~4.6k simultaneous edges — the
/// old 2048-node pool exhausted mid-provision and silently killed agent
/// spawn (the loader surfaced it as a generic "untypeds exhausted").
pub const MAX_CDT_NODES: usize = 12288;

/// L14-2 (lane-14 sec-capiso): maximum delegation depth — the number of
/// parent→child hops a capability may accumulate along one chain.
///
/// Every cap-propagating operation (retype, mint, copy, Vm-family spawn,
/// IPC transfer) derives exactly one child edge per cap, so without a
/// bound a single delegation chain could grow to the full pool depth and
/// pin up to `MAX_CDT_NODES` nodes for the lifetime of the held caps.
/// Bounding chain depth buys three things:
///   * a single chain consumes at most `MAX_CDT_DEPTH` of
///     `MAX_CDT_NODES` edges — 64/12288 ≈ 0.5% of the pool — so
///     depth-driven exhaustion needs ≥ 12288/64 = 192 disjoint chains;
///   * `depth()` and per-chain walks stay O(64), never O(pool);
///   * "how far can this authority diffuse" is a decidable distance.
///
/// Breadth (sibling count) is NOT bounded by this limit — total node
/// consumption is still governed by pool capacity plus the fail-closed
/// `available()` pre-checks at each call site; a per-principal quota is
/// the remaining mitigation for pool exhaustion (see the lane-14 report,
/// finding F-L14-2).
pub const MAX_CDT_DEPTH: usize = 64;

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
    /// Revoke traversal worklists. Owned by the tree (BSS), not the
    /// kernel stack, so a full-capacity sweep never allocates
    /// `2 × MAX_CDT_NODES` words of stack — fatal once the node budget
    /// grew past a few thousand.
    to_visit: [CdtNodeId; MAX_CDT_NODES],
    post_order: [CdtNodeId; MAX_CDT_NODES],
    free_head: CdtNodeId,
    count: usize,
}

impl CapDerivationTree {
    /// Create an empty CDT.
    pub const fn new() -> Self {
        Self {
            nodes: [CdtEntry::empty(); MAX_CDT_NODES],
            to_visit: [CDT_NONE; MAX_CDT_NODES],
            post_order: [CDT_NONE; MAX_CDT_NODES],
            free_head: CDT_NONE,
            count: 0,
        }
    }

    /// Initialize the CDT with pre-allocated capacity.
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
            self.nodes[i] = CdtEntry::empty();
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

        // L14-2: refuse delegation past the depth bound. Checked before
        // `alloc_node` so a depth refusal never burns a slot (a retired-
        // generation alloc consumes one permanently). Enforced inside
        // `derive` itself so every path — mint, copy, Vm-family spawn,
        // IPC deposit — is bounded with no bypass.
        if self.depth(parent) >= MAX_CDT_DEPTH {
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
        // using an iterative traversal over the lock-owned worklists —
        // they live in the tree (BSS), not on the kernel stack, so a
        // full-capacity sweep cannot overflow the stack now that the node
        // budget is large.
        self.to_visit[0] = node;
        let mut to_visit_count = 1;
        let mut post_order_count = 0;

        while to_visit_count > 0 {
            to_visit_count -= 1;
            let current = self.to_visit[to_visit_count];
            let cur_idx = current as usize;
            if cur_idx >= MAX_CDT_NODES || !self.nodes[cur_idx].allocated {
                continue;
            }
            if post_order_count < MAX_CDT_NODES {
                self.post_order[post_order_count] = current;
                post_order_count += 1;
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
                        self.to_visit[to_visit_count] = child;
                        to_visit_count += 1;
                    }
                }
                child = self.nodes[child_idx].next_sibling;
            }
        }

        // Process in reverse order (post-order: children freed before parents)
        for i in (0..post_order_count).rev() {
            let revoked = self.post_order[i];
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
    ///
    /// The walk is hard-capped at `MAX_CDT_NODES` iterations — a parent
    /// chain can never legitimately exceed the pool, so the cap only
    /// terminates a (corruption-only) cycle and keeps this O(pool)
    /// worst-case even though `derive` bounds live chains to
    /// `MAX_CDT_DEPTH`.
    pub fn depth(&self, node: CdtNodeId) -> usize {
        let mut d: usize = 0;
        let mut current = node;
        while current != CDT_NONE && d <= MAX_CDT_NODES {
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
        if self.free_head == CDT_NONE {
            // Out of static slots!
            return None;
        }

        let id = self.free_head;
        let idx = id as usize;
        self.free_head = self.nodes[idx].next_sibling;

        // R-19-1: retire rather than wrap.
        if self.nodes[idx].generation == NODE_GEN_RETIRED {
            self.nodes[idx].allocated = true;
            self.nodes[idx].valid = false;
            self.count += 1;
            return None;
        }

        let Some(next_gen) = self.nodes[idx].generation.checked_add(1) else {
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
            self.count -= 1;
            return;
        }
        self.nodes[idx].allocated = false;
        self.nodes[idx].valid = false;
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

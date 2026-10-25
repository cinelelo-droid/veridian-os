//! # Capability Derivation Tree (CDT)
//!
//! Tracks parent-child relationships between capabilities for delegation
//! and cascade revocation. When a capability is revoked, all of its
//! descendants in the CDT are also invalidated.
//!
//! Uses a static pre-allocated array to achieve zero-dynamic-allocation.

use crate::irqmutex::IrqMutex as Mutex;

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
/// Breadth (sibling count) is NOT bounded by this limit — breadth is
/// bounded per-principal by [`CDT_QUOTA_PER_PRINCIPAL`] (lane-09, closes
/// the lane-14 F-L14-2 follow-up).
pub const MAX_CDT_DEPTH: usize = 64;

// ─── Lane-09 (memory-mm): per-principal CDT breadth quota ────────────
//
// Closes the deferred lane-14 finding F-L14-2 (same cross-tenant DoS
// class as the original P0-2 audit item): `MAX_CDT_DEPTH` bounds chain
// depth, but sibling breadth was bounded only by the global pool — one
// hostile principal minting/retyping caps in a loop could pin all
// `MAX_CDT_NODES` edges and starve every other tenant.
//
// Model — HOLDER-PAYS: every live node carries the generation-exact
// identity of the CSpace root the cap was installed into (the
// "principal"). Node-allocating operations (`create_root`, `derive`)
// charge that principal's counter; `free_node` refunds it — including
// each node of a cascade revoke, so mixed-owner subtrees account
// correctly. Holder-pays is the only self-consistent model: the
// principal whose quota an edge consumes is exactly the one holding the
// cap that pins it, and it can always reclaim the charge by revoking.
// Charging the initiator instead would let a receiver pin a sender's
// quota forever by simply not revoking deposited caps.
//
// The principal key packs `(cnode_generation << 32) | cnode_id` —
// generation-exact, so a recycled root CNode slot never inherits a dead
// owner's charge and freeing a dead owner's orphan nodes can never
// refund the slot's new owner.

/// Identity of a quota principal: `(cnode_generation << 32) | cnode_id`,
/// the generation-exact root-CSpace handle a cap lives under.
pub type CdtPrincipal = u64;

/// Sentinel "no principal" — unaccounted nodes (retired-generation
/// slots) carry this and are never charged or refunded.
pub const CDT_NO_PRINCIPAL: CdtPrincipal = 0;

/// Pack a `(root CNode id, generation)` pair into a [`CdtPrincipal`].
pub const fn principal_key(cnode_id: u64, cnode_generation: u32) -> CdtPrincipal {
    (cnode_id & 0xFFFF_FFFF) | ((cnode_generation as u64) << 32)
}

/// Number of distinct principals the quota table can name — parity with
/// the CNode registry bound (`space::MAX_REGISTRY_CNODES`), since every
/// principal is a root-CNode registry slot. `space.rs` const-asserts
/// equality so the tables cannot drift.
pub const MAX_CDT_PRINCIPALS: usize = 256;

/// Standard per-principal live-node quota — 1/4 of the global pool.
/// One hostile principal can pin at most a quarter of the edges; global
/// exhaustion now needs ≥ 4 colluding tenants instead of one loop.
pub const CDT_QUOTA_PER_PRINCIPAL: u32 = (MAX_CDT_NODES / 4) as u32;

/// Elevated quota for the SystemManager bootstrap root (init). The
/// ADR-0005 grant model banks every agent-provisioned frame edge inside
/// init's own CSpace (grant tanks): the default profile alone needs
/// ~4.6k edges and the worst-case mem+image grant is ~8k, so a standard
/// share would kill agent spawn. Stamped by `create_root_cspace` for
/// `RootCspaceProfile::SystemManager` before the first charge.
pub const CDT_QUOTA_BOOTSTRAP: u32 = ((MAX_CDT_NODES * 3) / 4) as u32;

/// Typed failure for node-allocating CDT operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CdtError {
    /// Parent edge missing, dead, or generation-stale.
    InvalidParent,
    /// Delegation chain already at [`MAX_CDT_DEPTH`].
    DepthBound,
    /// The charged principal's live-node count reached its share.
    QuotaExhausted,
    /// Global free list empty (or a generation-retired slot was burned).
    PoolExhausted,
    /// The owner key does not name a chargeable principal slot.
    InvalidPrincipal,
}

impl CdtError {
    /// Static description for the `&'static str` error channel the
    /// capability layer reports through.
    pub fn as_str(self) -> &'static str {
        match self {
            CdtError::InvalidParent => "source capability has invalid CDT node",
            CdtError::DepthBound => "CDT delegation depth bound reached",
            CdtError::QuotaExhausted => "CDT node quota exhausted for CSpace owner",
            CdtError::PoolExhausted => "CDT node pool exhausted",
            CdtError::InvalidPrincipal => "CDT quota principal invalid",
        }
    }
}

/// Per-principal live-node counter. Keyed by root-CNode slot index; the
/// stored `generation` makes the counter generation-exact — a recycled
/// slot id starts a fresh counter rather than inheriting the dead
/// owner's charge.
#[derive(Clone, Copy)]
struct PrincipalQuota {
    /// Generation of the CNode slot this counter belongs to.
    generation: u32,
    /// Live-node ceiling for this principal.
    limit: u32,
    /// Live nodes currently attributed to `(id, generation)`.
    count: u32,
}

impl PrincipalQuota {
    const fn empty() -> Self {
        Self {
            generation: 0,
            limit: CDT_QUOTA_PER_PRINCIPAL,
            count: 0,
        }
    }
}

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
    /// Lane-09: generation-exact principal this edge is charged to —
    /// the CSpace root holding the cap that pins this node.
    /// [`CDT_NO_PRINCIPAL`] marks an unaccounted (retired-generation)
    /// occupant; the charge is written after `alloc_node` succeeds and
    /// refunded by `free_node`.
    owner: CdtPrincipal,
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
            owner: CDT_NO_PRINCIPAL,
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
    /// F-10: number of valid entries of `post_order` left by the last
    /// `revoke` — the node ids it freed (`last_revoked`).
    post_order_len: usize,
    /// Lane-09: per-principal live-node counters, indexed by root-CNode
    /// slot id (slot 0 is unused — ids are 1-based).
    quotas: [PrincipalQuota; MAX_CDT_PRINCIPALS + 1],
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
            post_order_len: 0,
            quotas: [PrincipalQuota::empty(); MAX_CDT_PRINCIPALS + 1],
            free_head: CDT_NONE,
            count: 0,
        }
    }

    /// Initialize the CDT with pre-allocated capacity.
    pub fn init(&mut self, capacity: usize) {
        // Lane-09: re-init must also reset the quota counters — host tests
        // re-`init` the static CDT between fixtures and would otherwise
        // inherit stale charges.
        self.quotas = [PrincipalQuota::empty(); MAX_CDT_PRINCIPALS + 1];
        // F-10: a re-init frees every node without `revoke`, so caps still
        // sitting in slots may now carry dead edges — the next revoke must
        // take the full sweep.
        self.post_order_len = 0;
        super::cnode::cdt_slot_index_mark_stale();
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

    /// Allocate a new root node (no parent), charged to `owner`.
    /// Returns `(node id, generation)`.
    pub fn create_root(&mut self, owner: CdtPrincipal) -> Result<(CdtNodeId, u32), CdtError> {
        let quota_idx = self.quota_prepare(owner)?;
        let (id, generation) = self.alloc_node().ok_or(CdtError::PoolExhausted)?;
        self.quota_commit(quota_idx);
        let idx = id as usize;
        self.nodes[idx].owner = owner;
        self.nodes[idx].valid = true;
        self.nodes[idx].parent = CDT_NONE;
        Ok((id, generation))
    }

    /// Derive a child node from a parent, charged to `owner` — the
    /// principal the new cap will live under (the holder), NOT the
    /// parent's owner. For IPC deposit that is the receiver; for
    /// mint/copy/spawn it is the caller's root.
    /// Returns `(node id, generation)`.
    pub fn derive(
        &mut self,
        parent: CdtNodeId,
        owner: CdtPrincipal,
    ) -> Result<(CdtNodeId, u32), CdtError> {
        if parent == CDT_NONE || !self.is_allocated_valid(parent) {
            return Err(CdtError::InvalidParent);
        }

        // L14-2: refuse delegation past the depth bound. Checked before
        // `alloc_node` so a depth refusal never burns a slot (a retired-
        // generation alloc consumes one permanently). Enforced inside
        // `derive` itself so every path — mint, copy, Vm-family spawn,
        // IPC deposit — is bounded with no bypass.
        if self.depth(parent) >= MAX_CDT_DEPTH {
            return Err(CdtError::DepthBound);
        }

        // Lane-09: same fail-closed placement for the breadth bound —
        // checked inside `derive` (and `create_root`) so every path is
        // charged with no bypass, and a quota refusal burns no slot.
        let quota_idx = self.quota_prepare(owner)?;
        let (child, generation) = self.alloc_node().ok_or(CdtError::PoolExhausted)?;
        self.quota_commit(quota_idx);
        let parent_idx = parent as usize;
        let child_idx = child as usize;

        // Set up child
        self.nodes[child_idx].owner = owner;
        self.nodes[child_idx].valid = true;
        self.nodes[child_idx].parent = parent;

        // Insert as first child of parent
        self.nodes[child_idx].next_sibling = self.nodes[parent_idx].first_child;
        self.nodes[parent_idx].first_child = child;

        Ok((child, generation))
    }

    /// Revoke a node and all its descendants.
    ///
    /// F-10: the freed ids are left in [`Self::last_revoked`] until the
    /// next `revoke`, and if any of them is still held by a CNode slot
    /// the slot index is flagged stale (`cnode::cdt_slot_index_note_freed`)
    /// so a later `SYS_CNODE_REVOKE` falls back to the full sweep — the
    /// SYS_CNODE_REVOKE path itself sweeps its own set and restores the
    /// flag.
    pub fn revoke(&mut self, node: CdtNodeId) {
        self.post_order_len = 0;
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
        self.post_order_len = post_order_count;
        super::cnode::cdt_slot_index_note_freed(&self.post_order[..post_order_count]);
    }

    /// F-10: node ids freed by the most recent [`Self::revoke`] (target
    /// and every descendant), in pre-order. Empty after `init` or a no-op
    /// revoke. Entries skipped during the free pass (already unallocated)
    /// are included; they hold no slot, so the indexed sweep ignores them.
    pub fn last_revoked(&self) -> &[CdtNodeId] {
        &self.post_order[..self.post_order_len]
    }

    /// F-10 (option b): number of live direct children of `node` — the
    /// derivations (mint / copy / IPC deposit / spawn install) a revoke of
    /// `node` would sweep besides `node` itself. `0` means a revoke of
    /// `node` is a pure self-delete of a leaf; `>0` means a subtree
    /// revoke. Bounded by `MAX_CDT_NODES` iterations (a sibling chain can
    /// never legitimately exceed the pool; the cap only terminates a
    /// corruption-only cycle). A stale / free `node` has no children.
    pub fn live_child_count(&self, node: CdtNodeId) -> usize {
        if !self.is_allocated_valid(node) {
            return 0;
        }
        let mut n = 0usize;
        let mut child = self.nodes[node as usize].first_child;
        let mut steps = 0usize;
        while child != CDT_NONE && steps < MAX_CDT_NODES {
            let idx = child as usize;
            if idx >= MAX_CDT_NODES {
                break;
            }
            if self.nodes[idx].allocated && self.nodes[idx].valid {
                n += 1;
            }
            child = self.nodes[idx].next_sibling;
            steps += 1;
        }
        n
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

    // ── Lane-09 per-principal quota ─────────────────────────────────

    /// Generation-exact headroom check for `owner`. On first use (or
    /// after the principal's root-CNode slot rolled to a new generation)
    /// the counter is (re)created at the standard share — a recycled
    /// root never inherits the dead owner's charge. Returns the quota
    /// table index to pass to [`Self::quota_commit`] once the node is
    /// known allocated.
    fn quota_prepare(&mut self, owner: CdtPrincipal) -> Result<usize, CdtError> {
        let id = (owner & 0xFFFF_FFFF) as usize;
        let generation = (owner >> 32) as u32;
        if id == 0 || id > MAX_CDT_PRINCIPALS {
            return Err(CdtError::InvalidPrincipal);
        }
        let entry = &mut self.quotas[id];
        if entry.generation != generation {
            *entry = PrincipalQuota {
                generation,
                limit: CDT_QUOTA_PER_PRINCIPAL,
                count: 0,
            };
        }
        if entry.count >= entry.limit {
            return Err(CdtError::QuotaExhausted);
        }
        Ok(id)
    }

    /// Charge one node to a principal that already passed
    /// [`Self::quota_prepare`] — infallible because the headroom check
    /// and this commit run inside the same `&mut self` hold.
    fn quota_commit(&mut self, index: usize) {
        self.quotas[index].count += 1;
    }

    /// Refund one node to the principal that owned it. Generation-exact:
    /// if the slot already rolled to a newer generation the dead owner's
    /// counter is gone and there is nothing to refund — the charge dies
    /// with the counter, never leaks into the new owner's.
    fn quota_release(&mut self, owner: CdtPrincipal) {
        let id = (owner & 0xFFFF_FFFF) as usize;
        if id == 0 || id > MAX_CDT_PRINCIPALS {
            return;
        }
        let generation = (owner >> 32) as u32;
        let entry = &mut self.quotas[id];
        if entry.generation == generation {
            // saturating: the accounting must never panic a revoke path
            // even if an owner tag were ever stamped inconsistently.
            entry.count = entry.count.saturating_sub(1);
        }
    }

    /// Stamp a principal's quota class. `create_root_cspace` calls this
    /// for the SystemManager root BEFORE its first charge so the
    /// bootstrap share covers every bootstrap edge; host tests use it to
    /// shrink a fixture principal's share. A generation-exact reset
    /// applies the new limit; a live counter only retunes the ceiling.
    pub fn set_principal_limit(&mut self, owner: CdtPrincipal, limit: u32) {
        let id = (owner & 0xFFFF_FFFF) as usize;
        if id == 0 || id > MAX_CDT_PRINCIPALS {
            return;
        }
        let generation = (owner >> 32) as u32;
        let entry = &mut self.quotas[id];
        if entry.generation != generation {
            *entry = PrincipalQuota {
                generation,
                limit,
                count: 0,
            };
        } else {
            entry.limit = limit;
        }
    }

    /// Live nodes currently charged to `owner`, or `None` when the key
    /// names no chargeable slot / has no live counter.
    pub fn principal_usage(&self, owner: CdtPrincipal) -> Option<u32> {
        let id = (owner & 0xFFFF_FFFF) as usize;
        if id == 0 || id > MAX_CDT_PRINCIPALS {
            return None;
        }
        let generation = (owner >> 32) as u32;
        let entry = &self.quotas[id];
        (entry.generation == generation).then_some(entry.count)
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
            // Lane-09: retired occupants carry no charge — the previous
            // owner's tag was already refunded at its own free, and a
            // stale tag here would double-refund on the next free.
            self.nodes[idx].owner = CDT_NO_PRINCIPAL;
            self.count += 1;
            return None;
        }

        let Some(next_gen) = self.nodes[idx].generation.checked_add(1) else {
            self.nodes[idx].generation = NODE_GEN_RETIRED;
            self.nodes[idx].allocated = true;
            self.nodes[idx].valid = false;
            self.nodes[idx].owner = CDT_NO_PRINCIPAL;
            self.count += 1;
            return None;
        };

        self.nodes[idx] = CdtEntry {
            parent: CDT_NONE,
            first_child: CDT_NONE,
            next_sibling: CDT_NONE,
            generation: next_gen,
            owner: CDT_NO_PRINCIPAL,
            valid: false,
            allocated: true,
        };
        self.count += 1;
        Some((id, next_gen))
    }

    fn free_node(&mut self, node: CdtNodeId) {
        let idx = node as usize;
        // Lane-09: refund the edge's owner before anything else — every
        // free path (single revoke and each node of a cascade) releases
        // exactly its own charge, and the tag is cleared so a recycled
        // id can never refund twice.
        let owner = self.nodes[idx].owner;
        self.nodes[idx].owner = CDT_NO_PRINCIPAL;
        self.quota_release(owner);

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

    /// Test principal: root CNode id 1, generation 1.
    const OWNER: CdtPrincipal = principal_key(1, 1);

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
        assert!(
            cdt.create_root(OWNER).is_err(),
            "no free slots after init(0)"
        );
    }

    /// Sanity: a normal init still works and can allocate a root.
    #[test]
    fn init_normal_capacity_works() {
        let mut cdt = CapDerivationTree::new();
        cdt.init(64);
        assert!(cdt.create_root(OWNER).is_ok());
    }

    /// Lane-09: a quota refusal is typed and burns no pool slot.
    #[test]
    fn quota_exhaustion_is_typed_and_burns_nothing() {
        let mut cdt = CapDerivationTree::new();
        cdt.init(64);
        cdt.set_principal_limit(OWNER, 2);
        let (root, _) = cdt.create_root(OWNER).expect("root");
        cdt.derive(root, OWNER).expect("first child");
        assert_eq!(cdt.principal_usage(OWNER), Some(2));
        assert_eq!(cdt.derive(root, OWNER), Err(CdtError::QuotaExhausted));
        assert_eq!(cdt.create_root(OWNER), Err(CdtError::QuotaExhausted));
        // The refusal consumed no pool slot and no charge.
        assert_eq!(cdt.principal_usage(OWNER), Some(2));
        // A different principal is unaffected.
        let other = principal_key(2, 1);
        assert!(cdt.create_root(other).is_ok());
        assert_eq!(cdt.principal_usage(other), Some(1));
    }

    /// Lane-09: freeing refunds exactly the node's owner — including a
    /// whole cascade, where each node may carry a different owner.
    #[test]
    fn revoke_refunds_owner_per_node() {
        let mut cdt = CapDerivationTree::new();
        cdt.init(64);
        let a = principal_key(1, 1);
        let b = principal_key(2, 1);
        let (root, _) = cdt.create_root(a).expect("root");
        let (child, _) = cdt.derive(root, b).expect("child owned by b");
        cdt.derive(child, a).expect("grandchild owned by a");
        assert_eq!(cdt.principal_usage(a), Some(2));
        assert_eq!(cdt.principal_usage(b), Some(1));
        cdt.revoke(root); // cascades: frees all three, each refunds its own owner
        assert_eq!(cdt.principal_usage(a), Some(0));
        assert_eq!(cdt.principal_usage(b), Some(0));
        assert_eq!(cdt.count(), 0);
    }

    /// Lane-09: a recycled principal id never inherits the dead owner's
    /// charge, and freeing the dead owner's nodes never refunds the new
    /// owner's counter.
    #[test]
    fn generation_exactness_isolates_recycled_principals() {
        let mut cdt = CapDerivationTree::new();
        cdt.init(64);
        let dead = principal_key(3, 1);
        let (root, _) = cdt.create_root(dead).expect("dead owner's root");
        assert_eq!(cdt.principal_usage(dead), Some(1));

        // Slot id 3 rolls to generation 2 — a different principal.
        let live = principal_key(3, 2);
        cdt.set_principal_limit(live, 1);
        // The live owner's fresh counter is not the dead one's residue.
        assert_eq!(cdt.principal_usage(live), Some(0));
        let (own, _) = cdt.create_root(live).expect("live owner's root");
        assert_eq!(cdt.principal_usage(live), Some(1));
        assert_eq!(cdt.create_root(live), Err(CdtError::QuotaExhausted));

        // Freeing the dead owner's orphan does NOT refund the live owner
        // (still at its 1-node ceiling) and does not corrupt accounting.
        cdt.revoke(root);
        assert_eq!(cdt.principal_usage(live), Some(1));
        assert_eq!(cdt.create_root(live), Err(CdtError::QuotaExhausted));
        cdt.revoke(own);
        assert_eq!(cdt.principal_usage(live), Some(0));
    }
}

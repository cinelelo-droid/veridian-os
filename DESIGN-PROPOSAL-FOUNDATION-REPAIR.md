# DESIGN PROPOSAL — VeridianOS foundation repair (R-19-1 / R-19-2 / R-19-3)

**Status: RATIFIED-AMENDED** — architect verdict recorded in
`PLAN-PHASE19.md` §19.0. The seven §4 open questions are ruled there; the
design text below stands as proposed, subject to those rulings.

~~**Status: DRAFT / UNRATIFIED.**~~ This document was a design consultation
deliverable. It proposes changes to ratified contract text; every such change is
marked as a **proposed amendment** and carries no force until the architect
ratifies it separately. Nothing here is implemented, and no source file outside
this document (plus a one-line correction to the audit report) is touched by
this engagement.

| Field | Value |
|---|---|
| Base commit | `3dbf718` (audit report) on top of `8dc806be`, branch `hoplite/parion-f1e092d0` |
| Engagement | design only; no implementation, no ABI allocation, no ratification |
| Inputs | `AUDIT-EXTERNAL-2026-09-10.md` (F-1, F-2, F-3, F-5, F-7, F-9, F-10, F-11); `docs/ring0/decisions/ADR-0001-CPTR-IDENTITY-AND-SLOT-REUSE.md`; `docs/ring0/R0_6_IOMMU_DESIGN.md` §2.2/§2.6/§3.2; `PLAN-PHASE18.md` §18.7 (A-18-a/b/c); `kernel/src/cap/{capability,cdt,cnode,space,untyped}.rs`; `kernel/src/platform/broker/{broker,authority}.rs` |
| Constraints honoured | `no_std`; `heapless`/static tables only; every bound explicit; fail-closed defaults; no public ABI change except one pinned error-code addition (§3.9); no silent divergence from ratified text |
| Verification method | source reading only. No Rust toolchain exists in the review environment (`which cargo rustc rustup` is empty; `rust-toolchain.toml` pins `nightly-2026-09-02`), so **nothing in this document has been compiled or executed.** Every size, cost, and behaviour claim is derived from source and is marked where it is an estimate. |

## 0. Summary

Three repairs, in dependency order. R-19-2 and R-19-3 both consume R-19-1's
identity primitive; R-19-1 stands alone.

| Repair | Fixes | Invariant restored | Core mechanism |
|---|---|---|---|
| **R-19-1** Capability identity with generations | F-1 (critical) | A capability names the object *instance* and the derivation *edge* it was minted for, for as long as it is resolvable | `u32` generation on every registry slot and every CDT node; a copy stamped into `Capability`; exact comparison at resolution and in every reference predicate |
| **R-19-2** Untyped parentage and reclaim | F-2 (critical), F-7 (low) | Physical memory returns to the PMM exactly once, and only after every object carved from it is gone | Parent back-reference in the registry slot header; `UntypedProvenance`; untyped moved to the *last* teardown rank; typed `PMM::free` |
| **R-19-3** Single reclaim trigger + rights masking | F-3 (high), F-5 (medium), F-7 (low), F-4 (medium) | `CNode::revoke` is the destruction trigger the contract says it is; a created capability never carries more authority than the authority that created it | One `reclaim_pass` shared by revoke and destroy; a bounded deferred-quiesce queue; a cursor-based orphan sweep; `child_rights = family_mask ∩ authority_rights` |

### 0.1 Consolidated proposed amendments

Each is argued in place; this is the register.

| Id | Target text | Delta | Section |
|---|---|---|---|
| **A-19-1** | R0.6 §3.2 ("the caller must call `DmaDomain::quiesce` first and then retry the revocation") | When the last valid cap to a domain is revoked, no caller remains who *can* quiesce it. The kernel performs the §3.2 quiesce sequence itself, from a deferred non-`CAP_SPACE` context. The caller-driven quiesce-then-revoke sequence stays the fast path. | §3.4 |
| **A-19-2** | R0.6 §3.1 teardown rank `Untyped (0) → Vcpu (1) → Vm (2) → DmaDomain (3) → GuestMemory (4) → residual (5)` | `Untyped` moves from rank 0 to a new terminal rank 6. The relative order of `Vcpu → Vm → DmaDomain → GuestMemory` (the A16-D-6 contract) is unchanged. | §2.5 |
| **A-19-3** | ADR-0001 option C ("future internal structures … must use an index-plus-generation reference") | Discharged, not amended: this proposal *is* the index-plus-generation reference. Option D (generation-aware public CPtr) stays rejected — the public CPtr encoding does not change. | §1.2 |
| **A-19-4** | R0.6 §2.4 rights table; R0.5 §1.4 | The rights on a newly created object's first capability are `family_mask(type) ∩ authority_rights`, plus `REVOKE` unconditionally, with `EXECUTE` excluded from the intersection pending an architect ruling on what `EXECUTE` means on `Untyped`. | §3.8 |
| **A-19-5** | Syscall ABI (both twins) | One pinned error code, `SYS_ERR_RECLAIM_RETAINED = u64::MAX - 9`, so a caller can distinguish "authority removed, resources retained" from a generic failure. Additive; no existing code changes meaning. | §3.9 |

### 0.2 What this proposal deliberately does not do

- It does not change the public CPtr encoding, syscall numbers, or register mappings. A-18-b (pin the `RDI`/`R8` mapping for attach/detach) is orthogonal and is left where it is.
- It does not touch anything behind the `iommu` / `iommu-program` feature gates beyond naming the hooks the reclaim path will call.
- It does not repair F-9/F-10/F-11 (broker attachment-token identity). §1.13 states what R-19-1 requires of that surface so the two identity schemes do not contradict each other; the repair itself is out of scope for this engagement.
- It does not address F-14/F-15 (the `pi-inheritance-order` lock cycle), which is a separate subsystem behind a default-off feature.

---

## 1. R-19-1 — Capability identity with generations

### 1.1 Invariant restored

> **INV-ID.** For as long as a `Capability` value exists anywhere in the kernel,
> resolving it either yields the exact object instance and the exact derivation
> edge that existed when it was minted, or fails. It never yields a different
> instance, and it never regains validity after its edge is revoked.

Today neither half holds. There are two independent reuse channels and neither
carries an epoch:

- **Registry slot reuse.** `object_ref` is a 1-based index into a fixed array
  (`CapabilitySpace::alloc_object`, `kernel/src/cap/space.rs:256-264`) allocated
  first-fit into the first `None`. `Capability`
  (`kernel/src/cap/capability.rs:227-240`) carries `cap_type`, `rights`,
  `badge`, `object_ref`, `cdt_node` — and nothing that distinguishes the object
  that occupied index 3 yesterday from the one that occupies it now.
  `rg -n 'generation' kernel/src/cap/` returns nothing.
- **CDT node reuse.** `free_node` pushes the freed id onto `free_head`
  (`kernel/src/cap/cdt.rs:249-256`) and `alloc_node` pops it
  (`:228-247`) — strict LIFO, so a just-revoked id is the *next* id handed out.
  `is_valid` is `allocated && valid` (`:193-199`), both of which are true again
  the moment the id is reallocated.

F-1 chains the two. The `destroy_cspace` phase-2b revoke
(`kernel/src/cap/space.rs:2956-2970`) does not sweep foreign CSpaces the way
`revoke_cap_in_slot` does (`:2292-2343`, sweep at `:2325-2339`), so a delegated
cap survives in a foreign CNode with a dangling `cdt_node`; two `SYS_CNODE_COPY`
calls pop that id back off the free list and `is_valid` says yes again; a new
`DmaDomain` lands in the freed registry slot; the stale cap resolves it through
`lookup_dma_domain_cap` (`:1255-1274`) with full `R|W|G|V`.

### 1.2 Where the generation lives, and why in both places

**Decision: both, because they enforce two different invariants.**

| Counter | Home | Invariant enforced | What breaks without it |
|---|---|---|---|
| `object_gen` | registry slot (per table entry) | *identity*: this cap names the instance it was minted for | a stale cap aliases a **new object** in a reused slot — type confusion and UAF (F-1's payload) |
| `cdt_gen` | CDT node | *derivation validity*: the edge that authorized this cap is still that edge, and still valid | a stale cap regains authority over a **still-live object** whose node id was recycled — revocation revival |

The second row is the one that is easy to argue away, so it is worth being
explicit. Suppose `object_gen` alone is added. Object X is alive and referenced
by several CSpaces. A cap to X in CSpace B is revoked, but B's slot is not swept
(exactly the F-1 gap). A later `derive` pops B's freed node id. B's stale cap now
passes `is_valid`, and `object_gen` matches — because X was never freed, so its
slot generation never moved. B has authority over X again after revocation.
`object_gen` cannot see this; only `cdt_gen` can. Conversely, `cdt_gen` alone
cannot stop a cap whose node happens to remain valid from naming a recycled
registry slot. Neither counter subsumes the other.

The user-visible `CPtr` encoding does **not** change. This is ADR-0001 option C
("internal generation-safe reference"), and option D ("generation-aware public
CPtr", rejected at `ADR-0001:65-69`) stays rejected. The generation is kernel
state, never presented to or accepted from ring 3.

### 1.3 Data-structure changes

**a) Registry slots.** Replace the bare `Option<T>` tables with a slot header.

```rust
/// Sentinel generation for capabilities that do not name a registry slot.
/// Allocation never assigns 0, so 0 can never collide with a live instance.
pub const GEN_NONE: u32 = 0;
/// A slot whose generation reached u32::MAX is retired: never reallocated.
const GEN_RETIRED: u32 = u32::MAX;

struct RegistrySlot<T> {
    /// Epoch of the current (or, when `object` is `None`, the previous)
    /// occupant. Bumped on allocate, never on free.
    generation: u32,
    /// R-19-2 (§2.3): the untyped instance this object was carved from.
    parent: ParentRef,
    object: Option<T>,
}
```

`CapabilitySpace` (`space.rs:230-238`) becomes ten arrays of `RegistrySlot<T>`
with the same capacities: `cnodes` 256, `untypeds` 256, `endpoints` 256,
`notifications` 256, `tcbs` 256, `frames` 12288 (`space.rs:94-99`), `vms` 16,
`vcpus` 64, `gmems` 16 (`kernel/src/vm.rs:55-57`), `dma_domains` 16
(`kernel/src/dma_domain.rs:21`). Total 13 680 slots.

**b) Allocation returns a handle, not a bare id.** This is what makes the
migration mechanical rather than a manual audit of every construction site.

```rust
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ObjectHandle { pub id: u64, pub gen: u32 }

fn alloc_object<T>(table: &mut [RegistrySlot<T>], value: T)
    -> Result<ObjectHandle, &'static str>
{
    for (i, slot) in table.iter_mut().enumerate() {
        if slot.object.is_some() || slot.generation == GEN_RETIRED { continue; }
        // Fail-closed: retire rather than wrap. See §1.8 case 1.
        let Some(next) = slot.generation.checked_add(1) else {
            slot.generation = GEN_RETIRED;
            continue;
        };
        slot.generation = next;
        slot.object = Some(value);
        return Ok(ObjectHandle { id: (i + 1) as u64, gen: next });
    }
    Err("capability space table full")
}
```

Bump-on-allocate, not on free: the generation names the *instance*, and instances
exist only while allocated. A freed slot keeps the dead instance's generation,
which is harmless because resolution also requires `object.is_some()`.

**c) `Capability` gains two `u32`s.**

```rust
pub struct Capability {
    pub cap_type: CapType,
    pub rights: CapRights,
    pub badge: u64,
    pub object_ref: u64,
    pub object_gen: u32,   // new: GEN_NONE for non-registry cap types
    pub cdt_node: u32,
    pub cdt_gen: u32,      // new: GEN_NONE when cdt_node == CDT_NODE_NONE
}
```

`Capability::new` (`capability.rs:244-252`) keeps its signature and sets both to
`GEN_NONE`; it becomes the constructor for *non-registry* cap types only. A new
`Capability::for_object(cap_type, rights, handle: ObjectHandle)` is the only way
to build a registry-backed cap, so the type system carries the generation from
the allocator to the capability and a forgotten stamp is a compile error, not a
silent `0`.

Registry-backed types: `Untyped`, `Tcb`, `CNode`, `Endpoint`, `Notification`,
`Frame`, `IoMem`, `Vm`, `Vcpu`, `GuestMemory`, `DmaDomain`. Not registry-backed
(`object_ref` is a packed range, a tagged authority ref, or a physical address):
`Null`, `VSpace`, `IoPort`, `Interrupt` (both pack ranges into `object_ref`,
`capability.rs:284-305`), `Policy`, `SharedFrame`, `VirtioDevice` (including the
`VM_AUTHORITY_TAG` form). Express this as `CapType::registry_table()` returning
`Option<TableId>` so the mapping is one function, not a scatter of `matches!`.

**d) CDT entries gain one `u32`.**

```rust
struct CdtEntry {
    parent: CdtNodeId,
    first_child: CdtNodeId,
    next_sibling: CdtNodeId,
    generation: u32,   // new: bumped in alloc_node, never on free
    valid: bool,
    allocated: bool,
}
```

`create_root` and `derive` return `(CdtNodeId, u32)`. `alloc_node` uses the same
`checked_add`-or-retire discipline; a retired node is simply not returned to the
free list, so `MAX_CDT_NODES = 2048` becomes an upper bound rather than a
constant supply. The structural helpers (`revoke`'s traversal, `remove_from_parent`,
`depth`) keep using the plain node id — they walk a structure, they do not
validate an authority. The cap-facing predicate becomes:

```rust
pub fn is_valid_at(&self, node: CdtNodeId, gen: u32) -> bool {
    if node == CDT_NONE || gen == GEN_NONE { return false; }
    let i = node as usize;
    i < MAX_CDT_NODES
        && self.nodes[i].allocated
        && self.nodes[i].valid
        && self.nodes[i].generation == gen
}
```

Keep `is_valid(node)` private to the module, or rename it `is_allocated_valid`,
so that no cap-facing caller can reach the generation-blind form by accident.
Every current cap-facing caller is listed in §1.9.

### 1.4 Resolution algorithm

Two predicates, both on `CapabilitySpace`, and every authority decision goes
through one or both.

```rust
/// INV-ID half 1: the cap names a live instance.
fn cap_names_live_object(&self, cap: &Capability) -> bool {
    let Some(table) = cap.cap_type.registry_table() else {
        return cap.object_gen == GEN_NONE;   // non-registry types: nothing to check
    };
    let Some(slot) = self.slot(table, cap.object_ref) else { return false };
    slot.object.is_some() && slot.generation == cap.object_gen
}

/// INV-ID half 2: the derivation edge is the one this cap was minted on.
fn cap_edge_valid(cap: &Capability, cdt: &CapDerivationTree) -> bool {
    cdt.is_valid_at(cap.cdt_node, cap.cdt_gen)
}
```

`lookup_slot_cap` (`space.rs:476`) is the single CPtr resolution funnel and takes
`&self`, so both checks land there and every syscall path inherits them at no
call-site cost. A cap that fails either check resolves as *absent* — the same
outcome as an empty slot, so no new error path leaks information about whether a
slot holds a corpse.

The reference predicates matter just as much, and this is the part that is easy
to miss. `object_referenced` (`space.rs:3194-3205`),
`object_referenced_valid` (`:3207-3229`) and
`object_referenced_valid_outside_tree` (`:3579-3606`) walk CNodes directly and
compare `cap.cap_type == cap_type && cap.object_ref == obj_id`. Under R-19-1 they
must compare the full triple `(table, index, generation)` and must ignore caps
that fail `cap_edge_valid`. Two consequences:

- A dead cap can no longer keep an object pinned forever. That is a leak class
  the current tree has independently of F-1.
- The comment at `space.rs:3200-3202` — "Foreign revoked-but-unswept slots must
  not defer a rank-ordered free" — stops being an admission and becomes a
  mechanically enforced property.

### 1.5 Does the CDT node need a generation, or does a cap-level generation suffice?

Answered in §1.2: both are needed, and they are not interchangeable. Stated as
the two proofs the implementation must preserve:

**Proof A (identity).** Let cap `C` carry `(table t, index i, gen g)`. Resolution
requires `slot(t,i).object.is_some() && slot(t,i).generation == g`. `generation`
is written only in `alloc_object`, only via `checked_add(1)`, and a slot that
cannot increment is retired and never reallocated. Therefore `generation` is
strictly monotone per slot, so after the instance with generation `g` is freed,
every subsequent occupant has generation `> g`, and `C` can never resolve to an
occupant other than the one it was minted for. ∎

**Proof B (revocation).** Let cap `C` carry `(node n, gen h)`. `revoke` sets
`nodes[n].valid = false` then `free_node(n)` sets `allocated = false`
(`cdt.rs:181-188`, `:249-256`), so `is_valid_at(n, h)` is false immediately.
Reallocation of `n` bumps `generation` past `h` by the same monotone-or-retire
argument, so `is_valid_at(n, h)` stays false forever. ∎

The `cdt_gen` half is what makes Proof B independent of whether any sweep ran.

### 1.6 Is the foreign-CSpace sweep still required?

**For safety: no. As hygiene: yes, and `destroy_cspace` should acquire it.**

By Proof B, a stale cap left in a foreign CNode cannot resolve, cannot pass
`cap_edge_valid`, and cannot be counted by the reference predicates. F-1's
exploitation chain is dead at its second step regardless of sweeping.

The sweep still earns its keep for three non-safety reasons:

1. **Slot occupancy.** An unswept dead cap keeps a CNode slot non-empty, so
   `destination_slot_is_empty` (`space.rs:436-447`) and `insert_cap_slot`'s
   occupancy check (`:417-419`) refuse to reuse it. Without the sweep, a victim
   CSpace accumulates permanently unusable slots — a slow denial of service
   inflicted by someone else's teardown.
2. **The `IoPort` recompute.** `revoke_cap_in_slot` returns `removed_ioport` so
   the dispatcher can call `recompute_ioport_ranges` (`syscall/mod.rs:1841-1846`).
   That signal exists only because the sweep observes the removal.
3. **Cost.** Every reference predicate walks every CNode slot. Leaving corpses in
   place makes those walks longer forever.

**Sweep contract for `destroy_cspace`.** After phase 2b's CDT revoke
(`space.rs:2956-2970`), run the same all-CNode pass `revoke_cap_in_slot` runs at
`:2325-2339`, removing every cap for which `cap_edge_valid` is false, under the
same single `CDT` guard already held. Requirements:

- **Atomic with the revoke.** One `CDT.lock()` spanning revoke and sweep, exactly
  as the comment at `:2314-2320` demands. With `cdt_gen` this is belt-and-braces
  rather than load-bearing, but there is no reason to weaken it.
- **Total, not tree-scoped.** The whole point is the CNodes *outside* `tree`.
- **Bounded.** `MAX_REGISTRY_CNODES` (256) × `num_slots()`; the destroy path
  already performs several full-registry scans per candidate, so this adds one
  pass, not an order of magnitude.
- **Collects, does not just delete.** Each removed cap yields
  `(cap_type, object_ref, object_gen)` into the candidate list R-19-3 consumes.
  The same sweep therefore serves both repairs.

### 1.7 Interaction with the derivation and transfer paths

| Path | File:line | Required behaviour |
|---|---|---|
| `Capability::mint` | `capability.rs:277-314` | Propagate `object_gen` verbatim (same object); set `cdt_gen = GEN_NONE` alongside the existing `cdt_node = CDT_NODE_NONE`; the caller immediately overwrites both from `derive`. Rights masking at `:309` is unchanged and is the precedent R-19-3 §3.8 generalizes. |
| `copy_cap_to_cnode_slot` | `space.rs:941-958` | `child.object_gen = source.object_gen`; `(child.cdt_node, child.cdt_gen) = derive_cdt_node(source.cdt_node, source.cdt_gen)?`. |
| `mint_cap_to_cnode_slot` | `space.rs:960-979` | Same. |
| `move_cap_between_slots` | `space.rs:2218` | Both generations move unchanged: same cap, same edge, different slot. |
| `derive_cdt_node` | `space.rs:369-375` | Takes `(parent_node, parent_gen)`, validates with `is_valid_at`, returns `(child_node, child_gen)`. This closes a second-order hole: today a `derive` off a recycled parent id succeeds. |
| `ensure_root_cdt_node` | `space.rs:358-367` | `create_root` returns `(id, gen)`; stamp both. Called from `insert_cap_slot` (`:430`), so every inserted cap is stamped exactly once. |
| `insert_cap_slot` | `space.rs:403-434` | The single insert funnel. Add a debug assertion that a registry-backed cap has `object_gen != GEN_NONE`; the `ObjectHandle` constructor makes this unreachable, so it is a tripwire for future code. |
| `resolve_ipc_send_caps` | `space.rs:556-571` | The snapshot clones the resolved cap, so it carries both generations for free. |
| `deposit_ipc_caps_transactional` | `space.rs:2350-2473` | Commit-time revalidation becomes exact in two ways: `cap_edge_valid` rejects a snapshot whose edge was revoked *and whose node id was recycled* (today `is_valid` can pass), and `cap_names_live_object` rejects a snapshot whose object was freed and its slot reallocated between prepare and commit. ADR-0001's threat-table rows "IPC source changes after send validation" and "source revoke before IPC commit" (`ADR-0001:34-35`) become provable rather than probable. |
| `revoke_cap_in_slot` | `space.rs:2292-2343` | Read `(cdt_node, cdt_gen)` from the target; sweep predicate becomes `!cap_edge_valid(...)`. |
| `lookup_cap_in_cnode` | `space.rs:377-401` | Bypasses the guard walk and has zero callers (open suspicion #1 in the audit). Either delete it or give it both checks; leaving a generation-blind resolver in a `pub` surface re-opens F-1 for the first future caller. **Recommend delete.** |

### 1.8 Edge cases

1. **Generation exhaustion (registry).** `checked_add` fails at `u32::MAX`; the
   slot is retired and skipped by every future allocation. Effect: table capacity
   shrinks by one. Worst case: all 16 `DmaDomain` slots retired after ~6.9×10^10
   create/free cycles, after which `dma_domain_create` returns the existing
   fail-closed `RegistryFull` (`space.rs:340-343`). Denial of service, never
   confusion, recoverable by reboot. A retirement counter belongs in the boot
   diagnostics so the condition is observable rather than mysterious.
2. **Generation exhaustion (CDT).** Same discipline; a retired node leaves the
   free list permanently. `derive` then fails with the existing "failed to derive
   CDT node" and every caller already treats that as fatal-to-the-operation.
3. **`Frame` and `IoMem` share the `frames` table** (`space.rs:877-896`). The
   identity triple is (table, index, generation), and `registry_table()` maps
   both types to `frames`, so a stale `IoMem` cap and a new `Frame` in the same
   slot differ by generation — the tag is not what saves us, which is the point
   of audit target 1. The tag remains load-bearing only for selecting the table.
4. **Two live caps of different types to the same instance.** Cannot occur: a
   retype produces one first cap and derivation copies the tag. Worth a host test
   as a standing property rather than an assumption.
5. **`object_ref == 0`.** Never a valid index (ids are 1-based); `slot()` returns
   `None` and resolution fails. Unchanged from today (`get_object`, `:266-271`).
6. **Non-registry cap types.** `object_gen == GEN_NONE` is *required*, not merely
   allowed — `cap_names_live_object` returns `cap.object_gen == GEN_NONE` for
   them, so a forged non-zero generation on an `IoPort` cap fails closed. These
   caps' authority continues to rest on their packed `object_ref` and the range
   checks in `mint` (`capability.rs:284-305`).
7. **`VM_AUTHORITY_TAG` refs** (`space.rs:1212-1216`, `vm.rs`). Not registry
   objects; the VM-authority table has its own claim/release lifecycle
   (`release_vm_authority_claim`, `space.rs:1184`). Out of scope, but flagged:
   it is a third reuse channel with no epoch, and it should get the same
   treatment in a later phase.
8. **Bootstrap caps.** `create_root_cspace` (`space.rs:640-780`) builds ~10 caps
   directly. Each is either registry-backed (built from an `ObjectHandle`) or not
   (`IoPort`, `Interrupt`, `Policy`). Mechanical migration, no behaviour change.
9. **Concurrency.** Both counters are plain `u32` mutated only under `CAP_SPACE`
   (registry) or `CAP_SPACE` + `CDT` (nodes). No atomics, no new lock, no change
   to the lock order `CAP_SPACE → CDT`. The audit verified that order has no
   reverse edge; this proposal adds no edge.
10. **`#[cfg(test)]` helpers.** The eleven `test_*` helpers at `space.rs:2477-2605`
    construct caps directly and will need `ObjectHandle`s. They are already
    correctly gated (audit "verified non-issues"); keep them gated.
11. **Zero-capacity CDT.** `init(0)` leaves the CDT unusable
    (`cdt.rs:73-92`, regression test at `:285-293`). Generations do not change
    this; the test must keep passing.

### 1.9 Migration of existing call sites

Mechanical, and the compiler finds nearly all of it once `alloc_object` returns
`ObjectHandle` and `derive`/`create_root` return tuples.

| Group | Sites | Change |
|---|---|---|
| Registry allocation | `alloc_cnode/untyped/endpoint/notification/tcb/frame/vm/vcpu/gmem` (`space.rs:280-338`), `alloc_dma_domain` (`:340-348`) | Return `ObjectHandle`. |
| Object-cap construction | `space.rs:644, 654, 674, 686, 715, 743, 765` (bootstrap), `:853-896` (retype, 6 arms), `:1166` (Vm), `:1244` (DmaDomain), `:1952` (Vcpu), `:2003` (GuestMemory), `:2598` (test helper) | `Capability::for_object(..., handle)`. |
| CDT derivation | `space.rs:955, 976, 1168, 1240, 1954, 2005` and the `derive_cdt_node` body (`:369-375`) | Tuple return; stamp `cdt_gen`. |
| Cap-facing `is_valid` | `space.rs:1206, 1270, 1288, 2331, 3222, 3598` and `require_valid_cdt` (`:1055-1060`, used at `:1084, 1910, 1987, 2028, 2036, 2066, 2089, 2124, 2144, 2165, 2201`) | `is_valid_at(node, gen)`. |
| Reference predicates | `object_referenced` (`:3194`), `object_referenced_valid` (`:3207`), `object_referenced_valid_outside_tree` (`:3579`) | Full-triple match plus `cap_edge_valid`. |
| Host tests | `kernel/tests/r01a-host/src/{cap,r05_vm_a*,r06_iommu_*}` fixtures, e.g. `r06_iommu_a1.rs:24-46` | `fresh_space()` and `test_insert_cap` gain handles. |

Structural risk is concentrated in one place: `RegistrySlot<T>` changes the shape
of the ten tables, and `get_object`/`get_object_mut` (`space.rs:266-278`) are the
only readers. Everything else goes through those two.

### 1.10 Host-test plan

Host crate `kernel/tests/r01a-host`, real modules via `#[path]`, `TEST_LOCK` +
`fresh_space()` conventions as in `r06_iommu_a1.rs:22-46`. Three new files, each
registered in `lib.rs` beside `pub mod r06_iommu_b1;` (`lib.rs:5599`). Run with
`cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml -- --test-threads=1`.

**`r19_identity_a1.rs` — registry-slot identity**
- `stale_cap_does_not_resolve_after_slot_reuse` — the F-1 regression, at object
  level: create a `DmaDomain`, clone its cap, free the object, create another,
  assert the new object landed in the same `object_ref` (proving first-fit reuse
  actually happened, so the test is not vacuous), then assert
  `lookup_dma_domain_cap` with the stale cap fails.
- `generation_is_stable_while_the_object_lives` — resolution succeeds repeatedly.
- `generation_advances_on_every_allocation_of_a_slot`.
- `slot_retires_instead_of_wrapping` — a `#[cfg(test)]` helper seeds a slot to
  `u32::MAX - 1`; one allocation succeeds, the next skips the slot; with all
  slots seeded, allocation returns `RegistryFull`.
- `non_registry_cap_types_carry_gen_none` — `IoPort`, `Interrupt`, `Policy`,
  tagged `VirtioDevice`; and a forged non-zero `object_gen` on one of them fails
  to resolve.

**`r19_identity_a2.rs` — CDT edge identity**
- `revoked_cap_stays_invalid_after_node_id_is_reused` — derive, revoke, derive
  again, assert the new node id *equals* the old one (proving LIFO reuse, again
  so the test cannot silently pass for the wrong reason), then assert the stale
  cap is invalid and the fresh one valid. The current tree cannot pass this.
- `derive_from_a_recycled_parent_id_is_refused`.
- `foreign_cspace_cap_is_inert_after_destroy_cspace` — build root A and root B in
  one `CapabilitySpace`, delegate a `DmaDomain` cap into B, `destroy_cspace(A)`,
  assert B's cap resolves to nothing *and* that a freshly created domain reusing
  the slot is not reachable through it.
- `destroy_cspace_sweeps_foreign_slots` — the §1.6 hygiene contract: B's slot is
  empty afterwards and reusable by `insert_cap_slot`.
- `sweep_removes_ioport_caps_and_signals_recompute`.

**`r19_identity_a3.rs` — propagation**
- `mint_and_copy_preserve_object_generation_and_take_a_fresh_edge`.
- `move_preserves_both_generations`.
- `ipc_deposit_rejects_a_snapshot_whose_object_was_reallocated`.
- `ipc_deposit_rejects_a_snapshot_whose_edge_was_revoked_and_recycled` — the
  strengthened form of the existing
  `pending_ipc_rejects_a_snapshot_revoked_before_commit`.
- `object_referenced_ignores_dead_caps` — a revoked-but-unswept cap does not
  defer a free.

**Regressions that must still pass unchanged:**
`equal_cptr_values_are_resolved_within_the_selected_cspace_only`,
`pending_ipc_uses_a_capability_snapshot_not_a_later_source_slot_value`,
`ipc_transaction_detects_a_destination_conflict_without_overwrite`
(`ADR-0001:40-44`), and the CDT `init(0)` pair (`cdt.rs:285-301`).

**Not testable on the host, and it should be said plainly:** none of this
exercises the real boot path, SMP interleavings, or the `iommu-program` backends.
The host crate mirrors modules; a green run is evidence about the object model,
not about the kernel.

### 1.11 Cost

| Item | Delta | Basis |
|---|---|---|
| `Capability` | 32 → 40 bytes | `u8 + u32 + u64 + u64 + u32` = 25 bytes padded to 32 today; two more `u32` overflow the padding |
| `CNODE_POOL.slots` | 2 MiB → 2.5 MiB | `CNODE_POOL_SIZE = 65536` (`cnode.rs:14`, `:24`) × 8 bytes |
| Registry generations | +≈53 KiB | 13 680 slots × 4 bytes |
| CDT | 32 → 40 KiB | `CdtEntry` 16 → 20 bytes × `MAX_CDT_NODES = 2048` |
| **Static total** | **≈ +580 KiB** | dominated by the CNode pool |
| Per resolution | +1 `u32` compare (object) +1 (edge) | inside checks already performed |
| Per reference-predicate slot | +1 `u32` compare | no complexity change; the walks are already O(all slots) |

Sizes are `size_of` arithmetic from the field lists, not measured — there is no
toolchain here to measure with. The first implementation step should be a
`const_assert!` on `size_of::<Option<Capability>>()` so the number is pinned
rather than assumed.

### 1.12 Trade-offs and rejected alternatives

**Rejected — pack two 16-bit generations into the existing padding.**
`Capability` has 7 bytes of tail padding, so two `u16`s are free: zero memory
growth, 2 MiB pool unchanged. Rejected on the arithmetic: a 16-bit counter
retires a slot after 65 536 reuses. With 16 `DmaDomain` slots, roughly one
million create/free cycles permanently disables DMA domains until reboot — an
unprivileged, cheap, permanent denial of service. At `u32` the same attack needs
~7×10^10 cycles. The 512 KiB buys four orders of magnitude of headroom on an
attacker-driven counter, and that is the right side of the trade.

**Rejected — `u64` generations.** Wrap becomes unreachable rather than merely
impractical, and the retirement logic could be dropped. Costs another 8 bytes per
capability (1 MiB of pool) to remove a failure mode that is already fail-closed
and observable. Not worth it; revisit only if retirement telemetry ever fires.

**Rejected — generation only on the CDT node.** Cheaper (no registry change) and
kills F-1's specific chain, because that chain routes through `is_valid`. But it
leaves identity resting on an index: any future path that resolves an
`object_ref` without consulting the CDT — and `object_referenced` at
`space.rs:3194-3205` is already exactly that — re-opens the hole. Identity should
not depend on a second structure's hygiene.

**Rejected — generation only on the registry slot.** Cheaper, and kills the UAF.
Leaves the revocation-revival case of §1.2 wide open.

**Rejected — a global monotone object id (no reuse).** Elegant and provably
collision-free (the codebase already has the pattern: `MemoryDomainId::allocate`,
`authority.rs:271-292`, non-wrapping `u64` CAS). But `object_ref` is a table
index and every table access is `id - 1`; decoupling id from index requires a
lookup structure per table, which in `no_std` means a static hash or a linear
scan on every resolution. Strictly worse than a generation for the same
guarantee.

**Rejected — sweep-only (no generations), i.e. "just fix F-1's missing sweep".**
The cheapest possible patch: add the foreign-CSpace sweep to `destroy_cspace` and
close the reported chain. Rejected because it restores the invariant by
*convention* — every present and future path that frees a CDT node or a registry
slot must remember to sweep, and the audit found the one that forgot. Generations
make the invariant structural: forgetting the sweep costs slot hygiene, not
memory safety. This is the single most important trade in the document, and it is
also ADR-0001 option C's standing instruction.

### 1.13 Adjacent surface: broker identity (F-9, F-10, F-11)

Not repaired here, but R-19-1 must not contradict it, and the audit findings show
the broker is solving the same problem with a weaker instrument.

- `clear_dma_attachment` (`broker.rs:229-233`) clears `attachment_issued[index]`
  and nothing else. `DeviceAttachmentToken` derives `PartialEq`/`Copy`
  (`authority.rs:216-222`), and its generation comes from the *device
  provisioning* counter (`broker.rs:212`), which `clear` does not touch — so a
  re-issued token is byte-identical to the cleared one (F-9).
- The two `DmaDomainToken` minting sites disagree about what the generation
  means: `broker.rs:168` uses the device provisioning cycle,
  `dma_domain.rs:115-116` uses a constant `DmaDomainGeneration::initial()` (F-10).

The requirement R-19-1 places on that surface: **one epoch per identity, bumped
by whatever ends that identity's validity.** Concretely, a per-device
`attachment_epoch: u32` bumped in `clear_dma_attachment` and `revoke_device`, and
a domain-side epoch owned by the `DmaDomainObject` rather than borrowed from the
device cycle. If the broker instead adopts the kernel's `ObjectHandle`, the two
schemes collapse into one — attractive, but it crosses the broker/kernel
boundary and belongs in its own design step.

R-19-1 does not depend on any of this, and none of it depends on R-19-1.

---

## 2. R-19-2 — Untyped parentage and reclaim

### 2.1 Invariant restored

> **INV-PHYS.** A physical range returns to the PMM at most once, only if the
> PMM owned it in the first place, only at the order it was allocated with, and
> only after every kernel object carved from it has been destroyed.

All four clauses are violated today.

- **"At most once."** `destroy_cspace`'s rank-0 pass frees an untyped's entire
  range (`space.rs:2972-3001`, `PMM.free` at `:2997-2999`) gated only on
  `object_referenced(Untyped, obj_id)` (`:2980`). Nothing links a retyped frame
  to its parent untyped: `UntypedMemory` is `{ base, size_bits, watermark }`
  (`kernel/src/cap/untyped.rs:16-24`) and `FrameObject` records only its own
  `phys_base` (`space.rs:74-82`, set at `:877-886`). The only thing standing
  between that and a double free is `covered` (`:3130-3135`), which tests
  `untyped_ranges` — a `heapless::Vec` created fresh at `:2942` for *this call*.
  A frame granted to another CSpace and freed by a later `destroy_cspace` is not
  covered by anything, so `PMM.free(phys, order)` runs at `:3143` for memory the
  earlier rank-0 pass already returned. `BuddyAllocator::free`
  (`kernel/src/mm/pmm.rs:534-564`) has no double-free detection and inflates
  `free_frames` at `:563`.
- **"Only if the PMM owned it."** Three untyped-creation sites take a physical
  base the PMM never allocated: the Reserved/MMIO region from the boot memory
  map (`space.rs:711-714`), its hardcoded fallback `0xFEC00000`
  (`space.rs:739-742`, the IOAPIC), and the UEFI framebuffer
  (`space.rs:761-764`). The rank-0 pass frees all three into the PMM with no
  provenance check. **This variant is not in the audit report** — F-2 covers the
  parentage failure, not the provenance failure — and it is arguably worse than
  the reported one: the allocator subsequently hands out IOAPIC MMIO as if it
  were RAM. It is reachable only from a `SystemManager`-profile root CSpace
  (`space.rs:659-661` returns early for `Minimal`), i.e. the loader's init
  process, so exploitation requires init to exit; but the write happens with no
  gate at all.
- **"At the order it was allocated with."** The rank-0 pass computes
  `(size_bits - 12) as usize` (`:2999`) and the frame pass hardcodes
  `if len == 4096 { 0 } else { 9 }` (`:3142`). The framebuffer untyped's
  `size_bits` is `size.next_power_of_two().trailing_zeros()` (`space.rs:760`),
  which for a common framebuffer yields order ≥ 11 = `MAX_ORDER`
  (`pmm.rs:28`), and `free` silently returns at `pmm.rs:535-537` — a leak that
  the report still counts in `phys_bytes_freed` (`:2994`).
- **"After every object carved from it is destroyed."** Rank 0 runs *first*
  (`:2972`), before frames are freed at rank 5 (`:3106-3146`). The comment at
  `:2972-2974` says this ordering exists "so their ranges are known before frame
  phys handling" — the ordering exists to serve the `covered` heuristic. F-2
  variant B falls straight out of it: the rank-0 free hands back pages still
  mapped into a surviving delegated `DmaDomain`, because the preflight skipped
  that domain (`object_referenced_valid_outside_tree`, `:3557-3559`), rank 3
  skipped it (`:3063-3065`), and rank 5's `dma_ref_count` guard
  (`:3115-3122`) protects the `FrameObject` record — not the pages.

### 2.2 Choice of parentage representation

| Option | Verdict |
|---|---|
| `parent_untyped` back-reference on the child | **Chosen**, but stored in the registry slot header, not in `FrameObject` — see below |
| child list on `UntypedMemory` | **Rejected.** A 4 MiB untyped retypes into 1024 4 KiB frames; a fixed child array across 256 untypeds is 262 144 entries. Unbounded in the wrong dimension. |
| global range-ownership table | **Rejected.** Needs interval search with a bounded static structure, and it duplicates identity the registry already holds. It is the only option that would also cover non-registry consumers of physical memory, which is why it is recorded rather than dismissed. |

The refinement that matters: a back-reference on `FrameObject` would cover
`Frame` and `IoMem` only. `UntypedMemory::retype` (`untyped.rs:117-156`) also
carves `Endpoint`, `Notification`, `CNode` and `Tcb`
(`space.rs:853-876`), and of those only `Tcb` even records a `phys_base`
(`:869-876`). An `IpcEndpoint` living inside a freed untyped's range is the same
bug with a different object type.

So parentage goes where every object type already has a uniform home: the
registry slot header introduced in R-19-1 §1.3.

```rust
/// Which untyped instance this object was carved from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ParentRef {
    /// Kernel-provisioned outside any untyped (bootstrap CNodes, and the
    /// FrameObjects the loader provisions directly).
    None,
    /// index into `untypeds` (1-based) plus that instance's generation.
    Untyped { index: u16, generation: u32 },
}
```

`index: u16` is sound because `MAX_REGISTRY_UNTYPEDS = 256` (`space.rs:95`);
`generation` is R-19-1's slot epoch and is what makes the reference *exact* — an
untyped freed and its slot reused cannot capture an older child. **R-19-2 depends
on R-19-1 and must not be implemented before it**; without the generation the
back-reference has the same aliasing bug it is meant to fix.

Cost: 8 bytes per registry slot × 13 680 slots ≈ 107 KiB. For scale, the
`frames` table alone is already ≈ 2 MiB (12 288 × `FrameObject`, which carries
`[Option<FrameMapping>; 4]` at 32 bytes each, `space.rs:65-82`).

**No child counter.** A `live_children: u32` on `UntypedMemory` would make the
free decision O(1) instead of a table scan, but it is derived state that can
desynchronize, and the failure mode of a desynchronized counter is exactly the
double free this repair exists to prevent. The authoritative answer is a scan of
the registry for `ParentRef::Untyped { index, generation }` — bounded by 13 680
slots, executed only when an untyped is a free candidate, in a path
(`destroy_cspace`) that already performs a full-registry `object_referenced` scan
*per candidate*. Add the counter later if profiling justifies it, and only as a
cache validated by the scan in debug builds.

### 2.3 Provenance

```rust
enum UntypedProvenance {
    /// Allocated from the buddy allocator at exactly `order`.
    PmmOwned { order: u8 },
    /// A firmware/device physical range (MMIO, framebuffer, reserved).
    /// Never returns to the PMM.
    Foreign,
}
```

`UntypedMemory` gains one `provenance` field (2 bytes with padding × 256 slots =
negligible). Set at construction:

| Site | Provenance |
|---|---|
| `space.rs:648-653` bootstrap untyped | `PmmOwned { order: BOOTSTRAP_UNTYPED_ORDER }` (10) |
| `space.rs:667-673` frame untyped | `PmmOwned { order: FRAME_UNTYPED_ORDER }` (10) |
| `space.rs:681-687` agent-memory pool | `PmmOwned { order: FRAME_UNTYPED_ORDER }` |
| `space.rs:711-714` Reserved/MMIO from the memory map | `Foreign` |
| `space.rs:739-742` `0xFEC00000` fallback | `Foreign` |
| `space.rs:761-764` framebuffer | `Foreign` |

The order travels with the allocation instead of being reconstructed from
`size_bits`, which removes both the `(size_bits - 12)` guess and the
`len == 4096 ? 0 : 9` guess. `FrameObject` gains the same treatment: a frame
carved from an untyped is never freed to the PMM at all (its parent owns the
range), and a directly-provisioned frame records the order it was allocated with.

### 2.4 The reclaim condition

> An untyped instance `U` returns its range to the PMM **iff all of**:
> 1. `U.provenance == PmmOwned { order }` — and the free uses exactly `order`;
> 2. no live capability names `U` (R-19-1's generation-exact `object_referenced`);
> 3. no live registry slot carries `ParentRef::Untyped { index: U.index, generation: U.generation }`;
> 4. the free is issued by the terminal reclaim rank, after every other rank has run.

Clause 3 subsumes `covered` entirely: `untyped_ranges` and the `covered` test
(`space.rs:2941-2942`, `:3130-3135`) are deleted, and with them the cross-call
blindness that makes F-2 variant A work.

**How `dma_ref_count` fits, in one sentence:** `dma_ref_count > 0` pins the
`FrameObject`, a pinned `FrameObject` is a live registry slot, and a live
registry slot carrying `ParentRef::Untyped{U}` pins `U` by clause 3 — so a frame
retained for DMA now transitively retains the physical range it lives in. That is
precisely the property F-2 variant B violates today, and it needs no new
mechanism: it is clause 3 applied to the guard that already exists at
`space.rs:3115-3122`.

**When clause 3 fails**, the untyped object is **not dropped from the registry**.
It becomes a *pinned untyped*: no caps name it, its range is not returned, and
its slot stays occupied so that surviving children keep a valid parent reference.
`DestroyCspaceReport` gains `untypeds_pinned` so the condition is counted rather
than invisible. R-19-3's orphan sweep (§3.7) collects it once its last child
dies. This is the same bounded-visible-leak posture the codebase already takes
for a quarantined `DmaDomain` (`space.rs:3497-3512`).

### 2.5 Ordering change (proposed amendment A-19-2)

Under clause 4 the rank table becomes:

```text
Vcpu (1) → Vm (2) → DmaDomain (3) → GuestMemory (4) → residual (5) → Untyped (6)
```

`Untyped` moves from rank 0 to a terminal rank 6. The A16-D-6 contract — the
*relative* order of the Vm-family and `DmaDomain` — is untouched; R0.6 §3.1
states explicitly that "the numeric labels are implementation-defined; the
relative order is the contract".

The justification is structural: the rank order sequences dependents before
dependencies, and untyped memory is the substrate every other object is carved
from, so it belongs last, not first. It was first only to populate
`untyped_ranges` before the frame pass, and that array is being deleted.

`teardown_rank` (`space.rs:3229-3238`) becomes:

```rust
CapType::Vcpu => Some(1),
CapType::Vm => Some(2),
CapType::DmaDomain => Some(3),
CapType::GuestMemory => Some(4),
CapType::Untyped => Some(6),
_ => None,          // residual rank 5
```

and the standalone rank-0 loop at `space.rs:2972-3001` is deleted, its body
folded into the ranked pass as the rank-6 arm.

### 2.6 IoMem under the same model (F-7)

F-7 reports that `IoMem` allocates a `FrameObject` into `self.frames`
(`space.rs:887-896`) but `teardown_rank` returns `None` for it (`:3229-3238`)
and the residual pass has no `IoMem` arm, so it falls to `_ => {}`
(`:3147-3150`) and the registry entry leaks out of `MAX_REGISTRY_FRAMES = 12288`.

Both halves of the fix fall out of this repair without a special case:

- **Reclaim:** add the `IoMem` arm to the residual rank, sharing the `Frame`
  arm's body (same table, same pins: `object_referenced`, `dma_ref_count`,
  parentage).
- **Never a physical free:** an `IoMem` object's parent is a `Foreign` untyped
  (the MMIO/framebuffer untypeds of §2.3), so clause 1 refuses the PMM return
  and the object free is a registry-slot clear only. The type's semantics —
  device memory, not RAM — are enforced by provenance rather than by an
  `IoMem`-specific branch, which is what makes it hard to forget.

### 2.7 Should `PMM::free` gain double-free detection?

Three separable questions; the recommendation differs for each.

**(a) Should `free` be able to refuse? Yes, unconditionally, and this is the
cheapest part.** `pub fn free(&mut self, addr: PhysAddr, order: usize)`
(`pmm.rs:534`) returns `()` and silently discards two distinct failures at
`:535-537`: an uninitialised allocator and `order >= MAX_ORDER`. Change it to
`Result<(), PmmError>` with `PmmError::{NotInitialised, OrderOutOfRange,
NotOwned, DoubleFree}`. This costs nothing at runtime and converts the
framebuffer-order case of §2.1 from an invisible no-op into a counted refusal.
Call sites to migrate: `space.rs:2997`, `:3143`, and the `Drop` paths in the
Vm-family free helpers.

**(b) Detection mechanism.** Three candidates:

| Mechanism | Exactness | Cost | Verdict |
|---|---|---|---|
| Per-order free bitmap (one bit per block per order) | Exact | < 2 bits per managed 4 KiB frame; 1 MiB static for 16 GiB | **Recommended, feature-gated** |
| `debug_assert!` + free-list walk | Exact but debug-only | zero in release | **Rejected as the sole measure**: F-2 is reachable from ring 3, and this protects exactly the builds an attacker will not be running |
| Poison word in the free-block header | Probabilistic | zero memory | **Rejected**: `remove_free` (`pmm.rs:445-474`) unlinks a coalescing buddy without clearing its header, so stale poison would produce false positives on legitimately allocated pages, and page contents are attacker-controlled |

The bitmap has a second payoff worth stating: `remove_free` currently walks the
free list to decide whether a buddy is free (`pmm.rs:445-474`), which is O(list
length) on every `free`. A per-order bitmap answers the same question in O(1) and
turns the walk into a direct unlink.

Its blocker is honest and belongs in §4: **the tree does not define a maximum
managed physical address.** `total_frames` accumulates from the boot memory map
(`pmm.rs:307`, `:321`), so a statically sized bitmap needs a bound that does not
exist yet. Sizing it for 16 GiB costs 1 MiB and silently mis-handles a larger
machine; sizing it for 256 GiB costs 16 MiB. Recommendation: land (a) now, land
the bitmap behind a `pmm-free-bitmap` feature enabled for debug and CI profiles,
and defer the production default to the architect together with the
max-managed-phys decision.

**(c) Is detection load-bearing for this repair? No, and that is deliberate.**
Clauses 1-4 of §2.4 mean the kernel never issues the second free in the first
place. The bitmap is defence in depth against the *next* bug of this shape, not
the fix for this one. Selling it as the fix would be the wrong trade: it turns a
memory-corruption bug into a panic-or-refuse at the point of damage, rather than
preventing it.

### 2.8 Edge cases

1. **Untyped never retyped** (`watermark == 0`, `untyped.rs:71`) — no children,
   clause 3 trivially satisfied, whole range returns.
2. **Partially retyped, all children dead** — whole range returns. The watermark
   is irrelevant at free time; the object is destroyed with it.
3. **Child survives in a foreign CSpace** — pinned untyped (§2.4). The child's
   `ParentRef` stays valid because the parent's registry slot is retained; this
   is why pinning must retain the slot rather than just skip the PMM call.
4. **Nested untyped** — not reachable: `retype_into_slot`'s match
   (`space.rs:852-896`) has arms only for `Endpoint`, `Notification`, `CNode`,
   `Tcb`, `Frame`, `IoMem`, with `_ => unreachable!("validated by
   validate_retype_request")`. If a future phase allows `Untyped → Untyped`,
   parentage becomes a chain and clause 3 must walk it; bound the walk by a
   `MAX_UNTYPED_DEPTH` constant at that time.
5. **`Foreign` untyped with a live `IoMem` child** — pinned by clause 3, and
   clause 1 means it would never have returned to the PMM anyway. Both gates fire
   independently, which is the intent.
6. **Framebuffer `size_bits` rounding** (`space.rs:760`) — the rounded size can
   exceed the real region. Under `Foreign` provenance the range is never freed,
   so the rounding stops being a correctness concern and becomes a bookkeeping
   one (`report.phys_bytes_freed` must not count it).
7. **A frame pinned by `dma_ref_count` whose `DmaDomain` dies in the same pass**
   — rank 3 frees the domain and decrements the count (`space.rs:3525-3529`)
   before rank 5 reaches the frame, so the frame is freed in the same pass and
   the parent unpins at rank 6. The new ordering makes this work by construction;
   under today's ordering the untyped had already been freed at rank 0.
8. **A directly-provisioned frame** (`ParentRef::None`) — returns to the PMM at
   its recorded order. This is the only path where a `Frame` free calls
   `PMM::free` at all.
9. **Registry-slot reuse of the parent** — handled by the generation in
   `ParentRef`; a stale child whose parent slot was reused fails the exact match
   in clause 3 and therefore does not pin the new untyped. Such a child is itself
   a bug (it should have been freed with its parent), so the sweep should count
   it rather than ignore it.
10. **`heapless` capacity in the destroy path** — deleting `untyped_ranges`
    removes the `heapless::Vec<_, 64>` at `space.rs:2942` and with it the
    `"untyped range overflow"` early return at `:2991`, which §5.2 shows is a
    latch-leak path. Two bugs, one deletion.

### 2.9 Host-test plan

New files `r19_untyped_a1.rs` … `a4.rs` in `kernel/tests/r01a-host/src`, wired in
`lib.rs` next to `pub mod r06_iommu_b1;` (`lib.rs:5599`).

**Harness prerequisite.** The host crate's PMM is `TestPmm`
(`kernel/tests/r01a-host/src/lib.rs:188-204`): `allocate` returns the constant
`0x20_0000` and `free` is an empty body. Every assertion in a1/a2 below is about
*which* physical ranges are returned and *at what order*, so the stub must first
gain a recorded call log (`Vec<(PhysAddr, usize)>`) and a distinct address per
allocation. Two of the four tests are otherwise unwritable, and one existing
claim — that the current code frees device ranges into the PMM (§2.1) — cannot
be demonstrated on the host at all until then. The double-free tests additionally
need the real `BuddyAllocator` mirrored rather than stubbed, which is a larger
change and can follow.

**`r19_untyped_a1.rs` — parentage**
- `untyped_free_is_refused_while_a_retyped_frame_lives` — the F-2 variant A
  regression: retype a frame, grant it into a second CNode tree, destroy the
  owner tree, assert the untyped is pinned and `PMM::free` was called zero times.
- `untyped_range_returns_after_the_last_child_dies`.
- `untyped_returns_exactly_its_allocation_order` — assert the order argument, not
  just that a free happened; the current `(size_bits - 12)` guess would pass a
  weaker assertion.
- `endpoint_child_pins_its_parent_untyped` — the non-`Frame` case, which a
  `FrameObject`-only back-reference would miss.
- `stale_parent_reference_does_not_pin_a_reused_untyped_slot` — the §2.8/9 case.

**`r19_untyped_a2.rs` — provenance**
- `device_range_untyped_never_returns_to_the_pmm` — build a root CSpace with the
  `0xFEC00000` fallback untyped (`space.rs:739-742`), destroy it, assert zero
  `PMM::free` calls. This is the unreported variant of §2.1 and currently fails.
- `framebuffer_untyped_never_returns_to_the_pmm`.
- `pmm_free_reports_order_out_of_range_instead_of_silently_ignoring`.
- `double_free_is_refused` — feature-gated with the bitmap.

**`r19_untyped_a3.rs` — DMA interaction**
- `dma_pinned_frame_pins_its_parent_untyped` — the F-2 variant B regression.
- `domain_teardown_at_rank_3_unpins_the_frame_and_then_the_untyped` — asserts the
  ordering, using an event log rather than end-state counts.

**`r19_untyped_a4.rs` — IoMem (F-7)**
- `iomem_registry_slot_is_reclaimed_at_the_residual_rank` — currently leaks.
- `iomem_free_never_calls_pmm_free`.
- `iomem_and_frame_in_the_same_table_are_distinguished_by_generation` — the
  shared-table case of R-19-1 §1.8/3.

**Replaces:** `destroy_cspace_frees_vm_family_in_rank_order`
(`r05_vm_a4.rs:169-198`), which F-12 shows asserts counts rather than order and
carries a stale message ("GuestMemory freed at rank 3" at `:192`, actually rank 4
per `space.rs:3235`). The rank-order assertion belongs on an event log, and the
new rank 6 makes rewriting it unavoidable anyway.

### 2.10 Trade-offs and rejected alternatives

**Rejected — keep `covered`, but make `untyped_ranges` global and persistent.**
The minimal patch: promote the per-call `heapless::Vec` at `space.rs:2942` to a
static that remembers every freed untyped range for the lifetime of the boot.
Cheap, no per-object memory. Rejected on three counts: it is monotonically
growing state with no reclamation point; range containment is a heuristic that
cannot distinguish "this frame was carved from that untyped" from "this frame
happens to lie inside that address range", which matters as soon as a `Foreign`
untyped overlaps a `PmmOwned` one; and it answers the question backwards — it
records what was freed rather than what is owned, so it can only prevent the
second free, never the premature first one that F-2 variant B is.

**Rejected — reference-count the untyped instead of recording parentage.**
`retype` increments, object free decrements. Half the memory of a back-reference
(4 bytes per untyped versus 8 per slot) and O(1) at the decision point. Rejected
because a decrement needs to know *which* untyped to decrement, which is the back
reference again — with the counter as an extra derived copy that can drift. This
is the same argument as §2.2's rejected child counter, one level up.

**Rejected — split the untyped on refusal (return the tail above the
watermark).** The range `[base + watermark, base + size)` was demonstrably never
carved (the watermark is monotone, `untyped.rs:139-148`), so it could be returned
even while children live, decomposed into aligned power-of-two blocks by a loop
bounded at `MAX_ORDER` iterations. Attractive for memory efficiency and it is why
the brief says "refused **or split**". Deferred rather than dismissed: it adds a
partial-free state to an object whose whole invariant is that it is atomic, and
the pinned-untyped leak it optimises away is bounded by 256 untypeds. Revisit
once pinning telemetry shows it matters.

**Trade-off accepted — the scan.** Clause 3 is O(13 680) per untyped free
candidate, and `destroy_cspace` can have up to 256 candidates. Worst case is
~3.5M slot inspections under `CAP_SPACE` on the process-exit path. That is
acceptable only because the existing code is already worse: `object_referenced`
(`space.rs:3194-3205`) is O(all CNodes × slots) and runs *per candidate* today.
If either becomes a problem, the fix is an index, not a counter — and it should
be measured first, on hardware, which this review cannot do.

---

## 3. R-19-3 — One reclaim trigger, and rights masking

### 3.1 Invariants restored

> **INV-TRIGGER.** `CNode::revoke` on the last valid capability to an object
> reclaims that object, as R0.6 §2.6 and R-16-2 state. No object is reachable
> into a state where nothing can ever reclaim it.
>
> **INV-RIGHTS.** A capability produced by creating an object carries no right
> that the authority which authorized the creation did not itself hold.

### 3.2 The gap

R0.6 §2.6 is unambiguous: "There is **no `SYS_DMA_DOMAIN_DESTROY`**. Object
destruction follows the ratified R0.5 no-destroy-verb rule: a `CNode::revoke` on
the `DmaDomain` cap revokes its CDT subtree and the existing §9-composed teardown
pass reclaims the object." R-16-2 restates it (`R0_6_IOMMU_DESIGN.md:108-110`).

In the implementation, `revoke_cap_in_slot` (`space.rs:2292-2343`) revokes the
CDT subtree, sweeps dead caps, and returns. It runs no quiescence gate and no
teardown pass. The two functions that would do the work each have exactly one
caller, and it is not the revoke path:

- `free_dma_domain` (`space.rs:3483`) ← `destroy_cspace` only (`:3066`)
- `dma_domain_teardown_preflight` (`space.rs:3545`) ← `destroy_cspace` only (`:2949`)

So the contract's designated destruction trigger reclaims nothing. The domain is
then unreachable in both directions: no cap names it, so no syscall can quiesce
it; and `destroy_cspace` cannot collect it either, because candidates come only
from caps *present in the tree* (`space.rs:2897-2915`). It permanently consumes
one of `MAX_DMA_DOMAINS = 16` (`dma_domain.rs:21`) and holds `dma_ref_count`
pins on its frames (F-3).

The same shape covers F-4 (a `dma_domain_create` that allocates at
`space.rs:1239` and then `?`-bails at `:1241` on `derive_cdt_node` failure with
no rollback, unlike `vm_create` at `:1174-1185`) and F-7 (`IoMem` registry
entries with no reclaim arm at all).

### 3.3 One reclaim pass, two triggers

Extract the phases `destroy_cspace` already implements into a function both
paths call.

```rust
struct ReclaimScope<'a> {
    /// Objects that just lost their last valid cap.
    candidates: &'a heapless::Vec<(CapType, ObjectHandle), 256>,
    /// CNode ids being destroyed; empty for the revoke trigger.
    tree: &'a heapless::Vec<u64, 64>,
}

fn reclaim_pass(&mut self, scope: ReclaimScope<'_>) -> Result<ReclaimReport, &'static str>
```

Phases, unchanged in order and in meaning from `destroy_cspace` today:

1. **Zero-mutation preflight** — TCB refusal (`space.rs:2908-2914`),
   `dma_domain_teardown_preflight` (`:2949`).
2. **Park gate** — `park_preflight` (`:2954`); the last gate, and the only
   preflight that mutates (§5.2 has a defect report on its rollback).
3. **Ranked free** — ranks 1-6 per §2.5.

The two triggers differ only in how the candidate list is built:

| Trigger | Candidates |
|---|---|
| `destroy_cspace` | every cap in the destroyed tree (`space.rs:2897-2915`), as today |
| `revoke_cap_in_slot` | every cap the sweep at `:2325-2339` removed, as `(cap_type, ObjectHandle)` |

R-19-1 §1.6 already requires that sweep to collect what it removes, so the
candidate list is a by-product rather than a second scan. Bound it at the same
256 and, **on overflow, do not fail the revoke** — truncate and let the orphan
sweep (§3.7) collect the remainder. A revoke that fails because a bookkeeping
vector is full would be a security regression, which is the theme of the next
section.

### 3.4 Should revoke refuse? No — separate authority removal from reclamation

This is the sharpest question in the brief, and the answer inverts the natural
reading.

**Revocation must not be refusable by the object's own state.** If
`SYS_CNODE_REVOKE` returned an error because a `DmaDomain` was not `Quiesced`,
then a holder who declines to quiesce could *prevent its own capability from
being revoked*. Revocation is the mechanism by which authority is taken away from
a component that may be compromised; making it contingent on that component's
cooperation inverts the security property the whole CDT exists to provide.

So the two concerns split:

- **Phase A — authority removal. Unconditional, cannot fail once the target cap
  resolves.** `cdt.revoke(node)` plus the sweep, atomic under one `CDT` guard
  (`space.rs:2321-2340`). The holder loses authority immediately. `SYS_CNODE_REVOKE`
  keeps its current success semantics exactly (`syscall/mod.rs:1841-1852`).
- **Phase B — reclamation. Best effort.** An object that is not teardown-eligible
  is not freed; it is *retained* and retried.

**Answering "refuse, quarantine, or defer" for a non-`Quiesced` `DmaDomain`:
defer.**

- *Refuse* is excluded by the argument above.
- *Quarantine* is wrong on the merits. `Quarantined` is the fail-closed response
  to a containment failure — a DTE write not accepted, a flush timeout
  (`R0_6_IOMMU_DESIGN.md:278`). A caller who simply revoked before quiescing has
  not caused a containment failure, and burning a domain into a terminal state
  for a legal-but-untidy call sequence would also contradict §3.2's
  refuse-with-zero-mutation rule.
- *Defer* keeps §3.2 literally true for the object: the pass observes
  ineligibility, mutates nothing (`dma_domain_teardown_preflight` takes `&self`,
  `space.rs:3545-3546`), and records the domain for later.

**But deferral alone recreates F-3.** After Phase A no cap names the domain, so
no caller can ever issue `SYS_DMA_DOMAIN_QUIESCE` on it — the retry can never
succeed. The resolution is already in the contract: §3.2 makes quiescence
*kernel-enforced* (R-16-3) — DTE/context re-point to the blocked table, then a
domain-scoped IOTLB invalidation, then a bounded completion poll. Not one of
those three steps needs the caller. So the kernel can complete the sequence
itself.

That is **proposed amendment A-19-1**: when the last valid cap to a `DmaDomain`
is revoked, the kernel performs the §3.2 quiesce sequence on its own behalf as
part of reclamation. The caller-driven quiesce-then-revoke path remains the fast
path — an already-`Quiesced` domain skips straight to free — and the
refuse-with-zero-mutation rule keeps applying wherever a caller still exists to
be told "quiesce first".

### 3.5 The deferred-quiesce queue, and why the pass cannot do it inline

R0.6 §3.2 ends with a constraint this design must respect literally: "No blocking
is allowed inside `CAP_SPACE`; the preflight refuses and the caller retries,
exactly as R0.5 §9.4" (`R0_6_IOMMU_DESIGN.md:267`). Kernel-initiated quiescence
polls a hardware completion. It therefore cannot run inside the reclaim pass,
which holds `CAP_SPACE`.

```rust
/// Bounded by construction: at most one entry per domain.
static PENDING_RECLAIM: Mutex<heapless::Vec<(ObjectHandle, RetainReason), MAX_DMA_DOMAINS>>
```

- **Under `CAP_SPACE`** (reclaim pass): mark the domain retained, push its
  `ObjectHandle`, release. No hardware access, no blocking, O(1). Overflow is
  impossible — one slot per domain, and a domain already queued is not re-queued.
- **Outside `CAP_SPACE`** (drain): pop an entry, run the §3.2 sequence
  (re-point → domain-scoped flush → bounded poll), then re-enter `CAP_SPACE` to
  free. On failure, `Quarantined` with `containment_confirmed = false`, which
  `free_dma_domain`'s existing A-16-5 gate (`space.rs:3497-3512`) already handles
  as a bounded, counted leak.

**Where the drain runs is a real constraint, not a detail.** It must be kernel
context with interrupts enabled, holding no `CAP_SPACE`, and it must never be an
interrupt handler — Appendix B (§5.1) shows that IRQ handlers on this kernel
already take a blocking `CAP_SPACE.lock()` and that the only thing preventing a
same-CPU self-deadlock is the IF=0 invariant. Adding a hardware-polling
`CAP_SPACE` consumer to an interrupt path would spend that margin.

Candidate drain points, in order of preference:

1. A dedicated kernel reclaim thread, blocked on a notification, woken by the
   enqueue. Cleanest, and it gives the poll a context that may legitimately
   block.
2. The idle path (`ap_idle_loop`, `sched/scheduler.rs:3135`), which Appendix B
   confirms runs with IF=1 and holds no `CAP_SPACE`.
3. Opportunistically at the *top* of `SYS_CNODE_REVOKE` and `SYS_PROCESS_EXIT`,
   before either takes `CAP_SPACE`. Cheap, needs no new thread, but ties reclaim
   latency to syscall traffic.

Recommend 1, with 3 as a bounded fallback so a system with no reclaim thread
still makes progress. **Explicitly not the timer tick** (`sched/scheduler.rs:2011`).

### 3.6 Ordering versus the atomic revoke+sweep

The `CDT` guard spans revoke and sweep (`space.rs:2321-2340`) so that no
concurrent `derive` can alias a just-freed node id. The reclaim pass must run
**after** that guard is dropped, not inside it, for two reasons: the pass takes
the vCPU latch (`park_preflight`, `space.rs:3291`) and the lock order is
`CAP_SPACE → CDT` and `CAP_SPACE → latch`, with `CDT` and `latch` never nested
(the audit verified no reverse edge, and `object_referenced_valid` takes `CDT`
internally at `:3213`); and the pass calls predicates that take `CDT` themselves,
which on a non-reentrant `spin::Mutex` would self-deadlock.

Sequence for the revoke trigger:

```
CAP_SPACE.lock()
  ├─ resolve target cap                                  (space.rs:2298-2312)
  ├─ CDT.lock() ─ revoke ─ sweep ─ collect candidates ─ drop   (:2321-2340)
  ├─ reclaim_pass(candidates, tree = [])
  │     ├─ preflight  (may take CDT internally, now free)
  │     ├─ park gate  (takes vCPU latches)
  │     └─ ranked free ranks 1-6
  └─ enqueue retained domains into PENDING_RECLAIM
CAP_SPACE released
  └─ drain (elsewhere, IF=1, no CAP_SPACE)
```

### 3.7 Orphan sweep

**Yes — reclaim should also collect objects with zero valid caps regardless of
what triggered it.** It is the backstop that makes every other path
best-effort-safe, and the audit found three independent shapes it covers: F-4
(allocated, then the create failed before any cap existed), F-7 (`IoMem`
registry entries no rank frees), and §2.4's pinned untypeds.

```rust
/// Cursor-based so cost per invocation is O(budget), not O(registry).
fn orphan_sweep(&mut self, budget: usize) -> OrphanReport
```

- Walks `budget` registry slots per invocation from a persistent cursor, wrapping
  around; the whole registry is covered every `13680 / budget` invocations.
- For each occupied slot: if no live capability names it (R-19-1's
  generation-exact predicate) **and** it is teardown-eligible **and** no pin
  applies, free it through the same ranked helpers.
- Runs from the §3.5 drain point, never from an interrupt handler.

**The critical edge case: zero caps is necessary but not sufficient.** These pins
must be re-checked by the sweep exactly as the ranked pass checks them, or the
backstop becomes the bug:

| Pin | Where it is checked today |
|---|---|
| `dma_ref_count > 0` on a `FrameObject` | `space.rs:3115-3122` |
| `ParentRef` children of an untyped | §2.4 clause 3 |
| `DmaDomain` teardown-eligibility (A-16-5) | `space.rs:3497-3512` |
| vCPU `run_state == Entered` | `space.rs:3292`, `:3320` |
| A `GuestMemory` still named by a live `Vm` | `vm.vcpu_table` / `gmem_id`, `space.rs:1153`, `:1161-1163` |

The last row is the one to be careful about: a `GuestMemoryObject` is referenced
by its `VmObject` (`space.rs:1153`), not only by capabilities. Any object whose
liveness is established by another *object* rather than by a capability needs an
explicit pin predicate before the sweep may touch it. Enumerate them once, in
code, as a single `fn reclaim_pins(&self, cap_type, handle) -> Option<PinReason>`
so that adding an object type forces the author past this question.

**F-4 still gets its explicit rollback.** The sweep makes the leak
self-healing, but `dma_domain_create` should mirror `vm_create`'s rollback
(`space.rs:1174-1185`) so the failure is deterministic rather than
eventually-collected: on `derive_cdt_node` failure at `:1240-1241`, clear
`self.dma_domains[(domain_id - 1)]`. Defence in depth in both directions.

### 3.8 Rights masking (F-5) — proposed amendment A-19-4

Today a newly created object's first capability gets the full family mask
regardless of the authority that produced it:

| Site | Rights granted | Authority actually required |
|---|---|---|
| `space.rs:1242-1246` `DmaDomain` | `CapRights::DMA_DOMAIN_FAMILY` = `R\|W\|G\|V` | `WRITE` only (`:1203`) |
| `space.rs:1166` `Vm` | `CapRights::VM_FAMILY` | `WRITE` on the authority grant |
| `space.rs:1952` `Vcpu` | `CapRights::VM_FAMILY` | `WRITE` on the `Vm` cap |
| `space.rs:2003` `GuestMemory` | `CapRights::VM_FAMILY` | `WRITE` on the `Vm` cap |
| `space.rs:853-896` `SYS_RETYPE` (6 arms) | `CapRights::ALL` | `WRITE` on the `Untyped` cap (`syscall/mod.rs:609`) |

So a component delegated a deliberately write-only authority mints itself a
domain cap with `GRANT` (it may re-delegate) and `REVOKE` (it may revoke its
delegates' caps) — authority its own grant never carried. `Capability::mint`
already refuses without `GRANT` (`capability.rs:277-280`) and masks
(`:309`); creation is the hole that mint is not.

**The rule:**

```rust
/// Rights on the first capability of a newly created object.
fn created_cap_rights(child: CapType, authority: CapRights) -> CapRights {
    const INTERSECTED: CapRights = READ | WRITE | GRANT;
    let family = family_mask(child);            // VM_FAMILY / DMA_DOMAIN_FAMILY / ALL
    let inherited = family & (authority | !INTERSECTED);  // EXECUTE not intersected
    inherited | (family & CapRights::REVOKE)    // REVOKE always, if legal for the family
}
```

In words: **`READ`, `WRITE` and `GRANT` are intersected with the authority;
`REVOKE` is always granted; `EXECUTE` is left to the family mask.** Three
decisions, each argued:

- **`GRANT` is intersected, strictly.** An authority without `GRANT` produces a
  non-delegable object. That is least privilege (ADR-0005) and it is exactly the
  rule `mint` already enforces one level down. The cost is real and should be
  stated: a component holding a `WRITE`-only `Vm` cap can create a `Vcpu` it
  cannot hand to anyone, including through IPC (which requires `GRANT`,
  `space.rs:564-566`). That is the intended meaning of a write-only grant.
- **`REVOKE` is always granted on the object's *first* capability.** Revoking
  your own first cap cascades over the CDT subtree you derived from it — it is
  self-scoped, it cannot reach the authority above you, and without it a
  component could create an object it can never destroy. Given R-19-3's whole
  premise is that revoke is the destruction trigger, withholding `REVOKE` from
  the creator would manufacture unreclaimable objects — an amplification of the
  bug this section repairs.
- **`EXECUTE` is deliberately not intersected.** `EXECUTE` is meaningless on
  `Vm`-family and `DmaDomain` caps and is already rejected at the insert funnel
  (`space.rs:421-428`, A16-D-4). On `Frame` it is meaningful, but intersecting it
  would silently invent a new semantics for `EXECUTE` on `Untyped` — "may produce
  executable frames" — which no contract text defines. Under-reaching here is
  deliberate; §4 raises it as an open question.

**Migration.** Four of the five sites already have the authority capability in
scope: `lookup_dma_creation_authority` returns it (`space.rs:1194-1218`), and the
`Vm`/`Vcpu`/`GuestMemory` paths resolve theirs. The fifth needs a signature
change: `retype_into_slot` takes `source_untyped_id: u64` (`space.rs:780-788`)
and the caller resolved the cap and discarded its rights
(`syscall/mod.rs:609-615`). Thread the `CapRights` (or the whole `Capability`)
through; callers to update are `syscall/mod.rs:636`, `:5075`, `:5084`,
`space.rs:2695-2711` (the public wrapper) and `space.rs:3640` (the A2 self-test).

**Migration safety.** Every bootstrap `Untyped` cap carries `CapRights::ALL`
(`space.rs:654, 674, 686, 715, 743, 765`), so on the current boot path
`family ∩ ALL = family` and nothing changes. The rule bites only for delegated,
rights-reduced authorities — which is exactly the threat model, and exactly the
configuration no existing test covers.

### 3.9 The error-code question (proposed amendment A-19-5)

`SYS_CNODE_REVOKE` returns `0` or `u64::MAX` (`syscall/mod.rs:1841-1852`). Under
this design revoke keeps succeeding, but the caller may want to know that
resources were retained rather than reclaimed — for a VMM that revoked a domain
cap and wants to know whether the domain slot came back.

Add one pinned code to both ABI twins, `kernel/src/syscall/abi.rs:146-148` and
`shared/src/syscall_abi.rs:240-242`, continuing the existing sequence:

```rust
pub const SYS_ERR_RECLAIM_RETAINED: u64 = u64::MAX - 9;
```

Returned by `SYS_CNODE_REVOKE` when Phase A succeeded and Phase B retained at
least one object. It is a *success-with-information* code: the authority is gone
either way. Purely additive; the existing `0` and `u64::MAX` keep their meanings,
and the ABI-twin drift gate (`syscall/mod.rs:5096-5155`) covers the new constant
automatically once it is added to both files.

### 3.10 A consequence worth fixing while here

`SYS_PROCESS_EXIT` calls `scheduler::record_pending_exit` at
`syscall/mod.rs:1094`, *then* `destroy_cspace` at `:1103`, and returns `u64::MAX`
at `:1105` if the destroy fails — without undoing the recorded pending exit and
without marking the thread dying (`:1110-1112` are never reached). So today a
single non-`Quiesced` `DmaDomain` makes process exit fail, leaves the process
running, and consumes a pending-exit table entry that is never released; the
table is bounded (`:1094-1099` refuses when full), so repeating the failed exit
eventually refuses *all* exits.

This design removes the trigger — under §3.4 the destroy defers rather than
refuses — but the rollback gap is independent and should be closed on its own:
either record the pending exit after a successful destroy, or release it on the
error path.

### 3.11 Edge cases

1. **Revoking a cap that is not the last one.** The reclaim pass finds the object
   still referenced (generation-exact predicate) and does nothing. The common
   case, and it must stay O(candidates), not O(registry).
2. **Revoking the root CNode self-cap.** `destroy_cspace` handles the root
   specially (`space.rs:3074-3079`, `:3155-3161`); the revoke trigger must not
   attempt to free a CNode that is the current thread's `cspace_root`. Refuse the
   *reclaim* of that specific object, never the revoke.
3. **Revoke that orphans a `Vm` with a running vCPU.** The park gate refuses
   (`space.rs:3292-3298`) → the whole reclaim is deferred, and §5.2's latch-leak
   defect must be fixed first or the retained vCPUs are left `dying = true`.
4. **A domain retained, then its last frame revoked.** The frame is pinned by
   `dma_ref_count`; the untyped is pinned by the frame; the drain quiesces the
   domain, frees it, decrements the count, and the next orphan-sweep pass
   collects frame then untyped. Three passes, all bounded, all counted.
5. **Reclaim during reclaim.** The drain re-enters `CAP_SPACE` to free. It must
   not be re-entered from inside a reclaim pass; a single `draining: AtomicBool`
   guard, checked but never blocked on, is enough.
6. **Candidate list overflow** (>256 objects orphaned by one revoke). Truncate,
   never fail the revoke (§3.3); the orphan sweep is the completion mechanism.
7. **An object orphaned while `PENDING_RECLAIM` already holds it.** Idempotent by
   construction: one slot per domain, keyed by `ObjectHandle`, and a stale entry
   whose generation no longer matches is dropped on drain.
8. **Rights masking and the bootstrap.** §3.8 covers this: no change on the
   current boot path.
9. **`EXECUTE` on a `Frame` retyped from an `Untyped` lacking `EXECUTE`.**
   Unchanged by design (§3.8), and flagged in §4.

### 3.12 Host-test plan

**`r19_reclaim_a1.rs` — the trigger**
- `revoke_of_the_last_domain_cap_reclaims_the_domain` — the F-3 regression:
  create a domain, quiesce it, `revoke_cap_in_slot`, assert the registry slot is
  free and `MAX_DMA_DOMAINS` capacity is restored. Currently fails.
- `revoke_of_a_non_last_cap_reclaims_nothing`.
- `revoke_never_fails_because_an_object_is_not_teardown_eligible` — the §3.4
  security property, asserted directly: revoke an `Active` domain, assert `Ok`,
  assert the authority is gone, assert the domain is retained.
- `retained_domain_is_enqueued_exactly_once`.
- `revoke_succeeds_when_the_candidate_list_overflows`.

**`r19_reclaim_a2.rs` — the orphan sweep**
- `orphan_sweep_collects_an_object_with_no_caps` (the F-4 shape: allocate, fail
  the derive, sweep).
- `orphan_sweep_collects_leaked_iomem_entries` (the F-7 shape).
- `orphan_sweep_respects_dma_ref_count`, `..._respects_untyped_parentage`,
  `..._respects_a_gmem_referenced_by_a_live_vm` — the §3.7 pin table, one test
  per row. These are the tests that keep the backstop from becoming the bug.
- `orphan_sweep_is_bounded_by_its_budget_and_makes_progress_across_calls`.

**`r19_rights_a1.rs` — masking**
- `dma_domain_created_from_a_write_only_authority_lacks_grant` — the F-5
  regression; currently the cap has `R|W|G|V`.
- `vm_vcpu_gmem_creation_masks_against_the_source_cap` (three cases).
- `retype_masks_against_the_untyped_cap_rights`.
- `created_cap_always_carries_revoke`.
- `execute_is_not_intersected_and_stays_illegal_on_vm_family` — pins the
  deliberate under-reach so a later change is a conscious one.
- `bootstrap_profile_rights_are_unchanged` — the migration-safety assertion.

**Deferred-quiesce and drain-point behaviour is not host-testable** in any
meaningful sense: the §3.2 sequence is hardware. The host tests can cover the
queue's bookkeeping (enqueue-once, generation-stale drop, capacity) with a stub
quiesce that returns success or failure on demand, and nothing more. Say so in
the test module header rather than letting a green run imply more than it shows.

### 3.13 Trade-offs and rejected alternatives

**Rejected — make revoke refuse when reclamation cannot proceed.** The most
obvious reading of R-16-1's "refuse-with-zero-mutation", applied to the revoke
path: `SYS_CNODE_REVOKE` returns `Err("DmaDomain not quiesced")` and changes
nothing. It has one decisive flaw (§3.4): it lets the holder of a
non-cooperating object veto its own revocation. It also cannot work
mechanically, because by the time reclamation is evaluated the CDT subtree is
already revoked, so "zero mutation" would require rolling a cascade revoke back —
the CDT has no undo, and building one means either a shadow copy of up to 2048
nodes or a two-phase revoke protocol. Rejected on both grounds.

**Rejected — reference-count objects and reclaim at zero.** Replace the
scan-based reference predicates with a per-object count incremented on
mint/copy/derive and decremented on delete/revoke. O(1) reclamation decisions,
and it makes the "last cap" notion explicit rather than derived. Rejected for
this repair because a cascade revoke decrements an unbounded set of counters
under `CAP_SPACE`, because a missed decrement is an unreclaimable leak while a
missed *increment* is a use-after-free (the failure modes are asymmetric in the
worst direction), and because the derived-scan approach is what the codebase
already has and what R-19-1 makes exact. Worth revisiting only with the CDT
subtree walk as the decrement driver.

**Rejected — a synchronous kernel quiesce inside the reclaim pass.** Simplest
possible A-19-1: call the §3.2 sequence directly from `free_dma_domain`. No
queue, no drain point, no new thread, and the object is gone when the syscall
returns. Rejected because it polls hardware while holding `CAP_SPACE`, which
R0.6 §3.2 forbids in terms (`R0_6_IOMMU_DESIGN.md:267`) and which Appendix B
shows would be spent against a margin the kernel is already relying on: every
IRQ handler that takes `CAP_SPACE` would be blocked behind an IOTLB flush poll on
another CPU.

**Rejected — leave `destroy_cspace` and `revoke` as separate implementations,
just adding the missing calls to `revoke`.** Less refactoring, no shared
abstraction to get wrong. Rejected because the divergence *is* the bug: F-3 is a
duplicated teardown path where one copy was completed and the other was not, and
the audit found two more single-caller functions (`free_dma_domain`,
`dma_domain_teardown_preflight`) that exist only because the second path was
never wired. Two copies means the next phase adds an object type to one of them.

**Trade-off accepted — reclamation becomes asynchronous.** Under this design the
moment a cap is revoked and the moment its object's resources come back are no
longer the same moment. That is a real loss: it makes "did my domain slot come
back?" unanswerable synchronously (hence A-19-5), and it introduces a window in
which an attacker can hold registry slots by revoking many non-quiesced objects
at once. The window is bounded — `MAX_DMA_DOMAINS = 16` entries, each drained by
a bounded-poll sequence — and the alternative is either a refusable revoke or a
blocking `CAP_SPACE`. Of the three, an asynchronous, bounded, counted reclaim is
the only one that does not trade a safety property for a liveness one.

---

## 4. Open questions for ratification

These are decisions this design cannot make for the architect. Each blocks a
specific part of the implementation.

1. **Generation width and the retirement DoS.** §1.12 recommends `u32` with
   fail-closed slot retirement, accepting +512 KiB of static CNode pool and a
   theoretical permanent-until-reboot capacity loss after ~7×10^10 cycles per
   slot. Confirm, or take the 16-bit packed variant (free, but ~10^6 cycles) or
   `u64` (+1 MiB, unreachable).
2. **A-19-1 scope.** Kernel-initiated quiescence is proposed for the *revoke*
   trigger, where no caller survives to be told "quiesce first". The same
   argument applies to `SYS_PROCESS_EXIT` — the exiting process cannot retry
   either (`syscall/mod.rs:1103-1106`) — but changing §3.2's refusal semantics
   for `destroy_cspace` is a larger contract move than this engagement should
   make unilaterally. Should `destroy_cspace` also defer instead of refusing?
3. **`EXECUTE` on `Untyped`.** §3.8 deliberately excludes `EXECUTE` from the
   rights intersection because no contract text says what `EXECUTE` on an
   `Untyped` cap means. Define it ("may produce executable frames") and it joins
   the intersection; declare it meaningless and it should be rejected at the
   `Untyped` mint funnel the way it already is for the Vm/DmaDomain families
   (`space.rs:421-428`).
4. **Maximum managed physical address.** §2.7's free bitmap needs a static bound
   the tree does not define (`total_frames` accumulates from the boot memory map,
   `pmm.rs:307`, `:321`). 16 GiB costs 1 MiB; 256 GiB costs 16 MiB.
5. **Reclaim drain context.** §3.5 recommends a dedicated kernel reclaim thread.
   That is a scheduler-visible addition and needs an owner.
6. **`lookup_cap_in_cnode`** (`space.rs:377-401`) — zero callers, bypasses the
   guard walk. R-19-1 §1.7 recommends deleting it rather than adding generation
   checks to a resolver nothing uses. Confirm.
7. **Broker identity (F-9/F-10/F-11).** §1.13 states what the kernel's generation
   discipline needs from that surface but does not design it. Should the broker
   adopt `ObjectHandle`, or keep a parallel epoch scheme?

## 5. Appendix B — closing the audit's two named gaps

Findings only, same evidence standard as `AUDIT-EXTERNAL-2026-09-10.md`: source
reading, no compilation, no execution. Both items were listed in that report as
coverage gaps rather than findings.

### 5.1 Interrupt-context acquisitions of `CAP_SPACE`

`CAP_SPACE` is `spin::Mutex<CapabilitySpace>` (`space.rs:225`, `use spin::Mutex`
at `:9`, `spin = "0.9"` at `kernel/Cargo.toml:138`) — non-reentrant, no interrupt
masking, no owner tracking.

**Count correction to the audit report.** The audit said 35 `CAP_SPACE.lock()`
sites; that was a single-line-regex count. The real total in `kernel/src` is
**42** — 40 blocking `lock()` and 2 `try_lock()`. The difference is 5 sites where
the receiver and `.lock()` are on separate lines (`space.rs:2719-2720`,
`:2748-2749`, `:2754-2755`, `syscall/helpers.rs:215-216`, `:410-411`) and the 2
`try_lock()` sites (`arch/x86_64/syscall.rs:312`, `:581`). None of the difference
is test-only: `kernel/tests` contains no `CAP_SPACE` reference and `kernel/src`
contains no `#[cfg(test)] mod` at all.

Distribution: `space.rs` 18 (via the `pub fn` wrappers at `:2650-2816` plus
`destroy_cspace` at `:3170` and the gated self-test at `:3629`),
`syscall/mod.rs` 19 (dispatch arms `:4152-4548` plus `recompute_ioport_ranges` at
`:4606`), `syscall/helpers.rs` 3, `arch/x86_64/syscall.rs` 2 (`try_lock`).

**B-1 (informational, and it corrects the audit).** Hardware interrupt handlers
on this kernel *do* take the blocking `CAP_SPACE.lock()`. The audit's "interrupt
context clean" note was too strong. Three concrete chains:

| Vector | Chain | Terminal lock |
|---|---|---|
| 32 (LAPIC/PIT) | `idt.rs:162` → `arch/x86_64/timer.rs:92` `trigger_hardware_interrupt(1)` (fires when `cpu == 0 && tick % 50 == 0`) → `syscall/mod.rs:5186` `with_notification_mut` | `space.rs:2686` |
| 32 | `timer.rs:97` → `sched/scheduler.rs:2011 timer_tick` → `:2098 remove_thread_from_ipc_queues` | `space.rs:2692` |
| 250 (preemption IPI) | `idt.rs:180` → `scheduler.rs:2148 yield_now` → `:2156 execute_switch` → `:3409` → `:3403 reap_exited_thread` → `:3312 delete_thread` → `:2974` | `space.rs:2692` |
| 33-47 (IOAPIC; IRQ1→33 and IRQ4→36 are unmasked at boot, `arch/x86_64/mod.rs:228`, `:230`) | `idt.rs:169` → `syscall/mod.rs:5175 trigger_hardware_interrupt` → `:5186`/`:5192` | `space.rs:2686` |

**Verdict: no deadlock is reachable in this tree, but the property is incidental,
not enforced.** Every `CAP_SPACE` critical section runs with `RFLAGS.IF = 0`:

- the syscall path by `IA32_FMASK = 0x200` (`arch/x86_64/syscall.rs:46-48`), so
  `syscall` clears IF on entry and `syscall_entry` (`:66-135`) never issues `sti`;
- the scheduler paths by explicit masking before `execute_switch`
  (`scheduler.rs:2149`, `:2163`, `:2431`, `:3112`, `:3151`);
- interrupt handlers themselves by `GATE_INTERRUPT` (`arch/x86_64/idt.rs:269`),
  so they cannot nest.

Every `cli`/`sti` pair in the tree is save-and-restore (`interrupts.rs:598-615`,
`serial.rs:159-175`, `framebuffer.rs:294-310`, `scheduler.rs:3538-3564`); the
unconditional `sti`s are boot-only (`arch/x86_64/mod.rs:238`, `smp.rs:1965`,
`:2179`). The one window where `CAP_SPACE` is taken with IF=1 is boot itself —
`main.rs:938` precedes `run_bringup_self_tests` (`:971`),
`consume_collection_and_spawn` (`:1019`) and `spawn_user_process` (`:1078`) —
and there both interrupt-side consumers are inert: `timer_tick` returns at
`scheduler.rs:2012` because `SCHEDULER_ACTIVE` is set only at `:2319`, and
`trigger_hardware_interrupt` finds `BOUND_INTERRUPTS` empty
(`syscall/mod.rs:5177-5183`) since binding needs a userspace syscall.

Nothing in the lock, the wrappers, or a debug assertion enforces any of this. Two
concrete ways it could be spent: an NMI-context caller (NMI ignores IF; today
`interrupts.rs:70` prints and returns, and notably does *not* reach
`handle_user_fault`), or any future IF=1 kernel path that takes `CAP_SPACE`.
**Recommendation: assert it.** A `debug_assert!(!interrupts_enabled())` in the
`CAP_SPACE` acquisition wrappers costs nothing in release and turns an implicit
invariant into a checked one. §3.5 of this proposal depends on that invariant
holding, which is why it is raised here.

Cross-CPU note: a CPU taking vector 32 while another holds `CAP_SPACE` spins with
IF=0 and cannot service IPIs. Not a permanent deadlock — the TLB shootdown ack
wait is bounded (`TLB_ACK_SPIN_LIMIT = 2_000_000`, `mm/tlb.rs:24`, timeout at
`:383-385`) — but it converts into a shootdown timeout.

Clean handlers, for completeness: TLB shootdown IPI 251 (`mm/tlb.rs:407`),
work-stealing IPI 252 (`scheduler.rs:3566`), NMI 2, double fault 8, machine check
18, and the fault path `#DE`/`#UD`/`#GP`/`#PF` → `handle_user_fault`
(`interrupts.rs:502`), which reaches `with_endpoint_mut` at `:555` but returns at
`:504-506` unless `frame.cs & 3 == 3`, so a ring-0 fault taken while `CAP_SPACE`
is held never gets there.

### 5.2 Readers and writers of the vCPU park latch `dying`

`VcpuLatch { pub dying: bool, pub run_state: VcpuRunState }` at
`kernel/src/vm.rs:277-281`, initialised `false` at `:284-289`, held as
`pub latch: Mutex<VcpuLatch>` on `VcpuObject` (`vm.rs:502`). It is a plain
`bool` behind a `spin::Mutex`, not an atomic; ordering comes from the mutex.
Every access goes through `.latch.lock()` — there is no raw read anywhere. (The
unrelated `Tcb::dying` at `sched/tcb.rs:201` is a different flag guarded by
`THREADS[i]`.) Documented lock order `CAP_SPACE → latch`, no reverse
(`space.rs:2206-2208`, `:3245`).

| # | Site | R/W | Holds `CAP_SPACE`? | Drives |
|---|---|---|---|---|
| R1 | `vm.rs:889` in `VcpuObject::run` (`:874`) | read | **no** — dropped at `syscall/mod.rs:4392` before the call | `Err(VmmError::VcpuDying)`; whether `SYS_VCPU_RUN` enters the guest |
| R2 | `vm.rs:1034` in `VcpuObject::detach` | read | yes (caller `free_vcpu`, `space.rs:3347`) | asserts the teardown precondition |
| R3 | `space.rs:2212` in `vcpu_pause` | read | yes | `SYS_VCPU_PAUSE` refusal |
| W1 | `space.rs:3300` in `park_preflight`, Vm loop | write `true` | yes | set only after `run_state == Parked` at `:3292`, same guard |
| W2 | `space.rs:3327`, standalone-Vcpu loop | write `true` | yes | check at `:3320`, same guard |
| W3 | `space.rs:3258` in `release_latches` | write `false` | yes | rollback; called from `:3281, 3295, 3303, 3322, 3330` |
| W4 | `space.rs:3031`, rank-1 `Vcpu` arm | write `false` | yes | releases a vCPU that survives (`:3027`) |
| W5 | `space.rs:3055`, rank-2 `Vm` arm | write `false` | yes | releases the vCPUs of a surviving `Vm` |

No `#[cfg]` gate applies to any of them.

**The park gate itself is sound.** Check-and-set is atomic on both sides:
`park_preflight` verifies `Parked` and sets `dying` under one guard
(`:3291-3300`), and `run` checks `dying` and sets `run_state = Entered` under one
guard (`vm.rs:884-900`). Exactly one wins per vCPU. A teardown cannot proceed
past a running vCPU.

**B-2 (low) — a transient `dying` is observable by `VcpuObject::run`.** R1 is the
only access outside `CAP_SPACE`. Interleaving: thread T is between
`vcpu_run_prepare` (which returns raw pointers, `space.rs:2181-2185`) and
`VcpuObject::run`, having dropped `CAP_SPACE` at `syscall/mod.rs:4392`. On
another CPU, `park_preflight` sets `dying = true` on vCPU A (`:3300`), continues
its walk, hits an `Entered` vCPU B, refuses (`:3296-3298`) and calls
`release_latches`, which restores `A.dying = false` (`:3258`). If T takes A's
latch inside that window it reads `dying == true` and returns
`VmmError::VcpuDying` for a vCPU that is not being destroyed. Consequence: a
spurious, retriable `SYS_VCPU_RUN` failure; no corruption, no UAF, no teardown
that should have refused. The window is the remainder of the candidate walk (up
to 256 candidates × up to `MAX_VCPUS_PER_VM` latch acquisitions), so it is not
negligible. The "every refusal path is zero-mutation" comment at
`space.rs:3250-3251` is true only for `CAP_SPACE`-serialised observers.

**B-3 (latent, medium if it becomes reachable) — two `destroy_cspace` error
returns leak the `dying` latches.** `park_preflight` returns the list of latched
vCPUs and `destroy_cspace` discards it: `let _ = space.park_preflight(&candidates)?;`
(`space.rs:2954`), immediately under the comment "this is the LAST fail-closed
gate; after this point we are committed to destroy" (`:2951-2953`). Two later
error returns break that commitment without releasing anything:

- `space.rs:2989-2991` — `untyped_ranges.push(...).map_err(|_| "untyped range overflow")?`
- `space.rs:3044-3046` — `return Err("vm vcpu table overflow during skip")`

Any vCPU latched at `:3300`/`:3327` that is neither freed nor released is left
`dying = true` permanently, which makes every future `SYS_VCPU_RUN` (R1) and
`SYS_VCPU_PAUSE` (R3) on it fail forever.

**Neither path is reachable today**, and the report should say so plainly. The
`heapless::Vec<u64, MAX_VCPUS_PER_VM>` at `:3043-3049` is filled from
`vm.vcpu_table`, itself `[Option<u64>; MAX_VCPUS_PER_VM]` (`vm.rs:476`), so it
cannot overflow. `untyped_ranges` has capacity 64 (`:2942`) and untyped objects
are created only by `create_root_cspace` (`space.rs:648-780`, at most ~9 per
CSpace) — `retype` never produces one (`space.rs:852-896`). Both are dead error
returns. They become live the moment either bound moves, and R-19-2 §2.8/10
deletes the first one outright by removing `untyped_ranges`. The durable fix is
to consume the `latched` list rather than discard it: bind it and release on
every error path out of `destroy_cspace`.

**B-4 (unprovable from source, needs an owner).** `park_preflight` gates on
`run_state` only, not on the runner's `active_vcpu` marker (`sched/tcb.rs:332`,
set by `enter_vcpu_run` at `scheduler.rs:1715` *before* `CAP_SPACE` is taken at
`syscall/mod.rs:4374`, and consulted only by `delete_thread` at
`scheduler.rs:2957`, `:3013`). Between `vcpu_run_prepare` returning a raw
`*mut VcpuObject` (`space.rs:2182`) and `run` taking the latch (`vm.rs:884`), the
vCPU is still `Parked` — so a concurrent `destroy_cspace` driven by a *different
thread sharing the same CSpace root* would pass the park gate and could free the
object at `space.rs:3035` while the first thread holds the raw pointer. Whether
two threads can share one CSpace root and reach `SYS_PROCESS_EXIT` and
`SYS_VCPU_RUN` concurrently is a thread-creation/CSpace-sharing policy question I
could not settle from source; `destroy_cspace`'s only production caller destroys
the caller's *own* root (`syscall/mod.rs:1103`, via `current_cspace_root`). What
would settle it: the policy for `SYS_TCB_CONFIGURE`/thread spawn on an existing
`cspace_root`. If sharing is possible, this is a use-after-free and outranks
everything else in this appendix.

## 6. Suggested implementation order

Not a schedule — a dependency order, so that no step lands a half-invariant.

1. **R-19-1 mechanics, no behaviour change.** `RegistrySlot<T>`, `ObjectHandle`,
   the two `Capability` fields, `is_valid_at`, `derive`/`create_root` tuples.
   Stamp everything; check nothing yet. Existing tests must pass unchanged.
2. **R-19-1 enforcement.** Turn on the checks in `lookup_slot_cap` and the three
   reference predicates; add the `destroy_cspace` foreign sweep; land
   `r19_identity_a1..a3`. F-1 closes here.
3. **B-3 fix** (consume the `latched` list) — small, independent, and R-19-3 §3.11/3
   depends on it.
4. **R-19-2 provenance and the typed `PMM::free`.** Smallest slice that closes
   the unreported §2.1 device-range variant on its own.
5. **R-19-2 parentage + rank-6 ordering (A-19-2).** F-2 and F-7 close here.
6. **R-19-3 rights masking (A-19-4).** Independent of the reclaim work; land it
   separately so a rights regression is bisectable.
7. **R-19-3 reclaim pass + orphan sweep**, then the deferred queue and drain
   point (A-19-1, A-19-5). F-3 and F-4 close here.
8. **PMM free bitmap**, once question 4 in §4 is answered.

Steps 1-2 gate everything else: R-19-2's `ParentRef` and R-19-3's candidate lists
both carry `ObjectHandle`s.

---

## 7. Phase-19 closure status (2026-09-11, final review `a7351c6`)

Statuses below are the disposition at phase close, confirmed by the three
external reviews (`9c360748` HOLD, `b029a611` CONFORMANT WITH REQUIRED
FOLLOW-UPS, `a7351c6` final CONFORMANT — Phase 19 may close). Accepted
range: `8713271d..427c7405`. The ratified body text above stands verbatim;
this section is the closure record.

### 7.1 Findings F-1..F-17 (AUDIT-EXTERNAL-2026-09-10.md)

| Finding | Severity | Final state | Closed by |
|---|---|---|---|
| F-1 stale capability identity | CRITICAL | **closed** | 19.3/19.4 (R-19-1) + 19.10/19.12 corrective hardening |
| F-2 untyped ownership / PMM conservation | CRITICAL | **closed** | 19.5/19.6 (R-19-2) + 19.11 unmap-then-free + 19.16b cap-owned-leaf (C2) |
| F-3 revoke never reclaims | HIGH | **closed** | 19.8/19.9 + 19.13 generic orphan progress (R-19-3) |
| F-4 create rollback orphan | MEDIUM | **closed** | 19.8 deterministic rollback + orphan sweep; 19.15 CDT-exhaustion test |
| F-5 first-cap rights amplification | MEDIUM | **closed** | 19.7 (A-19-4 `created_cap_rights`) |
| F-6 SYS_DMA_MAP arg-order transpose | LOW | **closed** | 19.18a (dispatcher + both ABI twins pinned) |
| F-7 IoMem registry leak | LOW | **closed** | 19.6 residual-rank arm; 19.15 same-slot reuse test |
| F-8 fault chain unreachable in production | LOW/INFO | **accepted-informational** — `dma_domain_process_fault` remains caller-less; stands as a dead-code observation for the future fault-path consumer; no action this phase |
| F-9 attachment-token replay | HIGH | **closed** | 19.17 per-device `attachment_epoch` (monotone, bumped on every retire path) |
| F-10 domain token validation | MEDIUM | **closed** | 19.17 — broker token generation = registry-slot epoch; byte-equality vs the live `broker_token()`; (device,domain,generation)-scoped detach |
| F-11 Failed-state laundering | MEDIUM | **closed** | 19.17 — Failed terminal (`retire_session`), Bound/Active-only revoke, `release_provisioned`, Revoked→Provisioned documented |
| F-12 test honesty (R0.6) | MEDIUM | **closed** | 19.15 (§8.3 set) + 19.18d (properties 4/5/7/8/9/10) |
| F-13 release self-tests | LOW | **refuted/withdrawn** (the audit's own correction, 2026-09-10) |
| F-14 pi fastpath THREADS cycle | HIGH | **closed** | 19.18e — walk is try_lock-only (compile + review evidence; feature off by default) |
| F-15 pi unlink corruption | MEDIUM | **closed** | 19.18e — both neighbour locks acquired before any link write (same evidence class) |
| F-16 detach cfg polarity inverted | LOW/MEDIUM | **closed** | 19.18b — default profile is the refusal arm; the bookkeeping mutation sits behind the re-point proof |
| F-17 debug_assert-only IOMMU window checks | LOW | **closed** | 19.18c — release refusal + masked stored base + propagated OOM + graph slot release assert |

### 7.2 Amendments A-19-1..A-19-5

| Amendment | Final state |
|---|---|
| **A-19-1** kernel-initiated deferred quiesce (R0.6 §3.2) | **closed in software** — slot-keyed `PENDING_RECLAIM` queue + claim → release → unlocked body → reacquire → revalidate → free drain (19.9/19.13/19.14); the hardware body (DTE re-point / IOTLB flush / bounded poll) is **deferred-hardware** — context model ratified by Phase-20 ruling **R-20-1** (dedicated kernel reclaim thread; R0.6 §3.2.1 addendum), implementation deferred to the `iommu-program` phase |
| **A-19-2** terminal Untyped rank 6 | **closed** (19.6) |
| **A-19-3** ADR-0001 option C discharged | **closed** (19.3/19.4 — index-plus-generation internal reference; public CPtr unchanged) |
| **A-19-4** created-cap rights intersection | **closed** (19.7) |
| **A-19-5** `SYS_ERR_RECLAIM_RETAINED` | **closed** (19.9/19.13 — complete retained accounting, revoke-mode infallible interface; value pinned in both twins by `abi_gates`) |

### 7.3 Carry-over open items at close

- **G-19-1** — IF=1 non-IRQ reclaim-thread context for the hardware quiesce body; re-adjudicate before any `iommu-program` enablement. **Ruled by Phase-20 R-20-1** (2026-09-12, `R0_6_IOMMU_DESIGN.md` §3.2.1 addendum): dedicated kernel reclaim thread owns the unlocked body — IF=1, non-IRQ, legal bounded-poll context; caller-side drains keep claim + enqueue; revalidation re-observes generation-exactly. Implementation **deferred** to the `iommu-program` phase.
- **G-19-2** — cross-CPU shootdown wiring for frame unmap (ruling 9 defers it). **Disposed by Phase 20.2** — the VSpace half already uses the acknowledged cross-CPU protocol (`unmap_page` → `flush_vspace_invalidations_batched`); TCG `-smp 4` evidence PASS for the shootdown leg, caller leg classified `VALIDATION-ENVIRONMENT-LIMITATION`. The GuestMemory (EPT/NPT) half survives as hardware-gated sub-item **G-19-2b** (INVEPT/ASID machinery does not exist in software).
- **C2-N1** — unregistered-vs-destroyed VSpace deferral class (incl. the `CREATED_VSPACES`-full path), accepted as a documented deferral by review `b029a611`. **Resolved by Phase 20.3** — `VSpaceRegistration` tri-state + destruction-tombstone ring; NeverRegistered retains defers explicitly (no silent conflation).
- **A-18-a** — no production `issue_dma_attachment` call site (post-IR attach path).
- **A-18-c** — `attached_devices` has no production writer.
- **A-18-b** — discharged by 19.18a (register maps for the whole DMA block pinned in the shared ABI twin); listed for completeness.
- The plan's host-gated opens (KVM/multi-AP PI donation, real `vmlaunch`/`vmrun` and INVEPT/ASID flush, AMD-Vi hardware evidence, F-15-2/F-15-12 hardware halves) carry unchanged.

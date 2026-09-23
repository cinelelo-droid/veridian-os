# AUDIT-REPORT-CNODE-1 — the twentieth external adversarial audit cycle

**Lane:** `audit/cnode-1` (audit-cnode-1). Audited tree `d30f3dde` on
`hoplite/parion-f1e092d0`. Read-only on `kernel/src`, `user/`, `init/`,
`bootloader/`, `shared/` — this lane adds this report, the host pins
`kernel/tests/r01a-host/src/r_cnode_audit1.rs`, the README tally row, the
`| audit-cnode-1 |` U-ledger row, and the lane sidecar. Conventions
replicated verbatim from the 39.2/ASSIST/INIT/SHELL/VFS/D3/CAP/LLM/
SCHED/MEM/VIRT/ARCH/BOOT/ULIB/COMP/SYSCALL/IPC/VMM cycles.

**Verdict:** `findings-filed` — **0c/1M/3m/10n** — F-CNODE-1-1..14
plus notes A-CNODE-1-1..5. Audit-cap-1 audited the *doors*; this cycle
audits the *tree itself* — the CNode slot pool + radix walk, the CDT
derivation arena, the Capability value type, the untyped watermark, and
every `space.rs` path that mutates the tree. Host suite gate
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`;
`tools/check-abi-freeze.sh`. TCG-only evidence, never hardware.

## A. Surfaces table

| surface | files | verdict |
|---|---|---|
| CNode radix tree — slot pool discipline, `new(radix, guard, guard_bits)`, insert/remove/get, index arithmetic, guard match, pool exhaustion | `kernel/src/cap/cnode.rs` (whole, 230 LoC, 14 fn) | `findings-filed` — F-CNODE-1-7 (`insert` silent overwrite / OOB-as-`None`), F-CNODE-1-10 (`blocks_count - 1` underflow shape); first-fit/coalesce verified correct, exhaustion is typed `None` on every arm, radix overflow refused by `checked_shl`, index arithmetic can't alias a foreign slot by construction |
| CDT — `create_root`/`derive`/`revoke`/`is_valid_at`, node alloc/free/recycle, generation counters, parent-link removal | `kernel/src/cap/cdt.rs` (whole, 384 LoC, 16 fn) | `findings-filed` — F-CNODE-1-2 (unguarded `init` re-entry → stale-stamp resurrection class), F-CNODE-1-5 (dead `checked_add` else-arm), F-CNODE-1-6 (silent traversal truncation guards), F-CNODE-1-11 (stale `parent`/`first_child` on freed entries); revoke is a correct iterative post-order over the recorded subtree and `is_valid_at` is gen-exact |
| Capability value type — rights masks, badge, object encoding, mint narrowing, `try_from` decoders | `kernel/src/cap/capability.rs` (whole, 657 LoC, 30 fn) | `findings-filed` — F-CNODE-1-8 (IoPort mint lands the verbatim 48-bit badge in `object_ref`, upper dword unmasked vs Interrupt's `INTERRUPT_AUTHORED_MASK` — inert today, all consumers mask <=32 bits); the mint narrowing direction is `self.rights.mask(new_rights)` (intersection, never widens), GRANT required, Authority unconditionally rejected, `created_cap_rights` re-derived per type, `CapRights` domain closed (`private u32` + `from_bits` mask <=0x1F) |
| Untyped retype — alignment/bounds, splitting, watermark discipline, exhaustion | `kernel/src/cap/untyped.rs` (whole, 254 LoC, 14 fn) + `create_root_cspace` foreign-untyped arms | `findings-filed` — F-CNODE-1-3 (failed retype arms leak the consumed watermark and can orphan the allocated registry object), F-CNODE-1-4 (framebuffer `next_power_of_two` claims up to 2x real size + `base` alignment never validated — `phys_base` inherits foreign misalignment); `checked_mul` + `checked_add` on the space check, `size_bits > 30` refused, `count==0` harmless |
| cptr -> slot resolution — guard+radix walk, per-level liveness, depth bound | `kernel/src/cap/space.rs` `:1593-1712` (`cptr_extract`, `cptr_has_remaining_bits`, `lookup_slot_cap`, `lookup_slot_cap_gated`) | `findings-filed` — F-CNODE-1-12 (guard/guard_bits dead-config — every constructor stamps `0,0`, the guard gate is vacuous; terminal non-CNode with trailing bits resolves to the cap anyway — cptrs alias); walk is otherwise total: `checked_add` offsets, `usize::try_from` slots, `cap_names_live_object` + `cap_edge_valid` per level, `MAX_CSPACE_WALK_DEPTH=8` cap, F-20-2 root revalidation under the hold |
| Tree mutations — insert/remove/mint/copy/grant/revoke/move/retype, delegation doors, reclaim + orphan machinery | `kernel/src/cap/space.rs` tree-touching paths (`:1246-1580` funnel + gates, `:1814-1978` bootstrap, `:1986-2765` retype/copy/mint/claim, `:6511-6582` move, `:6609-6850` revoke+sweep+claims, `:6998-7256` deposit, `:8446-9660` destroy/reclaim/orphan, `:9790-10451` teardown) | `findings-filed` — F-CNODE-1-1 (retype products mint as CDT roots, not children of the carving untyped — `CNODE_REVOKE` on an untyped cap is not total over carved authority), F-CNODE-1-9 (move carries no source-liveness gate — inert, next global sweep collects), F-CNODE-1-13 (`note_swept_cap` swallows `unbind_cap`/`anchor_dead.push` results); `insert_cap_slot` funnel verified (occupied + stale-gen + live-gen tripwire + EXECUTE ban + Authority mask + `ensure_root`), every derive gen-gated, copy/mint unwind cascades complete, deposit all-or-nothing, revoke+sweep under ONE guard |
| Hold discipline + unsafe census — CAP_SPACE ordering vs every tree mutation, unsafe blocks in scope | `kernel/src/cap/mod.rs` `:27-144`, `kernel/src/main.rs` `:115` + `:1383`, `kernel/src/cap/ipc_test.rs`, `kernel/src/cap/transfer_policy.rs` | `findings-filed` — F-CNODE-1-14 (`cap::init` and `test_cdt` mutate the global CDT without CAP_SPACE — literal exceptions to the stated invariant, boot-only and feature-gated today); lock order `CAP_SPACE -> CDT -> {CNODE_POOL, vCPU latch, DESTROY_CANDIDATES, PENDING_RECLAIM}` holds everywhere else, revoke+sweep single-guard documented `:6631-6640`, reclaim pass drops CDT before vCPU latches; `unsafe` census: ZERO in the tree files, 9 in `space.rs` (`:1903` BOOT_INFO read on the bootstrap path, `:8224` BOOT_INFO read, `:6422/:6423/:6427/:6461/:6500/:6501/:6508` vCPU pointer ops — none on tree-mutation paths), 0 `unsafe fn`/`unsafe impl` added by this surface |

## B. Surface dispositions

### CNode radix tree — findings-filed

`CNodeMemoryPool` is a static `[Option<Capability>; 65536]` with a
packed `SlotBlock` record table (512 max). `alloc_slots` (`cnode.rs:48`)
is first-fit with exact-fit and split arms; the split arm refuses typed
when `blocks_count >= 512` — pool exhaustion is `None` on every arm,
never a wedge. `CNode::new` (`:137`) refuses `radix_bits >= 64` via
`checked_shl` before touching the pool — the shift-overflow panic class
is closed (regression test `new_rejects_overflowing_radix_bits` pinned
at `:222`). `num_slots` (`:153`) is `1 << radix_bits` — safe because
`new`'s `checked_shl` bound makes `radix_bits <= 63`, and the pool's
65536 ceiling means allocated `radix_bits <= 16` in practice.

`free_slots` (`:94`) clears the exact allocated range
(`slots[start..start+len]`, `len` is the *block's* length, which equals
the `num_slots` the block was split for), then coalesces adjacent free
records — the record array stays sorted by `start`, so adjacency is
contiguity; the merge loop re-checks `j` after each merge so chains
collapse fully. Two findings: the merge bound
`while j < pool.blocks_count - 1` (`:106`) subtracts under a `usize` —
unreachable (`free_slots` only runs after finding a `used` block, so
`blocks_count >= 1`) but panic-shaped in debug if the invariant ever
breaks (F-CNODE-1-10); and `insert` (`:177`) returns the *displaced*
cap on an occupied slot and `None` on out-of-range — an OOB insert
silently drops the offered cap while returning the same `None` a
success-into-empty returns, and an occupied insert silently overwrites
(F-CNODE-1-7). Every current caller pre-checks
(`destination_slot_is_empty`, `insert_cap_slot`'s occupied refusal, the
sweep's `get`-first discipline), so the hazard is API-level latent.

### CDT — findings-filed

`CapDerivationTree` is a 2048-entry arena with a LIFO free list through
`next_sibling` (`cdt.rs:95`). `create_root`/`derive` pop `free_head`;
`alloc_node` (`:281`) refuses typed at the arena ceiling **and logs the
live count** (`[CDT] node arena exhausted used={}/2048` — observable,
never silent). Recycle discipline is the audit's headline conformant
piece: a node on the free list carries its retired/live generation;
alloc bumps `generation` and rewrites the *whole* entry
(`:313-320` — `parent`/`first_child`/`next_sibling` all reset), so a
stale `(node, gen)` stamp can never validate against a recycled id —
`is_valid_at` (`:232`) is `allocated && valid && generation != 0 &&
generation == stored`, gen-exact. `NODE_GEN_RETIRED = u32::MAX`
(`:59`) retires a node permanently: `free_node` on a gen-MAX node
(`:327`) clears it *without* re-listing — the tombstone consumes one
arena slot forever. Every `(cdt_node, cdt_gen)` consumer audited here
routes through `is_valid_at` or the `cap_edge_valid` funnel — the
F-MEM-REV-1-1 incarnation-resurrection class is closed for the CDT
**as long as `init` runs once**.

That qualifier is F-CNODE-1-2: `init` (`:110`) rewrites all entries to
`empty()` (gen=0) and rebuilds the free list unconditionally — a second
call reissues node ids at gen=1 while stale caps still carry
`(node, k)` stamps; when the recycled node re-climbs to k, the dead
derivation validates again. Sole caller today is `cap::init()`
(`main.rs:1383`, Phase 8 boot, pre-interrupt, pre-AP) — latent, but
there is no `debug_assert!(count == 0)` or once-guard on the door.

`revoke` (`:163`) is an iterative post-order DFS over
`to_visit`/`post_order` arrays — children freed before the parent
entry clears. The traversal's `if ... < MAX_CDT_NODES` guards
(`:189`, `:202`) silently drop children past the bound; unreachable
absent corruption (the arena can hold at most 2048 entries and every
push corresponds to a live child link), but a tripped guard orphans a
subtree with no signal (F-CNODE-1-6). `free_node` leaves `parent` and
`first_child` stale on the freed entry (`:333-337`) — inert because
`alloc_node` rewrites the entry wholesale, but the free list leaks
structural residue (F-CNODE-1-11). `remove_from_parent` (`:340`)
walks the sibling chain correctly. The dead `checked_add` else-arm at
`:305-311` can never fire — a free-list node's generation is always
`< u32::MAX` (gen-MAX nodes are retired, never re-listed), so
`checked_add(1)` always succeeds (F-CNODE-1-5).

### Capability value type — findings-filed

`Capability` = `{cap_type, rights(private u32 <= 0x1F), badge,
object_ref, object_gen, cdt_node, cdt_gen}` (`capability.rs:361-380`).
`CapRights` is a closed domain — the field is private, `from_bits`
masks to `READ|WRITE|GRANT|EXECUTE|REVOKE` (`:274-318`), and
`created_cap_rights` (`:318-324`) re-derives each type's creation-time
rights rather than trusting input. `mint` (`:449-503`) enforces the
full narrowing contract: Authority unconditionally rejected, GRANT
required on the source for delegation, `self.rights.mask(new_rights)`
intersects (never widens), `final_badge = 0` unless the type carries a
badge, CDT fields reset to `NONE`/`GEN_NONE` for the stamp at install.
The Interrupt arm masks the authored line encoding through
`INTERRUPT_AUTHORED_MASK`; the IoPort arm instead stores the raw
`badge` in `object_ref` (`with_ioport_authored`/`mint` IoPort arm) —
the badge's upper dword lands unmasked in `object_ref`. Inert today:
both consumers mask <=32 bits (`ioport_ranges_for_root` `:6584` reads
the low dword ranges, `SYS_IOPORT_ENABLE` `mod.rs:2974` masks the port
word), so no current path trusts the upper bits — a latent forge
surface if a future consumer reads them (F-CNODE-1-8).

### Untyped retype — findings-filed

`untyped.retype` (`untyped.rs:161`) refuses `Null`, `size_bits > 30`,
and overflow via `checked_mul` + `checked_add` — the watermark advances
only inside the bounds check (`:183-192`), so exhaustion is typed
`InsufficientMemory`, never a wedge. Two defects at the edges:
`aligned_watermark` aligns the *watermark* to `object_size`, but
`phys_base = base + aligned_watermark` (`:191`) inherits whatever
alignment the untyped's `base` has — and `new_foreign` never validates
base alignment (F-CNODE-1-4's mechanism). And in
`retype_into_slot` (`space.rs:1986-2222`), `untyped.retype` consumes
the watermark *before* the fallible registry-alloc/insert sequence —
an `alloc_*`-table exhaustion or the lone remaining `insert_cap_slot`
failure arm (`ensure_root_cdt_node` → CDT arena exhaustion) returns
`Err` with the carved bytes never rewound (permanent until untyped
teardown — `reset()` is self-test-only per F-CAP-1-9) and, on the
insert-failure arm, the just-allocated registry object orphaned
without a `mark_orphan_work` flag — it waits for an incidentally
triggered sweep (F-CNODE-1-3). The bootstrap foreign untypeds make
F-CNODE-1-4 concrete: the framebuffer arm claims
`next_power_of_two(fb_info.size)` bytes at `fb_info.address`
(`:1958-1963` — up to ~2x the real range), the reserved-MMIO arm
claims 4 KiB at raw `region.start` (`:1908-1913`), and the fallback
hardcodes `0xFEC00000` (`:1937`). Carved IoMem/Frame objects can land
outside the true device span — bounded downstream by the `in_usable`
+ declared-device gates.

### cptr -> slot resolution — findings-filed

`lookup_slot_cap` (`:1635`) is the only production cptr walk. Per
level: guard bits extracted and matched exactly (`:1651-1669`), slot
index extracted and `usize::try_from`'d (`:1672-1688`), `bit_offset`
`checked_add`'d (`:1670`, `:1689`), the resolved cap must pass
`cap_names_live_object` **and** `cap_edge_valid` (`:1701` — a stale
cap resolves exactly as an empty slot, the F-20-2 discipline), and the
walk descends only while the cap is a CNode and bits remain.
`MAX_CSPACE_WALK_DEPTH = 8` bounds the loop; `cptr_extract` refuses
`bit_count > 64`, `end > 64`, and the `bit_count == 64` special case
requires `bit_offset == 0`. `lookup_slot_cap_gated` revalidates the
root handle inside the hold (`:1624-1633`).

The vacuous guard gate is F-CNODE-1-12: every `CNode::new` call site
in the tree stamps `guard = 0, guard_bits = 0` (`create_root_cspace`
bootstrap cnodes, `alloc_cnode` callers, the `test_cnode` seam), so
the `guard != cnode.guard()` check can never reject — and when the
terminal cap is not a CNode, `lookup_slot_cap` returns it even if the
cptr has trailing bits (`:1704`). Two cptrs `x` and `x | (k << used)`
then alias the same slot — no authority consequence (the same cap
resolves) but the seL4 "lookup fails on unconsumed bits" contract is
not held, and a malformed deep cptr silently lands on a shallow slot.

### Tree mutations — findings-filed

The insert funnel `insert_cap_slot` (`:1522-1578`) is verified
load-bearing on every mutating door: occupied refusal, destination
bounds, stale-generation refusal, the live-gen tripwire
(`debug_assert` on the replaced cap), the EXECUTE ban on caps that
shouldn't carry it, the Authority subset mask (Authority caps in slots
are always `<= R|W`), and `ensure_root_cdt_node`/`derive_cdt_node`
stamping under `CDT.lock()` — gen-exact via `is_valid_at`. 31 call
sites; every mint/copy/install path funnels. `derive_cdt_node`
(`:1423`) gates the parent edge generation-exact under the guard.
Copy (`copy_cap_to_cnode_slot` `:2445`) and mint
(`mint_cap_to_cnode_slot` `:2488`) both walk `resolve_dest_cnode`
(CNode + WRITE via `destination_cnode_allows_insert`),
`resolve_source_grantable` (GRANT + live edge + non-Null/non-Authority),
and `delegation_binding_gate` (R0.8 §1.4 OwningRoot confinement), then
unwind cleanly on any failure. `install_claim_slot` (`:2672`) mints
the curated `R|W|G|REVOKE` cap under the anchor's edge
(`insert_derived_cap` `:2653` derives *under the parent* — the one
place the CDT models real derivation) with a full unwind cascade.
`deposit_ipc_caps_leg` (`:6998-7256`) is all-or-nothing: all gates run
pre-commit, the CDT prep happens under one hold, and the commit-time
gen-exact revalidation refuses a recycled edge — the reply leg narrows
delegated caps to `rights & WRITE` (`reply_leg_delivered_cap` `:6952`).

Against that lattice the headline is F-CNODE-1-1: `retype_into_slot`
stamps every carved cap a fresh **CDT root** via
`ensure_root_cdt_node` (`:2220` generic arm, `:2190-2217` covered IoMem
arm). The seL4 derivation edge — untyped-cap -> carved cap — exists
only as `ParentRef::Untyped` bookkeeping on the registry slot
(`:2119-2122`), which pins the untyped's memory while children live
(`has_live_child_with_parent` `:9868`, `reclaim_pins` UntypedChildren
arm) but records no derivation in the tree. Consequence:
`CNODE_REVOKE` on an untyped cap revokes exactly that cap — every
object carved from it keeps live authority, can be delegated further,
and survives the parent's death. Memory-safety is compensated by the
pin; revocation *totality* (axis 3) is not — carved authority is
independent of the grant it was carved under.

`move_cap_between_slots` (`:6511`) reads the source as a flat
root-slot index (the door documents `RDI` as "root CNode slot",
`mod.rs:2201`), refuses Null and Authority explicitly (MOVE doesn't
consult GRANT — the `R0.8 §6` comment at `:6532` owns that choice),
and keeps the moved cap's CDT edge verbatim (`:6567-6570` — the
funnel's invariants ride along). No `cap_names_live_object`/
`cap_edge_valid` check on the source cap — a dead-edge cap relocates
verbatim (F-CNODE-1-9). Inert: the dead stamp can't validate anywhere,
and the next revoke sweep's global `!is_valid_at` scan collects it.

`revoke_cap_in_slot` (`:6609`) is the totality machine and it is
conformant: `target_cptr` is a flat root-slot index, the target edge
is revalidated gen-exact under **one** `CDT.lock()` that then covers
`cdt.revoke` **and** the whole sweep (`:6631-6640` documents why —
freed ids are reissuable, so revoke+sweep must be atomic). The sweep
walks *every* cnode *every* slot and removes every cap whose edge is
now invalid — broader than the revoked subtree: any stale cap anywhere
dies in the same pass (`:6662-6703`). Candidates are bounded at 256
with overflow flagged via `mark_orphan_work` (`:6685-6700` — a
truncated candidate is accounted retained, never silent); the caller's
own root CNode is refused as a reclaim candidate (`:6676-6684`); the
reclaim pass runs *after* the CDT guard drops because lock order is
`CAP_SPACE -> CDT` and `CAP_SPACE -> vCPU latch`, never `CDT ->
latch` (`:6707-6718`); `resolve_swept_claims` closes the
anchor-death/driver-death contract gen-exact (`:6831`). The one wart
is F-CNODE-1-13: `note_swept_cap` swallows `unbind_cap`'s `Err` and
`anchor_dead.push`'s overflow (`:6768`, `:6785`) — under
`> MAX_DEVICE_BINDINGS` pressure a claim loss is silently dropped.

Reclaim/destroy/orphan machinery (`destroy_cspace_with` `:8446`,
`reclaim_pass` `:8573`, `orphan_sweep` `:9600`, `free_untyped_object`
`:9065`, `free_frame_object` `:9123`, `reclaim_pins` `:9388`,
`teardown_rank` `:9854`, `object_referenced*` `:9790`,
`park_preflight` `:9916`): gen-exact throughout, pin-then-free
ordering (untyped pinned while carved children live; PMM free before
slot clear; Foreign provenance routes to `untypeds_pinned`, never the
PMM), `MAX_DESTROY_CANDIDATES = 16384` bound, the orphan sweep is a
budgeted cursor over flat `REGISTRY_SLOTS_TOTAL`, teardown ranks
Vcpu -> Vm -> DmaDomain -> Gmem -> residual -> Untyped.

### Hold discipline + unsafe census — findings-filed

The lock order `CAP_SPACE -> CDT -> {CNODE_POOL, vCPU latch,
DESTROY_CANDIDATES, PENDING_RECLAIM}` holds on every production tree
path — `space.rs` takes `CDT.lock()` at 26 sites, all inside the outer
hold; `CDT` is never taken at top-level while a latch or the pool is
held. The two literal exceptions are F-CNODE-1-14: `cap::init()`
(`cap/mod.rs:27-40`, sole caller `main.rs:1383`, Phase-8 boot before
interrupts/AP startup) and `test_cdt` (`cap/mod.rs:112-144`, feature
`bringup-self-tests`, `main.rs:115`) both mutate the global CDT
without CAP_SPACE. The cdt.rs:11-16 invariant ("every CDT mutation
holds CAP_SPACE") is therefore a boot/tests exception pair, not a
universal law — conformant today, a lie the day a second caller lands.

Unsafe census in scope: `cnode.rs`, `cdt.rs`, `capability.rs`,
`untyped.rs`, `mod.rs`, `transfer_policy.rs` carry **zero** `unsafe`.
`space.rs` carries 9 `unsafe {}` — `:1903` (BOOT_INFO read inside
`create_root_cspace`, the only one on a tree path — a shared-static
read during single-CPU bootstrap), `:8224` (BOOT_INFO read), and
`:6422`, `:6423`, `:6427`, `:6461`, `:6500`, `:6501`, `:6508` (vCPU
pointer ops — VM paths, not tree mutations). No `unsafe fn`, no
`unsafe impl` in scope. `transfer_policy.rs` is the 9-LoC policy twin
(`destination_cnode_allows_insert` = CNode + WRITE — the single place
the dest-cnode rule lives); `ipc_test.rs` is the AtomicU8 fault-point
harness (feature `r01b-runtime-ipc` only).

## Findings

Severity alphabet: `C` critical / `M` major / `m` minor / `n` nit.
Audit lane does not fix — every entry carries anchor + evidence +
suggested disposition.

### F-CNODE-1-1 (major) — retype products mint as CDT roots, not children of the carving untyped cap

**Anchor:** `kernel/src/cap/space.rs:2220` (`insert_cap_slot` →
`ensure_root_cdt_node` `:1409` → `CDT.lock().create_root`); contrast
`insert_derived_cap` `:2653` (the claim path derives under the anchor).
`ParentRef::Untyped` stamp `:2119-2122`; pin consumers
`has_live_child_with_parent` `:9868`, `reclaim_pins` UntypedChildren
`:9473-9485`.

**Evidence:** every object a `SYS_UNTYPED_RETYPE` mints receives a
*root* CDT edge — the derivation untyped-cap -> product is recorded
only as registry bookkeeping, never in the tree. `cdt.revoke` /
`CNODE_REVOKE` on the untyped cap removes its own subtree and leaves
every carved product live, usable, and delegable. The `ParentRef` pin
keeps the physical range memory-safe (the untyped object can't be
freed while children reference it) — but axis-3's "revoke removes ALL
derived authority transitively" fails on the primary resource
delegation channel: the untyped grant's death does not cascade.

**Disposition:** record product edges as `derive(parent_untyped_edge)`
at `retype_into_slot` install time (the `ParentRef` layer can ride the
real derivation chain for pinning). Architect disposes — this is a
semantic divergence from the seL4 cascade model that may be a
deliberate Veridian choice; if so it deserves a named contract line
(the ParentRef comments currently describe the mechanism, not the
weakened revocation contract).

### F-CNODE-1-2 (minor) — `cdt.init` re-entry resurrects stale (node, gen) stamps

**Anchor:** `kernel/src/cap/cdt.rs:110-135` (`init` rewrites all
entries `empty()` + rebuilds the free list, unguarded); sole caller
`cap::init()` `kernel/src/cap/mod.rs:27-40` <- `main.rs:1383`.

**Evidence:** a second `init` reissues node ids at gen=1 while stale
caps carry `(node, k)`; once the recycled node re-climbs to `k`,
`is_valid_at` validates the dead derivation — the F-MEM-REV-1-1
incarnation-resurrection class at the CDT level. Unreachable today
(single boot caller, pre-interrupt), but nothing on the door refuses a
re-run — no `debug_assert!(count == 0)`, no once-flag.

**Disposition:** cheap guard — `debug_assert!(self.count == 0)` or a
`static INITIALIZED` check making re-entry refuse/panic loudly.

### F-CNODE-1-3 (minor) — `retype_into_slot` failure arms leak consumed watermark and can orphan the allocated object

**Anchor:** `kernel/src/cap/space.rs:2095` (`untyped.retype` advances
the watermark before fallible arms), `:2158-2170` (registry `alloc_*`
can fail post-carve), `:2190-2217` + `:2220` (insert-failure arms
return `Err` without rewinding; the covered arm revokes the stamped
edge but keeps the registry object).

**Evidence:** watermark is monotonic (`reset()` is self-test-only,
F-CAP-1-9) — a failed retype silently burns the carved range until
the untyped's teardown. On the insert-failure arm the fresh registry
object is unreferenced — orphan-sweep-collectible but this path never
calls `mark_orphan_work`, so the orphan waits for an incidentally
triggered sweep. Bounded, silent, typed-Err-shaped carve loss. The
trigger is production-adjacent, not theoretical: `MAX_CDT_NODES=2048`
is the kernel's live-cap edge budget and the U5 spawn work already
proved programs die inside `SYS_RETYPE` root-node allocation when the
arena is at the edge (TRACK-U U5 row).

**Disposition:** rewind `untyped.watermark` on the error arms (the
carve is contiguous — `watermark -= total_size` when nothing
installed), or flag `mark_orphan_work()` + document the
consumed-until-teardown contract.

### F-CNODE-1-4 (minor) — foreign untyped bounds inflation + unvalidated base alignment

**Anchor:** `kernel/src/cap/space.rs:1960`
(`size.next_power_of_two().trailing_zeros()`), `:1908-1913`
(`region.start` + `size_bits = 12`), `:1937` (`0xFEC00000` fallback);
`kernel/src/cap/untyped.rs:191` (`phys_base = base +
aligned_watermark`), `:94` (`new_foreign` validates nothing);
`untyped.rs:64` (`AlignmentError` is `#[allow(dead_code)]` — reserved,
never produced).

**Evidence:** the framebuffer untyped claims `next_power_of_two(size)`
bytes — up to nearly 2x the real framebuffer — so carved IoMem/Frame
can extend past the device's true span; `retype` aligns the *watermark*
to the object but never the *base*, so a misaligned foreign `base`
(region.start, fb_info.address) yields misaligned carved objects. The
bounds are caught downstream by `in_usable`/declared-device gates —
the inflation is latent authority, not a live corruption.

**Disposition:** compute `size_bits` from the exact size (or clamp the
claim to `fb_info.size`), validate `base` alignment for the object
class, and produce the reserved `AlignmentError` on violation.

### F-CNODE-1-5 (nit) — dead `checked_add` else-arms in the alloc paths

**Anchor:** `kernel/src/cap/cdt.rs:305-311`; `kernel/src/cap/space.rs`
`alloc_object`/`alloc_dma_domain` twin arms (`:1280s`, `:1376`).

**Evidence:** a free-list node's generation is always `< u32::MAX`
(gen-MAX nodes are retired and never re-listed — `:298` +
`:327`), so `generation.checked_add(1)` can never fail — the else-arm
that retires on overflow is unreachable dead code. Same shape in the
registry alloc paths.

**Disposition:** delete, or keep with a `debug_assert!(false)` /
comment naming it a documented-dead arm (drift witness).

### F-CNODE-1-6 (nit) — `revoke` traversal truncation guards swallow silently

**Anchor:** `kernel/src/cap/cdt.rs:189-192` (`post_order` push under
`< MAX_CDT_NODES`), `:202-205` (`to_visit` push under the same bound).

**Evidence:** the traversal drops a child past the array bound with no
signal — the subtree survives revoked-in-name-only. Unreachable absent
corruption (every pushed child is a live link in a 2048-entry arena),
but the codebase's own discipline elsewhere (`mark_orphan_work` on
candidate truncation, `space.rs:6685-6700`) flags dropped work.

**Disposition:** on a tripped guard, flag orphan work or serial-log —
keep the fail-tolerant traversal, drop the silence.

### F-CNODE-1-7 (nit) — `CNode::insert` silent overwrite / OOB-as-`None`

**Anchor:** `kernel/src/cap/cnode.rs:177-182`.

**Evidence:** occupied slot → the displaced cap returns silently
(callers treat `Some`/`None` as metadata, not a refusal); OOB index →
`None`, indistinguishable from success-into-empty — the offered cap is
dropped on the floor. Every audited caller pre-checks
(`destination_slot_is_empty`, funnel occupied-refusal, sweep
`get`-first), so the hazard is latent at the API edge.

**Disposition:** typed result (`Result<Option<Capability>,
InsertError>` with `Occupied`/`OutOfRange`), or a named
`insert_empty`/`replace` split so callers pick semantics on purpose.

### F-CNODE-1-8 (nit) — IoPort mint stores the raw 48-bit badge in `object_ref`

**Anchor:** `kernel/src/cap/capability.rs` mint IoPort arm
(`:449-503`; `with_ioport_authored` encoding) vs the Interrupt arm's
`INTERRUPT_AUTHORED_MASK`; consumers `space.rs:6584`
(`ioport_ranges_for_root` low-dword masks), `syscall/mod.rs:2974`
(`SYS_IOPORT_ENABLE` masked port word).

**Evidence:** `object_ref = badge` verbatim — the badge's upper dword
survives unmasked in `object_ref`, unlike the masked Interrupt
encoding. Inert today (every consumer masks <=32 bits); a future
consumer reading the upper dword inherits a forgeable field.

**Disposition:** mask the IoPort arm to the encoded dword (parity with
`INTERRUPT_AUTHORED_MASK`), or comment the upper-dword contract.

### F-CNODE-1-9 (nit) — `move_cap_between_slots` relocates dead-edge caps

**Anchor:** `kernel/src/cap/space.rs:6519-6537` (source read: flat
root-slot index, `get` only — no `cap_names_live_object` /
`cap_edge_valid`), `:6567-6571` (verbatim insert, edge rides along).

**Evidence:** a stale cap (dead CDT edge — the sweep backlog window)
moves to the destination carrying its dead identity. Inert: the stamp
can't validate anywhere, and the next `revoke_cap_in_slot` sweep is a
global `!is_valid_at` scan (`:6662-6703`) that finds moved corpses.
Asymmetry vs `resolve_source_grantable` (which gates liveness for
COPY/MINT) and vs the funnel — a moved cap never re-passes
`insert_cap_slot`.

**Disposition:** add the `cap_names_live_object` + `cap_edge_valid`
gate to the source read for symmetry; the move's declared
flat-index/flat-index shape (MOVE source is a root slot, not a walked
cptr — `mod.rs:2201`) can stay.

### F-CNODE-1-10 (nit) — `free_slots` `blocks_count - 1` underflow shape

**Anchor:** `kernel/src/cap/cnode.rs:106` (`while j <
pool.blocks_count - 1`).

**Evidence:** `blocks_count` is a `usize`; the expression underflows
when `blocks_count == 0` — panic in debug, `usize::MAX` loop bound in
release. Unreachable: `free_slots` only enters after a `used`-block
hit, so `blocks_count >= 1` — but the shape is one refactoring away
from a live underflow.

**Disposition:** `j + 1 < pool.blocks_count` or
`blocks_count.saturating_sub(1)` — write the bound overflow-free.

### F-CNODE-1-11 (nit) — `free_node` leaves stale `parent`/`first_child` on the freed entry

**Anchor:** `kernel/src/cap/cdt.rs:325-338`.

**Evidence:** the freed entry keeps its old `parent`/`first_child`
links; `alloc_node` rewrites the whole entry on reuse (`:313-320`), so
the residue is inert — but any future free-list walker or debug dump
reads structural ghosts, and the "freed" shape isn't self-evident.

**Disposition:** clear the link fields in `free_node` (symmetric with
`alloc_node`'s full rewrite), or comment the invariant.

### F-CNODE-1-12 (nit) — guard/guard_bits dead-config + trailing-bits cptr aliasing

**Anchor:** `kernel/src/cap/cnode.rs:137` (`new` takes the pair);
every call site stamps `0, 0` — `create_root_cspace` bootstrap cnodes,
`alloc_cnode` callers, the `test_cnode`/`test_create_cnode` seam
(`space.rs:7402`); walk gate `space.rs:1651-1669`; terminal acceptance
`:1704`.

**Evidence:** with `guard_bits == 0` everywhere the extract yields 0
and `guard != cnode.guard()` can never fire — the guard half of the
seL4 walk contract is vacuous. Compounded by `:1704`: a terminal
non-CNode cap resolves even with cptr bits unconsumed, so
`x | (k << used)` aliases `x`. No authority consequence (the same cap
resolves; dest slots are raw indices); the correctness contract
("lookup fails on malformed/excess bits") is not held.

**Disposition:** either wire real guard plumbing (guard fields on
`SYS_CNODE_CREATE` doors) or refuse trailing bits on a non-CNode
terminal — close the aliasing; document whichever is intended.

### F-CNODE-1-13 (nit) — `note_swept_cap` swallows `unbind_cap` and `anchor_dead.push` results

**Anchor:** `kernel/src/cap/space.rs:6768` (`let _ =
ownership::unbind_cap(...)`), `:6785` (`let _ = anchor_dead.push(...)`).

**Evidence:** an unbind failure or an `anchor_dead` vector overflow
(`MAX_DEVICE_BINDINGS` bound) drops the claim silently — the sibling
`released.push` arm at `:6780` *does* flag `mark_orphan_work` on
overflow, so the asymmetry is visible in the same function. A dropped
`anchor_dead` entry leaves a bound claim alive against a dead anchor
until a later incidental resolution.

**Disposition:** flag `mark_orphan_work()` on both drops (parity with
the `released` arm); the gen-exact binding key already keeps a stale
record from binding a recycled claim.

### F-CNODE-1-14 (nit) — `cap::init`/`test_cdt` mutate the global CDT without CAP_SPACE

**Anchor:** `kernel/src/cap/mod.rs:27-40` (`init` takes `CDT.lock()`
bare), `:112-144` (`test_cdt` mutates the real global tree); callers
`main.rs:1383` (Phase-8 boot) and `:115` (feature
`bringup-self-tests`); stated invariant `cdt.rs:11-16`.

**Evidence:** the two CDT mutations that bypass CAP_SPACE are exactly
the two that must exist (boot init before the space exists; the
feature-gated self-test exercising the tree directly). Both are
unreachable outside their windows — but the cdt.rs invariant comment
reads as universal, and a future caller following it literally would
deadlock or double-lock nowhere and simply be wrong.

**Disposition:** qualify the invariant comment ("every CDT mutation
outside boot init and the gated self-test holds CAP_SPACE") — the
behavior is correct, the contract is overstated.

## C. Coverage matrix

| axis | audited | result |
|---|---|---|
| 1. tree-invariant census (radix bounds, guard match, index aliasing; CDT parent/child symmetry, no orphans/double-free) | cnode.rs whole + cdt.rs whole + walk `:1635-1712` | `findings-filed` — F-CNODE-1-7/-10/-11/-12; the structural invariants (sorted packed block table, index<pool range, post-order revoke, parent-unlink) verified |
| 2. generation/recycle class — every `(node,gen)` revalidated; freed ids can't validate old holders | `is_valid_at` `:232`, `alloc_node` `:281`, `free_node` `:325`, every `cap_edge_valid`/`slot_matches_handle`/`cap_names_live_object` consumer, `derive_cdt_node` `:1423` | `findings-filed` — F-CNODE-1-2 (init re-entry); the recycle class is otherwise closed: gen-exact on every edge check, NODE_GEN_RETIRED tombstoning, registry GEN_RETIRED parallel discipline, dead-else F-CNODE-1-5 |
| 3. revoke totality — all descendants dead transitively; no sibling re-derive revival | `cdt.revoke` `:163`, `revoke_cap_in_slot` `:6609`, sweep `:6662`, `remove_from_parent` `:340`, re-derive door `derive` under `is_valid_at` | `findings-filed` — F-CNODE-1-1 (untyped->product edges are roots: the cascade model is bypassed by design-level bookkeeping) + F-CNODE-1-6 (silent truncation); the CDT's own revoke is total and single-guard-atomic |
| 4. guard/index arithmetic — cptr can't alias across guard mismatch; walk can't exceed extent; occupied insert refuses typed | `cptr_extract` `:1593`, walk `:1651-1709`, `insert_cap_slot` funnel `:1522`, `destination_slot_is_empty` `:1580` | `findings-filed` — F-CNODE-1-12 (vacuous guard + trailing-bits alias); funnel occupied refusal verified, index arithmetic total |
| 5. pool exhaustion — cnode/cdt pool full refuses typed, no panic/half-insert | `alloc_slots` `:48` (`blocks_count >= 512` arm), `alloc_node` `:281` (arena ceiling + logged), `CNode::new` `checked_shl`, registry `alloc_*` | `conformant` — every exhaustion arm returns typed `None`/`Err`; CDT exhaustion logs the live count |
| 6. rights arithmetic — mint narrows only, badge rules, GRANT on copy vs mint | `capability.rs` whole, `mint` `:449`, `created_cap_rights` `:318`, `resolve_source_grantable` `:2241`, `reply_leg_delivered_cap` `:6952` | `findings-filed` — F-CNODE-1-8 (IoPort badge upper dword); narrowing direction, Authority reject, GRANT gate, reply-leg `& WRITE` narrowing all verified |
| 7. unsafe census + hold discipline — CAP_SPACE ordering vs every tree mutation | scope-wide `unsafe` census, `CDT.lock()` sites ×26, `cap::init`/`test_cdt`, lock-order comments `:6631-6718` | `findings-filed` — F-CNODE-1-14 (boot/self-test exceptions); zero unsafe in the tree files, lock order verified on all production paths |

## E. Findings summary

| id | severity | surface | one-line |
|---|---|---|---|
| F-CNODE-1-1 | major | space.rs `:2220`/`:1409`/`insert_derived_cap :2653` | retype products mint as CDT roots — untyped-cap revoke doesn't cascade to carved authority |
| F-CNODE-1-2 | minor | cdt.rs `:110` + cap/mod.rs `:27` | unguarded `init` re-entry -> stale-stamp resurrection class (latent, single boot caller) |
| F-CNODE-1-3 | minor | space.rs `:2095`/`:2190`/`:2220` | failed retype leaks consumed watermark + can orphan the registry object, unflagged |
| F-CNODE-1-4 | minor | space.rs `:1960`/`:1908` + untyped.rs `:191`/`:94` | foreign untyped bounds inflation (`next_power_of_two`) + base alignment never validated |
| F-CNODE-1-5 | nit | cdt.rs `:305-311` + space.rs alloc twins | dead `checked_add` else-arms (gen-MAX nodes never re-listed) |
| F-CNODE-1-6 | nit | cdt.rs `:189`/`:202` | revoke traversal truncation guards swallow silently |
| F-CNODE-1-7 | nit | cnode.rs `:177` | `insert` silent overwrite + OOB-as-`None` drops the offered cap |
| F-CNODE-1-8 | nit | capability.rs mint IoPort arm | `object_ref = badge` verbatim — upper dword unmasked vs Interrupt |
| F-CNODE-1-9 | nit | space.rs `:6519-6537` | move relocates dead-edge caps (inert; next global sweep collects) |
| F-CNODE-1-10 | nit | cnode.rs `:106` | `blocks_count - 1` underflow shape (unreachable) |
| F-CNODE-1-11 | nit | cdt.rs `:325-338` | `free_node` leaves stale `parent`/`first_child` residue |
| F-CNODE-1-12 | nit | cnode.rs `:137` + space.rs `:1651`/`:1704` | guard fields dead-config (all `0,0`) + trailing-bits cptr aliasing |
| F-CNODE-1-13 | nit | space.rs `:6768`/`:6785` | `note_swept_cap` swallows `unbind_cap`/`anchor_dead.push` results |
| F-CNODE-1-14 | nit | cap/mod.rs `:27`/`:112` + cdt.rs `:11` | `cap::init`/`test_cdt` mutate the CDT without CAP_SPACE — overstated invariant |

**Notes (A-CNODE-1-\*)** — recorded, not filed:

- **A-CNODE-1-1** — `NODE_GEN_RETIRED = u32::MAX` doubles as a
  reachable *live* generation (`alloc_node`'s `checked_add` mints it
  for the gen-MAX-1 -> MAX transition). The sentinel is disambiguated
  by `allocated`, so the overload is sound — worth one comment.
- **A-CNODE-1-2** — MOVE and REVOKE take *flat root-slot indices*, not
  walked cptrs (`move_cap_between_slots` `:6514`, `revoke_cap_in_slot`
  `:6614`; door comments `mod.rs:2201`). Nested-cnoded caps can't be
  moved/revoked by these doors — a declared scope boundary, but a real
  asymmetry vs COPY/MINT's full cptr walk.
- **A-CNODE-1-3** — the revoke sweep is a *global* `!is_valid_at` scan
  over every cnode slot (`:6662-6703`), broader than the revoked
  subtree — it doubles as the system's stale-cap GC and is
  load-bearing for totality.
- **A-CNODE-1-4** — `free_node`'s unlinked tombstone slots accumulate
  permanently (gen-MAX nodes are never re-listed): the 2048-arena
  monotonically shrinks under churn — a design bound, not a leak.
- **A-CNODE-1-5** — `untyped.reset()` + `cdt.depth()` have self-test-
  only callers; `create_root_cspace` `unsafe { BOOT_INFO }` `:1903` is
  a shared-static read during single-CPU bootstrap (the only unsafe on
  a tree path).

## F. Context register

- Base: `hoplite/parion-f1e092d0` @ `d30f3dde` (tip at lane cut).
- Convention chain: audit-cap-1 covered the *doors* (the 31-site
  `insert_cap_slot` funnel, mint/copy/deposit gates); this cycle is the
  *internals* — the first dedicated pass over `cnode.rs`, `cdt.rs`,
  `capability.rs`, `untyped.rs`, and the tree-mutating half of
  `space.rs`. cap-r1-corr already discharged F-CAP-1-1/-2/-11/-12;
  this lane confirms the funnel's post-fix shape holds
  (`install_claim_slot`'s curated `RWG|REVOKE` at `:2672-2765` corrects
  the pre-corr "full rights" claim — carried at the landed shape).
- Recount (mechanical, `kernel/src` whole): 248 files / 144,763 LoC /
  559 unsafe lines / 133 `asm!` lines — byte-identical to the
  post-ipc-r1-corr merged truth; my lane cut lands on `ai/g16-weights`
  merge (`d30f3dde`), which touched userland only.
- The 19th cycle (`audit-tcb-1`) is in flight in a sibling lane; the
  README tally counts reports on disk — `findings-filed 19 · clean 0`
  in this tree with this lane's `| 20 |` cycle row; the sibling merge
  takes the tally to 20.

## G. Gaps

- `space.rs` was audited on the tree-touching paths per the lane card —
  the sched/VM/door arms were read to context depth, not censused.
- No hostile-sequence fuzzing of cptr walks (guard=0 everywhere makes
  the guard gate untestable today — F-CNODE-1-12).
- The `destruct`-mode claim paths (`bind_virtio` rollback,
  `install_claim_slot` unwind) were read, not fault-injected; the
  `ipc_test` fault-point harness is the project's intended coverage.
- Physical-hardware behavior (MMIO carve semantics on real devices) is
  outside TCG evidence by project rule — the foreign-untyped findings
  are argued from code, never hardware.

## H. Recommendations

1. Record retype derivation in the CDT — derive product edges under
   the carving untyped cap's edge so `CNODE_REVOKE` cascades
   (F-CNODE-1-1). If the flat-root shape is deliberate, name the
   weakened contract where `ParentRef` is described.
2. Guard `cdt.init` against re-entry (`debug_assert!(count == 0)` or a
   once-flag) — F-CNODE-1-2.
3. Rewind `untyped.watermark` on the `retype_into_slot` error arms and
   flag `mark_orphan_work()` for the orphaned registry object —
   F-CNODE-1-3.
4. Size the framebuffer untyped from `fb_info.size` exactly and
   validate foreign `base` alignment (produce `AlignmentError`) —
   F-CNODE-1-4.
5. Type `CNode::insert`'s result (or split `insert_empty`/`replace`)
   and write `free_slots`' merge bound overflow-free — F-CNODE-1-7 /
   F-CNODE-1-10.
6. Delete or mark the dead `checked_add` else-arms, and poison (not
   swallow) a tripped revoke-traversal bound — F-CNODE-1-5 / -6.
7. Mask the IoPort mint's `object_ref` dword (parity with
   `INTERRUPT_AUTHORED_MASK`) — F-CNODE-1-8.
8. Gate `move_cap_between_slots`' source read on
   `cap_names_live_object` + `cap_edge_valid` for symmetry — F-CNODE-1-9.
9. Either wire real guard plumbing or refuse trailing bits on a
   non-CNode terminal — F-CNODE-1-12.
10. Flag `mark_orphan_work()` on `note_swept_cap`'s dropped claim arms
    and qualify the cdt.rs:11-16 lock-invariant comment for the boot/
    self-test exceptions — F-CNODE-1-13 / -14.

## I. Verdict command summary

    cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
    tools/check-abi-freeze.sh

Results recorded verbatim in `kernel/logs/solo-integration/audit-cnode-1.cmd.txt`.
TCG-only evidence; never claim hardware.

# ADVERSARIAL SECURITY AUDIT — VeridianOS kernel

**Auditor:** external, read-only
**Repository:** VeridianOS, branch `hoplite/parion-f1e092d0`
**Commit audited:** `8dc806be1463e572c3753ef5773f327720b019f7` (`phase18 18.7 (verdict)`)
**Date:** 2026-09-10
**Scope:** `kernel/src/cap/`, `kernel/src/dma_domain.rs`, `kernel/src/platform/broker/`,
`kernel/src/vm.rs`, `kernel/src/syscall/`, `kernel/src/mm/pmm.rs`,
`kernel/tests/r01a-host/`. Contracts read: `docs/ring0/R0_6_IOMMU_DESIGN.md`
(RATIFIED-AMENDED, incl. §6.4.1/A-18-1), `docs/ring0/decisions/ADR-0001-CPTR-IDENTITY-AND-SLOT-REUSE.md`,
`PLAN-PHASE18.md` §18.7.
**Method:** static call-path tracing. Every finding below was traced from a
user-reachable syscall entry to the mutation that breaks the invariant.

Excluded by the engagement brief and **not** reported: `iommu`/`iommu-program`
feature-gated unimplemented paths and their `UnsupportedBackend` refusals; the
documented host-gated opens; advisories A-18-a/b/c; `unexpected_cfgs`;
missing docs; QEMU/TCG-only smoke coverage.

---

## Findings

Numbered in the order I found them, grouped by audit target: F-1..F-8 are the
depth pass on targets 1-4 and 8, F-9..F-11 are target 7, F-12 is target 9,
F-13/F-16/F-17 are target 6, F-14/F-15 are target 5. **The severity ranking the brief asks for is the table in the
Summary at the end of this document.**

### F-1 — CRITICAL — `destroy_cspace` leaves revoked caps in foreign CSpaces; CDT node-id reuse resurrects them into reallocated registry slots

**Files:** `kernel/src/cap/space.rs:2956-2970`, `:3200-3223`, `kernel/src/cap/cdt.rs:228-256`,
`kernel/src/cap/capability.rs:227-240`, `kernel/src/syscall/mod.rs:1103`

**Invariant broken.** R0.6 §2.3: *"Revocation of the source cap … revokes every
child `DmaDomain` cap via the CDT subtree; no orphan `DmaDomain` cap can outlive
its source."* R0.5 §9.8.5 makes CDT revalidation at every op the enforcement
mechanism. ADR-0001 option C: *"Future internal structures that retain an
identity across unlock/reuse must use an index-plus-generation reference."*
R0.6 §2.2 is explicit: *"the kernel object is referenced by `object_ref` **and a
generation counter**"*.

**Evidence.**

1. `Capability` has **no generation field** — `cap_type`, `rights`, `badge`,
   `object_ref`, `cdt_node` only (`capability.rs:227-240`). `object_ref` is the
   1-based registry index and is the *sole* object identity
   (`space.rs:256-278`). `rg -n 'generation' kernel/src/cap/` returns nothing.
   The generation counter mandated by §2.2 and ADR-0001-C was never implemented.

2. `revoke_cap_in_slot` (`space.rs:2292-2343`) is correct: it holds one `CDT`
   guard across `revoke` **and** a registry-wide sweep that deletes every slot
   whose `cdt_node` is no longer valid (`:2325-2339`). Its own comment
   (`:2314-2320`) states exactly why the sweep must be atomic with the revoke:
   *"revoke frees node ids onto the CDT free list immediately, so a lock gap
   here would let a concurrent `derive()` reallocate a just-freed id and make a
   stale capability's `is_valid()` true again."*

3. `destroy_cspace` phase 2b (`space.rs:2956-2970`) revokes the CDT node of
   every cap **in the destroyed tree** and clears those slots — and then
   **never sweeps**. Descendant caps living in *other* CSpaces keep sitting in
   their slots with a `cdt_node` that has just been freed onto the CDT free
   list. This is deliberate: `object_referenced_valid`'s doc comment at
   `:3200-3202` says *"Foreign revoked-but-unswept slots must not defer a
   rank-ordered free."* The design relies on the resolve-time `is_valid()`
   check instead of the sweep — but that check is defeated by node-id reuse.

4. CDT node ids are reused **LIFO and immediately**: `free_node` pushes the
   freed id onto `free_head` (`cdt.rs:249-256`); `alloc_node` pops `free_head`
   and sets `allocated = true` (`cdt.rs:228-247`); `create_root`/`derive` then
   set `valid = true` (`cdt.rs:95-122`). `is_valid(node)` is
   `allocated && valid` (`cdt.rs:193-199`) — nothing distinguishes generations
   of the same id.

5. Consequence: the moment any subsequent capability insert, copy, mint or IPC
   grant reallocates node id `X`, every stale foreign cap still holding
   `cdt_node == X` passes `is_valid` again, and its `object_ref` is resolved
   against whatever object now occupies that registry slot. `alloc_object` is
   first-fit (`space.rs:256-264`), so the slot freed during the teardown is the
   one the next `dma_domain_create` receives.

**Exploitation sketch (unprivileged, no race required).**

Component **A** holds a DMA-creation authority (a `Vm` cap, or a tagged
`VirtioDevice` grant — `space.rs:1194-1218`). Component **B** is untrusted and
holds no DMA authority at all.

1. A: `SYS_DMA_DOMAIN_CREATE` → domain object id `D` (say `D == 1`), cap with
   `R|W|G|V` (`space.rs:1239-1250`; rights are `DMA_DOMAIN_FAMILY` per
   `capability.rs:48-49`).
2. A: `SYS_SEND` to B with the `DmaDomain` cap as an extra cap. `GRANT` is
   present, so `resolve_ipc_send_caps` accepts it (`space.rs:565-567`) and
   `deposit_ipc_caps_transactional` deposits a CDT **child** node `X` into B's
   root CNode (`space.rs:2433-2473`). B now legitimately holds a delegated cap.
3. A: `SYS_DMA_DOMAIN_QUIESCE` on `D`. With no attached devices this succeeds
   and sets `Quiesced` (`space.rs:1478-1483`), satisfying the teardown
   preflight.
4. A: `SYS_PROCESS_EXIT` (`syscall/mod.rs:1044-1106`) → `destroy_cspace(A_root)`.
   - Preflight `dma_domain_teardown_preflight` passes (`Quiesced`, `:3563-3566`).
   - Phase 2b revokes A's cap's node; the cascade frees B's node `X`
     (`cdt.rs:125-190`). **B's slot is not touched.**
   - Rank 3: `object_referenced_valid(DmaDomain, D)` is now `false` (B's cap
     has an invalid node), so `free_dma_domain` frees the object and sets
     `dma_domains[D-1] = None` (`space.rs:3062-3067`, `:3535`).
5. B: performs any capability operation of its own that allocates a CDT node —
   `SYS_CNODE_COPY` on one of its own caps is enough
   (`copy_cap_to_cnode_slot` → `derive_cdt_node` → `alloc_node`). The number of
   copies needed is small and predictable: `revoke` frees its post-order list
   in reverse (`cdt.rs:174-189`), so children are pushed onto `free_head`
   before their parent, and `free_head` is LIFO — `X` sits at depth 2 in the
   free list immediately after step 4. Two copies land it. Node `X` is now
   `allocated && valid` again.
6. Any component (typically the privileged VMM) calls `SYS_DMA_DOMAIN_CREATE`.
   First-fit hands it registry slot `D-1`, i.e. object id `D` — a **new**
   domain, with a fresh `MemoryDomainId`/`broker_token`, owned by the VMM.
7. B: `SYS_DMA_MAP(domain_cptr = its stale cap, frame_cptr = its own frame, …)`.
   `lookup_dma_domain_cap` (`space.rs:1255-1274`) checks type (`DmaDomain` ✓),
   `WRITE` (✓, B's cap carries the full `R|W|G|V` mask), and
   `is_valid(cdt_node = X)` (✓ again after step 5). It resolves `object_ref = D`
   to the VMM's brand-new domain.

B now holds full `R|W|G|V` on a DMA domain it was never granted: it can insert
its own IOVA→Frame mappings into the VMM's domain, `SYS_DMA_UNMAP` the VMM's
mappings out from under it, `SYS_DMA_DOMAIN_QUIESCE` it, and read its fault log
via `SYS_DMA_DOMAIN_GETFAULT`. Because a `DmaDomain` cap resolved this way also
satisfies `object_referenced_valid`, it additionally pins the VMM's domain
against a legitimate later teardown.

The same construction applies verbatim to `Vm`, `Vcpu` and `GuestMemory` caps —
`require_valid_cdt` (`space.rs:1055-1060`) is the identical check, used at
`:1084, 1910, 1987, 2028, 2036, 2066, 2089, 2124, 2144, 2165, 2201`.

**Why the severity is critical rather than merely high.** It is a
capability-forgery primitive reachable from an unprivileged component with no
race and no hardware. It is *not* limited to the R0.6 surface. On this phase the
practical ceiling is software domain-state manipulation and denial of the
victim's teardown, because production `dma_domain_attach_device` short-circuits
to `UnsupportedBackend` (`space.rs:1636-1642`), so no real device is programmed
against the forged domain. The moment the `iommu-program` path lands, the same
primitive becomes device-visible DMA into another component's memory.

**Fix direction.** Either (a) make `destroy_cspace` phase 2b perform the same
registry-wide sweep as `revoke_cap_in_slot:2325-2339`, under the same single
`CDT` guard; or (b) implement the §2.2 / ADR-0001-C generation counter so
`object_ref` alone is never authoritative, and stamp both the `Capability` and
the CDT entry. (a) is the minimal change and closes the reachable path; (b) is
what the ratified contract actually asks for. Note that (a) alone still leaves
node-id reuse as a latent hazard for any future retained reference.

---

### F-2 — CRITICAL — `destroy_cspace` returns an Untyped's whole physical range to the PMM without accounting for frames retyped out of it that survive the call; leads to physical-page double-free and to freeing pages that are still DMA-mapped

**Files:** `kernel/src/cap/space.rs:2972-3001` (rank-0 untyped free), `:3106-3146`
(frame free + `covered` test), `kernel/src/cap/untyped.rs:117-156`,
`kernel/src/mm/pmm.rs:537-564`

**Invariant broken.** `destroy_cspace`'s own contract (`space.rs:2854-2860`):
*"each freed untyped's whole range (retyped children live inside it and are
NEVER freed separately — no double reclaim), plus frames not covered by a freed
untyped range."* R0.6 §2.5: *"The kernel holds an internal reference to each
mapped `Frame` … so the `Frame` cannot be reclaimed while it is mapped."*

**Evidence.**

1. A retyped `Frame`'s `phys_base` is `untyped.base + aligned_watermark`, i.e.
   strictly inside the untyped's range (`untyped.rs:139-148`,
   `space.rs:877-886`). Nothing records the parent-untyped link: `UntypedMemory`
   holds only `base`, `size_bits`, `watermark` (`untyped.rs:16-24`) and there is
   no child list anywhere. The kernel therefore *cannot* know which frames came
   from which untyped.
2. Rank 0 frees an unreferenced Untyped and returns its **entire** range to the
   PMM (`space.rs:2984-3000`), gated only by
   `object_referenced(Untyped, obj_id)`. It never consults the frames carved out
   of it — neither their reference status nor their `dma_ref_count`.
3. The only compensating check is `covered` (`space.rs:3130-3135`), which tests
   the frame's phys against `untyped_ranges` — a `heapless::Vec` **local to this
   one `destroy_cspace` call** (`space.rs:2942`). A frame whose parent untyped
   was freed by an *earlier, different* `destroy_cspace` call therefore reads
   `covered == false` and is freed to the PMM a second time (`:3138-3144`).
4. `PMM::free` has **no double-free detection** (`pmm.rs:537-564`): it coalesces
   with the buddy and unconditionally `push_free`s, and inflates `free_frames`
   (`:563`).

**Variant A — physical double-free (no DMA needed).**

1. Component **A** (Minimal root profile: self CNode + one bootstrap Untyped
   with `CapRights::ALL` — `space.rs:637-660`) calls `SYS_RETYPE` to carve a 4 KiB
   `Frame` `F` out of its untyped `UT_A`. `SYS_RETYPE` needs only `WRITE` on the
   untyped and mints the frame cap with `CapRights::ALL`
   (`syscall/mod.rs` `SYS_RETYPE` arm; `space.rs:877-886`).
2. A `SYS_SEND`s the frame cap to component **B**. The cross-CSpace frame rule is
   satisfied because the cap carries `REVOKE` (`space.rs:2386-2393`).
3. A calls `SYS_PROCESS_EXIT`. In `destroy_cspace(A_root)`:
   rank 0 frees `UT_A` and calls `PMM.free(UT_A.base, size_bits-12)` — the whole
   range, including `F`'s page. Rank 5 reaches `F`, finds
   `object_referenced(Frame, F) == true` (B holds a cap) and `continue`s
   (`:3107-3109`), so the `FrameObject` survives.
4. Later B calls `SYS_PROCESS_EXIT`. `destroy_cspace(B_root)`: `F` is a
   candidate, `object_referenced` is now false, `dma_ref_count == 0`, and
   `untyped_ranges` for *this* call does not contain `UT_A`'s range → `covered
   == false` → `PMM.free(F.phys_base, 0)` (`:3138-3144`).

`F`'s page is now on the order-0 free list **and** inside an already-free
higher-order block. The next two allocations can hand the same physical page to
two different owners. Ordering is fully attacker-controlled (untyped owner exits
first). This is a memory-safety break in the PMM reachable from two cooperating
unprivileged components using only documented syscalls.

**Variant B — pages returned to the PMM while still DMA-mapped (defeats the
`dma_ref_count` gate; this is audit target 8).**

The `dma_ref_count` gate at `space.rs:3115-3122` protects the *`FrameObject`
registry entry*, not the *physical pages*, because the pages can already have
left via the rank-0 untyped free.

1. Component **A** holds a DMA-creation authority. It retypes `F` from `UT_A`,
   `SYS_DMA_DOMAIN_CREATE`s domain `D`, and `SYS_DMA_MAP`s `F` into `D`
   (`dma_ref_count` → 1, `space.rs:1384-1388`).
2. A grants the `D` cap to **B** over IPC (`GRANT` is in `DMA_DOMAIN_FAMILY`).
3. A calls `SYS_PROCESS_EXIT`:
   - `dma_domain_teardown_preflight` **skips** `D` entirely because
     `object_referenced_valid_outside_tree` is true (`:3557-3559`). **No
     quiesce is required on this path** — the §3.2 gate is bypassed by
     delegation, by design.
   - Rank 0: `UT_A` unreferenced → whole range, including `F`'s page, returned
     to the PMM.
   - Rank 3: `D` is referenced-valid → not freed (`:3063-3065`).
   - Rank 5: `F.dma_ref_count == 1` → `continue`; the mapping record survives.
4. `D` is still live in B's CSpace with a mapping `iova → F.phys_base`, and
   `F.phys_base` is now in the PMM's free list. The next allocator consumer
   (another component's untyped, a page table, a kernel object) receives those
   pages.

On the current default profile the hardware second-level tables are never
programmed, so today this is a software-state inconsistency plus a latent
double-free (variant A's shape). On an `iommu-program` build the same sequence
leaves live IOVA→HPA translations pointing at reallocated memory — the exact
UAF that §2.5's "cannot be reclaimed while it is mapped" clause exists to
prevent. I am reporting it now because the reclaim decision is made entirely in
non-feature-gated code, so enabling the backend does not change the bug, only
its blast radius.

**Fix direction.** Record the parent-untyped relationship on retype (a
`parent_untyped: u64` on `FrameObject`, or a child list on `UntypedMemory`) and
(i) refuse the rank-0 untyped free while any frame carved from it is still
referenced or has `dma_ref_count > 0`, and (ii) make the `covered` test consult
that recorded parentage instead of a per-call range list. The `PMM::free`
double-free is worth defending independently (a per-frame allocated bitmap,
debug-checked at minimum), since it is the last line of defence for every
reclaim path in the kernel, not just this one.

---

### F-3 — HIGH — `SYS_CNODE_REVOKE` on a `DmaDomain` cap never runs the §3.2 quiescence gate or the teardown pass: the domain object is orphaned unreachable, permanently occupying one of 16 registry slots and pinning its frames forever

**Files:** `kernel/src/cap/space.rs:2292-2343`, `:2753-2757`, `:3478-3538`,
`kernel/src/dma_domain.rs:21`

**Invariant broken.** R0.6 §2.6: *"There is **no `SYS_DMA_DOMAIN_DESTROY`**.
Object destruction follows the ratified R0.5 no-destroy-verb rule: a
`CNode::revoke` on the `DmaDomain` cap revokes its CDT subtree and the existing
§9-composed teardown pass reclaims the object."* §3.2 / A16-D-7 / R-16-1:
*"Destroy preflight is refuse-with-zero-mutation. The teardown pass (triggered
by `CNode::revoke` on the last valid `DmaDomain` cap) checks the domain state …
If the state is not `Quiesced` … the pass returns `Err("DmaDomain not
quiesced")` and leaves the object unchanged … The caller must call
`DmaDomain::quiesce` first and then retry the revocation."*

**Evidence.** `revoke_cap_in_slot` (`space.rs:2292-2343`) does exactly three
things: read the target's `cdt_node`, `cdt.revoke(cdt_node)`, and sweep every
CNode slot whose node became invalid. It contains **no** call to
`dma_domain_teardown_preflight`, no lifecycle inspection, no
`free_dma_domain`, and no object-free pass of any kind. `free_dma_domain`
(`:3483`) and `dma_domain_teardown_preflight` (`:3545`) have exactly one caller
each — `destroy_cspace` (`:2949`, `:3066`). So the "teardown pass triggered by
`CNode::revoke`" that §2.6 and §3.2 describe **does not exist**; the only
trigger is whole-CSpace destruction.

**Exploitation sketch.** A component holding a DMA-creation authority:

1. `SYS_DMA_DOMAIN_CREATE` → domain `D`; `SYS_DMA_MAP` frames into it
   (`dma_ref_count` incremented per mapping, `:1384-1388`).
2. `SYS_CNODE_REVOKE` on the `DmaDomain` cap while `D` is `Active` (**not**
   quiesced). The revoke succeeds unconditionally. Every cap to `D` is swept out
   of every CNode by `:2325-2339`.
3. `D` is now unreachable — no cap anywhere names it — and no code path can ever
   free it: `destroy_cspace` only frees objects that appear as *candidates*,
   and candidates are collected from caps present in the CSpace tree
   (`:2897-2915`). An object with zero caps is never a candidate.

Net effect per iteration: one of only `MAX_DMA_DOMAINS = 16`
(`dma_domain.rs:21`) registry slots is permanently consumed, one
`MemoryDomainId` is permanently consumed, and every frame it mapped keeps
`dma_ref_count > 0` forever, so `destroy_cspace` will `continue` past those
frames on every future teardown (`:3115-3122`) — their `FrameObject`s are
unreclaimable. Sixteen syscall pairs from one unprivileged component
permanently disable `SYS_DMA_DOMAIN_CREATE` for the entire system, including
for the privileged VMM, and permanently strand physical frames.

This is simultaneously a straight contract violation (the §3.2
refuse-with-zero-mutation gate is meant to make step 2 *fail*) and a
system-wide fail-open denial of service. The A-16-5 teardown-eligibility clause
that the 18.7 verdict certifies as landed is only enforced on the
`destroy_cspace` path, not on the revoke path the ratified text names as the
trigger.

**Fix direction.** `revoke_cap_in_slot` must, before mutating anything, detect
that the revoke would drop the last valid cap on a CDT-scoped object and run
the same preflight/free ranking `destroy_cspace` runs — refusing with zero
mutation when a `DmaDomain` in scope is not teardown-eligible. Alternatively,
add a reclaim sweep over `dma_domains`/`vms`/`vcpus`/`gmems` for objects with no
remaining valid cap; that also repairs the orphan objects F-4 creates.

---

### F-4 — MEDIUM — `dma_domain_create` does not roll back the allocated domain object when CDT derivation fails, permanently orphaning a registry slot

**Files:** `kernel/src/cap/space.rs:1239-1250`; contrast `vm_create` at `:1174-1185`

**Evidence.**

```rust
let domain_id = self.alloc_dma_domain()?;                      // space.rs:1239  — mutation
let cdt_node = Self::derive_cdt_node(authority_cap.cdt_node)
    .map_err(|_| DmaDomainError::CapSpace("failed to derive CDT node"))?;  // :1240-1241 — can fail
```

On the `?` at `:1241` the function returns while `dma_domains[domain_id-1]`
stays `Some(...)`. No cap ever references it, so — exactly as in F-3 — it can
never become a `destroy_cspace` candidate and is unreclaimable. `vm_create`
handles the identical hazard correctly, rolling back both registry entries and
releasing the authority claim (`:1174-1185`); `dma_domain_create` has no
equivalent.

`derive_cdt_node` fails when the CDT free list is empty (`cdt.rs:228-232`,
`MAX_CDT_NODES = 2048`). CDT exhaustion is unprivileged-reachable: every
`copy_cap_to_cnode_slot` / `mint_cap_to_cnode_slot` / IPC cap grant consumes a
node, and a component can retype additional CNodes (`space.rs:597-605`, up to
`2^12` slots each) to have somewhere to put the copies.

**Exploitation sketch.** One component: (1) retype CNodes and fill them with
cap copies until `CDT.available() == 0`; (2) call `SYS_DMA_DOMAIN_CREATE`
sixteen times. Each call passes the authority and destination checks, allocates
a domain object and a `MemoryDomainId`, then fails at `:1241` and returns
`SYS_ERR_DMA_DENIED`. After 16 calls `alloc_dma_domain` returns
`RegistryFull` forever (`:340-348`). Same end state as F-3 — permanent
system-wide loss of the DMA-domain surface — but reachable without even holding
a `DmaDomain` cap long enough to revoke it, and it also leaks 16
`MemoryDomainId`s.

Severity is medium rather than high only because F-3 already yields the same
denial with fewer steps; if F-3 is fixed, this path must be fixed too or the
denial survives. (The 16 leaked `MemoryDomainId`s are not themselves a problem —
that allocator is a non-wrapping `u64` counter; see verified non-issues.)

**Fix direction.** Mirror `vm_create`: derive the CDT node and validate the
destination *before* `alloc_dma_domain`, or wrap the tail in the same
rollback closure and clear `dma_domains[domain_id-1]` (and release the
`MemoryDomainId`) on any error.

---

### F-5 — MEDIUM — Object-creation syscalls mint the new cap with the full rights mask regardless of the creating authority's rights (`GRANT` amplification)

**Files:** `kernel/src/cap/space.rs:1242-1246` (`DmaDomain`), `:1166` (`Vm`),
`:853-896` (`SYS_RETYPE`), `kernel/src/cap/capability.rs:277-314` (`mint`, for contrast)

**Evidence.** `lookup_dma_creation_authority` requires only `WRITE` on the
authority cap (`:1203`), and `dma_domain_create` then constructs the child cap
with the complete `CapRights::DMA_DOMAIN_FAMILY = R|W|G|V`
(`:1242-1246`, `capability.rs:48-49`) — the authority's rights are never used
as a mask. `vm_create` does the same with `CapRights::VM_FAMILY` (`:1166`), and
`retype_into_slot` mints every new object cap with `CapRights::ALL`
(`:853-896`) off a `WRITE`-only Untyped cap.

`Capability::mint` is the counter-example that shows the intended discipline:
it refuses without `GRANT` and masks the child's rights with the parent's
(`capability.rs:277-314`). §1.4 likewise gates `SYS_VM_DERIVE_GMEM` on `GRANT`
on the `Vm` cap, so the contract clearly treats `GRANT` as the delegation bit.

**Failure sketch.** A supervisor delegates a `Vm` cap to a component with
`WRITE` but deliberately **without** `GRANT`, intending "you may drive this VM
but you may not sub-delegate it". That component calls
`SYS_DMA_DOMAIN_CREATE`, receives a `DmaDomain` cap carrying `GRANT`, and
`SYS_SEND`s it to a third party. The DMA authority the supervisor withheld from
delegation has been re-delegated one level down. The same shape applies to
`SYS_RETYPE`: a `WRITE`-only Untyped yields `Frame` caps with `GRANT|REVOKE`,
which is precisely what makes F-2 variant A's cross-CSpace frame transfer
possible.

I am flagging this as medium, not high: it is consistent across every creation
path in the kernel and so reads as an intentional (if undocumented) choice
rather than an oversight, and the immediate authority the child cap confers is
over a *newly created* object. The escalation is over delegability, not over the
object itself.

**Fix direction.** Mask new-object rights with the creating authority's rights,
at minimum for `GRANT`, and state the rule in §2.4 next to the `EXECUTE`
prohibition.

---

### F-6 — LOW — `SYS_DMA_MAP` argument order in the kernel ABI header contradicts the dispatcher

**Files:** `kernel/src/syscall/abi.rs:110` vs `kernel/src/syscall/mod.rs:4449-4468`

`abi.rs:110` documents `DmaDomain::map(domain, iova, frame_cptr, len, perms)`
(matching R0.6 §2.6 line 217, `SYS_DMA_MAP (domain, iova, frame_cap, len,
perms)`). The dispatcher reads **RDI = domain_cptr, RSI = frame_cptr, RDX =
iova, R10 = len, R8 = perms** (`mod.rs:4450-4451, 4461-4468`) — `frame_cptr`
and `iova` are transposed relative to both the header and the design doc.

A caller written against the header passes its IOVA where the kernel expects a
CPtr and its frame CPtr where the kernel expects an IOVA. The failure is
usually loud (`lookup_dma_frame_cap` rejects a non-`Frame` cap at
`space.rs:1285`, and an unaligned "iova" is rejected at `:1329`), but it is not
guaranteed to be: a caller whose IOVA happens to be a page-aligned value that
is also a valid `Frame` CPtr in its own CSpace, with a frame CPtr that is itself
page-aligned, would silently map the *wrong frame* at the *wrong IOVA* with the
requested permissions. Severity is low only because there is no production
caller yet — which is exactly why it should be pinned now, alongside the
already-recorded A-18-b register-pinning advisory for attach/detach.

**Fix direction.** Pin one order in `abi.rs`, `shared/src/syscall_abi.rs` (which
currently documents no register mapping at all — `shared/src/syscall_abi.rs:183-194`)
and the dispatcher, and add an `abi_gates` host test asserting it.

---

### F-7 — LOW — `IoMem` objects are allocated in the `frames` registry but `destroy_cspace` has no arm for them, so their registry entries leak permanently

**Files:** `kernel/src/cap/space.rs:887-896`, `:3229-3238`, `:3147-3150`

`retype_into_slot` allocates an `IoMem` object into `self.frames` — the same
table as `CapType::Frame` — via `alloc_frame` (`:888-895`). In
`destroy_cspace`'s ranked free pass, `teardown_rank(CapType::IoMem)` is `None`
(`:3229-3238`) so it lands in rank 5, where the `match cap_type` has no
`CapType::IoMem` arm and falls through to `_ => {}` (`:3147-3150`, commented
*"Virtio/other kernel-mediated objects: freed by their own subsystems (S6 broker
revocation), not here"* — which does not apply to `SYS_RETYPE`-created `IoMem`).

Consequence: every `IoMem` retype permanently consumes one of
`MAX_REGISTRY_FRAMES = 12288` entries (`:99`). After the owning CSpace is
destroyed the object is unreachable (no cap names it) and can never become a
candidate again, so nothing will ever free it. No physical RAM is lost (`IoMem`
is by construction non-usable-RAM — `:817-820`), and 12288 entries make this a
slow leak, hence low. It is the same "orphaned object with no reclaim path"
shape as F-3 and F-4 and would be fixed by the same reclaim sweep.

---

### F-8 — LOW / INFORMATIONAL — the whole §4.3/§4.5/§4.6 fault chain is unreachable in a production build: `dma_domain_process_fault` has no caller and `DmaDomainObject::notification` has no writer

**Files:** `kernel/src/dma_domain.rs:105`, `kernel/src/cap/space.rs:1519, 1562-1570`,
`kernel/tests/r01a-host/src/r06_iommu_a4.rs:219`

`DmaDomainObject::notification` is initialised to `None`
(`dma_domain.rs:129`) and the only assignment anywhere in the tree is in a host
test (`r06_iommu_a4.rs:219`, which writes the field directly). No syscall and no
kernel path sets it — `rg -n '\.notification' kernel/src/cap/space.rs
kernel/src/dma_domain.rs` returns only the two *reads* inside
`dma_domain_process_fault`. So the §4.6 word0+label owner notification that the
18.7 verdict records as landed can never fire on a production build: the branch
at `space.rs:1562` is always `None`.

The same holds one level up: `dma_domain_process_fault` itself
(`space.rs:1495`) — the function that implements the §4.2 state machine, the
§4.4 fault-storm budget and the R-16-3 `Quiescing + fault → Quarantined` rule —
has **no caller in `kernel/src` at all**. `rg -n 'dma_domain_process_fault'
kernel/` returns its definition, six call sites in
`kernel/tests/r01a-host/src/r06_iommu_a4.rs`, and one log file. The real IOMMU
fault machinery exists (`kernel/src/iommu/fault.rs:3`,
`kernel/src/iommu/intel_vtd.rs:513`, `kernel/src/iommu/mod.rs:842, 1002`) but
never reaches the DMA-domain object model. So §4.3 fault observation, the §4.2
transitions, the §4.4 budget and the §4.6 notification form a chain that is
exercised only by host tests.

I am deliberately splitting this: the *wiring* from the hardware fault handler
into the object model is plausibly the `iommu`/`iommu-program` gate's business
and therefore out of scope by the engagement rules. What is in scope is that
`dma_domain_process_fault` and `DmaDomainObject::notification` are
**unconditional, non-feature-gated** code with no production entry point, and
that this is not covered by advisories A-18-a/b/c, which name
`issue_dma_attachment`, the R8 annotation, and `attached_devices` — not these.
A reader of §18.7's "A4 first-fault log, budget-1 quarantine, Quiescing+fault →
Quarantined, word0+label notification" would reasonably conclude this path is
live on the default profile. It is not.

Informational rather than a vulnerability today: the fail-mode is a missing
notification, not a wrong one. It becomes security-relevant when a writer
lands, because `notification` is a bare 1-based `notifications` registry index
with no generation (see F-1): if the notification object is freed and its slot
reused, `dma_domain_process_fault` will signal an unrelated notification object
belonging to a different component (`space.rs:1562-1569`).

---
### F-9 — HIGH — `clear_dma_attachment` re-arms single issuance without advancing any generation, so a detached attachment token stays byte-identical to the re-issued one

**Files:** `kernel/src/platform/broker/broker.rs:229-233`, `:193-224`,
`kernel/src/platform/broker/authority.rs:158, 237`,
`kernel/src/cap/space.rs:1884-1886`

**Invariant broken.** §6.4.1 / A-18-1 requires the attachment to be
*domain-bound, single-issuance and generation-bound*, and the function's own doc
comment says so (`broker.rs:187-192`).

**Evidence.** Single issuance is a plain boolean, not an `Option::take` and not
a generation compare: `issue_dma_attachment` refuses when
`attachment_issued[index]` is set (`broker.rs:206-208`) and sets it on success
(`broker.rs:222`). `clear_dma_attachment` clears that boolean and **nothing
else** — no lifecycle check, no domain argument, no authority check, no
generation bump (`broker.rs:229-233`). The generation embedded in the token is
`self.generations[index]`, the **device provisioning** counter
(`broker.rs:212`), which `clear_dma_attachment` never touches.
`DeviceAttachmentToken` derives `PartialEq` and `Copy` (`authority.rs:237`).

**Exploitation sketch.**

1. `provision_device(D)` → `generations[D] = 1`, state `Provisioned`
   (`broker.rs:113-117`).
2. `issue_dma_attachment(D, token_A)` → `T1 = { id: bdf-derived, gen: 1,
   domain: token_A, identity }` (`broker.rs:215-220`).
3. `clear_dma_attachment(D)` — this is exactly what a successful
   `SYS_DMA_DETACH_DEVICE` calls (`space.rs:1884-1886`).
4. `issue_dma_attachment(D, token_A)` → `T2`, and `T1 == T2`.

The token that the detach was supposed to retire remains indistinguishable from
the live one, and alternating clear/issue mints unbounded concurrent
"single-issuance" tokens. The B1 host tests bless this behaviour explicitly —
*"Clear and re-issue is allowed within the same provisioning cycle"*
(`kernel/tests/r01a-host/src/r06_iommu_b1.rs:433-436`) — so it is a design gap,
not a slip.

I am reporting this despite advisory A-18-a (no production call site yet)
because A-18-a excuses the *absence of a caller*, not a logic defect in the
contract the next phase will build on: once the post-IR attach path calls
`issue_dma_attachment`, a detached device's stale token authorises a re-attach.

**Fix direction.** Advance a per-device attachment generation inside
`clear_dma_attachment`, or replace the boolean with
`Option<DeviceAttachmentToken>` and `take()` it, so a cleared token can never
compare equal to a live one.

---

### F-10 — MEDIUM — `issue_dma_attachment` never validates the caller-supplied `DmaDomainToken`, and the two `DmaDomainGeneration` minting sites disagree on what the generation means

**Files:** `kernel/src/platform/broker/broker.rs:187-224`, `:166-172`,
`kernel/src/dma_domain.rs:113-117`, `kernel/src/platform/broker/authority.rs:454-456`

`issue_dma_attachment` copies `domain_token` through into the returned token
verbatim (`broker.rs:218`) and compares it against nothing. The doc comment
frames this as a feature — *"the `DeviceAttachmentToken` whose `domain()` is the
caller-supplied token, so `DmaDomainAuthority::new` cannot fail with
`AuthorityDomainMismatch`"* (`broker.rs:189-192`) — but that means the one
real cross-check in the tree, the equality test inside
`DmaDomainAuthority::new` (`authority.rs:454-456`), is dead by construction: it
can only ever compare a value against itself. Nothing anywhere compares the
presented token to a live `DmaDomainObject::broker_token()`
(`dma_domain.rs:135`).

Compounding it, the generation carried in the attachment token is the *device*
provisioning counter (`broker.rs:212`), so the token attests "device D was
provisioned at cycle N", not "domain X was live at generation G" — which is
what a domain binding needs to be sound. And the two places that mint a
`DmaDomainGeneration` disagree: `deliver_dma_domain` uses the device generation
(`broker.rs:168`) while `DmaDomainObject::new` uses the constant
`DmaDomainGeneration::initial()` (`dma_domain.rs:116`, never incremented or
reset anywhere in the tree). A next-phase attach that presents
`domain.broker_token()` and then compares it against a `deliver_dma_domain`
token will never match on generation.

Consequence for the next phase: "broker-token-bound" is currently a naming
convention, not an enforced property. The check has to be written; there is no
version of it to tighten. Severity medium because no production caller exists
yet (A-18-a) — but that is precisely the window in which to fix it.

**Related, lower-severity observations in the same file:**

- **`DmaDomainObject`'s domain generation is a frozen constant**
  (`dma_domain.rs:116`), so all token freshness rests on the domain id never
  being reused. That holds today only because `MemoryDomainId::allocate` is a
  non-wrapping monotonic CAS counter (`authority.rs:294-310`). But
  `dma_domain.rs:19-20` documents the ADR-0001 identity as the 1-based
  registry index, which actively invites deriving the domain id from the
  16-slot index. The moment anyone does, `create → free → create` reproduces a
  byte-identical `DmaDomainToken`, because `free_dma_domain` releases no id
  (`space.rs:3483-3538`) and no generation is ever advanced.
- **The §6.6 "already attached elsewhere" guard lives only in the syscall**
  (`space.rs:1692-1702`), not in `issue_dma_attachment`. A non-syscall caller —
  which is what A-18-a specifies the post-IR attach path to be — gets no
  re-assignment protection from the broker itself.
- **Issuance is `(device, domain)`-scoped but clearing is device-scoped.**
  `attached_devices` stores a bare attachment id with no generation and no
  domain token (`dma_domain.rs:96`), and detach matches on that bare id
  (`space.rs:1867`), yet calls the global `clear_dma_attachment(D)`
  (`space.rs:1884-1886`). A detach driven against the wrong domain would
  therefore re-arm issuance while the device is still recorded attached to
  another domain.
- **Three `unwrap()`s on `Generation::new(self.generations[index])`**
  (`broker.rs:168, 172, 212`) rest on the unasserted invariant
  *state ∈ {Provisioned, Bound, Active} ⇒ `generations[index] >= 1`*. `states`
  is `pub(super)` (`broker.rs:21`) and the host mirror already writes it
  directly (`kernel/tests/r01a-host/src/platform/broker/tests.rs:791`). A future
  writer that sets `Provisioned` without bumping the generation turns these into
  a kernel panic on a syscall path. Returning `BrokerError` instead costs
  nothing.

---

### F-11 — MEDIUM — `Failed` is documented terminal but is launderable back to `Provisioned`, which re-arms every issuance flag

**Files:** `kernel/src/platform/broker/broker.rs:383-386`, `:429-442`, `:106-119`, `:478-495`,
`kernel/src/platform/broker/lifecycle.rs:4-13`

The documented state set is
`Unprovisioned → Provisioned → Bound → Active → Revoked/Failed`
(`lifecycle.rs:4-13`, which is types only — `broker.rs` is the entire state
machine). Two transitions the code permits are not in that set:

- **`Failed → Revoked`.** `revoke_device` checks only that the session's
  generation matches (`broker.rs:433-438`); it has **no state check at all**
  and unconditionally writes `states[index] = Revoked` (`:439`).
- **`Revoked → Provisioned`.** `provision_device` explicitly admits `Revoked`
  as a legal previous state (`broker.rs:106-110`).

Composed, `Failed → Revoked → Provisioned` launders a terminal state, and the
laundering resets `issued_dma`, `issued_irq` and `attachment_issued`
(`broker.rs:440-442`, `:119`). So a device that *failed driver activation* is
handed a fresh DMA authority and a fresh attachment-token budget.

**Sequence.** `provision_device(D)` → `bind_driver` → `activate_device` returns
`Err((e, session))` **and** sets `states[D] = Failed` while handing the caller
back the still-live `Bound` session (`broker.rs:383-386`) →
`revoke_device(session)` succeeds because the generation still matches
(`:434`) → `states[D] = Revoked` → `provision_device(D)` succeeds → generation
2, all issuance flags clear. `bootstrap_devices` performs the revoke step
**automatically** on every activation failure (`broker.rs:486-488`), so a
`Failed` device is laundered to `Revoked` during boot and `Failed` is
effectively unobservable afterwards.

Note this is *not* the cross-cycle token replay one would expect: the device
generation increments monotonically with `checked_add` and is never reset to
`initial()` (`broker.rs:113-115`), so an old attachment token never compares
equal to a post-re-provisioning one. That specific hazard is genuinely absent.
The finding is that a hardware device whose driver failed to activate — the
population most likely to be misbehaving — is silently returned to the
assignable pool with full authority, and that `Revoked → Provisioned` (a
deliberate choice per the comments at `broker.rs:85-86, 118`) is undocumented in
the ratified transition set.

**Fix direction.** Gate `revoke_device` on the state set the doc names, keep
`Failed` terminal (or add an explicit, documented `Failed → Unprovisioned`
requiring a device reset), and record `Revoked → Provisioned` in the design doc.

---

### F-12 — MEDIUM — Test honesty: three R0.6 refusal tests are vacuous, three are mislabeled, and five claimed properties have no coverage at all

Audit target 9. This does not break an invariant by itself; it is reported
because it is the reason several of the findings above survived 18.7's
clause-by-clause review — the tests that were cited as evidence cannot
distinguish "refused for the right reason" from "refused for an unrelated one".

**Vacuous — the assertion would still pass with the check under test deleted.**

- `dma_domain_map_rejects_overflow` (`kernel/tests/r01a-host/src/r06_iommu_a2.rs:162-172`).
  It passes `iova = u64::MAX - 0x800 = 0xFFFF_FFFF_FFFF_F7FF`, whose low 12 bits
  are `0x7FF` — **not page-aligned**. The alignment gate at `space.rs:1329`
  fires first and the `checked_add` overflow gate at `:1332` is never reached.
  Both refusals are `InvalidArgument(_)` and the test matches only the variant.
  The overflow branch *is* reachable
  (`iova = 0xFFFF_FFFF_FFFF_F000, len = 0x1000`), but no test reaches it.
  **Claimed property (5) in my coverage list is therefore untested.**
- `attach_reassignment_refused` (`r06_iommu_b1.rs:362-396`). It asserts
  `Err(InvalidState(_))`, but `reset_host_fixtures` nulls `PHASE2_BROKER`
  (`b1.rs:193`), so deleting the §6.6 guard at `space.rs:1694-1702` would let
  the call fall through to `space.rs:1754`
  (`InvalidState("device broker not initialized")`) and the test would still
  pass. The guard is reached today (it precedes the broker lookup), but the test
  does not prove it.
- `attach_device_not_in_broker` (`b1.rs:292`) has the same shape: with the
  custody gate removed, `coverage = Blocked` (`space.rs:1719`) →
  `Blocked(MissingOrAmbiguousIommuCoverage)` → `InvalidState(...)`, same
  variant, still green.

**Mislabeled — the name claims X, the assertions prove a weaker Y.**

- `broker_issue_dma_attachment_domain_binding` (`b1.rs:418`). Claims the token
  is domain-bound and single-issuance per cycle. Proves only
  `attachment.domain() == domain_token` — i.e. that the argument was copied into
  the struct (`broker.rs:218`), true by construction. It never issues a *second*
  attachment without a clear, so **the `attachment_issued` refusal at
  `broker.rs:206` has no test asserting it**; it never checks the generation;
  and it fabricates the token from a fresh `MemoryDomainId` instead of a real
  `DmaDomainObject::broker_token()`. This is the test that would have caught
  F-9 and F-10.
- `broker_issue_dma_attachment_rejects_wrong_domain` (`b1.rs:442`). Claims
  `issue_dma_attachment` rejects a wrong domain. Actually exercises
  `DmaDomainAuthority::new_for_test` (`b1.rs:460-468`);
  `issue_dma_attachment` is called once and `.unwrap()`ed (`b1.rs:454`) and
  performs no domain validation at all. Directly corroborates F-10.
- `destroy_cspace_frees_vm_family_in_rank_order`
  (`kernel/tests/r01a-host/src/r05_vm_a4.rs:169-198`). The name claims rank
  order; the assertions are three independent *counts*
  (`vcpus_freed`/`vms_freed`/`gmems_freed` each `== 1`), which hold under any
  ordering. Its message text is also stale —
  `"GuestMemory freed at rank 3"` (`r05_vm_a4.rs:192`) while
  `space.rs:3235` assigns `GuestMemory` rank **4** and `DmaDomain` rank 3 —
  and it contains no `DmaDomain` at all.

**State set up by direct field write rather than through the enforcement path.**
Unavoidable in some cases this phase, but it means the enforcement path is
untested end-to-end and should be recorded as such rather than counted as
evidence:
`dma_domain_quiesce_fails_closed_with_attached_device` pushes into
`attached_devices` directly (`r06_iommu_a3.rs:180-185`);
`dma_domain_fault_during_quiescing_quarantines` writes
`lifecycle = Quiescing` directly (`r06_iommu_a4.rs:104`) while its comment
claims it drove `quiesce` to get there — `dma_domain_quiesce` never leaves a
domain observably `Quiescing` (`space.rs:1457` → `:1481`);
`dma_domain_destroy_preflight_accepts_quarantined_with_containment` /
`..._refuses_quarantined_without_containment` /
`dma_domain_unmap_rejects_quarantined_domain` all write `lifecycle` and
`containment_confirmed` directly (`a3.rs:262-264, 281-283, 336-339`);
`dma_domain_process_fault`'s owner notification is only reachable because
`r06_iommu_a4.rs:219` writes `domain.notification` directly — see F-8.

**Coverage status of the ten properties I considered load-bearing:**

| # | Property | Status |
|---|---|---|
| 1 | `EXECUTE` rejected on a `DmaDomain` cap at the insert funnel | covered — `dma_domain_caps_reject_execute`, `r06_iommu_a1.rs:128` (asserts the message, not just the variant) |
| 2 | `perms=WRITE` with a READ-only `Frame` cap refused | covered — `r06_iommu_a2.rs:243-259` (asserts `== NoAuthority`, the exact variant from `space.rs:1325`) |
| 3 | `GRANT` alone on a `Frame` insufficient | covered — same test, `a2.rs:261-268` |
| 4 | Exact-unmap only (partial-range unmap refused) | **NOT COVERED** — the only negative unmap tests are "no mapping at all" (`a2.rs:272`) and a lifecycle refusal (`a3.rs:318`); nothing exercises the `m.iova == iova && m.len == len` predicate at `space.rs:1422` with a sub-range or wrong length |
| 5 | `iova + len` overflow refused | **NOT COVERED** — the test that claims it is vacuous (above) |
| 6 | IOVA overlap refused | covered, and well — `dma_domain_map_rejects_overlap` (`a2.rs:187-209`) tests an identical range, a partial overlap, **and** a non-overlapping positive control, so it cannot pass by refusing everything |
| 7 | `dma_ref_count` retain/release pairing and the frame-free gate | partially covered — pairing by `a2.rs:93`; the gate only indirectly by `a3.rs:223` and `a2.rs:284`. **No test exercises the `has_dma_ref → continue` branch (`space.rs:3115-3122`) with a domain that survives the destroy** — which is exactly F-2 variant B |
| 8 | Destroy preflight refuses with **zero mutation** | partially covered — `dma_domain_destroy_preflight_refuses_unquiesced` (`a3.rs:198`) asserts only `lifecycle == Active`; the stronger triple (`dma_ref_count`, `lifecycle`, `mappings.len()`) lives in a differently named test (`a2.rs:303-311`). Neither asserts the rest of the CSpace is untouched — no CNode slot cleared, no CDT node revoked, no frame or untyped freed — which is what "zero mutation" means |
| 9 | Teardown rank order `Vcpu→Vm→DmaDomain→GuestMemory` observed | **NOT COVERED** — `teardown_rank` is private with no test accessor, the nearest test asserts counts not order and contains no `DmaDomain` (above), and no r06 test builds a CSpace holding all four object types at once |
| 10 | A stale / revoked `DmaDomain` cap is refused | **NOT COVERED** — `lookup_dma_domain_cap` rejects an invalid CDT node with `CdtInvalid` (`space.rs:1270-1272`), but no r06 test ever revokes a *DmaDomain* cap. `dma_domain_create_rejects_invalid_cdt` (`a1.rs:209`) revokes the **creation authority** cap and exercises `lookup_dma_creation_authority` instead. This is the test that would have caught F-1 |

**Tests that are genuinely load-bearing** and worth preserving as-is:
`attach_ir_precondition_fails_closed` (`b1.rs:337`) — `UnsupportedBackend` is
produced at exactly one point in the `cfg(test)` body (`space.rs:1786`), so
asserting that variant proves the request traversed cap presentation, the live
handoff entry, the §6.6 guard, kernel-gathered evidence and `may_be_assigned`
to reach the §5.1 gate; it is also what makes its vacuous siblings meaningful
*as a set*. `attach_policy_blocked` (`b1.rs:315`) discriminates properly —
neutering `space.rs:1762-1766` would let it fall through to
`UnsupportedBackend` and fail. `dma_domain_create_fails_closed_on_capacity`
(`a1.rs:243`) fills all 16 slots and asserts the 17th fails, correctly encoding
that creation is not mint-once.
`dma_domain_fault_count_exceeds_budget_then_quarantines` (`a4.rs:116`) checks
the transient `Faulted` state, the count **and** log-head preservation.
`dma_domain_map_rejects_quiesced_domain` (`a3.rs:293`) pairs its `InvalidState`
refusal with `dma_ref_count == 0`, proving the refusal preceded the retain at
`space.rs:1388` rather than merely returning an error.

---

### F-13 — LOW — Boot-time capability self-tests run unconditionally in every build, including release, and abort on `assert!`/`expect`

> **CORRECTION (2026-09-10, post-publication): F-13 is REFUTED and withdrawn.** `cap::self_test()` at `main.rs:119` is inside `run_bringup_self_tests`, which is `#[cfg(feature = "bringup-self-tests")]` at `main.rs:117` with an empty `not(feature)` stub at `main.rs:132-133`; the feature is declared at `kernel/Cargo.toml:11` and enabled by nothing in the tree, so the boot self-tests do not run in release. The finding below misread the enclosing function and the "no feature gate" claim is wrong.

**Files:** `kernel/src/main.rs:119`, `kernel/src/cap/mod.rs:40-49, 52-163`;
contrast `kernel/src/cap/space.rs:3615`

`cap::self_test()` is called from `main.rs:119` with **no feature gate**, and it
runs `test_cnode`, `test_rights`, `test_cdt` and `test_untyped`
(`cap/mod.rs:40-49`) against the **real global** `CNODE_POOL` and `CDT` — not
against fixtures. They are full of `assert!`, `assert_eq!` and `expect`
(e.g. `cap/mod.rs:54, 119-138`), including exact-count assertions such as
`assert_eq!(cdt.count(), count_before - 2)` (`cap/mod.rs:135`).

The kernel already has the right pattern for this: `a2_cspace_destroy_self_test`
is `#[cfg(feature = "bringup-self-tests")]` (`space.rs:3615`), and the feature
exists (`kernel/Cargo.toml:11`). `cap::self_test` and its five siblings at
`main.rs:119-129` are not gated the same way, so a shipped release image
executes them on every boot and panics on any environment-dependent deviation.

Severity is low: these run pre-SMP, before userspace, single-threaded, and they
clean up after themselves (`test_cdt` revokes its root at `cap/mod.rs:137`), so
I could not construct an attacker-influenced failure. It is reported as an
availability/consistency defect and because the inconsistent gating is the kind
of thing that quietly becomes load-bearing.

---

### F-14 — HIGH (feature `pi-inheritance-order`, off by default) — `THREADS[a]` ⇄ `THREADS[b]` lock cycle between the IPC fastpath and the context switcher, with `CAP_SPACE` held on one side

**Files:** `kernel/src/ipc/endpoint.rs:124-142` (`select_max_effective`),
`kernel/src/sched/scheduler.rs:1902-1909` (`do_switch_inner`),
`kernel/src/arch/x86_64/syscall.rs:291, 312, 334, 516, 581, 618`

**Evidence.** Two paths take two `THREADS[i]` locks in incompatible orders.

- **Path A (IPC fastpath):** `syscall.rs:291` takes `THREADS[current].lock()`
  (blocking), `:312` takes `CAP_SPACE.try_lock()`, then `:334` calls
  `ep.select_recv_ordered()` → `endpoint.rs:156` → `select_max_effective`
  (`endpoint.rs:124`), which walks the blocked queue via `next_blocked` and
  takes `THREADS[idx].lock()` — **blocking** — at `endpoint.rs:130`. The walk
  order is *queue* order, not index order. The reply arm has the same shape
  (`syscall.rs:516, 581, 618`).
- **Path B (context switch):** `do_switch_inner` takes both thread locks
  strictly **index-ordered** — `let (first, second) = if old_idx < new_idx …`
  then `THREADS[first].lock(); THREADS[second].lock();`
  (`scheduler.rs:1902-1909`), with the comment *"Respect lock ordering by lock
  indices to avoid deadlocks"*.

**Deadlock sketch.** CPU0 executes `SYS_CALL` as thread index 5 on an endpoint
whose receive-queue head is thread 3: it holds `THREADS[5]` **and**
`CAP_SPACE`, and spins on `THREADS[3]` at `endpoint.rs:130`. CPU1 is inside
`do_switch_inner` switching `old_idx = 3 → new_idx = 5`: it holds `THREADS[3]`
and spins on `THREADS[5]`. Neither side yields — both are `spin::Mutex`. Because
CPU0 also holds `CAP_SPACE`, every other CPU's next capability operation piles
up behind it and the whole kernel wedges, not just the two threads. The
`migrated` re-check that would otherwise rule out the CPU1 side happens *after*
both locks are taken (`scheduler.rs:1913`).

**Why this reads as an oversight rather than a tolerated risk.** The codebase
treats this exact hazard as known and handles it correctly at every other site
on the same path: `endpoint.rs:181, 187, 510, 532, 599, 622` and
`syscall.rs:344, 516, 708` all use `try_lock` with a fallback to the slowpath,
and `endpoint.rs:612-613` says outright that *"the caller cannot take further
THREADS locks without risking a lock-order cycle"*. `select_max_effective`
(`endpoint.rs:130`) is the single blocking outlier. The non-PI selection path
is unaffected: `recv_head`/`send_head` (`endpoint.rs:731, 735`) are plain field
reads.

Severity is high rather than critical because `pi-inheritance-order` is opt-in
(`kernel/Cargo.toml:7` `default = []`; the feature is declared at
`kernel/Cargo.toml:134` and no build profile, script or manifest in the tree
enables it). It is an availability break, not a capability break.

**Fix direction.** Change `endpoint.rs:130` to `try_lock` and fail the fastpath
on contention, matching its six neighbours.

---

### F-15 — MEDIUM (feature `pi-inheritance-order`) — `unlink_ordered_already_locked` mutates the predecessor before its second `try_lock` can fail, so a contended unlink leaves the blocked queue inconsistent (lost wakeup)

**Files:** `kernel/src/ipc/endpoint.rs:172-195`

The doc comment states the contract: *"Neighbor fix-ups use `try_lock` exactly
like the head path: contention fails the pop and the caller falls back to the
slowpath"* (`endpoint.rs:168-170`). The implementation writes
`e.tcb.next_blocked = next` on the predecessor at `endpoint.rs:183` and only
*then* attempts the successor's `try_lock` at `endpoint.rs:187`, bailing with
`?` on contention — **without rolling back the write at `:183`**.

Resulting state: the forward chain now skips `idx`, but `idx`'s own
`prev_blocked`/`next_blocked` are still set (they are cleared only at
`endpoint.rs:193-194`, after the bail point) and the queue `head`/`tail`
(`:189-192`) still reference it. So a thread that is still marked blocked has
been removed from the forward walk — it will never be selected for delivery and
never woken. The caller's "fall back to the slowpath" cannot repair it, because
the slowpath re-walks the same corrupted forward chain.

Same feature gate as F-14, hence medium. **Fix direction:** take both neighbour
`try_lock`s up front and only mutate once both are held, or restore
`prev.next_blocked = Some(idx)` on the failure path.

---

### F-16 — LOW today, MEDIUM latent — `dma_domain_detach_device`'s cfg polarity is inverted: the fail-open branch is the default profile and the fail-closed branch is the feature profile

**Files:** `kernel/src/cap/space.rs:1870-1889`

Under `#[cfg(feature = "iommu-program")]` (`space.rs:1873-1880`) detach returns
`UnsupportedBackend` and mutates nothing. Under
`#[cfg(not(feature = "iommu-program"))]` (`space.rs:1882-1888`) it does
`domain.attached_devices.remove(pos)` and
`broker.clear_dma_attachment(device_id)` and returns `Ok(())` — i.e. the
**default** profile (`kernel/Cargo.toml:7` `default = []`) drops the attachment
record and releases the broker's attachment claim with no DTE/context re-point
and no IOTLB-flush proof, which is exactly the evidence the `iommu-program` arm
correctly refuses to fake.

This is not the excluded "feature-gated path returns `UnsupportedBackend`"
pattern; it is its inverse — the weaker branch is the one that ships.

Not reachable today for two independent reasons: the whole body is inside
`#[cfg(test)]` (`space.rs:1813`), and `attached_devices` has no production
writer (advisory A-18-c), so the `position()` at `space.rs:1867` can never
succeed. Failure sketch if either gate moves: Phase 19 un-gates detach for a
real profile without enabling `iommu-program`; a driver holding `WRITE` on the
domain and `READ` on the device calls `SYS_DMA_DETACH_DEVICE` and gets `Ok(0)`;
the kernel now believes the device is unattached and the broker's attachment is
cleared — freeing the device for re-issuance under §6.6 (and, combined with
F-9, with a token identical to the retired one) — while the hardware DTE still
points at the old domain's second-level tables.

**Fix direction.** Invert the polarity so "no programmed backend" is the refusal
arm and the bookkeeping mutation happens only once the re-point is provable.

---

### F-17 — LOW (feature `iommu-program`) — `debug_assert!` is the only check that the IOMMU register window lies inside the page that was actually mapped

**Files:** `kernel/src/iommu/intel_vtd.rs:567-593`, `kernel/src/iommu/amd_vi.rs:449-480`

`VtdRegs::map` asserts 4 KiB alignment of the firmware-supplied register base in
**debug only** (`intel_vtd.rs:568-571`), maps `base & !(PAGE_SIZE - 1)`
(`:572`), and then stores the **unmasked** `base` in `Self { base }` (`:585`).
`ptr()` re-asserts the same invariant in debug only (`:588-591`) and computes
`self.base + offset + DIRECT_MAP_OFFSET` (`:592`). `amd_vi.rs:449-480` is
identical in shape.

Unchecked in release: that `[base, base + offset]` lies within the pages `map()`
mapped. With an unaligned DMAR/IVRS register base from firmware, a release build
issues `read_volatile`/`write_volatile` past the mapped window — an unmapped-page
kernel fault at best, MMIO writes into an adjacent device's register page at
worst. Both `map()` functions already return `Result<_, IommuError>`, so the
alignment test belongs there as a returned error and `self.base` should store
the masked value.

I am reporting this because it is an unconditional release-mode gap in
*implemented* code, not one of the excluded "feature-gated and unimplemented"
paths. Related nit in the same function: the page-table mapping uses
`.expect("[VT-d] MMIO mapping: page table OOM during init")` (`:583`), a boot-time
panic on allocator pressure where the enclosing `Result` is right there.

A second, milder instance: `representable_slot` (`kernel/src/platform/graph.rs:21`)
relies on a `debug_assert!` for its only `usize → u16` node-slot bound. The doc
block at `graph.rs:12-17` says the property holds by construction via
`node_capacity_is_representable(MAX_NODES)` with `MAX_NODES` a compile-time
constant, so this is defence-in-depth rather than a live hole — but a silent
truncation would alias two `NodeId`s and therefore two devices'
IOMMU-coverage answers, which is the decision `resolve_protection`
(`platform/iommu_wiring.rs:121`) makes. A `const` assertion closes it for free.

---

## Verified non-issues

Things I went after and found correctly guarded. Each one is a place where a
guard exists that a shallower read would have missed, so it is recorded here
rather than reported.

**Target 1 — capability confusion / type and tag domains**

- **CPtr resolution bounds.** `lookup_slot_cap` (`space.rs:476-546`) is the only
  resolution funnel used by the syscall surface. Guard and radix extraction go
  through `cptr_extract`, which rejects `bit_count > 64`, checks
  `bit_offset + bit_count <= 64` with `checked_add`, and special-cases
  `bit_count == 64` (`:449-467`). `bit_offset` advances with `checked_add`
  (`:511, 530`). Slot access goes through `CNode::get`, which bound-checks
  against `num_slots()` (`cnode.rs:186-191`), as do `insert`, `remove`, and
  `is_empty`. The walk is bounded by `MAX_CSPACE_WALK_DEPTH` (`:480`), so a
  CNode cycle terminates instead of looping.
- **VM-authority tag domain.** `is_vm_authority_ref` tests bit 63
  (`vm.rs:81-83`) and `vm_authority_index` decodes with `checked_sub(1)` then
  `table.get(idx)` (`vm.rs:86-92`, `:1141-1147`) — a forged tagged ref cannot
  index out of bounds. `lookup_vm_authority` requires `VirtioDevice` **and**
  tagged **and** `WRITE` **and** a valid CDT node **and** a live authority entry
  (`space.rs:1066-1089`). `lookup_dma_creation_authority` correctly rejects a
  *non*-tagged `VirtioDevice` (a raw device handle) as a creation authority
  (`:1212-1216`), and `dma_domain_attach_device`/`detach_device` correctly
  reject the *tagged* variant as a device presentation (`:1661-1665`,
  `:1830-1834`) — the two tag domains are checked in opposite directions in the
  right places.
- **Device-table indexing.** `virtio::handoff::with_entry` bound-checks
  `handle as usize` against `MAX_VIRTIO_DEVICES` before indexing
  (`virtio/handoff.rs:253-260`). A tagged ref (>= 2^63) would fail that check
  even if the tag rejection above were removed — defence in depth.
- **Retype type domain.** `parse_cap_type` (`syscall/helpers.rs:68`) will decode
  discriminants the object model does not support, but
  `validate_retype_request` allows only `Endpoint`, `Notification`, `CNode`,
  `Tcb`, `Frame`, `IoMem` and rejects everything else, including `Vm`, `Vcpu`,
  `GuestMemory`, `DmaDomain`, `VirtioDevice`, `Policy` and `Untyped`
  (`space.rs:573-635`). `SYS_RETYPE` cannot forge a `DmaDomain` or a VM-family
  cap.
- **`CapType::SharedFrame` has no constructor.** The only mentions are the
  `parse_cap_type` decode and the IPC refusal (`space.rs:2383-2385`); nothing in
  the kernel ever mints one, and `validate_retype_request` rejects it. The
  concern that a `SharedFrame` cap could alias a `frames` entry and be missed by
  `object_referenced(CapType::Frame, ...)` is therefore not reachable today.
  (`IoMem` *does* alias the `frames` table — see F-7 — but `IoMem` caps can
  never be minted with `cap_type == Frame`, so the aliasing is a leak, not a
  confusion.)
- **`lookup_cap_in_cnode` bypasses the guard walk** — it uses `cptr as usize`
  directly as a slot index (`space.rs:377-401`) — but it is `pub` with **zero
  callers** in `kernel/src` (`rg -n 'lookup_cap_in_cnode' kernel/src` returns
  only its definition and its own debug print). Listed under suspicions below,
  not as a finding.

**Target 2 — registry index bounds**

- `get_object`/`get_object_mut` reject id `0` and bound-check with `.get()` /
  `.get_mut()` (`space.rs:266-278`), so a 1-based `object_ref` can never index
  out of range through the accessors.
- Every direct indexed write of the form `self.<table>[(id - 1) as usize] = None`
  is preceded by a guard that proves the slot exists: `:2992` (guarded by
  `extent.is_some()` from `untyped(obj_id)`), `:3136` (guarded by `extent` from
  `frames.get(...)`), `:3378`/`:3429`/`:3474`/`:3535` (each preceded by a
  successful `*_object_mut` lookup), `:3083`/`:3157` (CNode ids that came from a
  successful `cnode()` resolution), `:1179-1182` (ids returned by `alloc_*` in
  the same function). I could not construct an out-of-bounds panic on any of
  these.

**Target 3 — preflight zero-mutation ordering**

- The `destroy_cspace` gate order is correct for the A16-D-7 / R-16-1
  refuse-with-zero-mutation requirement. Phases 1 and 2 are pure reads
  (`space.rs:2873-2915`); the TCB refusal is a read-only scan of `candidates`
  (`:2919-2924`); `dma_domain_teardown_preflight` takes `&self` and cannot
  mutate (`:3545-3575`); only then does `park_preflight` run (`:2954`), and it
  is the last gate, as its comment states. So a `DmaDomain` refusal happens
  strictly before any mutation — the domain's lifecycle, mappings and
  `dma_ref_count`s are untouched, and the CDT revoke in phase 2b has not run.
- The preflight/free-pass reference predicates are consistent with each other:
  the preflight uses `object_referenced_valid_outside_tree` **before** the
  revoke (excluding tree CNodes, `:3579-3606`) and the free pass uses
  `object_referenced_valid` **after** phase 2b has emptied the tree's slots
  (`:3203-3223`). The two compute the same set at the moments they run.
- `free_dma_domain` honours A-16-5: it frees only on `Quiesced`, or
  `Quarantined` **with** `containment_confirmed` (`:3497-3500`); anything else
  is forced to `Quarantined`, counted in `report.quarantined`, and **not**
  freed (`:3501-3512`). It does not fabricate `containment_confirmed = true` on
  that path, so an unconfirmed domain stays a visible bounded leak as designed.
- Teardown rank order matches the §3.1 contract
  `Untyped(0) → Vcpu(1) → Vm(2) → DmaDomain(3) → GuestMemory(4) → residual(5)`
  (`space.rs:3229-3238`, driven by the `for rank in 1u8..=5u8` loop at
  `:3005-3010` after the separate rank-0 untyped pass at `:2975-3001`).
  `DmaDomain` really is freed before `GuestMemory`, and `free_dma_domain`
  releases `dma_ref_count` before the rank-5 frame pass reads it
  (`:3525-3529` then `:3115-3122`) — the intra-call ordering is right. What
  breaks the guarantee is not the ordering but the untyped range free, see F-2.
- The double-detach hazard is handled: a `Vcpu` whose owning `Vm` is also a
  candidate is skipped at rank 1 and detached inside the `Vm`'s rank-2
  `vcpu_table` pass instead (`:3013-3036`), and `free_vcpu` clears the owner's
  table slot only when it still points at that vCPU (`:3372-3376`).
- `park_preflight` releases every `dying` latch it set on every `Err` path
  (`:3252-3261` and each `return Err` site), and the surviving-object paths in
  the free pass release them too (`:3030-3033`, `:3053-3057`).

**Target 4 — R0.6 syscall argument validation**

- **Integer overflow in `dma_domain_map`.** `iova.checked_add(len)` rejects the
  wrap (`space.rs:1332`). The overlap loop's unchecked `mapping.iova +
  mapping.len` (`:1360`) is genuinely safe, though not for the reason its
  comment gives ("no overflow: both aligned"): it is safe because every stored
  mapping already passed the same `checked_add`, so `iova + len <= u64::MAX`
  holds for all of them by construction. The comment should say that instead.
- **Alignment and size.** `len == 0`, unaligned `iova`, and unaligned `len` are
  all rejected (`:1329-1331`); `len > 1 << frame.size_bits()` is rejected
  (`:1338-1341`).
- **Permission amplification.** `perms == 0` and unknown permission bits are
  rejected (`:1315-1317`); a device-readable mapping requires `READ` on the
  `Frame` cap and a device-writable mapping requires `WRITE` (`:1318-1326`).
  `GRANT` is never consulted, so `GRANT` alone is correctly insufficient —
  A16-D-5 is enforced as written.
- **Rights gating per verb.** map/unmap/quiesce require `WRITE`
  (`:1311, 1402, 1447`); `get_fault` requires only `READ` (`:1614`); the create
  authority requires `WRITE` (`:1203`). `EXECUTE` is rejected for both the
  VM family and `DmaDomain` at the single insert funnel
  (`:424-428`), which every cap-installing path goes through.
- **`u64::MAX` sentinel collisions.** `SYS_DMA_DOMAIN_CREATE` returns a 1-based
  registry id bounded by `MAX_DMA_DOMAINS = 16`, and the DMA error sentinels are
  `u64::MAX-6 .. u64::MAX-8` (`abi.rs:146-148`) — no overlap. The IPC and VM
  sentinels occupy `u64::MAX-1 .. u64::MAX-5` without collision.
- **Lifecycle gating.** `map` accepts only `Created|Active` (`:1348-1356`);
  `unmap` accepts `Created|Active|Quiesced` (`:1408-1417`); `quiesce` is
  idempotent on `Quiesced` and otherwise accepts only `Created|Active`
  (`:1453-1464`). `Quiescing` is genuinely transient — every return path out of
  `dma_domain_quiesce` leaves the domain in `Quiesced` or `Quarantined`
  (`:1470-1483`), so §3.2's "no orphan `Quiescing` state" holds, and a fault
  during `Quiescing` forces `Quarantined` with `containment_confirmed = false`
  per R-16-3 (`:1527-1531`).
- **Unmap is exact.** The position match requires both `iova` and `len` to be
  equal (`:1419-1423`), so a partial-range or superset unmap is refused.

**Target 6 — the one cfg question that mattered**

- **`B1_TEST_DEVICE_TREE` is not reachable in a production build.** It is
  declared `#[cfg(test)] pub(crate) static` (`space.rs:50-53`) with the comment
  *"Production builds never compile this"*, and its only read is inside the
  `#[cfg(test)]` arm of `dma_domain_attach_device` (`space.rs:1709-1712`). This
  was the highest-stakes cfg question in the engagement, because
  `resolve_protection` / `resolve_device_iommu` decide DMA-assignment safety
  from whatever tree is installed; if a non-test build could write it, an
  attacker-supplied tree would drive the §6.2 coverage predicate. It cannot.
  Confirmed by both the declaration site and `rg -n 'B1_TEST_DEVICE_TREE'`,
  which returns only the declaration, that one read, and test-module writers.

**Target 7 — broker token and generation, the parts that hold**

- **`MemoryDomainId` cannot be reused.** `allocate` is a non-wrapping monotonic
  CAS over `NEXT_MEMORY_DOMAIN_ID` starting at 1, which returns
  `Err(MemoryDomainExhausted)` at `u64::MAX` rather than wrapping
  (`authority.rs:290-310`). No release path exists anywhere —
  `free_dma_domain` never touches `memory_domain` or `broker_token`
  (`space.rs:3483-3538`) and `revoke_device` clears only the issuance booleans
  (`broker.rs:439-442`) — so ids leak, but exhausting them takes ~1.845e19
  create/free cycles (~585,000 years at 1e6 creates/s). Not a practical DoS.
- **The exhaustion path is fail-closed, with no panic and no wrap.**
  `allocate` → `Err` → `DmaDomainObject::new` propagates →
  `alloc_dma_domain` maps it to
  `DmaDomainError::RegistryFull("memory domain id space")` (`space.rs:344-347`)
  → `SYS_ERR_DMA_DENIED` (`dma_domain.rs:186`).
- **`DmaDomainId::new(...).expect(...)` (`dma_domain.rs:113-114`) cannot fire.**
  `DmaDomainId::new` rejects only `0` (`authority.rs:40-46`) and `allocate`
  never returns `0`, because the counter starts at 1 and errors before
  incrementing past `u64::MAX`. It becomes reachable only if someone lowers the
  static's initial value or adds a reset path.
- **There is no cross-provisioning-cycle token replay.** The device generation
  is incremented with `checked_add` on every `provision_device`
  (`broker.rs:113-115`) and is **never** reset to `initial()` —
  `provision_device` resets only `attachment_issued` (`:119`) and rolls the
  generation back solely on a delivery failure (`:126`). So an old attachment
  token never compares equal to a post-re-provisioning one. The equal-token
  replay that does exist is the clear/re-issue path, F-9.
- **`deliver_dma_domain` single issuance is properly gated** by lifecycle plus
  the `issued_dma` boolean, which only `revoke_device` clears
  (`broker.rs:155-163`, `:440`).
- **`DmaDomainAuthority::new`'s cross-domain rejection is real and correct**
  (`authority.rs:454-456`). It is simply bypassed by construction on the
  `issue_dma_attachment` path — see F-10.
- **The two identically-named `MemoryDomainId` types cannot cross id spaces.**
  `platform/broker/authority.rs:283` and `virtio/core/memory.rs:31` each have
  their own counter and could both mint `1`, but there is no `From`, `Into` or
  cast between them anywhere in `kernel/src`.
- **`deliver_mmio` overlap arithmetic is safe.** The unchecked `b + l` in
  `base < b + l` (`broker.rs:273`) cannot overflow: every stored entry passed a
  `checked_add` and `end <= 1 << 52` (`broker.rs:259-265`).

**Target 5 — lock ordering**

I built the acquisition graph for `CAP_SPACE`, `CDT`, `CNODE_POOL`,
`PHASE2_BROKER`, `PHASE2_STATE`, `VIRTIO_DEVICES`, `PMM`, the per-thread
`THREADS[i]`, the per-CPU `CORE_QUEUES[i]` and the per-vCPU `latch`. **One
cycle was found — F-14, between two `THREADS[i]` acquisitions — and it does not
involve any of the R0.6 locks.** Everything below is one-directional and clean:

- `CAP_SPACE → CDT` — `space.rs:362, 370, 1056, 1206, 1270, 1288, 2321, 2419,
  3207, 3585`. `cdt.rs` contains no reference to `CAP_SPACE` (`rg -n
  'CAP_SPACE' kernel/src/cap/cdt.rs` is empty), so the reverse order does not
  exist.
- `CAP_SPACE → CNODE_POOL` and `CDT → CNODE_POOL` — every `CNode::get/insert/
  remove/is_empty` takes `CNODE_POOL` inside `without_interrupts`
  (`cnode.rs:170-199`), and `revoke_cap_in_slot` holds the `CDT` guard across a
  sweep that calls them (`space.rs:2321-2340`). `cnode.rs` never touches
  `CAP_SPACE` or `CDT`.
- `CAP_SPACE → PMM` — `space.rs:648, 667, 681, 2997, 3143`. `rg -n 'CAP_SPACE|
  cap::space' kernel/src/mm/` is empty, so `PMM → CAP_SPACE` does not exist.
- `CAP_SPACE → VIRTIO_DEVICES` — via `virtio::handoff::with_entry`
  (`space.rs:1669`, `handoff.rs:253-260`), whose guard is scoped to the closure.
  The reverse would be the real hazard, because seven `SYS_VIRTIO_*` arms take
  `VIRTIO_DEVICES` directly (`syscall/mod.rs:3819, 3859, 3901, 3942, 3971,
  4045, 4104`) — but every one of them resolves its cap through
  `lookup_typed_cptr` **before** taking the device table, so `CAP_SPACE` is
  already released. `rg -n 'CAP_SPACE' kernel/src/virtio/` is empty.
- `CAP_SPACE → PHASE2_BROKER` — `space.rs:1752, 1885`, though **both sites are
  inside `#[cfg(test)]` bodies** (`space.rs:1644, 1813`) and even the imports
  are `cfg(test)` (`space.rs:25-27`), so this edge does not exist in a
  production build at all. The only other `PHASE2_BROKER.lock()` is
  `broker_init` (`platform/wiring.rs:340`), which runs pre-SMP at boot and takes
  no `CAP_SPACE`. `rg -n 'CAP_SPACE' kernel/src/platform/
  kernel/src/component/` finds only `component/consumer.rs:480, 685`, which hold
  no broker or virtio guard (their `PMM` guard is scoped and released at
  `consumer.rs:492-499`).
- `CAP_SPACE → vCPU latch` — `park_preflight` (`space.rs:3291, 3319`) and the
  release paths. The order is documented at `space.rs:3245` (*"Lock order:
  `CAP_SPACE` → vCPU latch. No reverse order."*).
- Inside `dma_domain_attach_device` the three inner locks are taken
  **sequentially, not nested**: `VIRTIO_DEVICES` is released when the
  `with_entry` closure returns (`space.rs:1667-1687`), the `B1_TEST_DEVICE_TREE`
  guard is scoped to the `let input = { … }` block that ends at
  `space.rs:1746`, and `PHASE2_BROKER` is taken only afterwards at
  `space.rs:1751-1757`.
- **No self-deadlock on re-entrant `CAP_SPACE`.** `spin::Mutex` is not
  reentrant, so the hazard is a function called under `CAP_SPACE` that takes it
  again. `dma_domain_process_fault` is the natural candidate — it takes
  `&mut self`, so its caller holds the guard — and it has **no caller in
  `kernel/src` at all** (see F-8), so it cannot currently be entered from a
  fault handler that would need to acquire `CAP_SPACE` itself. The scheduler
  respects the inverse discipline explicitly: `remove_thread_from_ipc_queues`
  takes `CAP_SPACE`, and its call sites drop the scheduler locks first, with
  the rule stated in comments at `sched/scheduler.rs:2027, 2089, 2972`.
- The `notification` "lock" is not one: `Notification` is stored by value in
  the `CapabilitySpace` registry, so `notif.signal(word)`
  (`space.rs:1562-1569`) is a field mutation under the `CAP_SPACE` guard, not a
  second acquisition.

- **`CAP_SPACE → THREADS[i]`** is the declared law, stated at
  `sched/scheduler.rs:2027, 2089, 2972` and `ipc/endpoint.rs:66-67`
  (*"CAP_SPACE must never be taken under a THREADS/CORE_QUEUES lock"*). It holds
  on every path except the IPC fastpath at `arch/x86_64/syscall.rs:291 → 312`,
  which inverts it — safe today **only** because that acquisition is
  `try_lock` and the failure arm drops the `THREADS` guard and returns
  (`syscall.rs:314, 583-587`). Nothing structurally enforces that; any future
  blocking `CAP_SPACE.lock()` added under `syscall.rs:291` becomes a hard
  two-CPU deadlock against, e.g., `space.rs:2625`. This inversion is also what
  makes F-14 reachable. Worth an explicit comment at `syscall.rs:312, 581`
  recording that the `try_lock` is load-bearing.
- **Interrupt context is clean.** Two ISR paths reach `CAP_SPACE` —
  `trigger_hardware_interrupt` (`syscall/mod.rs:5186, 5192`, dispatched from
  `idt.rs:171`) and `timer_tick` → `remove_thread_from_ipc_queues`
  (`scheduler.rs:2098`). Neither can self-deadlock: syscalls run with IF=0
  (`IA32_FMASK` clears it, `arch/x86_64/syscall.rs:45-47`), IDT entries are
  interrupt gates, `timer_tick` early-returns on `!SCHEDULER_ACTIVE`
  (`scheduler.rs:2012`) which is set only at `scheduler.rs:2319`,
  `trigger_hardware_interrupt` skips `CAP_SPACE` entirely when
  `BOUND_INTERRUPTS` has no match (`syscall/mod.rs:5185`) and only ring-3
  `SYS_INTERRUPT_BIND` populates it, `serial_print!` saves and restores IF
  rather than unconditionally enabling it (`serial.rs:158-173`), and the #PF
  handler returns early for kernel-mode faults (`interrupts.rs:485-487`) so a
  fault taken while `CAP_SPACE` is held never re-enters it. There is no virtio
  ISR: `SYS_VIRTIO_READ_ISR` is a ring-3 poll.
- **No reentrancy on `CAP_SPACE` or `CDT`.** No `CAP_SPACE.lock()` site is
  reachable with the guard held: the 20 sites in `syscall/mod.rs:4152-4606` each
  call exactly one `space.*` method and never a `cap::space::` free function,
  and the free-function/`with_*` sites are all outside any space guard —
  including `try_deposit_received_caps` (`helpers.rs:436`), whose eight callers
  (`syscall/mod.rs:218, 406, 2690, 2730, 3105, 3259, 3351, 3491`) are all
  outside `with_endpoint_mut` closures. `revoke_cap_in_slot` drops its guard
  before `recompute_ioport_ranges()` (`syscall/mod.rs:1841-1844`), and
  `derive_cdt_node`/`ensure_root_cdt_node` are never called with a CDT guard
  live.

**Caveat on this target.** This is a static graph built from `rg` over the lock
statics plus a read of the R0.6 and IPC paths. I did not trace every reader of
`latch.dying` (see suspicion 2), and F-14/F-15 were found in the
`pi-inheritance-order` path, which I read but could not exercise. I am
reporting "one cycle found; none on the paths I traced outside it", not "no
further cycle exists".

**Target 6 — cfg-gated leakage, the rest**

- **No non-test `IommuAssignmentInput` constructor exists.** `rg -n
  'IommuAssignmentInput \{' kernel/src/` returns the struct definition
  (`platform/broker/policy.rs:91`) and exactly one construction
  (`space.rs:1721`), which is inside the `#[cfg(test)]` body of
  `dma_domain_attach_device`. So the optimistic evidence defaults in that
  literal — `downstream_port_translates_p2p: true`,
  `acs.peer_forwarding_disabled: Some(true)`, and every
  `unsafe_capabilities` field `Some(false)` (`space.rs:1732-1744`) — are not
  reachable from any production path. This was the second-highest-stakes cfg
  question after `B1_TEST_DEVICE_TREE`, since those defaults would make the
  §6.5 ACS/peer-group predicates pass vacuously.
- **The two `debug_assert!`s in the capability layer are not the only check for
  anything.** `space.rs:432` follows an explicit
  `if cnode.get(slot).is_some() { return Err(...) }` at `:417-419`, and
  `space.rs:2472` follows a scan for an empty slot performed under the same
  `CAP_SPACE` guard (`:2395-2400`). Compiling them out in release removes no
  enforcement. `rg -n 'debug_assert' kernel/src/cap/ kernel/src/dma_domain.rs
  kernel/src/platform/broker/` finds no others.
- **`fn test_*` in `kernel/src`** — there are ungated ones
  (`cap/mod.rs:52, 82, 109, 144`, `sched/mod.rs`, `sched/pi_selftest.rs`,
  `syscall/mod.rs:4681, 4791`), but they are private boot-time self-test bodies
  reached only through their module's `self_test()` entry point, not
  authority-granting backdoors. Reported as F-13 for the gating inconsistency,
  not as a capability bypass. The genuinely dangerous shape — a `pub`/
  `pub(crate)` helper that installs a capability or mutates a registry — is
  correctly gated: every `test_insert_cap` / `test_create_frame` /
  `test_create_notification` / `test_revoke_cap` / `test_slot_cap` in
  `space.rs:2477-2605` carries `#[cfg(test)]`, and `vm::reset_vm_authorities`
  is `#[cfg(test)]` too (`vm.rs:1114`).

**Other**

- **CDT `revoke` stack usage is not a stack overflow.** `revoke` puts two
  `[u32; MAX_CDT_NODES]` arrays (2 × 8 KiB) on the stack (`cdt.rs:137-141`),
  and it is called from inside `destroy_cspace`, which itself holds ~6 KiB of
  `heapless::Vec`s. That is fine: syscalls run on the per-thread kernel stack
  (`RSP0` is set to `tcb.kernel_stack_top`, `arch/x86_64/syscall.rs:476-478`,
  `:679-681`) and `scheduler::STACK_SIZE` is 128 KiB
  (`sched/scheduler.rs:30`). The 16 KiB per-core `CORE_KERNEL_STACKS`
  (`arch/x86_64/tss.rs:25`) would be too small, but it is only the pre-`set_rsp0`
  boot value.
- **TSS stack tops are computed correctly.** `RSP0` and every IST entry are set
  to `base + IST_STACK_SIZE`, 16-byte aligned, not to the array base
  (`arch/x86_64/tss.rs:94-110`) — no downward-growing stack starts below its
  buffer.
- **`Capability::mint` sub-range check.** The `IoPort`/`Interrupt` badge
  sub-range path enforces `child_start <= child_end` as well as containment in
  the parent range (`capability.rs:291-303`), so an inverted badge cannot mint
  an invalid range cap.
- **`UntypedMemory::retype` arithmetic.** `checked_mul` on `object_size * count`
  and `checked_add` on `aligned_watermark + total_size` against `size()`, with
  `size()` using `checked_shl` (`untyped.rs:82-84, 130-148`); the watermark is
  untouched on every rejection.

---

## Open suspicions (not verified to the standard of a finding)

These need either a dynamic repro or a reading of code I did not fully trace.
I am labelling them as suspicions rather than findings because I could not
complete the exploitation sketch the engagement rules require.

1. **`lookup_cap_in_cnode` is a guard-bypassing resolution funnel with no
   current caller** (`space.rs:377-401`). It treats the CPtr as a raw slot index
   in a caller-supplied `cnode_id`, skipping the guard match and the radix walk
   that `lookup_slot_cap` performs. It is `pub`, not `pub(crate)`, and not
   `#[cfg(test)]`. Today nothing in `kernel/src` calls it, so there is no
   exploit; the suspicion is that the next consumer to reach for it will
   silently opt out of guard checking. Recommend deleting it or gating it to
   tests.

2. **`park_preflight`'s refusal is zero-mutation only in the
   before-and-after sense.** It sets `dying = true` on each candidate vCPU's
   latch and releases them all on failure (`space.rs:3246-3336`). Between the
   set and the release, another CPU that takes the same latch observes
   `dying == true` for a vCPU whose teardown was refused. I did not trace every
   reader of `latch.dying` to see whether one of them makes an irreversible
   decision on it (e.g. refusing a `SYS_VCPU_RUN` and reporting a terminal
   state). If such a reader exists, a component can be tricked into believing
   its vCPU is dying by an unrelated CSpace's failed exit.

3. **`SYS_DMA_DOMAIN_GETFAULT` conflates "no fault recorded" with a generic
   failure.** Both return bare `u64::MAX` (`syscall/mod.rs:4512` for a missing
   CSpace root, `:4522` for `Ok(None)`), which is distinct from the typed DMA
   sentinels but not from each other. A caller polling for faults cannot tell
   "clean" from "your call was malformed". This is an ABI-clarity defect, not a
   memory-safety one; I could not construct a security consequence.

4. *(Resolved during the audit — moved to verified non-issues: the
   `MemoryDomainId` leak is real but fail-closed and not practically
   exhaustible, and the `expect` at `dma_domain.rs:113` cannot fire. The
   design consequence of the frozen domain generation is reported under
   F-10 instead.)*

5. **`CNODE_POOL` block-table exhaustion is a soft failure.** `alloc_slots`
   returns `None` when the 512-entry block table is full
   (`cnode.rs:60-62`), which turns into `CNode::new` → `None` →
   `"failed to create CNode (slots pool full)"`. Since each retyped CNode splits
   a block and `free_slots` coalesces only adjacent free blocks in one pass
   (`cnode.rs:97-109`), I suspect an unprivileged component can fragment the
   block table into a state where `create_root_cspace` fails for *new
   processes* while plenty of the 65536 slots remain free. I did not build the
   fragmentation sequence.

---

## Summary

| # | Severity | Targets | One line |
|---|---|---|---|
| F-1 | **critical** | 2, 3 | `destroy_cspace` never sweeps foreign CSpaces; LIFO CDT node-id reuse revalidates revoked caps against reallocated registry slots. No generation counter exists despite R0.6 §2.2 and ADR-0001-C. |
| F-2 | **critical** | 3, 8 | Rank-0 untyped free returns the whole physical range regardless of surviving or DMA-mapped frames carved from it → PMM double-free, and pages returned to the allocator while still mapped in a live `DmaDomain`. |
| F-3 | high | 3, 8 | `SYS_CNODE_REVOKE` runs no quiescence gate and no teardown pass, so §2.6's designated destruction trigger reclaims nothing: the domain object is orphaned unreclaimable, pinning frames and one of 16 registry slots forever. |
| F-9 | high | 7 | `clear_dma_attachment` re-arms single issuance without advancing any generation, so a detached attachment token stays byte-identical to the re-issued one. |
| F-14 | high (opt-in feature) | 5 | `THREADS[a]` ⇄ `THREADS[b]` cycle: the IPC fastpath walks the blocked queue taking **blocking** thread locks in queue order (`endpoint.rs:130`) while the context switcher takes them index-ordered (`scheduler.rs:1902-1909`) — and the fastpath side also holds `CAP_SPACE`. Gated on `pi-inheritance-order`, off by default. |
| F-4 | medium | 4 | `dma_domain_create` does not roll back the allocated domain object when CDT derivation fails, unlike `vm_create`. |
| F-5 | medium | 4 | New-object caps are minted with the full rights mask regardless of the creating authority's rights — `GRANT` amplification. |
| F-10 | medium | 7 | `issue_dma_attachment` never validates the presented `DmaDomainToken`, and the two `DmaDomainGeneration` minting sites disagree on the generation's meaning — "broker-token-bound" is not yet an enforced property. |
| F-11 | medium | 7 | `Failed` is documented terminal but launders to `Provisioned` via an unguarded `revoke_device`, re-arming every issuance flag; `bootstrap_devices` does step one automatically. |
| F-12 | medium | 9 | Three R0.6 refusal tests are vacuous, three are mislabeled, and five claimed properties (exact-unmap, `iova+len` overflow, rank order, the surviving-domain frame gate, stale-cap refusal) have no coverage. |
| F-15 | medium (opt-in feature) | 5 | `unlink_ordered_already_locked` writes the predecessor's link before its second `try_lock` can fail and never rolls it back — a contended unlink drops a still-blocked thread from the forward chain. Lost wakeup. |
| F-6 | low | 4 | `SYS_DMA_MAP` argument order: `abi.rs:110` and §2.6 disagree with the dispatcher (`frame_cptr`/`iova` transposed). |
| F-7 | low | 2 | `IoMem` objects live in the `frames` registry but `destroy_cspace` has no arm for them; entries leak permanently. |
| F-8 | low/info | 4 | The §4.3/§4.5/§4.6 fault chain has no production entry: `dma_domain_process_fault` has no caller and `DmaDomainObject::notification` has no writer. |
| F-13 | ~~low~~ **withdrawn** | 6 | ~~Boot-time capability self-tests run unconditionally in release and abort on `assert!`, while the equivalent A2 self-test is feature-gated.~~ REFUTED — see the correction at F-13; `run_bringup_self_tests` is `#[cfg(feature = "bringup-self-tests")]` (`main.rs:117`) and the feature is enabled by nothing. |
| F-16 | low / medium latent | 6 | `dma_domain_detach_device`'s cfg polarity is inverted: `iommu-program` refuses while the **default** profile removes the attachment record and clears the broker claim with no re-point proof. |
| F-17 | low (opt-in feature) | 6 | `debug_assert!` is the only check that the VT-d / AMD-Vi register window lies inside the mapped page, and the unmasked base is what gets stored and dereferenced. |

**Root causes, consolidated.** Three of the four most serious findings share two
root causes, and fixing those two closes them together:

1. **Object identity is a bare, reusable index.** `object_ref` with no
   generation (F-1), CDT node ids recycled LIFO with no generation (F-1), a
   physical-range reclaim decision made from a per-call heuristic instead of
   recorded parentage (F-2), and a `DmaDomainToken` whose freshness rests
   entirely on an id that a documented refactor would make reusable (F-10).
   R0.6 §2.2 and ADR-0001 option C both call for index-plus-generation; neither
   was implemented.
2. **There is exactly one object-reclaim trigger, and the ratified contract
   names a different one.** `destroy_cspace` is the only path that frees
   CDT-scoped objects, so `SYS_CNODE_REVOKE` — which §2.6 and §3.2 designate as
   *the* destruction trigger — reclaims nothing (F-3), and every path that drops
   the last cap without going through `destroy_cspace` strands its object
   (F-3, F-4, F-7).

A third theme, independent of R0.6 and confined to the opt-in
`pi-inheritance-order` path, is that the priority-ordered IPC fastpath uses
`try_lock` with slowpath fallback at six of its seven thread-lock sites and a
blocking `lock()` at the seventh (F-14), and rolls back none of its partial
queue mutations (F-15). The discipline is right; two sites did not get it.

A secondary theme runs through F-9, F-10 and F-11: the broker's token surface
uses **booleans where the contract says generations**. Single issuance is
`attachment_issued[i]` rather than an `Option::take` or a generation compare,
the domain binding is an unchecked copy-through, and `Failed`/`Revoked` are not
guarded states. None of it is exploitable today because A-18-a means nothing
calls it — which is exactly the window in which it is cheap to fix, and why I
reported it despite the advisory.

**What held.** The R0.6-specific enforcement logic itself survived every attack
I could construct: the perms-aware map rule and its `GRANT`-is-insufficient
clause, the rights masks and the `EXECUTE` prohibition at the single insert
funnel, the lifecycle state machine including the transient `Quiescing`
invariant and R-16-3, the A-16-5 teardown-eligibility gate, the
refuse-with-zero-mutation ordering of the `destroy_cspace` preflights, argument
validation and overflow handling, the intra-call teardown rank order, the CPtr
guard-walk bounds, the VM-authority tag domains checked in opposite directions
in the right places, and the `#[cfg(test)]` gating of `B1_TEST_DEVICE_TREE` and
of every optimistic `IommuAssignmentInput` default. The breaks are all in the
surrounding lifecycle plumbing that R0.6 composes onto — CSpace teardown, CDT
node recycling, untyped reclaim — and in the broker token surface the next phase
will depend on.

**Coverage and honesty about this audit.** Targets 1, 2, 3, 4 and 8 received the
depth the brief asked for and every finding under them is traced from a
user-reachable syscall to the breaking mutation. Targets 5, 6, 7 and 9 received
a systematic but not exhaustive pass. Target 5 turned up the one lock cycle in
the report (F-14) plus the ordering inversion that makes it reachable; the
remaining gap there is every reader of `latch.dying` (suspicion 2). Two
findings, F-14 and F-15, sit behind the opt-in `pi-inheritance-order` feature,
which I read but could not exercise. No finding was confirmed dynamically: the
environment has no Rust toolchain (`cargo`, `rustc` and `rustup` are all
absent, and `~/.cargo` does not exist), so the ~1057-test host suite could not
be run and the vacuous-test conclusions in F-12 are argued from the code paths
rather than demonstrated by deleting a guard and watching the test stay green.
That check is the decisive one for F-12 and I recommend running it.

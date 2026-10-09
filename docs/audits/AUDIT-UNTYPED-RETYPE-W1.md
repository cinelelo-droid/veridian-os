# AUDIT-UNTYPED-RETYPE-W1 -- untyped retype + object creation audit (records only)

Lane `w25-audit-untyped-retype`, branch `lane/w25-audit-untyped-retype`,
pinned at wave1/integration merge base
`7a7fc467e2e7a29397aa93afd598ce6d8d0e3abf`. RECORD-ONLY: zero
production bytes authored. Findings: `docs/tracku/reviews/w25-untyped-retype.md`;
lane card: `docs/tracku/AUDIT_UNTYPED_RETYPE_W1.md`; pins:
`kernel/tests/r01a-host/src/r_audit_untyped_retype.rs`.

This audit covers the ownership-conversion boundary at the bottom of the
capability tree: `SYS_RETYPE` -> `space::retype_into_slot` ->
`untyped.retype` (watermark carve) -> `retype_alloc` (registry object) ->
CDT edge (`derive_cdt_node` / `ensure_root_cdt_node`) ->
`insert_cap_slot`, plus the free-side machinery
(`free_untyped_object`, `free_frame_object`, `cap_owns_phys`,
`has_live_child_with_parent`) that keeps the boundary closed.

## Verdict

**0C/1M/1m/5n.** The funnel's accounting discipline is sound: the
watermark abort machinery heals every post-carve failure arm, the CDT
edge ordering is correct on both mint paths, revocation interplay is
serialized under `CAP_SPACE`, and the door bounds are derived from the
cap record rather than caller-widenable claims. Two substantive
findings: **F-UR-1 (M)** -- carved physical ranges reach userspace
unscrubbed (the unpatched sibling of the F-22-13 MAP_ANON zero); and
**F-UR-2 (m)** -- the per-domain bound is the untyped byte budget while
the objects land in shared global registries that a single 4 MiB
untyped can exhaust. Five n-class records follow (inverted diagnostic,
foreign-untyped overlap window, `new()` order guess, kernel-MMIO
reachability on the slot-20 foreign untyped, stale covered-devices
comment).

## Retype funnel (re-derived)

| step | site | what it does |
|---|---|---|
| door | `kernel/src/syscall/mod.rs:1803-1864` | `lookup_typed_cptr(rdi, Untyped, WRITE)`; `parse_cap_type(rdx)`; `count = r8` (`>0`); `object_size_bits = u8::try_from(r10)`; dest `rsi` = slot index into the caller's OWN root cnode (not a cptr walk); resolves `current_cspace_root`; calls the free fn under `CAP_SPACE`. |
| free fn | `kernel/src/cap/space.rs:14576-14603` | re-`cap_usable` on root + source under the hold; forwards `(source.cdt_node, source.cdt_gen)` as the parent edge. |
| funnel | `space.rs:2990-3237` | `slot_matches_handle` on root + untyped (generation-exact); `dest_slot = usize::try_from(dest_cptr)` + range/empty check on the ROOT cnode only; `validate_retype_request`; `target_phys = base + align_up(watermark, object_size)` (:3029); `total_size` checked_mul (:3032); `in_usable = is_address_in_usable_ram(target_phys, total_size)`; IoMem arm (:3043-3088) refuses usable RAM and requires declared-device coverage owned by the caller + `claim_capacity_free` preflight; non-IoMem arm (:3089-3093) refuses non-usable ranges; `pre_watermark` captured :3104; `untyped.retype` :3105; `parent_ref` stamped :3128-3132; `created_cap_rights` :3137; `retype_alloc` :3139 -> `abort_retype` on Err; `derive_cdt_node` :3157-3172 -> abort with the allocated object; covered arm installs + `bind_cap` with unwind; else arm `insert_cap_slot` -> revoke minted/derived edge + abort on Err. |
| carve | `kernel/src/cap/untyped.rs:161-209` | pure accounting: `CapType::Null` reject :167; `size_bits > 30` reject :173; `base % PAGE_SIZE` align :181; `object_size = 1<<size_bits`; `total_size = checked_mul` :187-189; `aligned_watermark` :192; `end <= size` via `checked_add` :193-198; `phys_base = base + aligned_watermark` :200; `watermark += ` :201. No scrubbing anywhere in the file (`write_bytes` count = 0). |
| alloc | `space.rs:3288-3353` | builds the registry object per admitted type: Endpoint/Notification/`CNode::new(size_bits,0,0)`/Tcb (retype-default `priority_configured: false`)/Frame `FrameObject{phys_base, pmm_order: None}`/IoMem; `_ => unreachable!`. |
| abort | `space.rs:3243-3257` | `clear_registry_object` on the allocated orphan, then `untyped.watermark = pre_watermark`. |
| edge | `space.rs:2357-2377` | `derive_cdt_node` checks `cdt.is_valid_at(parent_edge)` and derives under the source edge; `ensure_root_cdt_node` mints a root edge when the source is edge-less (foreign/fallback untypeds). |
| insert | `space.rs:2474-2551` | stale-gen tripwire; EXECUTE-family refuse (Vm-family/DmaDomain/SharedFrame); Authority-mask refuse; `minted_edge = cap.cdt_node == CDT_NODE_NONE`; `ensure_root_cdt_node`; `cnode.insert` Err -> `revoke(edge)` iff minted (F-CS-2 heal). |
| free-side | `space.rs:15794-15845` | `free_untyped_object`: `has_live_child_with_parent` -> `untypeds_pinned` (parent-pinned while any product lives); `PmmOwned` -> `PMM.free(base, order)` -- no scrub; `Foreign` -> pinned. |

## Scope / coverage table

The audit enumerates 10 files: 7 read whole, 3 read in enumerated
windows (the retype machinery and its free-side peers). Line counts are
live at the pin point.

| set | files | lines |
|---|---|---|
| `kernel/src/cap/untyped.rs` | 1 | 263 |
| `kernel/src/cap/cdt.rs` | 1 | 532 |
| `kernel/src/cap/mod.rs` | 1 | 178 |
| `kernel/src/cap/cnode.rs` | 1 | 248 |
| `kernel/src/cap/capability.rs` | 1 | 685 |
| `kernel/src/syscall/helpers.rs` | 1 | 658 |
| `kernel/src/mm/pmm.rs` | 1 | 1,246 |
| `kernel/src/cap/space.rs` (8 windows: :95-344, :2199-2551, :2723-3353, :5786-5941, :14576-14603, :14697-14731, :15787-15914, :16514-16655) | 1 | 1,723 |
| `kernel/src/syscall/mod.rs` (3 windows: :1803-1864, :1898-2010, :6561-6700) | 1 | 315 |
| `kernel/src/platform/device_tree.rs` (:100-160, `MmioWindow`) | 1 | 61 |
| **total** | **10** | **5,909** |

## Focus-area analysis

### 1. Split accounting -- checked clean

`untyped.retype` is pure accounting over `self.watermark`; the carve is
atomic because the caller holds `CAP_SPACE` for the whole funnel. The
defect the audit focus names -- failed child alloc after the watermark
moved (permanently skipped memory) -- is exactly what `pre_watermark`
(:3104) + `abort_retype` (:3243-3257) close: every post-carve Err arm
(registry-full `retype_alloc`, CDT `derive_cdt_node` failure, insert
failure on both the covered and else arms) routes through the abort,
which clears the orphaned registry object AND restores the watermark.
Verified all five arms; none bypasses abort.

Overlapping split ranges are impossible: `watermark` is monotone and
the carved phys is `base + align_up(watermark, object_size)` -- two
carves cannot coincide while both objects live. The alignment slack
between `watermark` and `aligned_watermark` is burned by design
(sanctioned leak, bounded by object_size).

Attacker-supplied arithmetic is defended end-to-end: `size_bits > 30`
rejected before the shift; `checked_mul` for `total_size`; `checked_add`
for the end bound; `count` pinned to 1 by `validate_retype_request` for
every admitted type (the `count > 1` path in `untyped.retype` is dead
via the door but internally sound). 2 MiB / 1 GiB carves stay aligned:
PMM blocks are buddy-aligned to their order (>= 4 MiB) and
`map_huge_page` additionally refuses a non-2 MiB-aligned phys
(`vmm.rs:1116`), so the misaligned-huge-leaf escape does not exist.
`reset()` (:216) is `#[cfg(test)]`-only.

### 2. Object-type discrimination -- checked clean (one message nit)

`validate_retype_request` (:2723-2795) whitelists exactly six types:
Endpoint/Notification (`size_bits=6`), CNode (`[4,12]`), Tcb (`11`),
Frame (`{12,21,30}`), IoMem (`{12,21,30}`); every other `CapType`
returns `"object type not supported by SYS_RETYPE"`. Kernel-only
classes (Untyped itself, VSpace, IoPort, Interrupt, Policy, Authority,
Vm, Vcpu, Gmem, DmaDomain, SharedFrame, VirtioDevice) are unreachable
through the door -- `parse_cap_type` admits the encoding but the
validator rejects the class. The usable-RAM discrimination is clean:
`is_address_in_usable_ram` (:14702-14731) is FULL CONTAINMENT
(`phys >= region.start && phys+size <= region.end` for some `Usable`
region, `checked_add` on the end); an IoMem retype requires
`!in_usable` plus declared-device coverage owned by the caller
(:3043-3088), and a non-IoMem retype requires `in_usable` (:3089-3093).
PMM-owned and foreign untypeds therefore mint disjoint object classes
by construction. The one nit is the inverted refusal message
(F-UR-3). Note the IoMem giant window consequence: a `{21,30}`-bit
IoMem carve makes `covered` hold up to 8 devices over a huge range --
the `MAX_RETYPE_COVERED_DEVICES` comment still claims "always exactly
one 4 KiB page" (F-UR-7).

### 3. Revocation interplay -- checked clean

The whole funnel runs under `CAP_SPACE` (the free fn locks it at
:14576); `SYS_REVOKE` takes the same lock, so retype-vs-revoke cannot
interleave. `derive_cdt_node` (:3157-3172) re-checks the source edge
with `is_valid_at` before deriving -- a stale/dead source edge fails
closed even though `slot_matches_handle` already validated the cap.
Products derive under the SOURCE edge, so revoking the untyped cap
cascades to every live product cap. "Parent freed while descendant
retype in flight" is structurally impossible: the descendant's mint is
atomic under the hold that the revoke also needs. `free_untyped_object`
additionally pins the untyped OBJECT while any registry object records
it via `has_live_child_with_parent` (:16643), so even after all caps
die the phys range does not return to the PMM until the products die.

### 4. Zeroing / initialization -- F-UR-1 (the finding)

Neither the PMM (`pmm.rs:888-1046`, `allocate`/`free` scrub nothing --
the only `write_bytes` in the file is the `0xFF` alloc-map bitmap init
at :856), nor `untyped.retype`, nor `retype_alloc`, nor `SYS_FRAME_MAP`
(:1898-2010) scrubs the carved range. A Frame cap minted over a
recycled untyped range maps live stale contents into the caller's
address space. The hazard class is already known and patched on the
sibling door: `SYS_VSPACE_MAP_ANON` zeroes with
`write_bytes(frame_ptr, 0, PAGE_SIZE)` at :6664-6673 citing exactly
this ("PMM hands out recycled frames whose stale contents would
otherwise leak"). Retype is the unpatched sibling. Partially-
initialized publication is handled: registry objects are constructed
complete before the cap stamps (the Tcb retype default carries
`priority_configured: false`, `bound_thread/dead_thread: None` --
a documented retype default that applies nothing until configured).

### 5. CDT edge creation -- checked clean

The edge is stamped onto the cap BEFORE insertion on both paths:
`derive_cdt_node` runs immediately after `retype_alloc` (:3157-3172)
and `ensure_root_cdt_node` covers the edge-less (foreign/fallback)
source. No edge is committed for an object whose construction failed
(`retype_alloc` Err aborts before any derive). On insert failure the
rollback is complete in both directions: `insert_cap_slot` revokes an
edge it minted itself (`minted_edge`, F-CS-2 heal), and the caller
revokes `new_cap.cdt_node` when a derived edge was already present
(:3223-3235, :3180-3220 unwind additionally calls `unbind_cap` and
removes the slot for the covered arm). The edge-vs-mint ordering is
correct.

### 6. Refcount / lifetime -- checked clean

`untyped cap revoked while splits outstanding`: the products' caps sit
on derived edges below the untyped cap's edge, so the revoke cascade
kills them; the untyped OBJECT stays pinned by
`has_live_child_with_parent` until the cascade completes, then frees.
`in-flight retype vs revoke`: same `CAP_SPACE` hold. Generation-exact
`ParentRef` (:104-112, `{index:u16, generation:u32}`) means a recycled
untyped slot can never be confused for a stale parent.

### 7. Door bounds -- checked clean

Every caller parameter is re-derived against the cap record: `rsi` is a
slot index into the caller's own ROOT cnode (bounded by
`dest_slot >= cnode.num_slots` and the occupied check, re-checked
inside `insert_cap_slot`); `count` must be `>0` at the door and `==1`
per admitted type; `object_size_bits` is `u8::try_from(r10)` then the
per-type whitelist; the requested window is bounded by the cap's real
extent (`aligned_watermark + total_size <= size()` inside
`untyped.retype`, using the CAP's `size_bits`, not caller arithmetic).
The only caller-widenable degree of freedom is WHICH slot/type within
the cap's budget -- the intended grant.

## Findings summary

See `docs/tracku/reviews/w25-untyped-retype.md` for full
file:line-anchored records.

| id | sev | site | shape |
|---|---|---|---|
| F-UR-1 | M | untyped.rs:161-209 -> space.rs:3327-3338 -> syscall/mod.rs:1898-2010 | carved phys never scrubbed; stale PMM contents (freed frames/untypeds of prior domains, boot residue) readable by any untyped-cap holder that retypes + maps; F-22-13 patched the MAP_ANON sibling only |
| F-UR-2 | m | space.rs:202-210 + :2222 | per-domain bound is untyped bytes; objects land in global registries (256 ep/notif/cnode/tcb); a 4 MiB bootstrap untyped exhausts the shared tables -> cross-domain object-creation DoS; no per-domain quota |
| F-UR-3 | n | space.rs:3091 | refusal message states the permission backwards |
| F-UR-4 | n (conditional) | space.rs:2896-2976 | slot-20 region untyped + slot-21 fb untyped have no cross-overlap check -> two independent watermarks can mint IoMem caps over the same phys page if the UEFI map nests them |
| F-UR-5 | n | untyped.rs:108-110 | `new()` derives `order = size_bits.saturating_sub(12)`; a wrong-order record poisons `free_untyped_object`'s PMM.free into a bounded pinned leak (self-test callers only, today) |
| F-UR-6 | n (conditional) | space.rs:2896-2946 | slot-20 foreign untyped covers whatever the firmware lists first; the fallback pins `0xFEC00000` (legacy LAPIC) verbatim -- undeclared-foreign minting reaches kernel-local MMIO for the SystemManager root |
| F-UR-7 | n | space.rs:171-173 | `MAX_RETYPE_COVERED_DEVICES` comment still claims "always exactly one 4 KiB page" -- stale vs validator's `{12,21,30}` |

## Recommended fix order

1. **F-UR-1** -- scrub on the FRAME_MAP/install side or the carve side.
   Cheapest correct point: `SYS_FRAME_MAP` (and the gmem install paths)
   before the first mapping, or `untyped.retype`/`retype_alloc` carve
   time. MAP_ANON already demonstrates the pattern; seL4 scrubs at
   retype for exactly this reason.
2. **F-UR-2** -- per-domain registry accounting (an `owner` count per
   table, or per-domain table slices) so the byte budget and the slot
   budget have matching scope; alternatively raise the effective bound
   by making untyped carve cost track the real scarce resource.
3. F-UR-3/F-UR-7 -- message/comment literals; zero-cost corrections.
4. F-UR-4 -- one `MmioWindow::overlaps` check between the slot-20 and
   slot-21 untyped ranges at root-cspace construction.
5. F-UR-5 -- drop `new()` or require the order argument.
6. F-UR-6 -- an opt-out list for kernel-owned MMIO windows on the
   foreign untyped, or leave sanctioned with an explicit comment.

## Limitations

- Static read-only. Allocation-pressure and interleaving claims are
  marked conditional where the mechanism depends on them (F-UR-4's map
  layout, F-UR-6's window contents). Nothing dynamic was run.
- `space.rs` was audited in the enumerated windows only -- the
  retype funnel, its helpers, and the free-side peers. The remaining
  ~15.5k lines (other doors, other object families) are out of scope.
- The CDT was audited only on the retype-side edges; the revoke-walk
  findings live in the prior PMM/CDT audit and are deliberately not
  re-reported.
- `is_address_in_usable_ram` relies on `BOOT_INFO`; with no boot info it
  fails closed for non-IoMem retypes but the untypeds themselves cannot
  be created without the map, so the no-map path is unreachable.

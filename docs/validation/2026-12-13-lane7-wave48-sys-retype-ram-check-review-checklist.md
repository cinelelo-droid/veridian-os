# Lane 7 (Security) — wave48 review checklist: Lane 6 `SYS_RETYPE` usable-RAM fix

Review criteria only. No code changed by this document, nothing merged
or pushed by the lane. Written before the fix lands, against
`orch47/lane7` tip `89d777c53` (wave46 base `b7e0cbf0c`), so the
reviewer judges the diff against properties fixed in advance — not
against whatever the diff happens to do. This is residual **R1** in
the wave48 threat model
(`2026-12-13-lane7-wave48-threat-model.md` §5), recorded there as
the single most security-sensitive pending change in the tree.
Owner split: Lane 6 writes the fix, Lane 7/8 review it against this
checklist, integrator merges only with every **must** item below
evidenced.

Status discipline, unchanged: a green host pin is TESTED, a serial
boot past bootstrap is BOOTED for that tree, neither is
INTERACTIVELY VALIDATED, and this checklist is not a review of a
fix that does not exist yet.

## 1. The blocker, as measured

Lane 6's first real TCG boot (bootloader → kernel → init spawn +
scheduler, serial-observed) stops in init IPC bootstrap:

```
[SYSCALL] SYS_RETYPE: Non-RAM/Reserved memory can only be retyped to normal kernel objects
[init-tx] endpoint retype failed
```

Mechanism, verified in this tree:

- `retype_into_slot` (`kernel/src/cap/space.rs:704-713`) computes
  the target range from the source Untyped's base + aligned
  watermark, then partitions on one predicate:
  `is_address_in_usable_ram(target_phys, total_size)`. `IoMem`
  requires the predicate **false** ("Usable RAM cannot be retyped
  to IoMem"); every normal object type (Endpoint, Notification,
  CNode, Tcb, Frame — the full `validate_retype_request` set,
  `space.rs:475-535`, all `count == 1`) requires it **true**.
- The predicate (`space.rs:1410-1423`) is true iff the whole range
  lies inside some BootInfo region labelled
  `MemoryRegionKind::Usable`. No other label counts, and absence of
  BootInfo is false (fail-closed).
- The bootstrap Untyped is not carved from a labelled region by
  hand; `create_root_cspace` (`space.rs:537ff`) allocates it from
  the PMM (`PMM.allocate(BOOTSTRAP_UNTYPED_ORDER)`), as it does the
  frame Untyped and the five agent-memory Untypeds. The PMM's free
  lists contain two provenances: `Usable` regions clipped against
  every non-Usable label and caller reservations at init
  (`kernel/src/mm/pmm.rs` init, G2 sorted clipping), and
  `BootloaderReclaimable` regions imported by the one-shot F-BH2-5
  reclaim pass (`pmm.rs:307ff`, `reclaim_bootloader_regions`),
  clipped against caller reservations **plus every label that is
  neither `Usable` nor `BootloaderReclaimable`**, sub-1 MiB
  excluded, second call a no-op.
- So a PMM allocation can legitimately land in reclaimed
  bootloader frames that BootInfo still labels
  `BootloaderReclaimable`. The predicate then calls PMM-owned RAM
  "non-RAM" and refuses the endpoint retype. The check is not
  wrong about the label; the label is stale about ownership. That
  distinction is the whole review.

The predicate has exactly one other caller, and the fix must keep
both doors consistent: `SYS_VSPACE_MAP_FRAME`
(`kernel/src/syscall/mod.rs:2969ff`) uses the same predicate to
require Frame caps for RAM pages and IoMem caps for MMIO pages,
and to select cacheability flags (PAT write-combining or
NO_CACHE|WRITE_THROUGH for non-RAM). A fix that teaches retype
"reclaimed is RAM" but leaves the map door calling the same page
MMIO — or vice versa — creates a type-confusion seam between
minting and mapping. Review both call sites in the same diff.

Two adjacent facts the reviewer must not lose:

- `create_root_cspace` also mints device-side Untypeds by hand:
  slot 20 from the **first non-Usable region in map order**
  (4 KiB at its base, fallback `0xFEC0_0000` if none), slot 21
  from the framebuffer. "First non-Usable" is not synonymous with
  MMIO — depending on map order it can be `Reserved`,
  `AcpiReclaimable`, `BootloaderReclaimable`,
  `KernelAndModules`, or `Framebuffer`. Whatever the fix does to
  the predicate, these Untypeds are the negative-test fixtures
  already in the tree (§4), and if the fix reclassifies any label
  they can carry, slot 20/21 behaviour changes with it.
- `UntypedMemory` (`kernel/src/cap/untyped.rs:16-24`) carries
  base, size_bits, watermark — **no provenance field**. Today the
  only thing distinguishing a PMM-owned RAM Untyped from a
  hand-minted device Untyped is the physical address, re-derived
  from BootInfo labels at retype time. That is the design tension
  the fix has to resolve, explicitly.

## 2. The invariant the fix must preserve

State it before reading the diff; the diff is correct only if all
of these still hold afterwards, for every caller, not just init:

1. **Partition.** Every physical range that can be retyped is
   classified exactly one way: RAM (normal objects + Frame caps,
   never IoMem) or device/reserved (IoMem only, never normal
   objects, never Frame). No range is both, no range reachable by
   a capability is neither-but-allowed, and classification of a
   range cannot change while a capability over it is live.
2. **Ownership, not label.** "RAM" means frames the kernel owns
   outright: PMM-imported `Usable` spans and PMM-reclaimed
   `BootloaderReclaimable` spans, in both cases after clipping
   against reservations and every other label. A BootInfo label
   alone is never sufficient evidence of ownership, and PMM
   allocation alone is never sufficient evidence that a range is
   not device memory — the fix must connect the two, not pick
   one and trust it blindly.
3. **Deny wins on overlap.** If a candidate range intersects any
   `Reserved`, `AcpiNvs`, `Mmio`, `KernelAndModules`,
   `Framebuffer`, un-reclaimed `AcpiReclaimable`, caller-reserved,
   or sub-1 MiB range, it is not RAM — even if it also lies inside
   a `Usable` or reclaimed span. Firmware maps overlap in the
   wild; the current predicate's "any Usable contains it" shape
   must not survive into the fix as "any RAM-ish label contains
   it" without the deny side.
4. **Whole-object containment.** The entire object range
   (aligned watermark … + total size) must be inside RAM for a
   normal retype, and entirely outside RAM for IoMem. Straddling
   a boundary in either direction refuses. Partial overlap is
   never rounded, clipped, or split.
5. **Refusal is atomic.** A refused retype publishes no
   capability, advances no watermark, leaks no registry/CDT/slot
   state (Lane 3's rollback work is the standard), and leaves the
   source Untyped exactly as reusable as before the call.
6. **No new authority.** The fix unblocks retypes that were
   always intended (normal objects from PMM-owned RAM). It must
   not let any holder retype a range they could not already name,
   mint IoMem over RAM, mint Frame/normal objects over device
   memory, or acquire cacheability/DMA properties the old
   partition denied them.

## 3. Fix shapes: acceptable, conditional, reject on sight

The reviewer does not get to demand a specific implementation,
but these shapes have known security postures. Anything outside
them needs its authority argument written in the commit, not
implied.

**Preferred — provenance recorded at mint time.** Record on
`UntypedMemory` (or an equivalent registry fact) whether the
range is PMM-owned RAM or device/reserved, set exactly where the
kernel creates the Untyped (`create_root_cspace` PMM allocations
vs slot 20/21 hand mints), immutable thereafter, and have retype
(and the map door, via the frame's provenance) consult the
recorded fact instead of re-deriving ownership from labels.
Review points: provenance cannot be forged or altered by copy,
mint, move, IPC deposit, or revoke (it is a property of the
object, not of the capability — check that derivation paths copy
the object reference, not a caller-supplied flag); nested Untyped
retype stays rejected (`validate_retype_request` has no Untyped
arm — keep it that way, or a RAM Untyped could spawn a
device-labelled child); every construction site of
`UntypedMemory` in the tree is enumerated in the diff and
classified, with a pin that fails if a new site appears
unclassified.

**Acceptable — PMM-owned range registry.** The PMM records the
exact spans it imported (init `Usable` clips + reclaim clips)
and the predicate becomes "range ⊆ PMM-imported spans ∧ range ∩
deny set = ∅". Review points: registry is written only by PMM
init/reclaim, never by syscall-reachable code; reclaim timing is
safe (predicate consulted before reclaim runs must still refuse
bootloader frames — they are not yet owned); spans are stored
post-clip, not as raw labels; memory cost and boot-time
complexity are bounded and stated; `verify_reservations` still
passes post-reclaim with the same reserved set.

**Conditional — label widening with clipping.** Treating
`BootloaderReclaimable` as RAM in the predicate is acceptable
**only** if the diff also proves the three things the label does
not: the reclaim pass has actually run before any such retype
can be attempted, the specific range survived reclaim clipping
(not merely sits inside the raw labelled region — excluded
sub-ranges, reservations, and sub-1 MiB parts must still refuse),
and deny-wins overlap (§2.3) is implemented. A bare
`kind == Usable || kind == BootloaderReclaimable` edit without
those proofs is a reject: it would bless bootloader frames the
PMM deliberately never imported, including any that overlap
kernel/reserved ranges the reclaim pass clipped out.

**Reject on sight:**

- Removing, cfg-gating, or debug-only-ing the predicate, or
  special-casing the bootstrap slot, init's cspace, a physical
  address, or the endpoint type to get past bootstrap. The next
  holder of a device Untyped inherits the hole.
- Trusting "the PMM allocated it" as the whole argument without
  provenance (§2.2): allocation proves the PMM *had* the frame,
  not that the frame is RAM — that is exactly what is under
  review if reclaim clipping ever regresses.
- Widening to `AcpiReclaimable`. The PMM never imports it (init
  clips it as a reservation; reclaim excludes it by name). ACPI
  tables may still be live. It stays non-RAM until a separate,
  reviewed ACPI-reclaim design says otherwise.
- Any change that lets `IoMem` mint over PMM-owned RAM, or lets
  the map door apply MMIO cacheability to a RAM frame or cacheable
  flags to a device frame.
- Silently reclassifying slot 20/21 Untypeds. If the fix changes
  what they can retype, that is an authority delta and must be
  named as one (§5).

## 4. Negative tests required (must)

Each row: attempt, expected result, and the mutation that must
not happen. Host pins in r01a style are the minimum; where the
predicate is a pure function over ranges, table-driven unit
coverage of the predicate itself is required in addition to
source-shape pins, because string pins cannot catch an
overlap-arithmetic regression.

| # | Attempt | Expected |
|---|---|---|
| N1 | Normal retype (each of Endpoint, Notification, CNode, Tcb, Frame) from Untyped over `Reserved` | Refuse, no cap, watermark unmoved |
| N2 | Same over `Mmio` | Refuse, as above |
| N3 | Same over `AcpiNvs` | Refuse |
| N4 | Same over `AcpiReclaimable` (never PMM-imported) | Refuse |
| N5 | Same over `KernelAndModules` | Refuse |
| N6 | Same over `Framebuffer` (slot 21 shape) | Refuse |
| N7 | Same over slot-20-shaped Untyped for each label it can carry | Refuse for every non-RAM label; if first non-Usable is `BootloaderReclaimable`, behaviour is whatever §3 decision says — pinned explicitly, not incidental |
| N8 | Same over `BootloaderReclaimable` range the reclaim pass clipped out (reserved overlap, other-label overlap, sub-1 MiB) | Refuse — label is not ownership |
| N9 | Same over `BootloaderReclaimable` before reclaim has run (or with reclaim disabled) | Refuse |
| N10 | Range straddling RAM/device boundary, both directions (starts in RAM ends in device; starts in device ends in RAM) | Refuse both |
| N11 | Range inside `Usable` but overlapping a `Reserved`/`Mmio` entry (overlapping firmware map) | Refuse — deny wins (§2.3) |
| N12 | `IoMem` retype from PMM-owned RAM, both provenances (`Usable` and reclaimed) | Refuse ("Usable RAM cannot be retyped to IoMem" or successor wording) |
| N13 | `Frame` retype from device Untyped, then map attempt | Refuse at retype; no Frame cap over device phys ever exists |
| N14 | Map-door confusion: IoMem cap over RAM phys via `SYS_VSPACE_MAP_FRAME`; Frame cap over MMIO phys | Refuse both; cacheability flags never cross |
| N15 | Overflow shapes: `phys + size` wraps, `region.start + region.size` wraps, watermark alignment wraps, `size_bits`/`count` at validation limits | Refuse, no wrap-into-RAM acceptance; checked arithmetic in predicate and target computation |
| N16 | Zero/undersized/oversized requests at the predicate boundary (`size == 0` if reachable, object larger than remaining Untyped, unaligned base) | Refuse or existing validation error; never a zero-size RAM blessing |
| N17 | Refusal atomicity: repeat N1 after refusal, then a legal retype from a RAM Untyped | Identical refusal; legal retype lands at the pre-refusal watermark (no leak, no skip) |
| N18 | Double-retype aliasing: two normal objects retyped over the same phys via watermark manipulation or revoke-and-retry | Impossible by watermark monotonicity (modulo Lane 3 rollback-on-refusal); pinned |
| N19 | Provenance forgery (if §3 preferred shape): copy/mint/IPC-deposit a device Untyped cap, retype normal object from the copy | Refuse — provenance follows the object, not the cap |
| N20 | BootInfo absent / empty map / entry_count clamped | Predicate false; normal retype refuses, IoMem path unchanged; no panic |

Positive controls (must, to prove the fix is not just a wider
refusal): endpoint retype from bootstrap Untyped whose base is
in reclaimed bootloader frames succeeds; same for CNode/Tcb/
Frame/Notification from PMM RAM of both provenances; IoMem
retype from a genuine MMIO Untyped still succeeds and maps with
MMIO cacheability; frame from reclaimed RAM maps cacheable via
Frame cap.

## 5. Authority-delta questions (must be answered in the commit)

1. Who can now retype what, that could not before — enumerated
   by holder (init root, minimal roots, agent-memory Untyped
   holders, slot 20/21 holders, any future second VFS-style
   client)? "Only init bootstrap" is a claim to prove, not
   assume: the predicate is holder-agnostic today.
2. Does any Untyped change classification (slot 20/21 above
   all)? If yes, is that intended, and who reviewed the new
   reach?
3. Is provenance (if recorded) part of the object, the cap, or
   the slot — and which derivation paths (copy, mint with
   reduced rights, move, IPC deposit, revoke cascade, cspace
   teardown/PMM return) were checked to preserve it?
4. What happens on revoke/teardown of a reclaimed-RAM Untyped:
   do frames return to the PMM exactly once, and can a returned
   frame be reallocated while a derived Frame/IoMem cap still
   names it? (Interaction with Lane 3 rollback and Lane 8
   wave25 IoMem-never-freed pins — re-run those pins.)
5. DMA/IOMMU: does reclassifying reclaimed frames as RAM change
   any DMA mapping eligibility, broker decision, or
   `verify_reservations` outcome? If the fix touches PMM spans,
   show the reservation self-test still passes post-reclaim.
6. Cacheability: confirm map-door flag selection follows the
   same classification as retype for both provenances, including
   the `FRAME_MAP_WC` PAT path.
7. Timing: can any retype run before PMM init, before reclaim,
   or concurrently with reclaim on another CPU? What does the
   predicate answer in each window, and is that answer
   fail-closed?
8. Error surface: refusal reasons remain distinguishable in
   serial (RAM-vs-device refusal vs validation vs exhaustion)?
   The current string ("Non-RAM/Reserved memory can only be
   retyped to normal kernel objects") reads backwards; fixing
   the wording is welcome, but serial fixtures/pins that match
   it must flip in the same commit, deliberately.

## 6. Evidence required to merge

- [ ] Diff reviewed against §2 invariant and §3 shape rules;
      reject-on-sight list explicitly cleared.
- [ ] §4 negative table implemented as pins/tests (host at
      minimum), each row named so a future regression points at
      the row it broke; positive controls green.
- [ ] Existing pins re-run, not just updated: lane8 wave25
      IoMem/refusal pins, wave27 size-bits pin,
      spawn_validation retype-door pins — flips, if any, are
      census flips with reasons, never silent string edits.
- [ ] `cargo check` kernel bare-metal (and hypervisor features
      if touched), r01a filtered retype/cap suites, then full
      r01a at integration; check-all 9 gates on the integrated
      tree.
- [ ] Serial evidence: TCG boot on the fixed tree proceeding
      past `setup_bootstrap_ipc_endpoint` — anchored markers,
      sidecar truthful about accel/cpu, log hash recorded.
      Timeout-idle (exit 124) after progress is evidence of
      progress, not a pass; claim exactly how far init got.
- [ ] No claim beyond evidence: BOOTED for that tree if serial
      shows it, INTERACTIVELY VALIDATED only with shell
      interaction observed, Linux/SMP/DMA not claimed.

## 7. Sign-off

| Role | Name/lane | Verdict | Evidence link |
|---|---|---|---|
| Author | Lane 6 | | |
| Security review | Lane 7 | | |
| Independent verification | Lane 8 | | |
| Integrator | | | |

A fix that boots but cannot fill this table has not closed R1;
it has moved it.

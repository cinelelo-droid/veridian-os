# rev-w25-corr-untyped-rev -- hostile re-verification of the corr-w25-untyped-rev merge (PR #761)

TIMESTAMP: 2026-10-09 UTC (merged-tree source re-derivation;
every claim recomputed against git objects and the live
sources at reviewed tip `714b7445f` -- no runtime evidence
claimed; this lane's claims are git-level and source-level
invariants, ledger bookkeeping, and paired suite runs)
RUNNER:    this review -- `git` (log / diff --name-only /
           show / rev-parse), source reads, python
           recounts at P1 / lane tip / merge-base, and
           `cargo test --manifest-path
           kernel/tests/r01a-host/Cargo.toml --lib
           <module>` at the reviewed tip.
BASE:      reviewed at merged tip `714b7445f` on
           `wave1/integration` -- the corr merge itself
           (PR #761; parents `7c714b46e` integration /
           `78ca93cd9` corr lane tip).
BRANCH:    rev/w25-corr-untyped-rev
PR:        rev-w25-corr-untyped-rev (base wave1/integration)
VERDICT:   REVISE -- 0c / 0M / 2m / 1n / 2nn
           (F-CUR-REV-1..5). All three healed shapes
           verified correct as designed within their
           disclosed scopes; the findings are one silent
           test-module decl loss carried into the tip
           (undisclosed graft authored at f290658c5), one
           AMD-IOMMU arm the F-UR-REV-1 registration
           never covers (already inside OPEN F-ACPI-1's
           scope), one red audit module the heal itself
           drifted while the integrator re-aimed its
           siblings, one carried abi-freeze marker
           cite-shape FAIL the gate absorbs, and one
           ledger clobber a POST-REVIEW upstream merge
           committed reverting the disclosed MERGED
           flips.

HOSTILE METHOD: nothing trusted from the lane's own docs.
The merge's parents were re-derived (`git log -1
--format=%P 714b7445f` -> `7c714b46e 78ca93cd9`); the
merge tree was diffed file-by-file against the lane tip
and every differing file classified as pure-union
carry-in (merge blob == P1 blob) vs integrator-touched
(merge differs from P1). Each integrator-touched file was
re-diffed to confirm the heal is one of the disclosed
set. The three healed shapes were re-derived from live
kernel/src text -- call-site ordering, guard-arm
membership, identity equality between the stamped
ParentRef and the live-children counter, quota
positioning vs watermark advance, chunk bound
arithmetic, and lock-hold disclosure. Every census cell
the integrator re-aimed was recounted from live text
under the suite's own conventions (wc_loc, ROWS block,
pub mod decl block, defect-site needles). The audit
module's lexical cells were recounted at P1, lane tip,
and merge-base to attribute the drift. TRACK-U row
integrity was verified by walking the ROWS block vs
ledger rows and the healed pin's live test count.
`tools/check-abi-freeze.sh` was re-run and its section-13
amendment rows spot-checked against real diff hunks (6
rows verified: merge-w19-vm-reset-op, ext-vcpu-init,
w25-dma-atomicity, w25-ipc-signal-gen, w25-sys2-vspace,
w25-sys2-atomicity) plus the ipc-fase5 cite-fix errata.

## Merge identity (attack surface 1)

Merge `714b7445f`, parents `7c714b46e` (P1, prior tip) +
`78ca93cd9` (P2, corr lane tip). Merge-base
`143c4ad8084b689fe4000ee69a5a4620e74653e2`. git 2.34.1
lacks `merge-tree --write-tree`; identity was derived by
per-file blob comparison.

Files differing merge-vs-lane-tip: 71.

- 63 files: pure union carry-ins -- merge blob identical
  to P1 blob (ambient lanes riding integration on the P1
  side). Not the lane's content, not graft.
- 8 integrator-touched files (merge differs from both
  sides on that path): all disclosed:

  | file | class |
  |---|---|
  | kernel/src/cap/space.rs | byte-identical to lane tip -- lane contribution, NOT integrator-touched (excluded from the touched set). |
  | kernel/src/main.rs | union -- vs P1 the diff is exactly the lane's 3-hunk `register_kernel_mmio_from_acpi(&tables)` call + comment; vs P2 it is the P1-side F-PCFX-REV-1 physdeny Result/push_deny heal. Clean 3-way union, both sides disclosed. |
  | .gitignore | disclosed junction -- union of the corr lane's own negations + P1-side ambient negations. |
  | TRACK-U-NATIVE-USERLAND.md | disclosed dedup -- merge keeps only the healed 11-tests `| w25-fix-component-parser |` row, drops P1's stale 10-tests duplicate; 6 integration rows + lane rows union-appended. |
  | docs/tracku/AUDIT_FINDINGS.md | disclosed ledger flips -- F-UR-REV-1/2/4 -> `MERGED (PR #761)`, F-CP -> `MERGED (PR #756)`, F-CPFX-REV-1 -> MERGED. |
  | kernel/tests/r01a-host/src/r_rev_w25_fix_untyped_retype.rs | disclosed census re-aim -- rows 1_176 / decls 1_388 / sites 1_205 / loc 168_443 / cap-scope 19_494. |
  | kernel/tests/r01a-host/src/r_audit_component_parser.rs | disclosed re-anchors -- F-CP rows -> `MERGED (PR #756)`, scope 12_702, InternalInvariant 7. |
  | kernel/tests/r01a-host/src/r_rev_w25_fix_component_parser.rs | disclosed re-anchors (F-CPFX-REV-2 heal inline). |
  | kernel/tests/r01a-host/src/lib.rs | junction -- but carries F-CUR-REV-1 below. |

Lane's own grant over merge-base: confined to
`kernel/src/cap/space.rs`, `kernel/src/main.rs`, and
records surfaces (docs/tracku/*, kernel/logs/*, lib.rs,
.gitignore, TRACK-U, two pin files).

UNDISCLOSED GRAFT: `pub mod r_urt_rev1;` exists at the
merge-base AND at the lane tip (:10554) but is absent at
P1 and at the merge. Git blame: dropped at f290658c5 (PR
#756 merge) where BOTH parents carried it -- a manual
junction-resolution loss carried through 7c714b46e into
714b7445f. F-CUR-REV-1.

## F-UR-REV-1 healed-shape verification (attack surface 2)

Registration site `space.rs:237-276`
(`#[cfg(feature="acpi")]`): bounded-32 dedup push
`if len != 0 && !windows.iter().any(|&w| w == (base,len))`
-- literal verified at merged tip. Sources covered:

- DMAR DRHD `register_base` pushes `(base, 0x1000)` gated
  `#[cfg(any(feature="iommu", feature="r02b-i1-logical-topology"))]`.
- HPET pushes `(mapping_page_start(), mapping_page_end_exclusive()-start)`
  -- faithful to `pre_if_hpet.rs:691-703 map_hpet_mmio`.
- MCFG pushes the full ECAM span `((end_bus-start_bus+1)<<20)`
  page-rounded -- covers `pci/ecam.rs:328 map_ecam_page`.

Ordering: `run_phase11a_probe` (main.rs:141, call site
:1792) invokes `register_kernel_mmio_from_acpi(&tables)`
BEFORE `cap::init()` (Phase 8) -- population precedes any
slot-20 foreign-untyped scan by construction. Single call
site; no earlier programming path touches DMAR/HPET/ECAM
before it.

Guard consult: slot-20 arm (space.rs:3043-3049) evaluates
`KERNEL_OWNED_MMIO.iter().any(...) ||
kernel_programmed_mmio_overlaps(candidate) ||
reserved_blocked || fb_range...` -- the dynamic table is
inside the refusal expression, not decorative.

Capacity: live registration sites = DMAR DRHD (1
aggregate) + HPET + MCFG + static IOAPIC/LAPIC = 17
provable distinct windows vs bound 32. `push` is
discard-on-full but the dedup predicate makes capacity
non-audible at 17.

COVERAGE GAP (F-CUR-REV-2, nn): the fn never reads
`tables.ivrs`. `amd_vi.rs:186 AmdRegs::map(register_base)`
programs the IVHD `iommu_base` (wired under
`iommu-program` via `iommu/mod.rs` discover_units;
`tables.ivrs` exists at main.rs:145). On AMD hosts the
slot-20 scan still admits a foreign untyped based on the
IOMMU register page. The corr lane's own FIX doc discloses
scope "DMAR/HPET/ECAM" and the broader firmware-MMIO
class is already OPEN as F-ACPI-1 (row names
`ivrs`/`iommu_base` among its bases) -- so this is a
scope-cut residual the merge discloses honestly, nn not n.
PCI endpoint BARs are a sibling member of the same OPEN
class.

## F-UR-REV-2 healed-shape verification (attack surface 3)

ParentRef identity (space.rs:3246-3309): stamped
`ParentRef::Untyped { index, generation: source_gen }` --
SAME (index, generation) pair written into
`self.frames[handle.id-1].parent` at :3586 (Frame) and
:3598 (IoMem) as the identity the `live_children` match
counts via `has_parent(parent_ref)` for
`CapType::Frame | CapType::IoMem`. Identity equality
verified literal-for-literal.

Quota positioning: refusal
`live_children.saturating_add(count) > registry_quota`
(:3305-3308, `registry_quota = MAX_REGISTRY_FRAMES / 4`)
fires BEFORE `untyped.retype()` (:3322) -- admit-before-
bump verified by byte-offset ordering inside
`retype_into_slot`.

Escape arms probed: (a) the claim path mints IoMem
through a separately bounded `MAX_CLAIM_IOMEM_MINTS` arm
-- not an unbounded bypass; (b) revoke frees slots
(decref then slot clear) -- live_children recounts by
has_parent so a freed slot can't under-count; (c)
parent-chain indirection: ParentRef is by-value
{index, generation} on the stamped slot, no indirection.
Healed shape verified exact.

## F-UR-REV-4 healed-shape verification (attack surface 4)

Chunk arm (space.rs:3364-3382, `#[cfg(target_os="none")]`,
Frame only): `let chunk = core::cmp::min(
FRAME_SCRUB_CHUNK_BYTES as usize, total_size as usize -
offset)` with `FRAME_SCRUB_CHUNK_BYTES: u64 = 2*1024*1024`
(:181) -- no single `write_bytes` exceeds 2 MiB. Loop
increments `offset += chunk`; termination = strict
subtract, no wrap.

Lock discipline: the scrub runs inside the single
`CAP_SPACE.lock()` hold spanning `retype_into_slot` --
chunking does not re-acquire (no stale-lock window: the
hold never releases mid-scrub). Observability: the
partially-scrubbed state is not observable because the
lock is held the whole time -- the carve/mint critical
section stays atomic to any holder of CAP_SPACE. Total
bound: disclosed in `FIX_W25_UNTYPED_RETYPE.md`
("Under-lock bound (F-UR-REV-4 / corr-w25-untyped-rev)"):
worst case 1 GiB at `object_size_bits == 30`, chunked not
split -- "the bound is accounted, not eliminated".
Honest disclosure; healed shape verified.

## Defect-pin flips (attack surface 5)

`r_rev_w25_fix_untyped_retype.rs` carries 3 defect pins
now asserting healed shapes; each needle is a real
literal in kernel/src at merged tip:

- rev1 (`defect_n_w25urx_rev1_kernel_owned_mmio_scope`):
  asserts DMAR/HPET/ECAM tokens inside the slot-20 guard
  or registration windows -- all found live (not prose).
- rev2 (`defect_n_w25urx_rev2_live_children`): asserts
  `CapType::Frame | CapType::IoMem` match arm +
  `MAX_REGISTRY_FRAMES / 4` quota literal -- both live.
- rev4 (`defect_nn_w25urx_rev4_scrub_bound`): asserts
  `FRAME_SCRUB_CHUNK_BYTES` / chunk / CAP_SPACE-lock
  disclosure -- live in space.rs + FIX doc.

SOFT-PIN OBSERVATION (no finding): rev3
(`defect_nn_w25urx_rev3_audit_anchor_stale`) is green
vacuously -- its needle is tag presence ("Re-aim
(post-fix-w25-untyped-retype") in the audit file, which
passes while the file's sibling cells drift (F-CUR-REV-3).
The pin asserts a weak shape, not the healed state.

## Census recounts (attack surface 6)

All recomputed live at the merged tip under the suite's
own conventions; every re-aimed cell the integrator
touched is honest:

| cell | asserted | recounted | verdict |
|---|---|---|---|
| TRACK-U `\| ` rows | 1_176 | 1_176 | true |
| lib.rs `pub mod ` decls | 1_388 | 1_388 | true (F-CUR-REV-1: the count is honest BECAUSE the decl is absent -- the defect is the module loss, not the cell) |
| defect-site census | 1_205 | 1_205 | true |
| kernel/src dir_loc (wc_loc) | 168_443 | 168_443 | true (+1 unterminated test.rs accounted) |
| arch/ | 20_185 | 20_185 | true |
| mm/ | 6_804 | 6_804 | true |
| cap-scope 8-file | 19_494 | 19_494 | true |
| audit-parser scope | 12_702 | 12_702 | true |
| InternalInvariant sites | 7 | 7 | true |

MISSED RECOUNT (F-CUR-REV-3, n):
`r_audit_untyped_retype.rs` was declared "Frozen:
byte-untouched" in the corr sidecar -- but the heal
itself drifted it. Three-tree attribution (P1 / lane tip
/ merge-base): 0 drift at P1 AND at merge-base; drift
present at lane tip AND at merge. The corr lane's kernel
delta authored the staleness; the integrator re-aimed
its siblings (r_rev_w25_fix_untyped_retype,
r_audit_component_parser, r_rev_w25_fix_component_parser)
and missed exactly this file.

- `defect_state_pins` (:266) anchors the pre-heal
  single-shot literal `write_bytes(frame_ptr, 0,
  total_size as usize)` -- live 0 occurrences at merged
  tip. RED.
- `lexical_recount_matches_doc`: scope_lines 5_902 exact
  at every tree (SCOPE_FULL 7 files + SCOPE_WINDOWS 11
  line-anchored slices), but 15 of 25 lexical cells drift
  identically at lane tip and merge vs 0 drift at P1 and
  merge-base: `watermark` 44v37, `unsafe {` 21v20,
  `.expect(` 18v17, `checked_add` 17v21, `saturating_`
  5v4, `size_bits` 70v66, `cdt_node` 30v19, `ParentRef`
  7v8, `phys_base` 13v8, `generation` 147v137, `revoke`
  44v37, `CAP_SPACE` 22v20, `PhysAddr` 42v38, `Err(`
  141v136, `Ok(` 74v72. RED. The defect_state_pins
  anchor literal `write_bytes(frame_ptr, 0, total_size as
  usize)` counts 1 at P1/merge-base -> 0 at lane tip /
  merge -- the heal authored the staleness.

Same class as F-CPFX-REV-2 (which the integrator healed
inline at this very merge) -- one file wider.

## TRACK-U dedup integrity (attack surface 7)

P1 carried 2 `| w25-fix-component-parser |` rows (stale
"10 tests" copy + healed "11 tests" copy). The merge kept
exactly one -- the healed version:
`grep -c '| w25-fix-component-parser |' TRACK-U` = 1 at
merge; the surviving row names "11 tests" and
`r_fix_w25_component_parser.rs` has 11 `#[test]` fns --
row vs live count agree.

No other lane row eaten: merge-vs-lane-tip ROWS comm
shows only +6 integration union rows + the lane's own
admits; every lane-side row present at P2 survives at
the merge. ROWS block count vs lib.rs decls consistent
at 1_176/1_388 recount above.

## Amendment drift (attack surface 8)

`bash tools/check-abi-freeze.sh` at merged tip: final
line PASS -- all 79 manifest-touching transitions since
gated manifest commit `3bb2feb4a4e3` amendment-covered;
frozen manifest `cmp -s` identical (provenance path).

Amendment rows spot-checked (6 of the latest section-13
rows, each naming real diff hunks verified against git):

- merge-w19-vm-reset-op: `body SYS_IRQ_CONTROL` -- real
  hunk.
- ext-vcpu-init: `body SYS_VM_VCPU_INIT` (manifest row
  94) -- real hunk.
- w25-dma-atomicity: `body SYS_VIRTIO_DMA_UNMAP` -- real
  hunk (2ab1e90cf).
- w25-ipc-signal-gen: `body SYS_SIGNAL` -- real hunk.
- w25-sys2-vspace: `body SYS_VSPACE_CREATE` +
  `body SYS_TCB_CONFIGURE` -- real hunks (ef498dc42).
- w25-sys2-atomicity: `body SYS_TCB_SUSPEND` + 7 IPC
  bodies + `body SYS_VSPACE_MAP_ANON` -- real hunks
  (18-drifted-row bake, consistent with the walk's
  count).

CARRIED DEFECT (F-CUR-REV-4, nn): the checker prints one
embedded FAIL line before its final PASS --
`FAIL (regen provenance @ 240cc1078e09): amendment
marker(s) cite evidence that does not resolve: decision
A-IPC5-1-ABSOLUTE-DEADLINE.md: | wording |`. The marker
pair (ABI-FREEZE-1.0.md:604-605 + manifest:1737-1738)
carries a `| wording |` cite shape the checker's cite
parser rejects; the amending rows were themselves
written to avoid that shape (the ipc-fase5 cite-fix
errata documents it). Authored Oct 1, ambient-carried
through this merge; non-fatal -- the gate's verdict is
still PASS. nn bookkeeping residual, not this merge's
authorship.

## Findings

| id | sev | finding | site | heal |
|---|---|---|---|---|
| F-CUR-REV-1 | m | `pub mod r_urt_rev1;` silently dropped at merge f290658c5 where both parents carried it -- r_urt_rev1.rs (834 lines, 11 `#[test]` fns) dead on disk while MODS admit (:12515), census `"r_urt_rev1.rs" => 91` (:14386), and the decl-block comment still claims it "LAST"; r_audit_merge21 (:289-293), r_audit_merge22 (:237-241), r_audit_merge23 (:246-254) decl pins all RED at the merged tip; the re-aimed decls cell 1_388 bakes the loss into the honest count | kernel/tests/r01a-host/src/lib.rs | restore the decl (junction resolution) |
| F-CUR-REV-2 | nn | `register_kernel_mmio_from_acpi` never reads `tables.ivrs` -- AMD-Vi IVHD `iommu_base` programmed via `AmdRegs::map` (amd_vi.rs:186, `iommu-program`) admits through the slot-20 scan on AMD hosts; disclosed scope is DMAR/HPET/ECAM and the class is already OPEN as F-ACPI-1 | kernel/src/cap/space.rs:237-276 | extend registration to `tables.ivrs` IVHD iommu_base |
| F-CUR-REV-3 | n | `r_audit_untyped_retype.rs` red at merged tip, drift authored by this lane's own heal: `defect_state_pins` anchors the dead single-shot `write_bytes(frame_ptr, 0, total_size as usize)`; `lexical_recount_matches_doc` 15/25 cells drifted (scope_lines still exact at 5_902); declared "frozen, byte-untouched" in the corr sidecar while the integrator re-aimed its siblings; the rev pin's F-UR-REV-3 pin is green only on tag presence | kernel/tests/r01a-host/src/r_audit_untyped_retype.rs | re-anchor the scrub literal to `frame_ptr.add(offset)` + recount the 15 lexical cells |
| F-CUR-REV-4 | nn | abi-freeze checker prints embedded `FAIL (regen provenance @ 240cc1078e09): amendment marker(s) cite evidence that does not resolve` -- `| wording |` cite shape at ABI-FREEZE-1.0.md:604-605 + manifest:1737-1738 predates the merge (Oct 1); final verdict still PASS | tools/check-abi-freeze.sh + conformance/abi-freeze-1.0.manifest.txt | heal the marker cite shape |
| F-CUR-REV-5 | m | post-review upstream merge 88370ea46 (PR #762, w25-audit-vmexit-dispatch) reverted the disclosed F-UR-REV-1/2/4 `MERGED (PR #761)` flips in AUDIT_FINDINGS back to the pre-#761 `corr queued \| OPEN` text -- byte-identical to the pre-#761 rows (stale-side union resolve); still reverted at tip 3e5ba6917 (PR #763 inherited it); the MERGED flips themselves are verified correct at the merge under review | docs/tracku/AUDIT_FINDINGS.md:368-371 | re-flip F-UR-REV-1/2/4 rows to `corr-w25-untyped-rev \| MERGED (PR #761)` |

## Own pins

`r_rev_w25_corr_untyped_rev.rs` -- 11 green
re-derivation/bookkeeping pins + 4 expected-red
`defect_*` pins asserting the corrected shapes
(F-CUR-REV-1 decl restored, F-CUR-REV-2 IVRS arm
registered, F-CUR-REV-3 audit re-anchored, F-CUR-REV-5
MERGED flips restored); F-CUR-REV-4 is ambient-carried
and rides the doc only.

EVIDENCE: kernel/logs/rev-w25-corr-untyped-rev/
(sidecar tails) + this doc. GATES: module-scoped
`cargo test --lib r_rev_w25_corr_untyped_rev` (expected
4 red defect pins) + `bash tools/check-abi-freeze.sh`
PASS + rustfmt own file + authored files US-ASCII.

PAIRED ATTRIBUTION: 3-tree recounts attribute every
finding to an authored commit (f290658c5 for
F-CUR-REV-1, the corr lane tip for F-CUR-REV-3, Oct 1
ambient commit for F-CUR-REV-4, upstream merge
88370ea46/PR #762 for F-CUR-REV-5); F-CUR-REV-2 is a
coverage gap inside an already-OPEN class.

POST-REVIEW TRAFFIC: wave1/integration advanced
714b7445f -> 3e5ba6917 while this review ran (upstream
merges PR #762 audit-vmexit-dispatch + PR #763
w25-fix-tlb-liveness). This lane rebased onto
3e5ba6917; junction conflicts (.gitignore, TRACK-U,
AUDIT_FINDINGS, lib.rs END decls) union-resolved
chronologically. The rebase surfaced F-CUR-REV-5: the
reviewed merge's own ledger flips were correct, but the
later #762 merge reverted them -- recorded here as a
post-review finding rather than a defect of the merge
under review.

RESIDUALS: PCI endpoint BARs / virtio MMIO windows are
kernel-consumed MMIO outside both KERNEL_PROGRAMMED_MMIO
and the disclosed heal scope -- already inside OPEN
F-ACPI-1. Soft-pin observation on the rev3 tag-presence
check folded into F-CUR-REV-3.

## Corrective addendum (corr-w25-cur-rev)

Append-only closure record for the two findings this review
left OPEN (F-CUR-REV-1 integrator-side, F-CUR-REV-3 healed
inline at merge, F-CUR-REV-5 healed inline at merge).

- F-CUR-REV-2 (nn): CLOSED -- `register_kernel_mmio_from_acpi`
  gains an `#[cfg(feature = "iommu")]`-gated IVRS arm:
  `tables.ivrs` parsed via `crate::acpi::ivrs::parse`, every
  IVHD `iommu_base` register page and each IVMD
  `memory_base`/`memory_length` window pushed into
  `KERNEL_PROGRAMMED_MMIO` through the same dedup'd,
  fail-closed push discipline as the DMAR arm; bound
  `MAX_KERNEL_PROGRAMMED_MMIO` grew 32 -> 48 for the proven
  33-window worst case. The defect pin
  `defect_nn_w25curx_rev2_ivrs_arm_unregistered` asserts the
  healed shape and flips green; the lane's only edits inside
  the review pin are tagged `Re-aim (corr-w25-cur-rev)`
  re-aims on the bound literal and the push-site census.
- F-CUR-REV-4 (nn): CLOSED -- the live cite shape was already
  demoted by `b88e748fc`; the residual
  `FAIL (regen provenance @ 240cc1078e09)` line is the same
  cell read out of `240cc1078e09`'s immutable committed
  bytes. Adjudicated by the section-13 record-class errata row
  `corr-w25-cur-rev` in `docs/ring0/ABI-FREEZE-1.0.md` plus a
  gated `--amend` manifest rebake (+1 row, zero other
  drift); the gate's final verdict remains PASS.

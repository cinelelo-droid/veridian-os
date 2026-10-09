# rev-w25-corr-vu -- hostile re-verification of the corr-w25-fix-vspace-ucv heals

TIMESTAMP: 2026-10-09 UTC (merged-tree source re-derivation;
interleaving algebra; no runtime evidence claimed -- this
window's claims are source-level invariants)
RUNNER:    this review -- `git` + source reads +
           `cargo test --manifest-path kernel/tests/r01a-host/
           Cargo.toml --lib r_rev_w25_corr_vu` +
           `bash tools/check-abi-freeze.sh`
BASE:      reviewed at merged tip
           `b4e44487a3c27cdbd51427ccf5f2e8adf642142a` on
           `wave1-integration` (dash) -- the corr merge
           `3e776e238` (PR #715, heal `4453a0a89`) is landed.
           NOTE: the remote carries BOTH `wave1/integration`
           (slash; tip 1f5e79d42, missing the merges) and
           `wave1-integration` (dash) -- this lane reviews the
           dash tip; the PR base stays the slash branch.
BRANCH:    rev/w25-corr-vu
PR:        rev-w25-corr-vu (base wave1/integration)
VERDICT:   REVISE -- 0C / 0M / 0m / 3n (F-CVU-REV-1..3)

HOSTILE METHOD: every claimed heal re-derived from the
merged tree by source read -- CAP-hold serialization algebra
on mark->commit->unmark vs destroy's consult/rescan/
tombstone; full lock-graph enumeration of the new
CAP->EDIT->THREADS[i] edge and every audited inverse;
all 21 `table_at_mut` call sites classified against the
doc's stated classes; a transitive panic-op walk from
SYS_VSPACE_CREATE through every fallible callee of
create_new_vspace; writer/reader interleave algebra on the
usercopy armed-window cells under single-writer TSO;
byte-level diff of the heal hunks for new defects; the
integrator's `successor_admits` re-aim checked against the
admit table's contents. Nothing trusted; where a claim
survives it is pinned, where it does not a defect_* pin
asserts the fixed state.

## VERIFIED (clean)

- REV-1 binder rescan (vmm.rs:2528-2535): SOUND.
  - Coverage: `(0..crate::sched::scheduler::MAX_THREADS)`
    iterates all 256 slots via `with_tcb_mut`; root +
    generation are written under the same per-slot lock
    (configure_user_thread scheduler.rs:4178/:4181), so the
    rescan reads the pair atomically per slot.
  - Race-closure: mark -> commit -> unmark all run inside
    SYS_TCB_CONFIGURE's single CAP hold (mod.rs:3380 /
    :3417 / :3428, both arms); destroy's pending consult
    (:2496), rescan (:2528) and tombstone (:2538) all run
    inside its own CAP -> EDIT hold (:2440-2441). CAP
    serializes the two holds completely: bind-first =>
    rescan sees the committed slot; destroy-first => the
    bind door's own registration consult under ITS CAP
    hold sees the tombstone and refuses before marking.
  - `!dying` admit is correct: a pending-exit reap re-
    drives destroy while its own dying incumbent occupies
    the slot (scheduler.rs:5489-5503), so requiring a live
    non-dying binding is the only non-deadlocking refusal;
    a dying slot's stale root is inert (never scheduled).
  - Refusal is real: `return Err("vspace still has live
    binders")` is a pre-tombstone Err honoring F-VMM-5;
    the door logs "VSpace retained" (mod.rs:2596) and the
    record survives for the next sweep/delete.
  - Lock graph: the new edge CAP -> EDIT -> THREADS[i] is
    leaf-legal. CAP -> THREADS[i] was already established
    (any_ipc_buffer_binding, SYS_TCB_CREATE bind_result
    mod.rs:2346-2357). Audited inverses: syscall fastpath
    takes CAP_SPACE/THREADS[i] by try_lock only under the
    current-thread hold (arch/x86_64/syscall.rs:514/:548);
    configure drops the slot before its CAP take
    (scheduler.rs:4187 <:4199); mark_dying nests
    THREADS->PENDING_EXIT one-way (:5406-5418);
    do_switch_inner's two-slot take is index-ordered.
    No cycle.
- REV-2: zero conflict-marker lines in
  TRACK-U-NATIVE-USERLAND.md -- pre-healed integrator-side,
  confirmed.
- REV-4 heal: create_new_vspace's own span is panic-free
  (:1817-1923); the new-PML4-unreachable arm frees the raw
  frame via `PMM.lock().free(new_pml4_phys, 0)` (:1835) --
  correct order-0 free before any tree exists; the
  kernel-PML4 arm reclaims via `reclaim_unregistered_
  vspace(new_pml4_phys)` (:1861) after the zero write, so
  the walk frees exactly the root (no half-reclaim); the
  telemetry-OOM arm already reclaimed the partial tree.
  Every caller handles None (door -> u64::MAX :4288).
- REV-5 heal: the confirm is a second Acquire load on the
  same cell (interrupts.rs:389) -- ordered after the bounds
  reads, unelidable; a changed recover forces `continue`;
  the 4-slot loop is bounded; publish order (bounds then
  recover, disarm clears recover first) is as documented
  (usercopy.rs:86-91/:99-102, copy_to_user :154-159/
  :167-170); cross-function straddles are always caught
  (the two copy fns publish different recover values).
- Integrator heal (b4e44487a): the rev pin file's END-decl
  assert re-aimed from the armed literal to
  `crate::successor_admits(last_mod)` -- honest
  supersession: the admit table (lib.rs:11306+) enumerates
  every real `pub mod` + ledger row, and both
  `r_corr_w25_fix_vspace_ucv` (:11805) and
  `| corr-w25-fix-vspace-ucv |` (:13731) are seated.
- Defect pins assert real state: all five
  `defect_*_vu_rev*` tests carry concrete mechanism needles
  or counts (rescan needles, conflict-marker lines, doc
  claim text, panic count, Acquire-load count) -- they flip
  green at the merged tip and are not vacuous.
- No NEW defect in the heal hunks: the rescan is the only
  new lock edge (leaf-legal, bounded 256-spin); no new
  panic-capable op; no weakened check; syscall/mod.rs hunk
  is comment-only.

## FINDINGS

- F-CVU-REV-1 (n): REV-3 residual -- `table_at_mut`'s doc
  now states the right serialization classes but the
  kernel-PML4 writer class is still under-enumerated.
  `map_mmio_region` (vmm.rs:262) and
  `rollback_mmio_installs` (:330) reach the RAW workers
  `map_page_install`/`rollback_install` under `VMM.lock()`
  (:241/:329) -- never a `*_no_flush` twin -- so "Kernel-
  PML4 writers are VMM.lock() callers of the *_no_flush
  twins" is falsified as a class statement; ecam.rs
  (:332/:344) IS a twin caller but absent from the listed
  sites (amd_vi.rs:581, intel_vtd.rs:1764,
  mm/mod.rs:176/181/336 only); the VMM self-test
  (:1986-2057) writes the kernel tree under VMM.lock()
  likewise unlisted. Mechanism remains sound -- VMM.lock()
  serializes every kernel-table writer and the trees stay
  disjoint -- the doc-grade enumeration is still false as
  written.
- F-CVU-REV-2 (n): REV-4 residual -- the door-path panic
  walk is not transitive-clean. `alloc_zeroed_table` still
  carries `.expect("Direct map overflow while zeroing page
  table")` (vmm.rs:1791), reachable from SYS_VSPACE_CREATE
  via the telemetry `map_page` (:1886) -> `map_page_install`
  -> `alloc_table_journaled` (:1767) chain. Same
  "unreachable with real PMM phys" caveat as the three
  healed sites, but the corr doc's "no user-triggerable
  kernel panic" claim is falsified one level deeper.
- F-CVU-REV-3 (n): REV-5 residual -- the confirm
  stabilizes only `usercopy_recover_rip`. Under a
  same-function disarm+rearm ABA (the republished triple is
  identical -- same copy fn, same labels), a reader can
  observe (recover=R, start=0 -- the clear or idle gap --
  end=E, confirm=R): the phantom window [0,E) admits any
  kernel rip < E for a wrong redirect (kernel-mode faults
  only; both consults gate `frame.cs & 3 != 3`,
  interrupts.rs:478/:555). Requires a four-way interleave
  spanning a remote CPU's whole disarm+rearm -- narrow, but
  the "torn triple is refused" claim is not literally
  closed; a triple compare or seq/epoch cell closes it.

## DEFECT PINS (expected-red, assert the FIXED state)

- `defect_n_cvu_rev1_writer_class_incomplete` -- the doc's
  kernel-PML4 class names the raw-worker callers or drops
  the universal for a mechanism-only claim.
- `defect_n_cvu_rev2_door_path_transitive_panic` -- zero
  panic ops inside `alloc_zeroed_table`.
- `defect_n_cvu_rev3_confirm_stabilizes_triple` -- the
  reader confirms all three fields or a seq/epoch guard
  exists.

## Corrective addendum (corr-w25-corr-vu)

Corrective lane `corr-w25-corr-vu` (branch `corr/w25-corr-vu`,
forked at `wave1-integration` tip `a31977f03` carrying this
review's PR-#717 merge) heals the three open findings; the corr
doc is `docs/tracku/CORR_W25_CORR_VU.md` and the corr pin
module is `kernel/tests/r01a-host/src/r_corr_w25_corr_vu.rs`
(8 tests).

| id | status | closure |
| --- | --- | --- |
| F-CVU-REV-1 | CLOSED | The kernel-PML4 writer bullet restates the true full set under `VMM.lock()`: the *_no_flush twins reached by amd_vi.rs:581, intel_vtd.rs:1764, mm/mod.rs:176/181/336, AND pci::ecam's map_ecam_page (the fourth, previously unlisted twin caller); the journaled raw workers `map_page_install`/`rollback_install` via `map_mmio_region` and `rollback_mmio_installs`; and kernel-tree `map_page`/`unmap_page` (the `self_test` map->write->unmap cycle), which take PAGE_TABLE_EDIT_LOCK internally. The VMM.lock()-serializes-every-accessor invariant and the disjointness statement stand verbatim. The frozen sibling pin forbids the literal `ecam.rs` inside vmm.rs, so the ECAM site is named by module path. |
| F-CVU-REV-2 | CLOSED | `alloc_zeroed_table` carries zero `.expect`/`.unwrap`: the direct-map checked_add arm is a `let Some(..) else` -- serial log, raw `PMM.lock().free(frame, 0)` (the frame is not yet a registered table tree, so no walk or journal applies), `return None`. `alloc_table_journaled`'s `.ok_or("page table OOM")?` propagates the failure through `map_page_install` to the telemetry arm and every other caller -- the F-SYS2-4/F-VU-REV-4 shape one level deeper. Zero panic sites door-reachable from SYS_VSPACE_CREATE. |
| F-CVU-REV-3 | CLOSED | `usercopy_redirect_target` binds the first-read triple to locals (recover, then bounds -- the frozen order) and the confirm now re-loads start AND end AND recover under ordered Acquire in publication order (bounds first, recover last -- matching the arm sequence). Any field mismatch `continue`s past the record; `return Some(recover_rip)` only rides a full-triple match. The seq/epoch-cell alternative is forbidden by the frozen `corr_rev5_recover_confirm_reread` pin and the frozen CpuLocal layout, so the triple-compare arm was the legal pick. Cell layout and GS offsets untouched. |

Defect pins: `defect_n_cvu_rev1_writer_class_incomplete`,
`defect_n_cvu_rev2_door_path_transitive_panic`, and
`defect_n_cvu_rev3_confirm_stabilizes_triple` flip green under
this lane's heals -- module filter `r_rev_w25_corr_vu` runs
14/14 at lane head.

# rev-w25-fix-vspace-ucv -- hostile review of the w25-sys2-vspace + w25-ucv-aliasing kernel-fix merges

TIMESTAMP: 2026-10-08 UTC (merged-tree source re-derivation;
git surgery for scope/grant; no runtime evidence claimed --
this window's claims are source-level invariants)
RUNNER:    this review -- `git` + source reads +
           `cargo test --manifest-path kernel/tests/r01a-host/
           Cargo.toml --lib r_rev_w25_fix_vspace_ucv` +
           `bash tools/check-abi-freeze.sh`
BASE:      the two merges land only on `wave1-integration`
           (dash): 1377e7e12 (PR #711, w25-sys2-vspace) and
           a5986f5bd (PR #712, w25-ucv-aliasing); reviewed at
           merged tip `8c72766ae1ca1a1327a7b923f430c0e61baf2705`
           = dash tip = slash-tip 1f5e79d42 + P1 + P2 +
           integrator heals + audit-ledger graft. NOTE: the
           remote carries BOTH `wave1/integration` (slash;
           tip 1f5e79d42, missing the merges) and
           `wave1-integration` (dash) -- this lane reviews the
           dash tip, which is what the PRs actually merged into.
BRANCH:    rev/w25-fix-vspace-ucv
PR:        rev-w25-fix-vspace-ucv (base wave1/integration)
VERDICT:   REVISE -- 0C / 0M / 3m / 2nn (F-VU-REV-1..5)

HOSTILE METHOD: every claimed closure re-derived from the
merged tree by source read -- alloc-list vs free-list
arithmetic on create_new_vspace/reclaim_unregistered_vspace;
lock-order enumeration against the established order
CAP_SPACE -> PAGE_TABLE_EDIT_LOCK -> leafmost (documented
in vmm.rs:2397-2402); call-site census of every
table_at/table_at_mut user; interleaving algebra on the
VSPACE_BIND_PENDING mark/commit/unmark vs the TCB_DELETE
last-binder scan; cast/entry-point grep for F-PU-2; field
order + reader order for F-PU-3; git name-only diffs for
grant scope; sibling-PR CI matrix for the ambient claim.
Nothing trusted; where a claim survives it is pinned, where
it does not a defect_* pin asserts the fixed state.

## VERIFIED (clean)

- F-SYS2-3 reclaim order: `reclaim_unregistered_vspace`
  (vmm.rs:2766-2867) is destroy_vspace's free walk minus the
  registry/tombstone/active checks -- same
  CAP_SPACE -> PAGE_TABLE_EDIT_LOCK holds, same 0..256 PML4
  user-half iteration, same `cap_space.cap_owns_phys` leaf
  skip, same TELEMETRY_USER_VA skip, same deepest-first
  leaf->pt->pd->pdpt->PML4 frees. Refuses Registered roots
  (fail-closed). The create-time alloc list -- PML4 frame +
  the telemetry-chain intermediate tables via
  new_for_process().map_page() + the kernel-owned
  TELEMETRY_PHYS_FRAME (mapped, never owned) -- is exactly
  what the walk frees; zero frames leak.
- F-SYS2-4 telemetry rollback: the `.expect` on the
  telemetry map is gone -- `.is_ok()` + `!telemetry_mapped`
  -> `reclaim_unregistered_vspace(new_pml4_phys)` ->
  `return None`. Every caller handles None: the door's
  `None =>` arm -> u64::MAX (mod.rs:4246), consumer.rs
  `ok_or`, the vmm self-test `let Some(..) else`.
- F-SYS2-2 machinery: VSPACE_BIND_PENDING is
  `[Option<PhysAddr>; 16]` under a leafmost Mutex
  (vmm.rs:2198-2232); mark inside TCB_CONFIGURE's CAP hold
  (mod.rs:3340), mark-fail arm drops `_cap_space` then
  releases the provisioned stack then returns u64::MAX;
  unmark at :3388 runs on BOTH configure Ok and Err arms
  (no leaked mark); destroy's consult at vmm.rs:2458 sits
  inside CAP->EDIT before the tombstone. No deadlock:
  single leafmost lock, acquired only under an existing CAP
  hold, never held across THREADS.
- F-PU-2: zero `as *mut InterruptFrame`/`*mut InterruptFrame`
  in kernel/src. `mov rdi, rsp` + `call interrupt_dispatch`
  exactly once in idt.rs (sole entry); dispatch + #GP/#PF
  take `&mut InterruptFrame` and rewrite `frame.rip` through
  it; read-only callees keep `&`. The frame lives on the
  interrupted stack -- the `&mut` has real exclusivity.
- F-PU-3: UsercopyRecoveryCell is repr(transparent) over
  AtomicU64 (syscall.rs:8-64); offset_of! pins 16/96/104 +
  size 112 (syscall.rs:276-283); both copy fns publish
  gs:[96] then gs:[104] then gs:[16] (bounds-before-recover)
  and disarm recover-first on both exit labels; the reader
  Acquires recover before bounds; scan iterates all 4 CPUs
  (F-ARCH-1-6 intact); B-011's `assert_eq!(cell, 0)`
  sibling asserts compile via PartialEq<u64>/Debug Relaxed
  impls.
- F-PU-4 split: 17 `Self::table_at(` shared sites + 21
  `Self::table_at_mut(` mut sites = the claimed 38; every
  mut site writes (map/unmap/reprotect/shootdown-retry
  install + rollback); inspect_page/translate/audit read
  through `table_at` only.
- Re-aims: r_ipc_fase1..6 END-decl chains carry BOTH
  `/* Re-aim (w25-sys2-vspace) */` and
  `/* Re-aim (fix-w25-ucv-aliasing) */` admits with both
  decl literals; r_arch_corr.rs:284, r_arch_audit1.rs:399,
  r_mm_audit1.rs:337 carry tagged ucv re-aims.
- Grant scope (git diff --name-only at the merged tip):
  P1's kernel/src delta is EXACTLY mm/vmm.rs +
  syscall/mod.rs; P2's is exactly interrupts.rs + idt.rs +
  syscall.rs + usercopy.rs + vmm.rs -- idt.rs was disclosed
  grant-adjacent by the lane; no other kernel/src file
  touched.
- CI ambient claim: sibling merged PR #709 shows the
  identical 0/18 wall -- the failure is infra
  (BlobNotFound job logs on every lane), not lane signal.

## FINDINGS

- F-VU-REV-1 (m): F-SYS2-2 residual -- the window is
  narrowed but NOT closed. The delete arm's last-binder scan
  (mod.rs:2548-2555) runs under NO lock; destroy_vspace
  takes CAP->EDIT separately. A TCB_CONFIGURE that marks,
  commits (tcb.vspace_root write under THREADS outside CAP,
  scheduler.rs:4113), and unmarks ENTIRELY inside the
  scan->destroy gap escapes both mechanisms: the scan ran
  before its commit, the unmark cleared before destroy's
  consult. The dangling `tcb.vspace_root` on freed tables is
  still mintable -- downstream readers stay fail-closed via
  generation-exact Destroyed reads, but the lane's "can no
  longer be minted" claim is false.
- F-VU-REV-2 (m): TRACK-U-NATIVE-USERLAND.md carries live
  conflict markers committed by the #712 union merge
  a5986f5bd: `<<<<<<< HEAD` :1564, `||||||| 1f5e79d42`
  :1566, `=======` :1567, `>>>>>>> pr-712` :1569. Both lane
  rows survive inside the residue; the integrator healed
  lib.rs + .gitignore (d4fa290bb) but missed the ledger.
- F-VU-REV-3 (m): F-PU-4's coverage claim is false as
  written. table_at_mut's doc asserts every caller runs
  under PAGE_TABLE_EDIT_LOCK "taken by ... or the ecam.rs
  caller of the *_no_flush twins" -- but amd_vi.rs:581,
  intel_vtd.rs:1764, and mm/mod.rs:176,181,336 call
  map_page_no_flush under VMM.lock() or bare, never EDIT.
  Mechanism still sound (all kernel-PML4 writers serialize
  on VMM.lock(); process-PML4 writers on EDIT) -- the stated
  claim is incomplete and misleads.
- F-VU-REV-4 (n): F-SYS2-4 residual -- three
  `.expect("...Direct map overflow")` panics survive inside
  create_new_vspace (vmm.rs:1826, :1830) on checked_add
  arms: unreachable with real PMM phys, but still panics on
  a user door path.
- F-VU-REV-5 (n): F-PU-3 residual -- the cell gives
  per-FIELD atomicity, not per-RECORD. A reader straddling a
  disarm+rearm can tear a triple across two arm epochs
  (bounds of arm N+1 + recover of arm N); there is no
  sequence guard or re-read to detect it.

## DEFECT PINS (expected-red, assert the FIXED state)

- defect_m_vu_rev1_bind_window_still_mints -- green when a
  destroy-intent consult lands in the configure CAP hold OR
  a binder rescan lands inside destroy_vspace's hold.
- defect_m_vu_rev2_tracku_conflict_markers -- green when
  TRACK-U carries zero conflict-marker lines.
- defect_m_vu_rev3_edit_lock_coverage_claim -- green when
  the *_no_flush twins take EDIT internally OR the doc
  claim names the VMM.lock() serialization honestly.
- defect_n_vu_rev4_door_expect_residue -- green when
  create_new_vspace has zero .expect/.unwrap.
- defect_n_vu_rev5_torn_triple_across_rearm -- green when
  the reader re-loads recover after bounds or a seq field
  guards the record.

## Corrective addendum (corr-w25-fix-vspace-ucv)

Corrective lane `corr-w25-fix-vspace-ucv` (branch
`corr/w25-fix-vspace-ucv`, forked at this review's merge `bae339c7d`)
heals the four open findings; the corr doc is
`docs/tracku/CORR_W25_FIX_VSPACE_UCV.md` and the corr pin module is
`kernel/tests/r01a-host/src/r_corr_w25_fix_vspace_ucv.rs` (8 tests).

| id | status | closure |
| --- | --- | --- |
| F-VU-REV-1 | CLOSED | `destroy_vspace` rescans the THREADS binder set under its own CAP_SPACE -> PAGE_TABLE_EDIT_LOCK hold (after the bind-pending consult, before the tombstone), refusing on `vspace_root == root && vspace_generation == generation && !tcb.dying`. A commit before the rescan is observed by the slot-lock-serialized read; a commit after it still carries the mark the consult refused. `CAP -> EDIT -> THREADS[i]` adds no cycle (THREADS stays the leaf rung). |
| F-VU-REV-2 | CLOSED | Already healed integrator-side before this lane branched (the #710 union removed the TRACK-U conflict markers); verified green at base and re-verified at LANE_HEAD -- zero marker-leading lines stand. |
| F-VU-REV-3 | CLOSED | Doc-honesty arm: `table_at_mut`'s comment now enumerates the true per-class contract -- process trees under PAGE_TABLE_EDIT_LOCK in the map/unmap/reprotect family, the kernel PML4 under VMM.lock() callers of the *_no_flush twins (amd_vi.rs:581, intel_vtd.rs:1764, mm/mod.rs:176/181/336) -- and states the same-table disjointness invariant. API untouched; no same-table cross-hold gap found in the audit. |
| F-VU-REV-4 | CLOSED | `create_new_vspace` carries zero `.expect`/`.unwrap`: the new-PML4 arm frees the raw frame via `PMM.lock().free` and returns None; the kernel-PML4 arm rolls back via `reclaim_unregistered_vspace` + `return None` (the F-SYS2-4 shape). No user-triggerable panic on the VSPACE_CREATE door. |
| F-VU-REV-5 | CLOSED | `usercopy_redirect_target` re-loads `usercopy_recover_rip` (Acquire) after the bounds pair and `continue`s past a record that changed across the read pair -- the torn triple is refused. Cell layout and GS offsets untouched. |

Defect pins: `defect_m_vu_rev1`, `defect_m_vu_rev3`,
`defect_n_vu_rev4`, `defect_n_vu_rev5` flip green under this lane's
heals; `defect_m_vu_rev2` was green at base (integrator heal) and
stays green -- module filter `r_rev_w25_fix_vspace_ucv` runs 15/15.

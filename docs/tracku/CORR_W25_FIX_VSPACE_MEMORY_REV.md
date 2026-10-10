# CORR-W25-FIX-VSPACE-MEMORY-REV -- corrective leg for rev-w25-fix-vspace-memory

Lane `corr-w25-fix-vspace-memory-rev`, branch
`corr/w25-fix-vspace-memory-rev`, PR base `wave1/integration`.
Branched off the wave1/integration tip `e048ebb81` (which carries the
review merge itself -- PR #786, `rev-w25-fix-vspace-memory`).

Review doc: `docs/tracku/reviews/w25-fix-vspace-memory.md`
(verdict REVISE -- 0c/0M/2m/1n). This lane heals F-VSM-REV-1,
F-VSM-REV-2, and F-VSM-REV-3 -- all three open production findings.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_fix_vspace_memory_rev.rs`
(10 tests). Sidecar:
`kernel/logs/solo-integration/corr-w25-fix-vspace-memory-rev.cmd.txt`;
gate logs `kernel/logs/corr-w25-fix-vspace-memory-rev/`.

## F-VSM-REV-1 (m) -- prior_arm omits the arm epoch

The F-VS-5 save/restore in `copy_from_user` and `copy_to_user`
covered three of the four armed cells -- gs:[16] (recover RIP),
gs:[96], gs:[104] -- but not gs:[136], the F-FE-9 per-arm
`usercopy_arm_epoch`. A nested copy on the same CPU stamped its own
epoch into [136], restored the outer triple, then its own exit
`disarm_stale_slots(E_self)` CAS-matched the still-E_self slot and
cleared the just-restored outer arm -- deterministically, on every
same-CPU nested copy, leaving the outer `rep movsb` unarmed.

Heal: `prior_arm` is a quad -- `(0u64, 0u64, 0u64, 0u64)` snapshots
gs:[16]/[96]/[104]/[136] before the arm; the restore writes the epoch
cell right after the recover cell so the slot's epoch flips from
E_self to the outer epoch inside the same store sequence (epochs are
strictly increasing, so the restored value can never CAS-match this
copy's own sweep). `disarm_stale_slots(arm_epoch)` still runs exactly
once per copy, now provably blind to the just-restored arm.

Verified by `corr_rev1_prior_arm_carries_epoch`; the review pin's
`defect_m_vsm_rev1_prior_arm_misses_epoch` is green at the lane head.

## F-VSM-REV-2 (n) -- unmap-Err discards outside the named seven

The F-VS-2 retry/pending contract covered seven named teardown sites,
but four more unmap-Err legs stayed uncovered: the initramfs
rollback's `let _ = vspace.unmap_page(...)` silently dropped the
outcome; `delete_thread`'s stack-unmap Err arm and
`release_provisioned_user_stack`'s Err arm logged-and-leaked with no
re-drive; the `SYS_VSPACE_MAP_ANON` rollback's `Err(_)` printed and
rolled on.

Heal: every site now rides the F-VS-2 contract. Each Err arm
destructures `UnmapError::ShootdownFailed(phys, e)` to name the
cleared frame + error, then re-drives
`PageTableManager::retry_vspace_shootdown(root, va)` once under the
same page-table edit hold. A proven retry falls through to the
ordinary reclaim (the shootdown is now proven, so the frame free is
justified); a persistent wedge retains the frame with a loud print --
never freed unproven, never a silent drop.

Verified by `corr_rev2_loader_rollback_retries`,
`corr_rev2_delete_thread_redrives`,
`corr_rev2_release_provisioned_redrives`, and
`corr_rev2_map_anon_rollback_redrives`; the review pin's
`defect_n_vsm_rev2_unmap_outcome_discards` is green at the lane head.

## F-VSM-REV-3 (m) -- table frames freed before the shootdown

The F-VS-7 upward reclaim freed emptied PT/PD/PDPT frames via
`pmm.lock().free` inside `unmap_page_no_flush` -- BEFORE
`unmap_page`'s acknowledged `flush_vspace_invalidations_batched`, and
they stayed freed on `ShootdownFailed`. A remote CPU holding a cached
non-leaf structure entry could walk a freed/reissued frame (same
class as F-VS-2: a frame returned while remote consultation is
unproven).

Heal: the walk is `unmap_page_no_flush_deferred` -- it collects each
emptied table frame into a `DeferredTableReclaim` (capacity 3 =
PT+PD+PDPT, structural) instead of touching the PMM. `unmap_page`
drains the list to the PMM only after the batched shootdown returns
`Ok`, and calls `retain_unproven` on `ShootdownFailed` -- entries
stay cleared, frames stay owned-but-leaked, never reissued unproven.
The `map_huge_page`/`map_gigantic_page` rollback legs call
`retain_unproven_unminted`: frames this install's journal minted stay
the rollback's to restore/free (no double-dispose), and the rest are
retained. A same-signature `unmap_page_no_flush` wrapper retains
unconditionally for callers with no reclaim sink -- the direct-map
ECAM leg it serves collects nothing under the `pml4_idx < 256` gate,
and its frozen call site is unchanged.

Verified by `corr_rev3_deferred_table_reclaim`; the review pin's
`defect_m_vsm_rev3_table_free_before_shootdown` is green at the lane
head.

## Discipline kept

- Zero edits to the review pin, the audit pin, and the fix pin
  (frozen surfaces, asserted byte-identical inside the lane
  window by `corr_defect_pins_verbatim` + `corr_window_scope`).
- The findings ledger rows F-VSM-REV-1..3 were updated in place
  (assignee cell `corr pending` -> `corr-w25-fix-vspace-memory-rev`);
  status stays OPEN -- the integrator flips to MERGED.
- The review doc delta is append-only: a
  `## Corrective addendum (corr-w25-fix-vspace-memory-rev)` section
  at END carrying the CLOSED table; zero edits to the findings.
- Production bytes are confined to the granted six files:
  `kernel/src/mm/usercopy.rs`, `kernel/src/loader/mod.rs`,
  `kernel/src/sched/scheduler.rs`, `kernel/src/syscall/helpers.rs`,
  `kernel/src/syscall/mod.rs`, `kernel/src/mm/vmm.rs`. (The
  deferred-reclaim wrapper preserves `unmap_page_no_flush`'s
  signature exactly, so `kernel/src/pci/ecam.rs` needed no edit.)
- The MAP_ANON rollback heal drifts `body SYS_VSPACE_MAP_ANON`
  (dispatch body text only, zero wire drift): a sec.13 record-class
  row in `docs/ring0/ABI-FREEZE-1.0.md` names it and
  `conformance/abi-freeze-1.0.manifest.txt` was rebaked through the
  gated `--amend` path (check-abi-freeze: PASS,
  amendment-backed drift).
- The census cells on the review pin drift at this lane's head
  (TRACK-U rows +1, pub mod decls +1, defect sites +own pins,
  kernel/src loc delta); their re-aim rides the freeze commit,
  tagged `Re-aim (corr-w25-fix-vspace-memory-rev)`, outside the
  frozen LANE_FORK..LANE_HEAD window.
- Authored surfaces are US-ASCII (`--` for dashes).

## Gates

Ran verbatim per the lane contract; tails are in the sidecar
`kernel/logs/solo-integration/corr-w25-fix-vspace-memory-rev.cmd.txt`
and full logs under `kernel/logs/corr-w25-fix-vspace-memory-rev/`:

- `cargo test --lib r_corr_w25_fix_vspace_memory_rev` -- 10/10 green.
- `cargo test --lib r_rev_w25_fix_vspace_memory` -- 19/19 green:
  the three `defect_*_vsm_rev*` pins flipped and the census cells
  ride the re-aimed live values.
- `cargo check -p veridian-kernel --target x86_64-unknown-none`
  -- clean.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021 --check` on the pin module -- clean.

# rev-corr-sched-nits -- hostile re-verification of the corr-w25-sched-nits merge

Lane: `rev-corr-sched-nits` (rev/corr-sched-nits)
Class: RECORD-ONLY review -- zero kernel/src bytes; every assertion lands on git/text surfaces.
Subject merge: `185e6acc2` (PR #851; parents `a31b80b39` integration / `1f26404b4` lane tip; merge-base `7926c02b4` = merge rev-audit-sched PR #847). Integrator heals ride inside the merge commit itself (union resolution + pin re-aims disclosed in the merge message).
Reviewed at tip `f36095297` (3 commits on top of the merge: `056cfbf98` corr-w25-u31r1-records + `b28d9e34f` rev-corr-affinity-wake + `f36095297` rev-corr-ld2-residues).

## VERDICT: SOUND -- 0c/0M/0m/1n

One (n) finding minted on the lane's own records (`F-SN-REV-1`, below). Every
kernel heal re-derived real; every disclosure verified against the merge tree;
the union resolved keep-both with only superseded-ledger-row drops.

## What was re-derived (not re-implemented)

### F-SCHED-15 (n) -- tail window start published before the switch; span charged to the outgoing thread

`kernel/src/sched/scheduler.rs` live at tip: `static TAIL_START_TSC` (per-cpu
`[u64; MAX_CPUS]`) declared at :2552. Inside `timer_tick`, the arm
`if let Some(pending) = pending { if tail_start_tsc != 0 { TAIL_START_TSC[cpu].store(tail_start_tsc, Ordering::Release); } ... execute_switch(pending); }`
publishes the window start BEFORE `execute_switch(pending);` (:2792 store /
:2799 switch). `close_switch_tail(cpu, old_idx)` (:6590-6612) consumes it at
exactly the last IRQ-time points where `current_cpu_index` still names the
outgoing cpu: (a) the raw-APIC `cpu >= 4` early exit at :6683 and (b)
immediately before `switch_to` at :6760. Inside the helper:
`TAIL_START_TSC[cpu].swap(0)` (consume-once), elapsed measured off
`rdtsc() - tail_start`, `LAST_TAIL_US[cpu].store(tail_us)` at :6599, then
`THREADS[old_idx].try_lock()` -> `entry.sched_ctx.tick_elapsed(tail_us)` --
the F-SCHED-4 try_lock discipline, charged to the OUTGOING thread. The
no-pending arm keeps the pre-existing direct charge (`else if
tail_start_tsc != 0` -> `LAST_TAIL_US[cpu].store(tail_us)` at :2811 ->
`tick_elapsed` on `tail_owner`), untouched. Green needle `exec < store`
(first `execute_switch(pending);` at :2799 vs first
`LAST_TAIL_US[cpu].store(tail_us` at :2811) holds live.

### F-SCHED-16 (n) -- bounded contention retry, deferral semantics unchanged

`const PICK_CONTENTION_RETRIES: usize = 8` at :2172. `pick_next_inner`'s
contended arm (:2188-2197) is
`if contention_budget > 0 { contention_budget -= 1; core::hint::spin_loop(); continue; } break;`
-- a strictly bounded retry (`usize`, decremented once per pass, `break`
when it reaches 0; no reset, no unbounded loop). After the bound is
exhausted the arm `break`s, ending that level's scan exactly as the
pre-heal `try_lock else { break }` did -- a still-busy node defers to the
next pass with identical residual semantics. The steal-scan twin at
:6844-6850 carries the same construction byte-for-byte in shape.

### F-SCHED-17 (n) -- pi-inheritance helpers are try_lock-only

`pi_placement_priority` (:1442), `pi_offer_chain` (:1469), `pi_release_at`
(:1531), `pi_move_donation` (:1572) -- each function window contains only
`THREADS[...].try_lock()` acquisitions (counts: 2 / 8 / 4 / 2 try_lock
sites, zero `.lock()` blocking sites), all under
`#[cfg(feature = "pi-inheritance")]`. Sweep of kernel/src/sched/ for
blocking `THREADS` acquisition inside the pi-inheritance section
(the `feature \`pi-inheritance\`` comment region up to
`fn drain_push_mailbox`): zero blocking `.lock()` lines. Placement falls
back to the caller's base priority via `.unwrap_or(fallback)`; chain
helpers return early on contention -- the disclosed honest negatives
verified. `pi_selftest.rs` blocking `.lock()`s sit on the test harness,
not IRQ-reachable paths.

### F-SAS-REV-1 repair -- the ordering pin is now flippable by construction

`r_audit_sched.rs` :307-329: `defect_sched15_switch_cost_outside_tail`
derives `exec = body.find("execute_switch(pending);")` (first occurrence,
NOT `body[store..]`) and asserts `exec < store`, inside a
`/* Re-aim (corr-w25-sched-nits, F-SAS-REV-1): ... */` block tag. The
unflippable conjunction (`body[store..]` + `store > exec`) is gone, the
assert exercises the healed window (first exec :2799 < first store :2811
live), and at merge-base `7926c02b4` the store preceded the switch so the
pin would have been red -- it flipped green in-window, proving the
construction flippable. Only the assert block was re-authored; function
name, doc comment and defect wording stay verbatim as the tag discloses.

### F-SAS-REV-2 repair -- F-SCHED-13 row freed of the stale cite

`AUDIT_FINDINGS.md` :803 `| F-SCHED-13 |` row cites
`scheduler.rs:3730,4701,2222` -- no `4201` anywhere in the row -- and ends
`| corr-w25-sched-affinity-wake | MERGED |`. Verified live.

## Merge honesty

- **Identity**: two-parent merge, disclosed parents, disclosed merge-base;
  `scheduler.rs` blob `8fab3e512` byte-identical at lane tip / merge /
  review tip -- the heals reached the merge untouched.
- **Union junctions**: the additive-append surfaces (.gitignore, TRACK-U,
  AUDIT_FINDINGS, lib.rs, w25-audit-sched.md addendum, R0_14) resolved
  keep-both. Zero base-only content lines dropped on any surface; the
  lane-only AUDIT_FINDINGS drops are superseded rows re-stated with
  more-current values; R0_14 drops are re-aimed prior-value rows.
- **Integrator edits disclosed**: every merge-side pin edit carries a
  `Re-aim` tag (`r_audit_sched` F-SAS-REV-1 block + census cells;
  `r_corr_w25_sched_nits` census cells; `r_rev_audit_sched` green-check
  relaxations); the disclosed set matches the merge diff.
- **Ledger canonical**: `| F-SCHED-15 |`, `| F-SCHED-16 |`, `| F-SCHED-17 |`
  all end `| corr-w25-sched-nits | MERGED |`; `| F-SAS-REV-1 |` /
  `| F-SAS-REV-2 |` end `| corr-w25-sched-nits | MERGED |`; F-SCHED-10..17
  eight rows ALL MERGED, zero duplicates.
- **Review doc addendum**: `w25-audit-sched.md` carries the
  `## Corrective addendum (corr-w25-sched-nits)` section citing the healed
  literals `9,382` / `175,410` -- consistent with the corr doc, the R0_14
  comment chain, and the corr pin's own `live_census_cells` wants.
- **R0_14 cells live-true**: sched/ `**9,382**`, total `**175,459**`,
  top-level `**8,358**`, unsafe `**842**` all re-measured live; the
  `merge-corr-w25-sched-nits` chain entries present
  (`175,319 -> 175,459` total; `8,358 -> 8,358` top-level).
- **Marker scan**: zero `<<<<<<<` / `=======` / `>>>>>>>` / `|||||||`
  lines across the window diffs and the reviewed blobs at tip.
- **Census exact at merge** (re-measured against the merge tree): TRACK-U
  `| ` rows 1,259 / `pub mod ` decls 1,473 / `fn defect_` sites 1,618 /
  kernel/src dir_loc 175,459 / sched 9,382 / unsafe 842.
- **Census live** at `f36095297`: rows 1,262 / decls 1,476 / sites 1,629
  (+5 `r_rev_corr_affinity_wake` + 6 `r_rev_corr_ld2_residues` textual
  references) / dir_loc 175,459 / sched 9,382 / unsafe 842 -- all
  re-measured against the fused tip.
- **Sidecar provenance**: `kernel/logs/solo-integration/corr-sched-nits.cmd.txt`
  consistent with the `kernel/logs/corr-w25-sched-nits/` evidence set
  (gate tails, defect-flip receipts).
- **defect_sched10..17 ALL GREEN** in `cargo test --lib audit_sched`;
  `defect_n_sasrev1` / `defect_n_sasrev2` GREEN -- all 10 ambient reds in
  that suite attributed to disclosed classes (frozen pin-point wants,
  integrator re-aim-class ledger wants, armed-side cells, live-census
  drift, F-LD2B-REV-1 signature absent post-heal). None new.

## Finding minted

| ID | Sev | Finding | Site |
|----|-----|---------|------|
| F-SN-REV-1 | n | TRACK-U `| corr-w25-sched-nits |` row's Re-aim cell records `R0_14 sched/ 9,242 -> 9,385 + total 175,270 -> 175,413` -- literals that never existed at any rev (the lane's own corr doc, sidecar, R0_14 comment chain and corr pin all attest `9,382` / `175,410`; live recount at the lane tip confirms 9,382/175,410, and at the merge the fused cells read 9,382/175,459). Imprecise-literal records defect on a healable carrier (TRACK-U row cells healed by the F-U31R1-REV-2 precedent); authored by lane commit `40c0b2a74`, reached the merge byte-intact, undisclosed, and unchecked by any pin. Defect pin `defect_n_snrev1_tracku_r014_cell_wrong_literals` armed red until a corrective re-derives the cell. | TRACK-U-NATIVE-USERLAND.md `| corr-w25-sched-nits |` row |

## Ambient reds attributed (not reported as new)

- `r_audit_sched` x3 frozen pin-point census wants (pre-re-aim literals).
- `r_audit_sched_smp_timer` x2 same class.
- `r_rev_audit_sched` bookkeeping / lane_bookkeeping_and_ascii -- the
  integrator re-aim class (ledger `pending|OPEN` wants vs MERGED rows).
- `audit_defect_pins_flip_and_stay_armed` -- disclosed expected-red
  armed-side cells.
- `census_cells_live_at_tip` family -- every-lane live-drift class.
- `r_rev_audit_sched::ambient_reds_attributed` F-LD2B-REV-1 signature --
  healed upstream, absent by design.

## Records produced by this lane

- `kernel/tests/r01a-host/src/r_rev_corr_sched_nits.rs` -- merge identity +
  window; F-SCHED-15/16/17 healed-literal re-derivations; F-SAS-REV-1/2
  repair checks; union junction drop audit; integrator-edit disclosure;
  ledger canonical rows; census at merge + live; R0_14 live cells; marker
  scan; corr records provenance; TRACK-U END chronology; records-only own
  window; bookkeeping + US-ASCII; abi-freeze gate observed; one armed
  defect pin for F-SN-REV-1.
- `docs/tracku/reviews/rev-corr-sched-nits.md` (this file).
- TRACK-U +1 END row `| rev-corr-sched-nits |`.
- lib.rs x3 admits: sorted MODS seat `r_rev_corr_pmm_freedoc` < it <
  `r_rev_corr_sched_switch_reap`; ROWS `| rev-corr-sched-nits |`
  pair-adjacent after `| corr-w25-sched-nits |`; `pub mod` at END (last,
  after `r_rev_corr_ld2_residues`) with the lane comment +
  successor_admits hatch.
- `.gitignore` negations for `kernel/logs/rev-corr-sched-nits/` (+unbraced
  twins) and the sidecar.
- AUDIT_FINDINGS.md: `### rev-corr-sched-nits findings` section + one
  `| F-SN-REV-1 | n | ... | rev-corr-sched-nits | OPEN |` row.
- Sidecar `kernel/logs/solo-integration/rev-corr-sched-nits.cmd.txt`;
  evidence under `kernel/logs/rev-corr-sched-nits/`.

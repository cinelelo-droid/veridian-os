# REVIEW-W1-RECLAIM_THREAD — hostile independent review of lane `reclaim-thread`

- **Lane**: `w1-reclaim-thread` (G-19-1 / R-20-1 — dedicated kernel reclaim thread)
- **Branch reviewed**: `feat/w1-reclaim-thread`, single commit `0e9384d5` atop `wave1/integration` `83cfef9f`, PR #24
- **Review branch**: `rev/w1-reclaim-thread` (review artifacts only — zero production bytes)
- **Verdict**: **REVISE — 0 critical / 1 major / 1 minor / 1 nit**

## What was verified independently (not taken from the lane report)

1. **Mechanism is real.** Read the actual kernel diff at `0e9384d5`, not the pins.
   `SYS_PROCESS_EXIT` and `SYS_CNODE_REVOKE` call `drain_pending_reclaim_via_thread()`
   (kernel/src/syscall/mod.rs:~1335, :2403 — same pre-arm placement as the old inline
   drain). With `reclaim_thread_spawned()` the door performs `claim_reclaim_batch()`
   under CAP_SPACE (batch-pop PENDING_RECLAIM; `claim_drain_entry` per entry — stale→
   Drop, Retain→re-enqueue in-hold per E9, Claimed→snapshot into `claimed`) and
   `hand_claims_to_thread()` pushes `(handle, claim)` pairs onto the new `RECLAIM_WORK`
   queue **bare** (empty hold-stack) then `signal_reclaim_thread()` (flag + unblock).
   `reclaim_thread_main` is a real scheduled TCB (`create_kernel_thread`, kernel PML4
   via `active_pml4()`, BSP queue, `clear_last_switched_out()` + `sti` at entry per
   F-22-12), parked on new `ThreadState::BlockedOnReclaim = 9` via
   `block_current_unless(&RECLAIM_WAKEUP, ...)`. `reclaim_thread_round()` preserves the
   ratified rhythm verbatim: `loop { pop → verdict-consumed-or-software quiesce
   UNLOCKED → CAP_SPACE.lock().complete_drain_entry (revalidate generation-exactly +
   lifecycle re-check + free) }` then the REV-03/NEW-3 bounded orphan sweep tail.
   Spawn precedes `sched::scheduler::start()` in kmain. `drain_pending_reclaim`,
   `claim_drain_entry`, `complete_drain_entry`, `kernel_quiesce_dma_domain_unlocked`,
   `quiesce_attached_hardware_leg` are byte-unchanged (claim-side hardware leg stays on
   the door per DQ-35-2(a) — verified against the roadmap text).

2. **Lock-order claim holds.** The order-monitor pin arms CAP_SPACE(10), PENDING(60),
   CLAIMED(70), RECLAIM_WORK(70), CDT(70) and asserts zero rank violations plus zero
   `* -> RECLAIM_WORK` edges over a real door+round — verified by re-run. Confirmed in
   source: RECLAIM_WORK is only ever acquired with an empty hold-stack (scoped pop in
   the round; `hand_claims_to_thread` called bare from the door). No
   CAP_SPACE→RECLAIM_WORK edge was sneaked in — `purge_pending_reclaim` deliberately
   does NOT scrub RECLAIM_WORK (explicit comment), which is why the capacity bound is
   the only thing standing between a push-fail and a stranded claim (see
   F-W1-RECLAIM_THREAD-2).

3. **Lost-wakeup discipline verified.** `RECLAIM_WAKEUP` stores (Release) before the
   unblock; `block_current_unless`'s flag consult rides the same CORE_QUEUES+THREADS
   hold that publishes the block state — a signal landing between the round's clear
   and the park is observed. `unblock_thread` arms `BlockedOnReclaim` into the wake
   group; `suspend_thread` (pre-block-window refuse), `set_affinity` (no migration),
   `delete_thread_impl` (proceed) and `block_current_inner`'s already-blocked dedup
   set all gained the arm. The reclaim thread is kernel-internal (never
   cap-addressable) so the suspend/set-affinity arms are defense-in-depth. The
   parked thread resumes into `block_current_inner`'s `restore_interrupts(true)` —
   IF=1 preserved after the one-time `sti`.

4. **§8 amendment is legitimate.** `A-G19-1-RECLAIM-THREAD-DOOR-ENQUEUE.md` is a
   record-class (body-only) amendment: the manifest diff touches only the body
   sha256 cells of `SYS_PROCESS_EXIT` (cde72e1a→8f0d1b4b) and `SYS_CNODE_REVOKE`
   (a3ae8d31→ea0369db) plus the decisions-file entry — zero wire change.
   `bash tools/check-abi-freeze.sh` re-ran **PASS** on the branch, regen provenance
   verified.

5. **Census re-aim is honest on the cells I sampled.** kernel/src live recount =
   246 files / 150,050 LoC / 575 unsafe / 139 asm — the r42_2/r42_6 pins re-derive
   these counts in-pin and pass. Spot-checked re-aims (r42_2 `EXPECT_UNSAFE` +1 sti
   block, r42_5 cap/ +311, lib.rs `cap/space.rs` 10,883→11,194, ThreadState count,
   rank tables) are measured-cell-only bumps with `Re-aim (w1-reclaim-thread)`
   markers; no weakened assertion found in the sampled files.

6. **Gates re-run on the branch.** check-abi-freeze PASS; `cargo check -p
   veridian-kernel --target x86_64-unknown-none` ×4 profiles (""/virtio/
   bringup-self-tests/iommu-program) all clean, plus the milestone-arm cfg combo
   (iommu-program,virtio,r02b-i1-logical-topology) clean; scoped host suite `--lib
   reclaim` 79/79 green.

## Findings

### F-W1-RECLAIM_THREAD-1 (major) — the lane's committed green-gate evidence is false: the host suite is RED on this branch

The lane's self-report, sidecar and PR claim `test result: ok. 6871 passed; 0
failed; 19 ignored`. Re-running the full host suite on `0e9384d5` gives **6870
passed / 1 failed**:

    r_evid_rev1::tests::notes_pinned FAILED
    kernel/tests/r01a-host/src/r_evid_rev1.rs:353:
    "a decision file other than A-U5-1 gained a surface section — re-derive the
    naming bound"

Root cause: the lane's own amendment file
`docs/ring0/decisions/A-G19-1-RECLAIM-THREAD-DOOR-ENQUEUE.md` carries `## Surface
touched` + `## Referenced rows` sections, but `notes_pinned`'s naming bound
(:354) admits only `A-U5-1-ASSIST-EPOCH-TAG.md`, `A-M38-2-DDENV-CORROBORATE-MINT.md`
(Re-aim m38-2) and `ADR-0013-EXIT-STATUS-CHANNEL.md` (Re-aim exit-status-1). The
lane re-aimed ~140 measured census cells but missed this decision-file naming
bound — the exact class of re-aim the amendment convention requires (the
admitted predecessors carry `Re-aim (m38-2)` / `Re-aim (exit-status-1)` markers).
The file does not exist on the base, so the red is lane-introduced, not
pre-existing.

Fix shape per convention: re-aim the allowlist in `r_evid_rev1.rs:354` to admit
`A-G19-1-RECLAIM-THREAD-DOOR-ENQUEUE.md` with a `Re-aim (w1-reclaim-thread)`
marker (or drop the surface sections from the amendment — but the §8 template's
surface table is what the convention admits via re-aim). Expected-red pin:
`r_rev_w1_reclaim_thread::defect_m_wrt1_decision_surface_bound_unadmitted` — it
re-derives the same decision-file scan and asserts every surface-sectioned file
is admitted by name in `r_evid_rev1.rs`; red today on A-G19-1, green on either
fix shape.

Repro: `cd /tmp && RUST_MIN_STACK=16777216
R01A_HOST_REPO_ROOT=~/repos/veridian-os cargo test --manifest-path
~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib
r_evid_rev1::tests::notes_pinned` → FAILED on the lane branch.

### F-W1-RECLAIM_THREAD-2 (minor) — both "defensive roll-back" paths are inert, and the lane doc overclaims them

`claim_reclaim_batch`'s `claimed.push((handle, claim)).is_err()` arm calls
`enqueue_pending_reclaim(handle, reason)` — which is guaranteed `AlreadyQueued`:
the handle is already inside CLAIMED_RECLAIM by then, and `enqueue_pending_reclaim`
checks the claimed set first. `hand_claims_to_thread`'s `work.push` has **no**
rollback at all — a push-fail silently drops `(handle, claim)`, stranding the
handle in CLAIMED_RECLAIM with no work-queue entry (the domain is never freed by
this path). The lane doc (`W1_RECLAIM_THREAD.md:114`) claims "a defensive
roll-back re-enqueues regardless" — false on both arms.

Both arms are unreachable today (queue capacity == claim capacity ==
`MAX_DMA_DOMAINS`; a claimed handle holds a slot before either push, so neither
set can outnumber capacity), which keeps this at minor — but the arms exist as
silent traps for any future capacity or flow change, and the doc actively
misdescribes them. Fix shapes: remove the CLAIMED_RECLAIM entry before
re-enqueueing / restructure so claim-publishing happens only after the push
succeeds, or honestly annotate the arms as unreachable instead of a live
roll-back.

Expected-red pin: `defect_m_wrt2_push_fail_paths_roll_back` — asserts the exact
defective shapes are absent (`if work.push((handle, claim)).is_ok() { handed +=
1; }` with no rollback arm; `enqueue_pending_reclaim(handle, reason)` appearing
exactly once in `claim_reclaim_batch` — only in the legitimate Retain arm). Red
today.

### F-W1-RECLAIM_THREAD-3 (nit) — `reclaim_thread_round`'s scoped-guard comment misattributes the reason

    // The pop's guard must drop before the body — the complete's
    // free path purges RECLAIM_WORK and would deadlock on a guard
    // still held from the scrutinee.

`purge_pending_reclaim` deliberately does **not** purge RECLAIM_WORK (the
static's own doc-comment says so — scrubbing under CAP_SPACE would mint the very
CAP_SPACE→RECLAIM_WORK edge this lane avoided). The real reason the guard must
drop: RECLAIM_WORK and CAP_SPACE share no legal hold pair, and holding
RECLAIM_WORK (rank 70) across the `CAP_SPACE.lock()` acquire (rank 10) inside
`complete_drain_entry` would mint a reversed edge under the order monitor — a
lock-order violation, not a deadlock. The guarded pop is correct; the stated
rationale describes a purge that does not exist. Expected-red pin:
`defect_n_wrt3_round_comment_no_purge_scrub_claim` — asserts the
`purges RECLAIM_WORK and would deadlock` needle is gone; red today.

## Verified-good notes (no finding)

- Pre-spawn doors keep the byte-identical inline `drain_pending_reclaim`
  (the R-20-1 carve-out) — `claim`-less, no signal, verified by pin + source.
- `reclaim_thread_round` drains the work queue to empty per wake
  (`loop { pop → complete }`) — no residual-stall hazard.
- `test_clear_reclaim_work`/`test_set_reclaim_thread_spawned` are `cfg(test)`-
  only seams; `RECLAIM_SPAWNED`/`RECLAIM_WAKEUP`/`RECLAIM_SIGNALS` production
  statics are clean (addr-of-mut-read pattern, no unsafe alias).
- `create_kernel_thread` matches sibling creators (generation 0 by convention —
  stamped at cap-graft, and kernel threads are never cap-addressable).
- TCG not run — host-model lane; parked is acceptable per the mission.

## Tally

| severity | count | ids |
|---|---|---|
| critical | 0 | — |
| major | 1 | F-W1-RECLAIM_THREAD-1 |
| minor | 1 | F-W1-RECLAIM_THREAD-2 |
| nit | 1 | F-W1-RECLAIM_THREAD-3 |

**Verdict: REVISE** — the mechanism, lock-order discipline, §8 amendment and
census re-aims all survive hostile re-verification, but the branch ships a red
host suite behind a falsified `6871/0` gate claim (F-1 must be re-aimed before
merge; F-2/F-3 are cheap hygiene).

## corr addendum — `corr/w1-reclaim-thread`

Corrective lane closing all three findings; per-finding disposition:

- **F-W1-RECLAIM_THREAD-1 (major) — closed.** The naming bound at
  `r_evid_rev1.rs:354` now admits
  `A-G19-1-RECLAIM-THREAD-DOOR-ENQUEUE.md` by name with a
  `Re-aim (w1-reclaim-thread)` marker — the same admission mechanism the
  bound requires of the A-M38-2 / ADR-0013 predecessors. The pin is
  extended, not weakened. `r_evid_rev1::tests::notes_pinned` and the
  review's `defect_m_wrt1_decision_surface_bound_unadmitted` both go
  green.
- **F-W1-RECLAIM_THREAD-2 (minor) — closed.** New `unclaim_reclaim`
  helper is a real roll-back: it removes the stranded
  `CLAIMED_RECLAIM` entry and arms the orphan sweep (the REV-03 generic
  fallback re-drives the slot). `claim_reclaim_batch`'s claimed
  push-fail arm calls it inside the existing CAP_SPACE→CLAIMED edge;
  `hand_claims_to_thread` collects refused handles and un-claims them
  after the RECLAIM_WORK guard drops (no same-rank work→claimed edge).
  The inert `enqueue_pending_reclaim` second call-site is gone, and the
  lane doc's bound paragraph now states the true mechanism — pushes
  cannot fail under the shared bound, and a violated bound releases
  the claim rather than re-enqueueing in place.
  `defect_m_wrt2_push_fail_paths_roll_back` goes green.
- **F-W1-RECLAIM_THREAD-3 (nit) — closed.** The scoped-pop comment now
  cites the actual reason: the work queue and CAP_SPACE share no legal
  hold pair, so a held guard across `complete_drain_entry`'s
  `CAP_SPACE.lock()` would mint a reversed rank-70→10 edge under the
  order monitor. `defect_n_wrt3_round_comment_no_purge_scrub_claim`
  goes green.

Census disclosure: TRACK-U `|` rows 443→444 (corr row appended at END);
the `rows, 443` measured cells in the other pin files are left to the
integrator's batch re-aim per wave convention. Kernel production bytes:
`kernel/src/cap/space.rs` only. No ABI drift — freeze at 1.0 holds
(check-abi-freeze re-run PASS). Closure pins:
`kernel/tests/r01a-host/src/r_corr_w1_reclaim_thread.rs`; gates +
verbatim tails:
`kernel/logs/solo-integration/corr-w1-reclaim-thread.cmd.txt`.

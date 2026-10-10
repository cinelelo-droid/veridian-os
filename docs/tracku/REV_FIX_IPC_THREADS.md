# rev-fix-ipc-threads -- hostile re-verification of the F-IT-1..4 heal chain (merge 8a5974105, PR #801)

TIMESTAMP: 2026-10-10 UTC (merged-tree source re-derivation;
every claim recomputed against git objects and the live
sources at reviewed tip `7e4a38cff` -- no runtime evidence
claimed; this lane's claims are git-level and source-level
invariants, ledger bookkeeping, and the paired pin-module
suite runs recorded in the sidecar)
RUNNER:    this review -- `git` (merge-base / rev-parse /
           diff --name-only / show / cat-file blob) +
           source reads + `cargo test --manifest-path
           kernel/tests/r01a-host/Cargo.toml --lib
           <module>` paired at merge-base `628049c2c`
           vs branch head, plus the reviewed modules at
           the reviewed tip.
BASE:      reviewed at merged tip `7e4a38cff` on
           `wave1/integration` -- the fix merge
           `8a5974105` (PR #801; parents `de7ecec04`
           integration / `b4270e704` lane; merge-base
           `628049c2c`, the audit merge PR #798) plus the
           ledger stamp `7e4a38cff` on top.
BRANCH:    rev/w25-fix-ipc-threads
PR:        rev-fix-ipc-threads (base wave1/integration)
VERDICT:   REVISE -- 0C / 0M / 4m / 1n
           (F-IT-REV-1..5). All four heals verify as
           designed on their own doors; the findings are
           one never-woken displaced waiter, one ungated
           install on the live arch fastpath, one
           Suspended->Ready door that skips the F-IT-1
           consult entirely, one missing generation check
           that lets a recycled slot self-tear a live
           pairing, and one single-erasure bound on the
           F-IT-4 reclaim. No carried findings re-reported.

HOSTILE METHOD: nothing trusted from the lane's own docs.
The merge's parents were re-derived (`git rev-parse
8a5974105^1 8a5974105^2`), the merge-base re-derived
(`git merge-base`), the tip->merge kernel/src delta was
diffed name-only and blob-hashed against the declared
heal surfaces, and every production site each claim
names was re-read in full context on the live tree --
every `reply_owed` assign kernel-wide (not just
kernel/src/syscall/mod.rs), every `ThreadState::Ready`
write kernel-wide, every pop sibling arm. The audit
pin's re-aimed cells were recomputed live. Every
asserted needle was located verbatim in the live text
before being cited.

## VERIFIED (clean)

- Merge identity: `8a5974105` parents `de7ecec04` +
  `b4270e704`; merge-base `628049c2c`. The tip->merge
  kernel/src delta is exactly the seven upstream-carried
  files, a strict subset of the merge-base..first-parent
  upstream set, and every file lands byte-identical to
  its first-parent blob. The four declared heal surfaces
  (`sched/scheduler.rs`, `syscall/mod.rs`,
  `ipc/endpoint.rs`, `ipc/notification.rs`) are
  byte-identical between lane tip `b4270e704` and merge
  `8a5974105` (blob hashes match).
- Union byte-honesty: `.gitignore`, `TRACK-U-NATIVE-
  USERLAND.md`, `kernel/tests/r01a-host/src/lib.rs`,
  `docs/tracku/AUDIT_FINDINGS.md` junctions carry zero
  conflict-marker debris (`<<<<<<<`/`=======`/`>>>>>>>`
  /`|||||||`); every union line traces to a real
  contributor; the only integrator edits are the
  disclosed ones (TRACK-U stale-dup removal, fix-row
  pair-adjacency move, census re-aim, OPEN->MERGED flips
  on F-IT-1..4 at the `8a5974105` stamp).
- F-IT-1 heal VERIFIED as designed on its own door: the
  consult is inside `resume_thread_inner`'s own body
  (scheduler.rs:4106-4122), after the `q.current`
  switch-slot refusal and before `entry.tcb.state =
  ThreadState::Ready` (:4124). `reply_thread.is_some()`
  tears the pairing, disarms `ipc_deadline`, arms
  `ipc_reply_lost` only under `pending_ipc.is_none()` --
  BOTH standing resolves to the delivered pending, no
  flag. The consume door at mod.rs:1372-1376 plus every
  `arm_ipc_timeout_from_frame`+`block_current` chain
  (mod.rs:1024, :5274, :5385, :5555, :5602, :5666,
  :5714, :5756, :5778, :6134, :6482) resolves the flag
  to the typed SYS_ERR_IPC_REPLY_LOST.
- F-IT-2 heal VERIFIED in mod.rs: `gate_reply_owed`
  (mod.rs:222-231) rides every install site in
  kernel/src/syscall/mod.rs -- dispatch_inner early
  pairing (:190-197), reply-leg restore arms
  (:653-657, :677-681, :1278-1283, :1910-1914),
  commit-hold stashes (:5316-5373, :5414-5544), the
  REPLY_RECV chained arms (:6015-6021, :6378-6384) --
  and every gate is followed by
  `resolve_displaced_reply_debt` post-hold with no
  early return between them (the commit closure is the
  terminal step of `ipc_deposit_commit_leg`,
  cap/space.rs:13635-13709 -- no post-commit failure
  exists to strand the stashed idx, and the Err arms
  can only hold `Some` when the commit already ran,
  which means it cannot Err).
- F-IT-3 VERIFIED clean at all three sites: RECV_RESUME
  consults `take_ipc_notified` (mod.rs:1405) before the
  destructive `take_pending_ipc` (:1433), and both
  SYS_REPLY_RECV siblings mirror the order
  (:6155/:6170 and :6501/:6516). `take_ipc_notified`
  (scheduler.rs:3403+) clears only `ipc_notified` +
  `notification_bits` and never touches `pending_ipc`,
  so notified-wins preserves the pending for its own
  consume -- exactly the claimed semantics.
- F-IT-4 VERIFIED for the reported shape: the
  erased-entry arms bound-walk `prev_blocked` backward
  from the tail cursor (`for _ in 0..MAX_THREADS`,
  `is_bound_here`-gated per node via the THREADS lock)
  in pop_send (endpoint.rs:556-578), pop_recv
  (endpoint.rs:816-838) and pop_wait
  (notification.rs:287-307); the deepest live bound
  node becomes the new head; `tail` dies only when
  nothing bound is reachable; sibling `head=None;
  tail=None` arms are legit last-node empties
  (endpoint.rs:601-602, :618-619, :643-644 and the
  mirrored recv/door arms; notification.rs:320-321,
  :337-338).
- Audit-pin flips are real literals, not weakened
  needles: `defect_it1` now asserts the healed window
  carries `reply_thread`/`pending_ipc` consults;
  `defect_it3` asserts notified<take order;
  `defect_it4` counts truncation arms == 0 against the
  real `head=None;tail=None;return None` shape.
- Census arithmetic honest: TRACK-U `| ` rows = 1215,
  `^pub mod ` decls = 1429, `fn defect_` sites = 1414,
  kernel/src dir_loc = 173_581 (unterminated-file
  edge included), audit scope = 21_868 over 15 files --
  all re-derived live at the reviewed tip.
- Race-window check on the new gate: the gate itself
  runs inside the receiver's own THREADS hold (or the
  CAP_SPACE->THREADS[rx] commit hold); the window
  between gate and post-hold resolve is consistent --
  a concurrent teardown sweep (`wake_reply_waiters_of`)
  handles the displaced pairing first and the resolve's
  `reply_thread == Some(server_idx)` identity gate
  then no-ops. `resolve_displaced_reply_debt` returns
  `()` and cannot leak the displaced idx on an error
  path (`with_tcb_mut` on an erased entry just no-ops).

## FINDINGS

| ID | Sev | Finding | Site |
|----|-----|---------|------|
| F-IT-REV-1 | m | the displaced reply-waiter is torn but never woken -- `resolve_displaced_reply_debt` clears `reply_thread`, zeroes `ipc_deadline`, arms `ipc_reply_lost` when `pending_ipc.is_none()`, and returns: no `unblock_thread_if_generation`, no woken collection, no queue surgery (contrast the sibling teardown `wake_reply_waiters_of`, scheduler.rs:3433+, which collects BlockedOnReceive waiters and unblocks post-hold). A displaced client parked queue-less in BlockedOnReceive -- the standard reply-wait shape after a CALL commits -- sleeps forever: its pairing is torn so no reply can ever be routed, the armed flag only delivers on a resume/unblock that never comes, and the deadline disarm removes the one self-escape the pre-heal code left (its own armed timeout could still fire). The fix doc's "the typed SYS_ERR_IPC_REPLY_LOST replaces an indefinite wait" is false for this class -- for a bounded waiter the heal strictly worsens, for an unbounded one the audited impact is retained verbatim. | kernel/src/syscall/mod.rs:242-251 (+ every resolve call site :200, :657, :681, :1283, :1914, :5373, :5544, :6019, :6382) vs kernel/src/sched/scheduler.rs:3433-3480 |
| F-IT-REV-2 | m | the "every reply_owed install rides gate_reply_owed" claim is false on the live arch fastpath: `try_fastpath_lookup` is wired into the `syscall_entry` asm (`call {try_fastpath_lookup}` arch/x86_64/syscall.rs:205, `:313`), and its CALL arm installs `receiver_entry.tcb.reply_owed = Some(current_idx)` at :731 unconditionally -- a receiver already owing a reply (debt installed by an earlier slowpath CALL commit) that takes a fastpath CALL loses the standing debt with no gate and no displaced resolve: the old client keeps `reply_thread` armed, no flag, deadline intact -- the bounded timeout escape survives (unlike F-IT-REV-1) but the reply can never be routed because the debt now names the new caller. Not defects: the ~20 `Some(reply_idx)` writes at :903-1283 are take/restore preserves around the debt `take()` at :897, and :1328 installs `next_client_idx` into that already-taken slot (an install into None, gate-equivalent); sched/mod.rs:444 + :538 are self-test seeds. | kernel/src/arch/x86_64/syscall.rs:731 (+ :205/:313 live wiring, :897 take, :1328 gate-equivalent install) |
| F-IT-REV-3 | m | SYS_TCB_START admits Suspended->Ready with no IPC consult -- the second door to the Ready mark the F-IT-1 heal does not cover. Suspend of a reply-waiter lands it `Suspended` with `reply_thread` still armed and `ipc_wait_cancelled` deliberately NOT armed (the F-SCH-REV-1-4 commit-evidence gate at scheduler.rs:3975-3981); `start_thread_inner` accepts `Suspended` (scheduler.rs:4604 `state != Inactive && state != Suspended` refuses only the rest), marks `Ready` (:4608) and enqueues -- no consult, no flag, pairing kept. The resumed SYS_CALL consume tail (mod.rs:5385-5398: `ipc_timed_out`->`ipc_object_destroyed`->`ipc_wait_cancelled`->`ipc_reply_lost`->`pending_send_error`->`read_volatile(&frame.rax)`) hits nothing and returns the saved syscall number as word0 -- the audited phantom -- while `reply_thread` keeps riding a Running thread and the server's `reply_owed` stays pointed at a waiter that already phantom-returned (a late reply commits into a consumed wait as a stray pending). Every other Suspended->Ready door is gated or cannot carry a pairing: `configure_user_thread` refuses non-Inactive (:4498); the fault-policy Ready marks (:4729/:4762/:4812) only apply to Faulted (faults happen while Running; a live pairing exists only while blocked); `unblock_thread_if_generation` (:3655) admits only BlockedOn*; the fastpath Ready marks consume their pairings at :1300/:1331. TCB_START is the sole surviving door. | kernel/src/sched/scheduler.rs:4596-4612 (+ suspend arm :3975-3981; door kernel/src/syscall/mod.rs:3692-3723; consume tail mod.rs:5385-5398) |
| F-IT-REV-4 | m | `resolve_displaced_reply_debt` carries no generation check on the displaced idx -- it gates only on `reply_thread == Some(server_idx)`. When the stale `reply_owed` names a slot since reincarnated as the new caller, the resolve tears the new caller's own just-armed pairing. Sequence: S.reply_owed = Some(X) where X died; slot X reincarnated as thread B; B pairs to S through an arm that installs `reply_thread` BEFORE the resolve runs -- `pair_pending_call` (arm :179, gate :191-197, resolve :200), REPLY_RECV sibling arm 1 (:5997 inside the commit, gate+resolve :6015-6021) or sibling arm 2 (:6348, :6378-6384) -- the gate replaces X->B and returns displaced=X=B's own idx; resolve(S,B) sees `B.reply_thread == Some(S)` and tears B's live pairing, arms `ipc_reply_lost`, disarms the deadline -> B parks BlockedOnReceive, flag armed, never woken (compounds F-IT-REV-1); S.reply_owed still names B but the reply leg's T4c.3 identity check refuses the torn pairing -> B waits indefinitely on a call that committed. The CALL arm resolves BEFORE pairing (:5373 -> :5380) and the reply-leg restore arms restore their own client -- the self-tear class lives in the pair-first arms. Bare-index debts are never generation-stamped; slot reuse is routine. | kernel/src/syscall/mod.rs:242-251 (+ pairing-before-resolve arms :179-200, :5997-6021, :6348-6384; safe-order contrast :5372-5380) |
| F-IT-REV-5 | n | the F-IT-4 reclaim walk is single-erasure-only: the tail-ward `prev_blocked` walk stops at the FIRST node that is erased (`unwrap_or((None,false))`) or not bound-here (`if !bound { break }`), so a second dead or foreign-bound node anywhere head-ward still orphans the entire segment before it -- the orphaned live bound waiters become unreachable to every future pop (never popped, never woken), a silent partial reclaim. Bounded (0..MAX_THREADS, is_bound_here-gated) and correct for the single-erasure case the audit reported, but the "deepest LIVE bound node" claim holds only when the dead region is contiguous-to-tail; two torn threads in one queue, or a stale foreign-bound mid-link (the same class F-SCH-1-2b sheds head-ward in the forward direction), re-open the F-IT-4 wedge shape at reduced scope. | kernel/src/ipc/endpoint.rs:556-578, :816-838 + kernel/src/ipc/notification.rs:287-307 |

## LEDGER / BOOKKEEPING NOTES (nn, not findings)

- TRACK-U `| audit-ipc-threads |` row claims "10 tests";
  the merged pin carries 13 `#[test]` fns (the merge's
  own "audit pin 13/13 green" message is accurate --
  the lane cell is stale, not a re-aim violation).
- Same row: `defect_it2`'s needle `reply_owed.is_none()
  || reply_owed.is_some()` is honest but loose (any
  `.is_some()` consult satisfies it); the flip used real
  literals for it1/it3/it4 regardless.
- `sched/mod.rs:444` and `:538` install `reply_owed`
  inside `#[cfg(test)]`-style self-test seeds -- counted
  here for completeness of the kernel-wide enumeration;
  they are not live pairing sites.

## EVIDENCE

`kernel/logs/rev-fix-ipc-threads/` -- merge-identity.txt
(parents/base/delta/blob hashes), sites.txt (every cited
site's verbatim line), census.txt (live recounts),
suite.txt (this pin module's run), audit-fix-modules.txt
(paired module runs at merge-base vs head). Sidecar:
`kernel/logs/solo-integration/rev-fix-ipc-threads.cmd.txt`
(gate verbatim tails). Pin:
`kernel/tests/r01a-host/src/r_rev_fix_ipc_threads.rs`
(green re-derivations + 5 expected-red defect pins
asserting the corrected states).

## Corrective addendum (corr-w25-ipc-doors)

Lane `corr-w25-ipc-doors` (branch `corr/w25-ipc-doors`, off
`wave1/integration` tip `49c272388`) closed this doc's two owned
door findings (F-IT-REV-1/2/4 belong to sibling lane
`corr-w25-ipc-pairing`). The defect asserts
`defect_rev3_tcb_start_skips_pairing_consult` and
`defect_rev5_reclaim_single_erasure_only` read green at the lane
head -- every assert verbatim, flipped on real literals.

| Finding | Status | Heal |
| --- | --- | --- |
| F-IT-REV-3 | CLOSED | `start_thread_inner` runs the same pairing consult `resume_thread_inner` carries: placed after the Inactive/Suspended admission check and before the Ready mark, a standing `reply_thread` pairing dies under the hold, `ipc_deadline` disarms, and `ipc_reply_lost` arms when no `pending_ipc` stands (a standing pending IS the delivered reply -- no loss flag). The last ungated Suspended->Ready door is closed; the consume tail can no longer read the saved syscall number as word0 on a Running thread still paired. Defect pin: `defect_rev3_tcb_start_skips_pairing_consult`. |
| F-IT-REV-5 | CLOSED | the F-IT-4 tail-ward reclaim walk in both endpoint queues (send + recv) and `pop_wait` (notification) no longer breaks at the first erased/foreign node: `bound_pred_here(c)` re-derives the predecessor by inversion from live bound members' `next_blocked` (never writing through a foreign-bound node's links), and the walk steps to the re-derived predecessor until it bottoms at the deepest live bound node -- bounded by the existing `0..MAX_THREADS` loop. Defect pin: `defect_rev5_reclaim_single_erasure_only`. |

Pin: `kernel/tests/r01a-host/src/r_corr_w25_ipc_doors.rs`;
sidecar `kernel/logs/solo-integration/corr-w25-ipc-doors.cmd.txt`;
evidence `kernel/logs/corr-w25-ipc-doors/`; corr doc
`docs/tracku/CORR_W25_IPC_DOORS.md`.

## Corrective addendum (corr-w25-ipc-pairing)

| id | status | closure |
|----|--------|---------|
| F-IT-REV-1 | CLOSED | `resolve_displaced_reply_debt` (kernel/src/syscall/mod.rs) now collects a torn `BlockedOnReceive` waiter in-hold and unblocks it post-hold via `scheduler::unblock_thread_if_generation` -- the `wake_reply_waiters_of` (scheduler.rs:3433-3480) collect/unblock discipline -- so an armed `ipc_reply_lost` or a standing `pending_ipc` is actually delivered. All nine call sites inherit (`idx` now binds the stamped displaced pair). |
| F-IT-REV-2 | CLOSED | same heal as F-ITA-REV-1 (one defect, two reviews): the fastpath CALL arm's install is gated by a busy-debt bail deferring to the slowpath gate + resolve; see `REV_AUDIT_IPC_THREADS.md` corrective addendum. |
| F-IT-REV-4 | CLOSED | debts are generation-stamped: new `Tcb.reply_owed_gen` carries the client's `tcb.generation` at every install (gate_reply_owed, the pair_pending_call + SYS_RECV inline gates, the fastpath install and its chained next-client install, the self-test seeds). The gate returns the displaced `(idx, gen)` pair; the resolve re-verifies `tcb.generation == displaced_gen` under the same `reply_thread == Some(server_idx)` identity check before tearing, so a slot reincarnated since the debt was stamped (e.g. reborn as the new caller on a pair-first arm) keeps its live pairing. A debt already naming the installing client reports no displacement -- a same-idx re-pair refreshes the stamp only. |

Defect pins: `defect_rev1_displaced_waiter_never_woken` / `defect_rev2_fastpath_install_ungated` / `defect_rev4_displaced_resolve_no_generation` (this file's pin) flipped GREEN; `defect_m_itarev1_fastpath_reply_owed_gated` (r_rev_audit_ipc_threads.rs) flipped GREEN by the same F-IT-REV-2/F-ITA-REV-1 heal. Heal commit `41f47b0fa` on `corr/w25-ipc-pairing`; corr doc `docs/tracku/CORR_W25_IPC_PAIRING.md`.


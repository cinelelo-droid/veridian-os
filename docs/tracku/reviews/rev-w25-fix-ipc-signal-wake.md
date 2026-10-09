# REVIEW -- rev-w25-fix-ipc-signal-wake (HOSTILE, record-only)

Hostile verification of merge `8da266a84` ("Merge
w25-fix-ipc-signal-wake (PR #747)") on `wave1-integration`,
review tip `37ee7aaec`. Lane branch `lane/w25-fix-ipc-signal-wake`
(content `260e0d85a`), impl base `1f8316d0d`. The merge claims
F-IE-1 healed -- five residual idx-only `unblock_thread(` arms on
the SignalDelivery / commit-consumer paths carry the resolved
(idx, generation) to `with_tcb_mut_if_generation` +
`unblock_thread_if_generation` gated on `armed.is_some()` -- and
F-IE-4 ruled safe-by-lifecycle (space.rs:1615 reclaim wake,
kernel-spawned once, cap-unreachable). Census claim: idx-only
`unblock_thread(` = 1, `unblock_thread_if_generation(` = 31.

VERDICT: MERGE SOUND. The F-IE-1 heal is structurally correct at
all five arms -- every generation is destructured from the
delivery record the CAP_SPACE hold resolved (or carried out of
the commit proof), never re-read from a possibly-recycled TCB;
every wake sits behind the armed/committed gate. The F-IE-4
lifecycle ruling independently holds. The census recounts
exactly (1 / 31 / 5). Two n-class findings: a merge-junction
records defect (F-ISWR-1, comment dedup) and a narrow residual
in the same defect family on the timer path (F-ISWR-2).

HOSTILE METHOD: per-arm provenance re-read (destructure chain
back to `signal_and_consume` / `pop_wait` / `bound_endpoint_wait`
under CAP_SPACE); gate-semantics trace through
`with_tcb_mut_if_generation` (Option) and
`unblock_thread_if_generation` (gen re-check inside the same
THREADS+CORE_QUEUES hold that flips Ready); independent
lifecycle re-derivation for F-IE-4; kernel-wide sibling sweep
for unhealed idx-only wakes (SYS_SIGNAL door, reply-waiter and
object-destroyed wakes, fastpath Ready flips, timer drain);
full-merge union diff vs both parents; every re-aimed sibling
needle checked against live text; all census literals recounted.

REVIEW INVOCATION: this lane ran record-only (ZERO production
bytes); the pin module
`kernel/tests/r01a-host/src/r_rev_w25_fix_ipc_signal_wake.rs`
re-derives every claim and carries two expected-red defect pins.

## Findings

| id | sev | verdict | site | shape |
|----|-----|---------|------|-------|
| F-ISWR-1 | n | CONFIRMED | .gitignore pci block; lib.rs audit-pci END comment | union junction dropped 6 duplicate comment/blank lines vs P1 (diff3 set-unique dedup): `.gitignore` lost one copy each of `# sibling convention; the unbraced twins follow because git` (18->17), `# wildmatch never expands braces in gitignore):` (18->17), `# solo-integration/ (not the lane's own dir):` (33->32) -- the pci block's brace comment now dangles mid-parenthesis; `lib.rs` lost the pci END-comment's `prior END-reaching reader carries the successor_admits` + `// hatch.` tail (83->82 / 51->50) leaving `Decl at END -- every` unterminated. Zero functional lines lost (all negations, decls, rows survive); the merge message's "Zero integrator edits" is imprecise-in-detail. Records defect; pin asserts P1-verbatim counts. |
| F-ISWR-2 | n | CONFIRMED (residual, pre-existing) | kernel/src/sched/scheduler.rs `TimerEvent` :123-133 + `drain_expired_timer_events` :2557-2565 | same defect family the heal closed: the event is keyed (deadline, thread_idx, wait_seq) -- no generation -- and the drain revalidates `ipc_deadline == evt_deadline && ipc_wait_seq == evt_wait_seq` under its holds before marking TIMEOUT + Ready. Both fields are per-incarnation (`ipc_wait_seq: 0` at `Tcb::new` :542; `local_ticks` frozen between ticks), so a slot recycled and re-armed inside one tick to the same seq + deadline can absorb a stale expiry on the new incarnation. Window is narrow (single-tick, exact seq+deadline convergence) and pre-exists this lane; the ratified F-SCH-REV-1-6 wait-instance discipline did not extend the check across incarnations. Pin asserts the corrected shape (event carries `generation`, drain conjuncts it). |

## Verified-clean attack surfaces

- **Generation provenance (per arm).** abi.rs:1317/1327
  destructure `bound_gen`/`generation` from `SignalDelivery`
  populated by `signal_and_consume` -- `bound_endpoint_wait`
  validates `t.generation == bound_gen` and `pop_wait` captures
  `entry.tcb.generation`, both under the CAP_SPACE + THREADS
  hold. space.rs:6517/6525 identical inside
  `signal_notification_word_deliver_id` under the same hold.
  interrupts.rs:852 wakes on `.then_some(p.generation)` where
  `p` is the `PoppedPeer` captured at send-pop and
  `commit_pending_ipc` re-proved the pair in-hold. No arm
  re-reads TCB state at use time.
- **armed.is_some() gate.** `with_tcb_mut_if_generation`
  (scheduler.rs:1915) returns `Option<R>` -- None on absent
  slot or generation mismatch; all four destructure arms wake
  only inside `if armed.is_some()` and the fault-forward arm
  inside `if let Some(generation) = committed`. Stamp and wake
  drop together.
- **F-IE-4 lifecycle ruling.** `spawn_reclaim_thread`
  (space.rs:1785) runs once from `main.rs:1790` before
  `sched::scheduler::start()`; `RECLAIM_THREAD_IDX` is
  store-once, never cleared; `create_kernel_thread`
  (scheduler.rs:1819) mints an ordinary TCB slot, no TcbObject
  (cap-unreachable, so no cap-door delete/spawn can cycle the
  generation); `signal_reclaim_thread` publishes
  `RECLAIM_WAKEUP` before the idx-only kick, and
  `block_current_unless` closes the check-then-park race.
  Ruling substantiated.
- **Missed siblings (recount).** Qualified idx-only
  `crate::sched::scheduler::unblock_thread(` = 1
  (space.rs:1615 only). `unblock_thread_if_generation(` = 31
  (mod.rs 23, scheduler.rs 3, abi.rs 2, interrupts.rs 1,
  space.rs 2). `unblock_thread_if_pending_send_error(` = 5.
  The SYS_SIGNAL door arms (mod.rs:3762+) were already
  gen-exact; `wake_reply_waiters_of`/`wake_with_object_destroyed`
  re-check generation in-hold; the syscall fastpath Ready flips
  run under held THREADS guards. No unhealed arm found.
- **Lost wakeup.** `armed == None` implies the slot is absent
  or reincarnated -- the named recipient is dead, so dropping
  the consumed word is the correct semantic (F-IPC-1); no live
  waiter loses its signal. A refused commit leaves the
  receiver's armed TimerEvent to time it out.
- **Re-aim honesty.** `IDX_ONLY_WAKE_CENSUS` 6->1 matches the
  recount; the `DEFECT_IE1_SITES` needles are live literals
  (abi.rs:1327/:1345, interrupts.rs:857, space.rs:6531/:6552);
  `r_audit_capspace` 19,181->19,210 (+29 net = +43/-14 verified
  in the diff) and `generation` 393->405 (+12 verified);
  `r_sch_rev1`/`r_sch_r1_corr` needles assert the live healed
  shape. Lane logs show own suite 12/12 green.

## Residuals (disclosed, not charged)

- The `armed == None` drop consumes the popped waiter's signal
  word with it -- correct for a dead recipient but permanently
  unrecoverable for the word itself.
- `committed == None` on the fault-forward path drops the
  delivery record without re-queue (pre-existing shape).
- The re-aimed `DEFECT_IE1_SITES` space.rs needles pin the
  argument-list literal `thread_idx, generation,` -- weaker
  than the sibling arms' full-call literals.
- R0_14 ambient staleness in sibling cells is out of scope
  here (same class as F-LDR-1).

## Pins

`kernel/tests/r01a-host/src/r_rev_w25_fix_ipc_signal_wake.rs` --
9 green re-derivation/bookkeeping pins +
`defect_n_iswr1_union_junction_comment_dedup` (F-ISWR-1) +
`defect_n_iswr2_timer_event_generation` (F-ISWR-2), both
expected-red asserting the corrected shapes.

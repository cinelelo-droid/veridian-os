# REV_AUDIT_IPC_THREADS -- hostile re-verification of the audit-ipc-threads audit + its heal chain

Lane: `rev-audit-ipc-threads` (record-only hostile review; zero kernel/src
production bytes authored).

Under review:
- audit merge `628049c2c` (PR #798; parents `343d318bf` integration /
  `9376b929d` lane tip). Audit doc `docs/tracku/AUDIT_IPC_THREADS.md`,
  verdict `0c/2M/2m/0n`, audit base `4ece2db3b`, audit lane head
  `3beddc67e`, pin `r_audit_ipc_threads`.
- heal merge `8a5974105` (PR #801; lane `fix-w25-ipc-threads`, lane fork
  `628049c2c`, lane head `47e54e411`), ledger flip commit `7e4a38cff`
  (F-IT-1..4 OPEN -> MERGED).
- review cut: `wave1/integration` tip `d298fd295` (this lane's base;
  sibling rev lane PR #802 merged between fix and review -- integration
  movement disclosed, findings re-derived on live sources).

Method: every finding site was re-read at audit base AND at review tip;
the audit's evidence was taken hostilely (claims re-derived from `git
show <sha>:<file>` and live sources, not quoted); the residual hunt
walked EVERY site of each defect class, not just the ones the audit
named; the merge identity was re-derived from git objects. Nothing was
trusted by citation.

**VERDICT: REVISE -- 0c / 1M / 1m / 0n.** The audit's four findings are
all REAL at base and all four heals LANDED -- but the audit's coverage
missed the arch fastpath door, the fix inherited the miss, and the
F-IT-4 pop-truncation class has a live ready-queue twin neither lane
checked. Two new findings: F-ITA-REV-1 (M), F-ITA-REV-2 (m).

## Per-finding verdicts

| Finding | Real at base? | Healed at tip? | Residual? | Verdict |
|---------|---------------|----------------|-----------|---------|
| F-IT-1 (M) phantom-success resume of a suspended reply-waiting CALL client | YES | YES | none found | real + healed |
| F-IT-2 (M) `reply_owed` single-slot unconditional overwrite | YES | YES on all mod.rs sites | **F-ITA-REV-1** (fastpath pairing install) | real + healed-in-scope + residual |
| F-IT-3 (m) `take_pending_ipc` before `take_ipc_notified` in RECV_RESUME | YES | YES (all three consume sites) | none found | real + healed |
| F-IT-4 (m) pop erased-entry arm truncates head AND tail | YES | YES (all three IPC pops) | **F-ITA-REV-2** (ready-queue twin) | real + healed-in-scope + residual |

### F-IT-1 -- real, healed

(a) Real at `4ece2db3b`: `resume_thread_inner` marked the thread Ready
directly after the `q.current` refusal with no IPC consult
(scheduler.rs:4096-4110 at base); the suspend commit-evidence gate
`pending_ipc.is_none() && reply_thread.is_none()` (scheduler.rs:3978)
skipped the cancel arm exactly as the audit pinned; the resumed
SYS_CALL door consumed no flag and returned raw `frame.rax`
(mod.rs:5277-5290 at base). Verbatim receipts in
`kernel/logs/rev-audit-ipc-threads/fit1-verify.txt`.

(b) Healed: `resume_thread_inner` now consults the standing pairing
before the Ready mark -- `reply_thread` torn down, `ipc_deadline`
disarmed, `ipc_reply_lost` armed when `pending_ipc.is_none()`
(scheduler.rs:4117-4123 live). The consume side resolves the armed
flag to `SYS_ERR_IPC_REPLY_LOST`, not success. The `wake_reply_waiters_of`
sweep (scheduler.rs:3433-3470) remains generation-pinned and only
touches `BlockedOnReceive | Suspended` marks.

(c) Residual: none. Suspend/resume/delete/fault/exit paths all consult
the IPC fields now (teardown clears every field incl. reply_owed,
blocked_on, queue links in `delete_thread_impl_inner`; fault replies
clear reply_thread+reply_owed at scheduler.rs:4700-4701; PROCESS_EXIT
sweeps at mod.rs:5871 + clears at :5695/:5738). Phantom-success check:
every resume-door `frame.rax` path is flag-gated on the 4-flag consume
chain (mod.rs:1024/:5274/:5385/:5555/:5602/:5666/:5714/:5756/:5778/
:6134 + RECV_RESUME :1362-1375 + :6472-6485) -- no other arm can
fall through to a success-shaped return.

### F-IT-2 -- real, healed on the audited sites, residual on the fastpath

(a) Real at `4ece2db3b`: nine unconditional `tcb.reply_owed = Some(...)`
assigns in syscall/mod.rs (:186/:596/:613/:1203/:1821/:5226/:5336/
:5893/:6245), zero `is_none` gates anywhere in the file. The audit's
site enumeration and overwrite mechanism verify verbatim
(`fit2-verify.txt`).

(b) Healed: `gate_reply_owed(tcb, client_idx) -> Option<usize>` installs
on the empty slot or returns the displaced idx; every former bare site
routes through it, and `resolve_displaced_reply_debt(server_idx,
displaced_idx)` tears the displaced pairing (clears reply_thread under
an identity check, disarms the deadline, arms `ipc_reply_lost` only
when `pending_ipc.is_none()`) -- including the commit-hold closures
that stash the displaced idx in an outer cell resolved post-hold.

(c) Residual: **F-ITA-REV-1** below.

### F-IT-3 -- real, healed

(a) Real at `4ece2db3b`: RECV_RESUME destructively took `pending_ipc`
(mod.rs:1323) before consulting `take_ipc_notified` (:1338); verbatim
receipt in `fit3-verify.txt`.

(b) Healed: `take_ipc_notified` now precedes `take_pending_ipc` on ALL
THREE consume sites -- SYS_RECV resume (mod.rs:1405 before :1433) and
both SYS_REPLY_RECV arms (:6155/:6170 and :6501/:6516). The sweep found
no other `take_pending_ipc` site in the tree.

(c) Residual: none.

### F-IT-4 -- real, healed on the audited pops, residual on the ready queue

(a) Real at `4ece2db3b`: each of the three pops' erased-entry else arm
wrote `head = None` AND `tail = None` then `return None` (endpoint.rs
send :547-549 and recv :778-781; notification.rs :277-279). Verbatim in
`fit4-verify.txt`. Sibling `head = None`-only arms are legit last-node
empties -- the audit's enumeration was precise.

(b) Healed: all three erased-entry arms now reclaim by walking
`prev_blocked` tail-ward bounded by `MAX_THREADS`, install the found
head, and clear the tail only when the queue is genuinely empty
(endpoint.rs:546-575 send, :806-835 recv; notification.rs:274-306).

(c) Residual: **F-ITA-REV-2** below. The `pop_*_already_locked`
variants the audit ruled are honest -- their callers pass a live
`&mut ThreadEntry`, so the erased case cannot occur there
(`records-verified.txt`).

## New findings

### F-ITA-REV-1 (M) -- fastpath CALL pairing installs `reply_owed` unconditionally

`kernel/src/arch/x86_64/syscall.rs:731`:
`receiver_entry.tcb.reply_owed = Some(current_idx);` inside the
`try_fastpath_lookup` SYS_CALL commit (door wired into the syscall asm
entry at :205/:313; reachability gates: `rax == 33`, `r10/r9/r15 == 0`,
cpu < 4, CAP_SPACE try_lock). The write is unconditional -- it
overwrites a standing debt exactly as F-IT-2 describes, and the heal's
`gate_reply_owed`/`resolve_displaced_reply_debt` live only in
syscall/mod.rs, so a bare CALL (the common path; `r15 == 0` means no
cap transfer) still silently clobbers the single-slot debt. The audit's
coverage table named `arch/x86_64/interrupts.rs ~991` as the only arch
surface walked; the 1444-line fastpath door impl was never read, so the
site escaped both the audit's "all six assign sites verified
unconditional; no busy-debt guard anywhere in the tree" claim and the
fix's site list. Present at base (`git show
4ece2db3b:kernel/src/arch/x86_64/syscall.rs:731`) and at tip. Note the
sibling fastpath arms are clean: the reply leg's `reply_owed.take()` at
:895 with restore-then-return on every bail arm is airtight, and the
:1328 next-client install is safe (the slot was just emptied by the
take). Severity M -- same consequence class as F-IT-2 (wrong-client
reply delivery; the displaced caller waits forever), reachable without
the slowpath's cap-transfer condition.

### F-ITA-REV-2 (m) -- ready-queue erased-entry head-stall (F-IT-4 class on the ready queue)

`kernel/src/sched/scheduler.rs:1700-1702` +
:2047-2081. `remove_from_ready_queues_inner` early-`return`s when the
linked node's `ThreadEntry` is erased, leaving the dead node linked.
`pick_next_inner` then sees `queue.head == Some(dead)` but resolves
`next == None`: `runnable` stays false, the remove call no-ops (same
early return), `curr = next = None`, the loop ends and the core falls
to `q.idle_idx`. The dead node remains `queue.head` permanently -- the
entire priority level is masked even though live waiters sit behind it,
and `ready_count` leaks. This is the F-IT-4 erased-entry reclaim class
on the ready queue: the audit's pop sweep covered the IPC wait/send/
recv/notify queues and the fix healed exactly those three arms, but the
ready queue's equivalent unlink/pick pair was never checked. Conditioned
reachability (a ThreadEntry must be erased while ready-linked) -- m,
matching F-IT-4's grade.

## Merge identity (question 1)

`628049c2c` is a two-parent merge, P1 `343d318bf` (integration), P2
`9376b929d` (audit lane tip). P1->M delta: 10 record files only, zero
kernel/src bytes. P2->M delta: junction unions only -- TRACK-U union
rows, AUDIT_FINDINGS union section, `.gitignore` union negations,
`AUDIT_CAP_LIFECYCLE.md` (a parallel audit's new doc arriving from P1),
and the audit pin's integrator census re-aim (only `assert_eq!`
underscore-grouped literals changed: 21_624->21_628, 1_209->1_213,
1_422->1_426, 1_384->1_404, 172_843->172_940). No parent line removed,
no graft. Record-only, union byte-honest. Receipts:
`merge-identity.txt`.

## Misclassification check (question 2)

- No finding was nit-classed that re-grades upward: F-IT-1/F-IT-2 at M
  hold (a phantom success on an IPC contract plus wrong-client delivery
  of deposited caps are major-severity semantics violations); F-IT-3/
  F-IT-4 at m hold (both need conditioned reachability).
- No "ruled" row was found defective: `pop_*_already_locked` live-entry
  guarantee verified; sched/mod.rs `reply_owed` assigns verified as
  self-test scaffolding; `set_pending_ipc` blind-overwrite sites
  (:931/:1683/:5341/:5414) sit inside `ipc_deposit_and_commit`
  revalidation holds (checked-held, not a finding); SYS_WAIT's consume
  arm (:4062-4131) consults destroyed+cancelled before bits.
- One classification error found by this lane, already counted inside
  F-ITA-REV-1: the audit's coverage table mislabels
  `arch/x86_64/interrupts.rs` as "the arch fastpath commit site" -- the
  fastpath IPC door lives in `arch/x86_64/syscall.rs` and carried a
  real defect. A scope-table label, not a finding row, so recorded in
  the F-ITA-REV-1 narrative rather than as its own row.

## Honest negatives that held

- Fastpath reply leg: `reply_owed.take()` :895, every bail arm restores
  then returns; :1328 install follows an emptied slot -- airtight.
- `wake_reply_waiters_of`: generation-pinned, touches only
  BlockedOnReceive|Suspended.
- `take_ipc_wait_cancelled` (sched:3305-3346) refuses when
  pending_ipc/reply_thread/ipc_notified stand -- verified.
- Teardown (`delete_thread_impl_inner` ~:5177+) clears every IPC field
  including reply_owed/blocked_on/queue links.
- No pending_ipc-vs-notified consume site outside the three healed arms.

## Records

- Pin: `kernel/tests/r01a-host/src/r_rev_audit_ipc_threads.rs` --
  merge-identity pin, per-finding real/healed re-derivations,
  residual-sweep pins, 2 expected-red `defect_*` pins (F-ITA-REV-1/2
  assert the healed state until the corr leg flips them), live census
  cells, bookkeeping, US-ASCII.
- Evidence: `kernel/logs/rev-audit-ipc-threads/` (merge-identity.txt,
  fit1-verify.txt .. fit4-verify.txt, residual-scan.txt,
  census-rederived.txt, records-verified.txt, suite.log).
- Sidecar: `kernel/logs/solo-integration/rev-audit-ipc-threads.cmd.txt`.
- Ledger: `docs/tracku/AUDIT_FINDINGS.md` `### rev-audit-ipc-threads
  findings` -- F-ITA-REV-1/2 OPEN, `corr pending`.
- TRACK-U: +1 END row `| rev-audit-ipc-threads |`; lib.rs x3 admits
  (sorted MODS, pair-adjacent ROWS, END decl + `successor_admits`
  hatch).
- Live census at pin: TRACK-U rows 1,218; `pub mod` decls 1,432;
  r01a-host `fn defect_` sites 1,420 + this file's own; kernel/src loc 173,581.

## Corrective addendum (corr-w25-ipc-doors)

Lane `corr-w25-ipc-doors` (branch `corr/w25-ipc-doors`, off
`wave1/integration` tip `49c272388`) closed this doc's owned door
finding (F-ITA-REV-1 belongs to sibling lane
`corr-w25-ipc-pairing`). The defect assert
`defect_m_itarev2_ready_queue_erased_reclaim` reads green at the
lane head -- every assert verbatim, flipped on real literals.

| Finding | Status | Heal |
| --- | --- | --- |
| F-ITA-REV-2 | CLOSED | `remove_from_ready_queues_inner`'s erased-entry arm no longer early-returns: the dead node's queue position is recovered by inversion -- a table scan finds the live predecessor (`next_ready` names the dead index) and successor (`prev_ready` names it), the level comes from the neighbour's `ready_pri` with `ready[l].head`/`tail` cursor coverage for the sole-member edge; each neighbour link is re-verified to still name the dead index before the splice, head/tail re-point, `ready_count` decrements. `pick_next_inner` can no longer mask an entire priority level on a stale `queue.head`. Defect pin: `defect_m_itarev2_ready_queue_erased_reclaim`. |

Pin: `kernel/tests/r01a-host/src/r_corr_w25_ipc_doors.rs`;
sidecar `kernel/logs/solo-integration/corr-w25-ipc-doors.cmd.txt`;
evidence `kernel/logs/corr-w25-ipc-doors/`; corr doc
`docs/tracku/CORR_W25_IPC_DOORS.md`.

## Corrective addendum (corr-w25-ipc-pairing)

| id | status | closure |
|----|--------|---------|
| F-ITA-REV-1 | CLOSED | the `rax==33` fastpath CALL arm no longer installs `reply_owed` unconditionally -- the leg refuses a busy debt (`!receiver_entry.tcb.reply_owed.is_none()` gate, arch/x86_64/syscall.rs) before `pop_recv_already_locked`, so a receiver already owing a reply takes the slowpath SYS_CALL where `gate_reply_owed` + `resolve_displaced_reply_debt` own the busy-slot discipline. The arch-equivalent gate preserves the no-allocation try_lock-only contract; the install literal and the :897 take / :1328 gate-equivalent install / ~20 `Some(reply_idx)` take-restore preserves are untouched. The install also stamps `reply_owed_gen` (F-IT-REV-4 heal). |

Defect pins: `defect_m_itarev1_fastpath_reply_owed_gated` (this file's pin, `r_rev_audit_ipc_threads.rs`) flipped GREEN by the gate literal; `defect_rev2_fastpath_install_ungated` (r_rev_fix_ipc_threads.rs) flipped GREEN by the same heal -- the two reviews reported one defect. Heal commit `41f47b0fa` on `corr/w25-ipc-pairing`; corr doc `docs/tracku/CORR_W25_IPC_PAIRING.md`.


# REV_AUDIT_SCHED -- hostile re-verification of the w25-audit-sched audit merge + its heal chain

Lane: `rev-audit-sched` (record-only hostile review; zero kernel/src
production bytes authored).

Under review:
- audit merge `c5fe9808c` (PR #832; parents `d8f9c92b2` integration /
  `fd69fa732` audit lane tip). Audit doc
  `docs/tracku/reviews/w25-audit-sched.md`, verdict `1c/2M/2m/3n`,
  audit base `ac73c9c31` (= merge-base of both parents = the audit
  lane's own base), pin `r_audit_sched`.
- heal merge `518bbb28e` (PR #837; lane `corr-w25-sched-switch-reap`,
  closes F-SCHED-10/11) and heal merge `5dcf9b86f` (PR #838; lane
  `corr-w25-sched-affinity-wake`, closes F-SCHED-12/13/14).
- review cut: `wave1-integration` tip `bed02437b` (this lane's base;
  successor merges between the heals and the review disclosed via the
  census re-aim chains -- findings re-derived on live sources).

Method: every finding site was re-read at audit base from `git show
ac73c9c31:<file>` blobs AND at review tip from live sources; the
audit pin's eight defect asserts were walked for honest construction
(real literals, flippable under a correct heal); the pin-point census
cells were re-counted at the merge and at the last integrator
re-aim; both merge-edge diffs were walked for undisclosed integrator
edits; the junction unions and the marker scan were re-run. Nothing
was trusted by citation.

**VERDICT: SOUND -- 0c / 0M / 0m / 2n.** All eight findings
re-derived REAL at the pinned base and the heals for the five merged
rows re-derived LANDED; the three OPEN findings stay armed-honest.
The merge itself is byte-honest (records-only on both edges, unions
byte-clean, census exact, re-aims disclosed). Two (n) findings on
the merged records: F-SAS-REV-1 (defect_sched15's assert is
unflippable by construction) + F-SAS-REV-2 (F-SCHED-13's
`resume (~4201)` site cite names an arm with no sched_ctx call at
base).

## Per-finding verdicts

| Finding | Real at base? | Healed at tip? | Residual? | Verdict |
|---------|---------------|----------------|-----------|---------|
| F-SCHED-10 (c) remote suspend switches on caller cpu | YES | YES | none found | real + healed |
| F-SCHED-11 (M) reaper blocking locks in hardirq paths | YES | YES | none found | real + healed |
| F-SCHED-12 (M) affinity direct-write missing state re-check | YES | YES | none found | real + healed |
| F-SCHED-13 (m) replenish resets period_start on re-admission | YES | YES | site-cite nit (**F-SAS-REV-2**) | real + healed + records nit |
| F-SCHED-14 (m) remote enqueue without preemption IPI | YES | YES | none found | real + healed |
| F-SCHED-15 (n) tail cost stored before the switch runs | YES | n/a (OPEN) | pin defect (**F-SAS-REV-1**) | real + armed (+ pin nit) |
| F-SCHED-16 (n) contended level abandoned via else-break | YES | n/a (OPEN) | none found | real + armed |
| F-SCHED-17 (n) pi-inheritance blocking locks on IRQ paths | YES | n/a (OPEN) | none found | real + armed |

### F-SCHED-10 -- real, healed

(a) Real at `ac73c9c31`: `suspend_thread`'s remote-Running arm called
`do_switch_inner(&mut q, cpu, thread_idx, next_idx);` on the probed
(victim's) cpu and ran `execute_switch(p)` post-hold; `execute_switch`
itself reads `current_cpu_index()` -- the local caller's cpu -- so the
caller banked its registers into the remote victim's `switch_ctx` and
resumed the remote pick's frame locally (same idx live on two cores).
Base literals: `do_switch_inner(&mut q, cpu, thread_idx, next_idx);`,
`execute_switch(p)`, `let cpu = crate::mm::tlb::current_cpu_index();`,
no `remote_suspend_kick`/`cpu == my_cpu` anywhere in the fn.

(b) Healed at tip: `suspend_thread` now carries
`let mut remote_suspend_kick: Option<usize> = None;`, the remote arm
behind `cpu == my_cpu` marks the victim Suspended under ITS queue hold
and records `remote_suspend_kick = Some(cpu)`; the post-hold block
`if let Some(victim_cpu) = remote_suspend_kick` fires
`send_preemption_ipi(LogicalCpuId::try_new(victim_cpu))` gated
`cpu_online(online_cpus_mask(), victim_cpu)`. The mark precedes the
kick. The victim's own vec250/timer arm performs the switch on ITS
cpu -- the audit's prescribed shape, verbatim.

### F-SCHED-11 -- real, healed

(a) Real at base: `execute_switch` calls
`clear_last_switched_out();` first thing; that sweep at base
acquires `THREADS[idx].lock()` and `PENDING_EXIT_VSPACES.lock()`,
reaches `delete_thread` -> `CAP_SPACE.lock()` ->
`PMM.lock().free`/`destroy_vspace` through
`delete_thread_reaping`, and is reachable from the timer tail
(`execute_switch(pending);` at :2729) and the vec250 yield-IPI arm
(:2950) -- blocking acquisitions on a hardirq-reachable path while
IF=1 holders (`drain_pending_irq_deliveries`'s CAP_SPACE hold in
abi.rs, the reclaim thread's sti window in space.rs) can never
release before the IRQ returns.

(b) Healed at tip: per-cpu latches
`static IN_IRQ_SWITCH: [AtomicBool; CORE_QUEUE_COUNT]` and
`static DEFERRED_REAP: [AtomicBool; CORE_QUEUE_COUNT]`; both
hardirq-reachable `execute_switch(pending);` sites are wrapped
`IN_IRQ_SWITCH[cpu].store(true) -> execute_switch -> store(false)`;
`clear_last_switched_out` gates the sweep on
`IN_IRQ_SWITCH[cpu].load(Ordering::Acquire)`, latches
`DEFERRED_REAP[cpu].store(true)` and returns early -- the
PENDING_EXIT_VSPACES table tolerates arbitrary retry delay, so
deferral is safe. The blocking chain itself still exists by design
(it runs on non-IRQ passes); the defect was reachability, and
reachability is now latched.

### F-SCHED-12 -- real, healed

(a) Real at base: `set_affinity_inner`'s direct-write arm re-checked
`entry.tcb.generation` and `entry.tcb.is_migrating` and then wrote
`entry.tcb.assigned_cpu = valid_cpu as u8;` with ZERO `entry.tcb.state`
read between the is_migrating re-check and the write (the
`state == ThreadState::Running` leg sits AFTER the write -- the
busy-refusal arm, not a probe). The sibling Ready arm refuses on
`state != Ready` (:4293-4298) -- the asymmetry the audit pinned.

(b) Healed at tip: `let probed_state_held = entry.tcb.state == state`
(:4466) followed by `if !probed_state_held` abort inside the hold
between the is_migrating re-check and the write -- a concurrent
resume/start between probe and mutation now aborts the affinity
write instead of stranding a live Ready node on the probed cpu's
queue.

### F-SCHED-13 -- real, healed (+ F-SAS-REV-2 site nit)

(a) Real at base: `sc.rs` `pub fn replenish` set BOTH
`self.remaining = self.budget;` AND `self.period_start = current_tick;`
while `check_replenish` only fired on `current_tick >= period_start +
period`. `sched_ctx.replenish(` stood at 6 scheduler.rs sites
(:2222 demote + :3730/:4701/:4822/:4855/:4905 re-admissions) plus 2
arch syscall handoffs (:791/:1115). Every wake re-armed the period
clock -- budget/period degenerated to budget-per-wake exactly as the
audit pinned.

(b) Healed at tip: `replenish` is top-up only
(`self.remaining = self.budget;`, no `period_start`);
`check_replenish` owns the rollover (`self.period_start =
current_tick;` inside the elapsed arm) and rides 7 re-admission
sites (:2167/:3742/:4262/:4805/:4947/:4983/:5036) incl. the resume
arm the doc mis-cited; verbatim `replenish` survives only at the
demote arm (:2222) and the two arch handoffs -- dispatch-quantum
refills where full replenish is the correct semantic, as the
addendum's sweep disclosed.

(c) F-SAS-REV-2 (n): the doc's site list cites `resume (~4201)` as a
replenish site and the ledger row carries `4201` -- but the base
`resume_thread_inner` window (:4137-4203) carries NO `sched_ctx`
call at all. Resume's Ready re-admission lacked the refill entirely
(the ~4201 site is the no-IPI Ready push that F-SCHED-14 cites;
post-heal the arm calls `check_replenish` at :4262). The universal
claim "every Ready re-admission calls sched_ctx.replenish" is
falsified by the very arm it cites. Imprecise site -- every other
cite re-derives exact; minted (n) on the merged records.

### F-SCHED-14 -- real, healed

(a) Real at base: `resume_thread_inner`/`start_thread_inner`/
`fault_reply_thread_inner` windows carry no `send_preemption_ipi`;
`unblock_thread_inner_pred` and `enqueue_remote_ready` do (the
publish-then-kick contrast). The idle heartbeat is CPU0-only
(`delay == 0 && current_cpu_index() == 0` arms
IDLE_CLOCK_HEARTBEAT_US) and `delay == 0` disarms
(`set_oneshot(0)`) -- a halted remote core with masked LAPIC
strands the runnable thread exactly as claimed.

(b) Healed at tip: `send_preemption_ipi` present inside the
resume (:4281), start (:4823), and fault-reply (:5067) windows --
all three doors kick the destination cpu.

### F-SCHED-15 -- real, still OPEN (+ F-SAS-REV-1 pin nit)

(a) Real at base AND live: `LAST_TAIL_US[cpu].store(tail_us,
Ordering::Release);` (:2716) precedes the next
`execute_switch(pending);` (:2729 base / :2734 live inside the
IN_IRQ_SWITCH wrap) -- switch+reap cost escapes the tail charge
into the new incumbent's next-tick elapsed. Ledger `pending |
OPEN`; defect literals unchanged.

(b) F-SAS-REV-1 (n): the merged audit pin's
`defect_sched15_switch_cost_outside_tail` is unflippable by
construction: it derives `exec = body[store..].find(
"execute_switch(pending);")` -- strictly after the store, so
`exec >= store` always -- then asserts `store > exec`,
unsatisfiable in EVERY code state. Defect-live fails it (as
intended), but every heal shape fails it too: a heal that stores
the tail after the switch still evaluates `store > exec == false`,
and removing the needle trips an `.expect()` panic. The pin can
never flip green; an F-SCHED-15 corrective's defect-flip evidence
silently dies. Heal = re-author the ordering check against the
first `execute_switch(pending);`.

### F-SCHED-16 -- real, still OPEN

Real at base AND live: `pick_next_inner`'s
`let Some(thread) = THREADS[idx].try_lock() else { ... break; };`
abandons the remainder of the priority level on contention (the
`curr = `/`continue` advance is absent in the arm window at both
revisions), and `handle_pull_task_ipi`'s steal scan carries the
same early-termination shape (`current_opt = next` on a failed
probe). Ledger `pending | OPEN`; defect literals unchanged.

### F-SCHED-17 -- real, still OPEN

Real at base AND live: `pi_placement_priority` blocking-locks
`THREADS[idx].lock()` (no `try_lock`/`defer`), called from
`push_ready_back_inner` ("TCB lock is free here" comment);
`pi_offer_chain` blocking-locks `THREADS[donor]`+`THREADS[peer]`;
`pi_move_donation` blocking-locks `THREADS[donor]`;
`pi_release_donation(idx)` inside the drain_expired_timer_events
purge loop (timer IRQ). The feature stays non-default
(`pi-inheritance = []`, `default = []`). Ledger `pending | OPEN`.

## Merge window

`git rev-list --parents -n1 c5fe9808c` -> `c5fe9808c d8f9c92b2
fd69fa732`; `merge-base` = `ac73c9c31` = the audit's pinned base.
P1->M name-set: 22 files, all records surfaces (rev-corr-u31-rev1
records + sibling pin re-aims); P2->M name-set: 23 files, all
records surfaces (union junctions + the audit pin's own disclosed
census re-aim). ZERO kernel/src on both edges. Junctions
(.gitignore/TRACK-U-NATIVE-USERLAND.md/lib.rs/AUDIT_FINDINGS.md)
drop zero content lines on the P2 edge. Marker scan
`^(<{7}|>{7}|\|{7})` empty on both edge diffs and on every merge
blob of the touched files. No undisclosed integrator edits: every
P2->M audit-pin diff line is a census literal or a Re-aim chain
comment; the pin carries the disclosed
`Re-aim (merge-w25-audit-sched)` / `(merge-corr-w25-sched-*)`
chains.

## Pin-point census re-derived

| cell | audit doc claim | merge `c5fe9808c` | last re-aim `5dcf9b86f` | live `bed02437b` |
|------|-----------------|-------------------|------------------------|-----------------|
| TRACK-U `\| ` rows | 1,246+1 | 1,247 | 1,252 | 1,256 |
| `pub mod ` decls | 1,460+1 | 1,461 | 1,466 | 1,470 |
| `fn defect_` sites - self | 1,546+14 | 1,555 | 1,555 | 1,589 |
| sched/ dir_loc | 9,042 | 9,042 | 9,242 | 9,242 |
| scheduler.rs | 6,592 | 6,592 | 6,781 | 6,781 |
| tcb.rs | -- | 686 | 686 | 686 |
| sc.rs | -- | 76 | 87 | 87 |
| kernel/src dir_loc | 174,805 | 174,805 | 175,270 | 175,270 |

The pin's live-red cells (rows/decls/sites) re-derive exactly at the
last re-aim merge `5dcf9b86f`: the reds are post-re-aim ambient
drift -- the integrator re-aim class the dispatch pre-disclosed --
not literals the audited merge corrupted.

## Ambient disclosures (verified, NOT minted)

- armed `defect_sched15/16/17` reds in `r_audit_sched` -- the OPEN
  findings' own contract (corr lanes pending).
- audit pin census cells red post-`5dcf9b86f` re-aim -- integrator
  re-aim class.
- nested `174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942
  /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ ->
  174_942 */` comment inside `r_audit_sched.rs` -- already-minted
  F-LD2B-REV-1 class (OPEN, corr-records lane queued).
- doc line-number drift on F-SCHED-10/11 cites (`~6307-6320` vs
  the :6307-6310 window; `:2728`/`:2950` vs :2729/:2950) --
  off-by-a-few references; the defect literals themselves re-derive
  verbatim. Same tolerance the audit itself applies.
- pre-existing markers docs/tracku/reviews/w25-fchmodat2.md:152-158
  -- outside the merge window.
- armed `defect_n_ld2brev1` -- F-LD2B-REV-1 OPEN upstream.

## Findings minted on the merged records

| ID | Sev | Site | Status |
|----|-----|------|--------|
| F-SAS-REV-1 | n | `r_audit_sched.rs::defect_sched15_switch_cost_outside_tail` -- `exec` derived inside `body[store..]` then `store > exec` asserted: unflippable in every code state | OPEN (fix lane pending) |
| F-SAS-REV-2 | n | `w25-audit-sched.md` + `AUDIT_FINDINGS.md` F-SCHED-13 `resume (~4201)` site cite -- the base arm carries no sched_ctx call at all | OPEN (fix lane pending) |

Ledger rows appended under `### rev-audit-sched findings`. Defect
pins `defect_n_sasrev1_sched15_order_assert_unflippable` +
`defect_n_sasrev2_sched13_resume_site_cite` in `r_rev_audit_sched`
armed red until a corrective leg lands.

## Evidence

`kernel/logs/rev-audit-sched/` -- merge-identity.txt, base-verify.txt,
heal-verify.txt, census-rederived.txt, markers-clean.txt,
records-verified.txt, suite.log. Sidecar
`kernel/logs/solo-integration/rev-audit-sched.cmd.txt`.

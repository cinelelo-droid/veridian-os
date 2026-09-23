# REV-IPC-1 — adversarial + fidelity review of `a-ipc-corr`

- **Lane:** `review/ipc-1` (cut from `hoplite/parion-f1e092d0` tip)
- **Corrective:** `corr/ipc-1` — `43582a78` ("corr a-ipc: fix all 13
  findings"), merged `ddb04d5a`; reviewed at integration tip
  `0d03d14f` ("propagate | sys family into whitelist pins + re-aim
  recount cells post-a-ipc-corr")
- **Subject report:** `docs/audits/AUDIT-REPORT-IPC-1.md`
- **Convention:** read-only on `kernel/src`, `user/`, `init/`,
  `bootloader/`, `shared/` — findings are reported, never fixed.
  Every "fixed" claim re-verified at the merged tree; anchors
  re-derived; every fix-shape checked for an evasion class (this
  corrective's whole point is fastpath/slowpath divergence).

Verdict: **REVISE** — 0 critical / 0 major / 1 minor / 2 nits
(0c/0M/1m/2n)

All thirteen fix claims verified landed at the merged tree at
claimed shapes and ≥ strength; all eight review axes closed. Three
findings: one latent semantic-parity gap in the exact class this
corrective targeted (fastpath chained pick's missing popped-client
revalidation — unreachable by construction today), and two nits
(F-IPC-REV-1-2: the named corrective report file does not exist;
F-IPC-REV-1-3: the pin file carries 16 `#[test]` fns against the
claimed "+14").

| sev | count |
|---|---|
| critical | 0 |
| major | 0 |
| minor | 1 |
| nit | 2 |

## Claim-fidelity census

Every claim in the `| a-ipc-corr |` ledger row + sidecar +
`r_ipc_corr` pins was re-derived at `0d03d14f` (kernel/src is
byte-identical between merge `ddb04d5a` and tip — zero
`git log ddb04d5a..HEAD -- kernel/src`):

- **F-IPC-1-1 (critical → VERIFIED-FIXED)** — `suspend_thread`'s
  BlockedOn* arm refuses `q.current == Some(thread_idx)`
  (`sched/scheduler.rs:3072`); the Running arm marks + `do_switch`
  (:3097-3106); settled-wait arm marks + arms `ipc_wait_cancelled`
  under the same-state gate + `unlink_ipc_waiter = true` (:3090) →
  post-hold `remove_thread_from_ipc_queues` (:3110-3115, CAP_SPACE
  outermost, never nested under CQ+THREADS); `block_current`
  carries a mark-preserving `s == ThreadState::Suspended` leg
  (:2418-2428 — is_blocked set, mark survives, switch proceeds);
  `resume_thread` refuses `q.current == Some(thread_idx)`
  (:3151-3153); `unblock_thread`'s `_ => {}` on Suspended can't
  resurrect (:2828+); `prepare_waiter`/`push_wait` refuse
  `state == Suspended || ipc_wait_cancelled` (endpoint.rs:115-117,
  notification.rs's prepare); the SYS_TCB_SUSPEND door pre-unlinks
  `remove_thread_from_ipc_queues(target_idx)` (:1750) before the
  sole `suspend_thread` callsite (:1752). The two-core invariant —
  a TCB index queue-linked at most once — holds by construction on
  every edge: pre-block, settled, mid-resume, migration
  (`migrate_thread_core` requires `Ready && active_on_cpu.is_none()
  && !is_migrating`, :3310-3314; `set_affinity` refuses blocked /
  running, :3254-3265), and delete (`dying` mark → unconditional
  membership purge → per-loop backstop, :3640+).
- **F-IPC-1-2 (major → VERIFIED-FIXED)** — 2 arm sites
  (syscall/mod.rs:539, :595 — both SYS_RECV deposit-failure legs)
  ↔ 9 consume sites: SYS_SEND :438 + all eight SYS_CALL resume
  legs (:3350, :3453, :3600, :3646, :3693, :3739, :3780, :3801),
  each `Some(err) => err`, `None => read_volatile(&frame.rax)` —
  merge-note census byte-exact (`None => read_volatile` = 9).
  Every flag consume also clears it (`take_ipc_timeout` :2648,
  `take_ipc_object_destroyed` :2688, `take_ipc_wait_cancelled`
  :2732), so the flag cannot survive any wake path; the four
  non-consuming `read_volatile` legs (:691 SYS_RECV, :4461/:4689/
  :4915 SYS_REPLY_RECV) are unreachable for an armed flag — arms
  land only on popped send-side producers whose own resume legs
  all consume.
- **F-IPC-1-3 (major → VERIFIED-FIXED)** — fastpath chained arm
  sources `let next_badge = next_client_entry.tcb.ipc_badge`
  (arch/x86_64/syscall.rs:872) into `target_rdi = next_badge`
  (:1008); a cap-carrying queued send refuses pre-pop
  (`next_has_caps` = `extra_caps != 0 || cap_transfer.any(Some)`,
  :854-861) so the slowpath deposit leg owns it.
- **F-IPC-1-4 (major → VERIFIED-FIXED)** — `let next_is_call =
  next_frame.rax == 33` (:876); the pairing trio sits under
  `if next_is_call` (:931-934: BlockedOnReceive + reply_owed +
  reply_thread), plain sends complete `state = Ready` +
  `push_ready_back_inner` (:936/:991); PI donation gated
  `if next_is_call` (:943).
- **F-IPC-1-5 (major → VERIFIED-FIXED)** — `reply_thread` consumed
  at every delivery leg: slowpath commit closure (:4022), fastpath
  no-next arm (:732), fastpath chained arm (:909). Census mod 3 /
  sched 5 / fastpath 2 = 10 consume sites (the 11th
  `reply_thread = None` is TCB init at sched/mod.rs:633, not a
  consume).
- **F-IPC-1-6 (major → VERIFIED-FIXED)** — fastpath reply leg
  revalidates `client_entry.tcb.reply_thread != Some(current_idx)`
  after `reply_owed.take()` → restore binding + defer (:600-604);
  slowpath gates `state == BlockedOnReceive && reply_thread ==
  Some(server_idx)` (:3890-3891) then drops the torn binding +
  MAX (:3902-3913). The forged-reply cross-server class is closed
  on both paths.
- **F-IPC-1-7 (major → VERIFIED-FIXED)** — `handle_user_fault`'s
  `SendResult::Blocked` arm unlinks the just-queued node
  (`remove_thread_from_ipc_queues(current_idx)` :745) BEFORE
  `block_current(Faulted)` (:746) — post-hold unlink ordering;
  `fault_reply_thread` carries the pre-hold state gate
  (Faulted|BlockedOnException, sched:3482) + `remove_thread_from_
  ipc_queues` (:3502-3504) + reply_thread/reply_owed clears
  (:3527-3528) + per-action pending clears — parity with the SYS_
  ERR_IPC_COPYOUT contract.
- **F-IPC-1-8 (minor → VERIFIED-FIXED)** — `take_ipc_wait_
  cancelled` carries the outrank guard (:2723 — pending_ipc ||
  reply_thread consume first) + the sibling post-hold
  `remove_thread_from_ipc_queues(thread_idx)` (:2747).
- **F-IPC-1-9 (minor → VERIFIED-FIXED)** — all nine pop
  head-advance writes gated: endpoint 4 `entry.tcb` (:496, :521,
  :722, :753) + 4 `next_entry.tcb` (:842, :869, :952, :980) +
  notification 1 (`pop_wait`). Ungated `prev_blocked = None`
  survivors are the popped node's own self-clears — legal.
- **F-IPC-1-10 (note → VERIFIED-FIXED)** — symmetric flag clears:
  all three `take_ipc_*` consumes clear the full sibling trio
  (cancelled clears object_destroyed + timed_out; timeout clears
  cancelled + destroyed; destroyed clears cancelled + timed_out).
- **F-IPC-1-11 (note → VERIFIED-FIXED per merged disposition)** —
  door refuses `!tx_is_call` (binding already consumed by
  `reply_owed.take()` + `u64::MAX`, :3949) + in-hold plan
  revalidation `f.rax != SYS_CALL` → Rejected (:4003) +
  documented-dead arm kept at :4029-4108 (r14-keyed
  `let tx_out_ptr = tx_frame.r14`, mirrored register writes,
  SYS_ERR_IPC_COPYOUT propagation — the merge-note's dead-by-gate
  drift-witness). Censuses byte-exact: `let tx_out_ptr =
  tx_frame.r14;` = 2, `tx_frame.r12 = cap_slots[0];` = 2,
  `tx_frame.rax = SYS_ERR_IPC_COPYOUT;` = 2, `if tx_frame.rax !=
  SYS_CALL {` = 1, endpoint-gone `None => u64::MAX` = 2 (:4696,
  :4918), zero `tx_frame.r14 = frame.r14` echoes.
- **F-IPC-1-12 (minor → VERIFIED-FIXED)** — slowpath chained pick
  checks `is_migrating` → `ep.push_send_front` restore +
  no-client arm (:4204-4216); 7 `push_send_front` restore sites
  across the reply arms (:4210, :4237, :4372, :4487, :4557,
  :4721, :4787); fastpath refuses `next_client_entry.tcb.
  is_migrating` BEFORE the pop (:844) — no restore needed, the
  migrator's commit path is never raced.
- **F-IPC-1-13 (note → VERIFIED-FIXED)** — SYS_WAIT refuses
  `frame.r15 != 0` (:2310 — "r15 deadline unsupported"; the
  deadline word is not wired); the fault-forward `badge: 0`
  carries the kernel-provenance comment (interrupts.rs:660-662 —
  "badge names a channel cap — the kernel is the producer of a
  fault forward, so 0 is the correct provenance").

## Evasion hunt (axis 2 — third-surface enumeration)

Every site implementing endpoint pop / pair / deposit / badge /
timeout-consume semantics was enumerated and shape-checked:

- **pop surfaces** — `ep.pop_send()` (syscall/mod.rs:4182 chained
  pick — gen+state `BlockedOnSend` revalidated at :4189-4195;
  cap/space.rs:9035 destroy-drain sweep — unlink-only, conformant;
  endpoint.rs:1202 `receive()` internal — deposit path conformant),
  `ep.pop_send_already_locked` (fastpath :889 — bound+dying gates;
  see F-IPC-REV-1-1), `ep.pop_recv()` (mod.rs:3305 — gen+state
  `BlockedOnReceive` revalidated :3315-3321 + `push_recv_front`
  restore :3338), `ep.pop_recv_already_locked` (fastpath :426 —
  `state != BlockedOnReceive` + `rax != 34` + `r14 != 0` gates
  :398-411), `notif.pop_wait()` (notification.rs:307/:325,
  space.rs:9046 drain), `pi_selftest` (test-cfg only).
- **pair surfaces** — `pair_pending_call` (mod.rs:697, :4406,
  :4627, :4852 — all is_syscall-gated), `commit_reply_link`
  (sched/mod.rs:398), fastpath CALL-arm pair (:470-471), fastpath
  chained pair (:931-934 is_call-gated), fastpath reply leg
  (:572-604 take + identity gate + per-refuse restore — all 21
  post-take `return 0` legs restore `reply_owed`).
- **deposit surfaces** — `ipc_deposit_and_commit` (mod.rs:344,
  :553, :3382, :3475, :4248, :4514, :4747 + sched probes
  :511/:555/:596 — each carries gen + expected_state + single-hold
  revalidation), `ipc_reply_deposit_and_commit` (:3965 — the
  in-hold plan revalidation lives in its closure), fault-forward
  `commit_pending_ipc` (interrupts.rs:714).
- **badge surfaces** — chained arm `next_badge` (:872→:1008);
  pending/Received arms write the receiver cap badge per the
  ulib-corr disposition (unchanged by this corrective); fault
  forward `badge: 0` documented (:660-662).
- **timeout-consume surfaces** — `arm_ipc_timeout_from_frame` at
  all 12 block legs (SYS_SEND :433, SYS_RECV :652, SYS_CALL ×8,
  SYS_REPLY_RECV ×3 — SYS_WAIT excluded by ABI and now refusing
  `r15 != 0`), `drain_expired_timer_events` (gen+state+seq
  revalidation, sched:2336-2342), `purge_ipc_waiter` (tuple-keyed
  refuse, cap:7870), the flag-trio consume chains on every block
  leg.

**No third implementation of the fixed semantics survives.** The
one divergence found is latent (F-IPC-REV-1-1).

## Suspend-window proof (axis 3 — two-core invariant)

A TCB index is queue-linked at most once, proven on every edge:

1. **pre-block** — `suspend_thread` refuses when `BlockedOn* &&
   q.current == Some(idx)` (:3072-3076); the caller retries
   against the settled wait.
2. **settled** — the door pre-unlinks (:1750) then the BlockedOn
   arm marks Suspended + arms cancel + `unlink_ipc_waiter` →
   post-hold `remove_thread_from_ipc_queues` (:3090-3115);
   CAP_SPACE is taken with no scheduler locks held.
3. **mid-resume** — `resume_thread` refuses `q.current ==
   Some(thread_idx)` (:3151-3153) — a still-running TCB is never
   double-enqueued; `unblock_thread` `_ => {}` on Suspended.
4. **migration** — requires `state == Ready &&
   active_on_cpu.is_none() && !is_migrating` (:3310-3314); both
   chained picks refuse/restore `is_migrating` (fastpath pre-pop
   :844, slowpath `push_send_front` :4210).
5. **delete** — `dying` mark pre-purge + unconditional
   `remove_thread_from_ipc_queues` + per-loop backstop for
   non-Running/Ready states (:3640+); pops refuse `dying` nodes.
6. **bind** — `prepare_waiter`/`push_wait` refuse Suspended or
   `ipc_wait_cancelled` waiters outright (endpoint.rs:115-117).

## Consume symmetry (axis 5)

2 arm ↔ 9 consume verified leg-by-leg; the flag dies on every
consume path (typed-error legs AND the flag-trio legs all clear
`pending_send_error`); the 9th+ non-consuming legs (SYS_RECV
:691, REPLY_RECV :4461/:4689/:4915) are unreachable for the flag
— no producer ever resumes on them.

## REPLY_THREAD lifecycle (axis 6)

10 delivery-consume sites (mod 3 / sched 5 / fastpath 2) + 1 TCB
init (sched/mod.rs:633). `reply_owed.take()` consumes the binding
on entry; every fastpath refuse leg restores it (21/21 post-take
sites); the forged-reply gate exists on both paths. The
cross-server forged-reply class is closed.

## Pins strength (axis 7)

The 14 `r_ipc_corr` pins were each re-checked against the merged
source — every asserted needle is present at the asserted count
(the pin file's 14 `#[test]` fns are real; its anchors are the
post-fix shapes). Collateral re-aims (`r28_4` chain-pair anchor,
`r_arch_corr` handlerless window, `r_ulib_*` ×6, recount
constants in `r42_2`/`r42_6`/`r_boot_rev1`/`r_comp_rev1`/
`r_mem_rev1`, `r_ipc_audit1` defect flips) carry `// Re-aim
(a-ipc-corr):` markers and assert post-fix truth at ≥ strength —
no strength loss hidden as a re-aim (the re-aimed counts were
independently re-derived by this lane and match).

## Recount (axis 8)

Mechanical recount of `kernel/src` at this lane's tree (r42_6
convention — .rs files, `\n` bytes, `unsafe fn`/`unsafe {`/
`unsafe impl` lines, `asm!` lines):

**248 files / 144,751 LoC / 559 unsafe / 133 asm!**

The corrective's own-cut claim (248/144,512/561/133) is honestly
bounded to its lane cut pre-sys-merge; the merge-repair re-aim
in `r42_6` documents the merged-truth delta (+430 LoC, −2 unsafe
over the merged base) and asserts 144,751/559 — this lane's
recount reproduces the merged truth byte-exact.

## Findings

| id | class | file:line | summary | corrective scope |
|---|---|---|---|---|
| F-IPC-REV-1-1 | minor | kernel/src/ipc/endpoint.rs:895-907 + kernel/src/arch/x86_64/syscall.rs:806-896 | the fastpath's chained next-client pick lacks the popped peer's `generation + state == BlockedOnSend` revalidation — `pop_send_already_locked` checks bound+dying only; the slowpath carries the filter at mod.rs:4189-4195 and the fastpath's own CALL-delivery arm carries `state != BlockedOnReceive` at :398 — the same fastpath/slowpath semantic-parity class this corrective fixed elsewhere. **Latent — unreachable today**: a linked node's state can't leave `BlockedOnSend` (prepare_waiter refuses Suspended/cancelled at bind; suspend's sole caller pre-unlinks; delete marks `dying`, which is gated). Defense-in-depth: assert `gen+state` at the chained pick so a future `suspend_thread` caller or unlink-path change can't silently reopen the class. | adjacent — the corrective ported is_migrating/cap refuses but not the state filter |
| F-IPC-REV-1-2 | nit | docs/corr/A-IPC-1-CORRECTIVE.md (absent) | the named corrective report file does not exist — the claims live in `kernel/logs/solo-integration/a-ipc-corr.cmd.txt`, the `| a-ipc-corr |` ledger row, and `r_ipc_corr`'s pin comments. All claims were still recoverable and verified; the missing artifact is a report-shape gap only. | report-shape |
| F-IPC-REV-1-3 | nit | kernel/tests/r01a-host/src/r_ipc_corr.rs | the "+14" pin count (commit subject + sidecar PINS + ledger row) vs the file's 16 `#[test]` fns — the same count-cell class as F-SYS-REV-1-1. | report-shape |

## Per-fix verdicts

| fix | verdict |
|---|---|
| F-IPC-1-1 (critical) | VERIFIED-FIXED — all six edges of the two-core invariant closed |
| F-IPC-1-2 | VERIFIED-FIXED — 2↔9 arm/consume + per-leg shape |
| F-IPC-1-3 | VERIFIED-FIXED — sender-badge provenance + cap refuse pre-pop |
| F-IPC-1-4 | VERIFIED-FIXED — `next_is_call` pairing gate + PI donation gate |
| F-IPC-1-5 | VERIFIED-FIXED — 10-site consume census |
| F-IPC-1-6 | VERIFIED-FIXED — identity gates on both paths |
| F-IPC-1-7 | VERIFIED-FIXED — unlink-then-Faulted + reply-field parity |
| F-IPC-1-8 | VERIFIED-FIXED — cancel consume sibling unlink |
| F-IPC-1-9 | VERIFIED-FIXED — 9/9 head-advance writes gated |
| F-IPC-1-10 | VERIFIED-FIXED — symmetric sibling clears |
| F-IPC-1-11 | VERIFIED-FIXED per merged disposition — double gate + dead arm kept as drift-witness |
| F-IPC-1-12 | VERIFIED-FIXED — fastpath pre-pop refuse + 7 slowpath restores |
| F-IPC-1-13 | VERIFIED-FIXED — r15 refuse + `badge: 0` provenance comment |

## Residuals carried forward

- F-IPC-REV-1-1 (minor, latent): the chained pick's missing
  `gen+state` revalidation — add it to `pop_send_already_locked`
  or the call site if a future lane makes a linked non-
  `BlockedOnSend` node reachable.
- F-IPC-REV-1-2 (nit): write `docs/corr/A-IPC-1-CORRECTIVE.md`
  or amend the lane contract so the named report file exists;
  F-IPC-REV-1-3 (nit): correct the "+14" pin-count cell to 16
  wherever it is quoted (commit subject already landed — the
  sidecar PINS + ledger-row cells carry the claim).
- Pre-existing ghosts bounded by prior dispositions: the
  ghost-node/cancel-consume ordering (F-IPC-1-8's backstop),
  DROPPED_IPC_PURGES bound, PI bounded staleness — unchanged.
- Interleave-3 (Running-arm suspend inside a door prologue →
  unconditional `BlockedOn*` self-publish overwrite): outcome is
  equivalent to suspend-then-resume (proper link, deliverable
  wait, single queue membership) — cosmetic, not a corruption
  class.

## Evidence record

- Gates (recorded verbatim in `kernel/logs/solo-integration/
  ipc-rev-1.cmd.txt`): `cd /tmp && RUST_MIN_STACK=16777216 cargo
  test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` +
  `tools/check-abi-freeze.sh`.
- Baseline at branch base `0d03d14f` before lane changes:
  3703 passed / 0 failed / 19 ignored.
- Ancestry pin fallout: none observed at baseline.
- TCG-only evidence, never hardware; TCG not re-run on this lane
  (review-lane convention).
- Recount method per r42_6 convention (re-executed, not copied):
  248/144,751/559/133.

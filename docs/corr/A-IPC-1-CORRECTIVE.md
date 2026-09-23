# A-IPC-1 Corrective — AUDIT-REPORT-IPC-1 findings

Lane: `a-ipc-corr` · branch `corr/ipc-1` · one commit `fcc31080`
("corr a-ipc: ×1") · cut from `hoplite/parion-f1e092d0` tip `43582a78`,
merged `ddb04d5a`. Anchors re-derived at `43582a78`; the audit's own
anchors were re-derived at `da02cc07` — post-merge line numbers differ,
so every anchor below is cited by shape. This file was written
retroactively by `ipc-r1-corr` discharging F-IPC-REV-1-2: at the
corrective's merge the claims lived only in the sidecar
(`kernel/logs/solo-integration/a-ipc-corr.cmd.txt`), the `| a-ipc-corr |`
U-ledger row, and `r_ipc_corr`'s pin comments — this is the standard
report consolidating them.

Convention: one commit `corr a-ipc: ×1`; semantic fixes only —
`shared/src/syscall_abi.rs` byte-identical (`tools/check-abi-freeze.sh`
PASS); host pins re-aimed at equal-or-greater strength in `r_ipc_audit1.rs`
plus +16 new post-fix pins in `r_ipc_corr.rs` (wired at the END of lib.rs;
the "+14" cells the commit subject + sidecar + ledger row originally
carried were restated to the true 16 by `ipc-r1-corr` — the subject
stands as immutable history). TCG-only evidence; nothing here claims
hardware.

## Dispositions

| finding | verdict | pre anchor (audit tree `da02cc07`) | post anchor (merge `ddb04d5a`, review-verified `0d03d14f`) | what landed |
| --- | --- | --- | --- | --- |
| F-IPC-1-1 (critical) | **FIXED** | `ipc/endpoint.rs` `send`/`receive` interpose window; `sched/scheduler.rs` suspend ~:2985-3032 / resume ~:3059 / `block_current` ~:2394-2415 | `scheduler.rs` suspend/resume/block_current legs; `endpoint.rs` `prepare_waiter`/`push_wait` refusals | The suspend/pre-block interpose window closed on every edge: `suspend_thread` refuses `BlockedOn* && q.current == Some(idx)` (a committed IPC is not suspendable inside its own pre-block window — the caller retries against the settled wait), marks+arms settled waits then post-hold unlinks via `remove_thread_from_ipc_queues` (CAP_SPACE outermost, never nested under CQ+THREADS); `block_current` admits `Suspended` as a first-class mark-preserving leg so a marked thread is never "running while marked"; `resume_thread` refuses a still-`q.current` re-enqueue — "a TCB index is on at most one scheduler queue" holds by construction; `prepare_waiter`/`push_wait` refuse Suspended-or-cancelled waiters outright. Ruling (a) chosen — refuse the pre-block window (smallest blast radius under suspend→cancel and suspend→fault-forward interleavings). |
| F-IPC-1-2 (major) | **FIXED** | `mod.rs` SYS_RECV arm site ~:539/:595; CALL resume legs consuming nothing | `mod.rs` arm :539/:595 ↔ consume :438 + :3350/:3453/:3600/:3646/:3693/:3739/:3780/:3801 | `pending_send_error` arm/consume is symmetric — all eight SYS_CALL resume legs run the SYS_SEND `take()` shape (`Some(err) => err`, `None => read_volatile(&frame.rax)`); the fabricated word0=33 reply chain is gone. 2 arm sites ↔ 9 consume sites; every flag consume clears the flag (`take_ipc_timeout`/`take_ipc_object_destroyed`/`take_ipc_wait_cancelled`), so the flag cannot survive a wake. |
| F-IPC-1-3 (major) | **FIXED** | `arch/x86_64/syscall.rs` chained arm `endpoint_cap.badge` ~:831-872 | `arch/x86_64/syscall.rs` :872 (`next_badge = next_client_entry.tcb.ipc_badge`) → :1008 (`target_rdi`); cap refuse :854-861 | The fastpath chained arm sources the queued client's committed `ipc_badge` (`next_badge`) instead of the server's own `endpoint_cap.badge` — the sole remaining endpoint-cap badge write is the CALL arm's (= the caller's own cap). A cap-carrying queued send refuses the register-only fastpath BEFORE the pop (`next_has_caps` = `extra_caps != 0 || cap_transfer.any(Some)`) so the slowpath deposit leg owns it. |
| F-IPC-1-4 (major) | **FIXED** | `arch/x86_64/syscall.rs` :831-872 unconditional reply-pairing; `cap_transfer` never deposited | `arch/x86_64/syscall.rs` :876 (`next_is_call = next_frame.rax == 33`); trio :931-934; `push_ready_back_inner` :936/:991; PI gate :943 | The pairing trio sits under `if next_is_call`: plain queued sends complete `state = Ready` + `push_ready_back_inner`; PI donation is CALL-only. A queued `SYS_SEND` producer is never committed `BlockedOnReceive`/`reply_thread`-paired and its `cap_transfer` is never silently dropped (the pre-pop refuse routes it to the slowpath deposit leg). |
| F-IPC-1-5 (major) | **FIXED** | `reply_thread` clear-site census: suspend gate ~:3028 refuses the next wait | `mod.rs` commit closure :4022; fastpath no-next :732, chained :909 (review-tree cites) | `reply_thread` is consumed at every delivery leg: the slowpath `ipc_reply_deposit_and_commit` commit closure + both fastpath arms (chained + no-next) clear it — census sched 5 / mod 3 / fastpath 2 = 10 consume sites (the 11th `reply_thread = None` is TCB init, not a consume); `fault_reply_thread` gained reply-field parity. The post-a-sch-corr `SYS_ERR_IPC_CANCELLED` arm-gate can no longer be suppressed by a completed call's stale pair. |
| F-IPC-1-6 (major) | **FIXED** | `arch/x86_64/syscall.rs` reply leg :572-626 never re-checks `reply_thread` | `arch/x86_64/syscall.rs` :600-604 (`reply_thread != Some(current_idx)` → restore + defer); slowpath `mod.rs` :3890-3891, drop :3902-3913 | The fastpath reply leg revalidates `client_entry.tcb.reply_thread != Some(current_idx)` after `reply_owed.take()`, restoring the binding and deferring to the slowpath's own `== Some(server_idx)` gate — a forged reply from the wrong server is honored by neither path. The stale-`reply_owed` cross-server injection class is closed. |
| F-IPC-1-7 (major) | **FIXED** | `arch/x86_64/interrupts.rs` `handle_user_fault` `SendResult::Blocked` arm queued-then-parked | `interrupts.rs` :745 unlink-before-`block_current(Faulted)` :746; `sched/scheduler.rs` `fault_reply_thread` :3482/:3502-3504/:3527-3528 | `handle_user_fault`'s Blocked arm unlinks the just-queued node (`remove_thread_from_ipc_queues(current_idx)`) BEFORE the Faulted park — post-hold unlink, outside every scheduler hold — so a handler armed later sees park-equivalent semantics (pops no longer surface the spurious `u64::MAX`). `fault_reply_thread` gained field-clear parity: `reply_thread`/`reply_owed` clears + conditional queue unlink on every fault-reply action. |
| F-IPC-1-8 (minor) | **FIXED** | `sched/scheduler.rs` `take_ipc_wait_cancelled` ~:2691-2717 — the one consume without the sibling unlink | `scheduler.rs` :2723 outrank guard + :2747 `remove_thread_from_ipc_queues(thread_idx)` | `take_ipc_wait_cancelled` carries the outrank guard (pending_ipc || reply_thread consume first) + the sibling post-hold `remove_thread_from_ipc_queues` backstop — a cancelled-while-linked node cannot stay bound+linked as a ghost. |
| F-IPC-1-9 (minor) | **FIXED** | `ipc/endpoint.rs` pop head-advance :503-511/:726-734/:832-836/:934-938 + notification ~:186-194 ungated `prev` writes | endpoint 4 `entry.tcb` (:496/:521/:722/:753) + 4 `next_entry.tcb` (:842/:869/:952/:980) + notification `pop_wait` 1 — all `is_bound_here`-gated | All nine pop head-advance writes now sit under `is_bound_here` — a foreign-bound neighbor's LIVE `prev_blocked` is never cleared. The sole ungated `prev_blocked = None` survivors are the popped node's own self-clears — legal. |
| F-IPC-1-10 (note) | **FIXED** | `sched/scheduler.rs` asymmetric cross-flag clears | all three `take_ipc_*` consumes | Wake-flag consumes clear sibling flags symmetrically: cancel clears `ipc_object_destroyed`; timeout/destroyed clear `ipc_wait_cancelled`/`ipc_timed_out`. No surviving flag mis-reports on a later bare wake. |
| F-IPC-1-11 (note) | **FIXED** | `mod.rs` :3848-3896 raw-echo non-CALL reply arm + live `tx_frame.r14 = frame.r14` echo | door refuse :3949 (`!tx_is_call` → binding consumed + `u64::MAX`); plan closure :4003 (`f.rax != SYS_CALL` → Rejected); documented-dead arm kept :4029-4108 | The non-CALL confused-deputy shape is closed two-deep: the door refuses a non-call target outright (binding consumed + MAX) AND the in-hold plan revalidation maps a swapped frame to Rejected; `tx_frame.r14 = frame.r14` echo gone from both arms. The dead arm itself is kept as drift-witness — see disposition below. |
| F-IPC-1-12 (minor→note class) | **FIXED** | chained picks skip `is_migrating`: slowpath filter :3973-3979, fastpath `assigned_cpu` only :805-810 | slowpath :4204-4216 `push_send_front` restore + 7 restore sites (:4210/:4237/:4372/:4487/:4557/:4721/:4787); fastpath pre-pop refuse :844 | Both chained filters carry `is_migrating`: the fastpath refuses BEFORE the pop (no restore needed — the migrator's commit path is never raced); the slowpath restores via `push_send_front` + the no-client arm. A mid-migration client's queued message is never committed while migration machinery edits its state/queues. |
| F-IPC-1-13 (note) | **FIXED** | SYS_WAIT :2287-2343 unarmed deadline; `interrupts.rs` `badge: 0` undocumented | `mod.rs` :2310 (`frame.r15 != 0` → refuse); `interrupts.rs` :660-662 provenance comment | The SYS_WAIT door refuses `r15 != 0` — the deadline word is not wired, so arming it is refused rather than silently never lapsing. The fault-forward `badge: 0` carries the kernel-provenance comment ("badge names a channel cap — the kernel is the producer of a fault forward, so 0 is the correct provenance"). |

## Merge-note census (verified byte-exact at `0d03d14f`)

- `pending_send_error` arms 2 (`mod.rs` :539/:595) ↔ consumes 9
  (SYS_SEND :438 + eight SYS_CALL resume legs); `None => read_volatile`
  = 9; the four non-consuming `read_volatile` legs (SYS_RECV :691,
  REPLY_RECV :4461/:4689/:4915) are unreachable for an armed flag.
- `reply_thread` consume census: sched 5 / mod 3 / fastpath 2 = 10
  consume sites (the 11th `reply_thread = None` is TCB init).
- Head-advance census: 4+4+1 gated writes — endpoint `entry.tcb` ×4,
  `next_entry.tcb` ×4, notification `pop_wait` ×1 — all under
  `is_bound_here`.
- `push_send_front` restores across the reply arms: 7 sites.
- F-IPC-1-11 censuses (the double gate + dead arm): `let tx_out_ptr =
  tx_frame.r14;` = 2, `tx_frame.r12 = cap_slots[0];` = 2,
  `tx_frame.rax = SYS_ERR_IPC_COPYOUT;` = 2, `if tx_frame.rax !=
  SYS_CALL {` = 1, endpoint-gone `None => u64::MAX` = 2 (:4696, :4918),
  zero `tx_frame.r14 = frame.r14` echoes.

## Documented-dead-arm disposition (F-IPC-1-11)

The non-CALL reply arm (`mod.rs` :4029-4108 — r14-keyed
`let tx_out_ptr = tx_frame.r14`, mirrored register writes,
`SYS_ERR_IPC_COPYOUT` propagation) is **kept as drift-witness**, not
deleted: the two live gates above it (door refuse `!tx_is_call` →
consumed binding + MAX; in-hold plan `f.rax != SYS_CALL` → Rejected)
make it dead-by-gate, and keeping the arm textually aligned to the CALL
twin means a copy can never re-plant the stale shapes the audit flagged
(raw server-register echoes, `tx_frame.rsi` as out-ptr,
`tx_frame.r14 = frame.r14`). The censuses above pin the double gate +
the dead arm's aligned shape byte-exact.

## Mechanical recount — `kernel/src`

| measure | before | lane tree (`43582a78` cut) | merged (`ddb04d5a`, renumbered) |
| --- | ---: | ---: | ---: |
| `.rs` files | 248 | 248 | 248 |
| LoC | 144,149 | **144,512** (+363) | **144,751** (+430 over the merged base) |
| lexical unsafe | 560 | **561** (+1) | **559** (+1 vs the merged 558) |
| `asm!` | 133 | 133 | 133 |

Delta (lane tree): `syscall/mod` +122 (the F-IPC-1-2 eight-site
consume + F-IPC-1-11 door refuse + F-IPC-1-12 restore), `arch/` +94
(`x86_64/syscall` +82 — the F-IPC-1-3/-1-4/-1-6 chained-arm semantics +
F-IPC-1-5 clears; `x86_64/interrupts` +12 — the F-IPC-1-7 unlink +
F-IPC-1-13 comment), `sched/` +86 (F-IPC-1-1 edges + F-IPC-1-7 parity +
F-IPC-1-8/-1-10 clears), `ipc/` +61 (`endpoint` +45 + `notification`
+16 — F-IPC-1-9 gated advances + waiter refusals); +1 unsafe (the
reply-leg door's `unsafe {}` frame reads inside the gen+state hold,
syscall `mod` 35→37 merged). The lane cut pre-sys-merge at
144,512/561 — the merged figure 144,751/559 is merge-chronology
renumbered. (`ipc-r1-corr` later carried +12 → 144,763 — hop (xxv).)

Recount commands (verbatim): `find kernel/src -name '*.rs' -exec cat {} + |
wc -l`; `grep -rho 'unsafe fn\|unsafe {\|unsafe impl' kernel/src | wc -l`;
`grep -rhc 'asm!' kernel/src --include='*.rs' | paste -sd+ | bc`.

## Gates (recorded verbatim in `kernel/logs/solo-integration/a-ipc-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml` — `3669 passed; 0 failed; 19 ignored` (3638 baseline + 16 `r_ipc_corr` + collateral growth).
- `cargo check -p veridian-kernel --target x86_64-unknown-none` — clean (525 pre-existing warnings).
- `tools/check-abi-freeze.sh` — PASS (semantic fixes only; `shared/src/syscall_abi.rs` byte-identical).
- `tools/run-r27-svc-tcg.sh` on branch AND base `43582a78` — serial marker sets byte-identical (chains `A!RB!C` both; the `[D3] FAIL reason=vfs-read-range` leg is pre-existing baseline drift established by a-ulib-corr, disjoint from the IPC machinery).

## Pre-existing observations (not lane findings)

- The `[D3] FAIL reason=vfs-read-range` TCG leg (read DONE at
  received=512 of 768) reproduces identically on the base — a-ulib-corr
  established it as baseline drift, disjoint from this surface.
- F-IPC-REV-1-1 (minor, latent — filed by the follow-on review): the
  fastpath chained next-client pick's popped-peer `gen + state ==
  BlockedOnSend` revalidation — unreachable by construction at this
  merge (suspend's sole caller pre-unlinks; `prepare_waiter` refuses
  Suspended/cancelled; delete marks `dying`). Discharged by
  `ipc-r1-corr` at the callsite.

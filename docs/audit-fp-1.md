# audit-fp-1 — FASTPATH↔SLOWPATH semantic parity

The thirtieth external audit cycle on `veridian-os` — the
systematic-evasion census: the last three finding streams kept
reproducing the same class — a fix lands on one execution arm and
its twin keeps carrying pre-fix semantics. F-IPC-1-1 (suspend
inside the pre-block window → a TCB schedulable on two cores), the
ipc-rev-1 gen+BlockedOnSend revalidation gap, the demote arm
without a `dying` gate (F-TCB-1-5), and F-ULIB-1-2's six
copyout-less reply_recv arms are all one class: **two execution
paths for the same operation diverging on a security invariant**.
This cycle censuses every such divergence in the tree — not just
the already-filed ones.

**Verdict: `findings-filed` — 0c/1M/2m/11n.** Read-only: zero
`kernel/src` lines touched (recount pinned at 246 files / 147,636
LoC / 570 `unsafe` / 135 `asm!`).

## Method

Check-by-path censuses: for every field of state written by two
distinct paths, enumerate what each path checks before writing and
what it writes after. The parity tables are the deliverable; every
row carries reach anchors — the slowpath line and the fastpath line
that should mirror it. Severity rubric (from the work order):
proven reach → major, latent → minor, not-reachable-today → note.

Audited surface: `kernel/src/arch/x86_64/syscall.rs`
(`try_fastpath_lookup` — CALL and REPLY_RECV fastpath arms),
`kernel/src/syscall/mod.rs` (slowpath doors + the consume chain),
`kernel/src/sched/scheduler.rs` (suspend/resume/migrate/
affinity/delete/drain/unblock — every TCB state writer),
`kernel/src/cap/space.rs` (`ipc_deposit_commit_leg`,
`purge_ipc_waiter`, destroy wake paths),
`kernel/src/arch/x86_64/context.rs`
(`fastpath_resume_trampoline` vs `block_current` resume),
`kernel/src/mm/usercopy.rs` (armed-window copy vs recovery),
`kernel/src/syscall/helpers.rs` (decode arms),
`libveridian/src/syscalls.rs` (the register contract).

## Findings

### F-FP-1-1 (major) — fastpath reply leg: register-only writes + a dead out-ptr gate

The fastpath REPLY_RECV arm's client-frame write set is exactly
`{rax, rsi, rdi, rdx}` (`kernel/src/arch/x86_64/syscall.rs:911-914`
— the ONLY `tx_frame.*` writes in the file; census-pinned). The
slowpath parity twin it should mirror
(`kernel/src/syscall/mod.rs:4225-4269`) writes:

| field | slowpath (:4225-4269) | fastpath (:911-914) |
|---|---|---|
| `rax` | `frame.rsi` (server's word0) | `frame.rsi` ✓ |
| `rdx` | `frame.rdx` (server's label) | `frame.rdx` ✓ |
| `rsi` | `0` | `0` ✓ |
| `rdi` | `0` | `0` ✓ |
| `r8` | `frame.r8` (server's) | **absent** |
| `r10` | `frame.r10` (server's) | **absent** |
| `r9` | `cap_count` (deposited) | **absent** — client reads its own sent count |
| `r12` | `cap_slots[0] \| 0` | **absent** — client reads its own `cptrs_ptr` VA as a CNode slot |
| `r13` | `0` | **absent** — stale |
| `r14` | `0` (never the out-ptr VA) | **absent** — stale |
| out-ptr | `write_recv_output_to_vspace(tx_vspace, tx_gen, tx_frame.r14, …)` → `SYS_ERR_IPC_COPYOUT` | **absent** — RecvOutput never written, no copyout refusal possible |

The refuse gate that was supposed to catch out-ptr clients is dead
code:

```rust
// syscall.rs:632 — inside the chained REPLY_RECV arm's client check:
if tx_frame.rax != 33 && tx_frame.rsi != 0 { return 0; }
```

`reply_owed` binds only CALL-framed clients (`rax == 33`), so
`tx_frame.rax != 33` is always false for the reachable class and
the `&&` is `false && _` — the gate can never fire. It reads `rsi`
(the client's sent word0 — semantically unrelated) where the
obvious intent was `r14` (the client's out-ptr, mirroring the
receiver-side `rx_frame.r14 != 0` gate at :411). Double-broken:
dead AND shaped wrong.

Consequences, all on the proven-reach hot path:

1. **Every `ipc_call` caller's RecvOutput is never written** —
   libveridian passes `out: *mut RecvOutput` non-null (`inout("r14")`),
   so the skip is universal for CALL clients delivered through the
   fastpath, not just cap-carrying ones.
2. **`out.extra_caps_count` lies**: the client reads `r9` back and
   sees its own SENT cap count, not the reply's deposited count —
   the F-ULIB-1-2 shape: the client believes caps landed that never
   did (or vice-versa).
3. **`out.cap_slots[0]` lies worse**: `r12` still holds the client's
   own `cptrs_ptr` VA — read back as a CNode *slot*; a caller that
   acts on the returned slot index manipulates an entirely wrong
   object.

Reach: **proven** — the synchronous call/reply path is the most
common IPC sequence; the chained arm fires whenever a waiting
client exists behind the delivered one. Severity: **major** (the
rubric's proven-reach clause; the security invariant — "the reply
frame reflects the reply" — is violated for the cap-carrying class
and the copyout contract is skipped universally).

### F-FP-1-2 (minor) — `drain_expired_timer_events` lacks the `q.current` consult

`kernel/src/sched/scheduler.rs` — every sibling mutation of a
blocked thread consults `q.current == Some(idx)` before writing
(suspend :3188, delete_thread_impl :4092 — both F-IPC-1-1's own
guards). `drain_expired_timer_events` (:2382-2450) does not: an
expiry landing inside the `arm_ipc_timeout_from_frame` →
`block_current` window marks `entry.tcb.ipc_timed_out = true`,
`entry.tcb.state = Ready`, and `push_ready_back_inner` on a thread
that still owns `q.current` — a transient Ready-while-running, the
timer-direction twin of the F-IPC-1-1 window class.

Bounded consequence — why minor, not major:

- `block_current` refuses to park a thread that isn't Running; the
  thread runs on and its consume reads `ipc_timed_out →
  SYS_ERR_IPC_TIMEOUT` — self-consistent observable.
- The transient queue node self-heals at the next `pick_next`
  traversal (`state != Ready → splice out`) and the window is
  cpu-private (`CORE_QUEUES[cpu]`, `assigned_cpu` pinned).
- A suspend racing the Ready-transient marks Suspended and the
  thread parks preserving the mark — bounded, arguably correct.

The expiry can be aimed: `r15` is a caller-controlled relative
deadline in µs, so a sender can push the deadline to ~now and hit
the arm→block window repeatedly. Latent-but-craftable reach +
bounded consequence → minor.

### F-FP-1-3 (minor) — decode-arm `as`-cast survivors

The F-SYS-1-3 fix landed `try_from` at every wire decode (20 sites
in `mod.rs`) — two survivors carry the pre-fix `as`-truncation
shape:

| site | decode | divergence |
|---|---|---|
| `helpers.rs:56` (`parse_cap_type`) | `match raw as u8` | u64→u8 truncation: `frame.rdx ≥ 2^8` (e.g. `0x104`) aliases into a legal `CapType` (4 = Endpoint) instead of `u8::try_from`'s typed refusal |
| `mod.rs:2241` (SYS_MINT) | `CapRights::from_bits(frame.r10 as u32)` | u64→u32 truncation: rights-mask aliases instead of refusing out-of-range input |

Reach: proven decode paths; consequence bounded — the aliased value
is a legal capability type/rights mask, so this lies about the
input rather than gaining privilege (the canonical encoding passes
anyway). Minor: the out-of-range-input contract is silently
forged-able.

## Parity-verified (the CLEAN rows)

These are the twin pairs the class would predict broken — verified
consistent at this head:

| pair | verdict |
|---|---|
| `ipc_deposit_commit_leg` (space.rs:7606-7662) shared by both deposit legs | identical semantics — PeerGone gate (gen+state+`ipc_timed_out`) + `ipc_deadline = 0` disarm on both |
| SYS_REPLY_RECV's two no-owed `ep.receive` twins (:4570/:4804) | structurally identical post-F-ULIB-1-2 |
| `lookup_slot_cap_gated` root revalidation | same cap gate on CALL fast (:353) and slow (:3460) |
| suspend's `q.current` gate (:3188) | F-IPC-1-1 verified — every blocked-arm consults it except the drain (F-FP-1-2) |
| demote arm `dying → Inactive` (:1962) | F-TCB-1-5 verified |
| chained-pop gen+BlockedOnSend filter (:899-902) | F-IPC-REV-1-1 verified — `gen == entry.gen && state == BlockedOnSend` |
| SYS_WAIT `r15 != 0` refuse (:2377) | F-IPC-1-13 verified — `BlockedOnNotification` unarmable, so the drain's narrower state filter is consistent |
| suspend arm-gate vs consume outrank | `pending_ipc.is_none() && reply_thread.is_none()` ↔ `pending_ipc.is_some() || reply_thread.is_some()` — exact De Morgan twins |
| migrate/set_affinity gen re-checks | present on all reachable arms |

## Notes — proven-inert or unreachable-today divergences

| id | divergence | why inert today |
|---|---|---|
| A-FP-1-1 | suspend of a reply-parked caller leaves `caller.reply_thread = Some(rx)` stale (the arm never unwinds the pairing) | the stale `Some` suppresses cancel-arming on future waits (gate refuses) — but the refused arm produces the same Suspended outcome; raw-33 return identical on both park paths. Residue only. |
| A-FP-1-2 | fastpath commits never write `ipc_deadline = 0` (0 sites in the file vs 7 in sched + 1 in space) | the drain re-checks state+deadline+`wait_seq`; per-cpu `wait_seq` is monotone so residue can't match a future arm's event; next arm overwrites |
| A-FP-1-3 | CALL-arm receiver gate reads `rx_frame.r14` but never `rx_frame.r15` — a deadline-armed REPLY_RECV waiter can be fastpath-delivered | its queued TimerEvent drains dead (state filter); the residue field clears at the receiver's next consume or next arm |
| A-FP-1-4 | `fastpath_resume_trampoline` (context.rs:218 via `switch_ctx.rsp = frame_addr - 56` park :495) skips the entire consume chain (13 timed_out/14 cancelled/14 destroyed/15 arm sites in mod.rs) | every consumed flag is provably unarmed on a fastpath-parked caller: no deadline (r15 gated at the door), not queue-bound (no destroy wake), `reply_thread=Some` (no cancel arm), no pending_ipc install |
| A-FP-1-5 | `usercopy_redirect_target` scans all 4 cpus' slot triples; the recovery clear writes only the landing cpu's gs window | a migrated-mid-copy thread leaves a stale armed window on the vacated cpu — any RIP inside the window's code range re-arms the current cpu's slots first |
| A-FP-1-6 | `suspend_thread` carries no `dying` gate (0 in span) — every sibling readmission/mutation arm has one | proven closed: delete erases regardless; exit's own `block_current` overwrites Suspended→Inactive; a dying thread's reachable states all fail safe |
| A-FP-1-7 | `set_affinity` direct-write (:3426) + same-cpu (:3464) arms re-check gen+`is_migrating` but not `dying` (the Ready-migrate arm at :3369 has it; `migrate_thread_core` :3509 has it) | cosmetic writes on a marked thread; the migrate arm re-gates |
| A-FP-1-8 | `request_current_thread_migration` no `dying` gate | unreachable — a running thread's only dying mark is its own exit path, which never calls it; `begin_remote_migration` re-gates anyway |
| A-FP-1-9 | `fastpath_switch` (sched :4291) — a second state-writing switch path bypassing `block_current`'s admission list | zero call sites (def census: exactly 1 occurrence, the `pub fn` itself) |
| A-FP-1-10 | `copy_to_user_in_vspace` checks leaf `WRITABLE|USER` only vs `validate_user_window`'s all-levels U/S walk | divergent "user-writable" semantics at mid-levels; kernel-side write safety unaffected (direct-map store is the leaf check's job) |
| A-FP-1-11 | SYS_RECV validates `r14` eagerly (`validate_optional_user_output` :464 — fail before blocking) vs reply arms' deferred commit-time `write_recv_output_to_vspace`+`SYS_ERR_IPC_COPYOUT` | same typed contract, different failure timing — design shape, recorded |

## Gates

- Host suite: **4564 passed / 0 failed / 19 ignored** (+19
  doctests) — `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml`.
- `tools/check-abi-freeze.sh`: **PASS**.
- `cargo check -p veridian-kernel`: clean.
- TCG legs: not run (host-side surfaces only — the
  audit-evid-1/u29 precedent).

## Pins (strength ≥ structural observation)

`kernel/tests/r01a-host/src/r_fp1.rs` — 18 tests; every pin
enumerates, counts, or set-compares:

- `fastpath_reply_leg_writes_register_only_set` — the full
  `tx_frame.<field> =` census: exactly 4 writes, the absent set
  enumerated.
- `fastpath_reply_gate_is_dead_for_call_clients` — the dead gate's
  verbatim text + `tx_frame.r14` zero-count + the rx-side twin.
- `slowpath_reply_leg_parity_twin_verbatim` — the slowpath leg's
  write set + copyout contract pinned verbatim.
- `call_clients_always_carry_outptr` — the r14-out-ptr reach
  convention (libveridian `inout("r14")` + `*mut RecvOutput`).
- `trampoline_resume_has_no_consume_chain` — trampoline zero-count
  vs the mod.rs consume census (13/14/14/15/15).
- `suspend_cancel_gates_symmetric_pairing_stale` — De Morgan
  arm/outrank parity + the stale `reply_thread` residue (0 clears
  in the suspend span).
- `timer_drain_lacks_qcurrent_gate` — drain 0 `q.current` vs
  suspend/delete anchors.
- `deadline_disarm_and_r15_gate_census` — 7+1 disarm sites vs 0 in
  the fastpath; `rx_frame.r15` 0 vs `frame.r15 != 0` 2.
- `usercopy_redirect_allcpu_scan_vs_landing_clear` — all-cpu scan
  needle + the gs:[16]/[96]/[104] arm census.
- `decode_arm_as_cast_survivors` — `parse_cap_type`'s `raw as u8` +
  SYS_MINT's `from_bits(r10 as u32)` vs the ≥20 `try_from` census.
- `dying_gate_census` — 0-gate spans (suspend, request_migration)
  vs 7 carrying arms.
- `fastpath_switch_is_a_dead_path` — 1 def, 0 call sites.
- `sys_wait_refuses_deadline_at_door` — the r15 refuse + drain
  state-filter consistency.
- `report_present_with_verdict_and_surfaces` /
  `ledger_row_at_end_with_fields` /
  `sidecar_present_and_own_mod_at_lib_end` /
  `fp1_re_aims_equal_or_greater` /
  `kernel_src_recount_unchanged` — lane bookkeeping: the report,
  the END-positioned ledger row, the sidecar, own-mod-at-END,
  every flipped predecessor pin's re-aim coverage, and the
  read-only recount.

## Dispositions

| finding | suggested owner | disposition |
|---|---|---|
| F-FP-1-1 | ipc/syscall | mirror the slowpath reply-leg write set + `write_recv_output_to_vspace` honor in the fastpath chained and no-next arms; repair the gate to `tx_frame.r14 != 0` (mirror :411) or refuse r14-carrying clients outright |
| F-FP-1-2 | sched | add `q.current == Some(idx)` consult to `drain_expired_timer_events` (mirror suspend/delete) |
| F-FP-1-3 | syscall decode | `u8::try_from` on `parse_cap_type`; bounded `try_from` on the SYS_MINT rights mask |
| A-FP-1-* | — | recorded, no action required today; A-FP-1-1's stale pairing is the cheapest cleanup (one `reply_thread = None` line in the suspend arm) |

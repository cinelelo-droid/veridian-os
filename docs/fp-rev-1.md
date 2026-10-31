# FP-REV-1 — adversarial review of corr/fp-1 (a-fp-corr)

Lane: `fp-rev-1` · branch `rev/fp-1` · one commit `rev fp-1: ×1` ·
cut from `hoplite/parion-f1e092d0` merge `47b6e6a6` (the a-fp-corr
merge — corrective commit `6e2a1782`, base `b6805629`). Subject under
review: the a-fp-corr corrective for the 30th external audit
(`docs/audit-fp-1.md`, verdict `findings-filed` 0c/1M/2m/11n) — claims
F-FP-1-1 major FIXED (fastpath REPLY_RECV verbatim slowpath twin via
`fastpath_reply_commit` — r14 out-ptr copyout, SYS_ERR_IPC_COPYOUT,
r9/r12/r8/r10/r13/r14 write-set, `"20:"` asm pops r8/r9/r10), F-FP-1-2
FIXED (drain `q.current` consult via deferred re-push), F-FP-1-3 FIXED
(`try_from` decoders), 11 notes leave-inert. Claims source:
`docs/a-fp-corr.md` + `docs/audit-fp-1.md`.

Verdict: **findings-filed — 0c/0M/0m/5n**. Every corrective claim
verified at mechanism level at merge HEAD — the twin is literal, the
asm offsets are exact, the drain consult is airtight, the decoder
convention is complete for non-test decode sites, and all
spot-checked note proofs hold verbatim. Five note-class residuals are
recorded (unreachable-today divergences / a doc-precision inversion /
a bounded bookkeeping skip / the documented sole `as` survivor).

REVIEW — never fix: zero `kernel/src` bytes, zero `tools/` bytes
changed by this lane.

## Per-claim verification

### Claim 1 — "the reply leg is now the verbatim slowpath twin": **VERIFIED**

Register-by-register census, `fastpath_reply_commit`
(`kernel/src/arch/x86_64/syscall.rs:320-378`) vs the slowpath CALL leg
(`kernel/src/syscall/mod.rs:4237-4281`; the `rax != SYS_CALL` dead leg
at :4170-4225 is the same body verbatim — unreachable by construction,
pairing binds CALL-framed clients only):

| field | slowpath leg | fastpath commit | verdict |
|---|---|---|---|
| copyout gate | `tx_out_ptr = tx_frame.r14; != 0 && tx_vspace != PhysAddr::ZERO` (:4237-4239) | identical (:330-332) | equal |
| copyout call | `write_recv_output_to_vspace(tx_vspace, tx_vspace_gen, tx_out_ptr, 0, &msg, &cap_slots, cap_count)` (:4240-4248) | identical args (:333-341) | equal |
| fail strings | `"[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}"` + `"target has no VSpace"` (:4251, :4258) | same strings, `[FASTPATH]` tag (:344, :351) | equal modulo tag (claimed) |
| copyout fail | `tx_frame.rax = SYS_ERR_IPC_COPYOUT` alone (:4263) | same (:359) | equal |
| `rax` ok | `frame.rsi` (:4272) | `frame.rsi` (:368) | equal |
| `rdx` | `frame.rdx` (:4271) | `frame.rdx` (:367) | equal |
| `r9` | `cap_count as u64` (:4265) | `cap_count as u64` (:361) — 0 by door | equal for admitted class |
| `r12` | `cap_slots[0]`/`0` (:4267/:4269) | same pair (:363/:365) | equal |
| `r8` | `frame.r8` (:4273) | `frame.r8` (:369) | equal |
| `r10` | `frame.r10` (:4274) | `frame.r10` (:370) | equal |
| `r13` | `0` (:4275) | `0` (:373) | equal |
| `r14` | `0` (:4280) | `0` (:376) | equal |
| rsi/rdi | unwritten (saved inputs returned) | unwritten; `CPU_LOCAL.target_rsi/rdi = tx_frame.rsi/rdi` (:905-906) | equal — and *stronger* than the audit's own table, which scored the pre-fix `rsi=0`/`rdi=0` CPU_LOCAL staging as matching slowpath "0". The slowpath never writes rsi/rdi — it returns the client's saved CALL inputs; the fix now stages exactly those, removing a real rsi/rdi divergence the audit table had mislabeled |
| msg | `MessageRegisters::one_word(frame.rdx, frame.rsi)` (:3961) | same (:326) | equal |

`tx_frame.*` write census over the whole fastpath file: `{rax×2, rdx,
r9, r12×2, r8, r10, r13, r14}` — zero elsewhere (the ONLY `tx_frame`
writes in `syscall.rs` live in `fastpath_reply_commit`); matches the
a-fp-corr parity table verbatim. Commit call sites: both reply arms —
no-next arm :882-887, chained arm :1040-1045 (plus the def = 3
occurrences, pin-counted).

Gate census deltas found (all unreachable today — notes below): the
slowpath carries two in-hold belts the fastpath omits — `f.rax ==
SYS_CALL` (F-IPC-1-11, :4052/:4120) and `generation == tx_gen`
(:4043, :4088 frame-moved check). The fastpath's continuous
`THREADS[reply_idx]` hold from the `reply_thread == Some(current_idx)`
identity consult (:705) through the commit discharges both
structurally (a locked slot cannot be recycled; a parked client's
frame cannot be re-stamped while the pairing is live — the file's own
documented discharge at :1015-1024).

Ordering: in the **chained** arm the commit (:1040) precedes the old
client's `state = Ready` (:1048) and its `push_ready_back_inner`
(:1070) — frame committed before the client is schedulable. In the
**no-next** arm the code position is `state = Running` (:828) →
`q.current = Some(reply_idx)` (:869) → commit (:882) → CPU_LOCAL
staging (:889) → `return 1` → asm `sysretq` — the a-fp-corr doc's
"(the no-next arm before `state → Running`)" inverts the literal
position, but the committed frame is unobservable until the CPU_LOCAL
handoff inside the IF=0 exit window under held locks; airtight either
way (see R-FP-1-3).

Both call sites pass `client_entry.tcb.vspace_root` /
`vspace_generation` — the same fields the slowpath binds (:4143-4144).

### Claim 2 — `"20:"` asm pops r8/r9/r10 at `[rsp+48]/[rsp+56]/[rsp+64]`: **VERIFIED**

`SyscallFrame` is `#[repr(C)]` (`kernel/src/syscall/abi.rs:780-797`):
rax+0, rdx+8, rsi+16, rdi+24, rbx+32, rbp+40, **r8+48, r9+56,
r10+64**, r12+72, r13+80, r14+88, r15+96, user_rsp+104,
user_rflags+112, user_rip+120 — identical to the `syscall_entry`
push order (rcx/rip, r11/rflags, gs:[0]/rsp, r15..r8, rbp, rbx, rdi,
rsi, rdx, rax — pushes invert onto the same offsets). The `"20:"`
restores (syscall.rs:176-190) read rbp+40, rbx+32, r12+72, r13+80,
r14+88, r15+96, **r8+48, r9+56, r10+64** — all exact.

Shifted-stack reachability: `"20:"` is reachable only on
`try_fastpath_lookup == 1`, and every return-1 path writes
`CPU_LOCAL[cpu].target_kframe` (gs:[88]) to a `SyscallFrame` pointer
immediately before returning — `rx_frame_addr` (:646), `tx_frame_addr`
(:908), or the server's own `frame` (:1164). The `call`→`cmp rax,1`→
`je 20f` sequence cannot shift rsp. No path reaches the resume on a
non-frame rsp.

`fastpath_resume_trampoline` (`context.rs:254-266`) full-pops
rax,rdx,rsi,rdi,rbx,rbp,r8,r9,r10,r12,r13,r14,r15 — the "20:" pops are
a subset of that full-pop contract, as claimed. The mock switch frame
at `[rsp-8..-56]` (ret + 6 zeroed callee-saved slots) matches
`switch_ctx.rsp = frame_addr - 56` (:572, :826) and `switch_to`'s
6-pop+ret layout — verified slot-by-slot.

### Claim 3 — r14 out-ptr gate parity: **VERIFIED**

Both paths feed the raw `tx_frame.r14` into the shared
`write_recv_output_to_vspace` → `copy_to_user_in_vspace`
(`kernel/src/mm/usercopy.rs:174-238`), which validates
`validate_user_bounds` (canonical range + overflow,
`mm/user_range.rs:13-23`), vspace liveness (`VSpaceRegistration::Registered`,
:203-208), and leaf `WRITABLE|USER` under `PAGE_TABLE_EDIT_LOCK`
(:219-221) — failures return typed errors → `SYS_ERR_IPC_COPYOUT` on
both paths. The slowpath does **no** additional eager r14 validation
on the reply leg (eager `validate_optional_user_output` exists only
on the SYS_RECV door — the A-FP-1-11 recorded design shape). Nothing
the slowpath validates is skipped by the fastpath on this leg.

### Claim 4 — drain `q.current` consult via deferred re-push: **VERIFIED**

`drain_expired_timer_events` (`scheduler.rs:2382-2486`): the consult
`q.current == Some(thread_idx)` sits inside the mutation match arm
(state ∈ {BlockedOnSend, BlockedOnReceive} + `ipc_deadline ==` +
`ipc_wait_seq ==`), ahead of the `ipc_timed_out`/`Ready` marks;
`deferred: Option<TimerEvent>` re-pushes unconditionally post-loop
(:2483-2485).

Edge review:
- **Dying-but-current event**: never dropped — the re-push is
  unconditional; a dying thread's next drain either matches-and-defers
  again (still current + fields still armed) or fails the
  state/deadline/seq gate and dies in place, same as pre-fix.
- **Queue destroyed**: `CORE_QUEUES` is a static per-cpu array —
  never destroyed; `&mut q` can't outlive the call.
- **Single-defer sufficiency**: only one `q.current` exists per core,
  and only its live wait's `(deadline, wait_seq)` pair can match —
  two matching events would require a duplicate push of the same
  arm, which `arm_ipc_timeout` never performs (one push per arm;
  `wait_seq` monotone per cpu, :2670-2671). Structurally maximal.
- **Push failure**: `let _ = q.timer_queue.push(evt)` — a free slot
  is guaranteed since the event was just popped (single defer max).
- **TimerEvent rebuild**: `{deadline, thread_idx, wait_seq}` is the
  complete field set (:121-131) — nothing lost.

Residual (R-FP-1-4): the raw `q.timer_queue.push` skips
`push_timer_event`'s stale-eviction retry and `head_needs_oneshot`
hardware rearm — bounded, never a lost event.

### Claim 5 — `try_from` decoders, census: **VERIFIED** (one documented survivor)

- `parse_cap_type` (`helpers.rs:59`): `u8::try_from(raw).ok()?` —
  a ≥2⁸ raw now misses every arm. Verified.
- `SYS_CNODE_MINT` (`mod.rs:2244`): `u32::try_from(frame.r10)` →
  `CapRights::from_bits(bits)` on Ok, typed `u64::MAX` + serial log
  on ≥2³². Verified.
- Decode-site `as`-truncation census (all `as u8/u16/u32/u64` on
  wire-derived values in mod.rs + helpers.rs): sole survivor is
  `frame.rsi as u8` at `mod.rs:195` inside the R01B3 `ipc_test::arm`
  test-fault door — the corrective's explicitly documented sole
  survivor ("noted-covered"), test-only surface (see R-FP-1-5).
  Every other `as` cast is a masked field extract
  (`& 0xFFFF` → u16, :3085-3086), a bound-checked index
  (`cpu_index >= 64` refused before `as u8`, :6355), bool→u8 print
  (:3331-3332), or a widening — none are unbounded wire
  truncations. The 20-site try_from convention is complete for the
  non-test decode surface.

### Claim 6 — 11 leave-inert notes, spot-check ×4: **VERIFIED**

- **A-FP-1-1** (stale `reply_thread` suppresses cancel-arm —
  residue only): arm gate is verbatim
  `pending_ipc.is_none() && reply_thread.is_none()`
  (`scheduler.rs:3225-3228`); the else still writes `state =
  Suspended` unconditionally (:3229) — refused arm ≡ armed arm on
  the observable outcome. De Morgan parity holds verbatim.
- **A-FP-1-2** (fastpath never writes `ipc_deadline = 0`):
  `wait_seq` is per-cpu monotone (`q.next_wait_seq.wrapping_add(1)`,
  :2670-2671) and re-stamped with `ipc_deadline` on every arm
  (:2681-2682); the drain re-checks state+deadline+wait_seq
  (:2421-2423). Residue can't match a future arm's event —
  verbatim proof holds, and the F-FP-1-2 defer does not disturb it
  (deferred events re-check the same triple on re-fire).
- **A-FP-1-6** (no `dying` gate in `suspend_thread`): confirmed 0
  `dying` reads in the suspend span (:3180-3255); delete carries
  the `q.current` sibling consult (:4122) and erases regardless;
  exit's own `block_current` path overwrites to `Inactive` (e.g.
  :914). Reachable states fail safe — proof holds.
- **A-FP-1-9** (`fastpath_switch` dead path): exactly 1 occurrence
  of `fastpath_switch` in `kernel/src` — the `pub fn` definition
  itself (`scheduler.rs:4321`). Zero call sites — proof verbatim.

### Claim 7 — side effects (badge/cap mint, chained bound): **VERIFIED**

- Reply caps: the reply door refuses `frame.r9 != 0` fastpath-side
  (:656) — a reply carrying caps defers to the slowpath, which
  resolves + deposits them (:3966-3996). For the admitted class
  (r9==0) the deposited set is empty on both paths —
  `cap_count = 0`, `cap_slots = [0;3]` verbatim.
- Badge: reply `msg` is `MessageRegisters::one_word` on both —
  `badge` is the `empty()` default 0. The chained-delivery badge is
  `next_client_entry.tcb.ipc_badge` fastpath (:998) ≡
  `tcb.ipc_badge` slowpath (:4381) — the sender's committed badge
  (F-IPC-1-3) on both.
- Chained leg `length > 1`: the fastpath refuses before pop
  (:979-992 → restore `reply_owed`, return 0) — the slowpath serves
  the same client with `frame.r8 = if length > 1 { 1 } else { 0 }`
  (:4464) plus the out-struct copyout when the server's r14 is
  armed. For the fastpath-admitted class the server's r14 is
  door-refused non-zero (:668) and length ≤ 1 ⇒ the slowpath's
  delivered contract for that class is exactly `r8 = 0, r9 =
  cap_count = 0, r12 = 0` — which is what the fastpath stamps
  (:1148-1150). `r10` is door-refused 0 on both. Refusal-class
  divergence, equal outcome.

## Notes (0c/0M/0m/5n — unreachable-today residuals)

- **R-FP-1-1**: the fastpath reply leg omits the slowpath's in-hold
  `f.rax == SYS_CALL` revalidation (F-IPC-1-11 belt, mod.rs:4052,
  :4120). Discharged today by the T4c.3 pairing gate —
  `reply_thread == Some(current_idx)` is consulted under the same
  continuous `THREADS[reply_idx]` hold the commit runs in, and every
  `reply_owed` setter is CALL-frame-gated — a non-CALL frame can
  never ride the pairing live. Belt absent vs a strictly-verbatim
  twin; unreachable.
- **R-FP-1-2**: the fastpath omits the slowpath's
  `generation == tx_gen` commit-time re-check (:4043, :4088).
  Discharged structurally by the continuous THREADS hold (a locked
  slot cannot be recycled — the same discharge the file documents
  for the pop revalidation at :1022-1024). Unreachable.
- **R-FP-1-3**: doc-precision — `docs/a-fp-corr.md` claims the
  commit runs "(the no-next arm before `state → Running`)"; code
  position is `state = Running` (:828) → `q.current` repoint (:869)
  → commit (:882). Airtight regardless (CPU_LOCAL staging and the
  sysret follow the commit; locks held; IF=0 window) — the wording
  inverts the literal order but not the safety ordering.
- **R-FP-1-4**: the drain's deferred re-push uses raw
  `q.timer_queue.push` (:2484), skipping `push_timer_event`'s
  stale-eviction retry (:2566-2575) and `head_needs_oneshot`
  hardware rearm (:2577-2582). The deferred event is already
  expired and becomes the heap head; it re-fires at the next
  `drain_expired_timer_events` invocation (every timer tick at
  :2227) — bounded ≤ one drain interval, never a lost event. A
  subsequent `arm_ipc_timeout` rearm consult would also fire it
  immediately.
- **R-FP-1-5**: `frame.rsi as u8` at `mod.rs:195` survives — an
  unbounded wire-decode truncation inside the R01B3 `ipc_test::arm`
  fault-injection door. The corrective documents it as the sole
  survivor ("noted-covered"); test-only surface, recorded so a
  future decode census does not re-derive it as an omission.

## Re-aim inventory (predecessor pins this lane's artifacts trip)

`Re-aim (fp-rev-1)` markers carried at equal-or-greater:

- **Last-mod disjunctions** — every pin asserting `pub mod
  r_fp1_corr;` (or a lane-pinned last-mod shape) as lib.rs's LAST
  `pub mod` gains the `r_fp_rev1` alternative.
- **Last-row disjunctions** — every pin asserting `| a-fp-corr |`
  as the last `## U-ledger` row admits `| fp-rev-1 |`.
- **SUCCESSORS/LAST_OK/FAMILIES arrays** — `+1` with
  `"pub mod r_fp_rev1;"` appended.
- **Size-census tables** — the per-file size tables gain `+1`.
- **kernel/src recount** — unchanged (246 files / 147,824 LoC /
  570 `unsafe` / 135 `asm!`; this lane writes no kernel/src bytes —
  the recount cells stay exact).

## Pins

`kernel/tests/r01a-host/src/r_fp_rev1.rs` (`pub mod r_fp_rev1;` at
lib.rs END) — review-lane pins, strength ≥ structural observation:
the verbatim-twin register census re-derived against BOTH paths at
merge HEAD (not the corrective's own pin text — the code), the asm
offset math asserted against `SyscallFrame`'s repr(C) field order,
the r14 shared-helper validation chain, the drain consult/defer/
re-push shape + TimerEvent field-set completeness, the decoder
try_from census + sole-survivor count, both commit call sites,
the chained `length > 1` refusal + zeroed contract, the notes'
spot-checked mechanisms (De Morgan arm/outrank, wait_seq monotone,
fastpath_switch def census, suspend dying-gate span), the report,
ledger-END, sidecar + own-mod-LAST, and the re-aim census.

## Gates (recorded verbatim in `kernel/logs/solo-integration/fp-rev-1.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — GREEN, see sidecar tail.
- `tools/check-abi-freeze.sh` — PASS (no kernel/src or tools/ drift —
  this lane touches docs/tests/ledger/sidecar only).
- `cargo check -p veridian-kernel` — clean.

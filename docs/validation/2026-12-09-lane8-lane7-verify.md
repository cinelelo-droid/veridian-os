# Lane 8 independent verification — Lane 7 pending commits + SEC-01 dispositions

Date: 2026-12-09. Verifier: Lane 8 (security verification), branch
`orch2/lane8-verify` created from pinned integration commit
`4531a4be95a496ee236563dc0734416b4dfc88a6` ("Merge orch/lane7-irqlife:
release IRQ bindings on thread death (Lane 7 Wave-6, APPROVED)").
`solo-integration` tip at verification time is
`e99faceaa94e6c5fa4e8e2d4a405a146c4a30a01` (dashboard pin on top of
`4531a4be9`); all code inspection below is on the `4531a4be9` tree unless a
pending commit's own tree is named. No Lane 7 code was modified. QEMU was
not run (not installed on this host per lane rules), so every runtime/boot
claim stays BLOCKED; host gates only.

## Verdicts

| Item | Recommendation |
|---|---|
| `orch/lane7-sysarg` @ `86b85108b` | APPROVE |
| `orch/lane7-remote` @ `9fb448ba1` | REQUEST-CHANGES (minor, doc-only; protocol code sound) |
| F-IRQ-11 disposition @ `4531a4be9` | HEALED — concur |
| F-GC-2 disposition @ `4531a4be9` | SPLIT: local leg HEALED, remote leg OPEN — concur |

## Item 1 — `orch/lane7-sysarg` @86b85108b46e5e691a7859b52884d6deeda23061: APPROVE

Single pending commit on base `1356f5ce7` (first parent of `4531a4be9`);
not contained in `4531a4be9` (verified: only `orch/lane7-sysarg` and its
remote contain it). Diff: 6 files, +582/-11
(`kernel/src/mm/usercopy.rs`, `kernel/src/syscall/helpers.rs`,
`kernel/src/syscall/mod.rs`, new `kernel/src/syscall/sysarg.rs`, host harness
registration + `sysarg_matrix_tests.rs`).

Code review findings:

- `sysarg.rs` pure matrix: six pairwise-distinct `SysArgError` variants
  (RangeOverflow, NotUserRange, Unmapped, BufferOverrun, InvalidSlot,
  InsufficientRights); zero-length always Ok (`validate_buffer` first
  branch); union-aware window walk advances cursor strictly
  (`window_end + 1 > cursor` whenever reached, and the `checked_add`
  overflow branch is unreachable because `end <= window_end` returns Ok
  first when `window_end == u64::MAX`); exact-end boundary passes.
- Production wiring is additive and behavior-preserving:
  `UserCopyError::BufferOverrun` discriminated by head-page in
  `validate_user_window` (zero-length early return precedes the
  `len - 1` computation) and by `copied == 0` in
  `copy_to_user_in_vspace`; `resolve_send_caps` now maps all five
  `UserCopyError` variants exhaustively to distinct messages;
  `lookup_typed_cptr` rights leg routes through
  `sysarg::validate_cap_slot` with the historical string
  `"capability rights check failed"` preserved byte-for-byte
  (`SysArgError::InsufficientRights::as_str`). No syscall number, ABI struct,
  or capability-model change (no `abi.rs`/`shared` bytes in the diff);
  dispatch still returns generic `u64::MAX`.
- Const asserts in `syscall/mod.rs` pin
  `sysarg::USER_CANONICAL_TOP == abi::USER_CANONICAL_TOP == mm::user_range::USER_CANONICAL_TOP`;
  both pinned sources are `0x0000_7FFF_FFFF_FFFF` at `4531a4be9`
  (`kernel/src/syscall/abi.rs:120`, `kernel/src/mm/user_range.rs:4`), and
  the kernel check on this tree passes, so the asserts hold.
- Host tests (11) pin per-class distinctness, exact-end/end+1 boundary,
  zero-length contract (including production twins
  `validate_user_bounds`), fail-closed no-mutation on invalid/dead slot and
  insufficient rights (receiver slots empty, CDT count unchanged), and the
  happy-path commit.

Non-blocking nits for the integrator (none introduced by this commit):

- `copy_to_user_in_vspace` still copies chunkwise and can write earlier
  pages before a tail page faults — pre-existing ordering, unchanged here
  (only the error label is refined). Active-space paths
  (`copy_to_user`/`copy_from_user`) validate the full window first via
  `validate_user_window`. Sole in-vspace caller:
  `kernel/src/syscall/helpers.rs:358` (`write_recv_output`).
- Host `model_copy` backs only `windows[0]`; the union walk itself is
  exercised directly against `validate_buffer`. Acceptable.

Mergeability onto `4531a4be9`: `git merge-tree` shows production files
auto-merge; the only content conflict is
`kernel/tests/r01a-host/src/lib.rs` (module-registration anchors drifted by
the Wave-6 IRQ-lifecycle module). Trivial integrator resolution: register
both the `sysarg` path module and `sysarg_matrix_tests`.

## Item 2 — `orch/lane7-remote` @9fb448ba1f8717390f35caac8dce4b0a9d7a0b3a: REQUEST-CHANGES (minor)

Single pending commit on base `5363690be`; not contained in `4531a4be9`.
Diff: 4 files, +416/-0 (new `kernel/src/sched/remote_disarm.rs`, one-line
`pub mod` in `kernel/src/sched/mod.rs`, host registration +
`sec01_ioport_remote.rs` with 13 tests).

The protocol code itself is sound and honestly scoped: a pure
`RemoteDisarm` state machine (`Idle -> KickOutstanding ->
Acknowledged|Quarantined -> release`) with fail-closed edges reviewed
transition-by-transition — duplicate `request()` refused
(`AlreadyPending`, no second kick), completions with nothing outstanding
refused (`NoRequest`, no double-complete), late ACK in quarantine refused
(`LateAckWhileQuarantined`, state unchanged), `release()` refused from
`Idle`/`KickOutstanding` (`NothingToRelease`), terminal states require
release before reuse (`NotReleased`), and `remote_authority_void()` is
true exactly in `Quarantined`. The module header states plainly that no
IPI/APIC/scheduler wiring exists yet, names the open SMP-wave questions
(deadline source, re-kick policy, late-ACK auto-release), gives a
`-smp 4` KVM validation plan, and says F-GC-2 remote stays OPEN until that
gate runs. Merging this commit must not be recorded as closing F-GC-2.

REQUEST-CHANGES items (documentation accuracy only; fix before merge):

1. Dangling decision-memo citation. The header cites
   `docs/tracku/FGC2-REMOTE-DISARM-DECISION.md` (design D1-prime). That
   path exists neither at `4531a4be9`, nor on `orch/lane7-remote`, nor at
   the commit's own base `5363690be` (`git cat-file -e` fails on all
   three). It exists only on the `c51db6b4e` line, which is an ancestor
   of neither tree. Land the memo, or replace the citation with the
   in-header summary as the record.
2. Wrong kick-vector name/number. The header cites
   `VCPU_KICK_IPI_VECTOR = 254`; no such constant or vector exists in
   `kernel/src` at `4531a4be9` or on the remote tree (`git grep` finds
   only the comment itself). The existing targeted kick is the
   preemption IPI, vector 250: sender
   `send_preemption_ipi` in `kernel/src/arch/x86_64/smp.rs`
   (`send_ipi_to_logical(logical, 250)`, fallback LAPIC 0x400FA),
   handler at `kernel/src/arch/x86_64/idt.rs:179` (registered
   `idt.rs:309`). The follow-up wiring wave should name vector 250, or
   this commit should explicitly propose reserving 254.
3. Mergeability: `git merge-tree` onto `4531a4be9` conflicts only in
   `kernel/tests/r01a-host/src/lib.rs` (same registration anchor as
   Item 1). Trivial, but the integrator must register both pending
   commits' modules if both land.

## Item 3 — F-IRQ-11 disposition @4531a4be9: HEALED (concur)

Finding (AGENTS.md SEC-01): late IOAPIC masks after reap can hit a line
since reassociated; serialization and rebind/ACK to be verified. Minted
as a post-reap caller-side INTx mask window (`fce09d9c6`, records-only).
Disposition at `4531a4be9`: the defect mechanism is structurally absent.
Code inspection (all lines on the `4531a4be9` tree):

- Exactly one `ioapic::mask` call site exists in `kernel/src`:
  `kernel/src/arch/x86_64/idt.rs:171`, executed synchronously on hardware
  IRQ entry (vectors 33–47) before `trigger_hardware_interrupt` — not a
  late, caller-side, post-reap mask. `grep "::mask(" kernel/src/syscall/`
  returns nothing: the syscall layer never masks.
- Bind is write-once and fail-closed under the registry guard:
  `BOUND_INTERRUPTS.lock()` at `kernel/src/syscall/mod.rs:2853` is held
  through `irq_registry::bind_slot`
  (`kernel/src/syscall/irq_registry.rs:52`, already-bound scan at :60
  before the free-slot scan, `AlreadyBound` at :63, `Full` at :79) and
  through `configure_irq(irq, vector, 0, true)` (masked) at
  `kernel/src/syscall/mod.rs:2877`. The only other `configure_irq`
  callers are boot-time keyboard/serial setup
  (`kernel/src/arch/x86_64/mod.rs:232`, `:234`).
- The sole `ioapic::unmask` site is `SYS_IRQ_ACK` at
  `kernel/src/syscall/mod.rs:3990`, reached only after a successful
  Interrupt-capability lookup (:3981–3989). There is no unbind syscall
  (`SYS_INTERRUPT_UNBIND` absent by grep; pinned by host wiring test
  `teardown_hook_wiring_preserves_f_irq_11_mask_semantics`,
  `kernel/tests/r01a-host/src/sec01_irq_lifecycle_local.rs:185`).
- Wave-6 (the `4531a4be9` merge itself, `6cf4e12dd`) adds owner-tracked
  release without touching mask state: `release_for_thread`
  (`irq_registry.rs:87`) frees only slots matching the exact
  `(owner_idx, owner_generation)` and never unowned entries; its sole
  production caller is the thread-death funnel
  `delete_thread_identified_inner` at
  `kernel/src/sched/scheduler.rs:3591`, after the TCB slot erase
  (`*thread = None`, :3580) beside `unbind_tcb_objects_for` (:3584),
  via the wrapper `release_interrupts_for_thread`
  (`kernel/src/syscall/abi.rs:132`). Release performs zero IOAPIC
  traffic (`irq_registry.rs:15`), so no new late-mask path is created;
  a rebind after release re-enters the already-bound scan and the
  masked `configure_irq` under the same lock. A freed line still
  firing into a dead notification is dropped by the waiter-liveness
  check in `trigger_hardware_interrupt`
  (`kernel/src/syscall/mod.rs:5160`, generation/dying checks in the
  signal/wait leg).

Residual (pre-existing, already recorded in the `4531a4be9` merge
message, not part of F-IRQ-11): `BOUND_INTERRUPTS` is taken in thread
context (bind, delete funnel) and IRQ context (`trigger_hardware_interrupt`)
with no irqsave discipline — latent UP deadlock needing a dedicated wave.

## Item 4 — F-GC-2 disposition @4531a4be9: SPLIT (local HEALED, remote OPEN)

Finding (AGENTS.md SEC-01): IoPort revocation must effectively clear the
IOPB permission while the thread is still running.

Local leg — HEALED. `recompute_ioport_ranges`
(`kernel/src/syscall/mod.rs:4530`) runs its three-phase
THREADS -> CAP_SPACE -> THREADS sweep, rewrites every affected TCB's
`allowed_io_ranges`, and then commits the current CPU's TSS bitmap via
`scheduler::refresh_current_io_ports()` at `mod.rs:4582`, with no
CAP_SPACE lock held (comment at :4580). The refresh
(`kernel/src/sched/scheduler.rs:2595`) runs under
`without_interrupts`, installs the current TCB's ranges via
`tss::replace_io_ports`, and denies all ports (`[(0, 0); 4]`, :2606)
when there is no current TCB. Dispatch installs through the same
renderer (`scheduler.rs:2034`), so self-revoke on the revoker's own CPU
takes effect without waiting for a context switch. Ancestry verified:
fix `da65690e0` via merge `6e90feec4` is an ancestor of `4531a4be9`.
Pinned by 9 host tests in `sec01_ioport_local` at base, including the
source-ordering wiring test
`revocation_commits_the_local_bitmap_and_switches_use_the_same_renderer`
(`kernel/tests/r01a-host/src/sec01_ioport_local.rs:11`).

Remote leg — OPEN. The code says so itself:
`kernel/src/syscall/mod.rs:4529` ("Remote active CPUs still require a
separate acknowledged disarm protocol") and
`kernel/src/sched/scheduler.rs:2594` ("Remote active TSSs are not
touched"). No `remote_disarm.rs` exists at `4531a4be9`. A victim thread
mid-timeslice on another CPU therefore keeps its stale IOPB — hardware
IN/OUT still passes — until its next dispatch on that CPU
(`scheduler.rs:2034`); if it is never dispatched, the window is
unbounded. The pending `orch/lane7-remote` commit (Item 2) adds only the
host-testable protocol state machine with no kick wiring, so F-GC-2
remote remains OPEN after that commit too, pending the SMP wiring wave
and a `-smp 4` QEMU/KVM gate (BLOCKED here: QEMU absent).

## Gate outputs (exact commands and results)

Environment for every cargo command:
`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`.
Host tests run through the Lane 9 reproducible runner, which cds out of
the repo (in-repo CWD trips the `.cargo/config.toml` build-std E0152
trap) and sets `RUST_MIN_STACK=67108864`:
`tools/run-r01a-host.sh` from CWD `/tmp`.

At pinned base `4531a4be9` (this branch before this doc):

- `tools/run-r01a-host.sh sec01` ->
  `test result: ok. 15 passed; 0 failed; 0 ignored; 1046 filtered out`
  (9 `sec01_ioport_local` + 6 `sec01_irq_lifecycle_local`).
- `tools/run-r01a-host.sh` (full) ->
  `running 1061 tests` /
  `test result: ok. 1042 passed; 0 failed; 19 ignored`
  (+ 19 doctests passed).
- `cargo check -p veridian-kernel` (worktree root) -> Finished; 446
  warnings, 0 errors (matches the Wave-6 recorded baseline).

On pending tree `orch/lane7-sysarg` @86b85108b (checked out detached,
no edits):

- `tools/run-r01a-host.sh sysarg` ->
  `test result: ok. 11 passed; 0 failed; 1055 filtered out`.
- `tools/run-r01a-host.sh` (full) ->
  `test result: ok. 1047 passed; 0 failed; 19 ignored`
  (+ 19 doctests passed).
- `cargo check -p veridian-kernel` -> Finished, exit 0; 446 warnings
  (no new warnings; exhaustive `UserCopyError` match and const asserts
  compile).

On pending tree `orch/lane7-remote` @9fb448ba1 (checked out detached,
no edits):

- `tools/run-r01a-host.sh sec01_ioport_remote` ->
  `test result: ok. 13 passed; 0 failed; 1052 filtered out`.
- `tools/run-r01a-host.sh` (full) ->
  `test result: ok. 1046 passed; 0 failed; 19 ignored`
  (+ 19 doctests passed).
- `cargo check -p veridian-kernel` -> Finished; 446 warnings
  (`remote_disarm` module compiles into the kernel with no new warnings).

Merge simulation: `git merge-tree --write-tree 4531a4be9 <pending>` for
both pending commits reports a content conflict only in
`kernel/tests/r01a-host/src/lib.rs`; all production files auto-merge.
The two pending commits touch disjoint production files (sysarg:
`mm/usercopy.rs`, `syscall/*`; remote: `sched/*`), so sequential
integration conflicts stay confined to that one registration file.

## Blockers / limits

- QEMU is not installed on this host: no boot, SMP, or interactive
  validation was run or is claimed. Runtime claims for F-GC-2 remote
  (and any BOOTED/INTERACTIVELY-VALIDATED status) remain BLOCKED until
  the `-smp 4` KVM gate in the remote module header executes.
- Verification was read-mostly: pending trees were checked out detached
  solely to run the gates above, then this worktree returned to
  `orch2/lane8-verify` clean. No Lane 7 code was changed.



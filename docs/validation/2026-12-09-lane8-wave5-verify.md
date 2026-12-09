# Lane 8 Wave-5 verification — integrated tip `9ee3371b7`

Fresh verification (this lane changed no L1/L3/L7 production code):
test-only additions plus this report, on branch `orch2/lane8-verify5`
from `9ee3371b72e251b2684ffcf06158a08aae71dde8` in worktree
`/home/leonardo/wt/lane8w3`. Worktree was clean at start. No QEMU run
(QEMU absent); no BOOTED or INTERACTIVELY-VALIDATED claim anywhere in
this report. All gate commands ran from `/tmp` with
`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`
(shared target) unless quoted otherwise.

Scope: the three Wave-5 changes named in the lane task —
Lane 1 VFS boot seam (merge `54c1376cd`), Lane 3 `SYS_TCB_CREATE`
cap-only admission (merge `f071b5633`), Lane 7 `copy_to_user_in_vspace`
two-pass copy (merge `c80e81757`). New pins live in
`kernel/tests/r01a-host/src/lane8_wave5_pins.rs` (9 tests).

## Verdicts

| Item | Verdict |
|---|---|
| (1) VFS boot seam safety | **APPROVE** (slot-canon registration observation, non-blocking) |
| (2) `TCB_CREATE` guard admitted path | **APPROVE** (documented CONFIGURE residual stands) |
| (3) Usercopy two-pass caller-lock audit | **APPROVE** (one doc-precision observation, non-blocking) |

## (1) VFS boot seam safety — APPROVE

Wave-5 change under review: `init/src/vfs_boot.rs` (new) owns the boot
plan, slot numbers, and routing decision; `init/src/main.rs` gains a
boot-section executor (`boot_vfs_server`, merge `54c1376cd`).

### Seam flags are false, guest route can never be Server

| Evidence | Site | Fact |
|---|---|---|
| B1 flag | `vfs_boot.rs:96` | `GUEST_SERVER_CONSTRUCTIBLE: bool = false` |
| B2 flag | `vfs_boot.rs:98` | `GUEST_TRANSPORT_PRESENT: bool = false` |
| B1 grounding | `init/Cargo.toml` | deps are only `veridian-shared` + `libveridian` (no `veridian-vfs-core`) |
| Heap grounding | `libveridian/src/allocator.rs:7` | `init_heap` is called by `llm_agent`/`vision_agent` only, never by init |
| Routing | `vfs_boot.rs:187-198` | `Server` requires `Ready` **and** transport; `guest_route` passes the false flag, so every state routes `Conditional` |

The executor makes `Ready` unreachable on this build regardless: every
step past `RetypeEndpoint` reports `SeamBlocked` unconditionally
(`main.rs:2132-2134`). The host pin
`guest_route(BootState::Ready) == Conditional` (Lane 1 tests, re-run
below) proves the belt-and-suspenders shape.

### Executor never blocks, spins, or halts on a seam stop

`boot_vfs_server` (`main.rs:2116-2158`) is a bounded `for` over the
five-step `PLAN`. The only syscall it can issue is the retype attempt;
all other arms are pure constants. `advance` (`vfs_boot.rs:158-173`) is
pure and fail-closed (any non-`Ok`, any out-of-order `Ok` → `Fallback`).
On the first `Fallback` the executor prints the stopped step plus the
explicit fallback line and `return`s (`main.rs:2137-2150`) — no
`yield_now`, no `loop`, no recv/send/wait, no fault trigger anywhere in
the body (fresh pin `wave5_vfs_executor_never_blocks_spins_or_halts_pin`,
stronger than the Lane 1 pin, which checked only yield/loop). The caller
then continues into Phase 9 (`main.rs:2412` call → `:2415` sender-online
print, with only a comment between; fresh pin
`wave5_vfs_retype_failure_nonfatal_and_boot_continues_pin`). The
pre-existing halt-on-validation-failure paths above the call
(`main.rs:2402-2405`) are not seam stops and are unchanged.

### Endpoint retype failure path is non-fatal

`u64::MAX` from `retype_endpoint(CPTR_VFS_ENDPOINT)` maps to
`StepOutcome::Failed` (`main.rs:2122-2126`) → `Fallback(RetypeEndpoint)`
→ print `endpoint retype` stop + fallback line → return → boot
continues. Failure-at-every-step is pinned behaviorally by the Lane 1
suite (`failure_at_every_step_falls_back_and_routes_conditional`,
re-run). Observation (non-blocking): on the success path the retyped
endpoint cap stays live at root slot 2101 with no server ever spawned
to receive on it — one root slot consumed per boot, by design of the
`EndpointReady` state; the seam-clearing change should revoke it on
`Fallback` or consume it deliberately.

### Slots 12 / 2100 / 2101 vs the slot-canon gate

`tools/check-cspace-slots.sh` run from `/tmp` at this tip:
**PASS (exit 0)** — canon S1/S2/S3/pool in sync, 34 CHILD refs resolve.
The VFS slots are deliberately outside the gate's pinned namespaces
(single-sourced in `vfs_boot.rs:61,64,75`, carve-out documented in
`runtime.rs:83-90`, echo-style). Independent disjointness re-verified
(fresh pin `wave5_vfs_slots_disjoint_from_canon_shell_block_and_occupants`
plus read audit):

| Slot | Value | Disjoint from |
|---|---|---|
| `CPTR_VFS_TCB` | 2100 (`vfs_boot.rs:61`) | shell root block `2000..=2093` (`main.rs:4127-4134`: 2010+10 code, 2030+64 rodata → last 2093); S1 `{0,1,2,3,30}`, pool `{24..28}` |
| `CPTR_VFS_ENDPOINT` | 2101 (`vfs_boot.rs:64`) | same; both fit the radix-12 root cnode (`space.rs:20`, slots `0..=4095`) |
| `SHELL_VFS_ENDPOINT_SLOT` | 12 (`vfs_boot.rs:75`) | shell cspace occupants `0` self (`main.rs:5424-5431`), `10`/`11` wait/signal (`:5432-5437`); fits radix-6 shell cspace (`:5406`, slots `0..=63`); not an S2 child slot |

No other use of 2100/2101 exists under `init/src/` (grep, fresh).
Observation (non-blocking): the gate script neither pins nor documents
the VFS slots (no E1-style carve-out entry for them yet), and
`SHELL_VFS_ENDPOINT_SLOT`/`CPTR_VFS_TCB` have no guest call site yet
(the grant/spawn arms are inert seam steps), so the vfs_boot.rs claim
"used symbolically on both sides" is prospective. Recommend registering
the VFS carve-out + values in `check-cspace-slots.sh` when (or before)
`GrantShellCap` lands; today the single-source constants plus the host
pins carry the consistency.

## (2) `SYS_TCB_CREATE` guard admitted path — APPROVE

Wave-5 change under review: the single `SYS_TCB_CREATE` arm now runs
`spawn::validate_caps` over both door-carried caps before any
allocation (merge `f071b5633`).

### Production root rights evidence (admitted path holds)

`create_root_cspace` mints the returned root cap once as
`Capability::new(CapType::CNode, CapRights::ALL, root_cnode_id)`
(`space.rs:555`), before the Minimal early return (`space.rs:570-572`)
— both profiles carry `ALL`. Every production root funnels through
it: loader SystemManager (`loader/mod.rs:203`), consumer Minimal, and
the bootstrap root the init thread runs on. All guest `tcb_create`
callers run on the init thread (`main.rs` validation paths,
`loader.rs:206,634`). `validate_caps` requires only non-null type +
non-empty rights per cap (`spawn.rs:194-196,221-234`), so the
production pair — WRITE TCB authority + ALL CNode root — is admitted
(fresh pin `wave5_tcb_create_door_pair_shape_admitted`; Lane 3 ledger
pin `tcb_create_door_admitted_path_claims_one_slot`, re-run).

### `tcb_cap` WRITE path re-check

Authority is WRITE-checked twice, by construction: `lookup_typed_cptr`
(`helpers.rs:39-53`) enforces `validate_cap_slot(WRITE)` at
`mod.rs:1052`, and the seam re-checks the same snapshot via
`validate_caps(&[tcb_cap.clone(), cspace_root.clone()])`
(`mod.rs:1084-1085`). The re-check is load-bearing for the root:
`current_cspace_root` checks only `CapType::CNode`
(`helpers.rs:13-22`, fresh pin), never rights — before this wiring a
rightless root reached creation unchecked. Order in the arm (fresh
pin `wave5_tcb_create_rights_leg_at_door_before_alloc_pin`, Lane 3 pin
re-run): WRITE lookup < root lookups < cap admission (fail-closed
`u64::MAX` with the `spn-` reason) < priority read < creation.

### Refusal allocates nothing (slot ledger)

The funnel's first commit is the slot claim: `alloc_slot()`
(`scheduler.rs:1840`) after `vspace_thread_admission_begin` (`:1837`),
thread store after (`:1855`) — fresh pin
`wave5_managed_creation_first_commit_is_slot_claim_pin`. A door refusal
therefore reaches neither admission nor claim, binds nothing, and
leaves the TCB object unbound for retry. Host ledger mirrors confirm
zero slot movement on rightless-root, null-root, and rightless-authority
refusals (Lane 3 tests, re-run 5/5).

Residuals stand as documented in `spawn.rs:61-81`, not re-litigated:
entry evidence arrives at `SYS_TCB_CONFIGURE` (shape-checked at
`mod.rs:1758`; `validate_entry_mapped` wiring there remains future
work for the syscall owner — confirmed absent at this tip), and the
`bringup-self-tests` direct `create_managed_user_thread` call
(`mod.rs:4786`) bypasses the door with a kernel-created ALL root that
would pass the door shape anyway. Single-arm check: `SYS_TCB_CREATE =>`
occurs once in `mod.rs`.

## (3) Usercopy two-pass: caller-lock audit + torn-write pin — APPROVE

Wave-5 change under review: `copy_to_user_in_vspace` validates the
whole window (pass 1, `validate_vspace_copy`) before writing any byte
(pass 2 re-walks the same pure helper), matching the active-space
contract (merge `c80e81757`).

### Both call sites hold the peer THREADS lock

`with_tcb_mut` locks `THREADS[idx]` for the closure duration
(`scheduler.rs:1875-1882`). The only production caller chain is
`write_recv_output_to_vspace` (`helpers.rs:331-360`, copy at `:359`),
with exactly two call sites in `mod.rs` — both inside a peer-locked
closure, both logging-and-waking on copy error (fresh pin
`wave5_both_usercopy_callers_hold_peer_lock_pin`):

| Site | Locked closure | Copy | Ready publish |
|---|---|---|---|
| SYS_CALL → REPLY_RECV fastpath | `with_tcb_mut(rx_idx, …)` `mod.rs:3144` (generation re-checked `:3145`) | `mod.rs:3162` | `mod.rs:3202`, same closure, after copy |
| SYS_REPLY_RECV | `with_tcb_mut(tx_idx, …)` `mod.rs:3510` (generation + BlockedOnReceive + !dying `:3511-3514`) | `mod.rs:3527` | `mod.rs:3566`, same closure, after copy |

Errors are logged and the receiver is woken anyway (`mod.rs:3170-3173`,
`:3535-3538`) — which is precisely why all-or-nothing matters: the peer
observes either a complete `RecvOutput` or its prior contents, never a
torn prefix produced by a static fault.

### Exclusion scope (audit finding)

The peer lock excludes: peer-self mutation (the peer is
`BlockedOnReceive` and cannot run; `Ready` is published only after the
copy, under the same lock), peer destruction (`destroy_vspace` takes
each `THREADS[idx]` lock, `vmm.rs:1065`), and peer reuse (generation
re-checks inside the closure). It does **not** exclude a third party
unmapping the peer's frame: `SYS_FRAME_UNMAP` mutates the target
vspace under `with_frame_mut` + `PAGE_TABLE_EDIT_LOCK` (`mod.rs:854`,
`:899-900`; `vmm.rs:551`) without the peer's THREADS lock, reachable by
a same-root sibling holding a WRITE frame cap (or a cross-root REVOKE
share). A concurrent unmap between the passes surfaces as a pass-2
error, with a written prefix possible. `translate` itself takes no edit
lock (`vmm.rs:571`) — pre-existing. This residual class is identical to
the active-space `copy_to_user` precedent (validate window, then
`rep movsb`); the fix strictly improves on the pre-fix loop, which was
exposed to every static fault, not only racing ones.

Observation (non-blocking): `usercopy.rs:263-267` ("which excludes
concurrent unmapping") overstates the exclusion. Recommend softening to
"excludes peer-thread mutation and destruction" when next touched; no
code change indicated.

### Torn-write regression pin re-verified

Production order pinned fresh (`wave5_usercopy_validate_pass_precedes_any_write_pin`:
pass-1 `validate_vspace_copy` before the first `copy_nonoverlapping` in
`copy_to_user_in_vspace`, `usercopy.rs:282` vs `:297`). The Lane 7
fault-position suite re-runs green 9/9, including the regression pin
`middle_chunk_fault_is_overrun_and_no_prefix_is_written` (byte-exact
untouched destination through the production helpers)
and direct-map/range overflow, boundary, and happy-path cases; fresh
edge-label pin confirms first-page `Unmapped` vs tail `BufferOverrun`
(`wave5_usercopy_fault_labels_at_window_edges`). Helper audit: chunk
length is always ≥ 1 while `copied < total_len`, so neither pass can
spin, and pass 2's `expect` is unreachable given pass 1 (any pass-2
fault propagates via `?` first).

## Gates executed

All from `/tmp`, shared target, `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`. Filtered runs per
lane disk policy; full-matrix execution is Lane 9's gate.

| Gate | Result |
|---|---|
| `bash /home/leonardo/wt/lane8w3/tools/check-cspace-slots.sh` | **PASS, exit 0** (S1/S2/S3/pool in sync; no VFS-slot entries) |
| `cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml vfs_boot` | **13 passed, 0 failed** (1425 filtered out) |
| `cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml tcb_create_door` | **5 passed, 0 failed** (1433 filtered out) |
| `cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml usercopy_plan` | **9 passed, 0 failed** (1429 filtered out) |
| `cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml lane8_wave5` | **9 passed, 0 failed** (1438 filtered out) |
| `cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml --lib -- spawn_validation_tests usercopy_plan_tests vfs_boot_wiring_tests` | **56 passed, 0 failed** (neighbour suites unaffected) |

Totals reconcile with the wave-5 baseline before this lane's pins
(1438 tests = 1419 passed + 19 ignored per Lane 9 matrix; filtered-out
counts above sum from that denominator). Not run: full r01a suite
(Lane 9 matrix; this diff is test-only over byte-identical production
sources, and the harness compiles the production `spawn.rs`,
`usercopy.rs` helpers, and `vfs_boot.rs` it pins) and kernel/init
none-target builds (no production change; the guest executor and
syscall doors cannot execute on the host and are verified by
source-order pins plus read audit, as in prior Lane 8 waves). No QEMU
in this environment.

## Files changed (test-only + this report)

| File | Change |
|---|---|
| `kernel/tests/r01a-host/src/lane8_wave5_pins.rs` | New: 9 verification pins (3 per item) |
| `kernel/tests/r01a-host/src/lib.rs` | Register `lane8_wave5_pins` module |
| `docs/validation/2026-12-09-lane8-wave5-verify.md` | This report |

Branch `orch2/lane8-verify5` from `9ee3371b7`. No push. No production
code touched.

# Lane 8 Wave-14 verification — integrated tip `2b097304f`

Fresh verification (this lane changed no Wave-14 production code):
test-only additions plus this report, on branch
`orch2/lane8-verify14` from `2b097304f` in worktree
`/home/leonardo/wt/lane8w3`. Worktree was clean at start
(`cf80123e6`, checked out to the new branch from `2b097304f`).
No QEMU run (QEMU absent and not installed); no BOOTED or
INTERACTIVELY-VALIDATED claim anywhere in this report — the
strongest claim made is TESTED (host). All host gate commands ran
from `/tmp` with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target` (shared
target) via `--manifest-path`; the r01a-host runs also used
`RUST_MIN_STACK=67108864`. The kernel check ran from the
worktree root. `init` was not touched, so no init link ran.

Scope: the Wave-14 range `e197965ca..2b097304f` (24 files),
read directly per item below. New machine pins live in
`kernel/tests/r01a-host/src/lane8_wave14_pins.rs` (16 tests),
registered in `kernel/tests/r01a-host/src/lib.rs`.

## Verdicts

| Item | Verdict |
|---|---|
| (1) argv producer | **APPROVE** |
| (2) 4096 boundary matrix | **APPROVE** (empty-write scope caveat, item 2) |
| (3) delivery lifecycle pins | **APPROVE** (store-scope and Suspended-leg precision, item 3) |
| (4) guest RSDP | **APPROVE** for the presence slice (guest-consumption grading caveat, item 4) |
| (5) FuncReq ack gate | **APPROVE** |
| (6) markers13 literals | **APPROVE** |
| (7) fastpath audit spot-checks | **APPROVE** (audit-only verdict stands; site remains OPEN) |

No production defect was found in any item and no production
edit was made. Test-only defects in this lane's own pins were
found on first runs and fixed test-only (window anchors that
ran into wrong-order functions, a private-import fix, a format
escape, and one over-broad guard-drop assertion narrowed to the
bail-arm truth in item 7); final rerun 16/16 pass. Three
pre-scoped residuals are recorded in their sections (empty
write past the cap, identity-guarded clear store, inferred
guest handling of a zero-root RSDP); none is a Wave-14
regression and none blocks its item.

## (1) argv producer — APPROVE

Lane 1 shell12 (`d46e9bd61`), read in `init/src/runtime.rs:529-592`,
`init/src/loader.rs:54-60,213-234`, and
`libveridian/src/syscalls.rs:281-321`:

- Runtime wrapper passthrough: `tcb_configure_with_args`
  (`runtime.rs:571-592`) issues `SYS_TCB_CONFIGURE` through
  `syscall7` with `arg_ptr` then `arg_len` passed by name and no
  `0, 0` literals (pin
  `lane8_wave14_init_runtime_wrapper_passthrough_pin`).
- Legacy intact: init `tcb_configure` (`runtime.rs:529-553`)
  still passes the exact explicit `0, 0` pair; libveridian's
  plain wrapper still delegates `(0, 0)`
  (`syscalls.rs:291`). No arg parameters grew on either.
- Loader wiring: `VIRTIO_BLK_ARGV = b"virtio-blk\0"` (11 bytes,
  inside the kernel `MAX_ARG_BLOCK = 256` gate,
  `kernel/src/sched/spawn.rs:202`) is bound to `arg_ptr`/`arg_len`
  locals and passed to the single with-args call in `loader.rs`
  (`loader.rs:219-227`), before `tcb_start`, inside
  `spawn_virtio_driver`. Exactly one legacy
  `tcb_configure(tcb_slot` call remains in `loader.rs` —
  `spawn_agent` (`loader.rs:660`) stays legacy; the many
  `init/src/main.rs` legacy sites are untouched by the wave.
- Driver ignores the pair: `crates/virtio-blk-driver/src/main.rs:565`
  names both parameters `_arg0`/`_arg1`; delivery changes no
  driver behavior (pin
  `lane8_wave14_virtio_blk_driver_ignores_arg_pair_pin`).

## (2) 4096 boundary matrix — APPROVE (caveat)

Lane 2 vfs12 (`a91da3cd0`), read in
`crates/veridian-vfs-core/src/fs_mock.rs` (doc table lines
16-21, constants 36-60, `write_data` 631-680),
`server.rs` driver matrix, and `wire_transport.rs:4316-4410`:

- Exactly-4096 identity holds at all three layers
  (fs_mock `test_cap_boundary_crossing_write_refused_unchanged`,
  driver `test_driver_cap_boundary_matrix`, wire
  `wire_client_cap_boundary_matrix`): byte-identical readback is
  asserted in each.
- Crossing refuse-unchanged: `write_data` computes
  `end = offset.saturating_add(len)` and refuses
  `end > VFS_MOCK_MAX_FILE_SIZE` with `FileTooLarge` **before**
  allocating a data slot (`fs_mock.rs:647-656`), so a crossing
  write consumes no slot and touches no bytes; the driver and
  wire layers assert the same refusal with file bytes and
  handle offset unchanged.
- Doc-table fix truthful: the corrected table (nodes 16,
  file-data 8, dir-entries 8) matches the constants, with
  `VFS_MOCK_MAX_FILE_SIZE` aliased to
  `crate::memory::VFS_MAX_MOCK_REGION_SIZE`.
- 4097 wire pin accurate against `memory.rs`:
  `BufferRef::is_valid` (`types.rs:233-238`) bounds only the
  pointer, so 4097 passes the client pre-filter;
  `VFS_MAX_MOCK_REGION_SIZE = 4096` (`memory.rs:36`)
  `register_readonly` refuses oversize regions, and
  `Region::contains` requires `[addr, addr+len)` wholly inside
  one region — a 4097-byte read from the 4096-byte region fails
  server-side `validate_buffer_access` with `InvalidBuffer`
  before dispatch, exactly as the wire test claims (pin
  `lane8_wave14_wire_4097_invalid_buffer_vs_memory_pin`).

Caveat (observed, pinned, not blocking): an **empty** write
returns `Ok(0)` before the cap check (`fs_mock.rs:632-634`), so
"refuses any write past the cap" covers non-empty writes; a
zero-length write at any offset is a no-op success, which is
also the POSIX shape. The matrix tests use non-empty writes
throughout.

## (3) Delivery lifecycle pins — APPROVE (precision notes)

Lane 3 proc13 (`d259d46ea`), read in
`kernel/src/syscall/mod.rs:1921-1936,2173-2209` and
`kernel/src/sched/scheduler.rs:3332-3478`:

- Zero-pair clear: carriage locals zero-initialize
  (`mod.rs:1922-1923`), fill only inside the single
  `if arg_block_carried` block behind the length gate, and the
  commit Ok branch stores both locals with **no carried-flag
  re-check** — so a zero-pair reconfigure does clear a prior
  block. Precision: the store sits inside the identity guard
  (`generation` match and not dying, `mod.rs:2193-2195`), so
  "unconditional" means unconditional on the carried flag, not
  on identity; a generation change between commit and store
  skips the store together with the provisioned-stack store,
  and the new generation's own CONFIGURE performs its store.
- Copy-then-clear: the stored-plan copy propagates with `?`
  (`scheduler.rs:3460-3461`) strictly before the single
  block-zero and length-clear (`3472-3473`); every failure
  return precedes the clear, leaving the stored block untouched
  for retry.
- Suspended gates on **both** legs: the probe pends only on
  `Inactive` with a pending block and otherwise returns the
  legacy `Ok(())` (`3425-3430`), while the under-EDIT recheck
  refuses `Err("thread changed while starting")` on any
  non-`Inactive` state (`3445-3449`). So a Suspended thread at
  probe time is a legacy no-op, and one arriving after the
  probe refuses START with the block untouched — neither leg
  re-delivers. The legacy start path itself still accepts
  `Suspended` (`3369`), which is exactly the contrast the pins
  claim.
- Refuse-START: delivery with `?` is the first statement of
  `start_thread_identity` (`3336`), before the legacy enqueue
  loop, Ready flip, and push.

Pins: `lane8_wave14_zero_pair_clear_store_scope_pin`,
`lane8_wave14_delivery_copy_clear_and_suspended_legs_pin`.

## (4) Guest RSDP — APPROVE for the presence slice (caveat)

Lane 4 linuxboot13 (`e1fa06c7e`), read in
`kernel/src/arch/x86_64/linux_boot.rs:459-568,760-888,934-946`
and `vmx.rs` load/layout threading:

- Placement proof re-derived in both drift directions: the
  kernel GPA is `align_up(0x0100_0000, alignment)` (`linux_boot.rs:464-473`),
  never below its 16 MiB floor, and the initramfs GPA is
  `max(align_up(kernel_end), 0x0400_0000)` (`:556`), never below
  64 MiB; both ranges extend upward away from the RSDP range
  `[0x000E_0000, +36)`, so composed drift cannot reach it. The
  fixed RSDP GPA itself cannot drift (single const). Bounds,
  straddle collisions, exact adjacency, empty ranges, and
  `u64` overflow all refuse or pass as claimed, typed
  `InvalidLinuxPayload` (pin
  `lane8_wave14_rsdp_placement_both_drift_directions_pin`), and
  `validate_linux_payload` threads the gate over the composed
  ranges (`:942-946`).
- Checksums recomputed independently: constructing the 36 bytes
  from the field spec alone (recomputed outside the builder,
  cross-checked in Python) yields checksum byte 8 = 23 and
  extended byte 0x20 = 220, with both sums 0 mod 256; the built
  bytes equal that construction exactly (pin
  `lane8_wave14_rsdp_bytes_independent_recompute_pin`).
- Zero RSDT/XSDT honesty: no root table is fabricated — RSDT,
  XSDT, and the reserved tail are zero, and the blockers doc
  grades guest consumption ("reads no root table, continues
  without ACPI enumeration") as **inferred, not observed**
  (B10). Caveat: the `linux_boot.rs` builder doc states that
  guest behavior without the inferred/not-observed qualifier;
  the validation record carries the correct grading, and no
  boot is claimed anywhere. Usable ACPI tables remain absent —
  presence without tables does not make ACPI usable, as the
  blockers doc itself states.

## (5) FuncReq ack gate — APPROVE

Lane 5 bridge13 (`c7331a8e6`), read in
`shared/src/vb_decide.rs` dispatch (Attach 1403-1418, AttachAck
1420-1433, Detach pair 1434-1443, FuncReq 1444-1473, FuncResp
1475-1485) and exercised behaviorally through the mounted
production `VbSession` (pins
`lane8_wave14_funcreq_ack_gate_and_precedence_pin`,
`lane8_wave14_funcreq_ack_lifecycle_and_ungated_funcresp_pin`):

- Set only by AttachAck: exactly one `attach_acknowledged = true`
  assignment exists (the accepted AttachAck arm, gated on
  `exported` like Attach); an Attach send sets `attached` only,
  and a pre-export AttachAck refuses BadState setting nothing.
- Detach clears: the detach pair clears `attached` and
  `attach_acknowledged` together; `exported`/`tagged` and
  outstanding entries stand; a re-Attach send does not restore
  the ack, a fresh AttachAck does.
- Precedence vs correlation: the ack gate is checked **before**
  reserved-tag, duplicate, and full-table legs — behaviorally,
  pre-ACK `FuncReq{0}` refuses BadState (not InvalidRequestId),
  while post-ACK `FuncReq{0}` reaches InvalidRequestId;
  refusals leave flags, FUNC table, and ping slot untouched.
- FuncResp ungated: a response completing a pre-detach request
  succeeds after the ack is cleared (no symmetric gate), and a
  response with no matching entry still refuses
  UnknownRequest. This matches the design decision recorded in
  the production comments (§6 names only FUNC_REQ).

## (6) markers13 literals — APPROVE

Lane 6 boot13 (`7af5c712a`), read in
`tools/serial_log_markers.py` (`BOOT_STEP_PATTERNS`, 13 keys),
`tools/test_serial_log_markers.py`, and
`kernel/src/syscall/mod.rs`: the three specific suffixes exist
verbatim (`no current thread` :1952, `caller thread not found`
:1979, `caller has no VSpace root` :1985 — the proc12 caller
copy-in failures), and the generic
`SYS_TCB_CONFIGURE: {}` / `SYS_TCB_START: {}` format prefixes
exist at many sites (e.g. :1990, :2233), so both generic
patterns anchor to real literals (pin
`lane8_wave14_markers13_literals_exist_pin`). The marker test
module passes independently: `python3 -m unittest
test_serial_log_markers` (in `tools/`) — **24 tests OK**,
including `boot_markers_found=13/13`.

## (7) Fastpath audit spot-checks — APPROVE (site remains OPEN)

Lane 7 sec12 (`eb2d67c2e`,
`docs/validation/2026-12-09-arch-fastpath-edit-audit.md`):
audit-only, no production change. Load-bearing claims
spot-checked at the cited lines on this tip (pins
`lane8_wave14_fastpath_deadlock_cycle_edges_pin`,
`lane8_wave14_fastpath_serial_and_closure_accessor_pin`):

- Deadlock cycle (option b) edges exist: blocking
  `THREADS[current].lock()` at `arch/x86_64/syscall.rs:329`
  after `current_thread_idx()` (:324), try-locked
  `THREADS[reply_idx]` at :509, active copy at :569 via
  `write_recv_output` into the lock-free `copy_to_user` core;
  every peer-guard drop between :509 and :569 sits on a
  bail-to-slowpath arm returning 0, and the current guard is
  never dropped before the copy. Funnel side: `unmap_page`
  takes EDIT (`vmm.rs:566`, one of exactly three
  `PAGE_TABLE_EDIT_LOCK.lock()` sites :230/:506/:566) before
  the shootdown flush, which drops its coordinator before
  `mark_inactive_threads_stale` blocking-locks THREADS slots
  (`tlb.rs:493-495`). The arch file still holds **zero** EDIT
  takes. Option (b) remains provably unsafe as audited.
- Serial sites exist: the live `[FASTPATH] reply chain` serial
  in the arch file (:780-781) and exactly six `serial_println!`
  inside `lookup_slot_cap` (`cap/space.rs:395,406,415,427,434,455`).
- Accessor closure-only: the EDIT lock is a private static
  (`vmm.rs:217`) exposed only as `with_page_table_edit_locked`
  (:229-232); no guard-returning accessor exists. Option (a)
  remains blocked on the three audited reasons; the fastpath
  site stays documented OPEN, unchanged by this wave.

## Gates

Ran from `/tmp` (host tests, `--manifest-path`,
`CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`,
`RUST_MIN_STACK=67108864` for r01a-host). Filtered r01a only
(Lane 9 owns the full matrix); no QEMU, no init link (init
untouched).

- `cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml --lib -- lane8_wave14`
  — **16 passed, 0 failed** (1696 filtered out; first run
  14/16 with two test-only pin defects — an over-broad
  guard-drop assertion and an over-wide copy window — both
  fixed test-only; final rerun 16/16).
- `cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml --lib -- lane8_`
  — **149 passed, 0 failed** (1563 filtered out).
- `cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml --lib -- abi_gates`
  — **3 passed, 0 failed** (1709 filtered out).
- `cargo check -p veridian-kernel --target x86_64-unknown-none`
  (from the worktree root) — **rc 0**, `Finished dev profile`
  (513 pre-existing warnings).
- `python3 -m unittest test_serial_log_markers` (in `tools/`)
  — **24 tests OK**.

Collected-count deltas, measured: before this lane's pins the
lib total was **1696** (= the ENV baseline 1677 passed + 19
ignored on `2b097304f`; the wave14 run filtered 1696 out) and
`lane8_` collected **133**. After: lane8_wave14 **16**
(0 + 16), lane8_ **149** (133 + 16), abi_gates **3**
(unchanged), lib total **1712** (1696 + 16; cross-checked
three ways: 16 + 1696, 149 + 1563, 3 + 1709). No
shared-target residue was encountered; no `cargo clean` was
needed.


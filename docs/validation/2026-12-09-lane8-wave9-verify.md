# Lane 8 Wave-9 verification — integrated tip `feece76d7`

Fresh verification (this lane changed no Wave-9 production code):
test-only additions plus this report, on branch
`orch2/lane8-verify9` from `feece76d7` in worktree
`/home/leonardo/wt/lane8w3`. Worktree was clean at start
(`orch2/lane8-verify8` at `6f71893f1`, checked out to the new
branch from `feece76d7`). No QEMU run (QEMU absent); no BOOTED or
INTERACTIVELY-VALIDATED claim anywhere in this report. All host
gate commands ran from `/tmp` with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target` (shared target)
via `--manifest-path`; the r01a-host runs also used
`RUST_MIN_STACK=67108864`.

Scope: the four Wave-9 changes named in the lane task over base
`d605ef963` — Lane 1 wire data plane (commit `0a7b7e9dc`, merge
`9670ec680`), Lane 2 client plain-op parity plus integration fix
`5e149669c` (commit `102094b65`, merge `ec6d1088a`), Lane 4 GPA
relocation (commit `575bf67fd`, merge `62553fe8a`), and the Lane 3
proc8 / Lane 7 sec7 edit-lock audits (commits `a94dd3561`,
`b50e0b9e3`, merges `f5b5f42c2`, `960a72205`). New machine pins live
in `kernel/tests/r01a-host/src/lane8_wave9_pins.rs` (12 tests),
registered in `kernel/tests/r01a-host/src/lib.rs`.

## Verdicts

| Item | Verdict |
|---|---|
| (1) Wire data plane (shell7) | **APPROVE** |
| (2) Client parity (vfs7 + `5e149669c`) | **APPROVE** |
| (3) GPA relocation (linuxboot8) | **APPROVE** |
| (4) Edit-lock audits (proc8 + sec7) | **APPROVE** (audit conclusions hold; B1 stays open by design, as both audits record) |

No production defect found in any target; no production edits made.
One test-only defect was found and fixed in this lane's own pins
(normalized-source anchors assumed `"( &mut"` spacing; two pins
failed on first run and were corrected to spacing-free anchors —
production code was not touched).

## (1) Wire data plane — APPROVE

Checksum discipline refuses before dispatch in both directions.
Write: `send_write` gates (`validate_buffer_access`), snapshots
(`read_bytes`), proves the snapshot over the chunked trailer
(`data_round_trip`: per-chunk + whole-payload FNV-1a plus
byte-equality against the snapshot), and only then dispatches to
the inner transport — a decode failure returns the typed error and
the file is untouched (`crates/veridian-vfs-core/src/wire_transport.rs:1690-1755`,
round-trip helper `:941-950`). Read: `send_read` peeks, proves the
peeked bytes over the trailer, and only then dispatches
(`:1642-1688`). Fault-injector evidence (in-crate tests, re-run
filtered in this lane, 3/3 pass):
`wire_data_plane_write_mutation_refused_before_dispatch` (mutated
payload byte → `InvalidInput`, stat size stays 0; truncation →
`InvalidMessageSize`; clean write then lands in full),
`wire_data_plane_read_mutation_refused_offset_untouched`
(mutated reply trailer → `InvalidInput`, offset stays 0, clean
read delivers the exact pattern), and
`wire_data_plane_write_read_identical_to_direct`. The one-shot
injector is test-only (`WireDataFault`, `:474-482`;
`inject_data_fault`, `:755-757`) and shared by both directions.

Caps are const-locked: `WIRE_DATA_MAX_LEN` mirrors
`VFS_MAX_MOCK_REGION_SIZE` (4096, `memory.rs:36`;
`wire_transport.rs:154`) and the staging buffer is exactly the
maximal encoded message, 8256 bytes (129 frames), held by a
compile-time assert (`:158-160`). Encode refuses oversize input
writing nothing (`:209-216`); decode refuses a wire `total_len`
past the cap (`:263-266`). Pinned functionally by
`lane8_wave9_wire_caps_const_asserted_pin` and
`lane8_wave9_wire_decode_checksum_refuses_pin`.

Read peek cannot mutate the offset on refusal: the peek reads
through the driver and immediately seeks back by exactly the
peeked count (`offset: -(n as i64)`, `:1025-1042`) before the
trailer proof runs, so a proof failure leaves the offset as found;
peek gate failures fall through to plain dispatch (`Ok(None)`,
`:998-1023`), preserving canonical inner errors. Write
snapshot-gate order is gate → snapshot → proof → dispatch, pinned
by `lane8_wave9_wire_write_snapshot_gate_order_pin` and
`lane8_wave9_wire_read_peek_restore_and_refuse_order_pin`.

## (2) Client parity — APPROVE

All twelve plain ops (`open`, `close`, `read`, `write`, `seek`,
`stat`, `readdir`, `create`, `mkdir`, `unlink`, `rmdir`, `rename`)
decode through `check_reply_plain` (`client.rs:1078-1089`):
identity first, negative results keep the legacy mapped-error
conversion (an error still wins over a bad payload), and a
non-negative result passes only when it is exactly `SUCCESS` — a
positive nonzero code refuses as `InvalidResultCode`, never a
successful body. Callers then run the exact `payload_size` check,
the typed `validate()`, and op-specific field bounds on success
bodies only. Delivery ops keep `check_reply` unchanged
(validate-first precedence pinned by the wave-8/9 delivery tests).

Field bounds refuse, never truncate: read/write bound the `u64`
count by the caller buffer and convert with `try_from`
(`client.rs:256-260`, `:299-303` — no `rsp.bytes as u32` remains);
seek refuses a negative success offset instead of wrapping
(`:340-348`); open/create refuse `INVALID` handles on success
(`:149-151`, `:853-855`). In-crate evidence re-run filtered:
`client_malformed` 30/30 pass, including positive-result refusal,
over-buffer counts, negative seek, and invalid-handle cases.

Readdir scope matches the walker-owns-names decision
(integration fix `5e149669c`): the client enforces structural
bounds only — `has_entry ∈ {0,1}` and response/entry `reserved`
(`client.rs:789-804`) — and deliberately does not validate entry
name semantics, because the D1 walker owns that check and parks
corrupt dirents as `WalkFail::BadName` (`vfs-walk-bad-name`);
pre-validating would collapse the marker to a generic error. The
walker bounds-checks `name_len` before slicing
(`crates/veridian-vfs-core/src/walk.rs:134-139`). Filtered walk
run: 12/12 pass, including `oversized_dirent_name_parks_with_bad_name_marker`
and `truncated_dirent_name_parks_with_bad_name_marker`. Pinned by
`lane8_wave9_client_twelve_plain_ops_validate_pin`,
`lane8_wave9_client_positive_result_and_bounds_pin`, and
`lane8_wave9_client_readdir_structural_only_walker_owns_names_pin`.

## (3) GPA relocation — APPROVE

`align_up` math: the load GPA is the fixed base
(`LINUX_GUEST_KERNEL_GPA` = `0x0100_0000`) aligned up to the
header `kernel_alignment` with checked arithmetic
(`kernel/src/arch/x86_64/linux_boot.rs:399-428`); alignment 0
(pre-0x0205) loads at the base unchanged, and a non-power-of-two
value reaching the function with `parse` bypassed refuses with
the same typed error `parse` uses. RAM-end boundary is exact:
relocation refuses only when `aligned_gpa + span >
LINUX_GUEST_RAM_END` (span = max of loaded protected bytes and
`init_size`, zero meaning unspecified) — an end exactly at RAM
end (0x0800_0000) fits, one byte more refuses. Both facts are
exercised functionally by
`lane8_wave9_gpa_align_up_math_pin` and
`lane8_wave9_gpa_ram_end_boundary_exact_pin` (spans derived from
the production constants), consistent with the in-crate
`guest_entry_alignment_relocates_the_load_gpa` and
`relocated_load_refuses_only_past_guest_ram_end` tests.

Both backends reach the relocated load through the one shared
prepare: `build_prepared_linux_guest` validates, chooses the GPA
via `linux_guest_kernel_load_gpa`, loads at it, and enters at it
(`kernel/src/arch/x86_64/vmx.rs:1547-1562`); the SVM path prepares
through `prepare_real_linux_guest_for_backend`
(`kernel/src/arch/x86_64/svm.rs:2072-2073`) and sets guest RIP
from `layout.code32_entry` (`svm.rs:2701`) — no fixed-base load
remains. `kernel/build.rs` reuses the same shared gate
(`validate_linux_guest_entry_alignment`, `build.rs:226`), so the
Wave-9 claim holds: the `build.rs` diff over
`d605ef963..feece76d7` is empty (verified directly, 0 lines).
Pinned by `lane8_wave9_gpa_shared_prepare_both_backends_pin`.

## (4) Edit-lock audits — APPROVE

The AB-BA claim was re-derived independently at the tip from the
source lines, not taken from the audit documents:

- Funnels hold EDIT across the shootdown: `map_page` takes
  `PAGE_TABLE_EDIT_LOCK` before its flush and `unmap_page` likewise
  (`kernel/src/mm/vmm.rs:491-507`, `:549-564`); the lock is the
  private static at `vmm.rs:217`, taken exactly twice, with no
  try-lock and no accessor.
- The sweep runs under that guard: on success the flush drops
  `TLB_COORDINATOR` first (`kernel/src/mm/tlb.rs:383-390`), then
  `mark_inactive_threads_stale` locks every `THREADS[idx]` in turn
  (`tlb.rs:493-502`) — the existing `EDIT -> THREADS` edge. The
  caller's edit guard is still live during the sweep.
- The funnel holds THREAD without EDIT:
  `configure_user_thread_identity_inner` takes
  `THREADS[thread_idx]` (scheduler.rs:3215) across the lock-free
  `inspect_page` re-walk (`:3248`) and contains no
  `PAGE_TABLE_EDIT_LOCK` — adding `THREAD -> EDIT` there (proc8
  proposal) or at the copy sites (sec7 B1) would close the cycle.
- The IPI handler takes no lock (`tlb.rs:419-468`), so the
  deadlock path is the sweep wait, not handler delivery.

Both audits therefore stand: proc8 STOP and sec7 BLOCKED (B1)
correctly keep the funnel-editor residual open; unblock requires
one of sec7's conditions (edit-before-THREAD ordering, sweep
moved outside the edit lock, or try-lock abort). No Wave-9
production change disturbed the basis — the only production edit
in this item over the range is the `spawn.rs` residual-note text
recording the STOP. Pinned by
`lane8_wave9_edit_lock_private_exactly_two_takes_pin` and
`lane8_wave9_edit_lock_ab_ba_rederivation_pin`; the sec7 in-crate
pins (`edit_lock_taken_exactly_twice_inside_both_funnels_pin`,
`shootdown_sweep_takes_threads_after_coordinator_drop_pin` in
`usercopy_plan_tests.rs`) and the proc8 pin
(`tcb_configure_edit_lock_audit_inversion_pin` in
`spawn_validation_tests.rs`) were also re-run filtered at the tip
and pass (see Gates).

## Gates (filtered runs, this lane)

All commands from `/tmp` via `--manifest-path`,
`CARGO_BUILD_JOBS=3`, shared target
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`; r01a-host
runs with `RUST_MIN_STACK=67108864`, all with `--test-threads=1`.

| Gate | Result |
|---|---|
| r01a-host filter `lane8_wave9` | **12 passed**, 0 failed (1550 filtered out) |
| r01a-host filter `lane8_` | **71 passed**, 0 failed (1491 filtered out) |
| vfs-core filter `walk` | **12 passed**, 0 failed (1286 filtered out), incl. both BadName marker tests |
| vfs-core filter `wire_data_plane` | **3 passed**, 0 failed (1295 filtered out) |
| vfs-core filter `client_malformed` | **30 passed**, 0 failed (1268 filtered out) |
| r01a-host filters `edit_lock` / `shootdown_sweep` | **5 passed** / **1 passed**, 0 failed (sec7 + proc8 pins at tip) |

Totals reconciliation (filtered runs only, per lane discipline —
the full matrix is Lane 9's): the r01a-host binary now discovers
1562 tests (1550 filtered out + 12 new), exactly the feece76d7
baseline total (1531 passed + 19 ignored) plus this lane's 12 pins
— no test was removed and the 19 ignored remain untouched in the
filtered-out set. The vfs-core binary discovers 1298 unit tests
(1286 + 12 on the walk filter), consistent with the 1291-passed
baseline plus Wave-9's added wire/client tests; subset counts
above are the observed pass evidence. Full-suite totals were not
re-run in this lane.

## Scope limits

- QEMU is absent; no guest boot was attempted for the GPA
  relocation or any other item. Relocation evidence is code-path
  plus host-test level (`validate`/`linux_guest_kernel_load_gpa`
  and the shared-prepare source order), exactly as Wave-8 B3 was
  recorded.
- The wire data plane remains host-side loopback only: no guest
  transport exists and no syscall path was exercised.
- Lock-order verdicts rest on source inspection plus source pins,
  as in both audits; no SMP stress run was performed.


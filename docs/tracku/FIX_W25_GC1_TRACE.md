# gc1-trace-heal -- F-GC-1: PENDING_AFTER_SET emitted once per delivered send

Lane: `fix/w1-gc1-trace-duplicate`, base `wave1/integration` tip
`c1c46da607a1bdfb5a3d015860be15412c201089`. Heals ledger finding
`F-GC-1` (w25-audit-guestctl, severity n).

## Defect and heal

The SYS_SEND Delivered arm fired the r01b3 trace event
`PENDING_AFTER_SET` TWICE back-to-back with identical arguments under
`#[cfg(feature = "r01b-runtime-ipc")]`; a consumer replaying the trace
saw a phantom duplicate pending-set per delivered send. The heal removes
the duplicate emission: exactly one event remains between
`TRANSFER_COMMIT` and `RECEIVER_BEFORE_WAKE`. Zero wire drift: the same
rcv/send indices are traced once; no register, ABI shape, or gate change.

## Records re-aims

- `kernel/tests/r01a-host/src/r_w25_audit_guestctl.rs`:
  `defect_guestctl_1_pending_after_set_emitted_twice` (the armed-red heal
  pin) flips GREEN; `defective_sites_verbatim_at_pin` re-aimed 2->1 with
  this comment disclosed; the four census cells re-derived fresh at this
  lane's head and re-aimed (spine/syscall 12_400 -> 12_434; TRACK-U rows
  1_299 -> 1_307; decls 1_514 -> 1_522; defect sites 1_726 -> 1_729;
  kernel/src 176_084 -> 176_289). The deltas beyond this lane's own -7
  lines are foreign merges since the guestctl pin point 4c6f8e7aa.
- `docs/tracku/AUDIT_FINDINGS.md`: removed the duplicated tail records
  block (second `### w25-intx-latemask-records findings` heading + its
  duplicate `F-IRQ-11` row, second `### w25-audit-guestctl findings`
  heading + its duplicate `F-GC-1/2` rows). The duplicated block made
  `r_w25_audit_guestctl::findings_rows_present` count 4 rows against its
  asserted 2 and `r_w25_intx_latemask_records` count 2 F-IRQ-11 rows
  against its asserted 1. Post-dedupe: exactly 2 F-GC rows and 1
  F-IRQ-11 row. The `F-E2E-VFS-*` rows that sat under the duplicate
  heading are untouched (their lane pin asserts `contains`, not
  placement).
- `docs/tracku/AUDIT_GUESTCTL.md`: disposition addendum below.
- `docs/ring0/ABI-FREEZE-1.0.md` + manifest rebake: the body SYS_SEND
  sha256 drift is named by a sec.8 record-class amendment row (trace
  telemetry only; every served row's wire shape untouched).

## Gates

- Suite-level execution of r01a is BLOCKED in the authoring environment:
  the lib-test compile is OOM-killed by the ~4 GiB memcg (see the F-IRQ-11
  resume record for the full characterization). The pins this lane
  heals/re-aims are source-shape asserts executed against the worktree
  by that suite when an unrestricted environment runs it.
- Manifest freeze: `freeze_manifest.py --amend` rebake with the new
  amendment row; `tools/check-abi-freeze.sh` replay-clean at this lane.
- rustfmt --edition 2021: touched pin file formatted.
- US-ASCII: all lane files ASCII-clean.

## Remaining

F-GC-1 stays OPEN in the ledger until the integrator flips it MERGED
with the gates executed on the fused tip (suite r01a + boot smoke).
F-GC-2 (live IOPB disarm) is NOT touched by this lane; its armed-red
pin stands.

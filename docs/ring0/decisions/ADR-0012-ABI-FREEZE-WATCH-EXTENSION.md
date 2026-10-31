# ADR-0012: ABI-FREEZE guard watch-set extension (Phase 40-rev-corr)

- **Date:** 2026-09-22
- **Status:** **RECORDED** (guard-hardening corrective, discharging
  REVIEW-INTERNAL-PHASE40-2026-09-22 findings **m-40rev-1** and
  **m-40rev-2**). Zero ABI rows, zero wire values, zero contract text
  changed — this ADR records a change to the *guard's watch set*, not
  to the frozen surface. The §13 row in `ABI-FREEZE-1.0.md` is the
  amendment marker; this file is the companion record.

## Context

The Phase-40 internal review exercised the amendment gate
(`tools/check-abi-freeze.sh`) in a scratch worktree and found two
drift classes that PASSed it:

1. **m-40rev-1** — the freeze doc's §8/R0_E1 phrasing reads as
   wire-const coverage, but `tools/freeze_manifest.py` derived only
   the syscall-ABI sources; the §7 wire `.rs` files'
   `D3_OP_LOAD_RANGE 0x31 → 0x3F` drifted unobserved. Same class
   inside the watched files: `FIELD_RE` matched `pub` fields only, so
   a private field added to a `repr(C)` wire struct in
   `kernel/src/syscall/abi.rs` also passed. Independently, a
   `= expr; // comment` terminator made the multi-line joiner swallow
   the next `pub const` outright — already silently unwatched in the
   *core* twins (`SYS_THREAD_ID`, `FRAME_{4K,2M}_SIZE_BITS`,
   `TCB_SIZE_BITS`, `NOTIFICATION_SIZE_BITS`, `IPC_MAX_DATA_WORDS`).
2. **m-40rev-2** — arm-body semantic drift (register-order swaps,
   dropped fail-closed conjuncts) is structurally outside a
   surface-diff gate; the `abi_gates` host pins catch it, but the
   suite was never CI-wired, so a CI-only path landed it silently.

## Decision

Ruling (a) of the review's m-40rev-1 disposition — extend the watch
set rather than narrow the doc's scope claim:

- `tools/freeze_manifest.py` now extracts the `pub const` surface of
  every §7 `.rs` wire source (`d3_contract`, `d3_session`,
  `spawn_contract`, `assist_contract`, `console_contract`,
  `vbridge_contract`, `ddenv`, `inventory`, `slot_layout`,
  `g3_contract`, `component_abi`, `boot_info`) into per-file
  `[consts shared/src/<file>]` manifest sections. The manifest
  watches **values**: a const drift fails the gate exactly like a §3
  row drift. Consts only — each wire's own version-window convention
  (the v2 precedent) stays contract-internal per P40-R1 and is *not*
  gated here; `sched_gate`/`r05_vm_policy`/`r06_iommu_policy` stay
  outside per their §7 verdicts, `n1_contract` stays named-absent.
- `FIELD_RE` now matches non-`pub` fields inside the watched
  `pub struct` bodies and records their visibility — a private-field
  addition to a `repr(C)` wire struct diffs the manifest.
- The declaration terminator is a depth-0 `;` outside `//` comments —
  a trailing-comment const can no longer swallow the next `pub const`
  (all previously swallowed consts are now watched).
- `.github/workflows/abi-freeze.yml` gains a step running the
  `abi_gates` host pins (`cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml abi_gates::`) — the narrowest
  honest slice of the suite that covers arm-body semantic drift;
  the rest of the host suite stays locally run, a bound recorded
  here per DQ-40-4(a).

## Consequences

- The m-40rev-1 reproduction now fails: mutating
  `D3_OP_LOAD_RANGE` (or any §7 const, any swallowed core const, or a
  private `repr(C)` field) diffs the derived manifest against the
  committed one with no amendment marker → gate FAIL.
- The m-40rev-2 residual closes: CI runs the same `abi_gates` pins
  that caught the rdx/rsi swap and the dropped `frame.r15` conjunct.
- Committed-manifest regeneration is this amendment's bookkeeping —
  the §13 row + this file are the markers that make the regen legal
  under the gate's own convention.
- `n-40rev-1` disposition recorded verbatim: the F-40-1-5 → "a 41.x
  corrective row" and F-40-3-1/3 → "the amendment-or-fix lane"
  owners stay directional — Phase 41.5/41.6 will name the numbered
  rows; no action in this corrective.

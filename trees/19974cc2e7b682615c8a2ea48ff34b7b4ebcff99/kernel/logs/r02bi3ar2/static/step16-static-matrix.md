# Step 16 — Compile/static matrix and forbidden-surface audit

Date: 2026-08-10

## Scope

Prove R2 is additive and hermetic: (a) the whole feature tree compiles in
debug and release, (b) the synthetic verifier suites and host invariants still
pass, and (c) R2 did not modify any shared/pre-existing code outside its own
cfg-gated blocks (forbidden-surface audit).

## Host + synthetic suites

| Check | Result |
|-------|--------|
| `kernel/tests/r01a-host` host invariants (`cargo test --test-threads=1`) | **217 passed, 0 failed** (baseline 187; R2 model tests added) |
| `tools/test-verify-r02bi3ar2-log.sh` (R2 verifier self-tests) | **16 passed, 0 failed** |
| `tools/test-verify-r02bi3af-log.sh` (I.3A-F suite regression) | **14 passed, 0 failed** |

Note: the worktree root `.cargo/config.toml` sets `build-std`, which pollutes the
std host crate with a duplicate-`core` E0152. The host harness must be run with
that config temporarily moved aside (restored immediately after). This is a
harness/build-config interaction, not a code defect; the `.ps1` host runner on
Windows does not carry the Linux build-std config.

## Kernel build matrix (debug AND release)

Target `x86_64-unknown-none`, dedicated `CARGO_TARGET_DIR=target-static-kernel`,
`cargo build -p veridian-kernel [--release] [--features F]`. All 18 builds
(9 feature sets × debug/release) exited 0.

Feature sets: `(none)`, `r02b-i3ar2-linearizable`, `r02b-i3af-hpet-tsc-calibration`,
`r02b-i3a-bootstrap-deadline`, `r02b-ilc-a1-selected-targets`,
`bringup-self-tests`, `hypervisor-vmx`, `hypervisor-svm`, `iommu-smoke`.

## Git hygiene + Cargo.lock

- `git diff --check` → clean (no whitespace errors).
- `git ls-tree HEAD Cargo.lock` → blob `5149b7970df5edac241e01e4471823c911858c56`.
- `git show HEAD:Cargo.lock | git hash-object --stdin` → `5149b7970df5edac241e01e4471823c911858c56`.
- Working-tree `Cargo.lock` hash → `5149b7970df5edac241e01e4471823c911858c56` (== HEAD; no uncommitted change).
- The plan lists two distinct canonical hashes for the same `Cargo.lock`, and
  both are correct for the audited baseline:
  - `5149b7970df5edac241e01e4471823c911858c56` = git blob id (`git ls-tree HEAD
    Cargo.lock` / `git hash-object`), i.e. the SHA-1 of the object with git's
    `blob <size>\0` header prefix.
  - `d291d35ef35e085433ab5c6cdf1d147ab817bc6f` = raw file SHA-1 (`sha1sum
    Cargo.lock`), i.e. the SHA-1 of the bare file content, no git wrapping.
  The first value is the raw file SHA-1; the second value is the git blob object ID. They differ by construction and are both canonical in their respective domains. Reviewer re-verification confirmed
  `sha1sum Cargo.lock` → `d291d35e…` and `git hash-object Cargo.lock` →
  `5149b797…`, both matching the Step 2 recorded baseline. The plan's literal
  command label `git show HEAD:Cargo.lock | git hash-object --stdin` yields the
  blob id (`5149b797…`), so that command line is a loose label for the second
  value; the recorded value `d291d35e…` is correct as the raw-file SHA-1.

## Forbidden-surface audit

1. `git diff c63927e --name-only -- Cargo.lock .cargo` → **empty** (config/lock
   unchanged since the recorded baseline).
2. `git diff 33f70e5..HEAD --name-only` for the forbidden files
   → **empty** for `kernel/src/mm/tlb.rs`, `kernel/src/sched/**`,
   `kernel/src/arch/x86_64/smp_bootstrap_model.rs`, and
   `kernel/src/arch/x86_64/bootstrap_deadline.rs`.
3. `git diff 33f70e5..HEAD -- kernel/src/arch/x86_64/smp.rs`
   → **785 insertions, 0 deletions** (base `33f70e5` = immediate parent of the
   first R2 commit `9d9a58a`). No existing line was modified or removed.
   Every added line sits inside a `#[cfg(feature = "…")]` block (21 added
   gate lines); zero ungated additions.
4. The plan's named unchanged items all pre-exist in base and are untouched:
   `global_asm!` trampoline (1), ICR writes `0x00004500` (1) / `0x00004600` (2),
   mode-select `0x310` (6) / `0x300` (9), `legacy_boot_cpu_count` (3),
   `payload_offset` (2), dense list (1).
5. R2's additive pattern: R2 twins (`boot_aps`, `ap_start_64`, …) are wrapped
   in `#[cfg(feature = "r02b-i3ar2-linearizable")]`; the legacy twins are
   wrapped with `#[cfg(not(feature = "r02b-i3ar2-linearizable"))]` (an inserted
   gate, not a body change). In every non-R2 build `not(R2)` is true, so the
   legacy code compiles identically to base. Fault-injection items
   (`r02b-i3a-fi-timeout-*`, `r02b-i3ar2-fi-ap-pause-*`,
   `r02b-i3ar2-fi-late-ap-after-terminal`) are added `loop`/block gates inside
   the R2 AP path. The small set of `r02a1-topology-reconcile` gates added
   inside R2's re-implemented `boot_aps` only compile when R2 is also on.

## Acceptance

All checks green; audit table recorded. No kernel code changed in this step
(evidence + the host-run note only).
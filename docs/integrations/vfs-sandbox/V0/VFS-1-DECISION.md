# VFS-1A Authorization Decision (V0.R4 — RECONFIRMS V0.R3 decision)

## V0.R4 reconfirmation

The FULL PRE-EXISTING WORKSPACE PACKAGE MATRIX passed (all 15 baseline-metadata
members gated baseline vs candidate in fresh detached simulations; candidate-only
compile errors = 0; no package has a worse candidate exit classification;
normalized diagnostics identical — see FULL-WORKSPACE-MATRIX.md and
R4-WORKSPACE-MATRIX-COMPARISON.json). This replaces the R3 veridian-shared-only
probe as the regression gate. Target source-reference provenance verified at
84d3340e (R4-TARGET-SOURCE-REFERENCE-VERIFICATION.md). Candidate B remains
SELECTED. Kernel/transport remains SEPARATELY GATED. Validation Plane B remains
BLOCKED until the D1–D4 re-audit. Because the full matrix passes, **VFS-1A =
AUTHORIZED** (staged same-crate, no-kernel first slice
{error,types,security,ipc}).

## Selected layout: Candidate B (staged same-crate)

The byte-exact live source is ONE crate (the separate protocol/server split is
REJECTED — see CRATE-BOUNDARY-AUDIT.md). Two candidates were fully gated:

- **Candidate A** (monolithic, all 15 src at once): byte-exact, all gates pass
  (fmt/check/test/clippy/metadata/tree exit 0; 1169 + 1 doctest passed). Proven,
  but imports everything in one step.
- **Candidate B** (staged same-crate): SELECTED. Stage 1 imports the 4-file
  first slice with a MODULE-scoped dead_code allowance (326 tests, clippy 0);
  Stage 2 adds the rest to the SAME crate, REMOVES the allowance, server.rs
  consumes the crate-private security items, byte-exactness preserved, 1169 +
  doctest pass. This proves phased continuity with a narrow, self-retiring lint.

Candidate C (semantic split via visibility edits) is NOT authorized.

## Crate identity

- directory: `crates/veridian-vfs-core`
- package name: `veridian-vfs-proto` (byte-exact-mandated by the lib.rs doctest;
  renaming the package broke the doctest — recorded as Candidate A rename
  evidence, exit 101).
- first slice (dependency-closed): {error, types, security, ipc}.

## Gate evidence

```
                          stage1(B)   stage2(B)   monolithic(A)
cargo fmt --check         exit 0      exit 0      exit 0
cargo check               exit 0      exit 0      exit 0
cargo test                326 pass    1169 pass   1169 pass (+1 doctest)
cargo clippy -D warnings  0 warnings  0 warnings  0 warnings
cargo metadata            exit 0      —           exit 0
cargo tree                exit 0      —           exit 0
```

The blanket `#![allow(dead_code)]` used in V0.R2 is REPLACED by a module-scoped
`#[allow(dead_code)] pub mod security;` with an explicit exit (removed in stage
2). This is NOT evidence of a valid cross-crate boundary; it only silences the
"unused" lint while server.rs is temporarily absent from the same crate.

## Target simulation

Adding `crates/veridian-vfs-core` to the target workspace at base `84d3340e` is
additive and non-regressing: +1 member line, +1 zero-dep Cargo.lock stanza,
zero changes to kernel/libveridian/.cargo config, zero pre-existing-package
regressions (veridian-shared identical). See TARGET-SIMULATION.md.

## Decision: VFS-1A = AUTHORIZED (staged same-crate, no-kernel)

Transport/kernel phases remain SEPARATELY GATED. Validation Plane B remains
BLOCKED until the D1–D4 re-audit.

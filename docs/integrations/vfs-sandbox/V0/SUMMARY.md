# VFS Integration V0.R4 Summary (CLOSES V0; supersedes V0.R3)

## V0.R4 outcome

- All 24 previously untracked R3 raw logs restored byte-exact (verified against
  the V0.R3 log bundle AND the 198-row LOG_HASHES) and committed; LOG_HASHES
  regenerated from committed bytes (388 rows, all OK) and EVIDENCE-INDEX rebuilt
  as a file-level index (388 rows, one per non-manifest file under V0/logs).
- FULL PRE-EXISTING PACKAGE MATRIX RESULT (not merely the veridian-shared
  probe): all 15 baseline-metadata workspace members gated baseline vs
  candidate — candidate-only compile errors = 0, no worse exit classification,
  normalized diagnostics identical (FULL-WORKSPACE-MATRIX.md,
  R4-WORKSPACE-MATRIX-COMPARISON.json). Pre-existing failures (init/kernel:
  untracked font8x16.raw; read_elf/veridian-trace: host E0152) equal on both
  trees and fully recorded.
- TARGET SOURCE-REFERENCE PROVENANCE VERIFIED: all 9 paths / 16 symbols
  re-verified at 84d3340e (blob + symbol + visibility), R4-TARGET-SOURCE-REFERENCES.tsv.
- Field-level live/model matrix complete for opcodes 13–18 and exposes the
  D2/D3/D4 gaps explicitly (LIVE-MODEL-FIELD-COMPATIBILITY.tsv).
- Candidate B remains SELECTED (staged same-crate); feasibility package
  rebuilt with canonical/generated classification (all canonical copies
  byte-match freeze c04034e / tree 3a350c5b).
- KERNEL/TRANSPORT SEPARATELY GATED. Validation Plane B BLOCKED until D1–D4
  re-audit. No validation model or root test imported; no V8 component
  imported; hardening untouched.
- Full matrix PASSED ⇒ VFS-1A = AUTHORIZED (no-kernel, staged first slice).

## V0.R3 Outcome

- The byte-exact live source is ONE crate. The separate protocol/server split is
  REJECTED: security.rs defines 4 `pub(crate)` handle-delivery items consumed by
  server.rs at 117 sites; `pub(crate)` cannot cross a crate boundary.
- Canonical crate = `crates/veridian-vfs-core` (directory), package name
  `veridian-vfs-proto` (byte-exact-mandated by the lib.rs doctest).
- Selected layout = Candidate B (staged same-crate). Candidate A (monolithic)
  also fully passes and is kept as the alternative feasibility package.
- Target simulation at base `84d3340e`: additive, non-regressing (+1 member,
  +1 zero-dep lock stanza, no kernel/libveridian/.cargo change, no regressions).
- Matrices regenerated on the 18-opcode live source; handle delivery is
  live-present, not absent. No active row states 12 opcodes.
- VFS-1A = AUTHORIZED (staged first exact slice, no-kernel). Transport/kernel
  phases separately gated. Validation Plane B BLOCKED until D1–D4 re-audit.

## Key facts

| Item | Value |
|---|---|
| source-freeze commit | c04034e238a4b1acb800988eaacff9fd91543059 (parent 8babec) |
| source bundle | ab8838c3… (274,561 B, clone verifies) |
| reconstructed package | f7b2d470… (253,172 B, 23 files byte-exact) |
| canonical crate dir | crates/veridian-vfs-core |
| package name | veridian-vfs-proto (doctest-mandated) |
| first slice | {error, types, security, ipc} (byte-exact, 326 tests) |
| full crate | 1169 tests + 1 doctest |
| opcodes | 18 (Open=1 … AcknowledgeHandleClaim=18) |
| crate-private consumers | 117 server.rs sites over 4 pub(crate) items |
| selected layout | Candidate B (staged same-crate) |
| VFS-1A | AUTHORIZED (no-kernel) |

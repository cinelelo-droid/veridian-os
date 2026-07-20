# VFS Integration V0.R3 Summary (REPLACES V0.R2)

## Outcome

- The byte-exact live source is ONE crate. The separate protocol/server split is
  REJECTED: security.rs defines 4 `pub(crate)` handle-delivery items consumed by
  server.rs at 115 sites; `pub(crate)` cannot cross a crate boundary.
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
| crate-private consumers | 115 server.rs sites over 4 pub(crate) items |
| selected layout | Candidate B (staged same-crate) |
| VFS-1A | AUTHORIZED (no-kernel) |

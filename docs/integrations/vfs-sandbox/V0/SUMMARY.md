# VFS Integration V0.R2 Summary (REPLACES V0.R1)

## Outcome

- Final Stage 7G.R1 Git source is independently reproducible (bundle ab8838c3,
  clone verifies, fsck clean; commit c04034e, parent 8babec).
- base + final patch tree EQUALS the source-freeze tree (3a350c5b).
- Canonical package: original 666cde20 ZIP NOT FOUND; a NEW reconstructed
  package (f7b2d470) was produced from c04034e and verifies (23/23 bytes).
- Obsolete 12-opcode docs removed/labelled historical; final docs state
  18 opcodes + live handle delivery.
- 1169-test inventory is reproducible (STAGE7G-FINAL-TEST-NAMES.tsv).
- First-slice feasibility: EXACT EXTRACTION FEASIBLE (4-file closure
  {error, types, security, ipc} compiles byte-exact; 326 tests pass).
- VFS-1A = AUTHORIZED (no-kernel). Transport/kernel phases separately gated.
- Validation Plane B remains BLOCKED until D1-D4 re-audit.

## Key facts

| Item | Value |
|---|---|
| source-freeze commit | c04034e238a4b1acb800988eaacff9fd91543059 (parent 8babec) |
| source bundle | ab8838c3… (274,561 B, clone verifies) |
| base+patch tree | 3a350c5b == c04034e tree |
| reconstructed package | f7b2d470… (253,172 B, 23 files byte-exact) |
| opcodes | 18 (incl. handle-delivery 13-18) |
| tests | 1169 (326 in first-slice closure) |
| first slice | error/types/security/ipc (byte-exact, compiles, 326 tests) |
| VFS-1A | AUTHORIZED (no-kernel) |

## No-go compliance

No production source copied to target; no Cargo/kernel/libveridian/validation/
V8/hardening change; VFS-1A not started.

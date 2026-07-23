# VFS Integration VFS-1C Summary

## VFS-1C.R1 reconciliation (closes VFS-1C; no functional change)

- Full workspace matrix BOUND to the exact VFS-1C commits: fresh
  authenticated worktrees at baseline `90c3523…` (tree `29683e6c…`, shell
  blob `988a8273…`) and candidate `5077710…` (tree `303147fe…`, shell blob
  `a73792dc…`), both clean, root manifests equal
  (MATRIX-WORKTREE-PROVENANCE.tsv, `v1c-r1-provenance-*`).
- Matrix RERUN on those worktrees with fresh target dirs (`v1c-r1-mx-*`,
  `v1c-r1-meta-*`); per-side JSONs generated with the required schema
  (BASELINE/CANDIDATE-WORKSPACE-MATRIX.json, side/commit/tree/package_count
  15/rows); comparison names 90c3523/5077710: candidate-only compile errors
  0, all classifications equal, all normalized diagnostics identical,
  verdict PASS.
- Normalizer replaced by a reproducible path-independent CLI tool
  (sha256 `32662565…`, TOOLS_HASHES; validates commits vs provenance;
  negative control rejects wrong commits).
- Original matrix explicitly SUPERSEDED (it mislabeled commits as
  f560b7a→3418406 and lacked worktree HEAD authentication) — retained as
  superseded history, not deleted (SUPERSEDED-MATRIX-EVIDENCE.md).
- 1,082-test result and all source identities remain unchanged
  (v1c-cr/v1c-tg gates are the standing gate evidence).
- Functional delta of R1 = 0 (docs/integrations/vfs-sandbox/V1C/** only).
  VFS-1D NOT STARTED.

## Outcome

The canonical Stage 7G.R1 server, client and mock-transport core is
integrated BYTE-EXACT into the staged same-crate VFS
(`crates/veridian-vfs-core`, package `veridian-vfs-proto`).

| item | value |
|---|---|
| baseline HEAD | 90c3523e6da94e0e2c25109ed8790df9540932e7 (exact, clean) |
| VFS-1C-A (functional) | feat(vfs): import canonical VFS server and client core — 4 paths |
| VFS-1C-B (evidence) | docs(vfs): close VFS-1C server-client evidence — docs/integrations/vfs-sandbox/V1C/** |
| new canonical sources | server.rs (c89d35a6, 367 tests), client.rs (adf40f86, 128), mock_transport.rs (77fe99d9, 41) — 536 new tests, 1,082 total |
| generated shell | src/lib.rs sha256 d13d396a…, blob a73792dc…, 228 B, 15 LF — 13 modules public, ZERO allowances |
| allowance retirement | both temporary module-scoped allowances (security, fd_table) removed; server.rs consumes the dormant state (188 crate::security:: refs; full FileDescriptorTable API); strict Clippy passes with no replacement |
| dependency closure | intra-crate only; no external deps; root/crate manifests and root lock byte-identical |
| inprocess_transport | ABSENT (deferred to VFS-1D); no real/kernel transport |
| clean-room gates | fmt/check/test/clippy/metadata/tree all exit 0; **1,082 passed, 0 failed, 0 ignored, 0 doctests** |
| target gates | check/clippy x86_64-unknown-none (-D warnings)/metadata/tree all exit 0; tree = package only |
| package set | 16/16 identical; no manifest/lock delta |
| full matrix (15 non-selected) | PASS — candidate-only compile errors 0; all normalized diagnostics identical (committed normalizer tools/normalize-matrix.py); known failures equal on both trees |
| protected paths | all 0 diff bytes incl. V0/V1A/V1B evidence; V8 untouched |
| evidence closure | logs tracked/indexed/hashed; tools committed and hashed (TOOLS_HASHES.sha256) |

## Boundaries

Transport and kernel-sensitive phases remain SEPARATELY GATED. Validation
Plane B remains BLOCKED until D1–D4 are re-audited. No in-process/real
transport, kernel, validation model, root test, V8 or hardening path
changed. VFS-1D NOT STARTED.

## Artefacts

`veridian-vfs-integration-v1c-functional.patch`,
`veridian-vfs-integration-v1c-evidence.patch`,
`veridian-vfs-integration-v1c-final-cumulative.patch`,
`veridian-vfs-integration-v1c-final-audit.zip`,
`veridian-vfs-integration-v1c-log-bundle.zip`,
`veridian-vfs-v1c-clean-room.zip` (hashes/sizes in the final report).

# VFS Integration VFS-1A Summary

## Outcome

The first authorized production slice of the final Stage 7G.R1 VFS is
integrated BYTE-EXACT into the target repository as Candidate B staged
same-crate (`crates/veridian-vfs-core`, package `veridian-vfs-proto`).

| item | value |
|---|---|
| baseline HEAD | 60e137633c5b1b203d2f6bfb34a2fdfc35d87ac0 (exact, status empty) |
| VFS-1A-A (functional) | feat(vfs): import staged canonical VFS foundation |
| VFS-1A-B (evidence) | docs(vfs): close VFS-1A exact import evidence |
| canonical slice | error.rs/types.rs/security.rs/ipc.rs from freeze c04034e (blobs 761edf69/b230fc12/21345d99/f955166e), mode 100644, byte-identical |
| generated stage-1 | Cargo.toml (sha256 867a36c6…), src/lib.rs (sha256 b529d47b…) — approved feasibility bytes, module-scoped allowance only |
| root Cargo.toml delta | +1 member line only |
| root Cargo.lock delta | +1 zero-dependency veridian-vfs-proto stanza only (churn-free under plain check) |
| clean-room gates | fmt/check/test/clippy/metadata/tree all exit 0; 326 passed, 0 failed, 0 ignored, 0 doctests |
| target gates | check/clippy (x86_64-unknown-none, -D warnings)/metadata/tree all exit 0 |
| package set | 15 baseline / 16 candidate = baseline + veridian-vfs-proto only |
| full workspace matrix | PASS — 15/15 packages, candidate-only compile errors = 0, diagnostics identical |
| known pre-existing failures | init, veridian-kernel (font8x16.raw untracked), read_elf, veridian-trace (host E0152) — equal on both trees, not hidden |
| hardening/kernel/transport/validation/V8 | all untouched (0 diff bytes; TARGET-INVARIANTS) |
| V0 evidence | untouched |
| evidence closure | 216 log files tracked; LOG_HASHES 216 rows all OK; EVIDENCE-INDEX 216 rows (8 columns, no dupes/missing/extra) |

## Boundaries

Transport and kernel-sensitive phases remain SEPARATELY GATED. Validation
Plane B remains BLOCKED until D1–D4 are re-audited. No fd table,
path/mount/namespace state, server, client, transport, kernel IPC adapter,
validation adapter, normalized snapshot, ID mapping, validation model, root
test, or V8 component was imported. VFS-1B NOT STARTED.

## Artefacts

`veridian-vfs-integration-v1a-functional.patch`,
`veridian-vfs-integration-v1a-evidence.patch`,
`veridian-vfs-integration-v1a-final-cumulative.patch`,
`veridian-vfs-integration-v1a-final-audit.zip`,
`veridian-vfs-integration-v1a-log-bundle.zip`,
`veridian-vfs-v1a-clean-room.zip` (see final report for hashes/sizes).

# VFS Integration VFS-1B Summary

## Outcome

The bounded, transport-independent canonical state substrate is integrated
BYTE-EXACT into the staged same-crate VFS (`crates/veridian-vfs-core`,
package `veridian-vfs-proto`).

| item | value |
|---|---|
| baseline HEAD | f560b7acdf6a3417456d6e76ad03be668c26b3b6 (exact, clean) |
| VFS-1B-A (functional) | 34184060afb347f9ffee77ca9bfb4436b1d63dcc (amended once pre-evidence for the user-approved shell correction; parent f560b7a) |
| VFS-1B-B (evidence) | (this commit) docs(vfs): close VFS-1B exact state evidence |
| new canonical sources | fd_table.rs (bf7ecff1, 38 tests), path.rs (fb15a750, 34), memory.rs (9407bdd4, 22), mount.rs (2aea224e, 19), namespace.rs (e9966047, 29), fs_mock.rs (8076882b, 78) — 220 new tests, 546 total |
| generated shell | src/lib.rs sha256 23006a9d… (649 B): module-scoped #[allow(dead_code)] on security AND fd_table; the initially frozen ac8cefc0 bytes failed clippy -D warnings on fd_table dead_code — user-approved extension documented in GENERATED-SHELL-CONTRACT.md; removed in VFS-1C |
| dependency closure | intra-crate only (error/types/security/path/mount + ipc for fs_mock dir-entry ABI); no external deps; root lock/manifest byte-identical |
| clean-room gates | fmt/check/test/clippy/metadata/tree all exit 0; **546 passed, 0 failed, 0 ignored, 0 doctests** |
| target gates | check/clippy x86_64-unknown-none (-D warnings)/metadata/tree all exit 0; tree = package only |
| package set | 16/16 member sets identical; no manifest/lock delta permitted or observed |
| full matrix (15 non-selected) | PASS — candidate-only compile errors 0; exits and normalized diagnostics identical; known failures (init, veridian-kernel, read_elf, veridian-trace) equal on both trees, not hidden |
| protected paths | kernel/libveridian/.cargo/all other crates/tools/tests/scripts/.github/docs-ring0/validation/V0/V1A/hardening/V8 — all 0 diff bytes |
| not imported | server.rs, client.rs, inprocess_transport.rs, mock_transport.rs (all verified absent); no kernel IPC adapter, validation adapter/model, V8 |
| evidence closure | 216 log files tracked; LOG_HASHES 216 rows all OK; EVIDENCE-INDEX 216 rows, 8 columns, no dupes/missing/extra |

## Boundaries

Module-scoped security AND fd_table allowances remain until VFS-1C.
Transport and kernel-sensitive phases remain SEPARATELY GATED. Validation
Plane B remains BLOCKED until D1–D4 are re-audited. VFS-1C NOT STARTED.

## Artefacts

`veridian-vfs-integration-v1b-functional.patch`,
`veridian-vfs-integration-v1b-evidence.patch`,
`veridian-vfs-integration-v1b-final-cumulative.patch`,
`veridian-vfs-integration-v1b-final-audit.zip`,
`veridian-vfs-integration-v1b-log-bundle.zip`,
`veridian-vfs-v1b-clean-room.zip` (hashes/sizes in the final report).

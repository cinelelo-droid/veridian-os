# VFS Integration VFS-1D Summary

## Outcome

The COMPLETE canonical Stage 7G.R1 VFS crate is integrated BYTE-EXACT into
the VeridianOS workspace (`crates/veridian-vfs-core`, package
`veridian-vfs-proto`, boundary one crate): exactly the canonical 17 files
(canonical Cargo.toml, 15 canonical `src/*.rs`, canonical
`examples/sizes.rs`), 17/17 byte-identical to source-freeze `c04034e…`.

| item | value |
|---|---|
| baseline HEAD | f2c7e7b009d6bb0a9089a386dd197b6aa684cec8 (exact, clean) |
| VFS-1D-A (functional) | a7da5b579e62968cfdafbd7d48bc24e7f9c8a210 — feat(vfs): complete canonical VFS crate with in-process transport — exactly 4 paths |
| VFS-1D-B (evidence) | docs(vfs): close VFS-1D canonical crate evidence — docs/integrations/vfs-sandbox/V1D/** (final hash in FINAL-HEAD.txt) |
| canonical files imported | inprocess_transport.rs (4a4cc226, 165,871 B, 4,584 LF, 87 tests); lib.rs canonical full (c9b06a32, 7,199 B, 142 LF, declares inprocess_transport, all re-exports, ZERO allowances, doctest); Cargo.toml canonical (e74f0c2f, 534 B, adds comments + [[example]] sizes); examples/sizes.rs (c58a1c3f, 76 B) |
| canonical crate closure | 17/17 byte-identical to c04034e, modes 100644, missing 0, mismatches 0 (CANONICAL-CRATE-CLOSURE.tsv) |
| test truth | 1,169 unit tests passed + 1 doctest passed, 0 failed, 0 ignored (1,082 + 87 new) |
| example output | `veridian-vfs-proto sizes check (placeholder)` — exact |
| clean-room gates | fmt/check --all-targets/test/clippy --all-targets -D warnings/metadata/tree/run --example sizes — all exit 0 |
| target gates | check/clippy --lib x86_64-unknown-none -D warnings, metadata, tree — all exit 0; dependency tree = package only |
| root manifests | Cargo.toml (142a3e4e…) and Cargo.lock (2f7fd7c1…) byte-identical; nested Cargo.lock/.cargo absent |
| package set | 16/16 identical; no manifest/lock delta; crate deps empty; expected gain recorded: sizes example in selected package target inventory |
| full matrix (15 non-selected) | PASS — candidate-only compile errors 0; all normalized diagnostics identical; known failures (init, veridian-kernel, read_elf, veridian-trace) equal on both trees |
| protected paths | all 0 diff bytes incl. V0/V1A/V1B/V1C evidence, .cargo, kernel/, libveridian/, validation, V8, hardening (TARGET-INVARIANTS.tsv: 30 unchanged, 5 absent, 0 changed) |
| evidence closure | logs tracked/indexed/hashed; tools committed and hashed (TOOLS_HASHES.sha256: normalize-matrix.py, matrix-plan.py, packages-json.py, compare-packages.py) |

## D1 checkpoint decision

The complete canonical Stage 7G.R1 production crate — all 18 live opcodes,
handle-delivery behavior, and the in-process transport — is committed
byte-exact and regression-clean. **D1 may now be re-audited against this
committed checkpoint.** D2, D3 and D4 remain unresolved until their
dedicated re-audits. Plane B is NOT marked passed; the Validation V3
implementation is NOT started. After VFS-1D closure, only the Validation
Plane-B readiness re-audit is authorized (PLANE-B-REAUDIT-HANDOFF.md).

## Boundaries

Real/kernel transport is NOT integrated. Transport and kernel-sensitive
phases remain SEPARATELY GATED. Validation Plane B remains BLOCKED pending
D1–D4 re-audit. No validation model, root test, V8 or hardening path
changed. VFS-1E NOT STARTED.

## Artefacts

`veridian-vfs-integration-v1d-functional.patch`,
`veridian-vfs-integration-v1d-evidence.patch`,
`veridian-vfs-integration-v1d-final-cumulative.patch`,
`veridian-vfs-integration-v1d-final-audit.zip`,
`veridian-vfs-integration-v1d-log-bundle.zip`,
`veridian-vfs-v1d-clean-room.zip` (hashes/sizes in the final report;
delivered to `C:\Users\leo1l\v1d-work\artefacts\`).

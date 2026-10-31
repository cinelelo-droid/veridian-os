# PHASE2-SANDBOX-PROVENANCE — sealed adaptation sources (Path A)

Intake record: `~/.gemini/antigravity/scratch/veridian-os-phase2-verification/intake/PHASE2-SANDBOX-BASELINE.md`
(+ `INTAKE-SEAL.sha256`), dated 2026-08-14, engine Path A (local repos as source).
Full per-file SHA-256 manifests generated 2026-08-15 from the working trees at the exact
sealed HEADs (both repos porcelain-0 at generation time):

| Repo | Branch | HEAD (full) | Manifest | Scope |
|---|---|---|---|---|
| `~/veridian-platform-model-sandbox` | `platform-model-p0p1` | `9ebc6700944e100526195cfb71a94268105a908d` | `kernel/logs/phase2/provenance/pm-scope.sha256` (49 files) | `src/`, `crates/platform-fuzz/fuzz_targets/`, `Cargo.toml`, `Cargo.lock`, `tests/` — everything adapted this phase |
| `~/veridian-device-broker-sandbox` | `master` | `143fb827235bb1b897205ffa5b93385bcb2f25f7` | `kernel/logs/phase2/provenance/db-full.sha256` (279 files) | full tracked tree (small repo) |

In-repo seals re-verified 2026-08-15: PM `EVIDENCE_SEAL.sha256` (8 entries) 0 bad lines;
DB `evidence/DB-FINAL-SEAL.sha256` (275 entries) 0 bad lines.

Reference-only baselines (not adapted this phase; intake PASS): virtio-core
`11b09fe335bf0b47ebd00b7849f95c634feb2f74`, dma-domain `82cea5498371193527c5a23bf9c6393ea20f0b46`,
component-manifest `5d3c1a46e034f3c3dd56b0ce53b228edd023d382`.

Intake test/fuzz results carried forward (sealed, not re-run here): PM 268/268 tests,
4×90 s fuzz 0 crashes; DB 3 passed/1 ignored, 3×90 s fuzz 0 crashes. The DB ignored test
disposition is an S6 gate obligation (C-2).

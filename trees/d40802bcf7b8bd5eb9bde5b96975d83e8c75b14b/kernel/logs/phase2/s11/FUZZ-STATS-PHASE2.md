# FUZZ-STATS-PHASE2 — genuine libfuzzer-sys campaigns (S11, 2026-08-16)

Workspace: kernel/tests/phase2-fuzz (standalone lib #[path]-including the
PRODUCTION platform/broker sources; cargo-fuzz subcrate with libfuzzer-sys
=0.4.13 and arbitrary =1.4.2 pinned — same pins as the sealed Phase 1 fuzz
workspace). Harnesses are retargeted ports of the sealed sandbox fuzz
targets (bodies unchanged; import re-rooting only): pm4_manifest_fuzz ->
platform_manifest_fuzz; db1_broker_provisioning_fuzz ->
broker_provisioning_fuzz; db2_lifecycle_fuzz -> broker_lifecycle_fuzz.
Run from a neutral CWD (build-std config isolation), ASan+SanCov build.

| harness | session | runs | exec/s | corpus | crashes |
|---|---|---|---|---|---|
| platform_manifest_fuzz | 90 s | 13,953,117 | 153,330 | 41 | 0 |
| broker_provisioning_fuzz | 90 s | 833,646 | 9,160 | 87 | 0 |
| broker_provisioning_fuzz | extended (C-4: <1M at 90 s) | 1,000,000 (runs cap hit at ~149 s of the 300 s budget) | 6,711 | 87+ | 0 |
| broker_lifecycle_fuzz | 90 s | 698,850 | 7,679 | 142 | 0 |
| broker_lifecycle_fuzz | extended (C-4) | 1,000,000 (runs cap hit at ~122 s) | 8,196 | 142+ | 0 |

C-4 compliance: every harness >= 1,000,000 recorded runs (manifest: 13.95M;
both broker harnesses: 1M via the runs cap within the 300 s extension
budget, exactly the whichever-first rule). All sessions exit 0; artifact
directories EMPTY (zero crash/timeout/leak files); the only artifact strings
in the logs are the -artifact_prefix launch lines. Raw session logs:
platform_manifest_fuzz-90s.log, broker_*-{90s,extended}.log.

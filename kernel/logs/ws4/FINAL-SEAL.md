# WS4 — Final seal record (Phase 1 integration gate)

Date: 2026-08-11
Branch: `phase1-integration` (worktree `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase1-integration`)

## Hash chain (FULL unabbreviated hashes, per directive Step 5.3)

| Item | Hash |
| --- | --- |
| Integration gate HEAD (C6) | `7a5230747049f353358a3bba05cba24b377db30d` |
| Seal commit (C7) | `<recorded in the closure review request after commit>` |
| Sealed baseline I3B_HEAD | `4d69764b517be78eac1305c93c4fa8737abf8f5a` |
| Sealed R2 evidence baseline | `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f` |
| ws1-font-asset merged commit | `8e96d70965fce7d410e2374197d2fafe3a9fec34` |
| WS2 triage commit | `4012f127f63cf0aad95e8c4c58bcb26426a676de` |
| Regenerated font asset (SHA-256) | `5b28d741221ef28317783e4129834ed0246d0d3a6814128dbf1ee70a232d943f` |
| Generator script (SHA-256) | `af52bd24b47554603c3e59e50838ce81fcea67911dea642fb54c6e7b2ed89673` |
| SeaBIOS revision (vgasrc/vgafonts.c) | `81ec9ec0bcf45df11fb7f98339ec9036b546fca0` |
| Quarantined opaque asset (SHA-256) | `cef4087334a3af69cd8c435d87a08cc565356af1e9bc0318d72739eb3f393e50` |
| Quarantine destination | `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-quarantine/font8x16.raw.cef40873` |
| Canonical environment | `WS4-CANON-1` (`kernel/logs/ws4/CANONICAL-ENV.md`) |
| Matrix result | smp1 3/3 BspOnly; smp2 10/10 Success; smp4 10/10 Success; all exit 124 |

## Integrator chain (commits on `phase1-integration`)

| Commit | Contents |
| --- | --- |
| `11a0d1f594a5d1454a7d063f9ff24145da94aca5` | C0 scaffolding record (I3B renames, PLAN.md, SEALS-PRE) |
| `26df39e9777847e304a3748ee19bd3ea8cd1a281` | C1 merge ws1-font-asset `8e96d70` (two-parent: `11a0d1f` + `8e96d70`) |
| `973f52c…` (see git) | C2 Step 1 verification |
| `3e2877a…` (see git) | C3 canonical environment freeze |
| `94a0936e6ee3e1bd4c91e7be16c9669a68af0677` | C4 smp=1 ×3 |
| `92a3f9e…` (see git) | C5 smp=2 ×10 |
| `7a5230747049f353358a3bba05cba24b377db30d` | C6 smp=4 ×10 (gate HEAD) |
| `…` (C7) | C7 final seal (this record) |

## Gate preconditions (all verified at seal time)

- [x] smp=1 3/3 clean BspOnly; smp=2 10/10 Success (aps=1, mask=0x3); smp=4 10/10 Success (aps=3, mask=0xf).
- [x] All 23 runs: `iter1_exit_status=124`, no forbidden markers, `ws4_env_string` identical (WS4-CANON-1) in all 23 sidecars.
- [x] `refs/seals/r02b-i3b-head` = `4d69764b51…`; `refs/seals/r02b-i3ar2-evidence` = `552c5e7…` (byte-identical since baseline); master still `c63927e9…`; MAIN porcelain count still 22.
- [x] `git status --porcelain` empty on `phase1-integration`.
- [x] `sha256sum kernel/src/font8x16.raw` = `5b28d741221ef28317783e4129834ed0246d0d3a6814128dbf1ee70a232d943f`.
- [x] Generate-gen verify: `tools/gen-font8x16.py --verify` OK (byte-identity of committed asset).

## Closure request

**PHASE 1 CLOSURE REVIEW requested.** Awaiting the reviewer agent (ultrathink) approval (`.claude/APPROVED`) before any Phase 1 closure claim. No claim of Phase 1 closure is made by this document.
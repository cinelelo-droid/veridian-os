# WS4 — Boot matrix results (Phase 1 integration gate)

Date: 2026-08-11
Branch: `phase1-integration`
Gate HEAD (C6): `7a5230747049f353358a3bba05cba24b377db30d`
Feature profile: `r02b-i3ar2-linearizable` (modern: R2 + I.3B enabled)
Environment: WS4-CANON-1 (see `CANONICAL-ENV.md`); per-run env string recorded in every sidecar.
Runner: `tools/run-r02bi3ar2-kvm.sh` (`-accel kvm -cpu host,migratable=off -machine q35 -m 256M -smp N -serial stdio -no-reboot -no-shutdown`, OVMF 4M pflash, `timeout --foreground 90s`).
Verifier: `tools/verify-r02bi3ar2-log.sh --mode Success` (whole-token anchored final mask, per-AP ordered quadruple won→commit→mask→honored, exact AP count, calibrated source, HPET restore before first INIT, per-AP epoch, forbids panic markers).
Exit 124 = EXPECTED idle-boot terminal of a booted monolithic kernel (NOT a failure).

## Per-run table

| run_id | smp | exit | wall_ms | log_sha256[16] | verifier | env | verdict |
| --- | --- | --- | --- | --- | --- | --- | --- |
| smp1-run01 | smp1 | 124 | 157685 | 354aca6d6a98e2fd | BspOnly | MATCH | PASS |
| smp1-run02 | smp1 | 124 | 90269 | 55576c3b5e19e071 | BspOnly | MATCH | PASS |
| smp1-run03 | smp1 | 124 | 90273 | 02fc395d71b6c2cf | BspOnly | MATCH | PASS |
| smp2-run01 | smp2 | 124 | 163303 | 275d5c4afc01040f | PASS | MATCH | PASS |
| smp2-run02 | smp2 | 124 | 90251 | a0ccd523773ab87c | PASS | MATCH | PASS |
| smp2-run03 | smp2 | 124 | 90252 | f9a6f5345dc8c088 | PASS | MATCH | PASS |
| smp2-run04 | smp2 | 124 | 90253 | fb70385f03b646c5 | PASS | MATCH | PASS |
| smp2-run05 | smp2 | 124 | 90243 | 1b39e50d046884e7 | PASS | MATCH | PASS |
| smp2-run06 | smp2 | 124 | 90277 | f6d56ea2382eb45a | PASS | MATCH | PASS |
| smp2-run07 | smp2 | 124 | 90256 | 4460766261886b06 | PASS | MATCH | PASS |
| smp2-run08 | smp2 | 124 | 90262 | 679d50b90bfc1d74 | PASS | MATCH | PASS |
| smp2-run09 | smp2 | 124 | 90272 | 38e651c658196b82 | PASS | MATCH | PASS |
| smp2-run10 | smp2 | 124 | 90259 | b92370e83c1d0478 | PASS | MATCH | PASS |
| smp4-run01 | smp4 | 124 | 162698 | a8c3e9ceb0f0cabb | PASS | MATCH | PASS |
| smp4-run02 | smp4 | 124 | 90283 | e561d5bfa54ca932 | PASS | MATCH | PASS |
| smp4-run03 | smp4 | 124 | 90270 | 56bd4f03812ef3e9 | PASS | MATCH | PASS |
| smp4-run04 | smp4 | 124 | 90289 | e68c552d89097a44 | PASS | MATCH | PASS |
| smp4-run05 | smp4 | 124 | 90270 | 34161969c5442650 | PASS | MATCH | PASS |
| smp4-run06 | smp4 | 124 | 90267 | 787bf0e5779dab04 | PASS | MATCH | PASS |
| smp4-run07 | smp4 | 124 | 90269 | 14405131bb176f48 | PASS | MATCH | PASS |
| smp4-run08 | smp4 | 124 | 90285 | 151f56eb91b2c43f | PASS | MATCH | PASS |
| smp4-run09 | smp4 | 124 | 90263 | a1b7ae9677cab722 | PASS | MATCH | PASS |
| smp4-run10 | smp4 | 124 | 90286 | b8f27ba7279f52b5 | PASS | MATCH | PASS |

Full 256-bit log SHA-256 values are in each run's `*.cmd.txt` sidecar (`iter1_log_sha256`) and in `MANIFEST.sha256`.

## Cell summaries

| Cell | Runs | Verifier / classification | Result |
| --- | --- | --- | --- |
| smp=1 | 3 (sanity) | External BspOnly (`[R02BI3AF0] BSP-only before INIT`, zero AP/terminal/panic markers) | **3/3 clean** |
| smp=2 | 10 | `--mode Success --expect-aps 1 --expect-mask 0x3` | **10/10 PASS** |
| smp=4 | 10 | `--mode Success --expect-aps 3 --expect-mask 0xf` | **10/10 PASS** |

**Total: 23/23 clean.** All 23 runs: exit 124; `ws4_env_string` = WS4-CANON-1 (identical in all sidecars); no `PerCpuInitialized` timeout; no `bootstrap timeout classified` / `Timeout booting AP` / `slot quarantined` / `WrongState` / panic markers in any log.

## Verifier invocations

- smp=2: `bash tools/verify-r02bi3ar2-log.sh --log <runNN.log> --mode Success --expect-aps 1 --expect-mask 0x3` → `PASS: R2 Success aps=1 mask=0x3` (10/10)
- smp=4: `bash tools/verify-r02bi3ar2-log.sh --log <runNN.log> --mode Success --expect-aps 3 --expect-mask 0xf` → `PASS: R2 Success aps=3 mask=0xf` (10/10)
- smp=1: external classification (BspOnly) per `matrix/smp1/*.classify.txt` (3/3)

## Step 4 (WS5) disposition

**Not triggered.** No modern-profile run failed at `PerCpuInitialized`; the race contingency did not fire. No `P1-DEADLINE-RACE` reclassification was needed; REVIEW.md §6 D4 remains as recorded at the sealed baseline.
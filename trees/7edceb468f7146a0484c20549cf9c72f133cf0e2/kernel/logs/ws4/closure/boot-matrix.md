# boot-matrix.md — Phase 1 closure bundle, directive B

Generated deterministically by `tools/closure_boot_matrix.sh`. Every
marker is a whole-token, end-anchored match against the sealed serial
logs under `kernel/logs/ws4/matrix/`. Exit-124 semantics: PLAN.md:242
(`timeout --foreground 90s`; exit 124 = EXPECTED idle-boot terminal of
a booted monolithic kernel, NOT a failure).

| cell | run | files | marker(s) | sidecar | verifier artifact | verdict |
| --- | --- | --- | --- | --- | --- | --- |
| smp1 | run01 | log+cmd+runner | BspOnly x2; BSP-only x1; frozen+BspOnly x1 | exit124;env | classify=BspOnly x1 | PASS |
| smp1 | run02 | log+cmd+runner | BspOnly x2; BSP-only x1; frozen+BspOnly x1 | exit124;env | classify=BspOnly x1 | PASS |
| smp1 | run03 | log+cmd+runner | BspOnly x2; BSP-only x1; frozen+BspOnly x1 | exit124;env | classify=BspOnly x1 | PASS |
| smp2 | run01 | log+cmd+runner | final mask=0x3 aps=1 x1; commit x1; honored x1 | exit124;env | verify=PASS x1 | PASS |
| smp2 | run02 | log+cmd+runner | final mask=0x3 aps=1 x1; commit x1; honored x1 | exit124;env | verify=PASS x1 | PASS |
| smp2 | run03 | log+cmd+runner | final mask=0x3 aps=1 x1; commit x1; honored x1 | exit124;env | verify=PASS x1 | PASS |
| smp2 | run04 | log+cmd+runner | final mask=0x3 aps=1 x1; commit x1; honored x1 | exit124;env | verify=PASS x1 | PASS |
| smp2 | run05 | log+cmd+runner | final mask=0x3 aps=1 x1; commit x1; honored x1 | exit124;env | verify=PASS x1 | PASS |
| smp2 | run06 | log+cmd+runner | final mask=0x3 aps=1 x1; commit x1; honored x1 | exit124;env | verify=PASS x1 | PASS |
| smp2 | run07 | log+cmd+runner | final mask=0x3 aps=1 x1; commit x1; honored x1 | exit124;env | verify=PASS x1 | PASS |
| smp2 | run08 | log+cmd+runner | final mask=0x3 aps=1 x1; commit x1; honored x1 | exit124;env | verify=PASS x1 | PASS |
| smp2 | run09 | log+cmd+runner | final mask=0x3 aps=1 x1; commit x1; honored x1 | exit124;env | verify=PASS x1 | PASS |
| smp2 | run10 | log+cmd+runner | final mask=0x3 aps=1 x1; commit x1; honored x1 | exit124;env | verify=PASS x1 | PASS |
| smp4 | run01 | log+cmd+runner | final mask=0xf aps=3 x1; commit x3; honored x3 | exit124;env | verify=PASS x1 | PASS |
| smp4 | run02 | log+cmd+runner | final mask=0xf aps=3 x1; commit x3; honored x3 | exit124;env | verify=PASS x1 | PASS |
| smp4 | run03 | log+cmd+runner | final mask=0xf aps=3 x1; commit x3; honored x3 | exit124;env | verify=PASS x1 | PASS |
| smp4 | run04 | log+cmd+runner | final mask=0xf aps=3 x1; commit x3; honored x3 | exit124;env | verify=PASS x1 | PASS |
| smp4 | run05 | log+cmd+runner | final mask=0xf aps=3 x1; commit x3; honored x3 | exit124;env | verify=PASS x1 | PASS |
| smp4 | run06 | log+cmd+runner | final mask=0xf aps=3 x1; commit x3; honored x3 | exit124;env | verify=PASS x1 | PASS |
| smp4 | run07 | log+cmd+runner | final mask=0xf aps=3 x1; commit x3; honored x3 | exit124;env | verify=PASS x1 | PASS |
| smp4 | run08 | log+cmd+runner | final mask=0xf aps=3 x1; commit x3; honored x3 | exit124;env | verify=PASS x1 | PASS |
| smp4 | run09 | log+cmd+runner | final mask=0xf aps=3 x1; commit x3; honored x3 | exit124;env | verify=PASS x1 | PASS |
| smp4 | run10 | log+cmd+runner | final mask=0xf aps=3 x1; commit x3; honored x3 | exit124;env | verify=PASS x1 | PASS |

## Summary

| cell | runs | marker semantics | result |
| --- | --- | --- | --- |
| smp=1 | 3 | BspOnly, mask=0x1, aps=0 | **3/3** |
| smp=2 | 10 | Success, aps=1, mask=0x3 | **10/10** |
| smp=4 | 10 | Success, aps=3, mask=0xf | **10/10** |

**Total: 23/23** — bundle verdict for directive B: **PASS**

## Raw marker lines (verbatim, one run per config)

### smp=1 run01 (BspOnly, mask=0x1, aps=0)
```
[R02BI3AF0] BSP-only before INIT
[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets
[R02BI1] topology frozen logical_id=0 apic_id=0 selected_mask=0x1 topology_epoch=1 compatibility=BspOnly
[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets
```
### smp=2 run01 (Success, aps=1, mask=0x3)
```
[R02BI3AR2] Online commit completed clock=invariant-tsc logical_id=1 apic_id=1 attempt_epoch=1
[R02BI3AR2] AP deadline honored clock=invariant-tsc logical_id=1 apic_id=1 attempt_epoch=1 target=OnlineAuthorized
[R02BI3AR2] final online mask mask=0x3 expected_aps=1
```
### smp=4 run01 (Success, aps=3, mask=0xf)
```
[R02BI3AR2] Online commit completed clock=invariant-tsc logical_id=1 apic_id=1 attempt_epoch=1
[R02BI3AR2] AP deadline honored clock=invariant-tsc logical_id=1 apic_id=1 attempt_epoch=1 target=OnlineAuthorized
[R02BI3AR2] Online commit completed clock=invariant-tsc logical_id=2 apic_id=2 attempt_epoch=2
```

## Idemprofile vs sealed production sidecar (directive D2)

Sealed production sidecar: `kernel/logs/r02bi3ar2/production/r01e-base-boot/logs/r02bi3ar2-smp4.cmd.txt`.
Raw comparison in `idemprofile.out`.

- **Envelope fields identical:** `timeout_s=90`, `iter1_exit_status=124`,
  `exit_status=124`, `timeout_status=timed_out`, `backend=WSL2-KVM`;
  env layout `accel kvm`, `cpu=host,migratable=off`, `machine q35`, OVMF 4M
  (production) and `accel=kvm`, `cpu=host,migratable=off`, `machine=q35`,
  `ovmf=4M` (WS4-CANON-1) — same envelope, field-token spelling differs.
- **Documented feature delta:** production `features=r01e-tcb-pf-diagnostic`
  (R2-era base boot) vs WS4 `r02b-i3ar2-linearizable` (modern R2 + I.3B).
  Idemprofile is the **environment envelope**; feature-profile identity rests
  on the frozen `kernel/logs/ws4/CANONICAL-ENV.md` (WS4-CANON-1), not on
  equality to the archival production sidecar.
- **Exit-124 semantics:** PLAN.md:242 — `timeout --foreground 90s`; exit 124
  = EXPECTED idle-boot terminal of a booted monolithic kernel (NOT a failure).
  The runner (`tools/run-r02bi3ar2-kvm.sh`, line ~283) applies the same wrapper;
  sidecars record it via `iter1_timeout_status=timed_out` on all 23 runs.

# Lane 9 wave47 — anchored positive-evidence sweep (final)

Scope: `tools/verify-*.sh` + `tools/*matrix*.sh`. Rule: positive
evidence anchors at line start (mid-line tokens only on an anchored
marker line); forbidden/unexpected checks stay substring (fail-closed).
One echoed/quoted line containing every marker must not pass.

## Verdicts

| Script | Verdict |
|---|---|
| verify-r02bi3af-log.sh | already anchored (wave47 task 9); `has()` forbidden-only |
| verify-r02bi3af0e-log.sh | already anchored; `has()` forbidden-only |
| verify-r02bi3af0w-log.sh | already anchored; `has()` forbidden-only |
| verify-r02bi3ar2-production.sh | already anchored; `has()` forbidden-only |
| verify-r02b-ilc-log.sh | FIXED: `contains()` positive evidence + substring counts; forged echo line passed Success rc=0 before, refused after. mask=/target_count= now whole tokens on the anchored snapshot line |
| verify-r02bi3a-log.sh | FIXED: `contains()` required markers + substring AP-ack count; forged echo line passed Success rc=0 before, refused after. KERNEL PANIC positive anchored to the real boxed banner prefix |
| verify-r02bi3ar2-log.sh | FIXED: unanchored quadruple awk, calibration/PostInit/PreInit/Production `has()` positives; forged single line passed Success rc=0 before, refused after |
| closure_boot_matrix.sh | clean: whole-token/end-anchored counts, anchored sidecars |
| phase4_matrix.sh | FIXED: 7 substring PHASE4 markers -> anchored `verify_log()` |
| phase5_matrix_recon.sh | FIXED: substring MARKERS loop -> anchored `verify_log()` |
| phase5_ws4_canon1_matrix.sh | FIXED: 5 substring markers -> anchored (final-mask whole-token) |
| phase5_vfs_ws4_canon1_matrix.sh | FIXED: same as above |
| s10_matrix.sh | FIXED: 3 substring log markers -> anchored `verify_log_markers()` with real `[PHASE2]`/`[PMM]` prefixes; sidecars already anchored |
| test_s10_matrix.sh | fixture harness (checks RESULT.txt), not evidence; stub log lines updated to real anchored marker format |

## Evidence

- `tools/test-verify-anchored-markers.sh`: 34/34 ok (11 prior + 23 new:
  ilc/i3a/ar2 forged-refused + anchored-pass, ar2 reject, phase4/phase5
  recon/ws4 x2/s10 matrix verify functions forged-refused +
  anchored-pass, s10 markers on real smp1 log).
- Real logs still pass: ar2 Success smp2 (aps=1 mask=0x3) and smp4
  (aps=3 mask=0xf) rc=0; af Success real smp1 rc=0 (fixture).
- i3a verifier on phase2/final AR2-profile logs fails identically
  before/after (markers absent in that profile) — not a regression.
- `tools/test_s10_matrix.sh`: 29 passed / 0 failed.
- `python3 tools/test_serial_log_markers.py`: Ran 76 tests, OK.

Status: TESTED only, nothing BOOTED.

## Sweep 2 (remaining tools/*.py + tools/*.sh log/marker judges)

| File | Verdict |
|---|---|
| `serial_log_markers.py` | Clean — LF-only split, `pat.match` anchored |
| `build_d1_disk.py`, `gen-font8x16.py`, `generate_dummy.py` | Not evidence judges |
| `validate_phase1.sh`, `validate_phase2.sh` | Clean — `line_exact`/`line_pref` anchored; doc-count substrings are pinned-artifact text, not log evidence |
| `validate_phase3.sh` | **Fixed** — `has_marker` substring → line-start anchor; `te_enabled_units=1` now requires anchored `[IOMMU]` line |
| `validate_phase4.sh`, `validate_phase5_recon.sh` | **Fixed** — `has_marker` anchored; `[PHASE4]` absence check stays substring (`has_substr`, fail-closed) |
| `validate_phase5_vfs.sh`, `validate_phase5_guest_control.sh` | Residual, documented — substring checks over pinned doc/test-count artifacts (not serial log markers); anchoring would break legitimate mid-line doc text. Not boot evidence. |
| `validate_phase6.sh` | **Fixed** — `test result: ok` and `[CM]/[RT]/[PS]` sidecar markers anchored to line start; `FAILED` stays substring fail-closed |
| `run-qemu-linux-kvm.sh` | **Fixed** — CPUID probe np/nrips now require anchored `[SVM]` line |
| `phase2_boot_run.sh`, `closure_boot_matrix.sh`, `first_boot_harness.sh`, `check-all.sh` | Clean — anchored greps / delegates to anchored parsers |
| `audit_iommu_cfg_split.sh`, `check-abi-freeze.sh`, `check-cspace-slots.sh`, `check-inv-sym-parity.sh` | Source/nm judges, not log evidence; splitlines over repo source only |
| `fuzz-*.sh`, `phase5_vfs_fuzz.sh`, `phase5_vfs_capability_negative_tests.sh`, `run-*.sh` (host probes) | No positive log-marker judging; cpuinfo/tar greps are host capability probes |
| `boot_backend.sh`, `build-esp.sh`, `build-image.sh`, `run-r01a-host.sh` | Not evidence judges |

Fixture: `tools/test-verify-anchored-markers.sh` 48/48 ok (34 prior + 14 new; corrected wave47 task 13 — earlier 49 was an arithmetic miscount, measured ok-lines = 48);
real phase3 AMD and phase4 G3 logs still pass anchored markers;
`test_serial_log_markers.py` 76 tests OK. TESTED only, nothing BOOTED.

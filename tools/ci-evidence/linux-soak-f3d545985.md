# Lane A5 — soak v2 on integration/native-alpha f3d545985 (round 5)
Host: 2 vCPU aarch64 sandbox, QEMU TCG (no KVM), release builds, CARGO_BUILD_JOBS=1, runs strictly sequential (1 own QEMU at a time).
Concurrent host load from lanes B5/C5 (host tests): loadavg 5.5–8.5 throughout. Runner: /workspace/work/laneA5/soak.sh, logs /workspace/work/laneA5/runs/.
Window 02:35–02:59 UTC.

## Gate verdicts: 16/16 PASS
| run | verdict | markers | shell | boot | wall | registry->llm gap (s) | load@end | in-guest FAIL lines (not gated) |
|---|---|---|---|---|---|---|---|---|
| d1-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 69.1s | 244s | 16.4 | 7.63 | - |
| d2-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 58.9s | 59s | 7.1 | 8.48 | [llm_agent] SMP INT4 validation FAILED |
| d3-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 64.4s | 65s | 10.9 | 8.31 | - |
| d4-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 59.6s | 61s | 2.4 | 8.36 | [registry] Received IPC! op=[L07] FAIL: unrelated lookup aft; [llm_agent] SMP INT4 validation FAILED |
| d5-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 64.8s | 65s | 14.8 | 8.45 | [llm_agent] SMP INT4 validation FAILED |
| d6-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 72.1s | 73s | 16.9 | 8.43 | - |
| d7-max-smp2 | PASS rc=0 | 13/13 | 6/6 | 214.3s | 216s | 167.0 | 7.25 | [REG] reply-failure tolerated: FAIL |
| d8-max-smp2 | PASS rc=0 | 13/13 | 6/6 | 231.0s | 232s | 184.5 | 7.98 | [REG] reply-failure tolerated: FAIL; [llm_agent] SMP INT4 validation FAILED |
| d9-max-smp1 | PASS rc=0 | 13/13 | 6/6 | 52.8s | 54s | 7.6 | 6.90 | - |
| q1-qemu64-smp4 | PASS rc=0 | 13/13 | 6/6 | 90.8s | 91s | 40.0 | 7.27 | [REG] reply-failure tolerated: FAIL |
| q2-qemu64-smp4 | PASS rc=0 | 13/13 | 6/6 | 65.5s | 67s | 12.0 | 8.00 | - |
| n1-virtio-net | PASS rc=0 | 21/21 | n/a | 21.4s | 81s | - | 6.96 | - |
| n2-virtio-net | PASS rc=0 | 21/21 | n/a | 19.9s | 21s | - | 6.76 | - |
| s1-storage-d2 | PASS rc=0 | 42/42 | n/a | 21.4s | 56s | - | 6.26 | [registry] Received IPC! op=[PHASE4] capability handoff FAIL; [PHASE4] capability handoff FAIL reason=broker handoff rejec; [registry] Received IPC! op=[PHASE4] capability handoff FAIL; [registry] Returning error status! Words: [PHASE4] capabilit |
| s2-storage-d2 | PASS rc=0 | 42/42 | n/a | 22.4s | 23s | - | 5.71 | [registry] Returning error status! Words: [PHASE4] capabilit; [PHASE4] capability handoff FAIL reason=broker handoff rejec; [PHASE4] capability handoff FAIL reason=broker handoff rejec; [PHASE4] capability handoff FAIL reason=broker handoff rejec |
| s3-storage | PASS rc=0 | 16/16 | n/a | 11.1s | 12s | - | 5.45 | - |

(gap = marker 10 "spawning registry.elf" -> marker 11 "spawning llm_agent.elf"; d1/n1/s1 wall includes incremental build.)

## Not gated but failing in-guest (RCA below)
- RCA pending.

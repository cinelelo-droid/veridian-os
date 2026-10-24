# Lane A5 — soak v2 on integration/native-alpha f3d545985 (round 5)
Host: 2 vCPU aarch64 sandbox, QEMU TCG (no KVM), release builds, CARGO_BUILD_JOBS=1, strictly sequential (one own QEMU at a time).
Concurrent host load from lanes B5/C5 (host tests, their own QEMU): loadavg 3.4–8.5. Logs: /workspace/work/laneA5/runs/ (soak.sh, diag.sh, verify.sh, analyze.py).
Branch hark/gate-soak-2 (not pushed). Columns from serial: gap = marker 10 (spawning registry.elf) -> marker 11 (spawning llm_agent.elf);
INT4 = '[llm_agent] SMP INT4 validation'; REG = '[REG] reply-failure tolerated'; L07 = '[L07] lifecycle PASS' / '[L07] ... FAIL'.
None of these in-guest verdicts are gate markers — the gate passed every run regardless.

## 1. Soak on f3d545985 (unfixed), 02:35–02:59 UTC — gate 16/16 PASS
| run | verdict | markers | shell | boot | wall | reg->llm gap s | load@end | workers online | INT4 | REG fixture | L07 | in-guest FAIL |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| d1-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 69.1s | 244s | 16.4 | 7.63 | 3 | OK | PASS | PASS | - |
| d2-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 58.9s | 59s | 7.1 | 8.48 | 2 | FAILED | PASS | PASS | [llm_agent] SMP INT4 validation FAILED |
| d3-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 64.4s | 65s | 10.9 | 8.31 | 3 | OK | PASS | PASS | - |
| d4-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 59.6s | 61s | 2.4 | 8.36 | 1 | FAILED | PASS | FAIL | [llm_agent] SMP INT4 validation FAILED; [registry] Received IPC! op=[L07] FAIL: unrelated  |
| d5-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 64.8s | 65s | 14.8 | 8.45 | 1 | FAILED | PASS | PASS | [llm_agent] SMP INT4 validation FAILED |
| d6-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 72.1s | 73s | 16.9 | 8.43 | 3 | OK | PASS | PASS | - |
| d7-max-smp2 | PASS rc=0 | 13/13 | 6/6 | 214.3s | 216s | 167.0 | 7.25 | 3 | OK | FAIL | PASS | [REG] reply-failure tolerated: FAIL |
| d8-max-smp2 | PASS rc=0 | 13/13 | 6/6 | 231.0s | 232s | 184.5 | 7.98 | 2 | FAILED | FAIL | PASS | [REG] reply-failure tolerated: FAIL; [llm_agent] SMP INT4 validation FAILED |
| d9-max-smp1 | PASS rc=0 | 13/13 | 6/6 | 52.8s | 54s | 7.6 | 6.90 | 3 | OK | PASS | PASS | - |
| q1-qemu64-smp4 | PASS rc=0 | 13/13 | 6/6 | 90.8s | 91s | 40.0 | 7.27 | 3 | OK | FAIL | PASS | [REG] reply-failure tolerated: FAIL |
| q2-qemu64-smp4 | PASS rc=0 | 13/13 | 6/6 | 65.5s | 67s | 12.0 | 8.00 | 3 | OK | PASS | PASS | - |
| n1-virtio-net | PASS rc=0 | 21/21 | n/a | 21.4s | 81s | - | 6.96 | - | - | - | - | - |
| n2-virtio-net | PASS rc=0 | 21/21 | n/a | 19.9s | 21s | - | 6.76 | - | - | - | - | - |
| s1-storage-d2 | PASS rc=0 | 42/42 | n/a | 21.4s | 56s | - | 6.26 | 3 | OK | PASS | PASS | - |
| s2-storage-d2 | PASS rc=0 | 42/42 | n/a | 22.4s | 23s | - | 5.71 | 3 | OK | PASS | PASS | - |
| s3-storage | PASS rc=0 | 16/16 | n/a | 11.1s | 12s | - | 5.45 | - | - | PASS | PASS | - |

d1/n1/s1 wall includes the (incremental) build. storage-d2 '[PHASE4] capability handoff FAIL reason=broker handoff rejected capability bind'
(excluded above) is expected: that profile has no virtio-net device, the claimer's bind is refused and init logs
'[INIT] agent virtio_net_claimer skipped: virtio broker bind unavailable'.

## 2. RCAs (in-guest failures the gate does not see)
### R1 — llm_agent abandoned SMP worker writes out of bounds (4/11 default boots; SMP INT4 FAILED + '[llm_agent] PANIC!')
- Evidence (d2/d4/d5/d8): '[llm_agent] worker did not reach wait loop' -> 'SMP workers online: 1|2', then one EXTRA '[llm_worker] job'/'done'
  per job, smp_int4 checksum_x1000 = 512000 + 32000 x (3 - online) (544000 / 576000), 'SMP INT4 validation FAILED', '[llm_agent] PANIC!'.
- Cause: llm_agent/src/main.rs init_smp_workers (~l.305-318) gives up on a worker after 1024 yields but never stops it; the worker
  still gets past its start wait (spurious SYS_WAIT return — the generic libveridian::syscall wrapper passes a stale R15 = bounded
  deadline, kernel/src/syscall/mod.rs SYS_WAIT arm ~l.2646; lane B5 903454798 zeroes R15) and runs every job with
  worker_idx >= JOB_ACTIVE_WORKERS: row_range(m, idx+1, active+1) (main.rs ~l.370) lies past A/C, so the f32 job writes past
  smp_f32_result into smp_int4_result and INT4 past its own buffer (heap corruption -> panic).
- Fix f644e47fa: worker skips a job when worker_idx >= JOB_ACTIVE_WORKERS. Verified x2-fix-max-smp2: online=1 + 'did not reach'
  reproduced, 2 jobs (no extra), INT4 OK, no panic; v01..v11: INT4 OK 10/10.
- Not fixed (judgment): the 1024-yield readiness poll is too short under loaded TCG (workers online <3 in 5/14 boots) — SMP coverage loss only.
### R2 — REG reply-failure fixture: smp2 boot stalls ~170 s + FAIL (smp2 2/2, qemu64 smp4 1/2)
- Evidence: '[reg-doomed] call returned before the deadline' then serial frozen: x1 line sampler shows line 154 from t=16 s to t=178 s,
  then '[REG] reply-failure tolerated: FAIL'. d7/d8 gap 167/185 s vs <=40 s elsewhere.
- Cause: init/src/main.rs ~l.3280 spins on REG_DOOMED_TIMED_OUT only (2M yields). The fixture starves the registry by priority, a
  UP-only premise; on SMP the server answers on its own CPU, the CALL returns early and TIMED_OUT never latches.
  Also the single tcb_delete can be refused ('SYS_TCB_DELETE: thread owns a core switch slot', d2/d4).
- Fix b015a6599: REG_DOOMED_SETTLED latched on either outcome, spin polls it; early return -> SKIP (precondition not met) instead of
  FAIL, PASS still keys on TIMED_OUT; bounded tcb_delete retry. Same shape as the (uncompiled, lane06) pin
  kernel/tests/r01a-host/src/lane06_sched_flood.rs::doomed_fixture_settles_on_either_outcome (python replica passes).
  Verified: smp2 boot 40.4/41.1 s (was 214/231 s), REG SKIP on smp2, PASS elsewhere, 0 REG FAIL in 11 boots.
### R3 — L07 lifecycle fixture flakes on 1 s IPC deadlines (open; stopped per loop rule)
- d4: '[L07] FAIL: unrelated lookup after kill returned non-1'; v01: '[L07] live call FAILED (ret=SYS_ERR_IPC_TIMEOUT)';
  v08: '[L07] FAIL: respawned service did not answer'. Each time the registry/service serves the request right after and logs
  'SYS_REPLY_RECV: reply target 4 not waiting for server' (init, tid 4, already left reply-wait on its 1 s deadline); v08 shows 4
  consecutive lookups each answered only after init's deadline. SMP only (smp1 clean).
- fdbdde946 retries the idempotent post-kill lookup (step a) up to 8x on SYS_ERR_IPC_TIMEOUT and prints the status on FAIL.
  The other steps (live call, respawn call — init/src/main.rs l07_call_deadline ~l.4541) are not idempotent-safe to retry blindly;
  left for the owner. Open question: whether a remote wake of the server is delayed until the caller's deadline (scheduler
  unblock_thread_at_generation sends a preemption IPI, kernel/src/sched/scheduler.rs ~l.2957) or it is pure host-load starvation
  of TCG vCPU threads. Suggested next step: lane06-hb / stallwatch build measuring wake->run latency of the registry on SMP.

## 3. Verification on fdbdde946 (all fixes), 03:19–03:29 UTC — gate 12/12 PASS
| run | verdict | markers | shell | boot | wall | reg->llm gap s | load@end | workers online | INT4 | REG fixture | L07 | in-guest FAIL |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| v01-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 48.5s | 56s | 4.2 | 4.52 | 3 | OK | SKIP | - | [L07] live call FAILED (ret=18446744073709551614)  |
| v02-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 62.8s | 63s | 22.3 | 5.14 | 3 | OK | PASS | PASS | - |
| v03-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 57.3s | 57s | 11.7 | 5.44 | 3 | OK | PASS | PASS | - |
| v04-max-smp4 | PASS rc=0 | 13/13 | 6/6 | 57.1s | 58s | 9.9 | 5.91 | 3 | OK | PASS | PASS | - |
| v05-max-smp2 | PASS rc=0 | 13/13 | 6/6 | 41.1s | 41s | 4.3 | 5.12 | 3 | OK | SKIP | PASS | - |
| v06-max-smp2 | PASS rc=0 | 13/13 | 6/6 | 40.4s | 41s | 2.3 | 4.05 | 3 | OK | SKIP | PASS | - |
| v07-max-smp1 | PASS rc=0 | 13/13 | 6/6 | 49.1s | 49s | 10.7 | 3.44 | 3 | OK | PASS | PASS | - |
| v08-qemu64-smp4 | PASS rc=0 | 13/13 | 6/6 | 71.7s | 72s | 25.9 | 4.17 | 3 | OK | PASS | FAIL | [L07] FAIL: respawned service did not answer |
| v09-qemu64-smp4 | PASS rc=0 | 13/13 | 6/6 | 78.5s | 79s | 32.3 | 4.86 | 3 | OK | PASS | PASS | - |
| v10-virtio-net | PASS rc=0 | 21/21 | n/a | 15.6s | 21s | - | 4.18 | - | - | - | - | - |
| v11-storage-d2 | PASS rc=0 | 42/42 | n/a | 20.1s | 26s | - | 3.65 | 3 | OK | PASS | PASS | - |
| v12-storage | PASS rc=0 | 16/16 | n/a | 20.1s | 21s | - | 3.36 | - | - | PASS | PASS | - |

Extra boots (llm fix only, before the init fixes): x1 max smp2 PASS 211 s (REG FAIL + stall, as expected), x2 max smp2 PASS 201 s
(orphan worker reproduced, INT4 OK), x3 max smp4 PASS 110 s.

# LANE-09 dynamic-spawn rollback — live QEMU evidence

Closes the "Runtime exhaustion proof" gap in
`docs/lane09-spawn-oom-audit.md`: a failed dynamic spawn now has **live**
proof that `SpawnGuard::drop` step 7 reclaims the doomed VSpace —
`vspace-leaked=0` under real QEMU execution, not only in the host model.

## How to reproduce

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/ci-boot-smoke.ps1 `
    -Markers lane09-rollback -KernelFeatures lane09-spawn-rollback-probe
```

`-KernelFeatures lane09-spawn-rollback-probe` is forwarded by
`tools/create-disk.ps1` to BOTH crates: the kernel feature turns on the
`[VMM] vspace-{register,destroy} ok: records-live=N` serial prints, and
the init feature runs `loader::spawn_rollback_probe()` once at the end
of init's spawn sequence (after the real agents are up).

## What the probe does (init/src/loader.rs, feature-gated)

18 sequential forced spawn failures — `18 > MAX_VSPACES_PER_OWNER (16)`,
so reaching attempt 17 at all is only possible if every failed spawn's
`CREATED_VSPACES` record was reclaimed (one leak makes the 17th
`SYS_VSPACE_CREATE` refuse). Each attempt calls the REAL `spawn_agent`
with a crafted 8-page `PROBE_ELF` and a root-slot blocker endpoint that
forces a late failure AFTER `vspace_create` has registered the record:

- **even attempts, `injection=tcb-slot`**: doomed TCB root slot
  pre-occupied → fails at the first retype after `vspace_create`
  (shallowest post-VSpace rollback).
- **odd attempts, `injection=stack-window`**: first stack-frame slot of
  the doomed frame window pre-occupied → TCB, CNode, mints, endpoint,
  scratch frame and all 8 `PT_LOAD` leaf mappings are staged before the
  failure — the frame-window revoke then walks live doomed page tables
  (the pin/interlock step 7 relies on) before the destroy runs.

After every attempt the probe re-issues `SYS_VSPACE_DESTROY` on the
recorded doomed root (`PROBE_LAST_VSPACE_ROOT`); it must REFUSE —
`[SYSCALL] SYS_VSPACE_DESTROY: VSpace record already released` in the
log is that post-check proving the record is gone, not just reported
gone.

## Observed under QEMU (run: ci-boot-smoke PASS, 15/15 markers)

Per attempt, serial shows the full pattern — see
`rollback-probe.serial.txt`:

```
[VMM] vspace-register ok: records-live=5
[SYSCALL] SYS_RETYPE: destination slot already occupied      <- injection
[VMM] vspace-destroy ok: records-live=4                       <- step 7
[loader] spawn rollback: revoked=0 retained=0 failed=0 vspace-destroyed=1
[SYSCALL] SYS_VSPACE_DESTROY: VSpace record already released  <- post-check
```

- shallow attempts: `revoked=0 retained=0 failed=0 vspace-destroyed=1`
- deep attempts: `revoked=11 retained=1 failed=0 vspace-destroyed=1`
  (11 = child CNode + self endpoint + scratch frame + 8 leaf frames -
  revoke order is load-bearing; `retained=1` is the TCB registry
  object — the documented `PinReason::SchedulerManaged` residual)
- `records-live` returns to the 4-record baseline after EVERY attempt
- **leaked count: 0** — no `vspace-leaked=1` anywhere in the log

Summary line (serial-interleaved in the raw log with an unrelated
registry IPC print; reconstructed in the excerpt):

```
[LANE09] rollback-probe: rollbacks=18 pre-vspace-skips=0 unexpected-ok=0 \
    vspace-destroyed=18 vspace-leaked=0 residual-records=0 verdict=PASS
```

## Gate wiring

- `tools/ci-boot-smoke.ps1` profile `lane09-rollback`: 15 ordered
  markers ending in `verdict=PASS`; `verdict=FAIL` is in the global
  reject list (inert for every other profile).
- Full raw serial: `target/ci/boot-smoke.serial.log` (not committed;
  regenerate with the command above).

## Coverage notes / limits

- The orphan sweep is intentionally NOT exercised: owner-exact destroy
  succeeds every time, so no sweep/reaper prints appear — that is the
  desired outcome (sweep is the backstop, not the path).
- `retained=1` on deep attempts is the TCB registry residual documented
  in the audit (256-slot bound), not a VSpace leak.
- Image-pool/untyped watermarks remain monotonic by design — the probe
  consumes ~9 image pages per deep attempt (81 total), well inside the
  2048-page pool.

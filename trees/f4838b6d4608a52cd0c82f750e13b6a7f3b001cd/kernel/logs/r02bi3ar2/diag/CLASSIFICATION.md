# R0.2B-I.3A-R2 — No-trace timeout diagnosis (Step 3)

**Conclusion: the defect is a kernel-side deadline race, not a backend scheduling
failure.** In every one of the 10 runs (smp=2 ×5, smp=4 ×5) the AP makes full
AP-side progress to `Online`/`OnlinePublished` (diagnostic flag advances to 5,
`[R02A1]` AP-side stage lines appear, `online_mask` reaches `0x3`), yet the BSP's
250 ms `PerCpuInitialized` deadline fires at the same instant and its
**unconditional terminal store** (`fail_terminal`) overwrites the slot the AP is
still advancing through. The AP's post-Online `advance_ap(SchedulerReady, Online)`
then fails with `WrongState` against the poisoned slot and panics.

This is the confirmed R2 defect #1 (post-INIT admission is not linearizable): the
BSP's terminal store is not CAS-arbitrated against the AP's authorization, so the
AP's progress is neither preserved nor bounded by a single decision point.

## Per-run table

| smp | run | final stage (AP) | diag byte | online_mask | arbitration winner | elapsed classification |
|-----|-----|------------------|-----------|-------------|--------------------|------------------------|
| 2   | 1   | SchedulerReady → OnlinePublished | 5 | 0x3 | BSP timeout store (unconditional) | AP capsized at deadline boundary (~250 ms) |
| 2   | 2   | SchedulerReady → OnlinePublished | 5 | 0x3 | BSP timeout store (unconditional) | AP capsized at deadline boundary (~250 ms) |
| 2   | 3   | SchedulerReady → OnlinePublished | 5 | 0x3 | BSP timeout store (unconditional) | AP capsized at deadline boundary (~250 ms) |
| 2   | 4   | SchedulerReady → OnlinePublished | 5 | 0x3 | BSP timeout store (unconditional) | AP capsized at deadline boundary (~250 ms) |
| 2   | 5   | SchedulerReady → OnlinePublished | 5 | 0x3 | BSP timeout store (unconditional) | AP capsized at deadline boundary (~250 ms) |
| 4   | 1   | SchedulerReady → OnlinePublished | 5 | 0x3 | BSP timeout store (unconditional) | AP capsized; panic halts before AP2/AP3 boot |
| 4   | 2   | SchedulerReady → OnlinePublished | 5 | 0x3 | BSP timeout store (unconditional) | AP capsized; panic halts before AP2/AP3 boot |
| 4   | 3   | SchedulerReady → OnlinePublished | 5 | 0x3 | BSP timeout store (unconditional) | AP capsized; panic halts before AP2/AP3 boot |
| 4   | 4   | SchedulerReady → OnlinePublished | 5 | 0x3 | BSP timeout store (unconditional) | AP capsized; panic halts before AP2/AP3 boot |
| 4   | 5   | SchedulerReady → OnlinePublished | 5 | 0x3 | BSP timeout store (unconditional) | AP capsized; panic halts before AP2/AP3 boot |

`online_mask=0x3` (not `0xf`) for all smp=4 runs is because the panic halts the
system before AP2 and AP3 are ever booted; the mask reflects BSP (0x1) + AP1 (0x2)
at the moment of the panic.

## Representative cited log lines (smp2-run2)

AP-side progress is unmistakable — the AP advances through the full post-INIT
chain after INIT/SIPI:

```
[R02A1] stage sequence=12 logical_cpu_id=1 apic_id=1 stage=PerCpuInitialized online_mask=0x1 started_mask=0x3 ready_mask=0x1
[R02BI3A] bootstrap timeout classified clock=invariant-tsc logical_id=1 apic_id=1 attempt_epoch=1 stage=PerCpuInitialized elapsed_us=250000 deadline_us=250000
[R02A1] stage sequence=13 logical_cpu_id=1 apic_id=1 stage=LapicInitialized online_mask=0x1 started_mask=0x3 ready_mask=0x1
[SMP] ERROR: Timeout booting AP Core 1! Diagnostic flag: 5
[R02A1] stage sequence=14 logical_cpu_id=1 apic_id=1 stage=SchedulerReady online_mask=0x1 started_mask=0x3 ready_mask=0x1
[R02A1] stage sequence=15 logical_cpu_id=1 apic_id=1 stage=OnlinePublished online_mask=0x3 started_mask=0x3 ready_mask=0x3
```

The AP reaches `PerCpuInitialized` at `elapsed_us=250000 == deadline_us=250000` —
the deadline fires at the exact moment the AP enters the stage. The BSP then takes
the terminal path (killing the slot) while the AP continues to `OnlinePublished`:

```
║ Message:  [R02BI3A] post-INIT deadline timeout is terminal; slot quarantined      (smp.rs:1203)
║ Message:  per-CPU AP must publish scheduler readiness once: WrongState            (smp.rs:1412)
```

The second panic is the AP's post-Online `advance_ap(SchedulerReady, Online)` CAS
failing with `WrongState` because the BSP's `fail_terminal` already stored
`Failed`+`Quarantined` into the slot.

## Classification

- **Kernel bug, not backend scheduling failure.** The diagnostic flag advances to
  5 and every `[R02A1]`/`[R02BI2]` AP-side stage line appears, proving the AP is
  being scheduled and executing. The failure is the BSP's **unconditional**
  `fail_terminal` store racing the AP's concurrent progress and overwriting it.
- **Trigger location:** the 250 ms boundary is the AP's serial-heavy
  `PerCpuInitialized` publication path; the deadline and the AP's entry collide at
  the same microsecond.
- **Why R2 fixes it:** R2's `arbitrate_deadline_expiry` uses a single exact CAS, so
  if the AP reaches the authorization target (`OnlineAuthorized`) before (or the
  CAS is issued from) the terminal decision, the AP wins and the commit chain
  completes; the BSP's terminal store can never overwrite authorization/commit.
  The 250 ms deadline is unchanged (handoff constraint).

## Evidence inventory

- 10 serial logs + 10 `cmd.txt` + 10 `metadata.txt` committed under
  `kernel/logs/r02bi3ar2/diag/`.
- All first failures preserved (no re-run of any failing run).
- No source changes for this step: `git diff c63927e -- kernel/src tools Cargo.lock
  .cargo` is empty.
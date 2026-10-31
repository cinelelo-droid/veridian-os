# LANE-06 SMP bring-up evidence — default profile AP online + affinity pin

Tree: `lane/06-boot-platform` on merge `daa9b46` (integration tip `fc3b4b3`),
plus the lane-06 WIP carried in this commit (`boot_aps_legacy_probe`,
`lane06-hb` heartbeat, `ci-boot-determinism` `-GateProfile`,
`spawn_component` cpu1 affinity pin).

## What this lane landed

1. **`kernel/src/arch/x86_64/smp.rs` — `boot_aps_legacy_probe()`** restores
   bounded, fail-closed INIT-SIPI-SIPI bring-up for the DEFAULT build
   (no `r02a1-topology-reconcile` / `r02b-i1-logical-topology` source).
   The integration tip's I.3B arm returned BSP-only; this probe walks the
   dense APIC candidate list 1..=3 through the existing trampoline at
   physical `0x8000`, treats a silent candidate as absent (never fatal),
   and takes the AP's own `ONLINE_TLB_CPUS` bit as the online witness.
   Residual hazard documented in-source (single shared bootstrap slot;
   a >ABSENT_POLLS-late AP could consume a later candidate's payload —
   unexpressible under `-smp 2`, closed by design on the R2 path).
2. **`init/src/loader.rs` — `spawn_component` cpu1 pin**: while a `run`
   component is still Inactive, `SYS_SET_AFFINITY(tcb_slot, 0x2)` assigns
   `affinity_mask=0x2`/`assigned_cpu=1`, so `tcb_start` enqueues it on
   cpu1's per-core queue — `run` work off the BSP console path. Fail-open:
   UP refuses mask 0x2 and the kernel spawn-spread default applies.
3. **`kernel/src/sched/scheduler.rs` + `kernel/Cargo.toml`** — opt-in
   `lane06-hb` per-core `[HB]` heartbeat (wedge forensics; default build
   bit-identical, all code `cfg`'d out).
4. **`tools/ci-boot-determinism.ps1`** — `-GateProfile` row mode for the
   determinism harness; **`tools/lane06-stall-forensics.py`** — stall
   signature classifier (TRUE-WEDGE / TEAR / TIMEOUT-CONTENTION / ...).

## Verbatim evidence — `-smp 4` default marker profile (PASS 11/11)

Log: `kernel/logs/lane06/smp4-markers.serial.log` (gate transcript:
`PROFILE default PASS markers=11/11 advisory=0`, QEMU exit 0, 9.9 s).

```
[SMP] Booting AP Core 1...
[SCHED] AP Core 1 scheduler idle loop started
[SMP] AP online cpu=1 apic=1 diag=5 ready=true online_mask=0x3
[SMP] AP Core 1 booted successfully.
[SMP] Booting AP Core 2...
[SCHED] AP Core 2 scheduler idle loop started
[SMP] AP online cpu=2 apic=2 diag=5 ready=true online_mask=0x7
[SMP] AP Core 2 booted successfully.
[SMP] Booting AP Core 3...
[SCHED] AP Core 3 scheduler idle loop started
[SMP] AP online cpu=3 apic=3 diag=5 ready=true online_mask=0xf
[SMP] AP Core 3 booted successfully.
[SMP] AP probe complete online_mask=0xf (0x1 = BSP-only)
```

## Verbatim evidence — `-smp 2` scripted shell (13/13 markers)

Log: `kernel/logs/lane06/smp2-shell.serial.log`.

AP bring-up (fail-closed on absent candidates):

```
[SMP] AP online cpu=1 apic=1 diag=5 ready=true online_mask=0x3
[SMP] AP probe absent apic=2 diag=0 polls=100
[SMP] AP probe absent apic=3 diag=0 polls=100
[SMP] AP probe complete online_mask=0x3 (0x1 = BSP-only)
```

`SYS_SET_AFFINITY` mask=2 accepted once cpu1 is online — note the second
`run hello`: spawn-spread picked cpu=0 at create, the Inactive pin then
reassigned the child to cpu1 before `tcb_start`:

```
[SCHED] Created managed user thread "tcb-child" idx=18, stack_top=0xffffffff80d671e0, cpu=1
[loader] affinity pin cpu=1 mask=0x2 ok
[hello] exec-loader child alive, tid=34
[spawn-srv] spawned row 0 component via `run`
...
[SCHED] Created managed user thread "tcb-child" idx=18, stack_top=0xffffffff80d671e0, cpu=0
[loader] affinity pin cpu=1 mask=0x2 ok
[hello] exec-loader child alive, tid=36
[spawn-srv] spawned row 0 component via `run`
```

cpu1 is executing (tasks telemetry, mid-run):

```
  ctx switches: C0=43483 C1=1888 C2=0 C3=0
```

llm_agent's own SMP worker path also validates under the new scheduler:

```
[llm_agent] SMP workers online: 3
[llm_agent] SMP INT4 scalar done
[llm_agent] SMP f32 validation OK
[llm_agent] SMP INT4 validation OK
```

## Verbatim evidence — `-smp 1` scripted shell (fail-closed, identical)

Log: `kernel/logs/lane06/smp1-shell.serial.log` (13/13 markers,
`run hello`×2 pass — the UP path is unchanged end-to-end).

```
[SMP] AP probe absent apic=1 diag=0 polls=100
[SMP] AP probe absent apic=2 diag=0 polls=100
[SMP] AP probe absent apic=3 diag=0 polls=100
[SMP] AP probe complete online_mask=0x1 (0x1 = BSP-only)
...
[loader] affinity pin cpu=1 mask=0x2 refused; spawn-spread default kept
  ctx switches: C0=60412 C1=0 C2=0 C3=0
```

`SYS_SET_AFFINITY` mask=2 is refused on UP ("affinity mask has no online
CPU") and the spawn still succeeds — fail-closed, exactly the contract.

## Host tests

```
cd / && RUST_MIN_STACK=16777216 cargo test \
  --manifest-path kernel/tests/r01a-host/Cargo.toml \
  --no-fail-fast -- --test-threads=1
test result: ok. 1913 passed; 0 failed; 19 ignored
doctests:        ok.   19 passed; 0 failed
```

## Known non-SMP limitation (unchanged by this lane)

The scripted shell still stalls mid-battery at a timing-dependent step
(observed at `kill 0` step 13/72, `run dummy.safetensors` step 24/72, and
`tasks` step 53/75 across runs/caps) — the same signature on `-smp 1` and
`-smp 2`, i.e. the pre-existing console-drain starvation this lane set out
to unblock, now measurable rather than fatal-by-default: with cpu1 online
the starvation window is contested only by cpu0 traffic. The `lane06-hb`
heartbeat feature exists precisely to classify that wedge per-core.

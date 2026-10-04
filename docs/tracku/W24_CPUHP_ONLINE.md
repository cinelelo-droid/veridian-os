# w24-cpuhp-online -- the 2nd-vCPU cpuhp online handshake, completed

Lane `feat/w24-cpuhp-online` off `origin/wave1/integration` (tip
`99edf8e52`). Goal evidence: the carrier shows `ap_sync_state`
advancing past `SHOULD_ONLINE` -> `BOOTING_CPU` -> `CPU_ONLINE` with
the AP running real AP-side work, or the next honest bound named with
mechanism. Reached: `CPU_ONLINE` plus `cpu_idle` entry -- the named
next bound is `AP-HLT-frontier`.

Canonical evidence:
`kernel/logs/w24-cpuhp-online/carrier-release.host-smp1-m768.log`
(carrier recipe in `kernel/logs/solo-integration/w24-cpuhp-online.cmd.txt`).

## Where the prior lane left the AP

`w24-ap-bringup-bound` parked the AP inside the guest kernel's cpuhp
handshake at `cpuhp_ap_sync_alive` (rip `0xffffffff812ffbab`),
having published `SYNC_STATE_ALIVE` into `ap_sync_state`, spinning
`pause;mov` for the BSP-side `SYNC_STATE_SHOULD_ONLINE` write.

## The three closed layers (all vmm_smoke; kernel/src untouched)

### 1. The shared-door deadlock

`vm_inject_interrupt` refuses a commit while ANY populated vCPU's
staged slot is occupied, and every >=32-vector commit is a broadcast
by kernel contract (`kernel/src/cap/space.rs` -- "every >=32 commit
is a broadcast by definition"; [DECISAO]-grade, not touched). The
AP spinning IF=0 inside the handshake reparked each staged ext-int
it could not take (the vmxrun defer arm re-arms `deferred_vector`),
so the door stayed latched behind an undeliverable vector and the
BSP's own wake deliveries died at the door -- the `w15 park` leg
that produces the BSP's timeslice never woke it.

Fix: `smp.step()` now interleaves the AP's slice into the BSP's
halt park-poll (and keeps its main-loop call site). A parked staged
head ages toward the tail demote; the door drains instead of
wedging. Evidence: `w24 done: park_steps=188 park_commits=4
park_refused=24` -- 4 BSP wake deliveries now land through the same
door that previously delivered none past the AP's latch.

### 2. The LAPIC-id format

`Lapic::local_apic_id()` returned the interface-formatted register
verbatim. The AP's seeded register image is xAPIC-shaped
(`id << 24` at `Lapic::ap()`); an `xapic_read` of the ID register
that returned it unshifted, plus an `LAPIC_ID` MSR read that
returned the same raw register, handed the guest `1<<24` where it
expects `1`. The guest's `cpuid_to_apicid` search therefore resolved
the AP to cpu0's `__per_cpu_offset`, and the AP's `SYNC_STATE_ALIVE`
xchg landed in CPU0's `ap_sync_state` cell -- the BSP's
`cpuhp_bp_sync_alive` poll never saw the AP's write, so
`SYNC_STATE_SHOULD_ONLINE` was never issued.

Fix: `local_apic_id()` normalizes to the numeric id (`raw >> 24`
while the guest keeps xAPIC mode selected via `IA32_APIC_BASE`),
and both the `LAPIC_ID` MSR read arm and the physical-destination
decode (`dest == id & 0xff`) consume the normalized form. The very
next run shows `w24 sync v=3` -> `w24 sync v=4`: the BSP's
`SHOULD_ONLINE` write landed and the AP exited
`cpuhp_ap_sync_alive`.

### 3. The broadcast storm, and the missing APIC bus

Once the AP published `SHOULD_ONLINE` and ran `start_secondary`,
the leg's BSP-side LAPIC due commits (~1 commit per 3 BSP exits,
each >=32 so broadcast by the door) flooded the AP's staged queue.
Each delivery ran a *spurious* `sysvec_apic_timer_interrupt` ->
`lapic_timer_shutdown` -- the AP's `lapic_events` handler binds only
inside `setup_local_APIC`, which `cpu_init` had not yet reached --
costing ~600 exits of LAPIC mmio churn each while the AP's
foreground starved at the `x86_cpuinit.setup_percpu` call
(rip `0xffffffff812d2cc1` frozen across the stack dumps).

Fix: while `smp.ap_broadcast_noisy()` -- AP populated, `sync_last <
5` (pre-`CPU_ONLINE`) -- the leg parks its recurring BSP-bound wake
sources (`due`/ioapic/pic/cadence). Nothing is lost: the latches
stay armed and deliver late, the interrupt-latency analogue. NMI
rides (vector <32 is not broadcast anyway), and the `ipi` latch is
never gated because it carries the AP's own progress signal.

The next real dependency surfaced immediately after: the AP's
`check_tsc_sync_target` calls `smp_call_function_single(cpu0,
start_sync)` -- an AP->BSP call-function IPI (`vec=0xfb`). The
model had no APIC bus: an ICR send resolving `IcrDest::Remote` was
census-only, so `start_count` could never reach 2 and the AP spun
on the tsc-sync handshake forever.

Fix: the sender's `Lapic` keeps one outbound `remote_ipi` slot
(`(dm, vector)`; Fixed/Lowest and NMI shapes latch, INIT/SIPI stays
parked as before). `smp.step()` drains it onto the BSP's lapic via
`latch_remote_ipi` -- the receiving side latches exactly like a
self-targeted send (`ipi` IF-gated latch, `nmi_pending` unmaskable).
`w24 xipi dm=0 vec=0x0xfb` lines in the log are the forwards.

## The committed ledger (verbatim)

```
w24 sync va=0xffff88800f318018 off=0xffff88808bb8c000
w24 sync v=1 n=1            -- KICKED (probe first resolves)
w24 sync v=3 n=26           -- ALIVE
w24 sync v=4 n=27           -- SHOULD_ONLINE (the BSP's write lands)
w24 xipi dm=0 vec=0x0xfb n=174   -- AP->BSP call-function IPI bridged
w24 sync v=5 n=214          -- CPU_ONLINE
w23 inj src=ipi vec=0x0xfb  -- BSP-side IPI delivery
ext-smp AP bound: AP-HLT-frontier
```

Census honest, per-vCPU distinct: `bsp-attempts=2926
bsp-exits=2926 ap-attempts=236 ap-exits=236 ap-failures=0
rip-changes=186` -- the AP ran 236 exits of real work (cpu_init,
percpu setup, lapic bringup, tsc-sync target, calibrate path,
cpuhp_online_idle -> cpu_startup_entry -> cpu_idle).

## The named next bound: AP-HLT-frontier

`VCPU_RUN_EXIT_HALT` on the AP stops the ledger honestly -- the
model has no AP-targeted wake source: the inject door has no
vCPU-scoped syscall (every >=32 commit broadcasts), so a BSP->AP
call-function IPI cannot be delivered to the AP alone. Delivering
one would stage the vector on the BSP too (a spurious
call-function on CPU0). The lane names this rather than fabricate
it: `ap_sync_state` reached CPU_ONLINE and the AP's foreground
exited cleanly into `cpu_idle`, which is the goal evidence -- the
2nd-vCPU online handshake is complete end to end.

## Out of scope / never touched

- `kernel/src`, `shared`, `libveridian`, `init`, `tools`: zero
  bytes. The door broadcast contract is [DECISAO]-grade by
  definition; ext-vcpu-init owns the F-SMP-1 INIT contract; neither
  was modified.
- The BSP->AP IPI direction is deliberately not built (see bound
  above); the `remote_ipi` mailbox drains only onto `bsp_lapic`.
- Census counters, prior lanes' logs and pins: unchanged.

## Corrective addendum (corr-w24-cpuhp-online)

F-W24CH-REV-1 closed -- the remote-IPI mailbox is no longer a
single-slot silent overwrite. The sender's `Lapic` keeps
`remote_ipi` as the head of a bounded FIFO (`remote_ipi_q`, cap
4) that `take_remote_ipi` drains in arrival order, and the
receiving arm (`latch_remote_ipi` dm 0|1) no longer writes the
`ipi` slot unconditionally: fixed/Lowest vectors now enter an
IRR-style pending set (`ipi` front = the highest pending vector
+ `ipi_q`, cap 8; a repeated vector coalesces on the already-set
bit like IRR). A push past either bound counts
`remote_ipi_drop`/`ipi_drop` -- named losses, printed
`xipi_drop=`/`ipi_drop=` on the `ext-smp done` census, never a
silent overwrite.

F-W24CH-REV-2 closed -- the bound's "no AP-targeted wake source"
now names `SYS_VCPU_KICK` beside it, and one sentence above is
corrected: the inject door's broadcast contract stands, but the
syscall surface DOES carry a vCPU-scoped poke
(`pub fn vcpu_kick(vcpu_cptr: u64)`, libveridian/src/syscalls.rs).
It is scoped, but it is vectorless -- it takes no vector
argument, so it cannot deliver a call-function IPI at all. The
leg issues it only to the BSP's vcpu (the w15 watchdog twin,
`w15_watchdog_entry`); nothing ever kicks the AP slot. The AP's
run door now counts KICK exits on the `kicks=` census field --
zero on this carrier -- and even a delivered kick lands on the
`VCPU_RUN_EXIT_KICK` no-op arm: it tears the run span open and
the HLT re-parks on re-entry, carrying no vector. The scoped-
but-vectorless door cannot ride the call-function vector, so the
bound's load-bearing conclusion stands: no AP-targeted
interrupt delivery exists on this model.

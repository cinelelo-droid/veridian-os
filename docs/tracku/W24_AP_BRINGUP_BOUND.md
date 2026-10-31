# W24 -- AP bringup past the EPT exec bound (`w24-ap-bringup-bound`)

The brief: continue the 2nd-vCPU bringup where `ext-smp-ipi` left its
named bound -- the cold AP (vCPU slot 9) completed
INIT->deassert->2xSIPI->11 real exits (CPUID/MSRs/CR0.PG/EFER) and then
bound at `unhandled-AP-EPT` on an instruction fetch at GPA 0x7000.
Investigate how the BSP's low pages are backed vs. why the AP's fetch
into 0x7000 faults; implement the minimal faithful fix in `vmm_smoke`
(or the memory-model layer it owns -- kernel/src stays untouched:
[DECISAO]-grade STOP, ext-vcpu-init owns kernel INIT semantics and the
F-SMP-1 contract); re-run the carrier so the AP progresses past the
bound or names the next honest one.

Canonical log:
`kernel/logs/w24-ap-bringup-bound/carrier-release.host-smp1-m768.log`
(the fixed tree). Companion evidence:
`kernel/logs/w24-ap-bringup-bound/carrier-base-diag.log` (same payload,
authored-page EXEC deny restored, `w24_ept_diag` armed -- run to test
whether the bound recurs under the old permission shape). Reproduction
commands and gate results live in
`kernel/logs/solo-integration/w24-ap-bringup-bound.cmd.txt`.

## What the bound actually was (evidence, not assumption)

The prior lane's committed carrier log (`kernel/logs/ext-smp-ipi/
carrier.log`, exits 10-11) pins the failure surface:

- exit 10 (`kind=0xf`, CR access): the AP's trampoline `startup_32`
  writes `movl %eax, %cr0` with `eax=0x80050033` (PG|ET|NE|PE|MP). The
  kernel's reason-28 CR arm applies it: the `w7 entry image` line on
  the next BSP entry reads `cr0=0x80050033 efer=0xd01
  entry_ctls=0x13fb cs.ar=0xc09b` -- paging ON, LMA set, ia32e entry.
  The leg's printed `cr0=0x50033 efer=0x901` is the stale
  pre-emulation door image (F-SMP-3, see below), not VMCS truth.
- exit 11 (`kind=0x7`, EPT violation): `p0=0x7000
  p1=0x2000000000000000 rip=0x6fff` with `qual=0x19c` -- bit2 set =
  EXEC access into a present RW page. The AP was fetching an
  instruction at linear 0x6fff whose bytes span into page 0x7000 --
  the authored ZPAGE, which the model mapped `perms_rw`. The leg
  stopped: `bound=unhandled-AP-EPT`.

So the bound was never "the AP trampoline page is not backed" -- the
AP trampoline page (0x99000, inside the [0xA000,0xF0000) zero run) IS
backed and served 10 exits correctly. The fault is an instruction
fetch into a page the model marked no-execute -- an invented NX bit
on conventional sub-1MiB RAM.

## The blob layout (7.1.13, verified against realmode.elf)

```text
pa_text_start / trampoline_start   = blob+0x1000  -> GPA 0x99000
startup_32 (.text32)               = blob+0x1f70  -> GPA 0x99f70
startup_64 (.text64)               = blob+0x2060  -> GPA 0x9a060
trampoline_pgd (1 page)            = blob+0x4000  -> GPA 0x9c000
trampoline_header / tr_start       = blob+0x5000  -> GPA 0x9d000
end_signature                      = blob+0x6260  -> GPA 0x9e260
phys_base                          = 0x98000      (SIPI vector 0x99)
```

Observed exits land exactly on it: CPUID verify in `.text` (real
mode, cs=0x9800), `rdmsr`/`wrmsr` EFER at blob offsets 0x1fae/0x1fcb
(exit rips 0x99fb0/0x99fd5 after the instruction), `mov %eax,%cr0`
at 0x1fd2 (exit rip = the `ljmp` at 0x1fd5), then
`ljmp $0x10,$0x2060` -- relocated to `0x9a060` = `startup_64`, a
`jmpq *tr_start(%rip)` that reads the 8-byte target out of
`trampoline_header->start` at GPA 0x9d000.

## Why the old run's AP was fetching at 0x6fff -- the two layers

The 0x7000 fault had an upstream cause and a model-layer surface.

**Upstream (already closed by `ext-vmcs-state`, commit db1292091).**
The ext-smp-ipi carrier ran on the pre-ext-vmcs-state kernel. Under
F-SMP-2/F-SMP-3, the full sreg capture ran BEFORE the CR-emulation
fold, and switching to a sibling vCPU and back re-authored the
parked -- not the evolved -- image. The old log's own counters show
it: exit 10 printed `cr0=0x50033 efer=0x901` (the pre-emulation
capture) while the VMCS held `cr0=0x80050033 efer=0xd01`. On the
AP's next entry, the stale parked image -- the SIPI-authored state
with `rip=0` -- could replace the post-ljmp rip. Resuming at rip=0
in long mode (cs=0x10 per VMCS) marches the all-zero low RAM
(`00 00` = `add [rax],al`, 2 bytes each); ~0x3800 instructions of
march lands the fetch exactly at 0x6fff, spanning into the
exec-denied ZPAGE -- the observed fault. At this lane's tip the
evolved-state restore is in: the new run's exit-10 print shows
`cr0=0x80050033 efer=0xd01` at the door, and the AP resumes at the
`ljmp` and reaches the kernel VA directly.

**Model layer (closed here).** Whatever upstream trigger lands the
guest fetching into authored sub-1MiB pages, the model must not
fault it -- on silicon those pages are conventional RAM with no
execute distinction. The pre-fix `perms_rw` on the authored ZPAGE
(0x7000), GDT (0x9000) and ACPI (0xF0000) windows had no hardware
analog: silicon serves them readable, writable and executable, the
way the zero runs and the cmdline page around them are already
committed. The bound turned a recoverable march into a fatal stop
for a reason that does not exist on hardware.

## The fix: authored sub-1MiB pages execute like silicon RAM

`vmm_smoke/src/linux_leg.rs` (`map_linux_memmap` arm): the three
authored sub-1MiB guest pages -- ZPAGE 0x7000, GDT 0x9000, ACPI
0xF0000 -- are mapped `perms_rwx` like the zero runs and the kernel
payload. CMDLINE 0x8000 already was. The initrd keeps `perms_rw`:
a high-GPA data payload the guest only ever reads through its own
tables; the bound class never touched it. The LAPIC MMIO window
stays unmapped in EPT under `ext-smp-ipi` by design (the carrier
services individual MMIO instructions). Nothing else in the map
changed.

This is the minimal faithful change: on real hardware an exec fetch
into 0x7000 succeeds and executes whatever bytes were authored. The
fix removes the whole bound class -- not just the one fault -- and
if a stale resume or guest path ever marches low RAM again, the
march executes through the authored pages the way silicon does.

## Diagnostic (`w24_ept_diag`)

The leg now dumps the AP's real-mode context at every
`unhandled-AP-EPT` stop, before stopping: the access class, then
64-byte windows at the fault page, the RIP page, the blob's
`.text32` region (0x99f00), `.text64`/`startup_64` (0x9a000),
`trampoline_pgd` (0x9c000) and `trampoline_header`/`tr_start`
(0x9d000), plus a kptr scan of 0x98000..0xa0000 for u64 kernel-VA
pointers (how a live `secondary_startup_64` target presents in
`trampoline_header->start`). Any future EPT bound carries the bytes
the guest was reading, not just the faulting GPA. It did not fire
on either new run -- no unhandled-AP-EPT occurred.

## Carrier result (verbatim, this lane's run)

```text
[vmm_smoke] ext-smp AP entry: cs-base=0x99000 rip=0
[vmm_smoke] ext-smp AP exit: n=10 kind=0xf p0=0x1c p1=0x0 rip=0x99fd5 cr0=0x80050033 efer=0xd01 cs=0x8
[HYP] w7 entry image: efer=0xd01 entry_ctls=0x13fb cr0=0x80050033 cr4=0x20b0 cs.ar=0xc09b
[vmm_smoke] ext-smp AP exit: n=11 kind=0x5 p0=0xc000008000000000 p1=0x0 rip=0xffffffff812a058b cr0=0x80050033 efer=0xd01 cs=0x10
[vmm_smoke] ext-smp AP exit: n=20 kind=0x7 p0=0xfee00020 p1=0x0 rip=0xffffffff812a0484 cr0=0x80050033 efer=0xd01 cs=0x10
[vmm_smoke] ext-smp AP exit: n=21 kind=0x4 p0=0x1c0000101 p1=0xffff88808bc8c000 rip=0xffffffff812a051a cr0=0x80050033 efer=0xd01 cs=0x10
[vmm_smoke] ext-smp AP exit: n=32 kind=0xc p0=0x0 p1=0x0 rip=0xffffffff812ffbab cr0=0x80050033 efer=0xd01 cs=0x10
[vmm_smoke] ext-smp done: icr=4 init=1 deassert=1 sipi=2 drop=1 vector=0x99 bsp-attempts=2916 bsp-exits=2916 ap-attempts=36 ap-exits=36 ap-failures=0 rip-changes=31 protected=1 long=1 cpl3=0 bound=entry-budget
```

Reading the ledger:

- exit 10's door image now shows `cr0=0x80050033 efer=0xd01` -- the
  evolved VMCS state is visible at the door (F-SMP-3's stale print
  is gone).
- exit 11 lands at `rip=0xffffffff812a058b` -- the AP took
  `ljmp` -> `jmpq *tr_start` -> the kernel-VA
  `secondary_startup_64` path. No low-RAM march.
- exits 11-25 are real `secondary_startup_64` work: CPUID
  configuration, CR writes, `IA32_APIC_BASE` MSR (0x1b), a LAPIC
  MMIO read at 0xfee00020 serviced by the leg's w11 MMIO arm (exit
  20, `kind=0x7` served, no stop), and the GS_BASE write
  `MSR 0xc0000101 = 0xffff88808bc8c000` (exit 21) -- the AP's
  percpu base.
- exits 26-32 (`kind=0xc`, `VCPU_RUN_EXIT_TIMER`) park at
  `rip=0xffffffff812ffbab` -- inside `cpuhp_ap_sync_alive`
  (kernel/cpu.c): the AP wrote `SYNC_STATE_ALIVE` into its
  `ap_sync_state` and spins `pause; mov` waiting for the
  control-CPU side to advance it to `SYNC_STATE_SHOULD_ONLINE`.
- census: `ap-attempts=36 ap-exits=36 ap-failures=0 long=1` --
  `long=1` flips from the prior lane's `long=0`: the AP is
  observably in 64-bit mode running kernel code.
  `bound=entry-budget` is the leg's placeholder for an AP that
  never stopped -- the carrier's BSP leg ended first.
- the w16 task dump confirms deep bringup on the BSP side too:
  `cpuhp/1`, `migration/1`, `ksoftirqd/1` and `kworker/1:*` tasks
  exist -- cpu1's per-cpu threads were spawned.

The companion base+diag run (perms_rw restored on the authored
pages, diag armed) reached the identical frontier: kernel-VA exits
at n=11, cpuhp park at the same rip, census `bound=entry-budget`,
`ap-exits=36`, `long=1`, and no `w24 diag` output -- the 0x7000
exec fault did not recur. Two runs, one per permission shape, same
frontier: the old bound's upstream trigger is gone with
ext-vmcs-state, and this lane's perms change removes the fault's
model-layer surface for good.

## The named next bound

The AP is parked inside the guest kernel's cpuhp online handshake:
`cpuhp_ap_sync_alive` at `0xffffffff812ffbab`, having published
`SYNC_STATE_ALIVE`, spinning on `ap_sync_state` for the BSP-side
write of `SYNC_STATE_SHOULD_ONLINE`. That write is produced by the
control CPU's `cpuhp_kick_ap`/`cpuhp_bp_sync_alive` path on the
BSP's timeslice -- whether it lands is a BSP-side scheduling/
progress question for the next lane, not an AP-side defect this
lane observed: on the exit evidence the AP is executing real
kernel code exactly where Linux intends it to be.

## Per-vCPU census honesty

`bsp-attempts`/`bsp-exits` and `ap-attempts`/`ap-exits`/
`ap-failures` remain separate counters; `rip-changes`,
`protected`, `long`, `cpl3` are AP-side observations. No BSP
counter masks the AP's. The `w15`/`w18` userspace counters are
unchanged (`user_exits=0` on both runs -- this bounded carrier
never reached userspace before or now; the claim here is the AP's
cpuhp-park frontier, not userspace).

## Verdict

PASS-bound-moved: the `unhandled-AP-EPT` bound at GPA 0x7000 is
closed -- upstream by ext-vmcs-state's evolved-state restore
(verified live: the evolved CR0/EFER now print at the door and the
AP resumes into `startup_64`), and at the model layer by mapping
the authored sub-1MiB pages with silicon's `perms_rwx`. The AP
progressed from an 11-exit real-mode bound to a 36-exit run ending
inside `cpuhp_ap_sync_alive` -- real-mode -> protected -> long
mode -> `secondary_startup_64` -> cpuhp handshake. The next honest
bound is named: AP parked awaiting the BSP-side
`SYNC_STATE_SHOULD_ONLINE` write.

## Never touched

`kernel/src/**` -- [DECISAO]-grade STOP. The F-SMP-1 contract and
ext-vcpu-init's kernel INIT semantics are another lane's surface.
No changes to the LAPIC MMIO design, the census counters, or any
kernel/shared/init/tools byte.

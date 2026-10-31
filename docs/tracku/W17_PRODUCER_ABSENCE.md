# W17 -- producer-absence: which producer, why unarmed, and the two real bugs under the park

Lane `w17-producer-absence`. Base `origin/wave1/integration` @a3c05eddd
(ioapic/pic peek + take-after-commit drain unioned with the
intx-isr one-per-pass door). Carrier recipe
`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 768 --release`; canonical log
`kernel/logs/w17-producer-absence/carrier-release.host-smp1-m768.log`;
sidecar `kernel/logs/solo-integration/w17-producer-absence.cmd.txt`.

## The park, verbatim

The old run's bound: guest prints end at
`Serial: 8250/16550 driver, 4 ports, IRQ sharing enabled` and the
vCPU parks (hlt) with every periodic producer silent. W16's
intx-isr census proved line->ISR delivery works; the residual
question the brief set: which producer should be armed, why it
is not, and what carries the guest's wait.

## What the guest waits on -- pid1's stack

`w17_halt_probe` at the first park walks the guest task list
(gmap page-walk, `init_task` = 0xffffffff82c0ca00, nokaslr
buildroot linux-7.1.13 vmlinux):

    w17 ioapic: p2=v0x20/eu d0x0 pend=0x0
    w17 task pid=4294967297 comm=swapper/0 state=0x2 sp=0xffffc9000000fc40
    ... stack text words resolve, top to bottom:
    __schedule <- schedule <- schedule_timeout <- process_timeout
    <- msleep <- probe_irq_on <- serial8250_config_port
    <- univ8250_config_port <- serial_core_register_port
    <- serial8250_register_ports <- serial8250_init
    <- do_one_initcall <- kernel_init_freeable <- kernel_init

pid1 is inside `serial8250_init -> autoconfig_irq ->
probe_irq_on`'s `msleep(20)`/`msleep(100)` -- a *timed* wait on
the jiffy tick. The guest armed ioapic pin 2 (legacy IRQ0 route,
vec 0x20, edge, unmasked) before sleeping; its real periodic
producer is the LAPIC timer in TSC-deadline mode (vec 0xec --
the same five arm->deliver pairs w16 already proved).

(a) what the guest programmed: LVTT deadline mode + ioapic
pin2 vec 0x20 unmasked. (b) the deadline write reached us --
`w8 msr w0x6e0` arms appear verbatim before every fire, and
`peek_due` resolves it. (c) no TSCD inversion observed -- every
arm produced a due.

## Root cause 1 (pre-park wedge): RDMSR replies left RDX stale

Ahead of the park the boot wedged earlier, in
`intel_uncore_init`: `uncore_discovery_msr` does
`rdmsrq_safe_on_cpu(domain->discovery_base, &base)` and parses
`base` as a phys address for `__ioremap_caller`. The leg's
RDMSR reply wrote `VCPU_REG_RAX = 0` for unmodeled MSRs but
cleared RDX only for APIC-kind reads -- every other `rdmsr`
returned `stale_rdx << 32 | 0` (observed phys
0x83828e1900000000). `rdmsrq_safe` does not fault on an
unmodeled MSR so the `if (!base) continue` skip never runs and
the ioremap WARNs forever (ud2 at 0xffffffff81205f43,
`WARN_ON_ONCE` in ioremap.c:206) interleaved with TSCD arms --
printk deferring means zero serial output, an invisible wedge.

Fix (leg-side, test-domain): after every RAX rdmsr reply the
leg writes the full EDX:EAX pair -- `VCPU_REG_RAX =
v & 0xffff_ffff`, `VCPU_REG_RDX = v >> 32` -- `rdmsr` lands
EDX:EAX, so a benign-zero answer is a real zero pair, not a
stale high dword, and the model's own 64-bit replies (the ICR
pair, TSCD, apic_base, the fs/gs shadows) keep their high
half. (corr-w17-producer-absence F-W17PA-REV-1: the first
revision cleared `VCPU_REG_RDX = 0` unconditionally, which
truncated those replies -- the pair shape is the correct
form.) With `base == 0` the guest's own `continue` skips the
table and the WARN never runs.

## Root cause 2 (the park itself): the door slot could never drain

At the halt the serviced-exit pass commits the LVTT deadline
inject (`w10 inject vec=0xec exits=N ok=1`) -- a real delivery
commit. But the parked poll loop only *picks* fresh vectors:
every `vm_inject_interrupt` then refuses
`SYS_VM_INJECT_INTERRUPT: interrupt inject slot occupied`
because the committed occupant still waits on the next VM-entry
-- and a poll-only loop never re-enters the vCPU. 2048 polls,
no resume, park bound. The producer the guest waited on was
armed and committed; the leg just never let it land.

Fix: inside the park poll, `if w15_inj_in_flight` -- a commit
from this exit's own service pass fills the door's one slot --
the loop resumes (`w15_slot_drains += 1`,
`w15_resume_pending = true`, halt-streak reset, `break`) so the
next entry drains the occupant. Consume-after-commit is
untouched: latched pending work stays latched for the pass
after the drain, the peek/pick order and the one-per-pass door
are unchanged.

## Result: boot driven past the park

With both fixes the guest resolves the serial8250 msleep chain,
finishes every remaining initcall, prints `Freeing unused
kernel image` -> `Kernel memory protection disabled.` ->
`x86/mm: Checking user space page tables`, runs modprobe(41),
and reaches the ptdump rodata check -- the lane's next named
bound.

## Next named bound (recorded, not chased)

`note_page`'s per-entry WARN storm: `rodata=off` is on the
cmdline because `mark_readonly`'s `rcu_barrier` never completes
under this guest's historically interrupt-less boot; with
rodata off the ptdump check mismatches every entry and
`__SCT__WARN_trap` fires per page (vector 0x6 at
0xffffffff812f3695), thousands of deferred-printk warns. The
leg bounds the storm at `W17_RODATA_WARN_BOUND` = 2048 warns,
prints `w17 rodata bound: ...` plus a task census, and closes
the run through the normal census tail. Whether `rodata` can
now go back on (barrier now completing under a working tick) is
the next lane's fork.

## Instruments added (all leg-side)

- `w17_halt_probe(gmap, vcpu_cptr, ioapic)`: unmasked/nonzero
  ioapic RTE lines (`w17 ioapic: p<N>=v<hex>/<e|l><m|u>
  d<hex>`), the guest task walk (`w17 task pid=/tgid=/comm=/
  state=/sp=` -- pid/tgid decoded out of the packed
  `(tgid << 32) | pid` field) and up to 96 text-range stack
  words per blocked task (`w17 t<pid> stk+<off>=<word>`).
  Fired at the first VCPU_RUN_EXIT_HALT park and at the
  rodata bound.
- `w17_warn_exits` + `w17 wstk+` dump: third occurrence of the
  uncore WARN site dumps the live kernel stack (names the
  ioremap caller verbatim) -- diagnostic for the pre-fix wedge.
- `w15_slot_drains`: park resumes that drain a
  committed-but-undelivered door occupant; printed on the
  `w15 done:` tail.
- `W17_RODATA_WARN_BOUND` + `w17_rodata_warns`: bounded storm
  census + `w17 rodata bound` close line.

## Discipline kept

- Zero `kernel/src`/`shared/` bytes -- vmm_smoke is
  test-domain.
- Real mechanisms only: the rdmsr reply writes the EDX:EAX
  pair the model's u64 replies describe; the slot drain rides
  the existing door, the existing pick order, and the existing
  resume/census arms -- no vector is fabricated and no latch is
  eaten.
- The ioapic/pic peek + take-after-commit union and the
  intx-isr one-per-pass door are untouched; the drain runs
  before the pick so a full door cannot be double-taken.
- Evidence is verbatim log lines + guest-vmlinux symbol
  resolution, no inferred state.

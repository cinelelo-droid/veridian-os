# W15 -- guest exception delivery (the #DF frontier)

Lane `w15-exception-delivery`, branch `feat/w15-exception-delivery`
off `wave1/integration`. Status: instrumentation + observability
implemented; carrier-leg evidence recorded in
`docs/tracku/W15_EXCEPTION_DELIVERY.md` and the fresh canonical log
`kernel/logs/w15-exception-delivery/carrier-release.host-smp1-m768.log`.

## Problem

The sibling `w15-init-runs` lane parked verbatim at the first
exception delivery ever: pid 1 exec'd `/init`, took a user-stack
demand fault (#PF on a `0x7ffd..` VA), and the guest's own oops ran
`error_entry+0x17` on the USER stack pointer -- `Fatal exception
in interrupt`. Two candidate faults:

- the vCPU's TSS/IST emulation handed the exception a user-side
  stack (missing or mis-resolved RSP0/ISTn), or
- the entry path delivered same-privilege (gate target DPL < CPL
  or a CPL0 window at the crossing), so `error_entry` correctly
  reused the current -- user -- RSP.

## Decision

1. **Delivery is hardware-side; instrument the inputs, not a
   reimplementation.** The leg's entry path writes only
   `VM_ENTRY_INTR_INFO` + `EXCEPTION_ERROR_CODE` and re-enters on
   door-dirty `apply_sregs_to_vmcs`; #PF is deliberately OUT of
   the deadly-exception bitmap (`W9_DEADLY_EXCEPTION_BITMAP`), so
   guest #PFs deliver inside the guest under full SDM semantics
   -- TSS RSP0/ISTn decode, gate IST field, ring transition, the
   works -- inside the L2 VMX that KVM provides. The sibling's own
   #DF dump proves the machinery works when IST applies: the
   double fault landed on the cpu_entry_area DF stack
   (`rsp ffffffff81a6dff8` = kernel text band), not the user VA.
   So the fix is not in the exit stream -- it is discovering WHICH
   input is wrong, which is a forensics problem on live state.

2. **`w15_exc_forensics` -- the delivery-inputs dump.** On the
   first userspace crossing AND on the first 16 exception exits:
   the live `cs/ar`, `ss/ar`, `tr` selector + base + limit + AR,
   GDTR/IDTR bases + limits, CR0/CR4/EFER; the TSS `rsp0`/`ist1-3`
   fields read through `w15_lin` (PTI-safe: the user-shadow PGD's
   kernel sibling sits at CR3 +/-0x1000); the gate descriptor for
   every vector the guest can hit (offset/sel/ist/type/dpl/p) plus
   the target code segment's own DPL off GDTR (a same-privilege
   delivery happens iff target DPL >= CPL); a frame window at the
   exiting RSP; and a page-table walk of `rsp-8`/`rsp-0x1000` (the
   nested #PF's CR2 sits inside that window). `cs=.. /ar` and
   `ss=.. /ar` print at the crossing too, so the ring state at the
   moment the fault fires is pinned before any delivery begins.

3. **The kick watchdog -- closing the blind spot the probe run
   exposed.** The honest current payload (`target/linux-guest/`,
   buildroot linux 7.1.13 -- see the lane doc's payload correction)
   parks EARLIER than the sibling's stale Alpine artifact: a hlt
   exit at `pv_native_safe_halt` that turns out to be a jiffies
   stall (see decision 5) -- but an earlier read of the same bound
   showed the leg has no instrument at all for a guest that leaves
   the exit stream entirely (a pure compute spin produces zero
   exits, zero samples, an invisible park inside `vcpu_run`).
   `w15_watchdog_spawn` starts a managed twin
   (the bootcheck role-twin recipe: `retype` TCB + endpoint off the
   bootstrap untyped, `tcb_create`/`tcb_configure(0,0,0)`/
   `tcb_start`) that arms a bounded `SYS_RECV` on a never-signalled
   endpoint -- the R15 deadline the libveridian wrapper hardcodes
   to 0 -- and issues one `vcpu_kick` per lapse (64 ms). Each kick
   tears the in-flight run span open as `VCPU_RUN_EXIT_KICK`,
   folded into the w9 periodic-RIP sampler arm, so a spinning
   guest keeps producing samples and the park census/bound fires
   on kicks exactly like preemption-timer expiries. The slots
   (236/237) sit clear of the window cnode (200) and the zero-win
   band (240..); a refused door is non-fatal -- the leg runs
   watchdog-less exactly like the sibling did.

4. **Demand re-aim `3888..3979 -> 3888..3980`, fused to
   `3888..3989`.** The forensic block + watchdog grew the union
   ELF three PT_LOAD pages over the w14-console-echo demand --
   re-measured 92 = 83 PT_LOAD + 8 stack + DDENV. The wave1
   tip fused mid-lane (w15-halt-wake + w15-init-runs chains
   landed): the fused union ELF measures demand 93 = 84
   PT_LOAD + 8 stack + DDENV, and the init-runs tip's wider
   band `3888..3989` (halt-wake demand 101) still contains it
   inside the fence -- the fused band stays.

5. **The MADT LAPIC record -- the missing tick semantics the
   park census named.** Two deterministic runs (watchdog-less
   and armed) park identically: the guest completes 34,113 exits
   (committed run; earlier probe counts are uncommitted) through
   `Serial: 8250/16550 driver`, then idles at the halt RIP
   resolved offline to `pv_native_safe_halt` (the symbol
   attribution is not committed) with `rflags=0x206` (IF=1, kernel
   stack, CPL0) -- a jiffies stall, not an exception fault and
   not a compute spin. The bound census is decisive: `lvtt=0 svr=0
   tmict=0` (the local APIC was never written through EITHER door
   -- no x2APIC MSR, nothing in the xAPIC MMIO stub page), PIT
   ch0 never armed, HPET `counter=0` (GEN_CFG enable never
   written), IO-APIC `rte2=0x20` armed with `delivered=1` (the
   lone "No irq handler for 0.32" delivery). The guest armed the
   IRQ0 route but never programmed any producer.
   Root cause: the emitted MADT carried ONLY type-9 Local-x2APIC
   records. Under the no-IRQ-remap hypervisor shape (leaf
   0x40000000 all-zero -> `x86_init.hyper.x2apic_available()`
   false) the guest prints `x2apic: IRQ remapping doesn't
   support X2APIC mode` and disables x2apic -- and a type-9-only
   table gives it no Local-APIC record to fall back on, so
   `generic_processor_info` never registers the BSP LAPIC and
   `setup_local_APIC` never writes a single register. The
   TSC-deadline + known-kHz path (`apic_needs_pit()` false)
   suppresses the PIT fallback too, so IRQ0's route is armed and
   nothing ever drives it. The fix is the QEMU convention:
   emit a type-0 Processor Local-APIC record `{uid, apic_id,
   flags=enabled}` for every id that fits the 8-bit APIC-ID
   field, keeping type-9 only for ids that cannot appear in a
   type-0 (`madt_entry_len`/`madt_len`). The table landed
   (APIC len 0x4A) and the bound did not move -- it was a real
   correctness gap, just not the binding one.

6. **The tick census + HPET program trace at the park bound.**
   `w15_tick_census` (lapic dump + PIT ch0 claim/edges/OUT, HPET
   gen_cfg/counter/fires/legacy claim, RTC fires, IO-APIC
   delivered/pending/last-delivery + RTE[2]/RTE[8]) rides the
   halt-48 bound so the parked state names every clock the guest
   armed. The nine `No irq handler for 0.48` guest prints are the
   leg's own W9 cadence fallback: when `ioapic.assert_line(2)`
   resolves no route at a cadence fire (the rte2 delivery sits
   un-EOI'd), the leg direct-injects ISA IRQ0 vector 0x30 =
   decimal 48 -- a door `ioapic delivered` never tallies, now
   counted as `w15 tick w9inj vec=0x30 n=` at the bound. The
   guest registered no handler on the legacy-PIT vector space
   (its IRQ0 clockevent sits behind the GSI2 route it armed), so
   each 0x30 lands on an unrequested irq_desc. `w15 hpet off=`
   traces the first 64 non-counter-window
   HPET MMIO accesses inside `w11_mmio_service` (the shared
   `w11 mmio` print's 48-line cap hid the probe) so a bailed
   `hpet_enable` shows its last door.

7. **The binding fault: `GpaMap.recs` overflows at 64 and the
   LAPIC stub record drops silently.** The stub scan
   (`w15_lapic_stub_scan`, added for exactly this verdict)
   prints `w15 stub read=0 nz=0` at the bound -- `gmap.read` on
   `LAPIC_STUB_GPA` returns zero bytes, so the record is absent,
   not shadowed. `recs` is a fixed 64-slot table and `push` drops
   silently at the cap; the zero legs push one record per
   ~4096-page window commit plus one per 2 MiB huge batch, and
   the 256 MiB plan's 61,532-page zero fill (the log's own
   `w4 guest zeros=604 (+119x2MiB)` census over
   `ram=0x10000000`; m768 is the host flag, not the guest's)
   overflows it long before the authored band commits. With the stub record gone, `find`
   misses, `mmio_sync` never runs, the xAPIC MMIO door is
   invisible to the model, and the LVTT/SVR/DFR/LDR writes
   `setup_local_APIC` genuinely issues never reach the register
   file -- lvtt=0 leaves the TSC-deadline comparator's `can_fire`
   gate permanently closed, so the clockevent registers and no
   interrupt ever lands: jiffies freeze and the guest parks in
   the halt loop. The fix is ordering, not capacity: the five
   authored records (ZPAGE/CMDLINE/GDT/ACPI/LAPIC_STUB) are
   pushed at `GpaMap` construction, before the zero legs -- the
   GPAs are carve-outs no zero run covers, and the records only
   gate `read`/`write` (the frames commit in section 5 either
   way). Run8's bound ledger is the positive proof:
   `lvtt=0x400ec` (TSCD mode, vec 0xEC, unmasked), `svr=0x1ff`,
   stub-page SVR/LVTT/LINT/TPR bytes live, five `w8 msr w0x6e0`
   TSC-deadline arms each fired and injected (`w10 inject
   vec=0xec exits=N ok=1`), and an INIT-level all-including-self
   ICR (stub +0x300=0x88500) the model consumed.

8. **The deeper bound run8 parks at -- a quiet halt inside the
   serial8250 initcall.** With the LAPIC door live the guest
   reaches 256 s guest-time (run6: ~198-223 s) through
   `Serial: 8250/16550 driver`, churns tens of thousands of PIO
   exits on 0x3f8-0x3ff register probes (the committed log's RIP
   sampler shows the bulk at a few hot lines; the
   `io_serial_in`/`io_serial_out`/`serial_putc` names are
   offline symbol resolutions, not committed evidence),
   then re-halts at the halt site resolved offline to
   `pv_native_safe_halt` until the 48-streak bound. The tick evidence: only five 0x6e0 arms ever appear
   and each fired -- the model delivered every deadline the
   guest asked for; the guest stopped re-arming after the
   fifth fire, which names a guest-side scheduling artifact
   (nohz/broadcast delegation or the first jiffie-dependent
   wait class -- `msleep`-family -- meeting a tick that went
   idle-quiet) -- i.e. no ARMED producer missed a delivery.
   The census cannot rule out an unarmed or unmodeled door
   (an unprobed NMI/MSI edge, a door the guest never
   programmed), which is invisible to exactly this
   instrumentation. `w15_pid1_census` could not
   name the parked task (`tasks head=0x0` -- the probe's
   BTF-measured anchor reads empty on this vmlinux), so the
   wait site stays unproven and is logged verbatim as the
   next bound rather than claimed.

   Fuse disclosure (F-W15ED-REV-2): the `wave1/integration`
   tip this lane fused carried committed merge-conflict markers
   inside `linux_leg.rs` (the `w15 done:` census
   block, left by merge `ab436d34f`) -- the base did not
   parse. The union heal kept both census prints and dropped
   no line-text; the damage class is disclosed here so the
   next lane sees it.

## Evidence

- `cargo check -p vmm_smoke --target x86_64-unknown-none` clean.
- Canonical log + census verdicts: `docs/tracku/W15_EXCEPTION_DELIVERY.md`.

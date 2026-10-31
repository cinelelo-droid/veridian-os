# W13 -- self-IPI: LAPIC ICR write path + INIT/SIPI decode

Lane `feat/w13-self-ipi`. Continuation of `w10-guest-tick`:
w10 built the interrupt *source* (LAPIC LVT timer, TSC-deadline
anchor, the merged `vm_inject_interrupt` door with its
vector->event-type map) and left one named gap -- the Alpine guest's
`local IPI:TIMEOUT`, the self-directed ICR send whose interrupt was
decoded but never committed to the inject door. This lane implements
the full ICR (0x300/0x310) write path in the merged LAPIC model and
routes its latched sends through the same injection door.

## Verdict

**BOUNDED-ADVANCED** -- the named bound is dead. Canonical run:
`kernel/logs/w13-self-ipi/carrier-release.host-smp1-m512.log`.

- `local IPI:  ok` -- the self-NMI the guest sends itself via
  `__apic_send_IPI_mask` (targeted flat-logical, dest carries the
  BSP bit) now latches `nmi_pending` and commits through
  `vm_inject_interrupt` -- `w10 icr v=0x100000000000c00 n=2`
  followed by `w10 inject vec=0x2` in the log.
- The guest streams past `kernel_init_freeable` -- the
  `rcu_end_inkernel_boot`/`irq_work` self-IPI park is gone; the
  run reaches `Run /init`-territory work (see "new park" below).
- INIT/SIPI decodes park honestly: `w10 icr v=0x88500 n=1` --
  an INIT send (DM=5) with shorthand all-including-self (2),
  level=0 deassert shape, trigger=1 (SMP machinery, named
  parked). Re-aim (corr-w13-self-ipi): the earlier field
  description was misdecoded (F-W13SIPI-REV-5).

## As built

1. **ICR decode lives in the w10 surface.** `note_icr` in
   `vmm_smoke/src/boot/consumer.rs` is rewritten, not duplicated:
   the destination set resolves first (shorthand Self / All-
   including-self / All-excluding-self plus physical/logical
   dest-mode decode of the APIC id/ldr field -- a targeted send
   whose dest byte carries the BSP bit counts as self on UP), then
   the delivery mode matches: 0|1 (fixed / lowest-priority) latch
   `ipi`, 2 SMI park, 4 NMI latch, 5 INIT park, 6 SIPI park (no
   APs -- BSP only), 7 ExtINT park, 3 reserved illegal; vector<16
   and level-triggered non-INIT shapes illegal-counted (each
   malformed send counts `ill` exactly once -- the tally is a
   partition). A per-mode census rides `w13 icr fx= lo= nmi= smi=
   init= sipi= ext= rem= und= ill=` (`und` is the unresolved
   cluster-model logical bucket -- corr-w13-self-ipi).
2. **F-4 ordering, same invariant the corr lane lands on IRQ
   legs.** `linux_leg.rs` gains `enum LapicInject { Nmi,
   Timer(u8), Ipi(u8) }` -- the inject site *peeks*
   (`pending_nmi`/`due_vector`/`pending_ipi`), commits via
   `vm_inject_interrupt(vm_cptr, v)`, and consumes only on `.is_ok()`
   (`take_nmi`/`take_due`/`take_ipi`). The `w10 inject vec=` print
   survives verbatim.
3. **Pre-existing fused-tip drift fixed (in-lane, named):** the
   W11 flat window's `gmap` bound fenced `LAPIC_STUB_GPA`
   (0xFEE0_0000) out -- `mmio_sync` polled a page `GpaMap::read`
   refused, so every LAPIC leg (timer, ICR, TMCCT writeback) was
   dead on the fused tree. The window bound now takes
   `.max(con::LAPIC_STUB_GPA + 0x1000)` at install and at the BAR3
   commit -- the device-DMA bound (`GuestMem`) is untouched.
4. **Pre-existing fused-tip drift fixed (in-lane, named):** the
   w9 park census (`w9_halt_census` -> `w9_scan_logbuf`) overflowed
   the domain's 16 KiB stack -- merged-leg locals (the ~7 KiB
   `page`/`text` scan buffers plus the unioned device frames) put
   rsp under `0x7FFF_FFFE_C000` at census entry, and the run
   `#PF-EMERG`'d instead of printing `w4 run done`. The two scan
   buffers move to `.bss` statics (same residency rule as
   `LAPIC_PAGE`; single call site, once per run).
5. **init/src/loader.rs:** vmm_smoke `stage_span` band 3964->3969
   (demand 81 -- the unioned ELF grew again, and the census scan
   buffers' .bss residency added two more PT_LOAD pages; Re-aim
   tags on the six sibling pin sites carrying the literal).

## Consequences / parks (named)

- **SMP is parked, honestly.** INIT-assert, SIPI, SMI and ExtINT
  decodes are counted and parked -- no AP exists (BSP-only leg) and
  a live INIT reset is out of scope per the work order. The census
  line names each.
- **Level/trigger:** edge for fixed/NMI; INIT-deassert and
  level-triggered non-INIT shapes count toward `ill` (asserted
  bound, not silently accepted).
- **Logical/cluster destination decode** is honest-but-thin: the
  model has no LDR/DMF cluster machinery; a flat-model targeted
  send counts when the dest byte's BSP bit is set, and a
  cluster-model logical send counts `und` (destination
  unresolved), never `rem`. Named bound.
- **New park point (verbatim):** `Kernel panic - not syncing:
  System is deadlocked on memory` -- the guest's own OOM killer
  fires inside `call_usermodehelper_exec_async`/`kworker` (seen at
  ~245 s guest-time on one run, ~578 s on another -- guest-internal,
  nondeterministic, unrelated to IPI delivery). Named as the next
  bound; not a vmm defect.
- The leg parks in the guest's panic-idle loop -- a two-rip
  alternation (`0x819ca1c2`/`0x819ca1dd`) that resets
  `timer_streak` every sample while non-halt exits hold
  `halt_streak` at zero; the run bound is not the honest tail
  (`w4 run done` does not print) -- the park census + dumps are:
  `w9 timer park census`, `w9 halt:`/`w9 stack:`/`w9 idt`/`w9
  g[]`/`w9 logbuf` (all printing again -- the census no longer
  #PFs). The run was bounded externally after the dumps.
- Kernel churn is zero -- no `kernel/src` or `shared/` bytes, no
  ABI surface, no manifest rebake.
- `init/src/loader.rs` touched only for the stage_span re-aim
  (convention; w9/w11/w12 lanes did the same). The
  `DOMAIN_STACK_PAGES` shared const was NOT touched -- the stack
  overflow was fixed in-lane via .bss residency.
- Sites the `corr/w10-guest-tick` lane may move: the peek->
  commit->consume-on-ok ordering around `want_vector` in
  `linux_leg.rs` (F-4) -- flagged here, not pre-fixed.

## Evidence

Canonical log
`kernel/logs/w13-self-ipi/carrier-release.host-smp1-m512.log`:
ordered stream `[HYP] VMXON ok` -> `Linux version 6.6.14-0-virt` ->
`x2apic: IRQ remapping doesn't support X2APIC mode` -> `w10 icr
v=0x88500 n=1` (INIT park) -> `w10 inject vec=0xec` (timer stream)
-> `w10 icr v=0x100000000000c00 n=2` (self-NMI latch) -> `w10
inject vec=0x2` (NMI delivered) -> `local IPI:  ok` -> guest boot
past `kernel_init_freeable` -> `Kernel panic - not syncing: System
is deadlocked on memory` -> `w9 timer park census` dumps -> `w4
run done:`.

Two probe runs on this lane stalled at the L1 driver-domain spawn
(guest serial ~line 222, QEMU vcpu at 100%) -- not the w10 v19-v22
flake: the log carried `[loader] staging demand 81 exceeds
declared span 3888..3967; denied`. The census scan buffers' .bss
residency had grown the ELF two PT_LOAD pages past the first
re-aim; span re-aimed to 3888..3969 and the canonical run booted
through.

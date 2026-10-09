# FIX-IRQ-IPI -- heal leg for audit-irq-ipi

Lane `fix-w25-irq-ipi`, branch `fix/w25-irq-ipi`, PR base
`wave1/integration` tip `624d53a4e` (the audit merge tip -- PR #772,
`w25-audit-irq-ipi`).

Audit doc: `docs/tracku/AUDIT_IRQ_IPI.md`. Ledger rows F-IRQ-1..10
stay `OPEN` in `docs/tracku/AUDIT_FINDINGS.md` -- the integrator
flips them post-merge.

Heal pin module:
`kernel/tests/r01a-host/src/r_fix_w25_irq_ipi.rs`.
Sidecar: `kernel/logs/solo-integration/fix-irq-ipi.cmd.txt`;
gate logs `kernel/logs/fix-irq-ipi/`.

All heals are minimal and use existing idioms: `without_interrupts`
(the ORPHANED_MSI_ROUTES / IOAPIC_LOCK precedent),
`send_icr_atomic` (a shared IRQ-atomic xAPIC ICR send),
`QUARANTINED_TLB_CPUS` / `ONLINE_TLB_CPUS`, `emergency_write`, and
the per-line trigger-shape record `IRQ_LINE_LEVEL`.

## F-IRQ-1 (M) -- BOUND_INTERRUPTS thread-side holds now IRQ-atomic

Picked arm: wrap every thread-side acquisition in
`without_interrupts` -- the ISR side (`trigger_hardware_interrupt`,
syscall/mod.rs) stays a bare leaf-lock take at IF=0, exactly like the
ORPHANED_MSI_ROUTES split (ISR pushes bare, thread-side holds mask).
Eleven thread-side holds healed:

- abi.rs: the dead-notification evict sweep in
  `drain_pending_irq_deliveries`, `unbind_irq_lines_for_claim`, and
  both holds in `reap_dead_bound_interrupts` (snapshot + per-bound
  evict) -- each becomes a closure invoked under
  `without_interrupts` on bare metal, bare on the host harness (the
  `#[cfg(target_os = "none")]` dual-arm idiom, since the host
  harness mounts no `crate::arch`).
- syscall/mod.rs: the `SYS_INTERRUPT_BIND` registry hold (dedupe +
  insert + `configure_irq_shaped` + rollback) becomes one
  `-> u64` closure under the same split; the two `SYS_IRQ_ACK`
  bound-consults (MSI band + INTx arms) take the same shape.
- cap/space.rs: all seven holds -- `irq_control` dedupe+insert and
  handler-edge stamp, `unwind_irq_control_binding`, both MSI-mint
  consults/inserts, the MSI handler-edge stamp, and
  `unwind_msi_route`.

`return` inside a closure returns from the closure, so door-exit
semantics are preserved verbatim (the closure yields `u64`/`Result`
and the outer arm propagates it).

## F-IRQ-2 (M) -- IPI send path IRQ-atomic

New `send_icr_atomic(apic_id: u8, vector: u8)` (smp.rs): the
delivery-pending spin and the ICR_HI -> ICR_LO pair run inside
`without_interrupts`, so a preempted send can neither tear the pair
nor deadlock on a lock the preempted context holds. Every post-boot
sender routes through it: the non-topology arms of
`send_preemption_ipi` (vector 250), `send_vcpu_kick_ipi` (254) and
`send_pull_task_ipi` (252); the topology-arm `send_ipi_to_logical`
additionally wraps its resolve (`R02BI1_FROZEN_TOPOLOGY` `spin::Mutex`
clone) + send in `without_interrupts`, closing the ISR-side mutex
deadlock; the non-topology TLB sender (tlb.rs) takes the same wrap
(same tear class). `send_icr_atomic` also serves the healed
`InterruptController::send_ipi` (F-IRQ-10). INIT/SIPI ICR writes
stay bare on purpose: the boot sequence runs before any IDT is
live, so nothing can preempt it -- documented on the helper.

## F-IRQ-3 (M) -- TLB-quarantine re-onboard door

New `unquarantine_tlb_cpu(cpu)` (tlb.rs): the CPU's own
re-admission -- it sets ONLINE_TLB_CPUS first, then performs a full
local TLB flush (same-value `mov cr3`), then clears the
QUARANTINED bit. Invariant: an unmap committed before the ONLINE
set is covered by the flush; an unmap committed after the set names
the CPU in the initiator's target mask and is covered by the normal
IPI -> CR3-reload path. A CPU that still cannot ack is re-quarantined
by the same deadline rule that evicted it, so the fail-closed bound
is unchanged. The boot-time re-add leg keeps refusing resurrection
(F-FTLB-REV-1): `register_online_cpu_index` cannot flush, this door
can and does.

`maybe_reonboard_tlb_cpu()` is called from each CPU's own LAPIC tick
(arch/x86_64/timer.rs) -- the universal liveness pulse: a
live-but-evicted CPU re-onboards on its next tick; a truly wedged
CPU never ticks, so its quarantine still binds.

## F-IRQ-4 (m) -- irq 0 refused at the bind door

`SYS_INTERRUPT_BIND` now refuses `irq == 0`: line 0 maps to vector
`IRQ_BASE + 0` = 32, the kernel-owned LAPIC timer arm. The first
bindable line is 1 -> vector 33, matching the `33..=151` window the
`IrqControl` door mints and the IDT arms serve. MAX bound audited:
`MAX_IRQ_LINE = 120` is the RTE-index-space limit (`0x10 + 2*119 + 1
== 0xFF`); lines 1..=119 admit exactly vectors 33..=151, the wired
window -- no in-range line aliases a reserved vector, so the bound
itself needs no change.

## F-IRQ-5 (m) -- stray-delivery catch-all gates

Vectors 168..=249 and the spurious vector 255 now have real IDT
gates (`isr_no_error!` stubs 168..=249 + 255, `set()` calls in
`init`). The new dispatch arm `168..=249 | 255` is inert by design:
journal once per vector through the lock-free
`crate::serial::emergency_write_*` path (a `STRAY_VECTOR_LOGGED`
256-bit atomic bitmap -- an ISR must not take the SERIAL lock),
send EOI, return. EOI on a genuine spurious delivery is
architecturally harmless. The SVR programming (spurious vector 255
at smp.rs:1985,2219) is intentionally unchanged -- the pin asserting
`lapic_write(0xF0, spurious | (1 << 8) | 0xFF);` stays green.
Previously a stray delivery vectored through the P=0 hole into #GP
-> `halt_loop`: silent CPU loss on a vector the kernel itself wired.

## F-IRQ-6 (m) -- arrival mask applies to level lines only

`ioapic::IRQ_LINE_LEVEL[120]` records each line's programmed trigger
shape inside `configure_irq_shaped` (0 = edge/never-programmed, 1 =
level); `line_is_level(irq)` is the ISR-side consult. The `33..=151`
dispatch arm now masks on arrival ONLY for level-triggered lines --
a level RTE re-delivers the still-asserted input after EOI unless
masked, so the mask remains the storm prevention there
(`SYS_IRQ_ACK` still re-arms by unmasking). An edge RTE latches one
edge per assertion and has no queue, so masking on arrival dropped
real edges -- including the boot-armed unbound lines 1/4, which
self-disarmed on their first edge. Edge lines now deliver
edge -> queue -> EOI unmasked; their re-arm is implicit.

Sharer policy (documented): the registry keeps its
singleton-per-line dedupe -- one live INTx binding per line, period.
Since an edge line is no longer masked on arrival, a bound edge
line no longer suppresses delivery for a hypothetical same-line
peer while its own ack pends; a level line is still masked
ack-pending, which is the behavior level semantics need anyway
(sharing a level line remains out of scope -- the singleton rule is
the authority).

## F-IRQ-7 (m) -- exception-context prints are lock-free

`general_protection_handler`'s `[#GP DEBUG]` print, the #GP fatal
register dump, `page_fault_handler`'s `[#PF DEBUG]` print, the #PF
fatal dump, and `bounded_stack_dump` (called only from fatal
exception paths: #UD, #GP, #PF) now emit through
`crate::serial::emergency_write_*` -- the fresh-`SerialPort`,
lock-free path that exists for exactly this class. The `[#GP DEBUG]`
and `[#PF DEBUG]` markers are preserved verbatim. `handle_user_fault`
(a shared recovery helper, not exception-exclusive) is deliberately
untouched.

## F-IRQ-8 (n) -- level-assert bit on the non-topology TLB sender

`send_tlb_shootdown_ipi_apic` (tlb.rs, the
`not(r02b-i1-logical-topology)` arm) now writes
`0x0000_4000 | TLB_IPI_VECTOR` to ICR_LO -- Fixed + Level-Assert,
matching every smp.rs sender. The pair is additionally wrapped in
`without_interrupts` (the F-IRQ-2 tear class). The verbatim-pin
literal `lapic.add(0x300 / 4).write_volatile(TLB_IPI_VECTOR);` is
gone by construction -- `r_audit_irq_ipi`'s
`defective_sites_verbatim_at_pin` needle for this site goes red
here and is listed as expected-red for the integrator.

## F-IRQ-9 (n) -- one-shot reprogram order

`lapic_set_oneshot` (smp.rs) now programs the initial count
(`0x380`) BEFORE unmasking the LVT (`0x320`): the old order left an
armed-with-stale-count window inside which an expiring in-flight
count delivered vector 32 and was charged at the NEW interval by
`last_oneshot_us`. The disarm arm keeps its safe mask-first order
(mask, then stop the count). `X86Timer::set_oneshot` (mod.rs) now
stores `LAST_ONESHOT_US` AFTER `lapic_set_oneshot` returns -- a
stale early fire races the store and charges the interval that
actually elapsed.

## F-IRQ-10 (n) -- masked RTE reprogram + real send_ipi

`configure_irq_shaped` (ioapic.rs) now pre-masks the line inside the
same `without_interrupts` + `IOAPIC_LOCK` hold before writing
RTE-hi then RTE-lo: a delivery can never ride a torn (new hi, old
lo) combination; the pair commits atomically from the device's
point of view.

`X86InterruptController::send_ipi` (mod.rs) is real: it resolves
`LogicalCpuId` from the target index (`u8::try_from` +
`try_new`, panicking on an unencodable target -- trait-routed IPIs
can no longer drop silently) and sends through
`send_ipi_to_logical` under the topology feature or
`send_icr_atomic` under the dense-index arm. The verbatim-pin
literal `Will be implemented properly in Phase 3` is removed by
construction -- `r_audit_irq_ipi`'s verbatim needle for this site
goes red and is listed as expected-red for the integrator.

## Pin interactions

Two `r_audit_irq_ipi` verbatim-site needles go red here by design
(the healed literal is the point): the bare
`write_volatile(TLB_IPI_VECTOR)` (F-IRQ-8) and the Phase-3 stub text
(F-IRQ-10). Every `defect_*` healed-shape pin is green: the literal
anchor sites (lock call in the evict sweep, the two ICR writes, the
`mask(u16::from(irq))` call, `[#GP DEBUG]`/`[#PF DEBUG]`,
`write_register(ioapic, high_reg, high_value)`) are all preserved
verbatim inside the healed shapes. Census/tracker cells drift with
the new rows and loc -- integrator re-aims, same as every lane.

## Union resolution -- merge of wave1/integration @93aeb60b9+

The lane merged `wave1/integration` (through `w25-audit-loader-spawn`
records `9746e0695`) at `17913c254`. Junctions resolved
chronological keep-both: `.gitignore` negation blocks, the TRACK-U
END row, and lib.rs MODS/ROWS/END decls are pure unions.

The one production junction was `smp.rs` vs `fix-w25-sched-smp`
(PR #775): their F-SCHED-6 heal bounded every ICR delivery wait via
`icr_wait_idle()` (+ `OfflineIcrTarget` on the topology arm); this
lane's F-IRQ-2 heal wrapped the same four send sites in
`without_interrupts`/`send_icr_atomic`. The union keeps both
guards: each of the four send sites runs
`if !icr_wait_idle() { ... }` INSIDE its `without_interrupts`
section before calling `send_icr_atomic` (the bounded wait stays
literal at exactly the four sites their pin counts), and
`send_icr_atomic` itself routes its internal wait through
`let ready = icr_wait_idle()` so the F-IRQ-10 `send_ipi` door and
every nested caller share the wedge counter + drop semantics.
`send_ipi_to_logical` keeps `Err(OfflineIcrTarget)` on the wedge
path inside the atomic resolve+send.

Own-pin re-aim under the union: `fix_doors_and_dispatch_intact`'s
vec250 dispatch needle `yield_now()` -> `yield_now_from_ipi()`
(the sched lane's F-SCHED-4 arm rename). `r_fix_w25_sched_smp`
is 12/12 green against the union; every `defect_irq*` pin stays
green; the two expected-red verbatim/census pins are unchanged.

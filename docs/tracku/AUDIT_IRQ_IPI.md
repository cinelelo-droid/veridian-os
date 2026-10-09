# AUDIT_IRQ_IPI -- lane w25-audit-irq-ipi

- Lane: `w25-audit-irq-ipi` (`lane/w25-audit-irq-ipi`)
- Base: `0b13f4bd941ebddefc7e778336c5fee6f16d53e2`
  (`origin/wave1/integration` tip the lane rides on; the audited SHA
  is the pinned base itself, the window above it is records-only).
- Method: record-only deep static audit. Zero production bytes.
- Scope: the interrupt subsystem end to end -- LAPIC/xAPIC IPI senders
  and their delivery semantics, the TLB shootdown broadcast protocol,
  the IOAPIC redirection path, the LAPIC one-shot timer, the IRQ
  capability registry + syscall doors, the IDT dispatch arms, the
  NMI/#MC/#DF exception surface, and the syscall-path
  disable/enable discipline.
- Census: 15 files, 24,928 lines deep-walked (see Coverage). The TLB
  liveness audit's pinned defects are a hard boundary -- this lane
  reports only what `AUDIT_TLB_LIVENESS_W1.md` (F-TLB-1..8, HN-1..12)
  did not cover.

**VERDICT: 0c / 3M / 4m / 3n** -- F-IRQ-1..F-IRQ-10, all recorded
OPEN in `docs/tracku/AUDIT_FINDINGS.md`.

## Findings

### F-IRQ-1 (M) -- `BOUND_INTERRUPTS` is taken blocking in hardirq while IF=1 holders exist

Evidence:

- ISR side: `trigger_hardware_interrupt` takes
  `BOUND_INTERRUPTS.lock()` (kernel/src/syscall/mod.rs:9301) for every
  vector-33..=151 delivery and every MSI-band vector 152..=167
  (idt.rs:194-216).
- IF=1 holders of the same lock:
  (a) the dead-notification evict sweep inside
  `drain_pending_irq_deliveries`
  (`let mut registry = BOUND_INTERRUPTS.lock();` abi.rs:1361), reached
  at IF=1 from `reclaim_thread_round` (cap/space.rs:1812 -- the thread
  `sti`s at cap/space.rs:1891), `ap_idle_loop`
  (sched/scheduler.rs:5099), and the BSP halt loop (main.rs:1981);
  (b) `unbind_irq_lines_for_claim` (`BOUND_INTERRUPTS.lock()` at
  abi.rs:1430), reached at IF=1 via `kill_claim_edges`
  (cap/space.rs:12893) inside the reclaim thread's
  `CAP_SPACE`-held orphan sweep.
- `drain_pending_irq_deliveries`' own doc acknowledges the class:
  "all leaf runs, never under `BOUND_INTERRUPTS`" (abi.rs:1281) --
  but the evict leg it describes holds `BOUND_INTERRUPTS` itself.
- The codebase already fixed this exact mechanism for
  `ORPHANED_MSI_ROUTES` (abi.rs:~1119: "spin::Mutex does not mask
  interrupts ... the syscall side takes the guard inside
  `without_interrupts` -- the IOAPIC_LOCK precedent"); the same guard
  was never applied to `BOUND_INTERRUPTS`.

Failure sequence: CPU runs the idle/reclaim drain at IF=1 -> dead
notification -> evict sweep holds `BOUND_INTERRUPTS` -> an IOAPIC IRQ
(or MSI) lands on the same CPU -> `trigger_hardware_interrupt` spins
on a mutex the preempted context can never release -> same-CPU
hardirq deadlock; timer ticks stop, the CPU wedges, and the next TLB
shootdown times it out into F-IRQ-3's permanent quarantine.

Impact: whole-CPU loss from a routine IRQ; the lock's own doc calls
it a leaf lock but the drain/sweep carriers make it interrupt-held.

Proposed fix: wrap every thread-context `BOUND_INTERRUPTS`
acquisition in `without_interrupts` (the `ORPHANED_MSI_ROUTES`
precedent verbatim), or split the ISR's find+clone into a lock-free
scan.

Confidence: high on mechanism (lock + IF=1 carrier + ISR taker all
verbatim); conditioned on an IRQ arriving inside a millisecond-scale
hold.

### F-IRQ-2 (M) -- the IPI send path is not IRQ-atomic: topology-lock deadlock + ICR pair tear

Evidence:

- `send_ipi_to_logical` (smp.rs:2477-2493) resolves the destination
  through `r02bi1_topology()` (smp.rs:410), which clones
  `R02BI1_FROZEN_TOPOLOGY` -- a `spin::Mutex` (smp.rs:394) -- and then
  writes the ICR pair `0x310` (ICR_HI dest) then `0x300` (ICR_LO
  vector, smp.rs:2489-2491). No `without_interrupts`, no per-CPU
  serialization.
- IF=1 sends exist: the deferred-IRQ drain legs run
  `unblock_thread_if_generation` -> `unblock_thread_inner_pred` ->
  `send_preemption_ipi` (sched/scheduler.rs:3454) while the drain
  executes at IF=1 (idle scheduler.rs:5099, reclaim
  cap/space.rs:1812).
- ISR-side senders exist: vector 252 `handle_pull_task_ipi` ->
  `enqueue_remote_ready` -> `send_preemption_ipi`
  (sched/scheduler.rs:1126) runs inside the interrupt gate; the timer
  tick reaches the same enqueue paths.
- Non-topology twins (`send_preemption_ipi` :2400-2418,
  `send_vcpu_kick_ipi` :2430-2457, `send_pull_task_ipi` :2463-2474)
  carry the same unguarded ICR_HI-then-ICR_LO pair.

Failure sequence (deadlock arm): CPU at IF=1 enters
`send_ipi_to_logical` -> holds `R02BI1_FROZEN_TOPOLOGY` mid-clone ->
vector 252 arrives -> handler -> `send_preemption_ipi` ->
`send_ipi_to_logical` -> spins on the topology mutex the preempted
send holds -> hardirq deadlock.

Failure sequence (tear arm): preempted send completed ICR_HI(dest=A)
but not yet ICR_LO -> ISR's own send writes ICR_HI(dest=B) + ICR_LO
(vec) -> returns -> outer send writes its ICR_LO(250) -> hardware
commits {dest=B, vector=250}: the preemption notification for A is
dropped while B takes a spurious yield IPI. Substituting the TLB
vector: the intended shootdown target never receives vector 251,
never acks, and is timed out into F-IRQ-3 quarantine.

Impact: lost remote wakes (bounded by the victim's next LAPIC tick
for 250, unbounded for a CPU parked with no near deadline), spurious
IPI deliveries, and wedged LAPIC-level deadlock; on the TLB path a
single tear converts into a permanent CPU quarantine.

Proposed fix: make the whole send body IRQ-atomic
(`without_interrupts` around resolve + spin + both ICR writes), or
serialize sends with a dedicated per-CPU lock taken at IF=0.

Confidence: high on the tear mechanism and the ISR-side sender;
frequency conditioned on IF=1 send frequency (drain unblocks are the
carrier).

### F-IRQ-3 (M) -- shootdown ack timeout permanently quarantines a transiently-slow live CPU

Evidence: `drive_shootdown`'s deadline wait breaks at
`TLB_ACK_DEADLINE_TSC` (500_000_000 cycles, ~150-250 ms, tlb.rs:95,
:684-699); on timeout every missing target goes through
`mark_tlb_cpu_offline` (tlb.rs:707-711 -> :379): the
`QUARANTINED_TLB_CPUS` bit is OR-ed and the `ONLINE_TLB_CPUS` bit
cleared. The quarantine is one-way -- no re-onboard/clear path
exists. Target masks for all later shootdowns derive from
`ONLINE_TLB_CPUS` (tlb.rs:505-506, :579-582), so the evicted CPU is
never shot down again; its ACTIVE/PENDING records deliberately stay
(the doc comment: "a wedged CPU can still be executing the root").

Failure sequence: CPU enters a long IF=0 critical section (deep
lock queue, or a serial-print burst -- COM1 at 115200 baud emits
~11.5 KB/s, so ~3 KB of prints inside one hold already exceeds the
deadline) -> an unmap's shootdown IPI arrives -> the CPU cannot ack
inside 500M cycles -> initiator times it out and quarantines it ->
the CPU resumes its IF=0 section fully alive but is now permanently
excluded from every future shootdown while still running threads on
its recorded vspace roots.

Impact: permanent stale-translation exposure on a live CPU -- pages
unmapped and retyped/reused elsewhere stay reachable through its
TLBs; the F-TLB-5 fail-closed design ("wedged CPU no longer poisons
every unmap") degrades to fail-open for exactly the CPU it evicted.
Unlike a genuinely wedged AP, nothing forces the quarantined CPU off
its stale root.

Proposed fix: bounded quarantine with a resync protocol (the CPU
clears its stale state and re-registers on first contact), or a hard
halt of the evicted CPU rather than silent exclusion, or a per-CPU
"needs full reload" sticky flag consulted on every future CR3
install.

Confidence: high on the one-way-eviction mechanism; conditioned on a
live CPU exceeding the ack deadline.

### F-IRQ-4 (m) -- IRQ line 0 is bindable and collides with the LAPIC timer vector

Evidence: `SYS_INTERRUPT_BIND` validates a singleton cap and
`irq < MAX_IRQ_LINE` (mod.rs:~4679) but never refuses `irq == 0`.
`vector = IRQ_BASE + irq` gives 32, and `configure_irq_shaped(0, 32,
...)` programs IOAPIC RTE 0 to deliver vector 32 -- which the
dispatch maps to `timer::timer_tick()` (idt.rs:189), not to
`trigger_hardware_interrupt`. The PIC cannot deliver it (masked at
mod.rs:248), but the IOAPIC line can.

Failure sequence: broker mints an Interrupt cap on line 0 -> domain
binds it -> RTE 0 armed -> every assertion on line 0 injects a
phantom `timer_tick` (tick accounting, preemption, and the
early-fire debug face at scheduler.rs:2374) while the bound
notification starves because deliveries never reach the
notification-queue arm.

Impact: scheduler-clock corruption plus a dead binding; the vector
namespace collision is silent.

Proposed fix: refuse `irq == 0` (and any vector the kernel owns) at
the bind door, symmetric with the `MAX_IRQ_LINE` bound.

Confidence: high on the missing gate and the dispatch collision;
conditioned on a minted line-0 cap existing.

### F-IRQ-5 (m) -- delivery vectors 168-249 and 255 have not-present IDT gates

Evidence: the IDT wires stubs for exceptions 0-31, IOAPIC lines
32-151, the MSI band 152-167, and system vectors 250-254; everything
else holds `IdtEntry::missing()` (P=0). The LAPIC's own spurious
vector is programmed as 255 (SVR `| 0xFF` at smp.rs:1985 and
smp.rs:2219), so the architecturally real spurious delivery -- plus
any stray LAPIC delivery on 168-249 -- vectors through a
not-present descriptor.

Failure sequence: LAPIC raises vector 255 (task-priority masking
races and EOI-with-pending make spurious deliveries legal hardware
behavior) -> #GP on the P=0 gate -> `general_protection_handler` ->
serial print + `halt_loop` -> the CPU halts silently.

Impact: silent whole-CPU loss; the kernel programs the vector that
kills it.

Proposed fix: a vector-255 handler that EOIs and returns, and a
catch-all stub for 168-249 that journals and EOIs.

Confidence: high on the missing gates; conditioned on a stray
delivery actually occurring.

### F-IRQ-6 (m) -- mask-on-arrival loses edges and starves shared lines

Evidence: the 33..=151 arm masks the RTE before queueing
(idt.rs:197, `let _ = super::ioapic::mask(irq)`); re-arm happens only
in `SYS_IRQ_ACK` (`ioapic::unmask`, mod.rs:~6390). An edge-triggered
RTE does not latch assertions while masked, so every edge between
the ISR mask and the driver's ack is silently dropped. Keyboard
IRQ1/serial IRQ4 are armed edge-shaped and unmasked at boot
(mod.rs:264-266) and `RteShape::fixed` is edge; authored shapes may
be level. Two corollaries: (a) the boot-armed lines with no binding
self-disarm permanently on their first edge (masked with no consumer
ever acking); (b) the per-line singleton dedupe
(`bound.irq == irq`, mod.rs:~4767) means a second device sharing a
GSI can never bind, and one bound sharer's ack-pending masks the
line for every sharer.

Failure sequence: bound serial line delivers char A -> ISR masks RTE
-> chars B,C arrive while masked -> dropped by the IOAPIC -> driver
acks -> unmask -> only the next fresh edge delivers.

Impact: silent input/interrupt loss for edge bindings; level
bindings are the mechanism's correct case; shared INTx is excluded
by construction (singleton) rather than fan-out.

Proposed fix: EOI-and-leave-unmasked for edge bindings (mask only
level lines), or document + count dropped edges.

Confidence: high on the masked-edge drop semantics and the singleton
bound; frequency conditioned on back-to-back edge arrivals during
ack latency.

### F-IRQ-7 (m) -- locked `serial_println!` inside interrupt-gate exception handlers

Evidence: `general_protection_handler` emits `[#GP DEBUG]` via
`serial_println!` first (interrupts.rs:482) and `page_fault_handler`
emits `[#PF DEBUG]` (:557) before the usercopy-redirect recovery
leg; the macro takes `SERIAL` (`spin::Mutex`, serial.rs:35) around
the whole `write!`. #GP/#PF/#UD run on the faulting stack (no IST)
with IF=0, and exceptions are synchronous -- one raised by code
executing inside a `SERIAL` hold (any caller's format machinery, or
a nested fault in the handler itself) re-enters a `SERIAL.lock()`
the same CPU already holds -> spins forever.

Impact: a diagnosable fault becomes an unwedgable CPU hang upstream
of the recovery path; the emergency-write machinery (used by
NMI/#MC/#DF) exists precisely for this class.

Proposed fix: the exception handlers' diagnostic prints go through
`emergency_write`/`emergency_write_str` like the IST handlers'.

Confidence: high on the deadlock shape; conditioned on a fault
inside a serial hold.

### F-IRQ-8 (n) -- non-topology TLB IPI sender writes a bare ICR_LO (missing Level-Assert)

Evidence: `send_tlb_shootdown_ipi_apic` (tlb.rs:441-449,
`#[cfg(not(feature = "r02b-i1-logical-topology"))]`) writes
`lapic[0x300] = TLB_IPI_VECTOR` (0xFB) with no `0x0000_4000`
Level-Assert bit; every sibling sender writes `0x0000_4000 | vector`
(smp.rs:2411, :2445, :2467, :2490). xAPIC ICR requires Level=Assert
for non-shorthand fixed delivery; Level=0 is reserved to INIT
de-assert.

Impact: on a LAPIC that enforces the Level field the shootdown IPI
is dropped on the floor -> every remote ack times out -> mass
quarantine (F-IRQ-3 compounds it).

Proposed fix: `0x0000_4000 | TLB_IPI_VECTOR` like the siblings.

Confidence: high on the spec deviation; reachability conditioned --
the non-topology build arm is compiled out by default.

### F-IRQ-9 (n) -- LAPIC one-shot reprogram order charges the new interval to a stale early fire

Evidence: `set_oneshot` stores `LAST_ONESHOT_US[cpu]` = the new
interval (mod.rs:128) before `lapic_set_oneshot` runs; inside it the
LVT is unmasked (`lapic_write(0x320, 32)` smp.rs:790) ~9 lines
before the new initial count (`lapic_write(0x380, ...)` :799), so
between the two writes the timer still counts down on the previous
arm. `set_oneshot(0)` has the mirror window: the 0-store precedes
the mask write.

Failure sequence: CPU re-arms a still-counting timer -> old count
hits zero inside the unmask/count window -> early vector-32 ->
`timer_tick` charges `elapsed = last_oneshot_us` = the NEW interval
(scheduler.rs:2341) -> `local_ticks`/published `sched_now_us`
overcharge (adjacent to F-SCHED-7's programmed-interval defect;
different site).

Impact: scheduler clock runs fast by up to one armed interval per
early fire.

Proposed fix: write the initial count before unmasking the LVT, and
store `LAST_ONESHOT_US` after the arm sequence.

Confidence: high on the ordering; conditioned on an early-fire
landing in the ~10-instruction window.

### F-IRQ-10 (n) -- torn RTE reprogram window + dead `send_ipi` trait stub

Evidence: (a) `configure_irq_shaped` writes the RTE high dword then
the low dword (ioapic.rs:165-166) with no pre-mask -- an assertion
between the writes rides a torn RTE (new dest, old vector/mask);
callers that re-shape a live line get one misdelivered edge per
reprogram. (b) `arch::x86_64::mod`'s `ArchLayer::send_ipi` is a
documented no-op stub (mod.rs:164, "Will be implemented properly in
Phase 3") -- any future caller routed through the trait loses the
IPI silently.

Impact: (a) one misdirected/dropped delivery per in-flight reprogram;
(b) silent IPI loss at the abstraction seam.

Proposed fix: (a) mask the line before rewriting either dword;
(b) panic or route through `send_ipi_to_logical`.

Confidence: high on both mechanisms; both bounded/small.

## Coverage / limitations

Deep-walked (the 15-file census, 24,928 lines):

| File | Lines | What was walked |
|------|-------|-----------------|
| kernel/src/arch/x86_64/idt.rs | 571 | stub push order, InterruptFrame layout, every dispatch arm (32, 33-151, 152-167, 250-254), IDT wiring (GATE_INTERRUPT, IST) |
| kernel/src/arch/x86_64/interrupts.rs | 936 | NMI/#DF/#MC/#GP/#PF/#NM/#UD + usercopy-redirect + halt_loop + without_interrupts/interrupts_enabled |
| kernel/src/arch/x86_64/smp.rs | 2562 | LAPIC enable/SVR, calibrate, setup_local_timer, lapic_set_oneshot, all four IPI senders + send_ipi_to_logical, INIT/SIPI ICR, AP registration |
| kernel/src/arch/x86_64/ioapic.rs | 208 | IOREGSEL/IOWIN pairing, IOAPIC_LOCK + without_interrupts, configure_irq_shaped write order, mask/unmask RMW, MAX_IRQ_LINE |
| kernel/src/arch/x86_64/timer.rs | 108 | PIT ch0/ch2 init, TICKS, timer_tick EOI-before-work |
| kernel/src/arch/x86_64/syscall.rs | 1310 | IA32_FMASK, syscall_entry swapgs/cld/frame legs, sysretq window, F-22-12 claim |
| kernel/src/arch/x86_64/mod.rs | 278 | init ordering (pic::disable before timer::init), boot RTE arms, last_oneshot_us, send_ipi stub |
| kernel/src/arch/x86_64/pic.rs | 30 | 8259 mask-off |
| kernel/src/mm/tlb.rs | 1201 | full shootdown protocol: publish seqlock, drive/ack/deadline/quarantine, senders, fixture paths |
| kernel/src/mm/tlb_protocol.rs | 237 | request/state/ack surfaces |
| kernel/src/mm/tlb_targets.rs | 70 | target-mask computation |
| kernel/src/syscall/abi.rs | 1628 | BOUND_INTERRUPTS, PENDING_IRQ_DELIVERIES, drain/evict/reap/unbind, MSI vector/route lifecycle, irq_ack/msi_rearm authority |
| kernel/src/syscall/mod.rs | 9408 | SYS_INTERRUPT_BIND/SYS_IRQ_ACK/SYS_IRQ_CONTROL door legs, trigger_hardware_interrupt, drain call sites |
| kernel/src/sched/scheduler.rs | 6082 | IPI send sites (3454, 4024, 4953-5168, 5985-6082), idle halt protocol, yield/block IF discipline, tick charge + lock-fail rearm |
| kernel/src/platform/interrupt.rs | 299 | InterruptRouter, RteShape/authored config model |

Enumerated only (not census-counted): kernel/src/acpi/madt.rs (1160
lines; IOAPIC/LAPIC/NMI entries + override decode), cap/space.rs
(claim/reclaim regions; BOUND_INTERRUPTS carrier),
platform/wiring.rs, context.rs switch path, main.rs init/idle,
vm.rs + svm.rs (VMRUN IF window, kick senders), serial.rs +
framebuffer.rs (print-macro IF pairing).

Boundaries honored: F-TLB-1..8 / HN-1..12 (tlb-liveness) and
F-SCHED-4..9 (sched-smp-timer) are NOT re-reported -- F-IRQ-1/2 are
the same lock/ICR mechanism family on the IRQ/IPI-plane locks
(BOUND_INTERRUPTS, R02BI1_FROZEN_TOPOLOGY, the shootdown ICR pair),
which those audits did not cover.

## Honest negatives

- HN-IRQ-1: the common stub's push order and `InterruptFrame`
  field layout agree (vector+errcode then 15 GPRs); swapgs is
  symmetric on the CS-RPL check both directions; `cld` on entry
  (F-22-11).
- HN-IRQ-2: every IOAPIC select->window pair runs inside
  `without_interrupts` + `IOAPIC_LOCK` (the F-ARCH-1-5 invariant) --
  configure, mask, and unmask alike.
- HN-IRQ-3: the deferred-delivery discipline is sound -- no ISR takes
  CAP_SPACE/THREADS (F-EXPIRQ-REV-3); `PENDING_IRQ_DELIVERIES` sets
  the flag after the push (Release) and the drain swaps under
  `without_interrupts`.
- HN-IRQ-4: NMI/#MC/#DF handlers are lock-free `emergency_write` +
  `halt_loop`; NMI on IST in the swapgs->sysretq window performs no
  gs-relative access (F-22-12 verified).
- HN-IRQ-5: every raw `sti`/`cli` site is `was_enabled`-paired --
  the serial/framebuffer print macros, `without_interrupts`,
  `restore_interrupts`, the reclaim/AP thread entries, and the
  `sti;hlt` idle pair are all correct.
- HN-IRQ-6: EOI ordering is correct per class -- INTx mask->queue->
  EOI stops level re-assert storms; MSI queue->EOI; vectors 250/252
  EOI-then-work; 251 acks after the CR3 reload and before EOI.
- HN-IRQ-7: the shootdown handler's ack ordering is sound -- odd-
  sequence bail, state re-verify after the field reads, mask-bit
  gate, `mov cr3` before `acknowledge_local`, and id-scoped acks
  that cannot complete a successor request (the F-TLB-2 heal
  verifies at this tip).
- HN-IRQ-8: senders gate on `online_cpus_mask`/`ONLINE_TLB_CPUS` --
  no broadcast-to-offline-CPU path; MSI band alloc/free/orphan/
  quiesce lifecycle and the `same_entry` eviction predicate verify.
- HN-IRQ-9: send-failure and target-hang bounds exist -- the
  mid-loop send failure publishes `Faulted` before erroring
  (F-TLB-3), the ack wait is TSC-deadline + spin backstop (F-TLB-5),
  and INIT/SIPI delivery spins are retry-bounded.
- HN-IRQ-10: the PIT cannot double-source ticks -- `pic::disable`
  masks both 8259 ports before `timer::init` arms channel 0
  (mod.rs:248 < :252) and IOAPIC line 0 is unprogrammed at boot
  (modulo F-IRQ-4's bound-line-0 door).
- HN-IRQ-11: the idle halt protocol is the healed F-SCHED-1 shape --
  `sti` immediately followed by `hlt` inside the disabled window
  (scheduler.rs:5128-5186); pull-IPI send precedes the recheck.
- HN-IRQ-12: `irq == 0` aside, the bind door's gates are sound --
  singleton-line refusal, `MAX_IRQ_LINE` bound, badge-0 typed error,
  dedupe, and RTE rollback on `configure_irq_shaped` failure all
  verify.

## Recommended fix order

1. F-IRQ-1 -- `without_interrupts` around every thread-side
   `BOUND_INTERRUPTS` acquisition (registry guard class).
2. F-IRQ-2 -- IRQ-atomic IPI send body (topology lock + ICR pair).
3. F-IRQ-3 -- quarantine resync or forced halt of the evicted CPU.
4. F-IRQ-7 -- exception-handler prints via `emergency_write`.
5. F-IRQ-5 -- vector-255 + 168-249 catch-all handlers.
6. F-IRQ-6 -- edge-line policy (EOI-no-mask) or counted drops.
7. F-IRQ-4 -- `irq == 0` refusal at the bind door.
8. F-IRQ-9 -- count-then-unmask reprogram order.
9. F-IRQ-8 -- Level-Assert bit on the non-topology sender.
10. F-IRQ-10 -- pre-masked RTE rewrite + real `send_ipi` stub.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_audit_irq_ipi`
  (green pins + red-by-design `defect_*` pins per lane contract).
- `bash tools/check-abi-freeze.sh` -- PASS required (record-only
  window, no frozen-surface bytes).
- `rustfmt --edition 2021` on the pin file; US-ASCII on every
  authored file.
- Records-window check: `git diff --name-only BASE..LANE_HEAD`
  confined to docs/findings/tracker/pin/lib.rs/.gitignore/evidence/
  sidecar.

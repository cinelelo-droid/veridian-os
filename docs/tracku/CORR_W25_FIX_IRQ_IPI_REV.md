# CORR-W25-FIX-IRQ-IPI-REV -- corrective leg for rev-w25-fix-irq-ipi

Lane `corr-w25-fix-irq-ipi-rev`, branch `corr/w25-fix-irq-ipi-rev`,
PR base `wave1/integration`. Branched off the wave1/integration tip
`68ae03710` (which carries the review merge itself -- PR #781,
`rev-w25-fix-irq-ipi`).

Review doc: `docs/tracku/reviews/w25-fix-irq-ipi.md`
(verdict REVISE -- 0c/0M/1m/2n). This lane heals F-IIRQ-REV-1,
F-IIRQ-REV-2, and F-IIRQ-REV-3 -- all three open production
findings.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_fix_irq_ipi_rev.rs` (8 tests).
Sidecar:
`kernel/logs/solo-integration/corr-w25-fix-irq-ipi-rev.cmd.txt`;
gate logs `kernel/logs/corr-w25-fix-irq-ipi-rev/`.

## F-IIRQ-REV-1 (m) -- locked serial_println! inside exception handlers

The F-IRQ-7 emergency-write conversion stopped at #GP/#PF/#NM:
thirteen exception handlers (#DE/#DB/#BP/#OF/#BR/#UD/#TS/#NP/#SS/
#MF/#AC/#XM/#VE) plus `park_faulted`, `unhandled_interrupt`, and
`usercopy_recovery_self_test` still printed through the locked
`serial_println!` -- ~40 sites. A synchronous fault inside a SERIAL
hold (or nested inside one of those prints) deadlocks with the
console lock held; under #NMI-class re-entry the lock is never
released.

Heal: every surviving site converted to the lock-free
`emergency_write_str` / `emergency_write_hex` /
`emergency_write_dec` path -- the same idiom the F-IRQ-7 #GP/#PF
legs use. The `#UD` 22-print register box became a flat emergency
sequence emitting the identical register set. All observable
markers are verbatim (`[EXCEPTION] #XX`, `[USERFAULT]`, `[INT]
Unhandled interrupt vector `, `[B011]`, `[#GP DEBUG]`, `[#PF
DEBUG]` -- including the spaces inside them). Comment text that
named the macro was reworded -- the defect pin counts any
`serial_println` under a handler signature, comments included --
and zero `serial_println` text survives anywhere in
interrupts.rs.

Verified by `corr_rev1_exception_prints_lockfree` +
`corr_rev1_ud_dump_faithful`; the review pin's
`defect_m_iirq_rev1_locked_exception_prints` is green at the
lane head.

## F-IIRQ-REV-2 (n) -- unbounded ICR-idle spin in the TLB sender

`send_tlb_shootdown_ipi_apic` (tlb.rs) spun
`while lapic.add(0x300 / 4).read_volatile() & (1 << 12) != 0 {}`
with no bound -- inside the lane's own `without_interrupts` wrap,
so a wedged delivery-status bit parked the CPU at IF=0 forever,
which wedges the whole shootdown protocol (every waiter spins on
this CPU's ack).

Heal: the send gates on the shared bounded `icr_wait_idle`
(smp.rs, widened to `pub(crate)` for the mm::tlb caller). On
timeout the send is dropped and counted on `ICR_DELIVERY_TIMEOUTS`
(the wedge log prints there); the shootdown's own ack wait then
fails honestly as `TimedOut` instead of hanging the CPU at IF=0.
The `0x0000_4000 | TLB_IPI_VECTOR` Level-Assert write pair inside
`without_interrupts` is unchanged -- F-IRQ-8's heal rides on.

Verified by `corr_rev2_tlb_sender_bounded`; the review pin's
`defect_n_iirq_rev2_tlb_sender_unbounded_spin` is green at the
lane head.

## F-IIRQ-REV-3 (n) -- IRQ_LINE_LEVEL store before the masked hold

`configure_irq_shaped` (ioapic.rs) stored the new trigger shape
into `IRQ_LINE_LEVEL` before taking `IOAPIC_LOCK` + masking the
line. A runtime re-shape of a live unmasked line left a window
where an ISR consulted the new shape while hardware still
delivered under the old RTE (or the old shape under the new,
depending on which side of the store the delivery landed).

Heal: the `IRQ_LINE_LEVEL[irq].store(..., Ordering::Release)`
moved inside the `without_interrupts` + `IOAPIC_LOCK` hold, after
the pre-mask write (`current | (1 << 16)`) and before the RTE
hi->lo pair. The record now flips only while the line is provably
masked: a delivery before the pre-mask sees the old record under
the old RTE (correct), and no delivery is possible while masked,
so record and RTE flip together. The `line_is_level` consult side
keeps its `Ordering::Acquire` load.

Verified by `corr_rev3_level_record_inside_hold`; the review
pin's `defect_n_iirq_rev3_line_level_before_mask` is green at
the lane head.

## Discipline kept

- Zero edits to the review pin, the audit pin, and the fix pin
  (frozen surfaces, asserted byte-identical inside the lane
  window by `corr_defect_pins_verbatim` + `corr_window_scope`).
- The findings ledger rows F-IIRQ-REV-1..3 were updated in place
  (assignee cell `corr pending` -> `corr-w25-fix-irq-ipi-rev`);
  status stays OPEN -- the integrator flips to MERGED.
- The review doc delta is append-only: a
  `## Corrective addendum (corr-w25-fix-irq-ipi-rev)` section
  at END carrying the CLOSED table; zero edits to the findings.
- Production bytes are confined to the granted four files:
  `kernel/src/arch/x86_64/{interrupts,ioapic,smp}.rs` +
  `kernel/src/mm/tlb.rs`.
- The census cells on the review pin drift at this lane's head
  (TRACK-U rows +1, pub mod decls +1, kernel/src loc +~140);
  their re-aim rides the freeze commit, tagged
  `Re-aim (corr-w25-fix-irq-ipi-rev)`, outside the frozen
  LANE_FORK..LANE_HEAD window.
- Authored surfaces are US-ASCII (`--` for dashes).

## Gates

Ran verbatim per the lane contract; tails are in the sidecar
`kernel/logs/solo-integration/corr-w25-fix-irq-ipi-rev.cmd.txt`
and full logs under `kernel/logs/corr-w25-fix-irq-ipi-rev/`:

- `cargo test --lib r_corr_w25_fix_irq_ipi_rev` -- 8/8 green.
- `cargo test --lib r_rev_w25_fix_irq_ipi` -- 19/19 green at this
  lane's head: the three `defect_*_iirq_rev*` pins flipped and the
  census cells ride the re-aimed live values.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo check -p veridian-kernel --target x86_64-unknown-none`
  -- clean (also under `--features r02b-i1-logical-topology`,
  which the TLB sender does not build on).
- `rustfmt --edition 2021 --check` on the pin module -- clean.

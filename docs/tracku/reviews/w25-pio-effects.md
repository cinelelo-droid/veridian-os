# w25-pio-effects -- effect-before-retire audit (records only)

Lane `w25-audit-pio-effects` at wave1/integration merge base
`42083ca8f`. Companion audit doc: `docs/audits/AUDIT-PIO-EFFECTS-W1.md`
(retire model, full leg-by-leg coverage table, device surface table).
Pin module: `kernel/tests/r01a-host/src/r_audit_pio_effects.rs`.

## Coverage table

| set | files | lines |
|---|---|---|
| `vmm_smoke/src/linux_leg.rs` | 1 | 34,730 |
| `vmm_smoke/src/virtio/{pci,queue,blk,net,console,rng,vsock}.rs` | 7 | 6,986 |
| `vmm_smoke/src/boot/{pit,rtc,pic,pcihost,uart16550,ioapic_guest,hpet,consumer,eoi_bus,smp}.rs` | 10 | 5,424 |
| `kernel/src/{vm.rs,cap/space.rs,arch/x86_64/vmxrun.rs}` | 3 | 23,268 |
| **total** | **21** | **70,408** |

## Lexical totals (recounted live at the pin point)

| needle | count |
|---|---|
| **lines** | **70408** |
| `vcpu_reg_write` | 16 |
| `vcpu_reg_read` | 57 |
| `vcpu_sreg_write` | 9 |
| `vcpu_sreg_read` | 76 |
| `vm_inject_interrupt` | 29 |
| `gmem_map` | 27 |
| `gmem_unmap` | 10 |
| `io_read(` | 19 |
| `io_write(` | 19 |
| `.take(` | 54 |
| `unsafe {` | 201 |
| `.expect(` | 10 |
| `panic!` | 0 |
| `unreachable!` | 3 |
| `wrapping_` | 150 |
| `saturating_` | 68 |
| `checked_add` | 36 |
| ` as u64` | 430 |
| `forbid(unsafe_code)` | 12 |

## Findings

| id | sev | verdict class | site | shape |
|---|---|---|---|---|
| F-PE-1 | n | CONFIRMED (residual ordering note on a healed defect) | linux_leg.rs:22859-23370 | The F-VR-5 `w25in_stage` journal is intact (:13212 decl, :22872 consult, :23361 arm, :23369 clear) and all ten consuming reads keep seats inside the guarded window. Residual: the consult is unreachable under current semantics -- the writeback refusal takes `break` at :23367, ending the run loop, so no second `in` exit ever re-presents at the (port,size,rip) key. The writeback failure's real consequence at this head is the *lost reply* (device state consumed, guest sees stale RAX, run ends at the kernel-advanced RIP), not a replayed drain -- F-VR-5's stated mechanism is precluded by the `break`. The journal remains correct defense-in-depth should a later leg make writeback failure non-fatal. |
| F-PE-2 | n | CONFIRMED (ordering, unproven-to-plausible trigger) | linux_leg.rs:23440-23442 | `efer = p1` commits the userspace shadow BEFORE `vcpu_sreg_write(vcpu_cptr, VCPU_SREG_EFER, p1)`; a refused door leaves the shadow claiming an EFER the CPU image never took, and `rdmsr` serves the diverged shadow via `unwrap_or(efer)` at :23493. SVM backend writes the VMCB here, so this refusal class is more plausible than a GPR write failure. |
| F-PE-3 | n | CONFIRMED (ordering, silent) | linux_leg.rs:23459-23479 | `fs_base = p1` and `gs_base = p1` commit shadows while the matching `vcpu_sreg_write` results are discarded with `let _` -- a refused door is dropped without even the diagnostic print the EFER arm has. Same divergence class as F-PE-2, worse observability. |
| F-PE-4 | n | CONFIRMED (ordering, reachable refusal, census-only consequence) | linux_leg.rs:~24526-24563 | In the HALT/PAUSE wake arm, `park.pit2.take_irq0()`, `*park.tick_credit = 0`, and `park.pic.raise_line(PIC_IRQ_PIT)` commit BEFORE the fallible `vm_inject_interrupt(vm_cptr, vec)` gate. A refused inject (InjectOccupied is a real refusal: an occupied staged_inject/pending_vector slot) leaves the ch0 pulse drained while its ioapic-latched source still delivers on the next poll -- tick accounting diverges but no interrupt is lost. Sibling `take_*` drains are correctly gated behind `.is_ok()`. |
| F-PE-5 | n | CONFIRMED (partial-retire nit) | linux_leg.rs:23501-23521 | `rdmsr` retires in two fallible steps: `vcpu_reg_write(RAX, v & 0xffff_ffff)` commits before `vcpu_reg_write(RDX, v >> 32)`. A refusal between them leaves EAX written and EDX stale -- an effect committed ahead of the second half of the retire. |
| F-PE-6 | n | CONFIRMED (partial-retire nit) | linux_leg.rs:23390-23393 | CPUID retires RAX,RBX,RCX,RDX as a short-circuit `&&` chain of four fallible writes -- a mid-chain refusal leaves a partially-written result set before `break`. No state consumed; replay-safe; granularity nit only. |

**Verdict: 0C/0M/0m/6n** -- the family's two heads (F-VR-5 PIO `in`,
F-VD-2 MMIO write) are healed at the pin point; every residual is a
recorded ordering note with a structural or rare trigger and a bounded
consequence.

## Self-audit (20 random verdicts re-verified)

Sampled 20 leg/device classification cells at random against the
sources (the consume/apply calls, the `&self` receivers, the ordering
between effect sites and the retire doors); re-verified against
`git show 42083ca8f:<file>` hunks. Withdrawals: 0 of 20.

## Honest negatives

- Every GPR writeback (RAX/RBX/RCX/RDX) is infallible on all current
  backends; refusal classes that exist (VcpuDying/VcpuNotParked/cap
  shape) break the next `vcpu_run` too -- unproven trigger, recorded.
- `out` legs cannot form the family ordering: there is no fallible
  leg-level retire after the device effect (RIP was advanced
  kernel-side before the exit was reported).
- NPF doorbell service consumes `pop_avail` state only after the lazy
  `gmem_map` commits, and the faulting write retires silently into the
  mapped page on re-execution -- service-before-retire is sanctioned by
  the decode/map/service ordering, verified per device arm.
- No hypercall leg exists: VMCALL folds kernel-side via
  `exit_advances_rip` (vmxrun.rs:1524) and surfaces only through
  `Unknown`/default arms, which carry no device effects.

## Checked-and-clean surfaces

See the coverage table in `docs/audits/AUDIT-PIO-EFFECTS-W1.md` -- every
leg in the dispatch match is classified there, including all clean ones
(CPUID/rdmsr pure computes, TIMER/KICK census, EXTERNAL_INTERRUPT
sample, Eoi-exit ioapic.eoi, exception delivery, staged-inject drain,
shutdown/default arms).

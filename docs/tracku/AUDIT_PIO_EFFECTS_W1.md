# AUDIT-PIO-EFFECTS-W1 -- lane card

Lane `w25-audit-pio-effects`, branch `lane/w25-audit-pio-effects`,
record-only exhaustive audit of the effect-before-retire defect family
(F-VR-5 class) across every VMM interception leg and the virtio device
models, pinned at wave1/integration merge base `42083ca8f` -- zero
production bytes authored.

## Artifacts

- Audit doc: `docs/audits/AUDIT-PIO-EFFECTS-W1.md`
- Findings: `docs/tracku/reviews/w25-pio-effects.md`
- Pins: `kernel/tests/r01a-host/src/r_audit_pio_effects.rs`
- TRACK-U: `| audit-pio-effects |` (END row)
- Sidecar: `kernel/logs/solo-integration/audit-pio-effects.cmd.txt`
- Evidence: `kernel/logs/audit-pio-effects/`
  (`leg-table.txt`, `consuming-sites.txt`, `retire-reachability.txt`)

## Verdict

**0C/0M/0m/6n.** Both family heads are healed at the pin point:
F-VR-5's PIO `in` leg carries the `w25in_stage` replay journal
(consult :22872 / arm :23361 / clear :23369 around the fallible
`vcpu_reg_write(VCPU_REG_RAX)` at :23365), and F-VD-2's
`w11_mmio_service` staged-write ordering is intact (device effects
land only behind the GPR + `vcpu_reg_write(RIP)` retire). Every
interception leg classified on consume/commit/replay axes -- the
`out` leg has no leg-level fallible retire at all, the inject/ACK
paths hold consume-after-commit (F-W16XI-REV-1) everywhere, and no
hypercall leg exists (VMCALL folds kernel-side). Findings are six
n-class records: F-PE-1 the journal consult is unreachable under
`break`-on-writeback-failure (the replay the journal guards cannot
re-present; the failure's real consequence is a lost reply, not a
re-drain); F-PE-2 `efer = p1` shadow commits before the fallible
`vcpu_sreg_write(EFER)` door; F-PE-3 `fs_base`/`gs_base` shadows
commit with `let _`-discarded sreg writes; F-PE-4 the HALT wake arm
drains `pit2.take_irq0()` + credit + `pic.raise_line` before the
`vm_inject_interrupt` gate; F-PE-5 rdmsr two-step RAX/RDX partial
retire; F-PE-6 CPUID four-step partial retire. GPR writebacks are
infallible on all current backends -- triggers structural, recorded
honestly.

## Gates

Own-module pins (`--lib r_audit_pio_effects`), rustfmt on the pin
file, `tools/check-abi-freeze.sh`, US-ASCII scan -- verbatim tails
in the sidecar.

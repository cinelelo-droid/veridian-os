# w25-irq-delivery-fixes -- F-IRQ-6 + F-IRQ-7 closures

Lane: `feat/w25-irq-delivery-fixes` off `origin/wave1/integration`
tip `353e7add7`. Closes the two open defects of
`feat/ext-interrupt-correctness` (merged `c57912473`; defect pins +
witnesses `kernel/tests/r01a-host/src/r_ext_interrupt_correctness.rs`
i2/i4; report `docs/tracku/EXT_INTERRUPT_CORRECTNESS.md`, which
stands verbatim -- closures record here). Host pins:
`kernel/tests/r01a-host/src/r_w25_irq_delivery_fixes.rs`. Sidecar:
`kernel/logs/solo-integration/w25-irq-delivery-fixes.cmd.txt`; logs:
`kernel/logs/w25-irq-delivery-fixes/`.

## F-IRQ-6 -- the level-trigger EOI -> IOAPIC bridge

**Defect.** A guest `wrmsr(0x80b)` / MMIO `0xfee0_00b0` write
retired the in-service vector inside the kernel's Local-APIC model
but reported `VmExit::Unknown` with a zeroed payload. The VMM's
IOAPIC model never learned an EOI happened, so remote-IRR for
level-triggered lines stayed set forever: a line re-asserted while
the IRQ was in service could never retrigger (the bridge was also
why `VmExit::Unknown` over-delivered noise that could not be told
apart from a real EOI).

**Base witness** (`products-base.log`): `F-IRQ-6 missing level EOI
bridge: 3 states; 3 transitions; 1 violations` -- "I2
still-asserted level did not retrigger at EOI".

**Fix.** `kernel/src/guest_apic.rs`: `Local::eoi()` returns
`Option<u8>` -- the retired vector or none. `vm/guest_apic_runtime.rs`:
the 0xb0 arm captures it; a completed EOI returns the new
`VmExit::Eoi { raw, vector }`, encoded onto the existing UNKNOWN
exit kind with the vector in p1 -- the payload register the plain
Unknown arm always zeroed. Wire-identical kind+p0, so the frozen
ABI is untouched. The VMM-side model gains `boot::eoi_bus` (the
shared IN_SERVICE stack + a bounded EOI FIFO): every LAPIC take
path enters service, the x2APIC `LAPIC_EOI` write retires+issues,
and the leg applies each EOI to `IoApic::eoi(vector)`, which clears
remote-IRR and re-resolves the pin -- a still-asserted level line
retriggers; a deasserted one stays retired. `IoApic::deassert_line`
exposes the line drop for the witness.

**Healed closure.** `F-IRQ-6 missing level EOI bridge: 4 states; 3
transitions; 0 violations` -- the defect pin re-anchored (Re-aim tag
in i2) and un-ignored.

## F-IRQ-7 -- door recipient per-destination isolation

**Defect.** `vm_inject_interrupt` latched one VM-level
`pending_vector` every run-arm consume could take. An IOAPIC
physical-destination commit aimed at vCPU 1 leaked through vCPU 0's
door whenever 0 ran first -- the broadcast gave every sibling a
window on a vector that was never theirs.

**Base witness**: `F-IRQ-7 legacy VM door destination: 1527
states; 1552 transitions; 26 violations` -- "I4 IOAPIC physical
destination leaks through broadcast VM door".

**Fix.** The frozen ABI gives row 56 (`vm_inject_interrupt`) no
destination argument, so the designation rides `SYS_VCPU_KICK`
(row 76) -- the only vCPU-addressed event door. Its epilogue
stores the kicker's `table_slot` into the new
`irq_injection.inject_dest` (`AtomicU8`, `INJECT_DEST_NONE` when
idle). `inject_interrupt` consumes the hint into the new
`pending_dest: Option<usize>` beside `pending_vector` -- so the
door must read the hint BEFORE calling `inject_interrupt` (the
consume order is load-bearing and pinned). The door's staged-commit
loop skips `vector >= 32` commits aimed at a different
`table_slot`; every run-arm consume (VMX, SVM fold, ModelOnly)
leaves a sibling-designated latch for its owner, and the VMX
tail-full relatch restores the designation verbatim.
Undesignated commits (`pending_dest == None`) keep broadcast
semantics -- legacy callers are unchanged. The leg now designates:
`vcpu_kick(ioapic_dest_cptr(ioapic.dest_of(pin), bsp))` before each
IOAPIC-drain inject, `vcpu_kick(vcpu_cptr)` before LAPIC
self-commits. `SmpBootstrap::target()` exposes the cptr the kicks
need.

**Healed closure.** `F-IRQ-7 legacy VM door destination: 1563
states; 1562 transitions; 0 violations` over 26 fired
edges -- the destination is isolated, no delivery was lost.

## kernel/src surface (the grant)

Exactly five files: `vm.rs` (fields + encode arm + consumes +
epoch reset + kick clears), `arch/x86_64/vmxrun.rs` (consume gate +
relatch restore), `cap/space.rs` (the `let dest` read, staged
skip, `vcpu_kick` store), `guest_apic.rs` (`eoi() -> Option<u8>`),
`vm/guest_apic_runtime.rs` (EOI exit + `sleeping` dest-gate).
Zero bytes in `shared/`, `libveridian/`, `init/`, `pm/`, `tools/`;
`abi-freeze` passes -- `Eoi` reuses the UNKNOWN wire, no row or
signature moved.

Test-domain surfaces: `vmm_smoke` (eoi_bus, `asserted`,
`IoApic::eoi/apply_eoi/deassert_line/dest_of`, designate-kick
calls, `smp_entry::target`), `docs/verification/interrupt_projection.py`
(vm facade + shim fns), `kernel/tests/r01a-host` facades
(`r_deep_interrupt_audit` prelude) + the `level_eoi_bound` reset in
`interrupt_products.rs`.

## Gates

- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
  (RUST_MIN_STACK=16777216) -- lane pins + re-anchored defect pins green.
- `bash tools/check-abi-freeze.sh` -- clean.
- `python3 docs/verification/interrupt_projection.py --repo . --harness .
  --out <dir>` -- both witnesses green (see above).
- e2e census: not observable guest-side beyond the bounded
  `[vmm_smoke] w25 eoi-exit vec=` trace the leg emits per decoded
  EOI exit -- the bridge fires only when a guest EOIs, which the
  synthesized legs drive.

Witnesses and gate tails: `kernel/logs/w25-irq-delivery-fixes/`;
commands verbatim in the sidecar.

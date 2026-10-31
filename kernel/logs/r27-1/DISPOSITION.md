> **RE-PIN phase32-32.2 (DQ-32-7a):** the declared TCG test-device IRQ
> moved off GSI 11 onto GSI 5 — isa-serial fixture arg `irq=11` → `irq=5`,
> IOAPIC vector 43 → 37, tcg_driver `irq bound line=11` → `line=5`,
> init's `uart_irq11_pulse` → `uart_irq5_pulse`. Every line-11/vector-43
> string in this document names the OLD fixture line; content preserved
> verbatim. Proof the new line is free + full accounting:
> `kernel/logs/solo-integration/r32-2-bar.cmd.txt`.

# r27-1 DISPOSITION — 26.10 intake: milestone under IR (PLAN-PHASE27 step 27.1)

Base: `hoplite/parion-f1e092d0` @ `07f8d8c` — the merge carrying the 26.10
corrective (QI-ring invalidation for QI-armed units + `boot_selftest`
attach-fail session release). Evidence lane only; zero source edits.

Runner: `tools/run-r26-milestone-tcg.sh`, kernel triple
`r02b-i1-logical-topology,pci-program,iommu-program-confirm`,
QEMU 6.2.0 `-accel tcg -cpu max -machine q35`, `intel-iommu` +
`virtio-blk-pci,iommu_platform=on` + `isa-serial@0x3e8 irq=11` fixture.

- `--intremap 1 --repeat 5` → `ir-on/`  (5/5 `marker_chains=all_present_in_order`)
- `--intremap 0 --repeat 5` → `ir-off/` (5/5 `all_present_in_order`, baseline)

Per-run runner sidecars: `ir-{on,off}/logs/r26-milestone-tcg.cmd.txt`.

## (i) QI-armed invalidation — zero HardwareTimeout

Every post-arm context/IOTLB invalidation goes through the QI ring:
`invalidate(QI)` appears **8× in every IR-on run** — PHASE3 Domain(1)
page/domain legs, then Domain(2) attach-context, driver revoke
unmap+flush, and the fault-scoped drain:

```
[IOMMU][VT-d] invalidate(QI) ctx=Domain(1) iotlb=Page { did: 1, iva: 274877907010 }
[IOMMU][VT-d] invalidate(QI) ctx=Domain(1) iotlb=Domain { did: 1, psi: None }
[IOMMU][VT-d] invalidate(QI) ctx=Domain(2) iotlb=Domain { did: 2, psi: None }
[IOMMU][VT-d] invalidate(QI) ctx=Domain(2) iotlb=Page { did: 2, iva: 1073872960 }
[IOMMU][VT-d] invalidate(QI) ctx=Domain(2) iotlb=Domain { did: 2, psi: None }
```

The single register-path line in each IR-on run
(`invalidate ctx=Global(BootSetup) iotlb=Global(BootSetup) caig=1 iaig=1`)
executes before the M-2 arm — legal. QEMU's `Queued Invalidation enabled,
should not use register-based invalidation` warning fires **0×** — no
register/QI mixing post-arm. The IEC leg rides the ring too:
`[IOMMU][VT-d] IRTE programmed+IEC bdf=0000:00:03.0 sid=0x18 index=24`.

`HardwareTimeout`: **0 occurrences across all 10 runs** (both postures).

## (ii) `boot_selftest` attach-failure fails soft

Attach-context now **succeeds** under IR-on — the Domain(2) invalidations
complete via QI and the provision returns:

```
[PHASE4] broker provisioned virtio-blk
```

present in every run (10/10). `DriverSession` drop-bomb
(`dropped without being revoked`): **0**. `[FATAL]`: **0**. `panic`: **0**.
Boot reaches init + both domain spawns + `[PHASE4] clean shutdown /
revocation PASS` every iteration.

## (iii) `SYS_DMA_ATTACH_DEVICE` gate — verbatim marker

Every run (both postures) emits, verbatim:

```
[VBLK] VBLK_ATTACH_GATED attach=never gate=s5.1-ir
```

The claim'd driver records the §5.1-IR boundary and never issues
`SYS_DMA_ATTACH_DEVICE` (`attach=never`) — the DQ-26-4 recorded boundary.
The honest TCG bound stands: the DMAR type-3 scope declares QEMU's IOAPIC
at `bus=0xff` (sid `0xff00` > `IR_TABLE_MAX_SID` = 2047), so IOAPIC-sourced
interrupts can never take an IRTE on the covering unit — the IR
precondition for claim'd-domain attach cannot be met under this emulation.

In-kernel ordering note (code read, not exercised): had the syscall been
issued, `dma_domain_attach_device` (`kernel/src/cap/space.rs`) consults the
§6.5 broker policy **first** — `may_be_assigned` on kernel-gathered
`IommuAssignmentInput` with honest-unknown fields (`acs=None`,
`unsafe_capabilities=None`, `peer_group=None`, `p2p=false`) → `Blocked`
("device assignment blocked by platform policy") — ahead of the live
§5.1 leg (`attach_gate_program_irte`: coverage → IRTE program → sid
record → `attach_verdict`). Retiring the §6.5 unknowns is 27.2's
evidence-gather leg, gated on outcome (a) — which did not occur.

## Disposition (P27-R8)

**(b) — still gated.** Refusing gate: **`s5.1-ir`** (§5.1 IR boundary;
QEMU IOAPIC sid > `IR_TABLE_MAX_SID`). `SYS_DMA_ATTACH_DEVICE` is not
reached under TCG → **27.2 does not activate**. The milestone's G3
(§5.2-documented) path remains the only TCG-reachable DMA route, now
running end-to-end under `intremap=on` (IR armed, QI-driven invalidation)
with no regression under `intremap=off` (register path, `ECAP.IR=0` —
IR absent).

Suite: `cargo check` clean on the milestone triple + default features;
host `1586 passed / 0 failed / 19 ignored` (+19 doctests) — unchanged.

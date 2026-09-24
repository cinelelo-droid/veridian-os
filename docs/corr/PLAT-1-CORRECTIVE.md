# A-PLAT-1 Corrective — AUDIT-REPORT-PLAT-1 findings

Lane: `a-plat-corr` · branch `corr/plat-1` · cut from
`hoplite/parion-f1e092d0` tip `72ee2d87` (the merge that landed the
audit). Anchors re-derived at that tip.

Convention: one commit `corr a-plat-corr: ×N`; semantic fixes only —
`shared/` byte-identical (`tools/check-abi-freeze.sh` PASS — every
refusal reuses existing `AdapterError`/`PlatformError`/`BrokerError`/
`MsiBindError` shapes; no enum extends). Host pins re-aimed at
equal-or-greater strength in `r_plat_audit1.rs` plus 9 new post-fix
pins in `r_plat_corr.rs` (wired at the END of lib.rs). TCG-only
evidence; nothing here claims hardware.

## Dispositions

| finding | verdict | pre anchor (audit tree) | post anchor (this lane) | what landed |
| --- | --- | --- | --- | --- |
| F-PLAT-1-1 (m) | **FIXED** | `process_iort` truncated the IORT RC `PCI Segment Number` dword `as u16` (acpi_pci_dma.rs:1040) where the MSI twin validates the identical field via `u16::try_from` → `InvalidIortPciSegment` (acpi_pci_msi.rs:450-452) | `let raw_segment = read_u32_le(node.bytes(), 28)?;` + `u16::try_from(raw_segment).map_err(|_| AdapterError::InvalidIortPciSegment { value: raw_segment })?` inside `process_iort` | The sanctioned twin port, verbatim: the dword now lands in a u32 and the bound check runs before the `rc_segment != host.segment` match — a wrapped `0x0001_xxxx` segment is malformed (typed refusal), never a wrong-host match. `read_u32_le` kept (this file's local helper convention; the twin uses `read_u32` — same semantics, each file's own idiom). The `InvalidIortPciSegment` variant already existed in the adapter vocabulary — no enum extends. |
| F-PLAT-1-2 (m) | **FIXED** (leg (b) — the honest minimum; leg (a) honestly deferred) | `join_iommu_inventory` fabricated `InterruptSource::PciMsi{bdf,message:0}` unconditionally on every DMAR endpoint (iommu_wiring.rs:183); `declares_msi` vacuous because `enumerate_pci_semantics` is test-only and `PciDevice` carries no capability fields | `PlatformDevice.interrupt_source_synthetic: bool` + `with_synthetic_interrupt_source()` builder + `interrupt_source_synthetic()` accessor (device_tree.rs); the join's authored placeholder carries the mark; all three declared-source consumers exclude it | **Leg census first (per the work order):** `enumerate_pci_semantics` remains zero-caller in `kernel/src` — and leg (a) is genuinely beyond scope: it is a fragment-emitting adapter pipeline needing a live `PciConfigAccess` (ECAM) impl plus fragment composition into the claim inventory plus boot enumeration surfaces — the join's own doc names PCI-enumeration-driven records "a later lane's input". The work order's (b) precondition is met, so the sanctioned honest minimum landed: the record layer now DISTINGUISHES authored placeholders from real declarations. `PlatformDevice::new` primaries are real by construction (`interrupt_source_synthetic: false`); the DMAR join marks its `PciMsi{bdf,0}` stand-in synthetic (the scope entry proves the endpoint exists and its DMA boundary — it does not prove MSI capability). Consumers: `declares_msi` (cap/space.rs) requires `!interrupt_source_synthetic()` on the primary arm — `SYS_INTERRUPT_MSI_BIND` refuses a synthetic-only record typed `MsiBindError::KindAbsent`; `isa_line_declared` (iommu_wiring.rs) excludes the synthetic primary from the ISA-singleton census; `deliver_irq` (broker.rs) refuses `source` equality against a synthetic primary typed `IrqNotDeclared`. The authored `irq_sources` arm in `declares_msi` is unchanged — resource-list entries are always real declarations. The invariant holds: MSI-bind mints a route only on real evidence, never on a fabricated primary. |
| F-PLAT-1-3 (n) | **FIXED** | `author_bar_window` returned 1 on `Ok(_)`, counting `author_mmio_window`'s `Ok(false)` identical re-declare as a newly occupied slot | `Ok(newly) =>` arm returning `usize::from(newly)` | The count is now honest — `Ok(false)` contributes 0, `Ok(true)` contributes 1; `slots_used` can no longer double-count on re-entry and refuse a legitimate window early. |
| F-PLAT-1-4 (n) | **FIXED** | `freeze_from_madt` deduped against `cpu_apic_ids[..cpu_count.min(64)]` but stored only at `cpu_count < cpu_apic_ids.len()` — a duplicate whose first occurrence lands past index 64 slips the gate (both cfg twins) | `if topology.cpus.len() > cpu_apic_ids.len() { return Err(InvalidProperty) }` before the scan + `cpu_apic_ids[..cpu_count].contains(&cpu.apic_id)` window, ×2 cfg twins | The audit-sanctioned shape: the bound is unified by refusing early — a table longer than the 64-slot array makes duplicates unrepresentable, so `InvalidProperty` precedes the scan rather than silently stop covering. With every scanned id now stored, the dedup window is `[..cpu_count]` exactly — the `DuplicateNode` arm stays precise. |
| F-PLAT-1-5 (n) | **FIXED** | `pci-program = ["pci", "virtio", "iommu-program"]` did not imply `r02b-i1-logical-topology`, but `boot_selftest.rs:322` names `crate::platform::wiring::PHASE2_STATE` under `all(pci-program, iommu-program)` — satisfied by `pci-program` alone → E0433 on `cargo check --features pci-program` | `pci-program = ["pci", "virtio", "iommu-program", "r02b-i1-logical-topology"]` (Cargo.toml:94) | The feature implication, not a cfg gate on the use: `platform::wiring` is a first-class product of the PCI phase (the `pci-program` `freeze_from_madt` twin lives in it) — pulling the topology feature is the honest direction (gating the selftest arm would only hide the wiring from a feature set that legitimately wants it). `cargo check -p veridian-kernel --features pci-program` now compiles — verbatim output in the sidecar. |

## Note dispositions (verbatim)

| note | verdict | reason / what landed |
| --- | --- | --- |
| A-PLAT-1-1 | **VERIFIED** (documented + bounded, test-only reachable) | Confirmed: `REPUBLISHED_UNIT_IR` is a process-global overlay keyed by `IommuUnitId` only, shared by every `DeviceTree` — `republish_unit_ir` refuses ids the receiving tree does not carry, production has exactly one tree under `PHASE2_STATE`, and `clear_republished_unit_ir` is `#[cfg(test)]`-only. The cross-instance shadow stays documented; a per-tree record would churn the freeze-adjacent DT core for zero production reach. |
| A-PLAT-1-2 | **FIXED** (ordering corrected — the doc is now enforced, not load-bearing) | `broker_init` moved `ownership::reset_ownership()` INSIDE the `guard.is_none()` arm: the reset belongs to the FIRST init only, so a repeat call under a live broker can no longer wipe claims the surviving broker minted. The "Idempotent" contract is now enforced by construction; single call site unchanged. |
| A-PLAT-1-3 | **VERIFIED + STRENGTHENED** (reach unchanged; the declared-source check additionally refuses synthetic primaries) | Confirmed: `deliver_irq` has zero non-test callers; `deliver_mmio` runs only from the virtio selftest against a self-built manifest broker. The primary-only comparison stays (authored `LegacyIsaLine` entries live in `irq_sources`, and the claim-mint path's only interrupt source is the authored ISA line — a DMAR-derived record's primary is the synthetic `PciMsi{bdf,0}` placeholder, which F-PLAT-1-2's gate now refuses typed `IrqNotDeclared` rather than silently mismatch — the F-2 invariant applied to the third declared-source consumer for completeness). |
| A-PLAT-1-4 | **VERIFIED** (authority-equivalent) | Confirmed: the claim-bridge arm admits any same-owner bound device — the owner already holds the claim-derived DMA capability over both endpoints, so the widening grants nothing it could not mint directly. Named for the record; no code change. |
| A-PLAT-1-5 | **FIXED** (ordering corrected — fail-closed under the `u64::MAX` sentinel) | `clear_dma_attachment` now computes `attachment_epoch.checked_add(1)` into `next_epoch` BEFORE committing `attachment_domain = None` / `attachment_issued = false`: the unreachable-but-wrong order is gone — on overflow the attachment stays intact rather than half-cleared. |

## Censuses (post-fix)

Synthetic-primary census (F-PLAT-1-2 — the marker mechanism, pinned):
`interrupt_source_synthetic` field ×1 (device_tree.rs), accessor ×1,
builder ×1; the join marks its placeholder via
`.with_synthetic_interrupt_source()`; consumer exclusions = 3
(`declares_msi` primary arm, `isa_line_declared` primary arm,
`deliver_irq` declared-source arm). `enumerate_pci_semantics(`
×0 in `kernel/src` — the zero-caller bound still holds (the host
suite's own census asserts it).

Dedup-bound census (F-PLAT-1-4): `topology.cpus.len() >
cpu_apic_ids.len()` refuse arm ×2 (one per cfg twin);
`cpu_apic_ids[..cpu_count]` dedup window ×2;
`if cpu_count < cpu_apic_ids.len()` store arm ×2 (unchanged, now
always-true under the refuse).

Segment-validation census (F-PLAT-1-1): `u16::try_from(raw_segment)`
+ `InvalidIortPciSegment` arms on the IORT RC segment field ×2 — one
in `acpi_pci_dma.rs::process_iort`, one in the `acpi_pci_msi.rs` twin;
`as u16` on that field ×0.

## Mechanical recount — `kernel/src` at this lane's tree

| measure | before (audit-plat-1 merged) | after |
| --- | ---: | ---: |
| `.rs` files | 246 | 246 |
| LoC | 146,573 | **146,647** (+74) |
| lexical unsafe | 570 | 570 (±0) |
| `asm!` (lines containing) | 135 | 135 (±0) |

Delta: `platform/device_tree.rs` +34 (the
`interrupt_source_synthetic` field + accessor + builder + docs);
`platform/wiring.rs` +17 (F-4's refuse arm + unified window ×2 cfg
twins + A-2's reset-inside-guard reorder + docs);
`platform/iommu_wiring.rs` +8 (the join mark + `isa_line_declared`
exclusion + F-3's `Ok(newly)` arm + docs);
`platform/adapters/acpi_pci_dma.rs` +5 (F-1's try_from port + doc);
`platform/broker/broker.rs` +5 (`deliver_irq` synthetic gate + A-5's
bump-before-clear + docs); `cap/space.rs` +5 (`declares_msi`
synthetic-primary exclusion + doc). All safe Rust — platform/ roots
are `#![forbid(unsafe_code)]`, no `unsafe`, no `asm!`.

Recount commands (verbatim): `find kernel/src -name '*.rs' | wc -l` →
246; `find kernel/src -name '*.rs' -exec cat {} + | wc -l` → 146,647;
`rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src` sums → 570;
`grep -rhc 'asm!' kernel/src --include='*.rs'` sums → 135.

## Gates (recorded verbatim in `kernel/logs/solo-integration/a-plat-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail (prior suite + 9 `r_plat_corr` pins + re-aimed audit cells + renumbered recount cells; `| a-` family whitelisted → zero expected fallout).
- `tools/check-abi-freeze.sh` — PASS (`shared/` untouched; no pub-const/pub-struct surface moved).
- `cargo check -p veridian-kernel` — PASS (warnings only, baseline count unchanged).
- `cargo check -p veridian-kernel --features pci-program` — PASS (the previously-failing combination now compiles; E0433 resolved via the feature implication).

## TCG leg — honest status

No finding's fix path is TCG-executable from this tree: F-1's segment
refuse needs an IORT table past the DMAR probe harness (none exists —
same honest bound as a-pci-corr); F-2's synthetic-primary exclusion
runs inside claim-MSI-bind paths no guest exercises (MSI-bind needs a
`PciMsi` kind the claim path cannot author — IRQ mint is
LegacyIsaLine-only by design); F-3/F-4 are in-memory count/table
arms; F-5 is a compile gate. The fixes are compile-verified (both
`cargo check` arms) and pin-anchored, not TCG-executed. Documented
honestly rather than claimed.

## Pre-existing observations (not lane findings)

- `enumerate_pci_semantics` remains test-only AND `PciDevice` still
  carries no capability fields — the record-layer root cause the
  a-pci-corr note recorded is dispositioned here at the honest level:
  the wiring (leg a) is deferred to the enumeration lane the join's
  own doc anticipates; the fabrication's consumer-visible effect is
  discharged now via the synthetic marker.
- `R0_14_TCB_STATEMENT.md` carries a duplicated "Drift explained
  verbatim" paragraph splice at its §2 head (pre-existing, kept
  verbatim); this lane appended hop (xxxiv) only.
- `PlatformDevice` construction sites that pass a real
  `InterruptSource` are unaffected — `new` defaults the marker to
  `false` (real by construction); only the DMAR join marks.
- `deliver_irq`'s manifest lookup was consolidated to a single
  `find` (the declared-source read + synthetic check share the
  device borrow) — mechanical tidiness inside the gated arm, no
  semantics changed.

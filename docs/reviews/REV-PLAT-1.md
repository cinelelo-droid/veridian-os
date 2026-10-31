# REV-PLAT-1 — adversarial + fidelity review of corr a-plat-corr

Lane `review/plat-1` (cut from `hoplite/parion-f1e092d0` tip `b2af02fb`
— the merged tree carrying `a-plat-corr` at corrective `7f66b946`).
Reviewed corrective: `docs/corr/PLAT-1-CORRECTIVE.md` (discharges
`docs/audits/AUDIT-REPORT-PLAT-1.md`, verdict `findings-filed`
0c/0M/2m/3n + 5 notes). Review lane: findings are reported, never
fixed — the only edits are this lane's own pins
(`kernel/tests/r01a-host/src/r_plat_rev1.rs`), this report, one
`## U-ledger` row, and the sidecar
(`kernel/logs/solo-integration/plat-rev-1.cmd.txt`).

Verdict: **REVISE** — 0c/0M/0m/2n (0 critical / 0 major / 0 minor /
2 nits)

The critical claim survives adversarial re-derivation:
the fabricated-MSI disposition's leg (b) is honest where it claims to
be — the `interrupt_source_synthetic` marker is on the record, the
join marks its `PciMsi{bdf,0}` placeholder, and the complete census of
`interrupt_source` readers finds every live consumer excluded-gated:
`declares_msi` at the `SYS_INTERRUPT_MSI_BIND` door (typed
`MsiBindError::KindAbsent`), `isa_line_declared`, and `deliver_irq`
(typed `BrokerError::IrqNotDeclared`). No fourth minting reader
exists. All four other findings landed at the claimed shape or
stronger, all five notes are dispositioned honestly, the evasion
census is clean, and the recount re-derives byte-exact at merged
truth (246 / 146,647 / 570 / 135). Two nit-class residuals filed,
both latent.

## Findings

### F-PLAT-REV-1-1 (nit) — two fabricated `PciMsi{_,0}` primaries remain unmarked in the virtio selftest

`kernel/src/virtio/boot_selftest.rs:125` and `:422` author
`InterruptSource::PciMsi { bdf: .., message: 0 }` primaries into
`PlatformDevice::new` — which defaults `interrupt_source_synthetic`
FALSE. These are half-minted fabricated entries: the exact class
F-PLAT-1-2 hit (a placeholder indistinguishable from real MSI
evidence), present on selftest-built `PlatformManifest` brokers.

Doubly latent, which is why it is a nit and not minor: (a) those
manifests are constructed inside the selftest and never feed
`claim_inventory_tree()` — the `declares_msi` gate consults
`state.device_tree` alone, and `isa_line_declared` likewise censes
the production tree; (b) `deliver_irq`, the consumer that would
misroute on an unmarked primary, has zero call sites anywhere
(`deliver_mmio` is the only broker method the selftest exercises).
The corrective's mechanism was scoped to the production tree, so the
residual is honest scope — but the class survives: any future
`PlatformDevice::new`-authored `PciMsi` placeholder that forgets the
builder is mintable as real evidence wherever its tree is consulted.

### F-PLAT-REV-1-2 (nit) — the marker is opt-in on a surface that is not closed

Two related gaps in the mechanism's coverage:

- `DeviceTree::resolve_interrupt_source`
  (kernel/src/platform/device_tree.rs:1470) returns
  `Option<InterruptSource>` — the primary WITHOUT the synthetic
  witness. A caller cannot check a flag it is never given, so a
  `PciMsi{_,0}` returned through this accessor is
  indistinguishable from real evidence. It is `pub`, has zero
  kernel/src callers (one host-test caller), and is the one remaining
  `interrupt_source` reader where the exclusion is inexpressible.
- `irq_sources` entries carry no synthetic concept:
  `push_irq_source` validates only the `LegacyIsaLine` bound
  (`line < MAX_BINDABLE_IRQ_LINE`) and accepts `PciMsi`/`PciMsiX`
  unvalidated; `declares_msi`'s second arm mints on any authored
  entry. Every production author today passes probed or declared
  `LegacyIsaLine` only (`author_irq_source` from `author_one`,
  `try_with_irq_source` from `author_declared_resources`), so the arm
  is honest-by-convention, not honest-by-mechanism.

Both latent: nothing in kernel/src currently mints on either surface.
The work order's question — "is `message:0` unforgeable through this
path?" — is answered yes for the primary path and only
by-convention for the entry list.

## Adversarial axes

| Axis | Evidence | Verdict |
|------|----------|---------|
| synthetic mechanism COMPLETE | kernel/src census: exactly 3 `.interrupt_source()` call sites (`declares_msi` cap/space.rs:3576 — `!record.interrupt_source_synthetic()` arm; `isa_line_declared` iommu_wiring.rs:291 — `!device.interrupt_source_synthetic()` arm; `deliver_irq` broker.rs:447 — `synthetic \|\| != source` → `IrqNotDeclared`) + 1 indirect reader (`resolve_interrupt_source`'s `PlatformDevice::interrupt_source` map, zero kernel/src callers — filed as F-PLAT-REV-1-2). `irq_sources()` readers: `inventory_fill` (publishes lines only), claim-mint `ClaimSlot::Interrupt` (LegacyIsaLine only), `isa_line_declared`'s authored-evidence arm (LegacyIsaLine), `author_one`'s collision check, `declares_msi`'s MSI arm — no fourth mint on a fabricated primary | PASS |
| MSI_BIND door end-to-end | `interrupt_msi_bind` (cap/space.rs:3491): `table_index > 0x7FF` precedes `as u16`; CNode root → `VirtioDevice` cap → `WRITE` right → CDT live → `binding_of`/`owner_of` owner match → `CLAIM_HANDLE_TAG` claim-target decode or `virtio::handoff::with_entry` leg → `declares_msi` gate → notification `CapType::Notification` + WRITE + `cap_usable` → `msi_vector_alloc` → `iommu::msi_bind_route`. Ordering positional. The `#[cfg(not(any(feature="virtio",test)))]` stub fails closed `CapPlumbing` | PASS |
| leg (b) honest-minimum | `new` defaults `interrupt_source_synthetic: false`; the field is private; `with_synthetic_interrupt_source` is the ONLY `=` writer and sets true only — no unmark path; `Clone + Copy` derive → `.copied()` reads preserve the flag; join skips extant ids before authoring (re-join cannot replace); no serialization drops it (the manifest IS the DeviceTree). Residuals: two unmarked fabricated primaries (F-PLAT-REV-1-1) + the non-closed surface (F-PLAT-REV-1-2) | PASS (with nits) |
| F-1 try_from parity | `acpi_pci_dma.rs`: `read_u32_le(node.bytes(), 28)` → `u16::try_from(raw_segment)` → `AdapterError::InvalidIortPciSegment { value: raw_segment }` → `if rc_segment != host.segment { continue }` — same error type carrying the raw value, same ordering as `acpi_pci_msi.rs`'s `read_u32(rc.bytes(), 28)` → `u16::try_from(raw_segment)` twin. `as u16` census in both adapter files: 0 | PASS |
| F-3 `Ok(newly)` dedupe | `author_mmio_window` returns `Ok(false)` only for the identical same-device window, `Err(InvalidMemoryOverlap)` on overlap, `Ok(true)` newly; `author_bar_window` adds `usize::from(newly)` — a re-declare contributes 0; `slots_used >= MAX_MMIO_WINDOWS` gate precedes the author call. Single producer of verdicts is the journal — authority state unaffected by the bound | PASS |
| F-4 madt bound unified | both cfg twins carry `topology.cpus.len() > cpu_apic_ids.len()` refuse + `cpu_apic_ids[..cpu_count]` dedup + `cpu_count < cpu_apic_ids.len()` store (each needle exactly ×2); no `>64`/`>=64`/`<=64` twin literal survives; `cpu_count.min(64)` ×1 confined to the vacuous `online_mask` | PASS |
| F-5 `pci-program` alone compiles | `cargo check -p veridian-kernel --features pci-program` finished clean (16s, warnings baseline-only); feature-resolution diff is one line — `pci-program += "r02b-i1-logical-topology"` — which lands on the module-defining gate (`#[cfg(feature = "r02b-i1-logical-topology")] pub mod wiring` at platform/mod.rs:102). The implication chain `r02b-i1 → r02a1 → r02a-madt-shadow → acpi` is the coarsest available seam (features are milestone-organized, not module-organized); the chain's other gated consumers are the same wiring the pci-program twin calls | PASS |
| evasion census | `as u16` in platform/ = 12 sites, every one a widening (`u8`/`usize`→`u16` under bound or documented precondition: `probe.line`, `index`, `location.*`, `domain`, `mask`, `entry_count`) or a masked field extraction (`& 0xFFFF`, `>> 20 & 0xFFF`); the audit's unfielded-truncation class has no second instance. Fabricate-then-trust census: `message: 0` MSI primaries = the marked join + the two selftest sites (filed); declared-resource `LegacyIsaLine{line:0}` placeholders (framebuffer/reserved/IOAPIC twins) excluded by every live consumer's `line != 0`/`!= declared` semantics — cannot mint | PASS |
| fidelity | r_plat_corr needles re-derive at merged tip; r_plat_audit1 carries 9 `Re-aim (a-plat-corr)` markers at fixed-truth strength; recount cells mechanically re-derived: **246 files / 146,647 LoC / 570 unsafe / 135 asm!** — byte-exact | PASS |

## Per-finding verdicts

| Finding | Claim | Verdict |
|---------|-------|---------|
| F-PLAT-1-1 (minor) | IORT segment u32→u16 via try_from, twin parity | **VERIFIED** — same gate shape, error type, value, ordering; zero `as` on the segment path |
| F-PLAT-1-2 (minor) | leg (b) honest minimum: marker + all three consumers exclude synthetic | **VERIFIED** (with residuals) — invariant "MSI-bind mints only on real evidence" holds for every live path; unmarked placeholders and the non-closed surface filed as F-PLAT-REV-1-1/-2 |
| F-PLAT-1-3 (nit) | `Ok(newly)` dedupe — re-declare cannot double-count | **VERIFIED** — identical re-declare contributes 0; bound precedes author |
| F-PLAT-1-4 (nit) | madt bound unified | **VERIFIED** — refuse/dedup/store identical in both twins |
| F-PLAT-1-5 (nit) | `pci-program` alone compiles | **VERIFIED** — gate run verbatim in the sidecar |
| A-PLAT-1-1..5 | dispositions | **HONEST** — A-2's `reset_ownership` inside the `is_none()` arm, A-3 zero-caller state (now strengthened by the typed refusal), A-5's bump-before-clear ordering all verified verbatim at this tip |

## Whitelist fallout (expected — `| plat` is a NEW family)

The `| plat-rev-1 |` ledger row and `pub mod r_plat_rev1;` at lib.rs
END trip prior lanes' successor-whitelist pins by design — recorded
verbatim in the sidecar; no prior pin was re-aimed by this lane.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — verbatim tail in sidecar
- `tools/check-abi-freeze.sh` — verbatim tail in sidecar
- `cargo check -p veridian-kernel --features pci-program` — verbatim tail in sidecar
- Recount: 246/146,647/570/135. Merged truth post pci-r1-corr: 246/146,670/570/135. (mechanical, at `b2af02fb`).

TCG-only evidence, never hardware.

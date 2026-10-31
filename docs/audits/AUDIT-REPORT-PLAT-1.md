# AUDIT-REPORT-PLAT-1 — the twenty-fourth external adversarial audit cycle

**Lane:** `audit/plat-1` (audit-plat-1). Audited tree `f7beefc6` on
`hoplite/parion-f1e092d0`. Read-only on `kernel/src`, `user/`, `init/`,
`bootloader/`, `shared/` — this lane adds this report, the host pins
`kernel/tests/r01a-host/src/r_plat_audit1.rs`, the README tally row,
the `| audit-plat-1 |` U-ledger row, and the lane sidecar. Conventions
replicated verbatim from the 39.2/ASSIST/INIT/SHELL/VFS/D3/CAP/LLM/
SCHED/MEM/VIRT/ARCH/BOOT/ULIB/COMP/SYSCALL/TCB/CNODE/IOMMU/VMM/URT/
LEFTOVER cycles.

**Verdict:** `findings-filed` — **0c/0M/2m/3n** — F-PLAT-1-1..5 plus
notes A-PLAT-1-1..5. Host suite gate
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`;
`tools/check-abi-freeze.sh`; `cargo check -p veridian-kernel`.
TCG-only evidence, never hardware.

## A. Surfaces table

| surface | files | verdict |
|---|---|---|
| Core device-model — provenance graph, validation matrix, ownership/claim ledger, wiring freeze, IOMMU inventory join | `device_tree.rs` (1534), `validation.rs`, `ownership.rs` (924), `provenance.rs`, `wiring.rs` (918), `graph.rs`, `node.rs`, `relation.rs`, `query.rs` (988), `canonical.rs` (729), `memory.rs` (582), `topology.rs`, `id.rs`, `attributes.rs`, `builder.rs`, `interrupt.rs`, `error.rs`, `iommu_wiring.rs` (960) | `findings-filed` — F-PLAT-1-2 (`join_iommu_inventory` authors `InterruptSource::PciMsi{bdf, message:0}` unconditionally on every DMAR-derived endpoint — the `declares_msi` gate at `cap/space.rs` is vacuous for the entire production PCI population), F-PLAT-1-3..4 (strictness nits: `author_bar_window` slot double-count on re-declare, `freeze_from_madt` dedup coverage hole past index 64); the wiring census itself is conformant (§B) |
| `broker/` whole — per-driver session mediation, lifecycle state machine, claim-bridge admission, resource grants | `broker.rs` (707), `authority.rs` (584), `lifecycle.rs`, `session.rs`, `resource.rs`, `policy.rs`, `registry.rs`, `error.rs`, `mod.rs` | `conformant-with-notes` — DropBomb arm/defuse correct on every Err arm, revoke is gen-exact and sweeps mmio+dma+epoch, claim-bridge `issue_dma_attachment` admits only same-owner live claims, provision rollback complete; note A-PLAT-1-3 (`deliver_irq` has zero production callers and can never match an authored `LegacyIsaLine` on DMAR-derived records) + A-PLAT-1-4 (same-owner widening is authority-equivalent) + A-PLAT-1-2 (`broker_init` resets ownership before the idempotence check) |
| `adapters/` whole — firmware-table parsers → fragment emission → composition engine | `acpi.rs`, `dtb.rs`, `acpi_semantic.rs` (2200), `dtb_semantic.rs` (2692), `acpi_pci_dma.rs` (2170), `dtb_pci_dma.rs` (1588), `acpi_pci_msi.rs` (1245), `dtb_pci_msi.rs` (1297), `acpi_pci_device_routing.rs` (1642), `dtb_pci_device_routing.rs` (522), `pci_enumeration.rs` (2433), `pci_extended_capabilities.rs` (1130), `pci_device_routing.rs` (981), `semantic.rs` (973), `fragment.rs` (832), `composition.rs` (1334), `merge.rs` (526), `pci_dma.rs` (619), `pci_msi.rs` (796), `pci_config.rs` (260), `cursor.rs` (175), `error.rs` (3006), `input.rs`, `contract.rs`, `address_space.rs`, `demo.rs`, `mod.rs` | `findings-filed` — F-PLAT-1-1 (`process_iort`'s whole-host RC match truncates the 4-byte PCI Segment Number field `as u16` where the MSI twin validates it with `u16::try_from` → `InvalidIortPciSegment` — a malformed IORT aliases a foreign segment's root complex into the host's segment match); F-PLAT-1-5 (feature-combination nit: `pci-program` alone does not pull `r02b-i1-logical-topology`, breaking `cargo check`); cursor/envelope/fragment/composition engines conformant |

## B. Surface dispositions

### Core device-model — findings-filed

`device_tree.rs` is the strongest file on the surface:
`MmioWindow::new` is page-aligned + overflow-checked;
`DeviceScope::{contains, overlaps, specificity}` implement the
Exact > PciBus > PciSegment lattice that `kernel/src/iommu/scope.rs`
mirrors (Scoped > Bus > Wild — the ranking parity was verified
arm-for-arm, both failing closed on same-rank ties);
`register_device` rejects duplicate ids, requires `dma_scope` to
contain the device, and rejects ANY dma_scope overlap with a
registered unit's scope via `IommuScopeCollision` — stricter than the
unit registration's own same-specificity rule; `register_iommu`
rejects same-specificity overlap so `resolve_device_iommu`'s
max-specificity winner is unique by construction; the four
`author_*` post-authoring hooks (`author_irq_source`,
`author_irq_config`, `author_mmio_window`, `author_sec65_evidence`)
re-validate every invariant and are idempotent on identical
re-declare. `ownership.rs` is gen-exact everywhere: `grant` refuses
any extant record, `release` is Live-only, `bind` is multi-bind with
atomic preflight + unwind, `allocate_generation` `checked_add`s so
`u32::MAX` is never issued — the (root,gen) discipline the memory
audit established is fully present; no phys-keyed aliasing anywhere.
`wiring.rs::install_from_madt` builds inside
`PHASE2_STATE.try_call_once` so the pre-publish window is
unobservable; `apply_dmar_inventory_with_probes` is a clean two-pass
(scope pools → `join_iommu_inventory` → endpoint IRQ/BAR probes →
RMRR deny) with `JOINED_DMAR_UNITS` keyed `(segment << 8) |
joined_index` — verified identical to `materialize_iommu_units`'s
enumerate index (both skip empty-scope DRHDs).
`iommu_wiring.rs::author_endpoint_irqs` is the model gate: probe →
pin (`0x3D != 0`) → routed line (`0x3C != 0`, `< 120`) → no prior
declaration → no ISA-collision → `author_irq_source` +
`author_irq_config` — every endpoint's outcome journaled via
`EndpointIrqVerdict`, per-endpoint fail-closed.
The two filed legs are a fabricated `interrupt_source` and two
strictness nits — the census itself holds.

### `broker/` — conformant-with-notes

`broker.rs` carries the lifecycle discipline end to end:
`provision_device` rolls back every staged grant on
`deliver_dma_domain` failure; `issue_dma_attachment` keeps the F-10
check (`presented == domain.broker_token()`) after the admission arm
and admits `Unprovisioned`/`Revoked` only when the presented domain's
`claim_binding` resolves to a LIVE claim on a same-owner device
(A-PLAT-1-4 — widening is authority-equivalent, the owner already
holds the capability over both); §6.6's single-attachment guard and
the token-exact `clear_dma_attachment` + epoch bump are intact;
`revoke_device` is gen-exact, clears `issued_dma/irq/attachment`,
bumps the device epoch, sweeps mmio, defuses the DropBomb, and the
`Revoked → Provisioned` re-provision door works because the revoke
path clears `issued_dma[index]` — the re-provision deadlock does not
exist. `authority.rs` packs `DeviceAttachmentId`/`DeviceIdentity`
injectively (PCI packed+1; Platform hash|bit63 with +1 offsets) and
`DmaDomainAuthority::authorize` runs contains→permission with
PROHIBITED always refused. `session.rs`'s DropBomb is armed/defused
correctly across every Err arm walked. `policy.rs` evaluates
RMRR-first → coverage → BDF → p2p → ACS → unsafe-caps →
fail-closed-None → peer-group co-assign — conformant. `lifecycle.rs`
is a ratified transition set with `Failed` terminal.

### `adapters/` — findings-filed (one real twin divergence)

The parsers are the most hardened code on the surface: `ByteCursor`
bounds every take; `map_exact` validates `physical_address + length`
before mapping and requires `mapped.len() >= requested`;
`parse_dtb_envelope` checks magic, totalsize, block order, block
bounds, reservation overlaps, and NUL-termination before any decode;
`parse_acpi_rsdp`/`parse_acpi_description_header` validate signature,
both checksums, and declared length before the catalogue walk; the
MADT/SRAT/IVRS/IORT/DTB iterators are all
length-field-checked-before-slice and `finish` on first error.
`fragment.rs` enforces provenance match, semantic-key dedup,
relation matrix, singular cardinality, and a local Kahn cycle pass
at `finalize`; `composition.rs` processes all nodes before all
relations, resolves externals against the composed model with
`UnresolvedExternalReference` fail-closed, arbitrates cross-fragment
singular conflicts deterministically, and keeps the base
authoritative under every policy; `pci_enumeration.rs` walks buses
BFS with ancestor-cycle + conflicting-claim rejection and the
capability linked list under a visited bitmap; the DMAR/IVRS route
walk bounds every path hop and rejects overlapping unit ranges.
The filed legs: the IORT RC segment truncation (F-1) — the one
place a raw firmware integer escapes the `try_from`/`Invalid*`
convention its own twin uses — and a feature-combination break
(F-5). The ACPI vs DTB twins otherwise agree field-for-field on
validated envelopes; the divergence census in §C found exactly one
arm.

## Findings

#### F-PLAT-1-1 (minor) — `process_iort` truncates the IORT Root-Complex `PCI Segment Number` `as u16` — a malformed u32 segment wraps onto a different host's segment match and runs the whole-host DMA proof against foreign evidence

**surface:** `kernel/src/platform/adapters/acpi_pci_dma.rs:1040` —
`let rc_segment = read_u32_le(node.bytes(), 28)? as u16;` inside
`fn process_iort<` (:872, signature + const generics + `table:
&AcpiTableEnvelope<'_>`); the sibling validated arm is
`acpi_pci_msi.rs:450-452` (`let raw_segment = read_u32(rc.bytes(),
28)?;` then `u16::try_from(raw_segment)` →
`AdapterError::InvalidIortPciSegment { value }`).

**stream:** `decode_acpi_pci_dma` → `process_iort` → per emitted PCI
host, per IORT `IORT_TYPE_PCI_ROOT_COMPLEX` node, the
`rc_segment != host.segment` match decides whether this node's ID
mappings drive `prove_iort_whole_host` →
`emit_managed_by_iommu(builder, host.handle, unit_handle, …)`.

**reach:** firmware-table controlled. The IORT RC node field at
offset 28 is 4 bytes wide; segment group values are architecturally
u16, so a value `≥ 2^16` never occurs in well-formed firmware — but
the whole audit premise for this surface is malformed/attacker-
adjacent tables, and the file's own error vocabulary
(`InvalidIortPciSegment { value }`) exists for exactly this field.
The truncation is fail-OPEN: `0x0001_0000` reads as segment 0 and
`0x0001_0001` as segment 1, so a crafted second RC node shadows any
real segment's whole-host proof.

**bound analysis:** the worst reachable outcome requires a table
whose bogus RC node (a) carries a wrapped segment equal to a real
host's segment and (b) carries ID mappings that fully cover that
host's RID range with `iort_mapping_targets_smmuv3` targets — then
`prove_iort_whole_host` can emit `ManagedByIommu(host → the bogus
node's resolved SMMU)` instead of `Deferred`. The output is a
wrong-unit relation in the composed graph — the IOMMU authority map
still requires the target to be a registered descriptor, so the
fabricated leg binds a real host to a real-but-wrong unit. That is
precisely the "device enters the graph with a wiring leg asserted
rather than proven" class — the match leg is the asserted part. It
does not fabricate a nonexistent IOMMU and does not bypass the
per-RID ambiguity checks downstream of the match. Bounded to
malformed-firmware reach, fail-open direction, divergent from the
twin — minor, not major.

**severity + trigger sketch:** **minor.** A malformed IORT whose RC
node's segment dword is `0x0001_0000 + S` is treated as segment `S`:
`rc_segment == host.segment` passes on the wrong node and the
whole-host proof consumes its mappings. No live-tree mechanism
produces such a table today; TCG firmware injection is the only
door. The fix shape is the twin's own: `u16::try_from` →
`InvalidIortPciSegment`.

**owner suggestion:** read `u16::try_from(read_u32_le(node.bytes(),
28)?)` → `AdapterError::InvalidIortPciSegment` — byte-for-byte the
`acpi_pci_msi.rs:450-452` arm. Audit lane does not fix.

#### F-PLAT-1-2 (minor) — `join_iommu_inventory` authors `InterruptSource::PciMsi{bdf, message:0}` unconditionally on every DMAR endpoint — `declares_msi` is vacuous for the entire production PCI population and `KindAbsent` is dead code for INTx-only devices

**surface:** `kernel/src/platform/iommu_wiring.rs:183` —
`InterruptSource::PciMsi { bdf, message: 0 }` inside
`pub fn join_iommu_inventory<const N: usize>` (:157, signature +
`tree: &mut DeviceTree<N>` + `units: &[FirmwareIommuUnit<'_>]`);
the consumer is `kernel/src/cap/space.rs:3568-3585` —
`declares_msi` matches `record.interrupt_source()` against
`PciMsi | PciMsiX` or scans `resources().irq_sources()`; the authored
ISR lines live in `irq_sources` via `author_endpoint_irqs`
(:303+).

**stream:** `apply_dmar_inventory_with_probes` →
`join_iommu_inventory` → `tree.register_device(PlatformDevice::new(
id, DeviceType::Generic(DMAR_ENDPOINT_TYPE_TAG),
DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
InterruptSource::PciMsi{bdf, message:0}).with_dma_scope(Exact(id)))`
→ later, `SYS_INTERRUPT_MSI_BIND` → `declares_msi` →
`msi_vector_alloc` → `iommu::msi_bind_route`.

**reach:** every DMAR-derived endpoint record — which is the entire
production PCI device population. `enumerate_pci_semantics` (the R7
record path that would carry real MSI/MSIX capability bits) has no
non-test call site — `grep -rln enumerate_pci_semantics kernel/src/
kernel/tests/` returns only `kernel/tests/` consumers plus the
adapter's own files — so no `PlatformNode::Device` graph with real
capability evidence ever merges into the claim inventory tree. The
`declares_msi` "cap-kind check" documented at `cap/space.rs:3564-
3567` ("an INTx-only record is `KindAbsent`, never a silent INTx
bind") is unreachable for the class it was written to reject.

**bound analysis:** worst reachable outcome: a caller binds an MSI
route on a PCI function that has no MSI/MSI-X capability —
`msi_vector_alloc` consumes a vector slot and `msi_bind_route`
programs/registers the route on a device that cannot source it.
That is a phantom route object plus vector-slot pressure, not a
capability escalation: the claim-mint path mints `Interrupt` caps only
from `irq_sources()` `LegacyIsaLine` entries (the authored lines), so
the fabricated `PciMsi{0}` is never itself minted into a cap; and
the attach/§5.1 IRTE machinery is unchanged either way. The device's
own config evidence (R7 `has_msi`/`has_msix`, and the
`DeviceCapabilities` field the join sets to `DMA`-only) exists in
the model — the gate simply doesn't read it. Asserted-not-verified
leg, narrow reach — minor.

**severity + trigger sketch:** **minor.** Any DMAR endpoint — with
or without real MSI capability — passes `declares_msi` at bind
time; a non-MSI device yields a registered-but-undeliverable route.
The honest statement is that the gate currently proves "the device
is in the DMAR scope join", not "the device declares MSI".

**owner suggestion:** derive the endpoint `interrupt_source` from
probed capability evidence (the R7 walk already reads the MSI/MSI-X
capability list) — or leave the placeholder but have `declares_msi`
consult `DeviceCapabilities::MSI|MSIX`/`irq_sources` rather than the
fabricated primary. Audit lane does not fix.

#### F-PLAT-1-3 (nit) — `author_bar_window` reports a consumed slot on an identical re-declare — a second `author_endpoint_bars` pass burns `MAX_MMIO_WINDOWS` headroom into `WindowBound` verdicts on record windows that are already authored

**surface:** `kernel/src/platform/iommu_wiring.rs` —
`fn author_bars_one` (:643: `fn author_bars_one<const N:
usize>(tree: &mut DeviceTree<N>, bdf: PciBdf, probes:
&[EndpointBarProbe], verdicts: &mut Vec<(PciBdf,
EndpointMmioVerdict), MAX_MMIO_VERDICTS>,) {`) seeds
`slots_used` from `device.resources().mmio_windows().count()` and
accumulates `slots_used += author_bar_window(…)`;
`fn author_bar_window` (:741+) documents "Returns the number of
record slots newly occupied (0 or 1)" but the success arm is
`Ok(_) =>` → `return 1` — `author_mmio_window` returns `Ok(false)`
on an identical already-declared window, and that case still counts.

**stream:** `apply_dmar_inventory_with_probes` →
`author_endpoint_bars` → `author_bars_one` per probed endpoint.

**reach:** unreachable on today's single-pass path — the join runs
once under `install_from_madt`'s `try_call_once`. The arm exists
only if a second authoring pass ever runs over the same endpoint set
(the code's own verdict enum carries `AlreadyDeclared`, so re-entry
is a designed-for posture).

**bound analysis:** on a re-pass, each already-authored window is
counted again: `slots_used` over-counts by the number of extant
windows, so `slots_used >= MAX_MMIO_WINDOWS` trips early and
journals `WindowBound` for BARs that fit. The record set itself is
correct — `author_mmio_window` dedups — the damage is verdict
journal drift only, no authority issued or denied wrongly.

**severity + trigger sketch:** **nit.** Trigger: a hypothetical
second `author_endpoint_bars` call on the same tree.

**owner suggestion:** match `author_mmio_window`'s `Ok(newly)` —
`return` `u32/usize::from(newly)` instead of unconditional `1`. Audit
lane does not fix.

#### F-PLAT-1-4 (nit) — `freeze_from_madt`'s duplicate-APIC-id check only scans the first 64 stored ids — past index 64 the duplicate arm is silently disabled (backstopped by the builder's semantic dedup, not by this gate)

**surface:** `kernel/src/platform/wiring.rs` — both
`pub fn freeze_from_madt(topology: &PlatformTopology) ->
Result<Phase2PlatformState>` copies (:298 direct path and :398
adapter path; signature + `if topology.cpus.is_empty() { return Err(
PlatformError::InvalidProperty) }`); the loop body at :315/:420 is
`if cpu_apic_ids[..cpu_count.min(64)].contains(&cpu.apic_id) { return
Err(PlatformError::DuplicateNode) }` paired with `if cpu_count <
cpu_apic_ids.len() { cpu_apic_ids[cpu_count] = apic_id; }`.

**stream:** `install_from_madt` → `freeze_from_madt` → per-CPU
`CpuDescriptor` dedup before node emission.

**reach:** a MADT with more than 64 processor entries AND a
duplicate `apic_id` whose first occurrence also sits at index ≥ 64 —
the `contains` window `[..cpu_count.min(64)]` never sees ids beyond
slot 63, so such a duplicate passes this gate. Below index 64 the
check is exact.

**bound analysis:** the missed duplicate still reaches
`b.add_node(...)` — the graph builder's semantic-key dedup fires
(`DuplicateNode` on same key + same payload, `ConflictingNode` on
same key + different payload), so the malformed input is still
rejected — by a different arm and, in the payload-divergent case, a
different error kind. Kind drift + a gate that silently stops
covering; no bad node is emitted. Nit.

**severity + trigger sketch:** **nit.** Trigger: a crafted or
genuinely oversized MADT ordering the duplicate pair past index 63.

**owner suggestion:** track `seen_count = min(cpu_count, 64)` but
reject early once `topology.cpus.len() > 64` duplicates become
unrepresentable — or keep the builder as the documented authority
and drop the pretense. Audit lane does not fix.

#### F-PLAT-1-5 (nit) — `pci-program` alone breaks `cargo check` — the feature does not imply `r02b-i1-logical-topology` even though `virtio/boot_selftest.rs:322` names `platform::wiring` unconditionally

**surface:** `kernel/Cargo.toml` —
`pci-program = ["pci","virtio","iommu-program"]` —
vs `wiring`'s gate `#[cfg(feature = "r02b-i1-logical-topology")]` in
`kernel/src/platform/mod.rs`; the failing call site is
`kernel/src/virtio/boot_selftest.rs:322`
(`crate::platform::wiring::...`).

**stream:** `cargo check -p veridian-kernel --features pci-program`
→ E0433 at `boot_selftest.rs:322`.

**reach:** build-time only; `--features "pci-program
r02b-i1-logical-topology"` compiles clean, and the production build
already carries both. No runtime arm.

**bound analysis:** a developer turning on exactly the feature the
adapter tree is gated behind gets an unresolved-name error in an
unrelated module — confusing rather than unsafe. The `pci-program`
aggregate plausibly intends the whole pipeline (enumeration →
routing → wiring); the missing implication is the defect.

**severity + trigger sketch:** **nit.** Trigger: `cargo check -p
veridian-kernel --features pci-program`.

**owner suggestion:** add `"r02b-i1-logical-topology"` to the
`pci-program` feature list — or gate the `boot_selftest` use.
Audit lane does not fix.

## Notes (A-PLAT-1)

- **A-PLAT-1-1 (n)** — `REPUBLISHED_UNIT_IR` is a process-global
  overlay keyed only by `IommuUnitId` (`device_tree.rs:767`), shared
  by every `DeviceTree` instance: `iommu_unit()` shadows a unit's
  frozen IR state whenever ANY tree republishes a colliding id.
  Documented and bounded — production has exactly one tree under
  `PHASE2_STATE` and `republish_unit_ir` refuses ids the receiving
  tree does not carry — but the seam is a cross-instance shadow, not
  a per-tree record. Test-only reachable (`clear_republished_unit_ir`
  is `#[cfg(test)]`).
- **A-PLAT-1-2 (n)** — `broker_init` (wiring.rs:532) calls
  `ownership::reset_ownership()` unconditionally before the
  `PHASE2_BROKER.is_none()` idempotence check (:538-540): a second
  caller would wipe every live claim while the existing broker —
  holding tokens minted against the wiped ledger — survives. Single
  call site today (`main.rs:725`, inside the one-shot install arm);
  named because the order makes the function's "Idempotent" doc
  load-bearing rather than enforced.
- **A-PLAT-1-3 (n)** — `DeviceBroker::deliver_irq` (broker.rs:417)
  compares the requested `source` only to
  `dev.interrupt_source()` — the PM-2 primary — never to
  `resources().irq_sources()`. For DMAR-derived records the primary
  is the fabricated `PciMsi{bdf,0}` (F-PLAT-1-2), so an authored
  `LegacyIsaLine{gsi}` — the only interrupt mintable on the claim
  path — can never satisfy `declared == source`. `deliver_irq`
  itself has zero non-test callers at this head; `deliver_mmio`
  runs only from `virtio/boot_selftest.rs` against a self-built
  manifest broker, never `PHASE2_BROKER`.
- **A-PLAT-1-4 (n)** — `issue_dma_attachment`'s claim-bridge arm
  (broker.rs:270-286) admits an `Unprovisioned`/`Revoked` device when
  the presented domain's `claim_binding` resolves to a LIVE claim on
  ANY device owned by the same root — not necessarily the target
  device itself. Widening is real but authority-equivalent: the
  owner already holds the claim-derived DMA capability over both
  endpoints, so nothing is granted that could not be minted
  directly. Named for the record.
- **A-PLAT-1-5 (n)** — `clear_dma_attachment` commits
  `attachment_domain = None` / `attachment_issued = false` before
  the fallible `attachment_epoch.checked_add` (broker.rs:349-351):
  on `u64::MAX` overflow the clears would already be committed.
  Unreachable — the epoch counts per-device attach cycles, not wall
  time. Ordering-only observation.

## C. Coverage matrix

| commissioned surface | probed | outcome |
|---|---|---|
| Provenance/wiring integrity — "every leg walked" census | every relation path in `fragment.rs`/`composition.rs`/`merge.rs` re-verified; `join_iommu_inventory`/`author_endpoint_*` arms walked end-to-end; external-endpoint resolution fails closed (`UnresolvedExternalReference`) | conformant except F-PLAT-1-2 (the fabricated `interrupt_source` is an asserted-not-verified leg) and F-PLAT-1-1 (the segment match trusts a truncated field); all other legs proven at emission or merge |
| Broker session lifecycle — open→mint→dissolve ordering, Err-arm leaks, revocation reach | `DriverSession` typestate + DropBomb arm/defuse on every Err arm; `provision_device` rollback; `issue_dma_attachment` admission lattice; `revoke_device` full sweep incl. `issued_dma` clear; `retire_session` Failed-only | conformant — the revoke→re-provision door works (no deadlock), the claim-bridge arm is authority-equivalent (A-4), `deliver_irq` dead / `deliver_mmio` selftest-only (A-3) |
| Adapter twins — ACPI vs DTB divergence | arm-for-arm comparison of `acpi_pci_dma`/`dtb_pci_dma` (IORT↔iommu-map, MCfG↔reg aperture, DRHD↔SMMUv3), `acpi_pci_msi`/`dtb_pci_msi` (IORT-ITS↔msi-parent), `acpi_pci_device_routing`/`dtb_pci_device_routing` (DMAR-path↔masked-RID), semantic decode entrypoints | one divergence filed: F-PLAT-1-1 (`as u16` where the MSI twin `try_from`s); everything else field-for-field equal or stricter in DTB |
| iommu_wiring vs `kernel/src/iommu/` post-a-iommu-corr | scope ranking parity (`DeviceScope::specificity` Exact>PciBus>PciSegment ↔ `ScopeClass::rank` Scoped>Bus>Wild), same-rank conflict → `ConflictingAcpiIommuAuthorities`-class fail-closed both sides, `JOINED_DMAR_UNITS` formula `(segment<<8)\|index` ≡ `materialize_iommu_units` enumerate index, republish overlay = documented 24.8d seam | conformant — model and enforcement agree; no stale-assumption hole |
| Authority census — every CREATES/GRANTS fn gated in-hold | `register_device`/`register_iommu`/`register_rmrr_deny`/`author_*`/`set_unit_ir`/`republish_unit_ir`; `grant`/`bind`/`release`/`complete_indeterminate`/`allocate_generation`; `provision_device`/`deliver_*`/`issue_dma_attachment`/`bind_driver`/`revoke_device`/`release_provisioned`/`bootstrap_devices`; adapter `add_node`/`add_relation`/`emit_*`/`merge_fragment`/`compose_fragments` | every mint is gated by a check in the same hold — no mint-then-check ordering found; census command in §I |
| Generation/incarnation discipline | `pack_owner_root`/`claim_generation`/`attachment_epoch`/`domain.broker_token().generation()`/DeviceTree gen-exact `grant`/`bind`/`release`/`clear_dma_attachment` epoch bump/`revoke_device` epoch bump | conformant — no phys-keyed aliasing surface (F-MEM-REV-1-1's class absent) |
| Sizing arithmetic | `as`-cast census over `kernel/src/platform/` (121 hits, every narrowing case arm-checked); `checked_add/mul/sub` on all counts/offsets; `MmioWindow`/`PhysicalInterval` overflow refuse; BAR/ROM extent round-up; `pci_host_end_rid_exclusive` boundary | conformant except F-PLAT-1-1; round-up over-claim ≤4095B documented at `bar_extent`/`rom_extent` |
| Dead/deferred arms | `deliver_irq`/`deliver_mmio` production-caller census (`grep -rn "deliver_irq" kernel/src/ user/ init/` → self-only; `deliver_mmio` → `virtio/boot_selftest.rs` only, synthetic broker); `enumerate_pci_semantics` consumer census (tests only); `PciMsi{0}` role | A-3 filed; the deferred grant machinery is live surface, not a defect |
| Recount + doc truth | mechanical recount over `kernel/src` | 248 files / 146,488 LoC / 570 unsafe-keyword lines / 135 `asm!` lines — matches the expected cell exactly |

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-PLAT-1-1 | m | `process_iort` `as u16` truncates the IORT RC segment field — the MSI twin's `try_from` arm exists for the same dword; a wrapped segment runs the whole-host DMA proof on foreign evidence |
| F-PLAT-1-2 | m | `join_iommu_inventory` authors `PciMsi{bdf, message:0}` unconditionally — `declares_msi` vacuous for all production PCI records (R7 capability evidence never reaches the claim tree); `KindAbsent` dead for INTx-only |
| F-PLAT-1-3 | n | `author_bar_window` returns 1 on `Ok(false)` identical re-declare — `slots_used` double-counts → premature `WindowBound` verdicts on a second pass (unreachable today) |
| F-PLAT-1-4 | n | `freeze_from_madt` dedup scans only `cpu_apic_ids[..min(64)]` — duplicates past index 64 slip this gate (builder dedup is the backstop; error kind may drift) |
| F-PLAT-1-5 | n | `pci-program` alone fails `cargo check` — `virtio/boot_selftest.rs:322` uses `platform::wiring` without `r02b-i1-logical-topology` in the feature set |
| A-PLAT-1-1 | n | `REPUBLISHED_UNIT_IR` is a cross-`DeviceTree` overlay keyed by `IommuUnitId` only — documented single-tree assumption makes it test-only reachable |
| A-PLAT-1-2 | n | `broker_init` resets ownership before the idempotence check — a second caller would wipe live claims under a surviving broker (single call site today) |
| A-PLAT-1-3 | n | `deliver_irq` compares only `interrupt_source` — authored `LegacyIsaLine`s can never satisfy it; `deliver_irq` has zero production callers |
| A-PLAT-1-4 | n | `issue_dma_attachment` admits any same-owner bound device — authority-equivalent widening, named for the record |
| A-PLAT-1-5 | n | `clear_dma_attachment` commits clears before the fallible epoch bump — unreachable ordering nit |

## F. Context register

- Prior fixes verified in place, not re-reported: the a-iommu-corr
  corrective's enforcement (`covering_unit_index` → scope-exact
  claims → `attach_verdict` on the live IR record; `GateIrteLease`
  pre-gate provenance preserving a pre-existing SID slot;
  `msi_bind_route` under `SMOKE_MANAGER` with the CAP_SPACE →
  SMOKE_MANAGER order) is all present and consistent with the
  model-side claims — the inventory's `IommuIrState`/`attach_verdict`
  arm and the manager's `resolve_covering` rank the same scopes the
  same way. `author_mmio_window`'s idempotent identical-redeclare
  (`Ok(false)`) is the discipline F-PLAT-1-3's counter fails to
  mirror. `acpi_pci_msi.rs`'s `InvalidIortPciSegment` arm is the
  discipline F-PLAT-1-1's `as u16` lacks — same field, same table,
  sibling-validated.
- `declare/check` gap resolved: the join's `irq_sources` authored
  lines are declared AND checked (`isa_line_declared` collision
  census + `author_irq_config` on the same hold); the un-checked
  leg is the PM-2 `interrupt_source` field itself (F-PLAT-1-2).
- Boundary note: TCG-only evidence; every finding names its reach.

## G. Gaps

- **No malformed-IORT harness exists** — F-PLAT-1-1's trigger
  (a crafted RC node with segment `0x0001_0000+x`) is source-derived;
  a host-side adapter test feeding a wrapped-segment IORT through
  `decode_acpi_pci_dma` would pin the divergence end-to-end. The
  same harness would pin the `InvalidIortPciSegment` arm in
  `acpi_pci_msi`.
- **MSI-bind capability reach is unexercised end-to-end** —
  F-PLAT-1-2's claim is that `SYS_INTERRUPT_MSI_BIND` on an
  INTx-only joined endpoint mints a route: chain-derived, not run.
  A TCG scenario binding MSI on a DMAR-scope-only BDF would pin it.
- **Re-entry paths are hypothetical** — F-PLAT-1-3 and A-PLAT-1-2
  both presuppose a second call that no current caller makes; if
  re-entrant install or broker re-init is ever introduced, both
  become live on day one.
- **`enumerate_pci_semantics` is test-only** — the R7 path that
  would resolve F-PLAT-1-2 at the source (real `has_msi`/`has_msix`
  evidence) has no production consumer; its runtime posture under
  real config reads is unobserved.

## H. Recommendations

1. `acpi_pci_dma.rs:1040` — replace `as u16` with
   `u16::try_from(...) → InvalidIortPciSegment`, matching the MSI
   twin verbatim (F-PLAT-1-1).
2. `join_iommu_inventory` — stop authoring `PciMsi{bdf,0}` as the
   primary source for devices with no MSI evidence; alternatively
   make `declares_msi` read `DeviceCapabilities::MSI|MSIX` /
   `irq_sources` instead of the fabricated primary (F-PLAT-1-2).
3. `author_bar_window` — return the `author_mmio_window` bool
   (0 vs 1) instead of unconditional 1 (F-PLAT-1-3).
4. `freeze_from_madt` — either bound `topology.cpus.len()` or name
   the builder's dedup as the sole authority (F-PLAT-1-4).
5. `kernel/Cargo.toml` — add `r02b-i1-logical-topology` to
   `pci-program` (F-PLAT-1-5).

## I. Verdict command summary

    cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
    tools/check-abi-freeze.sh
    cargo check -p veridian-kernel

Authority-census command (mechanically verifiable):

    grep -rn "pub fn \(grant\|issue\|mint\|deliver\|provision\|claim\|attach\|bind\|receive\|retire\|revoke\|release\|bootstrap\|open\|complete\|acquire\|author_\|register_\|install_\|freeze_\|republish_\|set_unit_ir\|reset_ownership\|apply_dmar\|join_iommu\|materialize\)" kernel/src/platform/ | grep -v test

`as`-cast census command:

    grep -rn "as u8\|as u16\|as u32\|as usize\|as u64" kernel/src/platform/ | grep -v "test\|/// \|// "

Production-caller census for the deferred grant doors:

    grep -rn "deliver_irq" kernel/src/ user/ init/ | grep -v "platform/broker\|platform/ownership.rs\|test"

Recount:

    find kernel/src -name '*.rs' | wc -l            # 248
    find kernel/src -name '*.rs' -exec cat {} + | wc -l   # 146488
    grep -rn "unsafe fn\|unsafe {\|unsafe impl" kernel/src | wc -l   # 570
    grep -rn "asm!" kernel/src | wc -l              # 135

Results recorded verbatim in `kernel/logs/solo-integration/audit-plat-1.cmd.txt`.
TCG-only evidence; never claim hardware.

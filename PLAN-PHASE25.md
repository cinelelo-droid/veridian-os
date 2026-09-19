# PLAN-PHASE25 — R0.7 (Intel VT-d) implementation track

**Base:** `hoplite/parion-f1e092d0` @ `1d464b2b`
(phase24 24.4 — ownership gates). **Track:** R0.7 — Intel VT-d —
"mesmos gates + hardware → Passthrough" (RING0_ROADMAP row).

**Why now:** Phase 24.5b has closed (recovery probe → authorized DMA
activation); the R0.6 contract is RATIFIED-AMENDED and every
backend-agnostic software surface (CapType::DmaDomain=17, syscalls
60–66, quiesce/fault surfaces, ownership gates) already exists. R0.7's
gate needs an Intel backend design + implementation + evidence —
starting from the Phase-25.1 audit (`docs/ring0/R0_7_VTD_SURFACE_AUDIT.md`).

**What Phase 25 produces:** the rulings below, then a VT-d backend
that satisfies the same R0.6 gate set on Intel hardware/emulation:
DMAR-driven unit discovery joined to the Phase-24 inventory,
root/context programming, per-domain/IOVA invalidation, interrupt
remapping, hardware-fault drain into `DmaDomainObject`, and the
attach/detach path — each host-doable piece landed before its
hardware-gated evidence.

Rulings marked *(provisional — architect owns)* are this plan's best
read of the audit; they need architect confirmation before
implementation steps start.

| ID | Ruling (provisional unless ratified) |
|---|---|
| P25-R1 | Contract: no R0.6 re-ratification. VT-d implements the existing contract; the bilingual wording ("DTE (AMD) or context entry (Intel)") already covers it. |
| P25-R2 | Legacy-mode root/context first; scalable mode + extended context deferred behind `ECAP.ECS` probe (DQ-25-1). |
| P25-R3 | Per-bus context tables (spec topology); the shared-single-context-page model is a defect to fix, not a design (GAP-25-2). |
| P25-R4 | Invalidation scope = domain-scoped (DID) with page-selective (PSI) where `CAP.PSI`/`ECAP` allows; global is §5.5 fallback only (GAP-25-1). DID source = cap's `iommu_domain`. |
| P25-R5 | Interrupt remapping implemented before any attach succeeds — `ECAP.IR` → IRTE table → `GCMD.IRE`; the §5.1 gate already exists at the syscall layer (GAP-25-3). |
| P25-R6 | DMAR→inventory join authors `DeviceResources.dma_scope` per PCI endpoint; scope-exactness enforced via `covers()`/`resolve_protection`, not segment-or-include-all (GAP-25-6/9). |
| P25-R7 | RMRR → deny-list policy in the assignment gate + documented preserve; identity-mapping deferred unless a target device requires it (DQ-25-6). |
| P25-R8 | Fault drain = polled pass (no IRQ route in this phase — GAP-23-5 precedent): FSTS/FRCD → `DmaFault` → `fault_log` → quarantine coupling (DQ-25-7). |
| P25-R9 | `intel_encoding.rs` pure module mirrors `amd_encoding.rs` before any gated MMIO path touches the formats (GAP-25-8). |
| P25-R10 | Single-vendor invariants: `allocate_domain_root`, `attach_and_program_device`, `verify_domain_translation` resolve per-device unit→backend, never "any-Intel" (GAP-25-7). Both-tables posture matches the adapter's fail-closed rule unless the architect overrides (DQ-25-4). |

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| 25.1 | VT-d surface/design-prep audit memo | ✅ done | this commit |
| 25.6 | DMAR→inventory join: MULTISCOPE-REDUCTION-1 lifted — units express all declared scopes; `join_iommu_inventory` authors `DeviceId::Pci` endpoints with `dma_scope`; claim mints `Authority(DeviceDma)` only on scope-exact `resolve_protection` coverage (PCI). DMAR→install boot feed deferred to the boot lane (install_from_madt input is main.rs-owned). | ✅ done (host) | 1110f02..6111aca |
| 25.2 | `intel_encoding.rs` pure encoders/decoders + golden-vector host tests | ✅ done | this commit |
| 25.3 | CAP/ECAP probing: `intel_caps.rs` pure probe-policy module; `IommuUnit.intel_caps: Option<VtdUnitCaps>` cached at discovery (iommu-program-gated probe; DQ-25-9 answered = per-unit cached snapshot on the unit, `IommuUnitTables` untouched). Decision paths read the cache, not MMIO: IOTLB offset from ECAP.IRO, FRCD window FRO-derived (0x40/0x48→FEADDR-collision defect fixed at all read sites). AW = narrowest SAGAW∩MGAW recorded for 25.4/25.5; DID width cached for P25-R4; ECS/SMTS recorded-not-enabled (P25-R2). r01a-host: 1361/0/19. | ✅ done (host) | 61604e1..3bb25dd |
| 25.6b+25.7 | DMAR→install last mile + RMRR deny-list: `acpi::dmar` compiles under r02b-i1; `BootResourceHints.dmar` carries the parsed table and `install_from_madt`→`apply_dmar_inventory` joins DRHD units (non-PCI scope kinds skip fail-closed) + authors RMRR deny entries (`RmrrDenyEntry`, bounds preserved for a later identity-map lane). Policy: `rmrr_covered`/`identity_map_policy` inputs; deny evaluated FIRST → `Blocked(RmrrRequiresIdentityMap)` (P25-R7; escape hatch unwired per DQ-25-6). Attach gate gathers `rmrr_covers` — RMRR-covered devices cannot be assigned. 15 r25_7 host pins; suite 1339/0/19. | ✅ done (host) | 3e4a573..d37f172 |
| 25.9 | Hardware-fault drain (GAP-25-10, P25-R8, DQ-25-7): polled per-unit FSTS→FRCD drain — pure policy core in `iommu/fault.rs` (FRCD→`DmaFault` per fault class, oldest-first `drain_order` from FRI, `DomainDrainBudget`=4/pass, `fsts_ack_mask` PPF-held-while-pending), MMIO walker `drain_unit_faults` following the §4.5 order (read → CE re-point to blocked + DID extract → domain-scoped CCMD/IOTLB invalidate → `dma_domain_process_fault` → FRCD.F release → FSTS ack last); DID→domain via `dma_domain_by_iommu_did` (`iommu_domain` binding; unknown DID = kernel-level record, no panic); `iommu::drain_faults` invoked at the DMA-family syscall boundary. Pass budget 8; overflow marks (PFO counted), residue re-polls. r01a-host: 1391/0/19. | ✅ done (host) | this branch |
| 25.8 | Interrupt-remapping data model + attach gate: `intel_ir` pure module (§5.4 `IrEnable` state machine over `IrRegs`, direct-mapped source-id→IRTE indexing, IRTA sizing ceiling 2048); `IntelIrTable` in `IommuUnitTables`; `GCMD.IRE` enable inside `program_blocked_unit` gated on cached `caps.interrupt_remap` (absent → skip, §5.2 preserved); `program_device_irte` at attach; `IommuIrState` published manager→inventory (`set_unit_ir` in `apply_dmar_inventory`); §5.1 gate checks enabled+programmed verdict — fail-closed `UnsupportedBackend` polarity unchanged; DQ-25-8: remappable-format only, CFI never set. 13 r25_8 host pins; suite 1404/0/19. | ✅ done (host) | 8b23ccc..9d0045d |
| 25.4 | Per-bus context-table model (GAP-25-2, P25-R3): `IommuUnitTables.intel_contexts: IntelContextMap` — one context page per covered bus via `ensure_context_table`, blocked root written per covered bus (no shared-page dev:fn collision). Scope-exact selection (GAP-25-6): new pure `iommu/scope.rs` (`UnitScope::covers`, `resolve_covering`, `resolve_device_backend`; scoped > INCLUDE_ALL, uncovered/conflicting fail closed) — `program_device_context` and 25.8's `program_device_irte` program only the covering unit. Per-device backend resolution (GAP-25-7, P25-R10): `device_backend`/`domain_table_backend`/`ensure_domain_root` replace the three Intel-if-any picks (attach, verify, map/unmap/revoke, selftest walk); domain roots lazy + kind-verified; mixed DMAR+IVRS posture fails closed (DQ-25-4). Cached `caps.aw` adopted in context entries + SLPT depth (`domain_intel_aw`, `did_supported` bound); `SELFTEST_IOVA_BASE` → 256 GiB for aw=1. New `IommuError::ConflictingIommuCoverage`. Rebased onto f787d98 (25.7/25.8/25.9 merges). r01a-host: 1435/0/20 (+12 pins). | ✅ done (host) | bcc1d75..a197769 |
| 25.5 | Invalidation-scope implementation (GAP-25-1, P25-R4, DQ-25-3): new pure `iommu/intel_invscope.rs` decides the per-unit `{context, iotlb}` plan — DID-scoped descriptors when a domain id is present, page-selective IOTLB (IVA+IH) where CAP.PSI and a MAMV-legal `covering_am` window cover the range, degrading to domain scope with a recorded `PsiDegrade` rather than under-invalidating. Global is only the named §5.5 fallback: `BootSetup` (program_blocked_unit), `NoDomain` (flush_iotlb/smoke epilogue), `DidWidthExceeded`, `CachingMode` (CAP.CM untagged entries). `run_invalidate_plan` in intel_vtd.rs executes a plan (CCMD then IVA→IOTLB; bounded ICC/IVT polls; CAIG/IAIG readback logged, hardware-gated). Rewired: program_device_context scopes to the domain DID; flush_domain(domain, range) replaces global-on-map/unmap; 25.9's fault drain rides the shared plan; revoke + selftest use `flush_iotlb_domain`. r01a-host: 1429/0/19 (+13 pins; measured base 1416). | ✅ done (host) | this branch |
| 25.10 | Attach/detach Intel path (GAP-25-13, P25-R4/R5): production `dma_domain_attach_device`/`dma_domain_detach_device` arms under `all(not(test), iommu-program, virtio, r02b-i1-logical-topology)` — broker/inventory exist only under the topology feature. Ordering preserved: coverage → `may_be_assigned` (real RMRR/coverage/unit evidence; §6.5 predicates carry honest unknowns — no capability-chain walker exists — so the verdict fail-closes `Blocked`; gate not widened) → §5.1 `attach_verdict` → `issue_dma_attachment` → `attach_and_program_device` → bookkeeping; every post-gate failure unwinds the issuance and a record-push failure unwinds the hardware leg. DID materialization: `DmaDomainObject::bind_iommu_did` stamps the allocated VT-d DID after `program_device_context` succeeds (idempotent same-DID, typed refusal on conflict, never cleared — the binding outlives the `attached_devices` record so mid-detach faults still resolve DID→domain; first attach constructs `DmaDomainAuthority` for `open_authorized_domain`, re-attach reuses the stamped DID). Detach: `intel_vtd::unprogram_device_context` = CE quiesce/clear (`quarantine_device_context`) → IRTE drop (`unprogram_device_irte` — lo/present first; sid record kept so the §5.1 gate stays passable for re-attach) → `InvalidatePlan::for_domain` scoped flush on the covering unit (CE-absent → record's `domain.0`); `detach_and_deprogram_device` re-keys the assignment to the blocked domain LAST; the cap arm removes the record + `clear_dma_attachment` only after the leg proves out. NOTED: production attach stays fail-closed — §6.5 evidence has no source, and the frozen tree's `IommuIrState` is always `absent()` (`apply_dmar_inventory` inside the r02a1 freeze precedes `iommu::program`) — publishing post-program IR state is a follow-up. `kernel_quiesce_dma_domain_unlocked` unchanged (G-19-1 non-blocking). r01a-host: 1442/0/19 (+13 pins). | ✅ done (host) | this branch |
| 25.11 | QEMU `intel-iommu` emulated evidence (TCG, q35, `-accel tcg -cpu max`; QEMU 6.2 has no `dma-translation` property — translation is unconditional under GCMD.TE — runner probes `-device intel-iommu,help` and uses `intremap=on`): new `tools/run-r25-11-tcg.sh` (TCG variant of run-iommu-kvm.sh, r24-6b staging rules) ran three feature tiers — `iommu-smoke` (discovery + blocked assignment), `iommu-program` (caps + blocked programming, no TE), `pci-program,iommu-program-confirm` + virtio_blk_driver.elf (full chain). Evidence in `kernel/logs/r25-11/logs/r25-11-tcg{,-smoke,-dry}.log` + per-run `.cmd.txt` sidecars (command/exit/sha256; all marker chains in order, exit=124 designed timeout). Observed (TCG): DMAR phys=0xfb74000 → DRHD segment=0 base=0xfed90000 scopes=8 (IOAPIC 0xff:00.0 + 7 PCI); CAP/ECAP readback cap=0x00d2008c22260206 ecap=0x0000000000f00f4a → sagaw=2 mgaw=39 did=16 aw=1 psi nfr=1 frcd_off=0x220 iotlb_off=0xf8 ir ecs=false; RTADDR/GCMD.SRTP→GSTS.RTPS; boot-setup global invalidate (CAIG/IAIG logged-not-asserted); GCMD.TE→GSTS.TES; selftest SLPT IOVA→HPA leaf-PTE readback PASS; broker attach → context programmed did=2 (scope-exact) → driver virtio DMA round-trip PASS through the emulated IOMMU; revoke unmap+flush → induced fault FSTS.PPF `frcd=0x40020000:0xc000000600000018` (sid=0x0018 reason=0x0106, real payload — QEMU stderr corroborates `vtd_iommu_translate: detected translation failure`); `drain_faults()` consumed it (records=1 unresolved=1 — did resolves but the selftest domain is manager-level, no cap-space delivery target; quarantine+scoped invalidate+F release+W1C ack all ran). IR enable fail-closed by design on this unit (IOAPIC scope sid 0xff00 > IR_TABLE_MAX_SID=2047 pinned by r25_8) — emulated-platform-gated, IRTA/SIRTP still hardware evidence. In-lane fix: `boot_selftest` used `revoke_device` on ProvisionedState sessions (Bound/Active-only since F-11) → `release_provisioned`; drain hooks wired into program epilogue + post-revoke probe. r01a-host 1442/0/19 baseline; cargo-check matrix clean. | ✅ done (TCG emulated; IR/IRTA + hardware gate → 25.12) | this branch |

## Steps

| Step | Description | Doability | Depends on |
|---|---|---|---|
| 25.2 | `intel_encoding.rs` pure encoders: root/context entries (legacy + extended shape), SLPT PTE, CCMD/IOTLB descriptors (domain + PSI), IRTE, FRCD decode, CAP/ECAP field extraction. Golden-vector host tests. | host | — |
| 25.3 | CAP/ECAP capability probing: decode SAGAW/ND/PSI/NFR/FRIO/IR/ECS at discover; cache per unit (`IommuUnit`/`IommuUnitTables` extension per DQ-25-9); AW selection + DID width consumed by P25-R4/R2. | host (decode+policy); probe itself gated | 25.2 |
| 25.4 | Per-bus context-table model + scope-exact unit selection (`covers()`); per-device-unit backend resolution replacing the three "any-Intel" picks. | host | 25.2 |
| 25.5 | Invalidation-scope implementation: domain-scoped (DID) + PSI descriptors via the new encoders; `flush_domain`/context-program/`map_unmap` call sites; global retained as fallback. | encoders+logic host; completion gated | 25.3, 25.4 |
| 25.6 | DMAR→inventory join: DMAR scopes → `DeviceScope` authoring path (lift MULTISCOPE-REDUCTION-1 or express all scopes), PCI endpoint entry into `device_tree`, `resolve_protection` per-device coverage; claim path mints `Authority(DeviceDma)` from populated scopes. | host | — (parallel) |
| 25.7 | RMRR policy: deny-list in `IommuAssignmentInput`/policy evaluation; fail-closed verdict for RMRR-covered devices unless identity-map policy exists. | host | 25.6 |
| 25.8 | Interrupt-remapping data model + gate: IRTE table type in `IommuUnitTables`, source-id→IRTE indexing, IR-table alloc/enable sequence (`GCMD.IRE`), attach gate re-pointed from refuse to check IR state. | host model; enable gated | 25.2 |
| 25.9 | Hardware-fault drain: polled FSTS/FRCD → `DmaFault` translation → `DmaDomainObject.fault_log` + storm budget + clear/ack per §4.5. | mapping host; delivery gated | 25.3 |
| 25.10 | Attach/detach Intel path: coverage → broker policy → IR check → `program_device_context` → bookkeeping; detach = quiesce + context-clear + domain-scoped invalidate. | plumbing host; behavior gated | 25.5, 25.8 |
| 25.11 | QEMU `intel-iommu` emulated evidence: `iommu-smoke`/`iommu-program` run, register readback, translation roundtrip, fault-path selftest. | emulated (TCG) | 25.4–25.10 |
| 25.12 | R0.7 gate evidence: real-hardware VT-d run (CAP/ECAP, enable, per-domain invalidate, IR, fault injection, attach/detach, passthrough probe) → `IOMMU_STATE.md` R0.7 section + roadmap flip. | **hardware** | 25.11 |
| 25-rev | Read-only adversarial+fidelity review of 25.2–25.11 → `REVIEW-INTERNAL-PHASE25-2026-09-19.md` (verdict: DEVIATION — 5 major / 7 minor / 9 notes; IOTLB DR/DW+IAIG bit bugs, GCMD IRE-drop at attach, map-record-after-hw leak, dead quarantine arm, unreachable §5.1 gate). | review | this branch |

Step numbering is provisional — the architect may re-scope. The
design questions this plan must resolve are `DQ-25-1..10` and the gap
register is `GAP-25-1..14`, both in the audit memo.

## Sign-off

| Role | Sign-off |
|---|---|
| IMPLEMENTER-D (25.1 audit) | this commit — `phase25 25.1` |
| ARCHITECT (plan rulings + step acceptance) | — |
| RE-REVIEWER (R0.7 gate close-out) | — |

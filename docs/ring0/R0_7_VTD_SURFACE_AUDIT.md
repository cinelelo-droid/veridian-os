# R0.7 Surface/Design-Prep Audit — Intel VT-d

Phase 25.1 (audit-only). Scope: inventory every IOMMU-adjacent kernel
surface, split it vendor-neutral vs AMD-Vi-assuming vs VT-d, state the
ACPI/DMAR reality and where it would join the Phase-24 resource-bearing
inventory, assess what Phase 25 can implement and test without VT-d
hardware, and supply the design questions + gap list a Phase-25 plan
needs. Mirrors the Phase 23.1 (`R0_8_SURFACE_AUDIT.md`) method.

**Evidence boundary (R-23-4 precedent):** everything below is
host/TCG-readable source truth. `iommu-program` code paths are
compile-gated and off the default profile; no claim here is runtime or
hardware evidence. Real DRHD MMIO, translation enablement, per-domain
IOTLB invalidation, interrupt remapping, scalable mode, fault delivery,
and device passthrough are named hardware-gated deferrals, not findings.

Line anchors are to `hoplite/parion-f1e092d0` @ `1d464b2b`.

---

## (a) Inventory — every IOMMU-adjacent kernel surface

### A.1 Common in-memory layer — `kernel/src/iommu/` (vendor-neutral by construction)

| Surface | Anchor | Vendor split |
|---|---|---|
| `IommuBackendKind::{IntelVtd,AmdVi}` | mod.rs:62 | neutral enum; no "Unsupported" variant — absence of units is `UnsupportedIommu` error |
| `IommuUnit` (backend, segment, register_base, include_all, `scope_devices`≤32, `tables`, `translation_enabled`, `cmd_tail`) | mod.rs:92–104 | neutral fields; `tables` is the vendor-tagged carrier (A.2) |
| `IommuManager` (units≤8, domains≤8, assignments≤64, table_pages≤32, `blocked_domain`) | mod.rs:154–160 | neutral; `SMOKE_MANAGER` static at :162 |
| `IommuTableKind` 7 variants | mod.rs:75–83 | Intel: RootTable/ContextTable/SecondLevelRoot; AMD: DeviceTable/CommandBuffer/EventLog/PageTableRoot |
| `DmaDomain` (iommu-internal): id, `DmaDomainState::{Blocked,ReadOnlyProbe,GuestCandidate}`, `second_level_root`, mappings≤4, `authority` + `authorize_mapping` | domain.rs:28–114 | neutral; state names are generic, not AMD/Intel terms |
| `IommuCoverage::{Known,Unknown,Missing}` + `IommuUnit::covers` | mod.rs:68,134–143 | neutral |
| `DeviceAssignment` (bdf→domain, `hardware_programmed`) | mod.rs:146 | neutral |
| `IommuError` 12 variants | mod.rs:38–50 | neutral |
| `bounds::validate_map_range`, `allocate_table_byte_count` | bounds.rs | neutral |
| `fault::{log_intel_fault_status,log_amd_event_status}` | fault.rs:3–32 | two vendor arms behind one module; **observation/logging only — no drain into any fault object** |
| `selftest::run_selftest` | selftest.rs:47+ | `#[cfg(iommu-program)]`; map→readback→unmap→flush roundtrip + fault-register path; explicitly documents the unit-level fault substitution (`method=` marker, :16–22) |

**Dispatch arms on the manager:**

| Function | Behavior | Vendor note |
|---|---|---|
| `discover_into` | parses **both** DMAR and IVRS when both present — "treating units independently" (mod.rs:230–234) | no single-backend selection anywhere; vendor is a per-unit property |
| `create_blocked_domain` / `set_blocked_domain` / `attach_device` | memory-model only (mod.rs:245–273) | neutral |
| `map_iova`/`unmap_iova` | `not(iommu-program)` → `UnsupportedMapping` after bounds check (mod.rs:276–307); `iommu-program` → backend SLPT write (mod.rs:312–431) | neutral front door; per-unit SLPT format differs by backend inside |
| `flush_iotlb` | stub without `iommu-program` (:446); `iommu-program` calls **both** `intel_vtd::flush_domain` and `amd_vi::flush_domain` unconditionally (:454–459) | global-only on both sides |
| `create_authorized_domain` / `bind_domain_authority` | `iommu-program` only (:433–442,:463–480) | neutral; authority is broker-issued `DmaDomainAuthority` |
| `program_blocked_domains` | per-unit backend dispatch on `IommuBackendKind` (:515–524) | correct per-unit dispatch |
| `allocate_domain_root` | picks `IntelSecondLevelRoot` if **any** Intel unit exists, else `AmdPageTableRoot` (:635–650) | **whole-manager vendor pick — not per-device**; see GAP-25-7 |
| `attach_and_program_device` | `iommu-program`; "prefer the Intel backend when present" (:867–888) — calls `program_device_context` when any Intel unit exists, else returns `Ok(())` for AMD | AMD per-device programming is a no-op (F-15-2 standing); Intel-arm unit choice is first-Intel-covering-segment-or-include-all, **not** scope-exact (GAP-25-6) |
| `verify_domain_translation` / `intel_fault_snapshot` / `open_authorized_domain` | `iommu-program` wrappers (:841–861,:894+) | `verify_domain_translation` also picks Intel-if-any (:899) |
| `smoke` / `program` boot fns | `main.rs:204/208/219/223`, gated `iommu-smoke`/`iommu-program` | neutral drivers |

**Feature chain (kernel/Cargo.toml:88–96):**
`iommu = [acpi, pci]` → `iommu-smoke = [iommu, gpu-discovery]` →
`iommu-program = [iommu-smoke]` → `iommu-program-confirm = [iommu-program]`;
`virtio = [pci, iommu]`; `pci-program = [pci, virtio, iommu-program]`.
Default profile: no IOMMU code path executes; `acpi::probe` still records
the DMAR/IVRS *descriptors* unconditionally (§c).

### A.2 Per-unit table carrier — `kernel/src/iommu/tables.rs`

`IommuUnitTables` (:6–24) holds `intel_root`, `intel_context`,
`amd_device`, `amd_command`, `amd_event` as `Option<PhysAddr>` — the
union-of-vendors shape. One slot each; nothing carries per-bus context
tables, an IR table, an event-log head/tail cursor for Intel, or a
PASID/scalable-mode table set.

### A.3 AMD-Vi backend — `kernel/src/iommu/amd_vi.rs` + `amd_encoding.rs`

| Surface | Anchor | State |
|---|---|---|
| `discover_units(&IvrsTable)` | amd_vi.rs:47–111 | read-only, ungated; dedupes QEMU's dual IVHD (0x10+0x11) by (segment,base); allocates device table (2 pages/256 entries), command buffer, event log; IVMD → deny-list log |
| `program_blocked_unit` | :123–205 | `iommu-program`; writes blocked DTEs (V=1,TV=0) for all 256 entries in RAM, then — only under `confirm_te` — MMIO sequence dev-table→cmd-buf→evt-log→Control(IommuEn\|EvtLogEn\|CmdBufEn)→poll run |
| SLPT map/unmap/`read_leaf_pte` | :288–343 | `iommu-program`; 4-level AMD PTE format via `amd_encoding` |
| `read_event_status` | :350–353 | STATUS masked to EVT_OVF\|EVENT_INT; **no event-log entry decode** |
| `flush_domain` | :365–427 | command-buffer INVALIDATE_IOMMU_PAGES(**domain_id = 0**, S=1 all-pages) + COMPLETION_WAIT; encoder accepts a domain id (amd_encoding.rs:186) but the call site never passes a real one |
| per-device DTE programming | — | **absent** (F-15-2): `encode_translating_dte`/`dte_for_domain` exist (amd_encoding.rs:103–151) with no production caller; `attach_and_program_device` AMD arm returns `Ok(())` |
| interrupt remapping | — | absent: `encode_control_enable` (:202) sets only IommuEn\|EvtLogEn\|CmdBufEn — no `IntRemapEn` |

`amd_encoding.rs` (216 lines) is the **pure-encoder** pattern: 256-bit DTE,
PTE, 16-byte command, MMIO offsets, control/status — bit-exact against the
QEMU 10.x `amd-iommu` model, `no unsafe`, host golden-vector tested. This is
the shape a VT-d `intel_encoding` module should mirror and currently does
not have (GAP-25-8).

### A.4 Intel VT-d backend — `kernel/src/iommu/intel_vtd.rs` (614 lines)

| Surface | Anchor | State |
|---|---|---|
| `discover_units(&DmarTable)` | :62–105 | read-only, ungated; per DRHD: register-base 4 KiB-alignment reject, unit + scope BDFs (`scope_to_bdf` :192), allocates **one** root page + **one** context page per unit; RMRRs logged as "deny-list candidate" only (:95–102) |
| `program_blocked_unit` | :108–190 | `iommu-program`; `write_blocked_root_table` (:202–231) points **every** root entry at the unit's single context table (zeroed = all devices blocked); then CAP/ECAP/GSTS/FSTS/FRCD read + log, and — only under `confirm_te` — RTADDR→SRTP→context-global-invalidate→IOTLB-global-invalidate→clear-faults→GCMD.TE→poll GSTS.TES |
| `program_device_context` | :411–508 | `iommu-program`; writes root entry (bus) + context entry (dev:fn) routing to the domain SLPT root; **legacy-mode context only**: CE low = SLPTPTR\|P, CE high = `DID[23:8]` (from `DmaDomainId`) \| `AW=2` (4-level/48-bit); then SRTP + global context + global IOTLB invalidate + TE-if-off |
| SLPT (`slpt_leaf`/`map_domain_page`/`map_domain_range`/`unmap_domain_range`/`read_leaf_pte`) | :275–403 | `iommu-program`; IA-32e-style 4-level walk, 48-bit cap, P\|RW flags |
| `read_fault_regs` | :513–520 | FSTS + FRCD lo/hi snapshot, read-only |
| `flush_domain` | :525–536 | **global** context + global IOTLB invalidate per Intel unit — comment: "global invalidation is the fail-closed safe choice until per-domain ids are wired" |
| `VtdRegs` MMIO accessor | :560+ | F-17 guard: firmware register base re-validated as 4 KiB-aligned in all profiles |
| Register constants | :22–60 | CAP/ECAP/GCMD/GSTS/RTADDR/CCMD/FSTS/FRCD lo/hi + GCMD.TE/SRTP, GSTS.TES/RTPS, CCMD.ICC/GLOBAL, IOTLB.IVT/GLOBAL — **inline, no pure-encoder module** |

**Explicit absences in the Intel backend (all named here, none claimed
elsewhere):**

- **Interrupt remapping:** ECAP is read (:144) but `ECAP.IR` is never
  checked; `GCMD.IRE` is never written; no IR-table allocation/type exists.
  The R0.6 §5.1 precondition is instead enforced fail-closed at the syscall
  layer (§b, attach arm).
- **Scalable mode:** no scalable-mode root/context/extended-context
  structures, no PASID tables, no `RTADDR.SM` handling, no ECAP.SMPWC/ECS
  probing. Nothing in the tree models it.
- **Per-domain/IOVA invalidation:** `CCMD`/`IOTLB` use only the global
  bits; no domain-id (DID)-scoped or page-selective (PSI) descriptors are
  encoded or issued. DID is *written into* the context entry (:468) but
  never *used* for invalidation.
- **CAP/ECAP capability probing:** CAP is read and logged but nothing is
  decoded — SAGAW (which AW values are legal), NFR/FRIO (fault-record
  count/offset), PSI, ND (DID width), drain-write/read flags are all
  unconsulted. AW=2 is hardwired (:464–468); the IOTLB register offset is
  recomputed from ECAP each call (:258) but nothing is cached per unit.
- **Per-bus context tables:** one context page per unit; every root entry
  points at it. Correct for a shared *blocked* context; wrong for
  per-device programming — `program_device_context`'s `(dev<<3|fn)` index
  collides across buses (GAP-25-2).
- **RMRR:** parsed and preserved; no identity-mapping and no deny policy
  beyond a log line (§c).
- **ATSR/RHSA/ANDD/SATC:** preserved as structures, never interpreted (§c).
- **Fault delivery:** FSTS/FRCD read + log at program time and in the
  selftest; no drain into `DmaDomainObject.fault_log`, no ISR, no
  FRCD clear/ack protocol beyond boot-time `clear_faults` (:268).

### A.5 Capability + syscall surface (unconditional, backend-agnostic)

| Surface | Anchor | Notes |
|---|---|---|
| `CapType::DmaDomain = 17` | capability.rs:230 | legal rights `R\|W\|G\|V` (EXECUTE rejected, :102); `table()` → `TableId::DmaDomain` (:305) |
| `CapType::Authority = 18` | capability.rs:244 | Phase-24.2; grant classes 1/2/3 = `AuthorityGrantClass::{VmHosting,DeviceDma,BrokerFacing}` (device_tree.rs:225–232); non-delegable, non-IPC-transferable, non-retypeable |
| `DmaDomainObject` | dma_domain.rs:77–109 | lifecycle `Created→Active→Quiescing→Quiesced` / `Faulted→Quarantined` (:39–54); `containment_confirmed` (A-16-5), `memory_domain`, `broker_token`, `iommu_domain: Option<u16>`, mappings≤16, `attached_devices`≤8 (full `(id,domain,gen)` tokens), `fault_log`≤4, `quarantine_budget`=1, `notification` |
| `SYS_DMA_*` 60–66 | abi.rs:107–127; dispatch mod.rs:4723–4854 | CREATE(60)/QUIESCE(61)/MAP(62)/UNMAP(63)/ATTACH(64)/DETACH(65)/GETFAULT(66); 67–69 reserved+stubbed |
| `dma_domain_create` | space.rs:2704 | authority = `lookup_dma_creation_authority` (:2673): **tagged `VirtioDevice` (VM_AUTHORITY_TAG) or `Vm` cap + WRITE + CDT-valid** — the `Authority(DeviceDma)` cap is minted by claims (space.rs:2305) but not yet accepted here (Phase-24.5 re-point, PLAN-PHASE24 step 24.4) |
| `dma_domain_map`/`unmap` | space.rs:2799/:2910 | perms rule: Frame rights must imply requested DMA perms (`GRANT` alone insufficient, A16-D-5); bookkeeping + `dma_ref_count`; no hardware table write |
| `dma_domain_quiesce` / `kernel_quiesce_dma_domain` | space.rs:2961–3047 | preflight refuse-with-zero-mutation; no `iommu-program` backend + attached devices ⇒ `Quarantined` + `containment_confirmed=false` (fail-closed honest leak) |
| teardown rank | `destroy_cspace` | `Vcpu → Vm → DmaDomain → GuestMemory`; drain path `claim_drain_entry` (space.rs:3056+) quiesces unreferenced domains via deferred reclaim — never blocks inside `CAP_SPACE` |
| `dma_domain_process_fault` / `dma_domain_get_fault` | space.rs:3325/:3445 | software fault-record path: reason/iova/attachment-id, storm budget → quarantine, owner notification field; **no hardware fault feed exists** |
| `dma_domain_attach_device` | space.rs:3470–3641 | `not(test)` → `UnsupportedBackend` immediately (:3480–3486). `#[cfg(test)]` arm: VirtioDevice-handle → `PciBdf`/`DeviceId` → dedup check → kernel-gathered `IommuAssignmentInput` (coverage from `resolve_protection` :3564, synthetic ACS/peer evidence noted honest :3575–3594) → `PHASE2_BROKER.may_be_assigned` (:3607) → on pass, **still refuses `UnsupportedBackend` — the §5.1 IR precondition** (:3635–3639) |
| `dma_domain_detach_device` | space.rs:3650+ | same shape: `not(test)` → `UnsupportedBackend`; test arm → `clear_dma_attachment` bookkeeping |
| `virtio/handoff.rs` | :42–94 | `VirtioDeviceEntry`: broker-issued `DmaDomainAuthority<16>` + `MMIOGrant` + `bdf` + `iommu_domain` (iommu-program) + mint-once `handed_off`; `VIRTIO_DEVICES` table ≤4. The G3 revoke path (unmap→flush→fault-probe doorbell) is the only hardware-fault *exercise* — `all(virtio,pci-program)` |

### A.6 Platform layer (inventory, ownership, wiring)

| Surface | Anchor | Role |
|---|---|---|
| `PlatformDevice` + `DeviceResources` | device_tree.rs:145–217,:287+ | `mmio`≤N windows, `irq_sources`, **`dma_scope: Option<DeviceScope>`** — the Phase-24.1 hook for DMA authority extent |
| `DeviceScope` | device_tree.rs:369–430 | `Exact(DeviceId)` \| `PciSegment{segment}` \| `PciBus{segment,bus}` \| `PlatformNamespace{ns}`; `contains()` decidable without enumeration |
| `AuthorityRecord` / `AuthorityGrantClass` | device_tree.rs:225–280 | claim namespace-2 records (VM_HOSTING authored at wiring.rs:153) |
| `register_device` scope checks | device_tree.rs:588+ | declared `dma_scope` must contain the device; global scope non-overlap enforced at declare time |
| `iommu_wiring` | iommu_wiring.rs:1–129 | `FirmwareIommuScope`/`FirmwareIommuUnit` (segment, include_all, scope list) → `materialize_iommu_units` (:93) reduces each unit to **one** platform scope (`include_all`→`PciSegment`, else **first scope only** — MULTISCOPE-REDUCTION-1, documented :88–92); `resolve_protection` (:121) maps no-unit ⇒ `DeviceProtection::Blocked` (unprotected-deny) |
| `platform/ownership.rs` | :1–572 | `owns(DeviceId,claim_gen)→OwningRoot` table (≤64), claim generations, CDT-keyed `DeviceBindingTable` (≤64); all leaf-lock under `CAP_SPACE` |
| `wiring::install_from_madt` + `author_declared_resources` | wiring.rs:103–159,:466–479 | Phase-24.1 **static** authoring: declared test device (MMIO 0xFE80_0000+4 KiB, IRQ 11, **dma_scope None**), framebuffer, reserved page, VM_HOSTING authority record. **Every authored record has `dma_scope=None`** — no DMA-capable inventory exists at boot |
| `broker_init` / `PHASE2_STATE` / `PHASE2_BROKER` | wiring.rs:445; main.rs:608–617 | broker custody = MADT IOAPICs + the declared records; `may_be_assigned` = custody gate + pure `IommuAssignmentPolicy` (policy.rs:91+) |
| `platform/adapters/*` (P2-R6..R9) | acpi_pci_dma.rs, acpi_pci_device_routing.rs, pci_dma.rs, pci_enumeration.rs | semantic-graph DMAR/IVRS decode — **test-only consumers** (phase5-platform-adapters); no production caller in kernel/src (verified by rg: `decode_acpi_semantics`, `resolve_acpi_pci_device_iommu`, `enumerate_pci_semantics` appear only under `kernel/tests/`) |

### A.7 Terminology split — AMD vs Intel vs neutral

| Concept | Neutral layer | AMD-Vi | Intel VT-d |
|---|---|---|---|
| per-device routing entry | (none named) | **DTE** — 256-bit, device-ID-indexed Device Table | **Root entry (per bus) + Context entry (per dev:fn)** — 128-bit each; *extended-context* in scalable mode (unimplemented) |
| translation root | `second_level_root: PhysAddr` | `AmdPageTableRoot`; DTE.Mode field | `IntelSecondLevelRoot`; context `AW` field |
| domain id | `DmaDomainId(u16)` | DTE quad-1 domain field; invalidate cmd field | context `DID[23:8]`; caps-limited width (ND) |
| invalidation | `flush_iotlb` | command buffer INVALIDATE_IOMMU_PAGES(domain,range) | CCMD (context cache) + IOTLB register (PSI/global) |
| fault record | `DmaFault` (reason,iova,attachment_id) | event-log entry (undecoded) + STATUS | FSTS + FRCD (source_id,reason) |
| reserved regions | — | IVMD blocks | RMRR blocks |
| interrupt remapping | `IommuUnitNode.interrupt_remapping` (unpopulated) | `IntRemapEn` (absent from encoder) | `ECAP.IR` + IRTE table + `GCMD.IRE` (all absent) |

The contract text already speaks bilingual correctly: R0.6 §3.2/§4.5 name
"DTE (AMD) or context entry (Intel)" for the same re-point action. The
neutral object (`DmaDomainObject.iommu_domain`) carries the vendor id
opaquely — no contract change needed there.

### A.8 Contrast: hypervisor backend selection

`arch/x86_64/hypervisor/backend.rs` selects **one** backend by CPU-vendor
probe (`HypervisorBackendKind::{IntelVmx,AmdSvm,Unsupported}` + trait
`HypervisorBackend`, feature-gated `hypervisor-vmx`/`hypervisor-svm`).
IOMMU correctly diverges: backend follows the PCI fabric, not the CPU —
per-unit dispatch exists (`program_blocked_domains`), but three call sites
silently assume single-vendor (GAP-25-7).

---

## (b) What the R0.6 contract already delivers for ANY backend — and what VT-d needs newly

**Already delivered, backend-agnostic (Phase-18 surfaces + Phase-24
ownership):** `CapType::DmaDomain`=17; syscalls 60–66 incl. reserved
67–69; perms-aware map/unmap bookkeeping + `dma_ref_count`; quiesce state
machine with fail-closed `Quarantined`/`containment_confirmed`; teardown
rank + deferred drain quiesce; fault record surface + storm budget +
notification; attach/detach refuse-closed with `UnsupportedBackend`;
`owns()` + claim-generation + `Authority` cap machinery; `DeviceScope`/
`DeviceResources.dma_scope` inventory carrier; `resolve_protection`
unprotected-deny; `IommuAssignmentPolicy` pure evaluator; DMAR/IVRS
descriptor discovery at every boot; both parsers fail-closed.

**VT-d newly needs (R0.7 "mesmos gates + hardware"):**

| Need | Present state | Evidence anchor |
|---|---|---|
| DMAR/DRHD/RMRR parse | **exists** — two layers (§c) | acpi/dmar.rs; acpi_pci_dma.rs:1435 |
| root/context table structures | partial — one context table per unit (per-bus collision) | intel_vtd.rs:82–85,202–231,461 |
| context-entry programming | legacy-mode only, exists | intel_vtd.rs:411–508 |
| extended-context / scalable mode | **absent** | — |
| per-domain (DID) + per-IOVA (PSI) invalidation | **absent** — global only | intel_vtd.rs:251–265,525–536; R0.6 §5.5 contract |
| interrupt remapping (ECAP.IR → IRTE → GCMD.IRE) | **absent**; §5.1 gate refuses attach today | space.rs:3635; R0.6 §5.1–5.4 |
| CAP/ECAP capability probing (SAGAW, NFR, PSI, ND, IR, SM) | **absent** — values read+log only | intel_vtd.rs:143–155 |
| RMRR disposition | preserved-only | intel_vtd.rs:95–102 |
| hardware fault → `DmaDomainObject` drain | **absent** — read+log only | fault.rs; intel_vtd.rs:513 |
| per-device scope-exact programming | consults segment/include_all, not `covers()` | intel_vtd.rs:417–430 |
| single-vendor assumption at three sites | `allocate_domain_root`, `attach_and_program_device`, `verify_domain_translation` | mod.rs:635–650,879–887,899 |

---

## (c) ACPI table reality — DMAR

**Two independent DMAR paths exist; neither is a placeholder.**

1. **Runtime kernel parser — `kernel/src/acpi/dmar.rs` (272 lines,
   `#[cfg(feature="iommu")]`).** `acpi::probe` records the `SdtDescriptor`
   unconditionally every boot (acpi/mod.rs:49,78); `dmar::parse` runs only
   inside `IommuManager::discover_into` (mod.rs:212–214), reachable solely
   via `iommu::smoke`/`iommu::program` boot hooks (main.rs:204/219) — i.e.
   never in the default profile. Parses: DMAR header + host-address-width +
   flags; DRHD (flags validation — only INCLUDE_PCI_ALL legal — segment,
   register_base, device-scope walk with endpoint/bridge path validation);
   RMRR (segment, base≤limit, scopes); ATSR/RHSA/unknown structures
   preserved/logged, not modeled. Bounded: `MAX_DMAR_STRUCTURES` etc.
   Host tests: `kernel/tests/r01a-host/src/phase3_tests/dmar_ivrs.rs` runs
   the production parser over golden + malformed synthetic tables (typed
   `AcpiError`, never panic).

2. **Platform semantic adapter — `kernel/src/platform/adapters/
   acpi_pci_dma.rs::process_dmar` (:1435–1687) + `acpi_pci_device_
   routing.rs::resolve_dmar` (:983+).** Emits `PlatformNode::Iommu` from
   `IommuSemanticAuthorityMap` (unique `(segment, register_base)` →
   `IommuPhysicalLocator::IntelVtd`, pci_dma.rs:222–250), preserves every
   structure + device scope as firmware provenance
   (`dmar_device_scopes_deferred` :1624), and emits `ManagedByIommu`
   **only** for the whole-host proof — exactly one DRHD on the segment with
   INCLUDE_PCI_ALL (:1645–1684); partial scopes/multi-unit → deferred
   counter. `resolve_dmar` additionally decodes explicit endpoint
   assignments + include-all routing candidates. x86-64 adapter rejects
   `DMAR ∧ IVRS` as `ConflictingAcpiIommuAuthorities` (:1999–2001,
   device_routing :209) — **note the contrast with `discover_into`, which
   tolerates both** (DQ-25-4). Consumers: `kernel/tests/phase5-platform-
   adapters` only — no production call site.

**Where DMAR would join the Phase-24 resource-bearing inventory:**

The join carrier already exists: `DeviceResources.dma_scope` +
`PlatformDevice::with_dma_scope` (device_tree.rs:150,214,357) +
declare-time "scope must contain the device" + global scope non-overlap
(:588+) + the claim path minting `Authority(DeviceDma)` iff
`dma_scope.is_some()` (space.rs:2305–2307). The missing links:

- **Authoring:** `author_declared_resources` is static (wiring.rs:103);
  no DMAR/PCI-driven authoring path exists. A DMAR→`DeviceScope`
  translation (`FirmwareIommuScope`-shaped, iommu_wiring.rs:34–55) plus a
  PCI endpoint inventory are both absent — today's declared devices are
  namespace-1 statics, not `DeviceId::Pci` endpoints.
- **Scope granularity:** `iommu_wiring::materialize_iommu_units` reduces
  each unit to its *first* scope (MULTISCOPE-REDUCTION-1); the adapter
  defers per-device DMAR scopes likewise. `DeviceScope` can express
  `Exact`/`PciBus`/`PciSegment`, so lifting the reduction is data-model
  work, not contract work — but the coverage→`resolve_protection` join
  must then answer per-device (DQ-25-5).
- **Two scopes-of-truth:** the runtime model keeps scopes as raw BDF
  lists on `IommuUnit`; the platform model keeps one `DeviceScope` per
  `IommuUnit`. The semantic graph keeps scopes as firmware provenance
  only. A VT-d phase must pick which layer is authoritative for the
  coverage predicate the broker gate consumes.

---

## (d) Host-doability assessment

Mirroring the honest Phase-15/16 AMD-Vi boundary: everything below the
line is implementable and testable on host/TCG; everything above the line
is hardware-gated evidence.

**Host-doable (pure structures, parsers, policies, wiring, golden vectors):**

1. `intel_encoding.rs` — pure bit-exact encoders mirroring
   `amd_encoding.rs`: root/context entries (legacy + extended), SLPT PTEs,
   CCMD/IOTLB invalidation descriptors (domain + page-selective), FRCD
   decode, ECAP/CAP field extraction, IRTE encode. Golden-vector tests;
   zero MMIO.
2. DMAR parser corpus — extend coverage: ATSR/RHSA/ANDD interpretation or
   explicit preserve-only verdict, multi-scope DRHDs, multi-DRHD segments,
   scope path-length >1 hop, malformed negatives. All via the existing
   `dmar_ivrs.rs` harness shape.
3. Per-bus context-table model — allocation/addressing scheme (one context
   page per covered bus vs per-unit) as pure table-layout logic + tests.
4. Per-unit capability probing as pure decode — CAP/ECAP field extractors
   + policy decision (AW selection from SAGAW, DID width from ND, PSI
   availability, IR availability) consumed by `program_device_context`/
   `flush_domain` decision sites; unit tests over canned register values.
5. Invalidation-scope policy — pure decision function: (domain, iova
   range, caps) → {domain-scoped, page-selective, global-fallback} per
   R0.6 §5.5; ordering/durability rules identical across vendors.
6. Scope-exactness fix — `program_device_context` unit selection via
   `covers()`/scope set instead of segment-or-include-all; pure logic.
7. Single-vendor invariants — replace "any Intel" picks with per-device
   unit→backend resolution; decision logic + negative tests for mixed
   synthetic managers.
8. DMAR→inventory join — `FirmwareIommuScope`-shaped translation +
   `DeviceScope` authoring + `resolve_protection` per-device coverage +
   claim-path `dma_scope` population; all host-testable against synthetic
   DMAR + synthetic PCI enumeration (the Phase-24.5 init/claim path can
   exercise it without hardware).
9. RMRR policy — pure deny-vs-identity-map decision function over parsed
   RMRRs (mirroring `IommuAssignmentPolicy` discipline).
10. IR data model — IRTE table layout/allocation + IRTE encoding + the
    §5.1 precondition check as pure logic (the fail-closed gate already
    exists at the attach arm).
11. Fault-record mapping — FRCD (source_id, reason, address) →
    `DmaFault`/`DeviceAttachmentId` translation + quarantine trigger as
    pure functions; the drain path itself stays gated.
12. Backend-dispatch cleanup — `IommuUnitTables` extension for IR/scalable
    tables; `IntelVtdUnit` state (cached ECAP/IOTLB offset) if DQ-25-9
    approves caching.

**Hardware-gated (needs real VT-d or at minimum the QEMU intel-iommu
model exercised under `iommu-program*`):**

- Any DRHD MMIO write: RTADDR/SRTP, GCMD.TE, CCMD/IOTLB issue+completion.
- Per-domain/per-IOVA invalidation *behavior* (descriptors encodable
  host-side; completion + coherency proof is runtime).
- Interrupt-remapping enable + IRTE delivery + MSI capture semantics.
- Scalable-mode enable (also needs ECAP.ECS on the target).
- RMRR-correct device DMA through the reserved window.
- Real device attach/detach through a translating context; fault
  injection, FRCD recording, quarantine; passthrough end-to-end.
- QEMU TCG evidence sits *between* the two: the `intel-iommu` device model
  is emulated — it validates MMIO sequences but is not bare-metal proof
  (same honesty level the AMD-Vi path recorded: "emulated path only").

---

## (e) Design questions for the Phase-25 plan (DQ-25-*)

| DQ | Question | Evidence needed |
|---|---|---|
| DQ-25-1 | **Legacy vs scalable mode as the contract target.** QEMU `intel-iommu` exposes both depending on `scalable-mode=on`; legacy is what current code programs. Does R0.7 ratify legacy-only, scalable-only, or legacy-first/scalable-deferred? | VT-d spec §9.x root/scalable structures; QEMU model capabilities; ECAP.ECS probe semantics; whether PASID/IOVA>48-bit is needed by any roadmap consumer. |
| DQ-25-2 | **Context-table topology.** One context page per unit (current, collides across buses) vs one per covered bus (spec shape) vs per-device-on-demand. | Root-entry→context-table indirection spec; how many buses a DRHD scope can name; capacity bound for `IommuUnitTables`; host layout tests. |
| DQ-25-3 | **Invalidation granularity contract.** DID source (cap object's `iommu_domain`? manager `DmaDomainId`?), domain-scoped vs page-selective order, when global is legal (§5.5 fallback only). | CAP.ND DID width, ECAP/IR non-support, PSI/PSO semantics; R0.6 §3.2/§5.5 ratified wording; AMD INVALIDATE_IOMMU_PAGES domain arg as the parity precedent (amd_encoding.rs:186). |
| DQ-25-4 | **Both-tables posture.** `discover_into` tolerates DMAR+IVRS; the adapter rejects it (`ConflictingAcpiIommuAuthorities`). Which is normative — and should three "any-Intel" call sites instead resolve the unit covering the device? | Whether real firmware ever co-publishes both; adapter's fail-closed rationale; the GAP-25-7 sites; `covers()`/`resolve_protection` as the resolution basis. |
| DQ-25-5 | **DMAR→inventory join point.** Which layer authors `DeviceResources.dma_scope` from DMAR scopes — boot wiring extension, adapter-graph consumption, or the broker manifest directly? How do PCI endpoints enter `device_tree` at all (Phase-24.5 vs DMAR-driven)? | Phase-24.1 authoring shape (wiring.rs:103–159); `materialize_iommu_units` first-scope reduction vs `DeviceScope` expressiveness; adapter layer's deferred-scope counters; `claim_inventory_tree()` consumers. |
| DQ-25-6 | **RMRR disposition.** Identity-map reserved regions into affected domains, deny-list them, or preserve-and-refuse-attach? | VT-d spec RMRR semantics (BIOS-required translations — USB legacy, GFX stolen); which devices QEMU exposes RMRRs for; threat-model DMA-attack surface (THREAT_MODEL rows); A16-D precedent for deny defaults. |
| DQ-25-7 | **Fault-drain architecture.** How do hardware FRCD faults reach `DmaDomainObject.fault_log` — polled at syscall boundaries, a dedicated drain pass, or interrupt-driven? Notification timing vs §4.5 ack/clear ordering. | R0.6 §4.3–4.6 ratified sequence (log→re-point→invalidate→poll→clear); current read-only snapshot path; whether an IRQ route to the fault vector is even expressible in the current interrupt model (GAP-23-5 precedent). |
| DQ-25-8 | **Interrupt remapping scope.** IRTE table model, source-id→IRTE indexing, MSI/MSI-X message-address policy, and the §5.2 G3-virtio exception boundary. | R0.6 §5.1–5.4 ratified precondition + enable sequence; ECAP.IR probe; QEMU intel-iommu IR support; whether VirtIO MSI is needed before first real attach. |
| DQ-25-9 | **Per-unit runtime state.** Should `IommuUnit` cache CAP/ECAP-derived fields (IOTLB offset, PSI support, DID width, fault-record window) at discover time instead of re-reading MMIO per call? | Current re-read pattern (intel_vtd.rs:258,500); whether cached-capability policy is needed for pure decision functions (d.4/d.5); `IommuUnitTables` extension shape. |
| DQ-25-10 | **ATS/PRI/PASID posture.** Keep the policy-refusal (`unsafe_capabilities` in `IommuAssignmentInput`) as the standing answer, or model ATSR/ANDD parse-level? | `IommuUnsafeCapabilities` fields (space.rs:3587–3593); ATSR/RHSA parser status (§c.1); whether any target device needs ATS for R0.7's passthrough gate. |

---

## (f) Gap list — GAP-25-*

| ID | Gap | Class | Anchor |
|---|---|---|---|
| GAP-25-1 | **Global-only IOTLB invalidation on Intel.** `flush_domain`/`program_device_context`/`program_blocked_unit` issue only CCMD.GLOBAL + IOTLB.GLOBAL; no DID-scoped or PSI descriptor exists. R0.6 §5.5 requires domain/IOVA scope with global as fallback. AMD parallel: encoder takes a domain id but the call site passes 0. | implementation (contract-defined) | intel_vtd.rs:251–265,499–501,525–536; amd_vi.rs:394; amd_encoding.rs:186 |
| GAP-25-2 | **One context table per unit — dev:fn collision across buses.** Every root entry points at the single `intel_context` page; `program_device_context` indexes `(dev<<3\|fn)` with no per-bus table. Safe while all entries are the shared blocked context; wrong for per-device programming on multi-bus fabrics. | implementation | intel_vtd.rs:82–85,213–228,461 |
| GAP-25-3 | **No interrupt remapping.** ECAP.IR unchecked, no IRTE table type, `GCMD.IRE` never written. §5.1's precondition is enforced only by refusing attach — the gate is honest but the feature is absent on both vendors (`IntRemapEn` also absent from `encode_control_enable`). | implementation/hardware-gated | intel_vtd.rs:144,179–188; amd_encoding.rs:202–204; space.rs:3635 |
| GAP-25-4 | **No scalable-mode model.** No extended-context structures, PASID tables, `RTADDR.SM`, or ECAP.ECS probing anywhere. | design (unscoped) | — |
| GAP-25-5 | **RMRR is preserve-only.** Parsed, logged as "deny-list candidate", never identity-mapped or enforced as a deny range in SLPT programming. | implementation | intel_vtd.rs:95–102 |
| GAP-25-6 | **`program_device_context` ignores scope-exactness.** Unit selection = first Intel unit with `segment==bdf.segment \|\| include_all`; a device in a dropped/uncovered scope would still be programmed. `covers()`/`resolve_protection` are not consulted. | implementation (fail-open shape) | intel_vtd.rs:417–430 |
| GAP-25-7 | **Three single-vendor picks.** `allocate_domain_root` (Intel-if-any), `attach_and_program_device` (Intel-if-any, AMD → silent `Ok(())`), `verify_domain_translation` (Intel-if-any). Unsound on any mixed DMAR+IVRS topology; silently correct only because targets are single-vendor. | implementation | mod.rs:635–650,879–887,899–905 |
| GAP-25-8 | **No `intel_encoding` pure module.** Intel register offsets, entry layouts, and invalidation descriptors are inline literals in `intel_vtd.rs` — no host golden-vector coverage of encodings (the AMD side's testable pattern is unmatched). | implementation (host-doable) | intel_vtd.rs:22–60,279–285,447–468 vs amd_encoding.rs |
| GAP-25-9 | **DMAR→inventory join absent.** `DeviceResources.dma_scope` is `None` on every authored record; no DMAR-scope→`DeviceScope` authoring path; adapter graph is test-only; `materialize_iommu_units` has no production caller; `resolve_protection` sees no units in production builds. | implementation (host-doable) | wiring.rs:103–159; iommu_wiring.rs:93–104; space.rs:2305 |
| GAP-25-10 | **No hardware fault drain.** FSTS/FRCD are read+log at program/selftest sites; nothing populates `DmaDomainObject.fault_log` from hardware, no FRCD clear/ack protocol, no fault→quarantine coupling from real faults. | implementation/hardware-gated | fault.rs; intel_vtd.rs:155,268–273,513–520 |
| GAP-25-11 | **No CAP/ECAP capability probing.** SAGAW (legal AW set), NFR/FRIO (fault-record count/offset), PSI, ND (DID width), IR, ECS/SMPWC are never decoded — AW=2 hardwired, IOTLB offset recomputed per call, fault window assumed at FRCD0. | implementation (host-doable decode) | intel_vtd.rs:143–155,258,464–468 |
| GAP-25-12 | **Multi-scope reduction still first-scope** (MULTISCOPE-REDUCTION-1, documented). Devices only in dropped scopes → `Blocked` (honest) but the model cannot express full coverage when the join lands. | design-deferred | iommu_wiring.rs:70–104 |
| GAP-25-13 | **Attach/detach production arms refuse `UnsupportedBackend`.** Expected and correct per R0.6 §5.1 — but R0.7's gate needs the full path: coverage→policy→IR→context program→bookkeeping. The `#[cfg(test)]` arm shows the intended shape minus IR/backend. | implementation/hardware-gated | space.rs:3480–3486,3660–3666 |
| GAP-25-14 | **`dma_domain_create` authority still tagged-VirtioDevice/`Vm`.** The claim path already mints `Authority(DeviceDma)` (space.rs:2305) but the creation predicate hasn't been re-pointed — a Phase-24.5 cross-dependency that gates any real Ring-3 DMA-domain issuance on Intel the same as AMD. | cross-phase (24.5 scope) | space.rs:2673–2696; PLAN-PHASE24 step 24.4 |

---

## Phase-25 shape (for the plan skeleton decision)

The audit makes the shape legible: R0.7 mirrors R0.6's
audit→design→implement progression with one asymmetry — the vendor-neutral
contract is **already ratified** (R0.6, RATIFIED-AMENDED) and the software
surfaces are already implemented; what remains is (i) a small set of
Intel-scoped design answers (DQ-25-1..10), then (ii) host-doable
implementation (encoders, per-bus context model, capability probing,
invalidation policy, inventory join, IR data model, fault mapping), then
(iii) the hardware-gated evidence steps behind `iommu-program*`. A
PLAN-PHASE25 skeleton is warranted on that basis; the architect owns its
rulings.

**Windows `r01a-host` note:** the `cargo test` E0152 duplicate-lang-item
failure on this host is the known environmental `build-std` interaction —
noted, not a finding (consistent with Phase 22–24 sidecars).

# PLAN-PHASE32 — the passthrough-mechanism phase, reconciled to the merged tree: a claimed PCI endpoint's resource set minted into the `vmm` domain, its BAR pages guest-mappable (A-32-1), its config space served through a masked-write door (A-32-4), INTx modeled through a RAM-backed IOAPIC page — every H/T leg green now, every guest-observation leg recorded run-ready K-parked (adopted roadmap, reconciled to the merged tree)

**Base:** `hoplite/parion-f1e092d0` @ `8fab519` (Phase-31 closure — the
31-rev REVISE verdict's corrective merged at `bb58374`; host suite
baseline **1952/0/19** + 19 doctests).
**Track:** R0.8 Track-E completion (the VMM *is* a driver domain) — the
fifth phase of `PLAN-ROADMAP-PHASES-28-42.md`. The roadmap's own
Phase-32 draft assumed claim-path `DMA_ATTACH_DEVICE` succeeds under
TCG `--intremap 0` — false on the merged tree (and on the K box):
the §6.5 broker-policy honest-unknowns (`downstream_port_translates_
p2p: false`, ACS/unsafe-caps `None`, `peer_group: None`) fail-closed
`Blocked(DownstreamPortNoP2pTranslation)` *before* the §5.1 IRTE leg is
ever reached, on every platform — the gap is kernel evidence-gathering
(no PCIe capability-chain walk), not emulation. The honest record this
phase commits is `attach=never gate=<the real gate>`; attach-success is
dispositioned at DQ-32-5.

**Why now:** Phases 26/27 landed the claim machinery and Phase 31
landed the virtio transport substrate — the missing half of the LDD
thesis is the `vmm` *claiming a device exactly as `virtio_blk_driver`
did* and handing it to a guest. Everything in that mechanism except the
guest's own observation is provable today: the doors, the claim set,
the BAR-window authoring, the config-space shadow, the INV-PT-1
bookkeeping, the Interrupt bind, the teardown order — all H- or
T-pinnable. The guest-side legs (bare payload reads a real register
through the guest BAR, INTx assert→inject→EOI→ACK) stay K-parked
verbatim, run-ready, per the P31-R6 doctrine — this phase does not wait
on the AMD box.

**What Phase 32 produces:**
1. A-32-1 `SYS_GMEM_MAP_IOMEM` (row 74) + A-32-4 `SYS_DEVICE_CFG` (row
   75) — ratified then implemented: IoMem→NPT-leaf mapping (UC memory
   type — `NptPerms::pte_bits` gains memory-type bits; verified gap,
   `kernel/src/arch/x86_64/svm.rs:479-537`) and a config-space
   read/masked-write door over `pci::ecam`.
2. Real-inventory BAR-window authoring — the DQ-28-7(i) ruling made
   concrete: endpoint MMIO windows probed through ECAM at the same
   join-time leg as 27.6's INTx probe (pre-publish, so INV-DD-11
   stands), per-page slice declarations inside the 26.5 restrict
   (`len==4096`, ≤`MAX_MMIO_WINDOWS=4` per record).
3. `vmm_smoke/src/pt/` — the passthrough device model: config-space
   shadow (built from A-32-4 reads), BAR mirroring (guest BAR write →
   `GMEM_MAP_IOMEM` at the guest-chosen GPA; shadowed, never
   re-programmed on the real device), config-write whitelist, the
   RAM-backed IOAPIC model + Interrupt-cap→inject→EOI→`IRQ_ACK` chain
   machinery, INV-PT-1 bookkeeping, the teardown orderer.
4. The TCG pt-profile evidence run — claim set minted end-to-end, the
   door legs exercised (`DEVICE_CFG` reads the real vendor/device; the
   vmm reads a real device register through its own IoMem mapping —
   row 30 already accepts IoMem; `GMEM_MAP_IOMEM` accept/refuse; DMA
   create/map + the honest attach verdict; Interrupt bind; teardown +
   re-claim).
5. `kernel/logs/r32-k/NOTES.md` — r31-k legs carried verbatim + the
   Phase-32 guest legs recorded run-ready (32-K1..32-K5), self-labeled
   "not evidence".

Rulings are marked **RATIFIED** — architect-signed at merge.

## Normative inputs (binding)

- `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` — **RATIFIED**:
  R-LDD-5 (INV-PT-1 is a **VMM obligation** — `GMEM_MAP(g)` ↔
  `DMA_MAP(iova=g)`, unmap order IoMem/GMEM→DMA→Frame free; enforced by
  conformance test + Phase-39 audit, not a kernel gate), R-LDD-6 (guest
  output hostile — the pt model treats every guest config write as
  adversarial input), R-LDD-9 (H/T/K/HW; parked legs recorded pending,
  never absent), R-LDD-1 (e1000's only remaining role is the
  passthrough fixture).
- `docs/ring0/R0_8_DRIVER_DOMAINS.md` — §1.3 (retype→IoMem ownership
  gate; declared-window coverage), §1.4/§2 (`SYS_DEVICE_CLAIM` mints
  IoMem per declared window, singleton Interrupt per ISA source,
  `DEVICE_DMA` Authority when `dma_scope` declared + covered, pure
  `VirtioDevice` handle — all CDT-child of the `BROKER_FACING` anchor),
  §2.3 (all-or-nothing preflight), §5 (singleton-bind + fixed config —
  masked, edge, active-high, dest-APIC0; shared lines deferred §11),
  §7.1 (`Npf` delivers GPA+access-kind only — the IOAPIC page must be
  RAM-backed and re-read on inject/EOI, same technique as P31-R3's
  MSI-X table), §7.3 (`SharedFrame` deferral stands), §9 (teardown
  order gains "IoMem guest-unmaps before claim revoke" — A-32-1's text
  names it), §11 (MSI/MSI-X authored IRQs deferred — INTx only).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — row 3 (retype→IoMem
  ownership gate precedent the A-32-1 gate mirrors), row 30
  (`VSPACE_MAP_FRAME` accepts IoMem+WRITE on non-RAM — the vmm's own
  read of the real BAR page needs no new door), rows 32/36
  (`INTERRUPT_BIND`/`IRQ_ACK` singleton), rows 54/55 (`GMEM_MAP`/
  `UNMAP` — unmap is GPA-keyed and covers IoMem leaves uniformly;
  A-32-1 names it), rows 60–66 (DMA block — `DMA_MAP` `RSI=iova,
  RDX=frame` order ratified; `ATTACH_DEVICE` carries the device cptr in
  **R8**, `VirtioDevice`+READ required), row 70 (claim encoding), 71/73
  ALLOCATED (A-29-1/A-30-2), 72 named-reserved (A-30-1, parked by
  DQ-31-3 — the trigger "first K-capable phase opens" has not fired:
  the box is still unprovisioned), 74–79 reserved — this plan allocates
  74/75 by amendment, leaves 76 (`VCPU_KICK`, A-36-1) and 77–79.
- `kernel/src/cap/space.rs` — the merged claim path
  (`dma_domain_attach_device` ~`space.rs:3985`: cap checks → handoff
  `with_entry` resolution — **a tagged-inert handle (e1000) fails here
  `InvalidState`, before every documented gate** — →
  `broker.may_be_assigned` on kernel-gathered honest-unknown
  §6.5 fields → `Blocked(DownstreamPortNoP2pTranslation)` →
  `attach_gate_program_irte` (`UnsafeToEnable` IR-off; the IOAPIC
  INTx-source sid `0xff00 > IR_TABLE_MAX_SID=2047` under IR-on — the
  documented `s5.1-ir` rationale) → `attach_and_program_device` — the
  G3 `boot_selftest` bypass is kernel-internal only and stays so unless
  the architect rules otherwise (DQ-32-5). The claim-plan restrict
  (`space.rs:2686`: every declared window must be exactly 4 KiB —
  `len != 4096` → terminal `DEVICE_FAILED`) is the concrete edge
  DQ-28-7(ii) names.
- `kernel/src/platform/{wiring.rs,iommu_wiring.rs}` —
  `author_declared_resources` (the `DECLARED_TEST_DEVICE_IRQ=11`
  record — the GSI-11 owner every probed endpoint collides with),
  `collect_endpoint_irq_probes` (`main.rs:695` — the join-time ECAM
  probe leg a BAR-window author extends, pre-publish per
  `install_from_madt`'s `try_call_once`), `author_endpoint_irqs`
  verdict journal (`r27-5` records both pt candidates `IsaCollision{11}`),
  `push_mmio_window` (`device_tree.rs:204` — post-registration window
  authoring is supported), `MAX_MMIO_WINDOWS=4`/`MAX_IRQ_SOURCES=2`,
  `MAX_CLAIM_WINDOW=8`.
- `kernel/src/platform/broker/policy.rs:136` — `evaluate` order (RMRR →
  coverage → BDF → p2p `false→Blocked` → ACS `None→Blocked` → unsafe
  caps `None→Blocked` → peer group → Assignable): the §6.5 refusal is
  deterministic on every platform until the inventory gains PCIe
  cap-chain/topology evidence.
- `kernel/src/vm.rs` — `MAX_IO_INTERCEPTS=64` (31.8), `MAX_GMEM_
  MAPPINGS=16` interval tracker (31.8 coalescing — mergeable commits
  skip the capacity preflight), `GuestMemory::map_4k/map_range` →
  `backend_map_range`; `gmem_map` resolves `Frame` caps only today —
  A-32-1 is a new arm over `CapType::IoMem` objects (the claim installs
  IoMem as `FrameObject{phys,size_bits=12,owner_cspace_root}` in the
  shared frames registry — `space.rs:2467`).
- `crates/virtio-blk-driver/src/main.rs` (~969-1000) — the claim-
  corroborate + `dma_evidence_leg` pattern (DMA_DOMAIN_CREATE@
  DOMAIN_DMA_EVIDENCE_SLOT + unconditional `attach=never` marker) the
  vmm's pt leg follows; `crates/e1000-claim-stub/` — the 26.8 fixture
  (claim+DDENV corroboration only; its marker chain records a refused
  request if the record is taken first — the P32-R7 exclusivity demo).
- `init/src/loader.rs` `DRIVER_DOMAINS` — spec shape (requests
  resolved per-spec in table order; vmm_smoke today claims only the
  ns=2 VM_HOSTING authority at cptr 32; a PCI request is
  `{ns=0, record_id=0x1000, class_tag=0x30, EXCLUSIVE, base_slot}` —
  ordering means the earlier spec wins an exclusive claim, so the pt
  request must not silently change the milestone profile's posture:
  DQ-32-9).
- `vmm_smoke/src/virtio/` + `vmm_smoke/src/vb1/` — the dormant-compiled
  host-mountable model pattern the pt model follows (`#[path]` mount,
  `vmm_boot` precedent); `vmm_smoke/payload/blob.bin` — the Phase-29
  checked-in bare payload the K legs extend.
- `kernel/logs/r27-1/DISPOSITION.md` — the merged-tree record of the
  attach-gate posture (the roadmap draft cites `kernel/logs/r28-dq/
  NOTES.md` — that file is **roadmap-branch-only**; the structural
  `Q35_PSEUDO_BUS_PLATFORM=0xff`/`DEVFN_IOAPIC=0x00` finding it
  records is a QEMU-9.2 DMAR-builder artifact, carried here as
  context, not evidence).
- `kernel/logs/r31-k/NOTES.md` — the standing K-parked record this
  phase's legs extend (new phase file `r32-k` per the 31.9 convention).
- `tools/run-r26-milestone-tcg.sh` / `tools/run-r30-6-tcg.sh` — the
  TCG runner shapes: the milestone triple + `intel-iommu,intremap=N` +
  `isa-serial@0x3e8 irq=11` (the device-args profile a pt runner reuses;
  note the r30-6 sweep runs **no DMAR** — a pt runner needs the
  iommu device for endpoint records to exist at all).
- `tools/run-qemu-linux-kvm.sh` — the K-runner shape this phase's legs
  must **extend**: it defaults to `pc` (no `-machine q35`) and no
  `-device intel-iommu` — no DMAR → no endpoint records → no claim
  surface; the r32-k invocation adds q35 + iommu + the e1000 posture.
- The roadmap branch's `PLAN-PHASE32.md` — the adopted destination,
  reconciled: its T-evidence premise is stale on the merged tree
  (attach never succeeds — above); "the only claimable PCI record"
  missed the e1000 record (26.8 claims it today); `vmm/src/pt/` becomes
  `vmm_smoke/src/pt/` (DQ-30-3(a)/DQ-31-2 doctrine); its row-72 entry
  is wrong (named-reserved, not allocated); everything else is carried.

## Provisional-row allocation (verified against the merged tree)

| Row | Name | Amendment | Phase | Status |
|---|---|---|---|---|
| 71 | `SYS_VCPU_REGS` | A-29-1 | 29 | ALLOCATED |
| 72 | `SYS_VCPU_SREGS` | A-30-1 | — | named-reserved; parked (DQ-31-3) until first K-capable phase |
| 73 | `SYS_GMEM_MAP_RANGE` | A-30-2 | 30 | ALLOCATED |
| 74 | `SYS_GMEM_MAP_IOMEM` | **A-32-1** | 32 | this plan |
| 75 | `SYS_DEVICE_CFG` | **A-32-4** | 32 | this plan (config-space door) |
| 76 | `SYS_VCPU_KICK` | A-36-1 | 36 | untouched |
| 77–79 | reserved | — | — | never allocate without an A-20-1 amendment |

## Rulings

| ID | Ruling (RATIFIED) |
|---|---|
| P32-R1 | Enter on the Phase-31 closure base `8fab519` or later. P27-R1..R3/P28-R3/P29-R1/P30-R1..R3/P31-R1..R10 carry verbatim: contracts normative; contract files additive-only; no hardware claims; TCG proves the emulated path only; `docs/ring0/` normative text is not edited (status-tail appends are bookkeeping). The roadmap draft's K-assuming milestone premise is unmeetable — DQ-30-8's re-sequence and the P31-R6 doctrine carry: this phase never holds open waiting on the box. |
| P32-R2 | **The `vmm` claims like any driver domain** (roadmap kept, target changed). Its `DRIVER_DOMAINS` spec gains the PCI request for the **e1000 endpoint `0000:00:02.0`** (ns=0, record id `0x1000`, `0x30`, EXCLUSIVE) beside the VM_HOSTING authority — not `00:03.0`: DQ-32-3 records why e1000 is the target (R-LDD-1's named fixture; claiming it displaces no provider — the blk chain, 27.5 choreo, and BLK-CONF evidence are untouched; its refusal of a second claimer is free exclusivity evidence). The pt request is profile-gated so non-pt profiles' claim posture is byte-identical (DQ-32-9). |
| P32-R3 | **BARs are shadowed, never re-programmed on the real device** (roadmap kept verbatim): real BAR values are what firmware programmed; the `vmm` reads them through A-32-4, and the kernel authors per-page `MmioWindow` slices of the memory BARs at the join-time probe leg (32.2 — the DQ-28-7(i) answer). When the guest writes a BAR, the `vmm` records the guest-chosen GPA and installs the declared windows there with `SYS_GMEM_MAP_IOMEM`; a rewrite unmaps first. The real decoder never changes → no host-side aliasing. |
| P32-R4 | **Config-space writes from the guest are whitelist-filtered** (roadmap kept): BARs (shadow only), `PCI_COMMAND` bits `IO\|MEM\|BME\|INTX_DISABLE` (forwarded via the A-32-4 masked write), MSI-X enable/mask bits shadowed-only (Phase 36 consumes; INTx only this phase), `PCI_STATUS` write-1-to-clear ignored. Every other offset read-only shadow; drops counted in the config-write histogram (32.7). |
| P32-R5 | **INV-PT-1 is `vmm` policy** (roadmap A-32-2 kept): `SYS_DMA_MAP(iova=gpa)` for every guest-RAM frame before `SYS_DMA_ATTACH_DEVICE`; `DMA_UNMAP` before `GMEM_UNMAP` before Frame free (R-LDD-5 order). No kernel gate; the phase adds a host test asserting the `vmm`'s bookkeeping holds `dma_map == gmem_map` at attach time, and the T leg records `DMA_DOMAIN_GETFAULT` = none. Honesty row: the `vmm` is in the guest's DMA TCB (§7.3). |
| P32-R6 | **INTx via a RAM-backed IOAPIC model in the `vmm`** (roadmap A-32-3 kept): guest sees a 24-pin IOAPIC at `0xFEC00000` in the authored ACPI data; the page is guest-RAM (no decoder — `Npf` carries no data, §7.1); the `vmm` reconstructs the redirection table from the page on every injection/EOI. Chain: claim-minted Interrupt cap → `INTERRUPT_BIND` to the control thread's Notification → `VM_INJECT_INTERRUPT(RTE vector)` → guest EOI (x2APIC `0x80B` exit) → `IRQ_ACK`; level-triggered — no re-injection until ACK; a second Notification pre-EOI coalesces. The cap only exists if the record authors a line — today `00:02.0`'s probed route `IsaCollision`s on the declared test record's GSI-11 (r27-5) → DQ-32-7. |
| P32-R7 | **Passthrough is one device, one guest, exclusive** (roadmap kept): a window guest-maps to at most one `GuestMemory`; a second `GMEM_MAP_IOMEM` on a mapped IoMem fails typed. The e1000 record is claim-exclusive by construction — a second domain's request resolves `DeviceClaimed` (the stub's DDENV records it — the T-visible exclusivity pin). |
| P32-R8 | **The K-park standing ruling** (P31-R6 shape, carried): evidence classes stated per step (H/T/K/HW), never promoted. No step executes a guest instruction; every guest-observation leg is **K-pending (AMD box provisioning — user-owned)**, recorded verbatim run-ready in `kernel/logs/r32-k/NOTES.md` — never absent, self-labeled "not evidence". Phase-32 exit = H legs green + T legs green + K legs recorded. The T record is posture-labeled `(IR-absent)`/`(IR-on)` and the attach verdict names its real gate (P32-R9). |
| P32-R9 | **Attach honesty — the door is issued for real and the typed refusal recorded verbatim.** 27.1's `attach=never gate=s5.1-ir` was documental (the syscall was never issued — the gate was recorded from the documented boundary); this phase exercises the refusal path itself under TCG: for the tagged-inert e1000 handle the typed verdict is `InvalidState` at handoff resolution (upstream of §6.5 and §5.1); a handoff-resolving handle would reach `Blocked(DownstreamPortNoP2pTranslation)` — the kernel comment holds ("fabricating the host-fixture defaults here would lie to the policy"). The kernel-internal `attach_and_program_device` (G3 §5.2 bypass) stays kernel-internal unless the architect rules the DQ-32-5 extension. |
| P32-R10 | Lane discipline (P30-R2/P31-R9 shape carried): one commit per step `phase32 32.X:`; sidecar per step `kernel/logs/solo-integration/r32-*-*.cmd.txt`; ledger rows here only, appended at table end; no `cargo fmt --all`; no PR — the lane branch is the deliverable; `git pull --rebase` before push; disjoint file ownership (32.1/32.2 kernel surfaces; 32.3 `vmm_smoke/src/pt/`; 32.4 init spec + runner + logs; 32.5/32.7 docs/logs). |
| P32-R11 | The phase's exit gate is **32-rev** — the internal adversarial + fidelity review row. Phase close requires the review signed *and* H legs green; K legs pending never block close. |

## Amendments named by this plan (ratification required before the step that consumes them)

| ID | Row | Content (RATIFIED — architect-signed at merge) |
|---|---|---|
| **A-32-1 `SYS_GMEM_MAP_IOMEM`** | 74 | RDI=gmem_cptr, RSI=iomem_cptr, RDX=gpa, R10=perms (`GMAP_PERM_READ\|WRITE`; EXEC refused). Maps one claim-minted IoMem page (`size_bits==12` — the only claimable shape, 26.5) into the guest NPT as a **UC leaf** (PWT\|PCD — `NptPerms::pte_bits` gains memory-type bits; the gap is real: `svm.rs:479-537` emits USER\|PRESENT\|WRITE\|NX only; `DEFAULT_PAT` already makes guest-PAT index 3 UC — the leaf chooses the host-side type). Gates: IoMem cap + WRITE + valid CDT + `owner_cspace_root == caller root` (live claim generation = CDT liveness); exclusivity per P32-R7 (second `GuestMemory` → typed refusal); `GMEM_UNMAP(gpa)` (row 55, GPA-keyed) removes it; §9 teardown order gains "IoMem guest-unmaps precede claim-anchor revoke". `0` on success; typed `SYS_ERR_*` on rights/ownership/exclusivity/shape. |
| **A-32-4 `SYS_DEVICE_CFG`** | 75 | RDI=device_cptr (the claim-minted handle — **resolution covers both mints**: a working handle → `VIRTIO_DEVICES` entry BDF; a **tagged-inert handle** → packed-target decode (PCI namespace only, `bus\|dev\|fn` in the id bits — required for e1000; refusal otherwise), RSI=offset (dword-aligned `<0x1000`), RDX=dir (0=read,1=write), R10=value. **Reads: any offset** of the claimed function's cfg space over `pci::ecam` (read machinery exists). **Writes: `PCI_COMMAND` masked to `IO\|MEM\|BME\|INTX_DISABLE` only** — all other offsets/bits typed refusal. Ownership: the caller's root must own the handle's claim generation (CDT liveness + owner match — same gate shape as A-32-1). Why a door and not an IoMem window: the ECAM range covers the whole bus — an IoMem over it would leak every function's config space. Alternative rejected: a static snapshot in DDENV (cannot follow `PCI_COMMAND`/status; and DDENV is fixed-shape). |
| **A-30-1 `SYS_VCPU_SREGS` (row 72)** | *named, not consumed* | Stays parked — DQ-31-3's trigger (first K-capable phase opens) has not fired; the append point stays reserved. |
| **A-32-2 / A-32-3** | — | Need **no row** — VMM obligations recorded at AD-3 R-LDD-5 / R0_8 §5; carried as P32-R5/R6. |

## Steps

| Step | Description | Evidence | Depends on |
|---|---|---|---|
| 32.1 | **Amendment texts + kernel doors** (A-32-1 + A-32-4, ratified first — P32-R1). R0_E1 rows 74/75 status appends (bookkeeping, not normative edits) + `shared/` consts; kernel: `gmem_map_iomem` arm (IoMem `FrameObject` → NPT UC leaf; `NptPerms` gains the memory-type field — DQ-32-2's confirmed gap, inside scope); ownership + exclusivity gates; `SYS_DEVICE_CFG` over `pci::ecam` with the dual handle resolution + write mask. Host pins `r32_1`: ownership (foreign root / dead generation → refused), exclusivity (second gmem on a mapped IoMem → refused), perms (EXEC → refused; UC leaf bits set — asserted on the model backend's PTE), write-mask (non-`PCI_COMMAND` offset, off-mask bit, BAR write → each refused), tagged-inert decode + non-PCI refusal, `GMAP`-vs-`IOMEM` overlap/interior rules on the interval tracker. | **H** | ratified A-32-1/A-32-4 |
| 32.2 | **Real-inventory BAR-window authoring leg** (the DQ-28-7(i) ruling landed). `collect_endpoint_irq_probes`' sibling: for each type-1 DMAR endpoint scope, ECAM-read the BAR dwords (`0x10..0x24` — **read-only**; no `0xFFFFFFFF` size-probe writes to real config space this phase — DQ-32-6); memory BARs produce ≤`MAX_MMIO_WINDOWS=4` single-page `MmioWindow`s covering the BAR's **first pages** (4 KiB-aligned base, `len=0x1000` per window — inside the 26.5 restrict, zero contract change); I/O BARs recorded `BarIo` (not authored — no ring-3 port-I/O door exists, DQ-32-10); verdicts journal (`ENDPOINT_MMIO_VERDICTS` sibling of the IRQ journal: `BarWindow{phys,pages}`/`BarUnaligned`/`BarAbsent`/`WindowBound`). Host pins `r32_2` on a synthetic MCFG+fixture probe (the IRQ-author test harness's shape): window bounds, ordering, fail-closed on `MmioWindow::new` rejects, capacity bound. Plus the **GSI-11 disposition leg** per the DQ-32-7 ruling (recommended (a): `DECLARED_TEST_DEVICE_IRQ` 11→free line + the `isa-serial` fixture arg follows + the affected T evidence re-pinned — the collision is vs a *kernel-authored* record, not the fixture). | **H** (+T journal leg rides 32.4's run) | — |
| 32.3 | **Passthrough device model** — `vmm_smoke/src/pt/` (dormant-compiled, `#[path]` host-mount — the `virtio/` precedent): config-space shadow built from A-32-4 reads at claim time (256 B image; cap-list walk; MSI-X cap shadowed); BAR mirror — guest BAR write at the guest-chosen GPA → per-page `GMEM_MAP_IOMEM` of the declared windows, rewrite → `GMEM_UNMAP` first (P32-R3); write whitelist + drop histogram (P32-R4); the RAM-backed IOAPIC model (`IOREGSEL`/`IOWIN` page → RTE reconstruction on inject/EOI — the P31-R3 technique, DQ-32-1); Interrupt-cap bind→inject→EOI→`IRQ_ACK` chain machinery; INV-PT-1 bookkeeping (`dma_map == gmem_map` assert at attach; the R-LDD-5 unmap order); the teardown orderer (`QUIESCE`→`DETACH`→`DMA_UNMAP`→`GMEM_UNMAP` (IoMem first)→Frame free→anchor revoke). Host pins `r32_3`: shadow build from a captured cfg dump, whitelist coverage + histogram, BAR-write→map sequence on a mocked door journal, RTE reconstruction, bookkeeping equality assertion, teardown order on a syscall-log oracle. | **H** | 32.1, 32.2 |
| 32.4 | **TCG evidence leg — the pt profile.** New runner `tools/run-r32-pt-tcg.sh` (r30-6-shaped: `-accel tcg -cpu qemu64,+svm,+npt -machine q35` + `-device intel-iommu,intremap={0,1}` — required for the DMAR the records come from — + the default e1000; initramfs stages `vmm_smoke.elf` + (per DQ-32-9) the claim surface; a new init feature arms the vmm's second request so other profiles are byte-identical). Markers: author verdicts for `00:02.0` (windows + line per the DQ-32-7 landing); the vmm's DDENV corroborates the full claim set (IoMem×k + Interrupt-when-authored + `DEVICE_DMA` Authority + tagged-inert handle); `SYS_DEVICE_CFG` read → real `0x8086:0x10d3`; **`VSPACE_MAP_FRAME` of the claim IoMem → the vmm reads the real e1000 `STATUS` (BAR0+0x08) under TCG** — the host half of passthrough, no guest; `GMEM_MAP_IOMEM` accept + the typed refusals (foreign/exclusive/exec); `DMA_DOMAIN_CREATE` + `DMA_MAP(iova=gpa)` legs; `DMA_ATTACH_DEVICE` issued for real → the typed refusal recorded (P32-R9 — expected `InvalidState` at handoff resolution; the first exercised refusal of this door, superseding 27.1's documental `attach=never`); Interrupt `BIND` accept (delivery is guest-programmed → K); teardown sequence + re-claim (GCP-6). Both IR postures, N per runner convention; logs + sidecars force-added. | **T** | 32.1–32.3 |
| 32.5 | **The guest-observation milestone leg — recorded K-parked, run-ready.** `kernel/logs/r32-k/NOTES.md` (31.9 convention: r31-k legs K-1..K-5 + 31-K1..K-6 carried verbatim, deltas noted): **32-K1** the Phase-29 bare payload (extended, still data) reads the passed-through e1000's `STATUS` at the guest-chosen BAR GPA and writes it to a logged port — the phase's exit criterion; **32-K2** the INTx chain end-to-end (e1000 asserts → Interrupt notification → RTE decode → `VM_INJECT_INTERRUPT` → guest EOI → `IRQ_ACK` marker pair); **32-K3** the attach attempt under K + the §6.5 status question (the same typed refusal expected — the gap is kernel evidence-gathering, not emulation; DQ-32-5 names whose phase owns retiring it); **32-K4** the UC-leaf read-back (32-rev's check that PWT\|PCD landed); **32-K5** teardown/re-claim under a live guest. Runner block: `run-qemu-linux-kvm.sh`-shaped **plus `-machine q35 -device intel-iommu,intremap=…` + the e1000 NIC** — the stock script's `pc` default has no DMAR; the delta is recorded verbatim. | doc (K pending) | 32.4 |
| 32.6 | **Teardown/kill-switch pinning** (roadmap 32.6 kept): the orderer from 32.3 asserted on host (mocked syscall log proves QUIESCE→DETACH→UNMAP→UNMAP(IoMem)→free→revoke) and exercised on T (32.4's sequence + a fresh `vmm`'s re-claim succeeds — GCP-6, no `RevokeIndeterminate`). | **H + T** | 32.3, 32.4 |
| 32.7 | **Carries + doc-tails sweep** (doc-only + H pins, the 31.9 analog): r32-k final form; every open finding re-dispositioned in the carries table; `RING0_ROADMAP` Phase-31 closure row + Phase-32 direction paragraph; `HYPERVISOR_STATE.md` passthrough paragraph (SVM runtime rows stay "host-gated (K)" verbatim); AD-3 R-LDD-5 status line "vmm-enforced since Phase 32" appended as bookkeeping; config-write histogram committed; hygiene absorbs the 31-rev attention-list items that name Phase-32 surfaces. Pins `r32_7` (structural — record/carries/tails). | doc + **H** | all steps' surfaces settled |
| 32-rev | **Internal adversarial + fidelity review** (31-rev precedent): every claim vs its evidence class; the door pins vs R0_E1 amendment texts; the authoring verdicts vs `MmioWindow` gates; the attach-verdict honesty (the recorded gate is the real code path); the histogram complete; `git diff --stat` vs plan scope; K-record invocations executable-shaped; **UC leaf actually set** (32-K4's read-back check named). **Phase close is gated on this row.** | review | all |

**Verification gates every implementation step names** (the standing
set): `cargo check -p veridian-kernel --target x86_64-unknown-none` +
the milestone triple `r02b-i1-logical-topology,pci-program,iommu-program-confirm`
(+ `hypervisor-svm` where the Vm surface is touched) +
`-p veridian-shared -p init -p libveridian -p vmm_smoke -p vfs_server`;
host suite `cd /tmp && RUST_MIN_STACK=16777216 cargo test
--manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml`
— entry baseline **1952/0/19** at `8fab519`; the suite count never
decreases.

## Carries — open deferrals + findings dispositioned

| Deferral / finding | Origin | Disposition |
|---|---|---|
| K legs K-1..K-5 + 31-K1..31-K6 (incl. the A-29-1 traversal + §9.5 pin + F-22-9 table) | `kernel/logs/r31-k/NOTES.md` | **Done at 32.5** — carried verbatim into `kernel/logs/r32-k/NOTES.md` plus 32-K1..32-K5; K-pending — execute without re-planning when the box lands; final form re-verified at 32.7 (the n-31-1(i) absorb appended in-file) |
| The roadmap branch's `PLAN-PHASE32.md` draft | `devin/1789847903-roadmap-phases-28-42` | **Superseded by this plan** — substance adopted (P32-R3..R7 shape, amendments, step order); staleness recorded: "attach succeeds under --intremap 0" is false on the merged tree *and* K (§6.5 honest-unknowns precede §5.1 — DQ-32-5); "only claimable PCI record" ignores the e1000 record (26.8); `vmm/` crate → `vmm_smoke` (DQ-31-2 doctrine); row-72 allocation claim wrong (named-reserved, parked); `r28-dq` citation is roadmap-branch-only (merged-tree record: `r27-1/DISPOSITION.md`); 32.4's "isa-serial drives the chain" rides a line tcg_driver owns, not the pt device's (confirmed at 32.7) |
| DQ-28-7 + DQ-29-7 (e1000/raw-MMIO rulings: BAR authoring point; 26.5 restrict vs 128 KiB BAR; G3-scope extension; IRQ non-collision posture) | 28/29 sign-offs, carried verbatim through 30/31 | **Decided here — this is the passthrough phase's planning**: (i) authoring at the join-time probe leg (32.2 — pre-publish, INV-DD-11 preserved — DQ-32-6); (ii) 26.5 restrict kept — per-page slices ≤4 windows; full-BAR coverage is Phase 33's driver-need residual (DQ-32-6); (iii) G3 bypass not extended — attach records its real gate (P32-R9, DQ-32-5); (iv) the GSI-11 collision resolves by moving the declared test record's line, not the probed route (DQ-32-7). The rulings close; the named residuals carry (closed — confirmed at 32.7) |
| `s5.1-ir` gate (IOAPIC sid > `IR_TABLE_MAX_SID`) | 27.1/28.4 | **Unchanged** — and now ordered *behind* §6.5 on the claim path; `attach=never` recorded under both postures; no `IR_TABLE_MAX_SID` widening without an R0_6 amendment (Phase 37/HW decides) (confirmed at 32.7 — the 32.4/32.6 verdicts landed verbatim: `VirtioDevice entry not found` upstream of §6.5) |
| §6.5 broker-evidence retirement (PCIe cap-chain walk / downstream-port topology — the attach-success prerequisite) | discovered 32-plan | **Carry named — DQ-32-5** — real kernel inventory work; not required for the mechanism milestone; recommended owner: Phase 33 (the real-driver phase) or the Phase-37 containment work; until then every attach verdict is honestly recorded (confirmed at 32.7 — verdicts recorded verbatim under both IR postures) |
| A-30-1 row 72 (`SYS_VCPU_SREGS`) | DQ-31-3 | **Parked** — trigger unmet (no K-capable phase yet; still unmet at 32.7 — the box is unprovisioned) |
| A-36-1 row 76 (`VCPU_KICK`), rows 77–79 | allocation table | **Untouched** — allocation stands (confirmed at 32.7) |
| `containment_confirmed` | P26 | **Left open** — stays `false`: T cannot prove IOMMU containment → Phase 37 (confirmed at 32.7) |
| MSI/MSI-X delivery from real hardware; `SharedFrame`; in-process models; `SYS_VCPU_KICK`; async channel | R0_8 §7.1–7.3/§11 | **Phase 36/39** — unchanged; MSI-X shadowed-only this phase (P32-R4) (confirmed at 32.7) |
| e1000 BAR0 full coverage (128 KiB > `MAX_MMIO_WINDOWS`×4 KiB) + I/O BAR (no ring-3 port-I/O door) + real BAR size in the shadow | this plan (DQ-32-6, DQ-32-10) | **Phase-33 residuals** — the mechanism phase declares first-pages only; the guest-visible BAR size is the declared extent; a real e1000 driver's full-BAR need is recorded for Phase 33 planning (confirmed at 32.7) |
| `SYS_VIRTIO_*` OwningRoot check; DQ-27-8; F-13/F-15; 28.6 deferrals (a)+(b); F-30-05-3; N9 (architect-owned AD-3 queue); 31.2/31.3 observed-behaviour pins | prior DQs/reviews | **Left open** — carried unchanged (confirmed at 32.7); F-15's substance is 32-K2's end-to-end leg |
| Forced-exit doorbell honesty row; I.3B multi-AP KVM HOLD; 25.12 HW run; 24.7 external review | prior | **Unchanged** — same missing K substrate / user-owned (confirmed at 32.7) |
| F-22-12; F-22-1; G-19-1; G-19-2b | P22/P19 | **Left open** — roadmap 39/35/37–41 as before (confirmed at 32.7) |
| 31-rev findings (M-31-1/M-31-2 majors; m-31-3..8 minors; n-31-1..10 notes) | `REVIEW-INTERNAL-PHASE31-2026-09-20.md` | **Closed at 31.10 / absorbed at 32.7** — majors + m-31-3/4/5/8 closed in the corrective (`bb58374`); m-31-7's ledger marker already dropped (`843bfe3`); m-31-6's raw-log convention confirmed — the pt lanes committed `kernel/logs/r32-{4,6}/` logs verbatim; n-31-1(i)'s dispatcher-side expectation recorded in `kernel/logs/r32-k/NOTES.md` at 32.7 (the only attention item naming a Phase-32 surface); n-31-6 `STORE_CHUNK` bound-check overflow **left open** — pre-existing at phase base, adjacent surface, no Phase-32 owner; n-31-7..10 benign/no-action |

## Design questions (provisional — flagged for architect disposition)

- **DQ-32-1 IOAPIC RTE observation lag** (roadmap carried): RAM-backed `IOWIN` ⇒ a guest RTE rewrite is seen at the next injection/EOI. Linux programs RTEs at `request_irq` before unmasking → boot path safe; a re-route of a live IRQ sees one stale injection. **Recommend: accept + record** — Phase 36 may add a write-protected-page re-read.
- **DQ-32-2 UC leaf in the NPT** (roadmap carried, verified): `NptPerms::pte_bits` (`svm.rs:479-537`) has no memory-type parameter — `map_iomem` sets PWT\|PCD (host-PAT UC) on the leaf; `DEFAULT_PAT` (`0x0007_0406_0007_0406`) already gives the guest a UC index. **Inside A-32-1 scope**; verified under K by leaf read-back (32-K4/32-rev).
- **DQ-32-3 Which device** (roadmap's answer revised): the draft picked `virtio-blk-pci 00:03.0` on a stale premise ("the only claimable PCI record" — the e1000 record is claimed today by the 26.8 stub). **Recommend e1000 `00:02.0`**: R-LDD-1 names it the passthrough fixture; claiming it displaces nothing (vblk keeps the blk provider + 27.5 choreo + BLK-CONF evidence in every profile); the stub's refused second claim is free exclusivity evidence; its tagged-inert handle is the honest non-virtio shape. Costs recorded: `DMA_ATTACH` refuses earlier (handle-resolution, not §6.5 — P32-R9 records the real gate either way), and its I/O BAR is un-mirrored (DQ-32-10). Alternative: vblk `00:03.0` reaches the §6.5 verdict (real handoff entry) at the price of un-staging `virtio_blk_driver` in the pt profile.
- **DQ-32-4 A-32-4 write-mask breadth** (roadmap kept): `IO|MEM|BME|INTX_DISABLE` only; `CACHE_LINE_SIZE`/`LATENCY` stay shadow until a Linux driver demonstrably needs them (Phase-33 histogram).
- **DQ-32-5 Claim-path `DMA_ATTACH` success is unreachable on every current platform** (new — the plan's central reconciliation): the claim path gathers honest-unknown §6.5 fields → `may_be_assigned` → `Blocked(DownstreamPortNoP2pTranslation)` *before* `attach_gate_program_irte`; a cap-chain-walk fix would then still hit `UnsafeToEnable` (IR off) or the `s5.1-ir` sid bound (IR on); and for e1000 the tagged-inert handle refuses earlier still at `with_entry`. Options: **(a) accept attach-gated this phase** — recommended — the mechanism milestone needs no working DMA (the bare payload reads a BAR register); attach verdicts recorded honestly; the §6.5 evidence path (PCIe cap-chain walk + downstream-port topology — real kernel inventory work) is named for Phase-33/37 planning; (b) extend the G3 `attach_and_program_device` bypass to a VMM-requested attach — a §5.2 widening, needs an R0_6-class amendment; (c) land the cap-chain walk this phase — scope/schedule cost ahead of a consumer that can't run anyway.
- **DQ-32-6 BAR authoring + window shape + shadow-size honesty** (concretes DQ-28-7(i)/(ii)): (i) author windows at the **join-time probe leg** (inside `install_from_madt`, pre-`PHASE2_STATE` publication — the 27.6 INTx precedent; INV-DD-11 boot-frozen is preserved because the tree is complete before publication — no post-freeze amendment hook needed). **Recommend adopt.** (ii) Keep the 26.5 restrict — declare per-page slices (`len=0x1000`) covering each memory BAR's first ≤4 pages; no `0xFFFFFFFF` size-probe writes to real config space (read-only probes only). The shadow BAR advertises the **declared extent** (≤16 KiB), not the real 128 KiB — the honest fabrication bound; full-BAR coverage + the `MAX_MMIO_WINDOWS` ceiling + a real size are recorded Phase-33 residuals (a driver that needs the whole BAR forces the 26.5/`-4` revisit there, not here). Alternative: multi-page IoMem + a `len` argument on A-32-1 — a contract change this phase doesn't need.
- **DQ-32-7 The GSI-11 collision.** Every probed endpoint (00:02.0 e1000, 00:03.0 vblk) routes INTxA→GSI 11, which `DECLARED_TEST_DEVICE` occupies → `IsaCollision` → no Interrupt cap minted → no INTx chain. Options: **(a) relocate the declared record's line** (`DECLARED_TEST_DEVICE_IRQ` 11→a free line, e.g. 5) and move the `isa-serial` fixture arg to match — 24.6 semantics preserved, contained re-pins wherever committed logs name line 11 — **recommended**; (b) leave the collision → the Interrupt cap never mints → the chain is H-pinned + K-recorded only, milestone's "INTx forwarded" leg gated; (c) a kernel feature to skip the declared record in pt profiles — heavier machinery for the same effect.
- **DQ-32-8 A-32-4 resolution on tagged-inert handles.** e1000's handle encodes `packed_target|CLAIM_HANDLE_TAG`, not a `VIRTIO_DEVICES` index. **Recommend: the amendment specifies packed-target decode for PCI-namespace tagged handles** (the target IS the BDF record id — honest, zero new state); alternative: extend the handoff table to non-virtio endpoints (kernel change, semantics stretch) — rejected.
- **DQ-32-9 Pt-profile composition / the vmm's second request.** The spec table is one static; arming the request unconditionally changes every profile's claim posture (vmm precedes the stub → stub's request would resolve `DeviceClaimed` — which *is* the P32-R7 demo, but rewrites the 26.8 evidence stream). **Recommend: a `pt`-profile init feature gates the vmm's PCI request; the pt runner stages `vmm_smoke.elf` without `e1000_claim_stub.elf`/`tcg_driver.elf`** — milestone/26.8/24.6b evidence byte-identical elsewhere; exclusivity still demonstrated (the double-claim attempt stays in the pt run's own sequence if wanted — the stub *can* be staged to record the refusal deliberately, decision belongs to the implementation lane).
- **DQ-32-10 The e1000 I/O BAR.** BAR1 is an I/O-port BAR; no ring-3 port-I/O door exists (a guest port access can only `Io`-exit to the `vmm`, which has no door to perform the real port read). **Recommend: record un-mirrored this phase** (guest sees the I/O BAR shadowed-inert; the bare payload touches MMIO only); a `SYS_PORT_IO`-class door is a Phase-33+ amendment question.

## Out of scope

Any guest instruction executing (all guest-observation legs K-parked, run-ready — P32-R8); Linux driving the device (Phase 33 — the
mechanism/driver split stands); DMA-attach success (DQ-32-5 — gated
upstream on every platform today); MSI/MSI-X delivery (36); IOMMU
containment (37); multi-function/bridges/SR-IOV; hot-unplug; Intel/VMX
(41); a `vmm/` crate (DQ-31-2 doctrine); new ABI rows beyond 74/75;
`cargo fmt --all`; `docs/ring0/` normative text (status tails
excepted); ledger rows in PLAN-PHASE31 (closed); the `vbridge` daemon
and `tools/linux-guest/` recipe (carried per DQ-31-8 until the first
K-capable phase).

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| 32-plan | **Plan draft — the K-gated reconciliation of the roadmap's passthrough-mechanism phase.** Read order executed: the roadmap branch's PLAN-PHASE32 (adopted destination — T-evidence premise stale), PLAN-PHASE31 in full + REVIEW-INTERNAL-PHASE31 (REVISE→31.10 conventions), `r31-k/NOTES.md` (K-park format + carried legs), R0_8 §1/§2/§5/§7.3 + R0_E1 rows 30/32/36/60–66/70/71/73 + reserved 72/74–79, ARCH-DECISION-3 (R-LDD-5/6/9), `vmm_smoke/{virtio,vb1}` + `crates/virtio-blk-driver` + `e1000-claim-stub` + `vm.rs` + `r28-dq` (roadmap-branch-only), the roadmap 32/33 split, and DQ-28-7/DQ-29-7 verbatim. Merged-tree findings the roadmap draft misses: (i) claim-path `DMA_ATTACH_DEVICE` never succeeds — §6.5 honest-unknowns `Blocked` before §5.1, under every posture on every platform incl. K (kernel evidence gap, not emulation); for e1000 it refuses earlier still at tagged-inert handle resolution; (ii) endpoint records carry **no MMIO windows** today — the claim has nothing to mint an IoMem from; the join-time BAR-authoring leg (32.2) is new kernel work the draft never named; (iii) both candidates' INTx `IsaCollision`s on the declared test record's GSI-11 → no Interrupt cap without the DQ-32-7 disposition; (iv) `NptPerms` has no memory-type bits — UC leaf is in-scope kernel work (DQ-32-2); (v) `MAX_CLAIM_WINDOW=8`/`MAX_MMIO_WINDOWS=4` bound the window set — per-page slices inside the 26.5 restrict are the only claimable shape (DQ-32-6); (vi) row 72 named-reserved-not-allocated. Seven steps + review row; rulings P32-R1..R11 PROPOSED; DQs DQ-32-1..10 flagged; DQ-28-7/DQ-29-7 dispositioned in-block. No implementation rows. | done (doc) | `phase32 plan: draft` |
| 32.2 | **Real-inventory BAR-window authoring + GSI-11 relocation.** Join-time probe leg gained a BAR sibling of 27.6's INTx leg: `collect_endpoint_bar_probes` ECAM-reads `0x10..0x24` read-only (no size-probe writes, DQ-32-6) → `author_endpoint_bars` decodes per BAR — memory BARs author their first ≤4 pages as `len=0x1000` `MmioWindow`s (26.5 restrict kept), I/O BARs journal `BarIo` (DQ-32-10), plus `BarAbsent`/`BarUnaligned`/`BarReserved`/`BarConflict`/`WindowBound`/`Unprobed`/`RecordAbsent` into the new `ENDPOINT_MMIO_VERDICTS` journal; `apply_dmar_inventory_with_probes` is the install call (`_with_irq` preserved as a delegating wrapper); new `DeviceTree::author_mmio_window` re-checks global phys non-overlap post-registration. DQ-32-7(a): `DECLARED_TEST_DEVICE_IRQ` 11→**5** — journal proof over the committed TCG corpus: probed lines only 10/11/255, authored only 10, collided 11/10, PinAbsent 255; line 5 has no record anywhere (`r32-2-bar.cmd.txt` enumerates). Re-pins: 6 runner scripts' `irq=11`→`irq=5` + vector-43→37 text, tcg_driver `EXPECT_IRQ`+marker, init `uart_irq5_pulse` rename, and 210 committed log/txt artifacts + 3 binaries carrying RE-PIN header/sibling notes (content verbatim). Host pins `r32_2` ×22: per-BAR gate semantics, window bounds/ordering, `MmioWindow::new` fail-closed rejects, `MAX_MMIO_WINDOWS`/`MAX_MMIO_VERDICTS` bounds, DDENV delivery of 4 authored windows, relocated-line authoring + the freed INTxA verdicts. Suite **1974/0/19** (+19 doctests); cargo check all tiers green. | done (H; journal leg rides 32.4) | `phase32 32.2:` |
| 32.1 | **A-32-1 `SYS_GMEM_MAP_IOMEM` (row 74) + A-32-4 `SYS_DEVICE_CFG` (row 75) — the amendment texts + kernel doors, per the ratified texts verbatim.** ABI rows + dispatch arms; `GmemMapping.uc` in the coalesce predicate (no UC/WB merge — pinned); `map_iomem_4k` (EXEC refused) over `map_range_typed`; `NptPerms::uc()`→PWT|PCD and `EptPerms::uc()`→EPT MT=UC; `gmem_map_iomem` gates (IoMem+WRITE+live+CDT+`size_bits==12`+`owner_cspace_root==caller`+P32-R7 hpa scan across all gmems) → UC leaf; `device_cfg` dual resolution (working entry / tagged-inert packed-target decode, PCI namespace only) with claim-binding + owner match; `door_cfg_write_command` masked RMW on PCI_COMMAND `0x0407`, status half written 0 (RW1C preserved); `DOOR_MCFG` installed at the topology-freeze site; `ECAM_TEST_SHADOW` cfg(test) backing; libveridian wrappers (row-71/73 pattern); R0_E1 rows 74/75 status-tail appends; `src/pci/.gitkeep` + cfg(test) mounts; r30_6 reserved-span needle updated 74–79→76–79. Host pins `r32_1` ×14 (ownership/exclusivity/perms/write-mask/decode/tracker); suite **1966/0/19 +19 doctests** (baseline 1952); both cargo-check gates EXIT 0. Sidecar `r32-1-doors`. | done (H) | `phase32 32.1:` |
| 32.3 | **The passthrough device model `vmm_smoke/src/pt/` — dormant-compiled, host-mounted, no_std.** Decomposition: `mod.rs` (PtDoor 15-verb trait + DoorEvent journal + ClaimSet record decode), `cfgshadow.rs` (256 B image from 64 DEVICE_CFG reads at claim; bounded+loop-guarded cap walk; whitelist — BAR dwords shadow-only, PCI_COMMAND `0x0407`-masked forward committed on door success only, MSI-X cap 12 B shadowed, STATUS ignored; 7-class DropHistogram), `barmirror.rs` (BAR write → per-page `GMEM_MAP_IOMEM` of declared windows at guest GPA; rewrite unmaps first; hostile GPAs refused typed; mid-map refusal unwinds prefix reverse-order; I/O BARs un-mirrored per DQ-32-10; declared-extent probe per DQ-32-6), `ioapic.rs` (RAM-backed 24-pin page @`0xFEC0_0000`, RTE re-decoded per inject/EOI per P31-R3; Interrupt bind→`VM_INJECT`→guest EOI→`IRQ_ACK`; level-triggered coalescing), `bookkeep.rs` (INV-PT-1 `dma_map == gmem_map` attach gate + live order witness), `teardown.rs` (QUIESCE→DETACH→DMA_UNMAP→GMEM_UNMAP IoMem-first→frame free→anchor revoke, skip-on-absent legs, fail-fast). Host pins `r32_3` ×22 — every plan-row pin + the hostile battery (unaligned/>4 B/BAR-partial/OOB/absent-BAR writes histogrammed, wrap-around GPA, mirror-vs-mirror overlap under the 4-window bound, cap self-loop, refusal unwind, broken-order witness). Suite **2010/0/19** (baseline 1988); both cargo-check gates EXIT 0. Sidecar `r32-3-ptmodel`. Flagged: IOAPIC page interpreted as a flat register file (literal select+window loses lo bursts — see sidecar; doors suffice, no workaround); R-LDD-5's literal text disagrees with P32-R5's binding unmap order (followed binding). | done (H) | `phase32 32.3:` |
| 32.4 | **The TCG evidence leg — the `pt` profile.** DQ-32-9: `pt` init feature arms the vmm spec's second request (`{ns=0 PCI_BDF, id=0x1000, GENERIC, 0x30, EXCLUSIVE, base_slot=40}`) + `DomainSyncNotifs` (init 494/495 ↔ child 48/49); every non-pt profile byte-identical (`sync: VMM_SYNC`→None; `reason=` name arm cfg-gated). `tools/run-r32-pt-tcg.sh`: TCG `+svm,+npt` + `q35` + `intel-iommu,intremap={0,1}` + e1000e@2.0; stages `vmm_smoke.elf` + `e1000_claim_stub.elf` (double-claim refusal demo — lane call, recorded). `vmm_smoke/src/pt_leg.rs`: leg driver + declared `RealDoor` shim (15 PtDoor verbs 1:1 over libveridian doors on the real claim caps); `#[inline(never)]` phases over bss statics (16 KiB domain stack — first draft's 22 KiB frame PF'd). Bump-untyped exhaust (`free=0`, watermark==size post-§8c): leg objects via `cnode_copy` of the blob/scratch frames; IRQ binds notif-48 (only notification the domain owns; `notify` drives `vm_inject`, choreo masks its bits). init `pt_choreo_thread`: LEGS_DONE→anchor revoke→REVOKED→DEATH_OK→bounded 64× re-claim (drain-revoke per Err)→RECLAIMED|gen<<8→GEN2_OK. Both postures N=3, all chains `present_in_order`, zero unexpected markers: `Authored{11}` + `BarWindow/BarIo/WindowBound` for `00:02.0`; DDENV `gen=2 mmio=4 40@0xc10a0000..43@0xc10a3000 irq=11@44 dma@45 handle@46`; `dword0=0x10d38086`; `STATUS=0x80283` (real volatile read); gmem_map_iomem accept + refusals exec/non-iomem/exclusive verbatim; foreign-window gate `UNREACHABLE` recorded verbatim (own-root caps only — never claimed); domain + `dma_map` iova=gpa ×2; `DMA_ATTACH_DEVICE` → `VirtioDevice entry not found` + `rc=0xfffffffffffffff8` verbatim (P32-R9's real refusal); `Bound IRQ 11` on the authored line; teardown `steps=12` → caps dead → `re-claim gen=3` → gen2 live `STATUS=0x80283` (GCP-6, no `RevokeIndeterminate`); stub `DEVICE_CLAIMED; spawn denied`. Logs `kernel/logs/r32-4/intremap-{0,1}/` ×3 + sidecar `r32-4-pttcg`. Suite **2010/0/19** (+19 doctests); both cargo-check gates EXIT 0; `cargo check -p init --features pt` EXIT 0. K legs stay parked (P32-R8). | done (T) | `phase32 32.4:` |
| 32.5 | **The guest-observation milestone leg — recorded K-parked, run-ready** (31.9 convention, doc-only). `kernel/logs/r32-k/NOTES.md` created: the r31-k standing record carried verbatim — K-1..K-5 + 31-K1..31-K6 + the A-29-1 traversal + the §9.5 pin + the F-22-9 table — per-leg **32.5 deltas** noted where Phase-32 landings touch context (the `MAX_IO_INTERCEPTS=64`/record-relocation accounting stands; K-4 notes A-32-1's §9 IoMem-unmap ordering; K-5 notes the tracker now carries UC IoMem leaves; 31-K5/31-K6 note the pt-armed intercept set + the pt Npf whitelist). Phase-32 legs **32-K1..32-K5** recorded run-ready, self-labeled "not evidence": 32-K1 the bare payload's pt variant (a second checked-in blob — `blob.bin` stays byte-pinned by r29_4) reads the passed-through e1000 `STATUS` at the guest-chosen BAR GPA and writes it to a logged port — the phase's exit criterion; 32-K2 the INTx chain end-to-end (e1000 asserts — ICS self-write or observed traffic — → bound-Notification → RTE re-decode → `VM_INJECT_INTERRUPT(0x50)` → guest x2APIC `0x80B` EOI → `IRQ_ACK` pair); 32-K3 the attach attempt under K expecting the same `VirtioDevice entry not found` typed refusal verbatim under both IR postures (§6.5 status question: unchanged — kernel evidence-gathering gap, DQ-32-5 names the owner phase); 32-K4 the UC-leaf read-back (`[SVM] NPT map range … perms=0x800000000000001f` = PWT|PCD — the 32-rev-named check); 32-K5 teardown/re-claim under a live guest (non-zero masks, real NPT flush, GCP-6 gen-2). Runner block recorded verbatim: `run-qemu-linux-kvm.sh` shape + `-machine q35` + `-device intel-iommu,intremap={on,off}` (the `dma-translation` probe per the 25.11 rule) + `-netdev user,id=n0 -device e1000e,netdev=n0,addr=2.0` + initramfs `vmm_smoke.elf`/`e1000_claim_stub.elf` + init `pt` feature + the stock kernel feature set — executable-shaped, K-pending (AMD box unprovisioned, user-owned). Two K-phase open items recorded in-file: the **IOAPIC access-shape question** (flat register file vs literal select/window — unexpressible without write-value delivery; candidates: instruction-decode on write-trap, authored-route bypass — decided by observed guest behaviour at first K boot) and the **R-LDD-5 order clarification** (P32-R5's DMA_UNMAP→GMEM_UNMAP binding order governs; AD-3's prose is descriptive — bookkeeping note, no doc edit). Host pins `r32_5` ×6 — structural only (file exists, carried ids + K-pending labels, 32-K legs executable-shaped, delta verbatim, open items named, ledger row). Suite **2016/0/19** (baseline 2010); both cargo-check gates EXIT 0. Sidecar `r32-5-krec`. | done (doc; K pending) | `phase32 32.5:` |
| 32.6 | **Teardown/kill-switch pinning** (H + T). Host pins `r32_6` ×13 on a mocked syscall log (`ScriptedDoor` journals `DoorEvent`s, per-call-index refusal arming): plan purity; the verbatim `QUIESCE→DETACH→DMA_UNMAP→GMEM_UNMAP(IoMem)→GMEM_UNMAP(RAM)→Frame free→anchor revoke` asserted on plan + journal + witness (IoMem pages sorted *above* RAM — phase order proven over address order); the live-run shape pinned to `steps=12`; step→phase map + phase ranks; skip-absent matrix (incl. `attached` without `domain` emitting no control legs); both named partial states (mapped-not-attached → only DETACH omitted; attached+quiesce-refused → halt at index 0); halt-on-refusal at *every* leg position (journal ends at the refused call, verbatim `TearError::Door{index,step,code}`); witness refusal precedes the door (control legs unwitnessed); `MAX_STEPS` exact bound (259 fits, 260 `PlanOverflow`). T: one additive marker — `pt teardown order=<phase>@<addr>,…` echoing the `PtBook` order witness (the kernel prints these doors only on refusal); runner gains the cross-domain `TD_ORDER` chain (`steps=12`→`run ok`→`order`→`legs done`→`anchor revoked`→`caps dead`→`re-claim gen=`→`gen2 caps live`→`choreography complete`), exact-match on the order line (CRLF-stripped), and the GCP-6 drain-count pin (`target slot is empty` ×1 = first-attempt re-claim, no `RevokeIndeterminate` surfaced). Both postures N=3, all chains `present_in_order`, order line byte-identical ×6: `D@0x8000000,D@0x8001000,I@0x8004000..I@0x8007000,R@0x8000000,R@0x8001000,F@0x34,F@0x35,F@0x36` → `re-claim gen=3` → `gen2 caps live gen=3 STATUS=0x80283`. Orderer gap: none — every leg the row names is expressible; no in-lane fix. Logs `kernel/logs/r32-6/intremap-{0,1}/` ×3 + sidecar `r32-6-teardown`. Suite **2029/0/19** (+19 doctests; baseline 2016 held); all cargo-check gates EXIT 0. | done (H + T) | `phase32 32.6:` |
| 32.7 | **Carries + doc-tails sweep (the 31.9 analog — doc-only + structural H pins).** (i) `kernel/logs/r32-k/NOTES.md` verified final — all 16 parked legs present and K-pending-labeled, runner delta + both open items intact; the 31-rev n-31-1(i) absorb appended in-file (virtio doorbells not status-gated — the VMM dispatcher owns gating; the expectation recorded against the 31-K1/31-K2/31-K5 legs). (ii) Carries sweep — all 13 rows re-dispositioned at 32.7 (`(confirmed at 32.7)` marks; the unmarked `containment_confirmed` row gained `**Left open**`); the missing **31-rev findings row** added — majors + m-31-3/4/5/8 closed at 31.10, m-31-7 already dropped (`843bfe3`), m-31-6's raw-log convention confirmed (`r32-{4,6}` logs committed), n-31-1(i) absorbed, n-31-6 `STORE_CHUNK` left open (pre-existing, adjacent surface). (iii) Doc tails — `RING0_ROADMAP` Phase-31 close-out row + Phase-32 direction paragraph; `HYPERVISOR_STATE` Phase-32 status note naming `vmm_smoke/src/pt/` with SVM rows "host-gated (K)" verbatim. (iv) AD-3 R-LDD-5 bookkeeping status line — "vmm-enforced since Phase 32" + the binding-order clarification (P32-R5's DMA_UNMAP→GMEM_UNMAP→Frame-free governs; the AD-3 prose is descriptive). (v) Config-write histogram committed — `kernel/logs/r32-7/config-write-histogram.md` (declared location): the 7-class `DropHistogram` table, per-class H-pinned counts from `r32_3`, T column honestly zero (no guest ran; the refused probes were door-level, not `DropClass`). Pins `r32_7` (+8 fns, structural): leg shapes + pending labels + the absorb present, every carries row marked-dispositioned (14 rows), doc-tail phrases + prior tails preserved, R-LDD-5 status line + normative text intact, histogram classes enumerable, m-31-7 marker stays gone, this row at ledger END. Suite **2037/0/19** (+19 doctests; baseline 2029 never decreased); both cargo checks EXIT 0. No contradiction found beyond the R-LDD-5 prose-order discrepancy (flagged, not fixed — the binding order was already ratified). Sidecar `r32-7-sweep`. | doc + H | `phase32 32.7:` |
| 32-rev | **Internal adversarial + fidelity review (P32-R11 exit gate; 31-rev precedent, review-only).** `REVIEW-INTERNAL-PHASE32-2026-09-21.md` — verdict **SOUND** (0C/0M/2m/4n). All ten axes walked: every spot-checked T marker exists verbatim in the committed r32-4/r32-6 raw logs under both intremap postures (N=3 each — incl. `VirtioDevice entry not found` + `rc=0xfffffffffffffff8`, DDENV `mmio=4/irq=11@44`, the byte-identical ×6 `pt teardown order` line, one drain line per run); K legs recorded run-ready, self-labeled not-evidence, open items + the n-31-1(i) absorb intact; A-32-1/A-32-4 implemented as ratified (UC leaf = NPT PWT\|PCD, EPT MT=0 symmetric; masked RMW `0x0407`; dual resolution + ownership under live claim gen); histogram classes enumerable + H-pinned with the honest-zero T column; diff stays inside declared lanes (`docs/ring0/` edits are status tails only; re-pins are +7-line headers over verbatim content); the retype provenance gate makes the WB-bypass dead by construction. Findings: **m-32-1** `author_bar_pages` `phys + page*0x1000` wraps for BAR phys ≥ ~0xFFFF\_FFFF\_FFFF\_D000 (the "cannot overflow" comment is false — checked\_add → typed verdict); **m-32-2** `unmap_bar` partial-failure leaves `mapped=true` mid-walk so a retry wedges at page 0 (record the surviving suffix or clear + journal residual); **n-32-1** ioapic `eoi` matches on current-RTE vector (reprogram-before-EOI wedges the pin until unbind) + masked asserts don't latch `irr`; **n-32-2** straddling whitelist writes commit in-region bytes with the remainder dropped uncounted — a histogram convention to record; **n-32-3** cap-walk next-ptr has no ≥0x40 lower bound + `read` lacks the `Misaligned` gate; **n-32-4** ioapic decode-only fields + `line as u8` truncation. Minors carry to Phase-33 (or a 33.0 hygiene slice); notes are K-leg-side conventions. Suite **2037/0/19** (+19 doctests) unchanged — doc-only. Sidecar `r32-rev`. | done (doc) | `phase32 32-rev:` |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase32: PLAN-PHASE32 draft` |
| ARCHITECT (rulings P32-R1..R11, amendments A-32-1/A-32-4 + row allocation, DQ dispositions incl. DQ-28-7/DQ-29-7 close-out) | **RATIFIED** — P32-R1..R11 signed; A-32-1 (row 74) + A-32-4 (row 75) texts ratified as written, rows consumed; row 72 stays parked (DQ-31-3 trigger unmet); 76/77–79 untouched. DQ dispositions: DQ-32-1 → **accept+record** (Phase-36 revisit); DQ-32-2 → **in A-32-1 scope** — `NptPerms` memory-type bits land with the door, UC leaf verified by read-back (32-K4/32-rev); DQ-32-3 → **e1000 `00:02.0`** as recommended — R-LDD-1's named fixture, displaces no provider, tagged-inert is the honest non-virtio shape; DQ-32-4 → **keep the narrow mask** (IO\|MEM\|BME\|INTX_DISABLE only — Phase-33 histogram may widen); DQ-32-5 → **(a) accept attach-gated** — verdicts recorded honestly with the real gate named; the PCIe cap-chain/topology evidence work is named a Phase-33-or-37 candidate; no G3-bypass extension, no §5.2 widening; DQ-32-6 → **adopt both** — BAR authoring at the join-time probe leg (pre-publish, INV-DD-11 preserved), 26.5 restrict kept, per-page `len=0x1000` slices ≤4 windows, read-only probes only, shadow advertises the declared extent; full-BAR coverage + `MAX_MMIO_WINDOWS` revisit = Phase-33 residual; DQ-32-7 → **(a) relocate** `DECLARED_TEST_DEVICE_IRQ` off line 11 — the implementation lane proves the chosen line free via the IRQ journal and re-pins every committed log naming line 11; DQ-32-8 → **adopt** packed-target decode for PCI-namespace tagged-inert handles; DQ-32-9 → **adopt** the `pt` init-feature gate on the vmm's PCI request — every non-pt profile stays byte-identical; the double-claim refusal demo is the lane's call inside the pt run; DQ-32-10 → **record un-mirrored** — no ring-3 port-I/O door this phase. **DQ-28-7 + DQ-29-7 CLOSED** via the carries-table sub-dispositions (authoring leg; restrict kept; no G3 extension; GSI-11 relocation). |
| RE-REVIEWER | — |

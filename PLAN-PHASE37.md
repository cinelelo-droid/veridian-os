# PLAN-PHASE37 — the containment-verdict phase: an out-of-bounds DMA access from an assigned device faults typed at the IOMMU and the domain's containment verdict records it — the roadmap's 37.3 fault-injection leg executed on the emulated VT-d backend (FRCD → door-boundary drain → delivery to the live domain → `Quarantined` + `containment_confirmed` → `SYS_DMA_DOMAIN_GETFAULT` typed record → A-16-5 teardown eligibility), while the roadmap's bare-metal hardware campaign (37.2–37.5, AMD) records run-ready and parks per the row's own parked-not-skipped clause (adopted roadmap, reconciled to the merged tree)

**Base:** `hoplite/parion-f1e092d0` @ `fac9497` (Phase 36 in flight —
36.1 `SYS_VCPU_KICK` + 36.2 claim-span + 36.3 `SYS_INTERRUPT_MSI_BIND`
kernel side (row 77) + 36.5 INTx authoring merged; 36.4 vmm-MSI
passthrough running; 36.6 (m-35-1..3 minors, n-35-1..3 records,
hygiene), 36.7 (amendment ratification + r36-k record + doc tails) and
36-rev pending). Host suite at base: **2272/0/19 + 19 doctests** (the
count never decreases).

**Track:** R0.3 + R0.6 hardware row — the tenth phase of
`PLAN-ROADMAP-PHASES-28-42.md` (row 37; the file is absent at HEAD by
construction — read verbatim from origin `487ce77`). TCG-first with
every hardware/guest-observing leg recorded run-ready
(`kernel/logs/r37-hw/NOTES.md` for the bare-metal campaign, the K set
carried forward in `kernel/logs/r37-k/NOTES.md` — both self-labeled
"not evidence"); the box has no KVM, QEMU 6.2 TCG lacks
`nrip-save`/`invtsc` (MissingInvariantTsc — BSP-only Vm runs, no
`-smp` storm evidence;
`kernel/logs/solo-integration/storm-tcg-attempts.cmd.txt`), and no AMD
silicon exists — the roadmap row's own exit clause governs: "If
hardware is unavailable, the phase is **parked, not skipped**, and 38
proceeds on the emulated leg only."

**Why now:** the lifecycle chain landed end-to-end at 35
(claim → attach → live quiesce → drained detach → re-provision) and
the interrupt surface is landing at 36 — what remains unproven on the
merged tree is the *containment* claim itself: what the kernel
actually does when a guest DMAs out of bounds. The full chain exists
in code — `drain_unit_faults` (`intel_vtd.rs:1698`) reads each FRCD,
`quarantine_device_context` re-points the faulting device's CE to
blocked, a domain-scoped invalidate follows, `fault_record_to_dma`
converts the record, the DID resolves through
`dma_domain_by_iommu_did` (`space.rs:4493`), and
`dma_domain_process_fault` (`space.rs:4512`) walks the lifecycle into
`Quarantined` + `containment_confirmed` — and it was partially
observed once: P35-PROBE's TCG run recorded `fsts=0x2
frcd=0x40020000:0xc000000600000018`. But every record on that leg was
`delivered=0, unresolved=1` — the faulting device sat on the
boot-held domain (capless DID; no `DmaDomain` object resolves). The
live-domain half of the chain — DID resolves to a minted domain, the
lifecycle transitions, the verdict flags land — has never executed on
any substrate. The roadmap's 37.3 names exactly this leg verbatim:
"fault injection via a deliberately unmapped DMA (device does DMA to
an unmapped IOVA → fault surface `SYS_DMA_DOMAIN_GETFAULT`)". On this
box the honest execution of that leg is on the emulated VT-d backend
— QEMU's `intel-iommu` device checks every DMA against the context
table (the P35 FRCD is the proof TCG generates the fault class), and
the delivery/verdict half is backend-neutral kernel code.

**The forced fault is driver-shaped by design — no new door, no
kernel scaffolding.** `SYS_VIRTIO_SETUP_QUEUE`'s R10/R8/R9 args are
raw `desc/avail/used` IOVAs written verbatim into the device's BAR
common config (`syscall/mod.rs:4462`, `virtio/transport.rs:339` — the
epilogue marks the queue armed and verifies *that a* domain
translation exists; it never vets the programmed IOVAs, because the
virtio contract hands the driver raw addresses — a guest pointing its
queue out of bounds is exactly the threat model). The leg: on the
live-attached gen-2 vblk claim (ptvblk arc — domain mint, `dma_map`
×2, `attach=Ok`), arm queue 0 at an IOVA outside every mapped window,
then `SYS_VIRTIO_NOTIFY` doorbells. QEMU's virtio device DMA-reads
the queue structures at the bogus IOVA → VT-d translation fault →
FRCD — the same fault class the P35-PROBE doorbell produced, now on a
live domain DID so `dma_domain_by_iommu_did` resolves. The drain runs
at the next DMA-family door boundary (`drain_faults` at
`syscall/mod.rs:135-141` covers rows 60–69 — the leg's own
`SYS_DMA_DOMAIN_GETFAULT` call drains first): record delivered →
`Active` → `fault_count(1) ≥ DEFAULT_FAULT_BUDGET(1)` (A16-D-8) →
`Faulted` → `dma_domain_attempt_quarantine` → `quarantine_domain`
(the real CE re-point + domain-scoped flush — TCG executes this) →
`Quarantined` + `containment_confirmed=true` → GETFAULT returns the
typed `(reason, iova, attachment_id)` record. The gen-2 arc teardown
then proves the A-16-5 gate: the `DmaDomain` object is reclaimable
precisely because it is `Quarantined` *with* `containment_confirmed`
(`space.rs:7698`, `:8690-8698`, `:9554-9582` — the claim does not read
"the domain was quiet", it reads "the domain was contained and we can
prove it"). One honesty boundary the phase keeps verbatim: a
`Quarantined` domain is **not** quiesceable
(`kernel_quiesce_dma_domain_unlocked` accepts only
`Created|Active|Quiesced` pre-states) — teardown eligibility rides
the CDT reclaim gate, never a door.

**The notification arm stays honest.** R0.6 §4.6 lets the owner
register a `Notification`; `dma_domain_process_fault` signals it when
set — and `domain.notification` is `None` everywhere today: nothing
binds it. The roadmap names `SYS_DMA_DOMAIN_GETFAULT` as the fault
surface verbatim, so the milestone's verdict is observable as the
typed GETFAULT record plus journal markers — and whether Phase 37
also wires the §4.6 bind door is DQ-37-2 (its home is the
DMA-reserved rows 67–69, never the 78–79 reserve).

**Parked, not skipped — the row's own clause.** The roadmap's
Phase-37 row is a hardware campaign: 37.1 logistics (doc), 37.2
bare-metal UEFI boot + IVRS + `boot_selftest`, 37.3 AMD-Vi DTE/IOTLB/
IR-table programming + `containment_confirmed` + the fault-injection
leg, 37.4 sacrificial-device passthrough under the `vmm` LDD, 37.5
MSI-X delivery on silicon, 37.6 `HARDWARE_SUPPORT_POLICY` promotion —
all evidence user-owned (Ryzen 5 7500F platform, bootable media,
sacrificial device). None of 37.2–37.5 can run on this box, and the
row says what governs: parked, not skipped. This plan therefore lands
the leg of 37.3 that TCG *can* execute honestly — the fault-injection
+ containment-verdict chain on the emulated VT-d backend — and
records the campaign verbatim run-ready (37-HW) alongside the carried
K set (r37-k): the AMD box, when it exists, answers both classes on
one boot.

**What Phase 37 produces:**
1. The delivered-verdict journal (37.1): the drain's delivered path
   gains verbatim markers — today `drain unresolved`/`drain mark`
   print but a *delivered* record is silent; `[P37-FAULT]` journal on
   record→domain→lifecycle→`Quarantined`+confirmed, and the verdict
   (`containment_confirmed`) printed where the proof commits.
2. The TCG containment milestone (37.2): the forced-fault leg on the
   live-attached vblk domain — armed queue at an unmapped IOVA →
   doorbell → FRCD → drain delivers → `Quarantined`+confirmed →
   GETFAULT typed record → confirmed-Quarantined reclaim — verbatim
   on `ptvblk` × `intremap=1`; `intremap=0` records the §5.1 IR-gate
   attach refusal verbatim and exits cleanly.
3. The verdict-contract pins (37.3): host-pinned lifecycle matrix —
   fault→budget→quarantine transitions, fault-log/GETFAULT first-
   record semantics, drain bounds, re-fault idempotence,
   Quiescing+fault → unconfirmed (R-16-3), the notification-absent
   arm, A-16-5 reclaim gates.
4. The run-ready record (37.4): `kernel/logs/r37-hw/NOTES.md` —
   roadmap 37.1–37.5 verbatim legs + safety/logistics + the K set
   carried forward in `kernel/logs/r37-k/NOTES.md` (K-1..K5,
   31-K*/32-K*/33-K*/34-K*/35-K*, 36-K1/36-K2) + this phase's
   K-parked storm legs.
5. Doc tails + policy + carries (37.5): `IOMMU_STATE` fault-handling
   gate marked TCG-proven end-to-end; `HYPERVISOR_STATE` tail;
   `HARDWARE_SUPPORT_POLICY` records the parked campaign + the
   emulated-VT-d promotion honestly; `RING0_ROADMAP` close-out;
   every open carry re-dispositioned.
6. Dispositions + hygiene (37.6): n-35-1..3 verbatim status (n-35-2
   wedge dispositioned at DQ-37-3); pending 36.6 merge noted; any
   37.1–37.5 minors absorbed.

Rulings marked **PROPOSED** await architect ratification — see the
Sign-off block.

## Normative inputs (binding)

- `docs/ring0/R0_6_IOMMU_DESIGN.md` — §4.2/§4.5 (fail-closed
  first-fault domain-kill + device-quarantine ordering: read →
  re-point → domain invalidate → log → ack — the drain's verbatim
  order), §4.6 (owner may register a `Notification`; word0+label
  only, no caps — ADR-0010; the surface the phase leaves unwired per
  DQ-37-2), A-16-5 (teardown eligibility = `Quiesced` or
  `Quarantined`+`containment_confirmed` — the gate the milestone
  exercises), §3.2 (the quiesce sequence the claim model and door
  share; `Quarantined` is not a quiesceable pre-state — teardown
  rides the reclaim gate, not the door).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — the DMA block (rows
  60–69: `SYS_DMA_DOMAIN_CREATE`=60 … `SYS_DMA_DOMAIN_GETFAULT`=66,
  `SYS_DMA_RESERVED_*`=67–69 — GETFAULT already exists; a §4.6 bind
  would take 67, and only if DQ-37-2(b) ratifies), the rows-71–79
  allocation table (76/77 consumed by A-36-1/A-36-2; 72 parked
  A-30-1; 78–79 reserved — this phase consumes none).
- `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` — R-LDD-9
  (evidence classes H/T/K/HW; parked legs recorded pending verbatim,
  never absent, self-labeled "not evidence").
- The roadmap's Phase-37 text verbatim
  (`PLAN-ROADMAP-PHASES-28-42.md` @ `487ce77`, rows 460–486 — file
  absent at HEAD): "Hardware campaign I (AMD): bare-metal boot,
  AMD-Vi programming, first real device in an LDD" — 37.1 logistics
  (doc); 37.2 bare-metal boot + IVRS + `boot_selftest` (HW); 37.3
  AMD-Vi DTE/IOTLB/IR on real silicon, `containment_confirmed=true`
  path, fault injection via deliberately unmapped DMA →
  `SYS_DMA_DOMAIN_GETFAULT` (HW — this plan runs its fault-injection
  half on the emulated VT-d backend); 37.4 `vmm` LDD sacrificial
  device passthrough (HW); 37.5 MSI-X delivery on real silicon (HW);
  37.6 `HARDWARE_SUPPORT_POLICY` promote-exactly-what-ran (doc);
  exit: "37.2–37.4 logs archived; IOMMU_STATE and HYPERVISOR_STATE
  rewritten from evidence. If hardware is unavailable, the phase is
  parked, not skipped, and 38 proceeds on the emulated leg only."
- `kernel/src/iommu/` — `intel_vtd.rs:1698` (`drain_unit_faults`:
  FRCD read → `quarantine_device_context` → `fault_scoped_
  invalidate` → `fault_record_to_dma` → `dma_domain_process_fault` →
  FRCD.F release → FSTS ack; `DrainStats` delivered/marked/
  unresolved); `fault.rs` (`FAULT_DRAIN_PASS_BUDGET`=8,
  `FAULT_DRAIN_DOMAIN_BUDGET`=`MAX_DMA_FAULT_LOG`=4,
  `classify_reason` — Translation <0x20 / InterruptRemap 0x20–0x2F /
  ScalablePasid, `pack_fault_reason`, `drain_order`, `fsts_ack_mask`,
  `DomainDrainBudget`); `mod.rs` (`quarantine_domain`/
  `quiesce_domain_devices` — the shared CE-clear sequence;
  `attach_and_program_device` — `IommuBackendKind::AmdVi` arm is a
  bookkeeping `Ok(())` under blocked DTE, F-15-2 `mod.rs:1946`;
  `attach` refuses at the §5.1 IR gate under `intremap=0`;
  `drain_held_binding`; `release_msi_route`/`IrteBand` — 36.3);
  `amd_vi.rs` (targets "QEMU 10.x `amd-iommu` model" — the box's
  QEMU 6.2 ships an `amd-iommu` device but the backend is half-built:
  no event-log drain, no IntRemapEn, attach/detach bookkeeping only
  — the F-15 carry).
- `kernel/src/cap/space.rs` — `dma_domain_process_fault` (:4512 —
  Quiescing+fault → `Quarantined`+unconfirmed per R-16-3;
  Created/Active/Quiesced/Faulted → `fault_count ≥ budget` →
  `dma_domain_attempt_quarantine` :4620 → `Quarantined` +
  `containment_confirmed`=success; signals `domain.notification`
  only when set — never set today), `dma_domain_by_iommu_did`
  (:4493), `dma_domain_get_fault` (:4650 — `fault_log.first()`),
  `kernel_quiesce_dma_domain_unlocked` (:637 — `Quarantined` is not a
  quiesceable pre-state), the A-16-5 reclaim gates (:7698,
  :8690-8698, :9471-9502, :9554-9582), the claim-drain lattice
  (:4036-4305).
- `kernel/src/dma_domain.rs` — the lifecycle enum
  (Created/Active/Quiescing/Quiesced/Faulted/Quarantined),
  `containment_confirmed` (A-16-5 — emulated-VT-d proof per
  DQ-35-5(a)), `fault_log` 4-deep, `quarantine_budget`=
  `DEFAULT_FAULT_BUDGET`=1, `notification: Option<u64>` (unwired),
  `iommu_domain` DID stamp.
- `kernel/src/syscall/mod.rs` — `drain_faults` at every DMA-family
  door boundary (:135-141 — rows 60–69, GETFAULT drains first),
  `SYS_VIRTIO_SETUP_QUEUE` (:4462 — raw IOVA args verbatim into the
  BAR), `SYS_VIRTIO_NOTIFY`, `SYS_DMA_DOMAIN_*` door shapes, the
  `RESERVED_67–69` not-implemented arms.
- `vmm_smoke/src/pt_leg.rs` — the ptvblk arc (gen-1 live →
  anchor-revoke → gen-2 claim → `drain_held_binding` → attach →
  quiesce → detach — the live-domain posture the leg rides),
  `vblk_live` (the PHASE4-held `virtio_dma_map` + `virtio_setup_
  queue` + `virtio_notify` shape the forced arm extends),
  `dma_domain_getfault` leg (:864 — "pt dma fault recorded
  reason=… iova=… id=…" / "pt dma getfault none"), the pt door
  surface (`PtDoor` — `dma_domain_create`/`dma_map`/`dma_attach`).
- `shared/src/syscall_abi.rs` — rows 60–69/71–79 verified against
  the merged tree; `SYS_ERR_*` typed-refusal codes.
- `docs/ring0/IOMMU_STATE.md` — the Phase-15-era gates table
  (exclusive ownership, lifecycle, map/unmap, IOTLB, fault handling,
  IR, reset/quarantine, recovery, controlled HW test) — the
  fault-handling gate flips to TCG-proven at 37.5; the AMD-Vi rows
  stay the F-15 gap.
- `kernel/logs/r36-k/NOTES.md` — every carried K leg verbatim
  (K-1..K5, 31-K*/32-K*/33-K*/34-K*/35-K*, 36-K1 resident-kick +
  36-K2 kick-under-load), the runner block + K-leg conventions
  (n-32-1, n-32-2) — the r37-k inventory promotes this forward.
- `kernel/logs/solo-integration/storm-tcg-attempts.cmd.txt` — the
  MissingInvariantTsc record (the storm evidence is impossible on
  TCG — the reclaim-thread carry and this phase's contended-drain
  storm stay K-parked).
- `REVIEW-INTERNAL-PHASE35-2026-09-21.md` — m-35-1..3 (landed at
  36.6, pending merge at base), n-35-1..3 recorded (n-35-2
  Quarantined-unconfirmed wedge — DQ-37-3).
- `tools/run-r35-pt-tcg.sh` — the runner shape (grid N×
  `intremap`{0,1} × {`pt`,`ptvblk`}, marker-chain checker) the r37
  runner copies; QEMU 6.2 `intel-iommu` DMA translation is always on
  (only `intremap` toggles — a fault exists under both postures,
  but the attach refuses at the §5.1 IR gate under `intremap=0`, so
  the milestone leg is `intremap=1`-only).

## Provisional-row allocation (verified against the merged tree)

| Row | Name | Amendment | Phase | Status |
|---|---|---|---|---|
| 71 | `SYS_VCPU_REGS` | A-29-1 | 29 | ALLOCATED |
| 72 | `SYS_VCPU_SREGS` | A-30-1 | — | named-reserved; parked (DQ-31-3) — trigger still unmet (no K box) |
| 73 | `SYS_GMEM_MAP_RANGE` | A-30-2 | 30 | ALLOCATED |
| 74 | `SYS_GMEM_MAP_IOMEM` | A-32-1 | 32 | ALLOCATED |
| 75 | `SYS_DEVICE_CFG` | A-32-4 | 32 | ALLOCATED |
| 76 | `SYS_VCPU_KICK` | A-36-1 | 36 | ALLOCATED |
| 77 | `SYS_INTERRUPT_MSI_BIND` | A-36-2 | 36 | ALLOCATED |
| 78–79 | reserved | — | — | never allocate without an amendment |

**Zero ABI rows consumed.** The roadmap's 37.3 fault surface is
`SYS_DMA_DOMAIN_GETFAULT` (row 66 — already allocated at 26.x);
`containment_confirmed` is an object field, not a door; the verdict
is journal-observable. The only candidate door — the §4.6
notification bind — is DQ-37-2: if ratified it names DMA-reserved
row 67 (`SYS_DMA_DOMAIN_SET_NOTIFY`), never the 78–79 reserve. Rows
67–69 otherwise stay reserved.

## Rulings

| ID | Ruling (PROPOSED — architect ratifies) |
|---|---|
| P37-R1 | Enter on the Phase-36 in-flight base `fac9497` or later. P27-R1..R3/P28-R3/P29-R1/P30-R1..R3/P31-R1..R10/P32-R1..R11/P33-R1..R7/P34-R1..R5/P35-R1..R5/P36-R1..R6 carry verbatim: contracts normative; contract files additive-only; no hardware claims; TCG proves the emulated path only; `docs/ring0/` normative text is not edited (status tails + the delegated ABI append excepted). The park doctrine carries — every HW/guest-observation leg is recorded run-ready in `kernel/logs/r37-hw/NOTES.md` / `kernel/logs/r37-k/NOTES.md`, self-labeled "not evidence"; the phase never holds open waiting on the box. |
| P37-R2 | **The milestone is the delivered containment verdict, not the recorded fault.** A FRCD record alone under-proves the claim — P35-PROBE already showed TCG records the fault class on a capless DID (`delivered=0, unresolved=1`). What Phase 37 adds is the live-domain half: DID resolves → `dma_domain_process_fault` → `Quarantined` + `containment_confirmed` → GETFAULT typed record → the confirmed-Quarantined domain reclaims through the A-16-5 gate. Every link is asserted in the journal and the pinned cells; a leg that records the fault without the verdict is a `mark`/`unresolved` record, verbatim — never promoted. |
| P37-R3 | **The forced fault is driver-shaped by design.** The mechanism is the driver's own queue arm at an unmapped IOVA — the kernel's `SYS_VIRTIO_SETUP_QUEUE` door never promised to vet queue addresses (the virtio contract is the driver writes them). Adding IOVA validation at the door would paper over exactly what the phase proves — the IOMMU + door-boundary drain + domain verdict catch what no door checked. Door-side validation, if wanted, is a separate hardening pass — named out of scope, not silently added. |
| P37-R4 | **`containment_confirmed` keeps the DQ-35-5(a) semantic.** The flag reports the emulated-VT-d proof — TCG's intel-iommu executes the real CE re-point + domain-scoped flush, so `true` is earned evidence on the emulated backend, and the journal says so. The "on real silicon" reading stays carried to the HW campaign (37-HW-3 verbatim); no re-labeling this phase. |
| P37-R5 | **Zero rows allocated; the verdict surface is GETFAULT + journal.** Rows 78–79 stay reserved; the DMA-reserved rows 67–69 stay reserved unless DQ-37-2(b) ratifies A-37-1 (row 67 — `SYS_DMA_DOMAIN_SET_NOTIFY`). GETFAULT is the roadmap's named surface verbatim; lifecycle/confirmed are journal-observable (`[P37-FAULT]`); no silent state and no new door for observation. |
| P37-R6 | **Parked-not-skipped is the roadmap row's own clause.** The bare-metal campaign (roadmap 37.1 logistics + 37.2–37.5) records verbatim run-ready in `kernel/logs/r37-hw/NOTES.md` — legs, prerequisites, device-inventory asks (sacrificial xHCI/NVMe, never the boot disk), the IVRS/firmware caveats, the QEMU-version gap for the emulated AMD-Vi backend. The phase's exit is the TCG containment verdict + the run-ready record — never a fabricated silicon claim. |
| P37-R7 | Lane discipline (P36-R5 shape carried): one commit per step `phase37 37.X:`; sidecar per step `kernel/logs/solo-integration/r37-*-*.cmd.txt`; ledger rows here only, appended at table end; no `cargo fmt --all`; no PR — the lane branch is the deliverable; `git pull --rebase` before push; disjoint file ownership (37.1 `kernel/src/iommu`+`cap` journal + pins; 37.2 `vmm_smoke`+runner+logs; 37.3 `kernel/tests` pins; 37.4 `kernel/logs/`; 37.5 `docs/`+policy; 37.6 dispositions). |
| P37-R8 | The phase's exit gate is **37-rev** — the internal adversarial + fidelity review row. Phase close requires the review signed *and* H/T legs green; K/HW legs pending never block close. |

## Amendments named by this plan

| ID | Row | Content (PROPOSED) |
|---|---|---|
| **A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY`** (row 67) | 67 — conditional | Named only if DQ-37-2(b) ratifies: binds a `Notification` cap onto a `DmaDomain` (`RDI`=domain cptr, `RSI`=notification cptr — owner gate + WRITE rights, re-bind refused while set or adopted shape per the amendment text) so `dma_domain_process_fault`'s signal arm fires. GETFAULT stays the poll surface either way; the milestone does not depend on it. |
| **A-30-1 `SYS_VCPU_SREGS` (row 72)** | named, not consumed | Stays parked — DQ-31-3's trigger (first K-capable phase opens) has not fired; the append point stays reserved. |

## Steps

| Step | Description | Evidence | Depends on |
|---|---|---|---|
| 37.1 | **The delivered-verdict journal — the kernel half of the milestone.** `kernel/src/iommu/` + `cap/space.rs`: the delivered arm of the drain gains verbatim markers — today `drain unresolved`/`drain mark` print but a *delivered* record is silent; `[P37-FAULT]` lands the chain verbatim (record → DID → domain → lifecycle transition → `Quarantined` + `containment_confirmed`), the drain's per-unit stats line prints delivered/marked/unresolved at the door boundary, and `attempt_quarantine` journals the verdict where the proof commits. Nothing else changes — the delivery path exists; this step makes every link observable. Host pins `r37_1`: journal-marker presence on the software lattice's fault→quarantine path, `classify_reason` cells (Translation / InterruptRemap / ScalablePasid), `pack_fault_reason` shape, drain-order + domain-budget bounds (`FAULT_DRAIN_PASS_BUDGET`=8 / `FAULT_DRAIN_DOMAIN_BUDGET`=4), `DrainStats` accounting. | **H** | — |
| 37.2 | **The TCG containment milestone — the forced-fault leg on the live-attached domain.** `vmm_smoke/src/pt_leg.rs` (a `ptfault` leg or the ptvblk arc extension): on the gen-2 claim — domain mint → `dma_map` ×2 → `attach=Ok` — arm queue 0 at an IOVA outside every mapped window (`SYS_VIRTIO_SETUP_QUEUE` raw args; the bogus base is chosen outside the RAM-window IOVAs *and* outside the aperture's named range so a plain translation fault, not a hole-in-window, is what records) → `SYS_VIRTIO_NOTIFY` → QEMU's device DMA-reads → FRCD → the leg's `SYS_DMA_DOMAIN_GETFAULT` call (its own drain boundary) → typed record verbatim printed (`pt fault recorded reason=… iova=… id=…` + `[P37-FAULT]` delivered chain) → gen-2 teardown proves the A-16-5 gate. Refusal/edge cells pinned: the same arm *before* attach (capless device — record unresolved, verbatim), a second fault on the quarantined domain (no-op — the `Quarantined` arm returns false), GETFAULT on an unfaulted domain (`u64::MAX` none-verdict). TCG grid: `ptvblk` × `intremap=1` = the milestone; `intremap=0` records the §5.1 IR-gate attach refusal verbatim and the leg exits cleanly; `pt` cells carry zero `pt fault` markers (non-regression). Runner: `tools/run-r37-2-tcg.sh` cloned from `run-r35-pt-tcg.sh`. | **T** (+ the 37.1/37.3 pins) | 37.1 |
| 37.3 | **The verdict-contract pins (host).** `kernel/tests` pins `r37_3`: the lifecycle transition matrix on the software lattice (Created/Active → fault → budget → `Quarantined`+confirmed; Quiescing+fault → `Quarantined`+unconfirmed per R-16-3; `Quarantined`+fault → no-op); fault-log semantics (4-deep, GETFAULT returns first record, `u64::MAX` on empty); `DEFAULT_FAULT_BUDGET`=1 → first-fault quarantines (A16-D-8); the reclaim gates (`Quiesced` or `Quarantined`+confirmed only — a `Quarantined`-unconfirmed domain wedges by design, the n-35-2 posture pinned); the notification-absent arm (signal skipped on `None` — §4.6's unwired state pinned honest, word0+label-only semantics unchanged); claim-drain ↔ fault interplay (a fault landing mid-drain stays claim-aware). | **H** | 37.1 |
| 37.4 | **The parked campaign run-ready record (doc).** `kernel/logs/r37-hw/NOTES.md`: the roadmap's verbatim legs — 37.1 logistics/safety (UEFI boot media, serial-over-USB or UEFI console capture, IOMMU enabled in firmware, sacrificial device inventory — USB controller or spare NVMe, never the boot disk); 37.2 bare-metal UEFI boot + IVRS + `boot_selftest`; 37.3 AMD-Vi DTE programming + IOTLB invalidation + IR table on real silicon + the `containment_confirmed=true` leg + the unmapped-DMA fault injection (the TCG milestone's silicon twin); 37.4 `vmm` LDD sacrificial-device passthrough + Linux drive + BLK-CONF-if-NVMe; 37.5 MSI-X delivery on real silicon — each with its prerequisite chain re-pointed at the landed mechanisms, plus the emulated-AMD-Vi note (QEMU 6.2 ships `amd-iommu` but `amd_vi.rs` targets the QEMU-10.x model — F-15's substance; the emulated AMD leg is recorded as an option the campaign may consume, never claimed). `kernel/logs/r37-k/NOTES.md`: the r36-k inventory promoted verbatim (K-1..K5, 31-K*/32-K*/33-K*/34-K*/35-K*, 36-K1/36-K2) + this phase's K-parked legs — the contended fault-drain storm and domain-overlap storm (`-smp` unreachable on TCG — MissingInvariantTsc; the G-19-1 deferred-evidence carry covers the reclaim half). | doc | 37.1–37.3 |
| 37.5 | **Doc tails + policy + carries + conditional amendment (doc + structural H pins).** (i) `IOMMU_STATE.md` Phase-37 tail — the fault-handling gate marked TCG-proven end-to-end (FRCD → delivered → verdict → GETFAULT → reclaim on the emulated VT-d backend); the AMD-Vi DTE/event-log/IR rows stay the F-15 gap, parked with the campaign. (ii) `HYPERVISOR_STATE` tail. (iii) `HARDWARE_SUPPORT_POLICY` records exactly what ran — the emulated-VT-d promotion, no silicon tier claim (the 37.6 shape verbatim). (iv) `RING0_ROADMAP` Phase-36 close-out + Phase-37 direction sentence. (v) If DQ-37-2(b) ratified: A-37-1 drafted and ratified into `R0_E1` (row 67 appended ALLOCATED) — else rows 67–69 stay reserved verbatim. (vi) Carries sweep — every open finding re-dispositioned (the carries table). Pins `r37_5` (structural). | doc + **H** | 37.1–37.4 |
| 37.6 | **Dispositions + hygiene.** (i) n-35-1..3 verbatim status — n-35-2 (Quarantined-unconfirmed wedge) dispositioned per DQ-37-3 (fail-closed by design; pinned at 37.3); (ii) m-35-1..3 pending-at-36.6 merge noted verbatim; (iii) the claim-window/claim-span debt recorded landed-at-36.2; (iv) any 37.1–37.5 minors absorbed. Pins `r37_6` (structural). | **H**+doc | 37.1–37.5 |
| 37-rev | **Internal adversarial + fidelity review** (the exit gate — P37-R8): the forced fault's honesty (does the arm land the documented IOVA? does QEMU actually DMA at it — a device that silently ignores the bogus queue fabricates nothing and the leg must prove the FRCD), the delivery path's provenance (capless DID → unresolved verbatim; a foreign domain's record never delivers; did→domain uniqueness), the verdict's idempotence (re-fault, budget edges, Quiescing arms), the teardown proof (does the gen-2 reclaim actually require the confirmed flag — or would an unconfirmed domain also reclaim?), the notification-absent arm's honesty, DQ dispositions, diff hygiene vs plan scope. | review | all |

**Verification gates every implementation step names** (the standing
set): `cargo check -p veridian-kernel --target x86_64-unknown-none` +
the milestone triple `r02b-i1-logical-topology,pci-program,
iommu-program-confirm` (+ `virtio` where the leg needs it) +
`-p veridian-shared -p init -p libveridian -p vmm_smoke
-p vfs_server`; host suite `cd /tmp && RUST_MIN_STACK=16777216 cargo
test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/
Cargo.toml` — entry baseline **2272/0/19** at `fac9497`; the suite
count never decreases.

## Carries — open deferrals + findings dispositioned

| Deferral / finding | Origin | Disposition |
|---|---|---|
| **The roadmap's Phase-37 hardware campaign** (37.1 logistics; 37.2 bare-metal UEFI boot + IVRS + `boot_selftest`; 37.3 AMD-Vi DTE/IOTLB/IR + real-silicon `containment_confirmed` + fault injection; 37.4 sacrificial-device LDD passthrough; 37.5 MSI-X on silicon) | roadmap 37 | **HW-parked run-ready — 37-HW** verbatim at 37.4, per the row's own clause ("parked, not skipped; 38 proceeds on the emulated leg only"). The phase's TCG milestone is 37.3's fault-injection leg on the emulated backend — recorded, not conflated. (Confirmed at 37.5 — the run-ready record stands verbatim: `kernel/logs/r37-hw/NOTES.md` 37-HW-1..37-HW-5 + `kernel/logs/r37-k/NOTES.md`.) |
| `containment_confirmed` on real silicon | P26; DQ-35-5(a) | **Half decided here** — the flag's emulated-VT-d proof is the milestone (P37-R4); the real-silicon reading stays carried to the HW campaign (37-HW-3 verbatim). (Confirmed at 37.5 — the emulated-VT-d proof landed verbatim at 37.2, `containment_confirmed=true`; the real-silicon reading stays 37-HW-3 verbatim.) |
| MSI delivery on real silicon; guest-observed kick ordering | roadmap 36 exit | **Unchanged — carried verbatim** (the silicon leg is the parked campaign's 37.5; TCG delivery — DQ-36-7 recorded not-observed at 36.3; the 36.4 vmm-MSI leg in flight may re-attempt; the guest-observed ordering stays 36-K1/36-K2 → r37-k). (Re-dispositioned at 37.5 — MSI delivery on real silicon is carried verbatim to the parked campaign's **37-HW-5** = r37-k's **36-K2** leg; guest-observed kick ordering stays r37-k **K-36-1/K-36-2**.) |
| `s5.1-ir` gate (`IR_TABLE_MAX_SID` widening — IOAPIC-source sid `0xff00 > 2047`) | 27.1/28.4 | **Unchanged** — an R0_6 amendment; the HW campaign decides whether IR space ever exceeds sid space; no widening on the emulated leg. (Confirmed at 37.5 — unchanged; the 37.2 milestone ran verbatim under the gate: `intremap=0` refused at §5.1, `intremap=1` delivered.) |
| A-30-1 row 72 (`SYS_VCPU_SREGS`) | DQ-31-3 | **Parked** — trigger unmet (still no K box). (Confirmed at 37.5 — the trigger stays unmet; row 72 untouched.) |
| Rows 78–79 | allocation table | **Reserved** — zero rows consumed this phase; the conditional §4.6 bind names DMA-reserved 67, never 78–79. (Re-dispositioned at 37.5 — the conditional resolved **DQ-37-2(a) GETFAULT-only**: A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY` stays **named-not-consumed**, rows 67–69 keep the `SYS_ERR_DMA_UNSUPPORTED` reserved arm verbatim, 78–79 stay reserved; the amendment was never drafted — resolved (a), not (b).) |
| **The §4.6 owner-notification surface** (`DmaDomainObject.notification`, `dma_domain_process_fault`'s signal arm — word0+label only, ADR-0010) | R0.6 §4.6; plan DQ-37-2 | **Dispositioned at 37.5** — DQ-37-2 ratified **(a) GETFAULT-only** at plan sign-off: the notification arm stays **unwired-by-design** — `dma_domain.rs`'s `notification: Option<u64>` is never set and no bind door exists; GETFAULT + the journal stay the only verdict surface. Pinned honest: `r37_3`'s notification-absent arm (`None` skips the signal; the planted-bound arm delivers word0=reason + label=domain verbatim) + `r37_5`'s structural pins. |
| **G-19-1 reclaim thread** (R-20-1: dedicated reclaim context, IF=1); the deferred-reclaim storm evidence | P19/P20; DQ-35-2(a) | **Carried, unchanged** — the storm evidence cannot exist on this box (QEMU TCG MissingInvariantTsc; `-smp` unreachable); the dedicated thread stays deferred; K/HW-parked — now also co-located with this phase's fault-drain storm legs in r37-k. (Confirmed at 37.5 — carried unchanged; the storm legs sit verbatim in `kernel/logs/r37-k/NOTES.md` 37-K1/37-K2.) |
| `SYS_VIRTIO_*` OwningRoot check; DQ-27-8; F-13/F-15; 28.6 deferrals (a)+(b); F-30-05-3; N9; 31.2/31.3 pins; n-31-6 `STORE_CHUNK` | prior DQs/reviews | **Left open — carried unchanged**; F-15's substance is the AMD-Vi backend gap the parked campaign names (attach a bookkeeping no-op under blocked DTE `mod.rs:1946`; no event-log drain; no IntRemapEn; `amd_vi.rs` targets QEMU-10.x against the box's 6.2 model); nothing in the containment milestone ratifies the rest; promoted into r37-hw/r37-k where their legs apply. (Confirmed at 37.5 — F-15's substance stays the parked campaign verbatim: 37-HW-3 names the `amd_vi` gap (`mod.rs:1946` bookkeeping `Ok(())`, no event-log drain, no `IntRemapEn`, QEMU-10.x targeting vs the box's 6.2) and the emulated-AMD-Vi option note stands recorded-never-claimed per DQ-37-4(a).) |
| Forced-exit doorbell honesty row; I.3B multi-AP KVM HOLD; 25.12 HW run; 24.7 external review | prior | **Unchanged** — same missing K/HW substrate / user-owned. (Confirmed at 37.5.) |
| F-22-12 (`DmarHwSmoke`); F-22-1 (`SIGHW`); G-19-2b | P22/P19 | **Left open** — roadmap 39/37–41 as before; the two hardware items' honest venue is the parked campaign (r37-hw). (Confirmed at 37.5 — the campaign record stands verbatim at `kernel/logs/r37-hw/NOTES.md`.) |
| n-32-1 IOAPIC eoi/masked-edge semantics; n-32-2 straddling cfg writes; the flat-file IOAPIC access-shape question | 32-rev conventions | **Carried verbatim** — K-settled at first K boot; n-32-1's authored-trigger consumers landed at 36.5. (Confirmed at 37.5 — the conventions carry verbatim in `r37-k`'s convention block.) |
| n-34-2 in-flight-DMA residual (VT-d invalidation does not fence posted writes) | 34-rev, 35.4 | **Unchanged** — documented-unfenceable; the bounded-poll + fault-probe posture stands — and this phase exercises the fault-probe half end-to-end. (Confirmed at 37.5 — the fault-probe half ran end-to-end at 37.2 on the emulated backend: a real unmapped-IOVA DMA faulted and drained delivered; the posted-write window stays documented-unfenceable.) |
| m-35-1..3 (probe verdict not requester-scoped; disarm skips active-unarmed stamped entries; claimed-but-absent door-side closing drain pass) | 35-rev | **Landed at 36.6** — pending merge at base `fac9497`; recorded verbatim. (Confirmed at 37.5 — merged into the integration base before 37.1; pending no longer.) |
| n-35-1..3 (queue-index-0 probe; Quarantined-unconfirmed wedge window; transient attach refusal between anchor-death and reclaim) | 35-rev | **Recorded verbatim** — n-35-2 dispositioned at DQ-37-3 / pinned at 37.3 (fail-closed by design). (Re-dispositioned at 37.5 — n-35-2 stays the fail-closed terminal by design verbatim: a `Quarantined`-unconfirmed domain is never reclaimable, never re-attached — pinned at 37.3 `reclaim_pin_gate_matches_lifecycle_table` + `unconfirmed_quarantine_wedges_confirmed_and_quiesced_free`; n-35-1's `armed_notify_for_bdf` signature question stays carried to its named 37.x lane; n-35-3 stays the recorded posture.) (Re-dispositioned at 37.6 — **n-35-1 landed at 37.6** verbatim: `armed_notify_for_bdf` returns `Option<(u64, Option<u64>, u16)>` carrying the entry's own recorded `armed_queue_idx` — the SETUP_QUEUE rsi threaded verbatim through `setup_queue_epilogue` to the new `mark_queue_armed_indexed` writer (the pinned `mark_queue_armed` survives as the queue-0 delegate); both deterministic fault-probe legs — `drain_held_binding`'s program arm + `revoke_device` — doorbell the returned index verbatim, never the unconditional 0 — the FIRST ACTIVE armed entry's index per BDF, the table's one armed record; pinned at 37.6 `armed_notify_for_bdf_returns_the_recorded_index` + `probe_legs_doorbell_the_armed_index_not_zero`; n-35-2 stays the 37.3-pinned fail-closed terminal verbatim; n-35-3 stays the recorded posture.) |
| Claim-window/claim-span contract class (P33-R4) | review G4 | **Decided at 36.2** — recorded disposition (declared-span contract + resolve-time preflight merged). (Confirmed at 37.5 — landed at 36.2 and held verbatim: the 37.2 lane's `stage_span` 833→832 accommodation was the declared-span contract doing its job — preflight caught the one-page PT_LOAD growth; the relocation is the documented fix pattern, architect-accepted.) |
| 36.4 vmm-MSI passthrough (cfgshadow un-excision) | Phase 36 in flight | **In flight at base** — the milestone does not gate on it; DQ-37-1(c) names the guest-bogus-MSI fault shape as its downstream stretch. (Re-dispositioned at 37.5 — landed at base (`p36/4-vmmmsi` merged): the delivery floor recorded verbatim (`readback=0x80018411`, `badges=0x0`); the guest-bogus-MSI stretch stays DQ-37-1(c) verbatim and the silicon leg is 37-HW-5 / r37-k 36-K2.) |

## Design questions (provisional — flagged for architect disposition)

- **DQ-37-1 The forced-fault mechanism.** **(a) virtio queue armed
  at an unmapped IOVA on the live-attached claim handle + doorbell —
  recommended**: `SYS_VIRTIO_SETUP_QUEUE`'s raw `desc/avail/used`
  args point outside every mapped window; `SYS_VIRTIO_NOTIFY` makes
  QEMU's device DMA-read them; the "guest points its queue out of
  bounds" scenario is verbatim the threat model and P35-PROBE proved
  TCG records this FRCD class. **(b) `virtio_dma_unmap` then
  doorbell on a mapped window** — the P35 shape generalized to a
  live domain: the record resolves the same DID, but unmapping half-
  tears the window before the fault — less clean a story; kept as
  the fallback if (a)'s arm yields no FRCD on QEMU (a device model
  that never reads the programmed addresses produces nothing — the
  leg must prove the fault, not assume it). **(c) a guest-written
  bogus MSI address** — a raw `0xFEE…` write faults at the IOMMU
  under the no-CFI posture, but needs 36.4's cap un-excision *and*
  the MSI-X enable reach 36.3 recorded absent ("MSI-X Enable/
  Function-Mask sit above the cfg door's reach") — dependent, a
  stretch leg at most.
- **DQ-37-2 The §4.6 owner-notification surface.** **(a) stay
  GETFAULT-only — recommended**: the roadmap names
  `SYS_DMA_DOMAIN_GETFAULT` verbatim as the fault surface;
  `domain.notification` is unwired end-to-end and the milestone's
  verdict is journal + GETFAULT observable; a bind door is its own
  amendment and adds nothing the verdict needs. **(b) name A-37-1
  `SYS_DMA_DOMAIN_SET_NOTIFY` on DMA-reserved row 67 and wire the
  signal arm** — fuller §4.6 fidelity (the owner gets a signal on
  the fault, not only a poll record); the home is row 67, never
  78–79; adds a door + a signal-observation leg to the milestone.
- **DQ-37-3 n-35-2 — the Quarantined-unconfirmed wedge.** **(a)
  stays recorded, fail-closed by design — recommended**: a
  `Quarantined`-unconfirmed domain is the honest terminal of a
  failed containment attempt — wedging is the designed safe posture
  (never reclaimable, never re-attached); 35-rev's record stands and
  37.3 pins it. **(b) name a force-reclaim/force-detach door for
  wedged domains** — new cap surface outside this phase's
  containment-verdict scope; rejected without a named owner.
- **DQ-37-4 The AMD leg's honest class on TCG.** **(a) the
  emulated-VT-d containment milestone + the AMD campaign parked
  run-ready — recommended**: QEMU 6.2 *does* ship `-device
  amd-iommu`, and the pt legs need no `vmrun` — so an emulated-AMD
  leg is not impossible on this box. But the `amd_vi` backend is
  half-built: `attach` returns `Ok(())` leaving the device under the
  blocked DTE (F-15-2, `mod.rs:1946`), detach is bookkeeping-only,
  no event-log drain exists, no IntRemapEn — and `amd_vi.rs` targets
  the "QEMU 10.x `amd-iommu` model" against the box's 6.2. Building
  the missing backend half against the emulated model is real
  implementation work the campaign itself names — it proves nothing
  extra about the *containment verdict* (the Intel backend's chain
  is the same kernel code downstream of `fault_record_to_dma`).
  **(b) build the AMD-Vi backend half this phase** — T-class AMD
  evidence in principle, but converts Phase 37 into an AMD-backend
  implementation phase and graduates F-15 wholesale — larger than
  the containment milestone. **(c) park everything to the HW
  campaign** — rejected: the emulated leg is provable now, and the
  roadmap's clause parks only the hardware half.
- **DQ-37-5 The milestone's honest scope.** **(a) delivered-verdict
  + GETFAULT + teardown eligibility — recommended**: the full
  containment story the roadmap's 37.3 names (typed fault → domain
  verdict → named surface → the A-16-5 gate holds). **(b)
  GETFAULT-records-a-fault only** — under-scopes the phase: P35
  already showed a recorded FRCD on a capless DID; the never-run
  half is the live-domain verdict.
- **DQ-37-6 Ordering vs K/HW.** Does anything in this phase gate on
  the AMD box or KVM? The plan's read: **no** — the fault-forcing
  leg, the drain delivery, the verdict, the reclaim gate are all
  stock-TCG reachable; every HW leg is run-ready verbatim; the
  storm legs are K-parked (MissingInvariantTsc). Flagged for
  confirmation, not silently assumed.

## Out of scope

Any hardware execution (bare-metal boot, AMD-Vi on silicon, the
sacrificial device, MSI-X on silicon — parked run-ready, 37-HW);
any guest instruction executing (all guest-observation legs
K-parked, run-ready — P37-R1); the contended fault-drain /
domain-overlap / reclaim storm evidence (`-smp` unreachable on TCG —
MissingInvariantTsc); the AMD-Vi backend build-out (F-15 — DQ-37-4
disposition); a §4.6 notification bind door unless DQ-37-2(b)
ratifies A-37-1 (row 67); queue-IOVA validation at the virtio door
(P37-R3 — a separate hardening pass, never silently folded into the
containment proof); a force-reclaim door for wedged domains
(DQ-37-3); rows 72/78–79; `cargo fmt --all`; `docs/ring0/` normative
text (status tails + the delegated ABI append excepted); ledger rows
in PLAN-PHASE36 (closed); hot-unplug beyond the anchor-revoke
cascade; the MSI-cap un-excision (36.4's in-flight lane).

## Ledger

| Step | Outcome | Status | Commit |
|---|---|---|---|
| 37-plan | **Plan draft — the containment-verdict phase.** Read order executed: `PLAN-PHASE36.md` in full (the format + ruling style + ledger + sign-off conventions; the P36 carries-table rows naming Phase-37 territory verbatim — "`containment_confirmed` on real silicon → Phase 37", "MSI delivery on real silicon → Phase 37/K", "`s5.1-ir`/`IR_TABLE_MAX_SID` widening → Phase 37/HW", "F-22-12/F-22-1/G-19-2b → roadmap 39/37–41"); `REVIEW-INTERNAL-PHASE35-2026-09-21.md` (SOUND 0c/0M/3m/3n — m-35-1..3 ratified to land at 36.6, pending merge at base; n-35-1..3 recorded — n-35-2 the Quarantined-unconfirmed wedge); `kernel/logs/r36-k/NOTES.md` in full (carried K legs K-1..K5/31-K*/32-K*/33-K*/34-K*/35-K* + 36-K1 resident-kick + 36-K2 kick-under-load; the runner block; n-32-1/n-32-2 conventions — the inventory r37-k promotes); `docs/ring0/RING0_ROADMAP.md`; the roadmap's Phase-37/38/39 rows verbatim from `PLAN-ROADMAP-PHASES-28-42.md` @ `487ce77` rows 460–510 (file absent at HEAD — same reach path as prior plans: 37 = "Hardware campaign I (AMD): bare-metal boot, AMD-Vi programming, first real device in an LDD" — 37.1 logistics doc, 37.2–37.5 HW, 37.6 policy doc; the 37.3 fault-injection leg "device does DMA to an unmapped IOVA → `SYS_DMA_DOMAIN_GETFAULT`" is the TCG-executable half; exit's own clause: "parked, not skipped, and 38 proceeds on the emulated leg only"); `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` (R-LDD-8/9 — H/T/K/HW honesty, parked-leg conventions); `docs/ring0/R0_6_IOMMU_DESIGN.md` §4.2/§4.5 (read→re-point→invalidate→log→ack ordering), §4.6 (owner Notification — word0+label only, unwired), §3.2 + A-16-5 (teardown = Quiesced or confirmed-Quarantined), Option-4 rejection (synchronous handler); `shared/src/syscall_abi.rs` (rows 60–69 DMA block — GETFAULT=66 exists, 67–69 reserved; rows 71–79 — 76/77 consumed by A-36-1/A-36-2, 72 parked, 78–79 reserved); `kernel/src/iommu/` (`intel_vtd.rs:1698` `drain_unit_faults` — FRCD→quarantine_device_context→domain invalidate→fault_record_to_dma→`dma_domain_process_fault`→FRCD.F→FSTS ack; `fault.rs` budgets 8/4 + `classify_reason` + `pack_fault_reason` + `drain_order` + `fsts_ack_mask`; `mod.rs` `quarantine_domain`/`quiesce_domain_devices` CE-clear + `attach_and_program_device` Intel-programs/AmdVi-noop `mod.rs:1946` + `drain_held_binding` + `IrteBand`; `amd_vi.rs` — targets "QEMU 10.x amd-iommu", no event-log drain, no IntRemapEn); `kernel/src/cap/space.rs` (`dma_domain_process_fault` :4512 — Quiescing+fault→Quarantined-unconfirmed R-16-3 / budget→`attempt_quarantine` :4620 →Quarantined+confirmed + notification-signal arm unwired; `dma_domain_by_iommu_did` :4493; `dma_domain_get_fault` :4650 first-record; `kernel_quiesce_dma_domain_unlocked` :637 — Quarantined not quiesceable; A-16-5 reclaim gates :7698/:8690/:9554; claim-drain lattice :4036-4305); `kernel/src/dma_domain.rs` (lifecycle enum + `containment_confirmed` + `fault_log` 4-deep + `DEFAULT_FAULT_BUDGET`=1 A16-D-8 + `notification: Option` never set + `iommu_domain` stamp); `kernel/src/syscall/mod.rs` (`drain_faults` door boundary :135-141 — GETFAULT drains first; `SYS_VIRTIO_SETUP_QUEUE` :4462 raw IOVAs verbatim — the door never vets queue addresses; `SYS_VIRTIO_NOTIFY`; RESERVED_67–69 not-implemented arms); `vmm_smoke/src/pt_leg.rs` (ptvblk gen-1→anchor-revoke→gen-2→drain→attach→quiesce→detach arc; `vblk_live` `virtio_dma_map`+`virtio_setup_queue`+`virtio_notify` shape — PT_LIVE_VADDR=0x40020000 identity-IOVA; `dma_domain_getfault` leg :864 verbatim strings; MSI leg + PT_MSI_BADGE_* post-36.3); `vmm_smoke/src/pt/` (`cfgshadow` MSI/MSI-X excision still in tree at base — 36.4 in flight; `PtDoor` surface); `docs/ring0/IOMMU_STATE.md` (Phase-15-era gates table — fault-handling row flips TCG-proven at 37.5, AMD-Vi rows stay F-15); `tools/run-r35-pt-tcg.sh` (runner shape — QEMU 6.2 intel-iommu DMA translation always-on; only `intremap` toggles; intremap=0 attach refuses at the §5.1 IR gate); `kernel/logs/solo-integration/storm-tcg-attempts.cmd.txt` (MissingInvariantTsc — storm evidence impossible; `-smp` unreachable). QEMU 6.2 device inventory checked (`amd-iommu` + `intel-iommu` both present) — emulated-AMD-Vi not impossible but the backend is half-built (DQ-37-4). Feasibility of the TCG forced fault verified by mechanism: armed queue at unmapped IOVA → doorbell → device DMA-read faults — the P35-PROBE fault class (`fsts=0x2 frcd=0x40020000:0xc000000600000018`), now on a live domain DID. Milestone recommended (DQ-37-1..6): delivered containment verdict — FRCD → drain → live-domain `Quarantined`+`containment_confirmed` → GETFAULT typed record → A-16-5 reclaim; the HW campaign parked run-ready per the row's own clause. Step count: 5 implementation/verification/doc rows + 37-rev exit gate (36's exact shape). | done | `phase37 plan:` |
| 37.1 | **The delivered-verdict journal — landed, journal-only.** `intel_vtd.rs` `drain_unit_faults`: the delivered arm prints `[P37-FAULT] delivered unit=… frcd=… sid=… did=… domain=… class=… reason=… iova=…` verbatim BEFORE `dma_domain_process_fault` so the serial chain reads in causal order — record → DID → domain → verdict → lifecycle → stats → pass total. `iommu/mod.rs` `drain_faults`: the per-unit stats line prints at the door boundary on activity (`records`/`overflows` nonzero) — `[P37-FAULT] drain unit=… delivered=… marked=… unresolved=…` — and fired verbatim on this lane's own TCG run beside the preexisting `drain unresolved` record. `cap/space.rs` `dma_domain_process_fault`: the lifecycle-commit journal lands after the `lifecycle`/`containment_confirmed` writes reading the committed flag (`[P37-FAULT] domain=… lifecycle … -> … fault_count=… containment_confirmed=…`); `dma_domain_attempt_quarantine` journals the verdict where the proof commits in BOTH cfg arms — the program arm binds `quarantine_domain(did).is_ok()`, the non-program arm prints `containment_confirmed=false` verbatim (fail-closed). Zero behavior change — drain order/budgets/lifecycle/verdict semantics untouched. Host pins `r37_1` ×9 (marker presence + chain fields, `classify_reason` cells, `pack_fault_reason` shape, drain-order + budgets 8/4/`DEFAULT_FAULT_BUDGET`=1, `DrainStats` accounting, the live-lattice delivered→Quarantined+GETFAULT path). Gates: both cargo-check legs clean; suite **2336/0/19 +19 doctests** at 269db94 (2327 base + r36_8's 9 absorbed on rebase + 9 r37_1); `run-r35-pt-tcg.sh` ptvblk+intremap=1 `marker_chains=present_in_order`, p35 verdict `attach_ok drain_at=607 quiesce_at=615 detach_at=619`. Flags for disposition: re-faulted confirmed-Quarantined domain silently clears `containment_confirmed` (the `Quarantined` arm yields `(Quarantined, false)` and writes unconditionally — HW-drain-unreachable, lattice-reachable; bears on 37.3's idempotence pin); the TCG gen-1 probe resolves `did=Some(1)` to the unresolved arm because the gen-1 domain was dead at drain time (expected per DQ-35-4 — the delivered chain awaits 37.2's live-domain forced fault). Sidecar `kernel/logs/solo-integration/r37-1-journal.cmd.txt`; TCG evidence `kernel/logs/r37-1/`. | done | `phase37 37.1:` |
| 37.2 | **The TCG containment milestone — delivered.** `vmm_smoke/src/pt_leg.rs` `vblk_fault_arc` rides the gen-2 claim on its own domain (cptr 127 — above the grown vblk window): mint → `dma_map` ×2 → the capless preattach arm + GETFAULT none-verdict (edge cells) → `attach=Ok` → queue 0 armed at the bogus IOVA 0x8400000 (outside every mapped window AND the aperture — a plain translation fault, not a hole-in-window) → `SYS_VIRTIO_NOTIFY` → QEMU's device DMA-reads → FRCD → `SYS_DMA_DOMAIN_GETFAULT` (its own drain boundary) polls the door ≤8× with `yield_now` between — QEMU 6.2 services the doorbell from the virtio bottom-half so the FRCD record lands asynchronously — every attempt printed verbatim → `pt fault recorded reason=262 iova=0x8400000 id=25` beside `[P37-FAULT] delivered unit=0 frcd=0 sid=0x0018 did=Some(3) domain=2 class=Translation reason=0x0106 iova=0x8400000` → `quarantine domain=2 did=Some(3) containment_confirmed=true` → `lifecycle Active -> Quarantined fault_count=1 containment_confirmed=true` → `drain unit=0 delivered=1`. Edge cells verbatim: capless preattach `unresolved did=None reason=0x0102` + `preattach none` ×8 (the none-verdict); refault `reason=262 iova=0x8400000 id=25` — the log head preserved, the second fault's drain records `unresolved did=None` on the dead CE and `containment_confirmed` holds (the binding monotonic-flag fix: `domain.containment_confirmed |= containment_confirmed` — the `Quarantined` arm yields `(Quarantined,false)` and the unconditional write silently cleared a committed flag); `quiesce refused rc=…f8` on the terminal state + `detach=Ok` + `settle quiesce refused rc=…f8` — the A-16-5 reclaim gate's domain reclamation path exercised verbatim. `runner tools/run-r37-2-tcg.sh` (cloned from run-r35-pt-tcg.sh): grid ptvblk×{1,0} + pt×{1,0}; milestone `p37_verdict=recorded attach_at=649 delivered_at=653 armed_at=650 recorded_at=659`; intremap=0 `p37_verdict=attach_refused` — `pt fault attach refused rc=…f9` at the §5.1 IR gate pre-drain, the capless preattach fault resolving `did=Some(1)` to `unresolved` (gen-1 domain dead) with ZERO sever markers on 00:03.0 (the drain's unresolved arm severs no live translation — a resolved did re-points the present CE, the :605 did=Some(1) cell; a did=None record's CE is already blocked); `pt` cells zero `pt fault` markers + zero `[P37-FAULT]` journals. **loader.rs `stage_span` 833→832** — the arc grew vmm_smoke one PT_LOAD page (text 0x29fcc→0x2ac9c, demand 57→58) and the band takes the single free boundary slot at the assistant tail (its `limit:832` is the boundary marker, not an occupied slot); audit tuples + span pins updated in r26_2/r26_8/r27_3/r28_1/r29_5/r36_2/fx_provision. r37_2 host pins ×5: monotonic `|=` write ordering + the lattice re-fault cell (flag-preserved: Quarantined, fault_count=2, `containment_confirmed` survives the second process_fault), the arc's milestone sequence + marker lattice, arc-after-lifecycle ordering. Gates: both cargo-check legs clean; suite **2341/0/19 +19 doctests** (2336 base + 5 r37_2); `run-r35-pt-tcg.sh` non-regression verbatim — ptvblk+ir1 `attach_ok drain_at=613 quiesce_at=621 detach_at=625`, pt+ir1 `p34_release_count=0`, ptvblk+ir0 zero-sever pin holds verbatim under the new arc (capless fault → unresolved, no CE touch). Flags for ruling: the loader.rs band grow is the one out-of-set file touch (vmm_smoke's ELF growth is the lane's own demand — the 36.2 relocation precedent); `id=25` is the door's packed record-id verbatim. Sidecar `kernel/logs/solo-integration/r37-2-tcg.cmd.txt`; TCG evidence `kernel/logs/r37-2/` (4-cell grid + 3 non-regression runs). | done | `phase37 37.2:` |
| 37.3 | **The verdict-contract pins — landed, host-pin lane (zero kernel/src).** `kernel/tests/r01a-host/src/r37_3.rs` ×18 pins the contract on the software lattice: the lifecycle matrix (Created→fault→`Quarantined` fail-closed unconfirmed; Active via the real map door; Quiesced+confirmed→fault→`Quarantined` flag-monotonic — the confirmed terminal stays reclaim-eligible; planted `Quiescing`→`Quarantined`+unconfirmed per R-16-3; terminal re-fault no-op with the flag preserved unconfirmed — the 37.2 `|=`'s wedge twin; `Faulted` the transient sub-budget state at widened budget=2); fault-log semantics (`MAX_DMA_FAULT_LOG`=4 capacity, push-if-empty head-preserved ordering, `dma_domain_get_fault` → first record verbatim + `Ok(None)` lattice + the door's `Ok(None)=>u64::MAX` none-verdict + RSI/RDX/R10 writeback order source-pinned); `DEFAULT_FAULT_BUDGET`=1 verbatim (A16-D-8); the A-16-5 reclaim gates (`reclaim_pins` full lifecycle table — `Quiesced`/`Quarantined`+confirmed eligible, all else `DomainNotEligible`; the drain end live — `Quarantined`-unconfirmed wedges: retained + re-enqueued, never freed, the n-35-2 posture per DQ-37-3(a); confirmed + Quiesced drain to free; teardown-preflight/free fallback match arms source-pinned); the §4.6 notification-absent arm (`None` skips the signal — a cohabiting Notification stays word=0; the planted-bound arm delivers word0=reason + label=domain verbatim, even on the terminal arm; `notification: None` init + the Option-gated arm + rows 67–69 staying `SYS_ERR_DMA_UNSUPPORTED` per DQ-37-2(a) source-pinned); claim-drain ↔ fault (mid-flight `Quiescing`/`Faulted` Retain + re-enqueue; claimed-entry queue ownership generation-exact; post-free fault delivery absorbed silently; both `live==pre` commit gates + claim eligibility table source-pinned). Unreachable cells recorded verbatim + coverage notes in the sidecar: the `+confirmed` quarantine arm (iommu-program cfg'd out — TCG cell + flag-monotonicity pins cover), the in-window live_pre divergence (no lattice interleave — structure-pinned), `Quiescing` live-state (plant-driven — the software path never commits it). Gates: both cargo-check legs clean; suite **2376/0/19 +19 doctests** (2358 base + 18). Sidecar `kernel/logs/solo-integration/r37-3-pins.cmd.txt`. | done | `phase37 37.3:` |
| 37.4 | **The run-ready record — landed, doc lane (zero kernel/src, `kernel/logs/` only).** `kernel/logs/r37-hw/NOTES.md`: the roadmap's Phase-37 row verbatim (`PLAN-ROADMAP-PHASES-28-42.md` @ `487ce77` rows 460–486) as **37-HW-1..37-HW-5**, every prerequisite re-pointed at the landed mechanism — 37-HW-1 logistics/safety (UEFI boot media on removable — dev box Windows/WSL2; console capture = UEFI console/screen vs USB debug class, no UART on consumer AM5; firmware IOMMU+SVM enables + version recorded for 37.6's promote-exactly-what-ran; sacrificial inventory — xHCI or spare NVMe, never the boot disk, never the RX 7600 boot GPU = 38.3's subject; ask names device classes, BDF/slot is the box owner's call); 37-HW-2 bare-metal UEFI boot + IVRS + `boot_selftest` (`virtio/boot_selftest.rs` `main.rs:234`; `acpi/ivrs.rs`→`amd_vi::discover_units` :47 the only non-gated pub fn; blocked-DTE `amd_vi.rs:123-205`; `selftest.rs` = IOMMU_STATE gate 9/F-15-12's verdict); 37-HW-3 AMD-Vi DTE + IOTLB + IR on real silicon + `containment_confirmed` + the unmapped-DMA fault injection — the TCG milestone's silicon twin, the merged `pt fault recorded`/`[P37-FAULT] delivered` chain quoted verbatim as the emulated evidence it must reproduce (`attach_and_program_device`'s AmdVi `Ok(())` arm F-15-2 `mod.rs:1946`; `encode_invalidate_iommu_pages`+cmd-buffer flush F-15-7; `IntRemapEn` absent F-15-9); 37-HW-4 `vmm` LDD sacrificial passthrough + Linux drive + BLK-CONF-if-NVMe (claim arc → attach w/ release-or-drain → ARCH-DECISION-3 LDD → MSI surface row 77/A-36-3 INTx → BLK-CONF `r29_2`/`r31-10`); 37-HW-5 MSI-X on silicon — cross-referenced to r37-k 36-K2, never duplicated; plus the emulated-AMD-Vi note (QEMU 6.2 ships `amd-iommu` vs `amd_vi.rs`'s verbatim "Register offsets, DTE/PTE/command encodings, and the enable sequence target the QEMU 10.x `amd-iommu` model" — an option the campaign may consume, never claimed, DQ-37-4(a)). `kernel/logs/r37-k/NOTES.md`: the r36-k inventory promoted verbatim (K-1..K-5 + A-29-1 traversal + §9.5 pin + F-22-9 table, 31-K1..K6, 32-K1..K5, 33-K1..K3, 34-K1, 35-K1, 36-K1..K4, K-36-1/2) — 29 `**37.4 [promotion] delta:**` blocks, substantive only where Phase-37 landings touch context (K-4/32-K5 faulted-terminal reclaim, §9.5 refused fault doors record-free, F-22-9 zero ABI rows, 32-K3 post-attach fault posture, 33-K2's silicon twin 37-HW-4, 35-K1 faulted terminal, 36-K2 IS roadmap 37.5, 36-K3's AMD-IR dependency) — + this phase's K-parked legs **37-K1** (contended fault-drain storm) + **37-K2** (domain-overlap storm), `-smp` unreachable on TCG (MissingInvariantTsc — `storm-tcg-attempts.cmd.txt`), G-19-1 deferred carry covers the reclaim half. Every leg records RUN-READY — no silicon evidence exists or is implied; sidecar `r37-4-hwrecord.cmd.txt`. Flags for ruling: none-blocking — 37-HW-3 names `mod.rs:1946`'s AmdVi arm as the mechanism to be built (the plan's own carries say so); 36-K3's AMD twin depends on 37-HW-3's IR sub-leg. Gates: `cargo check -p veridian-kernel --target x86_64-unknown-none` + scoped features clean; host suite **2376/0/19 +19 doctests** unchanged (doc lane — verify only). | done | `phase37 37.4:` |
| 37.5 | **Doc tails + policy + carries — landed, doc lane + structural pins (zero kernel/src, zero vmm_smoke).** `docs/ring0/IOMMU_STATE.md`: gate 5 (fault handling) flipped to **TCG-proven end-to-end** on the emulated VT-d backend + the Phase-37 tail quoting the milestone verbatim — `[P37-FAULT] delivered … did=Some(3) domain=2 class=Translation reason=0x0106 iova=0x8400000` → `quarantine domain=2 … containment_confirmed=true` → `lifecycle Active -> Quarantined` → `drain … delivered=1` → `pt fault recorded reason=262 iova=0x8400000 id=25` → the A-16-5 gate exercised (`quiesce refused rc=…f8`, `detach=Ok`, settle refused); DQ-37-2 recorded verbatim — **(a) GETFAULT-only**: A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY` stays named-not-consumed, rows 67–69 keep `SYS_ERR_DMA_UNSUPPORTED`, 78–79 stay reserved, `notification: Option` never set (unwired-by-design); the AMD-Vi DTE/event-log/IR rows stay the F-15 gap, parked with `kernel/logs/r37-hw/NOTES.md`. `docs/ring0/HYPERVISOR_STATE.md`: Phase-37 status note — Phase 36 consumed rows 76/77, Phase 37 consumed zero ABI rows and landed the containment verdict on the emulated backend; SVM surface untouched; K inventory promoted to `r37-k`. `docs/ring0/HARDWARE_SUPPORT_POLICY.md`: records exactly what ran — the emulated-VT-d promotion (TCG, QEMU 6.2 `intel-iommu`), **no silicon tier claim**; the bare-metal AMD campaign recorded run-ready, parked per the row's own clause; 37.6's promote-exactly-what-ran applies when the campaign executes. `docs/ring0/RING0_ROADMAP.md`: Phase-36 close-out (CLOSED — 36-rev REVISE discharged by 36.8) + Phase-37 direction sentence per convention. The conditional amendment **resolved, never drafted** — DQ-37-2(a), not (b). Carries sweep: all 16 prior rows re-dispositioned at 37.5 + the §4.6 notification-surface row added (17 total); n-35-2 stays the fail-closed terminal pinned at 37.3; claim-window/span debt recorded landed-at-36.2; MSI-on-silicon carried verbatim to 37-HW-5 / r37-k 36-K2. Pins `r37_5` (structural — doc tails + carries + ABI reserved rows + the r37-hw/r37-k records). Gates: `cargo check -p veridian-kernel --target x86_64-unknown-none` clean; the multi-crate feature check clean; host suite **2382/0/19 +19 doctests** (2376 + 6 r37_5). Sidecar `kernel/logs/solo-integration/r37-5-doctails.cmd.txt`. | done | `phase37 37.5:` |
| 37.6 | **n-35-1 landed + dispositions — the probe-index plumbing + the carries/hygiene sweep.** n-35-1 closed (the architect's option (a)): `armed_queue_idx: u16` recorded verbatim at arm time on `VirtioDeviceEntry` — `mark_queue_armed_indexed(handle, notify_off, queue_idx)` the new writer, the pinned `mark_queue_armed` surviving as its queue-0 delegate; the SETUP_QUEUE door's rsi threaded through `setup_queue_epilogue` (`kernel/src/syscall/mod.rs` — flagged out-of-set landing per the 37.2 precedent); `armed_notify_for_bdf(bdf) -> Option<(u64, Option<u64>, u16)>` carries the FIRST ACTIVE armed entry's index per BDF (the table's one armed record — recorded, not a probe-every-index loop). Both fault-probe legs doorbell the returned/recorded index verbatim: `drain_held_binding`'s program arm `notify_queue(bar, notify_off, queue_idx)` + `revoke_device` `notify_queue(bar_phys, notify_off, queue_idx)`; the provability refusal keeps its typed shape `Some((_bar, None, _)) => UnsafeToEnable`. Carries: the n-35 row re-dispositioned (n-35-1 landed at 37.6; n-35-2 stays the 37.3-pinned fail-closed terminal verbatim; n-35-3 the recorded posture); m-35-1..3 verified **Landed at 36.6** verbatim (nothing stale); claim-window/claim-span verified landed-at-36.2 held verbatim; the §4.6 owner-notification row kept standalone per ruling; prior sidecar flags re-read — nothing clerical outstanding. Pins `r37_6` ×5: the live index-returns-verbatim unit pin + structural (the signature carries the index; the rsi plumbing; both legs doorbell the index, the queue-0-unconditional shape closed; the carries rows verbatim; this row at END). Out-of-set landings, flagged: `kernel/src/syscall/mod.rs` (rsi → epilogue plumbing — required, the index is never recorded without it) + `kernel/tests/r01a-host/src/r35_1.rs` (two stale structural pins refreshed for the widened tuple/doorbell shape) + `kernel/tests/r01a-host/src/lib.rs` (r37_6 registration — the 37.5 convention). Gates: both cargo-check legs clean; host suite **2387/0/19 +19 doctests** (2382 + 5 r37_6). Sidecar `kernel/logs/solo-integration/r37-6-dispositions.cmd.txt`. | done | `phase37 37.6:` |
| 37-rev | **Internal adversarial + fidelity review — SOUND.** `REVIEW-INTERNAL-PHASE37-2026-09-19.md` at repo root + pins `kernel/tests/r01a-host/src/p37_rev.rs` ×10 (registered `lib.rs`). Every TCG claim reproduces verbatim from `kernel/logs/r37-2/ptvblk-ir1/r37-2-pttcg.log` — the milestone chain :630 armed bogus=0x8400000 → :647 CE programmed did=3 → :649 attach=Ok → :650 arm → :651 recorded none (QEMU 6.2 async FRCD, honest first-poll miss) → :653 `[P37-FAULT] delivered … did=Some(3) domain=2 … iova=0x8400000` → :655 quarantine confirmed → :656 `Active -> Quarantined` → :657 `delivered=1` → :659 `recorded reason=262 id=25` (BDF 00:03.0 packed +1 — deterministic) → :660 refault head-preserved → :662 `unresolved did=None` on the dead CE → :665/671 quiesce refused `rc=…f8` → :680 preflight abort. Edge cells: capless post-detach `unresolved did=None reason=0x0102` :632 + `preattach none` ×8; dead-domain `did=Some(1)` → `unresolved` :605 (claimant freed — stamp-keyed map holds); ir0 attach-refusal clean destroy. Pins: stamp-keyed did→domain + one-DID-per-domain refusal (live); the three-arm drain contract with journal-before-mutation order + `process_fault` single-call-site; the fail-closed lo-then-hi CE re-point; GETFAULT inside the drain boundary; notification no-writer; the single eligibility table across claim/pins/free/preflight; the 37.6 probe-index plumbing; the 67–69/78–79 reserved-row tail; the fault-arc `vblk()`-gate + leg order; this row at END. Findings: **1 minor — m-37-1**: "(the drain's unresolved arm never touches the CE)" overstates — `quarantine_device_context` re-points every present CE including the :605 did=Some(1) record; literally true only for the did=None case (CE already blocked, guard skips); the journal claim "zero sever markers" holds verbatim. Prose-only clarification — the designed §4.5 containment is stronger than the clause. **3 notes**: n-37-1 TCG refault never re-enters `process_fault` (dead CE → unresolved; `|=` preservation is r37_2 lattice-pinned — ledger already honest); n-37-2 the confirmed-Quarantined free is never TCG-observed (:680 aborts on an ineligible non-fault domain — byte-identical r35-nonreg control :681, pre-existing; refusal leg TCG-verbatim, free arm lattice-only); n-37-3 ledger suite labels 2382/2387 stale vs measured 2391 (track-u interleave `bad0d8e`; the 37.6 sidecar self-documents). Gates: both `cargo check` legs clean; host suite **2401/0/19 +19 doctests** (2391 + 10). Sidecar `kernel/logs/solo-integration/r37-rev.cmd.txt`. | done — SOUND | `phase37 rev:` |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase37: PLAN-PHASE37 draft` |
| ARCHITECT (rulings P37-R1..R8, conditional amendment A-37-1, DQ-37-1..6 dispositions) | **RATIFIED** — P37-R1..R8 binding. DQ dispositions: DQ-37-1 **(a)** armed queue at unmapped IOVA + doorbell (the verbatim threat-model scenario; (b) is the recorded fallback only if QEMU never reads the programmed addresses; (c) stretch, 36.4-dependent); DQ-37-2 **(a)** GETFAULT-only — A-37-1 stays named-not-consumed, row 67 untouched, 78–79 stay reserved; DQ-37-3 **(a)** the Quarantined-unconfirmed wedge is the designed fail-closed terminal — pinned at 37.3, no force-reclaim door this phase; DQ-37-4 **(a)** emulated-VT-d milestone + bare-metal AMD campaign parked run-ready in `r37-hw/NOTES.md` per the roadmap's own parked-not-skipped clause — the amd_vi backend half is NOT built this phase; DQ-37-5 **(a)** full verdict chain — typed fault → domain verdict → GETFAULT surface → A-16-5 reclaim gate holds; DQ-37-6 **confirmed** — nothing gates on K/HW. Zero ABI rows consumed. |
| RE-REVIEWER | — |

ARCHITECT dispositions — 37.2 (merge `a3ea79d`): (1) `stage_span` 833→832 ACCEPTED — the claim-span contract did its job (preflight caught the one-page PT_LOAD growth; the relocation is the documented fix pattern). (2) QEMU 6.2 async FRCD → GETFAULT polls ≤8× with `yield_now` — accepted mechanism, honest trace. (3) `id=25` packed record-id verbatim — record-only. (4) Flag-fix `|=` monotonic landed — `refault_preserves_the_committed_flag` pin is the binding assertion.

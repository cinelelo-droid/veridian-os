# PLAN-PHASE38 — the LDD-display phase: QEMU's emulated GPU + input endpoint set claimed by `vmm` and driven guest-visible through the same claim → DDENV → cfg-shadow → BAR-mirror → DMA-domain → MSI-X chain any endpoint rides — with the A-32-1 `size_bits==12` relaxation landed as amendment **A-38-1** so VRAM-class BARs claim at all — while "stock Linux `virtio_gpu`/`virtio_input` drive them + the framebuffer console" (K) and the RX 7600 bare-metal leg (HW) record run-ready and park per the roadmap row's own clause (adopted roadmap, reconciled to the merged tree)

**Base:** `hoplite/parion-f1e092d0` @ `7cd9539` (Phase 37 in flight —
37.1 journal + 37.2 TCG containment milestone + 37.3 verdict pins +
37.4 run-ready record + 37.5 doc tails + 37.6 dispositions merged;
37-rev pending). Host suite at base: **2391/0/19 + 19 doctests** (the
count never decreases).

**Track:** R0.8 + ARCH-DECISION-3's *apps* row — the eleventh phase of
`PLAN-ROADMAP-PHASES-28-42.md` (row 38; the file is absent at HEAD by
construction — read verbatim from `487ce77`). TCG-first with every
hardware/guest-executing leg recorded run-ready
(`kernel/logs/r38-hw/NOTES.md` for the bare-metal campaign legs,
`kernel/logs/r38-k/NOTES.md` for the K set — both self-labeled "not
evidence"); the box has no KVM, QEMU 6.2 TCG lacks
`nrip-save`/`invtsc` (MissingInvariantTsc — DQ-29-1 answered: **no
guest executes under TCG**, so the roadmap's "K (T if DQ-29-1)"
parenthetical resolves K for every leg that requires guest
instructions), and no AMD/GPU silicon exists on this box. What TCG
*can* execute is the pt-leg-established mechanism half: claim →
DDENV corroboration → shadow → mirror → attach → bind → detach —
none of which executes a guest instruction (the pt/ptvblk legs'
settled class: the VMM is the domain that runs; the Vm/vcpu family
objects exist, their NPT is real, the vcpu never runs).

**Why now:** Phase 37 lands the containment verdict end-to-end on the
emulated VT-d backend — the kernel's answer to "a device DMAs out of
bounds" is proven. What remains unproven for the display/input class
is the *claim surface itself*: a GPU's BARs are 64-bit prefetchable
VRAM-sized windows with a ROM BAR — shapes the current claim cannot
express at all (`MAX_CLAIM_IOMEM_PAGES`=72 per-page caps; a 256 MiB
window is 65536 pages — terminally over the budget *and* the
radix-12 child-CNode's slot capacity; the refusal is a plan-time
`ClaimError::Failed`, not a runtime edge). ARCH-DECISION-3 §3 names
"Large `IoMem` windows / 2 MiB NPT leaves for GPU BARs (Phase 38)"
verbatim as the kernel's anticipated gain, and ARCH-DECISION-4 (G4)
names the same machinery as the accelerator path's prerequisite. The
phase's point is the *relaxation plus the new device class*, not a
re-run of the e1000/vblk class on a new BDF.

**The two halves stay honest.** The roadmap's 38.1 is one sentence
carrying two evidence classes: "claimed by `vmm`, passed through" is
mechanism — TCG-executable today on the emulated `virtio-gpu-pci` +
`virtio-keyboard`/`virtio-tablet` set (real cfg reads, real authored
caps, real NPT writes, real domain gates). "Stock Linux drives them;
a Buildroot framebuffer console appears in the QEMU window" is guest
execution — K-parked verbatim, never promoted by the T half
(R-LDD-9: emulated devices passed through are mechanism tests; they
say nothing about any real silicon, and a leg the guest never
executes says nothing about the guest).

**The relaxation is the claim's shape, not a workaround.** A-38-1
changes the mint from per-page to per-extent-chunk: one `IoMem`
object per maximal aligned power-of-two chunk of a declared window
(size_bits ∈ {12, 21, 30} — 4 KiB / 2 MiB / 1 GiB where the tables
allow; sub-2 MiB windows mint exactly as today), the
`gmem_map_iomem` granule gate admits the larger shapes, and the NPT
backend gains the PS-bit leaf levels (`svm.rs` has 4 KiB-leaf walks
only — `map_4k_inner`/`unmap_4k`/`translate`; no 2 MiB machinery
exists). Small-BAR records (e1000's 68 pages, vblk's window) mint
identically — the pt/ptvblk byte streams are the non-regression
floor. The DDENV slot-occupancy contract (`cap_slot` = first slot,
run = `len/4096` consecutive) is contract-frozen v1 and must move to
v2 (per-chunk occupancy) — a data-contract change, never an ABI row.

**The boot GPU is never a run target.** The roadmap's 38.3 subject is
the box owner's RX 7600 (Navi 33) — per `r37-hw`'s sacrificial
inventory, it is *the boot GPU*, not a sacrificial device: a
passthrough run against it strands the owner's console. The leg
records run-ready verbatim with the provisioning question flagged
for the box owner (a sacrificial dGPU or a USB-attached adapter is
the honest substitute; the xHCI companion half rides the same leg);
no lane ever plans a run that takes the user's display.

**What Phase 38 produces:**

1. The A-38-1 machinery (38.1): chunk-granular `IoMem` mints for
   BAR-class extents, the NPT/EPT PS-bit leaf levels, the DDENV v2
   occupancy contract, and the ROM-BAR authoring + shadow row — the
   whole `size_bits==12` restriction lifted where the record's real
   extent demands it.
2. The TCG `ptgpu` milestone (38.2): `virtio-gpu-pci` +
   `virtio-keyboard-pci`/`virtio-tablet-pci` claimed by `vmm` at
   their *real* default shapes (the GPU's 256 MiB hostmem window
   claimed as chunks, mirrored as large leaves where aligned) →
   cfg shadow → mirror → domain → attach → MSI-X binds → detach →
   re-claim — verbatim marker chain, 3-run determinism, both
   `intremap` postures.
3. The contract pins (38.3): host-pinned mint-chunk enumeration,
   size-bits gate matrix, leaf-level selection/translate/unmap
   across levels, DDENV v2 layout, ROM shadow class, budget
   semantics, 4 KiB-path non-regression.
4. The run-ready record (38.4): `kernel/logs/r38-hw/` — roadmap
   38.3 verbatim (RX 7600 + xHCI) cross-referenced to r37-hw's
   campaign, with the single-boot-GPU provisioning flag; +
   `kernel/logs/r38-k/` — the carried inventory + this phase's
   K-parked legs (Linux drives `virtio_gpu`/`virtio_input` → the
   framebuffer console; the apps layer; MSI-X on the GPU).
5. The doc row + the recipe (38.5/38.6): the CRIT-DECAY (c)
   exception recorded — input/display never exported over vsock,
   no native consumer, serial stays the native UI surface; and
   `tools/linux-guest/` authored per DQ-38-5 / DQ-LDD-4's
   disposition.
6. Doc tails + carries + dispositions (38.7/38.8): `IOMMU_STATE`,
   `HYPERVISOR_STATE`, `HARDWARE_SUPPORT_POLICY` (the Navi-33 row
   question — DQ-38-7), `RING0_ROADMAP` close-out, every open carry
   re-dispositioned, minors absorbed.

Rulings marked **PROPOSED** await architect ratification — see the
Sign-off block.

## Normative inputs (binding)

- The roadmap's Phase-38 text verbatim
  (`PLAN-ROADMAP-PHASES-28-42.md` @ `487ce77`, rows 487–508 — file
  absent at HEAD): *"Phase 38 — GPU, display, input via the LDD:
  'applications live in Linux'. Track: the apps half of the Linux
  objective. VeridianOS never grows a GPU driver, a compositor, a
  font stack or an input stack (INV-POSIX + R-RM-1); Linux inside
  the LDD owns the display and runs applications. VeridianOS's own
  UI surface stays the serial/`console` service."* — **38.1**
  "Emulated leg: QEMU `virtio-gpu-pci` + `virtio-keyboard/mouse`
  claimed by `vmm`, passed through; stock Linux
  `virtio_gpu`/`virtio_input` drive them; a Buildroot framebuffer
  console appears in the QEMU window" (K (T if DQ-29-1));
  **38.2** "Passthrough completeness for GPUs: 64-bit prefetchable
  BARs, VRAM-sized windows → A-32-1 relaxation of the
  `size_bits==12` window restriction **as an amendment** (large
  IoMem windows, 2 MiB NPT leaves), ROM BAR shadow" (H+K);
  **38.3** "Hardware leg (RX 7600, Navi 33): full GPU + xHCI
  passthrough, `amdgpu` in the guest, display output on the
  physical monitor; HARDWARE_SUPPORT_POLICY Navi-33 policy row
  honoured (reset behaviour: no FLR-less re-provision claims)"
  (HW); **38.4** "Input/display are **not** exported back over
  vsock — there is no native consumer; recorded as the CRIT-DECAY
  (c) exception: VeridianOS boots and recovers without a GPU
  (serial)" (doc); **38.5** "User-visible deliverable: a Buildroot
  (or Alpine) userland with a terminal/desktop of the user's
  choice runs as 'the apps layer'; image build recipe under
  `tools/linux-guest/`" (K/HW). **Exit:** "38.1 on K; 38.3 on HW
  when 37 has run; 38.2 amendment ratified." **Out of scope:** "GPU
  sharing between guests; native rendering of any kind; audio (same
  pattern, deferred until a device is available)."
- The roadmap's Phase-39 text (rows 510–532, same reach — read so
  38 never swallows it): R0.11 hardening + in-kernel device-model
  removal (`hypervisor-linux-smoke`, `linux-guest-*`,
  `guest-control` die at 39.4 — Phase 38 must not add anything
  Phase 39 then removes; the `tools/linux-guest/` recipe is a
  *build* tool, not an in-kernel model — the distinction the
  recipe's shape must keep).
- `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` — R-LDD-1
  (no new native drivers — the GPU is claimed/passed, never driven
  natively), R-LDD-3 (stock virtio only — `virtio-gpu` /
  `virtio-input` are named members of the allowed set),
  R-LDD-6 ("display and input are consumed *inside* the guest and
  are not exported back over vsock" — the roadmap's 38.4 text
  verbatim, already normative), R-LDD-8 (one LDD — the GPU/input
  claims land in the same `vmm` domain), R-LDD-9 (evidence classes
  H/T/K/HW; parked legs recorded verbatim, self-labeled "not
  evidence"), §3 gains-list ("Large `IoMem` windows / 2 MiB NPT
  leaves for GPU BARs (Phase 38)"), **DQ-LDD-4** (guest
  distribution — "Buildroot for 28–37; decide at 38 entry" —
  dispositioned this phase at 38.6).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — row 74
  `SYS_GMEM_MAP_IOMEM` (A-32-1's contract — the `size_bits==12`
  claimable-shape the relaxation amends), row 75 `SYS_DEVICE_CFG`
  (+ the bounded msix-mc extension), row 77
  `SYS_INTERRUPT_MSI_BIND`, rows 71–79 allocation table (76/77
  consumed; 72 parked A-30-1; 78–79 reserved).
- `PLAN-PHASE32.md` §Amendments — **A-32-1 verbatim**: one
  claim-minted IoMem page (`size_bits==12` — "the only claimable
  shape, 26.5") per `GMEM_MAP_IOMEM` call into the guest NPT as a
  UC leaf; gates IoMem+WRITE+valid CDT+`owner_cspace_root==caller`+
  P32-R7 exclusivity. DQ-32-6 adopt: per-page slices, declared
  extent honest bound; "full-BAR coverage + `MAX_MMIO_WINDOWS`
  revisit" = the named Phase-33 residual that 33.3's whole-extent
  authoring landed — the *remaining* residual is the claim-mint
  granule this phase takes.
- `kernel/src/cap/space.rs` — the `size_bits==12` enforcement
  sites: `MAX_CLAIM_IOMEM_PAGES`=72 (:1076 — the e1000's 68-page
  budget + slack); the claim-mint loop (:2844–2880 — one
  `ClaimSlot::IoMem{phys, size_bits:12}` push per page,
  `ClaimError::Failed` on over-budget — terminally unsatisfiable
  for a window whose `len/4096` exceeds the budget or the CNode
  radix); the IoMem retype gate (:1742–1752 —
  `size_bits != FRAME_OBJECT_SIZE_BITS_4K` → "IoMem retype expects
  size_bits=12"); `gmem_map_iomem` (:5864 —
  `frame.size_bits() != FRAME_OBJECT_SIZE_BITS_4K` → "iomem map
  serves 4 KiB pages only"; owner-root + exclusivity gates).
- `kernel/src/platform/iommu_wiring.rs` — `EndpointBarProbe` +
  `bar_extent` + `author_bar_window` (:422–720): the record layer
  is **already 64-bit + whole-extent ready** — Mem64 masks decode
  from the next slot, one `MmioWindow` per BAR covering the whole
  probed extent, atomic-per-BAR (never a partial prefix). The
  restriction is entirely claim/mint/map-side — no record-layer
  change is needed for "64-bit prefetchable BARs, VRAM-sized
  windows"; what is needed is the ROM-BAR offset (`0x30`) outside
  the `0x10..0x24` probe range.
- `kernel/src/main.rs` :860–945 — the 33.3 arm/read/restore probe
  (MSE|BME masked during the all-ones arm; full original dwords
  restored; a refused write leaves `masks[i]=0` → `BarUnsized`).
  The ROM-BAR probe extends this shape to `0x30` with the
  enable-bit caveat (bit 0 of the ROM BAR dword enables decode —
  the armed probe value must keep it clear so a transient
  ROM-decode never aliases a firmware-decoded window; n-33-3's
  posture verbatim).
- `kernel/src/arch/x86_64/svm.rs` :560–700 — the NPT walks
  (`map_4k_inner`/`unmap_4k`/`translate`/`map_range_4k`) install
  4 KiB leaves only; no PS-bit PDE/PDPTE leaf machinery exists —
  the leaf-level work is genuinely new (VMX's EPT twin gets the
  same machinery compile-verified — never claimed on TCG beyond
  the SVM path the emulated backend selects).
- `kernel/src/vm.rs` — `map_iomem_4k` (:675 — EXEC refused,
  `map_range_typed` uc=true), `map_range_typed` (:715 — interval
  coalescing + tracker preflight + `backend_map_range` :884 → Svm
  `npt.map_range_4k` / Vmx ept / ModelOnly); the per-mapping
  tracker (`GmemMapping.len_pages`) re-expresses per-leaf
  granularity where the map installs >4 KiB leaves.
- `shared/src/ddenv.rs` — the frozen v1 contract:
  `DdenvMmio{phys_base, len, cap_slot}` with occupancy "one IoMem
  cap per PAGE — `cap_slot` names the first page's slot and the run
  occupies `len/4096` consecutive slots";
  `device_window_len` = Σ pages + irq + dma + handle;
  `DDENV_MAX_DEVICES`=8, `DDENV_MAX_MMIO`=4. A chunk-granular mint
  changes occupancy semantics → `DDENV_VERSION` 2 (any field-level
  change is a new version — the layout asserts are source-pinned).
- `vmm_smoke/src/pt/mod.rs` — the pt model surface post-36.4:
  `PtDoor` (device_cfg_read/write_command/write_msix_mc,
  interrupt_msi_bind, gmem_map_iomem/unmap, dma_*,
  interrupt_bind, irq_ack, vm_inject, frame_free, anchor_revoke),
  `ClaimSet`/`ClaimedWindow` (expanded to page granularity —
  `MAX_CLAIM_WINDOWS`=72, gains len/granule fields under v2),
  `InventoryMmio`, `IOAPIC_GPA`.
- `vmm_smoke/src/pt/cfgshadow.rs` — the 256 B shadow: BAR_COUNT=6,
  BarKind::Mem64 decoded, authored MSI(`0x05`)/MSI-X(`0x11`) caps
  post-36.4 (`MsiProgrammed`/`MsixMcForwarded`,
  `MSIX_MC_DOOR_MASK=0xC000_0000`), curated-BAR excision
  (`declared_len==0` → `Excised`); **no ROM-BAR (`0x30`) row
  exists** — an offset-0x30 access falls to the read-only/histogram
  arms today.
- `vmm_smoke/src/pt/barmirror.rs` — per-page `gmem_map_iomem`
  mirror leg (re-expresses per-chunk under v2; the mirror's
  guest-GPA placement honors the device's own BAR programming
  verbatim).
- `vmm_smoke/src/pt/msi.rs` — the `Msi` model (bind→program→
  notify→ack on authored remappable entries; the MSI(0x05) authored
  pair stays the m-36-2 dead letter — a Navi33 GPU carries both
  MSI and MSI-X; the MSI-only path stays the recorded posture
  unless a leg proves otherwise).
- `init/src/loader.rs` — the spec-request convention: record-id =
  PCI-BDF packed `dev<<11` (e1000 `0x1000`@40, vblk `0x1800`@120 —
  so `virtio-gpu-pci` at `addr=4.0` → `0x2000`, `addr=5.0` →
  `0x2800`, `addr=6.0` → `0x3000`); `VMM_SYNC` 112/113 above the
  grown e1000 window; `VMM_CLAIM_SPAN` `32..127` ptvblk / `32..111`
  pt / `32..33` non-pt — a `ptgpu` profile's requests sit at
  base_slots ≥128 and the span re-declares to cover them
  (36.2's contract machinery: `check_window` orders
  ChildBounds→SpanEscape→ReservedSlot→WindowOverlap;
  `stage_demand_fits` preflights).
- `docs/ring0/IOMMU_STATE.md` — the gates table + the Phase-37
  tail (fault handling TCG-proven end-to-end on the emulated VT-d
  backend; the AMD-Vi rows stay the F-15 gap). Phase-38's tail
  records the leaf-level machinery + the GPU-class claim surface
  on the emulated backend — the silicon reading stays parked.
- `docs/ring0/HARDWARE_SUPPORT_POLICY.md` — the tier matrix +
  the 37.5 emulated-VT-d promotion tail. **No literal "Navi-33
  row" exists** — the roadmap names one verbatim; the kernel's
  Navi33 policy surface is `kernel/src/pci/topology.rs`
  (`NAVI33_DEVICE_IDS`, `discover_gpu_candidates`,
  `GpuConfidence` — RING0_SCOPE.md:30 flags it as machine-specific
  policy that must leave the kernel). Interpretation flagged for
  the architect — DQ-38-7.
- `kernel/logs/r37-hw/NOTES.md` — the parked campaign: Ryzen 5
  7500F AM5 + RX 7600 Navi 33 as the box's **boot GPU** (38.3's
  subject; never a run target without owner provisioning);
  sacrificial asks xHCI-function or spare-NVMe, never the boot
  disk, never the RX 7600; legs 37-HW-1..5 with verbatim TCG-floor
  chains. The GPU leg cross-references, never duplicates.
- `kernel/logs/r37-k/NOTES.md` — the promoted K inventory
  (K-1..K5 + A-29-1 + §9.5 + F-22-9 + 31-K*/32-K*/33-K*/34-K*/
  35-K*/36-K*/K-36-*/37-K*) — the r38-k record carries it forward
  and adds this phase's K legs.
- `tools/run-r35-pt-tcg.sh` + `tools/run-r37-2-tcg.sh` — runner
  conventions: TCG + `qemu64,+svm,+npt` + `-machine q35` +
  `-device intel-iommu,intremap={0,1}` both postures; pinned BDFs
  (e1000e `addr=2.0`, virtio-blk-pci `addr=3.0` with
  `disable-legacy=on,iommu_platform=on`); `--init-features`
  selects the claim profile; marker-chain checker; timeout-124
  designed exit; `*.log` gitignored → evidence force-added.
- QEMU 6.2 device surface verified live on this box:
  `virtio-gpu-pci` exists (defaults: `max_hostmem=268435456` =
  256 MiB = 65536 pages — the over-budget case verbatim;
  `rombar=1` — a real ROM BAR is present; `vectors=3`;
  `blob=false`), `virtio-keyboard-pci` / `virtio-tablet-pci` /
  `virtio-mouse-pci` / `virtio-vga` all present (the roadmap's
  "virtio-keyboard/mouse" names resolve to the `-pci` forms).
- `docs/ring0/R0_6_IOMMU_DESIGN.md` §5 — reached per the brief's
  pointer; §5's actual content is the IR boundary (DQ-4 region),
  not the IoMem-window text — the `size_bits==12` restriction the
  roadmap names lives in A-32-1's row-74 contract text plus the
  cap/space.rs sites above; recorded verbatim so the provenance
  stays honest.
- `tools/linux-guest/` — **absent at base** (verified): DQ-31-8's
  carried item ("the image recipe reaches the first K-capable
  phase") arrives at its owner phase here; what exists = the carry
  and the r37-k NOTES' expected outputs
  (`target/linux-guest/{bzImage,initramfs.cpio}` +
  `tools/run-qemu-linux-kvm.sh --linux-guest-smoke` shape) —
  nothing else.

## Provisional-row allocation (verified against the merged tree)

| Row | Name | Amendment | Phase | Status |
|---|---|---|---|---|
| 71 | `SYS_VCPU_REGS` | A-29-1 | 29 | ALLOCATED |
| 72 | `SYS_VCPU_SREGS` | A-30-1 | — | named-reserved; parked (DQ-31-3) — trigger still unmet (no K box) |
| 73 | `SYS_GMEM_MAP_RANGE` | A-30-2 | 30 | ALLOCATED |
| 74 | `SYS_GMEM_MAP_IOMEM` | A-32-1 | 32 | ALLOCATED — **contract text amended by A-38-1 this phase** (mint granule + leaf levels; same row, same door) |
| 75 | `SYS_DEVICE_CFG` | A-32-4 | 32 | ALLOCATED |
| 76 | `SYS_VCPU_KICK` | A-36-1 | 36 | ALLOCATED |
| 77 | `SYS_INTERRUPT_MSI_BIND` | A-36-2 | 36 | ALLOCATED |
| 78–79 | reserved | — | — | never allocate without an amendment |

**Zero ABI rows consumed.** The relaxation amends row 74's contract
text (what `IoMem` shapes the claim may mint + which leaf levels the
map may install), never a new verb — A-38-1 files an amendment block
against the existing row, same convention as the Phase-36 appends.
The door surface is already sufficient: row 75 covers cfg reads +
bounded msix-mc writes, row 77 covers MSI binds; the ROM-BAR window
is claim/mirror machinery, not a door. The DDENV v2 occupancy
change is a data contract (versioned layout), not an ABI row. Rows
67–69 stay `SYS_ERR_DMA_UNSUPPORTED` reserved verbatim per
DQ-37-2(a); rows 78–79 stay reserved.

## Rulings

| ID | Ruling (PROPOSED — architect ratifies) |
|---|---|
| P38-R1 | Enter on the Phase-37-closed base (`7cd9539` or later). P27-R1..R3/P28-R3/P29-R1/P30-R1..R3/P31-R1..R10/P32-R1..R11/P33-R1..R7/P34-R1..R5/P35-R1..R5/P36-R1..R6/P37-R1..R8 carry verbatim: contracts normative; contract files additive-only; no hardware claims; TCG proves the emulated path only; `docs/ring0/` normative text is not edited (status tails + the delegated ABI append excepted). The park doctrine carries — every HW/guest-executing leg is recorded run-ready in `kernel/logs/r38-hw/NOTES.md` / `kernel/logs/r38-k/NOTES.md`, self-labeled "not evidence"; the phase never holds open waiting on the box. |
| P38-R2 | **The milestone is the guest-visible surface, not the claim.** A claim that mints caps but never surfaces a coherent virtual endpoint under-proves "claimed *and passed through*": the TCG leg must drive the full per-device chain — DDENV corroborate → 256 B cfg shadow (cap chain walked, MSI/MSI-X authored, BARs shadowed incl. the 64-bit prefetchable windows + the ROM posture) → BAR mirror into the guest NPT at the guest-programmed GPA (large chunks install large leaves) → DMA-domain mint + identity `dma_map` + `attach=Ok` (INV-PT-1 bookkeeping) → MSI-X bind/program/arm → detach → teardown + gen-2 re-claim. A leg that claims without the surface is a partial record, verbatim — never promoted. |
| P38-R3 | **The relaxation changes the mint shape, not the contract's honesty.** The chunk-granular mint applies only where the record's extent demands it; a window of ≤4 KiB-aligned small extent mints per-page exactly as today — the e1000/vblk claim windows' byte streams stay the non-regression floor. The `Quarantined`-not-quiesceable posture, the owner-root gate, P32-R7 exclusivity, the bounded-demand contract — every existing gate applies to the new shape unchanged; a large window relaxes the granule, never the authority. |
| P38-R4 | **Class honesty per R-LDD-9.** TCG proves the emulated mechanism chain end-to-end (real cfg reads, real authored caps, real NPT/EPT-path writes, real domain gates) — and nothing else: no guest executes (MissingInvariantTsc), so "stock Linux drives them + framebuffer console" is K verbatim and the RX 7600 leg is HW verbatim. A leg never promotes by class; a parked leg is recorded run-ready, never absent. |
| P38-R5 | **Zero rows allocated; the amendment is contract text, not surface.** A-38-1 appends against row 74; rows 67–69 keep `SYS_ERR_DMA_UNSUPPORTED` per DQ-37-2(a); rows 78–79 stay reserved. DDENV v2 is a versioned data-contract change — every DDENV-consuming reader (vmm legs, the tcg demo claim) is re-pinned against v2 and the v1 readers' refusals recorded verbatim. |
| P38-R6 | **Never plan a run that takes the owner's display.** The RX 7600 is the campaign box's boot GPU — the HW leg records run-ready with the provisioning question named (sacrificial dGPU / USB-attached GPU / xHCI-only subset), and no step assumes the provisioning resolved. |
| P38-R7 | Lane discipline (P36-R5/P37-R7 shape carried): one commit per step `phase38 38.X:`; sidecar per step `kernel/logs/solo-integration/r38-*-*.cmd.txt`; ledger rows here only, appended at table end; no `cargo fmt --all`; no PR — the lane branch is the deliverable; `git pull --rebase` before push; disjoint file ownership (38.1 `kernel/src` relaxation machinery + `shared/ddenv` + `kernel/tests` pins; 38.2 `vmm_smoke` + `init` spec + runner + logs; 38.3 `kernel/tests` pins; 38.4 `kernel/logs/`; 38.5/38.6 doc/tools; 38.7 `docs/` + policy; 38.8 dispositions). |
| P38-R8 | The phase's exit gate is **38-rev** — the internal adversarial + fidelity review row. Phase close requires the review signed *and* H/T legs green; K/HW legs pending never block close. |

## Amendments named by this plan

| ID | Row | Content (PROPOSED) |
|---|---|---|
| **A-38-1 — `SYS_GMEM_MAP_IOMEM` contract relaxation** (the A-32-1 relaxation) | 74 — contract text append | The claim may mint `IoMem` objects at `size_bits > 12` covering aligned power-of-two chunks of a declared window — granule per DQ-38-3 ((a) maximal aligned pow2 chunks: a 256 MiB-aligned 256 MiB window mints ONE `size_bits=28` object; edges degrade to 2 MiB / 4 KiB chunks — or (b) uniform 2 MiB + 4 KiB edges). `gmem_map_iomem` accepts `size_bits ∈ {12, 21, 30}` and installs the matching leaf level (PDE-PS / PDPTE-PS) where *both* the object's phys base and the guest GPA are leaf-aligned; misaligned requests fail typed, never silently split. Unmap/translate handle leaves at every level; the per-mapping tracker re-expresses leaf granularity; owner-root + exclusivity + WRITE gates unchanged. DDENV moves to v2: `DdenvMmio` occupancy becomes per-chunk (reserved bytes name the chunking — `cap_slot` still names the window's first cap; the run length is the chunk count, not `len/4096`). The ROM BAR gains an authored window + shadow row per DQ-38-4. Ratification text lands in `R0_E1` as a recorded Phase-38 amendment block (the same append convention A-36-1/A-36-2 used); A-32-1's own block is never rewritten. |
| **A-30-1 `SYS_VCPU_SREGS` (row 72)** | named, not consumed | Stays parked — DQ-31-3's trigger (first K-capable phase opens) has not fired; the append point stays reserved. |

## Steps

| Step | Description | Evidence | Depends on |
|---|---|---|---|
| 38.1 | **A-38-1 machinery — the relaxation's kernel half.** `kernel/src/cap/space.rs`: the claim-mint plan enumerates extent chunks instead of pages — a `ClaimSlot::IoMem` per maximal aligned pow2 chunk (or the DQ-38-3(b) uniform granule), the budget re-expressed as chunk count (72 stays the bound on *mints*, not pages — a 256 MiB aligned window mints 1 object), the retype `size_bits` gate admits {12,21,30}, `gmem_map_iomem`'s granule gate admits the leaf levels; `kernel/src/arch/x86_64/svm.rs` + the vmx twin: PS-bit leaf install/walk/unmap/translate at PD and PDPTE levels where both sides align; `kernel/src/vm.rs`: `map_iomem_*` selects leaf level per object granule + alignment, tracker records leaf shape; `kernel/src/platform/iommu_wiring.rs` + `main.rs`: the ROM-BAR (`0x30`) probe joins the arm/read/restore leg (enable bit held clear in the armed write) and authors a window when a device carries one; `shared/src/ddenv.rs`: v2 layout — occupancy semantics per-chunk, version bump, frozen-layout asserts re-pinned; `init/src/loader.rs`: corroborate path writes v2. The 4 KiB path is the non-regression floor — every small-BAR claim mints identically to today's tree. | **H** | — |
| 38.2 | **The TCG `ptgpu` milestone.** `init` gains the `ptgpu` profile (feature `ptgpu` extends the vmm spec's request set — the GPU record `0x2000` + the input records `0x2800`/`0x3000` at base_slots ≥128; `VMM_CLAIM_SPAN` re-declares to cover); `vmm_smoke/src/pt_leg.rs` gains the ptgpu arc (DDENV detect → per-device cfg shadow incl. authored MSI-X + Mem64 BARs + ROM row → mirror at guest GPA → domain mint + `dma_map` + `attach=Ok` → MSI-X bind/program/arm via rows 77/75 → notify → detach → teardown + gen-2 re-claim) — marker family `pt gpu …` / `pt inp …` verbatim per link; `vmm_smoke/src/pt/cfgshadow.rs` gains the ROM-BAR row + the prefetchable-BAR shadow cells; `barmirror` consumes the chunk-granular claim set; `msi.rs` rides the GPU's MSI-X table verbatim through the claim IoMem. Runner `tools/run-r38-2-tcg.sh` cloned from `run-r37-2-tcg.sh`: `-device virtio-gpu-pci,addr=4.0,disable-legacy=on,iommu_platform=on` + `virtio-keyboard-pci,addr=5.0` + `virtio-tablet-pci,addr=6.0` (QEMU 6.2 inventory verified; `-display none` headless); grid `ptgpu` × `intremap`{1,0} + `pt`/`ptvblk` non-regression cells; 3-run determinism; verbatim marker-chain check. QEMU's own emulated devices are mechanism tests only (R-LDD-9) — the leg asserts the machinery chain, never a silicon claim. | **T** (+ the 38.1/38.3 pins) | 38.1 |
| 38.3 | **The contract pins (host).** `kernel/tests` pins `r38_3`: the mint-chunk enumeration (aligned pow2 decomposition of a window — boundary cells: exact-2 MiB, exact-1 GiB, sub-4 KiB tail, mixed-alignment window); the size-bits gate matrix (retype/map accept {12,21,30}, refuse others); leaf-level selection + translate/unmap correctness across levels; DDENV v2 layout asserts (sizes/offsets frozen, occupancy = chunk count); the claim budget re-expressed (72 mints covers a 256 MiB window as 1 chunk); exclusivity/coalesce on large windows; the ROM-BAR authoring verdicts (enabled-bit-held-clear probe, `BarUnsized`/absent cells); `gmem_map_iomem` misalignment refusals; the 4 KiB per-page path's byte-identical non-regression. | **H** | 38.1 |
| 38.4 | **The parked campaign + K run-ready record (doc).** `kernel/logs/r38-hw/NOTES.md`: roadmap 38.3 verbatim as **38-HW-1..N** — RX 7600 Navi 33 full GPU + xHCI passthrough, `amdgpu` in the guest, physical-monitor display, the reset-behaviour policy ("no FLR-less re-provision claims") — every prerequisite re-pointed at the landed mechanisms (the claim arc post-A-38-1, the ptgpu surface, the MSI-X legs), **cross-referenced to `r37-hw` verbatim** (the RX 7600 is that campaign's named subject — never duplicated) and carrying the provisioning flag front and center: the box's single GPU is the owner's boot GPU — a run needs a sacrificial dGPU / USB-attached adapter / the xHCI-only subset; the file records the question, never assumes the answer. `kernel/logs/r38-k/NOTES.md`: the r37-k inventory promoted verbatim + this phase's K legs — **38-K-1** Linux drives `virtio_gpu`/`virtio_input` → Buildroot framebuffer console (the roadmap 38.1 guest half), **38-K-2** the apps-layer run on the `tools/linux-guest` image (roadmap 38.5's boot half), **38-K-3** MSI-X delivery through the GPU's table on real silicon, **38-K-4** the 2 MiB/1 GiB leaf path under a running guest (translation exercised by the guest's own access — the K-only half of 38.1's machinery). | doc | 38.1–38.3 |
| 38.5 | **The doc row — input/display never exported (doc).** The roadmap's 38.4 verbatim: input/display are not exported back over vsock — no native consumer exists (R-LDD-6 is already normative; this lands it as the recorded CRIT-DECAY (c) exception: VeridianOS boots and recovers without a GPU — the serial/`console` service is the native UI surface, the native `virtio_blk_driver` stays the recovery provider per DQ-LDD-3). Lands as a status tail on the owning doc surface — never normative text. | doc | — |
| 38.6 | **`tools/linux-guest/` — the image recipe (doc + build tooling).** DQ-31-8's carry reaches its owner phase: author the recipe — Buildroot defconfig + initramfs assembly + the `vbridge` static binary packaging + the documented expected outputs (`target/linux-guest/{bzImage,initramfs.cpio}`, the `tools/run-qemu-linux-kvm.sh --linux-guest-smoke` shape r37-k names). Host-side build validation is permissible evidence-of-recipe (the image compiles); the boot itself is K — recorded as 38-K-2 run-ready, never claimed. Per DQ-38-5/DQ-LDD-4's disposition; the recipe contains zero in-kernel device models (39.4's removal boundary stays clean). | doc (+ host-side build check) | — |
| 38.7 | **Doc tails + policy + carries sweep (doc + structural H pins).** (i) `IOMMU_STATE.md` Phase-38 tail — the leaf-level machinery + GPU-class claim surface marked TCG-proven on the emulated backend; AMD-Vi rows stay F-15. (ii) `HYPERVISOR_STATE` tail — the NPT leaf levels + zero ABI rows consumed. (iii) `HARDWARE_SUPPORT_POLICY` — the Navi-33 row question resolved per DQ-38-7 (records exactly what exists: the kernel's candidate-discovery policy + the reset rule + no silicon run claimed). (iv) `RING0_ROADMAP` Phase-37 close-out + Phase-38 direction sentence. (v) Carries sweep — every open finding re-dispositioned (the carries table). Pins `r38_7` (structural). | doc + **H** | 38.1–38.6 |
| 38.8 | **Dispositions + hygiene.** (i) any 38.1–38.7 minors absorbed verbatim; (ii) the m-36-2 MSI(0x05) dead-letter re-dispositioned against the GPU's cap set (MSI+MSI-X both present on a GPU-class device — whether the MSI path stays dead-letter or a leg proves it); (iii) Phase-37-close items noted verbatim if still in flight at base; (iv) ledger completeness sweep. Pins `r38_8` (structural). | **H**+doc | 38.1–38.7 |
| 38-rev | **Internal adversarial + fidelity review** (the exit gate — P38-R8): the relaxation's honesty (does a chunk mint cover exactly the declared extent? does a misaligned window degrade chunk-granular never silently coalesce? does the leaf-level walk translate every byte of a large-leaf mapping? does the DDENV v2 occupancy lie to any reader?); the milestone's provenance (the shadow's guest view vs the real cfg read; the mirror's GPA placement vs the device's own BAR program; the detached endpoint's window freed generation-exact); the run-ready records' honesty (the provisioning flag present, never assumed away); the ROM shadow's claim about real bytes. | review | 38.1–38.8 |

**Verification gates every implementation step names** (the standing
set): `cargo check -p veridian-kernel --target x86_64-unknown-none` +
the milestone triple `r02b-i1-logical-topology,pci-program,
iommu-program-confirm` (+ `virtio`/`hypervisor-svm` where the leg
needs it) + `-p veridian-shared -p init -p libveridian -p vmm_smoke
-p vfs_server`; host suite `cd /tmp && RUST_MIN_STACK=16777216 cargo
test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/
Cargo.toml` — entry baseline **2391/0/19** at `7cd9539`; the suite
count never decreases.

## Carries — open deferrals + findings dispositioned

| Deferral / finding | Origin | Disposition |
|---|---|---|
| **The roadmap's Phase-38 hardware leg** (38.3: RX 7600 Navi 33 full GPU + xHCI passthrough, `amdgpu` in the guest, physical-monitor display, the no-FLR-less-re-provision reset policy) | roadmap 38 | **HW-parked run-ready — 38-HW** verbatim at 38.4, cross-referenced to `r37-hw`'s campaign (the RX 7600 is its named subject), with the single-boot-GPU provisioning flag recorded per P38-R6. The phase's TCG milestone is 38.1's mechanism half — recorded, not conflated. (Confirmed at 38.7 — the run-ready record stands verbatim: `kernel/logs/r38-hw/NOTES.md` 38-HW-1..4 landed at 38.4 with the P38-R6 provisioning flag; nothing executed, no leg takes the owner's display.) (Re-dispositioned at 38.8 — terminal: carried — HW-parked verbatim: 38-HW-1..4 stand run-ready, the P38-R6 provisioning flag front and center; r39's table re-carries it.) |
| **The roadmap's Phase-38 guest half** (38.1's "stock Linux `virtio_gpu`/`virtio_input` drive them; a Buildroot framebuffer console appears in the QEMU window"; 38.5's apps layer) | roadmap 38 | **K-parked run-ready — 38-K-1/38-K-2** verbatim at 38.4. DQ-29-1's answer holds (no guest executes under TCG — MissingInvariantTsc); the recipe lands host-side at 38.6, the boot is K. (Confirmed at 38.7 — 38-K-1/38-K-2 stay run-ready verbatim; 38.6 landed the recipe host-side and built the image to completion — evidence-of-recipe only; no guest executed under TCG — MissingInvariantTsc stands, DQ-29-1's answer holds.) (Re-dispositioned at 38.8 — terminal: carried — K-parked verbatim: 38-K-1/38-K-2 stand run-ready; the r39-k record re-promotes the inventory.) |
| A-30-1 row 72 (`SYS_VCPU_SREGS`) | DQ-31-3 | **Parked** — trigger unmet (still no K box); the append point stays reserved. (Confirmed at 38.7 — the trigger stays unmet; row 72 untouched.) (Re-dispositioned at 38.8 — terminal: carried — parked verbatim: the DQ-31-3 trigger stays unmet (no K box); the append point stays reserved.) |
| Rows 67–69 / 78–79 | DQ-37-2(a) / allocation table | **Reserved verbatim** — zero rows consumed this phase; the A-38-1 relaxation appends against row 74's existing contract, never a new row. (Confirmed at 38.7 — held verbatim: 38.1–38.7 consumed zero ABI rows; A-38-1's chunk-mint text appended against row 74 only; DDENV v2 is a data-contract change, not a row.) (Re-dispositioned at 38.8 — terminal: closed for the phase — reserved verbatim held: 38.1–38.8 consumed zero ABI rows.) |
| `s5.1-ir` gate (`IR_TABLE_MAX_SID` widening — IOAPIC-source sid `0xff00 > 2047`) | 27.1/28.4 | **Unchanged** — an R0_6 amendment; the HW campaign decides whether IR space ever exceeds sid space. (Confirmed at 38.7 — unchanged; the ptgpu milestone ran verbatim under the gate: `intremap=0` refused pre-drain `rc=…f9` with zero sever markers, `intremap=1` ran the full arc.) (Re-dispositioned at 38.8 — terminal: carried — unchanged: an R0_6 amendment; the HW campaign decides whether IR space ever exceeds sid space.) |
| **G-19-1 reclaim thread** (dedicated reclaim context; storm evidence) | P19/P20; DQ-35-2(a) | **Carried, unchanged** — the storm evidence cannot exist on this box (TCG MissingInvariantTsc; `-smp` unreachable); K/HW-parked. (Confirmed at 38.7 — carried unchanged; TCG MissingInvariantTsc and `-smp`-unreachable stand verbatim.) (Re-dispositioned at 38.8 — terminal: carried — K/HW-parked verbatim: TCG MissingInvariantTsc + `-smp`-unreachable stand; r39's table re-carries it.) |
| **m-36-2 — the MSI(`0x05`) dead letter** (the authored MSI pair has no publishing leg; e1000-MSI structurally unarmable) | 36-rev corrective | **Re-dispositioned at 38.8** — "re-open only when a device requires the MSI message-write path": a GPU-class device carries MSI *and* MSI-X; the ptgpu leg's MSI-X binds are the authored path; whether plain-MSI stays dead-letter is pinned against the GPU's real cap set this phase. (Confirmed at 38.7 — **still closed verbatim**: the ptgpu exercised set authored MSI-X `0x11` only (`authored=0x0x98:0x0x11`, gpu `+ 5 x capid 9`; `rom=0x0`/`pref=0x10` on all three — no `0x05` cap exists to write the MSI pair into); the MSI-X binds rode the claimed IoMem (gpu `vectors=3` bound+armed `mc=0x80000000`/`readback=0x80028411`; inputs `vectors=2` refused `BandExhausted rc=…ee`) — nothing required the MSI message-write path, so the dead letter stays sealed: "re-open only when a device requires the MSI message-write path". A Navi33 GPU does carry both MSI *and* MSI-X on silicon — the real cap set's reading is the 38-HW leg's verbatim subject, not this doc lane's.) (Re-dispositioned at 38.8 — terminal: closed — the dead letter stays sealed at 38.8: the exercised ptgpu set authored MSI-X `0x11` only — no `0x05` cap exists on the emulated set to write the MSI pair into; re-open only when a device requires the MSI message-write path — a Navi33's real pair is the 38-HW leg's subject.) |
| MSI delivery on real silicon | roadmap 36 exit / 37.5 re-disposition | **Carried verbatim** — the silicon leg joins 37-HW-5 / r37-k **36-K2**; the GPU's MSI-X delivery on silicon is 38-K-3 / 38-HW. (Confirmed at 38.7 — carried verbatim; TCG recorded the arm only — `mc=0x80000000`/`readback=0x80028411` — delivery never observed, the DQ-36-7 floor stands; 38-K-3/38-HW stay run-ready.) (Re-dispositioned at 38.8 — terminal: carried — 38-K-3/38-HW verbatim: the TCG arm recorded, delivery never observed; the DQ-36-7 floor stands.) |
| F-15 — the AMD-Vi backend gap (blocked-DTE `Ok(())`, no event-log drain, no `IntRemapEn`; `amd_vi.rs` targets QEMU-10.x) | prior | **Unchanged** — the ptgpu milestone runs on the emulated **intel-iommu** backend; the AMD-Vi gap stays the parked campaign's verbatim substance. (Confirmed at 38.7 — unchanged; ptgpu ran the emulated **intel-iommu** backend only — DTE/event-log/`IntRemapEn` on silicon stay F-15 verbatim, the 38-HW campaign's substance.) (Re-dispositioned at 38.8 — terminal: carried — unchanged: the emulated intel-iommu backend is the TCG venue, never a silicon answer; 38-HW is the campaign's substance.) |
| **`tools/linux-guest/` absence** (the image recipe) | DQ-31-8 | **Reaches its owner phase** — 38.6 authors the recipe (host-side build check permissible; the boot leg is 38-K-2, never claimed). (**DISCHARGED — landed at 38.6, confirmed at 38.7**: recipe authored AND host-built to completion — commit `aaf66027` (merge `0fad4c5f`); `defconfig` + `linux.fragment` (the R-LDD-3 virtio set verbatim) + `build.sh` pinned buildroot-2026.08 sha256-verified `87aaca41…581c34` + `post-build.sh` + `rootfs-overlay/init` + `src/vsock-probe.c` + `README.md`; produced `target/linux-guest/bzImage` 14 517 248 B sha256 `b04fa054d6e21146bf604ef0bfc9dbadcd43c93247b056fde22f2887bc1bf14c` + `initramfs.cpio` 1 881 600 B sha256 `2241508d39bfc0cae7e0bbc0d22633f7e5f897e37b336845d457ec63c3d4f57f`; linux 7.1.13; 119 package stages, real 12m53.487s. The boot leg stays 38-K-2 — never claimed.) (Re-dispositioned at 38.8 — terminal: landed-in-38.6, closed — the carry is discharged; nothing further owed this phase.) |
| **DQ-LDD-4 — the guest distribution** | ARCH-DECISION-3 open-questions | **Dispositioned at DQ-38-5** — "decide at 38 entry": the recommended answer is Buildroot (the standing default; Alpine adds a package-repo + musl runtime for zero mechanism gain on the golden path). (**Resolved at 38.7** — DQ-38-5 ratified **(a) Buildroot** and 38.6 landed it verbatim, host-built to completion; the "decide at 38 entry" carry is closed.) (Re-dispositioned at 38.8 — terminal: closed — resolved Buildroot (DQ-38-5(a) ratified; the guest-distribution question is settled).) |
| `SYS_VIRTIO_*` OwningRoot check; DQ-27-8; F-13; 28.6 deferrals; F-30-05-3; N9; 31.2/31.3 pins; n-31-6 `STORE_CHUNK` | prior DQs/reviews | **Left open — carried unchanged**; nothing in the ptgpu milestone ratifies them. (Confirmed at 38.7 — left open unchanged; the ptgpu milestone ratified none.) (Re-dispositioned at 38.8 — terminal: carried — left open unchanged: nothing in the phase ratifies them; r39's table re-carries verbatim.) |
| Forced-exit doorbell honesty row; I.3B multi-AP KVM HOLD; 25.12 HW run; 24.7 external review | prior | **Unchanged** — same missing K/HW substrate / user-owned. (Confirmed at 38.7.) (Re-dispositioned at 38.8 — terminal: carried — unchanged: same missing K/HW substrate / user-owned.) |
| F-22-12 (`DmarHwSmoke`); F-22-1 (`SIGHW`); G-19-2b | P22/P19 | **Left open** — roadmap 39/37–41 as before; 39.5's disposition venue. (Confirmed at 38.7 — left open verbatim.) (Re-dispositioned at 38.8 — terminal: carried-to-39.5 — the roadmap's named pair (F-22-12/F-22-1) is 39.5's verbatim subject; G-19-2b rides the same venue.) |
| n-32-1/n-32-2 (IOAPIC eoi/masked-edge; straddling cfg writes; flat-file IOAPIC shape) | 32-rev | **Carried verbatim** — K-settled at first K boot. (Confirmed at 38.7 — carried verbatim; the conventions ride in `r38-k`'s promoted inventory.) (Re-dispositioned at 38.8 — terminal: carried — K-settled at first K boot: the conventions ride in `r38-k`'s promoted inventory; the r39-k chain re-carries.) |
| n-34-2 in-flight-DMA residual (VT-d invalidation does not fence posted writes) | 34-rev | **Unchanged** — documented-unfenceable; the bounded-poll + fault-probe posture stands (the fault-probe half ran end-to-end at 37.2). (Confirmed at 38.7 — unchanged; the posted-write window stays documented-unfenceable.) (Re-dispositioned at 38.8 — terminal: closed — documented-unfenceable accepted verbatim: the bounded-poll + fault-probe posture stands.) |
| n-35-1 (`armed_notify_for_bdf` queue-index signature) | 35-rev / 37.6 | **Landed at 37.6** — `armed_queue_idx` recorded at arm time, `armed_notify_for_bdf` returns the armed index, both deterministic fault-probe legs doorbell it; recorded verbatim at base `7cd9539`. (Confirmed at 38.7 — landed at 37.6 verbatim; nothing stale.) (Re-dispositioned at 38.8 — terminal: landed-in-37.6, closed — nothing stale.) |
| Claim-window/claim-span contract class | P33-R4 / 36.2 | **Held** — the ptgpu profile's span re-declaration is the contract machinery doing its job (36.2's `check_window`/preflight; the grown window's interior slots defended verbatim). (Confirmed at 38.7 — held: the ptgpu profile's `VMM_CLAIM_SPAN` re-declaration `32..160` was the contract machinery doing its job — 36.2's `check_window`/preflight admitted the grown windows verbatim on TCG; the records `0x2000`@136/`0x2800`@144/`0x3000`@152 sit inside the declared span with their interiors defended.) (Re-dispositioned at 38.8 — terminal: closed — held: 36.2's contract machinery did its job across the grown windows verbatim.) |
| Phase-37 in-flight row (37-rev review — 37.6 landed at `7cd9539` before branch time) | base state | **Noted, not gated** — 38.1 machinery is independent of 37-rev's review outcome; the base advances to whatever `hoplite/parion-f1e092d0` carries at branch time (P38-R1). (Re-dispositioned at 38.7 — **Phase 37 closed**: 37.6 landed at `7cd9539`, 37-rev returned **SOUND** and merged `d7f1e9fd`; this lane branched at `e56ed7b`.) (Re-dispositioned at 38.8 — terminal: closed — Phase 37 CLOSED: 37-rev SOUND, merged `d7f1e9fd`.) |
| Navi33 policy surface (`pci/topology.rs` `NAVI33_DEVICE_IDS`/`discover_gpu_candidates`/`GpuConfidence` — machine-specific, must leave the kernel per RING0_SCOPE.md:30) | RING0_SCOPE / RING0_COMPONENT_INVENTORY | **Carried verbatim** — the policy's *documentation* lands at 38.7 (DQ-38-7); the policy's *relocation out of the kernel* is Phase-39/R0.11-territory, never silently folded here. (Re-dispositioned at 38.7 — the documentation landed verbatim per DQ-38-7(a): `HARDWARE_SUPPORT_POLICY`'s Phase-38 section records the `pci/topology.rs` candidate-discovery surface + the reset rule, no silicon run claimed, no tier row added; the relocation stays Phase-39/R0.11 verbatim.) (Re-dispositioned at 38.8 — terminal: carried-to-39.7 — 39.7 is the DQ-38-7 carry's owner phase verbatim (the relocation out of Ring 0 per RING0_SCOPE).) |
| **The `size_bits==12` claim-mint restriction** (A-32-1's row-74 contract + the `cap/space.rs` enforcement sites — the residual 33.3's whole-extent authoring left: the claim-mint granule) | A-32-1 / DQ-38-3 | **DISCHARGED at 38.1 — A-38-1 ratified + landed**: `ddenv::iomem_chunk_size_bits` admits {12,21,30} — one `ClaimSlot::IoMem` per maximal admitted aligned pow2 chunk (a 256 MiB 1 GiB-aligned window mints 128 × 2 MiB caps under `MAX_CLAIM_IOMEM_MINTS`=192, never a `size_bits=28` object); the per-page 4 KiB path is the byte-identical non-regression floor (oracle-pinned `r38_3`); all 253 non-admitted `size_bits` refuse verbatim on the retype + map gates (EXEC-before-granule order; budget = chunk count — the 193rd mint → `ClaimError::Failed` zero side-effects). (Confirmed at 38.7 — the discharge stands verbatim: the restriction is lifted at *mint* exactly as A-38-1 names; the 4 KiB floor never regressed.) (Re-dispositioned at 38.8 — terminal: landed-in-38.1 — DISCHARGED, closed: A-38-1 ratified + landed; the 4 KiB floor never regressed.) |
| **The `vbridge` daemon source** (the second half of DQ-31-8's carry — "authored-but-unexecutable is the DQ-30-3 dead-code shape") | DQ-31-8 / DQ-30-3 | **Carried — confirmed at 38.7** — the recipe half discharged at 38.6 (image host-built to completion); the daemon source still does not exist — `VBRIDGE_ELF` staging is supported in-tree, the absence is recorded verbatim in the recipe's README/post-build/output and never fabricated; authoring it unexercised stays the DQ-30-3 shape, so it rides to the first K-capable phase verbatim (38-K-2's peer). (Re-dispositioned at 38.8 — terminal: carried — first K-capable phase verbatim (38-K-2's peer): the daemon source still absent, `VBRIDGE_ELF` staged never fabricated; the Alpine-vs-Buildroot half closed at DQ-38-5(a).) |
| **The in-init fb+PS/2 shell** (the display-profile fixture — the input/display-adjacent carry) | TRACK-U / 36.7 sweep | **Carried — confirmed at 38.7** — stays the display-profile fixture verbatim (ARCH-DECISION-5's U4 row); the 38.5 record makes its posture explicit: input/display are never exported over the vsock/LDD surface and there is no native consumer — the fixture never becomes a consumer of an exported guest display. (Re-dispositioned at 38.8 — terminal: carried — the display-profile fixture verbatim: never a consumer of an exported guest display (ARCH-DECISION-5's U4 row; the 38.5 record stands).) |
| **38.2b — the ptgpu attach-completion** (the milestone's typed refusal `attach refused Door rc=0xfffffffffffffff8` / `VirtioDevice entry not found` — kernel-side `virtio::handoff::register_device` lanes on `kernel/src/virtio/` + `vmm_smoke/`) | 38.2 flag 1 | **In flight at 38.7** — the parallel lane owns that file set; this doc lane never touched it; the milestone's typed-refusal chain stays the honest record until it lands — `attach=Ok` never claimed by 38.2 or here. (Re-dispositioned at 38.8 — terminal: landed-in-38.2b, closed — `fe000f6e`, merged `150a230c`: `attach=Ok` + `detach=Ok` ×3 on gpu/kbd/tab under ptgpu×ir1; the typed refusals stay verbatim under ir0 + the e1000.) |
| **`MAX_VIRTIO_DEVICES`=4 — the registration table bound** (38.2b flag: the selftest's vblk@03.0 + gpu + kbd + tab occupy 4/4 slots) | 38.2 flag-1 landing report | **Accepted-limitation, recorded at 38.8 — closed**: capacity 4 covers exactly the declared claim-facing set — registration walks the PCI topology and mints one slot per claim-able virtio device, and no declared profile names a fifth; the table grows with the first lane that declares one (the bound is honest at the current device inventory; growth lands where the need lands, never silently re-hit). |
| **kbd/tab `BandExhausted` rc=…ee — the IRQ-band floor** (the inputs' MSI-X binds refused — the gpu's `vectors=3` spent the band) | 38.2 minor / 38.2b verbatim | **Accepted-limitation, recorded at 38.8 — closed**: registration consumes virtio-table slots only — zero IRQ band; the inputs' `vectors=2` binds refusing `BandExhausted` rc=…ee is the typed terminal verbatim — the band is a fixed claim-time resource; the refusal is honest, not a defect. |
| **`serial_interleave_suspect` — the splice residual** (serial-marker interleave inside a line) | 38.2 minor + 38.2b runner | **Accepted-limitation, recorded at 38.8 — closed**: the teardown-order line emits in ONE SYS_PRINT (landed 38.2); other long multi-print markers retain the theoretical risk — the runner's widened suspect pattern + the one-splice retry per DQ-34-6(i) is the documented mitigation (it caught one iter-2 splice — retried, the broken attempt kept verbatim). |
| **e1000 `attach refused Door rc=0xfffffffffffffff8`** (the pt NIC's attach stays refused post-registration) | 38.2/38.2b verbatim | **Accepted verbatim at 38.8 — closed**: the e1000 is not a virtio-managed device — it rides the claim/domain machinery and never enters the virtio handoff table; `VirtioDevice entry not found` rc=…f8 is the honest terminal, not a gap. |
| **`IPC_TIMEOUT_ARMED` COM1 print throttle** (the kernel's armed-wait print floods COM1 under TCG IPC) | TRACK-U disposition 4 / PLAN-PHASE36 carry / `r38-k` NOTES | **Carried-to-39.8 at 38.8** — a debug-output throttle, not a mechanism; gate-or-drop is a functional change outside this lane's structural-only charter; the committed workaround stands (the shell-side RX_POLL self-throttle, U4); the next dispositions sweep owns it. |
| **`is_address_in_usable_ram`'s unchecked `phys+size` add** (a wrapping retype phys panics the debug build before the 'invalid retype window' belt) | 38.3 relayed observation (module doc + sidecar) | **Surfaced-to-38-rev verbatim at 38.8** — relayed as an observation, not a contract violation (release wraps → the belt fires; debug panics first); the review lane reads it as a fidelity note — never fixed silently here (the sweep charter: a real defect is a 38-rev finding, not a fix). |

## Design questions (provisional — flagged for architect disposition)

- **DQ-38-1 What is TCG-executable on roadmap 38.1.** **(a) the
  ptgpu mechanism leg — claim → shadow → mirror → domain → attach →
  MSI-X → detach → re-claim on the emulated GPU + input set —
  recommended**: every link is door-level machinery the pt/ptvblk
  legs already established as TCG-class (no guest instruction
  executes — the Vm/NPT family objects are real, the vcpu never
  runs); the roadmap's "(T if DQ-29-1)" resolves K for the guest
  half only. **(b) K-park the whole of 38.1** — the roadmap's
  literal read under DQ-29-1's answer; rejected: it leaves a new
  device class's claim machinery unexercised where the settled
  precedent says TCG proves it. **(c) TCG on the input devices
  only, GPU claim post-relaxation** — a weaker (a): the input
  BARs are small-BAR class, proving nothing over e1000/vblk;
  kept as the recorded fallback if the relaxation slips.
- **DQ-38-2 A-38-1's scope and ordering.** **(a) land the machinery
  first, then the milestone on the real device shape —
  recommended**: the relaxation is *why* the GPU claim exists —
  virtio-gpu-pci's default `max_hostmem=268435456` (256 MiB =
  65536 pages) is terminally unclaimable today (over the 72-mint
  budget AND the child-CNode's slot capacity — the refusal is
  plan-time `ClaimError::Failed`, not an edge). The milestone then
  exercises the relaxed contract end-to-end; this is the roadmap's
  own pairing (38.2 exists because GPUs need it), merely re-ordered
  — the same convention 36 used (the claim-span contract landed
  before the mint surface grew). **(b) keep roadmap order — TCG leg
  first on a bounded device shape** (`max_hostmem` curated ≤ the
  72-page budget, or input-only): the leg proves the e1000-class
  claim again on new BDFs, and the real GPU claim becomes a re-run
  inside the same phase — two TCG passes for one milestone.
  **(c) ratify A-38-1's text only (named-not-consumed)** — the
  roadmap's exit wants the amendment *ratified*, which (c)
  satisfies in letter, but the GPU stays unclaimable all phase and
  38.1's TCG half reduces to (c)'s input devices — rejected unless
  the machinery's scope proves larger than a single phase.
- **DQ-38-3 The mint granule inside A-38-1.** **(a) maximal aligned
  power-of-two chunks — recommended**: one `IoMem` object per
  maximal aligned pow2 run of the declared extent (a 256 MiB-aligned
  256 MiB BAR mints a single `size_bits=28` cap; an unaligned edge
  degrades to 2 MiB/4 KiB chunks); the record's window semantics
  carry unchanged; cap count stays minimal; the leaf level follows
  the object's granule naturally. **(b) uniform 2 MiB + 4 KiB
  edges** — every large cap is a PD leaf (simpler model invariant)
  but a 1 GiB-aligned window pays 512 caps where one PDPTE-PS leaf
  would do, and forfeits the 1 GiB level entirely. **(c) one cap
  per window** (`size_bits = ceil_log2(len)`) — degenerate where a
  window isn't pow2-aligned end-to-end; (a) subsumes it for the
  aligned case.
- **DQ-38-4 The ROM-BAR posture.** **(a) authored ROM window +
  shadow row — recommended**: extend the `0x10..0x24` probe to
  `0x30` with the enable bit held clear in the armed write (a
  transient ROM-decode never aliases a live window — n-33-3's
  posture); a device carrying a ROM authors a window the claim
  mints and the mirror maps UC — the guest reads real ROM bytes
  (the emulated virtio-gpu carries `rombar=1`, so the path is
  exercised this phase; a guest that needs VBIOS gets the real
  bytes). **(b) curated excision** — the shadow's `declared_len==0`
  `Excised` machinery advertises no ROM; zero new machinery, but
  the guest-visible answer is "no ROM" forever — honest but
  under-delivers the roadmap's "ROM BAR shadow" verbatim.
- **DQ-38-5 `tools/linux-guest/` + DQ-LDD-4.** **(a) author the
  Buildroot recipe this phase — recommended**: the recipe
  (defconfig + initramfs + `vbridge` packaging + documented
  outputs) is build tooling — authoring it is not the DQ-30-3
  authored-but-unexecutable shape since the *recipe* runs
  host-side (the image compiles; the boot is what's K). Discharges
  DQ-31-8's carry at its owner phase and DQ-LDD-4 with Buildroot —
  the standing default; Alpine adds a package-repo + musl runtime
  for zero mechanism gain on the golden path (the "(or Alpine)"
  parenthetical stays recorded). **(b) carry to the first
  K-capable phase** — defers the recipe itself; the phase then
  records only the intent verbatim.
- **DQ-38-6 The RX 7600 provisioning question.** **(a) record the
  leg run-ready with the flag named — recommended**: the box's
  single GPU is the owner's boot GPU — passthrough strands the
  console; the record names the substitutes verbatim (sacrificial
  dGPU / USB-attached GPU / the xHCI-only subset as a partial leg)
  and the box owner decides. **(b) plan the run against the boot
  GPU** — rejected: P38-R6; the roadmap's own reset-behaviour
  policy extends to provisioning honesty — never claim a run the
  box can't survive.
- **DQ-38-7 The "Navi-33 policy row" ambiguity.** The roadmap's
  38.3 names a "HARDWARE_SUPPORT_POLICY Navi-33 policy row" —
  **no such row exists** in the file (the tier matrix + the
  emulated-VT-d promotion tail only); the Navi33 policy surface is
  kernel code (`pci/topology.rs`). **(a) interpret + author —
  recommended**: 38.7's policy tail records what exists verbatim
  (the kernel's candidate-discovery policy + the reset rule "no
  FLR-less re-provision claims") as a Navi-33 status row,
  promote-exactly-what-ran discipline intact (nothing ran → the
  row records the run-ready posture, not a tier claim); the
  policy's kernel-side relocation stays Phase-39 territory.
  **(b) defer the row to the HW leg's run** — the policy file
  gains nothing until silicon evidence exists; the roadmap's own
  "when 37 has run" proviso already parks the silicon half.
- **DQ-38-8 Ordering vs Phase-37 close.** Does anything here gate
  on 37.6/37-rev? The plan's read: **no** — 38.1's machinery is
  independent of Phase-37's remaining doc-level work; the base
  takes whatever `hoplite/parion-f1e092d0` carries at branch time
  and the carries table records the in-flight rows verbatim.
  Flagged for confirmation, not silently assumed.

## Out of scope

Any guest instruction executing (all guest-observation legs
K-parked, run-ready — DQ-29-1's answer; P38-R4); any hardware
execution (the RX 7600 leg, MSI-X on silicon, the physical monitor —
parked run-ready, 38-HW); the boot GPU as a run target (P38-R6);
GPU sharing between guests and native rendering of any kind (the
roadmap's own out-of-scope, verbatim); audio (the roadmap's
deferred-until-a-device clause); a second LDD or per-class split
(R-LDD-8 — a 1.x topic); the `hypervisor-linux-smoke`/`linux-guest-*`/
`guest-control` in-kernel model removal (Phase 39's subject — the
`tools/linux-guest` recipe is build tooling, never an in-kernel
model); Navi33 policy code relocation out of the kernel
(RING0_SCOPE — Phase 39/R0.11 territory); queue-IOVA validation at
the virtio door (P37-R3 — a separate hardening pass); a force-
reclaim door for wedged domains (DQ-37-3(a) posture); rows
67–69/72/78–79; `cargo fmt --all`; `docs/ring0/` normative text
(status tails + the delegated ABI append excepted); ledger rows in
PLAN-PHASE36 (closed) and PLAN-PHASE37 (its own lanes'); a
"GPU driver" or any native datapath for the claimed devices
(R-LDD-1 — claimed/passed, never driven).

## Ledger

| Step | Outcome | Status | Commit |
|---|---|---|---|
| 38-plan | **Plan draft — the LDD-display phase.** Read order executed: `PLAN-PHASE37.md` + `PLAN-PHASE36.md` in full (the format — ruling-table shape P3x-R*, DQ style, ledger, sign-off block, carries-table conventions; the carries rows naming Phase-38 territory — the MSI(0x05) dead-letter "re-open when a device requires it", DQ-31-8's `tools/linux-guest` carry "to the first K-capable phase", DQ-LDD-4 "decide at 38 entry"); the roadmap verbatim via `git show 487ce77:PLAN-ROADMAP-PHASES-28-42.md` (file absent at HEAD by construction) — Phase 38 rows 487–508 (quoted verbatim in Normative inputs: 38.1 emulated leg "K (T if DQ-29-1)"; 38.2 the A-32-1 `size_bits==12` relaxation "as an amendment" (large IoMem windows, 2 MiB NPT leaves, ROM BAR shadow) H+K; 38.3 RX 7600 Navi 33 + xHCI, `amdgpu` in guest, physical monitor, "no FLR-less re-provision claims" HW; 38.4 input/display never exported — CRIT-DECAY (c) doc; 38.5 Buildroot-or-Alpine apps layer + recipe under `tools/linux-guest/` K/HW; exit "38.1 on K; 38.3 on HW when 37 has run; 38.2 amendment ratified"; out-of-scope GPU sharing/native rendering/audio) + Phase 39 rows 510–532 (R0.11 hardening + in-kernel device-model removal — read so 38 never swallows it; the `tools/linux-guest` recipe is build tooling, not a 39.4-removal target); `docs/ring0/IOMMU_STATE.md` in full (gates table — fault-handling TCG-proven post-37.5; AMD-Vi rows stay F-15; the Phase-36/37 tails); `docs/ring0/HARDWARE_SUPPORT_POLICY.md` in full (tier matrix + the 37.5 emulated-VT-d promotion tail — **no literal "Navi-33 policy row" exists** → DQ-38-7 ambiguity flag); `docs/ring0/R0_6_IOMMU_DESIGN.md` §5 (reached per the brief's pointer — §5 is the IR boundary/DQ-4 region, not the IoMem-window text; the `size_bits==12` restriction lives in A-32-1's row-74 contract + the cap/space.rs sites — provenance recorded verbatim); `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` in full (R-LDD-1 no new native drivers; R-LDD-3 stock virtio incl. `virtio-gpu`/`virtio-input` named; R-LDD-6 the not-exported-over-vsock text the roadmap's 38.4 quotes; R-LDD-8 one LDD; R-LDD-9 classes; §3 gains-list "Large `IoMem` windows / 2 MiB NPT leaves for GPU BARs (Phase 38)" verbatim — the charter's own anticipation; DQ-LDD-4 "decide at 38 entry"); `PLAN-PHASE32.md` (A-32-1 verbatim + DQ-32-6 adopt — the "only claimable shape" restrict this phase lifts); `kernel/src/cap/space.rs` (the enforcement sites — `MAX_CLAIM_IOMEM_PAGES`=72 :1076; the per-page mint loop :2844-2880 pushing `ClaimSlot::IoMem{phys,size_bits:12}` with `ClaimError::Failed` on over-budget; the retype gate :1742-1752 "IoMem retype expects size_bits=12"; `gmem_map_iomem` :5864 "iomem map serves 4 KiB pages only" + owner-root + P32-R7 exclusivity); `kernel/src/platform/iommu_wiring.rs` (`EndpointBarProbe`/`bar_extent`/`author_bar_window` :422-720 — the record layer already decodes Mem64 masks and authors whole-extent windows atomic-per-BAR; the restriction is entirely claim/mint/map-side; the ROM offset `0x30` sits outside the `0x10..0x24` probe); `kernel/src/main.rs` :860-945 (the 33.3 arm/read/restore probe — MSE|BME masked during arm, originals restored — the ROM-BAR probe's shape + the enable-bit-held-clear caveat); `kernel/src/arch/x86_64/svm.rs` :560-700 (`map_4k_inner`/`unmap_4k`/`translate`/`map_range_4k` — 4 KiB-leaf walks only; **no PS-bit leaf machinery exists** — genuinely new work); `kernel/src/vm.rs` (`map_iomem_4k` :675 → `map_range_typed` :715 → `backend_map_range` :884; per-mapping tracker `len_pages` re-expresses per-leaf); `shared/src/ddenv.rs` in full (contract-frozen v1 — `DdenvMmio{phys_base,len,cap_slot}` occupancy "one IoMem cap per PAGE … `len/4096` consecutive slots"; `device_window_len` Σ pages + irq + dma + handle; a chunk mint changes occupancy → `DDENV_VERSION` 2 — a data-contract change, never an ABI row); `vmm_smoke/src/pt_leg.rs` + `vmm_smoke/src/pt/` (the phase order ddenv→cfg→iomem→mirror→dma→irq→teardown→msi→choreo; `PtDoor` post-36.4 surface incl. `device_cfg_write_msix_mc` + `interrupt_msi_bind`; `ClaimedWindow` per-page expansion + `MAX_CLAIM_WINDOWS`=72; `cfgshadow` BAR_COUNT=6 + Mem64 + authored MSI/MSI-X — **no ROM-BAR row**; `barmirror` per-page; `msi` model + the m-36-2 MSI dead-letter posture; record-id = `dev<<11` packed — GPU `addr=4.0`→`0x2000`); `init/src/loader.rs` (spec requests — e1000 `0x1000`@40, vblk `0x1800`@120, `VMM_SYNC` 112/113, `VMM_CLAIM_SPAN` `32..127`/`32..111`/`32..33`; the 36.2 check_window/preflight contract the grown span rides); `tools/linux-guest/` (**absent — verified**; the DQ-31-8 carry + the r37-k expected-outputs record stand in for it); `tools/run-r35-pt-tcg.sh` + `tools/run-r37-2-tcg.sh` (runner conventions — TCG `qemu64,+svm,+npt` + q35 + `intel-iommu,intremap={0,1}` grid + pinned BDFs + `--init-features` profile selection + marker-chain checker + timeout-124 designed exit); `kernel/logs/r37-hw/NOTES.md` in full (the campaign — RX 7600 = the box's boot GPU, sacrificial asks xHCI/spare-NVMe never-boot-disk never-RX-7600; 37-HW-1..5 verbatim legs; the emulated-AMD-Vi option note); `kernel/logs/r37-k/NOTES.md` (the promoted K inventory + 37-K1/37-K2; the convention blocks); the carries tables in PLAN-PHASE36/37 (re-points into 38 territory mapped above). QEMU 6.2 device surface verified live: `virtio-gpu-pci` present (`max_hostmem`=256 MiB default = 65536 pages — terminally unclaimable under the 72-mint per-page contract verbatim; `rombar=1`; `vectors=3`; `blob=false`), `virtio-keyboard-pci`/`virtio-tablet-pci`/`virtio-mouse-pci`/`virtio-vga` all present. Milestone recommended (DQ-38-1..8): the TCG ptgpu chain on the emulated GPU + input set at their real default shapes after A-38-1 lands — claim → DDENV → cfg shadow (authored MSI-X, Mem64 + prefetchable BARs, ROM row) → mirror into the guest NPT (large chunks → large leaves) → domain → attach → MSI-X bind/program/arm → detach → re-claim, verbatim markers, 3-run determinism, both intremap postures; the Linux-drives-it half K-parked as 38-K-1; the RX 7600 leg HW-parked run-ready with the provisioning flag. Step count: 8 implementation/verification/doc rows + 38-rev exit gate. | done | `phase38 plan:` |
| 38.1 | **A-38-1 machinery — the amendment's mechanism half.** Chunk-granular claim mint in `cap/space.rs`: one `ClaimSlot::IoMem` per maximal admitted aligned chunk (`ddenv::iomem_chunk_size_bits`, `size_bits` in {12,21,30} — 4 KiB/2 MiB/1 GiB only, so a 256 MiB aligned window mints 128 caps, never a `size_bits=28` object; a page-aligned window mints per-page byte-identical — P38-R3 floor pinned); `MAX_CLAIM_IOMEM_MINTS`=192 replaces `MAX_CLAIM_IOMEM_PAGES`=72 as the plan bound (mint count, one binding per cap — `MAX_DEVICE_BINDINGS` 128->256); retype gate admits the shared set; `gmem_map_iomem` maps whole objects at their granule with owner-root/P32-R7/WRITE gates unchanged. PS-bit leaf machinery in svm.rs + the vmx.rs twin (EPT compile-verified, SVM is the TCG backend): PD PS 2 MiB / PDPTE PS 1 GiB install-walk-translate-unmap where both gpa and phys align, typed `InvalidGpa` refusal, 4 KiB floor untouched; `GmemMapping.granule_bits` records leaf shape, unmap splits in leaf units. DDENV v2: `DDENV_VERSION`=2, occupancy = one cap slot per chunk (`DdenvMmio.chunk_count`, `device_window_len` sums chunks, v1 readers refuse via version compare, zero ABI rows). ROM-BAR `0x30` probe in iommu_wiring + main.rs: enable bit held CLEAR in the armed write, originals restored verbatim, window authored at `ROM_BAR_INDEX`=6 (`BarAbsent`/`BarUnsized`/`BarUnaligned` typed; the shared record shape extended additively for 38.2's shadow row — `cfgshadow.rs` untouched). A-38-1 appended to `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` against row 74 (A-32-1's block verbatim). Pins r38_1 x25 registered. Stale pins re-sung honestly (r24_3/r24_6a binding bound, r26_5 refusal shapes, r28_2 DDENV version, r32_2/r33_2 verdict lists, r33_3/r33_6 bound pins). Flags: `vmm_smoke` `MAX_CLAIM_WINDOWS`=72 under-covers the 192 bound and `pt_leg.rs` still expands per-page — 38.2's surface to reconcile. | done | `phase38 38.1:` |
| 38.2 | **The TCG `ptgpu` milestone — executed.** `init` gains `ptgpu = ["pt"]`: the vmm spec requests the GPU record `0x2000`@136, keyboard `0x2800`@144, tablet `0x3000`@152 (EXCLUSIVE, above the e1000 window 40..110 + the pt bands); `VMM_CLAIM_SPAN` re-declared `32..160` under the feature (36.2 contract — span covers every declared request, preflight refusals typed). `vmm_smoke` DDENV v2 consumption (38.1 flag 2 binding): `ClaimedWindow` is the DECLARED window record (phys+len+cap_slot=first chunk+`chunk_count`), consumers walk chunks via `for_each_chunk`; `MAX_CLAIM_WINDOWS`=`INVENTORY_MAX_MMIO`=4 — it bounds window RECORDS, not mints (the 192-mint budget lives in the kernel's claim plan; sizing it 192 would name the wrong invariant). `cfgshadow.rs` gains the ROM row at index 6 + prefetchable bit-3 cells (`rom_dword`/`prefetch_mask`; QEMU virtio reports `rom=0x0`/`pref=0x10` on BAR4, e1000 `rom=0xfff80000`/`pref=0x0` — the cell exercised both ways) + the Mem64-hi-dword skip (a phantom 'BAR5' otherwise). `barmirror` consumes the chunk-granular claim set at guest GPA (gpu bar1 leaves=1, bar4 leaves=4). `msi.rs` rides the devices' MSI-X tables through the claimed IoMem — gpu vectors=3 bound+programmed+`arm mc=0x80000000` verbatim (DQ-36-7 floor: delivery never claimed), inputs vectors=2 with binds refused `BandExhausted` (IRQ band spent). `teardown::plan_into(input,&mut TearPlan)` — the ~6.2 KiB plan never stages a frame (by-value return overflowed the 16 KiB domain stack; PageSets borrowed, frame now 0x1000). `book` leaf notes hoist once after the mirror loop (`installed_leaves` is cumulative). The teardown order line emits in ONE SYS_PRINT (serial interleave split the marker mid-line on a ptvblk×ir0 run — fixed; other long multi-print markers retain the theoretical risk). The `RECLAIMED` signal packs each device's gen-2 generation at bits {8,16,24,32} (env page still carries gen-1). vmm_smoke builds `opt-level "z"` package-scoped — the arc grew the ELF to 63 pages vs the 58-slot staging span; 48 pages → demand 53. Runner `tools/run-r38-2-tcg.sh`: virtio-gpu-pci@4.0 + virtio-keyboard@5.0 + virtio-tablet@6.0, `-display none`, ptgpu×{ir1,ir0} + pt/ptvblk non-regression. **FLAG: `attach=Ok` is unreachable on this topology** — the virtio handoff table registers only the selftest's vblk@00:03.0, so every ptgpu attach resolves the typed `VirtioDevice entry not found` rc=…f8 under both postures; kernel-side registration is outside this lane's file ownership, and the runner pins the refusal verbatim. Verdicts: ptgpu×ir1 marker chain verbatim ×3 (deterministic), ptgpu×ir0 pre-drain refusal + zero sever, pt/ptvblk cells unchanged. Pins r38_2 ×7. Mechanism tests only per P38-R4 — no silicon claim, no guest executing (MissingInvariantTsc; 38-K-1 stays). Sidecar `kernel/logs/solo-integration/r38-2-ptgpu.cmd.txt`; cell logs `kernel/logs/r38-2/`. | done | `phase38 38.2:` |
| 38.4 | **The parked campaign + K run-ready record.** `kernel/logs/r38-hw/NOTES.md` (new): roadmap 38.3 verbatim as **38-HW-1..4** — 38-HW-1 the GPU provisioning delta (the P38-R6 flag front and center: the campaign box's single RX 7600 is the owner's boot GPU — a run needs a sacrificial dGPU / USB-attached adapter / the xHCI-only subset; the question recorded, never assumed; no leg takes the owner's display); 38-HW-2 the post-A-38-1 claim arc's silicon twin (chunk mint {12,21,30} — the 256 MiB `max_hostmem` window mints 128 × 2 MiB caps under `MAX_CLAIM_IOMEM_MINTS`=192; DDENV v2 occupancy; the `0x30` ROM probe with decode-enable held CLEAR; PS-bit leaves where gpa AND phys leaf-align, `InvalidGpa` typed otherwise; the 38.2 `pt gpu …`/`pt inp …` marker family named as the TCG mechanism the silicon leg re-proves — in flight at branch time, never fabricated); 38-HW-3 `amdgpu` in the guest + physical-monitor display + the xHCI companion half (BLK-CONF out of scope — no sacrificial block device); 38-HW-4 the reset proviso verbatim (no FLR-less re-provision claims — `Failed`-needs-hardware-reset is the honest terminal) + the DQ-38-7(a) policy-row record (no literal Navi-33 row exists; `pci/topology.rs` candidate-discovery + the reset rule). Cross-references `kernel/logs/r37-hw/NOTES.md` verbatim — the RX 7600 is that campaign's named subject; 37-HW-1..5 never duplicated. `kernel/logs/r38-k/NOTES.md` (new): the r37-k inventory promoted verbatim — K-1..K-5, §9.5, F-22-9, 31-K1..6, 32-K1..5, 33-K1..3, 34-K1, 35-K1, 36-K1..4, K-36-1/2, 37-K1/2 — every leg gains a `38.4 delta`/`38.4 promotion delta` (substantive only where Phase-38 landings touch context: leaf-granular unmap, `granule_bits` coalesce, `InvalidGpa` result-gated refusals, DDENV v2 occupancy, chunk-minted claim sets, the ptgpu device set, R-LDD-6's never-export rule, zero ABI rows) + this phase's legs **38-K-1** (`virtio_gpu`/`virtio_input` → Buildroot framebuffer console — the roadmap 38.1 guest half), **38-K-2** (the apps-layer run on `tools/linux-guest` — 38.5's boot half; 38.6 authors the recipe), **38-K-3** (MSI-X delivery through the GPU's table — 36-K2's sibling subject; the TCG arm recorded, delivery never observed), **38-K-4** (the 2 MiB/1 GiB PS-leaf path under a running guest). Every leg RUN-READY, never a claimed result. Zero `kernel/src`, zero `docs/ring0/` — doc lane by rule (P38-R7). | done | `phase38 38.4:` |
| 38.6 | **`tools/linux-guest/` — the image recipe landed + host-built.** DQ-38-5(a) ratified / DQ-LDD-4 resolved (Buildroot over Alpine): `tools/linux-guest/` authored — `defconfig` (x86_64, BR2 uClibc static toolchain, busybox initramfs, kernel latest=x86_64 defconfig + `linux.fragment`, cpio rootfs, board overlay + `post-build.sh`), `linux.fragment` naming the R-LDD-3 set verbatim — VIRTIO_PCI(+LEGACY)/VIRTIO_BLK/VIRTIO_NET/VIRTIO_CONSOLE+HVC_DRIVER+HVC_IRQ (the 0x1043 leg's hvc0 half), VSOCKETS+VIRTIO_VSOCKETS(_COMMON) (0x1053), DRM_VIRTIO_GPU+DRM_FBDEV_EMULATION, VIRTIO_INPUT+INPUT_EVDEV, E1000E (the K-runner pt-delta NIC), BLK_DEV_INITRD, DEVTMPFS(+MOUNT), SERIAL_8250(+CONSOLE), built-in fallback cmdline `console=tty0 console=ttyS0 console=hvc0` — `build.sh` pins **buildroot-2026.08** (released 2026-09-04, ≥7 days old) sha256-verified `87aaca41…581c34` and publishes the expected-outputs record verbatim (kernel resolves **linux 7.1.13**), `rootfs-overlay/init`, `src/vsock-probe.c` (the named 31-K2 probe shape — peer-cid 2/peer-port 1024, `--expect-connect`/`--expect-reply`, `[VSOCK-PROBE]` markers), `README.md` (what it produces, prereqs, the K boundary verbatim, the adoption-bridge note per ARCH-DECISION-3). **vbridge absent** — no guest crate/binary exists in tree (contract consts only); `VBRIDGE_ELF` staging supported, absence recorded in README/post-build/output, never fabricated. Host-side build ran to COMPLETION (not a configured-only checkpoint): `tools/linux-guest/build.sh --jobs 8` → real 12m53.487s, 119 package stages — produced `target/linux-guest/bzImage` (14 517 248 B, HdrS, protocol 0x020f, code32_start 0x100000, sha256 b04fa054…) + `target/linux-guest/initramfs.cpio` (1 881 600 B, newc 070701, TRAILER!!!, /init + busybox + usr/bin/vsock-probe; sha256 2241508d…) — validated with the runner's own payload checks. Two host-env root causes hit + fixed inside the recipe verbatim (recorded in the sidecar): the session's `BASH_ENV` env-file makes comment-only `bash -c` recipe lines exit 1 (`unset BASH_ENV` in build.sh), and gcc 15.3.0's tarball timestamp skew demands `MAINTAINER=touch` (libcody config.h.in 357µs older than configure.ac). Zero in-kernel device models; guest boot stays 38-K-2, parked run-ready — never claimed (Intel box, no nrip_save/invtsc, DQ-29-1). Sidecar `kernel/logs/solo-integration/r38-6-linuxguest.cmd.txt`. Pins r38_6 x8 registered. | done | `phase38 38.6:` |

| 38.3 | **Host contract pins — additive `r38_3` (zero kernel/TCG edits).** The A-38-1 contract surfaces pinned host-side across the ratified cells: **(i)** `iomem_chunk_size_bits` greatest-admitted-member table (256 MiB@1 GiB-aligned → 21 since `remaining < 1 GiB`; 256 MiB-aligned phys with 2 GiB behind → 21, never 28; exhaustive grid ⊆ {12,21,30}) + claim mints byte-identical to an in-test oracle re-driving the shared enumerator + mid-window boundary re-pick [(21),(30)]; **(ii)** all 253 non-admitted `size_bits` refused verbatim `"IoMem retype expects size_bits in {12,21,30}"` + count≠1 verbatim + the 3 admitted mints; map-side all-256 sweep `"iomem map serves leaf granules {12,21,30} only"` + EXEC-before-granule order + perms gates; **budget = chunk count**: 256 MiB@2 MiB = 128 chunks → bindings delta 130, 192-chunk claim at-bound Ok, 193rd → `ClaimError::Failed` with zero minted/zero bindings, `Failed.as_return_code()==SYS_ERR_DEVICE_FAILED`, 192/193-PAGE floor identical; **(iii)** leaf round-trips install→linear-translate→interior-gpa leaf-atomic-unmap at all three levels, mixed-granule neighbors never fuse, impossible addresses → `InvalidGpa`/`InvalidMapping` typed, svm/vmx PS-write+translate+unmap arms + vm.rs granule dispatch source-pinned verbatim; **(iv)** DDENV v2 frozen via `offset_of!` on every field (24 B `DdenvMmio`, `chunk_count`@18), `chunk_count` occupancy drives `cap_slot` advance {40,41,169,171} + irq@173/dma@174/handle@175, v1 block fails the version handshake typed, `granule_bits` recorded per mapping, aggregate>u16 saturates never wraps; **(v)** `ROM_BAR_INDEX`=6/`0x30`/arm `0xFFFF_FFFE` positional source pins (mask→arm→read→rom-restore→bar-restore→command-restore), truth-table {BarAbsent,BarUnsized,BarUnaligned,BarWindow}+conflict/bound/idempotent cells, unreachable arms (BarRangeOverflow/BarIo/BarReserved from a u32 dword) source-pinned + named; **(vi)** per-window floor independence + 1/2-page mints byte-identical + scoped re-runs r38_1 25/0, r24_6 26/0, claim 141/0, r33 81/0, iomem 23/0 — zero regressions; **(vii)** 7 dispositions named in the module doc + sidecar (svm/vmx host-gated → source+tracker cover; v1 gate ring-3 → source+predicate; retype belt AddressOverflow unreachable via caps — `is_address_in_usable_ram` `phys+size` runs first and panics a wrap in debug builds, relayed as an observation not a contract violation; cap-space granule/overflow arms → object-level twins + source; u16 per-window clamp needs ~64 TiB → aggregate-saturation behavioral pin + source; `MAX_CLAIM_IOMEM_MINTS` private → at/over-bound behavioral). Gates: `cargo check -p veridian-kernel --target x86_64-unknown-none` clean; host suite **2492 passed / 0 failed** (2470 floor + 22 pins). Stale plan text noted: the row's "72 mints covers 256 MiB as 1 chunk" predates landing — pinned truth is 192 mints / 128 chunks. Sidecar `kernel/logs/solo-integration/r38-3-pins.cmd.txt`. Pins r38_3 x22 registered. | done | `phase38 38.3:` |
| 38.5 | **The CRIT-DECAY (c) exception record — landed, doc lane (zero kernel/src).** `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md`: the roadmap's 38.4 doc row landed verbatim as a *bookkeeping status tail under R-LDD-6* — the owning normative surface ("Display and input are consumed *inside* the guest and are not exported back over vsock"), convention per the R-LDD-5 Phase-32 / R-LDD-6 Phase-33 tails; status text, never normative. The record verbatim: input and display are **never exported back over the vsock/LDD surface** — the guest never sees keystrokes or pixels it did not produce; there is no native consumer for an exported display (the shell is serial — **COM1 stays the native UI surface verbatim**, an export door would publish into void); the class is CRIT-DECAY **(c)** — *required for boot or recovery without Linux present*: (c) forces the native `virtio_blk_driver` (recovery needs block I/O), but the boot/recovery UI without Linux is serial — VeridianOS boots and recovers without a GPU, so display/input never becomes (c)-required and the function never migrates back; the security argument: per R-LDD-4 a compromised guest reaches only its own RAM/`DmaDomain`/vsock peer/published services — an exported display or keystroke channel would hand it the host's UI surface, a reach the LDD trust boundary never grants; R-LDD-1 adjacency — the GPU/input endpoints are claimed and passed through, never driven natively and never *consumed* natively; the TCG `virtio-gpu-pci`/`virtio-keyboard-pci`/`virtio-tablet-pci` legs (38.2) exercise the claim → cfg-shadow → BAR-mirror → DMA-domain machinery on a second device class — **not to be served** (no export door added or planned). Gates: `cargo check -p veridian-kernel --target x86_64-unknown-none` clean (untouched — verify); host suite 2499/0/19 +19 doctests held (doc-only — r38_7's pins land with the 38.7 commit). Sidecar `kernel/logs/solo-integration/r38-57-doctails.cmd.txt`. | done | `phase38 38.5:` |
| 38.7 | **Doc tails + policy + carries sweep — landed, doc lane + structural pins (zero kernel/src, zero vmm_smoke).** `docs/ring0/IOMMU_STATE.md`: the Phase-38 tail — a "what 38 added" table classing every line honestly (**H** host-pin `r38_1`/`r38_3`; **T** TCG emulated `intel-iommu`; K/HW run-ready never claimed): chunk-granular claim {12,21,30}+`MAX_CLAIM_IOMEM_MINTS=192`, PS leaves (svm landed / vmx compile-only), the `0x30` ROM probe (arm `0xFFFF_FFFE`, enable CLEAR), the ptgpu surface — and the milestone's truth verbatim (`attach refused Door rc=0xfffffffffffffff8` `VirtioDevice entry not found` on all three devices under both postures — the **38.2b lane in flight** owns the kernel-side registration; `intremap=0` pre-drain `rc=…f9` zero sever; gpu `vectors=3` bound+armed `mc=0x80000000`/`readback=0x80028411`, inputs `vectors=2` `BandExhausted rc=…ee`; `rom=0x0`; teardown `steps=13`; gen-2 live); the gates table's exercised cells annotated on rows 1/3/6/7 — **no disposition flipped** (`attach=Ok` never reached). `docs/ring0/HYPERVISOR_STATE.md`: the Phase-38 status note — the PS-bit leaf machinery (`arch/x86_64/svm.rs` `NPT_PS`/`map_ps_leaf` landed, `vmx.rs` compile-verified twin, `vm.rs::map_iomem` the door + `backend_map_range` granule dispatch), zero ABI rows (A-38-1 appended text to row 74; DDENV v2 a data contract), exercised T (`leaves=4` on gpu bar4), `r38-k`/`r38-hw` cross-referenced. `docs/ring0/HARDWARE_SUPPORT_POLICY.md`: the **DQ-38-7(a) record** — no literal Navi-33 policy row exists; the real surface is `kernel/src/pci/topology.rs` candidate-discovery (`NAVI33_DEVICE_IDS` ×8, `discover_gpu_candidates`, `GpuConfidence` ×4, `MAX_GPU_CANDIDATES=16`) + the reset rule (no FLR-less re-provision claims — `Failed`-needs-hardware-reset the honest terminal) — recorded verbatim, no silicon run, no tier row; the policy's relocation out of the kernel is Phase-39/RING0_SCOPE territory. `docs/ring0/RING0_ROADMAP.md`: Phase-37 close-out (**CLOSED** — 37-rev SOUND, merge `d7f1e9fd`) + the Phase-38 in-flight direction + the Phase-39 relocation note. **Carries sweep** — all 20 plan rows re-dispositioned at 38.7 + 4 newly-named rows: `tools/linux-guest` **DISCHARGED** at 38.6 (commit `aaf66027`; bzImage sha256 `b04fa054…`; initramfs `2241508d…`); DQ-LDD-4 **resolved** (Buildroot, DQ-38-5(a)); the MSI(`0x05`) dead letter **still closed** — the exercised set authored MSI-X `0x11` only, nothing required the MSI message-write path; `size_bits==12` **DISCHARGED** by A-38-1; `vbridge` source carried (absence staged, never fabricated); the fb+PS/2 fixture carried (38.5's record makes it never-a-consumer); 38.2b recorded **in flight**; Phase 37 **closed**. Pins `r38_7` ×3 (structural `read_anchor` — the 38.5 record under R-LDD-6 verbatim, the four tails' needles + honest classes, the sweep's every-row-38.7 marks + named dispositions + ledger placement). Gates: `cargo check -p veridian-kernel --target x86_64-unknown-none` clean (untouched — verify); host suite **≥2499, 0 failures** (2499 floor + 3 r38_7 = 2502). Sidecar `kernel/logs/solo-integration/r38-57-doctails.cmd.txt`. | done | `phase38 38.7:` |
| 38.2b | **Milestone completion — the attach/detach leg lands (38.2 flag-1 disposition).** Refusal owned by `cap/space.rs::dma_domain_attach_device`: the claim mints a tagged-inert `VirtioDevice` handle and `with_entry` finds no ACTIVE entry for 00:04.0/05.0/06.0 — `VIRTIO_DEVICES` (capacity 4) held only the selftest vblk@03.0 → typed `VirtioDevice entry not found` rc=…f8. New `virtio::boot_selftest::register_claim_facing_virtio` (called post-`run_boot_test`, `pci-program`+`iommu-program` gated): walks the PCI topology, and per claim-able virtio device (vendor 0x1af4 / did 0x1000..=0x107f, non-block, device-tree present, not already registered) runs the vblk S6 recipe minus the attach/domain/range legs — ECFG cmd-write → `VirtioPciDevice` caps → `common_cfg` BAR phys/len from the record's own mmio window → `map_mmio_region` → fresh LOCAL `DeviceBroker` provision + `deliver_mmio` + `receive_mmio` + real `dma_authority` → `handoff::register_device` → `release_provisioned`. Local broker keeps `PHASE2_BROKER.issued_dma` false → `may_be_assigned`/`issue_dma_attachment` still pass via the claim bridge; silent + fail-closed so all init profiles share one image. `dev_teardown_leg` emits `pt {tag} detach=Ok` when the plan carries a Detach step (set iff attach committed). TCG verdicts verbatim: ptgpu×ir1 `attach=Ok` + `detach=Ok` on gpu/kbd/tab ×3 (IRTE+context program did=2/3/4, `[P35-QUIESCE] did={2,3,4} cleared=1`, IRTE/context clear per device, teardown steps 13→14, `gen2 live gen=7/8/9` unregressed); ptgpu×ir0 typed pre-drain refusal intact — now `attach_gate_program_irte`'s `UnsupportedBackend` rc=…f9, never the old …f8. Non-regressions: pt/ptvblk pinned chains byte-identical ×3 (one unpinned `r30-2 window frames=946→952` watermark shift from the larger kernel image — named); e1000 stays unregistered → `attach refused Door rc=…f8` verbatim; kbd/tab binds still `BandExhausted` rc=…ee — registration consumes table slots only, zero IRQ band. Honest bound (v) did NOT fire. Runner: ptgpu marker set + per-device a_ok/a_no/d_ok posture, `want_quiesce=3` under ptgpu+ir1, widened `serial_interleave_suspect` (caught one iter-2 splice — retried per DQ-34-6(i)). Gate: host suite 2477/0 fail; cargo checks clean; grid 18/18 `present_in_order`. Flag: `MAX_VIRTIO_DEVICES`=4 now 4/4 occupied — a fourth device needs the table grown. Sidecar `kernel/logs/solo-integration/r38-2b-attach.cmd.txt`; cell logs `kernel/logs/r38-2b/`. | done | `phase38 38.2b:` — `fe000f6e`, merged `150a230c` |
| 38.8 | **Dispositions + hygiene — the closing sweep before 38-rev.** Every open flag/minor from 38.1–38.7 + 38.2b dispositioned verbatim (each named item its own line; all 24 carries-table rows re-marked `(Re-dispositioned at 38.8 — terminal: …)` + 6 rows appended for the named bounds/notes → 30): **(1)** 38.1's `MAX_CLAIM_WINDOWS`=72/per-page-expansion flag → **landed-in-38.2** (`ClaimedWindow` = the declared-window record + `for_each_chunk`; `INVENTORY_MAX_MMIO`=4 bounds window records, not mints). **(2)** 38.2's `attach=Ok`-unreachable flag → **landed-in-38.2b** (`fe000f6e`, merged `150a230c` — `attach=Ok` + `detach=Ok` ×3 under ptgpu×ir1). **(3)** `MAX_VIRTIO_DEVICES`=4 now 4/4 → **accepted-limitation** (capacity covers exactly the declared claim-facing set — selftest vblk + gpu + kbd + tab; no declared profile names a fifth; the table grows with the first lane that needs it). **(4)** kbd/tab `BandExhausted` rc=…ee floor → **accepted-limitation** (registration consumes table slots only — zero IRQ band; the typed refusal is the honest terminal). **(5)** `serial_interleave_suspect` widened pattern → **accepted-limitation** (the teardown-order line emits in ONE SYS_PRINT; the runner's widened pattern + splice retry per DQ-34-6(i) documented — caught one iter-2 splice, retried verbatim). **(6)** e1000 `attach refused` rc=…f8 → **accepted verbatim** (it is not a virtio-managed device — never enters the handoff table; the typed refusal is the honest terminal). **(7)** `vbridge` absent → **carried to the first K-capable phase** (the residual named: the daemon source still does not exist — `VBRIDGE_ELF` staged, absence recorded verbatim in README/post-build/output, never fabricated; the Alpine-vs-Buildroot half closed at DQ-38-5(a)). **(8)** m-36-2 MSI(`0x05`) dead letter → **still sealed** (the exercised ptgpu set authored MSI-X `0x11` only — no `0x05` cap exists on the emulated set to write the pair into; re-open only when a device requires the MSI message-write path; a Navi33's real pair is 38-HW's subject). **(9)** `IPC_TIMEOUT_ARMED` COM1 print throttle → **carried-to-39.8** (a debug-output print, not a mechanism — gate-or-drop is a functional change outside this lane's structural charter; the U4 RX_POLL self-throttle workaround stands). **(10)** `is_address_in_usable_ram`'s unchecked `phys+size` add → **surfaced-to-38-rev verbatim** (a wrapping retype phys panics the debug build before the 'invalid retype window' belt — observation, not a contract violation). **(11)** the `r30-2 window frames=946→952` watermark shift → **named unpinned** (the larger kernel image; never a pinned invariant). **(12)** the stale plan text "72 mints covers 256 MiB as 1 chunk" → **recorded verbatim** (pinned truth: 192 mints / 128 chunks; plan text is historical, never retro-rewritten). **(13)** Phase-37-close items → **closed** (37-rev SOUND, merged `d7f1e9fd` — nothing in flight). **(14)** 38.2b's in-flight carry → **landed-in-38.2b, closed**. **Hygiene:** the stray `||||||| 9300ee3` ledger line removed — a diff3-conflict base-label fragment introduced by merge `150a230c` (`9300ee32` the 38.2 merge), never a row; the 38.2b row's dangling 5th cell `origin/p38/2b-attach` folded into the Commit cell (`fe000f6e`, merged `150a230c`); zero TODO/FIXME/XXX introduced by any 38 lane (all 10 lane commits' added lines grep clean — the only `mktemp` hits are the runner's /tmp staging convention); `kernel/docs/hardening/logs/{exit1-repro,gate-runs}.log` kept named (phase6(g1) evidence at `a4564b4a` — outside 38 scope); working tree clean, `target/` gitignored (38.6's `target/linux-guest/` outputs properly excluded). **Ledger completeness sweep:** every 38 row Status=done + commit recorded; append order preserved; 38-rev pending — the exit gate, verbatim. Pins `r38_8` ×3 registered (structural only — the dispositions' verbatim needles; every carries row's 38.8 terminal mark + the 30-row count; the ledger's done+commit sweep incl. the stray-marker absence + this row at END). r38_7's row-count pin refreshed `assert_eq!(rows, 24)` → `rows >= 24` (the sweep's appends — the 37.6 stale-pin-refresh convention). Gates: both `cargo check` legs clean; host suite **≥2515, 0 failures**. Sidecar `kernel/logs/solo-integration/r38-8-dispositions.cmd.txt`. | done | `phase38 38.8:` |
| 38-rev | **Internal adversarial + fidelity review — the close gate, SOUND (0c/0M/2m/2n).** All nine axes named: **(1)** chunk enumeration honest — one shared `window_chunk_count`/`iomem_chunk_size_bits` serves the mint loop, DDENV corroborate, and the vmm mirror (occupancy cannot diverge from mints; holes unmintable — the cursor is unconditional inside the window; the {30,21,12} table holds, 28 never admitted, the 192-CHUNK budget refuses `Failed` never truncates); **(2)** DDENV v2 honest (version-equality v1 refusal typed, `chunk_count` drives `cap_slot` advance, records-vs-mints holds: `MAX_CLAIM_WINDOWS`=`INVENTORY_MAX_MMIO`=4 bounds records not mints) minus m-38-2; **(3)** ROM `0x30` sound — `0xFFFF_FFFE` keeps decode-enable CLEAR for the whole arm window, restore precedes COMMAND (MSE|BME masked throughout — no enabled-state window exists), e1000 `0xfff80000`-sized vs virtio `0x0`-absent both covered; **(4)** MSI-X bounded — `0xC000_0000` = Enable+FunctionMask only (caller-side out-of-mask refusal + RMW preserves cap id/next/table-size), `vectors=3` read back from the real table-size (`readback=0x80028411`), `BandExhausted` rc=…ee is the authored-IRTE tail genuinely exhausted (256-entry table − max_sid 251 → capacity 4: e1000@255 + gpu@254/253/252 — vector band and registry had room, verified); **(5)** attach completion honest — ACTIVE entries are handle-reachable only through a claim-minted `VirtioDevice` cap keyed to the record's own BDF (unclaimed → tagged-inert `CLAIM_HANDLE_TAG` → typed refusal; per-BDF idempotent; inventory-bounded `deliver_mmio`), and the fresh-LOCAL-broker-per-device keeps `PHASE2_BROKER.issued_dma` false; **(6)** re-claim gens packed exactly as claimed (`gen2<<8` + `g<<(16+8*rpos)` → bits {8,16,24,32}; `gen2 live gen=7/8/9` reproduced; gen-1 caps die at anchor revoke); **(7)** NPT/EPT machinery sound — mis-sized leaf unconstructable (leaf granule = object `size_bits`; both-ends align + refuse-on-live-slot + leaf-atomic unmap + PS-aware translate + granule-aware coalesce) — but TCG installed **zero PS leaves** (no `NPT map leaf` line exists; `leaves=4` = 4×4 KiB), see m-38-1; **(8)** suite 2515→2530 verified (+15 = r38_8×3 + `ai g-corr`×12 via `8c0ed114`); 3 dispositions spot-checked honest (`vbridge` absence staged-verbatim, MSI(`0x05`) letter sealed — no `0x05` cap on the set, `IPC_TIMEOUT_ARMED` carried-39.8); **(9)** every ptgpu-ir1 line re-verified verbatim (report's appendix quotes the greps). **Minors:** **m-38-1** `docs/ring0/HYPERVISOR_STATE.md`:445-448 attaches the host-pinned "128 × 2 MiB chunks" arithmetic to the TCG-exercise sentence — the gpu ddenv line (:518) names `mmio=5` = 5×4 KiB chunks and `leaves=4` (:627) is 4×4 KiB installs; `IOMMU_STATE.md`:393's PS-row T-cell is literally true but adjacently misleading; prose-only disposition on a later doc touch. **m-38-2** DDENV corroborate keys `dma_authority_slot` on `has_dma_scope` (`ddenv.rs`:351-355, `inventory.rs`:267-271) while the claim mints it on `dma_scope && dma_covered` (`space.rs`:2909) — an uncovered-but-dma-scoped PCI record reports a one-slot occupancy swap (dma slot names the handle's slot; handle_slot names an empty slot); fail-closed downstream (`ddenv-window-incomplete` :984), unreachable on TCG, pre-existing v1 shape; corrective row belongs to a future lane. **Notes:** n-38-1 stale `MAX_CLAIM_IOMEM_PAGES` comment `r33_3.rs`:336; n-38-2 `is_address_in_usable_ram` `phys+size` — unreachable on x86_64, agrees with 38.8's own surfacing. Host suite **2530/0/19 +19 doctests** at review open → **2538/0/19 +19** at gate (+8 `r38_rev` pins). Pins `r38_rev` ×8 registered (`lib.rs` :7687 — the single-enumerator/DDENV-v2/ROM-order/MSI-X-two-bit/fresh-broker/gen-packing/PS-gates/ledger-END cells); `r38_8`'s END pin refreshed per the 37.6 stale-pin convention (`38.8` closes the implementation rows, `38-rev` is last). Sidecar `kernel/logs/solo-integration/r38-rev.cmd.txt`. Report `REVIEW-INTERNAL-PHASE38-2026-09-22.md`. | done | `phase38 rev:` |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase38: PLAN-PHASE38 draft` |
| ARCHITECT (rulings P38-R1..R8, amendment A-38-1, DQ-38-1..8 dispositions) | **RATIFIED** — P38-R1..R8 binding. DQ dispositions: DQ-38-1 **(a)** TCG scope = the full mechanism leg on the emulated GPU+input set — "K (T if DQ-29-1)" resolves T for the mechanism half per the pt-leg precedent, the guest-executing half stays K verbatim; DQ-38-2 **(a)** A-38-1 machinery lands first (38.1), the milestone runs on the real device shapes (38.2) — the roadmap's own pairing, phase-order per the Phase-36 convention; DQ-38-3 **(a)** one `IoMem` mint per maximal aligned pow2 chunk, `size_bits ∈ {12,21,30}` — the granule relaxes, never the authority (P38-R3); DQ-38-4 **(a)** authored ROM window via the `0x30` probe with the enable bit held clear during arm + a mirror-mapped shadow row — the first ROM support in the tree, authored honestly; DQ-38-5 **(a)** `tools/linux-guest/` authored at 38.6 as **Buildroot** (DQ-LDD-4's "decide at 38 entry" resolved — Buildroot over Alpine: scriptable defconfig, smaller surface, discharges DQ-31-8's carry); image build is host-side evidence-of-recipe, the boot is K (38-K-2); DQ-38-6 **(a)** the RX 7600 leg records run-ready at 38.4 with the provisioning flag verbatim — sacrificial dGPU / USB-attached adapter / xHCI-only subset; **no step ever plans a run that takes the owner's display** (P38-R6 binding); DQ-38-7 **(a)** 38.7 records the honest "Navi-33 row": the kernel's existing candidate-discovery policy surface (`kernel/src/pci/topology.rs`) + the reset rule (no FLR-less re-provision claims) — the relocation of that policy out of the kernel is Phase-39/RING0_SCOPE territory, not 38's; DQ-38-8 **confirmed** — nothing gates on Phase-37 close; 38.1 machinery is independent of 37-rev's outcome. Ambiguity dispositions: the §5 pointer correction recorded verbatim (the `size_bits==12` restriction lives in A-32-1's row-74 contract + `cap/space.rs`); "38.3 … when 37 has run" resolves under the parked-campaign doctrine verbatim (r37-hw/r38-hw cross-referenced, never duplicated); `max_hostmem=256 MiB` = 65536 pages is terminally unclaimable today (72-mint budget + radix-12 CNode) — that is precisely what A-38-1 exists to fix, verified as plan-time `ClaimError::Failed` not an edge. Zero ABI rows consumed (67–69 stay `SYS_ERR_DMA_UNSUPPORTED` per DQ-37-2(a), 78–79 reserved; A-38-1 appends contract text against row 74; DDENV v2 is a data-contract change, not a row). |
| RE-REVIEWER | — |

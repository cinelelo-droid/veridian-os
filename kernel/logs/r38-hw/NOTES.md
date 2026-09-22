# r38-hw — the parked hardware campaign (Phase 38): the roadmap's bare-metal GPU leg verbatim, run-ready for the AMD box

**Class: HW-pending (AMD box provisioning — user-owned).** Nothing in
this file is evidence. It is the run-ready record the plan's own
park doctrine requires (P38-R1/P38-R4 — every HW/guest-executing leg
is recorded run-ready, self-labeled "not evidence"; the phase never
holds open waiting on the box). When the box exists, these legs
execute as the campaign's `r38-hw` evidence step without re-planning —
every leg's kernel prerequisite is re-pointed at the landed mechanism
by name, and every floor the TCG half earns is recorded verbatim as
the mechanism the silicon leg re-proves. Serial logs + `.cmd.txt`
sidecars land in `kernel/logs/r38-hw/` (force-add — `*.log` is
gitignored). Final form at lane **38.4**: the roadmap's Phase-38 row
verbatim (`PLAN-ROADMAP-PHASES-28-42.md` @ `487ce77`, rows 487–508 —
the file is absent at HEAD by construction):

```text
Phase 38 — GPU, display, input via the LDD: "applications live in Linux"

Track: the apps half of the Linux objective. VeridianOS never grows
a GPU driver, a compositor, a font stack or an input stack (INV-POSIX +
R-RM-1); Linux inside the LDD owns the display and runs applications.
VeridianOS's own UI surface stays the serial/`console` service.

38.3  Hardware leg (RX 7600, Navi 33): full GPU + xHCI passthrough,
      `amdgpu` in the guest, display output on the physical monitor;
      HARDWARE_SUPPORT_POLICY Navi-33 policy row honoured (reset
      behaviour: no FLR-less re-provision claims)               [HW]

Exit: 38.1 on K; 38.3 on HW when 37 has run; 38.2 amendment ratified.
Out of scope: GPU sharing between guests; native rendering of any
kind; audio (same pattern, deferred until a device is available).
```

("when 37 has run" resolves under the parked-campaign doctrine
verbatim — this record is how 38.3 waits without holding the phase
open; the 37-HW legs live in `kernel/logs/r37-hw/NOTES.md`.)

## The provisioning flag — P38-R6 binding, front and center

**The campaign box's single GPU is the owner's boot GPU.** The RX
7600 (Navi 33) drives the owner's console on the Ryzen 5 7500F AM5
box; a passthrough run against it strands that console. Per
P38-R6/DQ-38-6(a) — ratified: **no leg in this file ever plans a run
that takes the owner's display.** A real run needs one of:

- a **sacrificial dGPU** — a second PCIe display adapter the box
  owner is willing to lose to a buggy IOMMU table or a wedged guest
  (the honest subject for 38-HW-2..4's GPU legs; the kernel's
  candidate-discovery surface resolves whatever AMD display card is
  present — `kernel/src/pci/topology.rs`: `NAVI33_DEVICE_IDS` =
  {0x7480,0x7481,0x7483,0x7487,0x7489,0x7490,0x7491,0x7493},
  `discover_gpu_candidates`, `GpuConfidence::{ExactNavi33,
  AmdDisplayController,AssociatedFunction}` — a same-family or
  other AMD card is recorded by its own verbatim device-id, never
  claimed as Navi-33);
- a **USB-attached display adapter** — the display-plumbing
  substitute (not `amdgpu`'s subject; covers the monitor-output
  shape only, and only if the owner accepts the reduced class — the
  GPU claim legs still want a PCIe subject); or
- the **xHCI-only subset** — the companion half of "full GPU + xHCI"
  runs alone as a partial leg against the sacrificial xHCI function
  37-HW-1 already inventories (multiple onboard functions on AM5, or
  a cheap PCIe USB3 card), leaving the GPU legs recorded-not-run.

**This file records the question, never assumes the answer.** The
box owner decides at the bench; a leg that needs the GPU carries the
flag in its prerequisite chain verbatim.

## The named target — cross-referenced, never duplicated

The RX 7600 is `kernel/logs/r37-hw/NOTES.md`'s named subject — the
same campaign box (Ryzen 5 7500F AM5; dev environment Windows/WSL2,
so every bare-metal run boots removable media). Legs **37-HW-1..5**
are that campaign's: the logistics checklist (UEFI boot media,
console capture — no UART on consumer AM5 — firmware checklist with
IOMMU=Enabled / SVM=Enabled / boot-from-USB / the firmware version
recorded verbatim for the promote-exactly-what-ran policy), the
bare-metal boot + IVRS + `boot_selftest` leg, the AMD-Vi
DTE/IOTLB/IR legs, the `vmm`-LDD sacrificial-device passthrough leg
(xHCI: a USB stick enumerates in the guest), and the MSI-X-on-silicon
leg. **None of them is restated here** — where a leg below needs
one, the reference is by leg-id verbatim. This file adds only the
GPU-specific shape on top: the post-A-38-1 claim surface against a
VRAM-class BAR set, `amdgpu`'s expectations, the physical-monitor
plumbing, and the reset-behaviour policy.

## The honesty boundary

Every leg records legs, prerequisites, device asks, and
runner/verdict shape — **never a claimed result**. No silicon
evidence exists or is implied anywhere in this file; where a floor is
being established on TCG this phase — the 38.2 `ptgpu` milestone, in
flight at branch time — its marker family (`pt gpu …` / `pt inp …`)
is named as the emulated mechanism the silicon leg re-proves, and the
floor text is quoted verbatim when the milestone's logs exist, never
fabricated (P38-R4/R-LDD-9: emulated devices passed through are
mechanism tests; they say nothing about real silicon).

## Leg 38-HW-1 — the GPU provisioning delta (the P38-R6 question, recorded)

**HW-pending — the pre-flight leg; nothing here touches a device.**

The campaign's shared logistics are 37-HW-1's verbatim — media,
capture path, firmware checklist, the sacrificial ask's *classes*
(xHCI-function or spare-NVMe, never the boot disk, never the boot
GPU). Phase 38 adds the one delta that ask already excluded by name:
**the GPU itself**, per the provisioning flag above. The inventory
records the owner's answer when it exists — sacrificial dGPU /
USB-attached adapter / xHCI-only subset — and, where a substitute
card is provisioned, its verbatim device identity (the candidate-
discovery print `[GPU] AMD display candidate bdf=… vendor=…
device=… class=… confidence=…` is the kernel's own record —
`pci/topology.rs`; the card's ids and class land in the run log).

**Runner/verdict shape:** no runner — checklist + the provisioning
record. FAIL = no provisioned substitute the box can offer gets
recorded verbatim and the GPU legs hold; the xHCI-only subset stays
runnable on 37-HW-1's inventory regardless.

## Leg 38-HW-2 — the GPU claim surface on real silicon (the post-A-38-1 arc's twin)

**HW-pending — the campaign's mechanism leg.** The provisioned GPU's
real BAR set claimed by `vmm`, DDENV-corroborated, cfg-shadowed,
BAR-mirrored into the guest NPT, DMA-domain-minted, attached — the
same arc the TCG `ptgpu` milestone establishes on the emulated
`virtio-gpu-pci` + `virtio-keyboard-pci`/`virtio-tablet-pci` set
(38.2 — **in flight at branch time**; the marker family is `pt gpu
…` for the GPU and `pt inp …` for the input pair, per plan row
38.2). R-LDD-9's class honesty is intact: the emulated run proves
the mechanism; this leg is the mechanism against a real device.

**Prerequisite chain — re-pointed at landed mechanisms:**

- **The claim arc post-A-38-1** — `kernel/src/cap/space.rs` (:2846–
  2895) enumerates a declared window's chunks via
  `ddenv::iomem_chunk_size_bits`: one `ClaimSlot::IoMem` per maximal
  admitted aligned chunk, `size_bits ∈ {12,21,30}` (4 KiB / 2 MiB /
  1 GiB) only — a 256 MiB 2 MiB-aligned window mints **128 × 2 MiB
  caps**, never a `size_bits=28` object (the plan's stale sketch,
  superseded and pinned); `MAX_CLAIM_IOMEM_MINTS`=192 is the plan
  bound, sized for the 256 MiB `max_hostmem` claim (128) + ROM slack
  (64); `MAX_DEVICE_BINDINGS`=256 covers 192 mints + irq + dma +
  handle + anchor. Small windows mint per-page byte-identical — the
  e1000/vblk streams are the non-regression floor (P38-R3). A
  Navi33 BAR set that exceeds the bound refuses `ClaimError::Failed`
  typed — a recorded verdict, never an edge.
- **DDENV v2** — `shared/src/ddenv.rs` `DDENV_VERSION`=2: occupancy
  is one cap slot per **chunk** (`DdenvMmio.chunk_count`,
  `device_window_len` sums chunks — the same
  `window_chunk_count` enumerator the claim mint uses, so the span
  cannot diverge from the mint); v1 readers refuse by version
  compare, fail-closed. The silicon DDENV carries the GPU's real
  probe records, the ROM row included.
- **The ROM window** — the `0x30` probe joined the 33.3 arm/read/
  restore leg at 38.1 (`PCI_ROM_BAR_OFFSET=0x30`,
  `ROM_BAR_INDEX`=6; the armed write is `0xFFFF_FFFE` — all-ones
  with the decode-enable bit held **CLEAR**, so a transient
  ROM-decode never aliases a live window; originals restored
  verbatim; `BarAbsent`/`BarUnsized`/`BarUnaligned` typed). A
  Navi33 card's option ROM authors a window the claim mints and the
  mirror maps UC — the guest reads real VBIOS bytes.
- **The PS-bit leaf path** — `svm.rs`/`vmx.rs` large leaves (PD PS
  = 2 MiB, PDPTE PS = 1 GiB): `gmem_map_iomem` maps whole objects at
  their granule; **both** gpa and phys must leaf-align, else typed
  `InvalidGpa` with nothing committed; `GmemMapping.granule_bits`
  records the leaf shape; unmap does leaf-granular surgery
  (whole/head/tail/interior-split — a 4 KiB unmap cannot tear a
  leaf); translate walks every level. TCG proves the machinery
  structurally; the guest-visible half under live traffic is
  **38-K-4** (`kernel/logs/r38-k/NOTES.md`).
- **The pt surface** — the `vmm_smoke/src/pt/` model chain the
  `ptgpu` arc drives: the 256 B cfg shadow (authored
  MSI(`0x05`)/MSI-X(`0x11`) caps, Mem64 BARs, the ROM-BAR row the
  38.2 lane adds, curated-BAR excision) → `barmirror` at the
  guest-programmed GPA → DMA-domain mint + `attach=Ok` through the
  landed release/drain chain (34.3/35.3's mechanism verbatim; on the
  AMD box the attach arm first needs 37-HW-3's per-device DTE leg —
  the AmdVi backend's bookkeeping `Ok(())` arm is F-15-2's recorded
  gap) → MSI-X bind/program/arm → detach → teardown + gen-2
  re-claim.
- **The MSI-X legs** — `SYS_INTERRUPT_MSI_BIND` (row 77, per-vector
  lazy mint + authored remappable IRTE against the device's real
  sid) + the bounded `SYS_DEVICE_CFG` msix-mc write
  (`MSIX_MC_DOOR_MASK=0xC000_0000`, row 75's bounded extension) for
  the GPU's table — or the INTx authored-trigger path (A-36-3:
  MADT ISO → `rte=authored(dest=,level=,low=)`) on the GSI the box's
  tables author. The **delivery** half through the GPU's table is
  38-K-3's leg; the arm reaches silicon shape and is recorded
  verbatim either way (the 36.7 arm/delivery convention).

**Runner/verdict shape:** the campaign runner — the r38-k build
block verbatim on the bare-metal box with the provisioned GPU
claimed (record-id convention: PCI-BDF packed `dev<<11`, per
`init/src/loader.rs`; the BDF is whatever the box's topology
authors — never hard-coded). PASS = the full arc lands on the real
BAR set — claim (chunk-minted caps, occupancy corroborated) →
shadow → mirror at guest GPA (PS leaves where both ends align) →
domain → `attach=Ok` → MSI-X arm → detach → re-claim — each gate's
verdict recorded verbatim. A `ClaimError::Failed`, an `InvalidGpa`,
a refused attach, or a half-chain is recorded verbatim, never
promoted; the TCG floor text rides the 38.2 milestone's logs when
they exist — quoted, never fabricated.

## Leg 38-HW-3 — `amdgpu` in the guest + the physical monitor + the xHCI companion (the roadmap's literal)

**HW-pending — the user-visible leg.** The provisioned GPU passed
through to the Linux guest; stock `amdgpu` binds it; display output
reaches the physical monitor the card drives. The **xHCI companion
half** — the roadmap's "full GPU + xHCI" pairing — rides the same
leg per the plan (P38-R6's text: "the xHCI companion half rides the
same leg"): the sacrificial xHCI function from 37-HW-1's inventory
passed through on the same boot, a USB device enumerating inside the
guest per 37-HW-4's verbatim success signal.

**Prerequisite chain — re-pointed at landed mechanisms:**

- **The LDD** — ARCH-DECISION-3's single LDD (R-LDD-8): the GPU +
  xHCI claims land in the same `vmm` domain; the guest is the
  `tools/linux-guest` image (38.6 authors the recipe —
  DQ-38-5(a): Buildroot; its host-side build is
  evidence-of-recipe, the boot is K — **38-K-2**).
- **`amdgpu`'s wire needs** — the stock driver's probe reads the
  real cfg dword0 through the shadow (the `0x1002:0x74..` Navi33 id
  verbatim), walks the authored cap chain (MSI-X leading where the
  card carries it — the m-36-2 MSI(`0x05`) dead-letter's
  re-disposition is pinned against this device's real cap set at
  38.8), programs the BARs at guest-chosen GPAs (the mirror installs
  PS leaves where both ends align — 38-HW-2), arms interrupts on
  whichever mode it selects (MSI-X via row 77's bound path; INTx via
  the authored RTE — recorded verbatim, never steered).
- **The VBIOS half** — `amdgpu` consumes the card's option ROM; the
  authored ROM window serves the real bytes UC (the `0x30` probe
  leg). Whether the box's card posts a readable ROM is recorded
  verbatim — a `BarAbsent`/`BarUnsized` verdict is a recorded
  observation, not an assumption.
- **The display plumbing** — display output on the physical monitor
  is the roadmap's own success signal and this leg's verbatim exit.
  The kernel authors nothing display-side (R-LDD-1: claimed/passed,
  never driven natively); VeridianOS's own UI surface stays the
  serial/`console` service and input/display are never exported back
  over vsock (R-LDD-6, the roadmap 38.4 doc row's verbatim
  substance — there is no native consumer).
- **The xHCI half's mechanism** — 37-HW-4's verbatim chain on the
  companion function: claim → attach → the guest's `xhci_hcd` probe
  → a USB stick enumerates. (BLK-CONF and the other conformance legs
  stay **out of scope this phase** — no sacrificial block device is
  provisioned; the roadmap's subject is GPU + xHCI verbatim.)

**Runner/verdict shape:** the campaign runner's bare-metal boot with
the provisioned GPU + the sacrificial xHCI claimed by the `vmm` LDD
and the Linux guest driving both. PASS = `amdgpu` probe+bind +
modeset + lit output on the physical monitor + the xHCI enumeration
signal, every step recorded verbatim (the `dmesg`/`lspci` lines, the
claim's door results, the attach journal). A wedged probe, a shadow
value the driver can't use, an `Npf` on the mirrored band, a missing
IRQ delivery, or a display that never lights is a finding — record
verbatim, promote nothing.

## Leg 38-HW-4 — the reset-behaviour policy + the policy-row honour (roadmap 38.3's proviso verbatim)

**HW-pending — the policy leg.** The roadmap's own proviso:
"HARDWARE_SUPPORT_POLICY Navi-33 policy row honoured (reset
behaviour: no FLR-less re-provision claims)". Two halves:

1. **The reset rule.** The RX 7600's reset surface is whatever the
   silicon provides — the kernel authors no FLR, and a GPU-class
   function may offer no reset the claim lifecycle can invoke.
   Teardown/re-provision of a claimed GPU therefore ends at the
   honest terminal the claim lifecycle already owns: detach →
   teardown → gen-2 re-claim *succeeds only where the device
   genuinely re-serves*; a wedged device is recorded
   `Failed`-needs-hardware-reset verbatim (the
   `UnsafeToEnable`/`HardwareTimeout` refusal class — the named T
   refusal standing since 35.3) — **never a claim that an FLR-less
   reset re-provisioned it.** The lifecycle record this leg rides is
   the landed chain verbatim: 35.3's drain (`[P35-DRAIN]` →
   `attach=Ok` → `[P35-QUIESCE]` → `detach=Ok`) and 37.2's
   faulted-terminal reclaim posture (`Quarantined` is not
   quiesceable — confirmed reclaims through the A-16-5 gate,
   unconfirmed wedges per DQ-37-3(a)); on the AMD box the DTE-side
   mechanics are 37-HW-3's prerequisites first.
2. **The policy-row honour.** No literal "Navi-33 policy row"
   exists in `docs/ring0/HARDWARE_SUPPORT_POLICY.md` — DQ-38-7's
   flag, dispositioned (a): 38.7's doc tail records what exists —
   the kernel's candidate-discovery policy surface
   (`pci/topology.rs`: `NAVI33_DEVICE_IDS`,
   `discover_gpu_candidates`, `GpuConfidence`; RING0_SCOPE flags it
   as machine-specific policy that must leave the kernel —
   Phase-39/R0.11 territory, never silently folded here) plus this
   reset rule. The promote-exactly-what-ran convention stands
   verbatim (one board, one firmware version, one device — 37.6's
   shape): nothing ran → the row records the run-ready posture, not
   a tier claim.

**Runner/verdict shape:** rides 38-HW-2/38-HW-3's boot — the
teardown/re-claim leg closes it. PASS = the lifecycle verdicts land
verbatim and every reset claim carries the silicon's real reset
surface; any "re-provisioned" outcome without a real reset is a
finding — record verbatim.

## The legs the K file carries for the same boot

- **38-K-3 — MSI-X delivery through the GPU's table on real
  silicon** (`kernel/logs/r38-k/NOTES.md`) — the delivery half of
  this file's arm legs; 36-K2's verbatim leg on the new device
  class (the TCG arm is recorded; delivery was never observed even
  on e1000/vblk). On the AMD box the IR side still waits on
  37-HW-3's IR sub-leg (`IntRemapEn` absent from
  `encode_control_enable` — F-15-9); the §5.1 absent-IR refusal is
  the verbatim floor until then.
- **38-K-4 — the 2 MiB/1 GiB PS-bit leaf path under a running
  guest** — the guest-visible half of 38-HW-2's mirror installs:
  TCG proves install/walk/translate structurally; a guest's live
  traffic through a PS leaf is K.
- The shared guest legs — the guest boot itself (38-K-1's
  `virtio_gpu`/`virtio_input` → framebuffer console is the
  emulated-substrate form of 38-HW-3's silicon leg; 38-K-2's
  apps-layer boot is the image it loads) — live in r38-k verbatim.

## Carries this file absorbs (verbatim from PLAN-PHASE38's carries table)

- The roadmap's Phase-38 hardware leg → **38-HW-1..4** verbatim;
  HW-parked run-ready, cross-referenced to `r37-hw`'s campaign (the
  RX 7600 is its named subject), the single-boot-GPU provisioning
  flag recorded per P38-R6 — the TCG milestone is the mechanism
  half, recorded not conflated.
- MSI delivery on real silicon → 36-K2/37-HW-5 carries verbatim;
  the GPU's table is 38-K-3 — cross-referenced, never duplicated.
- F-15 — the AMD-Vi backend gaps (blocked-DTE `Ok(())`, no
  event-log drain, no `IntRemapEn`; `amd_vi.rs` targets the QEMU
  10.x model) — the campaign's substance unchanged; the emulated
  intel-iommu backend is the TCG venue, never a silicon answer.
- The `s5.1-ir` gate (`IR_TABLE_MAX_SID` widening) → the campaign
  decides whether IR space ever exceeds sid space; unchanged.
- F-22-12 (`DmarHwSmoke`) / F-22-1 (`SIGHW`) → the campaign's honest
  venue, unchanged.
- The m-36-2 MSI(`0x05`) dead letter → re-dispositioned at 38.8
  against the GPU's real cap set (MSI + MSI-X both present on a
  GPU-class device); the legs here ride the authored MSI-X path
  unless a leg proves otherwise.
- The roadmap's out-of-scope rows carry verbatim: GPU sharing
  between guests; native rendering of any kind; audio (deferred
  until a device exists).

## Recorded corrections (Phase 39-rev-corr)

- **n-39-3 — the :52 `kernel/src/pci/topology.rs` cite is
  pre-relocation.** The candidate-discovery surface named there
  (`NAVI33_DEVICE_IDS`, `discover_gpu_candidates`, `GpuConfidence`)
  moved whole to `tools/navi33_candidates.py` at 39.7 (DQ-39-5(a)) —
  the 8-id set, `AMD_VENDOR_ID=0x1002`, the four `GpuConfidence`
  classes, `MAX_GPU_CANDIDATES=16`, dedup-by-BDF. The record's
  discovery flow still resolves verbatim: it keys on the kernel's
  kept `[PCI] device` print, which the tool consumes. Cite
  historical; the claim stands.

# r37-hw — the parked hardware campaign (Phase 37): the roadmap's bare-metal legs verbatim, run-ready for the AMD box

**Class: HW-pending (AMD box provisioning — user-owned).** Nothing in
this file is evidence. It is the run-ready record the plan's own
parked-not-skipped clause requires (P37-R6 — the roadmap row's exit
clause: "If hardware is unavailable, the phase is **parked, not
skipped**, and 38 proceeds on the emulated leg only"). When the box
exists, these legs execute as the campaign's `r37-hw` evidence step
without re-planning — every leg's kernel prerequisite is re-pointed
at the landed mechanism by name, and every verdict the TCG half
already earned is recorded verbatim as the floor the silicon leg must
reproduce. Serial logs + `.cmd.txt` sidecars land in
`kernel/logs/r37-hw/` (force-add — `*.log` is gitignored). Final form
at lane **37.4**: the roadmap's Phase-37 row verbatim
(`PLAN-ROADMAP-PHASES-28-42.md` @ `487ce77`, rows 460–486 — the file
is absent at HEAD by construction):

```text
Phase 37 — Hardware campaign I (AMD): bare-metal boot, AMD-Vi
programming, first real device in an LDD

Track: R0.3 + R0.6 hardware rows; HARDWARE_SUPPORT_POLICY Tier
movement. All evidence user-owned (Ryzen 5 7500F platform; dev box is
Windows/WSL2 — bare-metal runs require a bootable USB/second disk;
plan the logistics first).

37.1  Logistics + safety: UEFI boot media, serial-over-USB or UEFI
      console capture, IOMMU enabled in firmware, a *sacrificial*
      device to pass through (USB controller or a spare NVMe — never
      the boot disk)                                        [doc]
37.2  Bare-metal boot of VeridianOS (UEFI path), MADT/DMAR-equivalent
      (IVRS) parse, `boot_selftest` — first real-hardware log since
      Phase 7 SVM history                                   [HW]
37.3  AMD-Vi: DTE programming, IOTLB invalidation, IR table on real
      silicon; `containment_confirmed=true` path; fault injection
      via a deliberately unmapped DMA (device does DMA to an
      unmapped IOVA → fault surface `SYS_DMA_DOMAIN_GETFAULT`)  [HW]
37.4  `vmm` LDD with the sacrificial device passed through; Linux
      drives it (xHCI: a USB stick enumerates; or NVMe:
      `/dev/nvme0n1` appears); BLK-CONF over the LDD if NVMe    [HW]
37.5  MSI-X delivery (A-36-2) on real silicon                 [HW]
37.6  HARDWARE_SUPPORT_POLICY: promote exactly what was run (one
      board, one firmware version, one device) — no Tier claim
      beyond that                                             [doc]

Exit: 37.2–37.4 logs archived; IOMMU_STATE and HYPERVISOR_STATE
rewritten from evidence. If hardware is unavailable, the phase is
parked, not skipped, and 38 proceeds on the emulated leg only.
Risks: firmware quirks (IVRS, `_PRT`), no serial port on consumer
boards (USB debug class / UEFI console fallback), SVM disabled by
default in firmware.
```

**The named target.** The campaign's box is the user's AMD machine:
Ryzen 5 7500F (6-core Zen 4, AM5) + RX 7600 (Navi 33) — with the dev
environment on Windows/WSL2, so every bare-metal run boots from
removable media (a bootable USB stick or a second disk), per the
roadmap's own note. The RX 7600 is the box's boot GPU — **not
sacrificial** (it is Phase 38.3's own passthrough target; claiming it
under 37 would strand the owner's console). The K legs this campaign
co-answers on the same boot live in `kernel/logs/r37-k/NOTES.md` —
the AMD box answers both classes on one boot (the plan's 37.4
wording: "the AMD box, when it exists, answers both classes on one
boot").

**The honesty boundary.** Every leg below records legs, prerequisites,
device asks, and runner/verdict shape — never a claimed result. No
silicon evidence exists or is implied anywhere in this file; where a
floor was already committed on TCG, the floor text is quoted verbatim
as the emulated evidence the silicon twin must reproduce — the twin
is recorded, not conflated (P37-R4: the flag's emulated-VT-d proof is
earned evidence on the emulated backend; the "on real silicon"
reading stays carried here).

## Leg 37-HW-1 — logistics + safety (roadmap 37.1 verbatim, doc)

**HW-pending — the pre-flight leg; nothing here touches a device.**

The roadmap's own four asks, operationalized:

1. **UEFI boot media.** A bootable USB stick (or second disk)
   carrying the VeridianOS ESP — the `target/esp-k` layout the K
   runner block already stages verbatim
   (`kernel/logs/r37-k/NOTES.md` — `EFI/BOOT/BOOTX64.EFI` +
   `EFI/veridian/{kernel.bin,init.elf,initramfs.tar}`), written to
   removable media from the WSL2 side (e.g. a raw `fat32` image dd'd
   to the stick, or the ESP directory copied onto a FAT32-formatted
   stick). Boot order picks the stick; the internal disk is never
   the boot device and never opened by the campaign.
2. **Console capture.** The roadmap's named risk is real on this
   class of board: consumer AM5 boards ship no serial port. Ordered
   fallbacks: (a) a USB serial adapter on the *host* side is not
   available — the kernel's serial is a UART on the machine under
   test, so capture is (b) a **UEFI console / screen capture**
   (photograph or HDMI capture of the loader+kernel console), or (c)
   a USB-debug-class gadget if the board exposes one — decide at
   first boot attempt; record whichever mechanism produced the log.
   Every marker the legs name below is a serial/`[IOMMU]`/`[vmm]`
   line; the capture mechanism must carry the full boot, not a tail.
3. **Firmware setup.** In the board's UEFI: IOMMU = **Enabled**
   (AMD CBS/PBS menu — "Auto" commonly leaves IVRS published but
   policy unclear; set the explicit enable), SVM = **Enabled**
   (roadmap risk: disabled by default in firmware — the K legs need
   it anyway, so set it once), and boot-from-USB ahead of the
   internal disk. Record the firmware version verbatim — 37.6's
   promote-exactly-what-ran policy scopes every claim to "one board,
   one firmware version, one device".
4. **Sacrificial-device inventory — ask-list, not assignment.** The
   campaign needs one device class the box owner is willing to lose
   to a buggy IOMMU table or a wedged guest. Named candidates, in
   preference order:
   - a **USB xHCI controller** — the preferred ask: on AM5 the
     chipset typically exposes more than one xHCI function, so one
     can be given to the LDD while the other still serves the host;
     success signal is a USB stick enumerating inside the guest
     (roadmap 37.4 verbatim). A cheap PCIe USB3 card is an equally
     good ask if the onboard functions can't be split;
   - a **spare NVMe drive** — the BLK-CONF leg's target if taken;
     an empty/scratch drive only, and **never the boot disk**;
   - **never the boot GPU** — the RX 7600 (Navi 33) stays the host
     console and is Phase 38.3's own subject;
   - **never the boot disk, never the NIC the box is reached
     through.**
   The inventory names device *classes*; the specific BDF/slot
   assignment is the box owner's call at the bench — the kernel
   consumes whatever BDF the owner picks (claim specs name the
   device-id, not a hard-coded BDF).

**Runner/verdict shape:** no runner — this leg is checklist + capture
infrastructure. Its exit artifact is the written inventory (media
prepared, firmware fields set, sacrificial device chosen, capture
path verified on a dry boot). FAIL = any prerequisite the box can't
satisfy gets recorded verbatim and the campaign holds — a leg that
cannot log is a leg that cannot run.

## Leg 37-HW-2 — bare-metal UEFI boot + IVRS + `boot_selftest` (roadmap 37.2 verbatim)

**HW-pending.** First real-hardware log since the Phase-7 SVM
history. The leg: the UEFI bootloader boots the kernel on the
bare-metal box; the kernel parses the firmware tables — MADT as
before plus **IVRS**, the AMD-Vi equivalent of Intel's DMAR —
and the boot-time selftest runs against the discovered AMD-Vi unit.

**Prerequisite chain — re-pointed at landed mechanisms:**

- `boot_selftest` — `kernel/src/virtio/boot_selftest.rs` (the G3
  boot selftest; `main.rs:234` invokes it with the MCFG entries +
  parsed topology) — the virtio DMA translation probe that runs
  before any claim exists (the `mod.rs:1962` bypass comment names
  it: "the G3 boot selftest (`virtio::boot_selftest`), which
  attaches before any claim exists"). On silicon it must print its
  translation-verified line — the TCG-era `[PHASE4] dma translation
  verified (IOVA != HPA)` shape — against a real AMD-Vi table walk,
  or record the refusal verbatim.
- IVRS parse — `kernel/src/acpi/ivrs.rs` (`IvrsTable`) consumed by
  `amd_vi::discover_units` (`kernel/src/iommu/amd_vi.rs:47`) —
  read-only discovery is the backend's only non-gated `pub fn`:
  per-IVHD `iommu_base` 4 KiB-alignment check, and the (segment,
  base) dedupe that merges QEMU's type-0x10/0x11 double-IVHD shape —
  on the real box's IVRS the same merge must produce one unit per
  IOMMU or record the firmware's verbatim shape.
- The blocked-DTE posture — `program_blocked_unit` writes blocked
  DTEs in RAM and, under `iommu-program-confirm`, runs the MMIO
  enable sequence (`amd_vi.rs:123-205`; `encode_blocked_dte`,
  `encode_control_enable` in `amd_encoding.rs`) — the IOMMU comes
  up translating *nothing* (fail-closed), which is exactly the
  posture a first silicon boot must prove.
- `selftest` — `kernel/src/iommu/selftest.rs` (`run_selftest`,
  gated `iommu-program`; `mod.rs:1835`) — round-trip + fault-path
  against the discovered unit; the "controlled HW test" gate row
  (`IOMMU_STATE` gate 9, F-15-12) is this leg's verdict.

**Runner/verdict shape:** the K runner's build block verbatim
(`kernel/logs/r37-k/NOTES.md` — `cargo build -p veridian-kernel
--target x86_64-unknown-none --release --features
r02b-i1-logical-topology,pci-program,iommu-program-confirm,
hypervisor-svm` + the ESP staging), media written per 37-HW-1, boot
captured per 37-HW-1's console path. PASS = UEFI entry → kernel
banner → IVRS unit(s) discovered verbatim (base + segment + scope
list) → blocked-DTE program confirmed → `boot_selftest` translation
verified → init reached, all without a `#GP`/panic inside the
window. Every firmware quirk (the roadmap's own risks: IVRS
irregularities, `_PRT`, SVM-off-by-default) is recorded verbatim —
a quirk is a finding, not a failure, unless it wedges the boot.

## Leg 37-HW-3 — AMD-Vi DTE programming + IOTLB invalidation + IR table on real silicon + `containment_confirmed` + the unmapped-DMA fault injection (roadmap 37.3 verbatim — the TCG milestone's silicon twin)

**HW-pending — the campaign's center leg.** The roadmap's text names
five sub-legs; each is re-pointed at the landed mechanism it must
exercise, and the last carries the verbatim TCG floor it must
reproduce.

1. **DTE programming on real silicon.** Re-pointed at
   `attach_and_program_device` (`kernel/src/iommu/mod.rs` — the
   Intel arm programs root→context per BDF; the `IommuBackendKind::
   AmdVi` arm is today a bookkeeping `Ok(())` under the blocked DTE —
   F-15-2, `mod.rs:1946`). The silicon leg is where the F-15-2 gap
   gets answered: a real per-device DTE write (root→per-device DTE
   → domain binding) on the discovered IVHD's device table
   (`AMD_DEVICE_TABLE_ENTRIES`=256, `amd_vi.rs`), with the
   `encode_page_dir_entry`/`encode_page_leaf_entry` SLPT program
   (`amd_vi.rs:288-323` — Implemented but never driven by a device).
   Verdict: the device's DMA translates through the authored DTE —
   recorded verbatim, never claimed from bookkeeping.
2. **IOTLB invalidation.** Re-pointed at
   `encode_invalidate_iommu_pages` + the command-buffer flush
   (`amd_vi.rs:365-427` — global flush only today; per-domain/IOVA
   invalidation stays the design-gated gap, F-15-7). Leg: map →
   invalidate → observe the translation change; then unmap →
   invalidate → observe the fault. On silicon the command-buffer
   completion (`encode_completion_wait`, `AMD_MMIO_CMD_*`) is the
   real wait — record the wait's verdict, never assume it.
3. **IR table on real silicon.** `IntRemapEn` is absent from
   `encode_control_enable` (`amd_encoding.rs:201-204` — Missing;
   `IOMMU_STATE` gate 6, F-15-9). The leg records the AMD IR-table
   path once it exists — and the §5.1 IR-gate refusal posture stays
   the fail-closed twin until then (the TCG intremap=0 record:
   `pt fault attach refused rc=0xfffffffffffffff9` — a missing-IR
   attach must refuse, never silently pass).
4. **`containment_confirmed=true` on real silicon.** The flag's
   emulated-VT-d reading was earned at 37.2 (P37-R4); the real-
   silicon reading is this leg — `dma_domain_attempt_quarantine`'s
   re-point + domain-scoped invalidate must execute against the
   AMD-Vi unit such that the flag reports a *real* containment, or
   the leg records verbatim where the chain stopped (e.g. an
   AmdVi-arm `Ok(())` bookkeeping attach produces no real
   containment — that outcome is recorded, never promoted).
5. **Fault injection via a deliberately unmapped DMA →
   `SYS_DMA_DOMAIN_GETFAULT`.** The silicon twin of the merged TCG
   milestone (`kernel/logs/r37-2/ptvblk-ir1/`, `intremap=1`,
   `p37_verdict=recorded attach_at=649 delivered_at=653
   armed_at=650 recorded_at=659`). The TCG floor the silicon leg
   must reproduce verbatim — mechanism identical, substrate
   different (an unmapped IOVA armed on a live-attached claim +
   doorbell → the IOMMU's fault register → door-boundary drain →
   live-domain verdict → typed GETFAULT record):

   ```text
   [vmm_smoke] pt fault domain cptr=127
   [vmm_smoke] pt fault dma_map iova=0x8000000 ok
   [vmm_smoke] pt fault dma_map iova=0x8001000 ok
   [vmm_smoke] pt fault attach=Ok
   [vmm_smoke] pt fault armed bogus=0x8400000
   [P37-FAULT] delivered unit=0 frcd=0 sid=0x0018 did=Some(3) domain=2 class=Translation reason=0x0106 iova=0x8400000
   [P37-FAULT] quarantine domain=2 did=Some(3) containment_confirmed=true
   [P37-FAULT] domain=2 lifecycle Active -> Quarantined fault_count=1 containment_confirmed=true
   [P37-FAULT] drain unit=0 delivered=1 marked=0 unresolved=0
   [IOMMU][VT-d] drain pass records=1 delivered=1 unresolved=0 marked=0 deferred=0 overflow=0
   [vmm_smoke] pt fault recorded reason=262 iova=0x8400000 id=25
   [vmm_smoke] pt fault refault reason=262 iova=0x8400000 id=25
   [vmm_smoke] pt fault quiesce refused rc=0xfffffffffffffff8
   [vmm_smoke] pt fault detach=Ok
   [vmm_smoke] pt fault settle quiesce refused rc=0xfffffffffffffff8
   ```

   The emulated evidence the silicon leg must reproduce — verbatim
   marker semantics, AMD-side register names where they differ
   (AMD-Vi's event-log record stands in for FRCD; the `did=`/
   `reason=`/`iova=` fields must carry the AMD record's real values,
   never the TCG numbers): armed queue at an unmapped IOVA →
   doorbell → the IOMMU's fault surface → the door-boundary drain
   delivers on the live domain → `Quarantined` +
   `containment_confirmed` → GETFAULT's typed `(reason, iova,
   attachment_id)` → the A-16-5 reclaim gate holds on the confirmed
   terminal (`Quarantined` is not quiesceable — the
   `quiesce refused`/`settle quiesce refused` refusals are the
   verbatim terminal posture, teardown riding the reclaim gate never
   a door). The capless preattach edge cell is the same verbatim
   honesty boundary on AMD: `drain unresolved … did=None` + the
   `preattach none` GETFAULT none-verdict. The §4.5 drain order the
   leg must journal on AMD-Vi is the merged one verbatim: record →
   re-point → domain invalidate → log → ack.

**Runner/verdict shape:** the campaign runner — the K block's build
verbatim on the bare-metal box with the sacrificial device claimed;
PASS = each sub-leg's named observation lands (DTE program observed
in the device's real translations; invalidation observed; the IR row
recorded either as landed or as the verbatim absent-gap; the fault
twin's chain reproduced marker-for-marker in class, with AMD values
in the fields). Any half-chain (fault recorded, verdict absent —
the P35-PROBE `delivered=0 unresolved=1` shape) is recorded verbatim,
never promoted (P37-R2 carried: a record without the verdict is a
`mark`/`unresolved`, never evidence of containment).

## Leg 37-HW-4 — `vmm` LDD sacrificial-device passthrough + Linux drive + BLK-CONF-if-NVMe (roadmap 37.4 verbatim)

**HW-pending — the roadmap's "first real device in an LDD".** The
leg: the sacrificial device chosen at 37-HW-1 is claimed by the
`vmm` LDD, passed through, and a Linux guest drives it — xHCI: a
USB stick enumerates; or NVMe: `/dev/nvme0n1` appears; BLK-CONF over
the LDD if NVMe.

**Prerequisite chain — re-pointed at landed mechanisms:**

- The claim surface — the pt legs' verbatim claim arc on the K
  runner (`kernel/logs/r37-k/NOTES.md`: `SYS_DEVICE_CLAIM` on the
  endpoint record → the grown claim window's cap set — IoMem pages +
  `irq` + `DEVICE_DMA` + tagged-inert handle — the 33.4 shape
  carried). On silicon the sacrificial device's DMAR-scope record
  is whatever the box's topology authors — the claim resolves on
  the real record, never a hard-coded BDF.
- Attach/detach — `SYS_DMA_ATTACH_DEVICE`/`SYS_DMA_DETACH_DEVICE`
  (rows 64/65) with the release inline (`release_held_binding` —
  the `[P34-RELEASE]` path — or the live-binding `drain_held_
  binding` — the `[P35-DRAIN]` chain — depending on whether the
  sacrificial device arrived held-live); the AmdVi-arm bookkeeping
  attach (`mod.rs:1946`) is exactly what this leg graduates to a
  real program — the verdict must show the device's DMA actually
  translating through the LDD-owned domain, not `Ok(())` alone.
- The `vmm` LDD — the Linux Driver Domain (ARCH-DECISION-3): the
  guest-facing side is the landed virtio transport + the staged
  `virtio_blk_driver`/`e1000_claim_stub` precedent (`ptvblk`
  profile); for the sacrificial device the LDD is a real Linux
  kernel (the `tools/linux-guest` recipe — DQ-31-8's carried
  payload) claiming the device through the vmm's claim spec.
- Interrupt delivery for the device — the landed MSI surface
  (`SYS_INTERRUPT_MSI_BIND` row 77 + authored IRTEs + the bounded
  `SYS_DEVICE_CFG` msix-mc arm — 36.3/36.4) where the device speaks
  MSI/MSI-X; INTx rides the authored-RTE chain (A-36-3, 36.5).
- BLK-CONF-if-NVMe — the BLK-CONF conformance client rides the LDD
  when the sacrificial device is an NVMe (the oracle port is
  host-pinned `r29_2` — "BLK-CONF v3"; the TCG emulated leg logged
  at `kernel/logs/r31-10/`); its verdict runs over the real LDD
  block device, never on the emulated virtio path.

**Runner/verdict shape:** the K runner's linux-guest profile on the
bare-metal box — `tools/run-qemu-linux-kvm.sh --linux-guest-smoke`
shape translated to the HW launch (the box boots VeridianOS
bare-metal; the LDD runs the guest). PASS = the device enumerates
inside the guest verbatim per the roadmap's own success signals —
xHCI: `usb`/`xhci_hcd` probe + the stick enumerated; NVMe:
`/dev/nvme0n1` appears — plus the BLK-CONF `[BLK-CONF]` marker
stream when NVMe. The guest-visible chain is recorded verbatim
(the `lspci`/`dmesg` lines, the claim's door results, the attach's
journal).

## Leg 37-HW-5 — MSI-X delivery on real silicon (roadmap 37.5 verbatim)

**HW-pending — cross-referenced, not duplicated.** This leg is the
36-K2 leg verbatim — the roadmap's 37.5 "MSI-X delivery (A-36-2) on
real silicon" is the same silicon delivery the Phase-36 carries
already named ("MSI delivery on real silicon → Phase 37/K"). The
full leg — prerequisite chain (row 77 bind + authored IRTE + the
IoMem table write + the bounded `SYS_DEVICE_CFG` arm reaching
silicon state), the TCG floor text verbatim (`msix arm
mc=0x80000000 readback=0x80018411` + `observed badges=0x0` + zero
`pt msi inject`), the PASS shape (`pt msi inject index=…` + a bound
badge observed), and the fail-closed foreign-index-fault half —
lives at `kernel/logs/r37-k/NOTES.md` leg **36-K2** (and its IRTE
twin **36-K3**). The campaign consumes it: on the AMD box the same
leg runs against the AMD-Vi IR table once 37-HW-3's IR sub-leg
exists — until then the MSI half records the §5.1 absent-IR refusal
verbatim, exactly as intremap=0 does on TCG.

## The emulated-AMD-Vi note (DQ-37-4(a) — an option the campaign may consume, never claimed)

QEMU 6.2 **does** ship `-device amd-iommu`, and the pt legs need no
`vmrun` — so an emulated-AMD leg is not impossible on this box. But
the `amd_vi` backend is half-built, and the gap is version-shaped:
the source's own targeting statement, verbatim
(`kernel/src/iommu/amd_vi.rs` header):

```text
//! AMD-Vi backend: IVRS discovery + (gated) device-table programming,
//! translation enable, page-table walk, and command-buffer flush.
//!
//! Register offsets, DTE/PTE/command encodings, and the enable sequence target
//! the QEMU 10.x `amd-iommu` model (`hw/i386/amd_iommu.{c,h}`). All MMIO
//! access is inside the sealed `iommu-program` exception surface; the only
//! non-gated `pub fn` is `discover_units` (read-only discovery).
```

— against the box's QEMU **6.2** model. The backend's missing half
(F-15's substance, verbatim from the plan's carries): `attach`
returns `Ok(())` leaving the device under the blocked DTE
(F-15-2, `mod.rs:1946`); detach is bookkeeping-only; **no event-log
drain exists**; `IntRemapEn` is absent from `encode_control_enable`.
Building the missing half against the emulated model is real
implementation work the campaign itself names — DQ-37-4(a)
dispositioned it out of this phase (it proves nothing extra about
the *containment verdict* — downstream of `fault_record_to_dma` the
chain is backend-neutral kernel code). The emulated-AMD leg is
recorded here as an **option**: if the box's firmware or scheduling
slips, an `amd-iommu` TCG leg on a QEMU ≥10.x build is a fallback
venue for the DTE/IOTLB/IR legs — run-ready, never claimed, and it
does not substitute for 37-HW-3's silicon verdicts (the roadmap's
exit clause already says what governs).

## Carries this file absorbs (verbatim from PLAN-PHASE37's carries table)

- `containment_confirmed` on real silicon → **37-HW-3** verbatim
  (the emulated-VT-d proof is the phase's milestone, P37-R4; the
  silicon reading lands here).
- MSI delivery on real silicon → **37-HW-5** = 36-K2's leg (r37-k);
  TCG delivery stayed unobserved (DQ-36-7), the arm is T-evidenced.
- `s5.1-ir` gate (`IR_TABLE_MAX_SID` widening — IOAPIC-source sid
  `0xff00 > 2047`) → the campaign decides whether IR space ever
  exceeds sid space; no widening on the emulated leg.
- F-15-2/F-15-7/F-15-9/F-15-12 — the AMD-Vi backend gaps the legs
  name above; F-22-12 (`DmarHwSmoke`) and F-22-1 (`SIGHW`) — the two
  hardware items whose honest venue is this campaign (plan carries).
- The roadmap's risk row carries verbatim: firmware quirks (IVRS,
  `_PRT`), no serial on consumer boards, SVM disabled by default —
  37-HW-1's checklist absorbs all three.

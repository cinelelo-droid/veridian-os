# ARCH-DECISION-3 — The Linux Driver Domain (LDD) charter

Status: RATIFIED (architect, Phase 29.1 merge @ d74f3ee). Refines ARCH-DECISION-2;
supersedes nothing. Normative from Phase 29 onward.

DQ dispositions (architect): DQ-LDD-1 Frozen (versioned) — vbridge wire
is a frozen contract at R0.12. DQ-LDD-2 Pure obligation + conformance
test; kernel check only if the Phase-39 audit demands it. DQ-LDD-3
Kept — native virtio_blk_driver stays buildable as recovery provider
(CRIT-DECAY c). DQ-LDD-4 Buildroot for Phases 28–37; revisit at
Phase-38 entry.

## 1. Thesis

ARCH-DECISION-2 ratified *"Option 3 as mechanism, Option 2 as
destination"*: Linux carries device functionality so the project does not
write drivers. Phases 17–28 built the mechanism that makes any driver
live outside Ring 0 — `DmaDomain`, `SYS_DEVICE_CLAIM`, DDENV, IRQ
authoring, the D3 service wire — and proved it with a **native**
`virtio_blk_driver`. Phase 28 closed the service machinery on the merged
tree: the claim'd `blk` provider domain, the claims-free `vfs` domain,
domain↔domain IPC, and single-opener doors. That native driver was the
proof vehicle for the claim model. It is not the device strategy. Phase
29 is the pivot point; this decision closes the gap between the two:

> The unit that owns a physical device in VeridianOS is a **driver
> domain**. From Phase 29 the default driver domain for every device class
> is a **Linux Driver Domain**: a Ring-3 VMM domain (`vmm`) that claims the
> device through the same `SYS_DEVICE_CLAIM` / `DmaDomain` / Interrupt-cap
> path any native driver uses, runs a *stock* Linux kernel with the device
> passed through, and republishes the device's function into the
> VeridianOS registry over the *same* service wire a native provider would
> speak.

## 2. Rulings

### R-LDD-1 — No new native device drivers
No native device driver is authorised after Phase 28. Existing native
device code is reclassified to the merged `DRIVER_DOMAINS` reality:

| Component | New role |
|---|---|
| `virtio_blk_driver.elf` — the claim'd `blk` provider domain | **conformance reference fixture** for `blk` (the BLK-CONF oracle, step 29.2) and the **no-Linux recovery provider** (CRIT-DECAY (c)) |
| `e1000_claim_stub.elf` — the claim-only NIC spec | claim/coexistence test fixture only — never grows a datapath |
| `vfs_server.elf` — `requests = &[]` | the shipped **claims-free service domain** — the spec shape later service domains and the BLK-CONF client ride |
| kernel serial/debug console | Ring-0 debug surface, not a driver |

A native driver may be *added* only by the CRIT-DECAY (d) route: it
passes the same conformance suite as the LDD provider for that function,
and the migration is a manifest swap. An exception for a specific device
requires an architect ruling naming which CRIT-DECAY clause applies.

### R-LDD-2 — Symmetry is literal (INV-SYM, restated for the LDD)
The kernel and `init` treat `vmm` exactly as they treat
`virtio_blk_driver`: same `DriverDomainSpec`, same `spawn_driver_domain`,
same claim, same DDENV corroboration, same `DOMAIN_SERVICE_*` service
band, same registry publication. These are not aspirations: the 27.3
plumbing already mints the `DOMAIN_SERVICE_*` band (child cptrs 96..102)
into the claim'd `blk` provider domain, and 28.1 reused it claims-free
for the `vfs` domain. The kernel learns nothing about
"Linux". Any door added for the LDD (e.g. mapping an `IoMem` window into
guest physical space) is a *mechanism* usable by any VMM domain, never a
Linux-specific path.

### R-LDD-3 — Stock Linux only
- The guest kernel is an unmodified upstream Linux (Buildroot-built).
  No out-of-tree modules, no patches, no project-authored Linux kernel
  code — ever. If a device needs a driver Linux lacks, it is unsupported.
- Guest-side device transport is exclusively **standard virtio** devices
  the upstream kernel already drives (virtio-console, virtio-vsock,
  virtio-net, virtio-blk, virtio-gpu, virtio-input).
- The only project-authored code inside the guest is **`vbridge`**, a
  userland daemon (static binary in the initramfs) that exports Linux
  devices to `vmm` over AF_VSOCK. `vbridge` is a Ring-3-above-Ring-3
  policy component: its protocol is versioned wire (frozen at R0.12) but
  it is not kernel contract surface.

### R-LDD-4 — The LDD is a driver domain, with a driver domain's trust
- Trust class = R0_8 §7.3 honesty row: `vmm` (and therefore the guest)
  is in the guest-RAM TCB for the frames it holds, and in the DMA TCB of
  its `DmaDomain` for the devices it claims. It is **not** in the kernel
  TCB, the capability TCB, or any other domain's TCB.
- A compromised guest can reach: its own guest RAM, DMA within its
  `DmaDomain` (GPA-identity mapped guest RAM — INV-PT-1), its vsock peer
  (`vmm`), and whatever the services it publishes accept as input. It
  cannot reach: other domains' memory, capabilities it was not delegated,
  the kernel, other devices.
- The kernel therefore treats data crossing from the LDD (D3/N1 replies,
  virtqueue contents) as hostile input — the same rule that already
  binds `virtio-core` consumers (EN-03, typed errors, no silent success).

### R-LDD-5 — Passthrough consistency (INV-PT-1)
For a device attached to a `DmaDomain` owned by a VMM domain, the VMM
must keep the `DmaDomain` equal to the guest-RAM map: every frame mapped
at GPA `g` via `SYS_GMEM_MAP` is mapped at IOVA `g` via `SYS_DMA_MAP`
with the same rights, and unmapped in the order *IoMem/GMEM unmap →
DMA unmap → Frame free* (Phase-19 unmap-then-free discipline). This is a
**VMM obligation** recorded here, not a kernel gate; the kernel keeps
the two maps as independent objects. Enforcement is by conformance test
(passthrough suite) and by audit (Phase 39).

*Status (bookkeeping — Phase-32 32.7 sweep, 2026-09-21; normative text
unchanged):* INV-PT-1 is **vmm-enforced since Phase 32** —
`vmm_smoke/src/pt/bookkeep.rs` gates attach on `dma_map == gmem_map`
(H-pinned in `r32_3`, exercised under TCG at 32.4/32.6); a kernel-side
check stays Phase-39-audit territory per DQ-LDD-2. Order
clarification: the binding unmap order is **P32-R5's** —
`DMA_UNMAP` → `GMEM_UNMAP` (IoMem leaves first) → Frame free — the
order `teardown.rs` implements and the pins assert; the prose order
above ("IoMem/GMEM unmap → DMA unmap → Frame free") is descriptive —
where it differs, the ratified ruling governs (flagged at 32.3,
recorded in `kernel/logs/r32-k/NOTES.md`). IoMem guest-unmaps still
precede the claim-anchor revoke per A-32-1's §9 text.

### R-LDD-6 — Where applications live
Applications live in the LDD. VeridianOS native userland consists of
`init`, `registry`, `vfs_server`, `vmm`, the conformance clients, and
whatever CRIT-DECAY forces native. INV-POSIX stands: no libc, sockets,
fonts, GPU, audio, input stack, or compositor in native userland or the
kernel. Display and input are consumed *inside* the guest and are not
exported back over vsock (there is no native consumer); VeridianOS's own
UI surface is the serial/`console` service.

*Status (bookkeeping — Phase-33 33.5 sweep, 2026-09-21; normative text
unchanged):* the LDD's driver-domain role took its first
driver-grade step — the `vmm`'s pt claim now reaches real issuance:
the claim→broker bridge admits `Unprovisioned`/`Revoked` iff a live
claim binds the device to the same owner root at the recorded
generation (33.4b; TCG-verified to the IRTE-programmed gate). The
chain then halts verbatim at `re-point 00:03.0 2→3 refused (not
quiesced)` — PHASE4's boot-transport provision holds `00:03.0` in
kernel DMA domain 2; the boot-attachment quiesce/detach protocol is
the named Phase-34 carry. The roadmap's blk-provider application
chain (vblk claim → `virtio_blk` → `/dev/vda` → `vbridge` export →
D3 → `vfs` mount) stays K-parked run-ready as 33-K2 in
`kernel/logs/r33-k/NOTES.md`.

*Status (bookkeeping — Phase-38 38.5, 2026-09-22; normative text
unchanged):* the roadmap's Phase-38.4 doc row landed verbatim — the
**CRIT-DECAY (c) exception is recorded**: input and display are
**never exported back over the vsock/LDD surface**. The guest never
sees keystrokes or pixels it did not produce; there is no native
consumer for an exported display — VeridianOS's own UI surface is
the serial/`console` service and **COM1 stays the native UI surface
verbatim**, so an export door would publish into void. The exception
class is CRIT-DECAY **(c)** — *required for boot or recovery without
Linux present*: (c) is what forces the native `virtio_blk_driver` to
exist (recovery needs block I/O), but the boot/recovery *UI* without
Linux is serial — VeridianOS boots and recovers without a GPU
verbatim, so display/input never becomes (c)-required and the
function never migrates back. The security argument is the
boundary's own: per R-LDD-4 a compromised guest reaches its own
RAM, its `DmaDomain`, its vsock peer, and services it publishes —
an exported display or keystroke channel would hand it the host's
UI surface — a reach the LDD trust boundary never grants, so
input/display exfiltration stays outside it. R-LDD-1
adjacency: the GPU/input endpoints are claimed and passed through,
never driven natively — and never *consumed* natively either; the
TCG `virtio-gpu-pci`/`virtio-keyboard-pci`/`virtio-tablet-pci` legs
(38.2) exist to exercise the claim → cfg-shadow → BAR-mirror →
DMA-domain machinery on a second device class, **not to be served**
— no input/display export door was added this phase and none is
planned.

### R-LDD-7 — The CRIT-DECAY procedure (executable form)
For each function `F` published by an LDD (`blk`, `net`, …):
1. A conformance suite `F-CONF` exists *before* any second provider
   (BLK-CONF v1 in Phase 29 — step 29.2; NET-CONF v1 in Phase 34). The suite drives
   any registry-published `F` provider through the full wire contract
   and produces a verdict table.
2. A native provider is **authorised** for `F` iff its `F-CONF` verdict
   table is identical to the LDD provider's (timing rows excluded) —
   CRIT-DECAY (d) — or the architect records (a)/(b)/(c) with evidence.
3. Switching provider is a one-line change in the `init` boot manifest;
   the rest of the system observes no change (INV-SYM). Both providers
   stay buildable; the retired one remains the fixture.
4. CRIT-DECAY (b) bounds are declared per function *when a first-class
   deliverable depends on them*, not speculatively; measured numbers are
   recorded (Phase 33.6) but are not gates until a bound is declared.

### R-LDD-8 — One LDD until proven otherwise
A single LDD hosts all passed-through devices until Phase 35 proves
device re-provision across LDD death. Splitting into per-class LDDs is a
1.x topic (DQ-RM-2), not a Phase-28..42 deliverable.

### R-LDD-9 — Evidence honesty
Evidence classes follow R0_8 §10 conventions — **host-provable**,
**TCG-provable**, **hardware-gated** — with the roadmap's finer split
applied on top: nested-KVM legs (**K**) sit inside the hardware-gated
class between TCG and bare metal (**HW**); **H** is the host class. TCG
proves the emulated path; nested-KVM proves the SVM path on one vendor;
only bare-metal runs prove hardware. An LDD milestone is stated with its
evidence class (H/T/K/HW) and never promoted by a lower class. A parked
hardware-gated leg is recorded **K-pending** (or the owning class
pending), never absent. QEMU's own emulated devices passed through to
the guest (virtio-blk on `0000:00:03.0`, `e1000`, `virtio-gpu`) are
legitimate *mechanism* tests of passthrough; they say nothing about any
real silicon.

## 3. What the kernel gains and does not gain

Gains (mechanism, each an ABI amendment filed by its phase — the `SYS_*`
allocation is the amendment's, not this charter's):
- A door to map a claim-minted `IoMem` window into a `GuestMemory`
  (the `GMEM_MAP_IOMEM` door — Phase 32, amendment A-32-1).
- A door to force a resident vcpu to exit (the `VCPU_KICK` door —
  Phase 36, amendment A-36-1).
- MSI/MSI-X Interrupt caps for claimed devices and INTx
  trigger/polarity authoring (Phase 36, amendment A-36-2).
- Large `IoMem` windows / 2 MiB NPT leaves for GPU BARs (Phase 38).

Does not gain, ever: device models, virtqueues, PCI class knowledge
beyond ECAM/config-space reads for authoring, a Linux boot protocol, an
instruction decoder. The Phase-7-era in-kernel Linux-smoke device models
(`hypervisor-linux-smoke`, `guest-control`, embedded payload) are
**frozen now** and **removed in Phase 39**.

## 4. Consequences for the roadmap

Phases 28–42 (`PLAN-ROADMAP-PHASES-28-42.md`) are sequenced to make this
charter true in evidence: real `vmrun` from Ring 3 (29), Linux to `/init`
under a Ring-3 VMM (30), stock-virtio transport + `vbridge` (31),
passthrough (32), LDD `blk` passing BLK-CONF identically to the native
fixture (33), LDD `net` (34), lifecycle (35), interrupt doors (36),
hardware (37), GPU/input — applications — (38), then hardening, freeze,
matrix and 1.0 (39–42). On the merged tree the charter lands at 29.1
(this document) and BLK-CONF v1 at 29.2 — the roadmap's own Phase-28
deliverables our Phase 28 did not produce.

## 5. Open questions for ratification

| DQ | Question | Planning-lane default |
|---|---|---|
| DQ-LDD-1 | Is `vbridge`'s wire a frozen contract at R0.12 or a `vmm`-private protocol? | Frozen (versioned) — it crosses a trust boundary |
| DQ-LDD-2 | Does INV-PT-1 get a cheap kernel-side consistency check, or stay pure VMM obligation? | Pure obligation + conformance test; kernel check only if Phase-39 audit demands |
| DQ-LDD-3 | Is the native `virtio_blk_driver` kept buildable indefinitely as the recovery provider, or retired once an LDD-less recovery path exists? | Kept — CRIT-DECAY (c) |
| DQ-LDD-4 | Guest distribution: Buildroot only, or Alpine/Debian rootfs for the "apps" milestone (Phase 38)? | Buildroot for 28–37; decide at 38 entry |

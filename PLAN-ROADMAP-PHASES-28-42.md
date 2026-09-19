# PLAN-ROADMAP — Phases 28–42: from the claim model to the Linux Driver Domain (R0.8 → R0.14)

**Base:** `hoplite/parion-f1e092d0` @ `89e16f0` (Phase 27 — 27.1 disposition
(b), 27.3/27.4/27.6/27.7 landed; 27.2 not activated; 27.5 and the 27.6
bind/completion leg still open).
**Status of this document:** PROPOSED — a multi-phase direction for
architect ratification. Nothing here amends a ratified contract; every
contract change is named as an amendment the owning phase must file.
Per-phase `PLAN-PHASE28.md`… are derived from this document, one at a time,
at each phase's entry — this roadmap does not replace them.

---

## 0. Why this roadmap exists — the course correction

Phases 17–27 built the mechanism the project needs for *any* driver to live
outside Ring 0: `DmaDomain`, claim (`SYS_DEVICE_CLAIM`), DDENV, IRQ
authoring, the D3 service wire, and — in Phase 26/27 — a **native Rust
`virtio_blk_driver`** claiming `0000:00:03.0` and serving `blk`.

That native driver was the right *proof vehicle* for the claim model. It is
**not** the project's device strategy. `kernel/docs/ARCH-DECISION-2.md` is
explicit: *"Option 3 as mechanism, Option 2 as destination"* — Linux is
the mechanism that carries device functionality so the project does **not
write drivers** (and, secondarily, does not write applications). The
native `virtio_blk_driver` and the `e1000` stub therefore become
**conformance reference fixtures**, not the first two entries of a driver
zoo. From Phase 28 on:

> **R-RM-1 (proposed).** No new native device driver is authorised. Every
> new device class (net, storage beyond the reference fixture, USB, GPU,
> display, input, audio) is delivered by a **Linux Driver Domain (LDD)**
> — a Ring-3 VMM domain that claims the device through the *same*
> `SYS_DEVICE_CLAIM` / `DmaDomain` / Interrupt-cap path the native driver
> used (INV-SYM), runs a stock Linux kernel with that device passed
> through, and publishes the function back into the VeridianOS registry
> over the *same* service wire (`blk` = D3 today; `net` etc. to be
> ratified additively). Migration Linux→native for a function happens
> only under ARCH-DECISION-2 CRIT-DECAY (d) — a native implementation
> passing the same conformance suite — and is a manifest swap.

Everything below is sequenced to make that ruling *true in evidence*, then
to harden, freeze and release the kernel underneath it (R0.11 → R0.14).

### 0.1 What is already in hand (facts, `89e16f0`)

| Surface | State | Where |
|---|---|---|
| Claim model, DDENV, inventory publication, IRQ authoring (INTx, fail-closed) | code + TCG evidence | R0_8, Phases 24–27 |
| `blk` service on a claim'd domain, D3 read+write legs, `vfs` mounted through it | code + TCG evidence (`--intremap 0` posture) | Phase 27.4 |
| Real attach under interrupt remapping | **gated** (S5.1-IR, QEMU 6.2 DMAR scope bus `0xff` → SID out of table) | Phase 27.1 |
| Vm/Vcpu/GuestMemory objects, syscalls 50–59, teardown | code, CONFORMANT AS FIXED; **no real `vmrun`/`vmlaunch` runtime evidence from Ring 3** | R0_5 §7.5, Phase 14 |
| `vmm_smoke` Ring-3 skeleton (`VMM_AUTHORITY_SLOT`=32 via claim) | skeleton only | `vmm_smoke/` |
| In-kernel Linux smoke device models (PIT, ACPI-PM, UART, PIC, APIC MSR, `EVENTINJ` timer path) | exists under `hypervisor-linux-smoke`; **out of RING0_SCOPE** — must migrate to Ring 3 | `kernel/src/arch/x86_64/svm.rs` |
| Linux payload (`bzImage` 6.x + `initramfs.cpio`, Buildroot) | present in `kernel/payloads/linux/` — historical evidence: version banner, `/init` **not** reached | `docs/phase-11_5-linux-guest-payload.md`, HYPERVISOR_STATE |
| IOMMU (AMD-Vi + VT-d) contract paths | code; DTE/context/IOTLB/IR programming on real silicon **hardware-gated** | R0_6, R0_7, Phases 18/25/26 |
| Ring-3 ABI 0–79 | ratified-normative, **not frozen** (R0.12 pending) | R0_E1 |
| R0.9, R0.10 | CLOSED at the software/TCG boundary | RING0_ROADMAP tail |

### 0.2 Evidence classes used throughout

- **H** — host-provable (cargo tests, doctests, pure logic).
- **T** — TCG-provable (QEMU 6.2 sandbox; `--intremap 0` storage posture
  per Phase 26/27; TCG is never hardware evidence).
- **K** — KVM-gated (nested SVM on the AMD development box — needed for
  every real `vmrun`; I.3B HOLD stands; Intel KVM box not available).
- **HW** — hardware-gated, user-owned (bare-metal boot, AMD-Vi/VT-d
  programming, real PCI devices, GPU).

Each phase's exit criterion names the *minimum* class it must reach and
what stays gated. A phase never claims a higher class than it produced.

### 0.3 Gate map (R0.x) over the phases

```
28  R0.8 Track-E closure  ─┐
29  R0.3/R0.5 runtime       │  Track B (hypervisor) reopened, Ring-3 only
30  Ring-3 VMM core + Linux /init
31  Paravirtual transport   │
32  Passthrough mechanism   │  R0.8 completion (driver domains *and* VMM in Ring 3)
33  LDD blk provider (INV-SYM proven)
34  LDD net provider        │
35  Lifecycle under LDD     │
36  Interrupt door completion (MSI/MSI-X, vcpu kick)
37  Hardware campaign I (AMD)             R0.6 HW rows, R0.3 HW rows
38  GPU/display/input via LDD             "apps live in Linux" milestone
39  R0.11 security hardening + Ring-0 model removal (RING0_SCOPE)
40  R0.12 ABI + wire freeze
41  R0.13 multi-platform matrix (Intel VMX/VT-d)
42  R0.14 Kernel 1.0
```

---

## Phase 28 — Phase-27 closure, service conformance suite, LDD charter

**Track:** R0.8 Track-E (last native slice) + architecture record.
**Why now:** Phase 27 left three open edges (27.2 conditional attach, 27.5
service evidence closure, 27.6 bind/completion) and the project has no
executable definition of "the same conformance suite" that CRIT-DECAY (d)
and INV-SYM depend on. Without that suite the Linux pivot cannot be
*measured*, only asserted.

**Produces**
1. `docs/ring0/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` — the LDD charter:
   R-RM-1 above, the LDD trust class (guest-RAM TCB per R0_8 §7.3), the
   "stock Linux only" rule (no out-of-tree Linux kernel modules; guest
   side uses upstream virtio drivers; the only Linux-side code the
   project writes is a userland bridge daemon), and the CRIT-DECAY
   evaluation procedure per function.
2. **BLK-CONF v1** — `conformance/blk/` host + TCG harness driving any
   registry-published `blk` provider through the D3 contract: HELLO,
   ranges, chunk sizes, STORE/read-back, ERR taxonomy (`no-hello`,
   `unknown-op`, `oversized-range`, `device-io`), reconnect. Runs today
   against `virtio_blk_driver`; is the oracle for Phase 33.
3. 27.6 bind/completion leg on the production device: `INTERRUPT_BIND` →
   notify → `IRQ_ACK` on the claim-minted Interrupt cap for `0000:00:03.0`
   where the authoring verdict is `Authored{n}`; `Gated` on q35's GSI-11
   collision remains a documented refusal, not a failure.
4. 27.2 disposition: re-run intake under IR against a newer QEMU
   (≥ 9.x, built locally in the sandbox) to test whether the
   bus-`0xff` DMAR scope is a 6.2 artefact; record `(a)` real attach or
   `(b)` gate with the new evidence. **No `IR_TABLE_MAX_SID` widening
   without an R0_6 amendment.**
5. 27.5 closure ledger; `vfs` write-through decision (RO stays unless the
   D3 VFS ops are amended — amendment-class, not this phase).

**Steps**

| # | Step | Class |
|---|---|---|
| 28.1 | ARCH-DECISION-3 draft → architect ratification (rulings R-RM-1..n) | doc |
| 28.2 | BLK-CONF v1 harness, run against native provider, pinned expectations | H+T |
| 28.3 | IRQ bind/completion leg on production device, marker chain | T |
| 28.4 | Newer-QEMU intake under IR (`--intremap 1`), disposition | T |
| 28.5 | Phase-27 ledger closure, RING0_ROADMAP tail refresh | doc |

**Exit:** ARCH-DECISION-3 ratified; BLK-CONF green against the native
provider on H+T; 28.3 chain observed or refused-by-name; Phase 27 closed.
**Carries:** MSI/MSI-X, shared-IRQ (→ 36); real attach under IR on
hardware (→ 37).
**Out of scope:** any Linux/VMM code; any new native driver.

---

## Phase 29 — R0.5 runtime: a real `vmrun` from Ring 3

**Track:** B (hypervisor) reopened, Ring-3 only; R0.3 stabilisation.
**Why now:** every later phase runs Linux under a Ring-3 VMM. Today
`SYS_VCPU_RUN` has never executed a real guest instruction from Ring 3
(R0_5 §7.5 "host-gated"). This phase produces that evidence *before* a
VMM is built on top of it.

**Produces:** `vmm_smoke` grown into a bare-payload runner: a 4 KiB
16-bit/64-bit guest blob (`HLT`, `CPUID`, `OUT` to an intercepted port,
`WRMSR` to an intercepted MSR, an NPT-faulting access) loaded via
`GMEM_MAP`, executed with `VCPU_RUN`, each exit class observed with the
ratified `RDX/R8/R9` encoding, pause/resume, teardown.

**Steps**

| # | Step | Class |
|---|---|---|
| 29.1 | DQ-29-1: does QEMU 6.2 TCG expose SVM **with NPT** to the sandbox? If not, build QEMU ≥ 8.x locally (Phase 28.4 already needs it). Record the answer; if TCG cannot run NPT guests, every runtime step below is **K**. | T/K |
| 29.2 | Bare payload + loader in `vmm_smoke`; exit-class evidence matrix (`Halt`, `Cpuid`, `Io`, `Msr`, `Npf`, `ExternalInterrupt`) | T/K |
| 29.3 | Host-tick behaviour pin: a `VCPU_RUN` blocked in guest returns `ExternalInterrupt` on the host scheduler tick (this is the only preemption/timer path until Phase 36) | T/K |
| 29.4 | Defect sweep against R0_5 §7.5 deferrals hit at runtime (forced-exit doorbell stays deferred; quarantine-keeps-object semantics verified live) | T/K |
| 29.5 | KVM run on the AMD box via `tools/run-qemu-linux-kvm.sh --hypervisor-smoke` equivalent for the Ring-3 path; log archived under `kernel/logs/r29-*` | K |

**Exit:** a Ring-3 `vmm_smoke` runs the bare payload to `Halt` with every
exit class observed at least once, on **K** (mandatory) and **T** (if
DQ-29-1 allows). VMX runtime remains **HW/K-Intel gated** (→ 41).
**Out of scope:** Linux boot, device models, interrupts other than the
host tick.

---

## Phase 30 — Ring-3 VMM core: Linux reaches `/init` under a Ring-3 VMM

**Track:** B + R0.8 §7 (VMM Ring-3 model). This is the phase that moves
the device models out of Ring 0 *by re-implementing them where they
belong*, not by porting the kernel code.

**Design decisions (proposed rulings)**

- **R-30-1 x2APIC-only guest.** The VMM advertises x2APIC (CPUID.1:ECX[21])
  and *no* xAPIC MMIO window, and intercepts MSRs `0x800–0x8FF` plus
  `IA32_TSC_DEADLINE` (`0x6E0`). Reason: the ratified exit contract
  delivers no instruction length/decoded operand for `Npf` (R0_8 §7.1,
  "intentional"); MSR exits are fully decoded. This removes the need for
  any instruction decoder in the VMM. Linux boots x2APIC-only fine
  (`nox2apic` absent, `x2apic_phys`).
- **R-30-2 Timer.** Guest TSC-deadline is emulated: the VMM's control
  thread arms an IPC timeout (`ipc_timeout` exists) and injects the
  local-timer vector at the next exit; the host tick (29.3) bounds the
  injection latency. Good enough for `/init`; the vcpu-kick door is Phase
  36.
- **R-30-3 Legacy models.** PIT ch0 (Linux calibration path), RTC/CMOS
  reads, 16550 UART on `0x3F8` (guest console → registry `console`
  stream), PCI CF8/CFC config mechanism #1 with an empty bus. No PIC/
  IOAPIC: the VMM presents `noapic`-free but IOAPIC-less ACPI (MADT with
  x2APIC LAPIC entries only) — legacy IRQs are not needed until
  passthrough INTx (Phase 32/36 decides IOAPIC model vs MSI-only).
- **R-30-4 Boot protocol.** Linux x86 boot protocol: `bzImage` + initramfs
  + zero-page + e820 + cmdline into guest RAM, direct 64-bit entry is
  *not* used (no decompressor bypass) — the 16-bit/32-bit entry runs
  under the VMM unchanged. Payload stays the existing Buildroot pair;
  embedded-payload kernel feature is not used by the Ring-3 path.
- **R-30-5 Threading.** `vmm` = runner thread (blocks in `VCPU_RUN`) +
  control thread (IPC endpoints, timers, registry). Cross-thread state
  is a lock-free mailbox; the runner drains it after every exit.

**Steps**

| # | Step | Class |
|---|---|---|
| 30.1 | New component `vmm/` (replaces `vmm_smoke`), spawned via `spawn_driver_domain` with `VM_HOSTING` authority through the inventory's virtualization record (existing path) | H+T |
| 30.2 | Guest memory plan: 128 MiB from Untyped → Frames → `GMEM_MAP`; loader + zero-page; e820; cmdline `console=ttyS0 earlyprintk=serial nokaslr` | H+T/K |
| 30.3 | Models: UART, PIT, RTC, PCI CF8/CFC (empty), x2APIC MSR block, TSC-deadline | H (unit-tested models) + K |
| 30.4 | ACPI tables for the guest: RSDP/XSDT/FADT/MADT(x2APIC)/DSDT-minimal, generated at build time as data (no runtime ACPI compiler) | H |
| 30.5 | Linux boot to `VeridianOS Linux guest init reached` marker from `/init` (the Phase-11.5 marker) | K (T if DQ-29-1) |
| 30.6 | Kernel side: `hypervisor-linux-smoke` and in-kernel device models marked **frozen/deprecated** in RING0_COMPONENT_INVENTORY; no new code there; removal is Phase 39 | doc |
| 30.7 | Evidence + HYPERVISOR_STATE refresh (matrix rows: interrupt injection, APIC, timer now "Ring-3 VMM, K-evidenced") | doc |

**Exit:** the `/init` marker observed from a Linux guest run by the Ring-3
`vmm` on **K**; zero in-kernel device-model additions; 30.3 models
unit-tested on H.
**Risks:** SVM exit-storm cost under nested KVM (acceptable — this is
correctness, not performance); Linux calibration paths requiring HPET
(mitigate with `clocksource=tsc tsc=reliable` in cmdline, recorded as an
honesty row).
**Out of scope:** any device the guest can drive besides UART; SMP guest;
VMX.

---

## Phase 31 — Paravirtual transport: virtio-console + virtio-vsock and the guest bridge daemon

**Track:** B/E. **Why now:** the LDD needs a channel to *export* device
functions back to VeridianOS. The rule "no Linux drivers written" forces
this channel to be a **stock virtio device** the upstream kernel already
drives.

**Design decisions**

- **R-31-1 virtio-pci modern, MSI-X** as the emulated device transport
  (the guest sees a real PCI device on the VMM's CF8/CFC bus; BARs are
  VMM-backed GMEM frames; notifications are `Io`/`Npf` exits on a
  doorbell page — the doorbell is a *write to an unmapped GPA*, which is
  an `Npf` exit whose GPA is delivered, no decode needed). Interrupts
  are `VM_INJECT_INTERRUPT` of the guest-programmed MSI-X vector.
- **R-31-2 Guest-side code = one userland daemon** (`vbridge`, static,
  in the Buildroot initramfs) speaking AF_VSOCK to the VMM. It exposes
  Linux block/net/… devices to the VMM over a framed protocol; it is
  the only project-authored code inside Linux.
- **R-31-3 Model crates** implement `virtio-core` obligations (EN-03 no
  raw pointers, typed errors on guest input, no silent success; packed
  queues gated off) — the consumer contract already recorded in R0_8
  §7.2.

**Steps**

| # | Step | Class |
|---|---|---|
| 31.1 | virtio-pci transport model in `vmm/` (common cfg, notify, ISR, device cfg capabilities; split virtqueues over delegated guest frames) | H (virtqueue unit tests with hostile descriptors) |
| 31.2 | virtio-console device: guest `hvc0` ↔ VMM; replaces the UART as primary console | K |
| 31.3 | virtio-vsock device (CID 3 guest, host CID 2), stream sockets only | H+K |
| 31.4 | `vbridge` daemon in Buildroot; hello/version handshake over vsock; Buildroot config committed under `tools/linux-guest/` | K |
| 31.5 | Hostile-input suite: malformed descriptor chains, out-of-range GPAs, wrap-around — every case a typed error, never a VMM panic | H |

**Exit:** `vbridge` ↔ `vmm` round-trip message on **K**; 31.5 green on H.
**Out of scope:** any device function over the channel (that is 33/34).

---

## Phase 32 — Passthrough mechanism: a claimed PCI device inside a guest

**Track:** R0.8 completion (the VMM *is* a driver domain). This phase makes
INV-SYM literal: the `vmm` domain claims a device exactly as
`virtio_blk_driver` did, and hands it to the guest.

**Ring-0 amendments required (mechanism, not policy — filed by this phase)**

- **A-32-1 `SYS_GMEM_MAP_IOMEM`** (one row in the Provisional 70–79 block,
  e.g. 71): map a claim-minted `IoMem` window (`size_bits==12` pages,
  Phase-26 restriction stands) into guest physical space (NPT/EPT leaf,
  UC memory type, RW per IoMem rights). Ownership gate = the claiming
  domain; a window can be guest-mapped by at most one `GuestMemory`.
- **A-32-2 GPA-identity DMA invariant (INV-PT-1):** for a device attached
  to a `DmaDomain` owned by a VMM domain, the `DmaDomain` must contain
  exactly the guest-RAM mappings `iova == gpa` for frames present in the
  `GuestMemory`. Enforcement point: **Ring 3 VMM policy** (existing
  `SYS_DMA_MAP` with `iova=gpa`) + a Ring-0 *consistency check* only
  where it is cheap (a `DMA_MAP` whose Frame is not mapped in any
  `GuestMemory` of the same domain is still legal — the invariant is a
  VMM obligation recorded in the LDD charter, not a kernel gate). This is
  the honesty row: the VMM is in the guest-RAM TCB (R0_8 §7.3 stands).
- **A-32-3 IRQ forwarding:** claim-minted Interrupt cap → `INTERRUPT_BIND`
  (singleton) → notification to the `vmm` control thread → `VM_INJECT_
  INTERRUPT` of the guest's vector → guest EOI (x2APIC MSR exit) →
  `IRQ_ACK`. No new door; the IOAPIC question (INTx) is decided here:
  **the VMM models an IOAPIC** with one redirection entry per passed-
  through INTx line, so stock Linux PCI IRQ routing works unmodified.

**Steps**

| # | Step | Class |
|---|---|---|
| 32.1 | A-32-1 design note + R0_E1/R0_8 amendment text; kernel implementation behind `iommu`+`hypervisor`; H tests for ownership/exclusivity/rights | H |
| 32.2 | VMM: PCI passthrough device model (config-space shadow from ECAM read via the claim'd handle; BAR programming mirrored into `GMEM_MAP_IOMEM`; MSI-X table intercepted, INTx via IOAPIC model) | H+T |
| 32.3 | VMM: `DmaDomain` for the guest, `SYS_DMA_ATTACH_DEVICE`, identity-map all guest RAM at `GMEM_MAP` time (INV-PT-1) | T (`--intremap 0` posture, same as Phase 26/27) |
| 32.4 | A-32-3 chain with the Phase-28.3 Interrupt cap; guest EOI → `IRQ_ACK` ordering pinned | T/K |
| 32.5 | Bare-payload test guest (from Phase 29) pokes the passed-through virtio-blk's BAR and observes a real device register — passthrough proven without Linux | T/K |
| 32.6 | Kill switch: `DMA_DOMAIN_QUIESCE` + detach on guest teardown; window unmap ordering (IoMem unmap before Frame free — Phase-19 unmap-then-free discipline) | H+T |

**Exit:** a claimed `0000:00:03.0` is visible and readable from inside a
guest (32.5) with its DMA domain attached and INTx forwarded, on **T**
(IR-absent) and **K**; A-32-1 amendment ratified.
**Gated:** real IOMMU containment (`containment_confirmed=true`) → 37.
**Out of scope:** Linux driving the device (33); MSI/MSI-X *delivery from
real hardware* (36).

---

## Phase 33 — LDD `blk` provider: Linux drives the disk, VeridianOS mounts it (INV-SYM proven)

**Track:** R0.8 Track-E + ARCH-DECISION-2 CRIT-DECAY instrument.
**The milestone of the whole roadmap's first half.**

**Produces:** `vmm` claims `0000:00:03.0` (Phase 32), Linux's stock
`virtio_blk` drives it as `/dev/vda`, `vbridge` exports it over vsock,
and `vmm` publishes `blk` into the registry speaking **D3 unchanged**
(same wire codes, 48-byte chunks, same ERR taxonomy). `vfs` mounts it.
BLK-CONF v1 (Phase 28) runs against **both** providers; the boot manifest
selects one by a single line.

**Steps**

| # | Step | Class |
|---|---|---|
| 33.1 | `vbridge` block export: open `/dev/vdX` by PCI address (udev-free, sysfs walk), range read/write with bounded chunking mirroring D3 | K |
| 33.2 | `vmm` D3 provider thread over `DOMAIN_SERVICE_*` slots (the Phase-27.3 plumbing, unchanged) translating D3 ↔ vsock frames; ERR mapping table pinned (guest EIO → `device-io`, guest gone → `device-io` + service withdrawal) | H+K |
| 33.3 | BLK-CONF v1 against the LDD provider; diff of the two providers' verdict tables must be empty except timing rows | K |
| 33.4 | Manifest swap: `init` boot manifest chooses `blk.provider = native | ldd`; TCG sanity (native) + K sanity (ldd) both mount `vfs` | T+K |
| 33.5 | CRIT-DECAY record for `blk`: native passes (d) → migration authorised **in both directions**; the native driver is retained as the conformance fixture and the no-Linux recovery path (CRIT-DECAY (c)) | doc |
| 33.6 | Latency/throughput measurement (informational, not a gate): D3 request round-trip native vs LDD under K, recorded for the CRIT-DECAY (b) bound to be declared later | K |

**Exit:** BLK-CONF identical verdicts for both providers on **K**; `vfs`
read path served by Linux; manifest swap demonstrated. Under **T** the
LDD path is attempted only if DQ-29-1 allows; otherwise T keeps the native
posture and the ledger says so.
**Out of scope:** write-through in `vfs` (D3 VFS ops unchanged); other
device classes.

---

## Phase 34 — LDD `net` provider and the N1 frame-service contract

**Track:** Track-E, first *new* device class — delivered by Linux, per
R-RM-1. **No native NIC driver is written**; the `e1000` stub remains a
claim fixture only.

**Design decisions**

- **R-34-1 N1 contract (`shared/src/n1_contract.rs`, additive):** a
  frame-level service (`HELLO`, `TX_FRAME`, `RX_FRAME`, `LINK`, `ERR`) over
  Endpoint IPC with a shared-frame ring for payloads (Frame delegation,
  no new kernel type — the R0_8 §7.3 pattern). Ethernet frames only; no
  IP awareness in the contract.
- **R-34-2 Where TCP/IP lives:** in Linux. INV-POSIX keeps sockets out of
  the kernel; the roadmap keeps them out of *native userland* too until
  a consumer exists. Native components needing the network (registry
  remote, future updater) consume N1 frames via a thin `net` client or
  — preferably — run *inside* Linux. Recorded as a CRIT-DECAY (a)
  watch-item: if a security-critical native consumer appears, revisit.
- **R-34-3 Guest NIC = passthrough of the QEMU `e1000`/`virtio-net`
  endpoint** already claimable (Phase 26.8), driven by stock Linux.

**Steps**

| # | Step | Class |
|---|---|---|
| 34.1 | N1 contract + NET-CONF v1 harness (loopback provider on H; frame echo, MTU bounds, ERR taxonomy) | H |
| 34.2 | `vbridge` net export: AF_PACKET raw socket on the passed-through NIC; TX/RX over vsock; link state | K |
| 34.3 | `vmm` N1 provider thread; registry publication `net`; DOMAIN_SERVICE slot reuse or a second service band (additive slot_layout extension, disjointness pins) | H+K |
| 34.4 | NET-CONF against the LDD provider, QEMU user-net backend echo (`-netdev user` + guest ping/ARP visible at N1) | K |
| 34.5 | Native `netecho` conformance client (test-only, not a product) | H+K |

**Exit:** NET-CONF green against the LDD provider on **K**; N1 ratified
additively; zero native NIC code.
**Out of scope:** IP/TCP in native userland; Wi-Fi; multi-queue.

---

## Phase 35 — Lifecycle under live services: LDD death, quiesce, revoke, re-provision

**Track:** R0.8 §4 lifecycle + Phase-19/20 carry-overs.
**Why now:** two providers now hold real devices and have clients (`vfs`).
The claim model's typestate (GCP-6 indeterminate revoke, driver-death ↔
broker coupling) has only been exercised on a synthetic driver.

**Steps**

| # | Step | Class |
|---|---|---|
| 35.1 | Fault matrix: guest panic, `vbridge` exit, `vmm` runner-thread fault, `vmm` control-thread fault, SystemManager-initiated revoke — expected typestate path for each, pinned as markers | H+T+K |
| 35.2 | Service withdrawal semantics: `blk`/`net` registry entries withdrawn on provider death; `vfs` client observes `D3_OP_ERR device-io` then reconnect-or-fail policy (client-side, no wire change) | T+K |
| 35.3 | Device re-provision after LDD death: quiesce → detach → `IoMem` guest-unmap → revoke → reclaim → re-claim by a fresh `vmm` → Linux reboots and re-serves; `Failed`-needs-hardware-reset remains a named refusal on T | T+K |
| 35.4 | **G-19-1 reclaim thread** (R-20-1 ruling: dedicated reclaim context, IF=1) implemented — this is the `iommu-program`-adjacent phase the ruling pointed at | H+T |
| 35.5 | Teardown storms: N spawn/kill cycles under `-smp 4`; leak checks on Frames, IoMem windows, DmaDomain slots, Interrupt singletons | T |
| 35.6 | Deferred-teardown items from R0_5 §9 revisited live (live-`Vm`-count shutdown, cross-CPU `vmclear` doorbell stays Intel-gated) | K |

**Exit:** every row of 35.1 reaches its pinned terminal state on T (native
provider) and K (LDD); 35.5 leak-free over ≥ 50 cycles; G-19-1 closed.
**Out of scope:** hardware reset of a wedged device (HW, → 37).

---

## Phase 36 — Interrupt door completion: vcpu kick, MSI/MSI-X, trigger/polarity

**Track:** R0.8 §11 named deferrals + R0_5 §9.4 forced-exit deferral.
**Why now:** real NVMe/USB/GPU on hardware (37/38) are MSI/MSI-X devices;
and the timer-latency bound of R-30-2 is unacceptable for a GPU or a NIC
under load.

**Amendments filed**

- **A-36-1 `SYS_VCPU_KICK`** (row in 70–79 or reuse of a reserved DMA row
  is *not* allowed — new row): force a `VCPU_RUN` in progress to exit with
  a new class `Kick`; implemented as a cross-CPU IPI to the CPU running
  the vcpu (R0_10 cross-CPU protocol set; lock order verified) or a flag
  checked at the next exit if the vcpu is not resident. Closes the R0_8
  §7.1 item-4 "no async channel" limitation.
- **A-36-2 MSI/MSI-X door for claimed devices:** `SYS_INTERRUPT_*`
  extension so a claim'd device's MSI-X table entries map to Interrupt
  caps (one per vector, singleton rule per cap); message address/data
  authored by the kernel from the IR table where IR is armed (R0_6 §5.4)
  and refused fail-closed where IR is absent and the device could
  forge a vector (the G3-bypass honesty row). Under T (`--intremap 0`)
  this is *refused by name*, so T evidence stays INTx-only.
- **A-36-3 Trigger/polarity/destination control** for INTx (edge/level,
  active-low) authored from ACPI `_PRT`/MADT override data — needed on
  real boards; TCG q35 is edge/high.

**Steps**

| # | Step | Class |
|---|---|---|
| 36.1 | A-36-1 kernel + `vmm` use (timer injection latency drops to IPI latency); contract text; H tests for the resident/non-resident races | H+T+K |
| 36.2 | A-36-2 kernel side under `iommu`; refusal paths on T; delivery evidence deferred to 37 | H+T(refusal) |
| 36.3 | `vmm` MSI-X passthrough: guest MSI-X table writes → Interrupt cap bind per vector → inject | H+K |
| 36.4 | A-36-3 authoring from ACPI; verdict journal extended (`Authored{gsi, trigger, polarity}`) | H+T |
| 36.5 | R0_E1 / R0_8 amendment ratification cycle (architect) | doc |

**Exit:** A-36-1 live on K; A-36-2/3 code + refusal evidence on T;
amendments ratified. **Gated:** MSI delivery from real silicon → 37.

---

## Phase 37 — Hardware campaign I (AMD): bare-metal boot, AMD-Vi programming, first real device in an LDD

**Track:** R0.3 + R0.6 hardware rows; HARDWARE_SUPPORT_POLICY Tier
movement. **All evidence user-owned** (Ryzen 5 7500F platform; dev box is
Windows/WSL2 — bare-metal runs require a bootable USB/second disk; plan
the logistics first).

**Steps**

| # | Step | Class |
|---|---|---|
| 37.1 | Logistics + safety: UEFI boot media, serial-over-USB or UEFI console capture, IOMMU enabled in firmware, a *sacrificial* device to pass through (USB controller or a spare NVMe — never the boot disk) | doc |
| 37.2 | Bare-metal boot of VeridianOS (UEFI path), MADT/DMAR-equivalent (IVRS) parse, `boot_selftest` — first real-hardware log since Phase 7 SVM history | HW |
| 37.3 | AMD-Vi: DTE programming, IOTLB invalidation, IR table on real silicon; `containment_confirmed=true` path; fault injection via a deliberately unmapped DMA (device does DMA to an unmapped IOVA → fault surface `SYS_DMA_DOMAIN_GETFAULT`) | HW |
| 37.4 | `vmm` LDD with the sacrificial device passed through; Linux drives it (xHCI: a USB stick enumerates; or NVMe: `/dev/nvme0n1` appears); BLK-CONF over the LDD if NVMe | HW |
| 37.5 | MSI-X delivery (A-36-2) on real silicon | HW |
| 37.6 | HARDWARE_SUPPORT_POLICY: promote exactly what was run (one board, one firmware version, one device) — no Tier claim beyond that | doc |

**Exit:** 37.2–37.4 logs archived; IOMMU_STATE and HYPERVISOR_STATE
rewritten from evidence. If hardware is unavailable, the phase is
**parked, not skipped**, and 38 proceeds on the emulated leg only.
**Risks:** firmware quirks (IVRS, `_PRT`), no serial port on consumer
boards (USB debug class / UEFI console fallback), SVM disabled by
default in firmware.

---

## Phase 38 — GPU, display, input via the LDD: "applications live in Linux"

**Track:** the *apps* half of the Linux objective. VeridianOS never grows
a GPU driver, a compositor, a font stack or an input stack (INV-POSIX +
R-RM-1); Linux inside the LDD owns the display and runs applications.
VeridianOS's own UI surface stays the serial/`console` service.

**Steps**

| # | Step | Class |
|---|---|---|
| 38.1 | Emulated leg: QEMU `virtio-gpu-pci` + `virtio-keyboard/mouse` claimed by `vmm`, passed through; stock Linux `virtio_gpu`/`virtio_input` drive them; a Buildroot framebuffer console appears in the QEMU window | K (T if DQ-29-1) |
| 38.2 | Passthrough completeness for GPUs: 64-bit prefetchable BARs, VRAM-sized windows → A-32-1 relaxation of the `size_bits==12` window restriction **as an amendment** (large IoMem windows, 2 MiB NPT leaves), ROM BAR shadow | H+K |
| 38.3 | Hardware leg (RX 7600, Navi 33): full GPU + xHCI passthrough, `amdgpu` in the guest, display output on the physical monitor; HARDWARE_SUPPORT_POLICY Navi-33 policy row honoured (reset behaviour: no FLR-less re-provision claims) | HW |
| 38.4 | Input/display are **not** exported back over vsock — there is no native consumer; recorded as the CRIT-DECAY (c) exception: VeridianOS boots and recovers without a GPU (serial) | doc |
| 38.5 | User-visible deliverable: a Buildroot (or Alpine) userland with a terminal/desktop of the user's choice runs as "the apps layer"; image build recipe under `tools/linux-guest/` | K/HW |

**Exit:** 38.1 on K; 38.3 on HW when 37 has run; 38.2 amendment ratified.
**Out of scope:** GPU sharing between guests; native rendering of any kind;
audio (same pattern, deferred until a device is available).

---

## Phase 39 — R0.11 security hardening + Ring-0 device-model removal

**Track:** R0.11; RING0_SCOPE compliance. **Why now:** the attack surface
has a new shape — a whole Linux guest, driven by the network, sits behind
`vmm`'s exit handlers, virtqueue parsers and the passthrough window, and
the kernel still carries the Phase-7-era in-kernel device models.

**Steps**

| # | Step | Class |
|---|---|---|
| 39.1 | THREAT_MODEL refresh: LDD as an adversary (guest-RAM TCB honesty row; what a compromised guest *can* reach — its devices' DMA within its `DmaDomain`, its vsock peer — and what it cannot) | doc |
| 39.2 | External adversarial audit brief for: `vmm` exit dispatch, virtio-pci/virtqueue models, D3/N1 translation, `GMEM_MAP_IOMEM` + INV-PT-1, `VCPU_KICK` races, MSI-X table intercept | doc → HOLD/CONFORMANT cycle |
| 39.3 | Fuzz plan executed: D3, N1, vsock frames, virtqueue descriptors, PCI config writes — harnesses under `conformance/fuzz/`, corpus committed | H |
| 39.4 | **Remove** `hypervisor-linux-smoke`, `linux-guest-*`, `guest-control` in-kernel device models, embedded payload; `svm.rs`/`vmx.rs` shrink to R0_5 mechanism; RING0_COMPONENT_INVENTORY + UNSAFE_INVENTORY refreshed; TCB line count before/after recorded | H+T |
| 39.5 | F-22-12 residual (no gs-relative access in syscall-exit-window handlers) and F-22-1 (register-only replies) dispositioned | H |
| 39.6 | Fault-injection campaign on lifecycle (Phase 35 matrix under adversarial timing) | T+K |

**Exit:** audit CONFORMANT; in-kernel models gone; fuzzers green over a
committed corpus; Tier claims unchanged (R0.11 forbids Tier 1 claims by
itself).

---

## Phase 40 — R0.12: ABI and wire freeze

**Track:** R0.12 (needs C + E: R0.9/R0.10 closed; E complete after 33–36).

**Steps**

| # | Step | Class |
|---|---|---|
| 40.1 | Syscall table 0–79 final review: amendments A-20-1, ADR-0011 block, A-32-1, A-36-1/2/3 ratified into R0_E1; reserved rows 67–69 stay reserved | doc |
| 40.2 | Wire freeze: D3, N1, DDENV schema, `slot_layout` bands, vsock bridge protocol (`vbridge` v1) — version fields pinned; compatibility policy (`ABI_POLICY.md`): additive-only until 2.0, deprecation window | doc |
| 40.3 | `libveridian` wrapper-fidelity audit v2 (F-22-9 coverage deferral closed: every row has a wrapper and a doctest) | H |
| 40.4 | Freeze test: a pinned ABI snapshot (`docs/ring0/ABI-FREEZE-1.0.md`) + a CI check that any signature/discriminant change fails without an amendment file | H |
| 40.5 | Architect sign-off; RING0_ROADMAP R0.12 row CLOSED | doc |

**Exit:** ABI frozen with a CI guard; wire contracts versioned and frozen.

---

## Phase 41 — R0.13: multi-platform matrix (Intel VMX/EPT + VT-d runtime)

**Track:** R0.4 + R0.7 runtime rows + R0.13. **Everything Intel is
gated on an Intel host** (none in the project today — options: a rented
bare-metal Intel machine, or nested-VMX KVM in a cloud instance for the
K class; both are logistics decisions for the user).

**Steps**

| # | Step | Class |
|---|---|---|
| 41.1 | VMX runtime parity for `vmm`: bare payload (Phase 29) then Linux `/init` (Phase 30) under VMX; EPT identity DMA + VT-d attach (Phase 32) with `--intremap 1` on a newer QEMU and on hardware | K-Intel/HW-Intel |
| 41.2 | Cross-CPU `vmclear` doorbell (R0_5 §9 Intel deferral) | K-Intel |
| 41.3 | Regression matrix: {TCG, KVM-AMD, KVM-Intel, HW-AMD, HW-Intel} × {native blk, LDD blk, LDD net, lifecycle, IR posture} — a table with a log per cell or an explicit "not run" | mixed |
| 41.4 | I.3B multi-AP KVM evidence (the long-standing HOLD) re-attempted on both vendors | K |
| 41.5 | HARDWARE_SUPPORT_POLICY: Tier rows written from the matrix only | doc |

**Exit:** matrix published; every cell either evidenced or named
"not run — gated on X". No Tier 1 claim without both vendors on HW.

---

## Phase 42 — R0.14: Kernel 1.0 readiness

**Steps**

| # | Step | Class |
|---|---|---|
| 42.1 | Gate audit: every R0.x row CLOSED or explicitly carried into 1.x with a reason; KERNEL_INVARIANTS cross-checked against tests | doc+H |
| 42.2 | TCB statement: Ring-0 LoC/unsafe count, list of Ring-0 device knowledge (should be: PCI ECAM read, IOMMU, APIC/IOAPIC, timers, serial debug — nothing else) | doc |
| 42.3 | Release engineering: reproducible build of kernel + `init` + `vmm` + Linux guest image; signed artefacts; `tools/release.sh` | H |
| 42.4 | 1.0 boundary statement for users: what is supported (LDD on the evidenced matrix), what is experimental, what is refused | doc |
| 42.5 | Post-1.0 direction note: SharedFrame (GPA-scoped model access) as the first 1.x amendment candidate; multi-vCPU guests; audio; second LDD instance | doc |

**Exit:** Kernel 1.0 tagged; all claims traceable to a log or a test.

---

## Cross-cutting design questions to settle at Phase 28 entry

| DQ | Question | Default if unanswered |
|---|---|---|
| DQ-RM-1 | Sandbox QEMU 6.2 vs local ≥ 9.x build: which is the reference T environment from Phase 28 on? (affects 27.2 re-run, SVM/NPT-under-TCG, IR posture) | **ANSWERED (28.4 pre-run, `kernel/logs/r28-dq/NOTES.md`):** QEMU 9.2.0 built; it reproduces the 27.1 chains and the same `s5.1-ir` gate — the IOAPIC `bus=0xff` DMAR scope is structural in QEMU (`Q35_PSEUDO_BUS_PLATFORM`), so 27.2 stays (b) on any QEMU. **DQ-29-1:** TCG (6.2 and 9.2) exposes `svm`+`npt` but **not nRIP-save**; `svm.rs` refuses SVM guests without NRIPS (no byte-advance fallback) → Phases 29–33 runtime evidence is **K-only**; TCG keeps the IOMMU/claim/service legs and H keeps the models. |
| DQ-RM-2 | Single LDD (all devices in one Linux) vs per-device LDDs? | Single LDD until Phase 35 proves teardown; per-class split is a 1.x topic |
| DQ-RM-3 | vsock (needs guest `vhost_vsock`-free virtio-vsock — upstream, fine) vs virtio-console channels for `vbridge`? | vsock (multiplexed streams for free) |
| DQ-RM-4 | Does `vfs` gain write-through (D3 VFS ops amendment) in this roadmap? | No — VFS stays RO; the Linux side is where files are written |
| DQ-RM-5 | Guest memory size and hugepage strategy (128 MiB fine for `/init`; GPU/desktop needs GiBs and 2 MiB NPT leaves) | 128 MiB through Phase 34; 2 MiB leaves arrive with A-38-2 |
| DQ-RM-6 | Who owns the hardware campaign schedule (37/41)? | User; the roadmap parks, never skips |

## What this roadmap deliberately does not do

- Write any new native device driver (R-RM-1).
- Write Linux kernel code; only `vbridge` in userland (R-31-2).
- Put device models, virtqueues or PCI knowledge into Ring 0 beyond what
  R0_5/R0_6/R0_8 already ratified (RING0_SCOPE).
- Claim hardware support from TCG or KVM runs.
- Rewrite ratified contracts in place; every change is an amendment
  filed by the phase that needs it (A-32-1, A-36-1..3, A-38-2 named here).
- Replace the per-phase `PLAN-PHASE<N>.md` discipline — each phase still
  gets its own plan, rulings, ledger and sign-off.

# PLAN-PHASE32 — Passthrough mechanism: a claimed PCI device inside a guest

**Base:** Phase-31 closure commit (refreshed at entry — P32-R1).
**Track:** R0.8 completion (the VMM *is* a driver domain). Fifth phase of
`PLAN-ROADMAP-PHASES-28-42.md`.

**Why now:** Phases 30–31 give a `vmm` that boots stock Linux and talks
to it. The Linux Driver Domain thesis (R-RM-1, ARCH-DECISION-3) needs the
missing half: the `vmm` claims a device *exactly as `virtio_blk_driver`
did* (`SYS_DEVICE_CLAIM` → IoMem / Interrupt / `DEVICE_DMA` Authority /
device handle) and hands it to the guest — so that Phase 33 can let Linux
drive it. This phase is the **mechanism only**: a claimed
`0000:00:03.0` visible, readable and DMA-attached from inside a guest,
with INTx forwarded. No Linux driver runs against it yet (Phase 33).

**Evidence posture:** the mechanism has a rare property in this roadmap —
most of it is **T-evidenced**: claim, IoMem minting, `DmaDomain`
identity map, `DMA_ATTACH_DEVICE` (IR-absent, `--intremap 0`, the 26/27
posture) and the IRQ chain all run under TCG. Only the steps that enter
the guest (`GMEM_MAP_IOMEM` observed *from* the guest, guest EOI) are
**K**. The `s5.1-ir` gate (27.1) stays as documented: under IR the attach
does not happen and the phase records `attach=never` — HW is Phase 37.

**Produces:** A-32-1 (`SYS_GMEM_MAP_IOMEM`) and A-32-4 (config-space
door) ratified and implemented; INV-PT-1 enforced by the `vmm`; a PCI
passthrough device model (config-space shadow, BAR mirroring, INTx via an
IOAPIC model); the Phase-29 bare payload reading a real device register
through the guest's BAR; teardown ordering pinned.

Rulings are marked **PROPOSED** — planning lane; the architect ratifies.

## Normative inputs (binding)

- `docs/ring0/R0_8_DRIVER_DOMAINS.md` §1 (ownership gate; `retype→IoMem`
  over a declared window requires a live claim), §2 (claim resource set:
  IoMem per declared MMIO window, singleton Interrupt cap per IRQ source,
  `DEVICE_DMA` Authority, `VirtioDevice` device handle, claim anchor),
  §5 (singleton IRQ caps: `INTERRUPT_BIND`/`IRQ_ACK` fail closed on
  multi-line ranges), §7.3 (`SharedFrame` deferral; VMM in the guest-RAM
  TCB).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` rows 30 (`VSPACE_MAP_FRAME`
  accepts IoMem), 32/36 (bind/ack), 60–66 (DMA block; `DMA_MAP` is
  `RSI=iova, RDX=frame_cptr`; attach carries the device cptr in **R8**),
  70 (`SYS_DEVICE_CLAIM`), **71–79 reserved — "never allocate without an
  A-20-1 amendment"**.
- `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` R-LDD-5 (INV-PT-1:
  every frame at GPA `g` is at IOVA `g`; unmap-before-free), R-LDD-6
  (guest output is hostile).
- Phase-26/27 posture for `DMA_ATTACH_DEVICE` under TCG (`--intremap 0`;
  `s5.1-ir` gate under IR; `Q35_PSEUDO_BUS_PLATFORM=0xff` structural —
  `kernel/logs/r28-dq/NOTES.md`).
- `PLAN-PHASE29..31` — register door, `vmm`, virtio transport consumed
  as facts.

## Provisional-row allocation (proposed, cross-phase — resolves the 70–79 collisions)

Rows 71–79 are the only free Provisional rows and Phases 29, 30, 32, 36
each named "a row in 70–79". One allocation, filed here so no two phases
claim the same number; every row still needs its own A-20-1 amendment.

| Row | Name | Amendment | Phase | Note |
|---|---|---|---|---|
| 71 | `SYS_VCPU_REGS` | A-29-1 | 29 | RSI=dir (0=get,1=set), RDX=user ptr `VcpuRegs` — one row for both directions |
| 72 | `SYS_VCPU_SREGS` | A-30-1 | 30 | same shape, `VcpuSregs` (segments, GDTR/IDTR, CR0/3/4, EFER) |
| 73 | `SYS_GMEM_MAP_RANGE` | A-30-2 | 30 | CNode-walked bulk `GMEM_MAP` |
| 74 | `SYS_GMEM_MAP_IOMEM` | A-32-1 | 32 | this plan |
| 75 | `SYS_DEVICE_CFG` | A-32-4 | 32 | this plan (config-space door) |
| 76 | `SYS_VCPU_KICK` | A-36-1 | 36 | forced exit doorbell |
| 77–79 | reserved | — | — | untouched; 38/41 needs go through A-20-1 with a new table |

## Rulings

| ID | Ruling (PROPOSED) |
|---|---|
| P32-R1 | Enter only on a Phase-31 closure base; A-32-1 and A-32-4 amendment texts are **ratified before 32.1 implementation starts** (the row numbers above are proposals until then). |
| P32-R2 | **The `vmm` claims like any driver domain.** Its `DRIVER_DOMAINS` spec names the PCI record (ns=0, `0000:00:03.0`) in addition to the `VM_HOSTING` authority record; the kernel mints the same resource set it minted for `virtio_blk_driver` in Phase 26. No VMM-specific claim path, no "guest" flag on the record. |
| P32-R3 | **BARs are shadowed, never re-programmed on the real device.** The real BAR values are what the host (QEMU/firmware) programmed; the `vmm` reads them once (A-32-4), sizes them by the declared IoMem windows, and presents a *shadow* config space to the guest. When the guest writes a BAR, the `vmm` records the guest-chosen GPA and installs the IoMem window there with `SYS_GMEM_MAP_IOMEM` (A-32-1); a BAR rewrite unmaps first. The device's own decoder never changes → no host-side aliasing risk. |
| P32-R4 | **Config-space writes from the guest are filtered to a whitelist**: BARs (shadow only), `PCI_COMMAND` bits `IO\|MEM\|BME\|INTX_DISABLE` (mirrored to the device via A-32-4 write, which the kernel restricts to exactly those bits), MSI-X enable/mask bits (Phase 36 consumes them; here they are shadowed and *not* forwarded — INTx only), `PCI_STATUS` write-1-to-clear (ignored). Everything else (vendor/device/class/subsystem/capability pointers/BAR sizes) is read-only shadow. Any write outside the whitelist is dropped and counted (32.7 histogram). |
| P32-R5 | **INV-PT-1 is `vmm` policy with a cheap kernel consistency check** (roadmap A-32-2 kept): the `vmm` issues `SYS_DMA_MAP(iova=gpa)` for every guest-RAM frame *before* `SYS_DMA_ATTACH_DEVICE`, and `SYS_DMA_UNMAP` before `GMEM_UNMAP` before Frame free (R-LDD-5 order). The kernel does not gate on it; the phase adds a **host test** that the `vmm`'s own bookkeeping holds `dma_map == gmem_map` at attach time and a T assertion that `DMA_DOMAIN_GETFAULT` reports nothing during 32.5. The honesty row: the `vmm` is in the guest's DMA TCB (§7.3). |
| P32-R6 | **INTx via an IOAPIC model in the `vmm`** (roadmap A-32-3 kept). The guest sees a 24-pin IOAPIC at `0xFEC00000` declared in the MADT. Because `Npf` carries no write data, the IOAPIC page is **RAM-backed** (guest `IOREGSEL`/`IOWIN` writes land in memory, no exit) and the `vmm` reconstructs the redirection table from that page on every injection and on every EOI exit — the same technique as the MSI-X table in P31-R3; DQ-32-1 records the lag. No instruction decoder. Chain: Interrupt cap (28.3 singleton) → `INTERRUPT_BIND` to the control thread's Notification → `VM_INJECT_INTERRUPT(vector from RTE)` → guest EOI (x2APIC `EOI` MSR exit, `0x80B`) → `IRQ_ACK`. Level-triggered semantics: no re-injection until ACK; a second Notification before EOI is coalesced. |
| P32-R7 | **Passthrough is one device, one guest, exclusive.** A window can be guest-mapped by at most one `GuestMemory`; `GMEM_MAP_IOMEM` on an already-mapped IoMem fails typed. Multi-function and bridge devices are out of scope. |
| P32-R8 | Evidence classes stated per step; T results for the IR-absent posture are written as **T (IR-absent)**; under IR the attach records `attach=never gate=s5.1-ir` exactly as 27.1 did; a K result is never written as T or HW; `containment_confirmed` stays `false` until Phase 37. |

## Amendments named by this plan

| ID | Row | Content |
|---|---|---|
| **A-32-1 `SYS_GMEM_MAP_IOMEM`** | 74 | RDI=gmem_cptr, RSI=iomem_cptr, RDX=gpa, R10=perms (`GMAP_PERM_READ\|WRITE`, no EXEC). Maps the IoMem window (page-granular, `size_bits==12` pages — Phase-26 restriction) as NPT/EPT leaves with **UC** memory type; ownership gate = the IoMem's claim generation must be live and owned by the caller's root (same gate as row 3 retype→IoMem); exclusivity per P32-R7; `GMEM_UNMAP(gpa)` (row 55) removes it; teardown order in §9 gains "IoMem guest-unmaps before claim revoke". Returns `0`; typed `SYS_ERR_VM_*` for rights/ownership/exclusivity. |
| **A-32-4 `SYS_DEVICE_CFG`** | 75 | RDI=device_cptr (`VirtioDevice` handle — the pure device handle the claim mints), RSI=offset (dword-aligned, `< 0x1000`), RDX=dir (0=read, 1=write), R10=value. **Reads: any offset** of the claimed function's config space (the kernel already has the ECAM read machinery — `pci::ecam` in `kernel/src/main.rs`). **Writes: `PCI_COMMAND` masked to `IO\|MEM\|BME\|INTX_DISABLE` only**; all other offsets → typed refusal. Reason this is a kernel door and not an IoMem window: ECAM pages hold 4 KiB per *function* but the ECAM window is a single declared platform range covering all functions — an IoMem over it would leak the whole bus. Alternative rejected: a static config snapshot in the claim window (cannot follow `PCI_COMMAND`/status changes). |

A-32-2 (INV-PT-1) and A-32-3 (IRQ forwarding) from the roadmap need **no
row** — they are `vmm` obligations recorded in ARCH-DECISION-3 R-LDD-5
and R0_8 §5; this plan cites them as P32-R5/R6.

## Steps

| Step | Description | Doability | Depends on |
|---|---|---|---|
| 32.1 | **Amendment texts + kernel doors.** R0_E1 rows 74/75 + `shared/` constants + R0_5 §9 order note; kernel: `GuestMemory::map_iomem` (UC leaf via `Npt::map_4k` with the PAT/memory-type bits — verify the NPT builder exposes memory type; if not, that is a 32.1 sub-step, not a new object) with ownership+exclusivity gate; `SYS_DEVICE_CFG` over `pci::ecam` with the write mask. H tests: ownership (foreign root → refused), exclusivity (second gmem → refused), rights (no EXEC), write mask (`PCI_COMMAND` bit outside mask → refused; BAR write → refused). | H (+T smoke of the syscalls from `vmm_smoke`) | ratified A-32-1/4 |
| 32.2 | **Passthrough device model** in `vmm/src/pt/`: config-space shadow built from A-32-4 reads at claim time (header + capability list walk, MSI-X capability shadowed), BAR sizing from the declared IoMem windows (cross-checked against the size probe pattern in the shadow), guest BAR writes → `GMEM_MAP_IOMEM`/`GMEM_UNMAP` (P32-R3), write whitelist (P32-R4). Presented on the Phase-31 PCI bus as `00:03.0` (same BDF as host, for log symmetry). H tests: size-probe sequence (`0xFFFFFFFF` write/read-back), BAR relocation, whitelist. | H | 32.1 |
| 32.3 | **Guest `DmaDomain` + INV-PT-1.** `vmm` creates the `DmaDomain` from the claim's `DEVICE_DMA` Authority (row 60), identity-maps every guest-RAM frame (`DMA_MAP iova=gpa`, perms RW) at `GMEM_MAP` time, then `DMA_ATTACH_DEVICE`. H test on the bookkeeping (P32-R5); T: attach succeeds under `--intremap 0`, `DMA_DOMAIN_GETFAULT` = none; under IR: `attach=never gate=s5.1-ir` recorded, steps 32.4–32.5 marked gated for that run. | H + **T (IR-absent)** | 32.2, Phase-31 `GuestMem` |
| 32.4 | **IRQ chain** (P32-R6): IOAPIC model + MADT entry (Phase-30 ACPI data gains the IOAPIC + an interrupt-source-override for the device's INTx pin/line — the 27.6 ECAM-probed pin/line is the source of truth), Interrupt cap bind on the control thread, injection on Notification, EOI-exit → `IRQ_ACK` ordering pinned by a log marker pair `irq inject@N` / `irq ack@N`. T: the 28.3 fixture IRQ (isa-serial) drives the chain without a guest (control thread only); K: with the guest. | T (chain) / K (guest EOI) | 32.3, Phase-28.3 |
| 32.5 | **Passthrough proven without Linux.** The Phase-29 bare payload (extended, still data) reads the passed-through virtio-blk's BAR0 (`device_feature`/`device_status` dwords of the common cfg) at the guest-chosen BAR GPA and writes the values to a port the `vmm` logs; the `vmm` compares against its own A-32-4/IoMem view. Exit criterion of the phase. | **K** | 32.2–32.4 |
| 32.6 | **Teardown / kill switch.** On guest stop: `DMA_DOMAIN_QUIESCE` → `DMA_DETACH_DEVICE` → `DMA_UNMAP` all → `GMEM_UNMAP` (IoMem first, then RAM) → Frame free → claim anchor revoke. H test on the order (a mocked syscall log asserts the sequence); T: the sequence runs and a re-claim of `00:03.0` by a fresh `vmm` succeeds (GCP-6: no `RevokeIndeterminate`). | H + T |32.3 |
| 32.7 | **Evidence + docs.** T logs (`kernel/logs/r32-*`, both IR postures), K log of 32.5, config-write-drop histogram, R0_8 §2 gains the "VMM as claimant" example, `HYPERVISOR_STATE.md` passthrough section, ARCH-DECISION-3 R-LDD-5 → "enforced by `vmm` since Phase 32". | doc | 32.5, 32.6 |
| 32-rev | Review: UC memory type actually set in the NPT leaf (dump under K); every guest config write in the histogram is in the whitelist or counted; `git diff --stat kernel/` limited to the two doors + tests (P30-R2 with the two named exceptions). | — | 32.7 |

## Carries — open deferrals + findings dispositioned

| Item | Source | Disposition here |
|---|---|---|
| `s5.1-ir` gate (IOAPIC sid > `IR_TABLE_MAX_SID`) | 27.1 / 28.4 | unchanged; 32.3 records `attach=never` under IR; no widening of `IR_TABLE_MAX_SID` without an R0_6 amendment (Phase 37 decides on HW) |
| `containment_confirmed` | P26 | stays `false`; T cannot prove IOMMU containment → Phase 37 |
| MSI/MSI-X delivery from real hardware | roadmap | Phase 36; here MSI-X is shadowed and unused |
| `SharedFrame` deferral | R0_8 §7.3 | stands; the `vmm` maps guest RAM into the `DmaDomain` from its own Frames |
| Roadmap "config-space shadow from ECAM read via the claim'd handle" | PLAN-ROADMAP 32.2 | needs a door → A-32-4 (the claim window has no config-space object today) |
| Roadmap "IOAPIC model" | PLAN-ROADMAP A-32-3 | kept, but RAM-backed (no decoder) — P32-R6 |
| Row collisions in 70–79 | PLAN-PHASE29/30/roadmap | resolved by the allocation table above (proposal) |

## Design questions (provisional)

- **DQ-32-1 IOAPIC RTE observation lag.** RAM-backed `IOWIN` means a
  guest RTE rewrite is seen at the next injection/EOI. Linux programs
  RTEs at `request_irq` before unmasking, so the boot path is safe; a
  guest that re-routes a live IRQ sees one injection on the old vector.
  Acceptable for the mechanism phase; Phase 36 may add a re-read on
  `IOREGSEL`-page write via a write-protected page + `Npf` (GPA suffices
  to know *a* register was touched — re-read whole table).
- **DQ-32-2 UC memory type in the NPT.** `svm.rs` programs a fixed guest
  PAT (`DEFAULT_PAT = 0x0007_0406_0007_0406`, the Linux default) and the
  NPT leaf builder has no memory-type parameter (no PCD/PWT/PAT bits
  named in `svm.rs`). Under SVM the effective type is the combination of
  guest PAT and host (nested) page attributes, so `map_iomem` must set
  PCD\|PWT (host-PAT index UC) on the leaf — a kernel change inside the
  A-32-1 scope. Verify under K by reading the leaf back (32-rev).
- **DQ-32-3 Which device.** `virtio-blk-pci` at `00:03.0` is the only
  claimable PCI record in the TCG profile; it is also the device
  `virtio_blk_driver` (the Phase-27 `blk` provider) claims. The T profile
  for Phase 32 therefore does **not** stage `virtio_blk_driver.elf` (the
  claim is exclusive — `SYS_ERR_DEVICE_CLAIMED` otherwise); the two
  cannot coexist until Phase 33 makes the LDD the `blk` provider.
- **DQ-32-4 A-32-4 write mask breadth.** `INTX_DISABLE` is needed so the
  guest can quiesce the line; `BME` so DMA can be gated by the guest as
  Linux expects. Anything else (e.g. `PCI_CACHE_LINE_SIZE`, `LATENCY`)
  stays shadow-only until a Linux driver demonstrably needs it (Phase 33
  histogram).

## Out of scope

Linux driving the device (Phase 33); MSI/MSI-X from real hardware (36);
IOMMU containment proof (37); multi-function/bridges/SR-IOV; hot-unplug
from the guest's view (guest sees the device vanish only at VM teardown);
Intel/VMX (41); TCG runtime for guest steps (refused by ruling).

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| — | (plan draft — no implementation rows) | — | — |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase32: PLAN-PHASE32 draft` |
| ARCHITECT (A-32-1/A-32-4 + row allocation table) | — |
| RE-REVIEWER | — |

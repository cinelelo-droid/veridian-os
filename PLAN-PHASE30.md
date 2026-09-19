# PLAN-PHASE30 — Ring-3 VMM core: Linux reaches `/init` under a Ring-3 VMM (Track B, R0.8 §7)

**Base:** Phase-29 closure commit (refreshed at entry — P30-R1).
**Track:** B (hypervisor) + R0.8 §7 (VMM Ring-3 model). Third phase of
`PLAN-ROADMAP-PHASES-28-42.md`; first phase in which a *component*, not
the kernel, runs Linux.

**Why now:** Phase 29 leaves `SYS_VCPU_RUN` executing a bare 4 KiB payload
from Ring 3 with every exit class evidenced on K. Nothing above it exists:
the only Linux boot in the tree is the Phase-7/11.5 in-kernel smoke
(`svm.rs::SvmLinuxGuest` + in-kernel PIT/ACPI-PM/UART/APIC models behind
`hypervisor-linux-smoke`), which ARCH-DECISION-3 §3 freezes. Phase 30
re-creates that boot *outside* Ring 0 — the same Buildroot payload, the
same `/init` marker — and proves that no device model, boot protocol or
decoder is needed in the kernel to run Linux. Phases 31–38 (virtio
transport, passthrough, LDD providers) all build on this `vmm`.

**Evidence posture (unchanged from 28.4/29):** TCG has no nRIP-save, so
every step that enters the guest is **class K** (nested KVM, AMD box,
`tools/run-qemu-linux-kvm.sh`-style profile). TCG contributes the
fail-closed refusal of the `vmm` (P29-R3 path) and H the model/loader
unit tests. No TCG-only fallback is authorised (P28 DQ-28-4).

**Produces:** new component `vmm/` (Ring-3, spawned as a driver domain
with `VM_HOSTING` authority), a Linux x86 boot-protocol loader, six
port-I/O device models + the x2APIC MSR block + TSC-deadline, guest ACPI
tables as build-time data, the `/init` marker observed on K, and the
in-kernel smoke models recorded as frozen in the component inventory.

Rulings are marked **PROPOSED** — planning lane; the architect ratifies.

## Normative inputs (binding)

- `docs/ring0/R0_8_DRIVER_DOMAINS.md` §7 — VMM Ring-3 model: `VCPU_RUN`
  blocks the runner thread; `Npf` carries **no instruction length and no
  decoded operand** ("intentional", §7.1) — this single fact drives
  R-30-1/R-30-3 (no guest MMIO the VMM must emulate).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` rows 50–59 + the Phase-29
  Provisional row(s) of A-29-1. No new rows without an amendment.
- `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` §2/§9 (object model,
  teardown ordering, currency records).
- `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` §3 (kernel gains no
  device model / boot protocol / decoder), §4 (stock Linux — the payload
  is the unmodified pair in `kernel/payloads/linux/` — checked at
  planning time: Alpine `linux-virt` **6.6.14**, boot protocol **2.15**
  (`HdrS`, `code32_start=0x100000`, `xloadflags=0x3b` incl.
  `XLF_KERNEL_64|CAN_BE_LOADED_ABOVE_4G`, relocatable), *not* Buildroot
  as `docs/phase-11_5-linux-guest-payload.md` describes; the doc is
  corrected in 30.7).
- `PLAN-PHASE29.md` — the exit encoding, the register door (A-29-1) and
  the host-tick pin are consumed as facts here.
- `shared/src/slot_layout.rs` — additive only; `vmm` gets its own slot
  band constant(s), never a reuse of `vmm_smoke`'s.

## Rulings

| ID | Ruling (PROPOSED) |
|---|---|
| P30-R1 | Enter only on a Phase-29 closure base with A-29-1 ratified and K-evidenced (RIP advance after `Io`/`Msr`/`Cpuid` works from Ring 3). Without it 30.5 cannot start. |
| P30-R2 | **Zero Ring-0 additions.** No device model, ACPI table, boot-protocol code, instruction decoder or Linux-specific branch enters `kernel/`. Any exit the `vmm` cannot handle is a `vmm` bug, never a kernel feature request — except through an amendment row named in this plan (A-30-1, A-30-2). |
| P30-R3 | **x2APIC-only guest, no MMIO surface at all** (roadmap R-30-1 kept). CPUID.1:ECX[21]=1, no xAPIC MMIO, no HPET, no IOAPIC; MSRs `0x800–0x8FF` + `IA32_TSC_DEADLINE (0x6E0)` intercepted. Any `Npf` outside guest RAM is a fatal guest fault logged with the GPA (there is nothing to decode). |
| P30-R4 | **Boot entry is the 32-bit protected-mode entry (`code32_start`), not the 16-bit real-mode entry.** Correction to roadmap R-30-4: the 16-bit `bzImage` setup code performs BIOS `int 10h/15h/16h` calls (e820, video, keyboard) and the `vmm` ships no BIOS — so the VMM fills the zero-page itself (setup header copied from the image, `type_of_loader=0xFF`, `loadflags|=CAN_USE_HEAP\|KEEP_SEGMENTS`, e820 map, cmdline pointer, initramfs `ramdisk_image/size`) and enters at `code32_start` with `RSI = zero-page GPA`, CR0.PE=1, paging off, flat GDT. The in-image decompressor still runs (no "decompressor bypass"). This is the kvmtool/Firecracker entry and requires **A-30-1** (below). |
| P30-R5 | **Legacy models are port-I/O only** (roadmap R-30-3 kept): 16550 UART @`0x3F8` (+IRQ4 unused — polled console until Phase 36), PIT ch0/ch2 (`0x40–0x43`, `0x61` bit 5 for the Linux `pit_calibrate` path), RTC/CMOS (`0x70/0x71`, read-only), PCI CF8/CFC with an empty bus, port `0x80` POST sink, `0xCF9` reset → `Shutdown`. Anything else: `in` returns `0xFF…`, `out` is ignored and *counted* (30.7 reports the histogram). |
| P30-R6 | **Timer** (roadmap R-30-2 kept): TSC-deadline emulated by the control thread arming a `SYS_RECV` timeout (row 2, R15 deadline) and depositing the local-timer vector; the runner injects via `SYS_VM_INJECT_INTERRUPT` after the next exit. The host tick (29.4) bounds injection latency. No vcpu-kick door in this phase (Phase 36). |
| P30-R7 | **Threading** (roadmap R-30-5 kept): runner thread (blocks in `VCPU_RUN`) + control thread (`SYS_TCB_CREATE`, row 19); cross-thread state is a lock-free mailbox drained by the runner after every exit. |
| P30-R8 | **Guest memory is one contiguous GPA range [0, 128 MiB)** plus the zero-page/cmdline/GDT below 1 MiB inside it; no memory hole, no MMIO window, e820 = one `RAM` entry + reserved `[0xF0000, 0x100000)` for the ACPI tables. |
| P30-R9 | Evidence classes stated per step; a K result is never written as T or HW. The TCG run of `vmm` must fail closed at 30.5 with the P29-R3 capability error and *no* guest instruction executed. |

## Amendments named by this plan (ratification required before the step that consumes them)

| ID | Consumed by | Content |
|---|---|---|
| **A-30-1 — extend the guest register door** (proposed row 72 `SYS_VCPU_SREGS`; allocation table in `PLAN-PHASE32.md`) | 30.2 | A-29-1's `SYS_VCPU_SET_REGS/GET_REGS` struct covers `RIP,RAX,RBX,RCX,RDX,RFLAGS` only; a 32-bit entry needs `RSI,RSP,RBP,RDI` plus **sregs** (`CS,DS,ES,SS,FS,GS` selector/base/limit/attr, `GDTR`, `IDTR`), `CR0,CR3,CR4,EFER`. Proposal: a second struct + row pair `SYS_VCPU_SET_SREGS/GET_SREGS` in the same Provisional block, validated while not run-latched; the kernel copies fields into the VMCB verbatim after range checks (`CR0/CR4/EFER` reserved bits, canonical bases) — no semantic interpretation. Alternative rejected: encoding the state as a guest blob the kernel parses (that is a boot protocol in Ring 0 — P30-R2). |
| **A-30-2 — bulk guest RAM** (proposed row 73 `SYS_GMEM_MAP_RANGE`; allocation table in `PLAN-PHASE32.md`) | 30.2 | 128 MiB via 4 KiB `SYS_GMEM_MAP` = 32 768 Frame caps + 32 768 calls; the radix-12 CNode has 4 096 slots (cf. F-28-2). Proposal, in order of preference: (i) if `SYS_RETYPE` can already produce 2 MiB Frames and `GMEM_MAP` maps them as one NPT PDE → 64 caps, **no ABI change** (verify first — DQ-30-1); (ii) otherwise `SYS_GMEM_MAP_RANGE(gmem, frame_cnode, first_slot, count, gpa, perms)` walking a caller-owned CNode; (iii) otherwise a `vmm` second-level CNode and a 32 768-call loop (slow, no amendment — recorded as an honesty row). |

## Steps

| Step | Description | Doability | Depends on |
|---|---|---|---|
| 30.1 | **Component `vmm/`** (new crate; `vmm_smoke` stays as the Phase-29 fixture and is retired in 30.6). Spawned via `DRIVER_DOMAINS` spec with the `VM_HOSTING` authority record (ns=2,id=0 — existing path, cptr 32). Two threads (P30-R7); registry publication `vmm` (control endpoint) so 30.7 tooling can query state. Fail-closed startup: no authority → named exit. | H (spawn/registry under TCG) | Phase-29 base |
| 30.2 | **Guest RAM + loader.** Untyped → Frames → `GMEM_MAP` per A-30-2 outcome; copy `bzImage` (protected-mode part at `0x100000`), `initramfs.cpio` (top of RAM, page-aligned), cmdline `console=ttyS0 earlyprintk=serial,ttyS0 nokaslr clocksource=tsc tsc=reliable` at `0x20000`, zero-page at `0x10000`, flat GDT at `0x500`; set regs/sregs via A-29-1 + A-30-1. Payload delivered to the `vmm` as initramfs members (`bzImage`, `initramfs.cpio` — the `--with-payload` staging of `run-qemu-linux-kvm.sh`), **not** via the `embedded-payload` kernel feature. | H (loader unit-tested against the real header on host) + K | A-29-1, A-30-1, A-30-2 |
| 30.3 | **Models** (P30-R5) as a `vmm/src/model/` module set with a pure `fn io(port, size, write, value) -> Option<u64>` surface, unit-tested on host with recorded Linux I/O traces from the Phase-11.5 in-kernel smoke logs (they are the oracle: same payload, same ports). x2APIC MSR block + `IA32_TSC_DEADLINE` + `IA32_APIC_BASE` (x2APIC enable bit accepted, xAPIC mode refused → fatal). CPUID: pass-through host leaves masked to a fixed profile (no VMX/SVM/x2APIC-absent bits leak; `hypervisor` bit set). | H | — |
| 30.4 | **Guest ACPI as data.** RSDP/XSDT/FADT(HW-reduced, no PM timer — TSC only)/MADT(one x2APIC LAPIC entry, no IOAPIC)/minimal DSDT built by a host `build.rs` from a table definition in the crate (no runtime AML compiler), placed at `0xF0000`, RSDP pointer in the zero-page `acpi_rsdp_addr`. | H | — |
| 30.5 | **Boot to marker on K.** `vmm` runs the payload; `[VMM] guest console: … VeridianOS Linux guest init reached` (the Phase-11.5 marker) observed; run continues until `/init` halts → `Shutdown` → teardown per §9. TCG leg: same profile under TCG must print the P29-R3 refusal and exit without entering. | **K** (T = refusal only) | 30.1–30.4 |
| 30.6 | **Freeze the in-kernel path.** `RING0_COMPONENT_INVENTORY`: `hypervisor-linux-smoke`, `SvmLinuxGuest`, in-kernel PIT/ACPI-PM/UART/APIC models → **frozen/deprecated, removal Phase 39**; `vmm_smoke` → retired (kept compiling as the 29 fixture). No code change in `svm.rs`. | doc | 30.5 |
| 30.7 | **Evidence + HYPERVISOR_STATE.** K logs under `kernel/logs/r30-*` (boot log, exit-class histogram, unhandled-port histogram, wall-clock to marker); `HYPERVISOR_STATE.md` rows "interrupt injection / APIC / timer" → "Ring-3 VMM, K-evidenced"; honesty rows for `clocksource=tsc tsc=reliable` and for A-30-2 (iii) if taken. | doc | 30.5 |
| 30-rev | Review: every guest-visible number (e820, MADT, CPUID profile) vs the Linux boot protocol spec (`Documentation/arch/x86/boot.rst`) and ACPI 6.x; P30-R2 grep gate (`git diff --stat kernel/` must be doc-only). | — | 30.7 |

## Carries — open deferrals + findings dispositioned

| Item | Source | Disposition here |
|---|---|---|
| Roadmap R-30-4 (16-bit entry) | PLAN-ROADMAP | **superseded** by P30-R4 (32-bit entry; no BIOS in the `vmm`) |
| "Buildroot pair" wording (roadmap, `docs/phase-11_5-*`) | P11.5 | payload is Alpine `linux-virt` 6.6.14 + a hand-made initramfs; wording corrected in 30.7; the `-virt` flavour already carries virtio-pci/vsock (needed by Phase 31 — confirm via `/proc/config.gz` at 30.5) |
| A-29-1 6-register struct | PLAN-PHASE29 | insufficient for a protected-mode entry → A-30-1 |
| F-28-2 agent-4 slot overflow | PLAN-PHASE28 | not on this path (`vmm` spawns via `DRIVER_DOMAINS`, idx 5–8 band), but the same radix-12 budget motivates A-30-2 |
| Forced-exit doorbell (`SYS_VCPU_KICK`) | R0_8 §7.1 item 4 | still deferred → Phase 36; P30-R6 lives with tick-bounded latency |
| G-19-2b NPT shootdown | P19 | single vcpu, mappings established before first entry → not needed; → Phase 37 |
| In-kernel smoke models | P7 | frozen here (30.6), removed Phase 39 |
| Guest console as a registry `console` stream | roadmap R-30-3 | deferred to Phase 31 (virtio-console); Phase 30 mirrors the UART to the host serial log only |

## Design questions (provisional)

- **DQ-30-1 Large frames — ANSWERED (planning pre-read, `89e16f0`).**
  No: `cap/space.rs` refuses Frame retype with `size_bits != 12` and
  `count != 1` ("Frame retype expects size_bits=12" / "supports count=1
  only"); `GuestMemory::map` calls `Npt::map_4k`/`Ept::map_4k` only
  (`vm.rs`). A-30-2 (i) is therefore **not available** without a Frame
  object change; the plan defaults to (ii) `SYS_GMEM_MAP_RANGE` walking a
  caller-owned CNode of 4 KiB frames (the kernel already has
  `Npt::map_range_4k` as the internal helper), with (iii) as the
  no-amendment fallback. Either way the `vmm` needs a second-level CNode
  for ≥32 768 Frame caps — that CNode is a 30.1 deliverable.
- **DQ-30-2 Where the guest console goes.** Serial-log mirror (`[VMM]`
  prefix) is enough for the marker; a registry stream (`console`) is a
  Phase-31 transport question. Default: mirror only.
- **DQ-30-3 PIT necessity.** With `tsc=reliable` Linux may skip
  `pit_calibrate`; the PIT model stays (P30-R5) because `i8253` probing
  still touches `0x43/0x61` at boot; if the 30.7 histogram shows zero PIT
  I/O, 30-rev may demote the model to "counted, not modelled".
- **DQ-30-4 Two threads vs one.** If the control thread's only duty is
  the TSC-deadline timeout, a single runner that re-arms deadlines by
  bounding `VCPU_RUN` with the host tick (29.4) may suffice. Default:
  two threads (P30-R7) — Phase 31 needs the control thread for virtio
  queues anyway.

## Out of scope

Any device the guest can drive besides the UART; virtio (Phase 31);
passthrough (Phase 32); SMP guest; VMX; guest MMIO of any kind (P30-R3);
IOAPIC/PIC; `SYS_VCPU_KICK`; removing the in-kernel smoke (Phase 39);
TCG runtime (refused by ruling).

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| — | (plan draft — no implementation rows) | — | — |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase30: PLAN-PHASE30 draft` |
| ARCHITECT (rulings + A-30-1/A-30-2 acceptance) | — |
| RE-REVIEWER | — |

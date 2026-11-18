//! Kernel syscall ABI — the component ABI dispatch surface.
//!
//! **UNSTABLE (ARCH-DECISION-2 §5):** this ABI is explicitly unstable; no
//! stability promise before Phase 8/9. It is designed for three consumers
//! (VMM, native drivers, native apps). INV-POSIX (§4): POSIX verbs live
//! only in user-space libraries — enforced by the `abi_gates` host tests.
//! Components are spawned by `consume()` at boot, never by a syscall
//! (there is no SYS_SPAWN). The user-space contract twin is
//! `shared/src/syscall_abi.rs` — the drift gate keeps both in sync.

use spin::Mutex;

/// System Call Numbers
pub const SYS_YIELD: u64 = 0;
pub const SYS_SEND: u64 = 1;
pub const SYS_RECV: u64 = 2;
pub const SYS_RETYPE: u64 = 3;
pub const SYS_PRINT: u64 = 4; // Temporary for testing
pub const SYS_THREAD_ID: u64 = 5;
pub const SYS_THREAD_ARG0: u64 = 6;
pub const SYS_CNODE_COPY: u64 = 7;
pub const SYS_FRAME_MAP: u64 = 8;
pub const SYS_FRAME_UNMAP: u64 = 9;
pub const SYS_FRAME_PROTECT: u64 = 10;
pub const SYS_CSPACE_ROOT_RADIX: u64 = 11;
pub const SYS_TCB_BIND_CURRENT: u64 = 12;
pub const SYS_TCB_SET_PRIORITY: u64 = 13;
pub const SYS_TCB_BIND_THREAD: u64 = 14;
pub const SYS_TCB_SUSPEND: u64 = 15;
pub const SYS_TCB_RESUME: u64 = 16;
pub const SYS_TCB_CONFIGURE: u64 = 17;
pub const SYS_TCB_START: u64 = 18;
pub const SYS_TCB_CREATE: u64 = 19;
pub const SYS_TCB_DELETE: u64 = 20;
pub const SYS_CNODE_MINT: u64 = 21;
pub const SYS_CNODE_MOVE: u64 = 22;
pub const SYS_CNODE_REVOKE: u64 = 23;
pub const SYS_SIGNAL: u64 = 24;
pub const SYS_WAIT: u64 = 25;
pub const SYS_TCB_SET_FAULT_HANDLER: u64 = 26;
pub const SYS_TCB_FAULT_REPLY: u64 = 27;
pub const SYS_TCB_FAULT_GET_SNAPSHOT: u64 = 28;
pub const SYS_VSPACE_CREATE: u64 = 29;
pub const SYS_VSPACE_MAP_FRAME: u64 = 30;
pub const SYS_IOPORT_ENABLE: u64 = 31;
pub const SYS_INTERRUPT_BIND: u64 = 32;
pub const SYS_CALL: u64 = 33;
pub const SYS_REPLY_RECV: u64 = 34;
pub const SYS_POLICY_INJECT: u64 = 35;
pub const SYS_IRQ_ACK: u64 = 36;
pub const SYS_TCB_MIGRATE: u64 = 37;
pub const SYS_SET_AFFINITY: u64 = 38;
pub const SYS_VSPACE_MAP_ANON: u64 = 39;
pub const SYS_VIRTIO_SETUP_QUEUE: u64 = 40;
pub const SYS_VIRTIO_NOTIFY: u64 = 41;
pub const SYS_VIRTIO_READ_ISR: u64 = 42;
pub const SYS_VIRTIO_GET_STATUS: u64 = 43;
pub const SYS_VIRTIO_SET_STATUS: u64 = 44;
pub const SYS_VIRTIO_DMA_MAP: u64 = 45;
pub const SYS_VIRTIO_DMA_UNMAP: u64 = 46;
pub const SYS_VIRTIO_BIND: u64 = 47;
pub const SYS_VIRTIO_ROUNDTRIP_RESULT: u64 = 48;
/// A3 (PLAN-PHASE7 7.3): self process exit. Never returns to ring 3 on
/// success — the caller is switched out permanently and the teardown
/// (CSpace here, VSpace + TCB via the post-switch reaper) completes in
/// another context. No POSIX semantics: this is capability-model exit.
pub const SYS_PROCESS_EXIT: u64 = 49;
// ── R0.5 common virtualization ABI (Phase 14) ──────────────────────────
// Capability-mediated Vm/Vcpu/GuestMemory lifecycle. There is deliberately
// NO destroy syscall — teardown is capability-lifecycle behavior (R0.5 §9).
// Creation is authority-gated (§1.4, named decision A1-D1): the authority
// token is a VirtioDevice cap whose object_ref names a registered
// virtualization-authority object, and every op revalidates the cap's CDT
// node at entry (§9.4/§9.8.5).
/// `Vm::create(authority_cptr, dest_cnode, dest_slot, backend_hint)` →
/// backend kind (`1` VMX, `2` SVM) / `MAX`. Requires a live tagged
/// virtualization-authority cap with `WRITE`; fail-closed with a typed
/// `VmmError` (logged) when no backend is compiled or the CPU probe fails.
pub const SYS_VM_CREATE: u64 = 50;
/// `Vcpu::create(vm_cptr, dest_cnode, dest_slot)` → vcpu table index /
/// `MAX`. Requires `WRITE` on the `Vm` cap.
pub const SYS_VCPU_CREATE: u64 = 51;
/// `Vcpu::run(vcpu_cptr)` → `0` / `MAX` (VmExit reporting lands in 14.3).
pub const SYS_VCPU_RUN: u64 = 52;
/// `Vcpu::pause(vcpu_cptr)` → `0` / `MAX` (cooperative, holder-initiated).
pub const SYS_VCPU_PAUSE: u64 = 53;
/// `GuestMemory::map(gmem_cptr, frame_cptr, gpa, perms)` → `0` / `MAX`
/// (lands in 14.2).
pub const SYS_GMEM_MAP: u64 = 54;
/// `GuestMemory::unmap(gmem_cptr, gpa)` → `0` / `MAX` (lands in 14.2).
pub const SYS_GMEM_UNMAP: u64 = 55;
/// `Vm::inject_interrupt(vm_cptr, vector)` → `0` / `MAX` (lands in 14.2).
pub const SYS_VM_INJECT_INTERRUPT: u64 = 56;
/// `Vm::set_msr_intercept(vm_cptr, msr, flags)` → `0` / `MAX` (14.2).
pub const SYS_VM_SET_MSR_INTERCEPT: u64 = 57;
/// `Vm::set_io_intercept(vm_cptr, port, flags)` → `0` / `MAX` (14.2).
pub const SYS_VM_SET_IO_INTERCEPT: u64 = 58;
/// Derive the `Vm`'s `GuestMemory` cap as a CDT child of the `Vm` cap —
/// `derive_gmem(vm_cptr, dest_cnode, dest_slot)` → `0` / `MAX`. Requires
/// `GRANT` on the `Vm` cap (§1.4 ancestry).
pub const SYS_VM_DERIVE_GMEM: u64 = 59;

// ── R0.6 DMA-domain surface (Phase 18) ────────────────────────────────
/// `DmaDomain::create(authority_cptr, dest_cnode, dest_slot)` → domain
/// object id / `MAX`. Requires `WRITE` on a `VirtioDevice` authority grant
/// or a `Vm` cap (§2.3).
pub const SYS_DMA_DOMAIN_CREATE: u64 = 60;
/// `DmaDomain::quiesce` — explicit cooperative pre-verb before revocation.
pub const SYS_DMA_DOMAIN_QUIESCE: u64 = 61;
/// `DmaDomain::map(domain, iova, frame_cptr, len, perms)` (§2.5) —
/// RDI=domain_cptr RSI=iova RDX=frame_cptr R10=len R8=perms.
/// The RSI/RDX order is the ratified R0.6 §2.6 order (F-6); the
/// dispatcher and `shared/src/syscall_abi.rs` are pinned to it by
/// `abi_gates::sys_dma_map_argument_order_is_pinned`.
pub const SYS_DMA_MAP: u64 = 62;
/// `DmaDomain::unmap(domain, iova, len)` (§2.5).
pub const SYS_DMA_UNMAP: u64 = 63;
/// `DmaDomain::attach_device(domain, device_cptr, ...)` (§6).
pub const SYS_DMA_ATTACH_DEVICE: u64 = 64;
/// `DmaDomain::detach_device(domain, device_cptr)` (§6.6).
pub const SYS_DMA_DETACH_DEVICE: u64 = 65;
/// `DmaDomain::get_fault(domain)` — poll first fault record (§4).
pub const SYS_DMA_DOMAIN_GETFAULT: u64 = 66;
/// 67–69 reserved; never allocate without a design-doc amendment.
pub const SYS_DMA_RESERVED_67: u64 = 67;
pub const SYS_DMA_RESERVED_68: u64 = 68;
pub const SYS_DMA_RESERVED_69: u64 = 69;

// ── R0.8 device/broker block 70–79 (Phase 24, Provisional) ────────────
// Contract-ahead-of-code: the consts pin dense numbering and the block
// boundary; `SYS_DEVICE_CLAIM` dispatch lands in Phase 24.3.
/// `SYS_DEVICE_CLAIM` (R0_E1 §3.7): `claim(target, dest_cnode, base_slot,
/// access, anchor_slot)` — RDI=packed target (`ns<<56 | id`, bits 55:48
/// reserved-zero → CLAIM_INVALID), RSI=target CNode cptr, RDX=base slot,
/// R10=access (0=Exclusive, 1=Shared), R8=anchor slot → RAX=0,
/// RDX=claim_generation.
pub const SYS_DEVICE_CLAIM: u64 = 70;
/// Packed-target namespace values (RDI bits 63:56): PCI-BDF device.
pub const DEVICE_NS_PCI_BDF: u64 = 0;
/// Packed-target namespace: statically-declared platform device record.
pub const DEVICE_NS_PLATFORM: u64 = 1;
/// Packed-target namespace: §6 authority record.
pub const DEVICE_NS_AUTHORITY: u64 = 2;
/// `DeviceAccess` encoding in R10: at most one live claim generation.
pub const CLAIM_ACCESS_EXCLUSIVE: u64 = 0;
/// `DeviceAccess` encoding: Shared — resolves like Exclusive until a
/// per-class sharing row is amended in (R0.8 §1.5).
pub const CLAIM_ACCESS_SHARED: u64 = 1;
/// 72–79 reserved for the device/broker block; never allocate without a
/// design-doc amendment. Rows 71, 73, 74, 75, 76 are consumed (A-29-1 /
/// A-30-2 ratified in PLAN-PHASE30, A-32-1 / A-32-4 in PLAN-PHASE32,
/// A-36-1 in PLAN-PHASE36); the `SYS_DEVICE_RESERVED_*` names stay pinned.
pub const SYS_DEVICE_RESERVED_71: u64 = 71;
/// `SYS_VCPU_REGS` (A-29-1, row 71 — the VMM register door, Phase 30.1):
/// read/write the guest register image the kernel already holds
/// (`SvmExitFrame` GPRs + VMCB `RSP`/`RIP`/`RFLAGS`/`NRIP`). Scalars in,
/// scalars out — no user pointer (P30-R4 / DQ-30-2):
///   RDI = vcpu CPtr (WRITE), RSI = op (`VCPU_REGS_OP_*`),
///   RDX = reg_id (`VCPU_REG_*`; ignored by ops 2/3), R10 = value
///   (ops 1/2), RAX = 0 / err, RDX(out) = register value (ops 0/3).
/// Unallocated op/reg-id or an `NRIP` write → `SYS_ERR_VM_INVALID`; a
/// dying or non-`Parked` vCPU → `SYS_ERR_VM_INVALID`. Under DQ-30-1(b)
/// guest-state defaults are authored at `SYS_VCPU_CREATE` — door writes
/// before the first entry stick and `SYS_VCPU_RUN` never authors state.
pub const SYS_VCPU_REGS: u64 = 71;
pub const SYS_DEVICE_RESERVED_72: u64 = 72;
/// `SYS_VCPU_SREGS` (A-30-1, row 72 — the VMM segment door; DQ-31-3's
/// parked name consumed at the first K-capable phase): read/write the
/// guest segment state — per-segment selector/base/limit/access-rights
/// for ES..TR, GDTR/IDTR base+limit, CR0/CR3/CR4/EFER — the
/// protected-mode-entry block the VMM programs before first entry.
/// Scalars in, scalars out — same register map as row 71:
///   RDI = vcpu CPtr (WRITE), RSI = op (`VCPU_SREGS_OP_*`),
///   RDX = sreg_id (`VCPU_SREG_*`), R10 = value (op 1), RAX = 0 / err,
///   RDX(out) = field value (op 0).
/// Unallocated op or sreg-id or a non-`Parked`/dying vCPU →
/// `SYS_ERR_VM_INVALID`. On VMX the staged image is applied to the
/// VMCS at every entry (full image at first entry, door-dirty fields
/// on resumes) and synced back post-exit; on SVM the door reads/writes
/// the VMCB save area directly (`*_AR` translates to the `attrib`
/// packing, bit16 unusable dropped).
pub const SYS_VCPU_SREGS: u64 = 72;
pub const SYS_DEVICE_RESERVED_73: u64 = 73;
/// `SYS_GMEM_MAP_RANGE` (A-30-2, row 73 — the bulk guest-RAM door,
/// Phase 30.2): walk a caller-owned *window* CNode's Frame caps (4 KiB,
/// WRITE) from `slot_base` and commit the maximal contiguous-phys
/// PREFIX run (capped at `page_count`) — the caller re-issues at
/// `slot_base += ret` to cover a window a shared untyped interleaved.
/// A-D1-9: a head slot holding a 2 MiB / 1 GiB `Frame` cap IS the whole
/// commit — one 512- / 262144-page leaf interval; the `page_count` vs
/// window-slots span bound applies to the 4 KiB arm only.
/// Scalars in, scalars out — no user pointer (P30-R4):
///   RDI = gmem CPtr (WRITE), RSI = window CNode CPtr (WRITE),
///   RDX = gpa base (4 KiB aligned; leaf-size aligned on the leaf
///   arm) → committed pages on success,
///   R10 = perms (`GMAP_PERM_*`), R8 = page count, R9 = window slot
///   base, RAX = 0 / err.
/// All checks precede any backend write; a mid-map backend failure
/// unwinds the mapped prefix in map-reverse leaf-unit order (P30-R5 /
/// DQ-30-5(a) interval-compact tracker — ≤ one entry per call).
pub const SYS_GMEM_MAP_RANGE: u64 = 73;
pub const SYS_DEVICE_RESERVED_74: u64 = 74;
/// `SYS_GMEM_MAP_IOMEM` (A-32-1, row 74 — the passthrough device-page
/// guest map, Phase 32.1 — architect allocation ratified in
/// PLAN-PHASE32). The `SYS_DEVICE_RESERVED_74` name stays pinned.
///
/// Maps ONE claim-minted `IoMem` page (`size_bits == 12` — the only
/// claimable shape, 26.5) into the guest NPT as a **UC leaf**
/// (PWT|PCD; `DEFAULT_PAT` already makes the guest's PAT index 3 UC):
///   RDI = gmem CPtr (WRITE), RSI = iomem CPtr (WRITE), RDX = gpa
///   (4 KiB aligned), R10 = perms (`GMAP_PERM_READ|WRITE` — EXEC
///   refused), RAX = 0 / typed `SYS_ERR_VM_*`.
/// Gates: GuestMemory+WRITE and IoMem+WRITE with valid CDT nodes; the
/// IoMem object's `owner_cspace_root` must equal the caller's CSpace
/// root (live claim generation = CDT liveness); P32-R7 exclusivity —
/// any live tracker interval covering the page's hpa (under ANY
/// GuestMemory, including an alias inside the same one) is a typed
/// refusal; `SYS_GMEM_UNMAP(gpa)` (row 55, GPA-keyed) removes the leaf
/// uniformly; the §9 teardown consult unmaps it before the claim
/// anchor's revoke frees the object.
pub const SYS_GMEM_MAP_IOMEM: u64 = 74;
pub const SYS_DEVICE_RESERVED_75: u64 = 75;
/// `SYS_DEVICE_CFG` (A-32-4, row 75 — the claimed-function config-space
/// door, Phase 32.1 — ratified in PLAN-PHASE32). The
/// `SYS_DEVICE_RESERVED_75` name stays pinned.
///
///   RDI = device CPtr (the claim-minted `VirtioDevice` handle — BOTH
///   mints resolve: a working handle → `VIRTIO_DEVICES` entry BDF, a
///   tagged-inert handle → packed-target decode, PCI namespace only),
///   RSI = offset (dword-aligned, `< 0x1000`), RDX = dir
///   (`DEVICE_CFG_DIR_*`), R10 = value (writes), RAX = 0 / err,
///   RDX(out) = the dword read (dir 0).
/// Reads reach any offset of the claimed function's config space over
/// `pci::ecam`; writes are refused unless `offset` is
/// `PCI_COMMAND_CFG_OFFSET` and `value & !PCI_COMMAND_DOOR_MASK == 0`
/// — the write is a read-modify-write of the PCI_COMMAND word so the
/// upper status half never sees a write-1-to-clear — or `offset` is
/// the function's walked MSI-X (`0x11`) capability base and
/// `value & !MSIX_MSG_CTRL_DOOR_MASK == 0` (36.4's bounded second
/// target: the MSI-X message-control dword — Enable + Function Mask
/// only, RMW so cap id/next/table-size never see the write).
/// Ownership: the caller's root must own the handle's claim
/// generation (CDT liveness + `ownership::owner_of` match) — the same
/// gate shape as A-32-1.
pub const SYS_DEVICE_CFG: u64 = 75;
/// `SYS_DEVICE_CFG` direction encodings (RDX).
pub const DEVICE_CFG_DIR_READ: u64 = 0;
pub const DEVICE_CFG_DIR_WRITE: u64 = 1;
/// The PCI config dword offset the write leg serves (PCI_COMMAND +
/// PCI_STATUS pair).
pub const PCI_COMMAND_CFG_OFFSET: u64 = 0x04;
/// The write-leg mask on `PCI_COMMAND`: IO | MEM | BME |
/// INTX_DISABLE — every other offset and bit is a typed refusal
/// (P32-R4 / DQ-32-4).
pub const PCI_COMMAND_DOOR_MASK: u64 = 0x0407;
/// 36.4's bounded second write target: the MSI-X message-control
/// dword at the walked cap-`0x11` base — Enable (msg-ctrl bit 15,
/// dword bit 31) + Function Mask (bit 14 → bit 30); every other bit
/// of the containing dword is read-only and preserved by the RMW.
pub const MSIX_MSG_CTRL_DOOR_MASK: u64 = 0xC000_0000;
pub const SYS_DEVICE_RESERVED_76: u64 = 76;
/// `SYS_VCPU_KICK` (A-36-1, row 76 — the async vCPU interrupt door,
/// Phase 36.1 — ratified in PLAN-PHASE36). The
/// `SYS_DEVICE_RESERVED_76` name stays pinned.
///
///   RDI = vcpu CPtr (WRITE), RAX = 0 / typed `SYS_ERR_VM_*`.
/// Latches the kick flag; a resident vCPU (`Entered`) additionally
/// takes the kick IPI (vector 254 — `VCPU_KICK_IPI_VECTOR`) so the
/// armed INTR intercept forces the in-flight `vmrun` out
/// (DQ-36-1(a)); a parked vCPU consumes the flag at next entry. The
/// consuming run reports `VCPU_RUN_EXIT_KICK` (16), never a
/// host-vector `ExternalInterrupt` (DQ-36-2(a)). Returns on latch+IPI
/// — "current or next run observes the kick", no latency bound
/// (P36-R2); a second kick on a latched flag coalesces to `Ok`.
pub const SYS_VCPU_KICK: u64 = 76;
pub const SYS_DEVICE_RESERVED_77: u64 = 77;
/// `SYS_INTERRUPT_MSI_BIND` (A-36-2, row 77 — the claim-authorized
/// MSI/MSI-X bind door, Phase 36.3 — ratified in PLAN-PHASE36). The
/// `SYS_DEVICE_RESERVED_77` name stays pinned.
///
///   RDI = device handle CPtr (the claim-minted `VirtioDevice` cap),
///   RSI = MSI/MSI-X table index, RDX = Notification CPtr (WRITE),
///   R10 = badge, R9 = out_slot in the caller's root CNode, RAX = 0 /
///   err, RDX(out) = remappable message address, R8(out) = message
///   data.
/// Lazily mints a per-vector singleton `Interrupt` cap at `out_slot`
/// bound to one table entry of the claimed function; the kernel owns
/// the IRTE index band above the direct-mapped sid ceiling
/// (DQ-36-4(a)) and the reserved IDT vector band above the IOAPIC
/// ceiling (DQ-36-5(a)) — dispatch routes vector → binding →
/// `signal_and_consume`; `SYS_IRQ_ACK` on the cap re-arms the binding
/// slot (edge semantics, singleton rule verbatim). The attach-time
/// sid-indexed parked entry is untouched (P36-R3 — never a
/// compatibility-format message).
pub const SYS_INTERRUPT_MSI_BIND: u64 = 77;
pub const SYS_DEVICE_RESERVED_78: u64 = 78;
/// `SYS_SHAREDFRAME_PROTECT` (A-D1-4, row 78 — the demote-only
/// rights door for live SharedFrame installs; the A-D1-1 named
/// out-of-scope item). The `SYS_DEVICE_RESERVED_78` name stays
/// pinned.
///
///   RDI = shared-frame CPtr (WRITE), RSI = the window page's
///   gpa_base (4 KiB-aligned, inside the minted span), RDX = the new
///   `FRAME_MAP_*` rights word — demote-only: a bit no live install
///   of the page carries refuses; `FRAME_MAP_EXEC` refuses outright.
///   RAX = 0 (RDX = installs re-protected) / MAX.
/// Walks the page's install records under the `CAP_SPACE` hold and
/// rewrites each live PTE's rights bits through
/// `reprotect_page_expect` (the F-MM-1-8 conditional re-flag);
/// the paired `FrameMapping`/`SharedInstall` `map_flags` update in
/// the same pass. Stale records drop, unproven owners fail closed.
pub const SYS_SHAREDFRAME_PROTECT: u64 = 78;
pub const SYS_DEVICE_RESERVED_79: u64 = 79;
/// `SYS_SHAREDFRAME_DMA_BIND` (A-D1-3, row 79 — armed off the kept
/// `SYS_DEVICE_RESERVED_79` alias): bind a `SharedFrame` window into
/// a `DmaDomain`. RDI = shared-frame CPtr (WRITE), RSI = domain CPtr
/// (WRITE). Once bound, `SYS_SHAREDFRAME_MAP` installs each plant a
/// domain-side `DmaMapping` (iova = installed GPA, R|W) — the
/// window's pages become DMA-visible under the domain's iommu
/// context — and the window's unmap/destroy cascades release them.
/// A-D1-10: RDX = `bind_perms` — the domain-visibility rights word
/// over `DMA_PERM_READ | DMA_PERM_WRITE` (0 = unrestricted default;
/// a nonzero word narrows each planted row to
/// `install_perms & bind_perms`; bits outside the mask refuse).
/// RAX = 0 / MAX.
pub const SYS_SHAREDFRAME_DMA_BIND: u64 = 79;

/// ADR-0013 (exit-status channel): row 80 — the first additive
/// allocation past the device/broker block. RDI = TCB CPtr (READ);
/// returns the kernel-carried status word (`class<<32 | code`) or MAX.
pub const SYS_TCB_EXIT_STATUS: u64 = 80;

/// A-D1-1 (SharedFrame): rows 81–83 — additive allocations past the
/// exit-status row, minting and driving the GPA-scoped delegated
/// window `CapType::SharedFrame` carries.
/// `SYS_SHAREDFRAME_DERIVE` — RDI = gmem or parent-window CPtr
/// (GRANT), RSI = dest CNode CPtr, RDX = dest slot, R10 = gpa_base
/// (4 KiB-aligned), R9 = len_pages (1..=524288; A-D1-5 lifted the
/// A-D1-1 1024-page bound so a 1 GiB leaf's extent fits): mint a
/// window cap covering a span of the bound gmem's committed
/// coverage — guest-RAM or claim-minted UC/IoMem intervals alike
/// (A-D1-7) — as a CDT child of the source cap; A-D1-6 admits a
/// SharedFrame source, confining the child inside the parent's span
/// and re-binding its bound gmem. RAX = 0 / MAX.
/// `SYS_SHAREDFRAME_DERIVE` — RDI = gmem CPtr (GRANT), RSI = dest CNode
/// CPtr, RDX = dest slot, R10 = gpa_base (4 KiB-aligned), R9 =
/// len_pages (1..=524288; A-D1-5 lifted the A-D1-1 1024-page bound so a
/// 1 GiB leaf's extent fits): mint a window cap covering a span of the
/// bound gmem's committed coverage — guest-RAM or claim-minted
/// UC/IoMem intervals alike (A-D1-7) — as a CDT child of the gmem
/// cap. RAX = 0 / MAX.
pub const SYS_SHAREDFRAME_DERIVE: u64 = 81;
/// `SYS_SHAREDFRAME_MAP` — RDI = shared-frame CPtr (READ; +WRITE when
/// the install maps writable), RSI = target VSpace PML4 phys (0 =
/// caller's own), RDX = user vaddr (4 KiB-aligned, canonical),
/// R10 = map flags (FRAME_MAP_WRITE; FRAME_MAP_EXEC refuses), R9 =
/// page index inside the window. Installs ONE page: resolves the
/// page's HPA through the bound gmem's current interval table — the
/// backing must be a live frame-registry object (`Frame` and `IoMem`
/// share `TableId::Frame`, so a claim-minted UC page resolves to its
/// IoMem object — A-D1-7) — commits the PTE and
/// both bookkeeping records (frame `FrameMapping` + window
/// `SharedInstall`) inside the hold. A-D1-2:
/// `SHAREDFRAME_MAP_HUGE` in the flags installs ONE 2 MiB
/// huge-PDE leaf instead — 2 MiB-aligned window position,
/// contiguous 512-page extent, 2 MiB-aligned vaddr. A-D1-5:
/// `SHAREDFRAME_MAP_1G` in the flags installs ONE 1 GiB
/// PDPT-PS leaf instead — 1 GiB-aligned window position,
/// contiguous 262144-page extent, 1 GiB-aligned vaddr;
/// mutually exclusive with `SHAREDFRAME_MAP_HUGE`. A-D1-7: a
/// UC-resolved install commits the interval's memory type —
/// uncacheable (PWT|PCD) by default, write-combining under
/// `FRAME_MAP_WC` (`PAT` on a 4 KiB leaf, `PAT_LARGE` bit 12 on a
/// PS leaf); a huge extent must be uniformly RAM or uniformly UC —
/// one PDE carries one cache attribute. RAX = 0

/// (RDX = installed HPA) / MAX.
pub const SYS_SHAREDFRAME_MAP: u64 = 82;
/// `SYS_SHAREDFRAME_UNMAP` — RDI = shared-frame CPtr. The
/// `owner_cspace_root` caller with WRITE sweeps every install of the
/// window; a non-owner with REVOKE sweeps only the installs its root
/// recorded. Idempotent. RAX = 0 (RDX = installs removed) / MAX.
pub const SYS_SHAREDFRAME_UNMAP: u64 = 83;
/// A-D1-8 (row 84): `SYS_SHAREDFRAME_DMA_PROGRAM` — wire a dma-bound
/// SharedFrame window down onto the bound domain's second-level page
/// tables (the A-D1-3 named out-of-scope item: "a follow-on slice
/// wires the context-table programming door"); A-D1-11 widened the
/// program coverage to the whole bound device-set (the §8
/// deferred-cell "multi-device programming" item). RDI = shared-frame
/// CPtr (WRITE), RSI = VirtioDevice cap CPtr (READ — the
/// `SYS_DMA_ATTACH_DEVICE`@64 device-selector convention, naming the
/// anchor member), RDX = 0 reserved. The `iommu-program` program leg
/// must be armed, the bound domain must be DID-stamped by a prior
/// attach, and the anchor device must already carry that DID's
/// assignment; the door then extends the domain's bound authority by
/// the window's span, plants every LIVE install's
/// `iova = gpa -> hpa` SLPT row at the install's effective perms, and
/// re-programs EVERY bound member's context under the domain — a
/// member's refusal fails the door typed with the set left
/// un-stamped (not transactional; the idempotent re-run completes the
/// remaining members). The window's recorded device-set lets later
/// `SYS_SHAREDFRAME_MAP` installs plant their SLPT twin at commit;
/// the unmap/destroy cascades drain it. Record class (w9-iommu-
/// nested-shadow, the A-D1-11 named 'nested/shadow programming'
/// residual): on coverage carrying the first-level arm (ECAP.NEST
/// && ECAP.ECS on every covering unit) the door family also plants
/// each bound install's shadowed first-level `gva -> gpa` record at
/// the same effective perms and drains it in the same holds;
/// coverage without the arm takes the second-level-only path
/// byte-identically. Idempotent (re-runnable
/// after a mid-door refusal). RAX = 0 (RDX = installs programmed) /
/// `SYS_ERR_DMA_UNSUPPORTED` when the program leg or the DID stamp is
/// absent, `SYS_ERR_DMA_DENIED` for the cap, lifecycle, binding, and
/// assignment gates.
pub const SYS_SHAREDFRAME_DMA_PROGRAM: u64 = 84;
/// A-D1-9 (row 85): `SYS_SHAREDFRAME_DMA_UNBIND` — the lifecycle
/// counterpart to `SYS_SHAREDFRAME_DMA_PROGRAM`@84, draining the
/// hardware legs the program door planted so a window's DMA
/// footprint can be retracted without tearing the window or its
/// claim-ledger binding down. RDI = shared-frame CPtr (WRITE),
/// RSI = 0 reserved (the window's recorded device is the program
/// provenance — no selector is re-resolved at teardown), RDX = 0
/// reserved-in / installs-drained out, RAX = 0. The `iommu-program`
/// leg must be armed, the window must be dma-bound, and the bound
/// domain must be live + DID-stamped — the same provenance gates
/// the program door runs; under one `CAP_SPACE` hold the door
/// unmaps every live install's SLPT twin off the bound domain
/// (drain-by-record — an absent twin is a no-op), then clears the
/// window's recorded device, re-arming `SYS_SHAREDFRAME_MAP`'s
/// stamped-domain refusal (F-IOMMU-1-3 verbatim). The claim-ledger
/// rows and the device↔domain attachment stay — those lifecycles
/// belong to `SYS_SHAREDFRAME_DMA_BIND`'s binding record and the
/// `SYS_DMA_ATTACH/DETACH_DEVICE` pair respectively, not to this
/// door. Idempotent: an unprogrammed window drains nothing and
/// returns 0, and a re-run after a mid-door refusal completes the
/// drain (the window's program proof clears last).
/// `SYS_ERR_DMA_UNSUPPORTED` when the leg or the DID stamp is
/// absent, `SYS_ERR_DMA_DENIED` for the cap, lifecycle, and
/// binding gates.
pub const SYS_SHAREDFRAME_DMA_UNBIND: u64 = 85;

/// A-D1-12 (row 86): `SYS_SHAREDFRAME_DMA_WIDEN` — widen a live bound
/// window's domain-visibility ceiling on its live binding, the
/// A-D1-10 named out-of-scope residual ("Widening a bound window's
/// domain visibility on a live binding — refused by design"). RDI =
/// SharedFrame CPtr (WRITE); RSI = `widen_perms`, the new ceiling
/// word over `DMA_PERM_READ | DMA_PERM_WRITE` — the row-79 mask
/// alphabet: 0 is the unrestricted `R | W` default, nonzero narrows
/// to the mask's alphabet, bits outside refuse `InvalidArgument`
/// before any binding state is consulted; RDX = 0 reserved-in. The
/// compare is over effective masks (`0 ≡ R | W`): identical ⇒
/// `Ok(0)` idempotent, a word that drops a currently-held bit —
/// narrowing or disjoint — refuses before any record moves
/// (narrowing stays with row 79's strict-subset installs-free
/// re-bind); otherwise the recorded ceiling re-stamps FIRST, then
/// every live install's claim row + window-side record widen in
/// lockstep to `install_perms & new_ceiling` (the install's own
/// post-demote rights still cap the row), and the SLPT twin drains +
/// replants through the recorded device-set in the same hold. RAX =
/// 0 (RDX = installs replanted) / typed `SYS_ERR_VM_*` —
/// `SYS_ERR_VM_DENIED` for the cap/WRITE/CDT/liveness gates,
/// `SYS_ERR_VM_INVALID` for the mask, reserved, and binding-state
/// refusals.
pub const SYS_SHAREDFRAME_DMA_WIDEN: u64 = 86;

/// IPC-FASE1 (row 87): bind/unbind a TCB's IPC buffer —
/// RDI = tcb CPtr (Tcb+WRITE, bound, TCB-door isolation),
/// RSI = frame CPtr (Frame+READ|WRITE over a page-sized live object;
/// `0` unbinds), RDX = user vaddr (recorded, never dereferenced —
/// kernel access runs through the frame's `phys_base` via the direct
/// map). The binding itself pins the frame until unbind or thread
/// teardown (the reclaim gate scans THREADS for it); binding over a
/// thread parked in a blocking IPC wait refuses. RAX = 0 / `u64::MAX`.
pub const SYS_TCB_SET_IPC_BUFFER: u64 = 87;

/// A-EXP-IRQ-1 (row 88 — renumbered off 87 by the corr leg closing
/// F-EXPIRQ-REV-1, which belonged to IPC-FASE1): `SYS_IRQ_CONTROL` —
/// the capability-governed IOAPIC mint+bind door. RDI =
/// `control_cptr`, an `Interrupt` cap with GRANT whose encoded range
/// covers `line = vector - 32` (the IRQControl authority: the
/// bootstrap global cap, a minted sub-range, or a claim-minted
/// singleton); RSI = the IDT `vector`, servable window 33..=151 —
/// 0..=31 exceptions, 32 the kernel-owned LAPIC timer, 152..=167 the
/// row-77 MSI band, 168..=249 unrouted, 250..=254 the kernel IPI
/// cluster, 255 spurious, all `SYS_ERR_IRQ_VECTOR`; RDX =
/// `notification_cptr`, a Notification cap with WRITE (the signal
/// right — READ not required, matching rows 32/77); R10 = `badge`,
/// nonzero (`SYS_ERR_IRQ_BADGE`) — stamped into the binding at mint,
/// the ISR ORs only the recorded badge; R9 = `out_slot`, an empty
/// caller-root slot receiving the minted handler (a
/// `CapType::Interrupt` singleton for the line — type 9 is the
/// IrqHandler object; READ|GRANT, CDT child of the control cap's
/// edge, authored INTx record propagated). Gate order: vector,
/// badge, control-cap type/rights/edge, coverage, notification
/// type/WRITE/liveness, out_slot, dedupe (`SYS_ERR_IRQ_BOUND`),
/// registry (`SYS_ERR_IRQ_DENIED`). The binding installs masked; the
/// first `SYS_IRQ_ACK` re-arms. RAX = 0 / typed `SYS_ERR_IRQ_*`.
pub const SYS_IRQ_CONTROL: u64 = 88;
/// IPC-FASE2 (row 89 — additive allocation past `SYS_IRQ_CONTROL`,
/// armed = 88 by A-EXP-IRQ-1 at the merged tip): non-blocking SEND.
/// Same register map as `SYS_SEND` (RDI = ep CPtr, Endpoint+WRITE;
/// RSI/RDX/R10/R8/R9/R12 verbatim); R15 is unused — the row itself is
/// the "timeout zero". Delivers to a ready receiver exactly like
/// `SYS_SEND`; with no deliverable peer it returns
/// `SYS_ERR_IPC_WOULD_BLOCK` WITHOUT queuing the caller, stamping its
/// TCB, or arming a deadline. A refused head-receiver window still
/// answers `SYS_ERR_IPC_NO_RECV_SLOTS`.
pub const SYS_NBSEND: u64 = 89;
/// IPC-FASE2 (row 90): non-blocking RECV. Same register map as
/// `SYS_RECV` (RDI = ep CPtr, Endpoint+READ; R14 = out ptr, ignored on
/// the buffered path); R15 is unused. Receives a waiting sender —
/// refused-sender sweep and reply-link pairing verbatim — or returns
/// `SYS_ERR_IPC_WOULD_BLOCK` WITHOUT queuing or marking the caller.
pub const SYS_NBRECV: u64 = 90;
/// IPC-FASE3 (row 91): standalone REPLY leg — replies to the implicit
/// `reply_owed` target with the `SYS_SEND` envelope verbatim
/// (RSI=word0, RDX=label, R10=extra_count, R8=extra_ptr unbuffered /
/// `send_words` buffered, R9=num_caps, R12=caps_ptr unbuffered /
/// `send_cptrs` buffered); RDI/R14/R15 reserved — ignored. Never
/// blocks: `0` on a committed reply, `SYS_ERR_IPC_NO_RECV_SLOTS` on a
/// client-window refusal (binding restored), `u64::MAX` on misuse.
pub const SYS_REPLY: u64 = 91;
/// IPC-FASE4 (row 92 — ADR-IPC-FASE4, decision B): bind/unbind the
/// target TCB's bound notification. RDI = tcb CPtr (Tcb+WRITE, bound,
/// TCB-door isolation — the row-87 door verbatim); RSI = notification
/// CPtr (Notification+READ), `0` unbinds. The pairing installs
/// atomically under one `CAP_SPACE -> THREADS[target]` hold
/// (`Notification.bound_tcb` <-> `Tcb.bound_notification`, generation
/// re-checked inside); refused while the target is IPC-blocked,
/// `dying`/`Suspended`, already bound elsewhere, or while the
/// notification is already bound to another TCB — the binding is 1:1
/// both directions. RAX = 0 / `u64::MAX`.
pub const SYS_TCB_BIND_NOTIFICATION: u64 = 92;
/// W19 (vm-reset-op, row 93 — F-DA-6 closure): the VM-wide reset
/// transaction. RDI = vm CPtr (Vm+WRITE, valid CDT). Atomically
/// discards every prior-epoch interrupt-delivery occupant — the
/// VM-level pending latch, per-vCPU staged head/code/tail/age,
/// reported exception + #PF qualification, last-exit-hlt mark, and
/// the backend entry-event/window surface — and advances the
/// nonwrapping `boot_generation`. Refuses before any mutation when
/// any vCPU is not safely parked (entered, dying, kicked into entry,
/// or bound to a runner's prepare->run window; `SYS_ERR_VM_INVALID`)
/// or the generation is exhausted (`SYS_ERR_VM_DENIED`).
/// RAX = 0 + RDX = new boot generation on success.
pub const SYS_VM_RESET: u64 = 93;
pub const SYS_VM_VCPU_INIT: u64 = 94;
/// Exit-status classes — kernel-assigned at the terminal transition;
/// userland supplies only the low-32 `code` of `SYS_PROCESS_EXIT`.
pub const EXIT_CLASS_EXITED: u64 = 1;
pub const EXIT_CLASS_KILLED: u64 = 2;
pub const EXIT_CLASS_FAULTED: u64 = 3;
/// Kernel-assigned `code` for the KILLED class: the thread's TCB was
/// torn down by the `SYS_TCB_DELETE` door.
pub const EXIT_REASON_TCB_DELETE: u64 = 0;
/// KILLED `code` (exit-status-r1-corr): the thread was torn down by a
/// kernel-internal `delete_thread` — PROCESS_EXIT sibling teardown,
/// component/spawn rollback — never by the `SYS_TCB_DELETE` door.
pub const EXIT_REASON_KERNEL_TEARDOWN: u64 = 1;
/// KILLED `code` (exit-status-r1-corr): the fault handler's
/// `SYS_TCB_FAULT_REPLY` restart action parked the thread on
/// `ThreadState::Inactive` — a kill authored by the registered
/// handler's reply, not by the delete door.
pub const EXIT_REASON_FAULT_REPLY_PARK: u64 = 2;

// ── C1/C3 (PLAN-PHASE7 7.4): typed IPC errors ──────────────────────────
//
// Distinct from u64::MAX (generic error) so callers can distinguish the
// failure class. R15 carries the caller-supplied IPC deadline in
// MICROSECONDS on the blocking IPC syscalls (SEND / RECV / CALL /
// REPLY_RECV) — IPC-FASE5: an ABSOLUTE instant on the published
// scheduler clock `TelemetryData.sched_now_us` (the BSP `local_ticks`
// face); 0 (the pre-C1 default) blocks forever, and a deadline already
// reached expires immediately without queueing. The armed wait lives
// in the owning core's local-tick domain (microseconds).
pub const SYS_ERR_IPC_TIMEOUT: u64 = u64::MAX - 1;
/// C3 copyout-after-commit contract: the receiver's output buffer rejected
/// the copy AFTER the message (and any deposited caps) committed. The
/// message is lost; deposited caps REMAIN in the receiver's CSpace (the
/// transfer already committed — rollback is not attempted); the receiver
/// gets this typed error instead of a silent drop.
pub const SYS_ERR_IPC_COPYOUT: u64 = u64::MAX - 2;

// ── R0.5 typed VM errors (Phase 14.2/A2) ───────────────────────────────
pub const SYS_ERR_VM_UNSUPPORTED: u64 = u64::MAX - 3;
pub const SYS_ERR_VM_DENIED: u64 = u64::MAX - 4;
pub const SYS_ERR_VM_INVALID: u64 = u64::MAX - 5;

// ── R0.6 typed DMA-domain errors (Phase 18) ────────────────────────────
pub const SYS_ERR_DMA_UNSUPPORTED: u64 = u64::MAX - 6;
pub const SYS_ERR_DMA_DENIED: u64 = u64::MAX - 7;
pub const SYS_ERR_DMA_INVALID: u64 = u64::MAX - 8;

// ── R-19-3/A-19-5 (Phase 19.9) ─────────────────────────────────────────
/// `SYS_CNODE_REVOKE` success-with-information: Phase A removed the
/// authority unconditionally; Phase B retained at least one object for
/// the deferred drain (e.g. a non-`Quiesced` `DmaDomain`). The caller can
/// distinguish "authority gone, resources pending" from a clean `0`.
pub const SYS_ERR_RECLAIM_RETAINED: u64 = u64::MAX - 9;

// ── F-20-6 (Phase 20.6f) ───────────────────────────────────────────────
/// Returned to a thread woken because the endpoint/notification it was
/// blocked on was destroyed (drain-and-fail): the wait can never
/// complete — the object no longer exists. Distinct from
/// SYS_ERR_IPC_TIMEOUT: the deadline did not fire, the peer is gone.
pub const SYS_ERR_OBJECT_DESTROYED: u64 = u64::MAX - 10;

// ── R0.8 typed device-claim errors (Phase 24; contract-ahead-of-code) ──
/// Claim target not present in the frozen platform inventory.
pub const SYS_ERR_DEVICE_UNKNOWN: u64 = u64::MAX - 11;
/// Device already claimed under a live generation.
pub const SYS_ERR_DEVICE_CLAIMED: u64 = u64::MAX - 12;
/// A prior claim's revocation is indeterminate (cleanup unconfirmed) —
/// re-claim is blocked until the lifecycle resolves (GCP-6).
pub const SYS_ERR_DEVICE_INDETERMINATE: u64 = u64::MAX - 13;
/// The device's lifecycle state is `Failed` (terminal).
pub const SYS_ERR_DEVICE_FAILED: u64 = u64::MAX - 14;
/// Malformed claim encoding: unknown namespace, non-zero reserved bits
/// 55:48, bad slot window/access value, or unusable anchor slot.
pub const SYS_ERR_CLAIM_INVALID: u64 = u64::MAX - 15;

// ── A-36-2 typed MSI-bind errors (Phase 36.3; contract-ahead-of-code) ──
/// Interrupt remapping is absent or unarmed on the device's covering
/// IOMMU unit — fail closed, never a compatibility-format message
/// (P36-R3).
pub const SYS_ERR_MSI_IR_ABSENT: u64 = u64::MAX - 16;
/// The covering unit's allocatable IRTE band (indices above the
/// direct-mapped source-id ceiling) — or the reserved MSI vector band
/// — has no free slot.
pub const SYS_ERR_MSI_BAND_EXHAUSTED: u64 = u64::MAX - 17;
/// The claimed device's frozen record declares no message-signaled
/// interrupt kind (MSI/MSI-X).
pub const SYS_ERR_MSI_KIND_ABSENT: u64 = u64::MAX - 18;

// ── a-sch-corr (A-SCH-1-1): typed suspend-cancel error ────────────────
/// A blocked IPC wait was cancelled by `SYS_TCB_SUSPEND` while the
/// thread was suspended. Distinct from `SYS_ERR_IPC_TIMEOUT` (the
/// deadline did not fire) and `SYS_ERR_OBJECT_DESTROYED` (the object
/// still exists) — the wait was revoked by capability authority.
pub const SYS_ERR_IPC_CANCELLED: u64 = u64::MAX - 19;

// ── IPC-FASE1 (ADR-IPC-FASE1, decision A): typed window refusal ────
/// A SEND/CALL carrying capabilities was refused before the rendezvous
/// because the head receiver's declared receive window cannot hold
/// them — delivered to the *sender* only: a live sender returns it, a
/// queued sender is woken with it, and a `SYS_CALL` client never
/// enters the reply wait. A receiver never observes this error.
pub const SYS_ERR_IPC_NO_RECV_SLOTS: u64 = u64::MAX - 20;

// ── A-EXP-IRQ-1 typed IRQ-control errors (row 88) ────────────────────
// Band MAX-21..=24 adjoined past IPC-FASE1's MAX-20, declared in the
// door's gate order (vector → badge → authority → dedupe) so the
// floor lands on the last-checked refusal — the corr leg's renumber
// off `MAX-20..23` per F-EXPIRQ-REV-1.
/// The `vector` arg names no servable line — outside the IOAPIC
/// window 33..=151: reserved exceptions <32, the kernel-owned LAPIC
/// timer vector 32, the row-77 MSI band 152..=167, unrouted IDT space
/// 168..=249, the kernel IPI cluster 250..=254, spurious 255, or
/// >= 256.
pub const SYS_ERR_IRQ_VECTOR: u64 = u64::MAX - 21;
/// `badge == 0` — a zero-bit signal can never wake a waiter, so a
/// zero badge is refused at bind rather than wedging the line.
pub const SYS_ERR_IRQ_BADGE: u64 = u64::MAX - 22;
/// Authority/capability refusal: control cap not `Interrupt`, missing
/// GRANT, or dead CDT edge; the line not covered by its range; the
/// notification cap wrong type, missing WRITE, or dead; `out_slot`
/// occupied; the binding registry full; or an RTE/mint/ownership
/// failure past the gate battery (the binding is evicted — no
/// half-committed binds).
pub const SYS_ERR_IRQ_DENIED: u64 = u64::MAX - 23;
/// The line already has a bound notification — the per-line handler
/// object is allocated once; a second bind must first tear down the
/// existing binding's lifecycle.
pub const SYS_ERR_IRQ_BOUND: u64 = u64::MAX - 24;

// ── IPC-FASE2 (ADR-IPC-FASE2): typed would-block refusal ────────────
// Re-aim (corr-ipc-fase2): renumbered off `MAX-21` — the fused tip
// arms the `SYS_ERR_IRQ_*` band at `MAX-21..=24`, so the first free
// word below it is `MAX-25` (F-IPC2-REV-1).
/// A `SYS_NBSEND`/`SYS_NBRECV` poll found no deliverable peer —
/// the caller never blocked, was never queued, armed no deadline, and
/// its TCB carries no wait residue. Distinct from `SYS_ERR_IPC_TIMEOUT`
/// (a wait *was* armed and the deadline fired — flag/purge/consume ran)
/// and from `u64::MAX` (the generic refusal). The word guarantees the
/// whole no-commit shape: nothing about the caller's IPC state moved.
pub const SYS_ERR_IPC_WOULD_BLOCK: u64 = u64::MAX - 25;

// ── IPC-FASE3 (ADR-IPC-FASE3): typed reply-channel-death wake ────────
/// The caller's reply debt died before a reply committed — the server
/// was suspended, deleted, torn down by `SYS_PROCESS_EXIT`, or its
/// reply channel died to `SYS_TCB_FAULT_REPLY` while the client sat in
/// `BlockedOnReply` (`BlockedOnReceive` + `reply_thread`). Distinct
/// from `SYS_ERR_IPC_CANCELLED` (the caller's *own* wait revoked by
/// suspend) and `SYS_ERR_OBJECT_DESTROYED` (the rendezvous object
/// died) — here the reply *peer* died.
pub const SYS_ERR_IPC_REPLY_LOST: u64 = u64::MAX - 26;

// ── IPC-FASE4 (ADR-IPC-FASE4, decision A): typed unbadged-signal ────
/// `SYS_SIGNAL` on a Notification cap whose `badge == 0` — signals
/// are authenticated by the cap's own badge (the kernel ORs it, never
/// a caller-supplied word), and a zero badge can never produce a
/// distinguishable word, so the call refuses before any state moves.
/// The cap stays valid for `SYS_WAIT`/mint/bind — only the signal
/// leg is gated. New `LAPSE_BAND_FLOOR`.
pub const SYS_ERR_NOTIFICATION_UNBADGED: u64 = u64::MAX - 27;
// ── R0.5 guest-memory map permission flags (Phase 14.2/A2) ─────────────
#[allow(dead_code)]
pub const GMAP_PERM_READ: u64 = 1 << 0;
#[allow(dead_code)]
pub const GMAP_PERM_WRITE: u64 = 1 << 1;
#[allow(dead_code)]
pub const GMAP_PERM_EXEC: u64 = 1 << 2;

// ── R0.5 intercept flag bits (Phase 14.2/A2) ───────────────────────────
#[allow(dead_code)]
pub const MSR_INTERCEPT_READ: u64 = 1 << 0;
#[allow(dead_code)]
pub const MSR_INTERCEPT_WRITE: u64 = 1 << 1;
#[allow(dead_code)]
pub const IO_INTERCEPT_IN: u64 = 1 << 0;
#[allow(dead_code)]
pub const IO_INTERCEPT_OUT: u64 = 1 << 1;
#[allow(dead_code)]
pub const IO_INTERCEPT_SIZE_SHIFT: u64 = 2;
#[allow(dead_code)]
pub const IO_INTERCEPT_SIZE_MASK: u64 = 0x7 << IO_INTERCEPT_SIZE_SHIFT;
#[allow(dead_code)]
pub const IO_INTERCEPT_SIZE_1: u64 = 1;
#[allow(dead_code)]
pub const IO_INTERCEPT_SIZE_2: u64 = 2;
#[allow(dead_code)]
pub const IO_INTERCEPT_SIZE_4: u64 = 4;

// ── R0.5 `SYS_VCPU_RUN` exit encoding (Phase 14.3/A3) ──────────────────
// On success `RAX=0` and the VmExit is delivered in RDX/R8/R9:
//   RDX = kind, R8 = payload0, R9 = payload1.
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_HALT: u64 = 1;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_PAUSE: u64 = 2;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_IO: u64 = 3;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_MSR: u64 = 4;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_CPUID: u64 = 5;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_EXCEPTION: u64 = 6;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_EPT_VIOLATION: u64 = 7;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_NPF: u64 = 8;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_SHUTDOWN: u64 = 9;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_INVALID_INSTRUCTION: u64 = 10;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_EXTERNAL_INTERRUPT: u64 = 11;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_TIMER: u64 = 12;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_NESTED_PAGING_FAILURE: u64 = 13;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_DEBUG: u64 = 14;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_UNKNOWN: u64 = 15;
#[allow(dead_code)]
pub const VCPU_RUN_EXIT_KICK: u64 = 16;

// ── A-29-1 `SYS_VCPU_REGS` op + reg-id encoding (Phase 30.1, row 71) ──
// `op` (RSI): ops 0/3 return the register value in RDX on success; ops
// 1/2 take it in R10. Ops 2 (`SET_RIP`) and 3 (`READ_NRIP`) ignore
// `reg_id` — the op names the register.
pub const VCPU_REGS_OP_READ: u64 = 0;
pub const VCPU_REGS_OP_WRITE: u64 = 1;
pub const VCPU_REGS_OP_SET_RIP: u64 = 2;
pub const VCPU_REGS_OP_READ_NRIP: u64 = 3;
// `reg_id` (RDX): closed enumeration in `SvmExitFrame` field order for
// the 15 frame-held GPRs, then VMCB-held `RSP`, `RIP`, `RFLAGS`, `NRIP`
// (read-only). Ids >= `VCPU_REG_END` → SYS_ERR_VM_INVALID. Closed-
// extensible: A-30-1's sreg block (row 72) appends at `VCPU_REG_END`.
pub const VCPU_REG_RAX: u64 = 0;
pub const VCPU_REG_RBX: u64 = 1;
pub const VCPU_REG_RCX: u64 = 2;
pub const VCPU_REG_RDX: u64 = 3;
pub const VCPU_REG_RSI: u64 = 4;
pub const VCPU_REG_RDI: u64 = 5;
pub const VCPU_REG_RBP: u64 = 6;
pub const VCPU_REG_R8: u64 = 7;
pub const VCPU_REG_R9: u64 = 8;
pub const VCPU_REG_R10: u64 = 9;
pub const VCPU_REG_R11: u64 = 10;
pub const VCPU_REG_R12: u64 = 11;
pub const VCPU_REG_R13: u64 = 12;
pub const VCPU_REG_R14: u64 = 13;
pub const VCPU_REG_R15: u64 = 14;
/// `RSP` — a GPR architecturally, but VMCB-held (the `SvmExitFrame`
/// carries the other 15).
pub const VCPU_REG_RSP: u64 = 15;
pub const VCPU_REG_RIP: u64 = 16;
pub const VCPU_REG_RFLAGS: u64 = 17;
/// `NRIP` — the VMCB next-RIP field; read-only at the door.
pub const VCPU_REG_NRIP: u64 = 18;
/// One past the last allocated reg-id — the first unallocated id.
pub const VCPU_REG_END: u64 = 19;

// ── A-30-1 `SYS_VCPU_SREGS` op + sreg-id encoding (row 72 — the
// DQ-31-3 deferral discharged at the first K-capable phase) ──────────
// `op` (RSI): op 0 returns the field value in RDX on success; op 1
// takes the write value in R10. Two ops only — the sreg space carries
// no named verb (no row-71 `SET_RIP`/`READ_NRIP` analogues).
pub const VCPU_SREGS_OP_READ: u64 = 0;
pub const VCPU_SREGS_OP_WRITE: u64 = 1;
// `sreg_id` (RDX): the closed-extensible append — allocated at
// `VCPU_REG_END` without renumbering. Per-segment blocks in
// ES,CS,SS,DS,FS,GS,LDTR,TR order — selectors, bases, limits,
// access-rights words — then GDTR/IDTR base+limit, then
// CR0/CR3/CR4/EFER. Ids < `VCPU_REG_END` or >= `VCPU_SREG_END` →
// SYS_ERR_VM_INVALID. `*_AR` values are the VMCS access-rights word
// (32-bit; bit16 = unusable); the SVM backend translates to/from the
// 16-bit VMCB `attrib` packing and drops bit16.
pub const VCPU_SREG_ES_SEL: u64 = 19;
pub const VCPU_SREG_CS_SEL: u64 = 20;
pub const VCPU_SREG_SS_SEL: u64 = 21;
pub const VCPU_SREG_DS_SEL: u64 = 22;
pub const VCPU_SREG_FS_SEL: u64 = 23;
pub const VCPU_SREG_GS_SEL: u64 = 24;
pub const VCPU_SREG_LDTR_SEL: u64 = 25;
pub const VCPU_SREG_TR_SEL: u64 = 26;
pub const VCPU_SREG_ES_BASE: u64 = 27;
pub const VCPU_SREG_CS_BASE: u64 = 28;
pub const VCPU_SREG_SS_BASE: u64 = 29;
pub const VCPU_SREG_DS_BASE: u64 = 30;
pub const VCPU_SREG_FS_BASE: u64 = 31;
pub const VCPU_SREG_GS_BASE: u64 = 32;
pub const VCPU_SREG_LDTR_BASE: u64 = 33;
pub const VCPU_SREG_TR_BASE: u64 = 34;
pub const VCPU_SREG_ES_LIMIT: u64 = 35;
pub const VCPU_SREG_CS_LIMIT: u64 = 36;
pub const VCPU_SREG_SS_LIMIT: u64 = 37;
pub const VCPU_SREG_DS_LIMIT: u64 = 38;
pub const VCPU_SREG_FS_LIMIT: u64 = 39;
pub const VCPU_SREG_GS_LIMIT: u64 = 40;
pub const VCPU_SREG_LDTR_LIMIT: u64 = 41;
pub const VCPU_SREG_TR_LIMIT: u64 = 42;
pub const VCPU_SREG_ES_AR: u64 = 43;
pub const VCPU_SREG_CS_AR: u64 = 44;
pub const VCPU_SREG_SS_AR: u64 = 45;
pub const VCPU_SREG_DS_AR: u64 = 46;
pub const VCPU_SREG_FS_AR: u64 = 47;
pub const VCPU_SREG_GS_AR: u64 = 48;
pub const VCPU_SREG_LDTR_AR: u64 = 49;
pub const VCPU_SREG_TR_AR: u64 = 50;
/// GDTR/IDTR carry base+limit only — the VMCB selector/attrib slots
/// in their segment blocks have no architectural meaning.
pub const VCPU_SREG_GDTR_BASE: u64 = 51;
pub const VCPU_SREG_GDTR_LIMIT: u64 = 52;
pub const VCPU_SREG_IDTR_BASE: u64 = 53;
pub const VCPU_SREG_IDTR_LIMIT: u64 = 54;
pub const VCPU_SREG_CR0: u64 = 55;
pub const VCPU_SREG_CR3: u64 = 56;
pub const VCPU_SREG_CR4: u64 = 57;
pub const VCPU_SREG_EFER: u64 = 58;
/// One past the last allocated sreg-id — the first unallocated id.
pub const VCPU_SREG_END: u64 = 59;

pub(crate) const FRAME_MAP_WRITE: u64 = 1 << 0;
pub(crate) const FRAME_MAP_EXEC: u64 = 1 << 1;
pub(crate) const FRAME_MAP_WC: u64 = 1 << 2;
/// A-D1-2: `SYS_SHAREDFRAME_MAP`-only flag — one 2 MiB huge-PDE leaf
/// over a contiguous, 2 MiB-aligned 512-page window extent backed by
/// one live 2 MiB `FrameObject`, at a 2 MiB-aligned vaddr. Deliberate
/// exclusion from `FRAME_MAP_KNOWN_BITS`: sibling doors keep refusing
/// bit 3 as unknown.
pub(crate) const SHAREDFRAME_MAP_HUGE: u64 = 1 << 3;
/// A-D1-5: `SYS_SHAREDFRAME_MAP`-only flag — one 1 GiB PDPT-PS leaf
/// over a contiguous, 1 GiB-aligned 262144-page window extent backed
/// by one live 1 GiB `FrameObject`, at a 1 GiB-aligned vaddr. Same
/// deliberate exclusion from `FRAME_MAP_KNOWN_BITS` as bit 3:
/// sibling doors keep refusing bit 4 as unknown. Mutually exclusive
/// with `SHAREDFRAME_MAP_HUGE`.
pub(crate) const SHAREDFRAME_MAP_1G: u64 = 1 << 4;
pub(crate) const FRAME_MAP_KNOWN_BITS: u64 = FRAME_MAP_WRITE | FRAME_MAP_EXEC | FRAME_MAP_WC;
pub(crate) const FAULT_REPLY_RESTART: u64 = 0;
pub(crate) const FAULT_REPLY_RESUME: u64 = 1;
pub(crate) const FAULT_REPLY_RESTART_AT: u64 = 2;
pub(crate) const FAULT_REPLY_PATCH_CONTEXT: u64 = 3;
pub(crate) const FAULT_PATCH_RIP: u64 = 1 << 0;
pub(crate) const FAULT_PATCH_RSP: u64 = 1 << 1;
pub(crate) const FAULT_PATCH_RFLAGS: u64 = 1 << 2;
pub(crate) const FAULT_PATCH_RAX: u64 = 1 << 3;
pub(crate) const FAULT_PATCH_KNOWN_BITS: u64 =
    FAULT_PATCH_RIP | FAULT_PATCH_RSP | FAULT_PATCH_RFLAGS | FAULT_PATCH_RAX;
pub(crate) const USER_RFLAGS_ALLOWED_BITS: u64 = (1 << 0)  // CF
    | (1 << 2) // PF
    | (1 << 4) // AF
    | (1 << 6) // ZF
    | (1 << 7) // SF
    | (1 << 8) // TF
    | (1 << 9) // IF
    | (1 << 10) // DF
    | (1 << 11) // OF
    | (1 << 16) // RF
    | (1 << 18) // AC
    | (1 << 21); // ID
pub(crate) const USER_RFLAGS_REQUIRED_BITS: u64 = (1 << 1) | (1 << 9); // bit1=1 and IF=1
// F-LO-1-1: alias the paging layer's single constant — a second
// literal for the user-half boundary was exactly the drift class the
// loader's 2^63 bound demonstrated.
pub(crate) const USER_CANONICAL_TOP: u64 = crate::mm::user_range::USER_CANONICAL_TOP;
pub(crate) const FRAME_OBJECT_SIZE_BITS_4K: u8 = 12;
/// G8 (architect ruling): 2 MiB frame objects — minted by the grant
/// provisioning path at hugepage granularity so a large declared grant
/// pays one CDT node per 2 MiB instead of per 4 KiB page.
pub(crate) const FRAME_OBJECT_SIZE_BITS_2M: u8 = 21;
/// A-D1-5: 1 GiB frame objects — the gigantic-page granularity a
/// `SHAREDFRAME_MAP_1G` install's whole-extent backing requires.
pub(crate) const FRAME_OBJECT_SIZE_BITS_1G: u8 = 30;

/// REV-01: the binding retains the full Notification `Capability`, not a
/// bare object id — the IRQ path revalidates object generation + edge
/// under the use-side `CAP_SPACE` hold, so a recycled slot or a revoked
/// binding cap can never be signalled.
///
/// `irq` is the full u16 line identity (24.8b/F-1): a `LegacyIsaLine`
/// is u16 wide, so the registry never narrows it — lines that exceed
/// `arch::x86_64::ioapic::MAX_IRQ_LINE` are rejected upstream, never
/// stored.
/// `claim` records the `(device, claim_gen)` ownership key the binding
/// Interrupt cap carried at bind time (`ownership::binding_of`), or
/// `None` for a cap bound outside a claim (e.g. a singleton minted from
/// the system-management global). It is what ties the binding's
/// lifecycle to the claim's: `cap::space::kill_claim_edges` unbinds
/// every entry whose recorded claim died (24.8b/F-2).
#[derive(Clone)]
pub struct BoundInterrupt {
    pub irq: u16,
    pub notification: crate::cap::capability::Capability,
    pub badge: u64,
    pub claim: Option<(crate::platform::device_tree::DeviceId, u32)>,
    /// A-36-2: the authored MSI/MSI-X route this entry rides on —
    /// `Some` for door-minted bindings, `None` for INTx. Drives the
    /// claim-teardown leg (authored IRTE + band index + vector all
    /// release with the binding, never the sid-indexed park).
    pub msi: Option<MsiRoute>,
    /// F-EXPIRQ-REV-2 (corr-exp-irq): the door-minted handler edge —
    /// the singleton `Interrupt` cap the caller acks through. `None`
    /// only inside the mint window: the binding installs before the
    /// mint leg completes, and a door failure unwinds the entry, so a
    /// live binding carrying `Some` always names its own handler.
    /// `reap_dead_bound_interrupts` treats a recorded dead handler
    /// like a dead notification — the binding can never be acked
    /// again, so the slot and the line return to circulation instead
    /// of wedging as an armed zombie.
    pub handler: Option<crate::cap::capability::Capability>,
}

/// A-36-2 (`SYS_INTERRUPT_MSI_BIND`): the authored route a minted MSI
/// binding holds — enough to unprogram/quiesce the IRTE without
/// re-resolving the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MsiRoute {
    /// Covering unit — position in `iommu::IommuManager::units`.
    pub unit_index: usize,
    /// The kernel-owned IRTE band index the payload was authored at
    /// (DQ-36-4(a): never the sid-indexed direct-mapped slot — P36-R3).
    pub irte_index: u32,
    /// The MSI/MSI-X table index the caller bound.
    pub table_index: u16,
    /// The covering unit's IR table physical base — lets ISR-side
    /// quiesce write `P=0` without taking the IOMMU manager lock.
    pub table_base: u64,
    /// The reserved-band IDT vector this route delivers on.
    pub vector: u16,
    /// a-class2-corr (F-CLASS-2-2): the IRTE band slot's mint-time
    /// owner generation — stamped by `IrteBand::alloc_stamped` and
    /// re-checked by `quiesce_msi_route` under SMOKE_MANAGER. The
    /// vector alone cannot serve as the token: a claim teardown frees
    /// the vector in the same registry-drop→write window the sweep
    /// quiesces in, so a rebind can re-mint the same vector on the
    /// same band slot — the generation cannot alias.
    pub irte_owner_tag: u64,
}

/// A-36-2 / DQ-36-5(a): the reserved MSI/MSI-X IDT vector band — above
/// the IOAPIC ceiling (`IRQ_BASE + MAX_IRQ_LINE` = 151), below the
/// kernel's internal/IPI cluster (250..=254).
pub const MSI_VECTOR_BASE: u16 = 152;
/// Band width — one vector per outstanding minted MSI binding.
pub const MSI_VECTOR_COUNT: u16 = 16;
/// First vector above the band (`vector < MSI_VECTOR_TOP` is the
/// in-band test together with `>= MSI_VECTOR_BASE`).
pub const MSI_VECTOR_TOP: u16 = MSI_VECTOR_BASE + MSI_VECTOR_COUNT;

/// Per-vector allocation for the A-36-2 band — a minted `Interrupt`
/// cap is the singleton owner of its vector (DQ-36-5(a): one cap per
/// vector, freed only when the binding dies). Bit `i` of `allocated`
/// is vector `MSI_VECTOR_BASE + i`.
#[derive(Debug)]
struct MsiVectorSet {
    allocated: u32,
}

impl MsiVectorSet {
    const fn new() -> Self {
        Self { allocated: 0 }
    }

    /// The lowest free vector in the band; `None` when all 16 are
    /// minted (the door then refuses `MSI_BAND_EXHAUSTED`).
    fn alloc(&mut self) -> Option<u16> {
        let free = !self.allocated & ((1 << MSI_VECTOR_COUNT) - 1);
        if free == 0 {
            return None;
        }
        let bit = free.trailing_zeros();
        self.allocated |= 1 << bit;
        Some(MSI_VECTOR_BASE + bit as u16)
    }

    /// Return `vector` to circulation; an out-of-band value is ignored.
    fn free(&mut self, vector: u16) {
        if (MSI_VECTOR_BASE..MSI_VECTOR_TOP).contains(&vector) {
            self.allocated &= !(1 << (vector - MSI_VECTOR_BASE));
        }
    }

    /// Whether `vector` is a band vector currently minted.
    fn is_allocated(&self, vector: u16) -> bool {
        (MSI_VECTOR_BASE..MSI_VECTOR_TOP).contains(&vector)
            && (self.allocated & (1 << (vector - MSI_VECTOR_BASE))) != 0
    }

    /// Count of minted band vectors — host-pin evidence only.
    #[allow(dead_code)]
    fn allocated_count(&self) -> u16 {
        (self.allocated & ((1 << MSI_VECTOR_COUNT) - 1)).count_ones() as u16
    }
}

/// The MSI vector allocator — a leaf lock like `BOUND_INTERRUPTS`
/// (the mint door holds `CAP_SPACE` → `BOUND_INTERRUPTS` →
/// `MSI_VECTORS`; claim teardown takes it from the sweep directly).
static MSI_VECTORS: Mutex<MsiVectorSet> = Mutex::new(MsiVectorSet::new());

/// A-36-2 door leg: allocate the lowest free band vector — the minted
/// `Interrupt` cap becomes its singleton owner (DQ-36-5(a)).
pub(crate) fn msi_vector_alloc() -> Option<u16> {
    MSI_VECTORS.lock().alloc()
}

/// Release a band vector back to the allocator (idempotent on
/// out-of-band values — only the mint door + teardown call this).
pub(crate) fn msi_vector_free(vector: u16) {
    MSI_VECTORS.lock().free(vector);
}

/// Host-pin evidence: how many band vectors are minted.
#[cfg(test)]
pub(crate) fn msi_vector_allocated_count() -> u16 {
    MSI_VECTORS.lock().allocated_count()
}

/// Host-pin evidence: is this band vector minted.
#[cfg(test)]
pub(crate) fn msi_vector_is_allocated(vector: u16) -> bool {
    MSI_VECTORS.lock().is_allocated(vector)
}

/// The bound-IRQ registry is a leaf lock: entries may be created or
/// reclaimed while other locks are held, but `BOUND_INTERRUPTS` code
/// never takes `CAP_SPACE` or `CDT` itself — liveness checks run in a
/// snapshot-then-evict phase so the claim sweep (which holds
/// `CAP_SPACE`) can call `unbind_irq_lines_for_claim` safely.
/// class2-r3 (R-CLASS2-R2-1-2): the registry's slot bound, named so
/// `ORPHANED_MSI_ROUTES`'s capacity is tied to it structurally — the
/// queue-depth ≥ registry-slots invariant compiles from the same const.
pub(crate) const BOUND_INTERRUPTS_MAX: usize = 16;

pub static BOUND_INTERRUPTS: Mutex<[Option<BoundInterrupt>; BOUND_INTERRUPTS_MAX]> =
    Mutex::new([const { None }; BOUND_INTERRUPTS_MAX]);

/// class2-r2 (R-CLASS2-CORR-1-2): routes the dead-notification ISR
/// sweep evicts but cannot release in interrupt context — release
/// needs `SMOKE_MANAGER.lock()`, un-takeable under IRQ. The sweep
/// parks each evicted route here; the two syscall-side release paths
/// (`unbind_irq_lines_for_claim`, `reap_dead_bound_interrupts`) drain
/// it, so the band slot + authored IRTE + reserved vector return to
/// circulation on the next teardown/reap pass instead of leaking
/// forever (and a try-lock-failed quiesce's present bit is cleared by
/// the deferred unprogram — never left live).
///
/// class2-r3 (R-CLASS2-R2-1-2): the queue's capacity, derived from the
/// registry's bound — the depth ≥ slots invariant is structural (a
/// wider registry widens the queue), and the const-assert pins it.
const ORPHANED_MSI_ROUTES_MAX: usize = BOUND_INTERRUPTS_MAX;
const _: () = assert!(ORPHANED_MSI_ROUTES_MAX >= BOUND_INTERRUPTS_MAX);

/// class2-r3 (R-CLASS2-R2-1-2): routes the queue had to drop — the
/// push-fail path is unreachable by the bound argument, but if it ever
/// fired the route's slot/vector leak is COUNTED and reported, never
/// `let _`-swallowed.
static ORPHANED_MSI_ROUTES_DROPPED: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(0);

/// Bound: `BOUND_INTERRUPTS` holds at most `BOUND_INTERRUPTS_MAX`
/// registered routes and an entry is orphaned at most once — the
/// class2-r3 evict gate (the sweep parks only when its `same_entry`
/// evict matched under the registry hold) is what makes a double-orphan
/// impossible: a slot's route is handed here exactly when its entry
/// leaves the registry.
///
/// Lock order: leaf — code under this lock only pushes or swaps the
/// vec; the drain pops under the guard, drops it, then takes
/// SMOKE_MANAGER/MSI_VECTORS, so the only cross-lock edge stays the
/// pre-existing `BOUND_INTERRUPTS → SMOKE_MANAGER` (reap's in-hold
/// release) plus `BOUND_INTERRUPTS → ORPHANED_MSI_ROUTES` nowhere —
/// the ISR pushes bare, after dropping the registry.
///
/// ISR↔syscall edge (class2-r3, R-CLASS2-R2-1-3): the dead-notification
/// ISR pushes to this queue bare — `spin::Mutex` does not mask
/// interrupts, so an IRQ landing while the same CPU's syscall holds the
/// guard would spin with IF clear → same-CPU deadlock. The syscall side
/// therefore takes the guard inside
/// `arch::x86_64::interrupts::without_interrupts` (the `IOAPIC_LOCK`
/// precedent): the brief swap hold can never be preempted by the ISR
/// that wants it, leaving only bounded cross-CPU spins.
pub static ORPHANED_MSI_ROUTES: Mutex<heapless::Vec<MsiRoute, ORPHANED_MSI_ROUTES_MAX>> =
    Mutex::new(heapless::Vec::new());

/// class2-r2 (R-CLASS2-CORR-1-2): park an evicted route for deferred
/// release — the ISR sweep hands it here; `drain_orphaned_msi_routes`
/// frees it on the next syscall-side pass.
pub(crate) fn orphan_msi_route(route: MsiRoute) {
    // The queue's capacity IS the registry's bound and a registered
    // route is orphaned at most once (the evict gate) — a failed push
    // is structurally unreachable; it is counted + reported anyway so
    // an overflow can never silently leak the route's slot/vector.
    if ORPHANED_MSI_ROUTES.lock().push(route).is_err() {
        let dropped = ORPHANED_MSI_ROUTES_DROPPED
            .fetch_add(1, core::sync::atomic::Ordering::Relaxed)
            + 1;
        #[cfg(target_os = "none")]
        crate::serial_println!(
            "[IRQ] ORPHANED_MSI_ROUTES full — route dropped (leaked {} total)",
            dropped
        );
        let _ = dropped;
    }
}

/// Host-pin evidence: routes the queue overflow dropped (class2-r3).
#[cfg(test)]
pub(crate) fn orphaned_msi_routes_dropped() -> u64 {
    ORPHANED_MSI_ROUTES_DROPPED.load(core::sync::atomic::Ordering::Relaxed)
}

/// class2-r2 (R-CLASS2-CORR-1-2): release every parked route —
/// authored IRTE unprogrammed (`release_msi_route` clears P under
/// SMOKE_MANAGER, covering a try-lock-failed quiesce), band slot freed
/// (owner tag cleared), reserved vector freed. The orphan guard is
/// dropped before the nested takes so the ISR push stays leaf; on the
/// syscall side the swap hold runs inside `without_interrupts` so the
/// ISR push can never spin against a same-CPU hold (class2-r3,
/// R-CLASS2-R2-1-3).
///
/// class2-r3 (R-CLASS2-R2-1-1): `release_msi_route` returns the owner
/// verdict — `false` means the parked route is STALE (its band slot is
/// live for a different owner, i.e. a teardown+rebind re-minted it):
/// the re-minted binding owns both slot and vector, so the drain frees
/// neither.
#[cfg(any(feature = "iommu-program", test))]
pub fn drain_orphaned_msi_routes() {
    let mut parked = heapless::Vec::<MsiRoute, ORPHANED_MSI_ROUTES_MAX>::new();
    #[cfg(target_os = "none")]
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        core::mem::swap(&mut parked, &mut *ORPHANED_MSI_ROUTES.lock());
    });
    #[cfg(not(target_os = "none"))]
    core::mem::swap(&mut parked, &mut *ORPHANED_MSI_ROUTES.lock());
    for route in parked {
        if crate::iommu::release_msi_route(&route) {
            MSI_VECTORS.lock().free(route.vector);
        }
    }
}

/// Host-pin evidence: the deferred-release queue's parked count.
#[cfg(test)]
pub(crate) fn orphaned_msi_route_count() -> usize {
    ORPHANED_MSI_ROUTES.lock().len()
}

/// F-EXPIRQ-REV-3 (corr-exp-irq): one queued IRQ delivery. The ISR
/// (`trigger_hardware_interrupt`) snapshots the binding under
/// `BOUND_INTERRUPTS` — a leaf lock — and hands off here; it may not
/// take `CAP_SPACE`/`THREADS` itself (KV-U-1: a preempted same-CPU
/// holder can never run to release them — e.g. the reclaim thread
/// holds `CAP_SPACE` with IF=1). The delivery leg runs in
/// `drain_pending_irq_deliveries` at syscall/reclaim/idle boundaries.
pub(crate) struct PendingIrqDelivery {
    pub irq: u16,
    pub notification: crate::cap::capability::Capability,
    pub badge: u64,
    pub msi: Option<MsiRoute>,
}

/// Capacity is the registry's bound: a live binding queues at most one
/// entry (same-`irq` arrivals coalesce by OR-ing `badge`, matching the
/// signal word's merge semantics), so a full queue means the registry
/// changed under a storm — overflow is counted, never silent.
const PENDING_IRQ_DELIVERIES_MAX: usize = BOUND_INTERRUPTS_MAX;

/// Leaf queue — the ISR pushes bare (brief spins only against the
/// drain's O(1) swap, which runs inside `without_interrupts` on
/// bare-metal so a same-CPU ISR can never wait on it).
static PENDING_IRQ_DELIVERIES: Mutex<
    heapless::Vec<PendingIrqDelivery, PENDING_IRQ_DELIVERIES_MAX>,
> = Mutex::new(heapless::Vec::new());

static PENDING_IRQ_DELIVERIES_DROPPED: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(0);

/// Publish flag — set AFTER the queue push (`flag ⇒ entry` ordering):
/// a drain that observes the flag always finds its entry, and a push
/// whose flag-set races a drain's flag-clear leaves the flag true for
/// the next pass.
static PENDING_IRQ_DELIVERY_FLAG: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

/// F-EXPIRQ-REV-3: enqueue a deferred delivery for `bound` — the ISR's
/// whole job after the registry snapshot. Coalesces on (irq, cdt pair,
/// route): badge OR-ing keeps repeated arrivals idempotent against the
/// signal word. Sets the publish flag last.
pub(crate) fn queue_pending_irq_delivery(entry: PendingIrqDelivery) {
    {
        let mut queue = PENDING_IRQ_DELIVERIES.lock();
        let existing = queue.iter_mut().find(|queued| {
            queued.irq == entry.irq
                && queued.notification.cdt_node == entry.notification.cdt_node
                && queued.notification.cdt_gen == entry.notification.cdt_gen
                && queued.msi == entry.msi
        });
        match existing {
            Some(queued) => queued.badge |= entry.badge,
            None => {
                if queue.push(entry).is_err() {
                    let dropped = PENDING_IRQ_DELIVERIES_DROPPED
                        .fetch_add(1, core::sync::atomic::Ordering::Relaxed)
                        + 1;
                    #[cfg(target_os = "none")]
                    crate::serial_println!(
                        "[IRQ] PENDING_IRQ_DELIVERIES full — delivery dropped ({} total)",
                        dropped
                    );
                    let _ = dropped;
                }
            }
        }
    }
    PENDING_IRQ_DELIVERY_FLAG.store(true, core::sync::atomic::Ordering::Release);
}

/// Host-pin evidence: deliveries the full queue dropped (F-3).
#[cfg(test)]
pub(crate) fn pending_irq_deliveries_dropped() -> u64 {
    PENDING_IRQ_DELIVERIES_DROPPED.load(core::sync::atomic::Ordering::Relaxed)
}

/// F-EXPIRQ-REV-3: run every queued IRQ delivery in thread context.
/// Called at the top of `dispatch`, `reclaim_thread_round`, the BSP/AP
/// idle loops, and `reap_dead_bound_interrupts` — syscall contexts run
/// IF=0 (F-22-12) and the idle/reclaim sites are the guaranteed
/// all-blocked progress points, so a queued signal always drains.
///
/// Per entry this is the old in-ISR leg through the shared consult
/// legs: `signal_notification_word_deliver` under `CAP_SPACE` (the
/// bound-first `signal_and_consume` consult inside, F-IPC4-REV-2), the
/// woken thread's `notification_bits` + `unblock_thread`, and on a dead
/// notification the slot eviction + line mask / authored-route orphan
/// -- all leaf runs, never under `BOUND_INTERRUPTS`.
pub fn drain_pending_irq_deliveries() {
    if !PENDING_IRQ_DELIVERY_FLAG.swap(false, core::sync::atomic::Ordering::Acquire) {
        return;
    }
    let mut work =
        heapless::Vec::<PendingIrqDelivery, PENDING_IRQ_DELIVERIES_MAX>::new();
    #[cfg(target_os = "none")]
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        core::mem::swap(&mut work, &mut *PENDING_IRQ_DELIVERIES.lock());
    });
    #[cfg(not(target_os = "none"))]
    core::mem::swap(&mut work, &mut *PENDING_IRQ_DELIVERIES.lock());
    for entry in work {
        // F-20-7 + IPC-FASE4-corr (F-IPC4-REV-2): the bound IRQ source
        // runs the same bound-consult legs the SYS_SIGNAL door uses --
        // a bound TCB parked `BlockedOnReceive` on an endpoint is
        // spliced and armed, not just the wait-queue head. One
        // CAP_SPACE hold covers consult + splice + pop.
        let delivered = crate::cap::space::CAP_SPACE
            .lock()
            .signal_notification_word_deliver(&entry.notification, entry.badge);
        match delivered {
            Some(crate::cap::space::SignalDelivery::BoundWaiter {
                thread_idx: bound_idx,
                generation: bound_gen,
                word: bound_word,
            }) => {
                // The door's BoundWaiter stamp, verbatim: the splice
                // already ran under the hold; arm the signal-class
                // wake and disarm the armed deadline.
                // w25-ipc-signal-wake (F-IE-1): stamp + wake both
                // revalidate the (idx, generation) the delivery
                // resolved under CAP_SPACE -- `alloc_slot` is not
                // CAP-serialized, so a remote delete+spawn in the
                // gap must not inherit the stamp or the wake.
                let armed = crate::sched::scheduler::with_tcb_mut_if_generation(
                    bound_idx,
                    bound_gen,
                    |tcb| {
                        tcb.notification_bits = bound_word;
                        tcb.ipc_notified = true;
                        tcb.ipc_deadline = 0;
                        tcb.ipc_timed_out = false;
                    },
                );
                if armed.is_some() {
                    crate::sched::scheduler::unblock_thread_if_generation(bound_idx, bound_gen);
                }
            }
            Some(crate::cap::space::SignalDelivery::QueueWaiter {
                thread_idx,
                generation,
                word,
            }) => {
                // w25-ipc-signal-wake (F-IE-1): same generation-exact
                // shape as the door arm -- the pop captured (idx,
                // generation) under CAP_SPACE; a recycled slot drops
                // the stamp and the wake.
                let armed = crate::sched::scheduler::with_tcb_mut_if_generation(
                    thread_idx,
                    generation,
                    |tcb| tcb.notification_bits = word,
                );
                if armed.is_some() {
                    crate::sched::scheduler::unblock_thread_if_generation(thread_idx, generation);
                }
            }
            Some(crate::cap::space::SignalDelivery::Idle) => {
                // Notification resolved but nothing consumed — the
                // waiting state was simply absent; delivery is dropped.
            }
            None => {
                // 24.8b/F-2: the retained Notification cap is dead — the
                // binding can never deliver again. Evict the slot and
                // mask the line so both return to circulation instead of
                // silently wedging forever. A-36-2: an MSI binding has no
                // RTE to mask — the authored IRTE's present bit is
                // written off directly (the drain runs in thread context
                // so `release_msi_route` under SMOKE_MANAGER is legal;
                // the parked orphan still covers a mid-drain teardown).
                // F-IRQ-1: every thread-side BOUND_INTERRUPTS hold runs
                // inside `without_interrupts` — the ISR's
                // `trigger_hardware_interrupt` takes the same leaf lock
                // bare at IF=0, so an IF=1 hold preempted by that IRQ
                // deadlocks the same CPU (the ORPHANED_MSI_ROUTES
                // precedent above).
                let mut evicted = false;
                let mut sweep = || {
                    let mut registry = BOUND_INTERRUPTS.lock();
                    for slot in registry.iter_mut() {
                        // class2-r3 (R-CLASS2-R2-1-1): the match carries the
                        // route too — a stale entry holds the PRE-release
                        // route (old `irte_owner_tag`), while a cross-CPU
                        // teardown+rebind re-minted the same vector under a
                        // different tag. Without `msi` in the predicate the
                        // sweep would evict the live re-minted entry (and
                        // park the stale clone) — with it, a stale entry
                        // matches nothing and parks nothing.
                        let same_entry = slot.as_ref().map_or(false, |reg| {
                            reg.irq == entry.irq
                                && reg.notification.cdt_node
                                    == entry.notification.cdt_node
                                && reg.notification.cdt_gen
                                    == entry.notification.cdt_gen
                                && reg.msi == entry.msi
                        });
                        if same_entry {
                            *slot = None;
                            evicted = true;
                        }
                    }
                };
                #[cfg(target_os = "none")]
                crate::arch::x86_64::interrupts::without_interrupts(&mut sweep);
                #[cfg(not(target_os = "none"))]
                sweep();
                // class2-r3 (R-CLASS2-R2-1-1): park/mask only when THIS
                // sweep actually evicted — inside the queue→drain window
                // a cross-CPU unbind/reap can release the route and a
                // rebind can re-mint slot + vector; an unconditional park
                // would queue a stale route whose drain-time release
                // frees the live re-minted binding (use-after-re-mint).
                if evicted {
                    if let Some(route) = entry.msi {
                        #[cfg(any(feature = "iommu-program", test))]
                        crate::syscall::orphan_msi_route(route);
                        #[cfg(feature = "iommu-program")]
                        crate::iommu::quiesce_msi_route(&route);
                        #[cfg(not(any(feature = "iommu-program", test)))]
                        let _ = route;
                    } else {
                        #[cfg(target_os = "none")]
                        mask_unbound_irq_line(entry.irq);
                    }
                    crate::serial_println!(
                        "[IRQ] bound IRQ {} reclaimed: notification cap is dead",
                        entry.irq
                    );
                }
            }
        }
    }
}

/// 24.8b/F-2: drop every line bound under `claim` — called from the
/// claim-revoke sweep (`cap::space::kill_claim_edges`) when the claim's
/// anchor dies. Each freed line is masked so the hardware stops
/// delivering for a domain that no longer exists, and the slot returns
/// to circulation (re-claim + re-bind of the same line works). Returns
/// the freed lines so the host harness can assert on the eviction.
///
/// The IOAPIC mask is bare-metal-only: the host harness does not mount
/// `crate::arch`, so the MMIO call is gated on `target_os = "none"`
/// while the registry eviction — the part under test — always runs.
pub fn unbind_irq_lines_for_claim(
    device: crate::platform::device_tree::DeviceId,
    claim_gen: u32,
) -> heapless::Vec<u16, 16> {
    let mut evicted = heapless::Vec::<BoundInterrupt, 16>::new();
    // F-IRQ-1: the claim-revoke sweep also runs at IF=1 (reclaim sti,
    // AP idle loop, BSP loop) — the hold is wrapped in
    // `without_interrupts` like the evict sweep above so the ISR-side
    // bare take can never deadlock it.
    let mut sweep = || {
        let mut registry = BOUND_INTERRUPTS.lock();
        for slot in registry.iter_mut() {
            let owned_by_claim = slot
                .as_ref()
                .map_or(false, |bound| bound.claim == Some((device, claim_gen)));
            if owned_by_claim {
                if let Some(bound) = slot.take() {
                    let _ = evicted.push(bound);
                }
            }
        }
    };
    #[cfg(target_os = "none")]
    crate::arch::x86_64::interrupts::without_interrupts(&mut sweep);
    #[cfg(not(target_os = "none"))]
    sweep();
    let mut lines = heapless::Vec::<u16, 16>::new();
    for bound in evicted {
        if let Some(route) = bound.msi {
            // A-36-2: an MSI binding releases its authored IRTE + band
            // index + reserved vector — the IOAPIC is never in the
            // path. `release_msi_route` is absent only where routes
            // can never be minted (no program surface).
            #[cfg(any(feature = "iommu-program", test))]
            let _released = crate::iommu::release_msi_route(&route);
            MSI_VECTORS.lock().free(route.vector);
        } else {
            // The IOAPIC mask is bare-metal-only: the host harness does
            // not mount `crate::arch`, so the MMIO call is gated on
            // `target_os = "none"` while the registry eviction — the
            // part under test — always runs.
            #[cfg(target_os = "none")]
            let _ = crate::arch::x86_64::ioapic::mask(bound.irq);
        }
        let _ = lines.push(bound.irq);
    }
    // class2-r2 (R-CLASS2-CORR-1-2): also drain the ISR-orphaned
    // routes — claim teardown is one of the two release paths that
    // consume the deferred queue.
    #[cfg(any(feature = "iommu-program", test))]
    drain_orphaned_msi_routes();
    lines
}

/// 24.8b/F-2: reclaim registry slots whose retained Notification cap is
/// already dead — such a binding can never deliver again, and leaving
/// it would wedge the slot and the line (the audit's "permanent
/// exhaustion" hole). Returns the freed lines for the caller to mask;
/// masking stays with the caller because `crate::arch` is not mounted
/// by the host harness.
///
/// Two-phase because `cap_still_live` needs `CAP_SPACE`, which is never
/// taken while `BOUND_INTERRUPTS` is held (lock order: `CAP_SPACE` →
/// `BOUND_INTERRUPTS` in the sweep).
///
/// F-EXPIRQ-REV-2 (corr-exp-irq): the reap also consults the recorded
/// `handler` edge — a dead door-minted IrqHandler means the binding can
/// never be acked again (`irq_ack_allowed`'s singleton leg needs a live
/// edge), so it is evicted on the same terms as a dead notification.
/// `handler == None` is the in-flight mint window — the door completes
/// or unwinds, so a `None` entry is never a zombie.
pub fn reap_dead_bound_interrupts() -> heapless::Vec<u16, 16> {
    // F-EXPIRQ-REV-3: flush queued deliveries first — a dead-cap
    // eviction queued mid-flight is either delivered here or evicted
    // by the drain's own dead-notification leg before the reap runs.
    drain_pending_irq_deliveries();
    let mut evicted = heapless::Vec::new();
    let mut snapshot = heapless::Vec::<BoundInterrupt, 16>::new();
    // F-IRQ-1: both registry holds in the reap take the same IRQ-atomic
    // shape as the evict sweep — callers run at IF=1 (bind doors, the
    // reclaim sweep) while the ISR takes the lock bare.
    let mut snap = || {
        let registry = BOUND_INTERRUPTS.lock();
        for bound in registry.iter().flatten() {
            let _ = snapshot.push(bound.clone());
        }
    };
    #[cfg(target_os = "none")]
    crate::arch::x86_64::interrupts::without_interrupts(&mut snap);
    #[cfg(not(target_os = "none"))]
    snap();
    for bound in snapshot {
        let notification_live =
            crate::cap::space::cap_still_live(&bound.notification);
        // F-EXPIRQ-REV-2: the minted handler is the ack authority — a
        // dead handler wedges the line exactly like a dead
        // notification. `None` = inside the door's mint window.
        let handler_dead = bound
            .handler
            .as_ref()
            .map_or(false, |handler| !crate::cap::space::cap_still_live(handler));
        if notification_live && !handler_dead {
            continue;
        }
        let mut evict = || {
            let mut registry = BOUND_INTERRUPTS.lock();
            for slot in registry.iter_mut() {
                let same_entry = slot.as_ref().map_or(false, |entry| {
                    entry.irq == bound.irq
                        && entry.notification.cdt_node == bound.notification.cdt_node
                        && entry.notification.cdt_gen == bound.notification.cdt_gen
                });
                if same_entry {
                    *slot = None;
                    let _ = evicted.push(bound.irq);
                    // A-36-2: a dead notification releases the authored
                    // route it rode on — same teardown as the claim sweep.
                    if let Some(route) = bound.msi {
                        // The entry was still registered when this sweep
                        // evicted it — the band slot still carries this
                        // route's tag, so the owner verdict is `true`.
                        #[cfg(any(feature = "iommu-program", test))]
                        let _released = crate::iommu::release_msi_route(&route);
                        MSI_VECTORS.lock().free(route.vector);
                    }
                }
            }
        };
        #[cfg(target_os = "none")]
        crate::arch::x86_64::interrupts::without_interrupts(&mut evict);
        #[cfg(not(target_os = "none"))]
        evict();
    }
    // class2-r2 (R-CLASS2-CORR-1-2): drain the ISR-orphaned routes
    // alongside the registry-held releases above — the sweep parks
    // what it cannot release in interrupt context.
    #[cfg(any(feature = "iommu-program", test))]
    drain_orphaned_msi_routes();
    evicted
}

#[path = "irq_mask.rs"]
mod irq_mask;

/// F-IRQ-11 / F-E2E-SVC-2: the bound consult and hardware effect are one
/// IRQ-atomic registry hold. BIND programs under the same registry lock;
/// IOAPIC takes only its own leaf lock. No CAP_SPACE/CDT acquisition here.
#[cfg(target_os = "none")]
pub(crate) fn mask_unbound_irq_line(irq: u16) {
    if irq >= crate::arch::x86_64::ioapic::MAX_IRQ_LINE {
        return; // Preserve INTx bounds and MSI's separate release path.
    }
    let commit = || irq_mask::mask_if_unbound(
        &BOUND_INTERRUPTS, irq, |entry| entry.irq,
        crate::arch::x86_64::ioapic::mask,
    );
    let _ = crate::arch::x86_64::interrupts::without_interrupts(commit);
}

/// Dedicated BSP profile: real IOAPIC mask readback and rebound preservation.
/// Uses a boot-only registry fixture; it does not inject IRQs or run syscalls.
#[cfg(all(feature = "sec01-irq11-selftest", target_os = "none"))]
pub(crate) fn irq11_native_self_test() {
    use crate::arch::x86_64::{interrupts, ioapic};
    use crate::cap::capability::{CapRights, CapType, Capability};
    interrupts::without_interrupts(|| {
        const LINE: u16 = 23; // Last entry of Q35's 24-entry IOAPIC.
        assert!(BOUND_INTERRUPTS.lock().iter().all(Option::is_none));
        let original = ioapic::probe_read_rte(LINE);
        ioapic::configure_irq(LINE, 55, 0, true).unwrap();
        ioapic::unmask(LINE).unwrap();
        assert_eq!(ioapic::probe_read_rte(LINE).0 & (1 << 16), 0);
        mask_unbound_irq_line(LINE);
        assert_ne!(ioapic::probe_read_rte(LINE).0 & (1 << 16), 0);
        crate::serial_println!("[IRQ11] unbound line masked: real RTE confirmed");
        BOUND_INTERRUPTS.lock()[0] = Some(BoundInterrupt {
            irq: LINE,
            notification: Capability::new(CapType::Notification, CapRights::ALL, 0),
            badge: 2, claim: None, msi: None, handler: None,
        });
        ioapic::configure_irq(LINE, 55, 0, true).unwrap();
        ioapic::unmask(LINE).unwrap();
        mask_unbound_irq_line(LINE);
        assert_eq!(ioapic::probe_read_rte(LINE).0 & (1 << 16), 0);
        crate::serial_println!("[IRQ11] rebound line remains unmasked: real RTE confirmed");
        BOUND_INTERRUPTS.lock()[0] = None;
        ioapic::probe_restore_rte(LINE, original);
        assert_eq!(ioapic::probe_read_rte(LINE), original);
        crate::serial_println!("[IRQ11] PASS RTE restored; BSP readback only");
    });
}

/// F-E2E-SVC-2: true while any registry entry still binds `irq`.
/// `BOUND_INTERRUPTS` is per-binding, not per-line — a reap that
/// evicts a dead binding on a line another live binding still
/// subscribes must NOT mask it: the physical line is shared, and an
/// unconditional mask leaves the survivor armed-but-never-firing
/// (observed: IRQ4 masked post-console-arm → UART RX dead → evidence
/// client's READ poll held the console epoch → every later HELLO got
/// `reason=busy` → the shell never reached its prompt).
pub fn irq_line_still_bound(irq: u16) -> bool {
    let mut found = false;
    let mut scan = || {
        let registry = BOUND_INTERRUPTS.lock();
        found = registry.iter().flatten().any(|b| b.irq == irq);
    };
    #[cfg(target_os = "none")]
    crate::arch::x86_64::interrupts::without_interrupts(&mut scan);
    #[cfg(not(target_os = "none"))]
    scan();
    found
}

/// A-36-2 (DQ-36-5(a)): the caller-visible re-arm for an MSI binding.
/// Edge semantics — `SYS_IRQ_ACK` on a minted MSI cap re-arms the
/// binding slot; there is no line to unmask because the reserved band
/// never enters the IOAPIC. Host-visible as the kernel's ack gate +
/// vector re-publication; the ISR's `trigger_hardware_interrupt` does
/// the actual `signal_and_consume`.
pub fn msi_rearm(vector: u16) -> bool {
    MSI_VECTORS.lock().is_allocated(vector)
}

/// 24.8b (IRQ_ACK ownership): is `ack_cap` a live authority over the
/// line `bound` describes? Two regimes:
///
/// - `bound.claim = Some(c)` — the line was bound under a device claim;
///   the acking cap must still be bound to that same claim
///   (`ownership::binding_of` propagates through `rebind_cap`, so caps
///   delegated inside the claim qualify). A cap whose edge was revoked
///   or rebound to another claim — or an unclaimed singleton — fails.
/// - `bound.claim = None` — the line was bound outside any claim (e.g.
///   a singleton minted from the system-management global). The least-
///   privilege check the object model supports there is "the presented
///   cap is a live singleton edge for exactly this line": the ack cap's
///   own `interrupt_singleton_line()` already pinned the same `bound.irq`,
///   so what remains is edge liveness — `is_valid_at` rejects a
///   revoked-but-not-yet-swept cap.
///
/// `CDT`/`CLAIM_TABLES` are leaf locks; taking them here is safe —
/// `BOUND_INTERRUPTS` is not held while this runs.
pub fn irq_ack_allowed(
    bound: &BoundInterrupt,
    ack_cap: &crate::cap::capability::Capability,
) -> bool {
    if !crate::cap::cdt::CDT
        .lock()
        .is_valid_at(ack_cap.cdt_node, ack_cap.cdt_gen)
    {
        return false;
    }
    match bound.claim {
        Some((device, claim_gen)) => {
            crate::platform::ownership::binding_of(ack_cap.cdt_node, ack_cap.cdt_gen)
                == Some((device, claim_gen))
        }
        None => true,
    }
}

/// Dispatches a system call.
///
/// Called from the assembly trampoline in `arch::x86_64::syscall`.
/// The syscall number is passed in RAX.
#[derive(Debug)]
#[repr(C)]
pub struct SyscallFrame {
    pub rax: u64,
    pub rdx: u64,
    pub rsi: u64,
    pub rdi: u64,
    pub rbx: u64,
    pub rbp: u64,
    pub r8: u64,
    pub r9: u64,
    pub r10: u64,
    pub r12: u64,
    pub r13: u64,
    pub r14: u64,
    pub r15: u64,
    pub user_rsp: u64,
    pub user_rflags: u64,
    pub user_rip: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct RecvOutput {
    pub(crate) sender_tid: u64,
    pub(crate) label: u64,
    pub(crate) length: u64,
    pub(crate) badge: u64,
    pub(crate) words: [u64; 8],
    /// Number of capabilities transferred with this message (0..3).
    pub(crate) extra_caps_count: u64,
    /// CPtr slots where transferred caps were deposited in receiver's CSpace.
    pub(crate) cap_slots: [u64; 3],
}

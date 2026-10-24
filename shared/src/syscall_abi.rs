//! # VeridianOS Syscall ABI
//!
//! Canonical definitions for system call numbers, capability types,
//! capability rights, and IPC message layout. This module is the single
//! source of truth shared by both the kernel and userland.
//!
//! **UNSTABLE (ARCH-DECISION-2 §5):** no stability promise before
//! Phase 8/9. INV-POSIX (§4): POSIX verbs live only in user-space
//! libraries. Components are spawned by the boot consumer, never by a
//! syscall (no SYS_SPAWN). The kernel dispatch twin is
//! `kernel/src/syscall/abi.rs` — the `abi_gates` drift test keeps both
//! in sync.
//! ## Register Convention (x86_64 `syscall`)
//!
//! | Register | Purpose             |
//! |----------|---------------------|
//! | RAX      | syscall number      |
//! | RDI      | arg1                |
//! | RSI      | arg2                |
//! | RDX      | arg3                |
//! | R10      | arg4                |
//! | R8       | arg5                |
//! | R9       | arg6 (extended ABI) |
//! | R12      | arg7 (extended ABI) |
//! | RAX (out)| return value        |
//!
//! ## Error Convention
//!
//! All syscalls return `u64::MAX` (`0xFFFF_FFFF_FFFF_FFFF`) on failure.
//! On success, the return value is syscall-specific (typically 0, or a
//! meaningful result like a provisioned address or TID).
//!
//! ## Per-Syscall Register Map
//!
//! | Syscall | RDI | RSI | RDX | R10 | R8 | R9 | R12 | Returns |
//! |---|---|---|---|---|---|---|---|---|
//! | `SYS_YIELD` | — | — | — | — | — | — | — | 0 |
//! | `SYS_SEND` | ep_cptr | word0 | label | extra_count | extra_ptr | num_caps | caps_ptr | 0 / MAX |
//! | `SYS_RECV` | ep_cptr | —ˣ | recv_window | — | — | — | — | word0 / MAX |
//! | `SYS_RETYPE` | ut_cptr | dest_cptr | obj_type | size_bits | count | — | — | 0 / MAX |
//! | `SYS_PRINT` | str_ptr | str_len | — | — | — | — | — | 0 / MAX |
//! | `SYS_THREAD_ID` | — | — | — | — | — | — | — | tid / MAX |
//! | `SYS_THREAD_ARG0` | — | — | — | — | — | — | — | arg0 / MAX |
//! | `SYS_CNODE_COPY` | src_cptr | dest_cn | dest_slot | — | — | — | — | 0 / MAX |
//! | `SYS_FRAME_MAP` | fr_cptr | vaddr | flags | — | — | — | — | 0 / MAX |
//! | `SYS_FRAME_UNMAP` | fr_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_FRAME_PROTECT` | fr_cptr | flags | — | — | — | — | — | 0 / MAX |
//! | `SYS_CSPACE_ROOT_RADIX` | — | — | — | — | — | — | — | bits / MAX |
//! | `SYS_TCB_BIND_CURRENT` | tcb_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_SET_PRIORITY` | tcb_cptr | priority | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_BIND_THREAD` | tcb_cptr | tid | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_SUSPEND` | tcb_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_RESUME` | tcb_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_CONFIGURE` | tcb_cptr | entry | stack† | vspace‡ | cspace§ | — | — | stack¶ / 0 / MAX |
//! | `SYS_TCB_START` | tcb_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_CREATE` | tcb_cptr | arg0 | argvᵃ | name_ptrᵇ | name_lenᵇ | — | — | tid / MAX |
//! | `SYS_TCB_DELETE` | tcb_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_CNODE_MINT` | src_cptr | dest_cn | dest_slot | rights | badge | — | — | 0 / MAX |
//! | `SYS_CNODE_MOVE` | src_cptr | dest_cn | dest_slot | — | — | — | — | 0 / MAX |
//! | `SYS_CNODE_REVOKE` | tgt_cptr | — | — | — | — | — | — | 0 / MAX | retained
//! | `SYS_SIGNAL` | notif_cptr | bits | — | — | — | — | — | 0 / MAX |
//! | `SYS_WAIT` | notif_cptr | — | — | — | — | — | — | word / MAX |
//! | `SYS_TCB_SET_FAULT_HANDLER` | tcb_cptr | ep_cptr | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_FAULT_REPLY` | tcb_cptr | action | (varies) | (varies) | (varies) | (varies) | (varies) | 0 / MAX |
//! | `SYS_TCB_FAULT_GET_SNAPSHOT` | tcb_cptr | out_ptr | — | — | — | — | — | 0 / MAX |
//! | `SYS_VSPACE_CREATE` | — | — | — | — | — | — | — | pml4_phys / MAX |
//! | `SYS_VSPACE_MAP_FRAME` | fr_cptr | vspaceʷ | vaddr | flags | — | — | — | 0 / MAX |
//! | `SYS_IOPORT_ENABLE` | tcb_cptr | ioport_cptr | — | — | — | — | — | 0 / MAX |
//! | `SYS_INTERRUPT_BIND` | intr_cptr | notif_cptr | badge | — | — | — | — | 0 / MAX |
//! | `SYS_CALL` | ep_cptr | word0 | label | extra_count | extra_ptr | num_caps | caps_ptr | word0 / MAX |
//! | `SYS_REPLY_RECV` | ep_cptr | reply_word0 | reply_label | —ʸ | recv_window | num_caps | caps_ptr | word0 / MAX |
//! | `SYS_POLICY_INJECT` | policy_cptr | rules_ptr | — | — | — | — | — | 0 / MAX |
//! | `SYS_IRQ_ACK` | intr_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_TCB_MIGRATE` | policy_cptr | tid | cpu | — | — | — | — | 0 / MAX |
//! | `SYS_SET_AFFINITY` | tcb_cptr | mask | — | — | — | — | — | 0 / MAX |
//! | `SYS_VSPACE_MAP_ANON`ᶻ | vaddr | size | flags | — | — | — | — | 0 / MAX |
//! | `SYS_VIRTIO_SETUP_QUEUE`ᶻ | cap_cptr | queue_idx | queue_size | desc_iova | avail_iova | used_iova | — | notify_off / 0 / MAX |
//! | `SYS_VIRTIO_NOTIFY`ᶻ | cap_cptr | queue_idx | — | — | — | — | — | 0 / MAX |
//! | `SYS_VIRTIO_READ_ISR`ᶻ | cap_cptr | — | — | — | — | — | — | isr / MAX |
//! | `SYS_VIRTIO_GET_STATUS`ᶻ | cap_cptr | — | — | — | — | — | — | status / MAX |
//! | `SYS_VIRTIO_SET_STATUS`ᶻ | cap_cptr | status | — | — | — | — | — | 0 / MAX |
//! | `SYS_VIRTIO_DMA_MAP`ᶻ | cap_cptr | vaddr | len | perms | — | — | — | iova / MAX |
//! | `SYS_VIRTIO_DMA_UNMAP`ᶻ | cap_cptr | iova | len | — | — | — | — | 0 / DENIEDⁱ / UNSUPPORTEDⁱ / MAX |
//! | `SYS_VIRTIO_BIND`ᶻ | cnode_cptr | slot | auth_cptr | handle | — | — | — | 0 / MAX |
//! | `SYS_VIRTIO_ROUNDTRIP_RESULT`ᶻ | cap_cptr | verdict | used_idx | checksum | — | — | — | 0 / MAX |
//! | `SYS_VIRTIO_READ_CFG`ᶻ | cap_cptr | offset | width(1|2|4|8) | — | — | — | — | value / MAX |
//! | `SYS_PROCESS_EXIT` | — | — | — | — | — | — | — | never / MAX |
//! | `SYS_VM_CREATE` | auth_cptr | dest_cn | dest_slot | backend_hint | — | — | — | backend / MAX |
//! | `SYS_VCPU_CREATE` | vm_cptr | dest_cn | dest_slot | — | — | — | — | idx / MAX |
//! | `SYS_VCPU_RUN` | vcpu_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_VCPU_PAUSE` | vcpu_cptr | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_GMEM_MAP` | gmem_cptr | frame_cptr | gpa | perms | — | — | — | 0 / MAX |
//! | `SYS_GMEM_UNMAP` | gmem_cptr | gpa | — | — | — | — | — | 0 / MAX |
//! | `SYS_VM_INJECT_INTERRUPT` | vm_cptr | vector | — | — | — | — | — | 0 / MAX |
//! | `SYS_VM_SET_MSR_INTERCEPT` | vm_cptr | msr | flags | — | — | — | — | 0 / MAX |
//! | `SYS_VM_SET_IO_INTERCEPT` | vm_cptr | port | flags | — | — | — | — | 0 / MAX |
//! | `SYS_VM_DERIVE_GMEM` | vm_cptr | dest_cn | dest_slot | — | — | — | — | 0 / MAX |
//! | `SYS_DMA_DOMAIN_CREATE` | auth_cptr | dest_cn | dest_slot | — | — | — | — | id / MAX |
//! | `SYS_DMA_DOMAIN_QUIESCE` | domain | — | — | — | — | — | — | 0 / MAX |
//! | `SYS_DMA_MAP` | domain | iova | frame_cptr | len | perms | — | — | 0 / MAX |
//! | `SYS_DMA_UNMAP` | domain | iova | len | — | — | — | — | 0 / MAX |
//! | `SYS_DMA_ATTACH_DEVICE` | domain | — | — | — | device_cptr | — | — | 0 / MAX |
//! | `SYS_DMA_DETACH_DEVICE` | domain | — | — | — | device_cptr | — | — | 0 / MAX |
//! | `SYS_DMA_DOMAIN_GETFAULT` | domain | — | — | — | — | — | — | 0†† / MAX |
//! | `SYS_DMA_DOMAIN_BIND_NOTIFICATION` | domain | notif_cptr | — | — | — | — | — | 0 / MAX |
//! | `SYS_DMA_DOMAIN_INVALIDATE` | domain | iova | len | — | — | — | — | 0 / typed |
//! | `SYS_DMA_DEVICE_QUIESCE` | device_cptr | — | — | — | — | — | — | 0 / typed |
//! | `SYS_VSPACE_DESTROY` | vspaceʷ | — | — | — | — | — | — | 0 / MAX |
//!
//! ### `SYS_RECV` / `SYS_REPLY_RECV` / `SYS_CALL` Extended Registers
//!
//! - **ˣ** `SYS_RECV`: RSI is unused (must be 0). The optional
//!   `RecvOutput` out-pointer rides in **R14** (0 = no copyout); RDX is the
//!   optional zero-copy receive window (page-aligned, < 2^47; 0 = none).
//!   R15 carries the C1 timeout in microseconds (0 = block forever), as on
//!   all blocking IPC syscalls.
//! - **ʸ** `SYS_REPLY_RECV`: R10 must be 0 — reply extra words are
//!   rejected fail-closed (ADR-0010). R8 is the receive window, R9/R12 the
//!   reply cap transfer (count, CPtr array ptr), R14 the next-receive
//!   `RecvOutput` out-pointer.
//! - `SYS_WAIT` (lane-08 IRQ stage-1): R15 carries an optional bounded
//!   deadline in microseconds (0 = block forever, the pre-existing
//!   semantic). On expiry the waiter wakes with `SYS_ERR_IPC_TIMEOUT`
//!   instead of a notification word; a notification delivered before the
//!   deadline returns the latched word as before. The timeout arms only
//!   on the block path — a nonzero latched word still returns
//!   immediately regardless of R15.
//! - `SYS_CALL`: R14 is accepted for ABI symmetry but the reply is
//!   register-delivered (RAX=word0, RDX=label, RDI=badge, R9=cap_count,
//!   R12=first cap slot); no `RecvOutput` copyout occurs on the reply path
//!   (ADR-0010 word parity).
//! - **ʷ** `SYS_VSPACE_MAP_FRAME`: RSI is the target VSpace PML4 physical
//!   address returned by `SYS_VSPACE_CREATE`; 0 maps into the caller's own
//!   VSpace. Requires a Frame/IoMem cap with WRITE. On `SYS_VSPACE_DESTROY`
//!   the same handle rides RDI: owner-exact teardown — the caller's CSpace
//!   root must still own the `CREATED_VSPACES` record, so a process can
//!   destroy only the address spaces it created itself. Runs after the
//!   caller's cap revokes have unmapped the leaf frames (a live record is
//!   what `unmap_frame_translations` pins while it walks).
//! - **ᶻ** Feature-gated: `SYS_VIRTIO_*` dispatch exists only under the
//!   kernel `virtio` feature, `SYS_VSPACE_MAP_ANON` under
//!   `vspace-map-anon`; otherwise the number falls to the unknown-syscall
//!   arm and returns `u64::MAX`.
//! - **††** `SYS_DMA_DOMAIN_GETFAULT`: on a recorded fault (RAX=0) the
//!   record is returned in RSI=reason, RDX=iova, R10=device_attachment_id.
//! - **ⁱ** `SYS_VIRTIO_DMA_UNMAP` (Lane-08 audit closeout): exact-match
//!   contract — `(iova, len)` must name the recorded DMA window, else
//!   `SYS_ERR_DMA_DENIED` (nothing was unmapped). The verb reports
//!   `SYS_ERR_DMA_UNSUPPORTED` when no translation backend can exist
//!   — a build without `iommu-program`, or a bound device with no
//!   programmed domain — since nothing could ever have been mapped.
//!   On commit the record retires after the IOTLB flush, so a repeated
//!   unmap of the same range reports nothing-mapped: never a silent `0`.
//!
//! ### `SYS_TCB_CREATE` Notes
//!
//! - **ᵃ** `argv` (RDX): packed startup-argument descriptor —
//!   `(arg_len << USER_ARGV_LEN_SHIFT) | arg_page_va`. The kernel stores
//!   it on the TCB; `SYS_TCB_CONFIGURE` then seeds the child entry ABI
//!   with `RDI = arg_page_va`, `RSI = arg_len` (the same registers
//!   `Context::new_user_thread` wires into the IRETQ frame). `0` is the
//!   legacy no-args value — the sole value older callers may emit —
//!   and yields the historical zeroed `RDI`/`RSI`. Refused (`MAX`)
//!   when `va == 0`, `va >= USER_CANONICAL_TOP`, or
//!   `len !in 1..=USER_ARGV_MAX_LEN`; the descriptor is a register-seed
//!   only — the kernel never dereferences it, so no mapping of `va` is
//!   required at create time (the loader maps the page beforehand).
//! - **ᵇ** `name_ptr`/`name_len` (R10/R8): optional debug-name copyin —
//!   LANE-09 thread naming. When `name_len != 0` the kernel copies
//!   `name_len` bytes (bounded at `USER_TCB_NAME_MAX_LEN`) out of the
//!   CALLER's VSpace at `name_ptr` into the new TCB's `name` field —
//!   the same `[u8; 32]`/`name_len` slot `Tcb::new` fills, so the
//!   `[SCHED]`, `[FAULT]` and watchdog prints carry the component name
//!   instead of the placeholder. `name_len == 0` is the legacy
//!   reserved-zero form (every pre-name caller emits `0`/`0`) and
//!   yields `"tcb-child"`. Refused (`MAX`) when
//!   `name_len > USER_TCB_NAME_MAX_LEN`, `name_len != 0` with
//!   `name_ptr == 0`, the range is unmapped/non-user, or the bytes are
//!   not UTF-8 — the same fail-closed style as the argv descriptor.
//!   Observability-only: the field is never a lookup key, and the
//!   kernel keeps its one-byte NUL-hygiene margin inside the field
//!   (`Tcb::new` stores at most 31 bytes).
//!
//! ### `SYS_TCB_CONFIGURE` Notes
//!
//! - **†** `stack_top=0`: kernel auto-provisions a 4 KiB stack frame, returns provisioned top in RAX.
//! - **‡** `vspace_root=0`: keep the target's current VSpace root.
//! - **§** `cspace_cptr=0`: keep the target's current CSpace root.
//! - **¶** When auto-provisioning, RAX = provisioned stack top. When manual, RAX = 0.
//!
//! ### `SYS_TCB_FAULT_REPLY` Extended Args by Action
//!
//! | Action | RDX | R10 | R8 | R9 | R12 |
//! |---|---|---|---|---|---|
//! | `RESTART` (0) | — | — | — | — | — |
//! | `RESUME` (1) | — | — | — | — | — |
//! | `RESTART_AT` (2) | entry | — | — | — | — |
//! | `PATCH_CONTEXT` (3) | mask | rip | rsp | rflags | rax |

// ── Syscall Numbers ────────────────────────────────────────────────

pub const SYS_YIELD: u64 = 0;
pub const SYS_SEND: u64 = 1;
pub const SYS_RECV: u64 = 2;
pub const SYS_RETYPE: u64 = 3;
pub const SYS_PRINT: u64 = 4;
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
/// A3 (PLAN-PHASE7 7.3): self process exit (never returns on success).
pub const SYS_PROCESS_EXIT: u64 = 49;

// ── R0.5 common virtualization ABI (Phase 14) ──────────────────────────
//
// Capability-mediated Vm/Vcpu/GuestMemory lifecycle
// (`docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md`). There is deliberately
// NO destroy syscall — teardown is capability-lifecycle behavior (R0.5 §9).
// Creation is authority-gated (§1.4): `SYS_VM_CREATE` requires a
// `CapType::VirtioDevice` grant whose `object_ref` names a
// kernel-registered virtualization-authority object (tagged `object_ref`,
// mint-once, kernel-provisioned — never retypeable from Untyped).
/// `Vm::create` — RDI=authority_cptr RSI=dest_cnode RDX=dest_slot
/// R10=backend_hint → backend kind (`VM_BACKEND_*`) / `MAX`.
pub const SYS_VM_CREATE: u64 = 50;
/// `Vcpu::create` — RDI=vm_cptr (WRITE) RSI=dest_cnode RDX=dest_slot →
/// vcpu table index / `MAX`.
pub const SYS_VCPU_CREATE: u64 = 51;
/// `Vcpu::run` — RDI=vcpu_cptr → `0` / `MAX` (VmExit reporting: 14.3).
pub const SYS_VCPU_RUN: u64 = 52;
/// `Vcpu::pause` — RDI=vcpu_cptr → `0` / `MAX` (14.3).
pub const SYS_VCPU_PAUSE: u64 = 53;
/// `GuestMemory::map` — RDI=gmem_cptr RSI=frame_cptr RDX=gpa R10=perms →
/// `0` / `MAX` (14.2).
pub const SYS_GMEM_MAP: u64 = 54;
/// `GuestMemory::unmap` — RDI=gmem_cptr RSI=gpa → `0` / `MAX` (14.2).
pub const SYS_GMEM_UNMAP: u64 = 55;
/// `Vm::inject_interrupt` — RDI=vm_cptr RSI=vector → `0` / `MAX` (14.2).
pub const SYS_VM_INJECT_INTERRUPT: u64 = 56;
/// `Vm::set_msr_intercept` — RDI=vm_cptr RSI=msr RDX=flags → `0`/`MAX` (14.2).
pub const SYS_VM_SET_MSR_INTERCEPT: u64 = 57;
/// `Vm::set_io_intercept` — RDI=vm_cptr RSI=port RDX=flags → `0`/`MAX` (14.2).
pub const SYS_VM_SET_IO_INTERCEPT: u64 = 58;
/// `Vm::derive_gmem` — RDI=vm_cptr (GRANT) RSI=dest_cnode RDX=dest_slot →
/// `0` / `MAX`; the GuestMemory cap lands as a CDT child of the Vm cap.
pub const SYS_VM_DERIVE_GMEM: u64 = 59;

// ── R0.6 DMA-domain surface (Phase 18) ────────────────────────────────
/// `DmaDomain::create` — RDI=authority_cptr (WRITE on a VirtioDevice grant
/// or Vm cap) RSI=dest_cnode RDX=dest_slot → domain object id / `MAX` (§2.3).
pub const SYS_DMA_DOMAIN_CREATE: u64 = 60;
/// `DmaDomain::quiesce` — RDI=domain_cptr (WRITE) → `0` / `MAX` (§3.2).
pub const SYS_DMA_DOMAIN_QUIESCE: u64 = 61;
/// `DmaDomain::map(domain, iova, frame_cptr, len, perms)` —
/// RDI=domain_cptr RSI=iova RDX=frame_cptr R10=len R8=perms → `0` / `MAX`.
/// The RSI/RDX order is the ratified R0.6 §2.6 order (F-6, pinned by
/// `abi_gates::sys_dma_map_argument_order_is_pinned`).
pub const SYS_DMA_MAP: u64 = 62;
/// `DmaDomain::unmap` — RDI=domain_cptr RSI=iova RDX=len → `0` / `MAX` (§2.5).
pub const SYS_DMA_UNMAP: u64 = 63;
/// `DmaDomain::attach_device` — RDI=domain_cptr R8=device_cptr → `0`/`MAX` (§6).
pub const SYS_DMA_ATTACH_DEVICE: u64 = 64;
/// `DmaDomain::detach_device` — RDI=domain_cptr R8=device_cptr → `0`/`MAX` (§6.6).
pub const SYS_DMA_DETACH_DEVICE: u64 = 65;
/// `DmaDomain::get_fault` — RDI=domain_cptr → `0` / `MAX`; on a recorded
/// fault RSI=reason RDX=iova R10=device_attachment_id (§4.6).
pub const SYS_DMA_DOMAIN_GETFAULT: u64 = 66;
/// `DmaDomain::bind_notification` — RDI=domain_cptr (WRITE)
/// RSI=notification_cptr (WRITE) → `0` / `MAX`. Registers the
/// caller-held Notification as the domain's §4.6 fault sink
/// (generation-exact binding, R-16-D). Re-bind replaces; a dead
/// binding is released by the fault path.
pub const SYS_DMA_DOMAIN_BIND_NOTIFICATION: u64 = 67;
/// `DmaDomain::invalidate` — RDI=domain_cptr (WRITE) RSI=iova RDX=len
/// → `0` / typed DMA error. Domain-scoped IOTLB invalidation through
/// the real backend ops (F-19): page-aligned nonzero range; the domain
/// must hold a materialized `GuestCandidate` IOMMU domain with bound
/// authority. Fail-closed; no bookkeeping mutation precedes the
/// hardware proof.
pub const SYS_DMA_DOMAIN_INVALIDATE: u64 = 68;
/// `DmaDevice::quiesce` — RDI=device_cptr (WRITE on `VirtioDevice`) →
/// `0` / typed DMA error. Device-side quiesce proof before domain
/// teardown: requires the domain's live attachment record; transport
/// reset + IOMMU event-log drain, then the armed-queue table clears.
pub const SYS_DMA_DEVICE_QUIESCE: u64 = 69;

/// `VSpace::destroy` — RDI=vspace_root (a PML4 physical address returned
/// by `SYS_VSPACE_CREATE`) → `0` / `MAX`. Owner-exact: the caller's
/// CSpace root must still own the `CREATED_VSPACES` record, so an agent
/// tears down only the address spaces it created; the record-present +
/// owner-match + affinity/`destroying`/`walk_pins` claim is the same
/// atomic check the orphan sweep uses. Callers run it AFTER their cap
/// revokes have unmapped the leaf frames — `unmap_frame_translations`
/// pins the live record while it walks, so destroying first would
/// strand every leaf frame as a `SYS_ERR_RECLAIM_RETAINED` orphan.
/// Allocated past the reserved R0.6 block (68–69 stay reserved).
pub const SYS_VSPACE_DESTROY: u64 = 70;

// ── Lane-07 service liveness ─────────────────────────────────────────
/// `Tcb::state` probe keyed by TID — `SYS_TCB_STATE(tid)`: RDI = tid →
/// RAX = the schedulable `ThreadState` discriminant, or `u64::MAX` when
/// the tid names nothing a caller could still reach (absent/recycled
/// slot, `dying`, or permanently `Inactive`). Read-only and cap-free:
/// the tid is the same kernel-delivered identity the IPC receive path
/// already returns as `sender_tid`, and tids are allocated monotonically
/// so a recycled slot can never alias the probe target. Backing verb for
/// the registry's lazy-liveness sweep (a dead binding's endpoint is a
/// dead letter, so the lookup tombstones it instead of resolving).
pub const SYS_TCB_STATE: u64 = 71;

// ── Lane-09 spawn-pool cycle reset ─────────────────────────────────────
/// `SYS_UNTYPED_RESET(cptr)` — RDI = cptr of an Untyped cap in the
/// caller's root CNode (must carry WRITE). RAX = 0 on reset; the
/// untyped's watermark zeroes so the pool's whole range is carvable
/// again. The reset is gated on object-level emptiness: it answers
/// `SYS_ERR_UNTYPED_BUSY` while ANY registry object still carries the
/// untyped's `ParentRef::Untyped` stamp — a live spawn generation (or
/// a retained reclaim residual) keeps the pool draining, and the
/// caller retries at the next reap edge. `u64::MAX` on a bad cptr,
/// non-Untyped type, missing WRITE right, or a dead/recycled cap.
///
/// Unlike `SYS_CNODE_REVOKE` this keeps the cap itself installed —
/// authority is preserved, only the bump pointer returns to base. The
/// carve/reset ordering is race-free: `retype` and the reset check run
/// under the same `CAP_SPACE` hold, so a mid-flight spawn either
/// already holds a live child (busy) or has carved nothing (the reset
/// stands and its next carve just consumes the fresh watermark).
///
/// Allocated at the first free number after `SYS_KLOG_READ` — merging
/// must never renumber a published syscall.
pub const SYS_UNTYPED_RESET: u64 = 75;

// ── Lane-01 diagnostics surface ────────────────────────────────────────
// `SYS_KLOG_READ` takes the first free slot after lane-owned 70/71 —
// merging must never renumber a published syscall.
/// `SYS_KLOG_READ(dst, len, flags, policy_cptr)` — read the kernel log
/// ring (the byte-exact mirror of the COM1 serial stream) into a user
/// buffer. RDI = user dst, RSI = len (clamped to `klog::KLOG_SIZE`),
/// RDX = flags, R10 = Policy authority CPtr (consuming modes only).
/// Modes (Hark F-5 strict decode — any other flags value, including
/// unknown bits or CLEAR|PEEK, is refused `u64::MAX`):
///   0 (consume): copy out and advance the SHARED read cursor — needs a
///     Policy cap with READ in R10 (`u64::MAX` otherwise). The cursor
///     advances only past bytes whose copy-out succeeded.
///   `KLOG_READ_F_CLEAR` (bit0): advance the cursor to the write head
///     without copying (`dmesg -c`; dst may be null) — needs Policy READ.
///   `KLOG_READ_F_PEEK` (bit1): copy out WITHOUT advancing the cursor —
///     cap-free (R10 ignored): the bytes already leave the machine on
///     COM1 and nothing is mutated.
/// Returns `(dropped_total << 32) | bytes_moved` — dropped_total is the
/// cumulative count of bytes overwritten before being read, so callers
/// always learn the evidence was truncated. A copy-out fault returns
/// `u64::MAX` when no byte was delivered, else the partial count.
pub const SYS_KLOG_READ: u64 = 72;
/// `SYS_KLOG_READ` flag bit0: drain-only, no copyout (Policy READ).
pub const KLOG_READ_F_CLEAR: u64 = 1;
/// `SYS_KLOG_READ` flag bit1: non-destructive read, cap-free (Hark F-5).
pub const KLOG_READ_F_PEEK: u64 = 2;

// ── Lane-06 stall watchdog (production diagnostic) ────────────────────
// `SYS_STALLWATCH` takes the next free slot after 72 — merging must
// never renumber a published syscall.
/// `SYS_STALLWATCH(op, arg0, arg1)` — console for the COM1-silence
/// stall watchdog (docs/ring0/STALLWATCH.md): a timer-tick diagnostic
/// that dumps the TCB table + core queues as `[WATCHDOG]` records when
/// the COM1 byte heartbeat stalls. RDI = op, RSI/RDX = op args.
/// Returns the packed status word — bit0 = armed, bit1 = COM1 mute
/// window live, bits[31:8] = dumps emitted (auto + manual),
/// bits[55:32] = COM1 bytes dropped under mute — or `u64::MAX` on a
/// bad op. Cap-free: arming only changes diagnostic verbosity and the
/// dump bytes already leave the machine on COM1 (SYS_KLOG_READ
/// precedent). Ops:
///   STATUS (0): no args — report the packed status word.
///   ARM (1): arm the dump (`stallwatch on`).
///   DISARM (2): disarm (`stallwatch off`).
///   MUTE (3): arg0 = delay ticks, arg1 = duration ticks — schedule a
///     COM1 silence window (write_byte drops bytes inside it) so a
///     real stall can be induced on a live system. Clamped to
///     `stallwatch::MUTE_MAX_TICKS`.
///   DUMP (4): force one snapshot now regardless of the quiet clock.
pub const SYS_STALLWATCH: u64 = 73;
pub const STALLWATCH_OP_STATUS: u64 = 0;
pub const STALLWATCH_OP_ARM: u64 = 1;
pub const STALLWATCH_OP_DISARM: u64 = 2;
pub const STALLWATCH_OP_MUTE: u64 = 3;
pub const STALLWATCH_OP_DUMP: u64 = 4;// ── Lane-08 virtio-rng entropy surface ──────────────────────────────
// `SYS_GET_RANDOM` takes the next free slot after `SYS_STALLWATCH` —
// merging must never renumber a published syscall.
/// `SYS_GET_RANDOM(dst, len, flags)` — drain the kernel entropy pool
/// (`crate::entropy::ENTROPY_POOL`) into a user buffer. RDI = user dst,
/// RSI = len (clamped per call to `entropy::GET_RANDOM_MAX_LEN` = 64,
/// a quarter of the pool — Hark F-6), RDX = flags
/// (none defined — any nonzero value is refused `u64::MAX`). Returns
/// the number of bytes copied — less than `len` (possibly 0) when the
/// pool holds less; drain semantics mean each byte is served at most
/// once. When the pool is empty and the `virtio-rng` device stayed
/// armed from boot, the dispatch first posts one fresh device request
/// (`virtio::rng_boot::refill_pool`); absent the device/profile the
/// pool is simply empty and the return is an honest 0 — never
/// fabricated bytes. `u64::MAX` on a bad user range or unknown flags.
/// Cap-free and read-only: the bytes came from a device queue the
/// kernel owns; this only makes them reachable from ring 3.
pub const SYS_GET_RANDOM: u64 = 74;

// `SYS_VIRTIO_READ_CFG` takes the next free slot after `SYS_GET_RANDOM` —
// merging must never renumber a published syscall.
/// `SYS_VIRTIO_READ_CFG(cap_cptr, offset, len)` — read `len` bytes
/// (`1 | 2 | 4 | 8`) at `offset` inside the bound device’s `device_cfg`
/// capability window — the device-owned config facts a `VirtioDevice`
/// cap holder is entitled to observe (the virtio-net claimer’s MAC).
/// Fail-closed on a missing `device_cfg` cap, a wild width, or an
/// `(offset + len)` outside the cap `length` / the granted BAR. Read-
/// only — no device state is written or latched.
pub const SYS_VIRTIO_READ_CFG: u64 = 76;
// ── Lane-04 host-console guest bridge ────────────────────────────────
/// `SYS_GUEST_RUN(op)` — RDI selects the operation:
///   `GUEST_RUN_OP_ATTACH` (0) — attach the caller to the lane-04
///     Linux guest console session. A session parked by a previous
///     `~.` detach RESUMES — the frozen vCPU, guest RAM, and COM2
///     transport state all survive the detach window. Without a park
///     (or on the VMX backend, which never parks) a fresh guest boots.
///     The kernel claims the physical COM1 wire
///     for the run and the arch backend drains host keystrokes through
///     the `~.` escape parser into the guest's emulated COM2 transport
///     ring, mirroring COM2 TX back onto COM1 verbatim so a real
///     `busybox sh -i` prompt echoes. Returns a packed session report
///     (reason[0:2] | detach-bit4 | resumed-bit5 | parked-bit6 |
///     tx[8:31] | rx_guest[32:55] | session_id[56:63]) on session end —
///     `~.` detach, payload poweroff, quiet-limit, or exit cap — or a
///     `SYS_ERR_GUEST_*` typed error when the backend refuses to arm.
///     `parked` (bit 6) means the guest is still resident and the next
///     ATTACH resumes it — SVM only: on the VMX backend `~.` always
///     tears the guest down, so a VMX detach reports bit 4 with bit 6
///     clear ("detached, guest stopped") and never promises a resume
///     the backend cannot honour.
///   `GUEST_RUN_OP_KILL` (1) — bounded lifecycle for the parked
///     session: §9.5 ASID-scoped teardown flush through the
///     `vm_doorbell` coordinator on the recorded run-CPU history, then
///     free. A flush failure quarantines the session (retained, never
///     freed). Returns a `GUEST_KILL_*` code, not a session report.
///   `GUEST_RUN_OP_FRESH` (2) — attach after retiring any parked
///     session through the same teardown path (`guest new`).
/// Only ONE concurrent session; the run is bound to the lane-04 payload 54778b1ba (feat(lane04): persistent guest session — SYS_GUEST_RUN op dispatch + SVM park/reattach/kill wiring)
/// contract (a feature-gated smoke payload, not a general VM verb —
/// generic `Vm`/`Vcpu` cap flows are the R0.5 ABI).
pub const SYS_GUEST_RUN: u64 = 77;

/// `SYS_GUEST_RUN` RDI op selectors.
pub const GUEST_RUN_OP_ATTACH: u64 = 0;
pub const GUEST_RUN_OP_KILL: u64 = 1;
pub const GUEST_RUN_OP_FRESH: u64 = 2;

/// `GUEST_RUN_OP_KILL` return codes (not a session report — the verb
/// decodes these contextually).
///   0 — no session was parked (nothing to tear down).
///   1 — the parked session's ASID was flushed and its resources freed.
///   2 — the teardown flush failed: the session is QUARANTINED —
///       retained, never freed, and no longer resumable.
pub const GUEST_KILL_NONE: u64 = 0;
pub const GUEST_KILL_TORN_DOWN: u64 = 1;
pub const GUEST_KILL_QUARANTINED: u64 = 2;
/// Session-end reason codes packed into the `SYS_GUEST_RUN` return.
pub const GUEST_RUN_END_DETACH: u64 = 0;
pub const GUEST_RUN_END_POWEROFF: u64 = 1;
pub const GUEST_RUN_END_QUIET: u64 = 2;
pub const GUEST_RUN_END_CAP: u64 = 3;
pub const GUEST_RUN_END_FAULT: u64 = 4;
/// `SYS_ERR_GUEST_*` — Lane-04 console run refused/failed (allocated at
/// `MAX-20..`, above every shipped typed-error block).
/// Unsupported: no lane-04 backend compiled in, or the CPU
/// virtualization probe fails.
pub const SYS_ERR_GUEST_UNSUPPORTED: u64 = u64::MAX - 20;
/// A guest console session is already armed — the bridge is
/// single-client (one physical COM1 wire).
pub const SYS_ERR_GUEST_ACTIVE: u64 = u64::MAX - 21;
/// The lane-04 Linux payload is not built into this image.
pub const SYS_ERR_GUEST_PAYLOAD: u64 = u64::MAX - 22;
/// The caller is not on CPU0 — the kernel armed a self-migration and
/// this value tells the caller to `SYS_YIELD` once and retry.
pub const SYS_ERR_GUEST_RETRY: u64 = u64::MAX - 23;
/// `SYS_ERR_GUEST_OP`: the RDI op selector is not one of
/// `GUEST_RUN_OP_ATTACH`/`_KILL`/`_FRESH` — refused without touching
/// any parked or armed state.
pub const SYS_ERR_GUEST_OP: u64 = u64::MAX - 24;

/// `SYS_VM_CREATE` backend hint / return encodings.
pub const VM_BACKEND_AUTO: u64 = 0;
pub const VM_BACKEND_VMX: u64 = 1;
pub const VM_BACKEND_SVM: u64 = 2;

// ── C1/C3 (PLAN-PHASE7 7.4) — IPC timeout + copyout policy ─────────────
//
// POLICY (pre-R0.12 discipline — ABI/wire change note):
// * R15 on the blocking IPC syscalls (SEND/RECV/CALL/REPLY_RECV) carries
//   the timeout in MICROSECONDS; 0 blocks forever (the previous contract).
// * On expiry the caller wakes with SYS_ERR_IPC_TIMEOUT — a typed error,
//   never an ambiguous success; the one-shot sender-error semantics are
//   unchanged.
// * C3 copyout-after-commit: if the receiver's output buffer rejects the
//   copy after the message/caps committed, the message is lost, deposited
//   caps REMAIN in the receiver's CSpace (no rollback of a committed
//   transfer), and the receiver gets SYS_ERR_IPC_COPYOUT. This holds at
//   EVERY copyout site — receiver-context (SYS_RECV) and sender-context
//   (SYS_CALL delivery into the woken server, SYS_REPLY_RECV reply into
//   the woken client) alike; a woken thread never observes a success
//   shape over an unwritten buffer. The arch register-switch fastpaths
//   (CALL/REPLY_RECV) are copyout-free by construction: any out-struct
//   request (a REPLY_RECV receive out-ptr in R14, or a non-CALL reply
//   target's out-ptr in RSI) is gated to the complete slowpath
//   (PLAN-PHASE10 10.1).
// * ADR-0010 (RATIFIED-B, 2026-09-08): replies carry word0 + label +
//   caps only — the REPLY_RECV receive window occupies R8, so reply
//   extra-words are REJECTED fail-closed on both sides (the kernel arm
//   and `ipc_reply_recv` on length > 1). Bulk reply data moves over the
//   service chunk stream (ADR-0009) or a granted frame — never reply
//   words. This asymmetry is the final contract.
pub const SYS_ERR_IPC_TIMEOUT: u64 = u64::MAX - 1;
pub const SYS_ERR_IPC_COPYOUT: u64 = u64::MAX - 2;

// ── R0.5 typed VM errors (Phase 14.2/A2) ───────────────────────────────
//
// Generic `u64::MAX` is insufficient to distinguish an unsupported backend
// row from a rights/authority/CDT denial. The kernel's `VmmError` surface
// maps onto these typed return codes.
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

// ── L07 dead-endpoint delivery ────────────────────────────────────────
/// The thread a blocked IPC was bound to died before the transfer could
/// complete: a reply-waiting `SYS_CALL` caller whose server was deleted,
/// or a sender queued on an endpoint whose last engaged receiver died
/// with no other receiver parked. Bounded failure — the waiter gets this
/// typed error instead of wedging on a dead service. Also returned
/// immediately by `SYS_SEND`/`SYS_CALL` to an endpoint latched
/// server-dead (until a live receiver re-engages it).
pub const SYS_ERR_IPC_PEER_DEAD: u64 = u64::MAX - 10;

// ── LANE-09 bounded-wait resource refusal ──────────────────────────────
/// The caller supplied a nonzero R15 deadline but the owning core's timer
/// queue (a bounded `MAX_TIMERS` heap) could not accept the event even
/// after its stale entries were purged — the requested *bound* cannot be
/// honoured, so the wait is REFUSED before blocking instead of silently
/// degrading into an unbounded wait. Distinct from SYS_ERR_IPC_TIMEOUT
/// (which means the deadline actually fired): a caller may retry, fall
/// back to an unbounded wait (R15 = 0), or propagate. The wait's queue
/// link is unlinked before return, so no state lingers. Applies to every
/// bounded blocking verb — SYS_SEND / SYS_RECV / SYS_CALL /
/// SYS_REPLY_RECV / SYS_WAIT — only when R15 != 0. Unreachable in the
/// current model (MAX_TIMERS >= MAX_THREADS, one deadline per thread);
/// kept as the honest refusal for any future bound relaxation.
pub const SYS_ERR_TIMER_EXHAUSTED: u64 = u64::MAX - 11;

// ── LANE-09 spawn-pool reset refusal ───────────────────────────────────
/// `SYS_UNTYPED_RESET` busy verdict: at least one live registry object
/// still carries the untyped's parent stamp — the pool keeps draining
/// until the last reap lands. Transient and honest: the caller retries
/// at a later reap edge, never waits inside the syscall.
pub const SYS_ERR_UNTYPED_BUSY: u64 = u64::MAX - 12;

// ── R0.5 guest-memory map permission flags (Phase 14.2/A2) ─────────────
pub const GMAP_PERM_READ: u64 = 1 << 0;
pub const GMAP_PERM_WRITE: u64 = 1 << 1;
pub const GMAP_PERM_EXEC: u64 = 1 << 2;

// ── R0.5 intercept flag bits (Phase 14.2/A2) ───────────────────────────
pub const MSR_INTERCEPT_READ: u64 = 1 << 0;
pub const MSR_INTERCEPT_WRITE: u64 = 1 << 1;
pub const IO_INTERCEPT_IN: u64 = 1 << 0;
pub const IO_INTERCEPT_OUT: u64 = 1 << 1;
pub const IO_INTERCEPT_SIZE_SHIFT: u64 = 2;
pub const IO_INTERCEPT_SIZE_MASK: u64 = 0x7 << IO_INTERCEPT_SIZE_SHIFT;
pub const IO_INTERCEPT_SIZE_1: u64 = 1;
pub const IO_INTERCEPT_SIZE_2: u64 = 2;
pub const IO_INTERCEPT_SIZE_4: u64 = 4;

// ── R0.5 `SYS_VCPU_RUN` exit encoding (Phase 14.3/A3) ────────────────
// On success `RAX=0` and the VmExit is delivered in RDX/R8/R9:
//   RDX = kind, R8 = payload0, R9 = payload1.
pub const VCPU_RUN_EXIT_HALT: u64 = 1;
pub const VCPU_RUN_EXIT_PAUSE: u64 = 2;
pub const VCPU_RUN_EXIT_IO: u64 = 3;
pub const VCPU_RUN_EXIT_MSR: u64 = 4;
pub const VCPU_RUN_EXIT_CPUID: u64 = 5;
pub const VCPU_RUN_EXIT_EXCEPTION: u64 = 6;
pub const VCPU_RUN_EXIT_EPT_VIOLATION: u64 = 7;
pub const VCPU_RUN_EXIT_NPF: u64 = 8;
pub const VCPU_RUN_EXIT_SHUTDOWN: u64 = 9;
pub const VCPU_RUN_EXIT_INVALID_INSTRUCTION: u64 = 10;
pub const VCPU_RUN_EXIT_EXTERNAL_INTERRUPT: u64 = 11;
pub const VCPU_RUN_EXIT_TIMER: u64 = 12;
pub const VCPU_RUN_EXIT_NESTED_PAGING_FAILURE: u64 = 13;
pub const VCPU_RUN_EXIT_DEBUG: u64 = 14;
pub const VCPU_RUN_EXIT_UNKNOWN: u64 = 15;

// ── Fault Reply Actions ────────────────────────────────────────────

/// Transition a faulted thread back to `Inactive` (for explicit reconfigure/start).
pub const FAULT_REPLY_RESTART: u64 = 0;

/// Transition a faulted thread directly to `Ready` (retry current context).
pub const FAULT_REPLY_RESUME: u64 = 1;

/// Rebuild user context at a supplied entry point and transition to `Ready`.
/// Kernel side expects the new entry in `RDX`.
pub const FAULT_REPLY_RESTART_AT: u64 = 2;

/// Rebuild user context from fault snapshot with a patch mask.
/// Kernel side expects:
/// - `RDX`: patch mask (`FAULT_PATCH_*`)
/// - `R10`: patched RIP when `FAULT_PATCH_RIP` is set
/// - `R8`: patched RSP when `FAULT_PATCH_RSP` is set
/// - `R9`: patched RFLAGS when `FAULT_PATCH_RFLAGS` is set
/// - `R12`: patched RAX when `FAULT_PATCH_RAX` is set
pub const FAULT_REPLY_PATCH_CONTEXT: u64 = 3;

pub const FAULT_PATCH_RIP: u64 = 1 << 0;
pub const FAULT_PATCH_RSP: u64 = 1 << 1;
pub const FAULT_PATCH_RFLAGS: u64 = 1 << 2;
pub const FAULT_PATCH_RAX: u64 = 1 << 3;

/// Structured fault snapshot payload used by `SYS_TCB_FAULT_GET_SNAPSHOT`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct FaultSnapshotAbi {
    pub vector: u64,
    pub fault_addr: u64,
    pub error_code: u64,
    pub rax: u64,
    pub rip: u64,
    pub rsp: u64,
    pub rflags: u64,
}

// ── Capability Object Types ────────────────────────────────────────

pub const CAP_TYPE_NULL: u64 = 0;
pub const CAP_TYPE_UNTYPED: u64 = 1;
pub const CAP_TYPE_TCB: u64 = 2;
pub const CAP_TYPE_CNODE: u64 = 3;
pub const CAP_TYPE_ENDPOINT: u64 = 4;
pub const CAP_TYPE_NOTIFICATION: u64 = 5;
pub const CAP_TYPE_VSPACE: u64 = 6;
pub const CAP_TYPE_FRAME: u64 = 7;
pub const CAP_TYPE_IOPORT: u64 = 8;
pub const CAP_TYPE_INTERRUPT: u64 = 9;
pub const CAP_TYPE_POLICY: u64 = 10;
pub const CAP_TYPE_IOMEM: u64 = 11;
pub const CAP_TYPE_SHARED_FRAME: u64 = 12;
pub const CAP_TYPE_VIRTIO_DEVICE: u64 = 13;
/// R0.5 (Phase 14): Vm-family object types. Their legal rights set is
/// `CAP_RIGHT_READ|WRITE|GRANT|REVOKE` — EXECUTE is never legal
/// (`shared/src/r05_vm_policy.rs`).
pub const CAP_TYPE_VM: u64 = 14;
pub const CAP_TYPE_VCPU: u64 = 15;
pub const CAP_TYPE_GUEST_MEMORY: u64 = 16;

// ── Capability Rights Bits ─────────────────────────────────────────

pub const CAP_RIGHT_READ: u32 = 1 << 0;
pub const CAP_RIGHT_WRITE: u32 = 1 << 1;
pub const CAP_RIGHT_EXECUTE: u32 = 1 << 2;
pub const CAP_RIGHT_GRANT: u32 = 1 << 3;
pub const CAP_RIGHT_REVOKE: u32 = 1 << 4;
pub const CAP_RIGHT_ALL: u32 = 0x1F;

// ── Frame Map Flags ────────────────────────────────────────────────

pub const FRAME_MAP_WRITE: u64 = 1 << 0;
pub const FRAME_MAP_EXEC: u64 = 1 << 1;
pub const FRAME_MAP_WC: u64 = 1 << 2;

// ── Retype Object Size Bits ────────────────────────────────────────

pub const ENDPOINT_SIZE_BITS: u8 = 6; // 64 bytes
pub const NOTIFICATION_SIZE_BITS: u8 = 6; // 64 bytes
pub const TCB_SIZE_BITS: u8 = 11; // 2 KiB
pub const FRAME_4K_SIZE_BITS: u8 = 12; // 4 KiB

// ── IPC Constants ──────────────────────────────────────────────────

/// Maximum data words per IPC message.
pub const IPC_MAX_DATA_WORDS: usize = 8;

/// Maximum capabilities transferred per IPC message.
pub const IPC_MAX_EXTRA_CAPS: usize = 3;

// ── Registry IPC Protocol ──────────────────────────────────────────

pub const REGISTRY_CMD_REGISTER: u64 = 0x1000;
pub const REGISTRY_CMD_LOOKUP: u64 = 0x1001;
/// Lane-07 lifecycle: remove a name binding. Authorized senders only —
/// the registering thread (`sender_tid` equals the recorded owner) or a
/// supervisor presenting `REGISTRY_SUPERVISOR_BADGE`.
pub const REGISTRY_CMD_DEREGISTER: u64 = 0x1002;

/// Lane-07 lifecycle: badge carried by a supervisor-minted registry
/// endpoint cap. Only the party holding the original registry endpoint
/// cap (init) can mint a badged derivative — agents receive WRITE-only
/// mints and hold no CNode authority, so the badge is unforgeable inside
/// the delegation model. `u64::from_le_bytes(*b"SUPERVIS")`.
pub const REGISTRY_SUPERVISOR_BADGE: u64 = u64::from_le_bytes(*b"SUPERVIS");

/// Lane-07 lifecycle: reply status returned when a DEREGISTER (or a
/// REGISTER over an existing name) arrives from a sender that is neither
/// the recorded owner tid nor the supervisor badge. Distinct from
/// NOT_FOUND (name absent) — the binding stays intact.
pub const REGISTRY_STATUS_DENIED: u64 = 5;

pub const REGISTRY_MAX_NAME_BYTES: usize = 32;
pub const REGISTRY_MAX_NAME_WORDS: usize = 4;

// ── CSpace Bootstrap Slot Conventions ──────────────────────────────

/// Slot 0: self-capability (CNode pointing to root CNode itself).
pub const CSPACE_SELF_SLOT: u64 = 0;

/// Slot 1: bootstrap untyped memory (64 KiB).
pub const CSPACE_BOOTSTRAP_UNTYPED_SLOT: u64 = 1;
pub const CSPACE_IOPORT_SLOT: u64 = 2;
pub const CSPACE_INTERRUPT_SLOT: u64 = 3;
pub const CSPACE_POLICY_SLOT: u64 = 30;

// ── Telemetry & Scheduling Policies ────────────────────────────────

use core::sync::atomic::AtomicU64;

/// Shared telemetry page layout
#[repr(C)]
pub struct TelemetryData {
    pub context_switches: AtomicU64,
    pub syscall_count: AtomicU64,
    pub page_faults: AtomicU64,
    /// Scheduler ticks summed across ALL cores (one bump per timer IRQ
    /// per core). A raw activity counter — not a wall clock; under -smp 4
    /// it advances ~4x faster than `uptime_ticks`.
    pub cpu_ticks: AtomicU64,
    pub context_switches_cores: [AtomicU64; 4],
    /// Lane-01 shell `uptime`: BSP-only (cpu0) scheduler ticks at the
    /// PIT rate (~100 Hz, TIMER_HZ in kernel/arch/x86_64/timer.rs), so
    /// `uptime_ticks / 100` approximates wall seconds since scheduler
    /// start. cpu0-only so the count does not scale with -smp.
    pub uptime_ticks: AtomicU64,
    /// Lane-04 guest console: nonzero while a `SYS_GUEST_RUN` session
    /// owns the physical COM1 RX stream — the polled COM1 input driver
    /// stands down (does not drain 0x3f8) for the session so host
    /// keystrokes route to the guest's emulated COM2, not the shell's
    /// command queue. Written by the kernel only.
    pub guest_console_active: AtomicU64,

    // ── LANE-09 r4: PMM buddy snapshot for the shell `mem` verb ──────
    //
    // Republished by `BuddyAllocator` on every successful allocate/free
    // (and once at PMM init) — a read over these fields is a consistent
    // post-op snapshot, never a torn mid-op view: the publisher runs
    // under the same PMM lock hold that mutates the lists. Append-only
    // layout: `mem` reads a fixed-offset window, so new fields must go
    // at the end and the page stays one 4 KiB frame.
    /// Total 4 KiB frames the buddy allocator manages.
    pub pmm_total_frames: AtomicU64,
    /// Currently free 4 KiB frames (sum of `pmm_free_frames_by_order`).
    pub pmm_free_frames: AtomicU64,
    /// Free frames held at each buddy order, `index == order` (orders
    /// 0..=10). Per-order data is the fragmentation picture a bare
    /// `free` count hides: an order-k allocation needs a free block of
    /// order >= k, so `o0=50000, o10=0` still cannot serve a 4 MiB ask.
    pub pmm_free_frames_by_order: [AtomicU64; 11],
    /// Highest order with at least one free block (`largest_free_order`),
    /// or `u64::MAX` when the pool is fully drained.
    pub pmm_largest_free_order: AtomicU64,

    // ── LANE-09 r10: per-thread scheduler rows for the shell `top` verb ──
    //
    // One row per `THREADS[]` slot index, bounded by the single-page
    // budget — slots >= SCHED_TELEMETRY_ROWS carry counters on the TCB
    // but are NOT mirrored (documented bound, not a silent drop: `top`
    // prints the row bound in its header). Published field-wise by the
    // kernel at O(1) scheduler events only — queue link/unlink,
    // dispatch, park — NEVER by tick scan. Rows are torn-readable by
    // design (per-field atomicity, same convention as the PMM block);
    // `tid` is the occupancy sentinel: 0 = no live thread publishes
    // this row, and the publisher stores it LAST so a row never reads
    // with a half-written identity.
    pub sched_rows: [SchedTelemetryRow; SCHED_TELEMETRY_ROWS],
}

/// LANE-09 `top`: per-thread scheduler counters mirrored onto the
/// telemetry page. Layout is part of the user-facing ABI — append new
/// fields only at the tail of the row and treat row order/size as
/// fixed (`top` walks `sched_rows[i]` by field name).
#[repr(C)]
pub struct SchedTelemetryRow {
    /// Occupancy sentinel AND ordering release point: 0 = free slot /
    /// placeholder / never-published (reader skips the row). The
    /// publisher writes every other field first and stores `tid` LAST.
    pub tid: AtomicU64,
    /// `ThreadState` discriminant mirrored at the instrumented
    /// transition points (u8 value widened). Best-effort: transitions
    /// without a publish site keep the last mirrored value — the
    /// STARVED predicate keys on `ready_since`, not this field.
    pub state: AtomicU64,
    /// Times this thread became the running `current` on a core
    /// (slowpath `do_switch_inner` AND both IPC fastpaths). A same-
    /// thread re-pick (old == new, no context switch) is not counted.
    pub dispatches: AtomicU64,
    /// Global PIT tick (`timer::ticks()` domain — the same ~100 Hz
    /// counter `uptime_ticks` republishes) of the last dispatch.
    /// `uptime_ticks - last_run_tick` is the last-run age.
    pub last_run_tick: AtomicU64,
    /// PIT tick when this thread was last linked into a core's ready
    /// queue; 0 while not queue-resident. `ready_since != 0` is the
    /// queue-resident invariant — maintained solely at
    /// `push_ready_back_inner` / `remove_from_ready_queues_inner`, so
    /// a linked-but-unpickable entry (deferred save, migration
    /// transit) still counts as waiting. STARVED ⇔
    /// `uptime_ticks - ready_since > SCHED_STARVE_TICKS`.
    pub ready_since: AtomicU64,
    /// Accumulated ticks spent linked in ready queues across all queue
    /// stints (charged at unlink). A re-placement (priority change,
    /// preempt-requeue) ends one stint and starts another, so the sum
    /// is exact even though the CURRENT stint's age resets.
    pub wait_ticks: AtomicU64,
    /// The thread's base scheduling priority — the `ready[pri]` queue
    /// index `pick_next_inner` scans for. Mirrored so `top` can prove a
    /// `prio <idx> <n>` verdict actually reached the queue.
    pub priority: AtomicU64,
    /// TCB debug name (the `SYS_TCB_CREATE` copyin / spawn-time name),
    /// NUL-padded to the TCB field's full 32 bytes; truncation only
    /// possible where the TCB itself truncates (31-byte cap).
    pub name: [u8; SCHED_TELEMETRY_NAME],
}

/// `top` mirror bound: rows for `THREADS[0..SCHED_TELEMETRY_ROWS]`.
/// 44 rows × 88 B = 3872 B — with the existing 216-byte prefix the
/// struct totals 4088 B, under the one-page budget with 8 B spare.
pub const SCHED_TELEMETRY_ROWS: usize = 44;
/// Row name field — sized to the TCB's own `[u8; 32]` name buffer so
/// the publisher copies without truncation math.
pub const SCHED_TELEMETRY_NAME: usize = 32;
/// STARVED window in PIT ticks (~100 Hz ⇒ ~10 ms each): a ready-queue-
/// resident thread whose last enqueue is older than this renders
/// `STARVED` in `top`. 500 ticks ≈ 5 s ≈ 500 missed 10 ms slices —
/// well past any legitimate round-robin wait on this system's thread
/// count, inside the minute-scale starvation the lane-06 RCA proved.
pub const SCHED_STARVE_TICKS: u64 = 500;

/// Dynamic scheduling policy rules sent by the AI daemon
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct PolicyRules {
    pub target_tid: u64,
    pub new_budget: u64,
    pub new_period: u64,
    pub priority_cap: u8,
}

/// ADR-0005 memory-grant ABI: dedicated SystemManager untypeds (one 4 MiB
/// buddy-safe block each) from which the loader pre-provisions child heaps
/// and worker stacks, so children never need the uncapped anon-mapping
/// concession. Children get mapped memory, not caps — they cannot unmap,
/// share, or grow the grant.
/// Six blocks (24 MiB) cover the LLM, vision and VFS heaps (20 MiB),
/// plus the LLM worker stacks, while keeping each allocation buddy-safe.
/// The sixth block lives on root slot 32 — 29/31 are the loader-image
/// pool and 30 is the policy object (apex reserved 29 on its branch;
/// renumbered here to avoid the collision).
pub const AGENT_MEM_UNTYPED_SLOTS: [u64; 6] = [24, 25, 26, 27, 28, 32];

/// ADR-0005 loader-image ABI: dedicated SystemManager untypeds (one 4 MiB
/// buddy-safe block each) from which the loader carves agent ELF `PT_LOAD`
/// pages, agent main-thread stacks, per-agent scratch frames, and the
/// safetensors payload mapping.
///
/// This is a separate pool from [`AGENT_MEM_UNTYPED_SLOTS`] on purpose:
/// heap grants are banked page-by-page into the holding CNodes (the
/// grant model), while image frames stay at their permanent init-CNode
/// window slots — they are never banked — and are mapped with mixed
/// R/X/RW rights. Keeping the domains separate also keeps the ceiling
/// markers diagnosable (`AGENT-IMG CEILING` vs `AGENT-MEM CEILING`).
///
/// Lane-09 (2026-09): these two pools offload the ~928 pages the three
/// default-profile agent images charge onto the bootstrap untyped
/// (registry 272 + llm 339 + vision 301 pages, +12 stack +3 scratch
/// +1 safetensors). Without them the 4 MiB bootstrap region exhausts
/// mid-way through the echo-service rodata copy. Root slots 29 and 31
/// were free (20/21 MMIO+FB, 23 frame pool, 24-28 agent-mem, 30 policy);
/// this assignment is a wire contract — do not renumber.
pub const AGENT_IMAGE_UNTYPED_SLOTS: [u64; 2] = [29, 31];
pub const AGENT_HEAP_BASE: u64 = 0x5000_0000_0000;
pub const LLM_HEAP_SIZE: u64 = 16 * 1024 * 1024;
pub const VISION_HEAP_SIZE: u64 = 2 * 1024 * 1024;
pub const LLM_WORKER_STACK_BASE: u64 = 0x5200_0000_0000;
pub const LLM_WORKER_STACK_STRIDE: u64 = 0x10000;
pub const LLM_WORKER_STACK_SIZE: u64 = 0x4000;

// ── Startup-argument handoff (Lane-03 argv) ────────────────────────

/// `SYS_TCB_CREATE` rdx packing: byte length of the staged argument
/// string sits in the high 16 bits, the child-VSpace page VA in the low
/// 48. The kernel stores the descriptor on the TCB; `SYS_TCB_CONFIGURE`
/// unpacks it into the child's initial `RDI` (page VA) / `RSI` (len).
pub const USER_ARGV_LEN_SHIFT: u64 = 48;
/// Mask isolating the page VA field of a packed argv descriptor.
pub const USER_ARGV_VA_MASK: u64 = (1u64 << USER_ARGV_LEN_SHIFT) - 1;
/// Maximum staged argument bytes: one 4 KiB page, matching the
/// spawn-srv svc-page staging bound (`init::SPAWN_ARGS_MAX`).
pub const USER_ARGV_MAX_LEN: u64 = 4096;

/// `SYS_TCB_CREATE` R10/R8 debug-name bound: byte length of the
/// component-name copyin the kernel reads out of the caller's VSpace
/// into the new TCB's `name` field (the `[u8; 32]` slot). Longer
/// inputs are refused fail-closed — callers clamp before the syscall
/// (init truncates its `SPAWN_NAME_MAX`-sized run names to this
/// bound). The kernel's `Tcb::new` keeps its own 31-byte hygiene
/// margin inside the field, so a full 32-byte name still prints 31.
pub const USER_TCB_NAME_MAX_LEN: u64 = 32;

/// Pack an argv descriptor for `SYS_TCB_CREATE` rdx. Returns `None`
/// for anything the kernel would refuse: a null/non-canonical VA (the
/// caller-side check uses the inclusive user top `USER_CANONICAL_TOP =
/// 0x0000_7FFF_FFFF_FFFF`, so `va < 2^47`), or a length outside
/// `1..=USER_ARGV_MAX_LEN`. `va == 0 && len == 0` is the legacy "no
/// args" form and packs to `0`.
pub fn pack_user_argv(va: u64, len: u64) -> Option<u64> {
    if va == 0 && len == 0 {
        return Some(0);
    }
    if va == 0 || va > USER_ARGV_VA_MASK >> 1 || len == 0 || len > USER_ARGV_MAX_LEN {
        return None;
    }
    Some((len << USER_ARGV_LEN_SHIFT) | va)
}

/// Unpack a `SYS_TCB_CREATE` argv descriptor. `None` when the
/// descriptor is malformed (`va == 0` xor `len == 0`, non-canonical va,
/// or `len > USER_ARGV_MAX_LEN`); `Some((0, 0))` for the no-args form.
pub fn unpack_user_argv(desc: u64) -> Option<(u64, u64)> {
    if desc == 0 {
        return Some((0, 0));
    }
    let va = desc & USER_ARGV_VA_MASK;
    let len = desc >> USER_ARGV_LEN_SHIFT;
    if va == 0 || va > USER_ARGV_VA_MASK >> 1 || len == 0 || len > USER_ARGV_MAX_LEN {
        return None;
    }
    Some((va, len))
}

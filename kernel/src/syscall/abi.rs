//! Kernel syscall ABI — the component ABI dispatch surface.
//!
//! **UNSTABLE (ARCH-DECISION-2 §5):** this ABI is explicitly unstable; no
//! stability promise before Phase 8/9. It is designed for three consumers
//! (VMM, native drivers, native apps). INV-POSIX (§4): POSIX verbs live
//! only in user-space libraries — enforced by the `abi_gates` host tests.
//! Components are spawned by `consume()` at boot, never by a syscall
//! (there is no SYS_SPAWN). The user-space contract twin is
//! `shared/src/syscall_abi.rs` — the drift gate keeps both in sync.

use crate::irqmutex::IrqMutex as Mutex;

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
/// `Tcb::create` — RDI=tcb_cptr RSI=arg0 RDX=argv descriptor → tid/MAX.
/// LANE-09 name copyin: R10=name_ptr R8=name_len — a bounded
/// (<= `USER_TCB_NAME_MAX_LEN` = 32) UTF-8 byte copy out of the
/// CALLER's VSpace into the new TCB's `name` field at create; `0`/`0`
/// is the legacy reserved-zero form every pre-name caller emits and
/// yields the `"tcb-child"` placeholder. The field is observability
/// only ([SCHED]/[FAULT]/watchdog prints) — never a lookup key.
/// Canonical definition: `veridian_shared::syscall_abi`.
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
/// `DmaDomain::bind_notification(domain, notification)` — §4.6 owner
/// notification binding: RDI=domain_cptr (WRITE)
/// RSI=notification_cptr (WRITE — the signal-authority right
/// `SYS_INTERRUPT_BIND` also requires of its notification). Stores
/// the generation-exact `ObjectHandle` of the live notification
/// instance in the domain's fault surface (R-16-D). Allocated from
/// the reserved block under the R0.6 §4.6 design amendment —
/// owner notification was always design-sanctioned; this is its verb.
pub const SYS_DMA_DOMAIN_BIND_NOTIFICATION: u64 = 67;
/// `DmaDomain::invalidate(domain, iova, len)` — §6.6/F-19: explicit
/// domain-scoped IOTLB invalidation. RDI=domain_cptr (WRITE)
/// RSI=iova RDX=len, both page-aligned with len > 0. The domain must
/// hold a materialized IOMMU domain (`iommu_domain`) in `GuestCandidate`
/// state with bound authority; the invalidation issues through the real
/// backend ops (AMD-Vi `INVALIDATE_IOMMU_PAGES` S=0 ranged / S=1 whole
/// domain; VT-d domain-selective IOTLB_IVT with DID + ECAP drain bits)
/// with bounded polls — `HardwareTimeout` on expiry, fail-closed
/// `UnsupportedBackend` when no unit covers. No bookkeeping mutation
/// precedes the hardware proof. Allocated from the reserved block under
/// the `DMA_DETACH_REPOINT_CONTRACT` §5 amendment.
pub const SYS_DMA_DOMAIN_INVALIDATE: u64 = 68;
/// `DmaDevice::quiesce(device_cptr)` — §5: device-side quiesce proof
/// before domain teardown (closes the posted-transaction residual of
/// detach). RDI=device_cptr (WRITE on the `VirtioDevice` cap) and the
/// domain's LIVE attachment record for the device. Issues the
/// device-model stop (virtio transport reset), drains the IOMMU event
/// log for pending faults, THEN clears the armed-queue table — no
/// bookkeeping mutates before the hardware proof. `UnsupportedBackend`
/// on device families with no quiesce primitive and where the event
/// drain cannot be proven.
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
// `SYS_KLOG_READ` takes the first free slot after lane-owned 70/71 —
// merging must never renumber a published syscall.
/// `SYS_KLOG_READ(dst, len, flags)` — drain the kernel log ring (the
/// byte-exact mirror of the COM1 serial stream) into a user buffer.
/// RDI = user dst, RSI = len (clamped to `klog::KLOG_SIZE`),
/// RDX = flags: bit0 `KLOG_READ_F_CLEAR` advances the read cursor to the
/// write head without copying (`dmesg -c`; dst may be null). Returns
/// `(dropped_total << 32) | bytes_moved` — dropped_total is the
/// cumulative count of bytes overwritten before being read, so callers
/// always learn the evidence was truncated. `u64::MAX` on a bad user
/// range. Cap-free and read-only: the bytes already leave the machine
/// on COM1; this only makes them reachable from inside the guest.
pub const SYS_KLOG_READ: u64 = 72;
/// `SYS_KLOG_READ` flag bit0: drain-only, no copyout.
pub const KLOG_READ_F_CLEAR: u64 = 1;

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
/// RSI = len (clamped to `entropy::ENTROPY_POOL_SIZE`), RDX = flags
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

// ── Lane-09 spawn-pool cycle reset ─────────────────────────────────────
/// `SYS_UNTYPED_RESET(cptr)` — RDI = cptr of an Untyped cap in the
/// caller's root CNode (must carry WRITE). RAX = 0 on reset; the
/// untyped's watermark zeroes so the pool's whole range is carvable
/// again. Gated on object-level emptiness: `SYS_ERR_UNTYPED_BUSY`
/// while any registry object still carries the untyped's
/// `ParentRef::Untyped` stamp (a live generation or a retained
/// residual keeps the pool draining — retry at a later reap edge).
/// `u64::MAX` on bad cptr / wrong type / missing WRITE / dead cap.
/// Unlike `SYS_CNODE_REVOKE` the cap itself is preserved — authority
/// stays installed, only the bump pointer returns to base. Carve and
/// reset serialize under the same `CAP_SPACE` hold, so a mid-flight
/// spawn either already owns a live child (busy) or has carved
/// nothing (the reset stands). First free number after
/// `SYS_KLOG_READ` — merging must never renumber a published syscall.
/// Canonical definition: `veridian_shared::syscall_abi`.
pub const SYS_UNTYPED_RESET: u64 = 75;
// ── Lane-08 ring-3 virtio-net claimer surface ──
// `SYS_VIRTIO_READ_CFG` takes the next free slot after `SYS_GET_RANDOM` —
// merging must never renumber a published syscall.
/// `SYS_VIRTIO_READ_CFG(cap_cptr, offset, len)` — read `len` bytes
/// (`1 | 2 | 4 | 8`) at `offset` inside the bound device's `device_cfg`
/// capability window — the device-owned config facts a `VirtioDevice`
/// cap holder is entitled to observe (the virtio-net claimer's MAC).
/// Fail-closed on a missing `device_cfg` cap, a wild width, or an
/// `(offset + len)` outside the cap `length` / the granted BAR. Read-
/// only — no device state is written or latched.
pub const SYS_VIRTIO_READ_CFG: u64 = 76;

// ── Lane-04 host-console guest bridge (Phase L04-console) ─────────────
/// `SYS_GUEST_RUN(op)` — RDI selects the operation:
///   `GUEST_RUN_OP_ATTACH` (0) — attach the caller to the Linux lane-04
///     guest console session. A session parked by a previous `~.`
///     detach RESUMES — the frozen vCPU (session-owned VMCB + exit
///     frame), guest RAM, NPT, and the COM2 transport ring all survive
///     the detach window, so the shell session continues where it was
///     left. Without a park (or on the VMX backend, which never parks)
///     a fresh guest boots. The kernel claims the
///     physical COM1 wire for the run (the guest-console telemetry flag
///     tells init's input driver to stand down) and the arch backend
///     drains host keystrokes through the `~.` escape parser into the
///     guest's emulated COM2 transport ring, mirroring COM2 TX back onto
///     COM1 verbatim so a real `busybox sh -i` prompt echoes. Returns a
///     `Lane04GuestRunReport` bit-pack (below) on session end — detach
///     via `~.`, guest payload poweroff, quiet-limit, or absolute cap —
///     or a `SYS_ERR_GUEST_*` typed error when the backend refuses to
///     arm (unsupported, already active, or the run is not permitted
///     from this context). Only ONE concurrent session.
///   `GUEST_RUN_OP_KILL` (1) — bounded lifecycle for the parked
///     session: the §9.5 ASID-scoped teardown flush runs on the
///     recorded run-CPU history through the `vm_doorbell` coordinator,
///     then the guest's RAM/VMCB/pages are freed. A flush failure
///     QUARANTINES the session (retained, never freed — the fail-closed
///     rule for a still-translated root). Returns a `GUEST_KILL_*`
///     code, not a session report. Any-CPU safe.
///   `GUEST_RUN_OP_FRESH` (2) — attach with the park already retired:
///     `guest new` semantics — a parked session is torn down first
///     (same doorbell path as KILL), then a fresh guest boots.
///   `GUEST_RUN_OP_EXEC` (3) — scripted exec (`guest exec <cmd>`):
///     RSI = user VA of the command line, RDX = its byte length
///     (<= `GUEST_EXEC_CMD_MAX`, no CR/LF). Resumes the parked session —
///     or boots a fresh one — then types `<cmd>` + the
///     `echo __VGX_$?__` marker line into the guest's emulated COM2
///     (the same ttyS1 an attached operator types on). Guest TX still
///     mirrors verbatim onto the operator's COM1, so the echo + the
///     command's real output are seen live on the wire — nothing is
///     fabricated or buffered for replay. The run ends when the guest
///     prints `__VGX_<status>__` (end reason `GUEST_RUN_END_EXEC`,
///     status packed per the layout below) and the session parks —
///     exactly like a `~.` detach — so `guest`/`guest exec` keep
///     working against the same shell. SVM backend only; a marker
///     never seen (e.g. a stdin-swallowing command such as
///     `guest exec cat`) ends on the session's normal quiet/cap bounds
///     with the honest non-EXEC end reason.
/// Only ONE concurrent session; the run is bound to the lane-04 payload
/// contract (a feature-gated smoke payload, not a general VM verb —
/// generic `Vm`/`Vcpu` cap flows are the R0.5 ABI).
pub const SYS_GUEST_RUN: u64 = 77;

/// `SYS_GUEST_RUN` RDI op selectors.
pub const GUEST_RUN_OP_ATTACH: u64 = 0;
pub const GUEST_RUN_OP_KILL: u64 = 1;
pub const GUEST_RUN_OP_FRESH: u64 = 2;
pub const GUEST_RUN_OP_EXEC: u64 = 3;
/// Longest command line `GUEST_RUN_OP_EXEC` accepts (the injected
/// script — `<cmd>` + newline + marker echo — must fit the COM2
/// transport ring's headroom under one push budget). Mirror of
/// `uart16550_com2::GUEST_EXEC_CMD_MAX`.
pub const GUEST_EXEC_CMD_MAX: u64 = 240;

/// `GUEST_RUN_OP_KILL` return codes (not a session report — the verb
/// decodes these contextually).
///   0 — no session was parked (nothing to tear down).
///   1 — the parked session's ASID was flushed and its resources freed.
///   2 — the teardown flush failed: the session is QUARANTINED —
///       retained, never freed, and no longer resumable.
pub const GUEST_KILL_NONE: u64 = 0;
pub const GUEST_KILL_TORN_DOWN: u64 = 1;
pub const GUEST_KILL_QUARANTINED: u64 = 2;

/// `Lane04GuestRunReport` bit-pack returned by `SYS_GUEST_RUN` on a
/// session that armed at all. Layout (all little, u64):
///   bits  [0:3]  — end reason: 0 = `~.` host detach, 1 = guest
///                  poweroff/payload exit, 2 = quiet-limit reached,
///                  3 = absolute session cap, 4 = backend faulted out.
///   bit   [4]    — session ended via `~.` host detach.
///   bit   [5]    — this attach RESUMED a parked session (no fresh boot).
///   bit   [6]    — the guest PARKED at run end — still resident; the
///                  next ATTACH resumes it. SVM only: on the VMX
///                  backend `~.` always tears the guest down, so a
///                  VMX detach reports bit 4 with bit 6 clear —
///                  "detached, guest stopped" — never promising a
///                  resume the backend cannot honour.
///   bits  [8:31] — COM2 TX bytes mirrored to host (guest→host).
///                  When `end_reason == GUEST_RUN_END_EXEC` the field is
///                  repurposed: bits [8:15] carry the guest command's
///                  exit status (`$?` decoded from the
///                  `__VGX_<status>__` marker, saturated at 255) and
///                  bits [16:31] carry TX bytes saturated at 0xFFFF.
///   bits [32:55] — COM2 RX bytes the guest consumed (host→guest).
/// The counters are the same `Com2Uart` tallies the scripted session's
/// `com2(tx= rx= drop=)` report prints; `drop` is not packed (the
/// serial report line already prints it).
pub const GUEST_RUN_END_DETACH: u64 = 0;
pub const GUEST_RUN_END_POWEROFF: u64 = 1;
pub const GUEST_RUN_END_QUIET: u64 = 2;
pub const GUEST_RUN_END_CAP: u64 = 3;
pub const GUEST_RUN_END_FAULT: u64 = 4;
/// `GUEST_RUN_OP_EXEC` completed: the guest echoed back the
/// `__VGX_<status>__` marker — bits [8:15] carry `$?` and the session
/// parks (same resume contract as a `~.` detach).
pub const GUEST_RUN_END_EXEC: u64 = 5;

/// `SYS_ERR_GUEST_*` — Lane-04 console run refused/failed. Allocated
/// fresh at `MAX-20..` — above every shipped block so no merge renum
/// collides with a live caller.
/// `SYS_ERR_GUEST_UNSUPPORTED`: no lane-04 backend is compiled in or
/// the CPU virtualization probe fails — the `guest` verb exists but
/// has no run to hand control to.
pub const SYS_ERR_GUEST_UNSUPPORTED: u64 = u64::MAX - 20;
/// `SYS_ERR_GUEST_ACTIVE`: a guest console session is already armed —
/// the bridge is single-client (one physical COM1 wire) so a second
/// `SYS_GUEST_RUN` fails fast instead of stealing the wire.
pub const SYS_ERR_GUEST_ACTIVE: u64 = u64::MAX - 21;
/// `SYS_ERR_GUEST_PAYLOAD`: the lane-04 Linux payload is not built in
/// this image (no `lane04-linux` feature / no embedded payload) — the
/// run cannot start because there is nothing to boot.
pub const SYS_ERR_GUEST_PAYLOAD: u64 = u64::MAX - 22;
/// `SYS_ERR_GUEST_RETRY`: the VMCB host state is a per-CPU object owned
/// by CPU0, and the caller arrived on another core — the kernel armed a
/// self-migration to CPU0; this value tells the caller to `SYS_YIELD`
/// once and retry the verb (bounded-retry contract on the init side).
pub const SYS_ERR_GUEST_RETRY: u64 = u64::MAX - 23;
/// `SYS_ERR_GUEST_OP`: the RDI op selector is not one of
/// `GUEST_RUN_OP_ATTACH`/`_KILL`/`_FRESH`/`_EXEC` — refused without
/// touching any parked or armed state.
pub const SYS_ERR_GUEST_OP: u64 = u64::MAX - 24;
/// `SYS_ERR_GUEST_ARG`: `GUEST_RUN_OP_EXEC`'s command line is not a
/// valid typed line — RSI unmapped or not user-range, RDX zero or over
/// `GUEST_EXEC_CMD_MAX`, or the line contains CR/LF (a newline would
/// split the injection and detach the marker's `$?` from the
/// command's real status). Refused before the arming gate — nothing
/// ran, nothing parked differently.
pub const SYS_ERR_GUEST_ARG: u64 = u64::MAX - 25;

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

// ── C1/C3 (PLAN-PHASE7 7.4): typed IPC errors ──────────────────────────
//
// Distinct from u64::MAX (generic error) so callers can distinguish the
// failure class. R15 carries the caller-supplied IPC timeout in
// MICROSECONDS on the blocking IPC syscalls (SEND / RECV / CALL /
// REPLY_RECV); 0 (the pre-C1 default) blocks forever. The deadline lives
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
/// `SYS_UNTYPED_RESET` busy verdict: a live registry object still
/// carries the untyped's parent stamp — the pool keeps draining until
/// the last reap lands. Transient; the caller retries at a later reap
/// edge, never waits inside the syscall.
pub const SYS_ERR_UNTYPED_BUSY: u64 = u64::MAX - 12;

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

pub(crate) const FRAME_MAP_WRITE: u64 = 1 << 0;
pub(crate) const FRAME_MAP_EXEC: u64 = 1 << 1;
pub(crate) const FRAME_MAP_WC: u64 = 1 << 2;
pub(crate) const FRAME_MAP_KNOWN_BITS: u64 = FRAME_MAP_WRITE | FRAME_MAP_EXEC | FRAME_MAP_WC;
/// Lane-12: the flag vocabulary SYS_VSPACE_MAP_ANON can honor. WRITE and
/// EXEC are applied (W^X enforced by the arm); FRAME_MAP_WC is excluded --
/// it is an MMIO cache attribute programmed via PAT on the frame-map
/// path only, so accepting it here would silently drop the request.
/// Referenced only under cfg(feature = "vspace-map-anon").
#[allow(dead_code)]
pub(crate) const MAP_ANON_KNOWN_BITS: u64 = FRAME_MAP_WRITE | FRAME_MAP_EXEC;
/// Lane-09 r7 (quota seam): the dev arm's per-VSpace mapped-page
/// budget — the map-site half of init's `frameut::ROW_QUOTA_PAGES`
/// (256 pages = the 4 MiB spawn pool's fair share across DYN_SPAWN_MAX
/// = 4 rows). The arm refuses a request that would push the caller's
/// present user-leaf count past this bound — spawn-installed pages AND
/// earlier anon growth both count (the leaf walk derives the figure
/// from the page tables themselves; no shadow ledger can drift).
///
/// A DEV BOUND, not the production design: the ratified shape carries
/// the budget on a per-VSpace grant object (the pending untyped-debit
/// design — see docs/lane09-map-anon-quota-seam.md). Kept equal to the
/// init-side constant; the r01a-host suite pins the pair.
/// Referenced only under cfg(feature = "vspace-map-anon").
#[allow(dead_code)]
pub(crate) const MAP_ANON_VSPACE_BUDGET: u64 = 256;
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
/// Highest canonical user virtual address (47-bit user-half top). The
/// single definition lives in `mm::user_range`; this alias keeps the
/// syscall-side name so every bound check shares one constant.
pub(crate) const USER_CANONICAL_TOP: u64 = crate::mm::user_range::USER_CANONICAL_TOP;
pub(crate) const FRAME_OBJECT_SIZE_BITS_4K: u8 = 12;

/// REV-01: the binding retains the full Notification `Capability`, not a
/// bare object id — the IRQ path revalidates object generation + edge
/// under the use-side `CAP_SPACE` hold, so a recycled slot or a revoked
/// binding cap can never be signalled.
///
/// Lane-08 IRQ stage-1: `delivery` records HOW the irq value reaches the
/// CPU. `IoApic` (the only kind before stage-1) is a redirection-table
/// line — dispatch masks it, `SYS_IRQ_ACK` unmasks it, dead-binding
/// sweeps re-mask it. `Msix` is a message-signalled delivery whose
/// device writes straight to the LAPIC: there is no RTE to mask, so all
/// three ioapic touch-points skip it. The irq field is then purely a
/// bookkeeping key — `interrupt_dispatch` still recovers it as
/// `vector - IRQ_BASE`, which is exactly how the MSI-X table was
/// programmed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IrqDelivery {
    /// IOAPIC redirection-table line: dispatch masks, ack unmasks,
    /// sweep re-masks.
    IoApic,
    /// Message-signalled (MSI-X) delivery: no RTE exists; the token was
    /// claimed by [`claim_msix_token`] before the driver could bind it.
    Msix,
}

#[derive(Clone)]
pub struct BoundInterrupt {
    pub irq: u8,
    pub notification: crate::cap::capability::Capability,
    pub badge: u64,
    pub delivery: IrqDelivery,
}

pub static BOUND_INTERRUPTS: Mutex<[Option<BoundInterrupt>; 16]> =
    Mutex::new([const { None }; 16]);

/// Lane-08 IRQ stage-1: IRQ tokens whose delivery is message-signalled
/// (MSI-X) rather than an IOAPIC line. Claimed by the virtio boot path
/// the moment the device's table entry is armed, BEFORE the ring-3
/// driver's `SYS_INTERRUPT_BIND` can reach the token — so the bind arm
/// records an `IrqDelivery::Msix` binding instead of programming a stray
/// masked RTE for a GSI that will never fire. Only tokens inside the
/// hardware-dispatch arm (`vector - IRQ_BASE ∈ 1..=15`) are claimable:
/// `claim_msix_token` refuses anything else, which also bounds the
/// registry against token-vs-GSI collisions outside the dispatch arm.
///
/// Boot-phase contract: claims run during `run_boot_test` before STI and
/// before userspace, so the "claimed before bind" ordering holds by
/// construction. The claim also refuses a token already present in
/// `BOUND_INTERRUPTS`, keeping a late/double claim from silently
/// reinterpreting a live IOAPIC binding.
static MSIX_IRQ_TOKENS: Mutex<[Option<u8>; 8]> = Mutex::new([const { None }; 8]);

/// Reserve `token` as a message-signalled IRQ bookkeeping key.
/// Returns false if the token is out of the dispatchable range
/// (`vector - 32 ∈ 1..=15` ⇒ token ∈ 1..=15), already claimed, already
/// bound, or the registry is full.
pub fn claim_msix_token(token: u8) -> bool {
    if token == 0 || token > 15 {
        return false;
    }
    {
        let registry = BOUND_INTERRUPTS.lock();
        if registry
            .iter()
            .flatten()
            .any(|bound| bound.irq == token)
        {
            return false;
        }
    }
    let mut tokens = MSIX_IRQ_TOKENS.lock();
    if tokens.iter().flatten().any(|t| *t == token) {
        return false;
    }
    for slot in tokens.iter_mut() {
        if slot.is_none() {
            *slot = Some(token);
            return true;
        }
    }
    false
}

/// Whether `irq` is a claimed message-signalled token (dispatch, bind,
/// ack, and dead-binding sweeps all consult this before touching the
/// IOAPIC).
pub fn irq_is_msix(irq: u8) -> bool {
    MSIX_IRQ_TOKENS
        .lock()
        .iter()
        .flatten()
        .any(|t| *t == irq)
}

/// Test reset for the host suite: clear claimed tokens. The production
/// path claims at most once at boot, so no kernel code clears this.
#[cfg(test)]
pub fn reset_msix_tokens() {
    *MSIX_IRQ_TOKENS.lock() = [const { None }; 8];
}

/// Lane-08 IRQ stage-2 (virtio-net): per-token count of message-signalled
/// deliveries that reached the shared IRQ wake path. A claimed token with
/// NO `BOUND_INTERRUPTS` entry — the kernel-side net bring-up has no
/// ring-3 consumer to signal — still lands in `trigger_hardware_interrupt`
/// on every LAPIC delivery; the counter is the honest observable half of
/// the wake path for it: the device wrote the vector to the LAPIC and the
/// CPU vectored through the IDT. Bound tokens (blk's) count too — the
/// dispatch metric is uniform across delivery consumers.
///
/// Index discipline mirrors the claim registry: only dispatch-arm tokens
/// (`vector - IRQ_BASE ∈ 1..=15`) are counted; anything else is a no-op
/// write target that can never alias a real binding key.
static MSIX_DISPATCH_HITS: [core::sync::atomic::AtomicU32; 16] =
    [const { core::sync::atomic::AtomicU32::new(0) }; 16];

/// Record one hardware dispatch of a claimed token. IRQ context —
/// lock-free atomic, called from `trigger_hardware_interrupt` under the
/// `irq_is_msix` gate (and only there, so a delivery without a claim
/// never reaches the counter).
pub fn note_msix_dispatch(irq: u8) {
    if irq == 0 || irq > 15 {
        return;
    }
    MSIX_DISPATCH_HITS[usize::from(irq)].fetch_add(1, core::sync::atomic::Ordering::Relaxed);
}

/// Deliveries observed for a claimed token so far (0 for out-of-arm
/// indices — same bound as [`note_msix_dispatch`]).
pub fn msix_dispatch_count(irq: u8) -> u32 {
    if irq == 0 || irq > 15 {
        return 0;
    }
    MSIX_DISPATCH_HITS[usize::from(irq)].load(core::sync::atomic::Ordering::Relaxed)
}

/// Test reset for the host suite: zero every counter. Production never
/// clears — the counts are boot-cumulative evidence.
#[cfg(test)]
pub fn reset_msix_dispatch() {
    for c in MSIX_DISPATCH_HITS.iter() {
        c.store(0, core::sync::atomic::Ordering::Relaxed);
    }
}

/// L13-2: drop an IRQ binding whose notification cap is dead — owner-
/// death reclamation for the BOUND_INTERRUPTS table, which otherwise
/// leaks the slot AND leaves the IOAPIC redirection line configured
/// (masked only at bind; an abandoned line keeps firing into a
/// revalidation that can never succeed — a per-IRQ interrupt storm of
/// wasted work).
///
/// `cap_still_live` is generation-exact and terminal: a false verdict
/// can never revert (slot recycle bumps the generation), so a dead
/// binding is permanently dead. Removal is identity-checked — irq AND
/// the exact `(id, generation)` notification handle — so a recycled
/// binding at the same IRQ is never pruned, and `ioapic::mask` stops
/// the line before the slot clears.
///
/// Lock order: BOUND_INTERRUPTS → CAP_SPACE. Legal because nothing takes
/// CAP_SPACE → BOUND_INTERRUPTS (the bind syscall resolves both caps
/// before locking the table; the IRQ trigger drops the table before its
/// CAP_SPACE hold). Callers: `trigger_hardware_interrupt`'s dead-resolve
/// prune and `sweep_dead_irq_bindings`; runs under no other lock.
pub(crate) fn unbind_irq_if_dead(irq: u8, notification: &crate::cap::capability::Capability) -> bool {
    if crate::cap::space::cap_still_live(notification) {
        return false;
    }
    let mut registry = BOUND_INTERRUPTS.lock();
    for slot in registry.iter_mut() {
        let Some(bound) = slot else { continue };
        if bound.irq == irq && bound.notification.object_handle() == notification.object_handle() {
            // Msix bindings own no redirection entry — masking here would
            // poke a GSI the device never used (lane-08 IRQ stage-1).
            if bound.delivery == IrqDelivery::IoApic {
                crate::arch::x86_64::ioapic::mask(irq);
            }
            *slot = None;
            return true;
        }
    }
    false
}

/// L13-2: bounded owner-death sweep of BOUND_INTERRUPTS — same shape as
/// `sweep_dead_owner_vspaces` (verdict under the table lock is terminal,
/// so scan + prune fuse into one pass). Run at the reclaim drain points
/// (`drain_pending_reclaim`, `destroy_cspace{,_handle}` tails) with no
/// locks held. Returns the number of bindings dropped this pass.
pub fn sweep_dead_irq_bindings() -> usize {
    let mut freed = 0usize;
    let mut registry = BOUND_INTERRUPTS.lock();
    for slot in registry.iter_mut() {
        let Some(bound) = slot else { continue };
        if crate::cap::space::cap_still_live(&bound.notification) {
            continue;
        }
        let irq = bound.irq;
        // Msix bindings own no redirection entry — skip the mask write
        // (lane-08 IRQ stage-1; IOAPIC lines keep mask-before-drop).
        if bound.delivery == IrqDelivery::IoApic {
            crate::arch::x86_64::ioapic::mask(irq);
        }
        *slot = None;
        freed += 1;
    }
    freed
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

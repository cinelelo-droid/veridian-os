//! # Slot layout — the canonical CPtr slot contracts
//!
//! Single source of truth for the two slot layouts that cross a crate
//! boundary. Values are FROZEN: every constant here is a wire-level
//! contract between the kernel bootstrap, `init`, the loader, and the
//! userland agents. Changing a value is an ABI change and requires a
//! policy note in this file (pre-R0.12 discipline), never a silent edit
//! in a consumer.
//!
//! Families:
//! - **Bootstrap root layout** (`BOOTSTRAP_ROOT_*`): the slots the kernel
//!   fills in the `init` root CNode during `create_root_cspace`
//!   (ADR-0005 least-privilege bootstrap). Consumers: the kernel
//!   (`kernel/src/cap/space.rs`) and `init` (`init/src/runtime.rs`).
//! - **Child CSpace layout** (`CHILD_CSPACE_*`): the slots the loader
//!   pre-provisions in every spawned agent's own CSpace, and the agent
//!   runtime (libveridian) consumes. Re-exported by `libveridian::types`
//!   so existing import paths keep working.
//!
//! The agent memory-grant untyped slots live in
//! [`crate::syscall_abi::AGENT_MEM_UNTYPED_SLOTS`] (same contract status).
//!
//! Policy note (lane-09, 2026-09): the loader-image untyped slots 29 and 31
//! also live in `crate::syscall_abi` (`AGENT_IMAGE_UNTYPED_SLOTS`). They sit
//! in the kernel-reserved bootstrap region alongside the agent-mem pool —
//! init's own CPTR allocations must not claim them.
//!
//! Policy note (lane-08, virtio IRQ stage-1, 2026-11): child slots 6 and 7
//! are ADDED for the virtio-blk driver's IRQ delivery pair — previously
//! unallocated child slots, so no existing consumer changes. Slot 6 holds
//! the Notification the kernel signals when the device's MSI-X vector
//! arrives; slot 7 holds a narrowed Interrupt capability covering exactly
//! [`VIRTIO_BLK_IRQ_TOKEN`]. The token is a bookkeeping key in
//! `BOUND_INTERRUPTS`, not a GSI: MSI-X delivery bypasses the IOAPIC, so
//! the kernel claims the token before the driver's `SYS_INTERRUPT_BIND`
//! reaches it (`kernel/src/syscall/abi.rs`). Vector = 32 + token = 43,
//! inside the IDT hardware-dispatch arm (vectors 32..=47).

#![allow(dead_code)]

/// Root CNode self-capability slot.
pub const BOOTSTRAP_ROOT_SELF_SLOT: u64 = 0;
/// Bootstrap Untyped: the single authority source for `init` retype.
pub const BOOTSTRAP_ROOT_UNTYPED_SLOT: u64 = 1;
/// Global IoPort capability (0..65535).
pub const BOOTSTRAP_ROOT_IOPORT_SLOT: u64 = 2;
/// Global Interrupt capability (IRQs 0..255).
pub const BOOTSTRAP_ROOT_INTERRUPT_SLOT: u64 = 3;
/// Reserved/MMIO physical region exposed as a 4 KiB Untyped.
pub const BOOTSTRAP_ROOT_MMIO_RESERVED_SLOT: u64 = 20;
/// Dedicated RAM Untyped for frame-heavy validation paths.
pub const BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT: u64 = 23;
/// Dedicated RAM Untyped for the dynamic-spawn pool (lane-09 cycle
/// model): every mortal object `spawn_component` carves — child CNode,
/// endpoints, scratch frame, banked component pages — draws on this
/// pool. When the last generation is fully reaped and no registry
/// object still names it as parent, `SYS_UNTYPED_RESET` zeroes its
/// watermark and the next spawn cycle gets a fresh pool. Row TCBs do
/// NOT come from here: TCB objects are scheduler-pinned forever, so
/// they are charged once-per-boot to the slot-23 frame untyped
/// (bounded by row count, never by cycle count).
///
/// Slot 19 sits in the kernel-reserved bootstrap region (init claims
/// 4..=16, the Phase-7 IoMem fixture transiently claims 22); it is a
/// wire contract — do not renumber.
pub const BOOTSTRAP_ROOT_SPAWN_UNTYPED_SLOT: u64 = 19;
/// Global Policy manager capability.
pub const BOOTSTRAP_ROOT_POLICY_SLOT: u64 = 30;

/// Child CNode self-capability slot.
pub const CHILD_CSPACE_SELF_SLOT: u64 = 0;
/// Registry endpoint granted to every spawned agent.
pub const CHILD_CSPACE_REGISTRY_SLOT: u64 = 1;
/// Scratch frame used for ELF loading and message staging.
pub const CHILD_CSPACE_SCRATCH_FRAME_SLOT: u64 = 2;
/// The agent's own reply endpoint.
pub const CHILD_CSPACE_SELF_ENDPOINT_SLOT: u64 = 3;
/// Provider-server thread TCB of the virtio-blk driver agent (ADR-0009
/// §4/10.6 addendum: the driver's CSpace has no untyped — the loader
/// provisions the TCB and mints it here, exactly like the LLM worker
/// TCB window).
pub const CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT: u64 = 4;
/// Client-role receive endpoint of the virtio-blk driver agent (ADR-0009
/// 10.6): the driver's provider thread serves `blk` on the self endpoint
/// while the main thread receives the VFS chunk streams here — the two
/// roles are concurrent threads and must not share a receive endpoint.
pub const CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT: u64 = 5;
/// virtio-blk queue-IRQ Notification (lane-08 IRQ stage-1): the kernel
/// signals this notification when the device's MSI-X entry-0 vector
/// arrives. The driver waits on it between `virtio_notify` and a
/// used-ring drain check; a signal latched before the wait is consumed
/// by `SYS_WAIT` immediately, so the check-then-sleep race cannot lose
/// a completion.
pub const CHILD_CSPACE_VIRTIO_IRQ_NOTIF_SLOT: u64 = 6;
/// virtio-blk Interrupt capability narrowed to exactly
/// [`VIRTIO_BLK_IRQ_TOKEN`] (lane-08 IRQ stage-1). The driver binds it
/// to the slot-6 notification once at init; a refused bind leaves the
/// driver on its bounded polling path.
pub const CHILD_CSPACE_VIRTIO_IRQ_CAP_SLOT: u64 = 7;
/// IRQ bookkeeping token for the virtio-blk MSI-X delivery (lane-08 IRQ
/// stage-1). This is NOT a GSI: the MSI-X write targets vector
/// `32 + VIRTIO_BLK_IRQ_TOKEN` = 43 directly on the LAPIC, and the
/// kernel claims the token so `SYS_INTERRUPT_BIND` records a
/// message-signalled binding instead of programming an IOAPIC line.
/// Contract value shared by `init` (cap mint badge `token<<16|token`)
/// and the kernel (`claim_msix_token`, dispatch, ack). Matches the
/// lane-08 design note `kernel/logs/lane08/virtio-irq-design.md`.
pub const VIRTIO_BLK_IRQ_TOKEN: u64 = 11;
/// IRQ bookkeeping token for the virtio-net MSI-X delivery (lane-08 IRQ
/// stage-2). Same non-GSI semantics as the blk token: the device's
/// MSI-X table entry 0 is programmed for vector `32 + VIRTIO_NET_IRQ_TOKEN`
/// = 44 (inside the IDT hardware-dispatch arm 32..=47), and the kernel
/// claims the token so dispatch skips the IOAPIC. Unlike blk there is no
/// ring-3 consumer and therefore no `BOUND_INTERRUPTS` binding — the
/// kernel-side bring-up evidences delivery through the per-token dispatch
/// counter (`syscall::abi::msix_dispatch_count`) rather than a parked
/// notification wait. 12 is distinct from the blk token and names no
/// IOAPIC line this kernel ever configures.
pub const VIRTIO_NET_IRQ_TOKEN: u64 = 12;
/// Broker-issued MMIO/device capability (virtio driver agent).
pub const CHILD_CSPACE_VIRTIO_DEVICE_SLOT: u64 = 320;
/// `SYS_VIRTIO_BIND` device-handle space — `r10` is a raw
/// `VIRTIO_DEVICES` table index (`kernel::virtio::handoff::
/// MAX_VIRTIO_DEVICES` = 4). The blk driver binds handle 0; the
/// virtio-net claimer's loader scans 0..4 so the first successful bind
/// is the net entry (an already-claimed entry refuses).
pub const MAX_VIRTIO_BIND_HANDLES: u64 = 4;
/// First slot of the LLM worker TCB window (worker provisioning).
pub const CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT: u64 = 256;
/// First slot of the LLM worker start-notification window.
pub const CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT: u64 = 272;
/// Slot of the LLM workers' shared done-notification.
pub const CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT: u64 = 288;

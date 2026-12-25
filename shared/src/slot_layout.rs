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
//! Freeze status: frozen verbatim — R0.12 (Phase 40.2, `docs/ring0/ABI-FREEZE-1.0.md` §7).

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
/// Broker-issued MMIO/device capability (virtio driver agent).
pub const CHILD_CSPACE_VIRTIO_DEVICE_SLOT: u64 = 320;
/// First slot of the LLM worker TCB window (worker provisioning).
pub const CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT: u64 = 256;
/// First slot of the LLM worker start-notification window.
pub const CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT: u64 = 272;
/// Slot of the LLM workers' shared done-notification.
pub const CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT: u64 = 288;
/// R0.8 Phase 24.5: the `VM_HOSTING` `Authority` cap in a driver domain's
/// CSpace — the claim window base for the `vmm_smoke` domain's
/// namespace-2 claim (cross-stream contract: `vmm_smoke` reads its
/// Authority cap at this cptr). Slots 0..32 stay free for the domain's
/// own bootstrap shape (self CNode at 0, bootstrap Untyped at 1).
pub const CHILD_CSPACE_VMM_AUTHORITY_SLOT: u64 = 32;

// ── Phase 27.3 (P27-R5 / DQ-27-1(a)): domain-service plumbing ──────
//
// A claim-spawned domain's Minimal root fills slots 0 (self CNode) and
// 1 (bootstrap Untyped), so the agent contract's registry@1/self-EP@3/
// provider-TCB@4/client-EP@5 shape cannot carry the service surface —
// CHILD_CSPACE_REGISTRY_SLOT=1 collides with the Untyped. A
// `DriverDomainSpec.service` block therefore mints the same four caps
// the legacy `spawn_virtio_driver` injects — registry endpoint copy,
// service endpoint, provider TCB, client endpoint — into this
// dedicated domain band, disjoint from every claim window a spec may
// declare and from every constant above. The domain ELF reads these
// cptrs directly (same contract status as the CHILD_CSPACE_* family).

/// Registry endpoint copy (WRITE) — the domain registers and looks up
/// services through it exactly like an agent's `CHILD_CSPACE_REGISTRY_SLOT`.
pub const DOMAIN_SERVICE_REGISTRY_SLOT: u64 = 96;
/// orch5-time: child slot of a spawned PROGRAM's sleep endpoint -- a
/// READ-only mint of one pm-owned endpoint to which nobody holds a
/// send right (pm itself never sends on it). It carries no authority:
/// a receive with an absolute deadline on it is a pure timed block
/// (`libveridian::time::sleep_us`). Programs only (`registry_door`
/// specs); service domains use the 97..103 band instead.
pub const DOMAIN_PROGRAM_TIMER_SLOT: u64 = 104;
/// U-rev (M-U-2a): the badge the `registry_door` mint carries. Every
/// service spec mints its registry EP copy at badge 0 (the register
/// + lookup class); the spawned-program class mints the same WRITE
/// copy at this badge — lookup stays open to both, but the registry
/// refuses `OP_REGISTER` from a badged caller. Without GRANT the
/// copy cannot be reminted unbadged in-domain, so the mark is
/// unforgeable.
pub const DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE: u64 = 1;
/// The service's receive door: the endpoint the domain registers under
/// its service name (RW|GRANT — a copy is handed to each requester).
pub const DOMAIN_SERVICE_SELF_ENDPOINT_SLOT: u64 = 97;
/// Provider-server thread TCB — the domain configures and starts its
/// provider loop on this cap (WRITE).
pub const DOMAIN_SERVICE_PROVIDER_TCB_SLOT: u64 = 98;
/// Client-role receive endpoint (RW) — the domain's own requester
/// traffic (service replies, chunk streams) lands here, never on the
/// service door; the provider and client roles must not share one
/// receive endpoint (same rule as `CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT`).
pub const DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT: u64 = 99;
/// 27.5: domain-internal request doorbell — the driver's pre-
/// registration svc session posts requests in a shared mailbox and
/// signals this notification. Notification bits latch (a signal ahead
/// of the wait is never lost) and BlockedOnNotification sits outside
/// every IPC-timeout/drain class, so the in-domain session transport
/// cannot wedge on endpoint queue decay.
pub const DOMAIN_SERVICE_REQ_NOTIF_SLOT: u64 = 100;
/// 27.5: provider→driver reply doorbell paired with the mailbox, and
/// the driver's chunk-consumed ack for streamed replies (the same
/// latching discipline as DOMAIN_SERVICE_REQ_NOTIF_SLOT).
pub const DOMAIN_SERVICE_RSP_NOTIF_SLOT: u64 = 101;
/// 27.5 conditional IRQ leg (27.6): when the claim's record authors a
/// `LegacyIsaLine`, the enlarged window installs an `Interrupt` cap and
/// the driver binds it to this minted notification, then completes one
/// request interrupt-driven (Notification wait + IRQ_ACK).
pub const DOMAIN_SERVICE_IRQ_NOTIF_SLOT: u64 = 102;

/// U-corr2: the provider-local tid-liveness probe — a scratch TCB the
/// domain retypes itself from its bootstrap Untyped (child slot 1);
/// never minted by init. First slot past the minted service band —
/// clear of the claim/`requests:` span (≤87), DOMAIN_DMA_EVIDENCE_SLOT
/// (73), and the 16+ IPC deposit window (≤3 outstanding under the
/// loop-top deposit revoke, m-U-1). vfs/tmpfs used it for the
/// sessions-full sweep (M-U2-2).
///
/// corr/probe-death-siblings (F-AVS-1 sibling, A-AVS-14): the sweep is
/// retired in BOTH providers — a self-retyped R|W|G scratch TCB can
/// never carry REVOKE, so the kernel's cross-root bind gate made every
/// foreign tid read dead on AUTHORITY rather than death, and the reap
/// path reaped live sessions. The slot stays reserved — retired, not
/// free: no confirmed-dead oracle exists on the d3 wire, so nothing
/// reaps a foreign session (the leaked slot is safer than reaping the
/// living; registry's own probe is exempt — init mints it WRITE|REVOKE).
pub const DOMAIN_SERVICE_PROBE_TCB_SLOT: u64 = 103;

/// 27.8 (F-4): the claim-evidence `SYS_DMA_DOMAIN_CREATE` destination.
/// Deriving it as `handle_slot + 1` collided with the domain sync pair
/// (67/68) on the authored (IRQ-bearing) claim shape — handle@66 →
/// dest 67 = `child_i2d_slot`. The child-CNode map is 0/1 Minimal root,
/// the grown claim window runs 64..=70 under P33's per-page IoMem mint
/// (sync pair relocated to 71/72 — the same drift class the 33.4 flag
/// recorded for the pt spec), service band + notifs 96..=102 — 73 is
/// the first slot above both that no lane occupies.
pub const DOMAIN_DMA_EVIDENCE_SLOT: u64 = 73;

/// 27.5: the `blk` provider door endpoint, minted into the vfs_server
/// child's CSpace by the init choreo — a spawn_agent child's SYS_CALL
/// wedges on reply delivery under the P27 kernel (dbg4/dbg5 evidence),
/// so registry discovery/registration is init-proxied while provider
/// traffic stays direct endpoint IPC.
pub const CHILD_CSPACE_BLK_PROVIDER_SLOT: u64 = 6;
/// The vfs server's "mounted + serving" doorbell — init retypes the
/// notification into its own root and mints this child copy, so the
/// server signals readiness without an IPC reply-binding.
pub const CHILD_CSPACE_READY_NOTIF_SLOT: u64 = 7;

/// 27.5: vfs-server mailbox bridge doorbells + frame — init retypes
/// the originals into its own root at loader-staged slots and mints
/// these child copies at spawn. The request doorbell paces vfs→init
/// (bridge) postings, the reply doorbell the reverse; both are
/// latching notifications, the same wedge-immunity class as the
/// DOMAIN_SERVICE_*_NOTIF_SLOT pair.
///
/// 28.5: agent-profile transport only. The milestone profile spawns
/// vfs_server as a claims-free DRIVER_DOMAINS entry (direct endpoint
/// IPC — the init-side bridge thread + staging are deleted); these
/// slots are provisioned solely by `spawn_agent`'s VfsServer arm for
/// a profile whose spec table drops the vfs entry (DQ-28-3a).
pub const CHILD_CSPACE_MBX_REQ_NOTIF_SLOT: u64 = 8;
pub const CHILD_CSPACE_MBX_RSP_NOTIF_SLOT: u64 = 9;
/// The shared bridge mailbox frame's cap in the child CSpace (the
/// page is pre-mapped by the loader at VFS_MBX_CHILD_VADDR —
/// agent-profile transport, see above).
pub const CHILD_CSPACE_MBX_FRAME_SLOT: u64 = 10;
/// IPC-FASE4 (badge-authenticated signals): the second badged copy of
/// the vfs mailbox request doorbell. Signals now deliver the used
/// cap's own badge — the `MBX_REQ_POSTED` word (1) rides the
/// badge-1 mint at CHILD_CSPACE_MBX_REQ_NOTIF_SLOT; the
/// `MBX_REQ_ACKED` word (2) needs a cap carrying badge 2, which the
/// loader mints here.
pub const CHILD_CSPACE_MBX_REQ_ACK_NOTIF_SLOT: u64 = 11;
/// IPC-FASE4: first slot of the per-worker badged copies of the LLM
/// workers' shared done-notification. Worker `w` signals
/// `base + w`, whose cap carries `badge = 1 << w` — the loader
/// mints `LLM_WORKER_COUNT` copies (the unbadged shared original at
/// CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT stays the wait-side cap).
pub const CHILD_CSPACE_LLM_WORKER_DONE_SIGNAL_BASE_SLOT: u64 = 289;
/// The vfs-side virtual address of the bridge mailbox page —
/// agent-profile transport (28.5); the domain path maps no mailbox.
pub const VFS_MBX_CHILD_VADDR: u64 = 0x0000_7400_0000_0000;

// ── Track U Wave A step 3 (A-c3): bootcheck provisioning contract ───
//
// The evidence gauntlet moved out of init's root CSpace into the
// `bootcheck` domain's Minimal root. init mints its bootstrap masters
// into the child root at the SAME slot numbers the moved code used
// inside init, so every `CPTR_*`/`CSPACE_*` constant in the moved legs
// resolves unchanged. These mints are code-level (not a spec window):
// the bootcheck spec's `claim_span` stays EMPTY and the slots land
// post-spawn, before the spawn door is armed. A bootcheck.elf absent
// from the initramfs leaves every mint a silent no-op.
//
// Slots 44..46 are the domain's own fixtures (retyped in-domain, never
// minted); 48/49 are init mints.

/// IoPort master (0..0xFFFF) — same slot as the init root's.
pub const BOOTCHECK_IOPORT_SLOT: u64 = BOOTSTRAP_ROOT_IOPORT_SLOT;
/// Interrupt master (IRQ 0..255) — same slot as the init root's.
pub const BOOTCHECK_INTERRUPT_SLOT: u64 = BOOTSTRAP_ROOT_INTERRUPT_SLOT;
/// Reserved/MMIO untyped window — same slot as the init root's.
pub const BOOTCHECK_MMIO_RESERVED_SLOT: u64 = BOOTSTRAP_ROOT_MMIO_RESERVED_SLOT;
/// Dedicated RAM untyped for frame-heavy legs — same slot as the init
/// root's.
pub const BOOTCHECK_FRAME_UNTYPED_SLOT: u64 = BOOTSTRAP_ROOT_FRAME_UNTYPED_SLOT;
/// Policy manager capability — same slot as the init root's.
pub const BOOTCHECK_POLICY_SLOT: u64 = BOOTSTRAP_ROOT_POLICY_SLOT;
/// Managed-TCB cap for the receiver twin (bootcheck-internal retype;
/// arg0 == 0 — the role the kernel spawned inside init's own spaces).
pub const BOOTCHECK_RX_TWIN_TCB_SLOT: u64 = 44;
/// Managed-TCB cap for the r01c2 worker twin (arg0 == 2).
pub const BOOTCHECK_WORKER_TWIN_TCB_SLOT: u64 = 45;
/// Scratch frame mapped at INVENTORY_MAP_VADDR: the inventory page is
/// mapped only into init's vspace, so the domain maps a zeroed page
/// there — the moved legs' `magic == INVENTORY_MAGIC` guards then fall
/// through to the no-record arm a claim-free profile takes.
pub const BOOTCHECK_INV_SCRATCH_SLOT: u64 = 46;
/// Scratch slot for the presence probes `wait_for_provisioning` and the
/// R01B3 mode check run through `SYS_CNODE_COPY`.
pub const BOOTCHECK_PROBE_SCRATCH_SLOT: u64 = 47;
/// Provisioning-complete sentinel: init mints its copy of the bootcheck
/// root CNode cap here AFTER `arm_spawn_door` — the domain spins on this
/// slot before touching any provisioned cap, so the gauntlet cannot
/// outrun the post-spawn mints and the boot order stays
/// spawn → provision → arm-door → gauntlet.
pub const BOOTCHECK_READY_SLOT: u64 = 48;
/// R01B3 route marker: present only when init ran with arg0 == 3 — the
/// gauntlet's `R01B3_RUNTIME_MODE` arm keys off it.
pub const BOOTCHECK_R01B3_MODE_SLOT: u64 = 49;

// ── Track U Wave A step 4 (A-c4): the choreo band — bootcheck-managed ──
//
// The tcg/svc/pt choreography threads moved out of init into the
// bootcheck domain (map §1.2: "the hook stays, the threads move").
// The slot numbers the band used inside init's root are now the
// bootcheck-root slots the moved code runs against; init retypes each
// domain's sync pair into its own root at the SAME numbers at spawn
// (the spec table still names them there) and the provisioning sweep
// copies them across — one literal, two roots.
//
// The doorbell is the init→bootcheck choreo program channel: init
// retypes a notification in its own root, delivers a copy here, and
// signals the arm/variant bit mask once the per-spec cap bundles
// (sync pair + domain-root copy + moved claim anchors) have landed —
// all pre-READY, so the domain's single `SYS_WAIT` reads the complete
// program. A spec whose choreography ran in-domain before A-c4 maps to
// one arm bit; the `PTVBLK`/`PTGPU` bits select the pt spec-mirror's
// request slice (the request list is profile-shaped on init's side).

/// TCG choreography band — sync pair, choreo TCB, and the minted UART
/// IoPort cap (ports 0x3e8–0x3e9) in the bootcheck root.
pub const BOOTCHECK_TCG_I2D_SLOT: u64 = 450;
pub const BOOTCHECK_TCG_D2I_SLOT: u64 = 451;
pub const BOOTCHECK_TCG_CHOREO_TCB_SLOT: u64 = 452;
pub const BOOTCHECK_TCG_UART_IOPORT_SLOT: u64 = 453;
/// SVC (revoke-under-service) choreography band — sync pair, choreo
/// TCB, and the empty-slot drain target (`SYS_CNODE_REVOKE`'s
/// pending_reclaim drain runs on any slot, populated or not).
pub const BOOTCHECK_SVC_I2D_SLOT: u64 = 454;
pub const BOOTCHECK_SVC_D2I_SLOT: u64 = 455;
pub const BOOTCHECK_SVC_CHOREO_TCB_SLOT: u64 = 456;
pub const BOOTCHECK_SVC_DRAIN_SLOT: u64 = 457;
/// pt-profile vmm choreography band — sync pair, choreo TCB, drain.
pub const BOOTCHECK_PT_I2D_SLOT: u64 = 494;
pub const BOOTCHECK_PT_D2I_SLOT: u64 = 495;
pub const BOOTCHECK_PT_CHOREO_TCB_SLOT: u64 = 496;
pub const BOOTCHECK_PT_DRAIN_SLOT: u64 = 497;
/// The choreo doorbell notification in the bootcheck root — carries
/// the arm/variant mask below.
pub const BOOTCHECK_CHOREO_DOORBELL_SLOT: u64 = 50;
/// Doorbell mask bits — one per choreo arm plus the pt request-set
/// variants (the spec mirror's request list is profile-shaped).
pub const BOOTCHECK_CHOREO_TCG_BIT: u64 = 1 << 0;
pub const BOOTCHECK_CHOREO_SVC_BIT: u64 = 1 << 1;
pub const BOOTCHECK_CHOREO_PT_BIT: u64 = 1 << 2;
pub const BOOTCHECK_CHOREO_PTVBLK_BIT: u64 = 1 << 3;
pub const BOOTCHECK_CHOREO_PTGPU_BIT: u64 = 1 << 4;

// ── Track U Wave A step 5 (A-c5): the reg-doomed probe authority ────
//
// The `[REG] reply-failure tolerated` probe moved out of `_start` into
// a bootcheck gauntlet leg. init still owns the registry endpoint and
// the agent TCB in ITS root; the provisioning sweep copies both into
// the bootcheck root at these slots (pre-READY, like every other
// mint). The doomed client TCB is retyped in-domain at the same slot
// number the block used inside init.
//
// A bootcheck.elf present while registry.elf is absent keeps the
// minted endpoint unserved — the probe times out and prints the
// `SKIP (registry unreachable)` marker, same as the in-init leg.

/// Copy of init's `CPTR_REGISTRY_ENDPOINT` in the bootcheck root —
/// the probe's doomed-call target (`REGISTRY_ENDPOINT = 51` is the
/// registry agent's own cptr, minted by `spawn_agent`'s shared-arm;
/// init holds its own copy at the same number).
pub const BOOTCHECK_REGISTRY_ENDPOINT_SLOT: u64 = 51;
/// Copy of the registry agent's managed-TCB cap (init slot 201, agent
/// index 0) in the bootcheck root — the starve target for the
/// doomed-probe window.
pub const BOOTCHECK_REGISTRY_AGENT_TCB_SLOT: u64 = 201;
/// Managed-TCB slot for the doomed client thread — bootcheck-internal
/// retype at the same slot the in-init block used.
pub const BOOTCHECK_REG_DOOMED_TCB_SLOT: u64 = 141;

// ── Phase 36.2 (P36-R4 / DQ-36-6(a)): the claim-span contract ──────
//
// A spec's declared slots are inviolable: the loader's resolve-time
// preflight checks every computed claim window against every declared
// non-claim slot AND against the spec's declared span — a bound, never
// a slot list. The half-open interval below is the contract's shape:
// `DriverDomainSpec` declares its claim territory (child CNode) and
// its staging territory (init root) as spans so a grown window refuses
// the spawn instead of silently swallowing a neighbor's slot.

/// A half-open slot interval `[base, limit)` — `base` the first slot
/// in the span, `limit` one past the last (`base == limit` is the
/// empty span; `limit - base` the count). 36.2: the declared-bound
/// shape for `DriverDomainSpec.claim_span` (child-CNode claim
/// territory) and `DriverDomainSpec.stage_span` (init-root staging
/// territory). Pure geometry — the value is a bound, not a slot list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SlotSpan {
    /// First slot in the span.
    pub base: u64,
    /// Exclusive upper bound — one past the last covered slot.
    pub limit: u64,
}

impl SlotSpan {
    /// The empty span — a spec declaring no claim territory.
    pub const EMPTY: Self = Self { base: 0, limit: 0 };

    /// `slot` lies in `[base, limit)`.
    pub const fn contains(&self, slot: u64) -> bool {
        self.base <= slot && slot < self.limit
    }

    /// `inner` lies wholly inside this span.
    pub const fn contains_span(&self, inner: SlotSpan) -> bool {
        self.base <= inner.base && inner.limit <= self.limit
    }

    /// This span and `other` share at least one slot.
    pub const fn intersects(&self, other: SlotSpan) -> bool {
        other.base < self.limit && self.base < other.limit
    }
}

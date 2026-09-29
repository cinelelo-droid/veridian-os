//! `choreo` — the tcg/svc/pt domain choreography threads (Track U Wave
//! A step 4, `docs/plans/WAVE-A-INIT-SLIM-MAP.md` §6 step 4): moved
//! verbatim out of `init/src/loader.rs`. The threads run the same
//! anchor-revoke → cap-death → fresh-re-claim evidence on the same
//! serial markers (`[init-tcg]`/`[init-svc]`/`[init-pt]` — the serial
//! log doesn't care which ring-3 binary printed) — only the root CSpace
//! they run against changed: the band slots below now name slots in
//! THIS domain's root, provisioned by init's post-spawn sweep.
//!
//! Doorbell protocol (why not a spec field): the map's step 4 offered
//! "a doorbell to bootcheck OR the choreo spec attaches to bootcheck's
//! DomainServiceSpec" — §1.2 favors the doorbell ("the hook stays, the
//! threads move"). init's `start_domain_choreo` hook keeps its
//! signature, its sync-less early-out, and its blk-conf suppression
//! print — the *dispatch decision* stays with init's feature gates —
//! and records an arm/variant bit mask instead of launching threads.
//! `deliver_bootcheck_choreo` (init, pre-READY) then installs the
//! per-spec cap bundle at the same slot numbers — sync-pair copies,
//! the domain's root-CNode copy, and the claim anchors MOVED out of
//! init's root (a copy would not carry the CDT children the choreo's
//! revokes must cascade) — and signals the doorbell once with the
//! mask. `run_domain_choreo` reads the latch after provisioning.
//!
//! `ChoreoSpec`/`ChoreoSync`/`ChoreoRequest` are the spec mirror: the
//! `*const DriverDomainSpec` a moved thread used to receive was init's
//! memory and cannot cross the boundary, so the three spec rows the
//! choreography binds are mirrored here — only the fields the threads
//! read, at the same values (the provisioning sweep keys on the same
//! literals, so a mirror that drifted would miss its caps).

use crate::runtime::cnode_revoke as sys_cnode_revoke;
use crate::runtime::*;
use veridian_shared::slot_layout::{
    BOOTCHECK_CHOREO_DOORBELL_SLOT, BOOTCHECK_CHOREO_PT_BIT,
    BOOTCHECK_CHOREO_PTGPU_BIT, BOOTCHECK_CHOREO_PTVBLK_BIT,
    BOOTCHECK_CHOREO_SVC_BIT, BOOTCHECK_CHOREO_TCG_BIT,
    BOOTCHECK_PT_CHOREO_TCB_SLOT, BOOTCHECK_PT_D2I_SLOT,
    BOOTCHECK_PT_DRAIN_SLOT, BOOTCHECK_PT_I2D_SLOT,
    BOOTCHECK_SVC_CHOREO_TCB_SLOT, BOOTCHECK_SVC_D2I_SLOT,
    BOOTCHECK_SVC_DRAIN_SLOT, BOOTCHECK_SVC_I2D_SLOT,
    BOOTCHECK_TCG_CHOREO_TCB_SLOT, BOOTCHECK_TCG_D2I_SLOT,
    BOOTCHECK_TCG_I2D_SLOT, BOOTCHECK_TCG_UART_IOPORT_SLOT,
    CHILD_CSPACE_VMM_AUTHORITY_SLOT,
};
/// The custody RPC door: R0.8 §2.4 admits SYS_DEVICE_CLAIM only from
/// the SystemManager root profile and §6 makes every `Authority`
/// claim anchor non-delegable, so neither custody verb can execute in
/// this root — the delivery mints an endpoint here (literal 52, the
/// registry pair's same-in-both-roots convention) that init's server
/// thread RECVs, running the verb on init's root where the same
/// literal slots resolve to the same caps. word0 selects the op; the
/// extra words carry the verb args; the reply word0 is the raw
/// result, so the call keeps the verb's own Ok/Err contract. The
/// server is a scoped SystemManager proxy: it validates each verb
/// against the declared DRIVER_DOMAINS set (anchor bands for REVOKE;
/// declared request tuples for CLAIM) and refuses everything else —
/// this root can exercise only its own choreo's custody steps.
///
/// corr-w2-choreo-pool-headroom (F-W2-CHOREO-POOL-HEADROOM-6): these
/// literals are deliberately per-root local (a shared `slot_layout`
/// row would be a frozen-manifest amendment); the twin definitions
/// live at `init/src/loader.rs` (`CHOREO_RPC_SLOT`/`CHOREO_RPC_OP_*`)
/// — renumber the pair together or the door splits silently.
const BOOTCHECK_CHOREO_RPC_SLOT: u64 = 52;
const CHOREO_RPC_OP_CLAIM: u64 = 1;
const CHOREO_RPC_OP_REVOKE: u64 = 2;

fn choreo_rpc(op: u64, args: &[u64]) -> u64 {
    let mut msg = libveridian::types::MessageRegisters::new();
    msg.info.length = 1 + args.len();
    msg.words[0] = op;
    msg.words[1..1 + args.len()].copy_from_slice(args);
    let mut out = libveridian::types::RecvOutput::new();
    libveridian::syscalls::ipc_call(BOOTCHECK_CHOREO_RPC_SLOT, &msg, &mut out, 0);
    out.words[0]
}

/// Anchor custody is init-side — every choreo anchor slot RPCs to
/// init's door. The drain band stays local: those slots only exist to
/// trip the kernel's pending_reclaim drain, which runs on ANY revoke
/// door, so a local revoke on an empty slot carries the same drain.
fn cnode_revoke(slot: u64) -> u64 {
    if slot == SVC_DRAIN_SLOT || slot == PT_DRAIN_SLOT {
        sys_cnode_revoke(slot)
    } else {
        choreo_rpc(CHOREO_RPC_OP_REVOKE, &[slot])
    }
}

/// The SystemManager-gated verb, ridden over the RPC door — same five
/// args, same literal slots, same Ok(gen)/Err(typed) contract as the
/// door the call sites name.
fn device_claim(
    packed_target: u64,
    target_cnode_cptr: u64,
    base_slot: u64,
    access: u64,
    anchor_slot: u64,
) -> Result<u64, u64> {
    let word = choreo_rpc(
        CHOREO_RPC_OP_CLAIM,
        &[packed_target, target_cnode_cptr, base_slot, access, anchor_slot],
    );
    if word > u64::MAX - 64 {
        Err(word)
    } else {
        Ok(word)
    }
}

use veridian_shared::syscall_abi::{
    CAP_RIGHT_READ, CAP_RIGHT_WRITE, CLAIM_ACCESS_EXCLUSIVE,
    CSPACE_IOPORT_SLOT, CSPACE_SELF_SLOT, DEVICE_NS_AUTHORITY,
    DEVICE_NS_PCI_BDF, DEVICE_NS_PLATFORM, SYS_IOPORT_ENABLE,
};

// ── The choreo band — bootcheck-root slots ──────────────────────────
//
// Same literals the band carried inside init's root; the canonical
// decls are the `slot_layout::BOOTCHECK_*` rows above (init stages the
// sync pairs into its own root at these same numbers and the sweep
// copies them across — one literal, two roots).
//
// F-DOOR-8 (door-8) cap census — closed: each sync notification object
// has exactly three caps (init's retype original, the domain's
// spawn-time mint at ALL/badge-0, this root's sweep copy) and the
// doorbell two (init original + this root's copy at
// BOOTCHECK_CHOREO_DOORBELL_SLOT). d2i bits are written only by the
// domain; i2d bits only by these threads. `SYS_WAIT` returns the bare
// word — no badge channel exists to discriminate senders on this
// wire, so discrimination is enforced on the cap graph instead: no
// cspace outside {init, the domain, bootcheck} can address these
// objects, because no domain holds a grantable cap into bootcheck's
// root (the gauntlet fixtures' slot-0 self caps name their OWN
// roots — `cnode_copy(0, ..)` once handed them this root and is the
// holder path this fix removed). pt's i2d additionally carries the
// vmm's bound-IRQ badges at bits 40..45, disjoint from the protocol
// band. Full census: docs/tracku/DOOR-8.md.
const TCG_I2D_SLOT: u64 = BOOTCHECK_TCG_I2D_SLOT;
const TCG_D2I_SLOT: u64 = BOOTCHECK_TCG_D2I_SLOT;
const TCG_CHOREO_TCB: u64 = BOOTCHECK_TCG_CHOREO_TCB_SLOT;
const TCG_UART_IOPORT: u64 = BOOTCHECK_TCG_UART_IOPORT_SLOT;

/// SVC choreography band — the drain slot is an EMPTY slot in this
/// root: `drain_pending_reclaim` runs at the top of any
/// `SYS_CNODE_REVOKE`, so one revoke on an empty slot forces the drain
/// that clears a retained claim's RevokeIndeterminate before re-claim.
const SVC_I2D_SLOT: u64 = BOOTCHECK_SVC_I2D_SLOT;
const SVC_D2I_SLOT: u64 = BOOTCHECK_SVC_D2I_SLOT;
const SVC_CHOREO_TCB: u64 = BOOTCHECK_SVC_CHOREO_TCB_SLOT;
const SVC_DRAIN_SLOT: u64 = BOOTCHECK_SVC_DRAIN_SLOT;

const PT_I2D_SLOT: u64 = BOOTCHECK_PT_I2D_SLOT;
const PT_D2I_SLOT: u64 = BOOTCHECK_PT_D2I_SLOT;
const PT_CHOREO_TCB: u64 = BOOTCHECK_PT_CHOREO_TCB_SLOT;
const PT_DRAIN_SLOT: u64 = BOOTCHECK_PT_DRAIN_SLOT;

// pt stage bits — mirrored verbatim by vmm_smoke's pt leg (pt_leg.rs).
const PT_D2I_LEGS_DONE: u64 = 1 << 0;
const PT_D2I_DEATH_OK: u64 = 1 << 1;
const PT_D2I_GEN2_OK: u64 = 1 << 2;
const PT_I2D_REVOKED: u64 = 1 << 0;
const PT_I2D_RECLAIMED: u64 = 1 << 1;

// 27.5 stage bits — mirrored verbatim by the driver's svc leg
// (crates/virtio-blk-driver/src/main.rs, storage-d1 domain arm).
// BLK_LIVE gates the choreo's vfs-leg release; LEGS_DONE/DEATH_OK/
// CONTINUITY_OK frame the teardown window.
const SVC_D2I_BLK_LIVE: u64 = 1 << 0;
const SVC_D2I_LEGS_DONE: u64 = 1 << 1;
const SVC_D2I_DEATH_OK: u64 = 1 << 2;
const SVC_D2I_CONTINUITY_OK: u64 = 1 << 3;
const SVC_I2D_REVOKED: u64 = 1 << 0;
const SVC_I2D_RECLAIMED: u64 = 1 << 1;
/// Pacing release for the driver's vfs leg — signaled once `blk` is
/// published; the vfs domain registers `vfs` itself (28.5).
const SVC_I2D_VFS_UP: u64 = 1 << 2;

/// QEMU isa-serial ports the choreography programs (THR=0x3e8 unused
/// for data — only the IER edge matters).
const TCG_UART_IER: u16 = 0x3E9;

// Stage bits — mirrored verbatim by tcg_driver/src/main.rs.
const TCG_D2I_ARMED: u64 = 1 << 0;
const TCG_D2I_PHASE_DONE: u64 = 1 << 1;
const TCG_D2I_DEATH_OK: u64 = 1 << 2;
const TCG_D2I_GEN2_ARMED: u64 = 1 << 3;
const TCG_I2D_REVOKED: u64 = 1 << 0;
const TCG_I2D_RECLAIMED: u64 = 1 << 1;

// ── The spec mirror ─────────────────────────────────────────────────
//
// Only the fields the moved threads/dispatcher read, under the same
// names — `sync.init_i2d_slot` names a slot in THIS root (the value
// the init-side spec carried for the same wire). `service` carries the
// registered name or None, the field the dispatch checks.

/// The fields of init's `DomainSyncNotifs` the threads consume — the
/// two caller-side caps on the sync pair (the `child_*` slots are the
/// domain's own wire; nothing here reads them).
#[derive(Clone, Copy)]
pub struct ChoreoSync {
    /// This-root slot holding the init→driver notification cap.
    pub init_i2d_slot: u64,
    /// This-root slot holding the driver→init notification cap.
    pub init_d2i_slot: u64,
}

/// The fields of init's `DomainDeviceRequest` the threads consume —
/// the claim target (`namespace`/`record_id`) and the re-claim window
/// (`base_slot`/`access`).
#[derive(Clone, Copy)]
pub struct ChoreoRequest {
    /// Claim namespace: `DEVICE_NS_PCI_BDF`(0) / `DEVICE_NS_PLATFORM`(1)
    /// / `DEVICE_NS_AUTHORITY`(2).
    pub namespace: u8,
    /// Record id inside the namespace (PCI-BDF packed for namespace 0).
    pub record_id: u64,
    /// `CLAIM_ACCESS_*` the claim is issued under.
    pub access: u8,
    /// Child-root claim-window base slot.
    pub base_slot: u16,
}

/// The fields of init's `DriverDomainSpec` the choreography binds —
/// `cnode_slot` names this root's copy of the domain's root-CNode cap
/// and `anchor_base` the first slot of the spec's anchor band in
/// INIT's root (custody stays init-side: anchors never land in this
/// root — the RPC door revokes/claims at `anchor_base + index` and
/// `anchor_base + requests.len()` on init's root).
pub struct ChoreoSpec {
    /// Initramfs member name (the dispatcher's pt-arm predicate).
    pub elf_name: &'static str,
    /// This-root slot holding the domain's root-CNode cap — the
    /// re-claim's `target_cnode_cptr` (the same literal resolves the
    /// domain's root CNode in init's root, where the door runs it).
    pub cnode_slot: u64,
    /// First anchor slot in INIT's root (one per request,
    /// `anchor_base + index`; re-claims take the slots above
    /// `anchor_base + requests.len()`).
    pub anchor_base: u64,
    /// The provisioned request list — profile-shaped: the pt mirror is
    /// sliced by the doorbell's PTVBLK/PTGPU bits.
    pub requests: &'static [ChoreoRequest],
    /// The sync channel — every choreography spec carries one.
    pub sync: Option<ChoreoSync>,
    /// The registered service name when the spec is service-carrying
    /// (the dispatcher's svc-arm predicate).
    pub service: Option<&'static str>,
}

// tcg_driver: claims the TCG test device (ns=1,id=0) — window IoMem@32
// + Interrupt@33 + handle@34.
const TCG_REQUEST: ChoreoRequest = ChoreoRequest {
    namespace: DEVICE_NS_PLATFORM as u8,
    record_id: 0,
    access: CLAIM_ACCESS_EXCLUSIVE as u8,
    base_slot: 32,
};

// virtio_blk_driver: the DMAR-joined 00:03.0 endpoint record 0x1800 —
// window 64..70 (+ evidence DmaDomain at 73, the drain slot's reason).
const SVC_REQUEST: ChoreoRequest = ChoreoRequest {
    namespace: DEVICE_NS_PCI_BDF as u8,
    record_id: 0x1800,
    access: CLAIM_ACCESS_EXCLUSIVE as u8,
    base_slot: 64,
};

// vmm_smoke's request rows — the VM_HOSTING authority never falls to
// the choreo (its anchor stays live; the sweep moves it too — it sits
// inside the anchor window) but it IS request index 0, so the pt
// thread's record-id `find` lands the e1000 at index 1 exactly like
// the init-side list.
const VMM_HOSTING_REQUEST: ChoreoRequest = ChoreoRequest {
    namespace: DEVICE_NS_AUTHORITY as u8,
    record_id: 0,
    access: CLAIM_ACCESS_EXCLUSIVE as u8,
    base_slot: CHILD_CSPACE_VMM_AUTHORITY_SLOT as u16,
};
const VMM_E1000_REQUEST: ChoreoRequest = ChoreoRequest {
    namespace: DEVICE_NS_PCI_BDF as u8,
    record_id: 0x1000,
    access: CLAIM_ACCESS_EXCLUSIVE as u8,
    base_slot: 40,
};
const VMM_VBLK_REQUEST: ChoreoRequest = ChoreoRequest {
    namespace: DEVICE_NS_PCI_BDF as u8,
    record_id: 0x1800,
    access: CLAIM_ACCESS_EXCLUSIVE as u8,
    base_slot: 120,
};
const VMM_GPU_REQUEST: ChoreoRequest = ChoreoRequest {
    namespace: DEVICE_NS_PCI_BDF as u8,
    record_id: 0x2000,
    access: CLAIM_ACCESS_EXCLUSIVE as u8,
    base_slot: 136,
};
const VMM_KBD_REQUEST: ChoreoRequest = ChoreoRequest {
    namespace: DEVICE_NS_PCI_BDF as u8,
    record_id: 0x2800,
    access: CLAIM_ACCESS_EXCLUSIVE as u8,
    base_slot: 144,
};
const VMM_TAB_REQUEST: ChoreoRequest = ChoreoRequest {
    namespace: DEVICE_NS_PCI_BDF as u8,
    record_id: 0x3000,
    access: CLAIM_ACCESS_EXCLUSIVE as u8,
    base_slot: 152,
};

/// The four pt profile request sets — init's spec table cfg-gates the
/// same rows (`ptvblk` appends the vblk request at index 2; `ptgpu`
//  appends gpu/kbd/tab at 2..5); the doorbell's variant bits pick the
/// slice so `requests.len()`/the record-id `find`s resolve exactly as
/// the init-side list did.
const VMM_REQUESTS_PT: [ChoreoRequest; 2] = [VMM_HOSTING_REQUEST, VMM_E1000_REQUEST];
const VMM_REQUESTS_PTVBLK: [ChoreoRequest; 3] =
    [VMM_HOSTING_REQUEST, VMM_E1000_REQUEST, VMM_VBLK_REQUEST];
const VMM_REQUESTS_PTGPU: [ChoreoRequest; 5] = [
    VMM_HOSTING_REQUEST,
    VMM_E1000_REQUEST,
    VMM_GPU_REQUEST,
    VMM_KBD_REQUEST,
    VMM_TAB_REQUEST,
];
const VMM_REQUESTS_PTVBLK_GPU: [ChoreoRequest; 6] = [
    VMM_HOSTING_REQUEST,
    VMM_E1000_REQUEST,
    VMM_VBLK_REQUEST,
    VMM_GPU_REQUEST,
    VMM_KBD_REQUEST,
    VMM_TAB_REQUEST,
];

static TCG_SPEC: ChoreoSpec = ChoreoSpec {
    elf_name: "tcg_driver.elf",
    cnode_slot: 260,
    anchor_base: 408,
    requests: &[TCG_REQUEST],
    sync: Some(ChoreoSync {
        init_i2d_slot: TCG_I2D_SLOT,
        init_d2i_slot: TCG_D2I_SLOT,
    }),
    service: None,
};

static SVC_SPEC: ChoreoSpec = ChoreoSpec {
    elf_name: "virtio_blk_driver.elf",
    cnode_slot: 270,
    anchor_base: 416,
    requests: &[SVC_REQUEST],
    sync: Some(ChoreoSync {
        init_i2d_slot: SVC_I2D_SLOT,
        init_d2i_slot: SVC_D2I_SLOT,
    }),
    service: Some("blk"),
};

static VMM_SPEC_PT: ChoreoSpec = ChoreoSpec {
    elf_name: "vmm_smoke.elf",
    cnode_slot: 250,
    anchor_base: 400,
    requests: &VMM_REQUESTS_PT,
    sync: Some(ChoreoSync {
        init_i2d_slot: PT_I2D_SLOT,
        init_d2i_slot: PT_D2I_SLOT,
    }),
    service: None,
};
static VMM_SPEC_PTVBLK: ChoreoSpec = ChoreoSpec {
    elf_name: "vmm_smoke.elf",
    cnode_slot: 250,
    anchor_base: 400,
    requests: &VMM_REQUESTS_PTVBLK,
    sync: Some(ChoreoSync {
        init_i2d_slot: PT_I2D_SLOT,
        init_d2i_slot: PT_D2I_SLOT,
    }),
    service: None,
};
static VMM_SPEC_PTGPU: ChoreoSpec = ChoreoSpec {
    elf_name: "vmm_smoke.elf",
    cnode_slot: 250,
    anchor_base: 400,
    requests: &VMM_REQUESTS_PTGPU,
    sync: Some(ChoreoSync {
        init_i2d_slot: PT_I2D_SLOT,
        init_d2i_slot: PT_D2I_SLOT,
    }),
    service: None,
};
static VMM_SPEC_PTVBLK_GPU: ChoreoSpec = ChoreoSpec {
    elf_name: "vmm_smoke.elf",
    cnode_slot: 250,
    anchor_base: 400,
    requests: &VMM_REQUESTS_PTVBLK_GPU,
    sync: Some(ChoreoSync {
        init_i2d_slot: PT_I2D_SLOT,
        init_d2i_slot: PT_D2I_SLOT,
    }),
    service: None,
};

unsafe fn outb(port: u16, value: u8) {
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}

/// One rising edge on the UART's IRQ output: drop IER, then enable the
/// THR-empty interrupt — pending since reset, so GSI 5 asserts.
fn uart_irq5_pulse() {
    unsafe {
        outb(TCG_UART_IER, 0x00);
        outb(TCG_UART_IER, 0x02);
    }
}

fn tcg_print_u64(mut n: u64) {
    let mut buf = [0u8; 20];
    let mut i = 20usize;
    if n == 0 {
        print("0");
        return;
    }
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    unsafe {
        print(core::str::from_utf8_unchecked(&buf[i..]));
    }
}

fn choreo_idle() -> ! {
    loop {
        yield_now();
    }
}

/// Choreography thread body — `arg0` is a `*const ChoreoSpec` naming
/// the spawned tcg_driver domain (the mirror entry is 'static).
fn tcg_choreo_thread() -> ! {
    let spec = unsafe { &*(thread_arg0() as *const ChoreoSpec) };
    let Some(sync) = spec.sync else {
        print("[init-tcg] choreo on a sync-less spec; idle\n");
        choreo_idle();
    };
    let Some(req) = spec.requests.first() else {
        choreo_idle();
    };
    print("[init-tcg] choreo up\n");

    // Gen-1: driver bound + armed the line — fire it (real IOAPIC
    // edge through the QEMU isa-serial at 0x3e8/irq=5).
    let mut seen: u64 = 0;
    loop {
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
        if seen & TCG_D2I_ARMED != 0 {
            break;
        }
    }
    uart_irq5_pulse();
    print("[init-tcg] irq fired gen=1\n");

    // Driver finished its gen-1 exercises → anchor-revoke → cap-death.
    loop {
        if seen & TCG_D2I_PHASE_DONE != 0 {
            break;
        }
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
    }
    let _ = cnode_revoke(spec.anchor_base);
    print("[init-tcg] anchor revoked\n");
    sys_signal(sync.init_i2d_slot, TCG_I2D_REVOKED);

    // Driver confirmed death across the whole window → fresh re-claim
    // (same target/window, fresh anchor slot — the revoked anchor cap
    // still occupies anchor_base), then report the new generation on
    // the I2D channel (bits 8.. carry it).
    loop {
        if seen & TCG_D2I_DEATH_OK != 0 {
            break;
        }
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
    }
    let reclaim_anchor = spec.anchor_base + spec.requests.len() as u64;
    let packed = libveridian::syscalls::device_claim_target(
        req.namespace as u64,
        req.record_id,
    );
    match device_claim(
        packed,
        spec.cnode_slot,
        req.base_slot as u64,
        req.access as u64,
        reclaim_anchor,
    ) {
        Ok(gen2) => {
            print("[init-tcg] re-claim gen=");
            tcg_print_u64(gen2);
            print("\n");
            sys_signal(sync.init_i2d_slot, TCG_I2D_RECLAIMED | (gen2 << 8));
        }
        Err(_) => {
            print("[init-tcg] re-claim FAILED\n");
            choreo_idle();
        }
    }

    // Gen-2: driver verified the fresh caps and re-armed — fire again.
    loop {
        if seen & TCG_D2I_GEN2_ARMED != 0 {
            break;
        }
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
    }
    uart_irq5_pulse();
    print("[init-tcg] irq fired gen=2\n");
    print("[init-tcg] choreography complete\n");
    choreo_idle();
}

/// Choreography thread body — `arg0` is a `*const ChoreoSpec` naming
/// the spawned service domain (the mirror entry is 'static).
fn svc_revoke_choreo_thread() -> ! {
    let spec = unsafe { &*(thread_arg0() as *const ChoreoSpec) };
    let Some(sync) = spec.sync else {
        print("[init-svc] choreo on a sync-less spec; idle\n");
        choreo_idle();
    };
    let Some(req) = spec.requests.first() else {
        choreo_idle();
    };
    print("[init-svc] choreo up\n");

    // `blk` is registered → release the driver's vfs client leg (the
    // vfs domain registers `vfs` itself — 28.5 retired the staged
    // spawn, the bridge, and the proxied registration).
    let mut seen: u64 = 0;
    loop {
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
        if seen & SVC_D2I_BLK_LIVE != 0 {
            break;
        }
    }
    sys_signal(sync.init_i2d_slot, SVC_I2D_VFS_UP);

    // The whole pre-revoke chain is declared live (own-door session,
    // `blk`+`vfs` registered, client read+write legs) → tear the claim.
    loop {
        if seen & SVC_D2I_LEGS_DONE != 0 {
            break;
        }
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
    }
    let _ = cnode_revoke(spec.anchor_base);
    print("[init-svc] anchor revoked\n");
    // The evidence DmaDomain under the claim can't free while non-
    // Quiesced — it parks in pending_reclaim; drain_pending_reclaim
    // runs at the top of the next SYS_CNODE_REVOKE, so a no-op revoke
    // here clears the claim's RevokeIndeterminate before re-claim.
    let _ = cnode_revoke(SVC_DRAIN_SLOT);
    sys_signal(sync.init_i2d_slot, SVC_I2D_REVOKED);

    loop {
        if seen & SVC_D2I_DEATH_OK != 0 {
            break;
        }
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
    }
    // Re-claim at a fresh generation — same request target/window, the
    // next anchor slot (anchor_base is still occupied by the revoked
    // anchor's tombstone). Bounded retry: each attempt drains
    // pending_reclaim first, so a still-Indeterminate claim resolves
    // instead of failing the leg outright.
    let reclaim_anchor = spec.anchor_base + spec.requests.len() as u64;
    let packed = libveridian::syscalls::device_claim_target(
        req.namespace as u64,
        req.record_id,
    );
    let mut reclaimed: Option<u64> = None;
    for _ in 0..64 {
        match device_claim(
            packed,
            spec.cnode_slot,
            req.base_slot as u64,
            req.access as u64,
            reclaim_anchor,
        ) {
            Ok(gen2) => {
                reclaimed = Some(gen2);
                break;
            }
            Err(_) => {
                let _ = cnode_revoke(SVC_DRAIN_SLOT);
                yield_now();
            }
        }
    }
    match reclaimed {
        Some(gen2) => {
            print("[init-svc] re-claim gen=");
            tcg_print_u64(gen2);
            print("\n");
            sys_signal(
                sync.init_i2d_slot,
                SVC_I2D_RECLAIMED | (gen2 << 8),
            );
        }
        None => {
            print("[init-svc] re-claim FAILED\n");
            choreo_idle();
        }
    }

    loop {
        if seen & SVC_D2I_CONTINUITY_OK != 0 {
            break;
        }
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
    }
    print("[init-svc] service continuity confirmed; choreography complete\n");
    choreo_idle();
}

/// Choreography thread body — `arg0` is a `*const ChoreoSpec` naming
/// the spawned vmm domain (the mirror entry is 'static).
fn pt_choreo_thread() -> ! {
    let spec = unsafe { &*(thread_arg0() as *const ChoreoSpec) };
    let Some(sync) = spec.sync else {
        print("[init-pt] choreo on a sync-less spec; idle\n");
        choreo_idle();
    };
    // The pt request is the e1000 record claim — named by record id,
    // not position (ptvblk appends the vblk request after it). Its
    // anchor is anchor_base + request index; the re-claim takes the
    // first anchor slot past every request's.
    let Some((req_index, req)) = spec
        .requests
        .iter()
        .enumerate()
        .find(|(_, r)| r.namespace == DEVICE_NS_PCI_BDF as u8 && r.record_id == 0x1000)
    else {
        choreo_idle();
    };
    let pt_anchor = spec.anchor_base + req_index as u64;
    print("[init-pt] choreo up\n");

    // The vmm finished its gen-1 pt legs → revoke the pt anchor.
    let mut seen: u64 = 0;
    loop {
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
        if seen & PT_D2I_LEGS_DONE != 0 {
            break;
        }
    }
    let _ = cnode_revoke(pt_anchor);
    print("[init-pt] anchor revoked\n");
    // 35.3 (DQ-35-4(a)): under ptvblk the vblk claim's anchor falls in
    // the same sweep — the claim dies while the PHASE4-held binding
    // the vmm drove live stays live-claimless (cap death releases
    // only the handoff mint latch), so the gen-2 claim's attach is
    // the drain leg. wave-a-c4: the `#[cfg(feature = "ptvblk")]` gate
    // became data — the spec mirror's request slice carries the row
    // only when init's profile did, so the `find` self-gates.
    if let Some((vreq_index, _)) = spec
        .requests
        .iter()
        .enumerate()
        .find(|(_, r)| r.namespace == DEVICE_NS_PCI_BDF as u8 && r.record_id == 0x1800)
    {
        let _ = cnode_revoke(spec.anchor_base + vreq_index as u64);
        print("[init-pt] vblk anchor revoked\n");
    }
    // 38.2: under ptgpu the gpu + both input claims' anchors fall in
    // the same sweep — the three DDENV records die with the e1000's
    // while the PHASE4-held bindings they drove live stay live
    // claimless (same ruled posture as the vblk's). wave-a-c4: the
    // `#[cfg(feature = "ptgpu")]` gate became data the same way.
    for (name, rid) in [
        ("gpu", 0x2000u64),
        ("kbd", 0x2800),
        ("tab", 0x3000),
    ] {
        if let Some((ridx, _)) = spec
            .requests
            .iter()
            .enumerate()
            .find(|(_, r)| r.namespace == DEVICE_NS_PCI_BDF as u8 && r.record_id == rid)
        {
            let _ = cnode_revoke(spec.anchor_base + ridx as u64);
            print("[init-pt] ");
            print(name);
            print(" anchor revoked\n");
        }
    }
    let _ = cnode_revoke(PT_DRAIN_SLOT);
    sys_signal(sync.init_i2d_slot, PT_I2D_REVOKED);

    // The vmm confirmed cap death across the window → fresh re-claim
    // (same target/window, next anchor slot). Bounded retry: each
    // attempt drains pending_reclaim first, so a still-Indeterminate
    // claim resolves instead of failing the leg outright (GCP-6).
    loop {
        if seen & PT_D2I_DEATH_OK != 0 {
            break;
        }
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
    }
    let reclaim_anchor = spec.anchor_base + spec.requests.len() as u64;
    let packed = libveridian::syscalls::device_claim_target(
        req.namespace as u64,
        req.record_id,
    );
    let mut reclaimed: Option<u64> = None;
    let mut reclaim_err: u64 = 0;
    for _ in 0..64 {
        match device_claim(
            packed,
            spec.cnode_slot,
            req.base_slot as u64,
            req.access as u64,
            reclaim_anchor,
        ) {
            Ok(gen2) => {
                reclaimed = Some(gen2);
                break;
            }
            Err(e) => {
                reclaim_err = e;
                let _ = cnode_revoke(PT_DRAIN_SLOT);
                yield_now();
            }
        }
    }
    match reclaimed {
        Some(gen2) => {
            print("[init-pt] re-claim gen=");
            tcg_print_u64(gen2);
            print("\n");
            // Each device's gen-2 packs into the RECLAIMED signal —
            // the vmm's gen-2 legs print their own claim generation,
            // not the spawn-time ddenv env's (which stays gen-1).
            #[allow(unused_mut)]
            let mut reclaim_bits = gen2 << 8;
            // 35.3 (DQ-35-4(a)): under ptvblk the vblk record re-claims
            // gen-2 into the next free anchor — the fresh claim's
            // working handle is the drain leg's attach vehicle. Same
            // bounded-retry discipline as the e1000's re-claim; a
            // failure is printed verbatim, never silently skipped.
            if let Some((_, vreq)) = spec
                .requests
                .iter()
                .enumerate()
                .find(|(_, r)| r.namespace == DEVICE_NS_PCI_BDF as u8 && r.record_id == 0x1800)
            {
                let vpacked = libveridian::syscalls::device_claim_target(
                    vreq.namespace as u64,
                    vreq.record_id,
                );
                let vblk_anchor = spec.anchor_base + spec.requests.len() as u64 + 1;
                let mut vgen2: Option<u64> = None;
                let mut verr: u64 = 0;
                for _ in 0..64 {
                    match device_claim(
                        vpacked,
                        spec.cnode_slot,
                        vreq.base_slot as u64,
                        vreq.access as u64,
                        vblk_anchor,
                    ) {
                        Ok(g) => {
                            vgen2 = Some(g);
                            break;
                        }
                        Err(e) => {
                            verr = e;
                            let _ = cnode_revoke(PT_DRAIN_SLOT);
                            yield_now();
                        }
                    }
                }
                match vgen2 {
                    Some(g) => {
                        print("[init-pt] vblk re-claim gen=");
                        tcg_print_u64(g);
                        print("\n");
                    }
                    None => {
                        print("[init-pt] vblk re-claim FAILED\n");
                        print("[init-pt] vblk re-claim err=");
                        tcg_print_u64(verr);
                        print("\n");
                    }
                }
            }
            // 38.2: the ptgpu records re-claim gen-2 into the next
            // free anchors — `anchor_base + len + req_index` per
            // request order (e1000 takes `len`, the ptvblk arm's
            // `+ 1` is its index-1 case of the same formula).
            for (rpos, (name, rid)) in [
                ("gpu", 0x2000u64),
                ("kbd", 0x2800),
                ("tab", 0x3000),
            ]
            .iter()
            .enumerate()
            {
                let Some((ridx, rreq)) = spec
                    .requests
                    .iter()
                    .enumerate()
                    .find(|(_, r)| {
                        r.namespace == DEVICE_NS_PCI_BDF as u8 && r.record_id == *rid
                    })
                else {
                    continue;
                };
                let rpacked = libveridian::syscalls::device_claim_target(
                    rreq.namespace as u64,
                    rreq.record_id,
                );
                let ranchor = spec.anchor_base + spec.requests.len() as u64 + ridx as u64;
                let mut rgen2: Option<u64> = None;
                for _ in 0..64 {
                    match device_claim(
                        rpacked,
                        spec.cnode_slot,
                        rreq.base_slot as u64,
                        rreq.access as u64,
                        ranchor,
                    ) {
                        Ok(g) => {
                            rgen2 = Some(g);
                            break;
                        }
                        Err(_) => {
                            let _ = cnode_revoke(PT_DRAIN_SLOT);
                            yield_now();
                        }
                    }
                }
                match rgen2 {
                    Some(g) => {
                        print("[init-pt] ");
                        print(name);
                        print(" re-claim gen=");
                        tcg_print_u64(g);
                        print("\n");
                        reclaim_bits |= g << (16 + 8 * rpos);
                    }
                    None => {
                        print("[init-pt] ");
                        print(name);
                        print(" re-claim FAILED\n");
                    }
                }
            }
            sys_signal(sync.init_i2d_slot, PT_I2D_RECLAIMED | reclaim_bits);
        }
        None => {
            print("[init-pt] re-claim FAILED\n");
            print("[init-pt] re-claim err=");
            tcg_print_u64(reclaim_err);
            print("\n");
            choreo_idle();
        }
    }

    loop {
        if seen & PT_D2I_GEN2_OK != 0 {
            break;
        }
        let got = sys_wait(sync.init_d2i_slot);
        if got == u64::MAX {
            choreo_idle();
        }
        seen |= got;
    }
    print("[init-pt] choreography complete\n");
    choreo_idle();
}

/// Launch a choreography thread for one mirror entry — the same arm
/// bodies `init`'s `start_domain_choreo` carried, minus the blk-conf
/// suppression arm (a *dispatch* decision — init's hook keeps it and
/// never rings the svc bit under the blk-conf profile).
pub fn start_domain_choreo(spec: &'static ChoreoSpec) {
    let Some(_sync) = spec.sync else {
        return;
    };
    // 32.4 (DQ-32-9): the vmm spec runs its own claim teardown/re-claim
    // choreography — no UART fixture (that's tcg_driver's) and no
    // service band. wave-a-c4: the `#[cfg(feature = "pt")]` gate became
    // a doorbell bit — init rings the pt arm only when the profile
    // carries it.
    if spec.elf_name == "vmm_smoke.elf" {
        if retype_tcb(PT_CHOREO_TCB) == u64::MAX
            || tcb_create(PT_CHOREO_TCB, spec as *const ChoreoSpec as u64) == u64::MAX
            || tcb_configure(
                PT_CHOREO_TCB,
                pt_choreo_thread as *const () as u64,
                0,
                0,
                0,
            ) == u64::MAX
            || tcb_start(PT_CHOREO_TCB) == u64::MAX
        {
            print("[init-pt] choreo thread provisioning failed\n");
            return;
        }
        print("[init-pt] choreo thread started\n");
        return;
    }
    // 27.5: a service-carrying spec runs the revoke-under-service
    // choreography — no UART fixture, its own TCB slot.
    if spec.service.is_some() {
        if retype_tcb(SVC_CHOREO_TCB) == u64::MAX
            || tcb_create(SVC_CHOREO_TCB, spec as *const ChoreoSpec as u64) == u64::MAX
            || tcb_configure(
                SVC_CHOREO_TCB,
                svc_revoke_choreo_thread as *const () as u64,
                0,
                0,
                0,
            ) == u64::MAX
            || tcb_start(SVC_CHOREO_TCB) == u64::MAX
        {
            print("[init-svc] choreo thread provisioning failed\n");
            return;
        }
        print("[init-svc] choreo thread started\n");
        return;
    }
    // Mint the UART port range (0x3e8–0x3e9) onto the choreo TCB.
    let badge = (TCG_UART_IER - 1) as u64 | ((TCG_UART_IER as u64) << 16);
    if cnode_mint(
        CSPACE_IOPORT_SLOT,
        CSPACE_SELF_SLOT,
        TCG_UART_IOPORT,
        CAP_RIGHT_READ | CAP_RIGHT_WRITE,
        badge,
    ) == u64::MAX
    {
        print("[init-tcg] UART ioport mint failed\n");
        return;
    }
    if retype_tcb(TCG_CHOREO_TCB) == u64::MAX
        || tcb_create(TCG_CHOREO_TCB, spec as *const ChoreoSpec as u64) == u64::MAX
        || tcb_configure(
            TCG_CHOREO_TCB,
            tcg_choreo_thread as *const () as u64,
            0,
            0,
            0,
        ) == u64::MAX
        || unsafe { syscall(SYS_IOPORT_ENABLE, TCG_CHOREO_TCB, TCG_UART_IOPORT, 0, 0, 0) }
            == u64::MAX
        || tcb_start(TCG_CHOREO_TCB) == u64::MAX
    {
        print("[init-tcg] choreo thread provisioning failed\n");
        return;
    }
    print("[init-tcg] choreo thread started\n");
}

/// The pt spec mirror for the doorbell's variant bits — the request
/// list the init-side table would have carried under this profile.
fn vmm_spec_for(mask: u64) -> &'static ChoreoSpec {
    match (
        mask & BOOTCHECK_CHOREO_PTVBLK_BIT != 0,
        mask & BOOTCHECK_CHOREO_PTGPU_BIT != 0,
    ) {
        (true, true) => &VMM_SPEC_PTVBLK_GPU,
        (true, false) => &VMM_SPEC_PTVBLK,
        (false, true) => &VMM_SPEC_PTGPU,
        (false, false) => &VMM_SPEC_PT,
    }
}

/// The doorbell consumer — called from `rust_entry` after
/// `wait_for_provisioning()`: the sweep's cap bundles and the
/// program mask are latched before READY, so a present doorbell cap
/// means the wait returns the full mask immediately. Absent doorbell
/// = no choreo specs pending on this profile (absent driver ELFs) —
/// the gauntlet runs alone.
///
/// Launch order keeps the init-side spawn order (vmm → tcg → svc —
/// the DRIVER_DOMAINS row order those arms used to fire in).
pub fn run_domain_choreo() {
    if !crate::cap_present(BOOTCHECK_CHOREO_DOORBELL_SLOT) {
        // slot-498 / M-498-1: the absent-doorbell skip is named on the
        // serial log — a legitimately empty CHOREO_PENDING means no
        // program was ever pending (init skips the retype on mask==0),
        // and a delivery failure already printed FATAL init-side. The
        // skip can never again read as a clean no-program run by
        // omission.
        print("[bootcheck] choreo: no doorbell cap - no program pending\n");
        return;
    }
    let mask = sys_wait(BOOTCHECK_CHOREO_DOORBELL_SLOT);
    if mask == u64::MAX {
        return;
    }
    if mask & BOOTCHECK_CHOREO_PT_BIT != 0 {
        start_domain_choreo(vmm_spec_for(mask));
    }
    if mask & BOOTCHECK_CHOREO_TCG_BIT != 0 {
        start_domain_choreo(&TCG_SPEC);
    }
    if mask & BOOTCHECK_CHOREO_SVC_BIT != 0 {
        start_domain_choreo(&SVC_SPEC);
    }
}

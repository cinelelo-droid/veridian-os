//! Phase 32.4 — the pt profile's TCG leg driver.
//!
//! Self-detected, not feature-gated: `run` reads this domain's DDENV
//! page and fires only when the e1000 PCI endpoint claim is present
//! (the init `pt` feature arms the vmm spec's second request —
//! ns=`DEVICE_NS_PCI_BDF`, record_id `0x1000`). Under every other
//! profile the entry is absent and `run` returns silently — a non-pt
//! run emits zero pt output, so its byte stream is unchanged.
//!
//! The legs drive the pt model (`crate::pt` — the 32.3 cfgshadow /
//! barmirror / ioapic / bookkeep / teardown set) through [`RealDoor`],
//! the thin libveridian shim the model's `PtDoor` trait was written
//! against: every model verb issues exactly one real syscall door on
//! the live claim caps, so the serial log records the kernel's own
//! answers under TCG. `unsafe` is used only where the task forces it —
//! the DDENV dereference and the volatile MMIO reads (the `pt/` model
//! itself stays `forbid(unsafe_code)`).
//!
//! Child-CNode layout for the pt claim (spec `base_slot` 40), 33.3
//! program (DQ-33-3): `IoMem@40..` — ONE cap per PAGE of every declared
//! window (the e1000 record carries BAR0 32 + BAR1 32 + BAR3 4 = 68
//! pages → `IoMem@40..107`), then `Interrupt`, `Authority(DEVICE_DMA)`,
//! and the tagged-inert device handle — claim window `40..110`.
//! **33.4 (DQ-33-5(b)):** the spec's doorbell/leg slots relocate above
//! the grown window — I2D@112, D2I@113, notch@114 (unused),
//! DmaDomain@115, DMA frames@116/117, IOAPIC frame@118, scratch@119 —
//! and the `ptvblk` profile adds a THIRD claim: the virtio-blk endpoint
//! record (00:03.0, id `0x1800`) at base_slot 120. That claim mints a
//! WORKING `VirtioDevice` handle (the claim↔handoff join), so its
//! `SYS_DMA_ATTACH_DEVICE` reaches the real §5.1/§6.5 gates — the
//! door's verdict is the evidence, recorded verbatim either way. Under
//! plain `pt` the 0x1800 DDENV entry is absent and the vblk legs stay
//! silent; `pt`'s byte stream is unchanged.
//!
//! 35.3 (DQ-35-4(a)): under `ptvblk` the vblk legs become the
//! live-held drain cell — gen-1 drives the PHASE4 capless binding
//! live via the claim's working handle (the claim-authorized window
//! maps onto held domain-2 + the queue arm) and never attaches, the
//! choreo's anchor-revoke drops the claim while the binding is live,
//! and the fresh gen-2 claim's attach is the drain leg — `pt vblk
//! attach=Ok` → `pt vblk quiesce=Ok` → `pt vblk detach=Ok` all land
//! post-RECLAIMED on the re-minted domain.
//!
//! GCP-6 handshake (anchor is init-owned at `anchor_base+1`; under
//! `ptvblk` the vblk anchor at `anchor_base+2` falls in the same
//! sweep and the record re-claims gen-2 at `anchor_base+len+1`):
//! legs done → `LEGS_DONE` → init revokes the pt anchor → `REVOKED` →
//! vmm probes cap death → `DEATH_OK` → init re-claims gen-2 →
//! `RECLAIMED|gen<<8` → vmm probes gen-2 caps live (+ the ptvblk
//! vblk arc legs) → `GEN2_OK` → exit.

use core::mem::MaybeUninit;
use core::ptr;

use crate::pt::barmirror::{Aperture, BarMirror, MirrorError};
use crate::pt::bookkeep::{BookError, PtBook};
use crate::pt::cfgshadow::{CfgShadow, ShadowError, WriteVerdict, BAR_COUNT};
use crate::pt::ioapic::{self, EoiOutcome, IoApic, NotifyOutcome};
use crate::pt::msi::{Msi, MsiError, NotifyOutcome as MsiNotifyOutcome};
use crate::pt::teardown;
use crate::pt::{
    ClaimSet, ClaimedIrq, ClaimedWindow, InventoryMmio, PtDoor, GMAP_RW,
    INVENTORY_MAX_MMIO, MAX_CLAIM_WINDOWS,
};
use crate::{print_hex, print_u64};
use libveridian::ddenv::{
    Ddenv, DdenvDevice, DDENV_CLASS_GENERIC, DDENV_MAP_VADDR, DDENV_SLOT_NONE,
};
use libveridian::syscalls::{
    cnode_copy, cnode_revoke, device_cfg, device_cfg_read, device_cfg_write_command,
    device_cfg_write_msix_mc, dma_attach_device, dma_detach_device, dma_domain_create,
    dma_domain_getfault, dma_domain_quiesce, dma_map, dma_unmap, gmem_map,
    gmem_map_iomem, gmem_unmap, interrupt_bind, interrupt_msi_bind, irq_ack, print,
    process_exit, signal, virtio_dma_map, virtio_get_status, virtio_notify,
    virtio_setup_queue, vm_inject_interrupt, vspace_map_frame, wait, yield_now,
};
use libveridian::{
    DEVICE_CFG_DIR_WRITE, FRAME_MAP_WRITE, GMAP_PERM_EXEC, GMAP_PERM_READ,
    GMAP_PERM_WRITE, SYS_ERR_RECLAIM_RETAINED,
};

/// Choreo doorbells (the spec's `DomainSyncNotifs` child slots — the
/// claim window itself occupies 40..110, the spec's `base_slot` = 40).
///
/// The I2D object doubles as the IRQ leg's bind target: the model's
/// `IoApic::bind` only wires the kernel-side IRQ→notification
/// association (`notify` drives `vm_inject`, never `signal`), and the
/// choreo waits mask their own bits, so the leg badge can never alias
/// a choreo word. This is the only notification cap the domain owns.
///
/// 33.4 relocation (the lane precondition): the 33.3-grown claim
/// window swallowed the old band — the doorbells and every leg slot
/// move above 110. 114 stays the unused notch (the old
/// Notification@50's successor); the ptvblk vblk claim follows at
/// 120.
const PT_I2D_SLOT: u64 = 112;
const PT_D2I_SLOT: u64 = 113;
/// The leg's own slot landings — above the claim window.
///
/// The domain untyped is a bump allocator already watermark-exhausted
/// by the §8c window mints (revoke cannot lower a watermark), so no
/// fresh retype can succeed here. The leg instead `cnode_copy`s the
/// already-minted blob/scratch Frame caps into its own slots — copies
/// are cap-space edits, not untyped draws — and reuses slot 112 (above)
/// as the bind target. `dma_domain_create` mints the domain cap
/// kernel-side; the only fresh object the leg ever needed.
const PT_DMA_DOMAIN_SLOT: u64 = 115;
const PT_DMA_FRAME0_SLOT: u64 = 116;
const PT_DMA_FRAME1_SLOT: u64 = 117;
const PT_IOAPIC_FRAME_SLOT: u64 = 118;
const PT_TMP_FRAME_SLOT: u64 = 119;
/// 35.3 (DQ-35-4(a)): the live leg's own slot — the free notch
/// between the grown claim window (40..110) and the relocated
/// doorbells (112/113).
const PT_LIVE_FRAME_SLOT: u64 = 111;
/// 36.3 (A-36-2 / row 77): the MSI leg's own slots — above every
/// claim window (the ptvblk vblk window ends at 126); the door
/// mints the singleton `Interrupt` caps here.
const PT_MSI_CAP_SLOT: u64 = 130;
const PT_MSI_CAP_SLOT2: u64 = 131;
const PT_MSI_CAP_DUP: u64 = 132;
/// Notification badges the MSI deliveries assert — outside every
/// choreo word (REVOKED/RECLAIMED/… live below bit 8) so a real MSI
/// can never alias the handshake, same discipline as the ioapic leg.
const PT_MSI_BADGE_E1000: u64 = 1 << 40;
const PT_MSI_BADGE_VBLK: u64 = 1 << 41;
/// vmm-side vaddr the vblk MSI-X table page is mapped at.
const PT_MSIX_VADDR: u64 = 0x4003_0000;
/// vmm-side vaddr the vblk virtio common-cfg page is mapped at
/// (36.8's parked-IRTE probe — the `queue_msix_vector` write lives
/// there).
const PT_MSIX_CFG_VADDR: u64 = 0x4004_0000;
/// The resolved MSI-X table VA once mapped — the map is VA-fixed,
/// and the door refuses a duplicate VA map, so a second leg rides
/// the existing mapping verbatim (36.8's parked-IRTE probe runs
/// after the authored write).
static mut MSIX_TABLE_VADDR_CACHED: u64 = 0;
/// 36.4: the guest vector the legs record through `Msi::program` —
/// what a guest driver would have written into the entry's data
/// field; `notify` injects it (never the IRTE's kernel vector).
const PT_MSI_GUEST_VEC: u8 = 0x60;
/// The MSI-X arm write's value — Enable set, Function Mask clear
/// (dword bits 31/30 = `MSIX_MSG_CTRL_DOOR_MASK`'s two bits).
const PT_MSIX_ARM: u32 = 0x8000_0000;
/// The drain cell's live-drive constants — mirrored verbatim from
/// `shared/src/g3_contract.rs` (vmm_smoke carries no veridian-shared
/// dep): the claim-authorized DMA window every consumer maps (the
/// handoff entry's `authorize_range` band), the fixed split-queue
/// size, and the window's desc/avail/used layout.
const PT_LIVE_VADDR: u64 = 0x4002_0000;
const PT_LIVE_LEN: u64 = 0x1000;
const PT_LIVE_PERMS: u64 = 3; // DmaPermissions { read, write }
const PT_LIVE_QUEUE_SIZE: u16 = 8;
const PT_LIVE_OFF_DESC: u64 = 0x000;
const PT_LIVE_OFF_AVAIL: u64 = 0x100;
const PT_LIVE_OFF_USED: u64 = 0x180;
/// 37.2 (the TCG containment milestone): the forced-fault leg's own
/// domain slot — above the vblk claim window (`120..127` exclusive)
/// and clear of the MSI cap band (130..132).
const PT_FAULT_DOMAIN_SLOT: u64 = 127;
/// The bogus queue base — outside every window the fault domain maps
/// (`PT_RAM_GPA0`/`PT_RAM_GPA1`), outside the aperture's named range
/// (`PT_APERTURE_LO..HI`), and outside the live-drive IOVA — so a
/// plain translation fault, not a hole-in-window, is what records.
const PT_FAULT_IOVA: u64 = 0x0840_0000;
/// Root-CNode cptr (radix-0 self root) — the `cnode_copy` destination.
const ROOT_CN_SLOT: u64 = 0;
/// `main`'s backing frames — unmapped from gmem by §8 before the leg
/// runs, so their caps are free to alias.
const BLOB_FRAME_SLOT: u64 = 2;
const SCRATCH_FRAME_SLOT: u64 = 3;

// Stage bits — mirrored verbatim from `init/src/loader.rs` (the pt
// choreo arm). D2I is vmm→init; I2D is init→vmm.
const PT_D2I_LEGS_DONE: u64 = 1 << 0;
const PT_D2I_DEATH_OK: u64 = 1 << 1;
const PT_D2I_GEN2_OK: u64 = 1 << 2;
const PT_I2D_REVOKED: u64 = 1 << 0;
const PT_I2D_RECLAIMED: u64 = 1 << 1;
/// Bits 8.. of the RECLAIMED signal carry the new generation.
const PT_GEN_SHIFT: u64 = 8;

/// Own-vspace staging addresses for the direct-MMIO read and the
/// IOAPIC page — disjoint from `main`'s STAGE_VADDR band.
const PT_MMIO_VADDR: u64 = 0x0000_5000_0000_0000;
const PT_MMIO_VADDR_GEN2: u64 = PT_MMIO_VADDR + 0x1000;
const PT_IOAPIC_VADDR: u64 = 0x0000_5000_0002_0000;

/// Guest-physical band for the pt legs — clear of the 30.2 bulk window
/// at 0x0400_0000 (≤ ~1 Ki pages ≈ 4 MiB) and of the blob/scratch GPAs.
const PT_RAM_GPA0: u64 = 0x0800_0000;
const PT_RAM_GPA1: u64 = 0x0800_1000;
/// Guest MMIO aperture the BAR mirror validates against — 33.4: sized
/// to the real BAR0 extent (33.3's real-extent advert is 128 KiB = 32
/// pages → `lo + 0x20000`); the grown mirror's leaves land inside it.
const PT_APERTURE_LO: u64 = 0x0800_4000;
const PT_APERTURE_HI: u64 = 0x0802_4000;
/// GPA the shadow's BAR0 write programs — start of the aperture.
const PT_MIRROR_GPA: u64 = PT_APERTURE_LO;
/// GPAs used by the typed-refusal legs (each refused before install).
const PT_REFUSE_GPA_A: u64 = 0x0800_8000;
const PT_REFUSE_GPA_B: u64 = 0x0800_9000;
/// Curated BAR slots (DQ-33-4): BAR1 (second memory window) and BAR3
/// (the MSI-X window BAR) stay authored in the record but read
/// unassigned to the guest — an advertised-but-unserveable BAR would
/// wedge the driver on unmapped pages; an unassigned one it simply
/// skips.
const PT_CURATED_BARS: u32 = (1 << 1) | (1 << 3);

/// The e1000's `STATUS` register offset inside BAR0 (82574-family).
const E1000_STATUS_OFF: u64 = 0x08;

/// IRQ-notification badge the ioapic legs bind with.
const PT_IRQ_BADGE: u64 = 0x32;
/// The INTx vector the leg's RTE programs (≥0x10, fixed delivery).
const PT_IRQ_VECTOR: u8 = 0x50;

/// The thin runtime shim the pt model's `PtDoor` binds against — each
/// method issues exactly one libveridian door call on the real claim
/// caps. `dma_domain_create` lands the minted domain at the leg's
/// reserved slot and reports that cptr as the domain handle (the
/// kernel's 1-based id is bookkeeping, not the cap).
struct RealDoor {
    /// Claim-minted device handle cptr (tagged-inert on e1000).
    device: u64,
    /// `GuestMemory` cptr the IoMem/RAM leaves map into.
    gmem: u64,
    /// `Vm` cptr `vm_inject` targets.
    vm: u64,
    /// Child cptr `SYS_DMA_DOMAIN_CREATE` lands the domain cap at.
    dma_slot: u64,
}

impl PtDoor for RealDoor {
    fn device_cfg_read(&mut self, offset: u16) -> Result<u32, u64> {
        device_cfg_read(self.device, u64::from(offset))
    }
    fn device_cfg_write_command(&mut self, command: u16) -> Result<(), u64> {
        device_cfg_write_command(self.device, u32::from(command))
    }
    fn device_cfg_write_msix_mc(&mut self, offset: u16, mc: u32) -> Result<(), u64> {
        device_cfg_write_msix_mc(self.device, u64::from(offset), mc)
    }
    fn interrupt_msi_bind(
        &mut self,
        table_index: u64,
        notification: u64,
        badge: u64,
        out_slot: u64,
    ) -> Result<(u32, u32), u64> {
        interrupt_msi_bind(self.device, table_index, notification, badge, out_slot)
    }
    fn gmem_map_iomem(&mut self, iomem_cptr: u64, gpa: u64, perms: u64) -> Result<(), u64> {
        gmem_map_iomem(self.gmem, iomem_cptr, gpa, perms)
    }
    fn gmem_unmap(&mut self, gpa: u64) -> Result<(), u64> {
        gmem_unmap(self.gmem, gpa)
    }
    fn dma_domain_create(&mut self, authority_cptr: u64) -> Result<u64, u64> {
        dma_domain_create(authority_cptr, 0, self.dma_slot).map(|_id| self.dma_slot)
    }
    fn dma_map(
        &mut self,
        domain: u64,
        iova: u64,
        frame_cptr: u64,
        len: u64,
        perms: u64,
    ) -> Result<(), u64> {
        dma_map(domain, iova, frame_cptr, len, perms)
    }
    fn dma_unmap(&mut self, domain: u64, iova: u64, len: u64) -> Result<(), u64> {
        dma_unmap(domain, iova, len)
    }
    fn dma_attach(&mut self, domain: u64, device: u64) -> Result<(), u64> {
        dma_attach_device(domain, device)
    }
    fn dma_detach(&mut self, domain: u64, device: u64) -> Result<(), u64> {
        dma_detach_device(domain, device)
    }
    fn dma_quiesce(&mut self, domain: u64) -> Result<(), u64> {
        dma_domain_quiesce(domain)
    }
    fn interrupt_bind(&mut self, irq: u64, notification: u64, badge: u64) -> Result<(), u64> {
        interrupt_bind(irq, notification, badge)
    }
    fn irq_ack(&mut self, irq: u64) -> Result<(), u64> {
        irq_ack(irq)
    }
    fn vm_inject(&mut self, vector: u8) -> Result<(), u64> {
        vm_inject_interrupt(self.vm, vector)
    }
    fn frame_free(&mut self, frame_cptr: u64) -> Result<(), u64> {
        match cnode_revoke(frame_cptr) {
            0 | SYS_ERR_RECLAIM_RETAINED => Ok(()),
            code => Err(code),
        }
    }
    fn anchor_revoke(&mut self, anchor_cptr: u64) -> Result<(), u64> {
        match cnode_revoke(anchor_cptr) {
            0 | SYS_ERR_RECLAIM_RETAINED => Ok(()),
            code => Err(code),
        }
    }
}

fn leg_fail(tag: &str, code: u64) -> ! {
    print("[vmm_smoke] pt FAIL ");
    print(tag);
    print(" rc=");
    print_hex(code);
    print("\n");
    process_exit();
}

fn verdict_name(v: WriteVerdict) -> &'static str {
    match v {
        WriteVerdict::BarProbe { .. } => "BarProbe",
        WriteVerdict::BarProgram { .. } => "BarProgram",
        WriteVerdict::CommandForwarded { .. } => "CommandForwarded",
        WriteVerdict::StatusIgnored => "StatusIgnored",
        WriteVerdict::MsiProgrammed { .. } => "MsiProgrammed",
        WriteVerdict::MsixMcForwarded { .. } => "MsixMcForwarded",
        WriteVerdict::Dropped { .. } => "Dropped",
    }
}

fn mirror_err_name(e: MirrorError) -> &'static str {
    match e {
        MirrorError::IoBarUnmirrored { .. } => "IoBarUnmirrored",
        MirrorError::BarAbsent { .. } => "BarAbsent",
        MirrorError::NoWindows { .. } => "NoWindows",
        MirrorError::Misaligned { .. } => "Misaligned",
        MirrorError::RangeOverflow { .. } => "RangeOverflow",
        MirrorError::OutsideAperture { .. } => "OutsideAperture",
        MirrorError::Overlap { .. } => "Overlap",
        MirrorError::MapFailed { .. } => "MapFailed",
        MirrorError::UnmapFailed { .. } => "UnmapFailed",
    }
}

fn book_err_name(e: BookError) -> &'static str {
    match e {
        BookError::Set(_) => "Set",
        BookError::Unequal { .. } => "Unequal",
        BookError::AlreadyAttached => "AlreadyAttached",
        BookError::OutOfOrder { .. } => "OutOfOrder",
        BookError::LogFull => "LogFull",
        BookError::Door { .. } => "Door",
    }
}

fn shadow_err_name(e: ShadowError) -> &'static str {
    match e {
        ShadowError::NoDevice => "NoDevice",
        _ => "ShadowError",
    }
}

fn tear_err_name(e: teardown::TearError) -> &'static str {
    match e {
        teardown::TearError::PlanOverflow => "PlanOverflow",
        teardown::TearError::Witness { .. } => "Witness",
        teardown::TearError::Door { .. } => "Door",
    }
}

fn inject_err_name(e: ioapic::InjectError) -> &'static str {
    match e {
        ioapic::InjectError::LineOutOfRange { .. } => "LineOutOfRange",
        ioapic::InjectError::ShortPage => "ShortPage",
        ioapic::InjectError::Door { .. } => "Door",
    }
}

/// `cnode_copy` an existing Frame cap into a leg slot — the only
/// object-acquisition path the exhausted untyped leaves open.
fn copy_frame(slot: u64, src: u64, tag: &str) {
    if let Err(rc) = cnode_copy(src, ROOT_CN_SLOT, slot) {
        leg_fail(tag, rc);
    }
}

/// Volatile 32-bit read at `vaddr` — the MMIO door's consumer side.
/// SAFETY: caller guarantees the page is mapped (IoMem UC leaf) at
/// `vaddr` and `vaddr + 4` stays inside it.
unsafe fn rd32(vaddr: u64) -> u32 {
    unsafe { ptr::read_volatile(vaddr as *const u32) }
}

// The domain's TCB stack is init-provisioned at a handful of pages —
// the pt model's structures (PtBook's three 64-entry page sets, the
// CfgShadow image, the TearPlan step array) overflow it outright
// (PF-EMERG on the first frame push — the debug-boot lesson). They
// live in bss instead; the leg is single-threaded and runs once.
static mut PT_BOOK: MaybeUninit<PtBook> = MaybeUninit::uninit();
static mut PT_SHADOW: MaybeUninit<CfgShadow> = MaybeUninit::uninit();
static mut PT_MIRROR: MaybeUninit<BarMirror> = MaybeUninit::uninit();
static mut PT_IOAPIC: MaybeUninit<IoApic> = MaybeUninit::uninit();
static mut PT_MSI: MaybeUninit<Msi> = MaybeUninit::uninit();
static mut PT_PLAN: MaybeUninit<teardown::TearPlan> = MaybeUninit::uninit();


static mut PT_DOOR: MaybeUninit<RealDoor> = MaybeUninit::uninit();
static mut PT_SET: MaybeUninit<ClaimSet> = MaybeUninit::uninit();
/// 33.4 (DQ-33-5(b)): the ptvblk profile's second DDENV entry — the
/// vmm's own claim on the virtio-blk endpoint record (0x1800). `None`
/// under plain `pt`: the entry is absent and every vblk leg stays
/// silent.
static mut PT_VBLK: MaybeUninit<Option<DdenvDevice>> = MaybeUninit::uninit();

// SAFETY on every accessor below: the leg is single-threaded and runs
// once — each static is written exactly once in `ddenv_phase`/`cfg`
// before any reader, and no two borrows coexist across phases.
fn set() -> &'static ClaimSet {
    unsafe { &*(ptr::addr_of!(PT_SET) as *const ClaimSet) }
}
fn vblk() -> &'static Option<DdenvDevice> {
    unsafe { &*(ptr::addr_of!(PT_VBLK) as *const Option<DdenvDevice>) }
}
fn door() -> &'static mut RealDoor {
    unsafe { (*ptr::addr_of_mut!(PT_DOOR)).assume_init_mut() }
}
fn book() -> &'static mut PtBook {
    unsafe { (*ptr::addr_of_mut!(PT_BOOK)).assume_init_mut() }
}
fn shadow() -> &'static mut CfgShadow {
    unsafe { (*ptr::addr_of_mut!(PT_SHADOW)).assume_init_mut() }
}
fn mirror() -> &'static mut BarMirror {
    unsafe { (*ptr::addr_of_mut!(PT_MIRROR)).assume_init_mut() }
}
fn ioapic_dev() -> &'static mut IoApic {
    unsafe { (*ptr::addr_of_mut!(PT_IOAPIC)).assume_init_mut() }
}
fn msi_dev() -> &'static mut Msi {
    unsafe { (*ptr::addr_of_mut!(PT_MSI)).assume_init_mut() }
}
fn plan() -> &'static mut teardown::TearPlan {
    unsafe { (*ptr::addr_of_mut!(PT_PLAN)).assume_init_mut() }
}

/// The pt evidence leg — runs iff the DDENV carries the pt claim.
/// `vm_cptr`/`gmem_cptr` are main.rs's live Vm family caps. Every phase
/// is `#[inline(never)]`: the domain stack is 16 KiB and the model's
/// fat structures live in bss, so no single frame exceeds ~7 KiB.
pub fn run(vm_cptr: u64, gmem_cptr: u64) {
    if !ddenv_phase(vm_cptr, gmem_cptr) {
        return; // non-pt profile — silent skip, byte stream unchanged
    }
    cfg_phase();
    iomem_phase(gmem_cptr);
    mirror_phase();
    dma_phase(gmem_cptr);
    irq_phase();
    teardown_phase();
    msi_phase();
    choreo_phase(gmem_cptr);
}

/// Phase A — DDENV corroboration: find the pt claim entry, build the
/// ClaimSet + RealDoor + PtBook into the statics, echo the window.
#[inline(never)]
fn ddenv_phase(vm_cptr: u64, gmem_cptr: u64) -> bool {
    let env = unsafe { &*(DDENV_MAP_VADDR as *const Ddenv) };
    let count = (env.device_count as usize).min(env.devices.len());
    let dev = env.devices[..count].iter().find(|d| {
        d.namespace == 0 && d.device_id == 0x1000 && d.class == DDENV_CLASS_GENERIC
    });
    let Some(dev) = dev.copied() else {
        return false;
    };

    // 33.4 (DQ-33-5(b)): the ptvblk variant's second claim — the
    // virtio-blk endpoint record. Same find discipline as the e1000
    // entry; absent under plain `pt`.
    let vblk_dev = env.devices[..count]
        .iter()
        .find(|d| {
            d.namespace == 0 && d.device_id == 0x1800 && d.class == DDENV_CLASS_GENERIC
        })
        .copied();
    if let Some(v) = &vblk_dev {
        print("[vmm_smoke] pt vblk ddenv corroborated dev=0x1800 gen=");
        print_u64(u64::from(v.claim_generation));
        print(" mmio=");
        print_u64(u64::from(v.mmio_count));
        for k in 0..(v.irq_count as usize).min(v.irq.len()) {
            print(" irq=");
            print_u64(u64::from(v.irq[k].line));
            print("@");
            print_u64(u64::from(v.irq[k].cap_slot));
        }
        if v.dma_authority_slot != DDENV_SLOT_NONE {
            print(" dma@");
            print_u64(u64::from(v.dma_authority_slot));
        }
        print(" handle@");
        print_u64(u64::from(v.handle_slot));
        print("\n");
    }

    let mut windows = [ClaimedWindow {
        phys_base: 0,
        cap_slot: 0,
    }; MAX_CLAIM_WINDOWS];
    // 33.3 (DQ-33-3): DDENV publishes one entry per declared window;
    // the claim installed one IoMem cap per PAGE of each window, so
    // the ClaimSet expands each entry into `len / 4096` consecutive
    // per-page windows. A program larger than the bound fails loudly
    // — never a silently truncated window set.
    let mut wc = 0usize;
    for i in 0..usize::from(dev.mmio_count).min(dev.mmio.len()) {
        let w = &dev.mmio[i];
        let pages = (w.len / 4096) as usize;
        for p in 0..pages {
            if wc >= MAX_CLAIM_WINDOWS {
                leg_fail("ddenv-window-overflow", w.len);
            }
            windows[wc] = ClaimedWindow {
                phys_base: w.phys_base + p as u64 * 0x1000,
                cap_slot: u64::from(w.cap_slot) + p as u64,
            };
            wc += 1;
        }
    }
    let set = ClaimSet {
        device_handle: u64::from(dev.handle_slot),
        windows,
        window_count: wc,
        irq: if dev.irq_count > 0 && dev.irq[0].cap_slot != DDENV_SLOT_NONE {
            Some(ClaimedIrq {
                line: dev.irq[0].line,
                cap_slot: u64::from(dev.irq[0].cap_slot),
            })
        } else {
            None
        },
        dma_authority: (dev.dma_authority_slot != DDENV_SLOT_NONE)
            .then_some(u64::from(dev.dma_authority_slot)),
        // The claim anchor is init-owned (anchor_base+1) — the choreo
        // thread owns the revoke, never this domain.
        anchor: None,
        generation: dev.claim_generation,
        inventory_mmio: {
            let mut im = [InventoryMmio { phys_base: 0, len: 0 }; INVENTORY_MAX_MMIO];
            for (i, w) in dev.mmio.iter().enumerate() {
                if i >= INVENTORY_MAX_MMIO {
                    break;
                }
                im[i] = InventoryMmio { phys_base: w.phys_base, len: w.len };
            }
            im
        },
        inventory_mmio_count: usize::from(dev.mmio_count).min(dev.mmio.len()),
    };

    print("[vmm_smoke] pt ddenv corroborated dev=");
    print_hex(dev.device_id);
    print(" gen=");
    print_u64(u64::from(dev.claim_generation));
    print(" mmio=");
    print_u64(wc as u64);
    for w in set.windows.iter().take(wc) {
        print(" ");
        print_u64(w.cap_slot);
        print("@");
        print_hex(w.phys_base);
    }
    match &set.irq {
        Some(irq) => {
            print(" irq=");
            print_u64(u64::from(irq.line));
            print("@");
            print_u64(irq.cap_slot);
        }
        None => print(" irq=none"),
    }
    match set.dma_authority {
        Some(slot) => {
            print(" dma@");
            print_u64(slot);
        }
        None => print(" dma=none"),
    }
    print(" handle@");
    print_u64(set.device_handle);
    print("\n");
    if wc == 0 || set.irq.is_none() || set.dma_authority.is_none() {
        leg_fail("ddenv-window-incomplete", u64::from(dev.mmio_count));
    }

    unsafe {
        (*ptr::addr_of_mut!(PT_SET)).write(set);
        (*ptr::addr_of_mut!(PT_VBLK)).write(vblk_dev);
        (*ptr::addr_of_mut!(PT_DOOR)).write(RealDoor {
            device: set.device_handle,
            gmem: gmem_cptr,
            vm: vm_cptr,
            dma_slot: PT_DMA_DOMAIN_SLOT,
        });
        (*ptr::addr_of_mut!(PT_BOOK)).write(PtBook::new());
        (*ptr::addr_of_mut!(PT_MSI)).write(Msi::new());
    }
    true
}

/// Phase B — SYS_DEVICE_CFG on the real function + CfgShadow build.
#[inline(never)]
fn cfg_phase() {
    match door().device_cfg_read(0x00) {
        Ok(dword) => {
            print("[vmm_smoke] pt cfg dword0=");
            print_hex(u64::from(dword));
            print(" vendor=");
            print_hex(u64::from(dword & 0xffff));
            print(" device=");
            print_hex(u64::from(dword >> 16));
            if dword & 0xffff == 0x8086 && dword >> 16 == 0x10d3 {
                print(" (e1000 real)\n");
            } else {
                print(" UNEXPECTED\n");
            }
        }
        Err(code) => leg_fail("cfg-read0", code),
    }
    // Masked-write door: read PCI_COMMAND, write back the masked bits
    // (a zero-change write — exercises the door without touching state).
    match door().device_cfg_read(0x04) {
        Ok(dword) => match door().device_cfg_write_command((dword as u16) & 0x0407) {
            Ok(()) => print("[vmm_smoke] pt cfg command write ok\n"),
            Err(code) => leg_fail("cfg-write-command", code),
        },
        Err(code) => leg_fail("cfg-read4", code),
    }
    // Hostile writes/reads — typed refusals recorded verbatim.
    match device_cfg(set().device_handle, 0x00, DEVICE_CFG_DIR_WRITE, 0) {
        Ok(_) => print("[vmm_smoke] pt cfg off0 write NOT refused\n"),
        Err(code) => {
            print("[vmm_smoke] pt cfg write refused off=0x00 rc=");
            print_hex(code);
            print("\n");
        }
    }
    match door().device_cfg_read(0x1000) {
        Ok(_) => print("[vmm_smoke] pt cfg read 0x1000 NOT refused\n"),
        Err(code) => {
            print("[vmm_smoke] pt cfg read refused off=0x1000 rc=");
            print_hex(code);
            print("\n");
        }
    }

    // 33.3 (DQ-33-3/-4): the guest-advertised per-BAR extents. Each
    // mem BAR's advertisement is its OWN inventory window's extent
    // (contiguous phys siblings don't merge — 33.4) — EXCEPT the
    // curated set, which stays unassigned (declared_len 0 → reads 0,
    // writes drop `Excised`).
    // I/O BARs advertise nothing; the shadow serves them read-only.
    let mut declared_len = [0u32; BAR_COUNT];
    for bar in 0..BAR_COUNT {
        let Ok(lo) = door().device_cfg_read(0x10 + 4 * bar as u16) else {
            continue;
        };
        if lo == 0 || lo & 1 != 0 {
            continue; // absent or I/O — nothing advertised
        }
        if PT_CURATED_BARS >> bar & 1 != 0 {
            continue; // authored-but-curated: guest sees unassigned
        }
        let base = if (lo >> 1) & 3 == 2 && bar + 1 < BAR_COUNT {
            let Ok(hi) = door().device_cfg_read(0x14 + 4 * bar as u16) else {
                continue;
            };
            (u64::from(hi) << 32) | u64::from(lo & !0xF)
        } else {
            u64::from(lo & !0xF)
        };
        // The BAR's advertised extent is its OWN inventory window's
        // length — the phys-contiguity walk stops there, not at the
        // first gap: on this topology BAR3 abuts BAR0's end, so an
        // unbounded run would merge a curated sibling's pages into the
        // guest-visible extent (33.4).
        let mut pages = 0u32;
        // 33.6 (n-33-4): the inventory lookup is fail-CLOSED — a
        // decoded base with no authored window journals the miss and
        // advertises no extent (`u32::MAX` was a fail-open bound: it
        // bound every claimed window at/after `base` into the BAR's
        // advertised span, silently widening the claim on a stale or
        // foreign DDENV record).
        let Some(bound) = set().inventory_mmio[..set().inventory_mmio_count]
            .iter()
            .find(|m| m.phys_base == base)
            .map(|m| u32::try_from(m.len / 0x1000).unwrap_or(u32::MAX))
        else {
            print("[vmm_smoke] pt BAR");
            print_u64(bar as u64);
            print(" inventory miss base=0x");
            print_hex(base);
            print("\n");
            continue;
        };
        while pages < bound
            && set().windows[..set().window_count]
                .iter()
                .any(|w| w.phys_base == base + u64::from(pages) * 0x1000)
        {
            pages += 1;
        }
        declared_len[bar] = pages * 0x1000;
    }
    let built = match CfgShadow::build(door(), declared_len) {
        Ok(s) => s,
        Err(e) => {
            print("[vmm_smoke] pt shadow build FAILED ");
            print(shadow_err_name(e));
            print("\n");
            process_exit();
        }
    };
    unsafe { (*ptr::addr_of_mut!(PT_SHADOW)).write(built) };
    print("[vmm_smoke] pt cfg shadow built caps=");
    print_u64(shadow().capabilities().len() as u64);
    print(" hidden=");
    print_u64(shadow().hidden_caps().len() as u64);
    for &off in shadow().hidden_caps() {
        print(" excised@0x");
        print_hex(u64::from(off));
    }
    print(" authored=");
    for &(off, id) in shadow().authored_caps() {
        print("0x");
        print_hex(u64::from(off));
        print(":0x");
        print_hex(u64::from(id));
        print(" ");
    }
    print("msix=");
    print_u64(shadow().msix_cap().is_some() as u64);
    print(" intline=");
    print_u64(u64::from(shadow().interrupt_line()));
    print(" intpin=");
    print_u64(u64::from(shadow().interrupt_pin()));
    print("\n");
}

/// Phase C — VSPACE_MAP_FRAME of the claim IoMem (the real MMIO read)
/// + the GMEM_MAP_IOMEM typed refusals (pre-mirror, windows unmapped).
#[inline(never)]
fn iomem_phase(gmem_cptr: u64) {
    let rc = vspace_map_frame(set().windows[0].cap_slot, PT_MMIO_VADDR, FRAME_MAP_WRITE);
    if rc != 0 {
        leg_fail("vspace-map-iomem", rc);
    }
    print("[vmm_smoke] pt iomem vspace map ok phys=");
    print_hex(set().windows[0].phys_base);
    print("\n");
    let status = unsafe { rd32(PT_MMIO_VADDR + E1000_STATUS_OFF) };
    print("[vmm_smoke] pt iomem STATUS=");
    print_hex(u64::from(status));
    print("\n");

    // EXEC refused: the UC-leaf path never grants X.
    match door().gmem_map_iomem(
        set().windows[0].cap_slot,
        PT_REFUSE_GPA_A,
        GMAP_PERM_READ | GMAP_PERM_WRITE | GMAP_PERM_EXEC,
    ) {
        Ok(()) => {
            let _ = gmem_unmap(gmem_cptr, PT_REFUSE_GPA_A);
            print("[vmm_smoke] pt gmem_map_iomem exec NOT refused\n");
        }
        Err(code) => {
            print("[vmm_smoke] pt gmem_map_iomem refused exec rc=");
            print_hex(code);
            print("\n");
        }
    }
    // Non-IoMem cap refused: a plain Frame carries the wrong cap type.
    copy_frame(PT_TMP_FRAME_SLOT, SCRATCH_FRAME_SLOT, "copy-tmp");
    match door().gmem_map_iomem(PT_TMP_FRAME_SLOT, PT_REFUSE_GPA_A, GMAP_RW) {
        Ok(()) => {
            let _ = gmem_unmap(gmem_cptr, PT_REFUSE_GPA_A);
            print("[vmm_smoke] pt gmem_map_iomem non-iomem NOT refused\n");
        }
        Err(code) => {
            print("[vmm_smoke] pt gmem_map_iomem refused non-iomem rc=");
            print_hex(code);
            print("\n");
        }
    }
    // Foreign-root IoMem is structurally unreachable in-domain — the
    // claim mints caller-root-owned caps only, and §1.4 blocks the
    // transfer. Recorded verbatim, never claimed (r32_1 host pins hold
    // that gate).
    print("[vmm_smoke] pt gmem_map_iomem foreign-window UNREACHABLE (own-root caps only)\n");
}

/// Phase D — BAR mirror: guest BAR0 write → per-page GMEM_MAP_IOMEM,
/// then the same-hpa exclusivity refusal.
#[inline(never)]
fn mirror_phase() {
    // BarMirror copies the window slice at construction — no borrow
    // outlives the call.
    let built = BarMirror::new(shadow(), &set().windows[..set().window_count]);
    unsafe { (*ptr::addr_of_mut!(PT_MIRROR)).write(built) };
    let aperture = Aperture {
        lo: PT_APERTURE_LO,
        hi: PT_APERTURE_HI,
    };
    match shadow().write(door(), 0x10, 4, PT_MIRROR_GPA as u32) {
        Ok(v) => {
            print("[vmm_smoke] pt shadow bar0 write verdict=");
            print(verdict_name(v));
            print("\n");
        }
        Err(e) => {
            print("[vmm_smoke] pt shadow bar0 write FAILED ");
            print(shadow_err_name(e));
            print("\n");
            process_exit();
        }
    }
    match mirror().program(door(), 0, PT_MIRROR_GPA, aperture) {
        Ok(()) => {
            let leaves = mirror().page_count(0);
            print("[vmm_smoke] pt mirror bar0 mapped leaves=");
            print_u64(leaves as u64);
            print(" gpa=");
            print_hex(PT_MIRROR_GPA);
            print("\n");
            for i in 0..leaves {
                if book()
                    .note_iomem_map(PT_MIRROR_GPA + (i as u64) * 0x1000)
                    .is_err()
                {
                    print("[vmm_smoke] pt book note_iomem FAIL\n");
                    process_exit();
                }
            }
        }
        Err(e) => {
            print("[vmm_smoke] pt mirror program FAILED ");
            print(mirror_err_name(e));
            print("\n");
            process_exit();
        }
    }
    // Exclusivity: the same IoMem page at a second GPA must refuse —
    // the kernel's all-gmems hpa scan catches it (P32-R7).
    match door().gmem_map_iomem(set().windows[0].cap_slot, PT_REFUSE_GPA_B, GMAP_RW) {
        Ok(()) => {
            let _ = gmem_unmap(door().gmem, PT_REFUSE_GPA_B);
            print("[vmm_smoke] pt gmem_map_iomem exclusive NOT refused\n");
        }
        Err(code) => {
            print("[vmm_smoke] pt gmem_map_iomem refused exclusive rc=");
            print_hex(code);
            print("\n");
        }
    }
}

/// Phase E — DMA domain: create + identity IOVA maps + the attach
/// attempt on the tagged-inert handle (P32-R9 refusal, verbatim).
#[inline(never)]
fn dma_phase(gmem_cptr: u64) {
    copy_frame(PT_DMA_FRAME0_SLOT, BLOB_FRAME_SLOT, "copy-dma0");
    copy_frame(PT_DMA_FRAME1_SLOT, SCRATCH_FRAME_SLOT, "copy-dma1");
    for (i, (gpa, slot)) in [
        (PT_RAM_GPA0, PT_DMA_FRAME0_SLOT),
        (PT_RAM_GPA1, PT_DMA_FRAME1_SLOT),
    ]
    .iter()
    .enumerate()
    {
        if let Err(code) = gmem_map(gmem_cptr, *slot, *gpa, GMAP_PERM_READ | GMAP_PERM_WRITE) {
            leg_fail(if i == 0 { "gmem-map-ram0" } else { "gmem-map-ram1" }, code);
        }
        if book().note_gmem_map(*gpa).is_err() {
            print("[vmm_smoke] pt book note_gmem FAIL\n");
            process_exit();
        }
        print("[vmm_smoke] pt gmem_map ram gpa=");
        print_hex(*gpa);
        print(" ok\n");
    }
    let Some(dma_auth) = set().dma_authority else {
        leg_fail("no-dma-authority", 0);
    };
    match door().dma_domain_create(dma_auth) {
        Ok(domain_cptr) => {
            print("[vmm_smoke] pt dma domain created cptr=");
            print_u64(domain_cptr);
            print("\n");
        }
        Err(code) => leg_fail("dma-domain-create", code),
    }
    for (gpa, slot) in [
        (PT_RAM_GPA0, PT_DMA_FRAME0_SLOT),
        (PT_RAM_GPA1, PT_DMA_FRAME1_SLOT),
    ] {
        match book().dma_map(door(), PT_DMA_DOMAIN_SLOT, gpa, slot, 0x1000, GMAP_RW) {
            Ok(()) => {
                print("[vmm_smoke] pt dma_map iova=gpa ok gpa=");
                print_hex(gpa);
                print("\n");
            }
            Err(e) => {
                print("[vmm_smoke] pt dma_map FAILED ");
                print(book_err_name(e));
                print("\n");
                process_exit();
            }
        }
    }
    match dma_domain_getfault(PT_DMA_DOMAIN_SLOT) {
        Ok((reason, iova, id)) => {
            print("[vmm_smoke] pt dma fault recorded reason=");
            print_u64(reason);
            print(" iova=");
            print_hex(iova);
            print(" id=");
            print_u64(id);
            print("\n");
        }
        Err(_) => print("[vmm_smoke] pt dma getfault none\n"),
    }
    match book().attach(door(), PT_DMA_DOMAIN_SLOT, set().device_handle) {
        Ok(()) => print("[vmm_smoke] pt attach COMMITTED (unexpected)\n"),
        Err(e) => {
            print("[vmm_smoke] pt attach refused ");
            print(book_err_name(e));
            if let BookError::Door { code } = e {
                print(" rc=");
                print_hex(code);
            }
            print("\n");
        }
    }
    // 33.4 (DQ-33-5(b)) / 35.3 (DQ-35-4(a)): the ptvblk variant's
    // vblk legs — the claim's handle is a WORKING VirtioDevice cap
    // (not the e1000's tagged-inert encoding), so every door runs the
    // real gates. Under 35.3 the legs reorder per the ruled drain
    // fixture: gen-1 DRIVES the PHASE4-held capless binding live
    // (the G3-canonical window + the queue arm — `entry.iommu_domain`
    // still stamps did 2 pre-attach) and never attaches — the arc's
    // anchor-revoke must find the binding live so the gen-2 claim's
    // attach (choreo_phase) is the live drain leg. Issued directly on
    // the door, outside the book: `attached` stays the e1000's shape
    // and the teardown order stays byte-identical. Never a leg
    // failure — every outcome is recorded verbatim.
    if let Some(v) = *vblk() {
        vblk_live(v);
    }
}

/// 35.3 (DQ-35-4(a)): drive the PHASE4-held capless binding live via
/// the claim's working handle, exactly as the native consumer would
/// — `SYS_VIRTIO_DMA_MAP` lands the claim-authorized window on the
/// held domain-2 SLPT and `SYS_VIRTIO_SETUP_QUEUE` arms the doorbell
/// surface. The binding then outlives the claim's own anchor-revoke
/// claimless (cap death releases only the mint latch — `queue_armed`
/// / `iommu_domain` / the recorded window are kernel-side state), so
/// the gen-2 claim's attach is the drain leg. Verdicts verbatim.
#[inline(never)]
fn vblk_live(v: DdenvDevice) {
    let handle = u64::from(v.handle_slot);
    copy_frame(PT_LIVE_FRAME_SLOT, SCRATCH_FRAME_SLOT, "copy-live");
    let rc = vspace_map_frame(PT_LIVE_FRAME_SLOT, PT_LIVE_VADDR, FRAME_MAP_WRITE);
    if rc != 0 {
        print("[vmm_smoke] pt vblk live vspace map refused rc=");
        print_hex(rc);
        print("\n");
        return;
    }
    match virtio_dma_map(handle, PT_LIVE_VADDR, PT_LIVE_LEN, PT_LIVE_PERMS) {
        Ok(iova) => {
            print("[vmm_smoke] pt vblk live map iova=");
            print_hex(iova);
            print("\n");
        }
        Err(()) => {
            print("[vmm_smoke] pt vblk live map refused\n");
            return;
        }
    }
    match virtio_setup_queue(
        handle,
        0,
        PT_LIVE_QUEUE_SIZE,
        PT_LIVE_VADDR + PT_LIVE_OFF_DESC,
        PT_LIVE_VADDR + PT_LIVE_OFF_AVAIL,
        PT_LIVE_VADDR + PT_LIVE_OFF_USED,
    ) {
        Ok(_) => print("[vmm_smoke] pt vblk live armed\n"),
        Err(()) => print("[vmm_smoke] pt vblk live arm refused\n"),
    }
}

/// 35.3 (DQ-35-4(a)): the re-provision arc's vmm half — the fresh
/// (gen-2) claim's attach is the live-held drain leg: the gen-1
/// claim was anchor-revoked while its PHASE4-held binding was live,
/// so this attach runs `drain_held_binding` on the genuinely live
/// capless binding (`[P35-DRAIN]` → `pt vblk attach=Ok`, or the
/// typed refusal verbatim). The gen-1 domain cap died with the
/// e1000 claim anchor (a CDT child of the claim authority), so the
/// leg re-mints the domain on the gen-2 authority and re-maps the
/// RAM frames — the quiesce milestone's "device attached, domain
/// mapped" posture — before attach → quiesce → detach.
#[inline(never)]
fn vblk_arc(v: DdenvDevice) {
    let Some(dma_auth) = set().dma_authority else {
        print("[vmm_smoke] pt vblk gen2 no authority\n");
        return;
    };
    match door().dma_domain_create(dma_auth) {
        Ok(cptr) => {
            print("[vmm_smoke] pt vblk gen2 domain cptr=");
            print_u64(cptr);
            print("\n");
        }
        Err(code) => {
            print("[vmm_smoke] pt vblk gen2 domain refused rc=");
            print_hex(code);
            print("\n");
            return;
        }
    }
    // The gen-1 teardown's `F@0x74/0x75` steps freed the leg's frame
    // copies — re-mint them on the same source frames before mapping.
    copy_frame(PT_DMA_FRAME0_SLOT, BLOB_FRAME_SLOT, "copy-dma0");
    copy_frame(PT_DMA_FRAME1_SLOT, SCRATCH_FRAME_SLOT, "copy-dma1");
    for (gpa, slot) in [
        (PT_RAM_GPA0, PT_DMA_FRAME0_SLOT),
        (PT_RAM_GPA1, PT_DMA_FRAME1_SLOT),
    ] {
        match door().dma_map(PT_DMA_DOMAIN_SLOT, gpa, slot, 0x1000, GMAP_RW) {
            Ok(()) => {
                print("[vmm_smoke] pt vblk gen2 dma_map iova=");
                print_hex(gpa);
                print(" ok\n");
            }
            Err(code) => {
                print("[vmm_smoke] pt vblk gen2 dma_map refused rc=");
                print_hex(code);
                print("\n");
                vblk_arc_settle();
                return;
            }
        }
    }
    let handle = u64::from(v.handle_slot);
    match door().dma_attach(PT_DMA_DOMAIN_SLOT, handle) {
        Ok(()) => {
            print("[vmm_smoke] pt vblk attach=Ok\n");
            match door().dma_quiesce(PT_DMA_DOMAIN_SLOT) {
                Ok(()) => print("[vmm_smoke] pt vblk quiesce=Ok\n"),
                Err(code) => {
                    print("[vmm_smoke] pt vblk quiesce refused rc=");
                    print_hex(code);
                    print("\n");
                }
            }
            match door().dma_detach(PT_DMA_DOMAIN_SLOT, handle) {
                Ok(()) => print("[vmm_smoke] pt vblk detach=Ok\n"),
                Err(code) => {
                    print("[vmm_smoke] pt vblk detach refused rc=");
                    print_hex(code);
                    print("\n");
                }
            }
        }
        Err(code) => {
            print("[vmm_smoke] pt vblk attach refused rc=");
            print_hex(code);
            print("\n");
        }
    }
    vblk_arc_settle();
}

/// 35.3: leave the re-minted domain Quiesced on every posture — the
/// cspace destroy at `SYS_PROCESS_EXIT` refuses a non-Quiesced domain
/// (`DmaDomain not quiesced`), so the arc's tail must not strand a
/// Created/Active domain on the vmm's cnode. On the attach=Ok path
/// the milestone's own quiesce+detach already landed Quiesced and
/// this is an idempotent no-op; on a refusal it is the settle leg.
#[inline(never)]
fn vblk_arc_settle() {
    match door().dma_quiesce(PT_DMA_DOMAIN_SLOT) {
        Ok(()) => print("[vmm_smoke] pt vblk gen2 quiesce=Ok\n"),
        Err(code) => {
            print("[vmm_smoke] pt vblk gen2 quiesce refused rc=");
            print_hex(code);
            print("\n");
        }
    }
}

/// 37.2 (the TCG containment milestone): the forced-fault leg on a
/// live-attached domain — a second arc on the same gen-2 claim, kept
/// separate so the 35.3 lifecycle arc above stays byte-identical.
/// Mint → `dma_map` ×2 → the capless arm edge cell (the queue armed
/// at the bogus IOVA while the device still sits on the blocked
/// domain — the record drains unresolved and the unfaulted domain's
/// GETFAULT reads `u64::MAX`) → `attach=Ok` → the milestone arm:
/// queue 0 re-armed at `PT_FAULT_IOVA` (outside every mapped window
/// and the aperture, so a plain translation fault is what records)
/// → `SYS_VIRTIO_NOTIFY` → QEMU's device DMA-reads → FRCD →
/// `SYS_DMA_DOMAIN_GETFAULT` (its own door-boundary drain) → the
/// typed record verbatim (`pt fault recorded reason=… iova=… id=…`
/// beside the `[P37-FAULT]` delivered chain) → the re-fault cell on
/// the quarantined domain → the gen-2 teardown legs (the
/// A-16-5 gate: `Quarantined` + `containment_confirmed` is
/// reclaim-eligible verbatim). Every outcome is recorded verbatim —
/// never a leg failure.
#[inline(never)]
fn vblk_fault_arc(v: DdenvDevice) {
    let Some(dma_auth) = set().dma_authority else {
        print("[vmm_smoke] pt fault no authority\n");
        return;
    };
    match dma_domain_create(dma_auth, ROOT_CN_SLOT, PT_FAULT_DOMAIN_SLOT) {
        Ok(_) => {
            print("[vmm_smoke] pt fault domain cptr=");
            print_u64(PT_FAULT_DOMAIN_SLOT);
            print("\n");
        }
        Err(code) => {
            print("[vmm_smoke] pt fault domain refused rc=");
            print_hex(code);
            print("\n");
            return;
        }
    }
    for (gpa, slot) in [
        (PT_RAM_GPA0, PT_DMA_FRAME0_SLOT),
        (PT_RAM_GPA1, PT_DMA_FRAME1_SLOT),
    ] {
        match door().dma_map(PT_FAULT_DOMAIN_SLOT, gpa, slot, 0x1000, GMAP_RW) {
            Ok(()) => {
                print("[vmm_smoke] pt fault dma_map iova=");
                print_hex(gpa);
                print(" ok\n");
            }
            Err(code) => {
                print("[vmm_smoke] pt fault dma_map refused rc=");
                print_hex(code);
                print("\n");
                vblk_fault_arc_settle();
                return;
            }
        }
    }
    let handle = u64::from(v.handle_slot);
    // Edge cell 1 — the same arm *before* attach: the device is still
    // on the blocked domain, so a recorded fault resolves no DID and
    // drains `unresolved` verbatim; the domain's own unfaulted
    // GETFAULT is the `u64::MAX` none-verdict (edge cell 3).
    vblk_fault_arm(handle, "preattach armed");
    let _ = virtio_notify(handle, 0);
    vblk_fault_getfault("preattach");
    match door().dma_attach(PT_FAULT_DOMAIN_SLOT, handle) {
        Ok(()) => print("[vmm_smoke] pt fault attach=Ok\n"),
        Err(code) => {
            // intremap=0 lands here verbatim — the §5.1 IR gate
            // refuses pre-drain; the leg exits cleanly on the settle.
            print("[vmm_smoke] pt fault attach refused rc=");
            print_hex(code);
            print("\n");
            vblk_fault_arc_settle();
            return;
        }
    }
    // The milestone arm — the same queue shape on the live-attached
    // domain; the doorbell makes QEMU's device DMA-read the bogus
    // ring, the translation fault records on the domain's DID.
    vblk_fault_arm(handle, "armed");
    let _ = virtio_notify(handle, 0);
    vblk_fault_getfault("recorded");
    // Edge cell 2 — a second doorbell on the quarantined domain: the
    // context is dead, so whatever the door records is verbatim.
    let _ = virtio_notify(handle, 0);
    vblk_fault_getfault("refault");
    // Gen-2 teardown — quiesce on `Quarantined` refuses typed
    // (`DmaDomain not quiesceable`); the detach + settle legs print
    // their own verdicts; the confirmed-Quarantined domain reclaims
    // through A-16-5 at the domain teardown.
    match door().dma_quiesce(PT_FAULT_DOMAIN_SLOT) {
        Ok(()) => print("[vmm_smoke] pt fault quiesce=Ok\n"),
        Err(code) => {
            print("[vmm_smoke] pt fault quiesce refused rc=");
            print_hex(code);
            print("\n");
        }
    }
    match door().dma_detach(PT_FAULT_DOMAIN_SLOT, handle) {
        Ok(()) => print("[vmm_smoke] pt fault detach=Ok\n"),
        Err(code) => {
            print("[vmm_smoke] pt fault detach refused rc=");
            print_hex(code);
            print("\n");
        }
    }
    vblk_fault_arc_settle();
}

/// 37.2: arm queue 0 at the bogus IOVA — raw `SYS_VIRTIO_SETUP_QUEUE`
/// args verbatim, no door vetting (`TRANSLATION_LOGGED` is already
/// set from the live-drive arm, so the epilogue short-circuits the
/// translation probe). `tag` is the full event name — `preattach
/// armed` for the capless arm, `armed` for the milestone arm.
#[inline(never)]
fn vblk_fault_arm(handle: u64, tag: &str) {
    match virtio_setup_queue(
        handle,
        0,
        PT_LIVE_QUEUE_SIZE,
        PT_FAULT_IOVA + PT_LIVE_OFF_DESC,
        PT_FAULT_IOVA + PT_LIVE_OFF_AVAIL,
        PT_FAULT_IOVA + PT_LIVE_OFF_USED,
    ) {
        Ok(_) => {
            print("[vmm_smoke] pt fault ");
            print(tag);
            print(" bogus=");
            print_hex(PT_FAULT_IOVA);
            print("\n");
        }
        Err(()) => {
            print("[vmm_smoke] pt fault ");
            print(tag);
            print(" refused\n");
        }
    }
}

/// 37.2: `SYS_DMA_DOMAIN_GETFAULT` on the fault domain — the call is
/// its own drain boundary (the door drains before answering), so the
/// typed record it returns is the verdict verbatim. QEMU 6.2 services
/// the doorbell from the virtio bottom-half — the FRCD record lands
/// asynchronously after the notify's MMIO write returns — so the call
/// polls the door a bounded number of times with a yield between,
/// printing every attempt verbatim: whatever the door last answered
/// is the evidence.
#[inline(never)]
fn vblk_fault_getfault(tag: &str) {
    for _ in 0..8 {
        match dma_domain_getfault(PT_FAULT_DOMAIN_SLOT) {
            Ok((reason, iova, id)) => {
                print("[vmm_smoke] pt fault ");
                print(tag);
                print(" reason=");
                print_u64(reason);
                print(" iova=");
                print_hex(iova);
                print(" id=");
                print_u64(id);
                print("\n");
                return;
            }
            Err(_) => {
                print("[vmm_smoke] pt fault ");
                print(tag);
                print(" none\n");
            }
        }
        yield_now();
    }
}

/// 37.2: leave the fault domain reclaim-eligible on every posture —
/// on the milestone path it is `Quarantined` + `containment_confirmed`
/// (eligible verbatim through A-16-5 and the quiesce refusal is the
/// typed wedge); on every earlier exit it is Created/Active and the
/// quiesce lands `Quiesced`.
#[inline(never)]
fn vblk_fault_arc_settle() {
    match door().dma_quiesce(PT_FAULT_DOMAIN_SLOT) {
        Ok(()) => print("[vmm_smoke] pt fault settle quiesce=Ok\n"),
        Err(code) => {
            print("[vmm_smoke] pt fault settle quiesce refused rc=");
            print_hex(code);
            print("\n");
        }
    }
}

// ── 36.3 (A-36-2, ABI row 77): the `SYS_INTERRUPT_MSI_BIND` leg ─────
//
// The verbatim refusal matrix rides the e1000's tagged-inert handle
// (DMAR-joined record declares `PciMsi` — kind-level pass): under
// intremap=0 / a missing covering unit the door refuses by name;
// under intremap=1 the mint lands and the kernel journal prints
// `IRTE authored … index … vector …`, the IRQ_ACK arm re-arms the
// binding, and a duplicate (claim, index) bind refuses verbatim.
// The ptvblk half adds the DQ-36-7(a) stretch: the authored
// remappable pair is written into the real MSI-X table through the
// claim's IoMem window and the armed queue's doorbell rung — the
// bound notification's badge, if QEMU ever delivers it, lands in the
// choreo's accumulated `i2d_seen` (MSI-X Enable/Function-Mask sit
// above the cfg door's PCI_COMMAND reach, so non-firing is the
// documented floor — recorded verbatim, never fabricated).
static mut PT_MSI_MINTED: u8 = 0;

fn msi_minted() -> u8 {
    unsafe { *ptr::addr_of!(PT_MSI_MINTED) }
}
fn msi_mark_minted(bit: u8) {
    unsafe {
        let slot = ptr::addr_of_mut!(PT_MSI_MINTED);
        *slot |= bit;
    }
}

#[inline(never)]
fn msi_phase() {
    let handle = set().device_handle;
    match msi_dev().bind(door(), 0, PT_I2D_SLOT, PT_MSI_BADGE_E1000, PT_MSI_CAP_SLOT) {
        Ok((addr, data)) => {
            msi_mark_minted(1);
            print("[vmm_smoke] pt msi e1000 bound addr=");
            print_hex(u64::from(addr));
            print(" data=");
            print_hex(u64::from(data));
            print("\n");
            // SYS_IRQ_ACK on an MSI cap = re-arm of the binding slot.
            match msi_dev().ack(door(), 0) {
                Some(Ok(())) => print("[vmm_smoke] pt msi e1000 ack re-armed\n"),
                Some(Err(_)) | None => {
                    print("[vmm_smoke] pt msi e1000 ack refused\n");
                }
            }
            // The (claim, table_index) dedupe refusal, verbatim.
            match interrupt_msi_bind(
                handle,
                0,
                PT_I2D_SLOT,
                PT_MSI_BADGE_E1000,
                PT_MSI_CAP_DUP,
            ) {
                Ok(_) => print("[vmm_smoke] pt msi e1000 dup NOT refused\n"),
                Err(rc) => {
                    print("[vmm_smoke] pt msi e1000 dup refused rc=");
                    print_hex(rc);
                    print("\n");
                }
            }
            // 36.4: the authored cap serves the MSI program — the vmm
            // publishes the bound pair into the shadow's MSI fields
            // (guest writes land in the image — the door can't reach
            // the real cap registers) and the model records the guest
            // vector `notify` would inject.
            let _ = msi_dev().program(0, PT_MSI_GUEST_VEC);
            if let Some(&(cap, _)) = shadow()
                .authored_caps()
                .iter()
                .find(|&&(_, id)| id == 0x05)
            {
                let ctrl_dw = shadow().read(cap.into(), 4).unwrap_or(0);
                let data_off: u16 = if ctrl_dw & 0x0080_0000 != 0 { 12 } else { 8 };
                let v1 = shadow().write(door(), u16::from(cap) + 4, 4, addr);
                print("[vmm_smoke] pt msi e1000 cap addr write verdict=");
                match v1 {
                    Ok(v) => print(verdict_name(v)),
                    Err(_) => print("Err"),
                }
                print("\n");
                let v2 = shadow().write(
                    door(),
                    u16::from(cap) + data_off,
                    2,
                    u32::from(PT_MSI_GUEST_VEC),
                );
                print("[vmm_smoke] pt msi e1000 cap data write verdict=");
                match v2 {
                    Ok(v) => print(verdict_name(v)),
                    Err(_) => print("Err"),
                }
                print("\n");
            }
        }
        Err(e) => {
            print("[vmm_smoke] pt msi e1000 refused rc=");
            print_hex(msi_err_code(e));
            print("\n");
        }
    }
    if let Some(v) = *vblk() {
        msi_vblk(v);
    }
}

fn msi_err_code(e: MsiError) -> u64 {
    match e {
        MsiError::Bind { code } | MsiError::Ack { code } | MsiError::Inject { code } => code,
    }
}

/// The ptvblk half — the authored cap chain corroborate, then the
/// working handle's bind (index 1 = the queue vector), the MSI-X
/// table write, the bounded-door MSI-X arm (36.4), the doorbell
/// drive.
#[inline(never)]
fn msi_vblk(v: DdenvDevice) {
    let handle = u64::from(v.handle_slot);
    // The authored cap chain corroborate — the real chain walked
    // through the cfg door (36.4: cap 0x11 is reachable, not excised).
    let msix_off = vblk_cap_walk(handle);
    // A second door for the working handle — the model's verbs ride
    // the per-device door surface.
    let mut vdoor = RealDoor {
        device: handle,
        gmem: door().gmem,
        vm: door().vm,
        dma_slot: door().dma_slot,
    };
    match msi_dev().bind(&mut vdoor, 1, PT_I2D_SLOT, PT_MSI_BADGE_VBLK, PT_MSI_CAP_SLOT2) {
        Ok((addr, data)) => {
            msi_mark_minted(2);
            print("[vmm_smoke] pt msi vblk bound addr=");
            print_hex(u64::from(addr));
            print(" data=");
            print_hex(u64::from(data));
            print("\n");
            let _ = msi_dev().program(1, PT_MSI_GUEST_VEC);
            if let Some(msix_cap) = msix_off {
                msi_vblk_table_write(&v, handle, msix_cap, addr, data);
                // 36.4's committed arm: the bounded door write — the
                // MSI-X msg-ctrl dword's Enable + Function Mask.
                match vdoor.device_cfg_write_msix_mc(msix_cap, PT_MSIX_ARM) {
                    Ok(()) => {
                        let rb = device_cfg_read(handle, u64::from(msix_cap)).unwrap_or(0);
                        print("[vmm_smoke] pt msi vblk msix arm mc=");
                        print_hex(u64::from(PT_MSIX_ARM));
                        print(" readback=");
                        print_hex(u64::from(rb));
                        print("\n");
                    }
                    Err(rc) => {
                        print("[vmm_smoke] pt msi vblk msix arm refused rc=");
                        print_hex(rc);
                        print("\n");
                    }
                }
            }
            match virtio_notify(handle, 0) {
                Ok(()) => print("[vmm_smoke] pt msi vblk doorbell ok\n"),
                Err(()) => print("[vmm_smoke] pt msi vblk doorbell refused\n"),
            }
            // 36.8 (M-36-1 TCG leg): the parked sid-indexed IRTE's
            // armed probe — index = own sid into table entry 1, then
            // a queue-0 doorbell. Runs only when the MSI-X cap was
            // found (the table write needs it); a delivery's landing
            // on isr_253 is the kernel's one-shot journal line.
            if let Some(msix_cap) = msix_off {
                msi_vblk_parked_probe(&v, handle, msix_cap);
            }
        }
        Err(e) => {
            print("[vmm_smoke] pt msi vblk refused rc=");
            print_hex(msi_err_code(e));
            print("\n");
        }
    }
}

/// Walk the vblk function's real cap chain through the cfg door —
/// the authored-chain corroborate (36.4). Returns the MSI-X cap
/// offset (`None` on a read refusal or absent cap — verbatim either
/// way, never a leg failure).
#[inline(never)]
fn vblk_cap_walk(handle: u64) -> Option<u16> {
    let mut cap = match device_cfg_read(handle, 0x34) {
        Ok(dw) => (dw & 0xFF) as u8,
        Err(rc) => {
            print("[vmm_smoke] pt msi vblk cfg cap-ptr refused rc=");
            print_hex(rc);
            print("\n");
            return None;
        }
    };
    print("[vmm_smoke] pt msi vblk chain ");
    let mut msix_off: Option<u16> = None;
    for _ in 0..32 {
        if cap == 0 {
            break;
        }
        let off = u16::from(cap) & !3;
        let dw = match device_cfg_read(handle, u64::from(off)) {
            Ok(d) => d,
            Err(_) => break,
        };
        let shift = u32::from(cap & 3) * 8;
        let id = ((dw >> shift) & 0xFF) as u8;
        print("cap@");
        print_hex(u64::from(cap));
        print(":");
        print_hex(u64::from(id));
        print(" ");
        if id == 0x11 {
            msix_off = Some(u16::from(cap));
        }
        cap = ((dw >> (shift + 8)) & 0xFF) as u8;
    }
    print("\n");
    msix_off
}

/// Resolve the vblk MSI-X table page through the claim's IoMem
/// window and map it at `PT_MSIX_VADDR` — the shared walk both the
/// authored (36.4) and the parked-index (36.8) writes ride on.
/// `label` prefixes the verbatim refusal markers; `msix_cap` comes
/// from [`vblk_cap_walk`]. Returns the table's mapped base in vmm
/// space, `None` on any verbatim refusal.
#[inline(never)]
fn msix_table_map(v: &DdenvDevice, handle: u64, msix_cap: u16, label: &str) -> Option<u64> {
    // The map is VA-fixed — a second leg rides the existing mapping
    // verbatim rather than re-arming a `map refused` on the door's
    // already-mapped-VA check.
    let cached = unsafe { MSIX_TABLE_VADDR_CACHED };
    if cached != 0 {
        return Some(cached);
    }
    // MSI-X cap layout: byte0 id, byte1 next, bytes2-3 msg-ctrl,
    // dword+4 = table BIR+offset.
    let table_dw = match device_cfg_read(handle, u64::from(msix_cap) + 4) {
        Ok(d) => d,
        Err(rc) => {
            print("[vmm_smoke] pt msi vblk ");
            print(label);
            print(" table-dw refused rc=");
            print_hex(rc);
            print("\n");
            return None;
        }
    };
    let bir = table_dw & 7;
    let table_offset = table_dw & !7;
    if bir != 1 {
        print("[vmm_smoke] pt msi vblk ");
        print(label);
        print(" bir=");
        print_u64(u64::from(bir));
        print(" (fixture expects 1 — recorded verbatim)\n");
    }
    // The BAR dword for the table BAR — the claim's windows came from
    // the probed BAR extents, so the covering window's IoMem cap is
    // found by matching phys_base.
    let bar_reg = 0x10u16 + (bir as u16) * 4;
    let bar_base = match device_cfg_read(handle, u64::from(bar_reg)) {
        Ok(d) => u64::from(d & 0xFFFF_FFF0),
        Err(rc) => {
            print("[vmm_smoke] pt msi vblk ");
            print(label);
            print(" bar read refused rc=");
            print_hex(rc);
            print("\n");
            return None;
        }
    };
    let table_phys = bar_base + u64::from(table_offset);
    let page_phys = table_phys & !0xFFF;
    let count = (v.mmio_count as usize).min(v.mmio.len());
    let mut table_slot: Option<u64> = None;
    for w in v.mmio[..count].iter() {
        if w.cap_slot == DDENV_SLOT_NONE {
            continue;
        }
        if page_phys >= w.phys_base && page_phys < w.phys_base + w.len {
            table_slot = Some(u64::from(w.cap_slot) + (page_phys - w.phys_base) / 4096);
            break;
        }
    }
    let Some(slot) = table_slot else {
        print("[vmm_smoke] pt msi vblk ");
        print(label);
        print(" table unclaimed\n");
        return None;
    };
    let rc = vspace_map_frame(slot, PT_MSIX_VADDR, FRAME_MAP_WRITE);
    if rc != 0 {
        print("[vmm_smoke] pt msi vblk ");
        print(label);
        print(" map refused rc=");
        print_hex(rc);
        print("\n");
        return None;
    }
    let resolved = PT_MSIX_VADDR + (table_phys & 0xFFF);
    unsafe { MSIX_TABLE_VADDR_CACHED = resolved; }
    Some(resolved)
}

/// DQ-36-7(a): write the authored remappable `{addr, data}` into the
/// real MSI-X table entry through the claim's IoMem window —
/// `msix_cap` comes from [`vblk_cap_walk`]. The table's BAR is
/// located via `device_cfg_read` on the cap's BIR/offset — every
/// step's outcome is verbatim, a miss is never a leg failure.
#[inline(never)]
fn msi_vblk_table_write(v: &DdenvDevice, handle: u64, msix_cap: u16, addr: u32, data: u32) {
    let Some(table) = msix_table_map(v, handle, msix_cap, "msix") else {
        return;
    };
    // Entry 1 at table+16: {message_addr, message_data, vector_ctrl}.
    // vector_ctrl bit0 stays 0 (unmasked) — the cap-side arm rides
    // the bounded door write after this leg (36.4).
    let base = table + 16;
    unsafe {
        (base as *mut u32).write_volatile(addr);
        ((base + 4) as *mut u32).write_volatile(data);
        ((base + 8) as *mut u32).write_volatile(0);
    }
    let rd = unsafe { (base as *mut u32).read_volatile() };
    print("[vmm_smoke] pt msi vblk msix table[1] wrote addr=");
    print_hex(u64::from(addr));
    print(" data=");
    print_hex(u64::from(data));
    print(" readback=");
    print_hex(u64::from(rd));
    print("\n");
}

/// 36.8 (M-36-1 TCG leg): arm the parked sid-indexed attach IRTE the
/// way a guest would — one MMIO write of a remappable address whose
/// index equals the device's *own* sid into the passthrough MSI-X
/// table, then a queue notification to make the device write it.
/// `queue_msix_vector` (which the choreography never programs) is
/// bound to entry 1 through the virtio common-cfg window so the
/// doorbell's device-initiated write lands on the crafted index.
/// Whether TCG's vIOMMU delivers is QEMU's truth — recorded
/// verbatim either way: a delivery hits isr_253, which journals
/// `parked-irte delivery observed` once, EOIs, and returns.
#[inline(never)]
fn msi_vblk_parked_probe(v: &DdenvDevice, handle: u64, msix_cap: u16) {
    // sid = the requester-id the parked IRTE verifies (SVT=ALL/
    // SQ=FULL): namespace-0 device_id packs `bus<<16|dev<<11|fn<<8`
    // — shifting right 8 lands `bus<<8|dev<<3|fn`, the VT-d sid.
    let sid = ((v.device_id >> 8) & 0xFFFF) as u16;
    // The remappable message address a guest writes — the same layout
    // `kernel::iommu::intel_encoding::encode_remappable_msi_address`
    // emits (0xFEE-head, interrupt-format bit, index at [19:5]).
    let parked_addr = 0xFEE0_0000u32 | (((sid as u32) & 0x7FFF) << 5) | (1 << 4);
    print("[vmm_smoke] pt msi vblk parked probe sid=");
    print_hex(u64::from(sid));
    print(" addr=");
    print_hex(u64::from(parked_addr));
    print("\n");

    // The virtio common-cfg window: walk the vendor caps (id 0x09)
    // for cfg_type 1 — the bounded chain walk `vblk_cap_walk` runs,
    // quiet here (its chain print already fired; QEMU's caps are
    // dword-aligned, same idiom it uses).
    let mut common: Option<(u8, u32)> = None;
    let mut cap = match device_cfg_read(handle, 0x34) {
        Ok(dw) => (dw & 0xFF) as u8,
        Err(_) => {
            print("[vmm_smoke] pt msi vblk parked cap-ptr refused\n");
            return;
        }
    };
    for _ in 0..32 {
        if cap == 0 {
            break;
        }
        let off = u16::from(cap) & !3;
        let dw = match device_cfg_read(handle, u64::from(off)) {
            Ok(d) => d,
            Err(_) => break,
        };
        let shift = u32::from(cap & 3) * 8;
        let id = ((dw >> shift) & 0xFF) as u8;
        if id == 0x09 {
            // virtio vendor cap: cfg_type byte @ cap+3 (1 = common
            // cfg), bar byte @ cap+4, offset dword @ cap+8 — read
            // through the covering dwords, alignment-safe.
            let ct_off = u16::from(cap) + 3;
            let ct_dw = match device_cfg_read(handle, u64::from(ct_off) & !3) {
                Ok(d) => d,
                Err(_) => break,
            };
            let ct_shift = u32::from(ct_off & 3) * 8;
            if ((ct_dw >> ct_shift) & 0xFF) == 1 {
                let bar_dw = match device_cfg_read(handle, u64::from(off) + 4) {
                    Ok(d) => d,
                    Err(_) => break,
                };
                let off_lo = match device_cfg_read(handle, u64::from(off) + 8) {
                    Ok(d) => d,
                    Err(_) => break,
                };
                let off_hi = match device_cfg_read(handle, u64::from(off) + 12) {
                    Ok(d) => d,
                    Err(_) => break,
                };
                let bar = ((bar_dw >> shift) & 0xFF) as u8;
                let off_dw = if shift == 0 {
                    off_lo
                } else {
                    (off_lo >> shift) | (off_hi << (32 - shift))
                };
                common = Some((bar, off_dw));
                break;
            }
        }
        cap = ((dw >> (shift + 8)) & 0xFF) as u8;
    }
    let Some((bar, common_off)) = common else {
        print("[vmm_smoke] pt msi vblk parked commoncfg absent\n");
        return;
    };
    let bar_off = 0x10u16 + u16::from(bar) * 4;
    let bar_lo = match device_cfg_read(handle, u64::from(bar_off)) {
        Ok(d) => d,
        Err(rc) => {
            print("[vmm_smoke] pt msi vblk parked commoncfg bar refused rc=");
            print_hex(rc);
            print("\n");
            return;
        }
    };
    // 64-bit BAR (type bits [2:1] == 0b10): the high dword occupies
    // the NEXT BAR slot — assemble the full base, else the low
    // dword's base bits are the whole answer. QEMU hosts the virtio
    // common/isr/device-cfg/notify regions in a 64-bit BAR, so
    // skipping the high dword reads the page at phys 0 — declared
    // nowhere, `unclaimed` verbatim.
    let bar_base = if (bar_lo & 0x6) == 0x4 {
        let hi = device_cfg_read(handle, u64::from(bar_off) + 4).unwrap_or(0);
        (u64::from(bar_lo & 0xFFFF_FFF0)) | (u64::from(hi) << 32)
    } else {
        u64::from(bar_lo & 0xFFFF_FFF0)
    };
    let common_phys = bar_base + u64::from(common_off);
    let common_page = common_phys & !0xFFF;
    let count = (v.mmio_count as usize).min(v.mmio.len());
    let mut common_slot: Option<u64> = None;
    for w in v.mmio[..count].iter() {
        if w.cap_slot == DDENV_SLOT_NONE {
            continue;
        }
        if common_page >= w.phys_base && common_page < w.phys_base + w.len {
            common_slot = Some(u64::from(w.cap_slot) + (common_page - w.phys_base) / 4096);
            break;
        }
    }
    let Some(slot) = common_slot else {
        print("[vmm_smoke] pt msi vblk parked commoncfg unclaimed\n");
        return;
    };
    let rc = vspace_map_frame(slot, PT_MSIX_CFG_VADDR, FRAME_MAP_WRITE);
    if rc != 0 {
        print("[vmm_smoke] pt msi vblk parked commoncfg map refused rc=");
        print_hex(rc);
        print("\n");
        return;
    }
    let cfg = PT_MSIX_CFG_VADDR + (common_phys & 0xFFF);
    // common cfg layout: queue_select u16 @ +0x16, queue_msix_vector
    // u16 @ +0x1A. Bind queue 0 to table entry 1 (the vector the
    // doorbell below selects) — the write the authored arc never
    // made, verbatim readbacks.
    unsafe {
        ((cfg + 0x16) as *mut u16).write_volatile(0);
        ((cfg + 0x1A) as *mut u16).write_volatile(1);
    }
    let qsel = unsafe { ((cfg + 0x16) as *const u16).read_volatile() };
    let qmv = unsafe { ((cfg + 0x1A) as *const u16).read_volatile() };
    print("[vmm_smoke] pt msi vblk parked commoncfg bar=");
    print_u64(u64::from(bar));
    print(" off=");
    print_hex(u64::from(common_off));
    print(" qsel=");
    print_hex(u64::from(qsel));
    print(" qmv=");
    print_hex(u64::from(qmv));
    print("\n");

    // The armed write itself — overwrite entry 1's authored address
    // with the parked index (the table was just written above; the
    // device's next notification fires this entry's index).
    let Some(table) = msix_table_map(v, handle, msix_cap, "parked") else {
        return;
    };
    let base = table + 16;
    unsafe {
        (base as *mut u32).write_volatile(parked_addr);
        ((base + 4) as *mut u32).write_volatile(0);
        ((base + 8) as *mut u32).write_volatile(0);
    }
    let rd = unsafe { (base as *mut u32).read_volatile() };
    print("[vmm_smoke] pt msi vblk parked table[1] wrote addr=");
    print_hex(u64::from(parked_addr));
    print(" data=0x0 readback=");
    print_hex(u64::from(rd));
    print("\n");

    // The device-initiated write — queue 0's notification now fires
    // entry 1's crafted index (sid) → IRTE[sid] present+verified →
    // vector 253. The gate's journal is the kernel's verbatim answer.
    match virtio_notify(handle, 0) {
        Ok(()) => print("[vmm_smoke] pt msi vblk parked doorbell ok\n"),
        Err(()) => print("[vmm_smoke] pt msi vblk parked doorbell refused\n"),
    }
}

/// The choreo's tail verdict — the bound notifications' badge bits as
/// they landed (or not) in `i2d_seen`.
fn msi_verdict(i2d_seen: u64) {
    if msi_minted() == 0 {
        return;
    }
    print("[vmm_smoke] pt msi observed badges=");
    print_hex((i2d_seen >> 40) & 0x3);
    print("\n");
    // 36.4's notify half: a landed badge on a bound+programmed
    // route injects the guest vector into the VM — verbatim.
    let mut outcomes = [MsiNotifyOutcome::Unprogrammed { table_index: 0 };
        crate::pt::msi::MAX_MSI_ROUTES];
    match msi_dev().notify(
        door(),
        i2d_seen & (PT_MSI_BADGE_E1000 | PT_MSI_BADGE_VBLK),
        &mut outcomes,
    ) {
        Ok(n) => {
            for out in outcomes.iter().take(n) {
                match out {
                    MsiNotifyOutcome::Injected { table_index, vector } => {
                        print("[vmm_smoke] pt msi inject index=");
                        print_u64(*table_index);
                        print(" vector=");
                        print_hex(u64::from(*vector));
                        print("\n");
                    }
                    MsiNotifyOutcome::Unprogrammed { table_index } => {
                        print("[vmm_smoke] pt msi unprogrammed index=");
                        print_u64(*table_index);
                        print("\n");
                    }
                }
            }
        }
        Err(e) => {
            print("[vmm_smoke] pt msi inject refused rc=");
            print_hex(msi_err_code(e));
            print("\n");
        }
    }
    // Claim-death probe: a minted MSI cap is a CDT child of the
    // handle edge — the anchor sweep must have killed it.
    if msi_minted() & 1 != 0 {
        let dead = irq_ack(PT_MSI_CAP_SLOT).is_err();
        print("[vmm_smoke] pt msi cap dead=");
        print_u64(dead as u64);
        print("\n");
    }
    if msi_minted() & 2 != 0 {
        let dead = irq_ack(PT_MSI_CAP_SLOT2).is_err();
        print("[vmm_smoke] pt msi vblk cap dead=");
        print_u64(dead as u64);
        print("\n");
    }
}

/// Phase F — Interrupt leg: BIND on the authored line + the IOAPIC
/// notify/EOI chain through the real notification object.
#[inline(never)]
fn irq_phase() {
    let Some(irq) = set().irq else {
        print("[vmm_smoke] pt irq leg skipped (no authored line)\n");
        return;
    };
    copy_frame(PT_IOAPIC_FRAME_SLOT, BLOB_FRAME_SLOT, "copy-ioapic");
    let rc = vspace_map_frame(PT_IOAPIC_FRAME_SLOT, PT_IOAPIC_VADDR, FRAME_MAP_WRITE);
    if rc != 0 {
        leg_fail("vspace-map-ioapic", rc);
    }
    let page = unsafe { &mut *(PT_IOAPIC_VADDR as *mut [u8; ioapic::PAGE_BYTES]) };
    page.fill(0);
    unsafe { (*ptr::addr_of_mut!(PT_IOAPIC)).write(IoApic::new()) };
    match ioapic_dev().bind(door(), irq.cap_slot, irq.line, PT_I2D_SLOT, PT_IRQ_BADGE) {
        Ok(()) => {
            print("[vmm_smoke] pt irq bound line=");
            print_u64(u64::from(irq.line));
            print(" pin=");
            print_u64(u64::from(ioapic_dev().bound_pin()));
            print("\n");
        }
        Err(e) => {
            print("[vmm_smoke] pt irq bind FAILED ");
            print(inject_err_name(e));
            print("\n");
            process_exit();
        }
    }
    // RTE: pin=line, fixed delivery, level-triggered, vector 0x50,
    // physical dest 0 — written to the flat register file page.
    let rte_lo: u32 = u32::from(PT_IRQ_VECTOR) | (1 << 15); // level=1, fixed, unmasked
    if ioapic::program_rte(page, ioapic_dev().bound_pin(), rte_lo, 0).is_err() {
        print("[vmm_smoke] pt ioapic program_rte FAILED\n");
        process_exit();
    }
    match ioapic_dev().notify(door(), page) {
        Ok(NotifyOutcome::Injected { pin, vector }) => {
            print("[vmm_smoke] pt ioapic injected pin=");
            print_u64(u64::from(pin));
            print(" vector=");
            print_hex(u64::from(vector));
            print("\n");
        }
        Ok(other) => {
            print("[vmm_smoke] pt ioapic notify outcome=");
            print(match other {
                NotifyOutcome::Unbound => "unbound",
                NotifyOutcome::Masked { .. } => "masked",
                NotifyOutcome::Coalesced { .. } => "coalesced",
                NotifyOutcome::UnsupportedDelivery { .. } => "unsupported-delivery",
                NotifyOutcome::LogicalDest { .. } => "logical-dest",
                NotifyOutcome::BogusVector { .. } => "bogus-vector",
                NotifyOutcome::Injected { .. } => "injected",
            });
            print("\n");
        }
        Err(e) => {
            print("[vmm_smoke] pt ioapic notify FAILED ");
            print(inject_err_name(e));
            print("\n");
            process_exit();
        }
    }
    match ioapic_dev().notify(door(), page) {
        Ok(NotifyOutcome::Coalesced { .. }) => {
            print("[vmm_smoke] pt ioapic second notify coalesced\n")
        }
        _ => print("[vmm_smoke] pt ioapic second notify NOT coalesced\n"),
    }
    match ioapic_dev().eoi(door(), page, PT_IRQ_VECTOR) {
        Ok(EoiOutcome::Acked { pins }) => {
            print("[vmm_smoke] pt ioapic eoi acked pins=");
            print_hex(u64::from(pins));
            print("\n");
        }
        _ => print("[vmm_smoke] pt ioapic eoi NOT acked\n"),
    }
    match ioapic_dev().notify(door(), page) {
        Ok(NotifyOutcome::Injected { .. }) => {
            print("[vmm_smoke] pt ioapic re-inject ok\n")
        }
        _ => print("[vmm_smoke] pt ioapic re-inject NOT delivered\n"),
    }
    // ── 36.5 (A-36-3) authored-trigger legs ────────────────────────
    // n-32-1's conventions keyed on the authored trigger mode: a masked
    // level assert latches `pend` and delivers on the next unmasked
    // notify; a masked edge assert drops outright. The guest surface is
    // unchanged — these legs re-program the same pin's RTE.
    // 1. Drain the re-inject's in-flight bit so the masked legs start
    //    clean (irr set → the assert would report Coalesced).
    match ioapic_dev().eoi(door(), page, PT_IRQ_VECTOR) {
        Ok(EoiOutcome::Acked { .. }) => {}
        _ => print("[vmm_smoke] pt ioapic authored drain eoi NOT acked\n"),
    }
    // 2. Masked level RTE (authored INTx shape): assert while masked →
    //    Masked, pend latched.
    let level_masked: u32 = u32::from(PT_IRQ_VECTOR) | (1 << 15) | (1 << 16);
    if ioapic::program_rte(page, ioapic_dev().bound_pin(), level_masked, 0).is_err() {
        leg_fail("ioapic-program-masked-level", 0);
    }
    let masked_outcome = ioapic_dev().notify(door(), page);
    match masked_outcome {
        Ok(NotifyOutcome::Masked { .. }) => {
            print("[vmm_smoke] pt ioapic authored masked-level pended pend=");
            print_hex(u64::from(ioapic_dev().pending()));
            print("\n");
        }
        _ => print("[vmm_smoke] pt ioapic authored masked-level NOT masked\n"),
    }
    // 3. Unmask (level RTE): the pended assertion delivers on the next
    //    notify — level self-heals on re-assert, no fresh device action.
    let level_open: u32 = u32::from(PT_IRQ_VECTOR) | (1 << 15);
    if ioapic::program_rte(page, ioapic_dev().bound_pin(), level_open, 0).is_err() {
        leg_fail("ioapic-program-level", 0);
    }
    match ioapic_dev().notify(door(), page) {
        Ok(NotifyOutcome::Injected { .. }) => {
            print("[vmm_smoke] pt ioapic authored masked-level delivered pend=");
            print_hex(u64::from(ioapic_dev().pending()));
            print("\n");
        }
        _ => print("[vmm_smoke] pt ioapic authored masked-level NOT delivered\n"),
    }
    match ioapic_dev().eoi(door(), page, PT_IRQ_VECTOR) {
        Ok(EoiOutcome::Acked { .. }) => {}
        _ => print("[vmm_smoke] pt ioapic authored level eoi NOT acked\n"),
    }
    // 4. Masked edge RTE (ISA-style authored shape): assert while
    //    masked → Masked, nothing latched — n-32-1's drop convention.
    let edge_masked: u32 = u32::from(PT_IRQ_VECTOR) | (1 << 16);
    if ioapic::program_rte(page, ioapic_dev().bound_pin(), edge_masked, 0).is_err() {
        leg_fail("ioapic-program-masked-edge", 0);
    }
    match ioapic_dev().notify(door(), page) {
        Ok(NotifyOutcome::Masked { .. }) => {
            print("[vmm_smoke] pt ioapic authored masked-edge dropped pend=");
            print_hex(u64::from(ioapic_dev().pending()));
            print("\n");
        }
        _ => print("[vmm_smoke] pt ioapic authored masked-edge NOT masked\n"),
    }
    // 5. Unmasked edge: a fresh assert injects per notify (no pend, no
    //    in-flight) — the authored-edge delivery arm.
    let edge_open: u32 = u32::from(PT_IRQ_VECTOR);
    if ioapic::program_rte(page, ioapic_dev().bound_pin(), edge_open, 0).is_err() {
        leg_fail("ioapic-program-edge", 0);
    }
    match ioapic_dev().notify(door(), page) {
        Ok(NotifyOutcome::Injected { .. }) => {
            print("[vmm_smoke] pt ioapic authored edge re-assert injected\n")
        }
        _ => print("[vmm_smoke] pt ioapic authored edge re-assert NOT delivered\n"),
    }
}

/// Phase G — the model's ordered teardown plan over the real doors.
#[inline(never)]
fn teardown_phase() {
    // The book's sets are borrowed for the TearInput but `run` needs
    // `&mut book` for the order witness — take copies (PageSet is Copy).
    let (ram_set, iomem_set, dma_set) = {
        let (r, i, d) = book().sets();
        (*r, *i, *d)
    };
    let frames = [PT_DMA_FRAME0_SLOT, PT_DMA_FRAME1_SLOT, PT_IOAPIC_FRAME_SLOT];
    let input = teardown::TearInput {
        domain: Some(PT_DMA_DOMAIN_SLOT),
        attached: book().attached(),
        device: set().device_handle,
        dma: &dma_set,
        iomem: &iomem_set,
        ram: &ram_set,
        frames: &frames,
        anchor: None, // init-owned — the choreo owns the revoke
    };
    let built = match teardown::plan(&input) {
        Ok(p) => p,
        Err(e) => {
            print("[vmm_smoke] pt teardown plan FAILED ");
            print(tear_err_name(e));
            print("\n");
            process_exit();
        }
    };
    unsafe { (*ptr::addr_of_mut!(PT_PLAN)).write(built) };
    print("[vmm_smoke] pt teardown plan steps=");
    print_u64(plan().steps().len() as u64);
    print("\n");
    match teardown::run(door(), plan(), Some(book())) {
        Ok(()) => print("[vmm_smoke] pt teardown run ok\n"),
        Err(e) => {
            print("[vmm_smoke] pt teardown run FAILED ");
            print(tear_err_name(e));
            print("\n");
            process_exit();
        }
    }
    // 32.6: echo the order witness on one line — the kernel prints
    // these doors only on refusal, so without it the stream shows the
    // plan's arity but not the observed intra-sequence order.
    // (D=DMA_UNMAP I=GMEM_UNMAP-IoMem R=GMEM_UNMAP-RAM F=frame free
    // A=anchor revoke; quiesce/detach are unwitnessed control legs.)
    print("[vmm_smoke] pt teardown order=");
    for (i, (phase, addr)) in book().order_log().iter().enumerate() {
        if i > 0 {
            print(",");
        }
        print(match *phase {
            0 => "D",
            1 => "I",
            2 => "R",
            3 => "F",
            _ => "A",
        });
        print("@");
        print_hex(*addr);
    }
    print("\n");
}

/// Phase H — GCP-6 handshake: anchor revoke (init-side) → cap-death
/// probes → gen-2 re-claim → fresh-cap probes.
#[inline(never)]
fn choreo_phase(gmem_cptr: u64) {
    signal(PT_D2I_SLOT, PT_D2I_LEGS_DONE);
    print("[vmm_smoke] pt legs done\n");
    let mut i2d_seen: u64 = 0;
    while i2d_seen & PT_I2D_REVOKED == 0 {
        i2d_seen |= wait(PT_I2D_SLOT);
    }
    // Death probes: every claim cap must be refused now.
    let cfg_dead = device_cfg_read(set().device_handle, 0x00).is_err();
    let irq_dead = set()
        .irq
        .map(|irq| irq_ack(irq.cap_slot).is_err())
        .unwrap_or(true);
    let iomem_dead = gmem_map_iomem(
        gmem_cptr,
        set().windows[0].cap_slot,
        0x0900_0000,
        GMAP_RW,
    )
    .is_err();
    if cfg_dead && irq_dead && iomem_dead {
        print("[vmm_smoke] pt caps dead (cfg+irq+iomem refused)\n");
    } else {
        print("[vmm_smoke] pt cap death INCOMPLETE cfg=");
        print_u64(cfg_dead as u64);
        print(" irq=");
        print_u64(irq_dead as u64);
        print(" iomem=");
        print_u64(iomem_dead as u64);
        print("\n");
    }
    // 35.3 (DQ-35-4(a)): under ptvblk the choreo also drops the vblk
    // claim's anchor — the verbatim probe proves the gen-1 handle is
    // dead while the PHASE4-held binding it drove stays live
    // claimless (the drain cell's ruled posture).
    if let Some(v) = *vblk() {
        if virtio_get_status(u64::from(v.handle_slot)).is_err() {
            print("[vmm_smoke] pt vblk gen1 handle dead\n");
        } else {
            print("[vmm_smoke] pt vblk gen1 handle LIVE post-revoke\n");
        }
    }
    signal(PT_D2I_SLOT, PT_D2I_DEATH_OK);
    while i2d_seen & PT_I2D_RECLAIMED == 0 {
        i2d_seen |= wait(PT_I2D_SLOT);
    }
    let gen2 = (i2d_seen >> PT_GEN_SHIFT) as u32;
    if gen2 == 0 || gen2 == set().generation {
        print("[vmm_smoke] pt gen2 BAD generation\n");
        process_exit();
    }
    // Gen-2 probes: the re-claimed window's caps answer the real doors.
    match device_cfg_read(set().device_handle, 0x00) {
        Ok(dword) if dword == 0x10d3_8086 => {}
        _ => {
            print("[vmm_smoke] pt gen2 cfg read FAILED\n");
            process_exit();
        }
    }
    let rc = vspace_map_frame(set().windows[0].cap_slot, PT_MMIO_VADDR_GEN2, FRAME_MAP_WRITE);
    if rc != 0 {
        leg_fail("gen2-vspace-map", rc);
    }
    let status2 = unsafe { rd32(PT_MMIO_VADDR_GEN2 + E1000_STATUS_OFF) };
    print("[vmm_smoke] pt gen2 caps live gen=");
    print_u64(u64::from(gen2));
    print(" STATUS=");
    print_hex(u64::from(status2));
    print("\n");
    // 35.3 (DQ-35-4(a)): the vblk re-provision arc's vmm half — the
    // fresh claim's attach drains the still-live held binding, then
    // the quiesce/detach legs land the milestone on the gen-2 domain.
    if let Some(v) = *vblk() {
        vblk_arc(v);
        // 37.2: the TCG containment milestone — the forced-fault leg
        // rides the same gen-2 claim on its own domain arc so the
        // 35.3 lifecycle arc above stays byte-identical.
        vblk_fault_arc(v);
    }
    msi_verdict(i2d_seen);
    signal(PT_D2I_SLOT, PT_D2I_GEN2_OK);
    print("[vmm_smoke] pt leg complete\n");
}

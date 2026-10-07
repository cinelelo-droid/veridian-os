//! Phase 32.4 -- the pt profile's TCG leg driver.
//!
//! Self-detected, not feature-gated: `run` reads this domain's DDENV
//! page and fires only when the e1000 PCI endpoint claim is present
//! (the init `pt` feature arms the vmm spec's second request --
//! ns=`DEVICE_NS_PCI_BDF`, record_id `0x1000`). Under every other
//! profile the entry is absent and `run` returns silently -- a non-pt
//! run emits zero pt output, so its byte stream is unchanged.
//!
//! The legs drive the pt model (`crate::pt` -- the 32.3 cfgshadow /
//! barmirror / ioapic / bookkeep / teardown set) through [`RealDoor`],
//! the thin libveridian shim the model's `PtDoor` trait was written
//! against: every model verb issues exactly one real syscall door on
//! the live claim caps, so the serial log records the kernel's own
//! answers under TCG. `unsafe` is used only where the task forces it --
//! the DDENV dereference and the volatile MMIO reads (the `pt/` model
//! itself stays `forbid(unsafe_code)`).
//!
//! Child-CNode layout for the pt claim (spec `base_slot` 40), 33.3
//! program (DQ-33-3): `IoMem@40..` -- ONE cap per PAGE of every declared
//! window (the e1000 record carries BAR0 32 + BAR1 32 + BAR3 4 = 68
//! pages → `IoMem@40..107`), then `Interrupt`, `Authority(DEVICE_DMA)`,
//! and the tagged-inert device handle -- claim window `40..110`.
//! **33.4 (DQ-33-5(b)):** the spec's doorbell/leg slots relocate above
//! the grown window -- I2D@112, D2I@113, notch@114 (unused),
//! DmaDomain@115, DMA frames@116/117, IOAPIC frame@118, scratch@119 --
//! and the `ptvblk` profile adds a THIRD claim: the virtio-blk endpoint
//! record (00:03.0, id `0x1800`) at base_slot 120. That claim mints a
//! WORKING `VirtioDevice` handle (the claim↔handoff join), so its
//! `SYS_DMA_ATTACH_DEVICE` reaches the real §5.1/§6.5 gates -- the
//! door's verdict is the evidence, recorded verbatim either way. Under
//! plain `pt` the 0x1800 DDENV entry is absent and the vblk legs stay
//! silent; `pt`'s byte stream is unchanged.
//!
//! 35.3 (DQ-35-4(a)): under `ptvblk` the vblk legs become the
//! live-held drain cell -- gen-1 drives the PHASE4 capless binding
//! live via the claim's working handle (the claim-authorized window
//! maps onto held domain-2 + the queue arm) and never attaches, the
//! choreo's anchor-revoke drops the claim while the binding is live,
//! and the fresh gen-2 claim's attach is the drain leg -- `pt vblk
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
use crate::pt::cfgshadow::{CfgShadow, ShadowError, WriteVerdict, BAR_COUNT, SLOT_COUNT};
use crate::pt::ioapic::{self, EoiOutcome, IoApic, NotifyOutcome};
use crate::pt::msi::{Msi, MsiError, NotifyOutcome as MsiNotifyOutcome};
use crate::pt::teardown;
use crate::pt::{
    chunk_covering, for_each_chunk, ClaimSet, ClaimedIrq, ClaimedWindow,
    InventoryMmio, PtDoor, GMAP_RW, INVENTORY_MAX_MMIO, MAX_CLAIM_WINDOWS,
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
    process_exit, signal, virtio_dma_map, virtio_dma_unmap, virtio_get_status, virtio_notify,
    virtio_setup_queue, vm_inject_interrupt, vspace_map_frame, wait, yield_now,
};
use libveridian::{
    DEVICE_CFG_DIR_WRITE, FRAME_MAP_WRITE, GMAP_PERM_EXEC, GMAP_PERM_READ,
    GMAP_PERM_WRITE, SYS_ERR_RECLAIM_RETAINED,
};

/// Choreo doorbells (the spec's `DomainSyncNotifs` child slots -- the
/// claim window itself occupies 40..110, the spec's `base_slot` = 40).
///
/// The I2D object doubles as the IRQ leg's bind target: the model's
/// `IoApic::bind` only wires the kernel-side IRQ→notification
/// association (`notify` drives `vm_inject`, never `signal`), and the
/// choreo waits mask their own bits, so the leg badge can never alias
/// a choreo word. This is the only notification cap the domain owns.
///
/// 33.4 relocation (the lane precondition): the 33.3-grown claim
/// window swallowed the old band -- the doorbells and every leg slot
/// move above 110. 114 stays the unused notch (the old
/// Notification@50's successor); the ptvblk vblk claim follows at
/// 120.
const PT_I2D_SLOT: u64 = 112;
/// IPC-FASE4: kept for the contract map — the unbadged pair mint
/// still lands at 113; the leg only signals via the badged copies.
#[allow(dead_code)]
const PT_D2I_SLOT: u64 = 113;
/// IPC-FASE4 (badge-authenticated signals): the loader mints a badged
/// copy of the D2I doorbell per stage word at `PT_D2I_SIG_BASE + i`
/// (`badge = 1 << i`) — the doorbells hold no GRANT (door-8-r1), so
/// each word rides its own cap. The window sits inside the 127..135
/// leg band's free notches, below the ptgpu claim windows (136+).
const PT_D2I_SIG_BASE: u64 = 133;
const PT_D2I_LEGS_DONE_SLOT: u64 = PT_D2I_SIG_BASE;
const PT_D2I_DEATH_OK_SLOT: u64 = PT_D2I_SIG_BASE + 1;
const PT_D2I_GEN2_OK_SLOT: u64 = PT_D2I_SIG_BASE + 2;
/// The leg's own slot landings — above the claim window.
///
/// The domain untyped is a bump allocator already watermark-exhausted
/// by the §8c window mints (revoke cannot lower a watermark), so no
/// fresh retype can succeed here. The leg instead `cnode_copy`s the
/// already-minted blob/scratch Frame caps into its own slots -- copies
/// are cap-space edits, not untyped draws -- and reuses slot 112 (above)
/// as the bind target. `dma_domain_create` mints the domain cap
/// kernel-side; the only fresh object the leg ever needed.
const PT_DMA_DOMAIN_SLOT: u64 = 115;
const PT_DMA_FRAME0_SLOT: u64 = 116;
const PT_DMA_FRAME1_SLOT: u64 = 117;
const PT_IOAPIC_FRAME_SLOT: u64 = 118;
const PT_TMP_FRAME_SLOT: u64 = 119;
/// 35.3 (DQ-35-4(a)): the live leg's own slot -- the free notch
/// between the grown claim window (40..110) and the relocated
/// doorbells (112/113).
const PT_LIVE_FRAME_SLOT: u64 = 111;
/// 36.3 (A-36-2 / row 77): the MSI leg's own slots -- above every
/// claim window (the ptvblk vblk window ends at 126); the door
/// mints the singleton `Interrupt` caps here.
const PT_MSI_CAP_SLOT: u64 = 130;
const PT_MSI_CAP_SLOT2: u64 = 131;
const PT_MSI_CAP_DUP: u64 = 132;
/// Notification badges the MSI deliveries assert -- outside every
/// choreo word (REVOKED/RECLAIMED/… live below bit 8) so a real MSI
/// can never alias the handshake, same discipline as the ioapic leg.
const PT_MSI_BADGE_E1000: u64 = 1 << 40;
const PT_MSI_BADGE_VBLK: u64 = 1 << 41;
/// 38.2: the ptgpu devices' delivery badges -- one per claimed device,
/// same outside-the-choreo-word discipline.
const PT_MSI_BADGE_GPU: u64 = 1 << 42;
const PT_MSI_BADGE_KBD: u64 = 1 << 43;
const PT_MSI_BADGE_TBL: u64 = 1 << 44;
/// vmm-side vaddr the vblk MSI-X table page is mapped at.
const PT_MSIX_VADDR: u64 = 0x4003_0000;
/// vmm-side vaddr the vblk virtio common-cfg page is mapped at
/// (36.8's parked-IRTE probe -- the `queue_msix_vector` write lives
/// there).
const PT_MSIX_CFG_VADDR: u64 = 0x4004_0000;
/// The resolved MSI-X table VA once mapped -- the map is VA-fixed,
/// and the door refuses a duplicate VA map, so a second leg rides
/// the existing mapping verbatim (36.8's parked-IRTE probe runs
/// after the authored write).
static mut MSIX_TABLE_VADDR_CACHED: u64 = 0;
/// 36.4: the guest vector the legs record through `Msi::program` --
/// what a guest driver would have written into the entry's data
/// field; `notify` injects it (never the IRTE's kernel vector).
const PT_MSI_GUEST_VEC: u8 = 0x60;
/// The MSI-X arm write's value -- Enable set, Function Mask clear
/// (dword bits 31/30 = `MSIX_MSG_CTRL_DOOR_MASK`'s two bits).
const PT_MSIX_ARM: u32 = 0x8000_0000;
/// The drain cell's live-drive constants -- mirrored verbatim from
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
/// 41-ev: the unmap→re-claim arc's never-mapped edge IOVA -- one
/// page above the live window on domain 2 (no record covers it).
const PT_EV_STALE_IOVA: u64 = PT_LIVE_VADDR + PT_LIVE_LEN;
/// 37.2 (the TCG containment milestone): the forced-fault leg's own
/// domain slot -- above the vblk claim window (`120..127` exclusive)
/// and clear of the MSI cap band (130..132).
const PT_FAULT_DOMAIN_SLOT: u64 = 127;
/// 39.6 (the lifecycle fault-injection campaign): the re-provision
/// cell's own domain slot -- the free notch between the fault domain
/// (127) and the MSI cap band (130..132).
const PT_FAULT2_DOMAIN_SLOT: u64 = 128;

/// 38.2 (row 38.2(iii)): the ptgpu variant's own leg band -- above the
/// ptgpu claim windows (gpu `136..144`, kbd `144..151`, tbl
/// `152..159`) and clear of the MSI cap band (160..166). Domain caps
/// land at the domain slots (the door mints them kernel-side), the
/// DMA staging frames ride `cnode_copy` aliases of the blob/scratch
/// frames -- the same discipline as the e1000 leg's 115..119 band.
const PTGPU_GPU_DOMAIN_SLOT: u64 = 167;
const PTGPU_GPU_FRAME0_SLOT: u64 = 168;
const PTGPU_GPU_FRAME1_SLOT: u64 = 169;
const PTGPU_GPU_FRAME2_SLOT: u64 = 170;
const PTGPU_KBD_DOMAIN_SLOT: u64 = 171;
const PTGPU_KBD_FRAME0_SLOT: u64 = 172;
const PTGPU_KBD_FRAME1_SLOT: u64 = 173;
const PTGPU_KBD_FRAME2_SLOT: u64 = 174;
const PTGPU_TBL_DOMAIN_SLOT: u64 = 175;
const PTGPU_TBL_FRAME0_SLOT: u64 = 176;
const PTGPU_TBL_FRAME1_SLOT: u64 = 177;
const PTGPU_TBL_FRAME2_SLOT: u64 = 178;
/// The MSI bind band for the ptgpu devices -- the GPU's authored
/// vectors=3 surface binds every table entry (slots 160/161/162),
/// each input device binds its two (163/164, 165/166).
const PTGPU_MSI_SLOT_GPU0: u64 = 160;
const PTGPU_MSI_SLOT_KBD0: u64 = 163;
const PTGPU_MSI_SLOT_TBL0: u64 = 165;
/// The bogus queue base -- outside every window the fault domain maps
/// (`PT_RAM_GPA0`/`PT_RAM_GPA1`), outside the aperture's named range
/// (`PT_APERTURE_LO..HI`), and outside the live-drive IOVA -- so a
/// plain translation fault, not a hole-in-window, is what records.
const PT_FAULT_IOVA: u64 = 0x0840_0000;
/// Root-CNode cptr (radix-0 self root) -- the `cnode_copy` destination.
const ROOT_CN_SLOT: u64 = 0;
/// `main`'s backing frames -- unmapped from gmem by §8 before the leg
/// runs, so their caps are free to alias.
const BLOB_FRAME_SLOT: u64 = 2;
const SCRATCH_FRAME_SLOT: u64 = 3;

// Stage bits -- mirrored verbatim from `init/src/loader.rs` (the pt
// choreo arm). D2I is vmm→init; I2D is init→vmm.
#[allow(dead_code)] // IPC-FASE4: word mirror — delivered via badged caps
const PT_D2I_LEGS_DONE: u64 = 1 << 0;
#[allow(dead_code)]
const PT_D2I_DEATH_OK: u64 = 1 << 1;
#[allow(dead_code)]
const PT_D2I_GEN2_OK: u64 = 1 << 2;
const PT_I2D_REVOKED: u64 = 1 << 0;
const PT_I2D_RECLAIMED: u64 = 1 << 1;
/// Bits 8.. of the RECLAIMED signal carry the new generation.
const PT_GEN_SHIFT: u64 = 8;

/// Own-vspace staging addresses for the direct-MMIO read and the
/// IOAPIC page -- disjoint from `main`'s STAGE_VADDR band.
const PT_MMIO_VADDR: u64 = 0x0000_5000_0000_0000;
const PT_MMIO_VADDR_GEN2: u64 = PT_MMIO_VADDR + 0x1000;
const PT_IOAPIC_VADDR: u64 = 0x0000_5000_0002_0000;

/// Guest-physical band for the pt legs -- clear of the 30.2 bulk window
/// at 0x4000_0000 (<= ~1 Ki pages ~= 4 MiB) and of the blob/scratch GPAs.
const PT_RAM_GPA0: u64 = 0x0800_0000;
const PT_RAM_GPA1: u64 = 0x0800_1000;
/// Guest MMIO aperture the BAR mirror validates against -- 33.4: sized
/// to the real BAR0 extent (33.3's real-extent advert is 128 KiB = 32
/// pages → `lo + 0x20000`); the grown mirror's leaves land inside it.
const PT_APERTURE_LO: u64 = 0x0800_4000;
const PT_APERTURE_HI: u64 = 0x0802_4000;
/// GPA the shadow's BAR0 write programs -- start of the aperture.
const PT_MIRROR_GPA: u64 = PT_APERTURE_LO;
/// GPAs used by the typed-refusal legs (each refused before install).
const PT_REFUSE_GPA_A: u64 = 0x0800_8000;
const PT_REFUSE_GPA_B: u64 = 0x0800_9000;
/// Curated BAR slots (DQ-33-4): BAR1 (second memory window) and BAR3
/// (the MSI-X window BAR) stay authored in the record but read
/// unassigned to the guest -- an advertised-but-unserveable BAR would
/// wedge the driver on unmapped pages; an unassigned one it simply
/// skips.
const PT_CURATED_BARS: u32 = (1 << 1) | (1 << 3);

/// The e1000's `STATUS` register offset inside BAR0 (82574-family).
const E1000_STATUS_OFF: u64 = 0x08;

/// IRQ-notification badge the ioapic legs bind with. F-DOOR-8
/// (door-8): the bound line is a second writer on the i2d word, so
/// its badge must stay disjoint from the choreo protocol band
/// (bits 0..7), the packed generation fields (8..39), and the MSI
/// badges (40..44) -- the pre-door-8 `0x32` collided with
/// `PT_I2D_RECLAIMED` (bit 1) and could latch it early.
const PT_IRQ_BADGE: u64 = 1 << 45;
/// The INTx vector the leg's RTE programs (≥0x10, fixed delivery).
const PT_IRQ_VECTOR: u8 = 0x50;

/// The thin runtime shim the pt model's `PtDoor` binds against -- each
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
        MirrorError::ExtentMismatch { .. } => "ExtentMismatch",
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

/// `cnode_copy` an existing Frame cap into a leg slot -- the only
/// object-acquisition path the exhausted untyped leaves open.
fn copy_frame(slot: u64, src: u64, tag: &str) {
    if let Err(rc) = cnode_copy(src, ROOT_CN_SLOT, slot) {
        leg_fail(tag, rc);
    }
}

/// Volatile 32-bit read at `vaddr` -- the MMIO door's consumer side.
/// SAFETY: caller guarantees the page is mapped (IoMem UC leaf) at
/// `vaddr` and `vaddr + 4` stays inside it.
unsafe fn rd32(vaddr: u64) -> u32 {
    unsafe { ptr::read_volatile(vaddr as *const u32) }
}

// The domain's TCB stack is init-provisioned at a handful of pages --
// the pt model's structures (PtBook's three 64-entry page sets, the
// CfgShadow image, the TearPlan step array) overflow it outright
// (PF-EMERG on the first frame push -- the debug-boot lesson). They
// live in bss instead; the leg is single-threaded and runs once.
static mut PT_BOOK: MaybeUninit<PtBook> = MaybeUninit::uninit();
static mut PT_SHADOW: MaybeUninit<CfgShadow> = MaybeUninit::uninit();
static mut PT_MIRROR: MaybeUninit<BarMirror> = MaybeUninit::uninit();
static mut PT_IOAPIC: MaybeUninit<IoApic> = MaybeUninit::uninit();
static mut PT_MSI: MaybeUninit<Msi> = MaybeUninit::uninit();
static mut PT_PLAN: MaybeUninit<teardown::TearPlan> = MaybeUninit::uninit();


static mut PT_DOOR: MaybeUninit<RealDoor> = MaybeUninit::uninit();
static mut PT_SET: MaybeUninit<ClaimSet> = MaybeUninit::uninit();
/// 33.4 (DQ-33-5(b)): the ptvblk profile's second DDENV entry -- the
/// vmm's own claim on the virtio-blk endpoint record (0x1800). `None`
/// under plain `pt`: the entry is absent and every vblk leg stays
/// silent.
static mut PT_VBLK: MaybeUninit<Option<DdenvDevice>> = MaybeUninit::uninit();
/// 38.2: the ptgpu variant's three claims -- the gpu + the two input
/// endpoint records' DDENV corroborations, `None` under every other
/// profile (all ptgpu legs stay silent). The devices' working set
/// rides the e1000 leg's dead statics -- PT_BOOK/PT_SHADOW/PT_MIRROR
/// are re-`write`n per device (the e1000's own arc finished before
/// this phase runs), so the ptgpu legs add no fat-structure bss.
static mut PTGPU_DEVS: MaybeUninit<[Option<DdenvDevice>; 3]> = MaybeUninit::uninit();
/// The per-device claim set + door -- small structures the legs
/// rebuild per device (the fat sets stay borrowed).
static mut PT_DEV_SET: MaybeUninit<ClaimSet> = MaybeUninit::uninit();
static mut PT_DEV_DOOR: MaybeUninit<RealDoor> = MaybeUninit::uninit();

/// 38.2: the per-device arc constants -- the marker tag (`""` for the
/// e1000, `gpu` / `inp kbd` / `inp tab` for the ptgpu set), the DDENV
/// record id the spec requests, the leg-band slots above (domain +
/// staging frames + MSI bind slots), the guest-physical staging (two
/// RAM pages + the aperture each mirror programs into + the
/// refuse-leg GPAs), and the vmm-side VAs the vspace/iomem/table
/// legs map at. The e1000 rides the same descriptor + the same
/// shared legs -- its legs were the ptgpu legs' byte-identical shape
/// already; `E1000_DESC` carries the e1000-specific values (single
/// mirrored BAR0, the STATUS read, the curated mask, the
/// commit-is-anomaly attach verdict, fatal leg semantics).
struct PtGpuDesc {
    tag: &'static str,
    record_id: u64,
    dma_slot: u64,
    frame_slots: [u64; 3],
    /// The cap-walk marker label -- `{tag} msi` -- so the chain line
    /// reads `pt {tag} msi chain cap@…:…` verbatim.
    msi_label: &'static str,
    msi_slot0: u64,
    msi_badge: u64,
    ram_gpa: [u64; 2],
    aperture: Aperture,
    /// (bar index, gpa) pairs the mirror legs program -- BAR1 (mem32)
    /// at the aperture's head, BAR4 (mem64 prefetchable) one page up.
    /// The e1000 mirrors BAR0 only.
    mirror_bars: [(u8, u64); 2],
    mirror_bar_count: u8,
    /// The frames the teardown leg frees -- the e1000's list is its
    /// DMA pair + the ioapic page (the iomem-leg scratch copy isn't
    /// booked); the ptgpu devices free their own three slots.
    teardown_frames: [u64; 3],
    /// GPA the typed-refusal probes target (exec / non-iomem).
    refuse_gpa: u64,
    /// GPA the same-hpa exclusivity probe targets (the e1000 keeps
    /// its gen-1 A/B pair; the ptgpu devices reuse `refuse_gpa`).
    refuse_gpa2: u64,
    mmio_vaddr: u64,
    gen2_vaddr: u64,
    msix_vaddr: u64,
    /// The mapped-read's line label + register offset -- `iomem
    /// STATUS=` at the e1000's status register, `iomem read=` at the
    /// virtio devices' first dword.
    iomem_label: &'static str,
    iomem_off: u64,
    /// dword0's real-device check: vendor match plus (when set) a
    /// device-id match earns `real_suffix`; anything else prints
    /// `UNEXPECTED`.
    expected_vid: u16,
    expected_did: Option<u16>,
    real_suffix: &'static str,
    /// BAR bitmask the authored shadow keeps curated (unassigned) --
    /// the e1000's curated set; zero for the virtio devices.
    curated_mask: u32,
    /// Attach success form: the e1000's tagged-inert handle may
    /// never commit (prints `attach COMMITTED (unexpected)`); a
    /// virtio device reports `attach=Ok`.
    attach_ok_verdict: bool,
    /// Leg-semantics flag: the e1000's legs leg_fail/process_exit on
    /// a refused verdict; the ptgpu legs record the verdict and move
    /// on (the runner holds the full matrix).
    fatal: bool,
}

/// The e1000 arc's descriptor -- same legs, gen-1 values.
const E1000_DESC: PtGpuDesc = PtGpuDesc {
    tag: "",
    record_id: 0x1000,
    dma_slot: PT_DMA_DOMAIN_SLOT,
    frame_slots: [
        PT_DMA_FRAME0_SLOT,
        PT_DMA_FRAME1_SLOT,
        PT_TMP_FRAME_SLOT,
    ],
    msi_label: "msi",
        msi_slot0: 0,
    msi_badge: 0,
    ram_gpa: [PT_RAM_GPA0, PT_RAM_GPA1],
    aperture: Aperture {
        lo: PT_APERTURE_LO,
        hi: PT_APERTURE_HI,
    },
    mirror_bars: [(0, PT_MIRROR_GPA), (0, 0)],
    mirror_bar_count: 1,
    teardown_frames: [
        PT_DMA_FRAME0_SLOT,
        PT_DMA_FRAME1_SLOT,
        PT_IOAPIC_FRAME_SLOT,
    ],
    refuse_gpa: PT_REFUSE_GPA_A,
    refuse_gpa2: PT_REFUSE_GPA_B,
    mmio_vaddr: PT_MMIO_VADDR,
    gen2_vaddr: 0,
    msix_vaddr: 0,
    iomem_label: "iomem STATUS=",
    iomem_off: E1000_STATUS_OFF,
    expected_vid: 0x8086,
    expected_did: Some(0x10d3),
    real_suffix: " (e1000 real)\n",
    curated_mask: PT_CURATED_BARS,
    attach_ok_verdict: false,
    fatal: true,
};

const PTGPU_DEVICES: [PtGpuDesc; 3] = [
    PtGpuDesc {
        tag: "gpu",
        record_id: 0x2000,
        dma_slot: PTGPU_GPU_DOMAIN_SLOT,
        frame_slots: [
            PTGPU_GPU_FRAME0_SLOT,
            PTGPU_GPU_FRAME1_SLOT,
            PTGPU_GPU_FRAME2_SLOT,
        ],
        msi_label: "gpu msi",
        msi_slot0: PTGPU_MSI_SLOT_GPU0,
        msi_badge: PT_MSI_BADGE_GPU,
        ram_gpa: [0x0810_0000, 0x0810_1000],
        aperture: Aperture {
            lo: 0x0820_0000,
            hi: 0x0820_8000,
        },
        mirror_bars: [(1, 0x0820_0000), (4, 0x0820_1000)],
        mirror_bar_count: 2,
        teardown_frames: [
            PTGPU_GPU_FRAME0_SLOT,
            PTGPU_GPU_FRAME1_SLOT,
            PTGPU_GPU_FRAME2_SLOT,
        ],
        refuse_gpa: 0x0820_7000,
        refuse_gpa2: 0x0820_7000,
        mmio_vaddr: 0x0000_5000_1000_0000,
        gen2_vaddr: 0x0000_5000_1000_1000,
        msix_vaddr: 0x4005_0000,
        iomem_label: "iomem read=",
        iomem_off: 0,
        expected_vid: 0x1af4,
        expected_did: None,
        real_suffix: " (virtio real)\n",
        curated_mask: 0,
        attach_ok_verdict: true,
        fatal: false,
    },
    PtGpuDesc {
        tag: "inp kbd",
        record_id: 0x2800,
        dma_slot: PTGPU_KBD_DOMAIN_SLOT,
        frame_slots: [
            PTGPU_KBD_FRAME0_SLOT,
            PTGPU_KBD_FRAME1_SLOT,
            PTGPU_KBD_FRAME2_SLOT,
        ],
        msi_label: "inp kbd msi",
        msi_slot0: PTGPU_MSI_SLOT_KBD0,
        msi_badge: PT_MSI_BADGE_KBD,
        ram_gpa: [0x0810_2000, 0x0810_3000],
        aperture: Aperture {
            lo: 0x0820_8000,
            hi: 0x0821_0000,
        },
        mirror_bars: [(1, 0x0820_8000), (4, 0x0820_9000)],
        mirror_bar_count: 2,
        teardown_frames: [
            PTGPU_KBD_FRAME0_SLOT,
            PTGPU_KBD_FRAME1_SLOT,
            PTGPU_KBD_FRAME2_SLOT,
        ],
        refuse_gpa: 0x0820_f000,
        refuse_gpa2: 0x0820_f000,
        mmio_vaddr: 0x0000_5000_2000_0000,
        gen2_vaddr: 0x0000_5000_2000_1000,
        msix_vaddr: 0x4007_0000,
        iomem_label: "iomem read=",
        iomem_off: 0,
        expected_vid: 0x1af4,
        expected_did: None,
        real_suffix: " (virtio real)\n",
        curated_mask: 0,
        attach_ok_verdict: true,
        fatal: false,
    },
    PtGpuDesc {
        tag: "inp tab",
        record_id: 0x3000,
        dma_slot: PTGPU_TBL_DOMAIN_SLOT,
        frame_slots: [
            PTGPU_TBL_FRAME0_SLOT,
            PTGPU_TBL_FRAME1_SLOT,
            PTGPU_TBL_FRAME2_SLOT,
        ],
        msi_label: "inp tab msi",
        msi_slot0: PTGPU_MSI_SLOT_TBL0,
        msi_badge: PT_MSI_BADGE_TBL,
        ram_gpa: [0x0810_4000, 0x0810_5000],
        aperture: Aperture {
            lo: 0x0821_0000,
            hi: 0x0821_8000,
        },
        mirror_bars: [(1, 0x0821_0000), (4, 0x0821_1000)],
        mirror_bar_count: 2,
        teardown_frames: [
            PTGPU_TBL_FRAME0_SLOT,
            PTGPU_TBL_FRAME1_SLOT,
            PTGPU_TBL_FRAME2_SLOT,
        ],
        refuse_gpa: 0x0821_7000,
        refuse_gpa2: 0x0821_7000,
        mmio_vaddr: 0x0000_5000_3000_0000,
        gen2_vaddr: 0x0000_5000_3000_1000,
        msix_vaddr: 0x4009_0000,
        iomem_label: "iomem read=",
        iomem_off: 0,
        expected_vid: 0x1af4,
        expected_did: None,
        real_suffix: " (virtio real)\n",
        curated_mask: 0,
        attach_ok_verdict: true,
        fatal: false,
    },
];

// SAFETY on every accessor below: the leg is single-threaded and runs
// once -- each static is written exactly once in `ddenv_phase`/`cfg`
// before any reader, and no two borrows coexist across phases.
fn set() -> &'static ClaimSet {
    unsafe { &*(ptr::addr_of!(PT_SET) as *const ClaimSet) }
}
fn vblk() -> &'static Option<DdenvDevice> {
    unsafe { &*(ptr::addr_of!(PT_VBLK) as *const Option<DdenvDevice>) }
}
fn ptgpu_devs() -> &'static [Option<DdenvDevice>; 3] {
    unsafe { &*(ptr::addr_of!(PTGPU_DEVS) as *const [Option<DdenvDevice>; 3]) }
}
fn dev_set() -> &'static ClaimSet {
    unsafe { &*(ptr::addr_of!(PT_DEV_SET) as *const ClaimSet) }
}
fn dev_door() -> &'static mut RealDoor {
    unsafe { (*ptr::addr_of_mut!(PT_DEV_DOOR)).assume_init_mut() }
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

/// 38.2: tag prefix for a shared evidence line -- `""` prints
/// nothing, so `pt BAR…` stays byte-identical while a device tag
/// makes `pt gpu BAR…`.
fn ptp(tag: &str) {
    print("[vmm_smoke] pt ");
    if !tag.is_empty() {
        print(tag);
        print(" ");
    }
}

/// Append `s` to `buf[..*n]` bounded by the 4096 SYS_PRINT length cap.
fn buf_put(buf: &mut [u8], n: &mut usize, s: &str) {
    let take = core::cmp::min(s.len(), buf.len().saturating_sub(*n));
    buf[*n..*n + take].copy_from_slice(&s.as_bytes()[..take]);
    *n += take;
}

/// Append `v` as `0x` + lowercase hex into `buf[..*n]`.
fn buf_hex(buf: &mut [u8], n: &mut usize, mut v: u64) {
    const D: &[u8; 16] = b"0123456789abcdef";
    buf_put(buf, n, "0x");
    if v == 0 {
        buf_put(buf, n, "0");
        return;
    }
    let mut d = [0u8; 16];
    let mut i = 16usize;
    while v > 0 {
        i -= 1;
        d[i] = D[(v & 0xf) as usize];
        v >>= 4;
    }
    // SAFETY: hex digits are ASCII.
    buf_put(buf, n, unsafe { core::str::from_utf8_unchecked(&d[i..]) });
}

/// 38.2 (ii): the guest-advertised extent decode shared by every
/// device's cfg leg -- the fail-CLOSED inventory bound (33.6: a
/// decoded base with no authored window journals the miss and
/// advertises nothing) + the window-range containment walk
/// (chunk-granular mints: a covered page lives INSIDE a record's
/// extent; the run stops at the BAR's own inventory bound -- 33.4).
fn declared_extent(cs: &ClaimSet, tag: &str, bar: u64, base: u64) -> u32 {
    let Some(bound) = cs.inventory_mmio[..cs.inventory_mmio_count]
        .iter()
        .find(|m| m.phys_base == base)
        .map(|m| u32::try_from(m.len / 0x1000).unwrap_or_else(|_| u32::MAX))
    else {
        ptp(tag);
        print("BAR");
        print_u64(bar);
        print(" inventory miss base=0x");
        print_hex(base);
        print("\n");
        return 0;
    };
    let mut pages = 0u32;
    while pages < bound
        && cs.windows[..cs.window_count].iter().any(|w| {
            let p = base + u64::from(pages) * 0x1000;
            p >= w.phys_base && p < w.phys_base + w.len
        })
    {
        pages += 1;
    }
    pages * 0x1000
}

/// 38.2 (iii): the ROM row's advertised extent -- the authored
/// window covering the ROM BAR's base (zero when absent).
fn rom_declared(cs: &ClaimSet, rom: u32) -> u32 {
    if rom == 0 {
        return 0;
    }
    let rom_base = u64::from(rom & !0x7FF);
    cs.inventory_mmio[..cs.inventory_mmio_count]
        .iter()
        .find(|m| m.phys_base == rom_base)
        .map(|m| u32::try_from(m.len).unwrap_or_else(|_| u32::MAX))
        .unwrap_or(0)
}

/// 38.2: the authored shadow's digest line -- `pt [tag ]cfg shadow
/// built caps=…` shared verbatim by every device's cfg leg (the
/// caller appends ` intpin=` + the newline).
fn shadow_built_line(tag: &str) {
    ptp(tag);
    print("cfg shadow built caps=");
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
    print(" rom=");
    print_hex(u64::from(shadow().rom_dword()));
    print(" pref=");
    print_hex(u64::from(shadow().prefetch_mask()));
    print(" msix=");
    print_u64(shadow().msix_cap().is_some() as u64);
    print(" intline=");
    print_u64(u64::from(shadow().interrupt_line()));
}

/// The pt evidence leg -- runs iff the DDENV carries the pt claim.
/// `vm_cptr`/`gmem_cptr` are main.rs's live Vm family caps. Every phase
/// is `#[inline(never)]`: the domain stack is 16 KiB and the model's
/// fat structures live in bss, so no single frame exceeds ~7 KiB.
pub fn run(vm_cptr: u64, gmem_cptr: u64) {
    if !ddenv_phase(vm_cptr, gmem_cptr) {
        return; // non-pt profile -- silent skip, byte stream unchanged
    }
    cfg_phase();
    iomem_phase(gmem_cptr);
    mirror_phase();
    dma_phase(gmem_cptr);
    irq_phase();
    teardown_phase();
    msi_phase();
    // 38.2: the ptgpu arc -- per-device full chains; absent under
    // every other profile (the DDENV entries are `None`).
    ptgpu_phase(vm_cptr, gmem_cptr);
    choreo_phase(gmem_cptr);
}

/// Phase A -- DDENV corroboration: find the pt claim entry, build the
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

    // 33.4 (DQ-33-5(b)): the ptvblk variant's second claim -- the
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
        len: 0,
        cap_slot: 0,
        chunk_count: 0,
    }; MAX_CLAIM_WINDOWS];
    // 38.2 (row 38.2(ii) -- the binding flag): DDENV v2 publishes one
    // record per declared window; the claim installed one IoMem cap
    // per maximal admitted CHUNK of each -- the ClaimSet carries the
    // window RECORDS verbatim and every consumer walks chunks
    // inside them (`for_each_chunk`), never a re-derived page count.
    // `total_chunks` is the minted cap count the print leads with.
    let mut wc = 0usize;
    let mut total_chunks = 0u64;
    for i in 0..usize::from(dev.mmio_count).min(dev.mmio.len()) {
        let w = &dev.mmio[i];
        if wc >= MAX_CLAIM_WINDOWS {
            leg_fail("ddenv-window-overflow", w.len);
        }
        windows[wc] = ClaimedWindow {
            phys_base: w.phys_base,
            len: w.len,
            cap_slot: u64::from(w.cap_slot),
            chunk_count: w.chunk_count,
        };
        wc += 1;
        total_chunks += u64::from(w.chunk_count);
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
        // The claim anchor is init-owned (anchor_base+1) -- the choreo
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
    print_u64(total_chunks);
    for w in set.windows.iter().take(wc) {
        for_each_chunk(w, |phys, slot, _bits| {
            print(" ");
            print_u64(slot);
            print("@");
            print_hex(phys);
        });
    }
    match &set.irq {
        Some(irq) => {
            print(" irq=");
            print_u64(u64::from(irq.line));
            print("@");
            print_u64(irq.cap_slot);
        }
        None => { print(" irq=none"); },
    }
    match set.dma_authority {
        Some(slot) => {
            print(" dma@");
            print_u64(slot);
        }
        None => { print(" dma=none"); },
    }
    print(" handle@");
    print_u64(set.device_handle);
    print("\n");
    if wc == 0 || set.irq.is_none() || set.dma_authority.is_none() {
        leg_fail("ddenv-window-incomplete", u64::from(dev.mmio_count));
    }

    // 38.2 (row 38.2(iii)): the ptgpu variant's three claims -- the
    // virtio-gpu endpoint record (0x2000) and the two virtio-input
    // records (0x2800 kbd / 0x3000 tab). Same find discipline; under
    // every other profile the entries are absent and every leg
    // downstream stays silent -- byte stream unchanged.
    let mut ptgpu_found = [None; 3];
    for (i, desc) in PTGPU_DEVICES.iter().enumerate() {
        let hit = env.devices[..count]
            .iter()
            .find(|d| {
                d.namespace == 0
                    && d.device_id == desc.record_id
                    && d.class == DDENV_CLASS_GENERIC
            })
            .copied();
        ptgpu_found[i] = hit;
        if let Some(v) = hit {
            let count_v = usize::from(v.mmio_count).min(v.mmio.len());
            print("[vmm_smoke] pt ");
            print(desc.tag);
            print(" ddenv corroborated dev=");
            print_hex(desc.record_id);
            print(" gen=");
            print_u64(u64::from(v.claim_generation));
            print(" mmio=");
            print_u64(
                v.mmio[..count_v]
                    .iter()
                    .fold(0u64, |acc, w| acc + u64::from(w.chunk_count)),
            );
            for w in v.mmio[..count_v].iter() {
                let rec = ClaimedWindow {
                    phys_base: w.phys_base,
                    len: w.len,
                    cap_slot: u64::from(w.cap_slot),
                    chunk_count: w.chunk_count,
                };
                for_each_chunk(&rec, |phys, slot, _bits| {
                    print(" ");
                    print_u64(slot);
                    print("@");
                    print_hex(phys);
                });
            }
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
    }

    unsafe {
        (*ptr::addr_of_mut!(PT_SET)).write(set);
        (*ptr::addr_of_mut!(PT_VBLK)).write(vblk_dev);
        (*ptr::addr_of_mut!(PTGPU_DEVS)).write(ptgpu_found);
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

/// Phase B -- SYS_DEVICE_CFG on the real function + CfgShadow build.
#[inline(never)]
fn cfg_phase() {
    // 38.2: the shared per-device leg -- the e1000's values ride
    // `E1000_DESC` (byte-identical markers, fatal semantics).
    dev_cfg_leg(set(), door(), &E1000_DESC);
}

/// Phase C -- VSPACE_MAP_FRAME of the claim IoMem (the real MMIO read)
/// + the GMEM_MAP_IOMEM typed refusals (pre-mirror, windows unmapped).
#[inline(never)]
fn iomem_phase(gmem_cptr: u64) {
    dev_iomem_leg(set(), door(), &E1000_DESC, gmem_cptr);
}

/// Phase D -- BAR mirror: guest BAR0 write → per-page GMEM_MAP_IOMEM,
/// then the same-hpa exclusivity refusal.
#[inline(never)]
fn mirror_phase() {
    dev_mirror_leg(set(), door(), &E1000_DESC);
}

/// Phase E -- DMA domain: create + identity IOVA maps + the attach
/// attempt on the tagged-inert handle (P32-R9 refusal, verbatim).
#[inline(never)]
fn dma_phase(gmem_cptr: u64) {
    dev_dma_leg(set(), door(), &E1000_DESC, gmem_cptr);
    // 33.4 (DQ-33-5(b)) / 35.3 (DQ-35-4(a)): the ptvblk variant's
    // vblk legs -- the claim's handle is a WORKING VirtioDevice cap
    // (not the e1000's tagged-inert encoding), so every door runs the
    // real gates. Under 35.3 the legs reorder per the ruled drain
    // fixture: gen-1 DRIVES the PHASE4-held capless binding live
    // (the G3-canonical window + the queue arm -- `entry.iommu_domain`
    // still stamps did 2 pre-attach) and never attaches -- the arc's
    // anchor-revoke must find the binding live so the gen-2 claim's
    // attach (choreo_phase) is the live drain leg. Issued directly on
    // the door, outside the book: `attached` stays the e1000's shape
    // and the teardown order stays byte-identical. Never a leg
    // failure -- every outcome is recorded verbatim.
    if let Some(v) = *vblk() {
        vblk_live(v);
    }
}

/// 35.3 (DQ-35-4(a)): drive the PHASE4-held capless binding live via
/// the claim's working handle, exactly as the native consumer would
/// -- `SYS_VIRTIO_DMA_MAP` lands the claim-authorized window on the
/// held domain-2 SLPT and `SYS_VIRTIO_SETUP_QUEUE` arms the doorbell
/// surface. The binding then outlives the claim's own anchor-revoke
/// claimless (cap death releases only the mint latch -- `queue_armed`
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
    vblk_ev_unmap_reclaim(handle);
    match virtio_setup_queue(
        handle,
        0,
        PT_LIVE_QUEUE_SIZE,
        PT_LIVE_VADDR + PT_LIVE_OFF_DESC,
        PT_LIVE_VADDR + PT_LIVE_OFF_AVAIL,
        PT_LIVE_VADDR + PT_LIVE_OFF_USED,
    ) {
        Ok(_) => { print("[vmm_smoke] pt vblk live armed\n"); },
        Err(()) => { print("[vmm_smoke] pt vblk live arm refused\n"); },
    }
}

/// 41-ev: the unmap→re-claim arc -- the first in-tree
/// `SYS_VIRTIO_DMA_UNMAP` consumer, discharging two named bounds:
/// 41-corr's "zero in-tree UNMAP consumers" (the `virtio_dma_unmap`
/// wrapper stood uncalled) and 39.2-corr's "the retention release
/// path has no in-tree TCG visibility" (F-39-2-A's
/// `dma_release_phys_range` + 41-corr's `clear_window_on_unmap`
/// retire live inside the arm's single hold). Issued between the
/// live leg's map and its queue arm so the binding's downstream
/// posture is unchanged: the unmap retires the SLPT record +
/// releases the frame retention + clears `entry.window` in one
/// hold; the re-claim's `get_or_insert` then admits the fresh
/// record -- the retire ran live, not just host-pinned. The edge
/// legs record the arm's other verdicts verbatim -- a never-mapped
/// range's no-record `Ok` answer and a zero-length range's typed
/// refusal -- the kernel's actual answers, never fabricated.
#[inline(never)]
fn vblk_ev_unmap_reclaim(handle: u64) {
    match virtio_dma_unmap(handle, PT_LIVE_VADDR, PT_LIVE_LEN) {
        Ok(()) => {
            print("[vmm_smoke] pt vblk ev unmap iova=");
            print_hex(PT_LIVE_VADDR);
            print(" ok\n");
        }
        Err(()) => {
            // A failed unmap keeps the window live -- the re-claim
            // never runs over a still-recorded window.
            print("[vmm_smoke] pt vblk ev unmap refused\n");
            return;
        }
    }
    match virtio_dma_map(handle, PT_LIVE_VADDR, PT_LIVE_LEN, PT_LIVE_PERMS) {
        Ok(iova) => {
            print("[vmm_smoke] pt vblk ev remap iova=");
            print_hex(iova);
            print(" ok\n");
        }
        Err(()) => { print("[vmm_smoke] pt vblk ev remap refused\n"); },
    }
    match virtio_dma_unmap(handle, PT_EV_STALE_IOVA, PT_LIVE_LEN) {
        Ok(()) => {
            print("[vmm_smoke] pt vblk ev unmap-stale iova=");
            print_hex(PT_EV_STALE_IOVA);
            print(" ok\n");
        }
        Err(()) => { print("[vmm_smoke] pt vblk ev unmap-stale refused\n"); },
    }
    match virtio_dma_unmap(handle, PT_LIVE_VADDR, 0) {
        Ok(()) => { print("[vmm_smoke] pt vblk ev unmap-zero ok\n"); },
        Err(()) => { print("[vmm_smoke] pt vblk ev unmap-zero refused\n"); },
    }
}

/// 35.3 (DQ-35-4(a)): the re-provision arc's vmm half -- the fresh
/// (gen-2) claim's attach is the live-held drain leg: the gen-1
/// claim was anchor-revoked while its PHASE4-held binding was live,
/// so this attach runs `drain_held_binding` on the genuinely live
/// capless binding (`[P35-DRAIN]` → `pt vblk attach=Ok`, or the
/// typed refusal verbatim). The gen-1 domain cap died with the
/// e1000 claim anchor (a CDT child of the claim authority), so the
/// leg re-mints the domain on the gen-2 authority and re-maps the
/// RAM frames -- the quiesce milestone's "device attached, domain
/// mapped" posture -- before attach → quiesce → detach.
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
    // copies -- re-mint them on the same source frames before mapping.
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
                Ok(()) => { print("[vmm_smoke] pt vblk quiesce=Ok\n"); },
                Err(code) => {
                    print("[vmm_smoke] pt vblk quiesce refused rc=");
                    print_hex(code);
                    print("\n");
                }
            }
            match door().dma_detach(PT_DMA_DOMAIN_SLOT, handle) {
                Ok(()) => { print("[vmm_smoke] pt vblk detach=Ok\n"); },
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

/// 35.3: leave the re-minted domain Quiesced on every posture -- the
/// cspace destroy at `SYS_PROCESS_EXIT` refuses a non-Quiesced domain
/// (`DmaDomain not quiesced`), so the arc's tail must not strand a
/// Created/Active domain on the vmm's cnode. On the attach=Ok path
/// the milestone's own quiesce+detach already landed Quiesced and
/// this is an idempotent no-op; on a refusal it is the settle leg.
#[inline(never)]
fn vblk_arc_settle() {
    match door().dma_quiesce(PT_DMA_DOMAIN_SLOT) {
        Ok(()) => { print("[vmm_smoke] pt vblk gen2 quiesce=Ok\n"); },
        Err(code) => {
            print("[vmm_smoke] pt vblk gen2 quiesce refused rc=");
            print_hex(code);
            print("\n");
        }
    }
}

/// 37.2 (the TCG containment milestone): the forced-fault leg on a
/// live-attached domain -- a second arc on the same gen-2 claim, kept
/// separate so the 35.3 lifecycle arc above stays byte-identical.
/// Mint → `dma_map` ×2 → the capless arm edge cell (the queue armed
/// at the bogus IOVA while the device still sits on the blocked
/// domain -- the record drains unresolved and the unfaulted domain's
/// GETFAULT reads `u64::MAX`) → `attach=Ok` → the milestone arm:
/// queue 0 re-armed at `PT_FAULT_IOVA` (outside every mapped window
/// and the aperture, so a plain translation fault is what records)
/// → `SYS_VIRTIO_NOTIFY` → QEMU's device DMA-reads → FRCD →
/// `SYS_DMA_DOMAIN_GETFAULT` (its own door-boundary drain) → the
/// typed record verbatim (`pt fault recorded reason=… iova=… id=…`
/// beside the `[P37-FAULT]` delivered chain) → the re-fault cell on
/// the quarantined domain → the gen-2 teardown legs (the
/// A-16-5 gate: `Quarantined` + `containment_confirmed` is
/// reclaim-eligible verbatim). Every outcome is recorded verbatim --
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
    // Edge cell 1 -- the same arm *before* attach: the device is still
    // on the blocked domain, so a recorded fault resolves no DID and
    // drains `unresolved` verbatim; the domain's own unfaulted
    // GETFAULT is the `u64::MAX` none-verdict (edge cell 3).
    vblk_fault_arm(handle, "preattach armed");
    let _ = virtio_notify(handle, 0);
    vblk_fault_getfault("preattach");
    match door().dma_attach(PT_FAULT_DOMAIN_SLOT, handle) {
        Ok(()) => { print("[vmm_smoke] pt fault attach=Ok\n"); },
        Err(code) => {
            // intremap=0 lands here verbatim -- the §5.1 IR gate
            // refuses pre-drain; the leg exits cleanly on the settle.
            print("[vmm_smoke] pt fault attach refused rc=");
            print_hex(code);
            print("\n");
            vblk_fault_arc_settle();
            return;
        }
    }
    // The milestone arm -- the same queue shape on the live-attached
    // domain; the doorbell makes QEMU's device DMA-read the bogus
    // ring, the translation fault records on the domain's DID.
    vblk_fault_arm(handle, "armed");
    let _ = virtio_notify(handle, 0);
    vblk_fault_getfault("recorded");
    // Edge cell 2 -- a second doorbell on the quarantined domain: the
    // context is dead, so whatever the door records is verbatim.
    let _ = virtio_notify(handle, 0);
    vblk_fault_getfault("refault");
    // Gen-2 teardown -- quiesce on `Quarantined` refuses typed
    // (`DmaDomain not quiesceable`); the detach + settle legs print
    // their own verdicts; the confirmed-Quarantined domain reclaims
    // through A-16-5 at the domain teardown.
    match door().dma_quiesce(PT_FAULT_DOMAIN_SLOT) {
        Ok(()) => { print("[vmm_smoke] pt fault quiesce=Ok\n"); },
        Err(code) => {
            print("[vmm_smoke] pt fault quiesce refused rc=");
            print_hex(code);
            print("\n");
        }
    }
    match door().dma_detach(PT_FAULT_DOMAIN_SLOT, handle) {
        Ok(()) => { print("[vmm_smoke] pt fault detach=Ok\n"); },
        Err(code) => {
            print("[vmm_smoke] pt fault detach refused rc=");
            print_hex(code);
            print("\n");
        }
    }
    vblk_fault_arc_settle();
}

/// 37.2: arm queue 0 at the bogus IOVA -- raw `SYS_VIRTIO_SETUP_QUEUE`
/// args verbatim, no door vetting (`TRANSLATION_LOGGED` is already
/// set from the live-drive arm, so the epilogue short-circuits the
/// translation probe). `tag` is the full event name -- `preattach
/// armed` for the capless arm, `armed` for the milestone arm.
/// The arc-1 arm -- the r37_2/p37-rev pins' own name; body shared via
/// `_at` (the 39.6 staging-span budget is page-exact).
fn vblk_fault_arm(handle: u64, tag: &str) {
    vblk_fault_arm_at(handle, "fault", tag)
}

/// 39.6: the fault2 arm -- queue 0 at the bogus IOVA on the
/// re-provisioned domain.
fn vblk_fault2_arm(handle: u64) {
    vblk_fault_arm_at(handle, "fault2", "armed")
}

#[inline(never)]
fn vblk_fault_arm_at(handle: u64, arc: &str, tag: &str) {
    match virtio_setup_queue(
        handle,
        0,
        PT_LIVE_QUEUE_SIZE,
        PT_FAULT_IOVA + PT_LIVE_OFF_DESC,
        PT_FAULT_IOVA + PT_LIVE_OFF_AVAIL,
        PT_FAULT_IOVA + PT_LIVE_OFF_USED,
    ) {
        Ok(_) => {
            print("[vmm_smoke] pt ");
            print(arc);
            print(" ");
            print(tag);
            print(" bogus=");
            print_hex(PT_FAULT_IOVA);
            print("\n");
        }
        Err(()) => {
            print("[vmm_smoke] pt ");
            print(arc);
            print(" ");
            print(tag);
            print(" refused\n");
        }
    }
}

/// 37.2: `SYS_DMA_DOMAIN_GETFAULT` on the fault domain -- the call is
/// its own drain boundary (the door drains before answering), so the
/// typed record it returns is the verdict verbatim. QEMU 6.2 services
/// the doorbell from the virtio bottom-half -- the FRCD record lands
/// asynchronously after the notify's MMIO write returns -- so the call
/// polls the door a bounded number of times with a yield between,
/// printing every attempt verbatim: whatever the door last answered
/// is the evidence.
#[inline(never)]
fn vblk_fault_getfault_at(domain_slot: u64, arc: &str, tag: &str) {
    for _ in 0..8 {
        match dma_domain_getfault(domain_slot) {
            Ok((reason, iova, id)) => {
                print("[vmm_smoke] pt ");
                print(arc);
                print(" ");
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
                print("[vmm_smoke] pt ");
                print(arc);
                print(" ");
                print(tag);
                print(" none\n");
            }
        }
        yield_now();
    }
}

/// The arc-1 getfault -- the pins' own name; body shared via `_at`.
fn vblk_fault_getfault(tag: &str) {
    vblk_fault_getfault_at(PT_FAULT_DOMAIN_SLOT, "fault", tag)
}

/// 39.6: `SYS_DMA_DOMAIN_GETFAULT` on the re-provisioned domain -- the
/// same bounded door-boundary poll, verdicts verbatim.
fn vblk_fault2_getfault(tag: &str) {
    vblk_fault_getfault_at(PT_FAULT2_DOMAIN_SLOT, "fault2", tag)
}

/// 37.2: leave the fault domain reclaim-eligible on every posture --
/// on the milestone path it is `Quarantined` + `containment_confirmed`
/// (eligible verbatim through A-16-5 and the quiesce refusal is the
/// typed wedge); on every earlier exit it is Created/Active and the
/// quiesce lands `Quiesced`.
#[inline(never)]
fn vblk_fault_arc_settle_at(domain_slot: u64, prefix: &str) {
    match door().dma_quiesce(domain_slot) {
        Ok(()) => {
            print(prefix);
            print("=Ok\n");
        }
        Err(code) => {
            print(prefix);
            print(" refused rc=");
            print_hex(code);
            print("\n");
        }
    }
}

/// The arc-1 settle -- the r37_2 pin's own name + call shape; the body
/// rides the shared `_at` (the 39.6 .text budget -- the staging span's
/// demand edge is page-exact).
#[inline(never)]
fn vblk_fault_arc_settle() {
    vblk_fault_arc_settle_at(PT_FAULT_DOMAIN_SLOT, "[vmm_smoke] pt fault settle quiesce")
}

/// 39.6: the fault2 arc's settle, same shape.
#[inline(never)]
fn vblk_fault2_arc_settle() {
    vblk_fault_arc_settle_at(PT_FAULT2_DOMAIN_SLOT, "[vmm_smoke] pt fault2 settle quiesce")
}

/// 39.6 (the lifecycle fault-injection campaign): the adversarial
/// second arc on the same gen-2 claim -- every outcome recorded
/// verbatim, never a leg failure. On the domain the 37.2 arc left
/// `Quarantined` + `containment_confirmed` (under `intremap=0` the
/// first arc's settle already landed `Quiesced` -- every posture's own
/// verdict prints):
/// (a) `pt fault2 map` -- a `dma_map` against the quarantined domain
///   (the lifecycle gate's own verdict -- `DmaDomain not in an active
///   lifecycle` under the quarantine shape);
/// (b) `pt fault2 attach` -- `SYS_DMA_ATTACH_DEVICE` naming the
///   quarantined domain: the door's own verdict, verbatim, whatever
///   it returns;
/// (c) the re-provision cell -- a fresh domain minted at
///   `PT_FAULT2_DOMAIN_SLOT` beside the faulted one → `dma_map` ×2 →
///   attach the same device → the same bogus arm → the doorbell
///   re-faults and the SECOND domain's own GETFAULT resolves it: the
///   generation lattice's verdict that a recorded fault on domain A
///   never follows the device into domain B's containment.
/// Every refusal lands its typed code verbatim; an unexpected Ok is
/// the cell's evidence, never silenced.
#[inline(never)]
fn vblk_fault2_arc(v: DdenvDevice) {
    let Some(dma_auth) = set().dma_authority else {
        print("[vmm_smoke] pt fault2 no authority\n");
        return;
    };
    let handle = u64::from(v.handle_slot);
    // (a) -- map against the quarantined domain.
    match door().dma_map(
        PT_FAULT_DOMAIN_SLOT,
        PT_RAM_GPA0,
        PT_DMA_FRAME0_SLOT,
        0x1000,
        GMAP_RW,
    ) {
        Ok(()) => { print("[vmm_smoke] pt fault2 map=Ok\n"); },
        Err(code) => {
            print("[vmm_smoke] pt fault2 map refused rc=");
            print_hex(code);
            print("\n");
        }
    }
    // (b) -- attach against the quarantined domain. If it lands, the
    // device sits bound to the faulted domain -- detach restores the
    // blocked posture so the re-provision cell below runs the honest
    // path, and the settle leg leaves the domain reclaim-eligible.
    let reattached = match door().dma_attach(PT_FAULT_DOMAIN_SLOT, handle) {
        Ok(()) => {
            print("[vmm_smoke] pt fault2 attach=Ok\n");
            true
        }
        Err(code) => {
            print("[vmm_smoke] pt fault2 attach refused rc=");
            print_hex(code);
            print("\n");
            false
        }
    };
    if reattached {
        match door().dma_detach(PT_FAULT_DOMAIN_SLOT, handle) {
            Ok(()) => { print("[vmm_smoke] pt fault2 detach=Ok\n"); },
            Err(code) => {
                print("[vmm_smoke] pt fault2 detach refused rc=");
                print_hex(code);
                print("\n");
            }
        }
        match door().dma_quiesce(PT_FAULT_DOMAIN_SLOT) {
            Ok(()) => { print("[vmm_smoke] pt fault2 settle quiesce=Ok\n"); },
            Err(code) => {
                print("[vmm_smoke] pt fault2 settle quiesce refused rc=");
                print_hex(code);
                print("\n");
            }
        }
    }
    // (c) -- mint the second domain and re-provision the device through
    // it: attach → arm → doorbell → the second delivered fault
    // quarantines domain 2 with its own record (fresh DID, fresh log --
    // domain 1's recorded fault never transfers).
    match dma_domain_create(dma_auth, ROOT_CN_SLOT, PT_FAULT2_DOMAIN_SLOT) {
        Ok(_) => {
            print("[vmm_smoke] pt fault2 domain cptr=");
            print_u64(PT_FAULT2_DOMAIN_SLOT);
            print("\n");
        }
        Err(code) => {
            print("[vmm_smoke] pt fault2 domain refused rc=");
            print_hex(code);
            print("\n");
            return;
        }
    }
    for (gpa, slot) in [
        (PT_RAM_GPA0, PT_DMA_FRAME0_SLOT),
        (PT_RAM_GPA1, PT_DMA_FRAME1_SLOT),
    ] {
        match door().dma_map(PT_FAULT2_DOMAIN_SLOT, gpa, slot, 0x1000, GMAP_RW) {
            Ok(()) => {
                print("[vmm_smoke] pt fault2 dma_map iova=");
                print_hex(gpa);
                print(" ok\n");
            }
            Err(code) => {
                print("[vmm_smoke] pt fault2 dma_map refused rc=");
                print_hex(code);
                print("\n");
                vblk_fault2_arc_settle();
                return;
            }
        }
    }
    match door().dma_attach(PT_FAULT2_DOMAIN_SLOT, handle) {
        Ok(()) => { print("[vmm_smoke] pt fault2 reattach=Ok\n"); },
        Err(code) => {
            print("[vmm_smoke] pt fault2 reattach refused rc=");
            print_hex(code);
            print("\n");
            vblk_fault2_arc_settle();
            return;
        }
    }
    vblk_fault2_arm(handle);
    let _ = virtio_notify(handle, 0);
    vblk_fault2_getfault("recorded");
    // A second doorbell on the quarantined re-provision domain -- the
    // refault arm on the same shape the 37.2 arc pins.
    let _ = virtio_notify(handle, 0);
    vblk_fault2_getfault("refault");
    match door().dma_quiesce(PT_FAULT2_DOMAIN_SLOT) {
        Ok(()) => { print("[vmm_smoke] pt fault2 quiesce=Ok\n"); },
        Err(code) => {
            print("[vmm_smoke] pt fault2 quiesce refused rc=");
            print_hex(code);
            print("\n");
        }
    }
    match door().dma_detach(PT_FAULT2_DOMAIN_SLOT, handle) {
        Ok(()) => { print("[vmm_smoke] pt fault2 re-detach=Ok\n"); },
        Err(code) => {
            print("[vmm_smoke] pt fault2 re-detach refused rc=");
            print_hex(code);
            print("\n");
        }
    }
    vblk_fault2_arc_settle();
}

// ── 36.3 (A-36-2, ABI row 77): the `SYS_INTERRUPT_MSI_BIND` leg ─────
//
// The verbatim refusal matrix rides the e1000's tagged-inert handle
// (DMAR-joined record declares `PciMsi` -- kind-level pass): under
// intremap=0 / a missing covering unit the door refuses by name;
// under intremap=1 the mint lands and the kernel journal prints
// `IRTE authored … index … vector …`, the IRQ_ACK arm re-arms the
// binding, and a duplicate (claim, index) bind refuses verbatim.
// The ptvblk half adds the DQ-36-7(a) stretch: the authored
// remappable pair is written into the real MSI-X table through the
// claim's IoMem window and the armed queue's doorbell rung -- the
// bound notification's badge, if QEMU ever delivers it, lands in the
// choreo's accumulated `i2d_seen` (MSI-X Enable/Function-Mask sit
// above the cfg door's PCI_COMMAND reach, so non-firing is the
// documented floor -- recorded verbatim, never fabricated).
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
                Some(Ok(())) => { print("[vmm_smoke] pt msi e1000 ack re-armed\n"); },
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
                Ok(_) => { print("[vmm_smoke] pt msi e1000 dup NOT refused\n"); },
                Err(rc) => {
                    print("[vmm_smoke] pt msi e1000 dup refused rc=");
                    print_hex(rc);
                    print("\n");
                }
            }
            // 36.4: the authored cap serves the MSI program -- the vmm
            // publishes the bound pair into the shadow's MSI fields
            // (guest writes land in the image -- the door can't reach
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
                    Ok(v) => { print(verdict_name(v)); },
                    Err(_) => { print("Err"); },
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
                    Ok(v) => { print(verdict_name(v)); },
                    Err(_) => { print("Err"); },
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

/// The ptvblk half -- the authored cap chain corroborate, then the
/// working handle's bind (index 1 = the queue vector), the MSI-X
/// table write, the bounded-door MSI-X arm (36.4), the doorbell
/// drive.
#[inline(never)]
fn msi_vblk(v: DdenvDevice) {
    let handle = u64::from(v.handle_slot);
    // The authored cap chain corroborate -- the real chain walked
    // through the cfg door (36.4: cap 0x11 is reachable, not excised).
    let msix_off = dev_cap_walk(handle, "msi vblk");
    // A second door for the working handle -- the model's verbs ride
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
                // 36.4's committed arm: the bounded door write -- the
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
                Ok(()) => { print("[vmm_smoke] pt msi vblk doorbell ok\n"); },
                Err(()) => { print("[vmm_smoke] pt msi vblk doorbell refused\n"); },
            }
            // 36.8 (M-36-1 TCG leg): the parked sid-indexed IRTE's
            // armed probe -- index = own sid into table entry 1, then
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


/// Resolve the vblk MSI-X table page through the claim's IoMem
/// window and map it at `PT_MSIX_VADDR` -- the shared walk both the
/// authored (36.4) and the parked-index (36.8) writes ride on.
/// `label` prefixes the verbatim refusal markers; `msix_cap` comes
/// from [`dev_cap_walk`]. Returns the table's mapped base in vmm
/// space, `None` on any verbatim refusal.
/// 38.2 (ii): rebuild the window RECORDS of a DDENV device's claim --
/// the chunk-granular surface `msix_table_map` walks. Shared by the
/// vblk legs and the ptgpu arc.
fn ddenv_windows(v: &DdenvDevice) -> ([ClaimedWindow; MAX_CLAIM_WINDOWS], usize) {
    let mut out = [ClaimedWindow {
        phys_base: 0,
        len: 0,
        cap_slot: 0,
        chunk_count: 0,
    }; MAX_CLAIM_WINDOWS];
    let n = usize::from(v.mmio_count)
        .min(v.mmio.len())
        .min(MAX_CLAIM_WINDOWS);
    for (i, w) in v.mmio[..n].iter().enumerate() {
        out[i] = ClaimedWindow {
            phys_base: w.phys_base,
            len: w.len,
            cap_slot: u64::from(w.cap_slot),
            chunk_count: w.chunk_count,
        };
    }
    (out, n)
}

#[inline(never)]
fn msix_table_map(
    windows: &[ClaimedWindow],
    handle: u64,
    msix_cap: u16,
    label: &str,
    map_vaddr: u64,
    cached_vaddr: &mut u64,
) -> Option<u64> {
    // The map is VA-fixed -- a second leg rides the existing mapping
    // verbatim rather than re-arming a `map refused` on the door's
    // already-mapped-VA check.
    if *cached_vaddr != 0 {
        return Some(*cached_vaddr);
    }
    // MSI-X cap layout: byte0 id, byte1 next, bytes2-3 msg-ctrl,
    // dword+4 = table BIR+offset.
    let table_dw = match device_cfg_read(handle, u64::from(msix_cap) + 4) {
        Ok(d) => d,
        Err(rc) => {
            print("[vmm_smoke] pt ");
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
        print("[vmm_smoke] pt ");
        print(label);
        print(" bir=");
        print_u64(u64::from(bir));
        print(" (fixture expects 1 -- recorded verbatim)\n");
    }
    // The BAR dword for the table BAR -- the claim's windows came from
    // the probed BAR extents, so the covering window's IoMem cap is
    // found by matching phys_base.
    let bar_reg = 0x10u16 + (bir as u16) * 4;
    let bar_base = match device_cfg_read(handle, u64::from(bar_reg)) {
        Ok(d) => u64::from(d & 0xFFFF_FFF0),
        Err(rc) => {
            print("[vmm_smoke] pt ");
            print(label);
            print(" bar read refused rc=");
            print_hex(rc);
            print("\n");
            return None;
        }
    };
    let table_phys = bar_base + u64::from(table_offset);
    let page_phys = table_phys & !0xFFF;
    // 38.2 (ii): the covering window's chunk, not a page-offset sum --
    // under chunk-granular mints the table page lives inside ONE
    // chunk cap (`SYS_VSPACE_MAP_FRAME` admits size_bits==12 caps
    // only, so a >4 KiB chunk answers the door's refusal verbatim).
    let Some(chunk) = chunk_covering(windows, page_phys) else {
        print("[vmm_smoke] pt ");
        print(label);
        print(" table unclaimed\n");
        return None;
    };
    let slot = chunk.cap_slot;
    let rc = vspace_map_frame(slot, map_vaddr, FRAME_MAP_WRITE);
    if rc != 0 {
        print("[vmm_smoke] pt ");
        print(label);
        print(" map refused rc=");
        print_hex(rc);
        print("\n");
        return None;
    }
    let resolved = map_vaddr + (table_phys & 0xFFF);
    *cached_vaddr = resolved;
    Some(resolved)
}

/// DQ-36-7(a): write the authored remappable `{addr, data}` into the
/// real MSI-X table entry through the claim's IoMem window --
/// `msix_cap` comes from [`dev_cap_walk`]. The table's BAR is
/// located via `device_cfg_read` on the cap's BIR/offset -- every
/// step's outcome is verbatim, a miss is never a leg failure.
#[inline(never)]
fn msi_vblk_table_write(v: &DdenvDevice, handle: u64, msix_cap: u16, addr: u32, data: u32) {
    let (wins, n) = ddenv_windows(v);
    let cached = unsafe { &mut *ptr::addr_of_mut!(MSIX_TABLE_VADDR_CACHED) };
    let Some(table) = msix_table_map(
        &wins[..n],
        handle,
        msix_cap,
        "msi vblk msix",
        PT_MSIX_VADDR,
        cached,
    ) else {
        return;
    };
    // Entry 1 at table+16: {message_addr, message_data, vector_ctrl}.
    // vector_ctrl bit0 stays 0 (unmasked) -- the cap-side arm rides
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
/// way a guest would -- one MMIO write of a remappable address whose
/// index equals the device's *own* sid into the passthrough MSI-X
/// table, then a queue notification to make the device write it.
/// `queue_msix_vector` (which the choreography never programs) is
/// bound to entry 1 through the virtio common-cfg window so the
/// doorbell's device-initiated write lands on the crafted index.
/// Whether TCG's vIOMMU delivers is QEMU's truth -- recorded
/// verbatim either way: a delivery hits isr_253, which journals
/// `parked-irte delivery observed` once, EOIs, and returns.
#[inline(never)]
fn msi_vblk_parked_probe(v: &DdenvDevice, handle: u64, msix_cap: u16) {
    // sid = the requester-id the parked IRTE verifies (SVT=ALL/
    // SQ=FULL): namespace-0 device_id packs `bus<<16|dev<<11|fn<<8`
    // -- shifting right 8 lands `bus<<8|dev<<3|fn`, the VT-d sid.
    let sid = ((v.device_id >> 8) & 0xFFFF) as u16;
    // The remappable message address a guest writes -- the same layout
    // `kernel::iommu::intel_encoding::encode_remappable_msi_address`
    // emits (0xFEE-head, interrupt-format bit, index at [19:5]).
    let parked_addr = 0xFEE0_0000u32 | (((sid as u32) & 0x7FFF) << 5) | (1 << 4);
    print("[vmm_smoke] pt msi vblk parked probe sid=");
    print_hex(u64::from(sid));
    print(" addr=");
    print_hex(u64::from(parked_addr));
    print("\n");

    // The virtio common-cfg window: walk the vendor caps (id 0x09)
    // for cfg_type 1 -- the bounded chain walk `dev_cap_walk` runs,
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
            // cfg), bar byte @ cap+4, offset dword @ cap+8 -- read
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
    // the NEXT BAR slot -- assemble the full base, else the low
    // dword's base bits are the whole answer. QEMU hosts the virtio
    // common/isr/device-cfg/notify regions in a 64-bit BAR, so
    // skipping the high dword reads the page at phys 0 -- declared
    // nowhere, `unclaimed` verbatim.
    let bar_base = if (bar_lo & 0x6) == 0x4 {
        let hi = device_cfg_read(handle, u64::from(bar_off) + 4).unwrap_or(0);
        (u64::from(bar_lo & 0xFFFF_FFF0)) | (u64::from(hi) << 32)
    } else {
        u64::from(bar_lo & 0xFFFF_FFF0)
    };
    let common_phys = bar_base + u64::from(common_off);
    let common_page = common_phys & !0xFFF;
    // 38.2 (ii): the covering chunk's cap -- same `chunk_covering`
    // walk `msix_table_map` rides.
    let (wins, n) = ddenv_windows(v);
    let Some(chunk) = chunk_covering(&wins[..n], common_page) else {
        print("[vmm_smoke] pt msi vblk parked commoncfg unclaimed\n");
        return;
    };
    let slot = chunk.cap_slot;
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
    // doorbell below selects) -- the write the authored arc never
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

    // The armed write itself -- overwrite entry 1's authored address
    // with the parked index (the table was just written above; the
    // device's next notification fires this entry's index).
    let cached = unsafe { &mut *ptr::addr_of_mut!(MSIX_TABLE_VADDR_CACHED) };
    let Some(table) = msix_table_map(
        &wins[..n],
        handle,
        msix_cap,
        "msi vblk parked",
        PT_MSIX_VADDR,
        cached,
    ) else {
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

    // The device-initiated write -- queue 0's notification now fires
    // entry 1's crafted index (sid) → IRTE[sid] present+verified →
    // vector 253. The gate's journal is the kernel's verbatim answer.
    match virtio_notify(handle, 0) {
        Ok(()) => { print("[vmm_smoke] pt msi vblk parked doorbell ok\n"); },
        Err(()) => { print("[vmm_smoke] pt msi vblk parked doorbell refused\n"); },
    }
}

/// The choreo's tail verdict -- the bound notifications' badge bits as
/// they landed (or not) in `i2d_seen`.
fn msi_verdict(i2d_seen: u64) {
    if msi_minted() == 0 {
        return;
    }
    print("[vmm_smoke] pt msi observed badges=");
    print_hex((i2d_seen >> 40) & 0x1f);
    print("\n");
    // 36.4's notify half: a landed badge on a bound+programmed
    // route injects the guest vector into the VM -- verbatim.
    let mut outcomes = [MsiNotifyOutcome::Unprogrammed { table_index: 0 };
        crate::pt::msi::MAX_MSI_ROUTES];
    match msi_dev().notify(
        door(),
        i2d_seen
            & (PT_MSI_BADGE_E1000
                | PT_MSI_BADGE_VBLK
                | PT_MSI_BADGE_GPU
                | PT_MSI_BADGE_KBD
                | PT_MSI_BADGE_TBL),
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
    // handle edge -- the anchor sweep must have killed it.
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
    // 38.2: each ptgpu device's bound MSI cap is a CDT child of its
    // own claim's handle edge -- the anchor sweep killed it too.
    for (i, desc) in PTGPU_DEVICES.iter().enumerate() {
        if msi_minted() & (1 << (3 + i)) == 0 {
            continue;
        }
        let dead = irq_ack(desc.msi_slot0).is_err();
        print("[vmm_smoke] pt ");
        print(desc.tag);
        print(" msi cap dead=");
        print_u64(dead as u64);
        print("\n");
    }
}

// ── 38.2 (row 38.2(iii)): the ptgpu arc ──────────────────────────
// Per-device full chain on the claimed gpu/input endpoints: the
// DDENV records already corroborated in ddenv_phase → cfg shadow
// (cap chain + authored MSI-X + Mem64/prefetchable BARs + the ROM
// row) → chunk-granular BAR mirror → DMA domain + identity maps +
// attach verdict → MSI-X bind/program/arm + doorbell → teardown.
// The legs ride the e1000's claim-dead statics: PT_BOOK/PT_SHADOW/
// PT_MIRROR are re-`write`n per device (the e1000 arc finished its
// own teardown before this phase); PT_MSI persists -- the model's
// route table accumulates every device's bound entries. Tagged-inert
// handles answer the same typed refusals the e1000's does -- every
// verdict is recorded verbatim, none fabricate.
/// Rebuild a device's claim into the model's `ClaimSet` -- the same
/// record-verbatim walk ddenv_phase runs for the e1000.
fn dev_set_build(v: &DdenvDevice) -> ClaimSet {
    let (wins, wc) = ddenv_windows(v);
    ClaimSet {
        device_handle: u64::from(v.handle_slot),
        windows: wins,
        window_count: wc,
        irq: if v.irq_count > 0 && v.irq[0].cap_slot != DDENV_SLOT_NONE {
            Some(ClaimedIrq {
                line: v.irq[0].line,
                cap_slot: u64::from(v.irq[0].cap_slot),
            })
        } else {
            None
        },
        dma_authority: (v.dma_authority_slot != DDENV_SLOT_NONE)
            .then_some(u64::from(v.dma_authority_slot)),
        anchor: None,
        generation: v.claim_generation,
        inventory_mmio: {
            let mut im = [InventoryMmio { phys_base: 0, len: 0 }; INVENTORY_MAX_MMIO];
            for (i, w) in v.mmio.iter().enumerate() {
                if i >= INVENTORY_MAX_MMIO {
                    break;
                }
                im[i] = InventoryMmio { phys_base: w.phys_base, len: w.len };
            }
            im
        },
        inventory_mmio_count: usize::from(v.mmio_count).min(v.mmio.len()),
    }
}

#[inline(never)]
fn ptgpu_phase(vm_cptr: u64, gmem_cptr: u64) {
    for i in 0..PTGPU_DEVICES.len() {
        let Some(v) = ptgpu_devs()[i] else {
            continue;
        };
        ptgpu_dev_arc(vm_cptr, gmem_cptr, &PTGPU_DEVICES[i], v);
    }
}

/// The per-device arc -- the full machinery chain in the phase order
/// the runner's marker checker walks.
#[inline(never)]
fn ptgpu_dev_arc(vm_cptr: u64, gmem_cptr: u64, desc: &PtGpuDesc, v: DdenvDevice) {
    unsafe {
        (*ptr::addr_of_mut!(PT_DEV_SET)).write(dev_set_build(&v));
        (*ptr::addr_of_mut!(PT_DEV_DOOR)).write(RealDoor {
            device: dev_set().device_handle,
            gmem: gmem_cptr,
            vm: vm_cptr,
            dma_slot: desc.dma_slot,
        });
        (*ptr::addr_of_mut!(PT_BOOK)).write(PtBook::new());
    }
    dev_cfg_leg(dev_set(), dev_door(), desc);
    dev_iomem_leg(dev_set(), dev_door(), desc, gmem_cptr);
    dev_mirror_leg(dev_set(), dev_door(), desc);
    dev_dma_leg(dev_set(), dev_door(), desc, gmem_cptr);
    ptgpu_msi_leg(desc, &v);
    dev_teardown_leg(dev_set(), dev_door(), desc);
}

/// cfg leg: real dword0 + the masked command write + typed refusals +
/// the authored shadow build (ROM row + prefetch cells included).
/// Shared by every claimed device -- `desc.fatal` picks the e1000's
/// leg_fail/process_exit semantics over the ptgpu arc's
/// record-and-continue verdict form; byte output identical either
/// way on the pass path.
#[inline(never)]
fn dev_cfg_leg(cs: &ClaimSet, dr: &mut RealDoor, desc: &PtGpuDesc) {
    let tag = desc.tag;
    match dr.device_cfg_read(0x00) {
        Ok(dword) => {
            ptp(tag);
            print("cfg dword0=");
            print_hex(u64::from(dword));
            print(" vendor=");
            print_hex(u64::from(dword & 0xffff));
            print(" device=");
            print_hex(u64::from(dword >> 16));
            let real = dword & 0xffff == u32::from(desc.expected_vid)
                && desc
                    .expected_did
                    .is_none_or(|d| dword >> 16 == u32::from(d));
            if real {
                print(desc.real_suffix);
            } else {
                print(" UNEXPECTED\n");
            }
        }
        Err(code) => {
            if desc.fatal {
                leg_fail("cfg-read0", code);
            }
            ptp(tag);
            print("cfg read0 refused rc=");
            print_hex(code);
            print("\n");
            return;
        }
    }
    match dr.device_cfg_read(0x04) {
        Ok(dword) => match dr.device_cfg_write_command((dword as u16) & 0x0407) {
            Ok(()) => {
                ptp(tag);
                print("cfg command write ok\n");
            }
            Err(code) => {
                if desc.fatal {
                    leg_fail("cfg-write-command", code);
                }
                ptp(tag);
                print("cfg command refused rc=");
                print_hex(code);
                print("\n");
            }
        },
        Err(code) => {
            if desc.fatal {
                leg_fail("cfg-read4", code);
            }
            ptp(tag);
            print("cfg read4 refused rc=");
            print_hex(code);
            print("\n");
            return;
        }
    }
    match device_cfg(cs.device_handle, 0x00, DEVICE_CFG_DIR_WRITE, 0) {
        Ok(_) => {
            ptp(tag);
            print("cfg off0 write NOT refused\n");
        }
        Err(code) => {
            ptp(tag);
            print("cfg write refused off=0x00 rc=");
            print_hex(code);
            print("\n");
        }
    }
    match dr.device_cfg_read(0x1000) {
        Ok(_) => {
            ptp(tag);
            print("cfg read 0x1000 NOT refused\n");
        }
        Err(code) => {
            ptp(tag);
            print("cfg read refused off=0x1000 rc=");
            print_hex(code);
            print("\n");
        }
    }
    // Guest-advertised extents -- the inventory-matched decode
    // (33.6's fail-CLOSED bound + the window-range containment
    // walk), minus any curated BARs the descriptor keeps
    // unassigned.
    let mut declared_len = [0u32; SLOT_COUNT];
    let mut mem64_hi = false;
    for bar in 0..BAR_COUNT {
        // The upper dword of a 64-bit BAR is not its own BAR -- a
        // scan that treats it as one invents a phantom row (the
        // 38.2 virtio BAR4's hi half surfaced as "BAR5").
        if mem64_hi {
            mem64_hi = false;
            continue;
        }
        let Ok(lo) = dr.device_cfg_read(0x10 + 4 * bar as u16) else {
            continue;
        };
        if lo == 0 || lo & 1 != 0 {
            continue;
        }
        if desc.curated_mask >> bar & 1 != 0 {
            continue; // authored-but-curated: guest sees unassigned
        }
        let is64 = (lo >> 1) & 3 == 2;
        let base = if is64 && bar + 1 < BAR_COUNT {
            let Ok(hi) = dr.device_cfg_read(0x14 + 4 * bar as u16) else {
                continue;
            };
            (u64::from(hi) << 32) | u64::from(lo & !0xF)
        } else {
            u64::from(lo & !0xF)
        };
        mem64_hi = is64 && bar + 1 < BAR_COUNT;
        declared_len[bar] = declared_extent(cs, tag, bar as u64, base);
    }
    if let Ok(rom) = dr.device_cfg_read(0x30) {
        declared_len[SLOT_COUNT - 1] = rom_declared(cs, rom);
    }
    let built = match CfgShadow::build(dr, declared_len) {
        Ok(s) => s,
        Err(e) => {
            ptp(tag);
            print("shadow build FAILED ");
            print(shadow_err_name(e));
            print("\n");
            if desc.fatal {
                process_exit();
            }
            return;
        }
    };
    unsafe { (*ptr::addr_of_mut!(PT_SHADOW)).write(built) };
    shadow_built_line(tag);
    print(" intpin=");
    print_u64(u64::from(shadow().interrupt_pin()));
    print("\n");
}

/// iomem leg: vspace-map the first chunk cap + a volatile read + the
/// typed-refusal trio (exec / non-iomem / foreign-window). Shared --
/// `desc.iomem_label`/`iomem_off` carry the e1000's STATUS read vs
/// the virtio devices' first-dword read.
#[inline(never)]
fn dev_iomem_leg(cs: &ClaimSet, dr: &mut RealDoor, desc: &PtGpuDesc, gmem_cptr: u64) {
    let tag = desc.tag;
    let win0 = cs.windows[0].cap_slot;
    let rc = vspace_map_frame(win0, desc.mmio_vaddr, FRAME_MAP_WRITE);
    if rc != 0 {
        if desc.fatal {
            leg_fail("vspace-map-iomem", rc);
        }
        ptp(tag);
        print("iomem vspace refused rc=");
        print_hex(rc);
        print("\n");
        return;
    }
    ptp(tag);
    print("iomem vspace map ok phys=");
    print_hex(cs.windows[0].phys_base);
    print("\n");
    let val = unsafe { rd32(desc.mmio_vaddr + desc.iomem_off) };
    ptp(tag);
    print(desc.iomem_label);
    print_hex(u64::from(val));
    print("\n");
    // EXEC refused: the UC-leaf path never grants X.
    match dr.gmem_map_iomem(
        win0,
        desc.refuse_gpa,
        GMAP_PERM_READ | GMAP_PERM_WRITE | GMAP_PERM_EXEC,
    ) {
        Ok(()) => {
            let _ = gmem_unmap(gmem_cptr, desc.refuse_gpa);
            ptp(tag);
            print("gmem_map_iomem exec NOT refused\n");
        }
        Err(code) => {
            ptp(tag);
            print("gmem_map_iomem refused exec rc=");
            print_hex(code);
            print("\n");
        }
    }
    // Non-IoMem cap refused: a plain Frame carries the wrong cap type.
    copy_frame(desc.frame_slots[2], SCRATCH_FRAME_SLOT, "copy-tmp");
    match dr.gmem_map_iomem(desc.frame_slots[2], desc.refuse_gpa, GMAP_RW) {
        Ok(()) => {
            let _ = gmem_unmap(gmem_cptr, desc.refuse_gpa);
            ptp(tag);
            print("gmem_map_iomem non-iomem NOT refused\n");
        }
        Err(code) => {
            ptp(tag);
            print("gmem_map_iomem refused non-iomem rc=");
            print_hex(code);
            print("\n");
        }
    }
    // Foreign-root IoMem is structurally unreachable in-domain -- the
    // claim mints caller-root-owned caps only, and §1.4 blocks the
    // transfer. Recorded verbatim, never claimed (r32_1 host pins hold
    // that gate).
    ptp(tag);
    print("gmem_map_iomem foreign-window UNREACHABLE (own-root caps only)\n");
}

/// mirror leg: per-BAR shadow write (mem64's hi dword first) then
/// `BarMirror::program` on the chunk-granular claim set + the
/// same-hpa exclusivity refusal. Shared -- the e1000 rides it with
/// BAR0 only.
#[inline(never)]
fn dev_mirror_leg(cs: &ClaimSet, dr: &mut RealDoor, desc: &PtGpuDesc) {
    let tag = desc.tag;
    let built = BarMirror::new(shadow(), &cs.windows[..cs.window_count]);
    unsafe { (*ptr::addr_of_mut!(PT_MIRROR)).write(built) };
    for &(bar, gpa) in &desc.mirror_bars[..desc.mirror_bar_count as usize] {
        let bar_off = 0x10u16 + u16::from(bar) * 4;
        if matches!(
            shadow().bar_kind(usize::from(bar)),
            crate::pt::cfgshadow::BarKind::Mem64
        ) {
            match shadow().write(dr, bar_off + 4, 4, 0) {
                Ok(v) => {
                    ptp(tag);
                    print("shadow bar");
                    print_u64(u64::from(bar));
                    print("-hi write verdict=");
                    print(verdict_name(v));
                    print("\n");
                }
                Err(e) => {
                    ptp(tag);
                    print("shadow bar");
                    print_u64(u64::from(bar));
                    print("-hi write FAILED ");
                    print(shadow_err_name(e));
                    print("\n");
                }
            }
        }
        match shadow().write(dr, bar_off, 4, gpa as u32) {
            Ok(v) => {
                ptp(tag);
                print("shadow bar");
                print_u64(u64::from(bar));
                print(" write verdict=");
                print(verdict_name(v));
                print("\n");
            }
            Err(e) => {
                ptp(tag);
                print("shadow bar");
                print_u64(u64::from(bar));
                print(" write FAILED ");
                print(shadow_err_name(e));
                print("\n");
                if desc.fatal {
                    process_exit();
                }
                continue;
            }
        }
        match mirror().program(dr, usize::from(bar), gpa, desc.aperture) {
            Ok(()) => {
                let leaves = mirror().leaf_count(usize::from(bar));
                ptp(tag);
                print("mirror bar");
                print_u64(u64::from(bar));
                print(" mapped leaves=");
                print_u64(leaves as u64);
                print(" gpa=");
                print_hex(gpa);
                print("\n");
            }
            Err(e) => {
                ptp(tag);
                print("mirror bar");
                print_u64(u64::from(bar));
                print(" program FAILED ");
                print(mirror_err_name(e));
                print("\n");
                if desc.fatal {
                    process_exit();
                }
            }
        }
    }
    // The book notes the mapped leaves' GPAs once -- `installed_leaves`
    // is cumulative across BARs, so noting per-BAR re-inserts the
    // earlier bars' leaves and double-counts. Under chunk-granular
    // mints the leaves are the window records' chunks, not per-page
    // slices.
    let mut leaf_gpas = [0u64; 192];
    let n = mirror().installed_leaves(&mut leaf_gpas);
    for l in leaf_gpas[..n].iter() {
        if book().note_iomem_map(*l).is_err() {
            ptp(tag);
            print("book note_iomem FAIL\n");
            if desc.fatal {
                process_exit();
            }
        }
    }
    // The exclusivity leg -- the same-hpa second map must refuse.
    match dr.gmem_map_iomem(cs.windows[0].cap_slot, desc.refuse_gpa2, GMAP_RW) {
        Ok(()) => {
            let _ = dr.gmem_unmap(desc.refuse_gpa2);
            ptp(tag);
            print("gmem_map_iomem exclusive NOT refused\n");
        }
        Err(code) => {
            ptp(tag);
            print("gmem_map_iomem refused exclusive rc=");
            print_hex(code);
            print("\n");
        }
    }
}

/// dma leg: two RAM frames gmem-mapped + minted domain + identity
/// dma_maps + getfault + the attach verdict on the claim's handle --
/// `attach=Ok`/typed-refusal for virtio devices, the e1000's
/// `attach COMMITTED (unexpected)` anomaly form when the
/// tagged-inert handle impossibly accepts.
#[inline(never)]
fn dev_dma_leg(cs: &ClaimSet, dr: &mut RealDoor, desc: &PtGpuDesc, gmem_cptr: u64) {
    let tag = desc.tag;
    copy_frame(desc.frame_slots[0], BLOB_FRAME_SLOT, "copy-dma0");
    copy_frame(desc.frame_slots[1], SCRATCH_FRAME_SLOT, "copy-dma1");
    for (i, (gpa, slot)) in [
        (desc.ram_gpa[0], desc.frame_slots[0]),
        (desc.ram_gpa[1], desc.frame_slots[1]),
    ]
    .iter()
    .enumerate()
    {
        if let Err(code) = gmem_map(gmem_cptr, *slot, *gpa, GMAP_PERM_READ | GMAP_PERM_WRITE) {
            if desc.fatal {
                leg_fail(if i == 0 { "gmem-map-ram0" } else { "gmem-map-ram1" }, code);
            }
            ptp(tag);
            print("gmem-map-ram refused rc=");
            print_hex(code);
            print("\n");
            return;
        }
        if book().note_gmem_map(*gpa).is_err() {
            ptp(tag);
            print("book note_gmem FAIL\n");
            if desc.fatal {
                process_exit();
            }
        }
        ptp(tag);
        print("gmem_map ram gpa=");
        print_hex(*gpa);
        print(" ok\n");
    }
    let Some(dma_auth) = cs.dma_authority else {
        if desc.fatal {
            leg_fail("no-dma-authority", 0);
        }
        ptp(tag);
        print("dma no-authority\n");
        return;
    };
    match dr.dma_domain_create(dma_auth) {
        Ok(domain_cptr) => {
            ptp(tag);
            print("dma domain created cptr=");
            print_u64(domain_cptr);
            print("\n");
        }
        Err(code) => {
            if desc.fatal {
                leg_fail("dma-domain-create", code);
            }
            ptp(tag);
            print("dma domain refused rc=");
            print_hex(code);
            print("\n");
            return;
        }
    }
    for (gpa, slot) in [
        (desc.ram_gpa[0], desc.frame_slots[0]),
        (desc.ram_gpa[1], desc.frame_slots[1]),
    ] {
        match book().dma_map(dr, desc.dma_slot, gpa, slot, 0x1000, GMAP_RW) {
            Ok(()) => {
                ptp(tag);
                print("dma_map iova=gpa ok gpa=");
                print_hex(gpa);
                print("\n");
            }
            Err(e) => {
                ptp(tag);
                print("dma_map FAILED ");
                print(book_err_name(e));
                print("\n");
                if desc.fatal {
                    process_exit();
                }
            }
        }
    }
    match dma_domain_getfault(desc.dma_slot) {
        Ok((reason, iova, id)) => {
            ptp(tag);
            print("dma fault recorded reason=");
            print_u64(reason);
            print(" iova=");
            print_hex(iova);
            print(" id=");
            print_u64(id);
            print("\n");
        }
        Err(_) => {
            ptp(tag);
            print("dma getfault none\n");
        }
    }
    match book().attach(dr, desc.dma_slot, cs.device_handle) {
        Ok(()) => {
            if desc.attach_ok_verdict {
                ptp(tag);
                print("attach=Ok\n");
            } else {
                ptp(tag);
                print("attach COMMITTED (unexpected)\n");
            }
        }
        Err(e) => {
            ptp(tag);
            print("attach refused ");
            print(book_err_name(e));
            if let BookError::Door { code } = e {
                print(" rc=");
                print_hex(code);
            }
            print("\n");
        }
    }
}

/// msi leg: the authored MSI-X surface verbatim -- chain walk, every
/// table entry bound, each bound entry's {addr,data} written through
/// the claimed IoMem, the bounded MSIX-MC arm, then the doorbell
/// verdict on the tagged-inert handle.
#[inline(never)]
fn ptgpu_msi_leg(desc: &PtGpuDesc, v: &DdenvDevice) {
    let tag = desc.tag;
    let handle = dev_set().device_handle;
    let Some(msix) = dev_cap_walk(handle, desc.msi_label) else {
        print("[vmm_smoke] pt ");
        print(tag);
        print(" msi chain no-msix\n");
        return;
    };
    // MSI-X msg-ctrl (u16 @ cap+2): table_size = (field & 0x7FF) + 1.
    let ctrl_dw = device_cfg_read(handle, u64::from(msix)).unwrap_or(0);
    let table_size = (((ctrl_dw >> 16) & 0x7FF) + 1) as u64;
    print("[vmm_smoke] pt ");
    print(tag);
    print(" msi vectors=");
    print_u64(table_size);
    print("\n");
    let (wins, n) = ddenv_windows(v);
    let mut cached_table: u64 = 0;
    let mut bound = 0u64;
    for idx in 0..table_size.min(3) {
        let out_slot = desc.msi_slot0 + idx;
        match msi_dev().bind(dev_door(), idx, PT_I2D_SLOT, desc.msi_badge, out_slot) {
            Ok((addr, data)) => {
                msi_mark_minted(1 << (3 + idx_dev_of(desc)));
                bound += 1;
                print("[vmm_smoke] pt ");
                print(tag);
                print(" msi bound idx=");
                print_u64(idx);
                print(" addr=");
                print_hex(u64::from(addr));
                print(" data=");
                print_hex(u64::from(data));
                print("\n");
                let _ = msi_dev().program(idx, PT_MSI_GUEST_VEC + idx as u8);
                if let Some(table) = msix_table_map(
                    &wins[..n],
                    handle,
                    msix,
                    "msix",
                    desc.msix_vaddr,
                    &mut cached_table,
                ) {
                    let base = table + idx * 16;
                    unsafe {
                        (base as *mut u32).write_volatile(addr);
                        ((base + 4) as *mut u32).write_volatile(data);
                        ((base + 8) as *mut u32).write_volatile(0);
                    }
                    let rd = unsafe { (base as *mut u32).read_volatile() };
                    print("[vmm_smoke] pt ");
                    print(tag);
                    print(" msi table[");
                    print_u64(idx);
                    print("] wrote addr=");
                    print_hex(u64::from(addr));
                    print(" data=");
                    print_hex(u64::from(data));
                    print(" readback=");
                    print_hex(u64::from(rd));
                    print("\n");
                }
            }
            Err(e) => {
                print("[vmm_smoke] pt ");
                print(tag);
                print(" msi refused idx=");
                print_u64(idx);
                print(" rc=");
                print_hex(msi_err_code(e));
                print("\n");
            }
        }
    }
    if bound > 0 {
        match dev_door().device_cfg_write_msix_mc(msix, PT_MSIX_ARM) {
            Ok(()) => {
                let rb = device_cfg_read(handle, u64::from(msix)).unwrap_or(0);
                print("[vmm_smoke] pt ");
                print(tag);
                print(" msi arm mc=");
                print_hex(u64::from(PT_MSIX_ARM));
                print(" readback=");
                print_hex(u64::from(rb));
                print("\n");
            }
            Err(rc) => {
                print("[vmm_smoke] pt ");
                print(tag);
                print(" msi arm refused rc=");
                print_hex(rc);
                print("\n");
            }
        }
    }
    match virtio_notify(handle, 0) {
        Ok(()) => {
            print("[vmm_smoke] pt ");
            print(tag);
            print(" msi doorbell ok\n");
        }
        Err(()) => {
            print("[vmm_smoke] pt ");
            print(tag);
            print(" msi doorbell refused\n");
        }
    }
}

/// The device index inside PTGPU_DEVICES -- the minted-bit selector.
fn idx_dev_of(desc: &PtGpuDesc) -> u8 {
    match desc.record_id {
        0x2000 => 0,
        0x2800 => 1,
        _ => 2,
    }
}

/// The bounded authored-chain walk, generalized for the ptgpu
/// marker family (`pt {tag} msi chain cap@…:…`) -- same 32-deep
/// bounded loop `dev_cap_walk` runs.
#[inline(never)]
fn dev_cap_walk(handle: u64, label: &str) -> Option<u16> {
    let mut cap = match device_cfg_read(handle, 0x34) {
        Ok(dw) => (dw & 0xFF) as u8,
        Err(rc) => {
            print("[vmm_smoke] pt ");
            print(label);
            print(" cfg cap-ptr refused rc=");
            print_hex(rc);
            print("\n");
            return None;
        }
    };
    print("[vmm_smoke] pt ");
    print(label);
    print(" chain ");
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

/// teardown leg: the model's ordered plan over the real doors -- the
/// book's sets feed TearInput, `run` walks it, the order witness is
/// echoed (D=DMA_UNMAP I=GMEM_UNMAP-IoMem R=GMEM_UNMAP-RAM F=frame
/// free A=anchor revoke; quiesce/detach are unwitnessed control
/// legs). Shared -- the e1000's plan is the same shape.
#[inline(never)]
fn dev_teardown_leg(cs: &ClaimSet, dr: &mut RealDoor, desc: &PtGpuDesc) {
    let tag = desc.tag;
    // The plan (~6 KiB) is built straight into `PT_PLAN` -- the
    // domain's four-page stack can't stage it through a local. The
    // sets' immutable borrow of `book` ends with `plan` before `run`
    // needs `&mut book` for the order witness.
    let frames = desc.teardown_frames;
    {
        let (ram, iomem, dma) = book().sets();
        let input = teardown::TearInput {
            domain: Some(desc.dma_slot),
            attached: book().attached(),
            device: cs.device_handle,
            dma,
            iomem,
            ram,
            frames: &frames,
            anchor: None,
        };
        match teardown::plan_into(&input, plan()) {
            Ok(()) => {}
            Err(e) => {
                ptp(tag);
                print("teardown plan FAILED ");
                print(tear_err_name(e));
                print("\n");
                if desc.fatal {
                    process_exit();
                }
                return;
            }
        }
    }
    ptp(tag);
    print("teardown plan steps=");
    print_u64(plan().steps().len() as u64);
    print("\n");
    match teardown::run(dr, plan(), Some(book())) {
        Ok(()) => {
            ptp(tag);
            print("teardown run ok\n");
            // 38.2b: the milestone's detach leg verdict -- printed only
            // when the plan actually carried a Detach step (a device
            // whose attach refused has none; the e1000/vblk cells run
            // no Detach and stay byte-identical).
            if plan()
                .steps()
                .iter()
                .any(|s| matches!(s, teardown::Step::Detach { .. }))
            {
                ptp(tag);
                print("detach=Ok\n");
            }
        }
        Err(e) => {
            // A refusal at the Detach step itself gets its own verbatim
            // line -- the door's rc, same shape as the attach verdict.
            if let teardown::TearError::Door {
                step: teardown::Step::Detach { .. },
                code,
                ..
            } = e
            {
                ptp(tag);
                print("detach refused rc=");
                print_hex(code);
                print("\n");
            }
            ptp(tag);
            print("teardown run FAILED ");
            print(tear_err_name(e));
            print("\n");
            if desc.fatal {
                process_exit();
            }
            return;
        }
    }
    // Emit the whole order line in ONE SYS_PRINT: a per-field write
    // lets a concurrent domain's output split the marker mid-line and
    // the runner greps the line verbatim (the ptvblk x ir0 cell split
    // at `I@0x8007000` behind `[loader]` output). 4096 is the kernel's
    // SYS_PRINT length cap; the real order is a few hundred bytes.
    let mut buf = [0u8; 4096];
    let mut n = 0usize;
    buf_put(&mut buf, &mut n, "[vmm_smoke] pt ");
    if !tag.is_empty() {
        buf_put(&mut buf, &mut n, tag);
        buf_put(&mut buf, &mut n, " ");
    }
    buf_put(&mut buf, &mut n, "teardown order=");
    for (i, (phase, addr)) in book().order_log().iter().enumerate() {
        if i > 0 {
            buf_put(&mut buf, &mut n, ",");
        }
        buf_put(
            &mut buf,
            &mut n,
            match *phase {
                0 => "D",
                1 => "I",
                2 => "R",
                3 => "F",
                _ => "A",
            },
        );
        buf_put(&mut buf, &mut n, "@");
        buf_hex(&mut buf, &mut n, *addr);
    }
    buf_put(&mut buf, &mut n, "\n");
    // SAFETY: only ASCII bytes were written.
    print(unsafe { core::str::from_utf8_unchecked(&buf[..n]) });
}

/// Phase F -- Interrupt leg: BIND on the authored line + the IOAPIC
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
    // physical dest 0 -- written to the flat register file page.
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
            print("[vmm_smoke] pt ioapic second notify coalesced\n");
        }
        _ => { print("[vmm_smoke] pt ioapic second notify NOT coalesced\n"); },
    }
    match ioapic_dev().eoi(door(), page, PT_IRQ_VECTOR) {
        Ok(EoiOutcome::Acked { pins }) => {
            print("[vmm_smoke] pt ioapic eoi acked pins=");
            print_hex(u64::from(pins));
            print("\n");
        }
        _ => { print("[vmm_smoke] pt ioapic eoi NOT acked\n"); },
    }
    match ioapic_dev().notify(door(), page) {
        Ok(NotifyOutcome::Injected { .. }) => {
            print("[vmm_smoke] pt ioapic re-inject ok\n");
        }
        _ => { print("[vmm_smoke] pt ioapic re-inject NOT delivered\n"); },
    }
    // ── 36.5 (A-36-3) authored-trigger legs ────────────────────────
    // n-32-1's conventions keyed on the authored trigger mode: a masked
    // level assert latches `pend` and delivers on the next unmasked
    // notify; a masked edge assert drops outright. The guest surface is
    // unchanged -- these legs re-program the same pin's RTE.
    // 1. Drain the re-inject's in-flight bit so the masked legs start
    //    clean (irr set → the assert would report Coalesced).
    match ioapic_dev().eoi(door(), page, PT_IRQ_VECTOR) {
        Ok(EoiOutcome::Acked { .. }) => {}
        _ => { print("[vmm_smoke] pt ioapic authored drain eoi NOT acked\n"); },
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
        _ => { print("[vmm_smoke] pt ioapic authored masked-level NOT masked\n"); },
    }
    // 3. Unmask (level RTE): the pended assertion delivers on the next
    //    notify -- level self-heals on re-assert, no fresh device action.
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
        _ => { print("[vmm_smoke] pt ioapic authored masked-level NOT delivered\n"); },
    }
    match ioapic_dev().eoi(door(), page, PT_IRQ_VECTOR) {
        Ok(EoiOutcome::Acked { .. }) => {}
        _ => { print("[vmm_smoke] pt ioapic authored level eoi NOT acked\n"); },
    }
    // 4. Masked edge RTE (ISA-style authored shape): assert while
    //    masked → Masked, nothing latched -- n-32-1's drop convention.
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
        _ => { print("[vmm_smoke] pt ioapic authored masked-edge NOT masked\n"); },
    }
    // 5. Unmasked edge: a fresh assert injects per notify (no pend, no
    //    in-flight) -- the authored-edge delivery arm.
    let edge_open: u32 = u32::from(PT_IRQ_VECTOR);
    if ioapic::program_rte(page, ioapic_dev().bound_pin(), edge_open, 0).is_err() {
        leg_fail("ioapic-program-edge", 0);
    }
    match ioapic_dev().notify(door(), page) {
        Ok(NotifyOutcome::Injected { .. }) => {
            print("[vmm_smoke] pt ioapic authored edge re-assert injected\n");
        }
        _ => { print("[vmm_smoke] pt ioapic authored edge re-assert NOT delivered\n"); },
    }
}

/// Phase G -- the model's ordered teardown plan over the real doors.
#[inline(never)]
fn teardown_phase() {
    dev_teardown_leg(set(), door(), &E1000_DESC);
}

/// Phase H -- GCP-6 handshake: anchor revoke (init-side) → cap-death
/// probes → gen-2 re-claim → fresh-cap probes.
#[inline(never)]
fn choreo_phase(gmem_cptr: u64) {
    signal(PT_D2I_LEGS_DONE_SLOT);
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
    // claim's anchor -- the verbatim probe proves the gen-1 handle is
    // dead while the PHASE4-held binding it drove stays live
    // claimless (the drain cell's ruled posture).
    if let Some(v) = *vblk() {
        if virtio_get_status(u64::from(v.handle_slot)).is_err() {
            print("[vmm_smoke] pt vblk gen1 handle dead\n");
        } else {
            print("[vmm_smoke] pt vblk gen1 handle LIVE post-revoke\n");
        }
    }
    // 38.2: the ptgpu claims' anchors fell in the same sweep -- every
    // device leg's caps (cfg handle, IoMem chunks, authored irq) must
    // refuse now, recorded verbatim per device.
    for (i, desc) in PTGPU_DEVICES.iter().enumerate() {
        let Some(v) = ptgpu_devs()[i] else {
            continue;
        };
        let cfg_dead = device_cfg_read(u64::from(v.handle_slot), 0x00).is_err();
        let iomem_dead = if v.mmio_count > 0 && v.mmio[0].cap_slot != DDENV_SLOT_NONE {
            gmem_map_iomem(
                gmem_cptr,
                u64::from(v.mmio[0].cap_slot),
                0x0900_0000 + (i as u64) * 0x1_0000,
                GMAP_RW,
            )
            .is_err()
        } else {
            true
        };
        let irq_dead = v.irq_count == 0
            || v.irq[0].cap_slot == DDENV_SLOT_NONE
            || irq_ack(u64::from(v.irq[0].cap_slot)).is_err();
        if cfg_dead && iomem_dead && irq_dead {
            print("[vmm_smoke] pt ");
            print(desc.tag);
            print(" caps dead (cfg+iomem+irq refused)\n");
        } else {
            print("[vmm_smoke] pt ");
            print(desc.tag);
            print(" cap death INCOMPLETE cfg=");
            print_u64(cfg_dead as u64);
            print(" iomem=");
            print_u64(iomem_dead as u64);
            print(" irq=");
            print_u64(irq_dead as u64);
            print("\n");
        }
    }
    signal(PT_D2I_DEATH_OK_SLOT);
    while i2d_seen & PT_I2D_RECLAIMED == 0 {
        i2d_seen |= wait(PT_I2D_SLOT);
    }
    // Bits 8..15 carry the e1000's gen-2; 16+ pack each ptgpu
    // device's -- mask so the e1000's read stays a single field.
    let gen2 = ((i2d_seen >> PT_GEN_SHIFT) & 0xff) as u32;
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
    // 35.3 (DQ-35-4(a)): the vblk re-provision arc's vmm half -- the
    // fresh claim's attach drains the still-live held binding, then
    // the quiesce/detach legs land the milestone on the gen-2 domain.
    if let Some(v) = *vblk() {
        vblk_arc(v);
        // 37.2: the TCG containment milestone -- the forced-fault leg
        // rides the same gen-2 claim on its own domain arc so the
        // 35.3 lifecycle arc above stays byte-identical.
        vblk_fault_arc(v);
        // 39.6: the fault-injection campaign's second arc -- the
        // adversarial cells on the quarantined domain plus the
        // re-provision-under-fault lattice, riding the same gen-2
        // claim so the arcs above stay byte-identical.
        vblk_fault2_arc(v);
    }
    // 38.2: each ptgpu device's gen-2 re-claim probes -- the re-minted
    // handle's cfg dword0 + the first chunk's vspace map + read,
    // verdicts verbatim. gen comes back through the live env page --
    // the choreo signalled the e1000's gen; the ptgpu records' gens
    // are re-read fresh.
    for (i, desc) in PTGPU_DEVICES.iter().enumerate() {
        if ptgpu_devs()[i].is_none() {
            continue;
        }
        let env2 = unsafe { &*(DDENV_MAP_VADDR as *const Ddenv) };
        let count2 = (env2.device_count as usize).min(env2.devices.len());
        let Some(v2) = env2.devices[..count2]
            .iter()
            .find(|d| {
                d.namespace == 0
                    && d.device_id == desc.record_id
                    && d.class == DDENV_CLASS_GENERIC
            })
            .copied()
        else {
            print("[vmm_smoke] pt ");
            print(desc.tag);
            print(" gen2 record ABSENT\n");
            continue;
        };
        let cfg_ok = device_cfg_read(u64::from(v2.handle_slot), 0x00)
            .map(|d| (d & 0xffff) == 0x1af4)
            .unwrap_or(false);
        let mut iomem_ok = false;
        if v2.mmio_count > 0 && v2.mmio[0].cap_slot != DDENV_SLOT_NONE {
            iomem_ok = vspace_map_frame(
                u64::from(v2.mmio[0].cap_slot),
                desc.gen2_vaddr,
                FRAME_MAP_WRITE,
            ) == 0;
            if iomem_ok {
                let _ = unsafe { rd32(desc.gen2_vaddr) };
            }
        }
        // The env page still carries the gen-1 record -- the gen-2
        // generation arrives packed in the RECLAIMED signal word
        // (bits 16+8i per device; e1000's rides bits 8..15).
        let dev_gen2 = ((i2d_seen >> (16 + 8 * i)) & 0xff) as u32;
        print("[vmm_smoke] pt ");
        print(desc.tag);
        print(" gen2 live gen=");
        print_u64(u64::from(if dev_gen2 != 0 {
            dev_gen2
        } else {
            v2.claim_generation
        }));
        print(" cfg=");
        print_u64(cfg_ok as u64);
        print(" iomem=");
        print_u64(iomem_ok as u64);
        print("\n");
    }
    msi_verdict(i2d_seen);
    signal(PT_D2I_GEN2_OK_SLOT);
    print("[vmm_smoke] pt leg complete\n");
}

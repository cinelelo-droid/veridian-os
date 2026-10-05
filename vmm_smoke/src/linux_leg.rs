//! W4 (KI-2) — the Linux-guest consumer leg: the syscall-driving half
//! of the bzImage consumer. `crate::boot::consumer` holds the pure
//! planning/emulation tables; this file owns the doors (retype, cnode,
//! gmem, vcpu) and the run loop.
//!
//! The leg self-detects: the info page at `PAYLOAD_INFO_VADDR` reads a
//! null magic on every profile whose tar ships no payload members
//! (init maps a zeroed marker page — see `stage_domain_payload`'s
//! Absent arm), and `run` returns without emitting a byte — a
//! non-carrier byte stream stays byte-identical. On the carrier
//! profile the window CNode at child slot 200 carries the staged
//! members and the grant band at 512.. hands this domain its retype
//! budget (the same ADAPTER pools the window staged out of, with the
//! spent draw already behind the watermark).
//!
//! Guest state at entry is authored through the sreg/regs doors:
//! flat-32 protected mode, CS=0x10/DS=ES=SS=FS=GS=0x18 over the staged
//! GDT (a busy-TSS descriptor authored at index 1 keeps the VMCS
//! guest-state checks honest), GDTR over `GDT_GPA`, CR0.PE set, EFER
//! cleared — the guest evolves paging/long mode itself (the VMCS
//! guest_host_masks are zero, so CR0/CR4 writes stay in-guest).
//!
//! The run loop emulates the surface the kernel touches: COM1 output
//! echoes to this domain's serial, `in` replies come from the UART
//! table or the dead-bus default, CPUID answers from the flat feature
//! table, MSR writes apply through the sreg door where it can express
//! them (EFER/FS/GS) and are swallowed — logged — where it cannot
//! (STAR/LSTAR/SFMASK/KERNEL_GS_BASE: the named bound on guest
//! userspace syscall entry; a full `/init` wait-for-KGS land needs a
//! door this lane's surface does not have).

use crate::boot::consumer as con;
use crate::boot::zeropage::ZeroPageInputs;
use crate::boot::{
    acpi, bzimage::BzImage, gdt, hpet, insn, ioapic_guest, pcihost, pic, pit, rtc, uart16550,
    zeropage,
};
use crate::boot::{ACPI_GPA, CMDLINE_GPA, GDT_GPA, KERNEL_GPA, ZPAGE_GPA};
use crate::virtio::blk::{self, BlkBackend};
#[cfg(feature = "w22-virtio-console")]
use crate::virtio::console::{self, ConsoleSink};
use crate::virtio::guestmem::GuestMem;
use crate::virtio::net::{self, NetBackend};
use crate::virtio::pci::{InjectDecision, VirtioPciDevice, VirtioPciError, MSIX_VECTOR_NONE};
use crate::virtio::rng::{self, RngBackend};
use crate::virtio::queue::ValidatedDesc;
use crate::{print, print_hex, print_u64};
use core::sync::atomic::{AtomicU64, Ordering};
use libveridian::syscalls::{
    cnode_move, cnode_revoke, frame_unmap, gmem_map, gmem_map_range, gmem_unmap, retype,
    sched_now_us, tcb_configure, tcb_create, tcb_start, thread_arg0, vcpu_kick,
    vcpu_reg_read, vcpu_reg_write, vcpu_run, vcpu_sreg_read, vcpu_sreg_write,
    vm_inject_interrupt, vm_reset, vspace_map_frame, yield_now,
};
use libveridian::{
    types::RecvOutput, CAP_TYPE_CNODE, CAP_TYPE_FRAME, FRAME_MAP_WRITE, GMAP_PERM_EXEC,
    GMAP_PERM_READ,
    GMAP_PERM_WRITE, CAP_TYPE_ENDPOINT, CAP_TYPE_TCB, ENDPOINT_SIZE_BITS, TCB_SIZE_BITS,
    SYS_ERR_VM_INVALID, SYS_RECV, VCPU_REG_R10, VCPU_REG_R11, VCPU_REG_R12, VCPU_REG_R13, VCPU_REG_R14,
    VCPU_REG_R15, VCPU_REG_R8, VCPU_REG_R9, VCPU_REG_RAX, VCPU_REG_RBP, VCPU_REG_RBX,
    VCPU_REG_RCX, VCPU_REG_RDI, VCPU_REG_RDX, VCPU_REG_RFLAGS, VCPU_REG_RIP, VCPU_REG_RSI,
    VCPU_REG_RSP, VCPU_RUN_EXIT_CPUID, VCPU_RUN_EXIT_DEBUG, VCPU_RUN_EXIT_EPT_VIOLATION,
    VCPU_RUN_EXIT_EXCEPTION,
    VCPU_RUN_EXIT_EXTERNAL_INTERRUPT, VCPU_RUN_EXIT_HALT, VCPU_RUN_EXIT_INVALID_INSTRUCTION,
    VCPU_RUN_EXIT_IO, VCPU_RUN_EXIT_MSR, VCPU_RUN_EXIT_NESTED_PAGING_FAILURE, VCPU_RUN_EXIT_NPF,
    VCPU_RUN_EXIT_PAUSE,
    VCPU_RUN_EXIT_KICK, VCPU_RUN_EXIT_SHUTDOWN, VCPU_RUN_EXIT_TIMER, VCPU_RUN_EXIT_UNKNOWN,
    VCPU_SREG_CR0,
    VCPU_SREG_CR3, VCPU_SREG_CR4,
    VCPU_SREG_CS_AR, VCPU_SREG_CS_BASE, VCPU_SREG_CS_LIMIT, VCPU_SREG_CS_SEL,
    VCPU_SREG_DS_AR, VCPU_SREG_DS_BASE, VCPU_SREG_DS_LIMIT, VCPU_SREG_DS_SEL, VCPU_SREG_EFER,
    VCPU_SREG_ES_AR, VCPU_SREG_ES_BASE, VCPU_SREG_ES_LIMIT, VCPU_SREG_ES_SEL,
    VCPU_SREG_FS_AR, VCPU_SREG_FS_BASE, VCPU_SREG_FS_LIMIT, VCPU_SREG_FS_SEL,
    VCPU_SREG_GDTR_BASE, VCPU_SREG_GDTR_LIMIT, VCPU_SREG_GS_AR, VCPU_SREG_GS_BASE,
    VCPU_SREG_GS_LIMIT, VCPU_SREG_GS_SEL, VCPU_SREG_IDTR_BASE, VCPU_SREG_IDTR_LIMIT,
    VCPU_SREG_LDTR_AR, VCPU_SREG_LDTR_BASE, VCPU_SREG_LDTR_LIMIT, VCPU_SREG_LDTR_SEL,
    VCPU_SREG_SS_AR, VCPU_SREG_SS_BASE, VCPU_SREG_SS_LIMIT, VCPU_SREG_SS_SEL,
    VCPU_SREG_TR_AR, VCPU_SREG_TR_BASE, VCPU_SREG_TR_LIMIT, VCPU_SREG_TR_SEL,
};

#[cfg(feature = "ext-smp-ipi")]
mod smp_entry;

/// Scratch VA the leg stages authored guest pages through (same
/// convention as the blob staging in `main.rs`).
const STAGE_VADDR: u64 = 0x0000_4000_0000_0000;

/// W9 (native-halt-console): scratch VAs for guest-RAM readback —
/// a 4 KiB window and a 2 MiB-aligned window for the huge zero
/// frames (the frame cap's own size decides the leaf shape the
/// vspace door installs).
const STAGE_RD_4K: u64 = 0x0000_4000_0100_0000;
const STAGE_RD_2M: u64 = 0x0000_4000_0200_0000;
const STAGE_WR_4K: u64 = 0x0000_4000_0300_0000;
const STAGE_WR_2M: u64 = 0x0000_4000_0400_0000;

/// W10: the LAPIC stub-page shadow, polled every exit. Lives in .bss
/// — the ring-3 stack is too tight for a 4KiB local under the census
/// frames. Single-threaded leg, accessed via `addr_of_mut!`.
static mut LAPIC_PAGE: [u8; 4096] = [0; 4096];

/// W13: `w9_scan_logbuf`'s scratch — same .bss residency rule as
/// `LAPIC_PAGE` (the census path's locals overflowed the 16K domain
/// stack on the fused tip).
static mut W9_LOGBUF_PAGE: [u8; 4096] = [0; 4096];
static mut W9_LOGBUF_TEXT: [u8; 3072] = [0; 3072];

// ── W11 (virtio-blk): the guest-visible storage device ──────────────
//
// The device model is `crate::virtio::blk` (ADR docs/adr/W11_VIRTIO_BLK.md).
// The leg-side glue has three pieces:
//
//   - a flat VA window aliasing every committed guest-RAM frame at
//     `W11_GVA_BASE + gpa`, because `GuestMem` is a contiguous slice.
//     `GpaMap::read` is re-pointed through it: SYS_FRAME_UNMAP tears
//     every caller mapping of a cap and SYS_VSPACE_MAP_FRAME refuses
//     an occupied VA, so the old map→copy→unmap read path and a shared
//     window cannot coexist — the window makes census reads
//     syscall-free and keeps the window itself permanently live.
//   - the PCI host bridge: no MCFG is staged, so the guest uses
//     mechanism-1 CF8/CFCh; the device sits at bus 0 dev 2 fn 0 (the
//     QEMU virtio-blk-pci topology slot), the platform host bridge
//     answers 00:00.0 (pcihost's i440FX-class header, added by
//     corr-w13-virtio-rng), and every other slot decodes to the
//     dead-bus default.
//   - the generated scratch disk: grant-band 2 MiB frames at
//     W11_DISK_VA, zero + `0x55AA` MBR signature + an ASCII tag —
//     provenance documented in the ADR (a scratch device for the
//     probe leg, not a rootfs).

/// Flat guest-RAM window base — 16 TiB, 2 MiB-aligned (clear of the
/// staging windows at 0x4000_… and the payload pages at 0x6000_…).
const W11_GVA_BASE: u64 = 0x0000_1000_0000_0000;
/// Scratch-disk VA — a private range 16 GiB above the window base,
/// well clear of the window's `ram_size + page` coverage.
const W11_DISK_VA: u64 = W11_GVA_BASE + 0x4_0000_0000;
/// W19 (second-boot): member-snapshot VA -- a private range 32 GiB
/// above the window base, clear of the window and the disk.
const W11_SNAP_VA: u64 = W11_GVA_BASE + 0x8_0000_0000;
/// Snap coverage in 2 MiB frames: 8 frames hold the ~0xDE0_000
/// member image (~3545 pages) with headroom. W22 (blk-persist):
/// the 5-frame budget was sized for the w19 kernel's 2522-page
/// member; this build's member is ~1k pages larger, so the
/// snapshot truncated and the self-relocating `lgdt`
/// pseudo-descriptor page kept boot-1's patched base across the
/// door -- the `retf` #GP at member+0x264 recurred verbatim.
/// W21 (cf9-reset) re-derived the same wall independently: the
/// buildroot member outgrew the 5-frame cap -- the decompressor's
/// in-image GDT/pseudo-descriptor sits at member page ~3540, past
/// the TRUNC boundary, so the committed snapshot never restored
/// it and boot-2's `add [rax+2],rax` self-relocation
/// double-applied (the same `retf` #GP at member+0x264).
const W19SB_SNAP_FRAMES: u64 = 8;
/// The flat window's guest-RAM span (ram_size on this profile) --
/// the w19sb post-commit reads stay inside it, so they alias the
/// guest frames without needing a `GpaMap` record (the kernel
/// member's rec is one of the `w4 gmem dropped` overflow pushes).
const W11_GVA_SPAN: u64 = 0x1000_0000;
/// Disk size: 8 MiB (4×2 MiB frames) = 16,384 sectors — enough for
/// the guest to see a real disk while staying inside the grant band.
const W11_DISK_SECTORS: u64 = 16_384;
const W11_DISK_FRAMES: u64 = W11_DISK_SECTORS * 512 / 0x20_0000;
/// virtio-blk requestq max depth.
const W11_QMAX: u16 = 128;
/// PCI config mechanism-1 ports.
const PCI_CONFIG_ADDR_PORT: u16 = 0xCF8;
const PCI_CONFIG_DATA_PORT: u16 = 0xCFC;
/// Our blk device's `dev` field (00:02.0 — QEMU's virtio-blk-pci slot).
const W11_PCI_DEVNO: u64 = 2;
/// W12 (virtio-net): our net device's `dev` field (00:03.0 — the next
/// virtio-pci function slot after blk's in QEMU's topology).
const W12_PCI_DEVNO: u64 = 3;
/// W12: the net device pins its internal BAR3 page one page above
/// blk's — the flat window extends `pin + 0x1000` to cover it.
const W12_BAR3_PIN_OFF: u64 = 0x1000;
/// W12: net's notify BAR length — `NET_NQ` doorbell pages strided by
/// `NOTIFY_MULTIPLIER` (rxq page + txq page).
const W12_NOTIFY_LEN: u64 = 0x2000;
/// W13 (virtio-rng): our rng device's `dev` field (00:04.0 -- the next
/// virtio-pci function slot after net's).
const W13_PCI_DEVNO: u64 = 4;
/// W13: the rng device pins its internal BAR3 page one page above
/// net's -- the flat window extends `pin + 0x1000` to cover it.
const W13_BAR3_PIN_OFF: u64 = 0x2000;
/// W22 (virtio-console): our console device's `dev` field on bus 0
/// (00:05.0 -- the next virtio-pci function slot after rng's).
#[cfg(feature = "w22-virtio-console")]
const W22_PCI_DEVNO: u64 = 5;
/// W22: the console device pins its internal BAR3 page one page
/// above rng's (blk +0, net +0x1000, rng +0x2000) -- the flat window
/// extends `pin + 0x1000` to cover it.
#[cfg(feature = "w22-virtio-console")]
const W22_BAR3_PIN_OFF: u64 = 0x3000;
/// W22: the console notify BAR length -- `CONSOLE_NQ` doorbell pages
/// strided by `NOTIFY_MULTIPLIER` (receiveq page, then transmitq
/// page; net's two-page scheme verbatim).
#[cfg(feature = "w22-virtio-console")]
const W22_NOTIFY_LEN: u64 = 0x2000;
/// BAR3's field range inside cfg space (offset of BAR3's low dword).
const CFG_BAR3_LO: u16 = 0x1C;

/// W9 census: one committed GPA range → its backing caps. `cptr`
/// resolves page-index 0 of the range; page `i` resolves at
/// `cptr + (i << 12)` (the root CNode's 12-bit radix + a radix-12
/// window CNode — see `lookup_slot_cap`'s low-bits-first walk).
#[derive(Clone, Copy)]
struct GpaRec {
    gpa: u64,
    pages: u64,
    cptr: u64,
    /// Pages one cap covers: 1 for the 4 KiB legs, 512 for a 2 MiB leaf.
    cap_pages: u64,
}

/// W9 census: the committed-GPA table the run loop fills while
/// mapping guest RAM, so the halt arm can read the guest's own
/// state (stack frame, IDT, page tables) at the silent park.
/// W21 (cf9-reset): the map lives in BSS (`GPA_MAP` below) -- at
/// 256 recs the struct is ~8 KiB, too heavy for the domain stack's
/// deepest census chain.
struct GpaMap {
    // W21 (cf9-reset): 64 slots provably under-covers a 256 MiB
    // guest -- the zero-window pushes alone batch ~128 recs, so
    // top-of-RAM records (percpu image, late task stacks) silently
    // dropped and every census read there short-stopped. 256 slots
    // covers this image with room for the authored/pinned pages.
    recs: [GpaRec; 256],
    len: usize,
    /// Pushes past `recs` capacity land here instead of vanishing
    /// silently -- reported on the `w4 gmem` census line so the next
    /// overflow announces itself (corr-w15-exception-delivery).
    dropped: u64,
    /// W11 (virtio-blk): the flat VA window over the same frames —
    /// `win_base + gpa` aliases page `gpa` for every recorded range.
    /// `win_len` is the covered GPA span (0 = absent → the legacy
    /// map→copy→unmap path below still runs).
    win_base: u64,
    win_len: u64,
    /// W11: one page absent from the flat window (a nested index-0
    /// cap shares its cptr with the containing CNode and cannot be
    /// re-resolved for `VSPACE_MAP_FRAME`). `u64::MAX` = none. Reads
    /// short-stop on it rather than returning stale bytes.
    hole_gpa: u64,
    /// W19 (second-boot): the kernel member's guest-physical span.
    /// The flat window at member GPAs >= page 1 aliases the live
    /// guest frames (same caps the commit maps into gmem); page 0 is
    /// the window's unresolvable slot-0 hole, whose frame the loader
    /// also parks read-only at PAYLOAD_HDR_VADDR.
    mem_base: u64,
    mem_pages: u64,
}

static mut GPA_MAP: GpaMap = GpaMap::new();

impl GpaMap {
    const fn new() -> Self {
        GpaMap {
            recs: [GpaRec {
                gpa: 0,
                pages: 0,
                cptr: 0,
                cap_pages: 0,
            }; 256],
            len: 0,
            dropped: 0,
            win_base: 0,
            win_len: 0,
            hole_gpa: u64::MAX,
            mem_base: 0,
            mem_pages: 0,
        }
    }

    /// W11: mark the flat window live. Called only after every
    /// recorded frame is mapped at `win_base + gpa`; `win_len` is the
    /// span the model's `GuestMem` may index (ram_size, plus one page
    /// when the pinned MSI-X BAR3 frame is committed).
    fn set_window(&mut self, win_base: u64, win_len: u64) {
        self.win_base = win_base;
        self.win_len = win_len;
    }

    fn push(&mut self, gpa: u64, pages: u64, cptr: u64, cap_pages: u64) {
        if self.len < self.recs.len() {
            self.recs[self.len] = GpaRec {
                gpa,
                pages,
                cptr,
                cap_pages,
            };
            self.len += 1;
        } else {
            self.dropped += 1;
        }
    }

    /// Copy guest-physical bytes at `gpa` into `out`. When the W11
    /// flat window is live the read is a direct copy out of
    /// `win_base + gpa` — no map/unmap round trip, and crucially no
    /// `SYS_FRAME_UNMAP` (that door removes every caller mapping of
    /// the cap, which would tear the virtio model's `GuestMem` view
    /// out from under it mid-service). Otherwise the legacy
    /// map→copy→unmap path runs unchanged. Returns bytes copied
    /// (stops at the first unrecorded hole).
    fn read(&self, mut gpa: u64, out: &mut [u8]) -> usize {
        let mut got = 0usize;
        while got < out.len() {
            let rec = self
                .recs
                .iter()
                .take(self.len)
                .find(|r| gpa >= r.gpa && gpa < r.gpa + r.pages * 4096);
            let Some(rec) = rec else { break };
            let rec_end = rec.gpa + rec.pages * 4096;
            if self.win_len != 0 {
                if gpa >= self.win_len {
                    break;
                }
                if gpa >= self.hole_gpa && gpa.wrapping_sub(self.hole_gpa) < 4096 {
                    break;
                }
                let take =
                    core::cmp::min((out.len() - got) as u64, rec_end - gpa) as usize;
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        (self.win_base + gpa) as *const u8,
                        out.as_mut_ptr().add(got),
                        take,
                    );
                }
                got += take;
                gpa += take as u64;
                continue;
            }
            let cap_size = (rec.cap_pages * 4096) as usize;
            let cap_index = ((gpa - rec.gpa) / (cap_size as u64)) << 12;
            let frame_cptr = rec.cptr + cap_index;
            let frame_off = ((gpa - rec.gpa) % (cap_size as u64)) as usize;
            let vaddr = if rec.cap_pages == 512 {
                STAGE_RD_2M
            } else {
                STAGE_RD_4K
            };
            if vspace_map_frame(frame_cptr, vaddr, 0) != 0 {
                break;
            }
            let take = core::cmp::min(out.len() - got, cap_size - frame_off);
            unsafe {
                core::ptr::copy_nonoverlapping(
                    (vaddr as usize + frame_off) as *const u8,
                    out.as_mut_ptr().add(got),
                    take,
                );
            }
            let _ = frame_unmap(frame_cptr);
            got += take;
            gpa += take as u64;
        }
        got
    }

    fn read_u64(&self, gpa: u64) -> Option<u64> {
        let mut b = [0u8; 8];
        if self.read(gpa, &mut b) == 8 {
            Some(u64::from_le_bytes(b))
        } else {
            None
        }
    }

    /// Copy `buf` into guest-physical `gpa` — mirror of `read` (the
    /// w10 LAPIC stub page is real guest RAM; the leg writes the
    /// live TMCCT countdown back so the guest's calibrate loop sees
    /// it move).
    fn write(&self, mut gpa: u64, buf: &[u8]) -> usize {
        let mut put = 0usize;
        while put < buf.len() {
            let rec = self
                .recs
                .iter()
                .take(self.len)
                .find(|r| gpa >= r.gpa && gpa < r.gpa + r.pages * 4096);
            let Some(rec) = rec else { break };
            let cap_size = (rec.cap_pages * 4096) as usize;
            let cap_index = ((gpa - rec.gpa) / (cap_size as u64)) << 12;
            let frame_cptr = rec.cptr + cap_index;
            let frame_off = ((gpa - rec.gpa) % (cap_size as u64)) as usize;
            let vaddr = if rec.cap_pages == 512 {
                STAGE_WR_2M
            } else {
                STAGE_WR_4K
            };
            if vspace_map_frame(frame_cptr, vaddr, FRAME_MAP_WRITE) != 0 {
                break;
            }
            let take = core::cmp::min(buf.len() - put, cap_size - frame_off);
            unsafe {
                core::ptr::copy_nonoverlapping(
                    buf.as_ptr().add(put),
                    (vaddr as usize + frame_off) as *mut u8,
                    take,
                );
            }
            let _ = frame_unmap(frame_cptr);
            put += take;
            gpa += take as u64;
        }
        put
    }

}

/// W9 census: 4-level guest pagewalk (`CR0.PG`+`EFER.LMA` — the
/// guest's own translation, so linear RSP/IDTR.base resolve to
/// the GPAs the committed ranges cover).
fn w9_walk(gmap: &GpaMap, cr3: u64, va: u64) -> Option<u64> {
    let mut table = cr3 & 0x000F_FFFF_FFFF_F000;
    for level in (1u8..=4).rev() {
        let shift = 12 + 9 * (level as u64 - 1);
        let idx = (va >> shift) & 0x1FF;
        let ent = gmap.read_u64(table + idx * 8)?;
        if ent & 1 == 0 {
            return None;
        }
        if level > 1 && ent & 0x80 != 0 {
            let mask = (1u64 << shift) - 1;
            return Some((ent & 0x000F_FFFF_FFFF_F000 & !mask) + (va & mask));
        }
        table = ent & 0x000F_FFFF_FFFF_F000;
    }
    Some(table + (va & 0xFFF))
}

/// W9 census: linear-address read via the guest's own page tables.
fn w9_read_lin_u64(gmap: &GpaMap, cr3: u64, va: u64) -> Option<u64> {
    gmap.read_u64(w9_walk(gmap, cr3, va)?)
}

/// W10 census: the LAPIC model + the guest-visible stub page at a
/// park — names which gate (SVR enable / LVTT vector+mask / TMICT
/// arm / due latch) is holding the tick back.
fn w10_lapic_dump(gmap: &GpaMap, lapic: &con::Lapic, pit2: &con::Pit2) {
    let (lvtt, svr, tmict, tmcct, pending) = lapic.state();
    print("[vmm_smoke] w10 lapic lvtt=");
    print_hex(u64::from(lvtt));
    print(" svr=");
    print_hex(u64::from(svr));
    print(" tmict=");
    print_u64(tmict);
    print(" tmcct=");
    print_u64(tmcct);
    print(" pending=");
    print_u64(pending as u64);
    // W24 (guest-tick): the armed deadline + real-fire census
    // at the park -- a parked sleep names its wake in guest
    // TSC.
    print(" dl=");
    print_hex(lapic.tsc_deadline());
    print(" fires=");
    print_u64(lapic.tsc_fires());
    print("\n");
    for off in [0x20u64, 0x30, 0x80, 0xb0, 0xf0, 0x300, 0x310, 0x320, 0x380, 0x390, 0x3e0] {
        let mut w = [0u8; 4];
        if gmap.read(con::LAPIC_STUB_GPA + off, &mut w) == 4 {
            print("[vmm_smoke] w10 lapic page+");
            print_hex(off);
            print("=");
            print_hex(u64::from(u32::from_le_bytes(w)));
            print("\n");
        }
    }
    let (a0, c0, irq0, a2, c2, gate, out2) = pit2.state();
    print("[vmm_smoke] w10 pit2 ch0_armed=");
    print_u64(a0);
    print(" ch0_count=");
    print_u64(c0);
    print(" irq0=");
    print_u64(irq0);
    print(" ch2_armed=");
    print_u64(a2);
    print(" ch2_count=");
    print_u64(c2);
    print(" gate=");
    print_u64(gate);
    print(" out2=");
    print_u64(out2);
    print("\n");
}

/// W17 (producer-absence): the park answers "which producer should
/// be armed" only from guest state — so this probe dumps it
/// verbatim: the ioapic REDTBL (which lines the guest armed before
/// it parked, and the vector each expects) plus a guest task walk.
/// Every task_struct carries pid/comm/__state/thread.sp; a blocked
/// (non-running) thread's kernel stack names the call site it
/// sleeps inside — the same text-word sieve the w9 stack census
/// uses, resolved offline against the guest's own symbols.
fn w17_halt_probe(gmap: &GpaMap, vcpu_cptr: u64, ioapic: &ioapic_guest::IoApic) {
    let cr3 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3).unwrap_or(0);
    print("[vmm_smoke] w17 ioapic:");
    for pin in 0u8..24 {
        let rte = ioapic_guest::IoApic::decode_rte(pin, ioapic.rte(pin));
        if !rte.masked || rte.vector != 0 {
            print(" p");
            print_u64(pin as u64);
            print("=v");
            print_hex(rte.vector as u64);
            print(if rte.level { "/L" } else { "/e" });
            print(if rte.masked { "m" } else { "u" });
            print(" d");
            print_hex(rte.dest as u64);
        }
    }
    print(" pend=");
    print_hex(ioapic.pending_out() as u64);
    print("\n");
    // Guest task walk — init_task VAs come from the running guest's
    // own symbol table (nokaslr: link-time = run-time); member
    // offsets from the same build's generated headers.
    const INIT_TASK: u64 = 0xffff_ffff_82c0_ca00;
    const OFF_TASKS: u64 = 1320;
    const OFF_PID: u64 = 1520;
    const OFF_COMM: u64 = 1992;
    const OFF_STATE: u64 = 24;
    const OFF_SP: u64 = 3080;
    let head = INIT_TASK + OFF_TASKS;
    let mut cur = w9_read_lin_u64(gmap, cr3, head);
    let mut seen = 0u64;
    while let Some(c) = cur {
        if c == head || seen >= 24 {
            break;
        }
        seen += 1;
        let t = c.wrapping_sub(OFF_TASKS);
        let pid = w9_read_lin_u64(gmap, cr3, t + OFF_PID).unwrap_or(0);
        let state = w9_read_lin_u64(gmap, cr3, t + OFF_STATE).unwrap_or(0);
        let sp = w9_read_lin_u64(gmap, cr3, t + OFF_SP).unwrap_or(0);
        let mut comm = [0u8; 16];
        for (i, b) in comm.iter_mut().enumerate() {
            let Some(gpa) = w9_walk(gmap, cr3, t + OFF_COMM + i as u64) else {
                break;
            };
            let mut w = [0u8; 1];
            if gmap.read(gpa, &mut w) != 1 || w[0] == 0 {
                break;
            }
            *b = w[0];
        }
        print("[vmm_smoke] w17 task pid=");
        print_u64(pid & 0xffff_ffff);
        print(" tgid=");
        print_u64(pid >> 32);
        print(" comm=");
        match core::str::from_utf8(&comm) {
            Ok(s) => {
                print(s);
            }
            Err(_) => {
                print("?");
            }
        }
        print(" state=");
        print_hex(state);
        print(" sp=");
        print_hex(sp);
        print("\n");
        if state != 0 {
            // A blocked thread's stack: the text-range words are its
            // blocked call chain — print them verbatim.
            for i in 0u64..96 {
                let Some(w) = w9_read_lin_u64(gmap, cr3, sp + i * 8) else {
                    break;
                };
                if (0xffff_ff80_0000_0000..=0xffff_ffff_ffff_ffff).contains(&w) {
                    print("[vmm_smoke] w17 t");
                    print_u64(pid & 0xffff_ffff);
                    print(" stk+");
                    print_hex(i * 8);
                    print("=");
                    print_hex(w);
                    print("\n");
                }
            }
        }
        cur = w9_read_lin_u64(gmap, cr3, c);
    }
}

/// W21 (cf9-reset): the guest's own vector->irq dispatch read back
/// verbatim -- `vector_irq[v]` holds the `irq_desc*` a delivered
/// vector enters, the desc's `irq_common_data.msi_desc` names the
/// irq number and the message data the guest itself composed. When
/// two functions' tables carry the same message data, this is the
/// arbiter: which irq the delivery actually dispatched to.
/// Symbol VAs are link-time (nokaslr payload); member offsets from
/// the same build's headers (msi_desc: irq@0, dev@8, msg@16,
/// msg.data@24; irq_common_data.msi_desc@16).
fn w21_vecirq_dump(gmap: &GpaMap, vcpu_cptr: u64) {
    let cr3 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3).unwrap_or(0);
    const PERCPU_OFF: u64 = 0xffff_ffff_82b3_5c40;
    // The percpu image and every kmalloc'd desc/msi chain member
    // all live in the kernel direct map -- subtract the window base
    // for the GPA and read the model's memory directly (the page
    // walk is the fragile leg here, not the layout).
    const DIRECT_MAP: u64 = 0xffff_8880_0000_0000;
    // `__per_cpu_offset[cpu]` is the byte delta `per_cpu_ptr` adds
    // to a percpu symbol's link VA (not a base pointer): runtime VA
    // = sym + off (wrapping). This guest reads off=0xffff88808bc8c000,
    // putting cpu0's image at direct-map VA 0xffff88800f414ae0.
    let Some(off) = w9_read_lin_u64(gmap, cr3, PERCPU_OFF) else {
        print("[vmm_smoke] w21 vecirq: percpu off unread\n");
        return;
    };
    print("[vmm_smoke] w21 vecirq off=");
    print_hex(off);
    print(" win=");
    print_hex(gmap.win_len);
    print(" pa21=");
    print_hex(
        0xffff_ffff_8378_aae0u64
            .wrapping_add(off)
            .wrapping_add(0x21 * 8)
            .wrapping_sub(DIRECT_MAP),
    );
    print(" rd21=");
    print_hex(
        gmap.read_u64(
            0xffff_ffff_8378_aae0u64
                .wrapping_add(off)
                .wrapping_add(0x21 * 8)
                .wrapping_sub(DIRECT_MAP),
        )
        .unwrap_or(u64::MAX),
    );
    print("\n");
    let gpa_of = |va: u64| -> Option<u64> {
        if va >= DIRECT_MAP {
            Some(va - DIRECT_MAP)
        } else {
            w9_walk(gmap, cr3, va)
        }
    };
    // W21: init_top_pgt (the kernel's master page table, symbol
    // 0xffffffff82c30000 this build) -- the running task's cr3 does
    // not carry the vmalloc window where ioremap lives, so pdev
    // ->msix_base / desc->pci.mask_base VAs must be walked against
    // the swapper root. Text mappings resolve under cr3; the GPA
    // the walk yields is the pgt frame itself.
    let pgt_gpa = w9_walk(gmap, cr3, 0xffff_ffff_82c3_0000).unwrap_or(0);
    print("[vmm_smoke] w21 vecirq pgt=");
    print_hex(pgt_gpa);
    print("\n");
    let map_of = |va: u64| -> u64 {
        if va >= DIRECT_MAP && va < 0xffff_c900_0000_0000 {
            va - DIRECT_MAP
        } else if pgt_gpa != 0 {
            w9_walk(gmap, pgt_gpa, va).unwrap_or(0)
        } else {
            0
        }
    };
    // W21: distinct msi_desc.dev values (struct device* on each
    // pdev) collected across the vector sweep for the resource
    // scan at the tail.
    let mut pdev_list = [0u64; 8];
    let mut pdev_n = 0usize;
    for v in 0x20u64..0x28 {
        let va = 0xffff_ffff_8378_aae0u64
            .wrapping_add(off)
            .wrapping_add(v * 8);
        let Some(desc) = gpa_of(va).and_then(|pa| gmap.read_u64(pa)) else {
            continue;
        };
        let mut irq = u64::MAX;
        let mut md = u64::MAX;
        let mut act = u64::MAX;
        let mut ks = u64::MAX;
        let mut hirq = u64::MAX;
        let mut hwirq = u64::MAX;
        let mut st = u64::MAX;
        let mut st2 = u64::MAX;
        let mut kp = u64::MAX;
        let mut ah = u64::MAX;
        let mut did = u64::MAX;
        let mut cb = u64::MAX;
        let mut nx = u64::MAX;
        let mut nm = u64::MAX;
        let mut mpv = u64::MAX;
        let mut nm2 = u64::MAX;
        let mut nm3 = u64::MAX;
        let mut nm4 = u64::MAX;
        let mut mb = u64::MAX;
        let mut mbg = u64::MAX;
        let mut mi = u64::MAX;
        let mut phw = u64::MAX;
        if desc >= DIRECT_MAP {
            // irq_desc (this build: irq_common_data is 40B -- NUMA
            // node + effective_affinity -- so irq_data ends @96):
            // msi_desc@16, kstat_irqs@96 (the static `irq_stats`
            // percpu symbol; cpu0's count lives at ptr+off),
            // handle_irq@104, action@112, status@120, core_state@124.
            // ks>0 means the vector actually dispatched.
            let mut msi_val = u64::MAX;
            if let Some(msi) = gpa_of(desc + 16).and_then(|pa| gmap.read_u64(pa)) {
                msi_val = msi;
                if msi >= DIRECT_MAP {
                    irq = gpa_of(msi)
                        .and_then(|pa| gmap.read_u64(pa))
                        .map(|x| x & 0xffff_ffff)
                        .unwrap_or(u64::MAX);
                    md = gpa_of(msi + 24)
                        .and_then(|pa| gmap.read_u64(pa))
                        .map(|x| x & 0xffff_ffff)
                        .unwrap_or(u64::MAX);
                }
            }
            let msi = msi_val;
            if let Some(kptr) = gpa_of(desc + 96).and_then(|pa| gmap.read_u64(pa)) {
                kp = kptr;
                let kva = kptr.wrapping_add(off);
                ks = gpa_of(kva)
                    .and_then(|pa| gmap.read_u64(pa))
                    .map(|x| x & 0xffff_ffff)
                    .unwrap_or(u64::MAX);
            }
            if let Some(h) = gpa_of(desc + 104).and_then(|pa| gmap.read_u64(pa)) {
                hirq = h;
            }
            // W21: irq_data.hwirq@desc+48 -- the vector the irq
            // domain bound; md (msi msg.data) is what the driver
            // wrote into the table. hw!=md names a crossed
            // hwirq/msg pair verbatim.
            if let Some(hw) = gpa_of(desc + 48).and_then(|pa| gmap.read_u64(pa)) {
                hwirq = hw;
            }
            // W21: irq_data.parent@desc+80 -- the vector-domain
            // irq_data; its hwirq (parent+8) is the APIC vector the
            // compose actually wrote. Desc-side hwirq (entry idx)
            // and parent hwirq (vector) diverging at compose time
            // is what crossed data would look like in-table.
            if let Some(pd) = gpa_of(desc + 80).and_then(|pa| gmap.read_u64(pa)) {
                if pd >= DIRECT_MAP {
                    phw = gpa_of(pd + 8)
                        .and_then(|pa| gmap.read_u64(pa))
                        .unwrap_or(u64::MAX);
                }
            }
            // W21: msi_desc.msi_index@+80 (u16) -- the table slot
            // pci_msix_desc_addr writes to.
            if msi >= DIRECT_MAP {
                if let Some(ix) = gpa_of(msi + 80).and_then(|pa| gmap.read_u64(pa)) {
                    mi = ix & 0xffff;
                }
            }
            if let Some(a) = gpa_of(desc + 112).and_then(|pa| gmap.read_u64(pa)) {
                act = a;
            }
            if let Some(s) = gpa_of(desc + 120).and_then(|pa| gmap.read_u64(pa)) {
                st = s & 0xffff_ffff;
            }
            if let Some(s2) = gpa_of(desc + 124).and_then(|pa| gmap.read_u64(pa)) {
                st2 = s2 & 0xffff_ffff;
            }
            // W21: irqaction {handler@0, dev_id@8, next@24,
            // name@72} -- dev_id is the virtqueue* for per-vq
            // actions; name is the request_irq devname
            // ("virtioN-{req.X,config}") which names the action's
            // true owner. cb/nx read below name which device an
            // action chain belongs to.
            if act >= DIRECT_MAP && msi >= DIRECT_MAP {
                ah = gpa_of(act)
                    .and_then(|pa| gmap.read_u64(pa))
                    .unwrap_or(u64::MAX);
                let vq = gpa_of(act + 8)
                    .and_then(|pa| gmap.read_u64(pa))
                    .unwrap_or(u64::MAX);
                did = vq;
                if vq >= DIRECT_MAP {
                    cb = gpa_of(vq + 16)
                        .and_then(|pa| gmap.read_u64(pa))
                        .unwrap_or(u64::MAX);
                }
                nx = gpa_of(act + 24)
                    .and_then(|pa| gmap.read_u64(pa))
                    .unwrap_or(u64::MAX);
                let nmp = gpa_of(act + 72)
                    .and_then(|pa| gmap.read_u64(pa))
                    .unwrap_or(u64::MAX);
                if nmp >= DIRECT_MAP {
                    nm = gpa_of(nmp)
                        .and_then(|pa| gmap.read_u64(pa))
                        .unwrap_or(u64::MAX);
                }
                // W21: msi_desc.dev@+8 names the owning pci_dev
                // (kobject.name@dev+0 -> "0000:00:0X.0") -- which
                // device a desc belongs to, against the action's.
                // pci.mask_base sits in the desc's trailing union
                // (~+96..+136 depending on config) -- scan for the
                // vmalloc-window ioremap VA and walk it to a GPA.
                for i in (96..140u64).step_by(8) {
                    let q = gpa_of(msi + i)
                        .and_then(|pa| gmap.read_u64(pa))
                        .unwrap_or(0);
                    if (0xffff_c900_0000_0000..0xffff_d800_0000_0000).contains(&q) {
                        mb = q;
                        mbg = map_of(q);
                    }
                }
                let mdv = gpa_of(msi + 8)
                    .and_then(|pa| gmap.read_u64(pa))
                    .unwrap_or(u64::MAX);
                mpv = mdv;
                if mdv >= DIRECT_MAP
                    && pdev_n < pdev_list.len()
                    && !pdev_list[..pdev_n].contains(&mdv)
                {
                    pdev_list[pdev_n] = mdv;
                    pdev_n += 1;
                }
                if mdv >= DIRECT_MAP {
                    let nmp2 = gpa_of(mdv)
                        .and_then(|pa| gmap.read_u64(pa))
                        .unwrap_or(u64::MAX);
                    if nmp2 >= DIRECT_MAP {
                        nm2 = gpa_of(nmp2)
                            .and_then(|pa| gmap.read_u64(pa))
                            .unwrap_or(u64::MAX);
                    }
                    let nmp3 = gpa_of(mdv + 8)
                        .and_then(|pa| gmap.read_u64(pa))
                        .unwrap_or(u64::MAX);
                    if nmp3 >= DIRECT_MAP {
                        nm3 = gpa_of(nmp3)
                            .and_then(|pa| gmap.read_u64(pa))
                            .unwrap_or(u64::MAX);
                    }
                    // Name tail: "0000:00:0X.0" -- the slot byte
                    // says blk (00:03.0) vs rng (00:04.0).
                    let nmp4 = nmp2.wrapping_add(8);
                    if nmp4 >= DIRECT_MAP {
                        nm4 = gpa_of(nmp4)
                            .and_then(|pa| gmap.read_u64(pa))
                            .unwrap_or(u64::MAX);
                    }
                }
            }
        }
        print("[vmm_smoke] w21 vecirq v=");
        print_hex(v);
        print(" desc=");
        print_hex(desc);
        print(" irq=");
        print_u64(irq);
        print(" md=");
        print_hex(md);
        print(" act=");
        print_hex(act);
        print(" ks=");
        print_u64(ks);
        print(" kp=");
        print_hex(kp);
        print(" h=");
        print_hex(hirq);
        print(" hw=");
        print_hex(hwirq);
        print(" st=");
        print_hex(st);
        print(" st2=");
        print_hex(st2);
        print(" ah=");
        print_hex(ah);
        print(" did=");
        print_hex(did);
        print(" cb=");
        print_hex(cb);
        print(" nx=");
        print_hex(nx);
        print(" nm=");
        print_hex(nm);
        print(" mpv=");
        print_hex(mpv);
        print(" nm2=");
        print_hex(nm2);
        print(" nm3=");
        print_hex(nm3);
        print(" nm4=");
        print_hex(nm4);
        print(" mb=");
        print_hex(mb);
        print(" mbg=");
        print_hex(mbg);
        print(" mi=");
        print_u64(mi);
        print(" phw=");
        print_hex(phw);
        print("\n");
    }
    // W21: the RNG table itself (BAR3 pinned at +0x2000) --
    // entry0/entry1 data as committed. If blk's writes crossed
    // into rng's page, entry1 reads blk's 0x22; if rng's writes
    // went to blk's page, rng's table keeps the unmasked 0xef.
    let rt0 = gmap.read_u64(0x1000_2008).unwrap_or(u64::MAX);
    let rt1 = gmap.read_u64(0x1000_2018).unwrap_or(u64::MAX);
    print("[vmm_smoke] w21 rngtbl e0=");
    print_hex(rt0 & 0xffff_ffff);
    print(" e1=");
    print_hex(rt1 & 0xffff_ffff);
    print("\n");
    // W21: the full table fingerprint at every BAR-page candidate
    // -- {addr_lo, addr_hi, data, ctrl} per entry. Which page (if
    // any) carries a real MSI table names the page the guest's
    // writes actually reached; the blk page's entries alone leave
    // the writer's identity ambiguous.
    for pg in 0..4u64 {
        let base = 0x1000_0000 + pg * 0x1000;
        print("[vmm_smoke] w21 tbl pg");
        print_u64(pg);
        for e in 0..2u64 {
            let d = gmap.read_u64(base + e * 16 + 8).unwrap_or(0);
            print(" e");
            print_u64(e);
            print("d=");
            print_hex(d & 0xffff_ffff);
        }
        print("\n");
    }
    // W21: scan each observed pdev->dev for the BAR3-window
    // starts (0x1000_0000..0x1000_3000) -- resource[] follows
    // `dev` in pci_dev, so a start value here is the device's
    // own resource record verbatim.
    for (di, dvp) in pdev_list[..pdev_n].iter().enumerate() {
        let dv = *dvp;
        if dv < DIRECT_MAP {
            continue;
        }
        for i in 0..128u64 {
            let q = gpa_of(dv + i * 8)
                .and_then(|pa| gmap.read_u64(pa))
                .unwrap_or(0);
            if (0x1000_0000..=0x1000_4000).contains(&q) {
                print("[vmm_smoke] w21 pdevres d");
                print_u64(di as u64);
                print(" o");
                print_u64(i);
                print("=");
                print_hex(q);
                print("\n");
            }
        }
        // W21: find pdev->msix_base the same way -- an ioremap'd
        // VA lives in the vmalloc window (0xffffc900..0xffffd800)
        // well past resource[]. Walk each hit to its GPA: the page
        // the device's pci_write_msg_msix actually scribbles.
        for i in 96..512u64 {
            let q = gpa_of(dv + i * 8)
                .and_then(|pa| gmap.read_u64(pa))
                .unwrap_or(0);
            if (0xffff_c900_0000_0000..0xffff_d800_0000_0000).contains(&q) {
                let g = map_of(q);
                print("[vmm_smoke] w21 msixva d");
                print_u64(di as u64);
                print(" o");
                print_u64(i);
                print("=");
                print_hex(q);
                print(" gpa=");
                print_hex(g);
                print("\n");
            }
        }
    }
}

// -- W15 (halt-wake): the parked service leg ----------------------
//
// A HLTed vCPU makes no exits, so the per-exit service quantum
// stops dead and every timer/wire/device source freezes with it --
// the dead-park this lane closes. The HALT arm's park loop debits
// the identical quantum each poll through this bundle: PIT ch0 /
// RTC / HPET comparators / the LAPIC LVT (both TMCCT and TSC-
// deadline modes live inside `Lapic::tick`), the UART wire leg and
// its scripted-input arm, and the virtio drains (a kicked request
// completes while the guest waits on its interrupt). Two legs are
// intentionally absent: the LAPIC MMIO page poll (a parked vCPU
// writes no registers -- the file's copy is already the guest's
// program) and the ICR census (its tally can only change on a
// guest write, so it cannot transition while parked).

/// Park-loop bound -- each poll is one ~10 ms service quantum, so
/// 2048 polls is ~20 s of guest-time with no deliverable vector: a
/// real dead park (the guest armed no source, or IF=0 with no NMI
/// class latch), bounded and named rather than resumed blindly.
const W15_PARK_POLL_BOUND: u64 = 2048;
/// W24 (guest-tick): grace past an armed TSC deadline's real
/// expiry before an armed park still ends named (~1 s at the
/// guest's own 2.4 GHz TSC -- a stranded arm, LVTT masked or
/// reprogrammed mid-wait, is bounded not resumed blindly).
const W24_DUE_GRACE_TSC: u64 = 2_400_000_000;
/// W24 (guest-tick): absolute cap on an armed-deadline park
/// (~10 s) -- a deadline armed beyond the carrier's horizon
/// (e.g. a minutes-out timer) cannot hang the run.
const W24_ARMED_PARK_TSC: u64 = 24_000_000_000;
/// W24 (post-exec-io): the pending-cause re-post budget per
/// function -- a queue event whose ISR bit still stands is a
/// cause the parked guest could not have retired; the device's
/// own last message re-latches on the stride below until the
/// guest's ISR read acks it or the budget ends (the bound stays
/// honest -- a dead guest still names it).
const W24_REIRQ_MAX: u64 = 8;
/// W24 (post-exec-io): park polls between pending-cause re-posts
/// -- one poll commits (or refuses) the re-latched message and
/// the next poll's drain arm gives the door's occupant a consume
/// slot, so a stride past two lets each attempt play out.
const W24_REIRQ_STRIDE: u64 = 16;
/// W17 (producer-absence): the run's downstream bound -- the
/// ptdump rodata check (`note_page`'s `call __SCT__WARN_trap` at
/// 0xffffffff812f3695, nokaslr) WARNs once per mismatched entry,
/// a `rodata=off` artifact (mark_readonly's rcu_barrier never
/// completes in this run, so the check walks the whole range
/// failing every page). A bounded warn count names the storm
/// class verbatim and closes the run through the same census
/// tail the park bound rides.
const W17_RODATA_WARN_BOUND: u64 = 2048;

/// W17 (clean-reboot): the guest-facing reset doors. A guest
/// `reboot -f` walks the chipset reset chain -- the 8042 pulse on
/// port 0x64 first, the PCI reset-control port 0xCF9 next, then a
/// triple fault -- and this leg answers each door: the port write
/// latches a request the run loop commits at the next door-free
/// point (a committed inject drains first so a staged vector never
/// lands on a re-authored vCPU), and a SHUTDOWN exit latches the
/// same request. A commit re-stages the authored pages, re-authors
/// the vCPU's flat-32 entry state, and reconstructs the legacy
/// device models -- the honest subset this model carries: warm RAM
/// persists, the virtio transports reset through the guest's own
/// status-0 renegotiation, and the staged payload spans ride the
/// e820 reserve below so the second boot reads them intact.
/// Consecutive refused injects at one trapped rip that close the
/// run: an armed-but-undeliverable ext-int parks the kernel's single
/// inject slot while a synchronous exception reflect starves (the
/// F-W16XI class -- the queue-side fix is w17-inject-starvation's,
/// not this lane's). The bound converts that deadlock into a
/// census'd teardown instead of riding MAX_CONSUMER_EXITS into the
/// QEMU timeout.
const W17R_STARVE_BOUND: u64 = 512;
// W24 (third-reset-bound): raised 2 -> 3 -- the third boot
// generation exercises the same native reset the first two
// committed (the stock `reboot -f` path), and its delivery
// collapse is a real triple the door must count.
const W17R_MAX_RESETS: u64 = 3;
/// corr-w19vmr (F-W19VMR-REV-1): the reset door's busy-defer
/// budget. `SYS_ERR_VM_INVALID` conflates the transient
/// `VmBusy` states (a vCPU entered on a runner, a kick in
/// flight) with the op's permanent refusals (a quarantined
/// `dying` vCPU never un-dies; a dead Vm never resolves) and
/// the ABI gives the leg no distinguishing channel -- an
/// unbounded defer would wedge `w17r_pending` forever on a Vm
/// that can never satisfy the all-parked guard. Past this many
/// passes the latched request drops as refused
/// (`w17r_refused`) instead of deferring again: the transient
/// states clear within a pass or two, so 64 covers them with
/// headroom while the permanent ones are counted honestly.
const W17R_MAX_RESET_DEFERS: u64 = 64;
/// F-W17CR-REV-1 (corr-w17-clean-reboot): the reset commit's drain
/// budget -- `vcpu_run` drive entries the commit spends clearing
/// kernel-side inject parks into the pre-reset boot before the
/// re-author discards it. Each consume pass lands at most one head
/// slot; head + pending latch + the 4-deep tail bound the park to
/// six vectors, so 8 covers the queue with slack for exits that
/// consume nothing.
///
/// W19 (vm-reset-op): SUPERSEDED -- `SYS_VM_RESET` now clears the
/// kernel-side delivery surfaces atomically inside the op, so the
/// leg's pre-author drive-drain is gone from the commit path. The
/// constant stays pinned: the ext-reset-correctness extraction
/// contract reads it as the corrected-graph's surface bound.
#[allow(dead_code)]
const W17R_DRAIN_EXITS: u64 = 8;
/// A kbd pulse command (0xF0..=0xFF written to 0x64) with bit0
/// clear asserts the reset line; a nonzero value at 0xCF9 is the
/// chipset reset-control write (on silicon the port belongs to the
/// LPC interface -- it is NOT a CF8 byte lane, so the arm must sit
/// ahead of the config window's latch decomposition).
const W17R_KBD_PORT: u16 = 0x64;
const W17R_CF9_PORT: u16 = 0xCF9;

/// W25 (acpi-poweroff): the PM1a fixed-register window the emitted
/// FADT advertises (boot::acpi::PM1A_EVT_PORT / PM1A_CNT_PORT) --
/// the PIIX-class conventional ports QEMU's piix4 pm registers
/// answer at. ACPICA splits the 4-byte event block into PM1_STS
/// @0xB000 and PM1_EN @0xB002 (16-bit each); the 2-byte control
/// block is the single 16-bit PM1_CNT @0xB004 -- the S5 door the
/// guest's orderly poweroff (`acpi_hw_legacy_sleep`) writes
/// SLP_TYP|SLP_EN into.
const W25_PM1A_EVT_PORT: u16 = 0xB000;
const W25_PM1A_CNT_PORT: u16 = 0xB004;
/// ACPI PM1_CNT bit positions (fixed register spec): SLP_TYPx at
/// [12:10], SLP_EN at [13] -- the split write#1/write#2 sequence
/// lands type first, enable second.
const W25_SLP_EN: u16 = 1 << 13;
const W25_SLP_TYP_SHIFT: u16 = 10;
const W25_SLP_TYP_MASK: u16 = 0x7;
/// W25 (acpi-poweroff): the V5 extended-sleep GAS pair the emitted
/// FADT's `sleep_control_reg`/`sleep_status_reg` point at -- the
/// door a reduced-hardware guest actually drives
/// (`acpi_hw_extended_sleep`): SLEEP_CONTROL @0xB008 (8-bit, SLP_TYP
/// at [4:2], SLP_EN at [5]) and SLEEP_STATUS @0xB00C (8-bit, WAK_STS
/// at bit0, write-1-to-clear).
const W25_SLP_CTL_PORT: u16 = 0xB008;
const W25_SLP_STS_PORT: u16 = 0xB00C;
/// Extended sleep-control layout (ACPICA's ACPI_X_* constants):
/// type at bits [4:2], enable at bit 5.
const W25_XSLP_EN: u8 = 1 << 5;
const W25_XSLP_TYP_SHIFT: u8 = 2;
const W25_XSLP_TYP_MASK: u8 = 0x7;
/// W25 (acpi-poweroff): the PM1-touch print budget -- bounded like
/// every other door census so a chatty ACPI init can't storm the
/// log; the door line itself (the SLP_EN write) always prints.
const W25_PM_LOG_BUDGET: u64 = 16;

/// W25 (rtc-wallclock): the 0x70/0x71 door-touch transcript
/// budget. The guest kernel's own rtc_cmos/mc146818 probe walks
/// the register file once at boot (~14 index+data pairs), the
/// persona's UIP poll + calendar sweep adds another dozen, so a
/// shared bounded transcript names the decoded traffic without
/// flooding the log; the census totals every touch regardless.
const W25RTC_LOG_BUDGET: u64 = 96;

/// W24 (third-reset-bound): the `w24 dexc` forensic dump's per-run
/// print budget -- post-commit exception exits at a trampoline rip
/// each get a full line-set (vector+code, mode/sregs, gate verdicts
/// and walk chains, resolved push site, per-slot push-window
/// chains), so a small budget names the storm's mechanism verbatim
/// without storming the log.
const W24_DEXC_BUDGET: u64 = 12;
/// W24 (third-reset-bound): the stale-delivery streak bound.
/// Every consecutive exception exit at an identical (rip,vec)
/// post-commit is one observed delivery fault of whatever the leg
/// staged -- identical rip means zero guest progress between
/// exits. Silicon collapses the cascade (delivery fault -> #DF
/// -> triple) inside one pass; the exit loop instead replays
/// stage-1 forever (the 4096-exit rip=0x9a039 wedge w21 named).
/// Eight consecutive identical bounces is deep past the three
/// cascade stages hardware walks -- promote the plain inject to
/// the terminal the cascade converges to.
const W24_DLVRY_BOUNCE_BOUND: u64 = 8;

/// W19 (second-boot): post-commit stage ordinals -- a monotone
/// ledger of how far the rebooted guest got, printed by the
/// `w19sb done` tail. `LTR_SCRUB` sits between `MEMBER_TEXT` and
/// `DECOMP_HIGH` because the scrub is what lets the boot reach
/// the relocated/decompressed text at all.
const W19SB_STAGE_NAMES: [&str; 10] = [
    "none",
    "committed",
    "re-authored",
    "entered",
    "member-text",
    "ltr-scrub",
    "decomp-high",
    "kernel-hi",
    "console",
    "userspace",
];
const W19SB_COMMITTED: u8 = 1;
const W19SB_RE_AUTHORED: u8 = 2;
const W19SB_ENTERED: u8 = 3;
const W19SB_MEMBER_TEXT: u8 = 4;
const W19SB_LTR_SCRUB: u8 = 5;
const W19SB_DECOMP_HIGH: u8 = 6;
const W19SB_KERNEL_HI: u8 = 7;
const W19SB_CONSOLE: u8 = 8;
const W19SB_USERSPACE: u8 = 9;

/// The device bundle the parked leg services each poll.
struct W15Park<'a> {
    pit2: &'a mut con::Pit2,
    lapic: &'a mut con::Lapic,
    pit: &'a mut pit::Pit,
    rtc: &'a mut rtc::Rtc,
    hpet: &'a mut hpet::Hpet,
    ioapic: &'a mut ioapic_guest::IoApic,
    pic: &'a mut pic::PicPair,
    uart_rx: &'a mut uart16550::Uart16550,
    script: &'a [u8],
    script_queued: &'a mut bool,
    /// W21: the one-shot script's staged cursor -- the paced feed
    /// (one wire byte per receiver drain) walks it like the other
    /// script legs instead of a single whole-script push.
    w13_script_off: &'a mut usize,
    /// The w14 staged feed (`queue_staged` + script-offset
    /// cursor): a leg the park still has to carry -- a chunk
    /// queued while parked can complete on the wire and produce
    /// the deliverable vector the pick chain drains.
    w14_script: &'a [u8],
    w14_script_off: &'a mut usize,
    /// W15 (net-bind): the net-probe feed cursor — the park keeps
    /// queuing it (a chunk accepted while parked still completes
    /// on the wire and can produce the deliverable vector).
    w15_script: &'a [u8],
    w15_script_off: &'a mut usize,
    /// W17 (clean-reboot): the reboot-driver feed cursor -- the same
    /// parked-queue leg the w15 feed rides.
    w17_script: &'a [u8],
    w17_script_off: &'a mut usize,
    /// W20 (shell-interact): the shell-probe feed cursor + accepted-
    /// byte census -- the same parked-queue leg, staged ahead of the
    /// w17 reboot driver.
    w20_script: &'a [u8],
    w20_script_off: &'a mut usize,
    w20_scq: &'a mut u64,
    /// W21 (cf9-reset): the door-probe feed cursor -- the same
    /// parked-queue leg, staged ahead of the w17 reboot driver; the
    /// script slice is bound at park construction to the current
    /// generation's door phase.
    w21_script: &'a [u8],
    w21_script_off: &'a mut usize,
    /// W24 (boot-gen3): the per-generation marker/characterization
    /// script feed cursor -- the same parked-queue leg, staged
    /// behind the w20 shell probe and ahead of the generation's
    /// door phase.
    w24_script: &'a [u8],
    w24_script_off: &'a mut usize,
    /// W25 (fileio-persist): the per-generation file-persistence
    /// feed cursor -- the same parked-queue leg, staged behind the
    /// w24 marker bytes and ahead of the generation's door phase,
    /// so gen-0's mount/write commits before `cf9rst` and gen-1's
    /// read-back precedes its own reset driver.
    w25fp_script: &'a [u8],
    w25fp_script_off: &'a mut usize,
    w25fp_stq: &'a mut u64,
    /// W25 (file-mmap): the per-generation mmap-persistence feed
    /// cursor -- the same parked-queue leg, staged behind the w25fp
    /// bytes and ahead of the generation's door phase, so gen-0's
    /// mount/mmap-write commits before `cf9rst` and gen-1's
    /// read-back precedes its own reset driver.
    w25fm_script: &'a [u8],
    w25fm_script_off: &'a mut usize,
    w25fm_stq: &'a mut u64,
    /// W21 (cf9-reset): the running generation's userspace latch --
    /// the staged feeds hold all bytes until ring-3 evidence so a
    /// fresh boot's serial probe can't eat the irq4 raises a fed
    /// byte produces (the "No irq handler" storm burns the tight-loop
    /// bound budget while the driver is still initing).
    first_user_rip: &'a u64,
    pit_edges: &'a mut u64,
    rtc_fires: &'a mut u64,
    irq_asserts: &'a mut u64,
    /// W16 (intx-isr): the serviced leg's 8253-class cadence
    /// credit, debited per poll while parked -- the same counter
    /// the serviced drain stamps, so a door that stopped firing
    /// mid-park still owes the guest its period.
    tick_credit: &'a mut u64,
    win_len: u64,
    w11_present: bool,
    w12_present: bool,
    w13_present: bool,
    blk: &'a mut blk::VirtioBlk<'static>,
    disk: &'a mut W11Disk,
    blk_scratch: &'a mut [Option<ValidatedDesc>],
    blk_msix: &'a mut W14Msix,
    blk_log: &'a mut u64,
    blk_cen: &'a mut W14BlkCensus,
    /// The w15 blk-mount bind ledger -- status transitions can
    /// still commit while the vCPU parks (the model applies the
    /// io-surface write before the exit class lands), so the park
    /// samples it on the same cadence.
    blk_bind: &'a mut W15BlkBind,
    net: &'a mut net::VirtioNet<'static>,
    wire: &'a mut W12Wire,
    net_scratch: &'a mut [Option<ValidatedDesc>],
    net_msix: &'a mut W14Msix,
    net_log: &'a mut u64,
    net_cen: &'a mut W15NetCensus,
    rng: &'a mut rng::VirtioRng<'static>,
    entropy: &'a mut W13Entropy,
    rng_scratch: &'a mut [Option<ValidatedDesc>],
    rng_msix: &'a mut W14Msix,
    rng_log: &'a mut u64,
    rng_req: &'a mut u64,
    /// W22 (virtio-console): the parked console leg -- the txq keeps
    /// draining guest output and any staged RX input keeps landing
    /// while the vCPU waits on its interrupt (feature-gated).
    #[cfg(feature = "w22-virtio-console")]
    con_present: bool,
    #[cfg(feature = "w22-virtio-console")]
    con: &'a mut console::VirtioConsole<'static>,
    #[cfg(feature = "w22-virtio-console")]
    con_sink: &'a mut W22ConSink,
    #[cfg(feature = "w22-virtio-console")]
    con_scratch: &'a mut [Option<ValidatedDesc>],
    #[cfg(feature = "w22-virtio-console")]
    con_msix: &'a mut W14Msix,
    #[cfg(feature = "w22-virtio-console")]
    con_log: &'a mut u64,
    #[cfg(feature = "w22-virtio-console")]
    con_led: &'a mut W22ConLedger,
    /// W25 (guest-shell): the scripted login feed -- the park poll
    /// paces pushes on observed wire text like the serviced leg
    /// does (a parked guest at `login:` still needs its answer).
    #[cfg(feature = "w22-virtio-console")]
    con_feed: &'a mut W25ShFeed,
}

/// One parked service quantum -- the same debits the serviced-exit
/// block makes, minus the legs that cannot transition without a
/// guest action (see the W15 section header).
fn w15_park_service(p: &mut W15Park<'_>) {
    p.pit2.tick();
    p.lapic.tick();
    // W16 (intx-isr): debit the cadence credit -- the serviced
    // loop's per-exit debit cannot run while the vCPU is halted,
    // so the park pays the same quantum per poll.
    *p.tick_credit = p.tick_credit.saturating_add(1);
    // PIT + RTC debit -- ch0 edges assert pin 2 and RTC fires pin 8
    // through the IO-APIC, gated off while the HPET owns the legacy
    // routes; each edge twin-raises the PIC pair like the serviced
    // leg (both controllers see the line on silicon).
    let pit_edges = p.pit.advance(pit::PIT_TICKS_PER_EXIT);
    let rtc_fires = p.rtc.advance(rtc::RTC_MILLITICKS_PER_EXIT);
    *p.pit_edges += u64::from(pit_edges);
    *p.rtc_fires += u64::from(rtc_fires);
    if !p.hpet.legacy_irq0_claimed() {
        for _ in 0..pit_edges {
            let _ = p.ioapic.assert_line(pit::PIT_IRQ0_PIN);
            p.pic.raise_line(pic::PIC_IRQ_PIT);
        }
        for _ in 0..rtc_fires {
            let _ = p.ioapic.assert_line(rtc::RTC_IRQ_PIN);
            p.pic.raise_line(pic::PIC_IRQ_RTC);
        }
    }
    // HPET comparators -- fires assert IO-APIC pins and twin-raise
    // the PIC's IR0/slave-IR0 on the legacy wires.
    let (fires, n) = p.hpet.advance(hpet::HPET_TICKS_PER_EXIT);
    for f in fires.iter().take(n).flatten() {
        let _ = p.ioapic.assert_line(f.pin);
        match f.pin {
            2 => p.pic.raise_line(pic::PIC_IRQ_PIT),
            8 => p.pic.raise_line(pic::PIC_IRQ_RTC),
            _ => {}
        }
    }
    // UART wire leg -- a completing byte raises IRQ4 on both
    // controllers; the scripted input still queues once the guest's
    // armed state proves out (the arm itself is frozen while
    // parked, so this is a one-shot check of the pre-park state).
    p.uart_rx.advance();
    if p.uart_rx.take_irq_edge() {
        let _ = p.ioapic.assert_line(uart16550::UART_IRQ_PIN);
        p.pic.raise_line(pic::PIC_IRQ_UART);
        *p.irq_asserts += 1;
    }
    // Re-aim (w21-console-open): the feed arms on IER.RDAI alone --
    // the old RTE[4]-unmasked term presumed an irq-bound port, but
    // irq4 is undeliverable on this platform (the PIC stays
    // guest-disabled :149 and RTE[4] stays masked, so the
    // autoconfig_irq probe sees zero assertions -> :1264 port->irq
    // = 0) and the driver drains via the backup polling timer
    // (~4 Hz). Re-aim (corr-w21-console-open): and only once the
    // port is CLAIMED -- rdai_armed() alone is also true inside the
    // probe's IER=ALL_INTR window and the startup RBR flushes, which
    // silently discard RBR; rx_claimed() requires RDAI held
    // RDAI_QUIESCE serviced exits, past either window. Feed one
    // wire byte per receiver drain -- queue only when the wire
    // queue is empty AND RBR was read -- so the single-byte RBR can
    // never overrun the polled drain. Scripts run in strict FIFO
    // (w13 -> w14 -> w15 -> w20 -> w17) so concurrent feeds can't
    // interleave bytewise.
    if *p.w13_script_off < p.script.len()
        && p.uart_rx.rdai_armed()
        && p.uart_rx.rx_claimed()
        && *p.first_user_rip != u64::MAX
        && p.uart_rx.wire_pending() == 0
        && p.uart_rx.lsr() & uart16550::LSR_DR == 0
    {
        let n = p
            .uart_rx
            .queue_staged(&p.script[*p.w13_script_off..*p.w13_script_off + 1]);
        if n > 0 && !*p.script_queued {
            *p.script_queued = true;
            print("[vmm_smoke] w13 script armed n=");
            print_u64(n as u64);
            print("\n");
        }
        *p.w13_script_off += n;
    }
    // The w14 staged feed, under the same paced arm gate -- the one
    // leg whose queued bytes can still produce a deliverable vector
    // while parked (the wire leg above drains the completed chunk
    // into IRQ4). W24 (third-reset-bound): queued at the TAIL of
    // the input FIFO -- behind the reboot driver -- because its
    // dd/sync lines can park the guest's blk path and starve the
    // reset doors queued behind them.
    if *p.w14_script_off < p.w14_script.len()
        && *p.w17_script_off == p.w17_script.len()
        && p.uart_rx.rdai_armed()
        && p.uart_rx.rx_claimed()
        && p.uart_rx.wire_pending() == 0
        && p.uart_rx.lsr() & uart16550::LSR_DR == 0
    {
        let n = p
            .uart_rx
            .queue_staged(&p.w14_script[*p.w14_script_off..*p.w14_script_off + 1]);
        *p.w14_script_off += n;
        p.blk_cen.rxq += n as u64;
    }
    // W15: the net-probe feed under the same paced arm gate --
    // W24 (third-reset-bound): queued directly behind the w13
    // bytes (its commands are all bounded), while the unbounded
    // w14 blk pipeline moves to the tail; `scq` counts the bytes
    // the uart took while parked.
    if *p.w15_script_off < p.w15_script.len()
        && *p.w13_script_off == p.script.len()
        && p.uart_rx.rdai_armed()
        && p.uart_rx.rx_claimed()
        && p.uart_rx.wire_pending() == 0
        && p.uart_rx.lsr() & uart16550::LSR_DR == 0
    {
        let n = p
            .uart_rx
            .queue_staged(&p.w15_script[*p.w15_script_off..*p.w15_script_off + 1]);
        *p.w15_script_off += n;
        p.net_cen.scq += n as u64;
    }
    // W20: the shell-probe feed -- the same paced arm gate, staged
    // behind the w15 bytes and ahead of the w17 reboot driver so
    // the reset request stays the terminal command; `w20_scq`
    // counts the accepted bytes.
    if *p.w20_script_off < p.w20_script.len()
        && *p.w15_script_off == p.w15_script.len()
        && p.uart_rx.rdai_armed()
        && p.uart_rx.rx_claimed()
        && p.uart_rx.wire_pending() == 0
        && p.uart_rx.lsr() & uart16550::LSR_DR == 0
    {
        let n = p
            .uart_rx
            .queue_staged(&p.w20_script[*p.w20_script_off..*p.w20_script_off + 1]);
        *p.w20_script_off += n;
        *p.w20_scq += n as u64;
    }
    // W24 (boot-gen3): the per-generation marker feed -- the same
    // paced arm gate, staged behind the w20 bytes and ahead of
    // the generation's door phase: a gen-2 disk write must reach
    // the wire before its own reset, and gen-3's readback stream
    // must precede its reboot driver. Gen-0/1 carry empty slices,
    // so the gate is vacuous there and costs nothing.
    if *p.w24_script_off < p.w24_script.len()
        && *p.w20_script_off == p.w20_script.len()
        && p.uart_rx.rdai_armed()
        && p.uart_rx.rx_claimed()
        && p.uart_rx.wire_pending() == 0
        && p.uart_rx.lsr() & uart16550::LSR_DR == 0
    {
        let n = p
            .uart_rx
            .queue_staged(&p.w24_script[*p.w24_script_off..*p.w24_script_off + 1]);
        *p.w24_script_off += n;
    }
    // W25 (fileio-persist): the file-persistence feed -- the
    // same paced arm gate, staged behind the w24 bytes and ahead
    // of the generation's door phase: gen-0's mount/write must
    // reach the wire before `cf9rst`, gen-1's read-back before
    // its own reset driver. Gen-2+ carry empty slices, so the
    // gate is vacuous there and costs nothing.
    if *p.w25fp_script_off < p.w25fp_script.len()
        && *p.w20_script_off == p.w20_script.len()
        && *p.w24_script_off == p.w24_script.len()
        && p.uart_rx.rdai_armed()
        && p.uart_rx.rx_claimed()
        && p.uart_rx.wire_pending() == 0
        && p.uart_rx.lsr() & uart16550::LSR_DR == 0
    {
        let n = p
            .uart_rx
            .queue_staged(&p.w25fp_script[*p.w25fp_script_off..*p.w25fp_script_off + 1]);
        *p.w25fp_script_off += n;
        *p.w25fp_stq += n as u64;
    }
    // W25 (file-mmap): the mmap-persistence feed -- the same
    // paced arm gate, staged behind the w25fp bytes and ahead of
    // the generation's door phase: gen-0's mount + MAP_SHARED
    // write-through must reach the wire before `cf9rst`, gen-1's
    // read-back before its own reset driver. Gen-2+ carry empty
    // slices, so the gate is vacuous there and costs nothing.
    if *p.w25fm_script_off < p.w25fm_script.len()
        && *p.w20_script_off == p.w20_script.len()
        && *p.w24_script_off == p.w24_script.len()
        && *p.w25fp_script_off == p.w25fp_script.len()
        && p.uart_rx.rdai_armed()
        && p.uart_rx.rx_claimed()
        && p.uart_rx.wire_pending() == 0
        && p.uart_rx.lsr() & uart16550::LSR_DR == 0
    {
        let n = p
            .uart_rx
            .queue_staged(&p.w25fm_script[*p.w25fm_script_off..*p.w25fm_script_off + 1]);
        *p.w25fm_script_off += n;
        *p.w25fm_stq += n as u64;
    }
    // W21 (cf9-reset): the native-door probe feed -- the same
    // paced arm gate, staged behind the w20 bytes and ahead of the
    // reboot driver's so the generation's door write lands first.
    if *p.w21_script_off < p.w21_script.len()
        && *p.w20_script_off == p.w20_script.len()
        && *p.w24_script_off == p.w24_script.len()
        && *p.w25fp_script_off == p.w25fp_script.len()
        && *p.w25fm_script_off == p.w25fm_script.len()
        && p.uart_rx.rdai_armed()
        && p.uart_rx.rx_claimed()
        && p.uart_rx.wire_pending() == 0
        && p.uart_rx.lsr() & uart16550::LSR_DR == 0
    {
        let n = p
            .uart_rx
            .queue_staged(&p.w21_script[*p.w21_script_off..*p.w21_script_off + 1]);
        *p.w21_script_off += n;
    }
    // W17: the reboot-driver feed, last in FIFO order -- gated on
    // the w20 script being fully staged so the reset request can
    // never interleave into the shell probe's bytes; W21
    // (cf9-reset): the door-probe script rides the same guard.
    if *p.w17_script_off < p.w17_script.len()
        && *p.w20_script_off == p.w20_script.len()
        && *p.w21_script_off == p.w21_script.len()
        && p.uart_rx.rdai_armed()
        && p.uart_rx.rx_claimed()
        && p.uart_rx.wire_pending() == 0
        && p.uart_rx.lsr() & uart16550::LSR_DR == 0
    {
        let n = p
            .uart_rx
            .queue_staged(&p.w17_script[*p.w17_script_off..*p.w17_script_off + 1]);
        *p.w17_script_off += n;
    }
    // Virtio drains -- kicked work completes while the guest waits
    // on its interrupt; the MSI legs latch into the LAPIC for the
    // park's wake check (same queue-enabled + not-NEEDS_RESET
    // gates as the serviced leg).
    if p.w11_present
        && p.blk.transport().queue_engine(blk::Q_REQ).is_some()
        && !p.blk.transport().needs_reset()
    {
        w11_service(
            p.blk,
            p.disk,
            p.blk_scratch,
            p.win_len,
            p.lapic,
            p.blk_msix,
            p.blk_log,
            p.blk_cen,
        );
    }
    if p.w12_present
        && p.net.transport().queue_engine(net::Q_TX).is_some()
        && !p.net.transport().needs_reset()
    {
        w12_service(
            p.net,
            p.wire,
            p.net_scratch,
            p.win_len,
            p.lapic,
            p.net_msix,
            p.net_log,
            p.net_cen,
        );
    }
    // W15: the rxq's symmetric park drain — gated on the armed
    // wire so an empty packet stage costs nothing.
    if p.w12_present
        && p.wire.rx_len() > 0
        && p.net.transport().queue_engine(net::Q_RX).is_some()
        && !p.net.transport().needs_reset()
    {
        p.net_cen.rxp += 1;
        w12_service_rx(
            p.net,
            p.wire,
            p.net_scratch,
            p.win_len,
            p.lapic,
            p.net_msix,
            p.net_log,
            p.net_cen,
        );
    }
    if p.w13_present
        && p.rng.transport().queue_engine(rng::Q_REQ).is_some()
        && !p.rng.transport().needs_reset()
    {
        w13_service(
            p.rng,
            p.entropy,
            p.rng_scratch,
            p.win_len,
            p.lapic,
            p.rng_msix,
            p.rng_log,
            p.rng_req,
        );
    }
    // MSI-X census poll -- the BAR3 shadow tracks the pinned table
    // pages for the run-end ledgers.
    if p.w11_present {
        w14_poll(p.blk.transport(), p.win_len, p.blk_msix);
        w15_blk_bind_poll(p.blk.transport(), p.blk_bind);
    }
    if p.w12_present {
        w14_poll(p.net.transport(), p.win_len, p.net_msix);
    }
    if p.w13_present {
        w14_poll(p.rng.transport(), p.win_len, p.rng_msix);
    }
    #[cfg(feature = "w22-virtio-console")]
    {
        // W22 (virtio-console): the parked drains -- kicked work
        // completes while the guest waits on its interrupt (same
        // queue-enabled + not-NEEDS_RESET gates as the serviced leg).
        if p.con_present
            && p.con.transport().queue_engine(console::Q_TX).is_some()
            && !p.con.transport().needs_reset()
        {
            w22_service_tx(
                p.con,
                p.con_sink,
                p.con_scratch,
                p.win_len,
                p.lapic,
                p.con_msix,
                p.con_log,
                p.con_led,
            );
        }
        if p.con_present
            && p.con.rx_pending_len() > 0
            && p.con.transport().queue_engine(console::Q_RX).is_some()
            && !p.con.transport().needs_reset()
        {
            w22_service_rx(
                p.con,
                p.con_scratch,
                p.win_len,
                p.lapic,
                p.con_msix,
                p.con_log,
                p.con_led,
            );
        }
        if p.con_present {
            w14_poll(p.con.transport(), p.win_len, p.con_msix);
            w25_sh_step(p.con_feed, p.con, p.con_sink);
        }
    }
    // W24 (post-exec-io): pending-cause re-posts -- after the
    // drains so a completion this poll latches its own message
    // first; the latches ride this park's wake pick upstream.
    if p.w11_present {
        w24_reirq(
            p.blk.transport().isr(),
            p.blk_msix.last_inject,
            p.lapic,
            p.blk_msix,
            "blk",
        );
    }
    if p.w12_present {
        w24_reirq(
            p.net.transport().isr(),
            p.net_msix.last_inject,
            p.lapic,
            p.net_msix,
            "net",
        );
    }
    if p.w13_present {
        w24_reirq(
            p.rng.transport().isr(),
            p.rng_msix.last_inject,
            p.lapic,
            p.rng_msix,
            "rng",
        );
    }
    #[cfg(feature = "w22-virtio-console")]
    if p.con_present {
        w24_reirq(
            p.con.transport().isr(),
            p.con_msix.last_inject,
            p.lapic,
            p.con_msix,
            "con",
        );
    }
}

/// W15 (exception-delivery): the tick-source census at the park
/// bound. A hlt-idle park with IF=1 means the guest waits on
/// jiffies; this names every clock the guest armed (or never
/// touched): PIT ch0 edges/claim, HPET gen_cfg + comparator fires,
/// RTC periodic fires, and the IO-APIC RTE pair the legacy routes
/// carry (pin2 = IRQ0 ISO, pin8 = RTC).
/// W15: the LAPIC stub page itself at the bound -- the window/read
/// verdict (bytes copied) plus a nonzero-dword scan. A nonzero page
/// with zero LAPIC regs names a model door; an all-zero page names
/// the guest's own program path.
fn w15_lapic_stub_scan(gmap: &GpaMap) {
    let page = unsafe { &mut *core::ptr::addr_of_mut!(LAPIC_PAGE) };
    page.fill(0);
    let got = gmap.read(con::LAPIC_STUB_GPA, page);
    let mut total = 0u64;
    for i in (0..4096).step_by(4) {
        let v = u32::from_le_bytes([page[i], page[i + 1], page[i + 2], page[i + 3]]);
        if v == 0 {
            continue;
        }
        if total < 12 {
            print("[vmm_smoke] w15 stub +");
            print_hex(i as u64);
            print("=");
            print_hex(u64::from(v));
            print("\n");
        }
        total += 1;
    }
    print("[vmm_smoke] w15 stub read=");
    print_u64(got as u64);
    print(" nz=");
    print_u64(total);
    print("\n");
}

fn w15_tick_census(
    pit: &pit::Pit,
    rtc: &rtc::Rtc,
    hpet: &hpet::Hpet,
    ioapic: &ioapic_guest::IoApic,
) {
    print("[vmm_smoke] w15 tick pit ch0_edges=");
    print_u64(pit.ch0_edges());
    print(" irq0_claimed=");
    print_u64(pit.irq0_claimed() as u64);
    print(" out0=");
    print_u64(pit.out(0) as u64);
    print("\n");
    print("[vmm_smoke] w15 tick hpet fired=");
    print_u64(hpet.fired());
    print(" counter=");
    print_u64(hpet.counter());
    print(" leg_claimed=");
    print_u64(hpet.legacy_irq0_claimed() as u64);
    print("\n");
    print("[vmm_smoke] w15 tick rtc fires=");
    print_u64(rtc.irq_fires());
    print(" nmi_dis=");
    print_u64(rtc.nmi_disabled() as u64);
    print(" sec=");
    print_u64(rtc.seconds_elapsed());
    print("\n");
    print("[vmm_smoke] w15 tick ioapic delivered=");
    print_u64(ioapic.delivered());
    print(" pending_out=");
    print_hex(u64::from(ioapic.pending_out()));
    let (pin, vec) = ioapic.last_delivery();
    print(" last pin=");
    print_u64(u64::from(pin));
    print(" vec=");
    print_hex(u64::from(vec));
    print(" rte2=");
    print_hex(ioapic.rte(2));
    print(" rte8=");
    print_hex(ioapic.rte(8));
    print("\n");
}

/// W25 (rtc-wallclock): the mc146818 register-file names -- the
/// calendar fields (sec/min/hr/dow/dom/mon/yr + the century byte
/// at 0x32), the status registers A/B/C/D, the alarm triples, and
/// `ram` for the plain CMOS bytes. The door-touch transcript names
/// every served access with this decode.
fn w25rtc_reg_name(idx: u8) -> &'static str {
    match idx & 0x7f {
        0x00 => "sec",
        0x01 => "sec_a",
        0x02 => "min",
        0x03 => "min_a",
        0x04 => "hr",
        0x05 => "hr_a",
        0x06 => "dow",
        0x07 => "dom",
        0x08 => "mon",
        0x09 => "yr",
        0x0a => "A",
        0x0b => "B",
        0x0c => "C",
        0x0d => "D",
        0x32 => "cen",
        _ => "ram",
    }
}

/// W23 (irq-storm): the bounded per-inject trace -- one line per
/// committed door vector naming its producer class, so each guest
/// `No irq handler` print maps to an owner instead of an
/// inference. The total budget is a cap, not per class.
fn w23_inj_trace(logged: &mut u64, src: &str, vec: u8, at: u64) {
    if *logged < 64 {
        print("[vmm_smoke] w23 inj src=");
        print(src);
        print(" vec=0x");
        print_hex(u64::from(vec));
        print(" @exit=");
        print_u64(at);
        print("\n");
    }
    *logged += 1;
}

/// W23 (irq-storm): the pin-2 cadence assert spelled out with the
/// live RTE -- masked-edge drop vs latched level pend vs filtered
/// delivery mode is the verdict the storm lane needs.
fn w23_fire_trace(
    logged: &mut u64,
    outcome: ioapic_guest::IoOutcome,
    rte: u64,
    at: u64,
) {
    let tag = match outcome {
        ioapic_guest::IoOutcome::Inject { .. } => "inject",
        ioapic_guest::IoOutcome::DeliverNow { .. } => "deliver-now",
        ioapic_guest::IoOutcome::Coalesced { .. } => "coalesced",
        ioapic_guest::IoOutcome::MaskedDrop { .. } => "masked-drop",
        ioapic_guest::IoOutcome::PendLatch { .. } => "pend-latch",
        ioapic_guest::IoOutcome::UnsupportedDelivery { .. } => "bad-delivery",
        ioapic_guest::IoOutcome::LogicalDest { .. } => "logical-dest",
        ioapic_guest::IoOutcome::BogusVector { .. } => "bogus-vector",
        ioapic_guest::IoOutcome::OutOfRange { .. } => "out-of-range",
    };
    if *logged < 16 {
        let r = ioapic_guest::IoApic::decode_rte(2, rte);
        print("[vmm_smoke] w23 fire pin=2 out=");
        print(tag);
        print(" v=0x");
        print_hex(u64::from(r.vector));
        print(" m=");
        print_u64(r.masked as u64);
        print(" l=");
        print_u64(r.level as u64);
        print(" @exit=");
        print_u64(at);
        print("\n");
    }
    *logged += 1;
}

// -- W11 (hpet-ioapic): trap-and-emulate MMIO service -------------
//
// The IO-APIC (`ioapic_guest::IOAPIC_GPA`) and HPET
// (`hpet::HPET_GPA`) pages are never mapped into the guest's EPT
// space -- every guest access exits carrying the fault GPA + access
// class but no instruction bytes and no RIP advance. The service
// below fetches the faulting bytes through the guest's own page
// tables, decodes the MMIO-access subset `boot::insn` covers,
// applies the access to the right register model, and advances the
// guest RIP past it. Anything undecodable returns `false` so the
// caller's repeat bound names the bound honestly.

/// One partial-register destination write -- the ISA rules for a
/// `size`-byte write into a 64-bit GPR (32-bit operands zero-extend;
/// byte/word operands preserve the upper bits).
fn w11_write_gpr(vcpu_cptr: u64, x86_gpr: u8, value: u64, size: u8) -> bool {
    let door = insn::DOOR_GPR[x86_gpr as usize & 0xF] as u64;
    match size {
        1 => {
            let old = vcpu_reg_read(vcpu_cptr, door).unwrap_or(0);
            vcpu_reg_write(vcpu_cptr, door, (old & !0xFFu64) | (value & 0xFF)).is_ok()
        }
        2 => {
            let old = vcpu_reg_read(vcpu_cptr, door).unwrap_or(0);
            vcpu_reg_write(vcpu_cptr, door, (old & !0xFFFFu64) | (value & 0xFFFF))
                .is_ok()
        }
        4 => vcpu_reg_write(vcpu_cptr, door, value & 0xFFFF_FFFF).is_ok(),
        _ => vcpu_reg_write(vcpu_cptr, door, value).is_ok(),
    }
}

/// Fetch up to 15 bytes at the guest's linear RIP through the
/// guest's own translation (`CR0.PG` gate -- pre-paging code fetches
/// flat), two page crossings handled.
fn w11_fetch_insn(gmap: &GpaMap, vcpu_cptr: u64) -> ([u8; 15], usize) {
    let mut buf = [0u8; 15];
    let Ok(rip) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) else {
        return (buf, 0);
    };
    let cr0 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR0).unwrap_or(0);
    let cr3 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3).unwrap_or(0);
    let paging = cr0 & 0x8000_0000 != 0;
    let mut got = 0usize;
    while got < 15 {
        let va = rip.wrapping_add(got as u64);
        let gpa = if paging {
            match w9_walk(gmap, cr3, va) {
                Some(g) => g,
                None => break,
            }
        } else {
            va & 0xFFFF_FFFF
        };
        let take = core::cmp::min(15 - got, (0x1000 - (gpa & 0xFFF)) as usize);
        let n = gmap.read(gpa, &mut buf[got..got + take]);
        got += n;
        if n < take {
            break;
        }
    }
    (buf, got)
}

/// W19 (reset-trampoline): mode-aware guest pagewalk for delivery
/// checks. `w9_walk` is 4-level only, but the reboot transition
/// runs compat mode (`EFER.LMA`=0, `CR4.PAE`=1) under a trampoline
/// CR3 -- and a paging-off guest translates nothing at all. The
/// return value is what a hardware IDT-gate read would see: the
/// GPA for `va`, or None when the guest's own tables miss.
fn w19_walk(
    gmap: &GpaMap,
    cr0: u64,
    cr3: u64,
    cr4: u64,
    efer: u64,
    va: u64,
) -> Option<u64> {
    match w19_walk3(gmap, cr0, cr3, cr4, efer, va) {
        W19Walk::Hit(gpa) => Some(gpa),
        _ => None,
    }
}

/// W19: why a walk ended -- `Miss` is a confirmed not-present table
/// entry (evidence the gate is unreachable); `Hole` is a gmap read
/// failure on a table page (inconclusive -- the cascade must not
/// escalate on it, so `w19_gate_state` treats it as deliverable).
enum W19Walk {
    Hit(u64),
    Miss,
    Hole,
}

fn w19_walk3(
    gmap: &GpaMap,
    cr0: u64,
    cr3: u64,
    cr4: u64,
    efer: u64,
    va: u64,
) -> W19Walk {
    if cr0 & 0x8000_0000 == 0 {
        return W19Walk::Hit(va & 0xFFFF_FFFF);
    }
    if efer & 0x400 != 0 {
        // 4-level: same shape as `w9_walk`, with Hole kept
        // distinct from a not-present entry.
        let mut table = cr3 & 0x000F_FFFF_FFFF_F000;
        for level in (1u8..=4).rev() {
            let shift = 12 + 9 * (level as u64 - 1);
            let idx = (va >> shift) & 0x1FF;
            let Some(ent) = gmap.read_u64(table + idx * 8) else {
                return W19Walk::Hole;
            };
            if ent & 1 == 0 {
                return W19Walk::Miss;
            }
            if level > 1 && ent & 0x80 != 0 {
                let mask = (1u64 << shift) - 1;
                return W19Walk::Hit(
                    (ent & 0x000F_FFFF_FFFF_F000 & !mask) + (va & mask),
                );
            }
            table = ent & 0x000F_FFFF_FFFF_F000;
        }
        return W19Walk::Hit(table + (va & 0xFFF));
    }
    if cr4 & 0x20 != 0 {
        // 32-bit PAE: PDPT at CR3[31:5] -> PD -> PT.
        let Some(pdpte) = gmap.read_u64((cr3 & !0x1F) + ((va >> 30) & 3) * 8) else {
            return W19Walk::Hole;
        };
        if pdpte & 1 == 0 {
            return W19Walk::Miss;
        }
        let Some(pde) = gmap
            .read_u64((pdpte & 0x000F_FFFF_FFFF_F000) + ((va >> 21) & 0x1FF) * 8)
        else {
            return W19Walk::Hole;
        };
        if pde & 1 == 0 {
            return W19Walk::Miss;
        }
        if pde & 0x80 != 0 {
            return W19Walk::Hit((pde & 0x000F_FFFF_FFE0_0000) + (va & 0x1F_FFFF));
        }
        let Some(pte) = gmap
            .read_u64((pde & 0x000F_FFFF_FFFF_F000) + ((va >> 12) & 0x1FF) * 8)
        else {
            return W19Walk::Hole;
        };
        if pte & 1 == 0 {
            return W19Walk::Miss;
        }
        return W19Walk::Hit((pte & 0x000F_FFFF_FFFF_F000) + (va & 0xFFF));
    }
    // Legacy 32-bit paging: 4-byte entries, PD -> PT.
    let mut e = [0u8; 4];
    if gmap.read((cr3 & 0xFFFF_F000) + ((va >> 22) & 0x3FF) * 4, &mut e) != 4 {
        return W19Walk::Hole;
    }
    let pde = u64::from(u32::from_le_bytes(e));
    if pde & 1 == 0 {
        return W19Walk::Miss;
    }
    if pde & 0x80 != 0 {
        return W19Walk::Hit((pde & 0xFFC0_0000) + (va & 0x3F_FFFF));
    }
    if gmap.read((pde & 0xFFFF_F000) + ((va >> 12) & 0x3FF) * 4, &mut e) != 4 {
        return W19Walk::Hole;
    }
    let pte = u64::from(u32::from_le_bytes(e));
    if pte & 1 == 0 {
        return W19Walk::Miss;
    }
    W19Walk::Hit((pte & 0xFFFF_F000) + (va & 0xFFF))
}

/// W19: the read result for one IDT gate -- each failure mode names
/// the delivery fault hardware would raise next (its vector rides
/// the cascade in `w19_deliver_verdict`).
#[derive(PartialEq, Eq)]
enum W19Gate {
    Ok,
    /// `vec` sits past IDTR.limit -- delivery raises #GP (13).
    BeyondLimit,
    /// The gate bytes do not translate under the guest's live
    /// paging -- delivery raises #PF (14).
    Unmapped,
    /// The gate reads back with its present bit clear -- delivery
    /// raises #NP (11).
    NotPresent,
}

/// W22 (second-boot-bound): would the exception frame's push land on
/// a page the guest's live translation makes reachable? Event
/// delivery writes the frame on the delivery's stack before the
/// handler's first instruction. corr (w22-second-boot-bound,
/// F-W22SBB-REV-2): the window this helper walks is the five-qword
/// shared frame every delivery pushes (ss/rsp/rflags/cs/rip at
/// rsp-8..rsp-0x28); a `code_carry` vector pushes one slot deeper
/// -- the error code at rsp-0x30 -- covered separately by
/// `w22_push_dead_code`, and the push site itself is the caller's
/// `w22_push_rsp` verdict (the current rsp only while the gate's
/// IST field is zero). `Miss` is confirmed not-present evidence
/// (the delivery cannot push); `Hole` (a table page the gmap
/// cannot read) and `Hit` stay deliverable, the same
/// inconclusive-means-OK policy `w19_gate_state` uses.
fn w22_push_dead(gmap: &GpaMap, cr0: u64, cr3: u64, cr4: u64, efer: u64, rsp: u64) -> bool {
    for i in 1..=5u64 {
        if matches!(
            w19_walk3(gmap, cr0, cr3, cr4, efer, rsp.wrapping_sub(i * 8)),
            W19Walk::Miss
        ) {
            return true;
        }
    }
    false
}

/// W22 (corr F-W22SBB-REV-2): the one slot a `code_carry` vector
/// pushes below the shared frame -- the error code lands at
/// rsp-0x30, one qword under the five-slot window. #GP, the
/// vector this probe was built for, is in that class.
fn w22_push_dead_code(gmap: &GpaMap, cr0: u64, cr3: u64, cr4: u64, efer: u64, rsp: u64) -> bool {
    matches!(
        w19_walk3(gmap, cr0, cr3, cr4, efer, rsp.wrapping_sub(0x30)),
        W19Walk::Miss
    )
}

/// W22 (corr F-W22SBB-REV-2): the stack pointer the reflected
/// delivery pushes on. A CPL0 delivery uses the current rsp only
/// while vec's IDT gate carries IST=0; an IST'd gate -- Linux
/// gates #DF on IST -- switches the push to the TSS's istN stack
/// top, resolved like every other cascade lookup: TR base/limit
/// from the vcpu sreg image, the gate's IST field from IDT[vec]'s
/// first qword (bits 34:32), then the istN entry at
/// `tr_base + 0x24 + (ist-1)*8` through the guest's live
/// translation. `None` means the push site could not be resolved
/// (the gate sits past IDTR.limit, gate or TSS bytes unreadable,
/// the gate not present, or the istN entry beyond the TSS): no
/// honest site to bind, so the caller keeps the plain reflect --
/// the cascade's inconclusive-means-OK polarity.
fn w22_push_rsp(
    gmap: &GpaMap,
    vcpu_cptr: u64,
    cr0: u64,
    cr3: u64,
    cr4: u64,
    efer: u64,
    idt_base: u64,
    idt_limit: u64,
    vec: u8,
    rsp: u64,
) -> Option<u64> {
    // A 16-byte LMA gate; the IST field sits at bits 34:32.
    let off = u64::from(vec) * 16;
    if off + 15 > idt_limit {
        return None;
    }
    let W19Walk::Hit(gpa) = w19_walk3(gmap, cr0, cr3, cr4, efer, idt_base + off) else {
        return None;
    };
    let Some(lo) = gmap.read_u64(gpa) else {
        return None;
    };
    if lo & (1 << 47) == 0 {
        // Not-present: the delivery faults on the gate read
        // itself, before any push -- the site is moot.
        return None;
    }
    let ist = (lo >> 32) & 0x7;
    if ist == 0 {
        return Some(rsp);
    }
    let tr_base = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_TR_BASE).ok()?;
    let tr_limit = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_TR_LIMIT).ok()?;
    // TSS64 istN entries live at 0x24 + (ist-1)*8 (ist1..ist7 ->
    // 0x24..0x54); an entry beyond the TSS is an unresolved site.
    let ist_off = 0x24 + (ist - 1) * 8;
    if ist_off + 7 > tr_limit {
        return None;
    }
    match w19_walk3(gmap, cr0, cr3, cr4, efer, tr_base + ist_off) {
        W19Walk::Hit(gpa) => gmap.read_u64(gpa),
        _ => None,
    }
}

/// W19: where hardware reads IDT[`vec`] under the guest's live
/// mode. Legacy-mode delivery uses IDTR.base[31:0] -- a 64-bit
/// kernel IDT whose base the guest has not yet `lidt`-fixed reads
/// back as base 0, which is what put page 0 in the wedge's way.
/// corr (w23-second-pass, F-W23SP-REV-4): `Ok` certifies
/// reachability, not deliverability -- the gate TYPE and DPL
/// stay unchecked and defer to silicon: a present but
/// type-invalid gate re-faults inside the guest on delivery and
/// converges through the armed exception bitmap on the next
/// exit, so the cascade re-runs either way.
fn w19_gate_state(
    gmap: &GpaMap,
    cr0: u64,
    cr3: u64,
    cr4: u64,
    efer: u64,
    idt_base: u64,
    idt_limit: u64,
    vec: u64,
) -> W19Gate {
    // corr (w19-reset-trampoline, F-W19RT-REV-3): under CR0.PE=0
    // the table is the real-mode IVT -- 4-byte far pointers at
    // vec * 4, no present bit, and IDTR.limit bounds the 4-byte
    // unit (SDM 20.1.1). The 8-byte-gate model both over-reads
    // the limit and invents a P bit real mode does not carry.
    let gate_size = if efer & 0x400 != 0 {
        16u64
    } else if cr0 & 1 == 0 {
        4u64
    } else {
        8u64
    };
    let off = vec * gate_size;
    if off + gate_size - 1 > idt_limit {
        return W19Gate::BeyondLimit;
    }
    let eff = if efer & 0x400 != 0 {
        idt_base
    } else {
        idt_base & 0xFFFF_FFFF
    };
    let gpa = match w19_walk3(gmap, cr0, cr3, cr4, efer, eff + off) {
        W19Walk::Hit(gpa) => gpa,
        W19Walk::Miss => return W19Gate::Unmapped,
        // A table page the gmap cannot read proves nothing about
        // the gate -- keep the plain inject.
        W19Walk::Hole => return W19Gate::Ok,
    };
    if cr0 & 1 == 0 {
        // IVT entry: four readable bytes is the whole verdict --
        // a far pointer has no present bit to read.
        let mut e = [0u8; 4];
        return if gmap.read(gpa, &mut e) == 4 {
            W19Gate::Ok
        } else {
            W19Gate::Unmapped
        };
    }
    let Some(lo) = gmap.read_u64(gpa) else {
        return W19Gate::Unmapped;
    };
    if lo & (1 << 47) == 0 {
        return W19Gate::NotPresent;
    }
    W19Gate::Ok
}

/// W19: what the cascade proves for a reflected vector. The door
/// pairs an error code only when the injected vector equals the
/// reported exception's vector (`reported_exception` rides
/// `staged_inject_code` kernel-side), so a synthesized vector is
/// always delivered with intr-info bit 11 = 0 -- legal only where
/// the SDM allows it for the vector's class. Terminal states latch
/// directly rather than inject a vector the door cannot carry.
enum W19Dlvry {
    /// Inject this vector -- legal this pass under the bit-11
    /// pairing rule: its delivery needs resolved, or it is the
    /// cascade stage silicon would deliver that the door can
    /// express (a reflected #DF pairs (8, Some(0)) verbatim).
    Inject(u8),
    /// vec's delivery faults and the resulting #DF's delivery also
    /// faults -- silicon's terminal state is the triple fault.
    /// Inexpressible via VM-entry; the arm latches the reset door
    /// the cascade proves.
    Triple,
    /// vec's delivery faults, gate 8 is reachable, and an injected
    /// #DF cannot be carried this pass -- the arm's plain reflect
    /// re-runs the delivery cascade in silicon, which lands the
    /// #DF handler its gate proved.
    BoundDf,
    /// The cascade picked a vector the door cannot legally carry
    /// this pass: an unpaired code-carrying vector under PE=1
    /// (bit 11 = 0 where 1 is required) or a paired one under
    /// PE=0+UG (bit 11 forced to 1 where 0 is required) -- SDM
    /// 26.2.1.3. No honest delivery exists; the arm bounds on the
    /// reset door.
    BoundDoor,
}

/// W19: the vectors VM-entry requires an error code for whenever
/// CR0.PE=1 -- and forbids one for under PE=0+UG (SDM 26.2.1.3;
/// this VMM arms unrestricted guest at door setup, so PE=1 is the
/// live requirement and PE=0 the forbidden case): the code-carrying
/// set {8, 10-14, 17}.
fn w19_code_carrying(v: u8) -> bool {
    matches!(v, 8 | 10..=14 | 17)
}

/// W19 (reset-trampoline): delivery-feasibility cascade for a
/// reflected vector. The armed exception bitmap bounces every
/// generated cascade stage back to this arm, so a reflected event
/// whose IDT gate read faults in delivery never lands -- it
/// re-exits at the same RIP forever (the 4096-exit rip=0x9a03b
/// wedge). Silicon escalates inside the guest instead: delivery
/// fault, then #DF, then triple fault. Mirror it here: inject the
/// first deliverable of [`vec`, its delivery-fault vector] the door
/// can legally carry; a still-undeliverable #DF's own delivery
/// fault IS the hardware triple fault, so the run latches the
/// reset door directly.
fn w19_deliver_verdict(
    gmap: &GpaMap,
    vcpu_cptr: u64,
    vec: u8,
    err_code: Option<u64>,
) -> W19Dlvry {
    let Some(cr0) = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR0).ok() else {
        return W19Dlvry::Inject(vec);
    };
    let Some(cr3) = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3).ok() else {
        return W19Dlvry::Inject(vec);
    };
    let Some(cr4) = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR4).ok() else {
        return W19Dlvry::Inject(vec);
    };
    let Some(efer) = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_EFER).ok() else {
        return W19Dlvry::Inject(vec);
    };
    let Some(idt_base) = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_IDTR_BASE).ok() else {
        return W19Dlvry::Inject(vec);
    };
    let Some(idt_limit) = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_IDTR_LIMIT).ok() else {
        return W19Dlvry::Inject(vec);
    };
    // Scope: the reboot transition this lane owns runs without
    // LMA (compat mode on the trampoline pgd, then real mode). An
    // LMA guest's IDT is reachable in practice -- the early-boot
    // reflect class (w17/w18 lanes) delivers fine -- so the
    // cascade only fires outside long mode and never changes a
    // long-mode reflect.
    // corr (w23-second-pass, F-W23SP-REV-4): the LMA gate
    // consult below certifies reachability only --
    // `w19_gate_state` does not check gate TYPE/DPL (deferred
    // to silicon); a wrongly-Ok'd gate re-faults in-guest and
    // the cascade re-runs.
    if efer & 0x400 != 0 {
        // W22 (second-boot-bound): the unconditional reflect is
        // only honest while the exception-frame push window is
        // live -- a dead push aborts the delivery, the CPU
        // escalates to #DF, whose own push faults on the same
        // window (the 4096-exit rip=0x9a039 loop the reboot
        // trampoline's `wrmsr efer,0` #GP produced). corr
        // (w22-second-boot-bound, F-W22SBB-REV-2): the probe
        // binds CPL0 (ring-3 pushes switch to the TSS stack)
        // AND the resolved push site -- `w22_push_rsp` returns
        // the current rsp only while the gate's IST field is
        // zero (an IST'd gate pushes on the TSS's istN stack);
        // a failed CS_AR read fails closed instead of arming;
        // `w22_push_dead_code` covers the code_carry frame's
        // sixth slot at rsp-0x30. `Miss` is the confirmed
        // not-present evidence; a `Hole` walk stays
        // inconclusive and keeps the reflect.
        // W23 (second-pass): the `if efer & 0x400 != 0` branch
        // head arms no IDT proof -- the `reboot=t` triple door
        // invalidates the table while long mode stays on
        // (`idt_invalidate`, then a deliberate `int3` at a kernel
        // rip: delivery faults on the dead gate, the generated #DF
        // faults the same way, and silicon resets).
        // The fast reflect only holds while vec's gate resolves;
        // a dead gate falls through to the shared cascade below --
        // the same escalation the non-LMA path mirrors -- instead
        // of injecting a vector the delivery provably cannot land
        // (the 4096-exit same-rip loop at the int3's rip). A live
        // gate keeps the w22 probes verbatim: `w22_push_rsp` still
        // reads the gate's IST field to bind the real push site
        // (an IST'd delivery pushes on the TSS's istN stack).
        if w19_gate_state(gmap, cr0, cr3, cr4, efer, idt_base, idt_limit, u64::from(vec))
            == W19Gate::Ok
        {
            if let Ok(rsp) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RSP) {
                let cpl0 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_AR)
                    .map(|ar| (ar >> 5) & 3 == 0)
                    .unwrap_or(false);
                let Some(rsp) = w22_push_rsp(
                    gmap, vcpu_cptr, cr0, cr3, cr4, efer, idt_base,
                    idt_limit, vec, rsp,
                ) else {
                    return W19Dlvry::Inject(vec);
                };
                if cpl0 && w22_push_dead(gmap, cr0, cr3, cr4, efer, rsp) {
                    return W19Dlvry::Triple;
                }
                if cpl0 && w19_code_carrying(vec) && w22_push_dead_code(gmap, cr0, cr3, cr4, efer, rsp) {
                    return W19Dlvry::Triple;
                }
            }
            return W19Dlvry::Inject(vec);
        }
    }
    // corr (w19-reset-trampoline, F-W19RT-REV-1/-2/-3): entry
    // legality is mode-dependent -- VM-entry intr-info bit 11 must
    // be 1 for a code-carrying vector whenever PE=1 (or UG=0), and
    // must be 0 under PE=0+UG (SDM 26.2.1.3). The door pairs a
    // code only when the injected vector equals the reported
    // exception's vector, so the pairing the leg can predict is
    // `v == vec && err_code.is_some()`; a code-carrying vector is
    // carryable exactly when that pairing equals PE.
    let pe = cr0 & 1 != 0;
    let carry = |v: u8| {
        !w19_code_carrying(v) || (v == vec && err_code.is_some()) == pe
    };
    // corr (F-W19RT-REV-2): a reflected #DF IS expressible -- SDM
    // 24.8.3 prescribes vec 8 / hw-exception / deliver-error-code
    // with code 0, which is exactly what the door produces for a
    // paired (8, Some(0)) reported_exception. The real constraint
    // is pair availability: an unpaired vec 8 is entry-invalid
    // under PE=1, and the forced code makes even a paired vec 8
    // entry-invalid under PE=0+UG. A #DF whose own delivery
    // faults is the hardware triple fault.
    if vec == 8 {
        return match w19_gate_state(
            gmap, cr0, cr3, cr4, efer, idt_base, idt_limit, 8,
        ) {
            W19Gate::Ok if carry(8) => W19Dlvry::Inject(8),
            W19Gate::Ok => W19Dlvry::BoundDoor,
            _ => W19Dlvry::Triple,
        };
    }
    // The pinned Ok arm below injects vec verbatim, so a vec the
    // door cannot carry this pass bounds ahead of it: a
    // code-carrying vec reported without its code is a reflect
    // the door cannot express either (the w16 pfprobe abort
    // evidence -- ii 0x8000030e -> vm_instruction_error=0x7).
    // corr (w23-second-pass, F-W23SP-REV-4): Ok here likewise
    // certifies reachability, not deliverability -- gate TYPE
    // and DPL defer to silicon; a wrongly-Ok'd gate re-faults
    // in-guest and the cascade re-runs.
    let vec_gate = w19_gate_state(
        gmap, cr0, cr3, cr4, efer, idt_base, idt_limit, u64::from(vec),
    );
    if vec_gate == W19Gate::Ok && !carry(vec) {
        return W19Dlvry::BoundDoor;
    }
    let fault_vec = match vec_gate {
        W19Gate::Ok => return W19Dlvry::Inject(vec),
        W19Gate::BeyondLimit => 13u8,
        W19Gate::Unmapped => 14u8,
        W19Gate::NotPresent => 11u8,
    };
    // corr (F-W19RT-REV-1): vec's delivery fault becomes fault_vec
    // (11/13/14 -- all code-carrying), but the door can pair no
    // code for a vector the guest did not report, so the staged
    // inject carries bit 11 = 0: entry-invalid under PE=1 (the
    // same failure class the w16 pfprobe log commits), legal only
    // under PE=0+UG. When the door cannot carry it the stage is
    // bounded and the cascade continues to the #DF stage.
    if w19_gate_state(
        gmap, cr0, cr3, cr4, efer, idt_base, idt_limit, u64::from(fault_vec),
    ) == W19Gate::Ok
        && carry(fault_vec)
    {
        return W19Dlvry::Inject(fault_vec);
    }
    // fault_vec's delivery faulted too -- silicon's next stage is
    // #DF. A carryable vec 8 reaches the handler through the door
    // directly; an uncarryable one names the DF-door bound when
    // the plain reflect is itself legal (silicon re-runs the
    // cascade on it) and the door bound when it is not; a dead
    // gate 8 IS the hardware triple fault.
    let gate8 = w19_gate_state(gmap, cr0, cr3, cr4, efer, idt_base, idt_limit, 8);
    if gate8 == W19Gate::Ok && !carry(8) && !carry(vec) {
        return W19Dlvry::BoundDoor;
    }
    match gate8 {
        W19Gate::Ok if carry(8) => W19Dlvry::Inject(8),
        W19Gate::Ok => W19Dlvry::BoundDf,
        _ => W19Dlvry::Triple,
    }
}

/// W19: print the raw pagewalk chain for `va` (each level's entry,
/// `x` on a read failure) -- the census evidence for whether an
/// IDT gate's np verdict is a guest-table miss or a walk gap.
fn w19_dump_walk(gmap: &GpaMap, cr0: u64, cr3: u64, cr4: u64, efer: u64, va: u64) {
    print(" chain=");
    if cr0 & 0x8000_0000 == 0 {
        print("pgoff");
        return;
    }
    if efer & 0x400 != 0 {
        let mut table = cr3 & 0x000F_FFFF_FFFF_F000;
        for level in (1u8..=4).rev() {
            let idx = (va >> (12 + 9 * (level as u64 - 1))) & 0x1FF;
            match gmap.read_u64(table + idx * 8) {
                Some(ent) => {
                    print_hex(ent);
                    print(",");
                    if ent & 1 == 0 || (level > 1 && ent & 0x80 != 0) {
                        return;
                    }
                    table = ent & 0x000F_FFFF_FFFF_F000;
                }
                None => {
                    print("x,");
                    return;
                }
            }
        }
        print("leaf");
        return;
    }
    if cr4 & 0x20 != 0 {
        let pa_idx = (va >> 30) & 3;
        match gmap.read_u64((cr3 & !0x1F) + pa_idx * 8) {
            Some(pdpte) => {
                print_hex(pdpte);
                print(",");
                if pdpte & 1 == 0 {
                    return;
                }
                match gmap
                    .read_u64((pdpte & 0x000F_FFFF_FFFF_F000) + ((va >> 21) & 0x1FF) * 8)
                {
                    Some(pde) => {
                        print_hex(pde);
                        print(",");
                        if pde & 1 == 0 || pde & 0x80 != 0 {
                            return;
                        }
                        match gmap.read_u64(
                            (pde & 0x000F_FFFF_FFFF_F000) + ((va >> 12) & 0x1FF) * 8,
                        ) {
                            Some(pte) => {
                                print_hex(pte);
                                print(",leaf");
                            }
                            None => {
                                print("x");
                            }
                        }
                    }
                    None => {
                        print("x");
                    }
                }
            }
            None => {
                print("x");
            }
        }
        return;
    }
    print("leg32");
}

/// W19: one-shot wedge census for the first escalated delivery --
/// names the state the hardware cascade consumed: the guest's own
/// translation verdicts for RIP and the IDT gates, the effective
/// (mode-truncated) IDT window, and the live CS the fetch used.
fn w19_wedge_census(gmap: &GpaMap, vcpu_cptr: u64) {
    let rip = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP).unwrap_or(0);
    let cr0 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR0).unwrap_or(0);
    let cr3 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3).unwrap_or(0);
    let cr4 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR4).unwrap_or(0);
    let efer = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_EFER).unwrap_or(0);
    let idt_base = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_IDTR_BASE).unwrap_or(0);
    let idt_limit = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_IDTR_LIMIT).unwrap_or(0);
    let cs_sel = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_SEL).unwrap_or(0);
    let cs_base = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_BASE).unwrap_or(0);
    let cs_limit = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_LIMIT).unwrap_or(0);
    print("[vmm_smoke] w19 wedge: rip=");
    print_hex(rip);
    print(" cr0=");
    print_hex(cr0);
    print(" cr3=");
    print_hex(cr3);
    print(" cr4=");
    print_hex(cr4);
    print(" efer=");
    print_hex(efer);
    print(" cs=");
    print_hex(cs_sel);
    print("@");
    print_hex(cs_base);
    print("+");
    print_hex(cs_limit);
    print("\n");
    let rip_gpa = w19_walk(gmap, cr0, cr3, cr4, efer, rip);
    print("[vmm_smoke] w19 wedge: rip-walk=");
    print(if rip_gpa.is_some() { "ok" } else { "np" });
    if let Some(gpa) = rip_gpa {
        print(" gpa=");
        print_hex(gpa);
        let mut b = [0u8; 16];
        let n = gmap.read(gpa, &mut b);
        print(" insn=");
        for byte in b.iter().take(n) {
            print_hex(u64::from(*byte));
        }
    }
    print("\n");
    let eff = if efer & 0x400 != 0 {
        idt_base
    } else {
        idt_base & 0xFFFF_FFFF
    };
    // corr (w19-reset-trampoline, F-W19RT-REV-3): the census reads
    // the same gate geometry the cascade does -- 4-byte IVT
    // entries under CR0.PE=0.
    let gate_size = if efer & 0x400 != 0 {
        16u64
    } else if cr0 & 1 == 0 {
        4u64
    } else {
        8u64
    };
    print("[vmm_smoke] w19 wedge: idt=");
    print_hex(idt_base);
    print("+");
    print_hex(idt_limit);
    print(" eff=");
    print_hex(eff);
    for v in [8u64, 14] {
        let lin = eff + v * gate_size;
        print(" gate");
        print_u64(v);
        print("=");
        print_hex(lin);
        print(":");
        let walk_v = w19_walk3(gmap, cr0, cr3, cr4, efer, lin);
        print(match walk_v {
            W19Walk::Hit(_) => "ok",
            W19Walk::Miss => "np",
            W19Walk::Hole => "hole",
        });
        // corr (w19-reset-trampoline, F-W19RT-REV-4): the first
        // field is only the translation verdict; the second names
        // presence -- the verdict the cascade actually consumes. A
        // Hole that maps to Ok is "unproven", not "present": it
        // re-wedges the storm class if the page is really dead.
        print(":");
        print(match w19_gate_state(
            gmap, cr0, cr3, cr4, efer, idt_base, idt_limit, v,
        ) {
            W19Gate::Ok if matches!(walk_v, W19Walk::Hole) => "unproven",
            W19Gate::Ok => "present",
            W19Gate::BeyondLimit => "blim",
            W19Gate::Unmapped => "unmap",
            W19Gate::NotPresent => "notpres",
        });
        w19_dump_walk(gmap, cr0, cr3, cr4, efer, lin);
    }
    print("\n");
}

/// W24 (third-reset-bound): bounded forensic dump for post-commit
/// exception exits in the reboot trampoline region (rip <
/// 0x100000). The gen>=2 wedge is a same-rip exception storm whose
/// delivery the w19 cascade keeps marking deliverable: on the w21
/// carrier the refused-EFER #GP at rip=0x9a039 re-exited 4096 times
/// at the delivery push window (qual=0x193d98 in [rsp-0x10]) with
/// zero `w19 dlvry`/escalation lines -- the verdict returned
/// Inject(vec) every pass. This dump names the verdict's inputs
/// verbatim for the first `W24_DEXC_BUDGET` matching exits so the
/// gap between the leg's model and the hardware's verdict is the
/// logged evidence, not theory: the reported vector+code, the live
/// mode and segment image (a compat-mode push consults SS.limit,
/// which the push probes never model), the gate translations the
/// cascade consulted, the resolved push site, and each push-window
/// slot's raw pagewalk chain (the leaf entry's W bit -- a delivery
/// push is a WRITE, which `w22_push_dead`'s present-only walk
/// cannot see).
fn w24_dexc_probe(
    gmap: &GpaMap,
    vcpu_cptr: u64,
    vec8: u8,
    err_code: Option<u64>,
    exits: u64,
) {
    let sreg = |id: u64| vcpu_sreg_read(vcpu_cptr, id).unwrap_or(u64::MAX);
    let rip = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP).unwrap_or(u64::MAX);
    let rsp = vcpu_reg_read(vcpu_cptr, VCPU_REG_RSP).unwrap_or(u64::MAX);
    let rfl = vcpu_reg_read(vcpu_cptr, VCPU_REG_RFLAGS).unwrap_or(u64::MAX);
    print("[vmm_smoke] w24 dexc @exits=");
    print_u64(exits);
    print(" v=");
    print_hex(u64::from(vec8));
    print(" err=");
    match err_code {
        Some(e) => print_hex(e),
        None => {
            print("none");
        }
    }
    print(" rip=");
    print_hex(rip);
    print(" rsp=");
    print_hex(rsp);
    print(" rfl=");
    print_hex(rfl);
    print("\n");
    let cr0 = sreg(VCPU_SREG_CR0);
    let cr3 = sreg(VCPU_SREG_CR3);
    let cr4 = sreg(VCPU_SREG_CR4);
    let efer = sreg(VCPU_SREG_EFER);
    let idt_b = sreg(VCPU_SREG_IDTR_BASE);
    let idt_l = sreg(VCPU_SREG_IDTR_LIMIT);
    print("[vmm_smoke] w24 dexc cr0=");
    print_hex(cr0);
    print(" cr3=");
    print_hex(cr3);
    print(" cr4=");
    print_hex(cr4);
    print(" efer=");
    print_hex(efer);
    print(" idt=");
    print_hex(idt_b);
    print("+");
    print_hex(idt_l);
    print(" gdt=");
    print_hex(sreg(VCPU_SREG_GDTR_BASE));
    print("+");
    print_hex(sreg(VCPU_SREG_GDTR_LIMIT));
    print("\n");
    print("[vmm_smoke] w24 dexc cs=");
    print_hex(sreg(VCPU_SREG_CS_SEL));
    print("/");
    print_hex(sreg(VCPU_SREG_CS_BASE));
    print("+");
    print_hex(sreg(VCPU_SREG_CS_LIMIT));
    print("@");
    print_hex(sreg(VCPU_SREG_CS_AR));
    print(" ss=");
    print_hex(sreg(VCPU_SREG_SS_SEL));
    print("/");
    print_hex(sreg(VCPU_SREG_SS_BASE));
    print("+");
    print_hex(sreg(VCPU_SREG_SS_LIMIT));
    print("@");
    print_hex(sreg(VCPU_SREG_SS_AR));
    print(" tr=");
    print_hex(sreg(VCPU_SREG_TR_SEL));
    print("/");
    print_hex(sreg(VCPU_SREG_TR_BASE));
    print("+");
    print_hex(sreg(VCPU_SREG_TR_LIMIT));
    print("@");
    print_hex(sreg(VCPU_SREG_TR_AR));
    print("\n");
    // The gates the cascade consults, named by its own verdict type,
    // plus the raw walk chains (each level's entry verbatim -- the
    // leaf's W/NX bits are the fields `w22_push_dead` cannot see).
    for v in [u64::from(vec8), 8, 14] {
        let gate_size = if efer & 0x400 != 0 {
            16u64
        } else if cr0 & 1 == 0 {
            4u64
        } else {
            8u64
        };
        let eff = if efer & 0x400 != 0 {
            idt_b
        } else {
            idt_b & 0xFFFF_FFFF
        };
        let lin = eff + v * gate_size;
        print("[vmm_smoke] w24 gate");
        print_u64(v);
        print("=");
        print_hex(lin);
        print(":");
        print(
            match w19_gate_state(gmap, cr0, cr3, cr4, efer, idt_b, idt_l, v) {
                W19Gate::Ok => "ok",
                W19Gate::BeyondLimit => "blim",
                W19Gate::Unmapped => "unmap",
                W19Gate::NotPresent => "np",
            },
        );
        w19_dump_walk(gmap, cr0, cr3, cr4, efer, lin);
        print("\n");
    }
    // The push site the cascade binds: current rsp only while the
    // gate's IST field is zero, else the TSS's istN entry -- None
    // means the site is unresolvable and the verdict keeps the
    // plain reflect verbatim.
    let site = w22_push_rsp(gmap, vcpu_cptr, cr0, cr3, cr4, efer, idt_b, idt_l, vec8, rsp);
    print("[vmm_smoke] w24 push site=");
    match site {
        Some(s) => print_hex(s),
        None => {
            print("none");
        }
    }
    // Each slot the delivery writes: the five-qword frame at
    // rsp-8..rsp-0x28 plus the code_carry error-code slot at
    // rsp-0x30. The raw chain names every level's entry -- the
    // leaf's W bit decides whether a WRITE can land at all, and a
    // Miss on any slot is the delivery fault silicon escalates.
    if let Some(base) = site.or(if rsp == u64::MAX { None } else { Some(rsp) }) {
        for i in 1..=6u64 {
            print(" pw");
            print_u64(i);
            print("=");
            w19_dump_walk(gmap, cr0, cr3, cr4, efer, base.wrapping_sub(i * 8));
        }
    }
    print("\n");
}

/// Which modeled device a fault GPA belongs to -- a single mutable
/// view so `w11_mmio_service` never holds two borrows of the models.
enum Mmio<'a> {
    Hpet(&'a mut hpet::Hpet),
    IoApic(&'a mut ioapic_guest::IoApic),
    #[cfg(feature = "ext-smp-ipi")]
    Lapic(&'a mut con::Lapic),
}

impl Mmio<'_> {
    fn read(&self, off: u64, size: u8) -> u64 {
        match self {
            Mmio::Hpet(h) => h.mmio_read(off, size),
            Mmio::IoApic(i) => i.mmio_read(off, size),
            #[cfg(feature = "ext-smp-ipi")]
            Mmio::Lapic(l) => l.xapic_read(off),
        }
    }
    fn write(&mut self, off: u64, value: u64, size: u8) -> Option<ioapic_guest::IoOutcome> {
        match self {
            Mmio::Hpet(h) => {
                h.mmio_write(off, value, size);
                None
            }
            Mmio::IoApic(i) => i.mmio_write(off, value, size),
            #[cfg(feature = "ext-smp-ipi")]
            Mmio::Lapic(l) => {
                l.xapic_write(off, value);
                None
            }
        }
    }
}

fn mask8(size: u8) -> u64 {
    if size >= 8 {
        u64::MAX
    } else {
        (1u64 << (size * 8)) - 1
    }
}

/// Service one EPT/NPF exit against the MMIO models: decode the
/// faulting instruction, apply it, advance the guest RIP. `logs`
/// caps the per-access print stream. Returns `false` when the
/// instruction can't be fetched or decoded -- the caller's repeat
/// census then names the bound.
fn w11_mmio_service(
    gmap: &GpaMap,
    vcpu_cptr: u64,
    gpa: u64,
    hpet: &mut hpet::Hpet,
    ioapic: &mut ioapic_guest::IoApic,
    _lapic: &mut con::Lapic,
    logs: &mut u64,
    undecoded: &mut u64,
    hpet_log: &mut u64,
) -> bool {
    let is_hpet = (hpet::HPET_GPA..hpet::HPET_GPA + hpet::HPET_WINDOW).contains(&gpa);
    let is_lapic = cfg!(feature = "ext-smp-ipi")
        && (con::LAPIC_STUB_GPA..con::LAPIC_STUB_GPA + 4096).contains(&gpa);
    let off = if is_lapic {
        gpa - con::LAPIC_STUB_GPA
    } else if is_hpet {
        gpa - hpet::HPET_GPA
    } else {
        gpa - ioapic_guest::IOAPIC_GPA
    };
    // W15 (exception-delivery): the HPET program trace -- every
    // non-counter-window access names the register the guest
    // touched so a bailed `hpet_enable` shows its last door. The
    // 0xf0 counter window is skipped: `hpet_counting` polls it in
    // a TSC-bounded loop and would flood the bounded print.
    if is_hpet && !(0xf0..0xf8).contains(&off) && *hpet_log < 64 {
        *hpet_log += 1;
        print("[vmm_smoke] w15 hpet off=");
        print_hex(off);
        print("\n");
    }
    let (buf, have) = w11_fetch_insn(gmap, vcpu_cptr);
    let Ok(rip) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) else {
        return false;
    };
    let Some(dec) = insn::decode(&buf, have) else {
        *undecoded += 1;
        if *undecoded <= 8 {
            print("[vmm_smoke] w11 undecoded rip=");
            print_hex(rip);
            print(" gpa=");
            print_hex(gpa);
            print(" b=");
            print_hex(u64::from(buf[0]));
            print(",");
            print_hex(u64::from(buf[1]));
            print(",");
            print_hex(u64::from(buf[2]));
            print("\n");
        }
        return false;
    };
    let mut dev = if is_hpet {
        Mmio::Hpet(hpet)
    } else {
        Mmio::IoApic(ioapic)
    };
    #[cfg(feature = "ext-smp-ipi")]
    if is_lapic {
        let size = match dec.op {
            insn::Op::Write { size, .. }
            | insn::Op::WriteImm { size, .. }
            | insn::Op::Read { size, .. } => size,
            _ => return false,
        };
        if size != 4 || off & 15 != 0 || off > 0x3f0 {
            *undecoded += 1;
            return false;
        }
        dev = Mmio::Lapic(_lapic);
    }
    let mut apply_ok = true;
    match dec.op {
        insn::Op::Write { gpr, size } => {
            let door = insn::DOOR_GPR[gpr as usize & 0xF] as u64;
            let v = vcpu_reg_read(vcpu_cptr, door).unwrap_or(0) & mask8(size);
            let _ = dev.write(off, v, size);
        }
        insn::Op::WriteImm { imm, size } => {
            let _ = dev.write(off, imm & mask8(size), size);
        }
        insn::Op::Read { gpr, size } => {
            let v = dev.read(off, size) & mask8(size);
            apply_ok = w11_write_gpr(vcpu_cptr, gpr, v, size);
        }
        insn::Op::ReadExt {
            gpr,
            src_size,
            dest_size,
            sign,
        } => {
            let raw = dev.read(off, src_size) & mask8(src_size);
            let ext = if sign {
                let bits = (src_size * 8) as u32;
                (((raw << (64 - bits)) as i64) >> (64 - bits)) as u64
            } else {
                raw
            };
            apply_ok = w11_write_gpr(vcpu_cptr, gpr, ext, dest_size);
        }
        insn::Op::Rmw { alu, gpr, size } => {
            let door = insn::DOOR_GPR[gpr as usize & 0xF] as u64;
            let m = dev.read(off, size);
            let r = vcpu_reg_read(vcpu_cptr, door).unwrap_or(0) & mask8(size);
            let _ = dev.write(off, alu.apply(m, r) & mask8(size), size);
        }
        insn::Op::Xchg {
            gpr,
            size,
            compare,
        } => {
            let door = insn::DOOR_GPR[gpr as usize & 0xF] as u64;
            let m = dev.read(off, size) & mask8(size);
            let r = vcpu_reg_read(vcpu_cptr, door).unwrap_or(0) & mask8(size);
            if compare {
                // cmpxchg: rax <- mem always; mem <- gpr when equal.
                let acc = vcpu_reg_read(vcpu_cptr, VCPU_REG_RAX).unwrap_or(0) & mask8(size);
                apply_ok = w11_write_gpr(vcpu_cptr, 0, m, size.max(4));
                if acc == m {
                    let _ = dev.write(off, r, size);
                }
            } else {
                let _ = dev.write(off, r, size);
                apply_ok = w11_write_gpr(vcpu_cptr, gpr, m, size);
            }
        }
    }
    if *logs < 48 {
        *logs += 1;
        print("[vmm_smoke] w11 mmio ");
        print(if is_hpet { "hpet" } else { "ioapic" });
        print(" off=");
        print_hex(off);
        print(" len=");
        print_u64(dec.len as u64);
        print("\n");
    }
    apply_ok
        && vcpu_reg_write(
            vcpu_cptr,
            VCPU_REG_RIP,
            rip.wrapping_add(dec.len as u64),
        )
        .is_ok()
}
/// W9 census: the halt-arm state dump — names whether the park is
/// an interrupt wait (IF=1) or a terminal halt (IF=0), who called
/// the halt thunk (stack return addresses in kernel text), and
/// which IDT is live (early-IDT stubs live in `.init.text`, the
/// post-`trap_init` gates in `.text`).
fn w9_halt_census(gmap: &GpaMap, vcpu_cptr: u64) {
    // Depth bound (corr-w14-userfault-thread7): this census chain
    // is the domain's deepest -- the w13 fault frame measured its
    // live stack depth at STACK_TOP - rsp = 0x4BF8 = 19,448 B. The
    // stack top and the provisioned budget mirror init's loader
    // literals (`stack_top` = 0x7FFF_FFFF_0000;
    // `domain_stack_pages(vmm_smoke.elf)` = 16 pages = 64 KiB —
    // w19's reset-commit underrun doubled the provision; the
    // budget literal tracks it). Re-aim (merge-w22-blk-persist
    // union): theirs noted the assert's literal tracked the stale
    // 8-page budget and fired under the lane's census growth -- the
    // bound now names the actual grant.

    // Assert the live depth at census entry stays inside the
    // provision so the next census-chain growth trips the named
    // bound -- a loud `[vmm_smoke] PANIC` + process_exit -- instead
    // of silently re-underrunning into the same USERFAULT park.
    const DOMAIN_STACK_TOP: u64 = 0x7FFF_FFFF_0000;
    const DOMAIN_STACK_BUDGET: u64 = 16 * 4096;
    let depth_probe = core::hint::black_box(0u64);
    let live_depth = DOMAIN_STACK_TOP - core::ptr::addr_of!(depth_probe) as u64;
    assert!(
        live_depth < DOMAIN_STACK_BUDGET,
        "w9_halt_census depth bound: census chain overruns the provisioned domain stack"
    );
    let rsp = vcpu_reg_read(vcpu_cptr, VCPU_REG_RSP).unwrap_or(0);
    let rflags = vcpu_reg_read(vcpu_cptr, VCPU_REG_RFLAGS).unwrap_or(0);
    print("[vmm_smoke] w9 halt: rip=");
    if let Ok(rip) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) {
        print_hex(rip);
    } else {
        print("<unread>");
    }
    print(" rsp=");
    print_hex(rsp);
    print(" rflags=");
    print_hex(rflags);
    print(" if=");
    print_u64((rflags >> 9) & 1);
    print("\n");
    let cr0 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR0).unwrap_or(0);
    let cr3 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3).unwrap_or(0);
    let cr4 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR4).unwrap_or(0);
    let efer = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_EFER).unwrap_or(0);
    let idt_base = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_IDTR_BASE).unwrap_or(0);
    let idt_limit = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_IDTR_LIMIT).unwrap_or(0);
    let cs_ar = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_AR).unwrap_or(0);
    let ss_ar = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_SS_AR).unwrap_or(0);
    print("[vmm_smoke] w9 halt: cr0=");
    print_hex(cr0);
    print(" cr3=");
    print_hex(cr3);
    print(" cr4=");
    print_hex(cr4);
    print(" efer=");
    print_hex(efer);
    print(" idt=");
    print_hex(idt_base);
    print("+");
    print_hex(idt_limit);
    print(" cs_ar=");
    print_hex(cs_ar);
    print(" ss_ar=");
    print_hex(ss_ar);
    print("\n");
    // Guest stack — return-address candidates are the words in the
    // kernel mapping ranges (.text 0xffffffff81000000.., .init.text
    // 0xffffffff82956000..); every nonzero word in those ranges is
    // printed so the caller chain survives offline naming.
    let mut text_words = 0u64;
    let mut other_words = 0u64;
    for i in 0..160u64 {
        let va = rsp.wrapping_add(i * 8);
        let Some(w) = w9_read_lin_u64(gmap, cr3, va) else {
            break;
        };
        if (0xffff_ff80_0000_0000..=0xffff_ffff_ffff_ffff).contains(&w) {
            print("[vmm_smoke] w9 stk+");
            print_hex(i * 8);
            print("=");
            print_hex(w);
            print("\n");
            text_words += 1;
        } else if w != 0 {
            other_words += 1;
        }
    }
    print("[vmm_smoke] w9 stack: text_words=");
    print_u64(text_words);
    print(" other_nonzero=");
    print_u64(other_words);
    print("\n");
    // Guest IDT — each present gate's handler linear address.
    let vectors = core::cmp::min((idt_limit + 1) / 16, 256);
    let mut printed = 0u64;
    for v in 0..vectors {
        let mut gate = [0u8; 16];
        let mut got = 0usize;
        for j in 0..2u64 {
            let va = idt_base.wrapping_add(v * 16 + j * 8);
            match w9_read_lin_u64(gmap, cr3, va) {
                Some(w) => gate[(j * 8) as usize..(j * 8) as usize + 8]
                    .copy_from_slice(&w.to_le_bytes()),
                None => break,
            }
            got += 8;
        }
        if got < 16 {
            break;
        }
        let lo = u64::from_le_bytes(gate[..8].try_into().unwrap_or([0; 8]));
        let hi = u64::from_le_bytes(gate[8..].try_into().unwrap_or([0; 8]));
        let handler = (lo & 0xFFFF) | ((lo >> 32) & 0xFFFF_0000) | ((hi & 0xFFFF_FFFF) << 32);
        let type_attr = ((lo >> 40) & 0xFF) as u8;
        if handler != 0 && type_attr & 0x80 != 0 && (v >= 0xD0 || printed < 96) {
            printed += 1;
            print("[vmm_smoke] w9 idt[");
            print_u64(v);
            print("]=");
            print_hex(handler);
            print(" t=");
            print_hex(u64::from(type_attr & 0x1F));
            print("\n");
        }
    }
    print("[vmm_smoke] w9 idt vectors_present=");
    print_u64(printed);
    print("\n");
    // W9 (native-halt-console): the bound-state probe — the globals
    // the current bound's diagnosis says should hold nonzero values.
    // For the rb-alloc memset bound these are the ring-buffer init's
    // write-set (nr_pages, flags, subbuf size, and the rep-stos'd
    // struct): all-zero => the setter initcall never ran (ordering);
    // a selective hole => a lost store in the emulation path.
    const W9_PROBE_VAS: [u64; 8] = [
        0xffff_ffff_825a_b7bc, // movl $0x40 @ 0x8298133d (nr_pages)
        0xffff_ffff_825a_b7e6, // movw %dx     @ 0x82981347
        0xffff_ffff_825a_b6fc, // movw %cx     @ 0x8298135d (0x2430)
        0xffff_ffff_825a_b708, // rep stos region start
        0xffff_ffff_825a_b710,
        0xffff_ffff_825a_b718,
        0xffff_ffff_825a_b720,
        0xffff_ffff_825a_b728,
    ];
    for (i, va) in W9_PROBE_VAS.iter().enumerate() {
        match w9_read_lin_u64(gmap, cr3, *va) {
            Some(w) => {
                print("[vmm_smoke] w9 g[");
                print_u64(i as u64);
                print("]");
                print_hex(*va);
                print("=");
                print_hex(w);
                print("\n");
            }
            None => {
                print("[vmm_smoke] w9 g[");
                print_u64(i as u64);
                print("]");
                print_hex(*va);
                print("=<unmapped>\n");
            }
        }
    }
    w9_scan_logbuf(gmap);
}

/// W9 (native-halt-console): scan low guest RAM for the kernel's
/// printk ring buffer (`__log_buf` lives in `.bss`, the first ~64MB
/// of guest physical). The panic path already ran `printk` — the
/// buffered oops report (BUG line, RIP, call trace) is the guest's
/// own account of the fatal fault; `printk` only fails to reach the
/// serial console when consoles haven't registered.
fn w9_scan_logbuf(gmap: &GpaMap) {
    // Formatted-record substrings — the rodata templates hold the
    // "%s"/"%04x" skeletons, so only the printk'd text in __log_buf
    // carries the substituted words below.
    const NEEDLES: [&[u8]; 5] = [
        b"overflow in memset",
        b"RIP: 0010",
        b"not syncing: Attempted to kill",
        b"end Kernel panic - not syncing: A",
        b"Linux version 6",
    ];
    // W13: static scratch — the merged legs' locals put this frame's
    // ~7K over the domain's 16K stack when the park census fires
    // (rsp ran off 0x7FFF_FFFE_C000 inside `w9_halt_census`). One
    // call site, once per run — same shape as `LAPIC_PAGE`.
    let page = unsafe { &mut *core::ptr::addr_of_mut!(W9_LOGBUF_PAGE) };
    let text = unsafe { &mut *core::ptr::addr_of_mut!(W9_LOGBUF_TEXT) };
    let mut hits = 0u64;
    for off in (0..0x4000_000u64).step_by(4096) {
        if hits >= 12 {
            break;
        }
        if gmap.read(off, &mut page[..]) < 4096 {
            continue;
        }
        for needle in NEEDLES {
            if let Some(pos) = page
                .windows(needle.len())
                .position(|w| w == needle)
            {
                print("[vmm_smoke] w9 logbuf hit @gpa=");
                print_hex(off + pos as u64);
                print("\n");
                let start = pos.saturating_sub(256);
                let end = core::cmp::min(4096, pos + 2560);
                let mut tlen = 0usize;
                for i in start..end {
                    let b = page[i];
                    text[tlen] = if (0x20..0x7f).contains(&b) || b == b'\n' {
                        b
                    } else {
                        b'|'
                    };
                    tlen += 1;
                }
                if let Ok(s) = core::str::from_utf8(&text[..tlen]) {
                    print(s);
                }
                print("\n[vmm_smoke] w9 logbuf end\n");
                hits += 1;
                break;
            }
        }
    }
    if hits == 0 {
        print("[vmm_smoke] w9 logbuf: no marker in first 64MB\n");
    }
}

/// W15 (init-runs): the pid-1 (kernel_init) park probe -- walks
/// the guest's task list off the exported `init_task` anchor,
/// names pid 1's blocked stack via the saved `thread.sp`, and
/// reads the `pt_regs` frame at the stack top for the userspace
/// verdict (`cs == 0x33` => a user-mode frame exists; its `ip` is
/// the init binary's own program counter).
///
/// Field offsets are this bzImage's exact layout, measured off
/// its `.BTF` (task_struct: `__state`@24, `stack`@32,
/// `on_cpu`@52, `tasks`@1256, `pid`@1456, `comm`@2016,
/// `thread`@6912 + `thread_struct.sp`@24 = 6936; `pt_regs`:
/// `ip`@128, `cs`@136, `sp`@152, size 168; THREAD_SIZE 0x4000).
/// `init_task` is the committed image's `__ksymtab` value; the
/// run's own CR3 walk (`w9_walk`/`w9_read_lin_u64`) resolves
/// every address, so slab-allocated tasks and any vmap'd stack
/// translate honestly.
fn w15_pid1_census(gmap: &GpaMap, vcpu_cptr: u64) {
    const INIT_TASK: u64 = 0xffff_ffff_8240_a900;
    const TASKS: u64 = 1256;
    const PID: u64 = 1456;
    const STATE: u64 = 24;
    const STACK: u64 = 32;
    const ON_CPU: u64 = 52;
    const THREAD_SP: u64 = 6912 + 24;
    const THREAD_SIZE: u64 = 0x4000;
    const PT_REGS: u64 = 168;
    let cr3 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3).unwrap_or(0);
    let sentinel = INIT_TASK + TASKS;
    let Some(head) = w9_read_lin_u64(gmap, cr3, sentinel) else {
        print("[vmm_smoke] w15 pid1: init_task.tasks unreadable\n");
        return;
    };
    print("[vmm_smoke] w15 tasks head=");
    print_hex(head);
    print("\n");
    let mut node = head;
    let mut found = false;
    for _ in 0..16u8 {
        if node == sentinel || node < 0xffff_8000_0000_0000 {
            break;
        }
        let task = node.wrapping_sub(TASKS);
        let Some(pid_w) = w9_read_lin_u64(gmap, cr3, task + PID) else {
            print("[vmm_smoke] w15 pid1: task page unmapped va=");
            print_hex(task);
            print("\n");
            break;
        };
        if pid_w as u32 == 1 {
            found = true;
            let state = w9_read_lin_u64(gmap, cr3, task + STATE).unwrap_or(u64::MAX);
            let on_cpu = w9_read_lin_u64(gmap, cr3, task + ON_CPU).unwrap_or(u64::MAX);
            let stack = w9_read_lin_u64(gmap, cr3, task + STACK).unwrap_or(0);
            let sp = w9_read_lin_u64(gmap, cr3, task + THREAD_SP).unwrap_or(0);
            print("[vmm_smoke] w15 pid1: state=");
            print_hex(state & 0xffff_ffff);
            print(" on_cpu=");
            print_hex(on_cpu & 0xffff_ffff);
            print(" stack=");
            print_hex(stack);
            print(" sp=");
            print_hex(sp);
            print("\n");
            // The blocked task's saved stack -- text-range words
            // in [sp, stack+THREAD_SIZE) are the live+dead call
            // frames; the deepest is the park site. On a RUNNING
            // task (on_cpu != 0) `thread.sp` is the last switch-out
            // frame -- stale, not the live chain -- so the walk
            // stays gated to the blocked case.
            let mut tw = 0u64;
            let mut i = 0u64;
            let stack_top = stack.wrapping_add(THREAD_SIZE);
            while on_cpu == 0 && tw < 48 && i < THREAD_SIZE / 8 {
                let va = sp.wrapping_add(i * 8);
                if stack != 0 && va >= stack_top {
                    break;
                }
                let Some(w) = w9_read_lin_u64(gmap, cr3, va) else {
                    break;
                };
                if (0xffff_ffff_8100_0000..0xffff_ffff_8300_0000).contains(&w) {
                    print("[vmm_smoke] w15 p1 stk+");
                    print_hex(i * 8);
                    print("=");
                    print_hex(w);
                    print("\n");
                    tw += 1;
                }
                i += 1;
            }
            if stack != 0 {
                // userspace verdict: a 0x33 cs at the stack-top
                // pt_regs means the exec'd frame exists.
                let regs = stack_top.wrapping_sub(PT_REGS);
                let ip = w9_read_lin_u64(gmap, cr3, regs + 128).unwrap_or(0);
                let cs = w9_read_lin_u64(gmap, cr3, regs + 136).unwrap_or(0);
                let usp = w9_read_lin_u64(gmap, cr3, regs + 152).unwrap_or(0);
                print("[vmm_smoke] w15 pid1 ptregs cs=");
                print_hex(cs & 0xffff);
                print(" ip=");
                print_hex(ip);
                print(" usp=");
                print_hex(usp);
                print("\n");
            }
            break;
        }
        let Some(next) = w9_read_lin_u64(gmap, cr3, node) else {
            break;
        };
        node = next;
    }
    if !found {
        print("[vmm_smoke] w15 pid1: not found in task list\n");
    }
}

/// W16 (pf-delivery): the buildroot-anchored task census. The w15
/// probe's constants are the Alpine image's own (`init_task`
/// 0xffffffff8240a900 + its field geometry); the buildroot 7.1.13
/// payload relocates every anchor -- these are measured off the
/// recipe's own vmlinux (nm `init_task`/`init_stack`, the
/// INIT_TASK self-pointer chains, `__switch_to_asm`'s `0xc08(%rsi)`
/// stack swap, `sched_cpu_dying`/`set_task_cpu` field reads):
///
///   INIT_TASK 0xffffffff82c0ca00, TASKS 0x528, PID 0x5f0,
///   STATE 0x18, ON_CPU 0x68, STACK 0x20, COMM 0x7c8,
///   THREAD_SP 0xc08, THREAD_SIZE 0x4000, PT_REGS 168.
///
/// A pre-userspace park never reaches the w15 arm's userspace
/// crossing, and the Alpine anchor resolves `tasks head=0x0`
/// garbage under this payload -- so this census walks the whole
/// list, prints every task (pid/comm/state/on_cpu), and dumps the
/// blocked chain's kernel-text words for up to four blocked tasks
/// (pid1 included). A hlt-idle park with a blocked pid1 names the
/// wait site mechanically: the deepest stack words are the
/// schedule_out call chain (schedule / io_schedule /
/// schedule_timeout / wait_for_completion / rcu_wait...).
fn w16_task_census(gmap: &GpaMap, vcpu_cptr: u64) {
    const INIT_TASK: u64 = 0xffff_ffff_82c0_ca00;
    const TASKS: u64 = 0x528;
    const PID: u64 = 0x5f0;
    const STATE: u64 = 0x18;
    const ON_CPU: u64 = 0x68;
    const STACK: u64 = 0x20;
    const COMM: u64 = 0x7c8;
    const THREAD_SP: u64 = 0xc08;
    const THREAD_SIZE: u64 = 0x4000;
    const PT_REGS: u64 = 168;
    let cr3 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3).unwrap_or(0);
    let sentinel = INIT_TASK + TASKS;
    let Some(head) = w9_read_lin_u64(gmap, cr3, sentinel) else {
        print("[vmm_smoke] w16 tasks: init_task.tasks unreadable\n");
        return;
    };
    print("[vmm_smoke] w16 tasks head=");
    print_hex(head);
    print("\n");
    let mut node = head;
    let mut blocked_dumped = 0u64;
    for _ in 0..64u8 {
        if node == sentinel || node < 0xffff_8000_0000_0000 {
            break;
        }
        let task = node.wrapping_sub(TASKS);
        let Some(pid_w) = w9_read_lin_u64(gmap, cr3, task + PID) else {
            print("[vmm_smoke] w16 task: page unmapped va=");
            print_hex(task);
            print("\n");
            break;
        };
        let pid = pid_w as u32;
        let state = w9_read_lin_u64(gmap, cr3, task + STATE).unwrap_or(u64::MAX);
        let on_cpu = w9_read_lin_u64(gmap, cr3, task + ON_CPU).unwrap_or(u64::MAX);
        let stack = w9_read_lin_u64(gmap, cr3, task + STACK).unwrap_or(0);
        print("[vmm_smoke] w16 task pid=");
        print_u64(u64::from(pid));
        print(" comm=");
        // comm is TASK_COMM_LEN (16) bytes; bounded print stops at
        // NUL -- print the raw bytes as hex pairs, one u64 per
        // register word (8 chars), to stay inside the print
        // helpers' u64-only contract.
        for half in 0..2u64 {
            let w = w9_read_lin_u64(gmap, cr3, task + COMM + half * 8).unwrap_or(0);
            print_hex(w);
        }
        print(" st=");
        print_hex(state & 0xffff_ffff);
        print(" oncpu=");
        print_u64(on_cpu & 0xffff_ffff);
        print(" stack=");
        print_hex(stack);
        print("\n");
        if pid == 1 && stack != 0 {
            let stack_top = stack.wrapping_add(THREAD_SIZE);
            let regs = stack_top.wrapping_sub(PT_REGS);
            let ip = w9_read_lin_u64(gmap, cr3, regs + 128).unwrap_or(0);
            let cs = w9_read_lin_u64(gmap, cr3, regs + 136).unwrap_or(0);
            let usp = w9_read_lin_u64(gmap, cr3, regs + 152).unwrap_or(0);
            print("[vmm_smoke] w16 pid1 ptregs cs=");
            print_hex(cs & 0xffff);
            print(" ip=");
            print_hex(ip);
            print(" usp=");
            print_hex(usp);
            print("\n");
        }
        // The blocked-task walk: a nonzero `__state` means the task
        // is off the runqueue; its switch-out stack under
        // thread.sp carries the blocking call chain. Cap the
        // walkers at four so a run's log stays inside the census
        // budget.
        if state & 0xffff_ffff != 0 && stack != 0 && blocked_dumped < 4 {
            blocked_dumped += 1;
            let sp = w9_read_lin_u64(gmap, cr3, task + THREAD_SP).unwrap_or(0);
            print("[vmm_smoke] w16 blk pid=");
            print_u64(u64::from(pid));
            print(" sp=");
            print_hex(sp);
            print("\n");
            let stack_top = stack.wrapping_add(THREAD_SIZE);
            let mut tw = 0u64;
            let mut i = 0u64;
            while tw < 48 && i < THREAD_SIZE / 8 {
                let va = sp.wrapping_add(i * 8);
                if va >= stack_top {
                    break;
                }
                let Some(w) = w9_read_lin_u64(gmap, cr3, va) else {
                    break;
                };
                if (0xffff_ffff_8100_0000..0xffff_ffff_8300_0000).contains(&w) {
                    print("[vmm_smoke] w16 blk+");
                    print_hex(i * 8);
                    print("=");
                    print_hex(w);
                    print("\n");
                    tw += 1;
                }
                i += 1;
            }
        }
        let Some(next) = w9_read_lin_u64(gmap, cr3, node) else {
            break;
        };
        node = next;
    }
}

/// W18 (syscall-census): the in-flight frame census state. A guest
/// SYSCALL never VM-exits -- LSTAR enters the guest kernel
/// in-guest -- so the only window into a live syscall is the
/// stack-top pt_regs of the running task at each kernel-mode exit:
/// `regs = (rsp | 0x3fff) + 1 - 168`, `cs&0xffff == 0x33` names a
/// user frame, `orig_ax`@120 the nr, di/si/dx/r10 the args, and
/// `ax`@80 the entry rax (== nr while blocked; a staged return
/// value once the kernel writes it). Slots key on the stack-top
/// VA -- one task's frame per slot; a slot whose (nr, ip) changes
/// between samples completed the previous frame; the slots still
/// live at a bound are the parked set the frame walk names
/// verbatim. Coverage stays honest: a syscall that enters and
/// returns inside one exit window never appears, so the census
/// claims only what the samples caught.
struct W18Census {
    samples: u64,
    // [key, nr, ip, di, si, dx, ax_last, hits, flags(bit0=err
    // staged on this frame)] -- one live frame per stack top.
    slots: [[u64; 9]; 24],
    slot_n: usize,
    slot_ovf: u64,
    nr_seen: [u64; 512],
    nr_done: [u64; 512],
    nr_err: [u64; 512],
    // The first staged errno-band ax a live frame carried --
    // [nr, ip, ax, exits]; first_ret[0] == u64::MAX means none.
    first_ret: [u64; 4],
}

/// W18 (syscall-census): one frame sample at a kernel-mode exit.
/// Reads the running task's stack-top pt_regs under the exit's own
/// CR3; a 0x33 cs with nr <= 453 (the guest's table top,
/// do_syscall_64's `cmp $0x1c6`) and user-range ip/sp admits the
/// frame (boot/kernel-thread stacks fail the selector check). A
/// new (nr, ip) at a slot finalizes the old frame into `nr_done`;
/// the first occurrence of each nr prints its verbatim entry frame
/// so the log carries (rip, args) for every syscall issued.
fn w18_frame_sample(
    gmap: &GpaMap,
    cr3: u64,
    rsp: u64,
    exits: u64,
    c: &mut W18Census,
) {
    const PT_REGS: u64 = 168;
    let top = (rsp | 0x3fff).wrapping_add(1);
    let regs = top.wrapping_sub(PT_REGS);
    let Some(cs) = w9_read_lin_u64(gmap, cr3, regs + 136) else {
        return;
    };
    if cs & 0xffff != 0x33 {
        return;
    }
    let Some(nr) = w9_read_lin_u64(gmap, cr3, regs + 120) else {
        return;
    };
    let ip = w9_read_lin_u64(gmap, cr3, regs + 128).unwrap_or(0);
    let usp = w9_read_lin_u64(gmap, cr3, regs + 152).unwrap_or(0);
    // Admit bound: the guest's syscall table tops at index 453
    // (do_syscall_64 bounds dispatch at `cmp $0x1c6`; nr>453 lands
    // the ni arm) -- the pre-corr gate
    // `if nr >= 450 || ip >= 0x8000_0000_0000 || usp >= 0x8000_0000_0000 {`
    // silently unsampled the real nrs 450..=453 (corr
    // w18-syscall-census).
    if nr > 453 || ip >= 0x8000_0000_0000 || usp >= 0x8000_0000_0000 {
        return;
    }
    let ax = w9_read_lin_u64(gmap, cr3, regs + 80).unwrap_or(0);
    let di = w9_read_lin_u64(gmap, cr3, regs + 112).unwrap_or(0);
    let si = w9_read_lin_u64(gmap, cr3, regs + 104).unwrap_or(0);
    let dx = w9_read_lin_u64(gmap, cr3, regs + 96).unwrap_or(0);
    let r10 = w9_read_lin_u64(gmap, cr3, regs + 56).unwrap_or(0);
    c.samples += 1;
    let mut hit = usize::MAX;
    for s in 0..c.slot_n {
        if c.slots[s][0] == top {
            hit = s;
            break;
        }
    }
    let s = if hit != usize::MAX {
        hit
    } else if c.slot_n < c.slots.len() {
        let s = c.slot_n;
        c.slot_n += 1;
        c.slots[s] = [top, u64::MAX, 0, 0, 0, 0, 0, 0, 0];
        s
    } else {
        c.slot_ovf += 1;
        return;
    };
    if c.slots[s][1] != nr || c.slots[s][2] != ip {
        // The previous frame at this stack top completed -- its
        // last ax already staged an error return if the exits
        // caught one.
        if c.slots[s][1] != u64::MAX {
            c.nr_done[c.slots[s][1] as usize] += 1;
        }
        if c.nr_seen[nr as usize] == 0 {
            print("[vmm_smoke] w18 new nr=");
            print_u64(nr);
            print(" ip=");
            print_hex(ip);
            print(" di=");
            print_hex(di);
            print(" si=");
            print_hex(si);
            print(" dx=");
            print_hex(dx);
            print(" r10=");
            print_hex(r10);
            print(" @exit=");
            print_u64(exits);
            print("\n");
        }
        c.nr_seen[nr as usize] += 1;
        c.slots[s][1] = nr;
        c.slots[s][2] = ip;
        c.slots[s][3] = di;
        c.slots[s][4] = si;
        c.slots[s][5] = dx;
        c.slots[s][7] = 0;
        c.slots[s][8] = 0;
    }
    c.slots[s][6] = ax;
    c.slots[s][7] += 1;
    // An ax in the errno band on a live frame is the kernel's
    // staged return -- the "what we returned" column the brief
    // asks for, counted once per frame -- EXCEPT the exact
    // -ENOSYS entry stamp 0xFFFF_FFFF_FFFF_FFDA: entry_SYSCALL_64
    // parks -38 in regs->ax until the post-dispatch store, so on a
    // live frame that value reads in-flight, not returned. The
    // residual bound this leaves is named honestly: a genuine
    // -ENOSYS completion stages the same ax, so it is unobservable
    // by the live-frame method -- only a (nr, ip) transition
    // closing the slot can carry it (nr_done), and a frame torn
    // down between samples loses the errno entirely.
    if ax >= 0xFFFF_FFFF_FFFF_F001
        && ax != 0xFFFF_FFFF_FFFF_FFDA
        && c.slots[s][8] & 1 == 0
    {
        c.slots[s][8] |= 1;
        c.nr_err[nr as usize] += 1;
        if c.first_ret[0] == u64::MAX {
            c.first_ret = [nr, ip, ax, exits];
        }
    }
}

/// W18 (syscall-census): the live-slot dump at a bound or at run
/// end -- every stack top still carrying its last sampled frame.
fn w18_slots_live(slots: &[[u64; 9]; 24], slot_n: usize) {
    for s in 0..slot_n.min(8) {
        let f = &slots[s];
        if f[1] == u64::MAX {
            continue;
        }
        print("[vmm_smoke] w18 live nr=");
        print_u64(f[1]);
        print(" ip=");
        print_hex(f[2]);
        print(" di=");
        print_hex(f[3]);
        print(" si=");
        print_hex(f[4]);
        print(" dx=");
        print_hex(f[5]);
        print(" ax=");
        print_hex(f[6]);
        print(" hits=");
        print_u64(f[7]);
        print("\n");
    }
    if slot_n > 8 {
        print("[vmm_smoke] w18 live: ");
        print_u64(slot_n as u64 - 8);
        print(" more slots truncated\n");
    }
}

/// W18 (syscall-census): the parked-frame walk at a census bound.
/// The exit sampler only sees tasks caught running inside a
/// syscall; a BLOCKED task's live syscall lives on its own kernel
/// stack top, so this walks the task list (the w15 Alpine anchors)
/// and prints every task whose stack-top pt_regs carries a user
/// frame -- pid1's parked (nr, rip, args) is the frontier the
/// brief asks for verbatim: which nr init waits inside, and what
/// the run has returned to it so far (ax == nr means no return
/// staged; a value in the errno band means a return is forming).
fn w18_frame_walk(gmap: &GpaMap, vcpu_cptr: u64) {
    const INIT_TASK: u64 = 0xffff_ffff_8240_a900;
    const TASKS: u64 = 1256;
    const PID: u64 = 1456;
    const STACK: u64 = 32;
    const ON_CPU: u64 = 52;
    const COMM: u64 = 2016;
    const THREAD_SIZE: u64 = 0x4000;
    const PT_REGS: u64 = 168;
    let cr3 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3).unwrap_or(0);
    let sentinel = INIT_TASK + TASKS;
    let Some(head) = w9_read_lin_u64(gmap, cr3, sentinel) else {
        print("[vmm_smoke] w18 walk: init_task.tasks unreadable\n");
        return;
    };
    let mut node = head;
    let mut tasks = 0u64;
    let mut user_frames = 0u64;
    for _ in 0..24u8 {
        if node == sentinel || node < 0xffff_8000_0000_0000 {
            break;
        }
        let task = node.wrapping_sub(TASKS);
        let Some(pid_w) = w9_read_lin_u64(gmap, cr3, task + PID) else {
            print("[vmm_smoke] w18 walk: task page unmapped va=");
            print_hex(task);
            print("\n");
            break;
        };
        tasks += 1;
        let pid = pid_w as u32;
        let stack = w9_read_lin_u64(gmap, cr3, task + STACK).unwrap_or(0);
        if stack != 0 {
            let regs = stack
                .wrapping_add(THREAD_SIZE)
                .wrapping_sub(PT_REGS);
            let cs = w9_read_lin_u64(gmap, cr3, regs + 136).unwrap_or(0);
            if cs & 0xffff == 0x33 {
                user_frames += 1;
                let on_cpu =
                    w9_read_lin_u64(gmap, cr3, task + ON_CPU).unwrap_or(0);
                let oax =
                    w9_read_lin_u64(gmap, cr3, regs + 120).unwrap_or(u64::MAX);
                let ip = w9_read_lin_u64(gmap, cr3, regs + 128).unwrap_or(0);
                let ax = w9_read_lin_u64(gmap, cr3, regs + 80).unwrap_or(0);
                let di = w9_read_lin_u64(gmap, cr3, regs + 112).unwrap_or(0);
                let si = w9_read_lin_u64(gmap, cr3, regs + 104).unwrap_or(0);
                let dx = w9_read_lin_u64(gmap, cr3, regs + 96).unwrap_or(0);
                let r10 = w9_read_lin_u64(gmap, cr3, regs + 56).unwrap_or(0);
                let usp = w9_read_lin_u64(gmap, cr3, regs + 152).unwrap_or(0);
                print("[vmm_smoke] w18 frame pid=");
                print_u64(u64::from(pid));
                print(" comm=");
                // comm is TASK_COMM_LEN (16) bytes -- the same
                // bounded hex-pair print w16_task_census uses.
                for half in 0..2u64 {
                    let w = w9_read_lin_u64(gmap, cr3, task + COMM + half * 8)
                        .unwrap_or(0);
                    print_hex(w);
                }
                print(" nr=");
                print_u64(oax);
                print(" ip=");
                print_hex(ip);
                print(" ax=");
                print_hex(ax);
                print(" di=");
                print_hex(di);
                print(" si=");
                print_hex(si);
                print(" dx=");
                print_hex(dx);
                print(" r10=");
                print_hex(r10);
                print(" usp=");
                print_hex(usp);
                print(" oncpu=");
                print_u64(on_cpu & 0xffff_ffff);
                print("\n");
            }
        }
        let Some(next) = w9_read_lin_u64(gmap, cr3, node) else {
            break;
        };
        node = next;
    }
    // trunc=0 iff the walk observed init_task's tasks sentinel
    // (the chain fully discharged); 1 marks any other end -- the
    // 24-iteration cap, a dead link, or a dead node -- where the
    // enumeration may be incomplete. tasks=24 no longer reads
    // both ways (corr w18-syscall-census).
    let trunc = u64::from(node != sentinel);
    print("[vmm_smoke] w18 walk done: tasks=");
    print_u64(tasks);
    print(" user_frames=");
    print_u64(user_frames);
    print(" trunc=");
    print_u64(trunc);
    print("\n");
}

/// W15 (exception-delivery): the one-shot delivery-inputs dump at
/// the first bitmap-armed exception exit past the userspace
/// crossing. The w15-init-runs lane parked here: init's first
/// user-stack demand fault double-faulted with the #DF frame
/// recording error_entry running on the USER stack -- the entry
/// stack resolved user-side. This dump names every input the
/// ring-3 -> ring-0 delivery consumed so the verdict reads off the
/// log rather than theory:
///
/// - live CS/SS/TR selector + access rights -- CS.ar bits 6:5 are
///   the CPL the CPU used; if the #PF delivery had transitioned
///   ring-3 -> ring-0 the exit would carry CPL0.
/// - GDTR/IDTR/CR3 -- the tables the gate + stack reads walk.
/// - the TSS image the switch consults (rsp0@+4, ist1..3@+36/+44/
///   +52) read under the live CR3 -- a zero or user-VA rsp0 says
///   the switch source is the authored/empty TSS, not the guest's.
/// - the exiting vector's gate and the #PF gate decoded
///   (offset/ist/type/dpl/selector) plus the target code segment's
///   own DPL off GDTR -- a same-privilege delivery happens iff the
///   target code descriptor reads DPL >= CPL.
/// - a 6-word window at the exiting RSP -- the stack the failed
///   delivery pushed to (its top page is the nested #PF's CR2).
///
/// Address reads use `w15_lin`: at the exit the live CR3 is the
/// user-shadow PGD (PTI on -- the dump's own CR3 is the user
/// table), so kernel VAs (rodata GDT/IDT) do not resolve under
/// it. The kernel PGD and its user-shadow copy occupy a 2-page
/// allocation (sibling at +/-0x1000), so the helper tries the live
/// table then both candidates and an unmapped print names which
/// reads could not resolve at all.
fn w15_lin(gmap: &GpaMap, cr3: u64, va: u64) -> Option<u64> {
    w9_read_lin_u64(gmap, cr3, va)
        .or_else(|| w9_read_lin_u64(gmap, cr3.wrapping_sub(0x1000), va))
        .or_else(|| w9_read_lin_u64(gmap, cr3.wrapping_add(0x1000), va))
}

// -- W15 watchdog twin ------------------------------------------------
// A guest wedged in a no-exit compute spin is invisible to every
// exit-armed census: the leg never leaves `vcpu_run`, so the carrier
// park at `pv_native_safe_halt` (hlt exit, resume, then minutes of zero
// exits at 100% CPU) left no named bound. The managed twin below arms a
// bounded receive on a never-signalled endpoint and issues one
// `vcpu_kick` per lapse -- the kick tears the in-flight run span open and
// surfaces as `VCPU_RUN_EXIT_KICK`, which the leg folds into the w9
// periodic sampler, so a spinning guest keeps producing RIP samples and
// the park census/bound can fire on kicks exactly like preemption-timer
// expiries.
const W15_WATCHDOG_TCB_SLOT: u64 = 236;
const W15_WATCHDOG_EP_SLOT: u64 = 237;
const W15_WATCHDOG_PERIOD_US: u64 = 64_000;

/// `SYS_RECV` with the R15 deadline armed (the libveridian wrapper
/// hardcodes r15=0 = block forever). Row-1 result verbatim --
/// `SYS_ERR_IPC_TIMEOUT` on lapse is the healthy cadence.
#[inline(always)]
fn w15_timed_recv(endpoint: u64, out: &mut RecvOutput, deadline: u64) -> u64 {
    let mut word0: u64;
    let mut _badge: u64;
    let mut _tid: u64;
    let mut _label: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_RECV => word0,
            inout("rdi") endpoint => _badge,
            inout("rsi") 0u64 => _tid,
            inout("rdx") 0u64 => _label,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") out as *mut RecvOutput as u64 => _,
            inout("r15") deadline => _,
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    out.words[0] = word0;
    word0
}

/// The watchdog twin's entry -- `thread_arg0` carries the vcpu cptr; the
/// deadline receive sits on the fixed in-domain endpoint slot. The loop
/// is silent: UART print is leg-owned, and a kick is the whole cadence.
///
/// W25 (exit-freeze): the watchdog twin is also the stall sentinel --
/// it is the only strand that keeps running while the run thread sits
/// inside a wedged `vcpu_run`. Each wake it re-reads the run loop's
/// published exit census: an unchanged census past
/// `W25_STALL_POLLS` of quiet means the carrier's exit stream died --
/// the gen-2 residual's signature (ZERO exits at ~100% host CPU). The
/// `w25 stall` line names the wedged exit count and poll depth; the
/// `w25 alive` heartbeat keeps landing while the watchdog still runs,
/// so a freeze where `alive` stops too is byte-exact evidence the
/// wedge holds the CPU IRQ-masked (the cli'd serial-print THRE class),
/// versus an in-flight `vcpu_run` arm/guest-site wedge where the
/// sentinel stays live. All counters are evidence-only and
/// spam-bounded (`W25_STALL_PRINTS_MAX` / `W25_ALIVE_STRIDE_US`).
/// W25 (exit-freeze): the watchdog's nap was `w15_timed_recv` -- a
/// deadline receive whose lapse requires the LAPIC one-shot re-arm.
/// `timer_tick`'s contended `try_lock` bail skips `schedule_next_timer`,
/// so one busy tick ends every later tick: `local_ticks` freezes, the
/// armed deadline can never lapse, and the twin sits in
/// BlockedOnReceive forever (w24 + w25 runs both show the FIREDs
/// stopping verbatim at line ~24.6k under the exit-storm churn). The
/// sentinel the freeze was named after died 30+ minutes before the
/// wedge it was meant to see.
///
/// The pace is therefore yield-driven on a FUSED clock: `sched_now_us`
/// while it advances, `_rdtsc` scaled by a rate calibrated against the
/// sched clock while it was alive. A dead sched clock no longer mutes
/// the twin -- it keeps yielding (yield needs no timer event), the
/// kick cadence survives, and the stall verdict still lands on wall
/// time. `W25_TSC_PER_US_FALLBACK` covers a watchdog spawned into an
/// already-frozen clock.
const W25_TSC_PER_US_FALLBACK: u64 = 2_000;
const W25_YIELD_NAP_CAP: u64 = 1 << 22;

#[inline(always)]
fn w25_rdtsc() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}

/// Fused wall clock for the watchdog: the published sched clock when it
/// advances, `_rdtsc` scaled by the rate measured while it was honest
/// when it is frozen. A dead sched clock then keeps the twin pacing on
/// real time instead of stranding it on a deadline that cannot lapse.
struct W25FusedClock {
    tsc0: u64,
    sched0: u64,
    tsc_per_us: u64,
    last_sched_us: u64,
    last_tsc: u64,
    now_us: u64,
}

impl W25FusedClock {
    fn new() -> Self {
        let sched0 = sched_now_us();
        Self {
            tsc0: w25_rdtsc(),
            sched0,
            tsc_per_us: W25_TSC_PER_US_FALLBACK,
            last_sched_us: sched0,
            last_tsc: 0,
            now_us: sched0,
        }
    }

    /// Advance the fused estimate: whichever of the two clocks moved
    /// further since the last sample carries the pace. A frozen sched
    /// clock contributes zero; a live one stays authoritative.
    fn advance(&mut self) -> u64 {
        let s = sched_now_us();
        let t = w25_rdtsc();
        let s_adv = s.saturating_sub(self.last_sched_us);
        let t_adv = t.saturating_sub(self.last_tsc) / self.tsc_per_us;
        self.now_us = self.now_us.saturating_add(s_adv.max(t_adv));
        // Calibrate while the sched clock is honestly advancing; under
        // a dead clock this is a no-op and the last honest rate keeps.
        if s_adv > 0 {
            let window = s.saturating_sub(self.sched0);
            if window >= W15_WATCHDOG_PERIOD_US {
                let rate = t.saturating_sub(self.tsc0) / window;
                if rate > 0 {
                    self.tsc_per_us = rate;
                }
            }
        }
        self.last_sched_us = s;
        self.last_tsc = t;
        self.now_us
    }
}

fn w15_watchdog_entry() -> ! {
    let vcpu = thread_arg0();
    let mut out = RecvOutput::new();
    let mut last_exits: u64 = 0;
    let mut last_advance_us: u64 = sched_now_us();
    let mut last_stall_us: u64 = 0;
    let mut stall_prints: u64 = 0;
    let mut last_alive_us: u64 = 0;
    let mut clock = W25FusedClock::new();
    loop {
        // Yield-pacing nap: bounded by the fused clock AND a hard yield
        // cap -- the fused pace cannot strand on a dead sched clock,
        // and the cap keeps a fused-clock fault from becoming the very
        // wedge this twin exists to name. `yield_now` needs no timer
        // event, so the twin stays schedulable after the LAPIC dies.
        let nap_end = clock.advance().saturating_add(W15_WATCHDOG_PERIOD_US);
        let mut yields: u64 = 0;
        loop {
            yield_now();
            yields += 1;
            if clock.advance() >= nap_end || yields >= W25_YIELD_NAP_CAP {
                break;
            }
        }
        // The IPC recv is kept only to consume an already-queued wake,
        // never as the pace: an armed deadline may still lapse while
        // the timer lives, but the yield loop above is what bounds the
        // wake interval.
        let _ = w15_timed_recv(W15_WATCHDOG_EP_SLOT, &mut out, 1);
        let _ = vcpu_kick(vcpu);
        let exits = W25_EXITS_SNAPSHOT.load(Ordering::Relaxed);
        let now = clock.advance();
        if exits != last_exits {
            last_exits = exits;
            last_advance_us = now;
        }
        let quiet_us = now.saturating_sub(last_advance_us);
        // `clock.now_us` is the watchdog's own wall clock, so a
        // starved twin still bounds the quiet window honestly --
        // the verdict is wall-time, not cadence.
        if quiet_us >= W25_STALL_QUIET_US
            && now.saturating_sub(last_stall_us) >= W25_STALL_REPRINT_US
            && stall_prints < W25_STALL_PRINTS_MAX
        {
            stall_prints += 1;
            last_stall_us = now;
            print("[vmm_smoke] w25 stall exits=");
            print_u64(exits);
            print(" quiet_us=");
            print_u64(quiet_us);
            print("\n");
        }
        if now.saturating_sub(last_alive_us) >= W25_ALIVE_STRIDE_US {
            last_alive_us = now;
            print("[vmm_smoke] w25 alive exits=");
            print_u64(exits);
            print("\n");
        }
    }
}

/// Spawn the watchdog twin. Same managed-thread recipe as bootcheck's
/// role twins: retype a TCB + endpoint (the grant band -- the domain's
/// bootstrap untyped is staged-out by the time the leg runs),
/// `tcb_create` with the vcpu cptr as arg0, configure inheriting this
/// vspace/cspace, start. Prints the first refused door on failure.
fn w15_watchdog_spawn(cur: &mut PoolCursor, vcpu_cptr: u64) -> bool {
    if !cur.object(W15_WATCHDOG_TCB_SLOT, CAP_TYPE_TCB, TCB_SIZE_BITS as u64) {
        print("[vmm_smoke] w15 watchdog tcb retype refused\n");
        return false;
    }
    if !cur.object(W15_WATCHDOG_EP_SLOT, CAP_TYPE_ENDPOINT, ENDPOINT_SIZE_BITS as u64) {
        print("[vmm_smoke] w15 watchdog ep retype refused\n");
        return false;
    }
    if tcb_create(W15_WATCHDOG_TCB_SLOT, vcpu_cptr) == u64::MAX {
        print("[vmm_smoke] w15 watchdog tcb_create refused\n");
        return false;
    }
    if tcb_configure(
        W15_WATCHDOG_TCB_SLOT,
        w15_watchdog_entry as *const () as u64,
        0,
        0,
        0,
    ) == u64::MAX
    {
        print("[vmm_smoke] w15 watchdog tcb_configure refused\n");
        return false;
    }
    if tcb_start(W15_WATCHDOG_TCB_SLOT) == u64::MAX {
        print("[vmm_smoke] w15 watchdog tcb_start refused\n");
        return false;
    }
    true
}

fn w15_exc_forensics(gmap: &GpaMap, vcpu_cptr: u64, vector: u64) {
    let sreg = |id: u64| vcpu_sreg_read(vcpu_cptr, id).unwrap_or(0);
    // A failed RIP read skips the whole dump -- rip=0 is never
    // synthesized into the forensic record.
    let Ok(rip) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) else {
        return;
    };
    let rsp = vcpu_reg_read(vcpu_cptr, VCPU_REG_RSP).unwrap_or(0);
    let rflags = vcpu_reg_read(vcpu_cptr, VCPU_REG_RFLAGS).unwrap_or(0);
    let cr3 = sreg(VCPU_SREG_CR3);
    let cs_sel = sreg(VCPU_SREG_CS_SEL);
    let cs_ar = sreg(VCPU_SREG_CS_AR);
    let ss_sel = sreg(VCPU_SREG_SS_SEL);
    let ss_ar = sreg(VCPU_SREG_SS_AR);
    print("[vmm_smoke] w15 excd vec=");
    print_hex(vector);
    print(" rip=");
    print_hex(rip);
    print(" rsp=");
    print_hex(rsp);
    print(" fl=");
    print_hex(rflags);
    print(" cs=");
    print_hex(cs_sel);
    print("/");
    print_hex(cs_ar);
    print(" ss=");
    print_hex(ss_sel);
    print("/");
    print_hex(ss_ar);
    print("\n");
    let tr_sel = sreg(VCPU_SREG_TR_SEL);
    let tr_base = sreg(VCPU_SREG_TR_BASE);
    let tr_limit = sreg(VCPU_SREG_TR_LIMIT);
    let tr_ar = sreg(VCPU_SREG_TR_AR);
    let gdtr_b = sreg(VCPU_SREG_GDTR_BASE);
    let idtr_b = sreg(VCPU_SREG_IDTR_BASE);
    let idtr_l = sreg(VCPU_SREG_IDTR_LIMIT);
    let cr0 = sreg(VCPU_SREG_CR0);
    let cr4 = sreg(VCPU_SREG_CR4);
    let efer = sreg(VCPU_SREG_EFER);
    print("[vmm_smoke] w15 excd tr=");
    print_hex(tr_sel);
    print("/");
    print_hex(tr_base);
    print("+");
    print_hex(tr_limit);
    print(" ar=");
    print_hex(tr_ar);
    print(" gdt=");
    print_hex(gdtr_b);
    print(" idt=");
    print_hex(idtr_b);
    print("+");
    print_hex(idtr_l);
    print(" cr0=");
    print_hex(cr0);
    print(" cr4=");
    print_hex(cr4);
    print(" efer=");
    print_hex(efer);
    print("\n");
    // The TSS the stack switch reads (64-bit layout: rsp0@4,
    // ist1@36, ist2@44, ist3@52) -- under the LIVE cr3, so the
    // cpu_entry_area copy PTI exposes is the one observed.
    for (tag, off) in [
        ("rsp0", 4u64),
        ("ist1", 36u64),
        ("ist2", 44u64),
        ("ist3", 52u64),
    ] {
        match w15_lin(gmap, cr3, tr_base.wrapping_add(off)) {
            Some(w) => {
                print("[vmm_smoke] w15 tss ");
                print(tag);
                print("=");
                print_hex(w);
                print("\n");
            }
            None => {
                print("[vmm_smoke] w15 tss ");
                print(tag);
                print("=unmapped\n");
            }
        }
    }
    // Gate decode for the exiting vector and the #PF gate: the
    // 16-byte entry carries offset/ist/type/dpl/target selector;
    // the selector's own descriptor off GDTR carries the code
    // segment DPL the privilege check consumes.
    for vec in [vector, 14u64] {
        let ga = idtr_b.wrapping_add(vec * 16);
        let lo = w15_lin(gmap, cr3, ga);
        let hi = w15_lin(gmap, cr3, ga.wrapping_add(8));
        match (lo, hi) {
            (Some(l), Some(h)) => {
                let off = (l & 0xffff) | (((l >> 48) & 0xffff) << 16) | ((h & 0xffff_ffff) << 32);
                let sel = (l >> 16) & 0xffff;
                let ist = (l >> 32) & 7;
                let ty = (l >> 40) & 0xf;
                let dpl = (l >> 45) & 3;
                let p = (l >> 47) & 1;
                print("[vmm_smoke] w15 gate");
                print_u64(vec);
                print(" off=");
                print_hex(off);
                print(" sel=");
                print_hex(sel);
                print(" ist=");
                print_u64(ist);
                print(" ty=");
                print_hex(ty);
                print(" dpl=");
                print_u64(dpl);
                print(" p=");
                print_u64(p);
                match w15_lin(gmap, cr3, gdtr_b.wrapping_add(sel & 0xfff8)) {
                    Some(d) => {
                        print(" tgty=");
                        print_hex((d >> 40) & 0xf);
                        print(" tgdpl=");
                        print_u64((d >> 45) & 3);
                    }
                    None => {
                        print(" tg=?");
                    }
                }
                print("\n");
            }
            _ => {
                print("[vmm_smoke] w15 gate");
                print_u64(vec);
                print(" unmapped\n");
            }
        }
    }
    // The privilege question is decided by the descriptors, not by
    // the selectors: decode the live CS/TR entries off GDTR so a
    // sel=0x33 whose backing descriptor is DPL-0 (or vice versa)
    // names itself, and decode TR's descriptor base/limit the same
    // way -- the stack-switch TSS is whatever TR resolves to.
    for (tag, sel) in [("cs", cs_sel), ("tr", tr_sel)] {
        match w15_lin(gmap, cr3, gdtr_b.wrapping_add(sel & 0xfff8)) {
            Some(d) => {
                print("[vmm_smoke] w15 gdt ");
                print(tag);
                print(" ty=");
                print_hex((d >> 40) & 0xf);
                print(" dpl=");
                print_u64((d >> 45) & 3);
                if tag == "tr" {
                    // 16-byte system descriptor: base is
                    // [63..24]@lowword's bits 16-39 joined to
                    // bits 32-63 of the second word.
                    let lo_b = ((d >> 16) & 0x00ff_ffff) | ((d >> 32) & 0xff00_0000);
                    match w15_lin(gmap, cr3, gdtr_b.wrapping_add(sel & 0xfff8).wrapping_add(8)) {
                        Some(dh) => {
                            print(" base=");
                            print_hex(lo_b | (dh & 0xffff_ffff) << 32);
                        }
                        None => {
                            print(" base=?");
                        }
                    }
                }
                print("\n");
            }
            None => {
                print("[vmm_smoke] w15 gdt ");
                print(tag);
                print(" unmapped\n");
            }
        }
    }
    // The stack the failed delivery pushed to: an 8-word window at
    // the exiting RSP -- the delivery's own pushed frame (ss/rsp/
    // rflags/cs/rip for a transitioned entry) sits just above it,
    // and the unmapped top page is the nested fault's CR2 class.
    for i in 0..8u64 {
        match w9_read_lin_u64(gmap, cr3, rsp.wrapping_add(i * 8)) {
            Some(w) => {
                print("[vmm_smoke] w15 fr+");
                print_hex(i * 8);
                print("=");
                print_hex(w);
                print("\n");
            }
            None => {
                print("[vmm_smoke] w15 fr+");
                print_hex(i * 8);
                print("=unmapped\n");
            }
        }
    }
    // And the faulting user-stack page's own translation -- the
    // demand-miss page the whole chain starts from.
    for va in [rsp.wrapping_sub(0x8), rsp.wrapping_sub(0x1000)] {
        match w9_walk(gmap, cr3, va) {
            Some(gpa) => {
                print("[vmm_smoke] w15 walk ");
                print_hex(va);
                print("->");
                print_hex(gpa);
                print("\n");
            }
            None => {
                print("[vmm_smoke] w15 walk ");
                print_hex(va);
                print("->unmapped\n");
            }
        }
    }
}

/// (the first honest evidence bytes) + the initrd `/init`.

/// The guest cmdline — serial console + `earlycon` (the first honest
/// evidence bytes: Alpine 6.6 carries no legacy earlyprintk driver,
/// so the earlyprintk leg never produces a byte) + the initrd `/init`
/// (explicit `rdinit=` -- the kernel's default is already `/init`,
/// so the flag names the exec target rather than changing it) +
/// `rodata=off` -- `mark_readonly`'s `rodata_enabled` branch leads
/// `rcu_barrier()` before `mark_rodata_ro()` (6.6 init/main.c), and
/// the barrier's completion never posts under this guest's
/// interrupt-less run (census: pit/ioapic/hpet edges all 0 across
/// the whole boot) -- the guest param disables kernel rodata
/// hardening entirely, prints its own
/// `Kernel memory protection disabled.` line as the landed-proof,
/// and lets kernel_init reach `run_init_process`. The barrier's
/// own stall is the sibling halt-wake/IRQ-delivery lane's parked
/// frontier, not a fabrication here.
// W16 (pf-delivery): `pfprobe` arms the overlay init's pf-probe
// gate (cmdline-token gated so a payload built without the binary
// or run on a different branch behaves unchanged). `loglevel=3`
// drops KERN_INFO console writes: every UART character costs a
// PIO exit pair in this VMM and the INFO stream is the dominant
// wall-clock of the boot -- KERN_EMERG/ALERT (WARN, oops, panic)
// still print, and the probe's markers ride /dev/console writes
// outside printk's loglevel entirely. `nohz=off` pins the periodic
// LAPIC tick re-arm loop: under NO_HZ the idle stop-tick path needs
// a broadcast clockevent this platform does not yet register (no
// HPET/PIT clockevent ever programmed -- lapic/pit2 census all-0),
// so CPU0 parked deadline-less and pid1's schedule_timeout wheel
// timer never expired inside serial8250_config_port's msleep.
// Re-aim (w20-shell-interact): `rngprobe` dropped from the
// cmdline -- the w19 probe's filtered dmesg replay (raw COM1,
// ~2k log lines per emitted line on this model) consumes the
// whole 300s carrier window before /init reaches the
// `exec /bin/sh` door, so this lane's frontier can never be
// sampled with the gate armed. The gate and probe stay staged
// in the payload for the lanes that own them (w19-rng-bind's
// canonical log carries the token run).
// Re-aim (w21-console-open): `conprobe` arms the overlay init's
// con-probe gate -- the guest-side census that dumps the kernel's
// console binding (/proc/consoles, /proc/tty/drivers, serinfo) and
// open() verdicts on the lane's dev nodes, emitted raw on COM1 so
// a dead console path cannot eat it. Runs before the exec so the
// fd table is still the kernel-opened one.
// Re-aim (w22-blk-persist): `reboot=t` pins the guest's reboot
// type to BOOT_TRIPLE -- this platform carries no ACPI FADT (the
// acpi_reboot arm returns early) and the orderly-reboot chain's
// kbd/cf9 door writes never reached the model before the guest's
// real-mode restart wander parked it (the BIOS reset vector it
// jumps to does not exist -- the wander rode CPUID exits forever).
// The triple arm is the proven w17r door: BOOT_TRIPLE's
// idt_invalidate+int3 terminates as a SHUTDOWN exit, which is the
// same `w17r reset req triple` request w19's log committed. The
// token appends at the tail so the pinned `...nohz=off` needles
// stay verbatim.
// Re-aim (w24-virtio-rng): `rngprobe` re-armed at the cmdline
// tail -- this lane proves the entropy DATA path end-to-end with
// the shipped /init gate + probe as-is (zero userspace bytes):
// rng-probe runs FIRST in /init, ahead of pf-probe's abort and
// con-probe's census, so its bind/hwrng/dd evidence lands even on
// a bounded window. The token lands after `reboot=t` so the
// pinned `nohz=off` tail and the merge-22 adjacency-absent
// needle both stay verbatim.
// Re-aim (w24-guest-tick): `tickprobe` appended at the tail --
// /init's new gate runs the lane's guest-side jiffies/sleep
// probe (times() jiffies pair, clock_nanosleep, a poll timeout)
// after the probe gates and before the shell exec. The pinned
// needles stay verbatim; the token order puts the w24 evidence
// before the reboot driver's terminal doors.
const CMDLINE: &[u8] = b"console=ttyS0,115200 earlycon=uart,io,0x3f8,115200 nokaslr rdinit=/init rodata=off pfprobe conprobe loglevel=3 nohz=off reboot=t rngprobe tickprobe\0";

/// Per-pool draw cursor over the grant band — the child retypes its
/// guest-RAM zeros and authored frames from the low pools first (init
/// staged tail-first, so the low indexes carry the room).
struct PoolCursor {
    next: u64,
    grant_base: u64,
    grant_count: u64,
}

impl PoolCursor {
    /// Retype one object into `dest_slot`, walking the band on pool
    /// exhaustion. `false` = the band is spent.
    fn object(&mut self, dest_slot: u64, obj_type: u64, size_bits: u64) -> bool {
        while self.next < self.grant_count {
            if retype(self.grant_base + self.next, dest_slot, obj_type, size_bits, 1) == 0 {
                return true;
            }
            self.next += 1;
        }
        false
    }

    /// Retype one 4 KiB frame into `dest_slot`.
    fn frame(&mut self, dest_slot: u64) -> bool {
        self.object(dest_slot, CAP_TYPE_FRAME, 12)
    }
}

/// Retype a fresh zeroed frame into `dest_slot` mapped at STAGE_VADDR,
/// let `fill` author the page, unmap, and hand the cap to the caller
/// (still parked at `dest_slot`). `fill` returning `false` fails the
/// frame; untouched tail bytes read zero.
fn authored_frame(
    cur: &mut PoolCursor,
    dest_slot: u64,
    fill: impl Fn(&mut [u8; 4096]) -> bool,
) -> bool {
    if !cur.frame(dest_slot) {
        return false;
    }
    if vspace_map_frame(dest_slot, STAGE_VADDR, FRAME_MAP_WRITE) != 0 {
        let _ = cnode_revoke(dest_slot);
        return false;
    }
    let page = unsafe { &mut *(STAGE_VADDR as *mut [u8; 4096]) };
    page.fill(0);
    let ok = fill(page);
    frame_unmap(dest_slot).is_ok() && ok
}

/// W17 (clean-reboot): append RESERVED e820 entries covering the
/// staged payload spans (kernel image + initrd) so the guest's own
/// allocator can never clobber the bytes a second boot re-reads --
/// the same carve loaders publish for their payload. Appended here,
/// on top of `zeropage::build`'s stock two-entry table, because the
/// build helper's shape is pin-frozen; e820 sanitize resolves the
/// overlaps by address, so table order needs no re-sort.
fn w17r_reserve_payload(
    page: &mut [u8; 4096],
    kernel_end_gpa: u64,
    initrd_gpa: u64,
    initrd_end_gpa: u64,
) {
    let mut put = |idx: usize, addr: u64, size: u64| {
        let off = zeropage::E820_TABLE_OFF + idx * zeropage::E820_ENTRY_LEN;
        page[off..off + 8].copy_from_slice(&addr.to_le_bytes());
        page[off + 8..off + 16].copy_from_slice(&size.to_le_bytes());
        page[off + 16..off + 20]
            .copy_from_slice(&zeropage::E820_TYPE_RESERVED.to_le_bytes());
    };
    put(2, KERNEL_GPA as u64, kernel_end_gpa - KERNEL_GPA as u64);
    put(3, initrd_gpa, initrd_end_gpa - initrd_gpa);
    page[zeropage::E820_ENTRIES_OFF..zeropage::E820_ENTRIES_OFF + 4]
        .copy_from_slice(&4u32.to_le_bytes());
}

/// W17 (clean-reboot): re-map an authored frame's slot at
/// STAGE_VADDR, rebuild its page, and unmap -- the reset commit's
/// restage path for when the flat host window is absent. When the
/// window is live the commit writes through `W11_GVA_BASE + gpa`
/// instead: `frame_unmap` tears every mapping of the cap, so the
/// slot-remap path must never run over a window-mapped frame.
fn w17_restage_frame(dest_slot: u64, fill: impl Fn(&mut [u8; 4096]) -> bool) -> bool {
    if vspace_map_frame(dest_slot, STAGE_VADDR, FRAME_MAP_WRITE) != 0 {
        return false;
    }
    let page = unsafe { &mut *(STAGE_VADDR as *mut [u8; 4096]) };
    page.fill(0);
    let ok = fill(page);
    frame_unmap(dest_slot).is_ok() && ok
}

/// W17 (clean-reboot): author the vCPU's flat-32 protected-mode
/// boot entry -- the same register contract section 6 writes at
/// first boot, factored so a reset commit re-runs it verbatim. The
/// model's reset vector IS its loader entry (no real-mode firmware
/// exists in this leg).
fn author_vcpu_entry(vcpu_cptr: u64) -> bool {
    let seg32 = [
        (VCPU_SREG_CS_SEL, con::CODE_AR_32, 0x10u64),
        (VCPU_SREG_DS_SEL, con::DATA_AR_32, 0x18),
        (VCPU_SREG_ES_SEL, con::DATA_AR_32, 0x18),
        (VCPU_SREG_SS_SEL, con::DATA_AR_32, 0x18),
        (VCPU_SREG_FS_SEL, con::DATA_AR_32, 0x18),
        (VCPU_SREG_GS_SEL, con::DATA_AR_32, 0x18),
    ];
    for &(sel_id, ar, sel) in seg32.iter() {
        let (base_id, lim_id, ar_id) = match sel_id {
            VCPU_SREG_CS_SEL => (VCPU_SREG_CS_BASE, VCPU_SREG_CS_LIMIT, VCPU_SREG_CS_AR),
            VCPU_SREG_DS_SEL => (VCPU_SREG_DS_BASE, VCPU_SREG_DS_LIMIT, VCPU_SREG_DS_AR),
            VCPU_SREG_ES_SEL => (VCPU_SREG_ES_BASE, VCPU_SREG_ES_LIMIT, VCPU_SREG_ES_AR),
            VCPU_SREG_SS_SEL => (VCPU_SREG_SS_BASE, VCPU_SREG_SS_LIMIT, VCPU_SREG_SS_AR),
            VCPU_SREG_FS_SEL => (VCPU_SREG_FS_BASE, VCPU_SREG_FS_LIMIT, VCPU_SREG_FS_AR),
            _ => (VCPU_SREG_GS_BASE, VCPU_SREG_GS_LIMIT, VCPU_SREG_GS_AR),
        };
        let ok = vcpu_sreg_write(vcpu_cptr, sel_id, u64::from(sel)).is_ok()
            && vcpu_sreg_write(vcpu_cptr, base_id, 0).is_ok()
            && vcpu_sreg_write(vcpu_cptr, lim_id, 0xFFFF_FFFF).is_ok()
            && vcpu_sreg_write(vcpu_cptr, ar_id, ar).is_ok();
        if !ok {
            print("[vmm_smoke] w4 sreg author failed (segments)\n");
            return false;
        }
    }
    // TR/LDTR/GDTR/IDTR/CRs/EFER.
    let fixed = [
        (VCPU_SREG_LDTR_SEL, 0u64),
        (VCPU_SREG_LDTR_BASE, 0),
        (VCPU_SREG_LDTR_LIMIT, 0),
        (VCPU_SREG_LDTR_AR, con::SEG_UNUSABLE_AR),
        (VCPU_SREG_TR_SEL, u64::from(con::TSS_SEL)),
        (VCPU_SREG_TR_BASE, con::TSS_GPA),
        (VCPU_SREG_TR_LIMIT, con::TSS_LIMIT),
        (VCPU_SREG_TR_AR, con::TR_AR_ENTRY),
        (VCPU_SREG_GDTR_BASE, GDT_GPA as u64),
        (VCPU_SREG_GDTR_LIMIT, u64::from(gdt::BOOT_GDT_LIMIT)),
        (VCPU_SREG_IDTR_BASE, 0),
        (VCPU_SREG_IDTR_LIMIT, 0),
        (VCPU_SREG_CR0, 1), // PE — the door's clamps add NE.
        (VCPU_SREG_CR3, 0),
        (VCPU_SREG_CR4, 0),
        (VCPU_SREG_EFER, 0),
    ];
    for &(id, val) in fixed.iter() {
        if vcpu_sreg_write(vcpu_cptr, id, val).is_err() {
            print("[vmm_smoke] w4 sreg author failed id=");
            print_u64(id);
            print("\n");
            return false;
        }
    }
    for &(id, val) in [
        (VCPU_REG_RIP, KERNEL_GPA as u64),
        (VCPU_REG_RSI, ZPAGE_GPA as u64),
        (VCPU_REG_RFLAGS, 2u64),
        // The boot protocol provides no stack; the decompressor's
        // 32-bit code makes calls, so seed one in the cmdline page's
        // tail — the decompressed kernel authors its own later.
        (VCPU_REG_RSP, 0x8FE0u64),
        (VCPU_REG_RAX, 0),
        (VCPU_REG_RBX, 0),
        (VCPU_REG_RCX, 0),
        (VCPU_REG_RDX, 0),
        (VCPU_REG_RDI, 0),
        (VCPU_REG_RBP, 0),
        (VCPU_REG_R8, 0),
        (VCPU_REG_R9, 0),
        (VCPU_REG_R10, 0),
        (VCPU_REG_R11, 0),
        (VCPU_REG_R12, 0),
        (VCPU_REG_R13, 0),
        (VCPU_REG_R14, 0),
        (VCPU_REG_R15, 0),
    ]
    .iter()
    {
        if vcpu_reg_write(vcpu_cptr, id, val).is_err() {
            print("[vmm_smoke] w4 reg author failed id=");
            print_u64(id);
            print("\n");
            return false;
        }
    }
    true
}

/// Commit `pages` window slots starting at `slot_base` of `window`
/// into `gmem` at `gpa` — the contiguous-phys-prefix loop the door
/// contract names.
fn commit_window(
    gmem: u64,
    window: u64,
    gpa: u64,
    perms: u64,
    pages: u64,
    slot_base: u64,
) -> bool {
    let mut done = 0u64;
    let mut intervals = 0u64;
    while done < pages {
        match gmem_map_range(
            gmem,
            window,
            gpa + done * 4096,
            perms,
            pages - done,
            slot_base + done,
        ) {
            Ok(k) if k > 0 => {
                done += k;
                intervals += 1;
            }
            Ok(_) | Err(_) => {
                print("[vmm_smoke] w4 map_range stalled/failed at page ");
                print_u64(done);
                print("\n");
                return false;
            }
        }
    }
    print("[vmm_smoke] w4 map_range gpa=");
    print_hex(gpa);
    print(" pages=");
    print_u64(pages);
    print(" intervals=");
    print_u64(intervals);
    print("\n");
    true
}

// ── W11 (virtio-blk): leg-side backend + dispatch glue ──────────────

/// The generated scratch disk — grant-band frames mapped contiguously
/// at `W11_DISK_VA`. `capacity`/`read`/`write` are plain slice access;
/// `Err(())` is unreachable (bounds are validated by the model) but
/// kept for the trait's real-backend contract. W22 (blk-persist): the
/// same frames may instead carry a staged host image -- `sectors`
/// and `serial` then name the image, not the scratch.
struct W11Disk {
    va: u64,
    sectors: u64,
    /// GET_ID payload -- names what the bytes actually live on.
    serial: &'static [u8],
}

impl W11Disk {
    /// Sector `s`'s byte cursor inside the disk window.
    fn off(&self, sector: u64) -> usize {
        self.va as usize + (sector * 512) as usize
    }
}

impl BlkBackend for W11Disk {
    fn capacity(&self) -> u64 {
        self.sectors
    }

    fn read(&mut self, sector: u64, dst: &mut [u8]) -> Result<(), ()> {
        if sector * 512 + dst.len() as u64 > self.sectors * 512 {
            return Err(());
        }
        unsafe {
            core::ptr::copy_nonoverlapping(
                self.off(sector) as *const u8,
                dst.as_mut_ptr(),
                dst.len(),
            );
        }
        Ok(())
    }

    fn write(&mut self, sector: u64, src: &[u8]) -> Result<(), ()> {
        if sector * 512 + src.len() as u64 > self.sectors * 512 {
            return Err(());
        }
        unsafe {
            core::ptr::copy_nonoverlapping(
                src.as_ptr(),
                self.off(sector) as *mut u8,
                src.len(),
            );
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), ()> {
        Ok(())
    }

    fn serial(&self) -> &[u8] {
        self.serial
    }
}

/// W22 (blk-persist): locate a member inside a staged newc (070701)
/// cpio archive -- the host-authored disk image rides the initramfs
/// as `/disk.img` (ADR W11_VIRTIO_BLK decision 3's "a future lane
/// stages a real image" door, taken through the member's staged bytes
/// -- the flat window aliases the initrd frames so no copy machinery
/// is needed to read it). Returns `(data_off, data_len)` in archive
/// coordinates, or `None` on absent/truncated members -- the archive
/// bytes are evidence, never trusted blindly.
fn w22_newc_find(archive: &[u8], name: &[u8]) -> Option<(usize, usize)> {
    // One 8-hex-digit field at field index i (fields follow the
    // 6-byte magic).
    fn field(a: &[u8], base: usize, i: usize) -> Option<u64> {
        let mut v = 0u64;
        for j in 0..8 {
            let c = *a.get(base + 6 + i * 8 + j)?;
            let d = match c {
                b'0'..=b'9' => u64::from(c - b'0'),
                b'a'..=b'f' => u64::from(c - b'a' + 10),
                b'A'..=b'F' => u64::from(c - b'A' + 10),
                _ => return None,
            };
            v = (v << 4) | d;
        }
        Some(v)
    }
    let mut off = 0usize;
    while archive.get(off..off + 6) == Some(b"070701") {
        let namesz = field(archive, off, 11)? as usize;
        let filesz = field(archive, off, 6)? as usize;
        let name_off = off + 110;
        let name_end = name_off.checked_add(namesz)?;
        let ent_name = archive.get(name_off..name_end)?;
        let ent_name = ent_name.strip_suffix(&[0]).unwrap_or(ent_name);
        let data_off = (name_end + 3) & !3;
        if ent_name == b"TRAILER!!!" {
            return None;
        }
        if ent_name == name {
            archive.get(data_off..data_off.checked_add(filesz)?)?;
            return Some((data_off, filesz));
        }
        off = (data_off.checked_add(filesz)? + 3) & !3;
    }
    None
}

// The w25 write window: eight sectors the guest persona pwrite()s
// the `W25WRIT` fill into, disjoint from w22's read window at
// 16..24 so the img-delta dumps attribute cleanly to this lane.
const W25_WIN_LO: u64 = 64;
const W25_WIN_HI: u64 = 72;

// Re-derive one byte of the lane's fill for sector `sec` byte
// index `j`: the guest persona's generator is identical
// (`i` = absolute image offset; 7-byte tag head, then
// `0x40 + (i & 0x3f)`).
fn w25_pattern_byte(sec: u64, j: u64) -> u8 {
    let i = (sec - W25_WIN_LO) * blk::SECTOR_BYTES + j;
    if i < 7 {
        b"W25WRIT"[i as usize]
    } else {
        0x40 + (i & 0x3f) as u8
    }
}

// The w25-mount-fs reserved region: the lane's authored
// disk.img carries a real MBR partition (type 0x83) at LBA
// 128..2047 holding an ext2-layout filesystem the guest mounts
// via `mount -t ext4`; sectors 2..127 keep every sibling
// scratch window clear (w22's read window at 16..24, w25's
// write window at 64..72). The REQ_IN `fsec` counter and the
// `part`/`sbm` backing checks key off this base.
const W25MF_FS_LBA: u64 = 128;

// W25 (mount-fs): parse `<key><digits>` out of a guest mark
// line -- the mount persona's stage marks carry measured
// values (`rc=`, `fd=`, `n=`, `size=`, ...) and the census
// ledger stores the wire's verbatim numbers, never a
// compile-time literal. `None` when the key is absent or
// carries no digits; a stage that never ran leaves its census
// field at the u64::MAX sentinel.
fn w25mf_u64(line: &str, key: &str) -> Option<u64> {
    let at = line.find(key)? + key.len();
    let mut v = 0u64;
    let mut any = false;
    for ch in line[at..].chars() {
        if ch.is_ascii_digit() {
            v = v
                .saturating_mul(10)
                .saturating_add(u64::from(ch as u8 - b'0'));
            any = true;
        } else {
            break;
        }
    }
    if any {
        Some(v)
    } else {
        None
    }
}

/// Store the parsed value into `out` when the wire line carries
/// `<key><digits>`; absent keys leave `out` untouched (the
/// sentinel survives, so a never-emitted stage stays visible).
fn w25mf_take(line: &str, key: &str, out: &mut u64) {
    if let Some(v) = w25mf_u64(line, key) {
        *out = v;
    }
}

/// W25 (mount-fs): the mount persona's stage-mark ledger (the
/// `W14BlkCensus` convention -- one ledger struct the two UART
/// scan sites fold lines into). Every stage field is the mark's
/// own number parsed off the wire: `pw` the /dev/vda1
/// partition-scan poll tries, `p1s`/`p1z` the kernel's sysfs
/// partition record (start sector + length), `mnt` the mount
/// rc, `mtab` the /proc/mounts verdict, `opn`+`fd` the
/// real-file open, `rd`+`rdn` the byte count, `stt`+`stz` the
/// fstat size, `den`+`dnn`+`dh`+`dw` the getdents64
/// enumeration (records, hello.txt-seen, w25dir-seen),
/// `r2`+`r2n` the nested-file read, `cmp` the byte-exact
/// verdict, `umn` the umount rc, `post` the ENOENT re-open rc,
/// `fin` the persona's own fold; `marks` counts every `w25mf`
/// line the wire carried. A stage that never ran keeps the
/// u64::MAX sentinel -- the census can never pass with a leg
/// stubbed.
struct W25MntMarks {
    pw: u64,
    p1s: u64,
    p1z: u64,
    mnt: u64,
    mtab: u64,
    opn: u64,
    fd: u64,
    rd: u64,
    rdn: u64,
    stt: u64,
    stz: u64,
    den: u64,
    dnn: u64,
    dh: u64,
    dw: u64,
    r2: u64,
    r2n: u64,
    cmp: u64,
    umn: u64,
    post: u64,
    fin: u64,
    marks: u64,
}

impl W25MntMarks {
    fn new() -> Self {
        W25MntMarks {
            pw: u64::MAX,
            p1s: u64::MAX,
            p1z: u64::MAX,
            mnt: u64::MAX,
            mtab: u64::MAX,
            opn: u64::MAX,
            fd: u64::MAX,
            rd: u64::MAX,
            rdn: u64::MAX,
            stt: u64::MAX,
            stz: u64::MAX,
            den: u64::MAX,
            dnn: u64::MAX,
            dh: u64::MAX,
            dw: u64::MAX,
            r2: u64::MAX,
            r2n: u64::MAX,
            cmp: u64::MAX,
            umn: u64::MAX,
            post: u64::MAX,
            fin: u64::MAX,
            marks: 0,
        }
    }

    /// Fold one guest wire line into the ledger. The persona's
    /// stage marks are `veridian-ldd guest: w25mf <stage>
    /// <key>=<val> ...`; each arm matches its stage token
    /// (whole-token, so `mnt`/`mtab`, `rd`/`r2`, `den`/`done`
    /// stay distinct) and stores the mark's own fields.
    fn line(&mut self, ln: &str) {
        if !ln.contains("w25mf ") {
            return;
        }
        self.marks += 1;
        if ln.contains("w25mf pwait ") {
            w25mf_take(ln, "tries=", &mut self.pw);
        }
        if ln.contains("w25mf p1 ") {
            w25mf_take(ln, "start=", &mut self.p1s);
            w25mf_take(ln, "size=", &mut self.p1z);
        }
        if ln.contains("w25mf mnt ") {
            w25mf_take(ln, "rc=", &mut self.mnt);
        }
        if ln.contains("w25mf mtab ") {
            w25mf_take(ln, "hit=", &mut self.mtab);
        }
        if ln.contains("w25mf opn ") {
            w25mf_take(ln, "rc=", &mut self.opn);
            w25mf_take(ln, "fd=", &mut self.fd);
        }
        if ln.contains("w25mf rd ") {
            w25mf_take(ln, "rc=", &mut self.rd);
            w25mf_take(ln, "n=", &mut self.rdn);
        }
        if ln.contains("w25mf stt ") {
            w25mf_take(ln, "rc=", &mut self.stt);
            w25mf_take(ln, "size=", &mut self.stz);
        }
        if ln.contains("w25mf den ") {
            w25mf_take(ln, "rc=", &mut self.den);
            w25mf_take(ln, "n=", &mut self.dnn);
            w25mf_take(ln, "h=", &mut self.dh);
            w25mf_take(ln, "w=", &mut self.dw);
        }
        if ln.contains("w25mf r2 ") {
            w25mf_take(ln, "rc=", &mut self.r2);
            w25mf_take(ln, "n=", &mut self.r2n);
        }
        if ln.contains("w25mf cmp ") {
            w25mf_take(ln, "ok=", &mut self.cmp);
        }
        if ln.contains("w25mf umn ") {
            w25mf_take(ln, "rc=", &mut self.umn);
        }
        if ln.contains("w25mf post ") {
            w25mf_take(ln, "rc=", &mut self.post);
        }
        if ln.contains("w25mf done ") {
            w25mf_take(ln, "ok=", &mut self.fin);
        }
    }
}

// True when sector `sec` of the live W11 backing equals the
// fill byte-for-byte -- the `pat=` census member.
fn w25_pattern_sector(sec: u64) -> bool {
    for j in 0..blk::SECTOR_BYTES {
        let v = unsafe { *((W11_DISK_VA + sec * blk::SECTOR_BYTES + j) as *const u8) };
        if v != w25_pattern_byte(sec, j) {
            return false;
        }
    }
    true
}

// W25 (fileio-persist): the marker bytes the gen-0 shell commits
// to `/mnt/data/f` through the mounted ext2 -- the same literal
// the staged feed's `echo` writes, so the closing census's
// backing scan (`bksec=`/`bkref=`) pins one constant both sides
// quote.
const W25FP_NEEDLE: &[u8] = b"W25FP-FILE-MARKER-2e9d4c8f0157ab";

// First byte offset of the needle inside `base..base+len` -- the
// backing-scan convention is byte-wise, not per-sector, because
// the 33-byte file payload can straddle the 512 B sector grid
// inside an ext2 data block.
fn w25fp_find(base: u64, len: u64) -> Option<u64> {
    let n = W25FP_NEEDLE.len() as u64;
    if len < n {
        return None;
    }
    for i in 0..=len - n {
        let mut eq = true;
        for (j, &w) in W25FP_NEEDLE.iter().enumerate() {
            if unsafe { *((base + i + j as u64) as *const u8) } != w {
                eq = false;
                break;
            }
        }
        if eq {
            return Some(i);
        }
    }
    None
}

// W25 (file-mmap): the pattern tags the gen-0 helper writes
// through the mounted ext2's MAP_SHARED mapping -- the shared tag
// is the persisted byte string the gen-1 compare re-reads and the
// census's `bksec`/`bkref` scans quote; the private tag rides the
// COW leg and must NEVER appear in the fs backing (`bkp` counts
// live-backing hits -- any nonzero names a priv-page writeback).
const W25FM_NEEDLE: &[u8] = b"W25FM-SHARED-a51";
const W25FM_PNEEDLE: &[u8] = b"W25FM-PRIVAT-b62";

// First byte offset of `needle` inside `base..base+len` -- the
// same byte-wise convention as w25fp_find (the tag can straddle
// the 512 B sector grid inside an ext2 data block), generic over
// the needle so the shared/priv scans share the walk.
fn w25fm_find(needle: &[u8], base: u64, len: u64) -> Option<u64> {
    let n = needle.len() as u64;
    if len < n {
        return None;
    }
    for i in 0..=len - n {
        let mut eq = true;
        for (j, &w) in needle.iter().enumerate() {
            if unsafe { *((base + i + j as u64) as *const u8) } != w {
                eq = false;
                break;
            }
        }
        if eq {
            return Some(i);
        }
    }
    None
}

/// W11/W13 (pci-hostbridge): the PCI config mechanism-1 decode —
/// `cf8` is the `0xCF8` latch model, `port` the data-window port the
/// access actually starts at (`0xCFC..=0xCFF`; the arm clamps a
/// straddling access's CFC base before calling). Returns `(slot,
/// effective_cfg_offset)` — `usize::MAX` for every non-function
/// outcome (absent function or a disabled latch — dead-bus traffic
/// passes through to the caller's default, and the caller counts the
/// census class). Slot 0 is the w11 blk device at 00:02.0, slot 1 the
/// w12 net device at 00:03.0, slot 2 the w13 host bridge at 00:00.0,
/// slot 3 the w13 rng device at 00:04.0 -- the decode names ALL our
/// functions so the cfg helpers below serve any of them.
fn w11_cfg_decode(cf8: &pcihost::PciCf8, port: u16) -> (usize, u16) {
    match cf8.route(port - PCI_CONFIG_DATA_PORT) {
        pcihost::PciRoute::Function(pcihost::PciFunc::VirtioBlk, off) => (0, off),
        pcihost::PciRoute::Function(pcihost::PciFunc::VirtioNet, off) => (1, off),
        pcihost::PciRoute::Function(pcihost::PciFunc::HostBridge, off) => (2, off),
        pcihost::PciRoute::Function(pcihost::PciFunc::VirtioRng, off) => (3, off),
        #[cfg(feature = "w22-virtio-console")]
        pcihost::PciRoute::Function(pcihost::PciFunc::VirtioConsole, off) => (4, off),
        _ => (usize::MAX, 0),
    }
}

/// W12 (virtio-net): one device-agnostic view over the virtio-pci
/// models -- the cfg/BAR machinery serves any of them through this
/// lens (the same shape the `Mmio` enum gives the w11 MMIO service).
enum W12PciDev<'a, 'b> {
    /// The w11 blk device at slot 0.
    Blk(&'a mut blk::VirtioBlk<'b>),
    /// The w12 net device at slot 1.
    Net(&'a mut net::VirtioNet<'b>),
    /// The w13 rng device at slot 3.
    Rng(&'a mut rng::VirtioRng<'b>),
    /// The w22 console device at slot 4 (feature-gated).
    #[cfg(feature = "w22-virtio-console")]
    Con(&'a mut console::VirtioConsole<'b>),
}

impl W12PciDev<'_, '_> {
    /// PCI config-space read — forwarded verbatim to the model.
    fn cfg_read(&self, off: u16, size: u8) -> Result<u32, VirtioPciError> {
        match self {
            Self::Blk(d) => d.cfg_read(off, size),
            Self::Net(d) => d.cfg_read(off, size),
            Self::Rng(d) => d.cfg_read(off, size),
            #[cfg(feature = "w22-virtio-console")]
            Self::Con(d) => d.cfg_read(off, size),
        }
    }

    /// PCI config-space write — forwarded verbatim to the model.
    fn cfg_write(&mut self, off: u16, size: u8, val: u32) -> Result<bool, VirtioPciError> {
        match self {
            Self::Blk(d) => d.cfg_write(off, size, val),
            Self::Net(d) => d.cfg_write(off, size, val),
            Self::Rng(d) => d.cfg_write(off, size, val),
            #[cfg(feature = "w22-virtio-console")]
            Self::Con(d) => d.cfg_write(off, size, val),
        }
    }
}

/// W11: which bytes of a cfg access land inside the BAR3 low dword
/// (`CFG_BAR3_LO..CFG_BAR3_LO+4`). Returns the byte range inside the
/// value image `[0, size)` that maps into the BAR3 field.
fn w11_bar3_span(off: u16, size: u8) -> (usize, usize) {
    let lo = off.max(CFG_BAR3_LO) as usize;
    let hi = (off as usize + size as usize).min(CFG_BAR3_LO as usize + 4);
    if lo >= hi {
        (0, 0)
    } else {
        (lo - off as usize, hi - off as usize)
    }
}

/// W12: PCI cfg write to one of our slots — the device-generic body
/// behind [`w11_cfg_write`]. Everything except the BAR3 low dword
/// forwards verbatim. BAR3 is the transport-internal pinned page
/// (`pin` — `ram_size` for blk, `ram_size + W12_BAR3_PIN_OFF` for
/// net): the guest's own value is accumulated in `shadow` (returned
/// verbatim on read-back), while the transport is fed the pinned
/// base — probe writes (the all-ones-in-address-bits full-dword
/// write) pass through so the transport's mask answer stays honest.
/// `tag` is the lane's log prefix (`"w11"`/`"w12"`).
fn w12_cfg_write(
    dev: &mut W12PciDev,
    tag: &str,
    pin_gpa: u64,
    gmem: u64,
    cur: &mut PoolCursor,
    slot: &mut u64,
    off: u16,
    size: u8,
    val: u32,
    shadow: &mut u32,
    written: &mut bool,
    probe: &mut bool,
    bar3_gpa: &mut u64,
    pin_slot: &mut u64,
    log: &mut u64,
    win_len: &mut u64,
    gmap: &mut GpaMap,
) {
    let (s, e) = w11_bar3_span(off, size);
    let mut v = val;
    if s != e {
        let full = off == CFG_BAR3_LO && size == 4;
        let addr_bits = val & !0xFFFu32; // BAR3 is one page → 4K mask
        if full && addr_bits == 0xFFFF_F000 {
            // Probe pass-through: the transport must answer the size
            // mask on the next read — the shadow stays out of it.
            *probe = true;
            *written = false;
            if dev.cfg_write(off, size, v).is_err() && *log < 8 {
                *log += 1;
                print("[vmm_smoke] ");
                print(tag);
                print(" cfg_write bar3 probe err\n");
            }
            return;
        }
        *probe = false;
        let mut sh = shadow.to_le_bytes();
        let mut eff = val.to_le_bytes();
        let pin = (pin_gpa as u32).to_le_bytes();
        for i in s..e {
            // `s..e` indexes the value image; cfg byte `off + i` maps to
            // BAR3-dword byte `off + i - CFG_BAR3_LO`.
            let lane = off as usize + i - CFG_BAR3_LO as usize;
            sh[lane] = val.to_le_bytes()[i];
            eff[i] = pin[lane];
        }
        *shadow = u32::from_le_bytes(sh);
        *written = true;
        v = u32::from_le_bytes(eff);
        // Commit the internal page at the guest-visible base so the
        // guest's table writes land (eager, not NPF-driven — the
        // table is written before the doorbell rings).
        let guest_gpa = u64::from(*shadow) & !0xFFF;
        if *bar3_gpa != guest_gpa {
            // A moved base leaves a stale gmem route that hijacks the
            // new owner's writes into this pin frame (a later device's
            // commit at this GPA would write its table into a
            // sibling's page). Drop it before arming the new one.
            if *bar3_gpa != 0 {
                let _ = gmem_unmap(gmem, *bar3_gpa);
            }
            // W21 (cf9-reset): the pin frame and its flat-window VA
            // are model-side state that persist across a platform
            // reset like the transport itself -- a later generation's
            // commit only re-arms the guest-gpa bridge onto the
            // recorded pin slot (re-mapping the VA fails on the
            // existing binding, which is what broke every gen-2
            // commit).
            let armed = *pin_slot != 0;
            if (armed
                && gmem_map(
                    gmem,
                    *pin_slot,
                    guest_gpa,
                    GMAP_PERM_READ | GMAP_PERM_WRITE,
                )
                .is_ok())
                || (!armed
                    && cur.frame(*slot)
                    && vspace_map_frame(*slot, W11_GVA_BASE + pin_gpa, FRAME_MAP_WRITE)
                        == 0
                    && gmem_map(
                        gmem,
                        *slot,
                        guest_gpa,
                        GMAP_PERM_READ | GMAP_PERM_WRITE,
                    )
                    .is_ok())
            {
                if !armed {
                    *pin_slot = *slot;
                    *slot += 1;
                }
                *bar3_gpa = guest_gpa;
                // The flat window is shared across devices — a
                // later commit at a lower pin must not shrink it
                // below an earlier pin's page (net's BAR3 sits one
                // page above blk's; a net-then-blk order would
                // otherwise orphan net's MSI-X page).
                *win_len = (*win_len).max(pin_gpa + 0x1000);
                // The map's own bound also stays stretched over the
                // LAPIC stub (0xFEE0_0000) — a commit at a lower pin
                // must not fence `mmio_sync` back out (W13).
                gmap.set_window(
                    W11_GVA_BASE,
                    (*win_len).max(con::LAPIC_STUB_GPA + 0x1000),
                );
                print("[vmm_smoke] ");
                print(tag);
                print(" bar3 committed gpa=");
                print_hex(guest_gpa);
                print(" (internal=");
                print_hex(pin_gpa);
                print(")\n");
            } else if *log < 8 {
                *log += 1;
                print("[vmm_smoke] ");
                print(tag);
                print(" bar3 map failed gpa=");
                print_hex(guest_gpa);
                print("\n");
            }
        }
    }
    if dev.cfg_write(off, size, v).is_err() && *log < 8 {
        *log += 1;
        print("[vmm_smoke] ");
        print(tag);
        print(" cfg_write err off=");
        print_hex(u64::from(off));
        print(" v=");
        print_hex(u64::from(v));
        print("\n");
    }
}

/// W11: PCI cfg write to our slot — the blk call site of
/// [`w12_cfg_write`], pinned at `ram_size`. Signature preserved for
/// the leg's dispatch shape.
fn w11_cfg_write(
    dev: &mut blk::VirtioBlk,
    gmem: u64,
    cur: &mut PoolCursor,
    slot: &mut u64,
    off: u16,
    size: u8,
    val: u32,
    ram_size: u64,
    shadow: &mut u32,
    written: &mut bool,
    probe: &mut bool,
    bar3_gpa: &mut u64,
    pin_slot: &mut u64,
    log: &mut u64,
    win_len: &mut u64,
    gmap: &mut GpaMap,
) {
    w12_cfg_write(
        &mut W12PciDev::Blk(dev),
        "w11",
        ram_size,
        gmem,
        cur,
        slot,
        off,
        size,
        val,
        shadow,
        written,
        probe,
        bar3_gpa,
        pin_slot,
        log,
        win_len,
        gmap,
    );
}

/// W12: PCI cfg read on one of our slots — the device-generic body
/// behind [`w11_cfg_read`]. The transport's image verbatim, except
/// BAR3-covered bytes which come back from `shadow` when a real base
/// was written (during probe the transport's own mask answer passes
/// through).
fn w12_cfg_read(
    dev: &W12PciDev,
    off: u16,
    size: u8,
    shadow: u32,
    written: bool,
    probe: bool,
) -> u64 {
    let v = match dev.cfg_read(off, size) {
        Ok(v) => v,
        Err(_) => return con::bus_in_default(u64::from(size)),
    };
    let (s, e) = w11_bar3_span(off, size);
    if s == e || probe || !written {
        return u64::from(v);
    }
    let mut bytes = v.to_le_bytes();
    let sh = shadow.to_le_bytes();
    for i in s..e {
        // Same value-image -> BAR3-dword lane mapping as the write leg.
        let lane = off as usize + i - CFG_BAR3_LO as usize;
        bytes[i] = sh[lane];
    }
    u64::from(u32::from_le_bytes(bytes))
}

/// W11: PCI cfg read on our slot — the blk call site of
/// [`w12_cfg_read`].
fn w11_cfg_read(
    dev: &mut blk::VirtioBlk,
    off: u16,
    size: u8,
    shadow: u32,
    written: bool,
    probe: bool,
) -> u64 {
    w12_cfg_read(&W12PciDev::Blk(dev), off, size, shadow, written, probe)
}

/// W13 (pci-hostbridge): the mechanism census line — latch and
/// data-window traffic each direction, the dispatch outcome mix, and
/// the malformed/read-only-drop counts. Printed at the halt waypoint
/// ahead of `w9_halt_census` (which overflows the domain stack at
/// this bound — the pci evidence must land first) and again at the
/// end-of-run census block.
fn w13_pci_census(c: &pcihost::PciCensus, ro: u64, mal: u64) {
    print("[vmm_smoke] w13 pci done: cf8_wr=");
    print_u64(c.latch_writes);
    print(" cf8_rd=");
    print_u64(c.latch_reads);
    print(" cfc_wr=");
    print_u64(c.data_writes);
    print(" cfc_rd=");
    print_u64(c.data_reads);
    print(" hb=");
    print_u64(c.host);
    print(" blk=");
    print_u64(c.blk);
    print(" net=");
    print_u64(c.net);
    print(" rng=");
    print_u64(c.rng);
    #[cfg(feature = "w22-virtio-console")]
    {
        print(" con=");
        print_u64(c.con);
    }
    print(" absent=");
    print_u64(c.absent);
    print(" dis=");
    print_u64(c.disabled);
    print(" mal=");
    print_u64(mal);
    print(" ro=");
    print_u64(ro);
    print("\n");
}

// -- W14 (console-echo): the echo-leg census line --------------------

/// W14 (console-echo): the end-to-end echo ledger on one line --
/// wire->RBR deliveries (RX-byte-in), INTR rising edges and pin-4
/// injects (IRQ4-raise through both sinks), guest RBR drains
/// (guest-RX-read), echo-class THR bytes (guest-TX-echo -- a byte
/// emitted once wire input both arrived and was drained: post-drain
/// TX covering the line discipline's ECHO plus any reader reply and
/// post-input printk once the gate has opened -- the gate does not
/// close; disclosed, not echo-verified), the [guest] lines carrying
/// either staged script's own token, and the staged payload's init
/// marker line count.
/// Printed at the halt waypoint after `w9_halt_census` (this call
/// sits past the pinned latch window -- the census lands only when
/// the guest parked mid-boot) and again at the end-of-run census
/// block.
fn w14_echo_census(
    u: &uart16550::Uart16550,
    inj4: u64,
    tx_echo: u64,
    rx_lines: u64,
    init_seen: u64,
) {
    print("[vmm_smoke] w14 echo done: rx_in=");
    print_u64(u.rx_delivered());
    print(" irq4=");
    print_u64(u.irq_edges());
    print(" inj4=");
    print_u64(inj4);
    print(" rx_rd=");
    print_u64(u.rbr_reads());
    print(" tx_echo=");
    print_u64(tx_echo);
    print(" rx_lines=");
    print_u64(rx_lines);
    print(" init_seen=");
    print_u64(init_seen);
    print("\n");
}

// -- W20 (shell-interact): the shell-round-trip census line ----------

/// W20 (shell-interact): the end-to-end shell ledger on one line --
/// the staged probe's uart-accepted bytes (`scq`) and script cursor
/// (`script` off/len), the [guest] lines carrying either probe
/// token (`rx_lines` -- the staged bytes' guest-side execution
/// evidence: the line discipline's echo or the command's reply),
/// and the "/ #" prompt emissions (`prompt` -- the interactive
/// spawn's marker; it never ends in a newline, so it opens the
/// line it prefixes or lands on the tail flush).
/// Printed beside the echo census at the park-halt waypoint and
/// again at the end-of-run census block.
fn w20_census_print(
    scq: u64,
    off: usize,
    len: usize,
    rx_lines: u64,
    prompt: u64,
    ier: u64,
    urd: &[u64; 8],
    uwd: &[u64; 8],
    comx: &[u64; 3],
    rte4u: u64,
    rte4m: bool,
) {
    print("[vmm_smoke] w20 done: scq=");
    print_u64(scq);
    print(" script=");
    print_u64(off as u64);
    print("/");
    print_u64(len as u64);
    print(" rx_lines=");
    print_u64(rx_lines);
    print(" prompt=");
    print_u64(prompt);
    print(" ier=");
    print_u64(ier);
    print(" urd=");
    for o in 0..8 {
        print_u64(urd[o]);
        if o != 7 {
            print(",");
        }
    }
    // W21: the write-side census (cap-free) -- the open burst past
    // the print bound lands here; per-offset totals pair the read
    // census one-for-one.
    print(" uwd=");
    for o in 0..8 {
        print_u64(uwd[o]);
        if o != 7 {
            print(",");
        }
    }
    // W21: the off-COM1 census + the RTE[4] verdict -- comx totals
    // name any 8250 probe reaching for COM2/3/4, rte4u/rte4m the
    // request_irq(4) end the staged door requires.
    print(" comx=");
    for o in 0..3 {
        print_u64(comx[o]);
        if o != 2 {
            print(",");
        }
    }
    print(" rte4u=");
    print_u64(rte4u);
    print(" rte4m=");
    print_u64(u64::from(rte4m));
    print("\n");
}

// -- W14 (virtio MSI-X): the honest delivery door + census -----------

/// Shadow-sample width: 4 table entries' dwords + 2 PBA dwords --
/// covers every function on this leg (nvec = NQ+1 <= 3).
const W14_SHADOW_DWORDS: usize = 18;

/// W14 per-function census -- the MSI-X delivery chain's ledger:
/// config-space traffic through the PciCf8 arm (rd/wr, BAR
/// probe/commit dwords, MSI-X cap writes), common-cfg vector
/// assignments observed on the io surface, the poll-diffed table/PBA
/// write tally (BAR3 is committed RAM -- a guest store exits nowhere,
/// so the diff IS the write evidence), the model's own table-read /
/// PBA ledger, per-decision outcomes, and the dispositions the
/// LAPIC message sink returned for the offered writes.
#[derive(Default)]
struct W14Msix {
    cfg_rd: u64,
    cfg_wr: u64,
    bar_probe: u64,
    bar_commit: u64,
    capwr: u64,
    vec_prog: u64,
    vec_last: [u16; 5],
    en: u64,
    fm: u64,
    shadow: [u32; W14_SHADOW_DWORDS],
    shadow_armed: bool,
    tbl_wr: u64,
    tbl_rd: u64,
    pba_set: u64,
    inj: u64,
    masked: u64,
    unmapped: u64,
    disabled: u64,
    tr_tbl: u64,
    msi_lat: u64,
    msi_na: u64,
    msi_rm: u64,
    msi_ud: u64,
    msi_il: u64,
    msi_pk: u64,
    tr_irq: u64,
    /// W24 (post-exec-io): the function's most recent `Inject`
    /// message -- the (addr,data) the park's pending-cause re-post
    /// re-writes to the LAPIC sink while its ISR bit stands.
    last_inject: Option<(u64, u32)>,
    /// W24 (post-exec-io): re-posts this function has emitted --
    /// the bounded ledger behind `W24_REIRQ_MAX`.
    reirq: u64,
    /// W24 (post-exec-io): re-post arm evaluations -- the
    /// `W24_REIRQ_STRIDE` cadence rides this counter so a sparse
    /// service does not burst its whole budget in one stall.
    reirq_tick: u64,
}

/// F-W14MSIX-REV-3 (corr-w14-virtio-msix): the vector shadow
/// seeds at `MSIX_VECTOR_NONE` -- table index 0 is a live entry,
/// so a derived `[0; 5]` seed would let a first assignment of
/// index 0 escape `vec_prog` as a non-transition.
fn w14_msix() -> W14Msix {
    W14Msix {
        vec_last: [MSIX_VECTOR_NONE; 5],
        ..W14Msix::default()
    }
}

/// W14: hand one service step's IRQ decision to the door -- an
/// `Inject{addr,data}` is the device's DMA write into the local-APIC
/// window, routed through `Lapic::msi_write` (destination +
/// delivery-mode decode, the IF-gated latch the drain consumes) --
/// replacing the pre-W14 `vm_inject_interrupt(data as u8)` that
/// ignored the message's address entirely. The non-inject outcomes
/// are named dispositions, never silent drops.
fn w14_deliver(lapic: &mut con::Lapic, c: &mut W14Msix, irq: Option<InjectDecision>) {
    // W17: IRQ-decision trace -- an `Inject` prints the MSI message
    // verbatim every time (they are rare and the addr/data pair is
    // the delivery evidence); the held/empty decisions stay bounded
    // at 8 so a poll loop cannot flood the log.
    match irq {
        Some(InjectDecision::Inject { addr, data }) => {
            print("[vmm_smoke] w14 irq inject addr=");
            print_hex(addr);
            print(" data=");
            print_hex(u64::from(data));
            print("\n");
        }
        _ if c.tr_irq < 8 => {
            c.tr_irq += 1;
            match irq {
                Some(InjectDecision::Masked) => {
                    print("[vmm_smoke] w14 irq masked\n");
                }
                Some(InjectDecision::Unmapped) => {
                    print("[vmm_smoke] w14 irq unmapped\n");
                }
                Some(InjectDecision::Disabled) => {
                    print("[vmm_smoke] w14 irq disabled\n");
                }
                None => {
                    print("[vmm_smoke] w14 irq none\n");
                }
                _ => {}
            }
        }
        _ => {}
    }
    match irq {
        Some(InjectDecision::Inject { addr, data }) => {
            c.inj += 1;
            c.last_inject = Some((addr, data));
            match lapic.msi_write(addr, data) {
                con::MsiOutcome::Latched => c.msi_lat += 1,
                con::MsiOutcome::NonApic => c.msi_na += 1,
                con::MsiOutcome::Remote => c.msi_rm += 1,
                con::MsiOutcome::Undecoded => c.msi_ud += 1,
                con::MsiOutcome::Illegal => c.msi_il += 1,
                con::MsiOutcome::Parked => c.msi_pk += 1,
            }
        }
        Some(InjectDecision::Masked) => c.masked += 1,
        Some(InjectDecision::Unmapped) => c.unmapped += 1,
        Some(InjectDecision::Disabled) => c.disabled += 1,
        None => {}
    }
}

/// W25 (exit-freeze): the exit-free wedge's heartbeat -- every
/// unbounded `loop {}` on the serviced-exit path calls it once per
/// iteration with a site tag; past `W25_SPIN_STRIDE` iterations the
/// live loop prints one line per stride naming itself, so a span
/// the run loop never left (the gen-2 residual: ZERO exits at
/// ~100% host CPU, the w24-post-exec-io carrier's named bound) is
/// identified by its own evidence line in the frozen log. Pure
/// instrumentation: the counter changes no loop verdict.
const W25_SPIN_STRIDE: u64 = 1 << 22;
/// W25 (exit-freeze): the `w25 enter` stride -- one marker per 256
/// serviced exits keeps the wedge's in-flight call named to +-255
/// exits while adding <1% log volume over a 100k-exit carrier.
const W25_ENTER_STRIDE: u64 = 256;
/// W25 (exit-freeze): the run loop publishes its exit census here every
/// iteration so the watchdog twin -- the only strand still scheduled
/// while a `vcpu_run` wedges in-flight -- can tell a dead exit stream
/// from a quiet guest. Relaxed: worst case the sentinel reads one
/// stale count and defers its verdict a poll.
static W25_EXITS_SNAPSHOT: AtomicU64 = AtomicU64::new(0);
/// W25: a stalled exit stream earns a `w25 stall` line once per
/// `W25_STALL_POLLS` watchdog wakes (~64 ms each: 160 ~= 10 s quiet --
/// the carrier services exits continuously, so ten silent seconds is
/// the freeze itself, not a pause), capped `W25_STALL_PRINTS_MAX` so a
/// real wedge leaves a bounded verbatim block instead of a flood. The
/// `w25 alive` heartbeat prints once per `W25_ALIVE_STRIDE_US`
/// (~10 s): in a frozen log its presence/absence discriminates an
/// IRQ-masked wedge (serial-print THRE class -- `alive` dies with the
/// exits) from an in-flight `vcpu_run` wedge (`alive` keeps landing).
/// All thresholds are wall-clock (`sched_now_us`), never poll counts:
/// the watchdog twin can be priority-starved next to the run loop, so
/// only its own clock stays honest.
const W25_STALL_QUIET_US: u64 = 5_000_000;
const W25_STALL_REPRINT_US: u64 = 5_000_000;
const W25_STALL_PRINTS_MAX: u64 = 64;
const W25_ALIVE_STRIDE_US: u64 = 10_000_000;
fn w25_spinbeat(site: &'static str, n: u64) {
    if n != 0 && n % W25_SPIN_STRIDE == 0 {
        print("[vmm_smoke] w25 spin ");
        print(site);
        print(" n=");
        print_u64(n);
        print("\n");
    }
}

/// W24 (post-exec-io): the pending-cause re-post -- a queue event
/// whose ISR_QUEUE bit still stands is a cause the parked guest
/// could not have retired, and its committed edge can strand
/// between the door and the guest's dispatch (the consume's
/// exception-priority demote + the fresh-head tail rotation hold
/// a vector in `staged_inject_tail` while fresh exception heads
/// fill every entry, and the deferred-park repark holds it in
/// `staged_inject` -- both channels are invisible to this loop's
/// latches). Re-writing the device's own last message re-latches
/// the MSI into the LAPIC, where this park's wake pick commits it
/// and each commit's fresh head rotates a tail-stranded element
/// back to the consume front; a refusal is the door's own report
/// that an occupant still waits, which the drain arm's in-flight
/// mark turns into the next entry. Bounded by `W24_REIRQ_MAX` and
/// strided by `W24_REIRQ_STRIDE` -- a delivered-then-reposted edge
/// is the guest's own `vring_interrupt` no-op, and a dead guest
/// still hits the park bound verbatim.
fn w24_reirq(
    isr: u8,
    last_inject: Option<(u64, u32)>,
    lapic: &mut con::Lapic,
    c: &mut W14Msix,
    name: &'static str,
) {
    c.reirq_tick += 1;
    if c.reirq_tick % W24_REIRQ_STRIDE != 0 {
        return;
    }
    if c.reirq >= W24_REIRQ_MAX
        || isr & crate::virtio::pci::ISR_QUEUE == 0
        || last_inject.is_none()
    {
        return;
    }
    let (addr, data) = last_inject.unwrap();
    let _ = lapic.msi_write(addr, data);
    c.reirq += 1;
    print("[vmm_smoke] w24 reirq ");
    print(name);
    print(" n=");
    print_u64(c.reirq);
    print(" v=");
    print_hex(u64::from(data & 0xFF));
    print("\n");
}

/// W14: classify one CFC write's config-space offset for the census --
/// BAR dwords split probe (the all-address-bits sizing write) from
/// commit; writes starting inside the MSI-X cap span count `capwr`.
/// Sub-dword-offset writes land in neither bucket (a coarse traffic
/// gauge -- the honest BAR3 commits still carry their own prints).
fn w14_cfg_field(c: &mut W14Msix, off: u16, size: u8, v: u32) {
    if (0x10..0x28).contains(&off) && off % 4 == 0 {
        if size == 4 && v == u32::MAX {
            c.bar_probe += 1;
        } else {
            c.bar_commit += 1;
        }
    }
    let cap = crate::virtio::pci::CAP_MSIX_OFF;
    if (cap..cap + 12).contains(&usize::from(off)) {
        c.capwr += 1;
    }
}

/// W14: per-exit poll of one function's MSI-X surface -- diff the
/// pinned BAR3 page's table + PBA against the shadow (guest table
/// stores land in mapped RAM with no exit -- the diff is the only
/// honest wr census), snapshot the common-cfg vector assignments and
/// the model's own table-read/PBA counters. Gated on the BAR's
/// commit -- before assignment the pin frame is not live.
fn w14_poll<const NQ: usize>(
    tp: &VirtioPciDevice<'_, NQ>,
    win_len: u64,
    c: &mut W14Msix,
) {
    c.en = tp.msix_enabled() as u64;
    c.fm = tp.msix_function_masked() as u64;
    // Vector-assignment census: transitions of a stored vector to a
    // non-NONE value (the common-cfg fields are io-surface writes
    // the model stores; the poll observes them).
    let mut vecs = [crate::virtio::pci::MSIX_VECTOR_NONE; 5];
    vecs[0] = tp.msix_config_vector();
    for (q, slot) in vecs.iter_mut().skip(1).enumerate() {
        if q < NQ.min(4) {
            *slot = tp
                .queue(q as u16)
                .map(|s| s.msix_vector())
                .unwrap_or(crate::virtio::pci::MSIX_VECTOR_NONE);
        }
    }
    for (i, v) in vecs.iter().enumerate() {
        if *v != c.vec_last[i] {
            if *v != crate::virtio::pci::MSIX_VECTOR_NONE {
                c.vec_prog += 1;
            }
            c.vec_last[i] = *v;
        }
    }
    let (rd, pba) = tp.msix_census();
    c.tbl_rd = rd;
    c.pba_set = pba;
    if tp.msix_bar_base() == 0 {
        return; // BAR3 unassigned -- the pin page is not live
    }
    let mem = unsafe {
        core::slice::from_raw_parts_mut(W11_GVA_BASE as *mut u8, win_len as usize)
    };
    let mem = GuestMem::new(mem);
    let mut sample = [0u32; W14_SHADOW_DWORDS];
    for v in 0..(NQ + 1).min(4) {
        for w in 0..4 {
            let g = tp.msix_table_gpa() + (v * 16 + w * 4) as u64;
            sample[v * 4 + w] = mem.read_obj_unaligned::<u32>(g).unwrap_or(0);
        }
    }
    let pba = tp.msix_pba_gpa();
    sample[16] = mem.read_obj_unaligned::<u32>(pba).unwrap_or(0);
    sample[17] = mem.read_obj_unaligned::<u32>(pba + 4).unwrap_or(0);
    if c.shadow_armed {
        for (i, s) in sample.iter().enumerate() {
            if *s != c.shadow[i] {
                c.tbl_wr += 1;
                // W21 (cf9-reset): a table-entry data transition
                // names the vector the guest itself programmed --
                // the deciding evidence when two functions present
                // the same message data downstream (was the guest's
                // own write aliased, or did a model door carry the
                // wrong payload). Table GPA tags the function; the
                // data dword sits at entry*16+8 = i*4 with i%4==2.
                if i < 16 && i % 4 == 2 && *s != 0 && c.tr_tbl < 12 {
                    c.tr_tbl += 1;
                    print("[vmm_smoke] w14 tbl gpa=");
                    print_hex(tp.msix_table_gpa() + (i * 4) as u64);
                    print(" data=");
                    print_hex(u64::from(*s));
                    print("\n");
                }
            }
        }
    }
    c.shadow = sample;
    c.shadow_armed = true;
}

/// W14: one census line per virtio function -- every ledger field,
/// run-total.
fn w14_msix_done(tag: &str, c: &W14Msix) {
    print("[vmm_smoke] w14 ");
    print(tag);
    print(" done: cfg=");
    print_u64(c.cfg_rd);
    print(",");
    print_u64(c.cfg_wr);
    print(" bar=");
    print_u64(c.bar_probe);
    print(",");
    print_u64(c.bar_commit);
    print(" capwr=");
    print_u64(c.capwr);
    print(" en=");
    print_u64(c.en);
    print(" fm=");
    print_u64(c.fm);
    print(" vec=");
    print_hex(u64::from(c.vec_last[0]));
    print(",");
    print_hex(u64::from(c.vec_last[1]));
    print(",");
    print_hex(u64::from(c.vec_last[2]));
    print(" vprog=");
    print_u64(c.vec_prog);
    print(" tblwr=");
    print_u64(c.tbl_wr);
    print(" tblrd=");
    print_u64(c.tbl_rd);
    print(" pba=");
    print_u64(c.pba_set);
    print(" dec=");
    print_u64(c.inj);
    print(",");
    print_u64(c.masked);
    print(",");
    print_u64(c.unmapped);
    print(",");
    print_u64(c.disabled);
    print(" msi=");
    print_u64(c.msi_lat);
    print(",");
    print_u64(c.msi_na);
    print(",");
    print_u64(c.msi_rm);
    print(",");
    print_u64(c.msi_ud);
    print(",");
    print_u64(c.msi_il);
    print(",");
    print_u64(c.msi_pk);
    print("\n");
}

/// W14 (virtio-blk E2E): the blk datapath's run ledger -- one counter
/// per stage the mission names. `maps`/`bell` are the notify-door
/// arm + kicks; `chains`/`empty` the used-ring completions and idle
/// polls; the `req_*`/`sec_*`/`s_*` buckets decode every chain's
/// type, sectors moved, and status byte (`sec_w` rides
/// `BlkChain.bytes`, which the model accumulates on OUT as bytes
/// read from the guest -- sectors written are real accounting;
/// `req_other` counts unhandled req_types where they actually
/// surface: the dispatch's `FeatureNotNegotiated`/`UnknownType`
/// rejection lands on `w11_service`'s Err arm, so the Ok-path `_`
/// arm stays unreachable by construction); `irq_*` the door
/// decisions applied; `serr` named engine errors; `rxq` the staged
/// probe script's accepted wire bytes. Printed verbatim at
/// teardown.
struct W14BlkCensus {
    maps: u64,
    bell: u64,
    chains: u64,
    empty: u64,
    req_in: u64,
    req_out: u64,
    req_flush: u64,
    req_getid: u64,
    req_other: u64,
    sec_r: u64,
    sec_w: u64,
    s_ok: u64,
    s_ioerr: u64,
    irq_inject: u64,
    irq_held: u64,
    serr: u64,
    rxq: u64,
    /// W21 (blk-write): aggregate validated-descriptor count across
    /// every served chain -- the TX datapath's chain-shape ledger
    /// (the net census' `dsc` convention, same `BlkChain.descs`
    /// source: the validated-desc count the queue engine wrote
    /// into the scratch, indirect shell included).
    dsc: u64,
    /// W25 (mount-fs): sectors REQ_IN chains serve inside the
    /// lane's fs window (the /dev/vda1 partition at LBA
    /// `W25MF_FS_LBA`..end) -- the wire-side proof that the
    /// mount's lookups and reads crossed the real datapath.
    fsec: u64,
}

impl W14BlkCensus {
    fn new() -> Self {
        W14BlkCensus {
            maps: 0,
            bell: 0,
            chains: 0,
            empty: 0,
            req_in: 0,
            req_out: 0,
            req_flush: 0,
            req_getid: 0,
            req_other: 0,
            sec_r: 0,
            sec_w: 0,
            s_ok: 0,
            s_ioerr: 0,
            irq_inject: 0,
            irq_held: 0,
            serr: 0,
            rxq: 0,
            dsc: 0,
            fsec: 0,
        }
    }
}

/// W14: print the datapath ledger -- called at teardown and at the
/// first-halt arm (every observed guest park is terminal, so the
/// halt arm is where the ledger lands on a parked run; a guest that
/// resumes and later tears down prints a second, later-state line --
/// both honest snapshots of the same ledger).
fn w14_census_print(present: bool, dev: &blk::VirtioBlk, cen: &W14BlkCensus) {
    print("[vmm_smoke] w14 done: q_live=");
    print_u64(
        if present && dev.transport().queue_engine(blk::Q_REQ).is_some() {
            1
        } else {
            0
        },
    );
    print(" maps=");
    print_u64(cen.maps);
    print(" bell=");
    print_u64(cen.bell);
    print(" chains=");
    print_u64(cen.chains);
    print(" empty=");
    print_u64(cen.empty);
    print(" in=");
    print_u64(cen.req_in);
    print(" out=");
    print_u64(cen.req_out);
    print(" flush=");
    print_u64(cen.req_flush);
    print(" getid=");
    print_u64(cen.req_getid);
    print(" other=");
    print_u64(cen.req_other);
    print(" rsec=");
    print_u64(cen.sec_r);
    print(" wsec=");
    print_u64(cen.sec_w);
    print(" ok=");
    print_u64(cen.s_ok);
    print(" ioerr=");
    print_u64(cen.s_ioerr);
    print(" irq=");
    print_u64(cen.irq_inject);
    print(" held=");
    print_u64(cen.irq_held);
    print(" serr=");
    print_u64(cen.serr);
    print(" rxq=");
    print_u64(cen.rxq);
    print(" dsc=");
    print_u64(cen.dsc);
    print(" reset=");
    print_u64(if dev.transport().needs_reset() { 1 } else { 0 });
    print("\n");
}

/// W15 (blk-mount): the virtio-blk bind-progression ledger -- the
/// `device_status` byte is the spec §2.1 negotiation verdict
/// (RESET -> ACKNOWLEDGE -> DRIVER -> FEATURES_OK -> DRIVER_OK +
/// the NEEDS_RESET/FAILED high bits), sampled on the same per-exit /
/// parked-poll cadence the MSI-X shadow poll rides so a committed
/// transition can never slip between samples. `bits` OR-accumulates
/// every status byte the device ever showed (which status *bits*
/// ever appeared -- ACK|DRIVER alone reads 0x3, a bound driver adds
/// 0x8 FEATURES_OK and 0x4 DRIVER_OK); `trans` counts committed
/// transitions and `resets` the transitions into 0 (the reset write
/// carries no bits); `vlines` counts the [guest] lines carrying a
/// virtio-blk token (`virtio_blk`, `virtio-pci`, `virtio0..2`,
/// `vda`). A function the guest never touched stays
/// `bits=0 trans=0`; a virtio-pci-probed-but-driverless function
/// latches 0x3 and stops -- the bind boundary made legible instead
/// of inferred from silence.
#[derive(Default)]
struct W15BlkBind {
    last: u8,
    bits: u8,
    trans: u64,
    resets: u64,
    vlines: u64,
}

/// W15 (blk-mount): sample the function's status byte once per poll
/// -- the io-surface write commits atomically inside the model, so a
/// per-exit sample sees every transition.
fn w15_blk_bind_poll<const NQ: usize>(
    tp: &VirtioPciDevice<'_, NQ>,
    c: &mut W15BlkBind,
) {
    let st = tp.device_status();
    c.bits |= st;
    if st != c.last {
        c.trans += 1;
        if st == 0 {
            c.resets += 1;
        }
        c.last = st;
    }
}

/// W15 (blk-mount): the guest-line token set -- the bind evidence
/// forms a 6.6 driver would print, in the bounded forms the
/// lane's own absence proof pins: the driver claim
/// (`virtio_blk`/`virtio-pci`) and the "vda" block-device name
/// (`vda:`/`vda1`/`/dev/vda`). The enumeration-ordered virtioN
/// names cannot attribute a line to the blk function, and a bare
/// vda substring would hit `drvdata` / any `*vda*` path.
fn w15_blk_line_hit(line: &str) -> bool {
    line.contains("virtio_blk")
        || line.contains("virtio-pci")
        || line.contains("vda:")
        || line.contains("vda1")
        || line.contains("/dev/vda")
}

/// W15 (blk-mount): one line per run on the blk function -- the live
/// status byte, the bit accumulator, transition + reset counts, the
/// FEATURES_OK latch, the committed-vs-offered feature bitmaps, and
/// the guest-line token count. `facc=0` is the honest no-driver
/// signature; anything nonzero is the negotiated bitmap verbatim.
fn w15_blk_bind_print(dev: &blk::VirtioBlk, c: &W15BlkBind) {
    print("[vmm_smoke] w15 blk: st=");
    print_hex(u64::from(dev.transport().device_status()));
    print(" bits=");
    print_hex(u64::from(c.bits));
    print(" trans=");
    print_u64(c.trans);
    print(" resets=");
    print_u64(c.resets);
    print(" fok=");
    print_u64(dev.transport().features_ok() as u64);
    print(" facc=");
    print_hex(dev.transport().features_accepted());
    print(" offered=");
    print_hex(dev.transport().features_offered());
    print(" vlines=");
    print_u64(c.vlines);
    print("\n");
}

/// W21 (cf9-reset) ring-view print, factored so the park bound can
/// re-ask the same question at teardown: avail/used cursors on both
/// sides of the wall (the model's `last_avail`/`used_published`
/// versus the guest-memory `avail.idx`/`used.idx` the driver would
/// read), the avail suppression flags, the queue's MSI-X entry, the
/// ring bases, and used slot 0's `{id,len}` -- the fields that
/// discriminate "driver never posted", "model published but the
/// guest reads stale", and "published + consumed, ISR found no
/// matching head".
fn w21_blk_ring_dump(dev: &blk::VirtioBlk, mem: &mut GuestMem) {
    if let Some(e) = dev.transport().queue_engine(blk::Q_REQ) {
        let ai = e.avail_idx(&*mem).unwrap_or(u16::MAX);
        let ue = e.used_event(&*mem).unwrap_or(u16::MAX);
        let af = e.avail_flags(&*mem).unwrap_or(u16::MAX);
        let qvec = dev
            .transport()
            .queue(blk::Q_REQ)
            .map(|q| q.msix_vector())
            .unwrap_or(u16::MAX);
        let (ma, md, mctl) = dev
            .transport()
            .msix_table_entry(&*mem, qvec)
            .unwrap_or((0, 0, 0));
        print("[vmm_smoke] w21 blk ring ai=");
        print_u64(u64::from(ai));
        print(" last=");
        print_u64(u64::from(e.last_avail()));
        print(" used=");
        print_u64(u64::from(e.used_published()));
        print(" uev=");
        print_u64(u64::from(ue));
        print(" af=");
        print_hex(u64::from(af));
        print(" eold=");
        print_u64(u64::from(e.used_at_last_irq_eval()));
        print(" qv=");
        print_hex(u64::from(qvec));
        print(" md=");
        print_hex(u64::from(md));
        print(" mc=");
        print_hex(u64::from(mctl));
        print(" ma=");
        print_hex(ma);
        print(" ab=");
        print_hex(e.layout().avail());
        let ub = e.layout().used();
        print(" ub=");
        print_hex(ub);
        // W21: the used.idx the GUEST would read --
        // disambiguates "model published" vs "guest-visible"
        // when the ISR reports no work.
        let um = e.used_idx(&*mem).unwrap_or(u16::MAX);
        print(" um=");
        print_u64(u64::from(um));
        // W21: the published entry itself -- {id, len} the
        // guest's ISR would consume.
        let (uf, ul) = e.used_ring(&*mem, 0).unwrap_or((u32::MAX, u32::MAX));
        print(" uf=");
        print_hex(u64::from(uf));
        print(" ul=");
        print_hex(u64::from(ul));
        print("\n");
    }
}

/// W11: drain the requestq — one `service` step per avail chain, IRQ
/// decisions delivered through the W14 LAPIC message sink. Called on
/// the doorbell NPF and polled every exit (kicks are advisory under
/// this harness: an exit-driven service can only stall if a kick is
/// missed, and the poll makes that unreachable). `cen` is the w14 blk
/// ledger -- every decoded chain, its sector count, status byte, and
/// the door's decision land verbatim.
fn w11_service(
    dev: &mut blk::VirtioBlk,
    disk: &mut W11Disk,
    scratch: &mut [Option<ValidatedDesc>],
    win_len: u64,
    lapic: &mut con::Lapic,
    msix: &mut W14Msix,
    log: &mut u64,
    cen: &mut W14BlkCensus,
) {
    let mem =
        unsafe { core::slice::from_raw_parts_mut(W11_GVA_BASE as *mut u8, win_len as usize) };
    let mut mem = GuestMem::new(mem);
    let mut w25_it = 0u64;
    loop {
        w25_it += 1;
        w25_spinbeat("blkrq", w25_it);
        match dev.service(&mut mem, disk, scratch) {
            Ok(step) => {
                // INTx is not wired on this VMM (ADR bound) — only an
                // armed MSI-X entry produces a delivery; the message
                // rides the LAPIC's DMA-write sink, Masked/Unmapped/
                // Disabled are named census dispositions (ISR bit
                // still set; INTx is not wired on this VMM).
                if let Some(InjectDecision::Inject { .. }) = step.irq {
                    cen.irq_inject += 1;
                } else if step.irq.is_some() {
                    cen.irq_held += 1;
                }
                w14_deliver(lapic, msix, step.irq);
                let c = match step.chain {
                    Some(c) => c,
                    None => {
                        cen.empty += 1;
                        // W21 (cf9-reset): on a long empty stretch the
                        // engine's live ring view answers the frontier
                        // question verbatim -- did the driver publish
                        // (avail.idx ahead) while the model sees empty,
                        // or did the bio never reach the ring.
                        if cen.empty % 4096 == 0 {
                            w21_blk_ring_dump(dev, &mut mem);
                        }
                        return;
                    }
                };
                cen.chains += 1;
                // W21: the descriptor ledger -- the write chain's
                // data-buffer-bearing shape (hdr + data descs +
                // status tail) lands verbatim, not just the
                // request type.
                cen.dsc += c.descs as u64;
                match c.req_type {
                    blk::REQ_IN => {
                        cen.req_in += 1;
                        cen.sec_r += u64::from(c.bytes) / 512;
                        // W25 (mount-fs): reads that land inside
                        // the lane's partition window are the
                        // wire-side count behind `fsec=`.
                        if c.sector >= W25MF_FS_LBA {
                            cen.fsec += u64::from(c.bytes) / 512;
                        }
                    }
                    blk::REQ_OUT => {
                        cen.req_out += 1;
                        cen.sec_w += u64::from(c.bytes) / 512;
                    }
                    blk::REQ_FLUSH => cen.req_flush += 1,
                    blk::REQ_GET_ID => cen.req_getid += 1,
                    _ => cen.req_other += 1,
                }
                match c.status {
                    blk::STATUS_S_OK => cen.s_ok += 1,
                    blk::STATUS_S_IOERR => cen.s_ioerr += 1,
                    _ => {}
                }
                if *log < 16 {
                    *log += 1;
                    print("[vmm_smoke] w11 svc type=");
                    print_u64(u64::from(c.req_type));
                    print(" sector=");
                    print_hex(c.sector);
                    print(" bytes=");
                    print_u64(c.bytes);
                    print(" status=");
                    print_u64(u64::from(c.status));
                    print(" descs=");
                    print_u64(c.descs as u64);
                    print("\n");
                }
            }
            Err(e) => {
                if *log < 16 {
                    *log += 1;
                    print("[vmm_smoke] w11 svc err\n");
                }
                cen.serr += 1;
                // The dispatch rejects unhandled req_types (features
                // never offered -> FeatureNotNegotiated; unassigned
                // type space -> UnknownType) before a chain
                // completes -- `req_other` counts them here, on the
                // arm where they actually surface.
                if matches!(e, blk::BlkError::FeatureNotNegotiated { .. })
                    || matches!(e, blk::BlkError::UnknownType { .. })
                {
                    cen.req_other += 1;
                }
                return;
            }
        }
    }
}

// ── W12 (virtio-net): leg-side wire + dispatch glue ─────────────────

/// W15 (net-bind): the ARP-reply shape the wire's answer-on-demand
/// service emits — dst/tha the solicitor's MAC, src/sha the staged
/// gateway 10.0.2.2 / 52:55:0a:00:02:02, spa the who-has target,
/// tpa the solicitor's protocol addr. For the staged net-init pair
/// (solicitor 02:76:65:72:69:64 / 10.0.2.15) a solicited reply is
/// byte-identical to this constant; the builder swaps the request's
/// fields rather than quoting it. 42 bytes, hdr-free (the model
/// writes the `virtio_net_hdr_v1` itself).
const W15_RX_FRAME: [u8; 42] = [
    0x02, 0x76, 0x65, 0x72, 0x69, 0x64, // dst = LEG_MAC
    0x52, 0x55, 0x0a, 0x00, 0x02, 0x02, // src = staged gateway
    0x08, 0x06, // EtherType ARP
    0x00, 0x01, 0x08, 0x00, 0x06, 0x04, 0x00, 0x02, // htype/ptype/hlen/plen/reply
    0x52, 0x55, 0x0a, 0x00, 0x02, 0x02, // sender hw
    0x0a, 0x00, 0x02, 0x02, // sender proto 10.0.2.2
    0x02, 0x76, 0x65, 0x72, 0x69, 0x64, // target hw = LEG_MAC
    0x0a, 0x00, 0x02, 0x0f, // target proto 10.0.2.15
];

/// W21 (arp-resolve): the staged gateway the wire answers as —
/// the 10.0.2.2 of every who-has the guest emits.
const W21_GW_MAC: [u8; 6] = [0x52, 0x55, 0x0a, 0x00, 0x02, 0x02];
/// W21: same gateway, protocol address.
const W21_GW_IP: [u8; 4] = [0x0a, 0x00, 0x02, 0x02];

/// W23 (tcp-handshake): the served endpoint the guest's
/// SOCK_STREAM connects to -- a SYNTHESIZED TCP peer on
/// `W21_GW_IP`:7 (the same answer-on-demand doctrine as the
/// ARP/ICMP legs: the wire answers as a faithful peer; it is not
/// loopback and not a real NIC).
const W23_SVC_PORT: u16 = 7;
/// W23: the staged peer's ISN -- lane-tagged so the wire-side
/// seq numbers read distinctly from the guest's in the log.
const W23_ISN: u32 = 0x7723_0000;
/// W23: the advertised window every synthesized segment carries.
const W23_WIN: u16 = 29200;
/// W23: the staged reply payload `recv()` returns -- pushed as
/// one PSH|ACK segment after each observed guest data segment.
const W23_REPLY: &[u8] = b"veridian w23 tcp reply\n";
/// W23 flag bits (RFC 9293 sec.3.1) the peer classifier reads.
const W23_FIN: u8 = 0x01;
const W23_SYN: u8 = 0x02;
const W23_RST: u8 = 0x04;
const W23_PSH: u8 = 0x08;
const W23_ACK: u8 = 0x10;

/// W24 (http-fetch): the wire's second served endpoint -- a
/// bounded SECOND tracked connection on `W21_GW_IP`:80, kept
/// entirely parallel to the :7 session (its own endpoint + seq
/// edges, its own ledger): the :7 peer's single-connection
/// invariant is untouched -- one tracked session per service.
/// The guest fetches `GET /w24 HTTP/1.0` here after its :7
/// session closes; either order works wire-side because each
/// port's machine is independent. The peer parses the request
/// line and serves a staged HTTP/1.0 200 (headers + body split
/// across PSH|ACK segments), then FIN|ACK -- the classic
/// server-initiated HTTP/1.0 close. SYNTHESIZED, same doctrine:
/// every wire-emitted byte is built in-model from constants +
/// the learned endpoint -- faithful peer, never loopback.
const W24_HTTP_PORT: u16 = 80;
/// W24: the staged peer's ISN for the first :80 session; later
/// sessions offset it by the session counter so seq numbers
/// never alias across connections.
const W24_ISN: u32 = 0x7724_0000;
/// W24: the body the staged 200 serves -- the Content-Length the
/// wire emits is computed from this slice's length, so the
/// header can never disagree with the bytes on the wire.
const W24_BODY: &[u8] = b"veridian w24 http fetch body -- wire-served\n";
/// W24: the path the request line must name for a 200; any other
/// GET is served an honest 404 (`Content-Length: 0`).
const W24_PATH: &[u8] = b"/w24";

/// W25 (tcp-bulk): the lane's sustained multi-segment stream -- a
/// `GET /w25` on the same :80 peer earns a staged HTTP/1.0 200
/// whose body is `W25_BULK_LEN` bytes served across dozens of
/// seq-chained PSH|ACK segments: the first transfer big enough to
/// force real sliding seq/ack tracking + segment-boundary
/// reassembly in the guest's TCP stack (w24's 3-segment response
/// fit the pending queue whole; this stream cannot -- it flows
/// through `w25_bulk_pump`, the live producer the rx-drain side
/// feeds). In-order chained is the honest first bar: each staged
/// segment's seq is the live send edge and the edge advances by
/// exactly the payload it carried; out-of-order peer arrivals are
/// the harder ask this lane does not take. SYNTHESIZED, same
/// doctrine: every wire-emitted byte is built in-model -- faithful
/// peer, never loopback.
const W25_BULK_PATH: &[u8] = b"/w25";
/// W25: the served body length -- >= 8 KiB so dozens of sequential
/// peer->guest segments are forced (the bounded 8x256 pending
/// queue holds ~1.5 KiB of staged stream at once).
const W25_BULK_LEN: usize = 10 * 1024;
/// W25: the payload bytes one staged body segment carries -- the
/// wire's packet shape (eth 14 + ip 20 + tcp 20) leaves 202 bytes
/// of the 256-slot; 200 keeps the arithmetic clean.
const W25_BULK_SEG: usize = 200;
/// W25: the FNV-1a fold constants -- the wire folds the SERVED
/// body and the guest folds the RECEIVED body through the same
/// function; equal sums on both ledgers is the byte-exact verdict
/// (a folded sum catches a swapped/dup/lost segment that a plain
/// byte count could miss).
const W25_FNV_OFF: u64 = 0xcbf2_9ce4_8422_2325;
const W25_FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// W24 (dns-udp): the wire's first UDP service -- a synthesized
/// authoritative nameserver on `W21_GW_IP`:53 answering real DNS
/// queries (RFC 1035 wire format). The query's header + question
/// parse wire-side; the response echoes the question section
/// verbatim and appends one A answer (`NAME` the `0xC00C`
/// compression pointer into the question's name field) carrying
/// `W24_DNS_ADDR`. A non-A QTYPE gets an honest empty answer
/// (ANCOUNT 0); a malformed datagram or a bad UDP checksum drops
/// counted, never silent. SYNTHESIZED, same doctrine: every
/// wire-emitted byte is built in-model -- faithful peer, never
/// loopback.
const W24_DNS_PORT: u16 = 53;
/// W24: the A-record address the answer carries -- a staged host
/// inside the 10.0.2.0/24 net so the resolved address reads
/// lane-clean in the log.
const W24_DNS_ADDR: [u8; 4] = [0x0a, 0x00, 0x02, 0x42]; // 10.0.2.66
/// W24: the TTL (seconds) the served answer carries.
const W24_DNS_TTL: u32 = 60;

/// The answer-on-demand wire — `tx_write` counts the frames the
/// guest pushes and accumulates the chain in flight into
/// `tx_frame`; `end_tx_frame` (called once per completed chain —
/// one chain is one frame) parses it and stages an answer ONLY on
/// observation: an ARP who-has for `W21_GW_IP` gets the crafted
/// reply, an ICMP echo request to `W21_GW_IP` gets an echo reply.
/// Nothing is staged by time — the w20 one-shot blind inject is
/// gone. `rx_len` reports the head packet's remaining bytes once
/// `rx_armed` (the first rxq doorbell — buffers posted — is the
/// NIC's receive path coming up) and a staged answer exists;
/// `rx_fill` drains it across the chain's buffers via `rx_off`.
/// One packet per chain: `rx_len` is queried once per service
/// call, so it bumps `rx_epoch` on every query and `rx_fill`
/// stamps the epoch a head packet completed on — a staged
/// successor can never merge into the chain that drained the
/// last one, even at an exact buffer boundary.
struct W12Wire {
    tx_chunks: u64,
    tx_bytes: u64,
    // W19 (net-traffic): the first 64 post-header bytes the
    // guest pushes — the frame's verbatim head so the census
    // evidence is a readable packet, not just a byte count.
    tx_head: [u8; 64],
    tx_head_len: usize,
    // W21: the accumulating TX frame — post-header bytes of the
    // chain in flight; capped at 2048 (every soliciting header
    // parses inside the first bytes anyway).
    tx_frame: [u8; 2048],
    tx_frame_len: usize,
    // W21: the staged-answer queue — reply packets produced in
    // response to observed solicitations only. `pend_drop`
    // counts answers that found the queue full (never silent).
    // W24 (http-fetch): 8 slots — one :80 request stages a
    // 4-packet burst (headers + 2 body segments + FIN|ACK) and a
    // colliding :7 reply still has headroom; still bounded.
    pend: [[u8; 256]; 8],
    pend_len: [usize; 8],
    pend_n: usize,
    pend_drop: u64,
    // W21 census: solicitations observed / answers staged, per
    // protocol.
    arp_seen: u64,
    arp_ans: u64,
    icmp_seen: u64,
    icmp_ans: u64,
    // W21: the head of the packet `rx_fill` is serving — the
    // `w19 rx frame=` evidence print reads the served bytes,
    // not a template.
    last_head: [u8; 16],
    last_head_len: usize,
    // W21: the one-packet-per-chain stamp — `rx_len` bumps the
    // epoch at each query (every `service_rx` call queries it
    // once for `want`), `rx_fill` records the epoch a head
    // packet completed on and refuses a second packet until the
    // next query.
    rx_epoch: core::cell::Cell<u64>,
    rx_served: u64,
    rx_armed: bool,
    rx_off: usize,
    // W23 (tcp-handshake): the synthesized peer's session --
    // `tcp_st` is the honest state walk: 0 listen / 1 syn_rcvd
    // (SYN-ACK staged, awaiting the completing ACK) / 2
    // established / 3 last_ack (FIN|ACK staged, awaiting the
    // final ACK) / 4 closed. `tcp_lport` + `tcp_gip` are the
    // guest's endpoint learned on its SYN; `tcp_gnxt`/`tcp_wnxt`
    // the live seq edges each way. The `tcp_*` u64s are the
    // per-stage ledger the census prints -- every observed or
    // synthesized stage counted, every synthesized stage named.
    tcp_st: u8,
    tcp_lport: u16,
    tcp_gip: [u8; 4],
    tcp_gnxt: u32,
    tcp_wnxt: u32,
    tcp_syn: u64,
    tcp_sya: u64,
    tcp_est: u64,
    tcp_dtx: u64,
    tcp_aks: u64,
    tcp_rpl: u64,
    tcp_fin: u64,
    tcp_fna: u64,
    tcp_cls: u64,
    tcp_dup: u64,
    tcp_unx: u64,
    tcp_rst: u64,
    tcp_ckb: u64,
    // W24 (http-fetch): the bounded second tracked connection
    // on `W24_HTTP_PORT` -- `http_st` is its own honest state
    // walk: 0 listen / 1 syn_rcvd (SYN-ACK staged) / 2 serving
    // (awaiting the request) / 3 fin_sent (response + FIN|ACK
    // staged, awaiting the guest's close) / 4 closed. `http_lport`
    // + `http_gip` are the guest endpoint learned on its SYN;
    // `http_gnxt`/`http_wnxt` the live seq edges each way.
    // `http_conn` counts served sessions (a post-close SYN
    // re-listens and offsets the ISN). The `http_*` u64s are the
    // per-stage ledger the census prints.
    http_st: u8,
    http_lport: u16,
    http_gip: [u8; 4],
    http_gnxt: u32,
    http_wnxt: u32,
    http_conn: u64,
    http_syn: u64,
    http_sya: u64,
    http_est: u64,
    http_req: u64,
    http_bad: u64,
    http_seg: u64,
    http_ack: u64,
    http_fna: u64,
    http_cls: u64,
    http_dup: u64,
    http_unx: u64,
    http_rst: u64,
    http_ckb: u64,
    // W24 (dns-udp): the :53 peer's ledger -- `dns_q` well-formed
    // queries observed, `dns_a` A-record answers staged, `dns_o`
    // non-A QTYPE empty answers staged, `dns_b` malformed
    // datagrams dropped, `dns_k` bad-checksum datagrams dropped.
    // A clean exchange reads dns_q>=1 dns_a=1 dns_b=0 dns_k=0.
    dns_q: u64,
    dns_a: u64,
    dns_o: u64,
    dns_b: u64,
    dns_k: u64,
    // W25 (tcp-bulk): the :80 bulk stream's producer state --
    // live only while a `GET /w25` response is mid-flight.
    // `bulk_off` is body bytes staged so far; `bulk_edge` the
    // chain edge every staged segment must carry -- a staged seq
    // != edge counts `bos` (out-of-order serve), an edge-behind
    // seq also counts `brt` (a re-serve of already-sent space);
    // the pump's chain makes both honest 0 -- counted, not
    // assumed. The learned endpoint lets the pump run from the
    // drain path with no guest-tx feeding. `bulk_fin` once the
    // closing FIN|ACK is queued. `bsg`/`bby` count body segments
    // served / payload bytes delivered; `bak` counts the guest's
    // sliding-edge ACKs observed while the stream is live; `bsum`
    // folds the served body FNV-1a (the guest folds its RECEIVED
    // body through the same function -- equal sums = byte-exact).
    bulk_on: bool,
    bulk_fin: bool,
    bulk_off: usize,
    bulk_edge: u32,
    bulk_gmac: [u8; 6],
    bulk_gip: [u8; 4],
    bulk_lport: u16,
    bsg: u64,
    bby: u64,
    bos: u64,
    brt: u64,
    bak: u64,
    bsum: u64,
    // W25 (tcp-listen): the first INBOUND session -- the
    // wire's CLIENT side, a full direction flip of the served
    // sessions above. `lst_st` is the honest state walk:
    // 0 idle / 1 syn_sent (the guest's knock observed, the
    // peer's SYN staged) / 2 established (the guest's SYN|ACK
    // observed, the completing ACK + the request staged) / 3
    // last_ack (the peer's FIN|ACK staged after the guest's
    // FIN) / 4 closed. `lst_gip`/`lst_gmac`/`lst_lport` are
    // the guest endpoint learned on the knock; `lst_gnxt` /
    // `lst_wnxt` the live seq edges each way; `lst_conn` the
    // session counter (fresh ISN per session). `lst_rbuf` /
    // `lst_rlen` accumulate the guest's response bytes for the
    // byte-exact `lst_rok` verdict. The remaining `lst_*`
    // u64s are the per-stage ledger the `w25tl done:` census
    // prints.
    lst_st: u8,
    lst_gip: [u8; 4],
    lst_gmac: [u8; 6],
    lst_lport: u16,
    lst_gnxt: u32,
    lst_wnxt: u32,
    lst_conn: u64,
    lst_rbuf: [u8; 256],
    lst_rlen: usize,
    lst_knk: u64,
    lst_syn: u64,
    lst_sya: u64,
    lst_est: u64,
    lst_rqs: u64,
    lst_drx: u64,
    lst_rby: u64,
    lst_aks: u64,
    lst_pak: u64,
    lst_fin: u64,
    lst_fna: u64,
    lst_cls: u64,
    lst_rok: u64,
    lst_unx: u64,
    lst_rst: u64,
    lst_ckb: u64,
    lst_dup: u64,
    // W25 (udp-datagram): the first UDP datagram exchange --
    // the wire's datagram peer on `W25UD_PORT`. `ud_q`
    // well-formed requests observed, `ud_a` answers staged,
    // `ud_v` answers whose emitted datagram verify-folded
    // clean before staging, `ud_b` malformed payloads
    // dropped, `ud_k` bad-checksum datagrams dropped,
    // `ud_f` verify-fold failures (a builder defect, never
    // expected). A clean exchange reads ud_q>=1 ud_a=1
    // ud_v=1 ud_b=0 ud_k=0 ud_f=0.
    ud_q: u64,
    ud_a: u64,
    ud_v: u64,
    ud_b: u64,
    ud_k: u64,
    ud_f: u64,
}

/// W21 (arp-resolve): the 16-bit one's-complement checksum the
/// reply builder needs — big-endian u16 words, the value the
/// IP/ICMP `checksum` field carries.
fn w21_cksum(b: &[u8]) -> u16 {
    let mut s = 0u32;
    let mut i = 0;
    while i + 1 < b.len() {
        s += u32::from(u16::from_be_bytes([b[i], b[i + 1]]));
        i += 2;
    }
    if i < b.len() {
        s += u32::from(b[i]) << 8;
    }
    s = (s >> 16) + (s & 0xffff);
    s += s >> 16;
    !(s as u16)
}

/// W23 (tcp-handshake): the TCP segment checksum -- one's-
/// complement sum of the RFC 9293 pseudo-header (src/dst addrs,
/// zero+proto, segment length) folded with the segment itself.
/// On a guest segment the field is already filled, so the sum
/// of a valid segment folds to zero -- `== 0` is the peer's
/// accept check. On a synthesized segment the field is zeroed
/// first and the returned value is what the field carries.
fn w23_tcp_cksum(sip: &[u8; 4], dip: &[u8; 4], seg: &[u8]) -> u16 {
    let mut ph = [0u8; 12];
    ph[0..4].copy_from_slice(sip);
    ph[4..8].copy_from_slice(dip);
    ph[9] = 6; // IPPROTO_TCP
    let l = (seg.len() as u16).to_be_bytes();
    ph[10] = l[0];
    ph[11] = l[1];
    // One's-complement addition is associative -- fold the two
    // partial sums and complement the total.
    let mut s = u32::from(!w21_cksum(&ph)) + u32::from(!w21_cksum(seg));
    s = (s >> 16) + (s & 0xffff);
    s += s >> 16;
    !(s as u16)
}

/// W23 (tcp-handshake): build one segment of the synthesized
/// peer -- eth (dst = guest MAC / src = `W21_GW_MAC`) + IPv4
/// (src = `W21_GW_IP` / dst = the guest's learned address, DF,
/// ttl 64, header checksum recomputed) + TCP (sport
/// `W23_SVC_PORT`, dport the guest's ephemeral port, the seq/ack
/// the caller's state step requires, window `W23_WIN`, checksum
/// over pseudo + segment). `syn` adds the MSS 1460 option a
/// real peer's SYN-ACK carries. The exact byte shape the wire
/// emits -- not loopback, not a borrowed template. Returns the
/// packet length.
fn w23_tcp_seg(
    gmac: &[u8; 6],
    gip: &[u8; 4],
    lport: u16,
    seq: u32,
    ackn: u32,
    flags: u8,
    syn: bool,
    payload: &[u8],
    out: &mut [u8; 256],
) -> usize {
    out[0..6].copy_from_slice(gmac);
    out[6..12].copy_from_slice(&W21_GW_MAC);
    out[12] = 0x08;
    out[13] = 0x00;
    // IPv4 -- ihl 5, DF set, ttl 64, proto 6.
    let tcp_hlen = if syn { 24 } else { 20 };
    let total = (20 + tcp_hlen + payload.len()) as u16;
    out[14] = 0x45;
    out[15] = 0;
    out[16..18].copy_from_slice(&total.to_be_bytes());
    out[18] = 0;
    out[19] = 0;
    out[20] = 0x40;
    out[21] = 0;
    out[22] = 64;
    out[23] = 6;
    out[24] = 0;
    out[25] = 0;
    out[26..30].copy_from_slice(&W21_GW_IP);
    out[30..34].copy_from_slice(gip);
    let cs = w21_cksum(&out[14..34]);
    out[24..26].copy_from_slice(&cs.to_be_bytes());
    // TCP.
    let t = 34usize;
    out[t..t + 2].copy_from_slice(&W23_SVC_PORT.to_be_bytes());
    out[t + 2..t + 4].copy_from_slice(&lport.to_be_bytes());
    out[t + 4..t + 8].copy_from_slice(&seq.to_be_bytes());
    out[t + 8..t + 12].copy_from_slice(&ackn.to_be_bytes());
    out[t + 12] = ((tcp_hlen / 4) as u8) << 4;
    out[t + 13] = flags;
    out[t + 14..t + 16].copy_from_slice(&W23_WIN.to_be_bytes());
    out[t + 16] = 0;
    out[t + 17] = 0;
    out[t + 18] = 0;
    out[t + 19] = 0;
    if syn {
        // MSS 1460 -- the peer's advertised segment size.
        out[t + 20] = 2;
        out[t + 21] = 4;
        out[t + 22] = 0x05;
        out[t + 23] = 0xb4;
    }
    out[t + tcp_hlen..t + tcp_hlen + payload.len()].copy_from_slice(payload);
    let end = t + tcp_hlen + payload.len();
    let cs = w23_tcp_cksum(&W21_GW_IP, gip, &out[t..end]);
    out[t + 16..t + 18].copy_from_slice(&cs.to_be_bytes());
    end
}

/// W24 (http-fetch): one segment of the :80 peer -- identical
/// wire shape to `w23_tcp_seg` with `W24_HTTP_PORT` as the
/// source port; kept a separate builder so the :7 path stays
/// byte-identical.
fn w24_tcp_seg(
    gmac: &[u8; 6],
    gip: &[u8; 4],
    lport: u16,
    seq: u32,
    ackn: u32,
    flags: u8,
    syn: bool,
    payload: &[u8],
    out: &mut [u8; 256],
) -> usize {
    out[0..6].copy_from_slice(gmac);
    out[6..12].copy_from_slice(&W21_GW_MAC);
    out[12] = 0x08;
    out[13] = 0x00;
    // IPv4 -- ihl 5, DF set, ttl 64, proto 6.
    let tcp_hlen = if syn { 24 } else { 20 };
    let total = (20 + tcp_hlen + payload.len()) as u16;
    out[14] = 0x45;
    out[15] = 0;
    out[16..18].copy_from_slice(&total.to_be_bytes());
    out[18] = 0;
    out[19] = 0;
    out[20] = 0x40;
    out[21] = 0;
    out[22] = 64;
    out[23] = 6;
    out[24] = 0;
    out[25] = 0;
    out[26..30].copy_from_slice(&W21_GW_IP);
    out[30..34].copy_from_slice(gip);
    let cs = w21_cksum(&out[14..34]);
    out[24..26].copy_from_slice(&cs.to_be_bytes());
    // TCP.
    let t = 34usize;
    out[t..t + 2].copy_from_slice(&W24_HTTP_PORT.to_be_bytes());
    out[t + 2..t + 4].copy_from_slice(&lport.to_be_bytes());
    out[t + 4..t + 8].copy_from_slice(&seq.to_be_bytes());
    out[t + 8..t + 12].copy_from_slice(&ackn.to_be_bytes());
    out[t + 12] = ((tcp_hlen / 4) as u8) << 4;
    out[t + 13] = flags;
    out[t + 14..t + 16].copy_from_slice(&W23_WIN.to_be_bytes());
    out[t + 16] = 0;
    out[t + 17] = 0;
    out[t + 18] = 0;
    out[t + 19] = 0;
    if syn {
        // MSS 1460 -- the peer's advertised segment size.
        out[t + 20] = 2;
        out[t + 21] = 4;
        out[t + 22] = 0x05;
        out[t + 23] = 0xb4;
    }
    out[t + tcp_hlen..t + tcp_hlen + payload.len()].copy_from_slice(payload);
    let end = t + tcp_hlen + payload.len();
    let cs = w23_tcp_cksum(&W21_GW_IP, gip, &out[t..end]);
    out[t + 16..t + 18].copy_from_slice(&cs.to_be_bytes());
    end
}

/// W25 (tcp-listen): one INBOUND session segment from the wire
/// peer -- the SYNTHESIZED remote client. `gmac`/`gip` are the
/// guest endpoint learned on the knock, `lport` the guest's
/// bound listen port, `seq`/`ackn`/`flags` the TCP fields,
/// `syn` to carry an MSS option, `payload` the data bytes (the
/// request). Source MAC/IP are the gateway's -- the peer IS the
/// gateway host, a distinct TCP tuple whose source port is
/// `W25TL_EPH` (a real outbound dial, not a reply on either
/// served port). Checksum filled as w23. Returns the segment
/// length.
fn w25tl_tcp_seg(
    gmac: &[u8; 6],
    gip: &[u8; 4],
    lport: u16,
    seq: u32,
    ackn: u32,
    flags: u8,
    syn: bool,
    payload: &[u8],
    out: &mut [u8; 256],
) -> usize {
    out[0..6].copy_from_slice(gmac);
    out[6..12].copy_from_slice(&W21_GW_MAC);
    out[12] = 0x08;
    out[13] = 0x00;
    // IPv4 -- ihl 5, DF set, ttl 64, proto 6.
    let tcp_hlen = if syn { 24 } else { 20 };
    let total = (20 + tcp_hlen + payload.len()) as u16;
    out[14] = 0x45;
    out[15] = 0;
    out[16..18].copy_from_slice(&total.to_be_bytes());
    out[18] = 0x77;
    out[19] = 0x25; // IP id -- the lane's own marker
    out[20] = 0x40;
    out[21] = 0;
    out[22] = 64;
    out[23] = 6;
    out[24] = 0;
    out[25] = 0;
    out[26..30].copy_from_slice(&W21_GW_IP);
    out[30..34].copy_from_slice(gip);
    let cs = w21_cksum(&out[14..34]);
    out[24..26].copy_from_slice(&cs.to_be_bytes());
    // TCP -- the ephemeral source port, the guest's bound
    // port destination, header length 5 or 6 words.
    let t = 34usize;
    out[t..t + 2].copy_from_slice(&W25TL_EPH.to_be_bytes());
    out[t + 2..t + 4].copy_from_slice(&lport.to_be_bytes());
    out[t + 4..t + 8].copy_from_slice(&seq.to_be_bytes());
    out[t + 8..t + 12].copy_from_slice(&ackn.to_be_bytes());
    out[t + 12] = ((tcp_hlen / 4) as u8) << 4;
    out[t + 13] = flags;
    out[t + 14..t + 16].copy_from_slice(&W23_WIN.to_be_bytes());
    out[t + 16] = 0;
    out[t + 17] = 0;
    out[t + 18] = 0;
    out[t + 19] = 0;
    if syn {
        // MSS 1460 -- a real client's SYN option.
        out[t + 20] = 2;
        out[t + 21] = 4;
        out[t + 22] = 0x05;
        out[t + 23] = 0xb4;
    }
    out[t + tcp_hlen..t + tcp_hlen + payload.len()].copy_from_slice(payload);
    let end = t + tcp_hlen + payload.len();
    let cs = w23_tcp_cksum(&W21_GW_IP, gip, &out[t..end]);
    out[t + 16..t + 18].copy_from_slice(&cs.to_be_bytes());
    end
}

/// W24 (http-fetch): assemble the staged response head -- the
/// status line for `ok` (200 vs the honest 404) plus
/// `Content-Length: <body bytes>` where the length is emitted
/// from `body.len()` itself, so the header the guest parses can
/// never disagree with the bytes the wire pushes. Returns the
/// head length.
fn w24_http_head(ok: bool, body: &[u8], out: &mut [u8; 128]) -> usize {
    let status: &[u8] = if ok {
        b"HTTP/1.0 200 OK\r\n"
    } else {
        b"HTTP/1.0 404 Not Found\r\n"
    };
    let mut n = 0usize;
    out[n..n + status.len()].copy_from_slice(status);
    n += status.len();
    let cl: &[u8] = b"Content-Length: ";
    out[n..n + cl.len()].copy_from_slice(cl);
    n += cl.len();
    // Decimal digits of body.len(), most-significant first.
    let mut digits = [0u8; 10];
    let mut d = digits.len();
    let mut v = body.len();
    loop {
        d -= 1;
        digits[d] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    let dl = digits.len() - d;
    out[n..n + dl].copy_from_slice(&digits[d..]);
    n += dl;
    out[n] = b'\r';
    out[n + 1] = b'\n';
    out[n + 2] = b'\r';
    out[n + 3] = b'\n';
    n + 4
}

/// W25 (tcp-bulk): the served body's byte formula -- a
/// position-mixed fill the guest persona re-derives verbatim (a
/// mismatch counts, never masks): the mul/shift/xor mix gives
/// every offset a distinct byte, so a swapped, missing, or
/// duplicated segment flips `bad` or the fold.
fn w25_bulk_byte(i: u64) -> u8 {
    (i.wrapping_mul(31)
        .wrapping_add(i >> 4)
        .wrapping_add(0xa5)
        & 0xff) as u8
}

/// W25 (tcp-listen): the rendezvous port the guest's listen
/// announcement knocks on -- a UDP datagram to the gateway's
/// :9425 carrying `W25TL` + the bound port BE16, observed by
/// `end_tx_frame` the same way every answer here is observed:
/// on the guest's wire frame, never by time.
const W25TL_KNOCK: u16 = 9425;
/// W25: the wire peer's ephemeral source port for the inbound
/// session it dials on the knock -- the SYNTHESIZED remote
/// client (a distinct TCP tuple from both served ports).
const W25TL_EPH: u16 = 8425;
/// W25: the wire peer's client-side ISN base; each session adds
/// a 4K stride (the same per-connection ISN doctrine the :80
/// ledger uses).
const W25TL_ISN: u32 = 0x7725_0000;
/// W25: the request the wire peer pushes once the completing
/// ACK is staged -- the inbound session's data-in half.
const W25TL_REQ: &[u8] = b"GET /w25tl HTTP/1.0\r\nHost: veridian\r\n\r\n";
/// W25: the response the persona's accepted socket writes --
/// the wire's `rok` census field is the byte-exact verdict on
/// the drained stream.
const W25TL_RESP: &[u8] = b"veridian w25tl listen reply\n";

/// W25 (udp-datagram): the first UDP datagram exchange -- a
/// synthesized datagram peer on `W21_GW_IP`:`W25UD_PORT`
/// answering `W25UD_REQ`+nonce requests with
/// `W25UD_ANS`+nonce replies. The request's UDP checksum
/// folds clean before the payload even parses (RFC 768: a
/// zero field means none -- skipped, not a drop; nonzero
/// must fold to zero), and the reply's checksum is computed
/// into the datagram then verify-folded over the emitted
/// bytes before staging -- checksum-verified BOTH ways.
/// SYNTHESIZED, same doctrine: every wire-emitted byte is
/// built in-model -- faithful peer, never loopback.
const W25UD_PORT: u16 = 9525;
/// W25: the request magic the persona's sendto() leads with
/// -- the payload is magic + the lane nonce BE32, ten bytes
/// (a compile-time constant of the persona's `req[]`).
const W25UD_REQ: &[u8] = b"W25UDQ";
/// W25: the answer magic -- the reply payload is magic + the
/// request's nonce echoed BE32, fifteen bytes. The echo is
/// the reply's causal bind to its request: the dispatch arm
/// reads the nonce out of the request's own bytes (the u32
/// BE at `m[W25UD_REQ.len()..]`) and copies it into the
/// reply, and the guest memcmp's the echo back against its
/// own `req + 6` -- bound by the extract-and-echo mechanism
/// itself, not by nonce secrecy (a same-tree staged value
/// could equal the constant, so the bind is the echo).
const W25UD_ANS: &[u8] = b"W25UD-REPLY";

/// W25 (tcp-bulk): the staged bulk response head -- the same
/// HTTP/1.0 shape as `w24_http_head` (a separate builder, so the
/// w24 path stays byte-identical) with `Content-Length` emitted
/// from `W25_BULK_LEN` -- the body's full length, which no
/// in-flight slice can carry -- so the headers the guest parses
/// can never disagree with the stream.
fn w25_http_head(out: &mut [u8; 128]) -> usize {
    let status: &[u8] = b"HTTP/1.0 200 OK\r\n";
    let mut n = 0usize;
    out[n..n + status.len()].copy_from_slice(status);
    n += status.len();
    let cl: &[u8] = b"Content-Length: ";
    out[n..n + cl.len()].copy_from_slice(cl);
    n += cl.len();
    let mut digits = [0u8; 10];
    let mut d = digits.len();
    let mut v = W25_BULK_LEN;
    loop {
        d -= 1;
        digits[d] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    let dl = digits.len() - d;
    out[n..n + dl].copy_from_slice(&digits[d..]);
    n += dl;
    out[n] = b'\r';
    out[n + 1] = b'\n';
    out[n + 2] = b'\r';
    out[n + 3] = b'\n';
    n + 4
}

/// W25 (tcp-bulk): is this request segment a `GET /w25`? -- the
/// same request-line shape the /w24 arm parses (method token,
/// exact path, then a SP or CR delimiter so `/w25x` cannot
/// alias), kept a separate predicate so the /w24 arm stays
/// byte-identical.
fn w25_bulk_request(req: &[u8]) -> bool {
    req.starts_with(b"GET ")
        && req.len() > 4 + W25_BULK_PATH.len()
        && &req[4..4 + W25_BULK_PATH.len()] == W25_BULK_PATH
        && (req[4 + W25_BULK_PATH.len()] == b' ' || req[4 + W25_BULK_PATH.len()] == b'\r')
}

/// W24 (dns-udp): the UDP datagram checksum -- one's-complement
/// sum of the RFC 768 pseudo-header (src/dst addrs, zero+proto,
/// datagram length) folded with the datagram itself; the same
/// fold `w23_tcp_cksum` uses with protocol 17 in place of 6. On
/// a guest datagram the field is already filled, so a valid one
/// folds to zero -- `== 0` is the accept check; a zero field
/// means no checksum (skipped, not a drop). On a synthesized
/// datagram the field is zeroed first and the returned value is
/// what it carries.
fn w24_udp_cksum(sip: &[u8; 4], dip: &[u8; 4], dg: &[u8]) -> u16 {
    let mut ph = [0u8; 12];
    ph[0..4].copy_from_slice(sip);
    ph[4..8].copy_from_slice(dip);
    ph[9] = 17; // IPPROTO_UDP
    let l = (dg.len() as u16).to_be_bytes();
    ph[10] = l[0];
    ph[11] = l[1];
    // One's-complement addition is associative -- fold the two
    // partial sums and complement the total.
    let mut s = u32::from(!w21_cksum(&ph)) + u32::from(!w21_cksum(dg));
    s = (s >> 16) + (s & 0xffff);
    s += s >> 16;
    !(s as u16)
}

/// W24 (dns-udp): one packet of the :53 nameserver -- eth (dst =
/// guest MAC / src = `W21_GW_MAC`) + IPv4 (src = `W21_GW_IP` /
/// dst the guest's address, DF, ttl 64, proto 17, header
/// checksum recomputed) + UDP (sport `W24_DNS_PORT`, dport the
/// query's source port, length + checksum filled) + the DNS
/// response: the query's ID echoed, flags QR|AA|RA (RD echoes
/// the query's), QDCOUNT 1 with the question section verbatim,
/// and -- when `answer` -- one A answer (NAME the `0xC00C`
/// pointer into the question, CLASS IN, `W24_DNS_TTL`,
/// `W24_DNS_ADDR`); ANCOUNT 0 otherwise (an honest empty answer
/// for a record the peer does not serve). `qend` is the offset
/// in `qmsg` where the question section ends -- the parser that
/// walked the query's name field produced it. The exact byte
/// shape the wire emits -- not loopback, not a borrowed
/// template. Returns the packet length.
fn w24_dns_pkt(
    gmac: &[u8; 6],
    gip: &[u8; 4],
    lport: u16,
    qmsg: &[u8],
    qend: usize,
    answer: bool,
    out: &mut [u8; 256],
) -> usize {
    out[0..6].copy_from_slice(gmac);
    out[6..12].copy_from_slice(&W21_GW_MAC);
    out[12] = 0x08;
    out[13] = 0x00;
    // The DNS response message: ID echoed, QR|AA|RA (+RD when
    // the query set it), the question section verbatim, one
    // answer when `answer`.
    let mut msg = [0u8; 220];
    msg[0] = qmsg[0];
    msg[1] = qmsg[1];
    let mut flags = 0x8480u16; // QR | AA | RA
    if u16::from_be_bytes([qmsg[2], qmsg[3]]) & 0x0100 != 0 {
        flags |= 0x0100; // RD echoes
    }
    msg[2..4].copy_from_slice(&flags.to_be_bytes());
    msg[4..6].copy_from_slice(&1u16.to_be_bytes());
    msg[6..8].copy_from_slice(&u16::from(answer).to_be_bytes());
    // NSCOUNT + ARCOUNT stay zero.
    let qsec = qend - 12;
    msg[12..12 + qsec].copy_from_slice(&qmsg[12..qend]);
    let mut mn = 12 + qsec;
    if answer {
        msg[mn] = 0xc0;
        msg[mn + 1] = 0x0c; // NAME = ptr into the question's name
        msg[mn + 2..mn + 4].copy_from_slice(&1u16.to_be_bytes()); // TYPE A
        msg[mn + 4..mn + 6].copy_from_slice(&1u16.to_be_bytes()); // CLASS IN
        msg[mn + 6..mn + 10].copy_from_slice(&W24_DNS_TTL.to_be_bytes());
        msg[mn + 10..mn + 12].copy_from_slice(&4u16.to_be_bytes()); // RDLEN
        msg[mn + 12..mn + 16].copy_from_slice(&W24_DNS_ADDR);
        mn += 16;
    }
    // IPv4 -- ihl 5, DF set, ttl 64, proto 17.
    let total = (20 + 8 + mn) as u16;
    out[14] = 0x45;
    out[15] = 0;
    out[16..18].copy_from_slice(&total.to_be_bytes());
    out[18] = 0;
    out[19] = 0;
    out[20] = 0x40;
    out[21] = 0;
    out[22] = 64;
    out[23] = 17;
    out[24] = 0;
    out[25] = 0;
    out[26..30].copy_from_slice(&W21_GW_IP);
    out[30..34].copy_from_slice(gip);
    let cs = w21_cksum(&out[14..34]);
    out[24..26].copy_from_slice(&cs.to_be_bytes());
    // UDP -- sport :53, dport the query's source port.
    let t = 34usize;
    let ulen = (8 + mn) as u16;
    out[t..t + 2].copy_from_slice(&W24_DNS_PORT.to_be_bytes());
    out[t + 2..t + 4].copy_from_slice(&lport.to_be_bytes());
    out[t + 4..t + 6].copy_from_slice(&ulen.to_be_bytes());
    out[t + 6] = 0;
    out[t + 7] = 0;
    out[t + 8..t + 8 + mn].copy_from_slice(&msg[..mn]);
    let end = t + 8 + mn;
    let cs = w24_udp_cksum(&W21_GW_IP, gip, &out[t..end]);
    out[t + 6..t + 8].copy_from_slice(&cs.to_be_bytes());
    end
}

/// W25 (udp-datagram): one packet of the wire's datagram peer
/// -- eth (dst = guest MAC / src = `W21_GW_MAC`) + IPv4 (src =
/// `W21_GW_IP` / dst the guest's address, DF, ttl 64, proto
/// 17, header checksum recomputed) + UDP (sport
/// `W25UD_PORT`, dport the request's source port, length +
/// checksum filled) + the answer payload: `W25UD_ANS` + the
/// request's nonce BE32. The exact byte shape the wire
/// emits -- not loopback, not a borrowed template. Returns
/// the packet length.
fn w25ud_pkt(
    gmac: &[u8; 6],
    gip: &[u8; 4],
    lport: u16,
    nonce: u32,
    out: &mut [u8; 256],
) -> usize {
    out[0..6].copy_from_slice(gmac);
    out[6..12].copy_from_slice(&W21_GW_MAC);
    out[12] = 0x08;
    out[13] = 0x00;
    // The answer message: magic + the request's nonce echoed.
    let mut msg = [0u8; 16];
    msg[..W25UD_ANS.len()].copy_from_slice(W25UD_ANS);
    msg[W25UD_ANS.len()..W25UD_ANS.len() + 4]
        .copy_from_slice(&nonce.to_be_bytes());
    let mn = W25UD_ANS.len() + 4;
    // IPv4 -- ihl 5, DF set, ttl 64, proto 17.
    let total = (20 + 8 + mn) as u16;
    out[14] = 0x45;
    out[15] = 0;
    out[16..18].copy_from_slice(&total.to_be_bytes());
    out[18] = 0;
    out[19] = 0;
    out[20] = 0x40;
    out[21] = 0;
    out[22] = 64;
    out[23] = 17;
    out[24] = 0;
    out[25] = 0;
    out[26..30].copy_from_slice(&W21_GW_IP);
    out[30..34].copy_from_slice(gip);
    let cs = w21_cksum(&out[14..34]);
    out[24..26].copy_from_slice(&cs.to_be_bytes());
    // UDP -- sport `W25UD_PORT`, dport the request's source.
    let t = 34usize;
    let ulen = (8 + mn) as u16;
    out[t..t + 2].copy_from_slice(&W25UD_PORT.to_be_bytes());
    out[t + 2..t + 4].copy_from_slice(&lport.to_be_bytes());
    out[t + 4..t + 6].copy_from_slice(&ulen.to_be_bytes());
    out[t + 6] = 0;
    out[t + 7] = 0;
    out[t + 8..t + 8 + mn].copy_from_slice(&msg[..mn]);
    let end = t + 8 + mn;
    let cs = w24_udp_cksum(&W21_GW_IP, gip, &out[t..end]);
    out[t + 6..t + 8].copy_from_slice(&cs.to_be_bytes());
    end
}

impl W12Wire {
    /// W21 (arp-resolve): one completed TX chain is one frame —
    /// classify the accumulated post-header bytes and stage the
    /// answer the frame solicits. Called by `w12_service` once
    /// per completed chain (a mid-chain error path resets the
    /// accumulation instead). Answered shapes:
    ///   * ARP who-has for `W21_GW_IP` -> op=2 reply, dst/tha =
    ///     solicitor, src/sha = gateway MAC, spa = the who-has
    ///     target, tpa = solicitor's protocol addr — byte-
    ///     identical to `W15_RX_FRAME` for the staged pair.
    ///   * ICMP echo request (type 8) to `W21_GW_IP` -> echo
    ///     reply: eth src/dst swapped, IP src/dst swapped,
    ///     type=0, id/seq/payload echoed, both checksums
    ///     recomputed.
    ///   * UDP datagram to `W21_GW_IP`:`W24_DNS_PORT` carrying a
    ///     well-formed DNS query -> spec-valid DNS response:
    ///     ID echoed, question verbatim, one A answer
    ///     (`W24_DNS_ADDR`); non-A QTYPEs an honest ANCOUNT-0
    ///     answer (w24-dns-udp).
    fn end_tx_frame(&mut self) {
        let mut ans = [0u8; 256];
        let mut ans_len = 0usize;
        let mut is_arp = false;
        {
            let f = &self.tx_frame[..self.tx_frame_len];
            if f.len() >= 42
                && u16::from_be_bytes([f[12], f[13]]) == 0x0806
                && u16::from_be_bytes([f[14], f[15]]) == 0x0001
                && u16::from_be_bytes([f[16], f[17]]) == 0x0800
                && f[18] == 6
                && f[19] == 4
                && u16::from_be_bytes([f[20], f[21]]) == 0x0001
                && f[38..42] == W21_GW_IP
            {
                // ARP solicitation for the staged gateway.
                self.arp_seen += 1;
                if self.arp_seen <= 8 {
                    print("[vmm_smoke] w21 arp sol sha=");
                    for b in f[22..28].iter() {
                        print_hex(u64::from(*b));
                    }
                    print(" spa=");
                    for b in f[28..32].iter() {
                        print_hex(u64::from(*b));
                    }
                    print("\n");
                }
                // The reply is `W15_RX_FRAME`'s gateway-answer
                // shape with this solicitor swapped in — dst/tha
                // the solicitor's MAC, tpa its protocol addr.
                // (The request's htype/ptype/hlen/plen/op and the
                // 10.0.2.2 target are the predicate's own gates,
                // so the template's fields already match it.)
                let mut a = W15_RX_FRAME;
                a[0..6].copy_from_slice(&f[6..12]); // dst = solicitor
                a[32..38].copy_from_slice(&f[6..12]); // tha = solicitor
                a[38..42].copy_from_slice(&f[28..32]); // tpa = solicitor ip
                ans[..42].copy_from_slice(&a);
                ans_len = 42;
                is_arp = true;
            } else if f.len() >= 34
                && u16::from_be_bytes([f[12], f[13]]) == 0x0800
                && f[14] >> 4 == 4
                && f[23] == 1
                && f[30..34] == W21_GW_IP
            {
                let ihl = usize::from(f[14] & 0x0f) * 4;
                let icmp_at = 14 + ihl;
                if f.len() >= icmp_at + 8 && f[icmp_at] == 8 && f.len() <= ans.len() {
                    // ICMP echo request to the staged gateway.
                    self.icmp_seen += 1;
                    if self.icmp_seen <= 8 {
                        print("[vmm_smoke] w21 icmp req spa=");
                        for b in f[26..30].iter() {
                            print_hex(u64::from(*b));
                        }
                        print(" len=");
                        print_u64(f.len() as u64);
                        print("\n");
                    }
                    let n = f.len();
                    ans[..n].copy_from_slice(&f[..n]);
                    ans[0..6].copy_from_slice(&f[6..12]); // dst = guest MAC
                    ans[6..12].copy_from_slice(&W21_GW_MAC); // src = gateway
                    // IP: swap addrs, fresh ttl, recompute csum.
                    ans[26..30].copy_from_slice(&W21_GW_IP); // src = 10.0.2.2
                    ans[30..34].copy_from_slice(&f[26..30]); // dst = requester
                    ans[22] = 64;
                    ans[24] = 0;
                    ans[25] = 0;
                    let cs = w21_cksum(&ans[14..icmp_at]);
                    ans[24..26].copy_from_slice(&cs.to_be_bytes());
                    // ICMP: type 8 -> 0 (echo reply), recompute csum.
                    ans[icmp_at] = 0;
                    ans[icmp_at + 2] = 0;
                    ans[icmp_at + 3] = 0;
                    let cs = w21_cksum(&ans[icmp_at..n]);
                    ans[icmp_at + 2..icmp_at + 4].copy_from_slice(&cs.to_be_bytes());
                    ans_len = n;
                }
            } else if f.len() >= 34
                && u16::from_be_bytes([f[12], f[13]]) == 0x0800
                && f[14] >> 4 == 4
                && f[23] == 6
                && f[30..34] == W21_GW_IP
            {
                // W23 (tcp-handshake): the first real TCP
                // session -- the wire answers as a faithful
                // SYNTHESIZED peer on `W23_SVC_PORT`. Every
                // stage below names itself in the census:
                // SYN -> SYN-ACK, completing ACK -> established,
                // data -> ACK + staged reply, FIN -> FIN|ACK,
                // the final ACK -> closed. In-order delivery
                // only -- out-of-order segments beyond the live
                // seq edge are the lane's named bound.
                let ihl = usize::from(f[14] & 0x0f) * 4;
                let iptot = usize::from(u16::from_be_bytes([f[16], f[17]]));
                let t = 14 + ihl;
                let seg_end = 14 + iptot;
                if ihl >= 20 && iptot >= ihl + 20 && seg_end <= f.len() {
                    let sport = u16::from_be_bytes([f[t], f[t + 1]]);
                    let dport = u16::from_be_bytes([f[t + 2], f[t + 3]]);
                    if dport == W23_SVC_PORT {
                        let seq = u32::from_be_bytes([f[t + 4], f[t + 5], f[t + 6], f[t + 7]]);
                        let ackn = u32::from_be_bytes([f[t + 8], f[t + 9], f[t + 10], f[t + 11]]);
                        let doff = usize::from(f[t + 12] >> 4) * 4;
                        let flags = f[t + 13];
                        let gip = [f[26], f[27], f[28], f[29]];
                        let mut gmac = [0u8; 6];
                        gmac.copy_from_slice(&f[6..12]);
                        let plen = seg_end.saturating_sub(t + doff);
                        if doff < 20 || t + doff > seg_end {
                            self.tcp_unx += 1;
                        } else if w23_tcp_cksum(&gip, &W21_GW_IP, &f[t..seg_end]) != 0 {
                            // A real peer drops bad-checksum
                            // segments silently -- counted,
                            // never answered.
                            self.tcp_ckb += 1;
                            if self.tcp_ckb <= 4 {
                                print("[vmm_smoke] w23 tcp ckbad seq=");
                                print_hex(u64::from(seq));
                                print("\n");
                            }
                        } else if flags & W23_SYN != 0 && flags & W23_ACK == 0 && self.tcp_st <= 1 {
                            // The SYN (initial or retransmitted
                            // in syn_rcvd): (re)learn the guest
                            // endpoint and (re)stage the peer's
                            // SYN-ACK -- seq the wire's own ISN,
                            // ack the guest's seq + 1. Its tx
                            // bytes print verbatim, bounded.
                            //
                            // F-W24MC-REV-1 (corr-w24-multi-conn):
                            // st==0 with tcp_syn != 0 is a
                            // recycled listen -- st returns to 0
                            // only through the RST arm and only
                            // after a SYN was already served, so
                            // the dead incarnation retires at
                            // this re-listen (the one site the
                            // model still consults its ISN slot
                            // in). `cls` therefore counts every
                            // retirement -- the confirmed close
                            // at st==3->4 OR the RST-recycle --
                            // and the derivation below draws the
                            // same closes+recycles+1 stream the
                            // st==4 arm serves: the first
                            // incarnation still gets the base
                            // ISN, every later one a fresh seq
                            // space that never aliases a served
                            // session's.
                            if self.tcp_st == 0 && self.tcp_syn != 0 {
                                self.tcp_cls += 1;
                            }
                            let isn = W23_ISN.wrapping_add(if self.tcp_cls == 0 {
                                0
                            } else {
                                (self.tcp_cls as u32).wrapping_add(1) << 12
                            });
                            self.tcp_syn += 1;
                            self.tcp_lport = sport;
                            self.tcp_gip = gip;
                            self.tcp_gnxt = seq.wrapping_add(1);
                            self.tcp_wnxt = isn.wrapping_add(1);
                            self.tcp_st = 1;
                            if self.tcp_syn <= 4 {
                                print("[vmm_smoke] w23 tcp syn seg=");
                                for b in f[..f.len().min(60)].iter() {
                                    print_hex(u64::from(*b));
                                }
                                print("\n");
                                print("[vmm_smoke] w23 tcp syn sport=");
                                print_u64(u64::from(sport));
                                print(" seq=");
                                print_hex(u64::from(seq));
                                print("\n");
                            }
                            let mut p = [0u8; 256];
                            let n = w23_tcp_seg(
                                &gmac,
                                &gip,
                                sport,
                                isn,
                                self.tcp_gnxt,
                                W23_SYN | W23_ACK,
                                true,
                                &[],
                                &mut p,
                            );
                            if self.pend_n < self.pend.len() {
                                self.pend[self.pend_n][..n].copy_from_slice(&p[..n]);
                                self.pend_len[self.pend_n] = n;
                                self.pend_n += 1;
                                self.tcp_sya += 1;
                                if self.tcp_sya <= 4 {
                                    print("[vmm_smoke] w23 tcp synack seq=");
                                    print_hex(u64::from(isn));
                                    print(" ack=");
                                    print_hex(u64::from(self.tcp_gnxt));
                                    print(" staged\n");
                                }
                            } else {
                                self.pend_drop += 1;
                            }
                        } else if flags & W23_SYN != 0 && flags & W23_ACK == 0 && self.tcp_st == 4 {
                            // W24-MC (multi-conn): the :7
                            // listener re-opens after `closed`
                            // -- a real peer's accept queue does
                            // not die with a session. Mirrors
                            // the :80 arm's re-listen (st==0||4
                            // there): the next session gets its
                            // own ISN offset (session index =
                            // confirmed closes + 1) so seq
                            // numbers never alias across
                            // connections. One tracked session
                            // per service stands -- concurrent
                            // means :7 live WHILE :80 is live.
                            //
                            // F-W24MC-REV-2 (corr-w24-multi-conn):
                            // a SYN repeating the just-closed
                            // conn's exact endpoint is the stale
                            // retransmit silicon's TIME_WAIT
                            // absorbs -- it must not re-open a
                            // phantom session on the dead seq
                            // space, so the model counts it as
                            // the duplicate segment it is and
                            // stages nothing. Only a NEW tuple
                            // re-listens (the guest's next
                            // ephemeral sport), which is the
                            // same discrimination the serving
                            // arm's endpoint match keeps.
                            let stale_tw = sport == self.tcp_lport
                                && gip == self.tcp_gip;
                            if stale_tw {
                                self.tcp_dup += 1;
                                if self.tcp_dup <= 8 {
                                    print("[vmm_smoke] w23 tcp dup seq=");
                                    print_hex(u64::from(seq));
                                    print("\n");
                                }
                            }
                            if !stale_tw {
                            self.tcp_syn += 1;
                            self.tcp_lport = sport;
                            self.tcp_gip = gip;
                            self.tcp_gnxt = seq.wrapping_add(1);
                            let isn =
                                W23_ISN.wrapping_add((self.tcp_cls as u32).wrapping_add(1) << 12);
                            self.tcp_wnxt = isn.wrapping_add(1);
                            self.tcp_st = 1;
                            if self.tcp_syn <= 4 {
                                print("[vmm_smoke] w23 tcp syn seg=");
                                for b in f[..f.len().min(60)].iter() {
                                    print_hex(u64::from(*b));
                                }
                                print("\n");
                                print("[vmm_smoke] w23 tcp syn sport=");
                                print_u64(u64::from(sport));
                                print(" seq=");
                                print_hex(u64::from(seq));
                                print(" conn=");
                                print_u64(self.tcp_cls + 1);
                                print("\n");
                            }
                            let mut p = [0u8; 256];
                            let n = w23_tcp_seg(
                                &gmac,
                                &gip,
                                sport,
                                isn,
                                self.tcp_gnxt,
                                W23_SYN | W23_ACK,
                                true,
                                &[],
                                &mut p,
                            );
                            if self.pend_n < self.pend.len() {
                                self.pend[self.pend_n][..n].copy_from_slice(&p[..n]);
                                self.pend_len[self.pend_n] = n;
                                self.pend_n += 1;
                                self.tcp_sya += 1;
                                if self.tcp_sya <= 4 {
                                    print("[vmm_smoke] w23 tcp synack seq=");
                                    print_hex(u64::from(isn));
                                    print(" ack=");
                                    print_hex(u64::from(self.tcp_gnxt));
                                    print(" staged\n");
                                }
                            } else {
                                self.pend_drop += 1;
                            }
                            }
                        } else if flags & W23_RST != 0 {
                            // The guest's reset -- the session
                            // falls back to listen.
                            self.tcp_rst += 1;
                            self.tcp_st = 0;
                            if self.tcp_rst <= 4 {
                                print("[vmm_smoke] w23 tcp rst\n");
                            }
                        } else if self.tcp_st >= 1 && sport == self.tcp_lport && gip == self.tcp_gip
                        {
                            if seq == self.tcp_gnxt {
                                if self.tcp_st == 1 {
                                    // The completing ACK of
                                    // the 3-way handshake.
                                    if flags & W23_ACK != 0 && ackn == self.tcp_wnxt {
                                        self.tcp_st = 2;
                                        self.tcp_est += 1;
                                        if self.tcp_est <= 4 {
                                            print("[vmm_smoke] w23 tcp estab seq=");
                                            print_hex(u64::from(seq));
                                            print(" ack=");
                                            print_hex(u64::from(ackn));
                                            print("\n");
                                        }
                                    } else {
                                        self.tcp_unx += 1;
                                    }
                                } else if self.tcp_st == 2 {
                                    if plen > 0 {
                                        // A data segment -- the
                                        // guest's send() bytes
                                        // drained to the wire:
                                        // ACK the live edge and
                                        // push the staged reply
                                        // the guest recv()s.
                                        self.tcp_dtx += 1;
                                        if self.tcp_dtx <= 8 {
                                            print("[vmm_smoke] w23 tcp data n=");
                                            print_u64(plen as u64);
                                            print(" seq=");
                                            print_hex(u64::from(seq));
                                            print("\n");
                                        }
                                        self.tcp_gnxt = self.tcp_gnxt.wrapping_add(plen as u32);
                                        let mut p = [0u8; 256];
                                        let n = w23_tcp_seg(
                                            &gmac,
                                            &gip,
                                            sport,
                                            self.tcp_wnxt,
                                            self.tcp_gnxt,
                                            W23_ACK,
                                            false,
                                            &[],
                                            &mut p,
                                        );
                                        if self.pend_n < self.pend.len() {
                                            self.pend[self.pend_n][..n].copy_from_slice(&p[..n]);
                                            self.pend_len[self.pend_n] = n;
                                            self.pend_n += 1;
                                            self.tcp_aks += 1;
                                            if self.tcp_aks <= 8 {
                                                print("[vmm_smoke] w23 tcp ack staged\n");
                                            }
                                        } else {
                                            self.pend_drop += 1;
                                        }
                                        if flags & W23_FIN == 0 {
                                            let mut p = [0u8; 256];
                                            let n = w23_tcp_seg(
                                                &gmac,
                                                &gip,
                                                sport,
                                                self.tcp_wnxt,
                                                self.tcp_gnxt,
                                                W23_PSH | W23_ACK,
                                                false,
                                                W23_REPLY,
                                                &mut p,
                                            );
                                            if self.pend_n < self.pend.len() {
                                                self.pend[self.pend_n][..n]
                                                    .copy_from_slice(&p[..n]);
                                                self.pend_len[self.pend_n] = n;
                                                self.pend_n += 1;
                                                self.tcp_rpl += 1;
                                                if self.tcp_rpl <= 4 {
                                                    print("[vmm_smoke] w23 tcp reply n=");
                                                    print_u64(W23_REPLY.len() as u64);
                                                    print(" staged\n");
                                                }
                                            } else {
                                                self.pend_drop += 1;
                                            }
                                            self.tcp_wnxt =
                                                self.tcp_wnxt.wrapping_add(W23_REPLY.len() as u32);
                                        }
                                    }
                                    if flags & W23_FIN != 0 {
                                        // Orderly close --
                                        // the guest's FIN: the
                                        // peer answers ACK-of-
                                        // FIN + its own FIN in
                                        // one FIN|ACK segment.
                                        self.tcp_fin += 1;
                                        if self.tcp_fin <= 4 {
                                            print("[vmm_smoke] w23 tcp fin seq=");
                                            print_hex(u64::from(seq));
                                            print("\n");
                                        }
                                        self.tcp_gnxt = self.tcp_gnxt.wrapping_add(1);
                                        let mut p = [0u8; 256];
                                        let n = w23_tcp_seg(
                                            &gmac,
                                            &gip,
                                            sport,
                                            self.tcp_wnxt,
                                            self.tcp_gnxt,
                                            W23_FIN | W23_ACK,
                                            false,
                                            &[],
                                            &mut p,
                                        );
                                        if self.pend_n < self.pend.len() {
                                            self.pend[self.pend_n][..n].copy_from_slice(&p[..n]);
                                            self.pend_len[self.pend_n] = n;
                                            self.pend_n += 1;
                                            self.tcp_fna += 1;
                                            if self.tcp_fna <= 4 {
                                                print("[vmm_smoke] w23 tcp finack staged\n");
                                            }
                                        } else {
                                            self.pend_drop += 1;
                                        }
                                        self.tcp_wnxt = self.tcp_wnxt.wrapping_add(1);
                                        self.tcp_st = 3;
                                    }
                                    // a pure ACK needs no
                                    // answer -- the session just
                                    // stays established.
                                } else if self.tcp_st == 3 {
                                    // last_ack -- the final ACK
                                    // of the orderly close.
                                    if flags & W23_ACK != 0
                                        && ackn == self.tcp_wnxt
                                        && plen == 0
                                        && flags & W23_FIN == 0
                                    {
                                        self.tcp_st = 4;
                                        self.tcp_cls += 1;
                                        if self.tcp_cls <= 4 {
                                            print("[vmm_smoke] w23 tcp closed\n");
                                        }
                                    } else {
                                        self.tcp_unx += 1;
                                    }
                                } else {
                                    self.tcp_unx += 1;
                                }
                            } else if seq.wrapping_sub(self.tcp_gnxt) > 0x8000_0000 {
                                // seq below the live edge --
                                // already-acked bytes (or the
                                // FIN) retransmitted: a real
                                // peer re-ACKs the edge; in
                                // last_ack it re-offers the FIN.
                                self.tcp_dup += 1;
                                if self.tcp_dup <= 8 {
                                    print("[vmm_smoke] w23 tcp dup seq=");
                                    print_hex(u64::from(seq));
                                    print("\n");
                                }
                                let mut p = [0u8; 256];
                                let n = if self.tcp_st == 3 {
                                    w23_tcp_seg(
                                        &gmac,
                                        &gip,
                                        sport,
                                        self.tcp_wnxt.wrapping_sub(1),
                                        self.tcp_gnxt,
                                        W23_FIN | W23_ACK,
                                        false,
                                        &[],
                                        &mut p,
                                    )
                                } else {
                                    w23_tcp_seg(
                                        &gmac,
                                        &gip,
                                        sport,
                                        self.tcp_wnxt,
                                        self.tcp_gnxt,
                                        W23_ACK,
                                        false,
                                        &[],
                                        &mut p,
                                    )
                                };
                                if self.pend_n < self.pend.len() {
                                    self.pend[self.pend_n][..n].copy_from_slice(&p[..n]);
                                    self.pend_len[self.pend_n] = n;
                                    self.pend_n += 1;
                                    self.tcp_aks += 1;
                                } else {
                                    self.pend_drop += 1;
                                }
                            } else {
                                // Beyond the live edge --
                                // out-of-order reassembly is the
                                // named bound, counted honest.
                                self.tcp_unx += 1;
                                if self.tcp_unx <= 8 {
                                    print("[vmm_smoke] w23 tcp unx st=");
                                    print_u64(u64::from(self.tcp_st));
                                    print(" seq=");
                                    print_hex(u64::from(seq));
                                    print("\n");
                                }
                            }
                        } else {
                            // A segment on the served port with
                            // no live session (stray SYN in
                            // established, an unknown endpoint).
                            self.tcp_unx += 1;
                            if self.tcp_unx <= 8 {
                                print("[vmm_smoke] w23 tcp unx st=");
                                print_u64(u64::from(self.tcp_st));
                                print(" seq=");
                                print_hex(u64::from(seq));
                                print("\n");
                            }
                        }
                    } else if dport == W24_HTTP_PORT {
                        // W24 (http-fetch): the guest's first
                        // real HTTP exchange -- a bounded SECOND
                        // tracked connection on
                        // `W24_HTTP_PORT`, fully parallel to the
                        // :7 peer (own endpoint + seq edges + own
                        // ledger): SYN -> SYN-ACK, completing ACK
                        // -> serving, the GET request -> ACK +
                        // the staged HTTP/1.0 response split
                        // across segments + FIN|ACK (the
                        // server-initiated close), the guest's
                        // FIN -> ACK -> closed. In-order only --
                        // out-of-order is the named bound.
                        let seq = u32::from_be_bytes([f[t + 4], f[t + 5], f[t + 6], f[t + 7]]);
                        let ackn = u32::from_be_bytes([f[t + 8], f[t + 9], f[t + 10], f[t + 11]]);
                        let doff = usize::from(f[t + 12] >> 4) * 4;
                        let flags = f[t + 13];
                        let gip = [f[26], f[27], f[28], f[29]];
                        let mut gmac = [0u8; 6];
                        gmac.copy_from_slice(&f[6..12]);
                        let plen = seg_end.saturating_sub(t + doff);
                        if doff < 20 || t + doff > seg_end {
                            self.http_unx += 1;
                        } else if w23_tcp_cksum(&gip, &W21_GW_IP, &f[t..seg_end]) != 0 {
                            // Same doctrine as :7 -- a real peer
                            // drops bad-checksum segments
                            // silently; counted, never answered.
                            self.http_ckb += 1;
                            if self.http_ckb <= 4 {
                                print("[vmm_smoke] w24 http ckbad seq=");
                                print_hex(u64::from(seq));
                                print("\n");
                            }
                        } else if flags & W23_SYN != 0 && flags & W23_ACK == 0
                            && (self.http_st == 0 || self.http_st == 4
                                || (self.http_st == 1 && sport == self.http_lport
                                    && gip == self.http_gip))
                        {
                            // A SYN opens the next session from
                            // listen or closed, or re-stages for
                            // the in-flight handshake's own
                            // endpoint (a retransmit). A foreign
                            // SYN while a :80 session is live is
                            // the named bound below -- one
                            // tracked session per service.
                            self.http_syn += 1;
                            if self.http_st == 0 || self.http_st == 4 {
                                self.http_conn += 1;
                            }
                            self.http_lport = sport;
                            self.http_gip = gip;
                            self.http_gnxt = seq.wrapping_add(1);
                            let isn = W24_ISN
                                .wrapping_add((self.http_conn as u32) << 12);
                            self.http_wnxt = isn.wrapping_add(1);
                            self.http_st = 1;
                            if self.http_syn <= 4 {
                                print("[vmm_smoke] w24 http syn seg=");
                                for b in f[..f.len().min(60)].iter() {
                                    print_hex(u64::from(*b));
                                }
                                print("\n");
                                print("[vmm_smoke] w24 http syn sport=");
                                print_u64(u64::from(sport));
                                print(" seq=");
                                print_hex(u64::from(seq));
                                print(" conn=");
                                print_u64(self.http_conn);
                                print("\n");
                            }
                            let mut p = [0u8; 256];
                            let n = w24_tcp_seg(
                                &gmac,
                                &gip,
                                sport,
                                isn,
                                self.http_gnxt,
                                W23_SYN | W23_ACK,
                                true,
                                &[],
                                &mut p,
                            );
                            if self.pend_n < self.pend.len() {
                                self.pend[self.pend_n][..n].copy_from_slice(&p[..n]);
                                self.pend_len[self.pend_n] = n;
                                self.pend_n += 1;
                                self.http_sya += 1;
                                if self.http_sya <= 4 {
                                    print("[vmm_smoke] w24 http synack seq=");
                                    print_hex(u64::from(isn));
                                    print(" ack=");
                                    print_hex(u64::from(self.http_gnxt));
                                    print(" staged\n");
                                }
                            } else {
                                self.pend_drop += 1;
                            }
                        } else if flags & W23_RST != 0 {
                            // The guest's reset -- back to
                            // listen.
                            self.http_rst += 1;
                            self.http_st = 0;
                            if self.http_rst <= 4 {
                                print("[vmm_smoke] w24 http rst\n");
                            }
                        } else if self.http_st >= 1
                            && sport == self.http_lport
                            && gip == self.http_gip
                        {
                            if seq == self.http_gnxt {
                                if self.http_st == 1 {
                                    // The completing ACK of the
                                    // handshake.
                                    if flags & W23_ACK != 0 && ackn == self.http_wnxt {
                                        self.http_st = 2;
                                        self.http_est += 1;
                                        if self.http_est <= 4 {
                                            print("[vmm_smoke] w24 http estab seq=");
                                            print_hex(u64::from(seq));
                                            print(" ack=");
                                            print_hex(u64::from(ackn));
                                            print("\n");
                                        }
                                    } else {
                                        self.http_unx += 1;
                                    }
                                }
                                // Not `else if`: a segment that
                                // just completed the handshake
                                // flows through the serving walk
                                // in the same pass -- a FIN (or
                                // payload) riding the completing
                                // ACK is consumed by the st==2
                                // arms below instead of going
                                // unconsumed and stranding the
                                // guest's next segment beyond
                                // the live edge -> hux (the
                                // F-W24HF-REV-7 corner).
                                if self.http_st == 2 {
                                    if plen > 0 && self.bulk_on {
                                        // W25 (tcp-bulk):
                                        // pipelined guest data
                                        // while the bulk body is
                                        // still streaming -- a
                                        // real peer consumes the
                                        // bytes at the live edge
                                        // and counts them
                                        // unexpected mid-stream.
                                        self.http_gnxt = self
                                            .http_gnxt
                                            .wrapping_add(plen as u32);
                                        self.http_unx += 1;
                                        if self.http_unx <= 8 {
                                            print("[vmm_smoke] w24 http unx st=");
                                            print_u64(u64::from(self.http_st));
                                            print(" seq=");
                                            print_hex(u64::from(seq));
                                            print("\n");
                                        }
                                    } else if plen > 0
                                        && w25_bulk_request(&f[t + doff..seg_end])
                                    {
                                        // W25 (tcp-bulk): the bulk
                                        // request -- counted on the
                                        // same request ledger, then
                                        // the stream arms. The
                                        // request bytes consume the
                                        // live edge only: a FIN
                                        // riding this segment is
                                        // left to the fin-only arm
                                        // below (one consume site,
                                        // honest early-abort).
                                        self.http_req += 1;
                                        if self.http_req <= 8 {
                                            print("[vmm_smoke] w24 http req n=");
                                            print_u64(plen as u64);
                                            print(" seq=");
                                            print_hex(u64::from(seq));
                                            print("\n");
                                        }
                                        self.http_gnxt = self
                                            .http_gnxt
                                            .wrapping_add(plen as u32);
                                        print("[vmm_smoke] w25 bulk req n=");
                                        print_u64(plen as u64);
                                        print(" seq=");
                                        print_hex(u64::from(seq));
                                        print("\n");
                                        // Arm the stream: the
                                        // learned endpoint lets
                                        // the pump run from the
                                        // drain path; the ledger
                                        // re-zeros so a later
                                        // `GET /w25` re-serves a
                                        // fresh stream.
                                        self.bulk_on = true;
                                        self.bulk_fin = false;
                                        self.bulk_off = 0;
                                        self.bulk_gmac = gmac;
                                        self.bulk_gip = gip;
                                        self.bulk_lport = sport;
                                        self.bsg = 0;
                                        self.bby = 0;
                                        self.bos = 0;
                                        self.brt = 0;
                                        self.bak = 0;
                                        self.bsum = W25_FNV_OFF;
                                        // The headers segment
                                        // rides the live send edge
                                        // first -- the body follows
                                        // through the pump.
                                        let mut head = [0u8; 128];
                                        let hlen = w25_http_head(&mut head);
                                        let mut p = [0u8; 256];
                                        let n = w24_tcp_seg(
                                            &gmac,
                                            &gip,
                                            sport,
                                            self.http_wnxt,
                                            self.http_gnxt,
                                            W23_PSH | W23_ACK,
                                            false,
                                            &head[..hlen],
                                            &mut p,
                                        );
                                        if self.pend_n < self.pend.len() {
                                            self.pend[self.pend_n][..n]
                                                .copy_from_slice(&p[..n]);
                                            self.pend_len[self.pend_n] = n;
                                            self.pend_n += 1;
                                            self.http_seg += 1;
                                            print("[vmm_smoke] w25 bulk hdr seq=");
                                            print_hex(u64::from(self.http_wnxt));
                                            print(" n=");
                                            print_u64(hlen as u64);
                                            print(" staged\n");
                                        } else {
                                            self.pend_drop += 1;
                                        }
                                        self.http_wnxt = self
                                            .http_wnxt
                                            .wrapping_add(hlen as u32);
                                        self.bulk_edge = self.http_wnxt;
                                    } else if plen > 0 {
                                        // The request segment:
                                        // parse the request line
                                        // -- `GET /w24` earns the
                                        // staged 200; any other
                                        // request an honest 404.
                                        self.http_req += 1;
                                        if self.http_req <= 8 {
                                            print("[vmm_smoke] w24 http req n=");
                                            print_u64(plen as u64);
                                            print(" seq=");
                                            print_hex(u64::from(seq));
                                            print("\n");
                                        }
                                        // Consume the payload
                                        // AND a FIN riding the
                                        // same segment -- one
                                        // ack edge covers both
                                        // (a real peer acks
                                        // data+FIN together).
                                        self.http_gnxt = self
                                            .http_gnxt
                                            .wrapping_add(plen as u32)
                                            .wrapping_add(u32::from(
                                                flags & W23_FIN != 0,
                                            ));
                                        let req = &f[t + doff..seg_end];
                                        let ok = req.starts_with(b"GET ")
                                            && req.len() > 4 + W24_PATH.len()
                                            && &req[4..4 + W24_PATH.len()] == W24_PATH
                                            && (req[4 + W24_PATH.len()] == b' '
                                                || req[4 + W24_PATH.len()] == b'\r');
                                        if !ok {
                                            self.http_bad += 1;
                                        }
                                        if self.http_req <= 8 {
                                            print("[vmm_smoke] w24 http req path=");
                                            print(if ok { "ok" } else { "bad" });
                                            print("\n");
                                        }
                                        // The staged response:
                                        // headers segment, the
                                        // body split in two, then
                                        // the peer's own FIN|ACK
                                        // -- HTTP/1.0's
                                        // server-initiated close.
                                        // Every segment carries
                                        // the live ack edge.
                                        let body: &[u8] =
                                            if ok { W24_BODY } else { &[] };
                                        let mut head = [0u8; 128];
                                        let hlen = w24_http_head(ok, body, &mut head);
                                        let bsplit = body.len() / 2;
                                        let mut pieces: [&[u8]; 3] =
                                            [&head[..hlen], &[], &[]];
                                        if !body.is_empty() {
                                            pieces[1] = &body[..bsplit];
                                            pieces[2] = &body[bsplit..];
                                        }
                                        for (k, piece) in pieces.iter().enumerate() {
                                            if piece.is_empty() && k != 0 {
                                                continue;
                                            }
                                            let mut p = [0u8; 256];
                                            let n = w24_tcp_seg(
                                                &gmac,
                                                &gip,
                                                sport,
                                                self.http_wnxt,
                                                self.http_gnxt,
                                                W23_PSH | W23_ACK,
                                                false,
                                                piece,
                                                &mut p,
                                            );
                                            if self.pend_n < self.pend.len() {
                                                self.pend[self.pend_n][..n]
                                                    .copy_from_slice(&p[..n]);
                                                self.pend_len[self.pend_n] = n;
                                                self.pend_n += 1;
                                                self.http_seg += 1;
                                                if self.http_seg <= 8 {
                                                    print("[vmm_smoke] w24 http seg seq=");
                                                    print_hex(u64::from(self.http_wnxt));
                                                    print(" n=");
                                                    print_u64(piece.len() as u64);
                                                    print(" staged\n");
                                                }
                                            } else {
                                                self.pend_drop += 1;
                                            }
                                            self.http_wnxt = self
                                                .http_wnxt
                                                .wrapping_add(piece.len() as u32);
                                        }
                                        // FIN|ACK closes the
                                        // served response.
                                        let mut p = [0u8; 256];
                                        let n = w24_tcp_seg(
                                            &gmac,
                                            &gip,
                                            sport,
                                            self.http_wnxt,
                                            self.http_gnxt,
                                            W23_FIN | W23_ACK,
                                            false,
                                            &[],
                                            &mut p,
                                        );
                                        if self.pend_n < self.pend.len() {
                                            self.pend[self.pend_n][..n]
                                                .copy_from_slice(&p[..n]);
                                            self.pend_len[self.pend_n] = n;
                                            self.pend_n += 1;
                                            self.http_fna += 1;
                                            if self.http_fna <= 4 {
                                                print("[vmm_smoke] w24 http finack staged\n");
                                            }
                                        } else {
                                            self.pend_drop += 1;
                                        }
                                        self.http_wnxt = self.http_wnxt.wrapping_add(1);
                                        self.http_st = 3;
                                    }
                                    else if plen == 0
                                        && flags & W23_ACK != 0
                                        && flags & W23_FIN == 0
                                    {
                                        // W25 (tcp-bulk): a pure
                                        // ACK at the live edge --
                                        // the guest's sliding ack
                                        // edge advancing while the
                                        // stream flows; the
                                        // ack-driven pacing the
                                        // pump is fed by, counted
                                        // in-window. No payload to
                                        // consume, nothing else
                                        // changes (a non-bulk
                                        // session sees the same
                                        // silent accept).
                                        if self.bulk_on {
                                            self.bak += 1;
                                        }
                                    }
                                    if flags & W23_FIN != 0 && self.http_st == 2 {
                                        // W25 (tcp-bulk): a guest
                                        // FIN mid-stream aborts the
                                        // unsent tail honestly --
                                        // the peer's FIN|ACK closes
                                        // what was served.
                                        self.bulk_on = false;
                                        // A guest FIN with no
                                        // request payload (an
                                        // empty close) -- answer
                                        // ACK-of-FIN + the
                                        // peer's FIN. (A FIN on
                                        // the request segment
                                        // itself was consumed
                                        // above.)
                                        self.http_gnxt =
                                            self.http_gnxt.wrapping_add(1);
                                        let mut p = [0u8; 256];
                                        let n = w24_tcp_seg(
                                            &gmac,
                                            &gip,
                                            sport,
                                            self.http_wnxt,
                                            self.http_gnxt,
                                            W23_FIN | W23_ACK,
                                            false,
                                            &[],
                                            &mut p,
                                        );
                                        if self.pend_n < self.pend.len() {
                                            self.pend[self.pend_n][..n]
                                                .copy_from_slice(&p[..n]);
                                            self.pend_len[self.pend_n] = n;
                                            self.pend_n += 1;
                                            self.http_fna += 1;
                                            if self.http_fna <= 4 {
                                                print("[vmm_smoke] w24 http finack staged\n");
                                            }
                                        } else {
                                            self.pend_drop += 1;
                                        }
                                        self.http_wnxt = self.http_wnxt.wrapping_add(1);
                                        self.http_st = 3;
                                        if self.http_fna <= 8 {
                                            print("[vmm_smoke] w24 http fin seq=");
                                            print_hex(u64::from(seq));
                                            print("\n");
                                        }
                                    }
                                } else if self.http_st == 3 {
                                    // fin_sent -- the guest's
                                    // side of the close: pure
                                    // ACKs of our response/FIN
                                    // are accepted silent; its
                                    // own FIN gets the ACK and
                                    // the session confirms.
                                    if flags & W23_FIN != 0 {
                                        self.http_gnxt =
                                            self.http_gnxt.wrapping_add(1);
                                        let mut p = [0u8; 256];
                                        let n = w24_tcp_seg(
                                            &gmac,
                                            &gip,
                                            sport,
                                            self.http_wnxt,
                                            self.http_gnxt,
                                            W23_ACK,
                                            false,
                                            &[],
                                            &mut p,
                                        );
                                        if self.pend_n < self.pend.len() {
                                            self.pend[self.pend_n][..n]
                                                .copy_from_slice(&p[..n]);
                                            self.pend_len[self.pend_n] = n;
                                            self.pend_n += 1;
                                        } else {
                                            self.pend_drop += 1;
                                        }
                                        self.http_st = 4;
                                        self.http_cls += 1;
                                        if self.http_cls <= 4 {
                                            print("[vmm_smoke] w24 http closed\n");
                                        }
                                    } else if flags & W23_ACK != 0 && plen == 0 {
                                        self.http_ack += 1;
                                        if self.bulk_fin {
                                            // W25 (tcp-bulk): the
                                            // wire drains ungated,
                                            // so the guest's sliding
                                            // ack edge typically
                                            // lands post-FIN here
                                            // rather than mid-stream
                                            // -- same session, same
                                            // ledger. The st==2 arm
                                            // covers the slower-guest
                                            // window.
                                            self.bak += 1;
                                        }
                                    } else {
                                        self.http_unx += 1;
                                    }
                                } else if self.http_st != 1 {
                                    // Any other live state at
                                    // the seq edge it cannot
                                    // serve (st==4 closed). A
                                    // failed completing ACK in
                                    // st==1 already counted its
                                    // own unx above.
                                    self.http_unx += 1;
                                }
                            } else if seq.wrapping_sub(self.http_gnxt) > 0x8000_0000 {
                                // Below the live edge -- a
                                // retransmit of already-acked
                                // bytes: re-ACK the edge; while
                                // our FIN is out, re-offer it.
                                self.http_dup += 1;
                                if self.http_dup <= 8 {
                                    print("[vmm_smoke] w24 http dup seq=");
                                    print_hex(u64::from(seq));
                                    print("\n");
                                }
                                let mut p = [0u8; 256];
                                let n = if self.http_st == 3 {
                                    w24_tcp_seg(
                                        &gmac,
                                        &gip,
                                        sport,
                                        self.http_wnxt.wrapping_sub(1),
                                        self.http_gnxt,
                                        W23_FIN | W23_ACK,
                                        false,
                                        &[],
                                        &mut p,
                                    )
                                } else {
                                    w24_tcp_seg(
                                        &gmac,
                                        &gip,
                                        sport,
                                        self.http_wnxt,
                                        self.http_gnxt,
                                        W23_ACK,
                                        false,
                                        &[],
                                        &mut p,
                                    )
                                };
                                if self.pend_n < self.pend.len() {
                                    self.pend[self.pend_n][..n].copy_from_slice(&p[..n]);
                                    self.pend_len[self.pend_n] = n;
                                    self.pend_n += 1;
                                } else {
                                    self.pend_drop += 1;
                                }
                            } else {
                                // Beyond the live edge -- the
                                // same named bound as :7.
                                self.http_unx += 1;
                                if self.http_unx <= 8 {
                                    print("[vmm_smoke] w24 http unx st=");
                                    print_u64(u64::from(self.http_st));
                                    print(" seq=");
                                    print_hex(u64::from(seq));
                                    print("\n");
                                }
                            }
                        } else {
                            // A segment on the served port with
                            // no live session -- the single-
                            // tracked-session bound, named.
                            self.http_unx += 1;
                            if self.http_unx <= 8 {
                                print("[vmm_smoke] w24 http unx st=");
                                print_u64(u64::from(self.http_st));
                                print(" seq=");
                                print_hex(u64::from(seq));
                                print("\n");
                            }
                        }
                    } else if dport == W25TL_EPH {
                        // W25 (tcp-listen): the guest's side of
                        // the INBOUND session -- segments
                        // addressed to the wire peer's ephemeral
                        // port (the SYNTHESIZED remote client).
                        // The direction is the served arms'
                        // flip: the WIRE's SYN opened this
                        // session (staged on the knock); the
                        // guest's SYN|ACK below is the real
                        // listen path answering -- the guest
                        // stack's syn-recv emitted it, its
                        // accept queue holds the child socket
                        // until the completing ACK lands it.
                        // Then: the request in, the response
                        // out, the guest's FIN -> the peer's
                        // FIN|ACK -> the final ACK -> closed.
                        let seq = u32::from_be_bytes([f[t + 4], f[t + 5], f[t + 6], f[t + 7]]);
                        let ackn = u32::from_be_bytes([f[t + 8], f[t + 9], f[t + 10], f[t + 11]]);
                        let doff = usize::from(f[t + 12] >> 4) * 4;
                        let flags = f[t + 13];
                        let gip = [f[26], f[27], f[28], f[29]];
                        let plen = seg_end.saturating_sub(t + doff);
                        if doff < 20 || t + doff > seg_end {
                            self.lst_unx += 1;
                        } else if w23_tcp_cksum(&gip, &W21_GW_IP, &f[t..seg_end]) != 0 {
                            // Same doctrine as the served arms
                            // -- a real peer drops bad-checksum
                            // segments silently; counted, never
                            // answered.
                            self.lst_ckb += 1;
                            if self.lst_ckb <= 4 {
                                print("[vmm_smoke] w25tl ckbad seq=");
                                print_hex(u64::from(seq));
                                print("\n");
                            }
                        } else if flags & W23_RST != 0 {
                            // The guest's reset -- the listen
                            // socket survives it; the session
                            // falls back to idle.
                            self.lst_rst += 1;
                            self.lst_st = 0;
                            if self.lst_rst <= 4 {
                                print("[vmm_smoke] w25tl rst\n");
                            }
                        } else if flags & W23_SYN != 0
                            && flags & W23_ACK != 0
                            && self.lst_st == 1
                            && sport == self.lst_lport
                            && gip == self.lst_gip
                            && ackn == self.lst_wnxt
                        {
                            // The guest's SYN|ACK -- the lane's
                            // first-half verdict: the real
                            // listen path (the syn-recv socket
                            // the SYN landed) answered with the
                            // ack edge on the staged ISN+1.
                            self.lst_sya += 1;
                            self.lst_gnxt = seq.wrapping_add(1);
                            self.lst_st = 2;
                            if self.lst_sya <= 4 {
                                print("[vmm_smoke] w25tl synack seq=");
                                print_hex(u64::from(seq));
                                print(" ack=");
                                print_hex(u64::from(ackn));
                                // sport -- the SYN|ACK's own
                                // source port (the bound
                                // listener); the observed
                                // segment's dport is the
                                // wire's ephemeral.
                                print(" sport=");
                                print_u64(u64::from(self.lst_lport));
                                print("\n");
                            }
                            // The completing ACK -- its
                            // delivery moves the guest's child
                            // socket onto the accept queue (the
                            // accept() that returns it).
                            let mut p = [0u8; 256];
                            let n = w25tl_tcp_seg(
                                &self.lst_gmac,
                                &self.lst_gip,
                                self.lst_lport,
                                self.lst_wnxt,
                                self.lst_gnxt,
                                W23_ACK,
                                false,
                                &[],
                                &mut p,
                            );
                            if self.pend_n < self.pend.len() {
                                self.pend[self.pend_n][..n].copy_from_slice(&p[..n]);
                                self.pend_len[self.pend_n] = n;
                                self.pend_n += 1;
                                self.lst_est += 1;
                                if self.lst_est <= 4 {
                                    print("[vmm_smoke] w25tl estab seq=");
                                    print_hex(u64::from(self.lst_wnxt));
                                    print(" ack=");
                                    print_hex(u64::from(self.lst_gnxt));
                                    print(" staged\n");
                                }
                            } else {
                                self.pend_drop += 1;
                            }
                            // The request itself -- the
                            // data-in half the accepted socket
                            // recv()s.
                            let mut p = [0u8; 256];
                            let n = w25tl_tcp_seg(
                                &self.lst_gmac,
                                &self.lst_gip,
                                self.lst_lport,
                                self.lst_wnxt,
                                self.lst_gnxt,
                                W23_PSH | W23_ACK,
                                false,
                                W25TL_REQ,
                                &mut p,
                            );
                            if self.pend_n < self.pend.len() {
                                self.pend[self.pend_n][..n].copy_from_slice(&p[..n]);
                                self.pend_len[self.pend_n] = n;
                                self.pend_n += 1;
                                self.lst_rqs += 1;
                                if self.lst_rqs <= 4 {
                                    print("[vmm_smoke] w25tl req n=");
                                    print_u64(W25TL_REQ.len() as u64);
                                    print(" staged\n");
                                }
                            } else {
                                self.pend_drop += 1;
                            }
                            self.lst_wnxt = self
                                .lst_wnxt
                                .wrapping_add(W25TL_REQ.len() as u32);
                        } else if self.lst_st >= 2
                            && sport == self.lst_lport
                            && gip == self.lst_gip
                        {
                            if seq == self.lst_gnxt {
                                if self.lst_st == 2 {
                                    if plen > 0 {
                                        // The guest's response
                                        // bytes drained to the
                                        // wire -- consumed at
                                        // the live edge and
                                        // accumulated for the
                                        // byte-exact `rok`
                                        // verdict at close.
                                        self.lst_drx += 1;
                                        self.lst_rby += plen as u64;
                                        if self.lst_drx <= 8 {
                                            print("[vmm_smoke] w25tl rx n=");
                                            print_u64(plen as u64);
                                            print(" seq=");
                                            print_hex(u64::from(seq));
                                            print("\n");
                                        }
                                        let room =
                                            self.lst_rbuf.len() - self.lst_rlen;
                                        let k = room.min(plen);
                                        self.lst_rbuf[self.lst_rlen
                                            ..self.lst_rlen + k]
                                            .copy_from_slice(
                                                &f[t + doff..t + doff + k],
                                            );
                                        self.lst_rlen += k;
                                        self.lst_gnxt = self
                                            .lst_gnxt
                                            .wrapping_add(plen as u32)
                                            .wrapping_add(u32::from(
                                                flags & W23_FIN != 0,
                                            ));
                                        // ACK the consumed edge.
                                        let mut p = [0u8; 256];
                                        let n = w25tl_tcp_seg(
                                            &self.lst_gmac,
                                            &self.lst_gip,
                                            self.lst_lport,
                                            self.lst_wnxt,
                                            self.lst_gnxt,
                                            W23_ACK,
                                            false,
                                            &[],
                                            &mut p,
                                        );
                                        if self.pend_n < self.pend.len() {
                                            self.pend[self.pend_n][..n]
                                                .copy_from_slice(&p[..n]);
                                            self.pend_len[self.pend_n] = n;
                                            self.pend_n += 1;
                                            self.lst_aks += 1;
                                            if self.lst_aks <= 8 {
                                                print(
                                                    "[vmm_smoke] w25tl ack staged\n",
                                                );
                                            }
                                        } else {
                                            self.pend_drop += 1;
                                        }
                                        if flags & W23_FIN != 0 {
                                            // The guest's close
                                            // riding the data --
                                            // answer ACK-of-FIN +
                                            // the peer's FIN in
                                            // one FIN|ACK.
                                            self.lst_fin += 1;
                                            if self.lst_fin <= 4 {
                                                // The FIN's own
                                                // sequence edge --
                                                // it rides AFTER
                                                // this segment's
                                                // plen data bytes
                                                // (seq is the
                                                // segment start).
                                                print("[vmm_smoke] w25tl fin seq=");
                                                print_hex(u64::from(
                                                    seq.wrapping_add(plen as u32),
                                                ));
                                                print("\n");
                                            }
                                            let mut p = [0u8; 256];
                                            let n = w25tl_tcp_seg(
                                                &self.lst_gmac,
                                                &self.lst_gip,
                                                self.lst_lport,
                                                self.lst_wnxt,
                                                self.lst_gnxt,
                                                W23_FIN | W23_ACK,
                                                false,
                                                &[],
                                                &mut p,
                                            );
                                            if self.pend_n < self.pend.len() {
                                                self.pend[self.pend_n][..n]
                                                    .copy_from_slice(&p[..n]);
                                                self.pend_len[self.pend_n] = n;
                                                self.pend_n += 1;
                                                self.lst_fna += 1;
                                                if self.lst_fna <= 4 {
                                                    print(
                                                        "[vmm_smoke] w25tl finack staged\n",
                                                    );
                                                }
                                            } else {
                                                self.pend_drop += 1;
                                            }
                                            self.lst_wnxt =
                                                self.lst_wnxt.wrapping_add(1);
                                            self.lst_st = 3;
                                        }
                                    } else if flags & W23_FIN != 0 {
                                        // The bare close -- the
                                        // guest's FIN: ACK-of-FIN
                                        // + the peer's FIN in one
                                        // FIN|ACK segment.
                                        self.lst_fin += 1;
                                        if self.lst_fin <= 4 {
                                            print("[vmm_smoke] w25tl fin seq=");
                                            print_hex(u64::from(seq));
                                            print("\n");
                                        }
                                        self.lst_gnxt =
                                            self.lst_gnxt.wrapping_add(1);
                                        let mut p = [0u8; 256];
                                        let n = w25tl_tcp_seg(
                                            &self.lst_gmac,
                                            &self.lst_gip,
                                            self.lst_lport,
                                            self.lst_wnxt,
                                            self.lst_gnxt,
                                            W23_FIN | W23_ACK,
                                            false,
                                            &[],
                                            &mut p,
                                        );
                                        if self.pend_n < self.pend.len() {
                                            self.pend[self.pend_n][..n]
                                                .copy_from_slice(&p[..n]);
                                            self.pend_len[self.pend_n] = n;
                                            self.pend_n += 1;
                                            self.lst_fna += 1;
                                            if self.lst_fna <= 4 {
                                                print(
                                                    "[vmm_smoke] w25tl finack staged\n",
                                                );
                                            }
                                        } else {
                                            self.pend_drop += 1;
                                        }
                                        self.lst_wnxt =
                                            self.lst_wnxt.wrapping_add(1);
                                        self.lst_st = 3;
                                    } else if flags & W23_ACK != 0 {
                                        // A pure ACK -- the
                                        // guest's edge advancing
                                        // (the request's ACK,
                                        // the keepalive edge);
                                        // accepted silent.
                                        self.lst_pak += 1;
                                    } else {
                                        self.lst_unx += 1;
                                    }
                                } else if self.lst_st == 3 {
                                    // last_ack -- the final ACK
                                    // of the orderly close.
                                    if flags & W23_ACK != 0
                                        && ackn == self.lst_wnxt
                                        && plen == 0
                                        && flags & W23_FIN == 0
                                    {
                                        self.lst_st = 4;
                                        self.lst_cls += 1;
                                        // The response verdict
                                        // lands with the close:
                                        // the guest's bytes
                                        // byte-exact == the
                                        // persona's written
                                        // reply.
                                        self.lst_rok = u64::from(
                                            self.lst_rlen == W25TL_RESP.len()
                                                && self.lst_rbuf[..self.lst_rlen]
                                                    == W25TL_RESP[..],
                                        );
                                        if self.lst_cls <= 4 {
                                            print("[vmm_smoke] w25tl closed rok=");
                                            print_u64(self.lst_rok);
                                            print("\n");
                                        }
                                    } else {
                                        self.lst_unx += 1;
                                    }
                                } else {
                                    self.lst_unx += 1;
                                }
                            } else if seq.wrapping_sub(self.lst_gnxt) > 0x8000_0000 {
                                // Below the live edge -- a
                                // retransmit of already-acked
                                // bytes (a late SYN|ACK lands
                                // here too): re-ACK the edge;
                                // while our FIN is out, re-offer
                                // it.
                                self.lst_dup += 1;
                                if self.lst_dup <= 8 {
                                    print("[vmm_smoke] w25tl dup seq=");
                                    print_hex(u64::from(seq));
                                    print("\n");
                                }
                                let mut p = [0u8; 256];
                                let n = if self.lst_st == 3 {
                                    w25tl_tcp_seg(
                                        &self.lst_gmac,
                                        &self.lst_gip,
                                        self.lst_lport,
                                        self.lst_wnxt.wrapping_sub(1),
                                        self.lst_gnxt,
                                        W23_FIN | W23_ACK,
                                        false,
                                        &[],
                                        &mut p,
                                    )
                                } else {
                                    w25tl_tcp_seg(
                                        &self.lst_gmac,
                                        &self.lst_gip,
                                        self.lst_lport,
                                        self.lst_wnxt,
                                        self.lst_gnxt,
                                        W23_ACK,
                                        false,
                                        &[],
                                        &mut p,
                                    )
                                };
                                if self.pend_n < self.pend.len() {
                                    self.pend[self.pend_n][..n].copy_from_slice(&p[..n]);
                                    self.pend_len[self.pend_n] = n;
                                    self.pend_n += 1;
                                    self.lst_aks += 1;
                                } else {
                                    self.pend_drop += 1;
                                }
                            } else {
                                // Beyond the live edge -- the
                                // same named bound as the
                                // served arms.
                                self.lst_unx += 1;
                                if self.lst_unx <= 8 {
                                    print("[vmm_smoke] w25tl unx st=");
                                    print_u64(u64::from(self.lst_st));
                                    print(" seq=");
                                    print_hex(u64::from(seq));
                                    print("\n");
                                }
                            }
                        } else {
                            // A segment on the peer's ephemeral
                            // port with no live session -- the
                            // single-tracked-session bound,
                            // named.
                            self.lst_unx += 1;
                            if self.lst_unx <= 8 {
                                print("[vmm_smoke] w25tl unx st=");
                                print_u64(u64::from(self.lst_st));
                                print(" seq=");
                                print_hex(u64::from(seq));
                                print("\n");
                            }
                        }
                    }
                }
            } else if f.len() >= 34
                && u16::from_be_bytes([f[12], f[13]]) == 0x0800
                && f[14] >> 4 == 4
                && f[23] == 17
                && f[30..34] == W21_GW_IP
            {
                // W24 (dns-udp): the first UDP service -- a real
                // DNS query for the synthesized nameserver's :53.
                // A zero UDP checksum field means none (RFC 768);
                // nonzero must fold to zero. Only datagrams on
                // `W24_DNS_PORT` parse as DNS -- other UDP still
                // answers nothing (the :9 send probes stay silent
                // by design). The question's stored name field
                // ends at a 0 byte or the second byte of a 0xC0
                // pointer; label bytes >= 0x40 (except a pointer)
                // or a run past the datagram end are malformed.
                // QTYPE A stages the staged-A answer; anything
                // else stages an honest ANCOUNT-0 answer. A
                // question too large for the wire's packet shape
                // is the arm's own named bound (dns_b).
                let ihl = usize::from(f[14] & 0x0f) * 4;
                let iptot = usize::from(u16::from_be_bytes([f[16], f[17]]));
                let t = 14 + ihl;
                let seg_end = 14 + iptot;
                if ihl >= 20 && iptot >= ihl + 8 && seg_end <= f.len() {
                    let ulen = usize::from(u16::from_be_bytes([f[t + 4], f[t + 5]]));
                    let dport = u16::from_be_bytes([f[t + 2], f[t + 3]]);
                    if ulen >= 8 && t + ulen <= seg_end && dport == W24_DNS_PORT {
                        let sport = u16::from_be_bytes([f[t], f[t + 1]]);
                        let csum = u16::from_be_bytes([f[t + 6], f[t + 7]]);
                        let gip = [f[26], f[27], f[28], f[29]];
                        let mut gmac = [0u8; 6];
                        gmac.copy_from_slice(&f[6..12]);
                        let m = &f[t + 8..t + ulen];
                        if csum != 0 && w24_udp_cksum(&gip, &W21_GW_IP, &f[t..t + ulen]) != 0 {
                            self.dns_k += 1;
                            if self.dns_k <= 4 {
                                print("[vmm_smoke] w24 dns ckbad\n");
                            }
                        } else if m.len() >= 12 {
                            let qd = u16::from_be_bytes([m[4], m[5]]);
                            // Walk the question's stored name
                            // field: labels < 0x40 end at a 0
                            // byte; a 0xC0 pointer ends the field
                            // on its second byte; anything else
                            // is malformed.
                            let mut n = 12usize;
                            let mut name_end = 0usize;
                            while n < m.len() {
                                let l = usize::from(m[n]);
                                if l == 0 {
                                    name_end = n + 1;
                                    break;
                                }
                                if l & 0xc0 == 0xc0 {
                                    name_end = n + 2;
                                    break;
                                }
                                if l & 0xc0 != 0 || n + 1 + l > m.len() {
                                    break;
                                }
                                n += 1 + l;
                            }
                            let qend = name_end + 4;
                            if qd >= 1 && name_end != 0 && qend <= m.len() && qend <= 198 {
                                let qtype = u16::from_be_bytes([m[name_end], m[name_end + 1]]);
                                self.dns_q += 1;
                                if self.dns_q <= 8 {
                                    print("[vmm_smoke] w24 dns qry id=");
                                    print_hex(u64::from(u16::from_be_bytes([m[0], m[1]])));
                                    print(" sport=");
                                    print_u64(u64::from(sport));
                                    print(" qtype=");
                                    print_u64(u64::from(qtype));
                                    print(" name=");
                                    let mut w = 12usize;
                                    let mut nm = [0u8; 128];
                                    let mut nl = 0usize;
                                    while w < name_end && nl + 1 < nm.len() {
                                        let l = usize::from(m[w]);
                                        if l == 0 || l & 0xc0 == 0xc0 {
                                            break;
                                        }
                                        if w != 12 {
                                            nm[nl] = b'.';
                                            nl += 1;
                                        }
                                        let r = l.min(nm.len() - nl).min(m.len() - w - 1);
                                        nm[nl..nl + r].copy_from_slice(&m[w + 1..w + 1 + r]);
                                        nl += r;
                                        w += 1 + l;
                                    }
                                    if let Ok(s) = core::str::from_utf8(&nm[..nl]) {
                                        print(s);
                                    }
                                    print("\n");
                                }
                                let answer = qtype == 1;
                                let mut p = [0u8; 256];
                                let np = w24_dns_pkt(&gmac, &gip, sport, m, qend, answer, &mut p);
                                if self.pend_n < self.pend.len() {
                                    self.pend[self.pend_n][..np].copy_from_slice(&p[..np]);
                                    self.pend_len[self.pend_n] = np;
                                    self.pend_n += 1;
                                    if answer {
                                        self.dns_a += 1;
                                        if self.dns_a <= 4 {
                                            print("[vmm_smoke] w24 dns ans staged\n");
                                        }
                                    } else {
                                        self.dns_o += 1;
                                        if self.dns_o <= 4 {
                                            print("[vmm_smoke] w24 dns nil staged\n");
                                        }
                                    }
                                } else {
                                    self.pend_drop += 1;
                                }
                            } else {
                                self.dns_b += 1;
                                if self.dns_b <= 4 {
                                    print("[vmm_smoke] w24 dns badq\n");
                                }
                            }
                        } else {
                            self.dns_b += 1;
                            if self.dns_b <= 4 {
                                print("[vmm_smoke] w24 dns badq\n");
                            }
                        }
                    }
                    // W25 (tcp-listen): the rendezvous knock --
                    // the guest's listen announcement, a UDP
                    // datagram on `W25TL_KNOCK` whose payload is
                    // `W25TL` + the bound port BE16. The peer's
                    // SYN is staged ON THIS OBSERVED FRAME --
                    // never by time (the answer-on-demand
                    // doctrine) -- so the session's causal order
                    // is the guest's own: bind+listen first,
                    // the SYN second.
                    if ulen >= 8 && t + ulen <= seg_end && dport == W25TL_KNOCK {
                        let csum = u16::from_be_bytes([f[t + 6], f[t + 7]]);
                        let gip = [f[26], f[27], f[28], f[29]];
                        let mut gmac = [0u8; 6];
                        gmac.copy_from_slice(&f[6..12]);
                        let m = &f[t + 8..t + ulen];
                        if csum != 0
                            && w24_udp_cksum(&gip, &W21_GW_IP, &f[t..t + ulen]) != 0
                        {
                            self.lst_ckb += 1;
                            if self.lst_ckb <= 4 {
                                print("[vmm_smoke] w25tl knock ckbad\n");
                            }
                        } else if m.len() >= 7 && &m[..5] == b"W25TL" {
                            let lport = u16::from_be_bytes([m[5], m[6]]);
                            self.lst_knk += 1;
                            // A fresh rendezvous -- from idle
                            // or after close, the next session
                            // gets its own ISN; a repeat knock
                            // for the in-flight endpoint is the
                            // guest's retransmit, re-served.
                            let fresh = self.lst_st == 0 || self.lst_st == 4;
                            let live = self.lst_st == 1
                                && lport == self.lst_lport
                                && gip == self.lst_gip;
                            if fresh {
                                self.lst_conn += 1;
                            }
                            if fresh || live {
                                self.lst_gip = gip;
                                self.lst_gmac = gmac;
                                self.lst_lport = lport;
                                self.lst_gnxt = 0;
                                self.lst_rlen = 0;
                                self.lst_rok = 0;
                                let isn = W25TL_ISN
                                    .wrapping_add((self.lst_conn as u32) << 12);
                                self.lst_wnxt = isn.wrapping_add(1);
                                self.lst_st = 1;
                                if self.lst_knk <= 4 {
                                    print("[vmm_smoke] w25tl knock lport=");
                                    print_u64(u64::from(lport));
                                    print(" conn=");
                                    print_u64(self.lst_conn);
                                    print("\n");
                                }
                                let mut p = [0u8; 256];
                                let n = w25tl_tcp_seg(
                                    &gmac,
                                    &gip,
                                    lport,
                                    isn,
                                    0,
                                    W23_SYN,
                                    true,
                                    &[],
                                    &mut p,
                                );
                                if self.pend_n < self.pend.len() {
                                    self.pend[self.pend_n][..n]
                                        .copy_from_slice(&p[..n]);
                                    self.pend_len[self.pend_n] = n;
                                    self.pend_n += 1;
                                    self.lst_syn += 1;
                                    if self.lst_syn <= 4 {
                                        print("[vmm_smoke] w25tl syn seq=");
                                        print_hex(u64::from(isn));
                                        print(" dport=");
                                        print_u64(u64::from(lport));
                                        print(" staged\n");
                                    }
                                } else {
                                    self.pend_drop += 1;
                                }
                            } else {
                                // A knock for another endpoint
                                // while a session is live --
                                // the single-tracked-session
                                // bound, named.
                                self.lst_unx += 1;
                                if self.lst_unx <= 8 {
                                    print("[vmm_smoke] w25tl knock unx st=");
                                    print_u64(u64::from(self.lst_st));
                                    print("\n");
                                }
                            }
                        } else {
                            self.lst_unx += 1;
                            if self.lst_unx <= 8 {
                                print("[vmm_smoke] w25tl knock bad\n");
                            }
                        }
                    }
                    // W25 (udp-datagram): the first UDP datagram
                    // exchange -- the wire's datagram peer on
                    // `W25UD_PORT` answering `W25UD_REQ`+nonce
                    // requests. The request's checksum folds
                    // clean before the payload parses (a zero
                    // field is RFC 768's no-checksum, skipped
                    // not dropped); the reply binds the
                    // exchange by echoing the nonce, and its
                    // own checksum verify-folds over the
                    // emitted datagram before it stages -- a
                    // faithful peer never emits a corrupt
                    // packet. Malformed payloads and bad
                    // checksums drop counted, never silent.
                    if ulen >= 8 && t + ulen <= seg_end && dport == W25UD_PORT {
                        let csum = u16::from_be_bytes([f[t + 6], f[t + 7]]);
                        let gip = [f[26], f[27], f[28], f[29]];
                        let mut gmac = [0u8; 6];
                        gmac.copy_from_slice(&f[6..12]);
                        let m = &f[t + 8..t + ulen];
                        if csum != 0
                            && w24_udp_cksum(&gip, &W21_GW_IP, &f[t..t + ulen]) != 0
                        {
                            self.ud_k += 1;
                            if self.ud_k <= 4 {
                                print("[vmm_smoke] w25ud ckbad\n");
                            }
                        } else if m.len() == W25UD_REQ.len() + 4
                            && &m[..W25UD_REQ.len()] == W25UD_REQ
                        {
                            let sport = u16::from_be_bytes([f[t], f[t + 1]]);
                            let nonce = u32::from_be_bytes([
                                m[W25UD_REQ.len()],
                                m[W25UD_REQ.len() + 1],
                                m[W25UD_REQ.len() + 2],
                                m[W25UD_REQ.len() + 3],
                            ]);
                            self.ud_q += 1;
                            if self.ud_q <= 8 {
                                print("[vmm_smoke] w25ud req nonce=");
                                print_hex(u64::from(nonce));
                                print(" sport=");
                                print_u64(u64::from(sport));
                                print("\n");
                            }
                            let mut p = [0u8; 256];
                            let np = w25ud_pkt(&gmac, &gip, sport, nonce, &mut p);
                            // The emitted datagram verify-folds
                            // before it stages -- the wire-side
                            // half of the checksum-verified
                            // proof. `p[34..np]` is the whole
                            // UDP datagram, checksum field
                            // already filled, so a correctly
                            // built packet folds to zero.
                            if w24_udp_cksum(&W21_GW_IP, &gip, &p[34..np]) == 0 {
                                self.ud_v += 1;
                                if self.pend_n < self.pend.len() {
                                    self.pend[self.pend_n][..np]
                                        .copy_from_slice(&p[..np]);
                                    self.pend_len[self.pend_n] = np;
                                    self.pend_n += 1;
                                    self.ud_a += 1;
                                    if self.ud_a <= 4 {
                                        print("[vmm_smoke] w25ud ans staged\n");
                                    }
                                } else {
                                    self.pend_drop += 1;
                                }
                            } else {
                                self.ud_f += 1;
                                if self.ud_f <= 4 {
                                    print("[vmm_smoke] w25ud vfail\n");
                                }
                            }
                        } else {
                            self.ud_b += 1;
                            if self.ud_b <= 4 {
                                print("[vmm_smoke] w25ud badq\n");
                            }
                        }
                    }
                }
            }
        }
        if ans_len > 0 {
            if self.pend_n < self.pend.len() {
                self.pend[self.pend_n][..ans_len].copy_from_slice(&ans[..ans_len]);
                self.pend_len[self.pend_n] = ans_len;
                self.pend_n += 1;
                if is_arp {
                    self.arp_ans += 1;
                    if self.arp_ans <= 8 {
                        print("[vmm_smoke] w21 arp ans staged\n");
                    }
                } else {
                    self.icmp_ans += 1;
                    if self.icmp_ans <= 8 {
                        print("[vmm_smoke] w21 icmp ans staged\n");
                    }
                }
            } else {
                self.pend_drop += 1;
            }
        }
        // W25 (tcp-bulk): every observed guest frame while the
        // stream is live is a top-up opportunity -- the ack-driven
        // refill runs here (past the frame borrow) alongside the
        // drain-side pump inside `rx_fill`, so neither side's
        // cadence can starve the other.
        if self.bulk_on {
            self.w25_bulk_pump();
        }
        self.tx_frame_len = 0;
    }

    /// W25 (tcp-bulk): top the pending queue up with the next
    /// honestly-chained bulk segment -- the live producer behind
    /// `GET /w25`. Runs from `end_tx_frame`'s frame tail (the
    /// request's first fill + every ack-driven refill) and from
    /// `rx_fill`'s head-packet pop (the drain-side sustainment:
    /// each completed packet feeds the next), so a >= 8 KiB body
    /// flows through the bounded 8x256 queue in dozens of
    /// seq-chained segments with no guest-tx cadence able to
    /// starve it. Each staged segment's seq IS the live send
    /// edge (`bulk_edge` re-derives it after every advance) and
    /// the body's last byte is followed by the peer's own
    /// FIN|ACK -- HTTP/1.0's server-initiated close.
    fn w25_bulk_pump(&mut self) {
        while self.bulk_on && self.http_st == 2 && self.pend_n < self.pend.len() {
            if self.bulk_off < W25_BULK_LEN {
                let chunk = W25_BULK_SEG.min(W25_BULK_LEN - self.bulk_off);
                let mut payload = [0u8; W25_BULK_SEG];
                for (k, b) in payload[..chunk].iter_mut().enumerate() {
                    *b = w25_bulk_byte((self.bulk_off + k) as u64);
                }
                let seq = self.http_wnxt;
                if seq != self.bulk_edge {
                    // The chain edge slipped under the stream --
                    // an honest anomaly: the served seq is NOT
                    // prev+len. An edge-behind seq is also a
                    // re-serve of already-sent space.
                    self.bos += 1;
                    if seq.wrapping_sub(self.bulk_edge) > 0x8000_0000 {
                        self.brt += 1;
                    }
                }
                let mut p = [0u8; 256];
                let n = w24_tcp_seg(
                    &self.bulk_gmac,
                    &self.bulk_gip,
                    self.bulk_lport,
                    seq,
                    self.http_gnxt,
                    W23_PSH | W23_ACK,
                    false,
                    &payload[..chunk],
                    &mut p,
                );
                self.pend[self.pend_n][..n].copy_from_slice(&p[..n]);
                self.pend_len[self.pend_n] = n;
                self.pend_n += 1;
                self.bsg += 1;
                self.bby += chunk as u64;
                for b in payload[..chunk].iter() {
                    self.bsum = (self.bsum ^ u64::from(*b)).wrapping_mul(W25_FNV_PRIME);
                }
                self.http_wnxt = self.http_wnxt.wrapping_add(chunk as u32);
                self.bulk_edge = self.http_wnxt;
                self.bulk_off += chunk;
                print("[vmm_smoke] w25 bulk seg seq=");
                print_hex(u64::from(seq));
                print(" n=");
                print_u64(chunk as u64);
                print(" staged\n");
            } else if !self.bulk_fin {
                let mut p = [0u8; 256];
                let n = w24_tcp_seg(
                    &self.bulk_gmac,
                    &self.bulk_gip,
                    self.bulk_lport,
                    self.http_wnxt,
                    self.http_gnxt,
                    W23_FIN | W23_ACK,
                    false,
                    &[],
                    &mut p,
                );
                self.pend[self.pend_n][..n].copy_from_slice(&p[..n]);
                self.pend_len[self.pend_n] = n;
                self.pend_n += 1;
                self.bulk_fin = true;
                self.bulk_on = false;
                self.http_wnxt = self.http_wnxt.wrapping_add(1);
                self.http_fna += 1;
                self.http_st = 3;
                print("[vmm_smoke] w25 bulk fin staged\n");
            } else {
                self.bulk_on = false;
            }
        }
    }
}

impl NetBackend for W12Wire {
    fn tx_write(&mut self, bytes: &[u8]) -> Result<(), ()> {
        self.tx_chunks += 1;
        self.tx_bytes += bytes.len() as u64;
        let room = self.tx_head.len() - self.tx_head_len;
        let n = room.min(bytes.len());
        self.tx_head[self.tx_head_len..self.tx_head_len + n]
            .copy_from_slice(&bytes[..n]);
        self.tx_head_len += n;
        // W21: the whole frame accumulates so `end_tx_frame` can
        // parse the solicitation the chain carried.
        let room = self.tx_frame.len() - self.tx_frame_len;
        let n = room.min(bytes.len());
        self.tx_frame[self.tx_frame_len..self.tx_frame_len + n].copy_from_slice(&bytes[..n]);
        self.tx_frame_len += n;
        Ok(())
    }

    fn rx_len(&self) -> usize {
        // Every query is a service-call boundary — bump the
        // epoch so `rx_fill` can keep the one-packet-per-chain
        // rule without a flag that outlives the chain.
        self.rx_epoch.set(self.rx_epoch.get().wrapping_add(1));
        if self.rx_armed && self.pend_n > 0 {
            self.pend_len[0] - self.rx_off
        } else {
            0
        }
    }

    fn rx_fill(&mut self, dst: &mut [u8]) -> usize {
        if !self.rx_armed || self.pend_n == 0 {
            return 0;
        }
        if self.rx_served == self.rx_epoch.get() {
            // This chain already carried a packet to completion —
            // one packet per chain; the next staged answer waits
            // for the next service call (the spec's num_buffers=1
            // accounting is per chain).
            return 0;
        }
        if self.rx_off == 0 {
            let h = (self.pend_len[0]).min(self.last_head.len());
            self.last_head[..h].copy_from_slice(&self.pend[0][..h]);
            self.last_head_len = h;
        }
        let n = dst.len().min(self.pend_len[0] - self.rx_off);
        dst[..n].copy_from_slice(&self.pend[0][self.rx_off..self.rx_off + n]);
        self.rx_off += n;
        if self.rx_off == self.pend_len[0] {
            // Head packet drained: pop it and stamp the epoch so
            // a staged successor cannot tail into this chain.
            self.rx_served = self.rx_epoch.get();
            self.pend_n -= 1;
            for i in 1..self.pend.len() {
                self.pend[i - 1] = self.pend[i];
                self.pend_len[i - 1] = self.pend_len[i];
            }
            self.pend_len[self.pend.len() - 1] = 0;
            self.rx_off = 0;
            // W25 (tcp-bulk): the drain side of the stream --
            // each completed head packet frees a slot the pump
            // fills with the next chained segment (or the
            // closing FIN), so the queue never empties mid-body
            // and the guest's rx never waits on its own tx.
            self.w25_bulk_pump();
        }
        n
    }
}

/// W12: drain the transmitq — one `service_tx` step per avail chain,
/// IRQ decisions applied through the inject door (blk's convention:
/// called on the doorbell NPF and polled every exit). The rxq's own
/// doorbell page routes `w12_service_rx`; W15 adds its symmetric
/// per-exit poll, gated on the wire holding a staged answer.
/// `cen` is the net-bind ledger — used-ring posts and named errors.
/// W21: each completed chain is one guest frame — `end_tx_frame`
/// parses it and stages the answer it solicits (answer-on-demand).
fn w12_service(
    dev: &mut net::VirtioNet,
    wire: &mut W12Wire,
    scratch: &mut [Option<ValidatedDesc>],
    win_len: u64,
    lapic: &mut con::Lapic,
    msix: &mut W14Msix,
    log: &mut u64,
    cen: &mut W15NetCensus,
) {
    let mem =
        unsafe { core::slice::from_raw_parts_mut(W11_GVA_BASE as *mut u8, win_len as usize) };
    let mut mem = GuestMem::new(mem);
    loop {
        cen.atx += 1;
        w25_spinbeat("nettx", cen.atx);
        match dev.service_tx(&mut mem, wire, scratch) {
            Ok(step) => {
                w14_deliver(lapic, msix, step.irq);
                if step.chain.is_none() {
                    return;
                }
                cen.used += 1;
                if let Some(c) = step.chain {
                    cen.dsc += c.descs as u64;
                }
                // W19: the first served frame's head bytes
                // print verbatim — the packet is readable
                // evidence, not just a byte count. The capture
                // resets per frame so a second print is the
                // second frame's head.
                if cen.txhd < 2 && wire.tx_head_len > 0 {
                    cen.txhd += 1;
                    print("[vmm_smoke] w19 tx frame=");
                    for b in wire.tx_head.iter().take(wire.tx_head_len) {
                        print_hex(u64::from(*b));
                    }
                    print("\n");
                    wire.tx_head_len = 0;
                }
                // W21: the chain carried one complete frame —
                // classify it; a soliciting frame stages its
                // answer into the wire's pending queue here.
                wire.end_tx_frame();
                if *log < 16 {
                    *log += 1;
                    let c = step.chain.unwrap_or(net::NetChain {
                        head: 0,
                        descs: 0,
                        qid: net::Q_TX,
                        bytes: 0,
                        truncated: false,
                    });
                    print("[vmm_smoke] w12 tx head=");
                    print_u64(u64::from(c.head));
                    print(" bytes=");
                    print_u64(c.bytes);
                    print("\n");
                }
            }
            Err(e) => {
                cen.serr += 1;
                cen.etx += 1;
                if *log < 16 {
                    *log += 1;
                    print("[vmm_smoke] w12 svc err\n");
                }
                let _ = e;
                // W21: a chain that failed mid-stream never
                // parsed — drop the partial accumulation so it
                // can never splice into the next frame.
                wire.tx_frame_len = 0;
                return;
            }
        }
    }
}

/// W12: serve the receiveq — one `service_rx` step per posted chain,
/// IRQ decisions applied through the inject door (same convention as
/// the txq drain). Called on the rxq doorbell NPF (the kick means
/// "buffers posted") and from the per-exit poll whenever the wire
/// holds a staged answer. `cen` is the net-bind ledger — fills
/// delivered into guest buffers, used-ring posts, and named errors.
fn w12_service_rx(
    dev: &mut net::VirtioNet,
    wire: &mut W12Wire,
    scratch: &mut [Option<ValidatedDesc>],
    win_len: u64,
    lapic: &mut con::Lapic,
    msix: &mut W14Msix,
    log: &mut u64,
    cen: &mut W15NetCensus,
) {
    let mem =
        unsafe { core::slice::from_raw_parts_mut(W11_GVA_BASE as *mut u8, win_len as usize) };
    let mut mem = GuestMem::new(mem);
    loop {
        cen.arx += 1;
        w25_spinbeat("netrx", cen.arx);
        match dev.service_rx(&mut mem, wire, scratch) {
            Ok(step) => {
                w14_deliver(lapic, msix, step.irq);
                if step.chain.is_none() {
                    return;
                }
                cen.used += 1;
                if let Some(c) = step.chain {
                    cen.rxf += 1;
                    cen.rxb += u64::from(c.bytes);
                    cen.dsc += c.descs as u64;
                }
                // The served frame's head prints verbatim —
                // `last_head` snaps the packet rx_fill actually
                // drained (a solicited answer), not a template.
                if cen.rxhd < 2 {
                    cen.rxhd += 1;
                    print("[vmm_smoke] w19 rx frame=");
                    for b in wire.last_head.iter().take(wire.last_head_len) {
                        print_hex(u64::from(*b));
                    }
                    print("\n");
                }
                if *log < 16 {
                    *log += 1;
                    let c = step.chain.unwrap_or(net::NetChain {
                        head: 0,
                        descs: 0,
                        qid: net::Q_RX,
                        bytes: 0,
                        truncated: false,
                    });
                    print("[vmm_smoke] w12 rx head=");
                    print_u64(u64::from(c.head));
                    print(" bytes=");
                    print_u64(c.bytes);
                    print("\n");
                }
            }
            Err(e) => {
                cen.serr += 1;
                cen.erx += 1;
                if *log < 16 {
                    *log += 1;
                    print("[vmm_smoke] w12 svc err\n");
                }
                let _ = e;
                return;
            }
        }
    }
}

/// W15 (net-bind): the e2e census — one counter per staged leg of
/// the driver-bind path (see docs/adr/W15_NET_BIND.md). cfg and io
/// traffic is counted on the net slot; io is classed by register
/// so a single line is the negotiation transcript: `dfeat` is the
/// device-feature surface (selects + reads), `acc` the driver-
/// feature dword, `st` the device-status byte (with `dok`/`fok`
/// the DRIVER_OK/FEATURES_OK write sightings), `qpgm` the queue-
/// programming surface, `qen` nonzero queue-enable writes, `vecw`
/// the MSI-X vector fields, `isr` ISR reads, `dcfg` the device-cfg
/// window (the MAC). `txk`/`rxk` are the notify doorbell kicks and
/// `rxp` the per-exit rx polls; `txc`/`txb` read off the wire's
/// own counters, `arm` the receive-path arm latch, `rxf`/`rxb`
/// the fills delivered into guest buffers, `used` the used-ring
/// post total across both queues; `irq`/`held` are the inject-door
/// decisions read off `w14_net`; `serr` named service errors,
/// `scq` staged-script bytes the uart accepted, `nrst` the
/// NEEDS_RESET latch at print time. `qsel`/`qsz`/`noff`/`qnd`/
/// `rst` are the W19 queue-program field splits and `npf`/`atx`/
/// `arx`/`dsc`/`etx`/`erx` the datapath ledger — kick NPFs,
/// desc-chain fetch attempts per queue, validated descs, named
/// errors per direction. `asol`/`arep` (ARP solicitations
/// observed / replies staged), `ies`/`ier` (ICMP echo requests
/// observed / replies staged) and `pdr` (answer-queue drops) are
/// the W21 answer-on-demand ledger — read off the wire's own
/// counters like `txc`/`txb`. `tr_*` fields are the bounded trace
/// budgets (first-N access prints), not census data.
#[derive(Default)]
struct W15NetCensus {
    cfr: u64,
    cfw: u64,
    ior: u64,
    iow: u64,
    dfeat: u64,
    acc: u64,
    st: u64,
    dok: u64,
    fok: u64,
    qpgm: u64,
    qen: u64,
    vecw: u64,
    isr: u64,
    dcfg: u64,
    // W19 (net-traffic): the queue-program fields split out of
    // `qpgm` so a stall names its exact register — `qsel` the
    // queue_select writes (one per vq-setup pass), `qsz` the
    // queue_size field, `noff` the queue_notify_off reads,
    // `qnd` the queue_notify_data reads, `rst` queue_reset
    // writes (the del_vqs teardown signature).
    qsel: u64,
    qsz: u64,
    noff: u64,
    qnd: u64,
    rst: u64,
    // W19: the datapath ledger — `npf` doorbell-page NPF hits
    // (map arm + post-arm kicks), `atx`/`arx` the service
    // attempts (desc-chain fetches) per queue, `dsc` validated
    // descs carried across chains, `etx`/`erx` the named
    // errors per direction.
    npf: u64,
    atx: u64,
    arx: u64,
    dsc: u64,
    etx: u64,
    erx: u64,
    txk: u64,
    rxk: u64,
    rxp: u64,
    rxf: u64,
    rxb: u64,
    used: u64,
    serr: u64,
    scq: u64,
    txhd: u64,
    rxhd: u64,
    tr_c8: u64,
    tr_cfg: u64,
    tr_io: u64,
}

// W19 (net-traffic): static scratch — the merged legs' locals
// ride the domain's 8-page stack (the w14-userfault-thread7
// bound measured 19.4K on the halt-census chain; this lane's
// additions tipped the map_range chain past the floor —
// #PF-EMERG at rip=0x42b5d0, rsp on the mapped edge). The
// census's ~300B moves off-frame; single owner, one leg —
// same shape as W9_LOGBUF_PAGE.
static mut W15_CEN: W15NetCensus = unsafe { core::mem::zeroed() };
// W21: the wire's own state lives off the domain stack with the
// census (the answer-on-demand buffers are ~3 KiB of the
// provisioned stack budget the halt-path census chain asserts
// against).
static mut W12_WIRE: W12Wire = unsafe { core::mem::zeroed() };

/// W15: class one io access on the net BAR by its common-cfg
/// register — the negotiation stages each get a counter so a
/// stalled bind names its depth verbatim. `dok`/`fok`/`qen` are
/// write-side bits; reads land on the surface counters.
fn w15_io_class(c: &mut W15NetCensus, off: u64, val: u32, write: bool) {
    match off {
        _ if off == 0x14 || off == 0x15 => {
            c.st += 1;
            if write {
                if val & u32::from(crate::virtio::pci::STATUS_DRIVER_OK) != 0 {
                    c.dok += 1;
                }
                if val & u32::from(crate::virtio::pci::STATUS_FEATURES_OK) != 0 {
                    c.fok += 1;
                }
            }
        }
        _ if off == 0x10 || off == 0x1A => c.vecw += 1,
        _ if off == 0x1C => {
            c.qpgm += 1;
            if write && val != 0 {
                c.qen += 1;
            }
        }
        // W19: the named queue-program fields land on their
        // own counters — queue_select(0x16)/queue_size(0x18)/
        // queue_notify_off(0x1e)/queue_notify_data(0x38)/
        // queue_reset(0x3a) — so a multi-pass vq setup reads
        // as passes, not a merged qpgm total.
        _ if off == 0x16 => c.qsel += 1,
        _ if off == 0x18 => c.qsz += 1,
        _ if off == 0x1E => c.noff += 1,
        _ if off == 0x38 => c.qnd += 1,
        _ if off == 0x3A => c.rst += 1,
        _ if off < 0x0C => c.dfeat += 1,
        _ if off < 0x10 => c.acc += 1,
        _ if off < 0x38 => c.qpgm += 1,
        _ if off < 0x40 => {
            if !write {
                c.isr += 1;
            }
        }
        _ => c.dcfg += 1,
    }
}

/// W15: bounded verbatim trace — the first 16 cfg-window accesses
/// and the first 24 io accesses on the net slot land as log lines,
/// so a stalled enumeration names the exact field it stopped on.
fn w15_cfg_trace(c: &mut W15NetCensus, wr: bool, off: u16, n: u8, v: u64) {
    if c.tr_cfg >= 256 {
        return;
    }
    c.tr_cfg += 1;
    print(if wr {
        "[vmm_smoke] w15 cfg wr off="
    } else {
        "[vmm_smoke] w15 cfg rd off="
    });
    print_u64(u64::from(off));
    print(" n=");
    print_u64(u64::from(n));
    print(" v=");
    print_hex(v);
    print("\n");
}

/// W15: io access — bump the counter, class the register, land the
/// bounded trace line (see `w15_cfg_trace`).
fn w15_io(c: &mut W15NetCensus, wr: bool, off: u64, n: u8, v: u64) {
    if wr {
        c.iow += 1;
    } else {
        c.ior += 1;
    }
    w15_io_class(c, off, v as u32, wr);
    if c.tr_io >= 256 {
        return;
    }
    c.tr_io += 1;
    print(if wr {
        "[vmm_smoke] w15 io wr off="
    } else {
        "[vmm_smoke] w15 io rd off="
    });
    print_u64(off);
    print(" n=");
    print_u64(u64::from(n));
    print(" v=");
    print_hex(v);
    print("\n");
}

/// W15: the one-line census — printed at the halt waypoint ahead
/// of `w9_halt_census` (the stack bound) and again at teardown, so
/// the negotiation depth survives either exit path.
fn w15net_done(
    dev: &net::VirtioNet,
    wire: &W12Wire,
    c: &W15NetCensus,
    m: &W14Msix,
) {
    print("[vmm_smoke] w15net done: cfg=");
    print_u64(c.cfr);
    print(",");
    print_u64(c.cfw);
    print(" io=");
    print_u64(c.ior);
    print(",");
    print_u64(c.iow);
    print(" dfeat=");
    print_u64(c.dfeat);
    print(" acc=");
    print_u64(c.acc);
    print(" st=");
    print_u64(c.st);
    print(" dok=");
    print_u64(c.dok);
    print(" fok=");
    print_u64(c.fok);
    print(" qpgm=");
    print_u64(c.qpgm);
    print(" qen=");
    print_u64(c.qen);
    print(" vecw=");
    print_u64(c.vecw);
    print(" isr=");
    print_u64(c.isr);
    print(" dcfg=");
    print_u64(c.dcfg);
    print(" qsel=");
    print_u64(c.qsel);
    print(" qsz=");
    print_u64(c.qsz);
    print(" noff=");
    print_u64(c.noff);
    print(" qnd=");
    print_u64(c.qnd);
    print(" rst=");
    print_u64(c.rst);
    print(" npf=");
    print_u64(c.npf);
    print(" atx=");
    print_u64(c.atx);
    print(" arx=");
    print_u64(c.arx);
    print(" dsc=");
    print_u64(c.dsc);
    print(" etx=");
    print_u64(c.etx);
    print(" erx=");
    print_u64(c.erx);
    print(" txk=");
    print_u64(c.txk);
    print(" rxk=");
    print_u64(c.rxk);
    print(" rxp=");
    print_u64(c.rxp);
    print(" txc=");
    print_u64(wire.tx_chunks);
    print(" txb=");
    print_u64(wire.tx_bytes);
    print(" arm=");
    print_u64(if wire.rx_armed { 1 } else { 0 });
    print(" rxf=");
    print_u64(c.rxf);
    print(" rxb=");
    print_u64(c.rxb);
    print(" used=");
    print_u64(c.used);
    print(" irq=");
    print_u64(m.inj);
    print(" held=");
    print_u64(m.masked + m.unmapped + m.disabled);
    print(" msd=");
    print_u64(m.msi_lat);
    print(" serr=");
    print_u64(c.serr);
    print(" scq=");
    print_u64(c.scq);
    print(" b0=");
    print_hex(u64::from(dev.transport().io_bar_base()));
    print(" b1=");
    print_hex(dev.transport().notify_bar_base());
    print(" cmd=");
    print_hex(u64::from(dev.transport().command()));
    print(" nrst=");
    print_u64(if dev.transport().needs_reset() {
        1
    } else {
        0
    });
    // W21 (arp-resolve): the answer-on-demand ledger — ARP and
    // ICMP solicitations observed / replies staged, plus the
    // pending-queue drop count.
    print(" asol=");
    print_u64(wire.arp_seen);
    print(" arep=");
    print_u64(wire.arp_ans);
    print(" ies=");
    print_u64(wire.icmp_seen);
    print(" ier=");
    print_u64(wire.icmp_ans);
    print(" pdr=");
    print_u64(wire.pend_drop);
    // W23 (tcp-handshake): the synthesized peer's per-stage
    // ledger -- `tsy` SYNs observed, `sya` SYN-ACKs staged,
    // `tes` handshakes completed, `tdt` data segments observed,
    // `tka` ACKs staged, `trp` reply segments pushed, `tfi`
    // guest FINs observed, `tfa` FIN|ACKs staged, `tcl`
    // incarnations retired (the confirmed st==3->4 close OR the
    // RST-recycled listen retired at the next re-listen --
    // F-W24MC-REV-1's fix), `tux` unexpected segments, `trs`
    // guest RSTs,
    // `tcb` checksum-drop segments, `tdp` duplicate segments
    // (below-live-edge retransmits re-acked OR stale
    // same-endpoint SYNs the TIME_WAIT guard absorbs --
    // F-W24MC-REV-2's fix). A clean session reads
    // tsy>=1 sya=tsy tes=1 tdt>=1 trp>=1 tka>=tdt tfi=1
    // tfa=1 tcl=1 tux=0 trs=0 tcb=0.
    print(" tsy=");
    print_u64(wire.tcp_syn);
    print(" sya=");
    print_u64(wire.tcp_sya);
    print(" tes=");
    print_u64(wire.tcp_est);
    print(" tdt=");
    print_u64(wire.tcp_dtx);
    print(" tka=");
    print_u64(wire.tcp_aks);
    print(" trp=");
    print_u64(wire.tcp_rpl);
    print(" tfi=");
    print_u64(wire.tcp_fin);
    print(" tfa=");
    print_u64(wire.tcp_fna);
    print(" tcl=");
    print_u64(wire.tcp_cls);
    print(" tux=");
    print_u64(wire.tcp_unx);
    print(" trs=");
    print_u64(wire.tcp_rst);
    print(" tcb=");
    print_u64(wire.tcp_ckb);
    print(" tdp=");
    print_u64(wire.tcp_dup);
    // W24 (http-fetch): the :80 peer's per-stage ledger --
    // `hcn` sessions served, `hsy` SYNs observed, `hya` SYN-ACKs
    // staged, `hes` handshakes completed, `hrq` request segments
    // observed, `hbd` non-`GET /w24` requests (404s served),
    // `hsg` response data segments staged, `hak` closing ACKs
    // accepted, `hfa` FIN|ACKs staged, `hcl` closes confirmed,
    // `hux` unexpected, `hrs` guest RSTs, `hcb` checksum drops,
    // `hdp` duplicate-sequence re-acks. A clean fetch reads
    // hcn=1 hsy>=1 hya=hsy hes=1 hrq=1 hbd=0 hsg=3 hfa=1 hcl=1
    // hux=0 hrs=0 hcb=0.
    print(" hcn=");
    print_u64(wire.http_conn);
    print(" hsy=");
    print_u64(wire.http_syn);
    print(" hya=");
    print_u64(wire.http_sya);
    print(" hes=");
    print_u64(wire.http_est);
    print(" hrq=");
    print_u64(wire.http_req);
    print(" hbd=");
    print_u64(wire.http_bad);
    print(" hsg=");
    print_u64(wire.http_seg);
    print(" hak=");
    print_u64(wire.http_ack);
    print(" hfa=");
    print_u64(wire.http_fna);
    print(" hcl=");
    print_u64(wire.http_cls);
    print(" hux=");
    print_u64(wire.http_unx);
    print(" hrs=");
    print_u64(wire.http_rst);
    print(" hcb=");
    print_u64(wire.http_ckb);
    print(" hdp=");
    print_u64(wire.http_dup);
    // W25 (tcp-bulk): the bulk stream's ledger -- `bsg` body
    // segments served, `bby` payload bytes delivered, `bos`
    // staged segments off the chain edge (out-of-order count;
    // the pump's chain makes it honest 0 -- counted, not
    // assumed), `brt` re-served seq space (retransmit count;
    // the pump never re-serves), `bak` the guest's sliding-edge
    // ACKs observed while the stream was live, `bfn` the closing
    // FIN|ACK staged flag, `bsum` the FNV-1a fold of the served
    // body. A clean bulk run reads bsg>=10 bby>=8192 bos=0
    // brt=0 bfn=1 with `bsum` matching the guest's own fold.
    print(" bsg=");
    print_u64(wire.bsg);
    print(" bby=");
    print_u64(wire.bby);
    print(" bos=");
    print_u64(wire.bos);
    print(" brt=");
    print_u64(wire.brt);
    print(" bak=");
    print_u64(wire.bak);
    print(" bfn=");
    print_u64(u64::from(wire.bulk_fin));
    print(" bsum=");
    print_hex(wire.bsum);
    // W24 (dns-udp): the :53 nameserver's ledger -- `dnq`
    // well-formed queries observed, `dna` A-record answers
    // staged, `dno` non-A QTYPE empty answers staged, `dnb`
    // malformed datagrams dropped, `dnk` bad-checksum datagrams
    // dropped. A clean exchange reads dnq>=1 dna=1 dnb=0 dnk=0.
    print(" dnq=");
    print_u64(wire.dns_q);
    print(" dna=");
    print_u64(wire.dns_a);
    print(" dno=");
    print_u64(wire.dns_o);
    print(" dnb=");
    print_u64(wire.dns_b);
    print(" dnk=");
    print_u64(wire.dns_k);
    print("\n");
    // W25 (tcp-listen): the inbound session's own line -- the
    // wire's CLIENT ledger, a second census line so the
    // served-session census stays byte-identical: `lcn`
    // sessions initiated (fresh knocks), `knk` knocks
    // observed, `syn` SYNs staged, `sya` guest SYN|ACKs
    // observed (the listen path answering), `est` handshakes
    // completed (the completing ACK staged -- the guest's
    // child socket lands on the accept queue on its
    // delivery), `rqs` request segments staged, `drx` guest
    // data segments observed, `rby` response bytes drained,
    // `aks` edge ACKs staged, `pak` guest pure-ACKs accepted,
    // `fin` guest FINs observed, `fna` FIN|ACKs staged, `cls`
    // sessions confirmed closed, `rok` the byte-exact
    // response verdict, `lux` unexpected segments, `lrs`
    // guest RSTs, `lck` checksum drops, `ldp` duplicates.
    // A clean session reads lcn=1 knk=1 syn=1 sya=1 est=1
    // rqs=1 drx>=1 rby>=1 rok=1 fin=1 fna=1 cls=1 lux=0 lrs=0
    // lck=0.
    print("[vmm_smoke] w25tl done: lcn=");
    print_u64(wire.lst_conn);
    print(" knk=");
    print_u64(wire.lst_knk);
    print(" syn=");
    print_u64(wire.lst_syn);
    print(" sya=");
    print_u64(wire.lst_sya);
    print(" est=");
    print_u64(wire.lst_est);
    print(" rqs=");
    print_u64(wire.lst_rqs);
    print(" drx=");
    print_u64(wire.lst_drx);
    print(" rby=");
    print_u64(wire.lst_rby);
    print(" aks=");
    print_u64(wire.lst_aks);
    print(" pak=");
    print_u64(wire.lst_pak);
    print(" fin=");
    print_u64(wire.lst_fin);
    print(" fna=");
    print_u64(wire.lst_fna);
    print(" cls=");
    print_u64(wire.lst_cls);
    print(" rok=");
    print_u64(wire.lst_rok);
    print(" lux=");
    print_u64(wire.lst_unx);
    print(" lrs=");
    print_u64(wire.lst_rst);
    print(" lck=");
    print_u64(wire.lst_ckb);
    print(" ldp=");
    print_u64(wire.lst_dup);
    print("\n");
    // W25 (udp-datagram): the datagram peer's own line -- a
    // third census line so the served-session census and the
    // w25tl line both stay byte-identical: `udq` well-formed
    // requests observed, `uda` answers staged, `udv` answers
    // verify-folded clean over the emitted datagram (== uda on
    // a healthy wire), `udb` malformed drops, `udk`
    // bad-checksum drops, `udf` verify-fold failures. A clean
    // exchange reads udq>=1 uda=1 udv=1 udb=0 udk=0 udf=0.
    print("[vmm_smoke] w25ud done: udq=");
    print_u64(wire.ud_q);
    print(" uda=");
    print_u64(wire.ud_a);
    print(" udv=");
    print_u64(wire.ud_v);
    print(" udb=");
    print_u64(wire.ud_b);
    print(" udk=");
    print_u64(wire.ud_k);
    print(" udf=");
    print_u64(wire.ud_f);
    print("\n");
}

/// W17 (userspace-bind): the blk/rng negotiation census -- the same
/// register-class ledger `W15NetCensus` carries for the net slot,
/// plus `bell` doorbell kicks and bounded cfg/io transcripts, so a
/// stalled driver-core bind names its depth verbatim per function.
/// `tr_*` fields are the bounded trace budgets (first-N access
/// prints), not census data.
#[derive(Default)]
struct W17IoCensus {
    cfr: u64,
    cfw: u64,
    ior: u64,
    iow: u64,
    dfeat: u64,
    acc: u64,
    st: u64,
    dok: u64,
    fok: u64,
    qpgm: u64,
    qen: u64,
    vecw: u64,
    isr: u64,
    dcfg: u64,
    bell: u64,
    tr_cfg: u64,
    tr_io: u64,
}

/// W17: class one io access by its common-cfg register -- same decode
/// as `w15_io_class` (dfeat/acc/status+write-side bits/vector/queue-
/// program/ISR/device-cfg), scoped to the blk and rng slots.
fn w17_io_class(c: &mut W17IoCensus, off: u64, val: u32, write: bool) {
    match off {
        _ if off == 0x14 || off == 0x15 => {
            c.st += 1;
            if write {
                if val & u32::from(crate::virtio::pci::STATUS_DRIVER_OK) != 0 {
                    c.dok += 1;
                }
                if val & u32::from(crate::virtio::pci::STATUS_FEATURES_OK) != 0 {
                    c.fok += 1;
                }
            }
        }
        _ if off == 0x10 || off == 0x1A => c.vecw += 1,
        _ if off == 0x1C => {
            c.qpgm += 1;
            if write && val != 0 {
                c.qen += 1;
            }
        }
        _ if off < 0x0C => c.dfeat += 1,
        _ if off < 0x10 => c.acc += 1,
        _ if off < 0x38 => c.qpgm += 1,
        _ if off < 0x40 => {
            if !write {
                c.isr += 1;
            }
        }
        _ => c.dcfg += 1,
    }
}

/// W17: bounded verbatim trace on the cfg-window -- the first 16
/// cfg accesses on each slot land as log lines (see `w15_cfg_trace`).
fn w17_cfg_trace(c: &mut W17IoCensus, slot: &str, wr: bool, off: u16, n: u8, v: u64) {
    if c.tr_cfg >= 16 {
        return;
    }
    c.tr_cfg += 1;
    print("[vmm_smoke] w17 ");
    print(slot);
    print(if wr { " cfg wr off=" } else { " cfg rd off=" });
    print_u64(u64::from(off));
    print(" n=");
    print_u64(u64::from(n));
    print(" v=");
    print_hex(v);
    print("\n");
}

/// W17: io access -- bump the counter, class the register, land the
/// bounded trace line (first 24 per slot; see `w15_io`).
fn w17_io(c: &mut W17IoCensus, slot: &str, wr: bool, off: u64, n: u8, v: u64) {
    if wr {
        c.iow += 1;
    } else {
        c.ior += 1;
    }
    w17_io_class(c, off, v as u32, wr);
    if c.tr_io >= 24 {
        return;
    }
    c.tr_io += 1;
    print("[vmm_smoke] w17 ");
    print(slot);
    print(if wr { " io wr off=" } else { " io rd off=" });
    print_u64(off);
    print(" n=");
    print_u64(u64::from(n));
    print(" v=");
    print_hex(v);
    print("\n");
}

/// W17: the one-line census -- the blk/rng slots' negotiation ledger
/// (same field order as `w15net_done`, plus `bell` doorbell kicks;
/// the datapath counters stay on the w14/w13 lines they belong to).
fn w17io_done(slot: &str, c: &W17IoCensus) {
    print("[vmm_smoke] w17 ");
    print(slot);
    print(" done: cfg=");
    print_u64(c.cfr);
    print(",");
    print_u64(c.cfw);
    print(" io=");
    print_u64(c.ior);
    print(",");
    print_u64(c.iow);
    print(" dfeat=");
    print_u64(c.dfeat);
    print(" acc=");
    print_u64(c.acc);
    print(" st=");
    print_u64(c.st);
    print(" dok=");
    print_u64(c.dok);
    print(" fok=");
    print_u64(c.fok);
    print(" qpgm=");
    print_u64(c.qpgm);
    print(" qen=");
    print_u64(c.qen);
    print(" vecw=");
    print_u64(c.vecw);
    print(" isr=");
    print_u64(c.isr);
    print(" dcfg=");
    print_u64(c.dcfg);
    print(" bell=");
    print_u64(c.bell);
    print("\n");
}

/// W24: print an 8-byte fill fingerprint as 16 lowercase hex digits
/// (byte order, no `0x`) -- the `fp=` field on the `w13 rng` chain
/// print.
fn print_fp8(fp: &[u8; 8]) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut buf = [0u8; 16];
    for (i, b) in fp.iter().enumerate() {
        buf[i * 2] = HEX[(b >> 4) as usize];
        buf[i * 2 + 1] = HEX[(b & 0xf) as usize];
    }
    // SAFETY: every byte is an ASCII hex digit by construction.
    unsafe {
        print(core::str::from_utf8_unchecked(&buf));
    }
}

// -- W13 (virtio-rng): leg-side entropy + dispatch glue ---------------

/// W13: the seed `W13Entropy` is keyed off -- a named constant, so the
/// byte stream is deterministic run-over-run. NON-CRYPTOGRAPHIC by
/// construction (xorshift64* is a PRNG, not an entropy source); the
/// ADR and lane doc name this verbatim -- no hardware-entropy claim.
const W13_RNG_SEED: u64 = 0x5713_5EED_D11C_E47E;

/// The rng leg's entropy backend -- a seeded xorshift64* generator:
/// `fill` always delivers `dst.len()` bytes (an in-memory PRNG never
/// starves) and bumps the fill/byte census counters. Deterministic
/// and non-cryptographic, named verbatim in the ADR -- a real entropy
/// feed is the parked leg; what this lane grows is the virtio
/// control surface, not an entropy claim.
struct W13Entropy {
    s: u64,
    fills: u64,
    bytes: u64,
    /// W24: the first 8 bytes each `fill` call produced, ring over
    /// the last 16 fills -- the per-drain content fingerprint the
    /// `w13 rng` chain print carries as `fp=`, so distinct requestq
    /// drains show distinct bytes in the committed log (the seeded
    /// stream advances every fill, so the fingerprints differ by
    /// construction; the print makes that observable, not assumed).
    fp: [[u8; 8]; 16],
}

impl RngBackend for W13Entropy {
    fn fill(&mut self, dst: &mut [u8]) -> usize {
        for chunk in dst.chunks_mut(8) {
            // xorshift64* (Vigna): star multiply on the shifted state.
            let mut x = self.s;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.s = x;
            let v = x.wrapping_mul(0x2545_F491_4F6C_DD1D).to_le_bytes();
            chunk.copy_from_slice(&v[..chunk.len()]);
        }
        // W24: record this fill's first bytes under slot `fills` --
        // the caller snapshots `fills` before the service step, so
        // `fp[f0 & 15]` is the chain's first fill's head bytes.
        let n8 = dst.len().min(8);
        let slot = &mut self.fp[(self.fills & 15) as usize];
        slot.fill(0);
        slot[..n8].copy_from_slice(&dst[..n8]);
        self.fills += 1;
        self.bytes += dst.len() as u64;
        dst.len()
    }
}

/// W13: drain the requestq -- one `service` step per avail chain, IRQ
/// decisions applied through the inject door (blk's convention:
/// called on the doorbell NPF and polled every serviced exit -- kicks
/// are advisory under this harness, the poll makes a missed kick
/// unreachable). A latched NEEDS_RESET gates the caller's poll.
fn w13_service(
    dev: &mut rng::VirtioRng,
    entropy: &mut W13Entropy,
    scratch: &mut [Option<ValidatedDesc>],
    win_len: u64,
    lapic: &mut con::Lapic,
    msix: &mut W14Msix,
    log: &mut u64,
    req: &mut u64,
) {
    let mem =
        unsafe { core::slice::from_raw_parts_mut(W11_GVA_BASE as *mut u8, win_len as usize) };
    let mut mem = GuestMem::new(mem);
    let mut w25_it = 0u64;
    loop {
        w25_it += 1;
        w25_spinbeat("rngrq", w25_it);
        // W24: the fill cursor before this service step -- when a
        // chain runs, `fp[f0 & 15]` is the first fill's head bytes,
        // the fingerprint this step's chain print emits.
        let f0 = entropy.fills;
        match dev.service(&mut mem, entropy, scratch) {
            Ok(step) => {
                w14_deliver(lapic, msix, step.irq);
                if step.chain.is_none() {
                    return;
                }
                *req += 1;
                if *log < 16 {
                    *log += 1;
                    let c = step.chain.unwrap_or(rng::RngChain {
                        head: 0,
                        descs: 0,
                        qid: rng::Q_REQ,
                        bytes: 0,
                    });
                    print("[vmm_smoke] w13 rng head=");
                    print_u64(u64::from(c.head));
                    print(" descs=");
                    print_u64(c.descs as u64);
                    print(" bytes=");
                    print_u64(c.bytes);
                    // W24: the chain's first fill produced at least
                    // one fingerprinted fill this step -> print its
                    // head bytes; a zero-fill chain prints none.
                    if entropy.fills > f0 {
                        print(" fp=");
                        print_fp8(&entropy.fp[(f0 & 15) as usize]);
                    }
                    print("\n");
                }
            }
            Err(e) => {
                if *log < 16 {
                    *log += 1;
                    print("[vmm_smoke] w13 svc err\n");
                }
                let _ = e;
                return;
            }
        }
    }
}

// -- W22 (virtio-console): the hvc0 door + service glue --------------

/// W22: the greeting bytes the wire stages into the console's RX
/// FIFO at construction -- the guest's /init reads them back off
/// hvc0 (the host->guest half of the byte exchange; staging before
/// DRIVER_OK is the model's documented policy call).
#[cfg(feature = "w22-virtio-console")]
const W22_RX_GREET: &[u8] = b"w22-con-rx e2e-mark-0x022\n";

/// W24 (hvc0-input): the command script staged on the same rx FIFO
/// right behind the greeting. The persona's /init consumes the
/// greeting line (init-level proof input reached the port), then
/// execs an interactive /bin/sh on hvc0 -- the script's lines echo
/// through the port's line discipline, the shell executes them, and
/// the output rides the transmitq back to the `[VMM][hvc0]` door
/// verbatim. `echo w24hvc0-ok` is the e2e marker; `cat /proc/version`
/// names a real binary's answer (its output must match the boot
/// banner's kernel identity).
#[cfg(feature = "w22-virtio-console")]
const W24_HVC0_CMD: &[u8] = b"echo w24hvc0-ok\ncat /proc/version\n";

/// W25 (guest-shell): the scripted login feed -- each line goes
/// through the ONE staged-input door (`push_rx`, the merged lanes'
/// convention) and ONLY after its trigger text lands on the wire.
/// The interactivity evidence is that nothing session-shaped is
/// staged at boot: every push follows a fresh sink observation
/// (the getty `login:` prompt, a `Password:` ask, each shell `# `
/// prompt tail).
#[cfg(feature = "w22-virtio-console")]
const W25_SH_USER: &[u8] = b"root\n";
/// W25 (guest-shell): armed for an image that demands a password;
/// the stock shadow's root field is empty so this stays unfired.
#[cfg(feature = "w22-virtio-console")]
const W25_SH_PASS: &[u8] = b"veridian\n";
/// W25 (guest-shell): the canned commands plus the run's exit door
/// (the S5 poweroff the acpi-poweroff lane armed), paced one per
/// observed shell prompt.
#[cfg(feature = "w22-virtio-console")]
const W25_SH_SCRIPT: &[&[u8]] = &[
    b"id\n",
    b"uname -a\n",
    b"echo w25sh-shell-ok\n",
    b"poweroff -f\n",
];

/// W22: the `[VMM][hvc0]`-prefixed host-log door the model's
/// `ConsoleSink` binds (r31-k 31-K1 verbatim). Every byte the guest
/// puts on the transmitq arrives here in chain order; the door
/// assembles one prefixed line per guest text line and emits it
/// through this domain's serial -- a mirror, never a parse (bytes
/// the guest wrote land verbatim, a partial tail flushes when the
/// assembly buffer fills).
/// W25 (fileio-persist): byte-wise needle containment -- the hvc0
/// line buffer is raw bytes, so the `str::contains` path the uart
/// side uses does not apply here.
#[cfg(feature = "w22-virtio-console")]
fn w25fp_has(s: &[u8], needle: &[u8]) -> bool {
    needle.len() <= s.len() && s.windows(needle.len()).any(|w| w == needle)
}

#[cfg(feature = "w22-virtio-console")]
struct W22ConSink {
    line: [u8; 240],
    len: usize,
    /// Completed `[VMM][hvc0]` lines emitted.
    lines: u64,
    /// Total guest TX bytes consumed at this door.
    txb: u64,
    /// W25 (guest-shell): the rolling last-TX window -- the scripted
    /// feed keys its pushes on text observed on the wire (the getty
    /// `login:` prompt, a `Password:` ask, each `# ` prompt tail),
    /// so the sink keeps the trailing bytes addressable without a
    /// second observer of the wire.
    tail: [u8; 128],
    tail_len: usize,
    /// W25 (fileio-persist): the lane's verdict tallies counted on
    /// this door -- the serial wire shreds the marks under printk
    /// interleave, so the scripts duplex every verdict line onto
    /// /dev/hvc0 and this door counts the verbatim copies.
    w25fp_mnt: u64,
    w25fp_wr: u64,
    w25fp_rd: u64,
    w25fp_ok: u64,
    w25fp_mk: u64,
    /// W25 (file-mmap): the mmap lane's stage tallies on this door
    /// -- the helper's marks duplex COM1-raw + one held-open hvc0
    /// write, so this door counts the verbatim copies like the
    /// fileio sibling's.
    w25fm_mnt: u64,
    w25fm_map: u64,
    w25fm_wrt: u64,
    w25fm_syn: u64,
    w25fm_fsy: u64,
    w25fm_dsy: u64,
    w25fm_prv: u64,
    w25fm_bus: u64,
    w25fm_vrd: u64,
    w25fm_ok: u64,
    w25fm_mk: u64,
    w25fm_wf: u64,
    w25fm_vf: u64,
}

#[cfg(feature = "w22-virtio-console")]
impl W22ConSink {
    fn flush(&mut self) {
        if self.len == 0 {
            return;
        }
        // W25 (fileio-persist): tally the lane's verdict lines on
        // this door too -- same needles the uart line path counts.
        let s = &self.line[..self.len];
        if w25fp_has(s, b"w25fp-mnt-rc=") {
            self.w25fp_mnt += 1;
        }
        if w25fp_has(s, b"w25fp-wr-done") {
            self.w25fp_wr += 1;
        }
        if w25fp_has(s, b"w25fp-rd-done") {
            self.w25fp_rd += 1;
        }
        if w25fp_has(s, b"w25fp-file-match=1") {
            self.w25fp_ok += 1;
        }
        if w25fp_has(s, b"W25FP-FILE-MARKER") {
            self.w25fp_mk += 1;
        }
        // W25 (file-mmap): the same stage scans on this door --
        // the helper's whole-line hvc0 duplex lands here verbatim.
        if w25fp_has(s, b"w25fm-mnt-rc=0") {
            self.w25fm_mnt += 1;
        }
        if w25fp_has(s, b"w25fm w map va=") {
            self.w25fm_map += 1;
        }
        if w25fp_has(s, b"w25fm w wr ") {
            self.w25fm_wrt += 1;
        }
        if w25fp_has(s, b"w25fm w syn ") {
            self.w25fm_syn += 1;
        }
        if w25fp_has(s, b"w25fm w fsy ") {
            self.w25fm_fsy += 1;
        }
        if w25fp_has(s, b"w25fm w dsy ") {
            self.w25fm_dsy += 1;
        }
        if w25fp_has(s, b"w25fm w prv ") {
            self.w25fm_prv += 1;
        }
        if w25fp_has(s, b"w25fm w bus ") {
            self.w25fm_bus += 1;
        }
        if w25fp_has(s, b"w25fm v rd ") {
            self.w25fm_vrd += 1;
        }
        if w25fp_has(s, b"w25fm v-done match=1") {
            self.w25fm_ok += 1;
        }
        if w25fp_has(s, b"W25FM-SHARED") {
            self.w25fm_mk += 1;
        }
        if w25fp_has(s, b"w25fm-w-fed") {
            self.w25fm_wf += 1;
        }
        if w25fp_has(s, b"w25fm-v-fed") {
            self.w25fm_vf += 1;
        }
        print("[VMM][hvc0] ");
        // SAFETY: the mirror is byte-verbatim -- guest bytes pass
        // through the print door like the [guest] stream's do.
        unsafe {
            print(core::str::from_utf8_unchecked(&self.line[..self.len]));
        }
        print("\n");
        self.len = 0;
        self.lines += 1;
    }

    /// W25 (guest-shell): `needle` appears anywhere in the rolling
    /// tail window (an observed-truth check -- a prompt mid-window
    /// is still the wire's recent word).
    fn tail_has(&self, needle: &[u8]) -> bool {
        let n = needle.len();
        n > 0
            && n <= self.tail_len
            && self.tail[..self.tail_len]
                .windows(n)
                .any(|w| w == needle)
    }

    /// W25 (guest-shell): the tail window ENDS on `needle` -- the
    /// wire's freshest bytes are the prompt (a mid-window copy is
    /// stale context, not the current ask).
    fn tail_ends(&self, needle: &[u8]) -> bool {
        let n = needle.len();
        n > 0 && n <= self.tail_len && self.tail[self.tail_len - n..self.tail_len] == *needle
    }
}

#[cfg(feature = "w22-virtio-console")]
impl ConsoleSink for W22ConSink {
    fn emit(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.txb += 1;
            if self.tail_len == self.tail.len() {
                self.tail.copy_within(1.., 0);
                self.tail_len -= 1;
            }
            self.tail[self.tail_len] = b;
            self.tail_len += 1;
            if b == b'\n' {
                self.flush();
            } else {
                self.line[self.len] = b;
                self.len += 1;
                if self.len == self.line.len() {
                    self.flush();
                }
            }
        }
    }
}

/// W22: the e2e census ledger -- the console datapath counters the
/// `w22con done:` line prints (the negotiation classes ride the
/// shared `W17IoCensus` on the "con" slot; the MSI-X chain rides
/// `W14Msix`; kicks split per queue page like net's `txk`/`rxk`).
#[cfg(feature = "w22-virtio-console")]
#[derive(Default)]
struct W22ConLedger {
    /// Notify-BAR NPFs inside the console's doorbell window.
    bell: u64,
    /// Transmitq doorbell kicks (page 1 of the window).
    txk: u64,
    /// Receiveq doorbell kicks -- buffers posted (page 0).
    rxk: u64,
    /// TX service attempts (one per `service_tx` call).
    atx: u64,
    /// RX service attempts (one per `service_rx` call).
    arx: u64,
    /// TX chains completed -- guest output drained to the sink.
    txc: u64,
    /// RX chains completed -- staged input filled into buffers.
    rxc: u64,
    /// RX bytes written into the guest's buffers.
    rxb: u64,
    /// Used-ring posts across both queues.
    used: u64,
    /// Named service errors (`ConsoleError` returns).
    serr: u64,
    /// Bytes staged through `push_rx` (host->guest input).
    rxst: u64,
}

/// W22: drain the transmitq -- one `service_tx` step per avail
/// chain, IRQ decisions applied through the inject door (blk/net's
/// convention: called on the doorbell NPF and polled every serviced
/// exit -- kicks are advisory under this harness). A latched
/// NEEDS_RESET gates the caller's poll.
#[cfg(feature = "w22-virtio-console")]
fn w22_service_tx(
    dev: &mut console::VirtioConsole,
    sink: &mut W22ConSink,
    scratch: &mut [Option<ValidatedDesc>],
    win_len: u64,
    lapic: &mut con::Lapic,
    msix: &mut W14Msix,
    log: &mut u64,
    led: &mut W22ConLedger,
) {
    let mem = unsafe { core::slice::from_raw_parts_mut(W11_GVA_BASE as *mut u8, win_len as usize) };
    let mut mem = GuestMem::new(mem);
    loop {
        led.atx += 1;
        w25_spinbeat("contx", led.atx);
        match dev.service_tx(&mut mem, sink, scratch) {
            Ok(step) => {
                w14_deliver(lapic, msix, step.irq);
                let Some(c) = step.chain else { return };
                led.used += 1;
                led.txc += 1;
                if *log < 16 {
                    *log += 1;
                    print("[vmm_smoke] w22 tx head=");
                    print_u64(u64::from(c.head));
                    print(" bytes=");
                    print_u64(c.bytes);
                    print("\n");
                }
            }
            Err(e) => {
                led.serr += 1;
                if *log < 16 {
                    *log += 1;
                    print("[vmm_smoke] w22 svc err\n");
                }
                let _ = e;
                return;
            }
        }
    }
}

/// W22: serve the receiveq -- one `service_rx` step per posted
/// chain while staged input remains (the model returns chain=None
/// when the FIFO drains or no buffer is posted). Same advisory-
/// doorbell ruling as TX: the kick means "buffers posted", and the
/// per-exit poll re-serves while `rx_pending_len() > 0`.
#[cfg(feature = "w22-virtio-console")]
fn w22_service_rx(
    dev: &mut console::VirtioConsole,
    scratch: &mut [Option<ValidatedDesc>],
    win_len: u64,
    lapic: &mut con::Lapic,
    msix: &mut W14Msix,
    log: &mut u64,
    led: &mut W22ConLedger,
) {
    let mem = unsafe { core::slice::from_raw_parts_mut(W11_GVA_BASE as *mut u8, win_len as usize) };
    let mut mem = GuestMem::new(mem);
    loop {
        led.arx += 1;
        w25_spinbeat("conrx", led.arx);
        match dev.service_rx(&mut mem, scratch) {
            Ok(step) => {
                w14_deliver(lapic, msix, step.irq);
                let Some(c) = step.chain else { return };
                led.used += 1;
                led.rxc += 1;
                led.rxb += c.bytes;
                if *log < 16 {
                    *log += 1;
                    print("[vmm_smoke] w22 rx head=");
                    print_u64(u64::from(c.head));
                    print(" bytes=");
                    print_u64(c.bytes);
                    print("\n");
                }
            }
            Err(e) => {
                led.serr += 1;
                if *log < 16 {
                    *log += 1;
                    print("[vmm_smoke] w22 svc err\n");
                }
                let _ = e;
                return;
            }
        }
    }
}

/// W24 (hvc0-input): the lane's one-line census -- staged command
/// bytes the host pushed for the guest's hvc0 shell. The wire
/// evidence itself (the `[VMM][hvc0]` echo of each command line,
/// the shell's responses, the prompt tail the teardown flush emits)
/// lands inside the shared w22con line's txb/lines fields.
#[cfg(feature = "w22-virtio-console")]
fn w24hvc0_done(cmdst: u64) {
    print("[vmm_smoke] w24hvc0 done: cmdst=");
    print_u64(cmdst);
    print("\n");
}

/// W25 (guest-shell): the login-session feed state. `stage` walks
/// the session ladder -- 0 waiting on getty's `login:` tail, 1
/// username sent (a `Password:` ask or the `# ` prompt decides
/// next), 2 password sent, 3 command pacing (one script line per
/// `# ` tail), 4 the poweroff line sent. `seq` counts script lines
/// already sent inside stage 3, `tries` bounds username sends
/// against "Login incorrect" reprompts, `fed` counts push_rx-
/// accepted bytes, and `mark` is the sink's TX byte count at the
/// last push -- the freshness gate that makes every input follow
/// new output (the lane's interactivity proof, and the retry
/// pacing guard).
#[cfg(feature = "w22-virtio-console")]
#[derive(Default)]
struct W25ShFeed {
    stage: u8,
    seq: u8,
    tries: u8,
    fed: u64,
    mark: u64,
}

/// W25 (guest-shell): one feed step -- runs after each transmitq
/// service (the wire just moved) and on the park polls. Reads the
/// sink's rolling tail window and pushes at most one line through
/// the staged-input door: `login:` at the tail's end takes the
/// username (bounded re-sends only on a fresh reprompt after a
/// failed login), `Password:` takes the password, each `# ` prompt
/// tail takes the next script line. A stuck session degrades to a
/// census line instead of a byte flood.
#[cfg(feature = "w22-virtio-console")]
fn w25_sh_step(feed: &mut W25ShFeed, con: &mut console::VirtioConsole, sink: &W22ConSink) {
    if con.transport().needs_reset() || sink.txb == feed.mark {
        return;
    }
    let login_prompt = sink.tail_ends(b"login:") || sink.tail_ends(b"login: ");
    let shell_prompt = sink.tail_ends(b"# ");
    let offer: &[u8] = match feed.stage {
        0 if login_prompt => {
            feed.stage = 1;
            feed.tries = 1;
            W25_SH_USER
        }
        1 if sink.tail_has(b"Password:") => {
            feed.stage = 2;
            W25_SH_PASS
        }
        1 if shell_prompt => {
            feed.stage = 3;
            feed.seq = 1;
            W25_SH_SCRIPT[0]
        }
        1 if login_prompt && sink.tail_has(b"ncorrect") && feed.tries < 3 => {
            feed.tries += 1;
            W25_SH_USER
        }
        2 if shell_prompt => {
            feed.stage = 3;
            feed.seq = 1;
            W25_SH_SCRIPT[0]
        }
        3 if shell_prompt && usize::from(feed.seq) < W25_SH_SCRIPT.len() => {
            let i = usize::from(feed.seq);
            feed.seq += 1;
            if usize::from(feed.seq) == W25_SH_SCRIPT.len() {
                feed.stage = 4;
            }
            W25_SH_SCRIPT[i]
        }
        _ => return,
    };
    match con.push_rx(offer) {
        Ok(n) => {
            feed.fed += n as u64;
            feed.mark = sink.txb;
            print("[vmm_smoke] w25sh feed stg=");
            print_u64(u64::from(feed.stage));
            print(" seq=");
            print_u64(u64::from(feed.seq));
            print(" n=");
            print_u64(n as u64);
            print("\n");
        }
        Err(_) => {
            feed.mark = sink.txb;
            print("[vmm_smoke] w25sh feed push_rx refused\n");
        }
    }
}

/// W25 (guest-shell): the lane's one-line census -- session stage
/// reached, script lines sent, and bytes the staged-input door
/// accepted. The wire evidence (the login prompt, the echoed
/// inputs, the answers) lands inside the shared w22con line's
/// txb/lines fields.
#[cfg(feature = "w22-virtio-console")]
fn w25sh_done(feed: &W25ShFeed) {
    print("[vmm_smoke] w25sh done: stg=");
    print_u64(u64::from(feed.stage));
    print(" seq=");
    print_u64(u64::from(feed.seq));
    print(" tries=");
    print_u64(u64::from(feed.tries));
    print(" fed=");
    print_u64(feed.fed);
    print("\n");
}

/// W22: the one-line datapath census -- presented flag, doorbell
/// kicks split per queue, chains/bytes each direction, staged
/// input, used posts, service errors, the sink's line mirror count,
/// and the NEEDS_RESET latch at teardown.
#[cfg(feature = "w22-virtio-console")]
fn w22con_done(present: bool, dev: &console::VirtioConsole, sink: &W22ConSink, c: &W22ConLedger) {
    print("[vmm_smoke] w22con done: present=");
    print_u64(if present { 1 } else { 0 });
    // The negotiation byte verbatim -- the FEATURES_OK+DRIVER_OK
    // handshake lands here (0x0f on a bound device) the same way
    // the siblings' `st=` fields read it.
    print(" st=");
    print_u64(u64::from(dev.transport().device_status()));
    print(" bell=");
    print_u64(c.bell);
    print(" txk=");
    print_u64(c.txk);
    print(" rxk=");
    print_u64(c.rxk);
    print(" txc=");
    print_u64(c.txc);
    print(" txb=");
    print_u64(sink.txb);
    print(" rxc=");
    print_u64(c.rxc);
    print(" rxb=");
    print_u64(c.rxb);
    print(" used=");
    print_u64(c.used);
    print(" rxst=");
    print_u64(c.rxst);
    print(" rxpend=");
    print_u64(dev.rx_pending_len() as u64);
    print(" lines=");
    print_u64(sink.lines);
    print(" serr=");
    print_u64(c.serr);
    print(" nrst=");
    print_u64(if dev.transport().needs_reset() { 1 } else { 0 });
    print("\n");
}

/// W22: the console device's home -- the ~4.3 KiB model (its RX
/// staging FIFO rides inside) lives off the domain stack the
/// halt-path census chain asserts against, the `W12_WIRE`/`W15_CEN`
/// static convention.
#[cfg(feature = "w22-virtio-console")]
static mut W22_CFG: core::mem::MaybeUninit<console::ConsoleDeviceCfg> =
    core::mem::MaybeUninit::uninit();
#[cfg(feature = "w22-virtio-console")]
static mut W22_CON: core::mem::MaybeUninit<console::VirtioConsole<'static>> =
    core::mem::MaybeUninit::uninit();

/// The run leg: returns after the guest halts/shuts down, the bound
/// trips, or the count of named wedge exits crosses their caps.
pub fn run(vm_cptr: u64, gmem_cptr: u64, vcpu_cptr: u64) {
    // ── Contract probe ───────────────────────────────────────────────
    // The info page is always mapped when the spec declares a payload
    // (real contents on Staged, zeroed marker otherwise) — a null
    // magic is the no-payload contract, probed silently.
    let info_page = unsafe { &*(con::PAYLOAD_INFO_VADDR as *const [u8; 4096]) };
    let Some(info) = con::parse_info_page(info_page) else {
        return;
    };
    print("[vmm_smoke] w4 consumer: payload window live, members=");
    print_u64(info.member_count);
    print(" window@");
    print_u64(info.window_slot);
    print(" grants=");
    print_u64(info.grant_base);
    print("..");
    print_u64(info.grant_base + info.grant_count);
    print("\n");
    if info.member_count < 2 {
        print("[vmm_smoke] w4 consumer: needs bzImage + initramfs members\n");
        return;
    }
    let kernel_member = info.members[0];
    let initrd_member = info.members[1];

    // ── 1. bzImage header — file page 0 carries every header field ──
    let hdr_page = unsafe { &*(con::PAYLOAD_HDR_VADDR as *const [u8; 4096]) };
    let file_len = kernel_member.byte_len + kernel_member.skip;
    let bz = match BzImage::parse_prefix(hdr_page, file_len) {
        Ok(b) => b,
        Err(_) => {
            print("[vmm_smoke] w4 consumer: bzImage header parse refused\n");
            return;
        }
    };
    print("[vmm_smoke] w4 bzImage: protocol=");
    print_hex(u64::from(bz.version()));
    print(" code32_start=");
    print_hex(u64::from(bz.code32_start()));
    print(" init_size=");
    print_hex(u64::from(bz.init_size()));
    print(" pref=");
    print_hex(bz.pref_address());
    print("\n");

    // ── 2. The honest RAM plan ───────────────────────────────────────
    let mut cur = PoolCursor {
        next: 0,
        grant_base: info.grant_base,
        grant_count: info.grant_count,
    };
    // The band's honest free room: the declared pools minus the staged
    // window and the object overhead this leg spends.
    let staged_slots = kernel_member.page_count + initrd_member.page_count;
    let free_bytes = info
        .grant_count
        .saturating_mul(4 * 1024 * 1024)
        .saturating_sub((staged_slots + 16) * 4096);
    let Some(plan) = con::plan_layout(
        &bz,
        kernel_member.page_count,
        initrd_member.byte_len,
        initrd_member.page_count,
        free_bytes,
    ) else {
        print("[vmm_smoke] w4 plan: payload needs more RAM than the grant band carries\n");
        return;
    };
    print("[vmm_smoke] w4 plan: ram=");
    print_hex(plan.ram_size);
    print(" kernel=[0x100000,");
    print_hex(plan.kernel_end_gpa);
    print(") initrd=[");
    print_hex(plan.initrd_gpa);
    print(",");
    print_hex(plan.initrd_end_gpa);
    print(")\n");

    // ── 3. Guest-RAM map ─────────────────────────────────────────────
    //    Zeros first (the largest span), then the payload windows, then
    //    the authored pages — disjoint GPAs, one interval family each.
    let perms_rw = GMAP_PERM_READ | GMAP_PERM_WRITE;
    let perms_rwx = perms_rw | GMAP_PERM_EXEC;
    let (runs, nruns) = con::zero_runs(&plan);
    // W21 (cf9-reset): the map itself parks in BSS -- at 256 recs it
    // is 8 KiB, and stacked on the domain's deepest census chain it
    // pushed `w9_halt_census`'s live depth past the 32 KiB provision
    // (the lane hit the named bound on the first gen-1 halt).
    let mut gmap = unsafe { &mut *core::ptr::addr_of_mut!(GPA_MAP) };
    // The authored pages claim `recs` FIRST: the zero legs push
    // one record per ~4096-page window commit, and for a 768 MiB
    // guest that count alone overflows the table's 64-slot budget --
    // the late pushes used to drop silently, so `find` missed
    // LAPIC_STUB_GPA and `gmap.read`/`write` at the stub returned
    // 0 forever (mmio_sync dead, the tick census all-zero).
    // Pushing here costs nothing -- the GPAs are carve-outs that no
    // zero run covers, and the records only gate `read`/`write`;
    // the frames land in section 5 as before.
    gmap.push(ZPAGE_GPA as u64, 1, con::AUTHORED_SLOT_BASE, 1);
    gmap.push(CMDLINE_GPA as u64, 1, con::AUTHORED_SLOT_BASE + 1, 1);
    gmap.push(GDT_GPA as u64, 1, con::AUTHORED_SLOT_BASE + 2, 1);
    gmap.push(ACPI_GPA as u64, 1, con::AUTHORED_SLOT_BASE + 3, 1);
    gmap.push(con::LAPIC_STUB_GPA, 1, con::AUTHORED_SLOT_BASE + 4, 1);
    // W11 (virtio-blk): flat-window install state. Frames are mapped
    // into the window AT MINT TIME — once a cap moves into its
    // radix-12 window cnode, an index-0 position shares its cptr
    // with the containing CNode and can never be re-resolved for
    // `SYS_VSPACE_MAP_FRAME` (its `cptr_has_remaining_bits` stops the
    // walk at level 1 and returns the CNode cap itself).
    let mut w11_win_ok = true;
    let mut w11_hole_gpa = u64::MAX;
    let mut zwin = 0u64;
    let mut zfill = 0u64;
    let mut zeros_total = 0u64;
    let mut zeros_huge = 0u64;
    for run in runs.iter().take(nruns) {
        let mut done = 0u64;
        while done < run.pages {
            // CDT-arena honest bound: the zero legs mint at the pool's
            // 2 MiB shape wherever the run hands a leaf — a per-4 KiB
            // commit at this size (~10.6 K pages) wants ~10.6 K CDT
            // nodes, past the raise the worklist stack margin permits.
            // A 2 MiB frame is one node, mapped as one PD-PS leaf by
            // the same `SYS_GMEM_MAP` door.
            let gpa_here = run.gpa + done * 4096;
            if run.pages - done >= 512 && (gpa_here & 0x1F_FFFF) == 0 {
                if zfill == 4096 {
                    zwin += 1;
                    zfill = 0;
                }
                if zwin >= con::ZERO_WIN_COUNT {
                    print("[vmm_smoke] w4 zeros over the window budget\n");
                    return;
                }
                if zfill == 0
                    && !cur.object(con::ZERO_WIN_SLOT_BASE + zwin, CAP_TYPE_CNODE, 12)
                {
                    print("[vmm_smoke] w4 zero-window cnode retype failed\n");
                    return;
                }
                if !cur.object(con::CONSUMER_WORK_SLOT, CAP_TYPE_FRAME, 21) {
                    print("[vmm_smoke] w4 zero-frame retype: grant band spent\n");
                    return;
                }
                // W11: mint-time map — the cap is still at a root
                // slot; after `cnode_move` into the window an
                // index-0 leaf becomes unresolvable.
                if w11_win_ok
                    && vspace_map_frame(
                        con::CONSUMER_WORK_SLOT,
                        W11_GVA_BASE + gpa_here,
                        FRAME_MAP_WRITE,
                    ) != 0
                {
                    w11_win_ok = false;
                }
                if gmem_map(gmem_cptr, con::CONSUMER_WORK_SLOT, gpa_here, perms_rwx)
                    .is_err()
                {
                    print("[vmm_smoke] w4 zero-huge gmem_map failed\n");
                    return;
                }
                // The mapped frame's cap must outlive the mapping —
                // park it in the zero window like the 4 KiB legs.
                if cnode_move(
                    con::CONSUMER_WORK_SLOT,
                    con::ZERO_WIN_SLOT_BASE + zwin,
                    zfill,
                )
                .is_err()
                {
                    print("[vmm_smoke] w4 zero-huge handoff failed\n");
                    return;
                }
                gmap.push(
                    gpa_here,
                    512,
                    con::ZERO_WIN_SLOT_BASE + zwin + (zfill << 12),
                    512,
                );
                zfill += 1;
                zeros_huge += 1;
                done += 512;
                continue;
            }
            if zfill == 4096 {
                zwin += 1;
                zfill = 0;
            }
            if zwin >= con::ZERO_WIN_COUNT {
                print("[vmm_smoke] w4 zeros over the window budget\n");
                return;
            }
            if zfill == 0 {
                if !cur.object(con::ZERO_WIN_SLOT_BASE + zwin, CAP_TYPE_CNODE, 12) {
                    print("[vmm_smoke] w4 zero-window cnode retype failed\n");
                    return;
                }
            }
            // Stop the batch at the next 2 MiB boundary — the aligned
            // interior must hand the leaf leg a full 512-page run.
            let boundary = (0x20_0000 - (gpa_here & 0x1F_FFFF)) / 4096;
            let take = core::cmp::min(
                core::cmp::min(4096 - zfill, run.pages - done),
                boundary,
            );
            for w11_k in 0..take {
                if !cur.frame(con::CONSUMER_WORK_SLOT) {
                    print("[vmm_smoke] w4 zero-frame retype: grant band spent\n");
                    return;
                }
                // W11: mint-time map (same index-0 unresolvability
                // as the huge leg above).
                if w11_win_ok
                    && vspace_map_frame(
                        con::CONSUMER_WORK_SLOT,
                        W11_GVA_BASE + gpa_here + w11_k * 4096,
                        FRAME_MAP_WRITE,
                    ) != 0
                {
                    w11_win_ok = false;
                }
                if cnode_move(con::CONSUMER_WORK_SLOT, con::ZERO_WIN_SLOT_BASE + zwin, zfill)
                    .is_err()
                {
                    print("[vmm_smoke] w4 zero-frame handoff failed\n");
                    return;
                }
                zfill += 1;
                zeros_total += 1;
            }
            if !commit_window(
                gmem_cptr,
                con::ZERO_WIN_SLOT_BASE + zwin,
                run.gpa + done * 4096,
                perms_rwx,
                take,
                zfill - take,
            ) {
                return;
            }
            gmap.push(
                run.gpa + done * 4096,
                take,
                con::ZERO_WIN_SLOT_BASE + zwin + ((zfill - take) << 12),
                1,
            );
            done += take;
        }
    }
    print("[vmm_smoke] w4 guest zeros=");
    print_u64(zeros_total);
    print(" (+");
    print_u64(zeros_huge);
    print("x2MiB)");
    print(" frames in ");
    print_u64(zwin + 1);
    print(" windows\n");

    // ── 4. The payload window commits ────────────────────────────────
    if !commit_window(
        gmem_cptr,
        info.window_slot,
        KERNEL_GPA as u64,
        perms_rwx,
        kernel_member.page_count,
        kernel_member.first_slot,
    ) {
        return;
    }
    gmap.push(
        KERNEL_GPA as u64,
        kernel_member.page_count,
        info.window_slot + (kernel_member.first_slot << 12),
        1,
    );
    // W19 (second-boot): keep the member's GPA span so the
    // post-commit probe/scrub can route page-0 reads to the loader's
    // parked hdr-page map -- the pushed `recs` entry is the one the
    // 64-slot overflow drops.
    gmap.mem_base = KERNEL_GPA as u64;
    gmap.mem_pages = kernel_member.page_count;
    if !commit_window(
        gmem_cptr,
        info.window_slot,
        plan.initrd_gpa,
        perms_rw,
        initrd_member.page_count,
        initrd_member.first_slot,
    ) {
        return;
    }
    gmap.push(
        plan.initrd_gpa,
        initrd_member.page_count,
        info.window_slot + (initrd_member.first_slot << 12),
        1,
    );

    // ── 5. Authored pages ────────────────────────────────────────────
    let acpi_img_layout = acpi::layout(ACPI_GPA as u64);
    let mut slot = con::AUTHORED_SLOT_BASE;
    // Zero page — `boot_params` over the header copy. W17: the
    // payload e820 reserve lands on top of the stock build (the
    // build helper's table shape is pin-frozen).
    if !authored_frame(&mut cur, slot, |page| {
        zeropage::build(
            page,
            &bz,
            &ZeroPageInputs {
                ram_size: plan.ram_size,
                cmdline_gpa: CMDLINE_GPA,
                cmdline_len: (CMDLINE.len() - 1) as u32,
                initrd_gpa: plan.initrd_gpa as u32,
                initrd_size: initrd_member.byte_len as u32,
                acpi_rsdp_gpa: acpi_img_layout.rsdp,
            },
        )
        .is_ok()
            && {
                // W17 (clean-reboot): the bzImage span and the
                // initrd span ride e820 RESERVED entries so a
                // committed reset's second boot still reads them
                // intact -- the first boot's allocator would
                // otherwise recycle the initrd pages after
                // unpack. `build()` emits two entries; the
                // payload reserve appends two more and rewrites
                // the count.
                w17r_reserve_payload(
                    page,
                    plan.kernel_end_gpa,
                    plan.initrd_gpa,
                    plan.initrd_end_gpa,
                );
                true
            }
    }) {
        print("[vmm_smoke] w4 zero-page frame failed\n");
        return;
    }
    // W24 (ap-bringup-bound): the authored sub-1MiB pages model
    // conventional RAM -- silicon serves them executable, the way
    // the zero runs and the cmdline page are already committed.
    // The RW authoring strictness had no analog on hardware: a cold
    // AP marching low RAM faulted on the missing EXEC at the ZPAGE
    // (post-SIPI exec EPT violation at 0x7000), and the same
    // artificial deny waited at GDT/ACPI. The initrd window keeps
    // perms_rw -- a high-GPA data payload outside this class.
    if gmem_map(gmem_cptr, slot, ZPAGE_GPA as u64, perms_rwx).is_err() {
        print("[vmm_smoke] w4 zero-page gmem_map failed\n");
        return;
    }
    if w11_win_ok
        && vspace_map_frame(slot, W11_GVA_BASE + ZPAGE_GPA as u64, FRAME_MAP_WRITE) != 0
    {
        w11_win_ok = false;
    }
    slot += 1;
    // Cmdline.
    if !authored_frame(&mut cur, slot, |page| {
        page[..CMDLINE.len()].copy_from_slice(CMDLINE);
        true
    }) || gmem_map(gmem_cptr, slot, CMDLINE_GPA as u64, perms_rwx).is_err()
    {
        print("[vmm_smoke] w4 cmdline frame failed\n");
        return;
    }
    if w11_win_ok
        && vspace_map_frame(slot, W11_GVA_BASE + CMDLINE_GPA as u64, FRAME_MAP_WRITE)
            != 0
    {
        w11_win_ok = false;
    }
    slot += 1;
    // GDT + the busy-TSS descriptor (index 1) + the TSS image itself at
    // TSS_GPA — the frame page covers 0x9000..0xA000 so both land in
    // one authored page.
    if !authored_frame(&mut cur, slot, |page| {
        let mut gd = [0u8; gdt::BOOT_GDT_LEN];
        gdt::build(&mut gd);
        let tss = gdt::encode_descriptor(
            con::TSS_GPA as u32,
            con::TSS_LIMIT as u32,
            con::TSS_DESC_ACCESS,
            0,
        );
        gd[gdt::DESC_LEN..2 * gdt::DESC_LEN].copy_from_slice(&tss.to_le_bytes());
        page[..gdt::BOOT_GDT_LEN].copy_from_slice(&gd);
        true
    }) || gmem_map(gmem_cptr, slot, GDT_GPA as u64, perms_rwx).is_err()
    {
        print("[vmm_smoke] w4 gdt frame failed\n");
        return;
    }
    if w11_win_ok
        && vspace_map_frame(slot, W11_GVA_BASE + GDT_GPA as u64, FRAME_MAP_WRITE) != 0
    {
        w11_win_ok = false;
    }
    slot += 1;
    // ACPI band page — RSDP/XSDT/FADT/MADT/DSDT at 0xF0000.
    if !authored_frame(&mut cur, slot, |page| {
        let mut img = [0u8; acpi::ACPI_IMAGE_LEN];
        let ids: &[u32] = if cfg!(feature = "ext-smp-ipi") {
            &[0, 1]
        } else {
            &[0]
        };
        if acpi::emit_all(&mut img, ACPI_GPA as u64, ids, plan.ram_size).is_err() {
            return false;
        }
        page[..acpi::ACPI_IMAGE_LEN].copy_from_slice(&img);
        true
    }) || gmem_map(gmem_cptr, slot, ACPI_GPA as u64, perms_rwx).is_err()
    {
        print("[vmm_smoke] w4 acpi frame failed\n");
        return;
    }
    if w11_win_ok
        && vspace_map_frame(slot, W11_GVA_BASE + ACPI_GPA as u64, FRAME_MAP_WRITE) != 0
    {
        w11_win_ok = false;
    }
    slot += 1;
    // LAPIC MMIO stub — a zero page swallowing legacy lapic probes.
    if !cur.frame(slot)
        || (!cfg!(feature = "ext-smp-ipi")
            && gmem_map(gmem_cptr, slot, con::LAPIC_STUB_GPA, perms_rw).is_err())
    {
        print("[vmm_smoke] w4 lapic stub frame failed\n");
        return;
    }
    if w11_win_ok
        && vspace_map_frame(
            slot,
            W11_GVA_BASE + con::LAPIC_STUB_GPA,
            FRAME_MAP_WRITE,
        ) != 0
    {
        w11_win_ok = false;
    }
    slot += 1;
    // W9 census: the authored band's `gmap` records went in before
    // the zero legs (section 3 head) -- the flat slot cptr is the
    // slot itself either way.
    print("[vmm_smoke] w4 gmem committed: kernel+initrd+zeros+authored\n");
    // corr-w15-exception-delivery (F-W15ED-REV-1): the record count
    // the silent-drop class hid -- every push past `recs` capacity
    // now lands in `dropped` instead of shadowing a door.
    print("[vmm_smoke] w4 gmem recs=");
    print_u64(gmap.len as u64);
    print(" dropped=");
    print_u64(gmap.dropped);
    print("\n");

    // ── W11 (virtio-blk): flat window, scratch disk, device ─────────
    // (a) Flat VA window aliasing every committed guest-RAM cap at
    //     W11_GVA_BASE + gpa — GuestMem is a contiguous slice, so the
    //     model needs one flat view; GpaMap::read is re-pointed
    //     through it (SYS_FRAME_UNMAP tears every caller mapping of a
    //     cap — the legacy read path would rip the model's window).
    //     A partial install degrades honestly: the device is dropped
    //     (w11_present stays false) and census reads fall back to the
    //     map→copy→unmap path.
    let mut w11_win_len = 0u64;
    {
        // Payload window members — their caps are parked in the
        // init-staged radix-12 window cnode (`info.window_slot`).
        // Every index resolves through the cptr encoding except 0,
        // which shares its cptr with the containing CNode itself --
        // so member frames stage from index 1 by the info-page
        // contract (w22: index 0 used to hold the kernel member's
        // first page, unreachable for reads, writes, or the reset
        // snapshot). The skip below still guards any index-0 page a
        // future contract might park; the scratch cover then keeps
        // the window one live mapping while the model fails
        // descriptor overlaps on it (mem_gap).
        for (member, gpa) in [
            (kernel_member, KERNEL_GPA as u64),
            (initrd_member, plan.initrd_gpa),
        ] {
            for j in 0..member.page_count {
                if member.first_slot + j == 0 {
                    w11_hole_gpa = gpa + j * 4096;
                    continue;
                }
                if w11_win_ok
                    && vspace_map_frame(
                        info.window_slot + ((member.first_slot + j) << 12),
                        W11_GVA_BASE + gpa + j * 4096,
                        FRAME_MAP_WRITE,
                    ) != 0
                {
                    print("[vmm_smoke] w11 window map failed gpa=");
                    print_hex(gpa + j * 4096);
                    print("\n");
                    w11_win_ok = false;
                }
            }
        }
        // The hole's scratch cover — aliases no guest page; the
        // model's mem_gap refuses descriptor overlaps on it.
        if w11_hole_gpa != u64::MAX {
            if cur.frame(slot)
                && vspace_map_frame(
                    slot,
                    W11_GVA_BASE + w11_hole_gpa,
                    FRAME_MAP_WRITE,
                ) == 0
            {
                slot += 1;
            } else {
                print("[vmm_smoke] w11 hole cover failed\n");
                w11_win_ok = false;
            }
        }
        if w11_win_ok {
            w11_win_len = plan.ram_size;
            // W13: `GpaMap::read` fences flat reads on `gpa >=
            // win_len`, but the window aliases every committed page,
            // not just guest RAM — the LAPIC stub at 0xFEE0_0000 sits
            // far above `ram_size`, so a `ram_size` bound leaves the
            // stub unreadable and `mmio_sync` dead. Give the map its
            // own bound stretched over the stub (the BAR3 commits
            // already stretch `win_len` past unmapped gaps the same
            // way); the GuestMem bound stays `ram_size` so device-DMA
            // validation is unchanged.
            gmap.set_window(
                W11_GVA_BASE,
                w11_win_len.max(con::LAPIC_STUB_GPA + 0x1000),
            );
            gmap.hole_gpa = w11_hole_gpa;
            print("[vmm_smoke] w11 flat window gva=");
            print_hex(W11_GVA_BASE);
            print(" len=");
            print_hex(w11_win_len);
            print("\n");
        }
    }

    // (a2) The second-boot member snapshot -- grant-band 2 MiB frames
    //      at W11_SNAP_VA holding the member's file-pristine bytes for
    //      the commit's restore. Taken while the flat window still
    //      shows staged bytes (before the first entry): the window
    //      frames ARE the member's EPT frames, so no pristine twin
    //      exists anywhere else. 8 frames cover the ~0xDE0_000 image
    //      at 8 arena nodes -- the stage band cannot carry the member
    //      in .bss.
    let mut w19sb_snap_n = 0u64;
    if w11_win_len != 0 {
        let mut w19sb_snap_ok = true;
        for i in 0..W19SB_SNAP_FRAMES {
            if !cur.object(slot, CAP_TYPE_FRAME, 21)
                || vspace_map_frame(slot, W11_SNAP_VA + i * 0x20_0000, FRAME_MAP_WRITE) != 0
            {
                print("[vmm_smoke] w19sb snap frame failed\n");
                w19sb_snap_ok = false;
                break;
            }
            slot += 1;
        }
        if w19sb_snap_ok {
            w19sb_snap_n = w19sb_snap_store(kernel_member, W19SB_SNAP_FRAMES * 512);
        }
    }
    // (b) The generated scratch disk — grant-band 2 MiB frames at
    //     W11_DISK_VA (provenance: zero + 0x55AA MBR signature + the
    //     VERIDIAN-W11 tag in sector 1 — a scratch device for the
    //     probe leg, not a rootfs; ADR §decision-5).
    // W22 (blk-persist): before the scratch tag lands, look for the
    //     lane's authored disk image staged as the initramfs'
    //     `disk.img` member -- the flat window aliases the member
    //     frames, so the archive is read in place and the image
    //     copied once into the private disk frames before first
    //     entry. The image IS the model's backing: it already
    //     carries its own 0x55AA + VERIDIAN-W22-BLKIMG provenance,
    //     and the VMM-private frames survive the reset door
    //     untouched (the commit restages only the five authored
    //     GPAs) -- the image-backed store that makes cross-boot
    //     persistence provable. `w22_img_ref_va` keeps the member
    //     copy's address as the pristine reference the teardown
    //     diff compares the live backing against (the initrd span
    //     is e820-reserved, so the guest never recycles it).
    let mut w22_img_len = 0u64;
    let mut w22_img_ref_va = 0u64;
    let mut w11_disk_ok = true;
    for i in 0..W11_DISK_FRAMES {
        if !cur.object(slot, CAP_TYPE_FRAME, 21)
            || vspace_map_frame(slot, W11_DISK_VA + i * 0x20_0000, FRAME_MAP_WRITE)
                != 0
        {
            print("[vmm_smoke] w11 disk frame commit failed\n");
            w11_disk_ok = false;
            break;
        }
        slot += 1;
    }
    if w11_disk_ok {
        let initrd_va = W11_GVA_BASE + plan.initrd_gpa;
        let img = if w11_win_len != 0 {
            let ar = unsafe {
                core::slice::from_raw_parts(
                    initrd_va as *const u8,
                    initrd_member.byte_len as usize,
                )
            };
            w22_newc_find(ar, b"disk.img")
        } else {
            None
        };
        if let Some((img_off, img_len)) = img {
            let use_len = (img_len as u64).min(W11_DISK_FRAMES * 0x20_0000) & !511;
            unsafe {
                core::ptr::copy_nonoverlapping(
                    (initrd_va + img_off as u64) as *const u8,
                    W11_DISK_VA as *mut u8,
                    use_len as usize,
                );
            }
            w22_img_len = use_len;
            w22_img_ref_va = initrd_va + img_off as u64;
            print("[vmm_smoke] w22 img staged bytes=");
            print_u64(use_len);
            print(" sectors=");
            print_u64(use_len / 512);
            print(" off=");
            print_hex(img_off as u64);
            print("\n");
        } else {
            unsafe {
                let p = W11_DISK_VA as *mut u8;
                *p.add(510) = 0x55;
                *p.add(511) = 0xAA;
                let tag = b"VERIDIAN-W11-PTVBLK";
                core::ptr::copy_nonoverlapping(tag.as_ptr(), p.add(512), tag.len());
            }
            print("[vmm_smoke] w22 img absent (scratch backing)\n");
        }
        print("[vmm_smoke] w11 disk committed sectors=");
        print_u64(if w22_img_len != 0 {
            w22_img_len / 512
        } else {
            W11_DISK_SECTORS
        });
        print("\n");
    }
    // (c) The device model — presented only when the window AND the
    //     disk committed; otherwise bus 0 dev 2 fn 0 decodes dead and
    //     the guest boots deviceless (the honest bound, not a fake).
    //     W22: capacity is the image's real sector count when a staged
    //     image loaded -- BLKGETSIZE64 in the guest reports the host
    //     file's size, never the scratch window's larger bound.
    let w11_sectors = if w22_img_len != 0 {
        w22_img_len / 512
    } else {
        W11_DISK_SECTORS
    };
    // The cfg image lives in a static slot -- the transport binds a
    // `&'static BlkDeviceCfg` -- rewritten once here with the loaded
    // image's real capacity before the device binds it (the same
    // static-slot pattern `W15_CEN` uses).
    static mut W11_BLK_CFG: blk::BlkDeviceCfg =
        blk::BlkDeviceCfg::new(W11_DISK_SECTORS);
    unsafe {
        *core::ptr::addr_of_mut!(W11_BLK_CFG) =
            blk::BlkDeviceCfg::new(w11_sectors);
    }
    let mut w11_disk = W11Disk {
        va: W11_DISK_VA,
        sectors: w11_sectors,
        serial: if w22_img_len != 0 {
            b"veridian-w22-blkimg"
        } else {
            b"veridian-w11-scratch"
        },
    };
    let mut w11_blk = blk::VirtioBlk::new(
        unsafe { &*core::ptr::addr_of!(W11_BLK_CFG) },
        W11_QMAX,
        plan.ram_size,
    );
    if w11_hole_gpa != u64::MAX {
        // The scratch-covered hole is not backed memory — descs
        // overlapping it fail the chain, never serve stale bytes.
        w11_blk.set_mem_gap(w11_hole_gpa, w11_hole_gpa + 4096);
    }
    let w11_present = w11_disk_ok && w11_win_len != 0;
    // W13 (pci-hostbridge): the honest CF8 CONFIG_ADDRESS latch --
    // byte-windowed sub-dword semantics, routed through the
    // `w11_cfg_decode` shim into `PciCf8::route`.
    let mut w11_cf8 = pcihost::PciCf8::new();
    // BAR3 (MSI-X) leg state: the guest-written base is shadowed
    // bit-faithfully for cfg read-back; the *internal* base stays
    // pinned at ram_size (one extra page covers it in the window).
    let mut w11_bar3_shadow = 0u32;
    let mut w11_bar3_written = false;
    let mut w11_bar3_probe = false;
    let mut w11_bar3_gpa = 0u64; // guest-visible committed base (0 = unarmed)
    // W21 (cf9-reset): the cnode slot of the pin frame backing this
    // BAR3 -- model-side state that survives a platform reset like the
    // transport itself; 0 = the pin page is not armed yet.
    let mut w11_bar3_pin_slot = 0u64;
    let mut w11_bar3_log = 0u64;
    // Notify-BAR leg state: the doorbell page is gmem-mapped lazily on
    // first NPF (an unmapped doorbell write cannot retire — EPT exits
    // do not advance RIP).
    // GPA of the currently gmem-mapped notify page (0 = unmapped);
    // re-keyed on a BAR re-write so a moved notify BAR re-maps.
    let mut w11_notify_gpa = 0u64;
    let mut w11_notify_log = 0u64;
    let mut w11_svc_log = 0u64;
    let mut w11_scratch = [None::<ValidatedDesc>; { W11_QMAX as usize + 8 }];
    // W14 (virtio-blk E2E): the datapath ledger -- every decoded
    // chain, sector count, status byte, door decision, and the staged
    // probe script land verbatim for the `w14 done:` census.
    let mut w14_cen = W14BlkCensus::new();
    // W22 (blk-persist): the reset-commit census snapshot -- the
    // ledger at a commit instant IS the just-ended boot's totals
    // (the census accumulates across boots; teardown's boot-2
    // figures are the delta from this point).
    let mut w22_b1_out = 0u64;
    let mut w22_b1_wsec = 0u64;
    let mut w22_b1_flush = 0u64;
    let mut w22_b1_in = 0u64;
    let mut w22_b1_rsec = 0u64;
    let mut w22_b1_dsc = 0u64;
    let mut w22_b1_chains = 0u64;
    // W15 (blk-mount): the bind-progression ledger -- sampled on
    // every poll so the status byte's negotiation verdict lands
    // verbatim (probed-and-stopped vs driven vs never-touched).
    let mut w15_blk_bind = W15BlkBind::default();
    if w11_present {
        print("[vmm_smoke] w11 virtio-blk present: pci 00:02.0 id 0x1042\n");
    } else {
        print("[vmm_smoke] w11 virtio-blk NOT presented (bound)\n");
    }

    // ── W12 (virtio-net): the guest-visible network device ─────────
    // The §5.1 model on the same transport/window — presented only
    // when the flat window committed (no scratch image is needed:
    // the wire is scripted by design — the ADR's R-5 bound holds:
    // the model serves authored frames, nothing crosses a real
    // link). Otherwise bus 0 dev 3 fn 0 decodes dead — honest,
    // never a fake.
    // W20: LINK_UP -- the scripted wire serves RX frames and
    // drains TX chains, so the link is live by construction.
    // With LINK_DOWN the guest's linkwatch deactivates the qdisc
    // (noop) and every egress drops below ndo_start_xmit: the
    // avail ring never advances and txk can never fire.
    static W12_CFG: net::NetDeviceCfg =
        net::NetDeviceCfg::new(net::LEG_MAC, net::STATUS_LINK_UP);
    let mut w12_net = net::VirtioNet::new(&W12_CFG, W11_QMAX, plan.ram_size);
    if w11_hole_gpa != u64::MAX {
        // Same hole ruling as blk: descs overlapping the scratch
        // cover fail routed, never serve stand-in bytes.
        w12_net.set_mem_gap(w11_hole_gpa, w11_hole_gpa + 4096);
    }
    let w12_present = w11_win_len != 0;
    // W21: the wire state lives in `W12_WIRE` (zeroed static) —
    // every field is 0-valid except `rx_served`, stamped MAX here
    // (any real epoch from `rx_len` is > 0).
    let w12_wire = unsafe { &mut *core::ptr::addr_of_mut!(W12_WIRE) };
    w12_wire.rx_served = u64::MAX;
    // Net's own BAR3 leg state — pinned one page above blk's so the
    // two MSI-X pages never alias inside the flat window.
    let mut w12_bar3_shadow = 0u32;
    let mut w12_bar3_written = false;
    let mut w12_bar3_probe = false;
    let mut w12_bar3_gpa = 0u64;
    let mut w12_bar3_pin_slot = 0u64;
    let mut w12_bar3_log = 0u64;
    // Notify-BAR leg state (two doorbell pages — rxq + txq, each at
    // its own NOTIFY_MULTIPLIER stride; mapped page-by-page).
    // Bitmask of mapped page indexes within the notify window —
    // net has TWO doorbell pages, so a single "currently mapped"
    // cursor would re-map an already-mapped page and trip the
    // map-failure bound on the second round trip.
    let mut w12_notify_map = 0u64;
    // The base the mask was armed against — a BAR rewrite re-keys
    // (the old pages stay mapped but stop matching the new window).
    let mut w12_notify_base = 0u64;
    let mut w12_notify_log = 0u64;
    let mut w12_svc_log = 0u64;
    let mut w12_scratch = [None::<ValidatedDesc>; { W11_QMAX as usize + 8 }];
    // W15 (net-bind): the e2e census — enumeration surface, the
    // negotiation transcript classes, doorbell kicks, model-door
    // chains in both directions, and inject-door dispositions
    // (the staged legs of docs/adr/W15_NET_BIND.md).
    let w15_cen = unsafe { &mut *core::ptr::addr_of_mut!(W15_CEN) };
    // W17 (userspace-bind): the blk/rng slots' negotiation ledgers --
    // same register-class grammar as the net census plus doorbell
    // kicks and bounded cfg/io transcripts per function. `w17_ipi_gate`
    // bounds the armed-but-IF-held IPI trace at the inject door.
    let mut w17_blk = W17IoCensus::default();
    let mut w17_rng = W17IoCensus::default();
    let mut w17_ipi_gate = 0u64;
    if w12_present {
        print("[vmm_smoke] w12 virtio-net present: pci 00:03.0 id 0x1041\n");
    } else {
        print("[vmm_smoke] w12 virtio-net NOT presented (bound)\n");
    }

    // -- W13 (pci-hostbridge): the 00:00.0 host bridge ---------------
    // The guest's `pci_sanity_check` (the scan behind
    // `pci_direct_probe`) requires a host-bridge class -- or an
    // Intel/Compaq vendor or a VGA class -- at some bus-0 devfn
    // before it installs `raw_pci_ops` at all; without 00:00.0 the
    // probe declared "No config space access function" and every
    // virtio function stayed guest-invisible (rev-w13-virtio-rng
    // F-1). The model carries the i440FX 82441FX PMC identity
    // (0x8086:0x1237) which satisfies BOTH the class and the vendor
    // predicates. The corr-w13-virtio-rng lane's minimal 00:00.0 arm
    // was in flight but unmerged at this lane's base, so the bridge
    // mounts here per the w11 arm convention (its rng joins the
    // pcihost topology at dev 4 on merge).
    let mut w13_host = pcihost::PciHostBridge::new();
    // The leg's slot names stay the sibling-pin surface; the pcihost
    // topology table must agree with them (the w13 rng mounts dev 4).
    debug_assert!(u64::from(pcihost::DEV_VIRTIO_BLK) == W11_PCI_DEVNO);
    debug_assert!(u64::from(pcihost::DEV_VIRTIO_NET) == W12_PCI_DEVNO);
    debug_assert!(u64::from(pcihost::DEV_VIRTIO_RNG) == W13_PCI_DEVNO);
    let mut w13_pci = pcihost::PciCensus::default();
    print("[vmm_smoke] w13 pci host-bridge present: pci 00:00.0 id 0x1237\n");

    // -- W13 (virtio-rng): the guest-visible entropy device ----------
    // The sec 5.5 model on the same transport/window -- presented only
    // when the flat window committed (the model needs no image: spec
    // sec 5.5.1 defines no cfg and no feature bits). Otherwise bus 0
    // dev 4 fn 0 decodes dead -- honest, never a fake.
    static W13_CFG: rng::RngDeviceCfg = rng::RngDeviceCfg::new();
    let mut w13_rng = rng::VirtioRng::new(&W13_CFG, W11_QMAX, plan.ram_size);
    if w11_hole_gpa != u64::MAX {
        // Same hole ruling as blk/net: descs overlapping the scratch
        // cover fail routed, never serve stand-in bytes.
        w13_rng.set_mem_gap(w11_hole_gpa, w11_hole_gpa + 4096);
    }
    let w13_present = w11_win_len != 0;
    let mut w13_entropy = W13Entropy {
        s: W13_RNG_SEED,
        fills: 0,
        bytes: 0,
        fp: [[0u8; 8]; 16],
    };
    // Rng's own BAR3 leg state -- pinned one page above net's so the
    // three MSI-X pages never alias inside the flat window.
    let mut w13_bar3_shadow = 0u32;
    let mut w13_bar3_written = false;
    let mut w13_bar3_probe = false;
    let mut w13_bar3_gpa = 0u64;
    let mut w13_bar3_pin_slot = 0u64;
    let mut w13_bar3_log = 0u64;
    // Notify-BAR leg state: one doorbell page (the single requestq),
    // gmem-mapped lazily on first NPF -- blk's single-cursor scheme.
    let mut w13_notify_gpa = 0u64;
    let mut w13_notify_log = 0u64;
    let mut w13_svc_log = 0u64;
    // W19 (rng-bind): served-request counter -- one bump per
    // requestq chain the device completes (the guest's entropy
    // pulls -- 3 bind-time fills + each gated read).
    let mut w19_rng_req = 0u64;
    let mut w13_scratch = [None::<ValidatedDesc>; { W11_QMAX as usize + 8 }];
    if w13_present {
        print("[vmm_smoke] w13 virtio-rng present: pci 00:04.0 id 0x1044\n");
    } else {
        print("[vmm_smoke] w13 virtio-rng NOT presented (bound)\n");
    }

    // -- W22 (virtio-console): the guest-visible console device -------
    // The sec 5.3 model (phase 31.3, host-pinned `r31_3`) on the same
    // transport/window -- presented only when the flat window
    // committed. The whole leg is feature-gated: without
    // `w22-virtio-console` the build carries none of this and bus 0
    // dev 5 fn 0 decodes absent, byte-identical to the pre-lane
    // stream. The device home is a static pair (`W22_CFG`/`W22_CON`)
    // like `W12_WIRE` -- the model embeds a 4 KiB RX staging FIFO the
    // domain-stack census chain must not price.
    #[cfg(feature = "w22-virtio-console")]
    debug_assert!(u64::from(pcihost::DEV_VIRTIO_CONSOLE) == W22_PCI_DEVNO);
    #[cfg(feature = "w22-virtio-console")]
    let w22_con = unsafe {
        let cfg = &mut *core::ptr::addr_of_mut!(W22_CFG);
        cfg.write(console::ConsoleDeviceCfg::new(80, 25));
        let dev = &mut *core::ptr::addr_of_mut!(W22_CON);
        dev.write(console::VirtioConsole::new(
            cfg.assume_init_ref(),
            W11_QMAX,
            plan.ram_size,
        ));
        dev.assume_init_mut()
    };
    #[cfg(feature = "w22-virtio-console")]
    if w11_hole_gpa != u64::MAX {
        // Same hole ruling as blk/net/rng: descs overlapping the
        // scratch cover fail routed `MemGap`, never serve stand-in
        // bytes.
        w22_con.set_mem_gap(w11_hole_gpa, w11_hole_gpa + 4096);
    }
    #[cfg(feature = "w22-virtio-console")]
    let w22_present = w11_win_len != 0;
    // Console's own BAR3 leg state -- pinned one page above rng's so
    // the four MSI-X pages never alias inside the flat window.
    #[cfg(feature = "w22-virtio-console")]
    let mut w22_bar3_shadow = 0u32;
    #[cfg(feature = "w22-virtio-console")]
    let mut w22_bar3_written = false;
    #[cfg(feature = "w22-virtio-console")]
    let mut w22_bar3_probe = false;
    #[cfg(feature = "w22-virtio-console")]
    let mut w22_bar3_gpa = 0u64;
    #[cfg(feature = "w22-virtio-console")]
    let mut w22_bar3_pin_slot = 0u64;
    #[cfg(feature = "w22-virtio-console")]
    let mut w22_bar3_log = 0u64;
    // Notify-BAR leg state: two doorbell pages (receiveq then
    // transmitq, NOTIFY_MULTIPLIER-strided), each gmem-mapped lazily
    // on first NPF -- net's bitmask scheme verbatim.
    #[cfg(feature = "w22-virtio-console")]
    let mut w22_notify_map = 0u64;
    #[cfg(feature = "w22-virtio-console")]
    let mut w22_notify_base = 0u64;
    #[cfg(feature = "w22-virtio-console")]
    let mut w22_notify_log = 0u64;
    #[cfg(feature = "w22-virtio-console")]
    let mut w22_svc_log = 0u64;
    // W24 (hvc0-input): staged command-script byte counter -- the
    // lane's own staged-input ledger, printed on `w24hvc0 done:`.
    #[cfg(feature = "w22-virtio-console")]
    let mut w24_hvc0in = 0u64;
    // W25 (guest-shell): the scripted login feed -- the interactive
    // session's own ledger, printed on `w25sh done:`.
    #[cfg(feature = "w22-virtio-console")]
    let mut w25_sh_feed = W25ShFeed::default();
    // The hvc0 door + datapath ledger + the negotiation/io census on
    // the "con" slot (shared W17IoCensus/W14Msix surfaces).
    #[cfg(feature = "w22-virtio-console")]
    let mut w22_sink = W22ConSink {
        line: [0; 240],
        len: 0,
        lines: 0,
        txb: 0,
        tail: [0; 128],
        tail_len: 0,
        w25fp_mnt: 0,
        w25fp_wr: 0,
        w25fp_rd: 0,
        w25fp_ok: 0,
        w25fp_mk: 0,
        w25fm_mnt: 0,
        w25fm_map: 0,
        w25fm_wrt: 0,
        w25fm_syn: 0,
        w25fm_fsy: 0,
        w25fm_dsy: 0,
        w25fm_prv: 0,
        w25fm_bus: 0,
        w25fm_vrd: 0,
        w25fm_ok: 0,
        w25fm_mk: 0,
        w25fm_wf: 0,
        w25fm_vf: 0,
    };
    #[cfg(feature = "w22-virtio-console")]
    let mut w22_led = W22ConLedger::default();
    #[cfg(feature = "w22-virtio-console")]
    let mut w22_io = W17IoCensus::default();
    #[cfg(feature = "w22-virtio-console")]
    let mut w14_con = w14_msix();
    #[cfg(feature = "w22-virtio-console")]
    let mut w22_scratch = [None::<ValidatedDesc>; { W11_QMAX as usize + 8 }];
    #[cfg(feature = "w22-virtio-console")]
    if w22_present {
        // Stage the greeting -- host->guest input is the VMM's
        // policy call at any device state; the guest's /init reads
        // it back off hvc0 once the driver posts RX buffers.
        match w22_con.push_rx(W22_RX_GREET) {
            Ok(n) => w22_led.rxst += n as u64,
            Err(_) => {
                print("[vmm_smoke] w22 push_rx refused at stage\n");
            }
        }
        // W24 (hvc0-input): stage the lane's command script behind
        // the greeting on the same receiveq FIFO -- one staged-input
        // door, one drain path (the greeting's own staged feed, never
        // a second inject site). The persona's init reads the
        // greeting off hvc0 and spawns the shell that consumes the
        // rest.
        match w22_con.push_rx(W24_HVC0_CMD) {
            Ok(n) => w24_hvc0in += n as u64,
            Err(_) => {
                print("[vmm_smoke] w24 hvc0in push_rx refused at stage\n");
            }
        }
        print("[vmm_smoke] w24 hvc0in staged n=");
        print_u64(w24_hvc0in);
        print("\n");
        print("[vmm_smoke] w22 virtio-console present: pci 00:05.0 id 0x1043\n");
    } else {
        print("[vmm_smoke] w22 virtio-console NOT presented (bound)\n");
    }

    // W14 (virtio MSI-X): per-function delivery-chain census + the
    // count of MSI-sourced vectors the LAPIC drain consumed.
    let mut w14_blk = w14_msix();
    let mut w14_net = w14_msix();
    let mut w14_rng = w14_msix();
    let mut w14_msi_inj = 0u64;

    // W9 (native-halt-console): writer trap on the rb-alloc count
    // page (gpa 0x25ab000 holds VA 0x825ab7bc). The only static
    // store — `movl $0x40` inside early_cpu_init — lands then is
    // reverted inside an exit-free span. Re-map the containing
    // frame read-only so every guest write EPT-violates with the
    // writer's rip; flip to RWX for one exit so the faulted write
    // retires, then re-arm.
    const W9_TRAP_GPA: u64 = 0x25a_b000;
    let mut trap_frame = 0u64;
    let mut trap_armed = false;
    let mut trap_logs = 0u64;
    let mut trap_through = false;
    {
        let mut trap_rec = None;
        for i in 0..gmap.len {
            let r = gmap.recs[i];
            if W9_TRAP_GPA >= r.gpa && W9_TRAP_GPA < r.gpa + r.pages * 4096 {
                trap_rec = Some(r);
                break;
            }
        }
        match trap_rec {
            Some(r) => {
                let cap_size = r.cap_pages * 4096;
                let cap_index = ((W9_TRAP_GPA - r.gpa) / cap_size) << 12;
                trap_frame = r.cptr + cap_index;
                if r.cap_pages != 1
                    || gmem_unmap(gmem_cptr, W9_TRAP_GPA).is_err()
                    || gmem_map(
                        gmem_cptr,
                        trap_frame,
                        W9_TRAP_GPA,
                        GMAP_PERM_READ | GMAP_PERM_EXEC,
                    )
                    .is_err()
                {
                    print("[vmm_smoke] w9 trap arm failed gpa=");
                    print_hex(W9_TRAP_GPA);
                    print(" cap_pages=");
                    print_u64(r.cap_pages);
                    print("\n");
                } else {
                    trap_armed = true;
                    print("[vmm_smoke] w9 trap armed gpa=");
                    print_hex(W9_TRAP_GPA);
                    print("\n");
                }
            }
            None => {
                print("[vmm_smoke] w9 trap: gpa not in map\n");
            }
        }
    }

    // ── 6. vcpu authoring — flat-32 protected-mode entry ─────────────
    // The register contract lives in `author_vcpu_entry` so a W17
    // reset commit re-runs the identical writes.
    if !author_vcpu_entry(vcpu_cptr) {
        return;
    }
    print("[vmm_smoke] w4 vcpu authored: flat-32 entry at gpa 0x100000\n");

    // ── 7. The run loop ──────────────────────────────────────────────
    let mut uart = con::Uart::new();
    let mut efer = 0u64;
    let mut fs_base = 0u64;
    let mut gs_base = 0u64;
    // W7 (linux-guest-init): carrier accommodations — a rolling PIT
    // ch2 reply (the calibrate loop needs OUT-signal edges) and a
    // 16550 SCR read-back + fixed IIR/MSR (the serial-core probe).
    // W10: the w9 `pit_count` toggle retired — `Pit2::read_port_b`
    // answers the real OUT2 latch.
    // W13: the leg's `uart_scratch` latch and the fixed IIR/MSR
    // replies moved into `uart16550::Uart16550`'s register file -- the
    // SCR probe semantics are unchanged (the serial-core write/read
    // round-trip still lands).
    let mut pit_prog_log = 0u64;
    let mut exits = 0u64;
    let mut ept_logged = 0u64;
    let mut ept_repeat_gpa = u64::MAX;
    let mut ept_repeat = 0u64;
    let mut unsupported_msr = 0u64;
    let mut guest_bytes = 0u64;
    // W9 (native-halt-console): halt-resume bookkeeping — the first
    // halt dumps the guest census, then consecutive halt-class exits
    // count toward the park bound (any other exit class resets the
    // streak: the guest is doing work, not parked).
    let mut halt_dumped = false;
    let mut halt_streak = 0u64;
    // W15 (halt-wake): the park census -- HLT exits that entered the
    // park path, committed wake deliveries through the inject door,
    // resumes out of the park, the polls the parked leg debited,
    // and the wake-line print budget (same shape as w10_inject_log).
    let mut w15_halt_entries = 0u64;
    // Re-aim (w21-cf9-reset): the first-halt park dump is a
    // per-generation probe -- re-armed on every reset commit so a
    // second boot's sleep site prints the same way the first's did
    // (the ended boot's `== 1` latch would otherwise swallow it).
    let mut w15_halt_probe_pending = true;
    let mut w15_wake_deliveries = 0u64;
    let mut w15_resumed_exits = 0u64;
    let mut w15_park_polls = 0u64;
    // W17 (producer-absence): resumes taken so a
    // committed-but-undelivered inject could drain its door slot on
    // the next entry -- the occupant is itself the armed producer
    // the guest halted for.
    let mut w15_slot_drains = 0u64;
    let mut w15_wake_log = 0u64;
    // Set at a committed wake delivery; the next counted exit is a
    // genuinely-resumed exit and lands on `w15_resumed_exits` --
    // the counter's real semantics, not a shadow of deliveries.
    let mut w15_resume_pending = false;
    // W15 (syscall-delivery): the ring-transition census. The run
    // door's payload carries no RIP, so each counted exit pays one
    // VCPU_REG_RIP read; an exit observed in the kernel half
    // (rip >= 0xffff_8000_0000_0000) after a low-half exit is a
    // user->kernel crossing (syscall/sysenter/int landings), the
    // reverse a kernel->user crossing (sysret/iret returns -- the
    // site records the first user RIP observed after the kernel
    // span, the kernel->user landing evidence). The leg's own
    // committed injects debit the next kernel entry -- those
    // crossings are injection landings, not guest-initiated calls.
    // Counting only starts once a high-half RIP has been seen:
    // pre-long-mode boot traffic is all low-address and would pad
    // the tables with boot churn, not syscalls.
    let mut w15_prev_kernel = false;
    let mut w15_kernel_seen = false;
    let mut w15_inj_in_flight = false;
    // W24 (guest-tick): park polls spent waiting on an armed
    // TSC deadline -- the guest's own real-time waits made
    // host-side, counted so the census can prove the bound
    // moved off polls.
    let mut w24_apolls = 0u64;
    // W16 (nohz-broadcast): the interrupt-window exit census -- every
    // reason-7 exit the deferred-inject arm produced; the marker log
    // itself is bounded at 16 verbatim lines like `w15_wake_log`.
    let mut w16_window_exits = 0u64;
    let mut w16_window_log = 0u64;
    // W16 (intx-isr) census: a persistent 8253-class cadence
    // credit (`w16_tick_credit` polls the same 48-quantum period
    // the guest's clock would), the resolved-vector door commits
    // this leg owns (`w16_injects` -- ioapic + PIC takes), the
    // masked-RTE fallback commits (`w16_vec30`), takes deferred
    // while a door was still in flight (`w16_deferred`), the
    // guest's own acknowledgment trail (LAPIC EOI writes +
    // PIC OCW2 EOI + UART IIR reads + UART INTR deassert edges --
    // the last on the model itself so park polls count too +
    // `No irq handler` lines), and the bounded fire log. Every
    // counter's bump lives at the line it names; the end-of-run
    // print is the carrier's own read-back of the chain the
    // brief asks each leg of.
    let mut w16_tick_credit = 0u64;
    let mut w16_injects = 0u64;
    let mut w16_deferred = 0u64;
    let mut w16_vec30 = 0u64;
    let mut w16_lapic_eoi = 0u64;
    let mut w16_iir_reads = 0u64;
    let mut w16_noirq = 0u64;
    let mut w16_fire_log = 0u64;
    let mut w15_sys_entries = 0u64;
    let mut w15_sys_returns = 0u64;
    let mut w15_inj_entries = 0u64;
    // corr-w15-exception-delivery (F-W15ED-REV-4): the W9 cadence's
    // direct-inject 0x30 door the `ioapic delivered` ledger cannot
    // see (the guest prints it `No irq handler for 0.48`). W23
    // (irq-storm): the fabricating arms are removed -- the counter
    // stays printed and must hold zero.
    let w15_vec30_injects = 0u64;
    // W23 (irq-storm): per-source inject attribution -- every
    // committed `vm_inject_interrupt` counts its producer class so
    // each `No irq handler` line maps to an owner:
    // 0=vec30-fallback, 1=ioapic, 2=pic, 3=nmi, 4=ipi/msi,
    // 5=lapic-due, 6=park-wake, 7=exception-reflect.
    // `w23_inj_log`/`w23_fire_log` bound the verbatim traces;
    // `w23_out` classes the pin-2 assert outcomes
    // (0=accepted, 1=masked-drop, 2=pend-latch, 3=filtered).
    let mut w23_inj_log = 0u64;
    let mut w23_fire_log = 0u64;
    let mut w23_src = [0u64; 8];
    let mut w23_out = [0u64; 4];
    // Distinct crossing sites -- each slot is a unique landing RIP
    // (one LSTAR-programmed entry point is one site; a second site
    // is a second vector: int 0x80, sysenter, NMI, ...).
    let mut w15_entry_sites = [0u64; 8];
    let mut w15_entry_site_n = 0usize;
    let mut w15_return_sites = [0u64; 8];
    let mut w15_return_site_n = 0usize;
    // The tables cap at 8 distinct sites: a ninth+ distinct site
    // counts here instead of dropping silent (`esites`/`rsites`
    // stay honest caps; the tail rides the close line).
    let mut w15_site_ovf = 0u64;
    let mut w15_efer_sce_seen = false;
    // W18 (syscall-census): the in-flight frame census -- see the
    // struct's comment for the honest-coverage rules. The leg
    // samples every kernel-mode exit (post-boot kernel threads
    // fail the 0x33 check anyway), so init's earliest syscalls
    // land in the table too.
    let mut w18 = W18Census {
        samples: 0,
        slots: [[0; 9]; 24],
        slot_n: 0,
        slot_ovf: 0,
        nr_seen: [0; 512],
        nr_done: [0; 512],
        nr_err: [0; 512],
        first_ret: [u64::MAX; 4],
    };
    // W9 (native-halt-console): external-interrupt sampling — host
    // IRQs during guest execution arrive as `ExternalInterrupt` exits
    // (pin-based ext-int exiting is armed in the VMCS for this leg),
    // so their guest RIP pins the bound when the guest stops producing
    // exits of its own (a park/spin with no I/O, MSR, or halt). A tiny
    // ring of distinct sample RIPs scores the park: a running guest
    // keeps landing on new text, a parked one recurs.
    let mut extint_samples = 0u64;
    let mut exc_samples = 0u64;
    // W16 (pf-delivery): the trapped-#PF census -- every guest
    // page fault now exits (bitmap bit 14); the first 48 print
    // vector/rip/rsp/cpl/error-code so the delivery chain reads
    // off the log, `w16 inj` marks each committed reflect, and
    // `w16 ref` each door-refused one (the collision counts in
    // `w16_deferred`).
    let mut w16_pf_exits = 0u64;
    let mut extint_ring = [0u64; 4];
    let mut extint_ring_len = 0usize;
    let mut extint_streak = 0u64;
    let mut extint_dumped = false;
    // W9 (native-halt-console): tight-exit-loop bound — an intercepted
    // exit class recurring at the same guest RIP thousands of times in
    // a row is a scheduler/wait spin, not progress (observed: the guest
    // ping-pongs through `__switch_to`'s save_fsgs rdmsr triple at a
    // constant rip while its tasks sleep on a wakeup no emulated
    // interrupt source can raise). The census names the caller chain.
    let mut loop_rip = u64::MAX;
    let mut loop_class = u64::MAX;
    let mut loop_streak = 0u64;
    // W20 (pdptr-shadow): sustained VM-entry-failure streak -- distinct
    // from the flap-exit contract above it.
    let mut w20_efail_streak = 0u64;
    // W21 (efer-door): the fold-side EFER.#GP ledger as the leg sees
    // it -- vector-0x0d exception exits (the fold-refused EFER WRMSR
    // rides in as a delivered #GP beside the guest's own GPFs) and the
    // legal EFER writes this arm applied (illegal operands never
    // reach the door -- the vmxrun fold faults them first).
    let mut w21_gp = 0u64;
    let mut w21_efer_writes = 0u64;
    // W9 (native-halt-console): VMX-preemption-timer samples — the
    // periodic async exit that reads the guest's rip inside an
    // exit-free span (the silent park this lane exists to name).
    let mut timer_samples = 0u64;
    let mut timer_last_rip = u64::MAX;
    let mut timer_streak = 0u64;
    // W9 (native-halt-console): edge watch on the rb-alloc count
    // global — the setter's `movl $0x40` should make it 0x40 right
    // after the Command-line record; a later return to 0 names an
    // overwrite; never-0x40 means the store never executed.
    let mut watch_g0 = [(u64::MAX, u64::MAX); 3];
    // W9 (native-halt-console): PIT IRQ0 feeder — no PIT/LAPIC/IO-APIC
    // interrupt model exists in this VMM, so the only tick source is
    // the VM-entry interrupt door. Vector 0x20 (FIRST_EXTERNAL+IRQ0)
    // rides the guest's installed common_interrupt IDT stub; a fixed
    // exit-cadence inject while RFLAGS.IF is set advances jiffies.
    // W16 (intx-isr): the IRQ-inject debit the w11 cadence used
    // to freeze the synthetic producer in the serviced path --
    // replaced by `w16_tick_credit` (a *credit*, not a
    // last-seen stamp: a door that stopped firing mid-park
    // still owes the guest its cadence). The park borrows the
    // same counter through `W15Park::tick_credit`.
    let mut last_icr_seen = 0u32;
    let mut icr_prints = 0u32;
    const W9_IRQ_PERIOD: u64 = 48;
    // ISA_IRQ_VECTOR(0) = 0x30 — the PIT clockevent line: the guest's
    // i8253 clockevent needs no LAPIC state (the lapic-timer path at
    // 0xec lands as "Spurious LAPIC timer interrupt" because
    // lapic_clockevent.event_handler stays NULL while the LAPIC MMIO
    // model is absent). timer_interrupt → do_timer → jiffies++.
    // W23 (irq-storm): the vec30 fabricators that named the constant
    // are removed -- the cadence still emulates the 0x30 line.
    let mut timer_dumped = false;
    // W15 (init-runs): the userspace frontier census. A low RIP is
    // only ring-3 once the kernel's own text is seen executing
    // (early boot runs decompressor code at low RIPs in ring 0), so
    // `w15_kernel_hi` latches the first kernel-text exit and only
    // then do low RIPs count as userspace. The init band
    // [0x40_0000, 0x4B_8000) covers the committed init ELF's
    // PT_LOAD extent (ends 0x4b7268; the bound is the extent
    // rounded up to a page; entry 0x401780); exits inside it are
    // init itself executing. first/last latches record the
    // crossing.
    let mut w15_kernel_hi = false;
    let mut w15_user_exits = 0u64;
    let mut w15_init_exits = 0u64;
    let mut w15_first_user_rip = u64::MAX;
    let mut w15_first_user_exit = 0u64;
    let mut w15_last_user_rip = 0u64;
    // Post-userspace kernel-churn bound: once ring-3 has run, a long
    // run of kernel-RIP exits with no further userspace is a kernel
    // monopolizing (the panic/serial-flush spin -- it alternates
    // RIPs so the tight-loop bound can't see it). 8192 is far above
    // any legit post-init kernel burst at this guest's serial rate.
    let mut w15_post_streak = 0u64;
    // W15 (exception-delivery): the delivery census -- one deep
    // forensic dump at the first armed exception exit past the
    // userspace crossing, then a compact per-delivery line for the
    // first 16 (vector, exiting rip/rsp, live CPL out of CS.ar).
    let mut w15_exc_dumped = false;
    let mut w15_exc_lines = 0u64;
    // W17 (producer-absence): the ioremap WARN's exception exits
    // recur on a retry cadence when a caller loops on a garbage
    // phys — the running task's live stack at the third occurrence
    // names the caller chain verbatim.
    let mut w17_warn_exits = 0u64;
    let mut w17_rodata_warns = 0u64;
    // W8 (sparse-init-null): the 8254 ch2 counter the guest's
    // `pit_calibrate_tsc` polls — one tick per serviced exit at the
    // service-latency rate (see `Pit2`).
    let mut pit2 = con::Pit2::new();
    // W10 (guest-tick): the x2APIC LAPIC register file + LVT timer —
    // the leg's interrupt SOURCE. Debited per serviced exit (Pit2's
    // convention); fires latch until delivered under IF=1. See
    // docs/adr/W10_GUEST_TICK.md.
    let mut lapic = con::Lapic::new();
    #[cfg(feature = "ext-smp-ipi")]
    let mut smp = smp_entry::Ap::new();
    // W24 (cpuhp-online): park-poll bookkeeping -- the AP slices run
    // inside the BSP's halt park, and the commit/refuse split the
    // parked wake picks land on (the poll body names the
    // broadcast-occupancy mechanism these count).
    #[cfg(feature = "ext-smp-ipi")]
    let mut w24_park_steps = 0u64;
    #[cfg(feature = "ext-smp-ipi")]
    let mut w24_park_commits = 0u64;
    #[cfg(feature = "ext-smp-ipi")]
    let mut w24_park_refused = 0u64;
    let mut w10_inject_log = 0u64;
    // W12 (pit-rtc): the i8254 PIT (ports 0x40-0x43 -- ch0's periodic
    // OUT edges ride IO-APIC pin 2, the ISO IRQ0->GSI2 line; ch2 keeps
    // routing to the pinned `Pit2` calibration consumer) and the
    // MC146818 RTC (ports 0x70/0x71 index/data -- BCD wall clock,
    // divider + periodic IRQ8 on pin 8, NMI-enable bit in the index
    // latch). Both debit the Pit2-class ~10 ms service quantum per
    // exit; fires assert IO-APIC lines only while the HPET does not
    // own the legacy routes (LEG_RT disconnects IRQ0/IRQ8 on silicon).
    let mut pit = pit::Pit::new();
    let mut rtc = rtc::Rtc::new();
    let mut w12_pit_edges = 0u64;
    let mut w12_rtc_fires = 0u64;
    // W13 (pic-8259): the dual i8259A -- master 0x20/0x21 + slave
    // 0xA0/0xA1 on the IR2 cascade. The legacy front-end between the
    // device lines and the inject door: the same ch0/IRQ8 edges that
    // assert IO-APIC pins also raise the pair's IR0/slave-IR0 (both
    // sinks see the line on silicon; each model's own mask decides
    // delivery). Resolved vectors drain through `take_pending` under
    // the identical RFLAGS.IF gate the ioapic `out` latch rides.
    let mut pic = pic::PicPair::new();
    let mut w13_pic_injects = 0u64;
    // W11 (hpet-ioapic): the trap-and-emulate MMIO devices -- the
    // IO-APIC at 0xFEC0_0000 and the HPET at 0xFED0_0000 are never
    // guest-mapped, so every guest access EPT-faults into
    // `w11_mmio_service`. The HPET debits `HPET_TICKS_PER_EXIT` per
    // serviced exit (the Pit2-class ~10 ms service quantum at the
    // advertised 100 MHz); comparator fires assert IO-APIC pins, and
    // resolved injects drain to `vm_inject_interrupt` only while
    // RFLAGS.IF -- the same gate the PIT feeder uses.
    let mut hpet = hpet::Hpet::new();
    let mut ioapic = ioapic_guest::IoApic::new();
    let mut w11_mmio_logs = 0u64;
    let mut w11_undecoded = 0u64;
    let mut w11_injects = 0u64;
    // W15 (exception-delivery): the bounded HPET program trace
    // inside `w11_mmio_service` (counter-window accesses skipped).
    let mut w15_hpet_log = 0u64;
    // W13 (uart16550-rx): the COM1 register file -- RBR drain /
    // LSR.DR+OE / IER gating / IIR INT-ID decode / the INTR line
    // (OUT2-gated) that edge-syncs onto IO-APIC pin 4, plus the
    // bounded host-side wire queue the scripted input lands in once
    // the guest has claimed the receiver past the driver's
    // transient windows (IER.RDAI held RDAI_QUIESCE serviced
    // exits).
    let mut uart_rx = uart16550::Uart16550::new();
    let mut w13_irq_asserts = 0u64;
    let mut w13_injects = 0u64;
    let mut w13_script_queued = false;
    // W14 (console-echo): the echo-leg ledger -- guest THR bytes
    // emitted once wire input has both arrived and been drained
    // (post-drain TX: the gate opens on the first deliver+drain and
    // never closes, so the class is the line discipline's ECHO +
    // any reader reply + later post-input printk -- disclosed, not
    // echo-verified; RX-less kernel console output still cannot
    // count), the [guest] lines carrying either staged script's
    // own token (the byte stream's round-trip proof), and the
    // staged payload's init marker lines.
    let mut w14_tx_echo = 0u64;
    let mut w14_rx_lines = 0u64;
    let mut w14_init_seen = 0u64;
    // The scripted wire input -- `echo` produces a line-discipline
    // echo (bytes verifiably consumed) plus a shell/getty reply when
    // a live one sits on ttyS0; a login prompt echoes the typed name
    // the same way.
    const W13_SCRIPT: &[u8] = b"echo w13-rx\n";
    // W21: the w13 one-shot rides the same staged cursor as the
    // other feeds -- Re-aim (w21-console-open): the feed paces one
    // wire byte per receiver drain on the claimed gate (IER.RDAI
    // held quiescent; the port stays irq=0 -- RTE[4] masked -- so
    // no unmask ever gates it), so a cursor replaces the single
    // `queue_input` whole-script push.
    let mut w13_script_off = 0usize;
    // W14 (virtio-blk E2E): the blk-probe input stream -- queued in
    // wire-queue-sized chunks through `queue_staged` once the same
    // claimed gate (IER.RDAI held RDAI_QUIESCE exits) is live, until
    // the whole
    // script sits behind the w13 bytes in FIFO order. The probe is
    // honest guest-side work: a vda capacity read, the MBR-signature
    // tail bytes (the model's real sector-0 image), a padded dd
    // write + fsync (OUT + FLUSH), readback of the written sector
    // (the served bytes round-trip), and the end marker.
    const W14_SCRIPT: &[u8] = b"echo w14-probe\ncat /sys/block/vda/size\ndd if=/dev/vda bs=1 skip=510 count=2|od -A n -t x1\necho w14dd|dd of=/dev/vda bs=512 seek=9 count=1 conv=sync,fsync\ndd if=/dev/vda bs=512 skip=9 count=1|od -A n -t x1|head -1\nsync\necho w14-done\n";
    let mut w14_script_off = 0usize;
    // W15 (net-bind): the net-probe input stream -- queued through
    // `queue_staged` once the same claimed gate (IER.RDAI held
    // RDAI_QUIESCE exits) is live, stock busybox applets only: bring eth0 up,
    // bind an address on the staged subnet, read the MAC/operstate
    // (the cfg-window bytes the driver negotiated), one DHCP
    // discover + one ping for the tx side, the end marker. If the
    // guest parks before /init completes the bytes sit queued and
    // `scq` records the bound verbatim.
    const W15_SCRIPT: &[u8] = b"echo w15-net\nip link set eth0 up\nip addr add 10.0.2.15/24 dev eth0\ncat /sys/class/net/eth0/address /sys/class/net/eth0/operstate\nudhcpc -n -q -i eth0\nping -c1 -W2 10.0.2.2\necho w15-done\n";
    let mut w15_script_off = 0usize;
    // W17 (clean-reboot): the reboot-driver input stream -- queued
    // behind the w15 bytes in FIFO order. `reboot -f` takes the
    // kernel's machine_restart chain (the 8042 pulse door lands
    // first); the sysrq line reaches the same emergency_restart a
    // second way as the fallback door if the syscall path refuses.
    // Miss markers name which door actually fired.
    const W17_SCRIPT: &[u8] = b"echo w17-reboot\nreboot -f\necho w17-rb-miss\necho b > /proc/sysrq-trigger\necho w17-srq-miss\n";
    let mut w17r_script_off = 0usize;
    let mut w17r_starve_rip = u64::MAX;
    let mut w17r_starve_n = 0u64;
    // W17 reset-door census: the latched requests by door, the
    // commits the loop ran, the defers a busy inject door caused,
    // and the latched cf9 byte for readback.
    let mut w17r_reqs = 0u64;
    let mut w17r_kbd = 0u64;
    let mut w17r_cf9 = 0u64;
    let mut w17r_triple = 0u64;
    let mut w17r_commit = 0u64;
    // Re-aim (w21-cf9-reset): exits at the last reset commit -- the
    // per-generation probe uses it to fire its dump near the END of
    // a stalled second boot (past a fixed post-commit distance), not
    // at the fresh boot's first idle halt.
    let mut w17r_gen_exits = 0u64;
    let mut w17r_defer = 0u64;
    let mut w17r_refused = 0u64;
    let mut w19_last_gen = 0u64;
    let mut w17r_pending = false;
    let mut w17r_cf9_shadow = 0u8;
    let mut w17r_req_log = 0u64;
    // W25 (acpi-poweroff): the PM1a fixed-register latches + census.
    // pm1a_evt splits into the 16-bit status/enable halves the
    // guest's ACPI init clears (WAKE_STATUS, the all-ones scrub)
    // and arms (fixed events); pm1a_cnt is the read-honored control
    // word `acpi_hw_register_read` comes back for. The door
    // observables: SLP_EN-bearing writes, the decoded SLP_TYP of
    // the last enable write, and the exit stamp the S5 door
    // committed the park at (u64::MAX = the guest never reached it).
    let mut w25_pm1a_evt_sts = 0u16;
    let mut w25_pm1a_evt_en = 0u16;
    let mut w25_pm1a_cnt = 0u16;
    let mut w25_evt_w = 0u64;
    let mut w25_evt_r = 0u64;
    let mut w25_cnt_w = 0u64;
    let mut w25_cnt_r = 0u64;
    let mut w25_slp_en_n = 0u64;
    let mut w25_slp_typ = 0u8;
    let mut w25_s5_exits = u64::MAX;
    let mut w25_pm_log = 0u64;
    // W25 (acpi-poweroff): the extended-sleep pair -- SLEEP_CONTROL's
    // latch (the door byte the guest writes once) and the
    // read/write census the teardown line prints.
    let mut w25_xslp_ctl = 0u8;
    let mut w25_xslp_w = 0u64;
    let mut w25_xslp_r = 0u64;
    // W25 (rtc-wallclock): the 0x70/0x71 door ledger -- index
    // selects (0x70 writes) and index read-backs, 0x71 data reads
    // and writes, with reads split by register class (reg-A UIP
    // polls, the BCD calendar fields 0x00..=0x09 + century 0x32,
    // the status regs B/C/D, plain CMOS RAM) plus the bounded
    // decoded transcript count.
    let mut w25r_idx = 0u64;
    let mut w25r_ird = 0u64;
    let mut w25r_drd = 0u64;
    let mut w25r_dwr = 0u64;
    let mut w25r_uip = 0u64;
    let mut w25r_bcd = 0u64;
    let mut w25r_sts = 0u64;
    let mut w25r_ram = 0u64;
    let mut w25r_log = 0u64;
    // W25 (process-lifecycle): the lifecycle persona's chain
    // markers, counted per emitting side as they cross the UART
    // door -- `pl` is the parent's lines (init/fork/wait0/wait/
    // fork2/done), `pc` the exit-child's (exec/exit), `ph` the
    // held child's (hold), `cx` the subset of `pc` lines that are
    // the exit marker itself (the last guest byte before the
    // parent's wait-return can land).
    let mut w25p_pl = 0u64;
    let mut w25p_pc = 0u64;
    let mut w25p_ph = 0u64;
    let mut w25p_cx = 0u64;
    // W25 (signal-delivery): the signal persona's stage markers,
    // counted per stage as they cross the UART door -- `ins` the
    // rt_sigaction+mask install, `snd` the second-process kill(2)
    // send, `dlv` the rt_sigframe delivery (handler entry), `hdl`
    // the handler's verified payload, `ret` the rt_sigreturn
    // resume, `seg` the SIGSEGV default-action wait decode.
    let mut w25sg_ins = 0u64;
    let mut w25sg_snd = 0u64;
    let mut w25sg_dlv = 0u64;
    let mut w25sg_hdl = 0u64;
    let mut w25sg_ret = 0u64;
    let mut w25sg_seg = 0u64;
    // W25 (fork-exec): the fork+execve+waitpid persona's stage
    // markers, counted per stage as they cross the UART door --
    // `frk` the parent's fork, `cwr` the child's pre-exec COW
    // write into its private page, `exe` the second binary's
    // verified stack image (argc/argv/envp), `wat` the parent's
    // exact-status reap, `ech` the post-reap -ECHILD probe,
    // `cow` the parent's unchanged canary.
    let mut w25fx_frk = 0u64;
    let mut w25fx_cwr = 0u64;
    let mut w25fx_exe = 0u64;
    let mut w25fx_wat = 0u64;
    let mut w25fx_ech = 0u64;
    let mut w25fx_cow = 0u64;
    // W25 (mount-fs): the mount persona's stage-mark ledger --
    // see `W25MntMarks` for the field map; every value parses
    // verbatim off the wire line that carried it.
    let mut w25mf = W25MntMarks::new();
    // W25 (fileio-persist): the file-persistence ledger's wire
    // tallies -- `mnt` the mount verdict lines, `wr`/`rd` the
    // per-generation completion lines, `ok` the byte-identical
    // compare verdict, `mk` every line carrying the file marker,
    // `stq` the staged bytes the feed pushed.
    let mut w25fp_mnt = 0u64;
    let mut w25fp_wr = 0u64;
    let mut w25fp_rd = 0u64;
    let mut w25fp_ok = 0u64;
    let mut w25fp_mk = 0u64;
    let mut w25fp_stq = 0u64;
    // W25 (file-mmap): the mmap-persistence ledger's wire
    // tallies -- `mnt` the mount verdict lines, `map`/`wrt`/
    // `syn`/`fsy` the gen-0 helper's stage marks, `prv`/`bus`
    // the negative legs, `vrd` the gen-1 read-back mark, `ok`
    // the byte-identical compare verdict, `mk` every line
    // carrying the shared tag, `wf`/`vf` the per-generation
    // script verdict lines, `stq` the staged bytes the feed
    // pushed.
    let mut w25fm_mnt = 0u64;
    let mut w25fm_map = 0u64;
    let mut w25fm_wrt = 0u64;
    let mut w25fm_syn = 0u64;
    let mut w25fm_fsy = 0u64;
    let mut w25fm_dsy = 0u64;
    let mut w25fm_prv = 0u64;
    let mut w25fm_bus = 0u64;
    let mut w25fm_vrd = 0u64;
    let mut w25fm_ok = 0u64;
    let mut w25fm_mk = 0u64;
    let mut w25fm_wf = 0u64;
    let mut w25fm_vf = 0u64;
    let mut w25fm_stq = 0u64;
    // W25 (mmap-fault): the mmap/mprotect persona's stage
    // markers, counted per stage as they cross the UART door --
    // `ins` the SIGSEGV handler install, `map` the anonymous
    // mmap, `dmd` the demand-fault write/readback, `ptn` the
    // PROT_NONE arm, `dlv` each in-handler delivery decode,
    // `adr` each si_addr verdict, `rw2` the re-armed RW verify,
    // `unm` the munmap rc.
    let mut w25mm_ins = 0u64;
    let mut w25mm_map = 0u64;
    let mut w25mm_dmd = 0u64;
    let mut w25mm_ptn = 0u64;
    let mut w25mm_dlv = 0u64;
    let mut w25mm_adr = 0u64;
    let mut w25mm_rw2 = 0u64;
    let mut w25mm_unm = 0u64;
    // W25 (unix-socket): the AF_UNIX persona's stage markers,
    // counted per stage as they cross the UART door -- `sp` the
    // socketpair, `sel`/`pol` the empty->ready select and poll
    // flips, `a2b`/`b2a` the two directions' byte-exact drains,
    // `scs`/`scr` the sendmsg/recvmsg SCM_RIGHTS handoff, `off`
    // the passed fd's shared-offset continuation read.
    let mut w25ux_sp = 0u64;
    let mut w25ux_sel = 0u64;
    let mut w25ux_a2b = 0u64;
    let mut w25ux_pol = 0u64;
    let mut w25ux_b2a = 0u64;
    let mut w25ux_scs = 0u64;
    let mut w25ux_scr = 0u64;
    let mut w25ux_off = 0u64;
    // W25 (fd-notify): the timerfd/eventfd/signalfd persona's
    // stage markers, counted per stage as they cross the UART
    // door -- `tcr`/`tst` the timerfd create + arm, `pol` the
    // notification wait, `twt`/`tpr` the expiry reads, `efd`/
    // `acc`/`sem`/`sct` the eventfd accumulate + semaphore
    // legs, `sbk`/`ins`/`sfd`/`kil` the mask + never-run
    // handler + signalfd create + raise, `srd`/`sdr` the
    // siginfo read + drained re-read, `dlv` the handler's own
    // emit (expected 0 -- the fd carried the signal).
    let mut w25fd_tcr = 0u64;
    let mut w25fd_tst = 0u64;
    let mut w25fd_pol = 0u64;
    let mut w25fd_twt = 0u64;
    let mut w25fd_tpr = 0u64;
    let mut w25fd_efd = 0u64;
    let mut w25fd_acc = 0u64;
    let mut w25fd_sem = 0u64;
    let mut w25fd_sct = 0u64;
    let mut w25fd_sbk = 0u64;
    let mut w25fd_ins = 0u64;
    let mut w25fd_sfd = 0u64;
    let mut w25fd_kil = 0u64;
    let mut w25fd_srd = 0u64;
    let mut w25fd_sdr = 0u64;
    let mut w25fd_dlv = 0u64;
    // W25 (pthread): the thread persona's stage markers,
    // counted per stage as they cross the UART door -- `map`
    // the stack+shm mapping pair, `tl0` the main-thread TLS
    // parity check, `crt` each pthread_create (NPTL flag set
    // verbatim -- two creates carry the line), `jn` the
    // futex-wait join on the exit-cleared ctid slot, `mtx` the
    // contended-futex-mutex ledger, `tls` the child TLS
    // readback, `det` the detached child's rendezvous+drain,
    // `shm` the shared-page visibility check, `unm` the
    // munmap rc.
    let mut w25pt_map = 0u64;
    let mut w25pt_tl0 = 0u64;
    let mut w25pt_crt = 0u64;
    let mut w25pt_jn = 0u64;
    let mut w25pt_mtx = 0u64;
    let mut w25pt_tls = 0u64;
    let mut w25pt_det = 0u64;
    let mut w25pt_shm = 0u64;
    let mut w25pt_unm = 0u64;
    // W25 (epoll): the epoll persona's stage markers, counted
    // per stage as they cross the UART door -- `epc`/`tfd` the
    // instance + timerfd create, `add`/`arm`/`wt1` the
    // EPOLL_CTL_ADD + one-shot arm + blocked wait, `lvl`/`trd`
    // the level re-report on the unread expiry + the
    // drain-quiet wait, `mod` the MOD'd-cookie re-derivation,
    // `efd`/`ead`/`evl` the eventfd counter's two level
    // reports + drain, `del` the deleted-interest silent wait,
    // `sp`/`eta`/`et1`/`et2`/`et3` the socketpair EPOLLET edge
    // legs (edge fire, partial-drain silence, new-write
    // re-fire).
    let mut w25ep_epc = 0u64;
    let mut w25ep_tfd = 0u64;
    let mut w25ep_add = 0u64;
    let mut w25ep_arm = 0u64;
    let mut w25ep_wt1 = 0u64;
    let mut w25ep_lvl = 0u64;
    let mut w25ep_trd = 0u64;
    let mut w25ep_mod = 0u64;
    let mut w25ep_efd = 0u64;
    let mut w25ep_ead = 0u64;
    let mut w25ep_evl = 0u64;
    let mut w25ep_del = 0u64;
    let mut w25ep_sp = 0u64;
    let mut w25ep_eta = 0u64;
    let mut w25ep_et1 = 0u64;
    let mut w25ep_et2 = 0u64;
    let mut w25ep_et3 = 0u64;
    // W25 (fifo-pipe): the named-pipe persona's stage markers,
    // counted per stage as they cross the UART door -- `pw` the
    // /dev/vda1 wait, `mnt` the RW ext2 mount on /tmp, `mkn` the
    // mknod pair, `stt` the S_IFIFO stat check, `frk` the fork,
    // `chk` the /proc/<pid>/stat blocked-in-open sample, `opw`/
    // `wrr` the parent writer open + payload write, `nbr`/`nbb`
    // the nonblocking fifo2 open + -EAGAIN empty read, `pol` the
    // POLLIN readiness wait, `b2a` the child->parent byte-exact
    // drain, `rep` the wait4 reap, `all` the aggregate. The
    // `w25fc` counters are the child side's emissions. NOTE:
    // the `w25fp-`-dash namespace (`w25fp-mnt-rc=` etc.) and the
    // earlier `w25fp done: img=` census print belong to
    // w25-fileio-persist; this lane's space-form `w25fp <stage>`
    // needles never match its lines, and this census prints
    // strictly after it.
    let mut w25fp_ini = 0u64;
    let mut w25fp_pw = 0u64;
    let mut w25fp_mntr = 0u64;
    let mut w25fp_mkn = 0u64;
    let mut w25fp_stt = 0u64;
    let mut w25fp_frk = 0u64;
    let mut w25fp_chk = 0u64;
    let mut w25fp_opw = 0u64;
    let mut w25fp_wrr = 0u64;
    let mut w25fp_nbr = 0u64;
    let mut w25fp_nbb = 0u64;
    let mut w25fp_pol = 0u64;
    let mut w25fp_b2a = 0u64;
    let mut w25fp_rep = 0u64;
    let mut w25fp_all = 0u64;
    let mut w25fc_orw = 0u64;
    let mut w25fc_ord = 0u64;
    let mut w25fc_rdd = 0u64;
    let mut w25fc_o2w = 0u64;
    let mut w25fc_w2r = 0u64;
    // W25 (fcntl-lock) census: the POSIX advisory record-locking
    // ledger -- `pw`/`mnt`/`opn`/`lk1` the block-device probe,
    // ext4-RW mount, lock-file open, and the parent's F_WRLCK
    // [0,8) take; `frk`/`chk` the fork + the S-state sample of
    // the child inside F_SETLKW; `unl` the parent unlock that
    // wakes it; `spl`/`mrg` the F_GETLK-verified split and
    // re-merge; `ofd` the open-file-description lock verdict
    // (per-description conflicts, l_pid=-1 owner reports);
    // `rep`/`all` the wait4 reap + aggregate. The `w25lc`
    // counters are the child side: `cnf` the -EAGAIN conflict,
    // `own` the F_GETLK owner report, `lkw` the pre-block mark,
    // `wkw` the post-wake acquire, `spx`/`mgx` the child's
    // split/unlock and re-lock. `<stage> fail` abort marks
    // never count.
    let mut w25lk_ini = 0u64;
    let mut w25lk_pw = 0u64;
    let mut w25lk_mnt = 0u64;
    let mut w25lk_opn = 0u64;
    let mut w25lk_lk1 = 0u64;
    let mut w25lk_frk = 0u64;
    let mut w25lk_chk = 0u64;
    let mut w25lk_unl = 0u64;
    let mut w25lk_spl = 0u64;
    let mut w25lk_mrg = 0u64;
    let mut w25lk_ofd = 0u64;
    let mut w25lk_rep = 0u64;
    let mut w25lk_all = 0u64;
    let mut w25lc_cnf = 0u64;
    let mut w25lc_own = 0u64;
    let mut w25lc_lkw = 0u64;
    let mut w25lc_wkw = 0u64;
    let mut w25lc_spx = 0u64;
    let mut w25lc_mgx = 0u64;
    // W25 (inotify): the fs-notification persona's stage markers,
    // counted per stage as they cross the UART door -- `pw` the
    // /dev/vda1 wait, `mnt` the RW ext2 mount on /tmp, `mkd` the
    // watched dir's mkdir, `ino` the inotify_init1 instance,
    // `adw` the add_watch, `cre`/`mod`/`att`/`mov`/`del` the
    // drained event read-outs (create/modify/attrib, the rename
    // pair's cookie, delete), `ega` the bare -EAGAIN on the
    // drained queue, `rmw` the rm_watch + IN_IGNORED, `sup` the
    // post-removal suppression read, `all` the aggregate.
    let mut w25in_ini = 0u64;
    let mut w25in_pw = 0u64;
    let mut w25in_mnt = 0u64;
    let mut w25in_mkd = 0u64;
    let mut w25in_ino = 0u64;
    let mut w25in_adw = 0u64;
    let mut w25in_cre = 0u64;
    let mut w25in_mod = 0u64;
    let mut w25in_att = 0u64;
    let mut w25in_mov = 0u64;
    let mut w25in_del = 0u64;
    let mut w25in_ega = 0u64;
    let mut w25in_rmw = 0u64;
    let mut w25in_sup = 0u64;
    let mut w25in_all = 0u64;
    // W25 (sysv-shm): the SysV shared-memory chain's stage-marker
    // ledger -- the parent's `w25ss` lines (init/get/at/frk/nt3/
    // b2a/rp/nt1/dt/nt0/rm/rmv/all) and the forked child's `w25sc`
    // lines (cat/chk/wr/cdt). `<stage> fail` abort marks never
    // count; the census prints strictly after w25fp's ledger.
    let mut w25ss_ini = 0u64;
    let mut w25ss_get = 0u64;
    let mut w25ss_at = 0u64;
    let mut w25ss_frk = 0u64;
    let mut w25ss_nt3 = 0u64;
    let mut w25ss_b2a = 0u64;
    let mut w25ss_rp = 0u64;
    let mut w25ss_nt1 = 0u64;
    let mut w25ss_dt = 0u64;
    let mut w25ss_nt0 = 0u64;
    let mut w25ss_rm = 0u64;
    let mut w25ss_rmv = 0u64;
    let mut w25ss_all = 0u64;
    let mut w25sc_cat = 0u64;
    let mut w25sc_chk = 0u64;
    let mut w25sc_wr = 0u64;
    let mut w25sc_cdt = 0u64;
    let mut w25mq_ini = 0u64;
    let mut w25mq_opn = 0u64;
    let mut w25mq_att = 0u64;
    let mut w25mq_ega = 0u64;
    let mut w25mq_snd = 0u64;
    let mut w25mq_ful = 0u64;
    let mut w25mq_rcv = 0u64;
    let mut w25mq_nfy = 0u64;
    let mut w25mq_tmo = 0u64;
    let mut w25mq_inh = 0u64;
    let mut w25mq_unl = 0u64;
    let mut w25mq_all = 0u64;
    // W25 (splice): the zero-copy fd<->pipe<->fd chain's
    // stage-marker ledger -- the `w25sp` lines (init/pw/mnt/mkf/
    // pip/sp1/sp2/cmp/ein/eou/vms/tee/all). `<stage> fail` abort
    // marks never count; the census prints strictly after
    // w25ss's ledger.
    let mut w25sp_ini = 0u64;
    let mut w25sp_pw = 0u64;
    let mut w25sp_mnt = 0u64;
    let mut w25sp_mkf = 0u64;
    let mut w25sp_pip = 0u64;
    let mut w25sp_sp1 = 0u64;
    let mut w25sp_sp2 = 0u64;
    let mut w25sp_cmp = 0u64;
    let mut w25sp_ein = 0u64;
    let mut w25sp_eou = 0u64;
    let mut w25sp_vms = 0u64;
    let mut w25sp_tee = 0u64;
    let mut w25sp_all = 0u64;
    // W19 (reset-trampoline): escalation print bound + one-shot
    // wedge census flag for the delivery-feasibility arm below.
    let mut w19_esc_lines = 0u64;
    let mut w19_esc_dumped = false;
    // W19 (second-boot): post-commit exception probe print bound,
    // plus the busy-TSS scrub counter (one per second-boot `ltr`),
    // the monotone stage ledger, its kernel-hi latch for the
    // userspace band test, and the guest_bytes baseline sampled at
    // commit (any serial byte after it is the rebooted console).
    let mut w19sb_probe_n = 0u64;
    // W24 (third-reset-bound): the forensic dump's print budget --
    // one line-set per post-commit trampoline exception exit,
    // enough to name the storm's first deliveries verbatim.
    let mut w24_dexc_n = 0u64;
    // W24 (third-reset-bound): the stale-delivery streak -- the
    // (rip,vec) of the last exception exit and how many identical
    // bounces followed it. Each identical re-exit is the hardware
    // reporting another failed delivery at the same instruction.
    let mut w24_dlv_rip = u64::MAX;
    let mut w24_dlv_vec = 0xffu8;
    let mut w24_dlv_streak = 0u64;
    // W24 (third-reset-bound): feed-completion latches -- one line
    // each when the generation's door script and the reboot driver
    // finish staging, so a parked run names which bytes made it to
    // the wire before the bound.
    let mut w24_door_fed = false;
    let mut w24_s17_fed = false;
    // W24 (boot-gen3): the marker feed's completion latch -- one
    // line when the generation's marker/readback script finishes
    // staging, the same per-boot evidence the door/s17 markers
    // carry.
    let mut w24_m_fed = false;
    // W25 (fileio-persist): the file feed's completion latch --
    // one line when the generation's mount/write or readback
    // script finishes staging.
    let mut w25fp_fed = false;
    // W25 (file-mmap): the mmap feed's completion latch -- one
    // line when the generation's mount/mmap-write or read-back
    // script finishes staging.
    let mut w25fm_fed = false;
    let mut w19sb_scrubs = 0u64;
    let mut w19sb_stage = 0u8;
    let mut w19sb_saw_hi = false;
    let mut w19sb_gb0 = 0u64;
    // W20 (shell-interact): the shell-probe input stream -- queued
    // behind the w15 bytes in FIFO order, ahead of the w17 reboot
    // driver so the scripted reset doors stay the terminal command.
    // The probe is honest guest-side work a live shell on the
    // console performs: the line-discipline echo carries each
    // command back, `cat /proc/version` returns the guest kernel's
    // own version string, `ls /` the initramfs root dir, and the
    // end marker closes the round-trip. `scq` counts the uart's
    // accepted bytes, `rx_lines` the [guest] lines carrying either
    // probe token, `prompt` the lines carrying the shell's `/ #`
    // prompt marker.
    const W20_SCRIPT: &[u8] =
        b"echo w20-alive\ncat /proc/version\nls /\necho w20-done\n";
    let mut w20_script_off = 0usize;
    let mut w20_scq = 0u64;
    let mut w20_rx_lines = 0u64;
    let mut w20_prompt = 0u64;
    // W20 bound discriminator: the guest's IER writes named verbatim
    // (bounded) -- zero writes means the 8250 never probed; writes
    // that never set RDAI mean the tty opened write-only or never
    // opened for read; an RDAI latch proves the console-open door.
    let mut w20_ier_log = 0u64;
    // W20: the read-side census by register -- a bound serial
    // driver polls LSR/IIR continuously (tx-wait spins, RX ISRs);
    // probe-only reads mean the port never took a driver.
    let mut w20_urd = [0u64; 8];
    // W21: the WRITE-side census by register -- the w20 bound read
    // the trace's 48-line print cap as "zero writes after exit
    // 5568"; this per-offset ledger has no cap, so an open's
    // LCR/MCR/IER burst past the print bound still counts.
    let mut w20_uwd = [0u64; 8];
    // W21: the unmodeled ISA-serial windows (COM2 0x2f8, COM3 0x3e8,
    // COM4 0x2e8) -- any PIO touch there is the guest's 8250 probing
    // a port this leg does not serve; a nonzero census names the
    // "driver claimed a different base" residual.
    let mut w21_comx = [0u64; 3];
    let mut w21_comx_log = 0u64;
    // W21: the RTE[4] unmask watch -- the guest's request_irq(4)
    // end shows as masked->clear; staying masked through the serial
    // driver's startup names the polling-port bound.
    let mut w21_rte4_masked_prev = true;
    let mut w21_rte4_unmasks = 0u64;
    // W21 (cf9-reset): the native-door probe scripts, one per boot
    // generation -- phase 0 stages the CF9 canonical-sequence probe
    // (inb the latch, outb byte|0x02 SYS_RST, outb byte|0x0E
    // FULL_RST), phase 1 the 8042 pulse probe (outb 0xFE to 0x64),
    // phase 2 nothing so the pinned w17 driver exercises the
    // guest's own reboot path unmodified while the touch census
    // names which of the three doors it actually walks. The cursor
    // re-stages at every commit like the w17 driver's, so each boot
    // types exactly its own door write.
    const W21_DOOR_SCRIPTS: [&[u8]; 3] = [b"cf9rst cf9\n", b"cf9rst kbd\n", b""];
    let mut w21_phase = 0usize;
    let mut w21_script_off = 0usize;
    // W24 (boot-gen3): the per-generation marker/characterization
    // scripts, indexed by boot generation the same way the door
    // phase is -- staged between the w20 probe and the
    // generation's door write so a gen-2 disk write reaches the
    // wire before its own reset and gen-3's readback precedes
    // its reboot driver. Gen-0/1 carry the empty slice (the
    // vacuous feed preserves the predecessor's stream exactly).
    // Gen-2 lands the bounded markers the surviving-state ledger
    // reads in gen-3: one virtio-blk sector (seek=8, the same
    // single-sector dd shape that completed in gen-0) and a
    // low-RAM marker word the strict-devmem window allows
    // (0x50000 sits inside the POST span the door re-POSTs, so
    // gen-3's read doubles as the RAM-wipe witness). Gen-3 reads
    // both back and re-runs the bounded net probe -- bounded
    // commands only, so the stream cannot park the wire behind
    // its own reboot driver.
    const W24_GEN_SCRIPTS: [&[u8]; 4] = [
        b"",
        b"",
        b"echo w24g2-mwr\ndevmem 0x50000 32 0x5747324d\necho w24g2-mwr-done\n",
        b"echo w24g3-alive\ncat /proc/version\ndevmem 0x50000 32\nip link set eth0 up\ncat /sys/class/net/eth0/address /sys/class/net/eth0/operstate\ncat /sys/block/vda/size\necho w24g3-done\n",
    ];
    let mut w24_script_off = 0usize;
    // W25 (fileio-persist): the per-generation file-persistence
    // feed, selected by the same `w17r_commit` index convention --
    // gen-0's slice mounts the staged disk image's ext2 partition
    // and commits a real file through the guest VFS (`echo >
    // /mnt/data/f` + sync -- never `dd`: the write rides
    // the fs layer's own bio path), gen-1's remounts read-only
    // and byte-compares the file verbatim, gen-2/3 carry the
    // empty slice so their streams are bit-identical to the
    // predecessor's. The filesystem sits inside an MBR partition
    // at LBA 128 so the w14 slot's absolute `seek=9` scratch
    // write and every sibling lane's pattern window land clear of
    // its metadata. One combined verdict line per gen duplexes
    // onto /dev/hvc0 -- the serial wire shreds marks under printk
    // interleave, so the virtio-console channel carries the
    // verbatim copy the `[VMM][hvc0]` door prints clean; gen-0's
    // critical path stays at seven commands (mkdir, mount, rc,
    // VFS write, sync, hvc0 verdict) because each extra
    // open/write/close of the port costs guest-time inside the
    // ~20 s park window, and gen-1's read-back cat is what the
    // persistence claim actually needs verbatim. `sync` is the
    // durability point -- the cf9 reset door is a machine reset,
    // not a fs-aware shutdown, so no umount rides the path.
    const W25FP_GEN_SCRIPTS: [&[u8]; 4] = [
        b"echo w25fp-g0-start\nmkdir -p /mnt/data\nmount -t ext2 /dev/vda1 /mnt/data || mount -t ext4 /dev/vda1 /mnt/data || mount /dev/vda1 /mnt/data\nrc=$?\necho W25FP-FILE-MARKER-2e9d4c8f0157ab > /mnt/data/f\nsync\necho w25fp-mnt-rc=$rc w25fp-wr-done > /dev/hvc0\n",
        b"echo w25fp-g1-start\nmkdir -p /mnt/data\nmount -t ext2 -o ro /dev/vda1 /mnt/data || mount -t ext4 -o ro /dev/vda1 /mnt/data || mount -o ro /dev/vda1 /mnt/data\nrc=$?\ncat /mnt/data/f > /dev/hvc0\nif [ \"$(cat /mnt/data/f)\" = \"W25FP-FILE-MARKER-2e9d4c8f0157ab\" ]; then M=1; else M=0; fi\necho w25fp-mnt-rc=$rc w25fp-file-match=$M w25fp-rd-done > /dev/hvc0\n",
        b"",
        b"",
    ];
    let mut w25fp_script_off = 0usize;
    // W25 (file-mmap): the per-generation mmap-persistence feed,
    // selected by the same `w17r_commit` index convention --
    // gen-0's slice mounts the staged disk image's ext2
    // partition and drives the lane helper's write leg (open
    // O_RDWR|O_CREAT|O_TRUNC, ftruncate 8192, MAP_SHARED
    // write-through, msync MS_SYNC, fsync, the MAP_PRIVATE COW
    // leg, the SIGBUS beyond-EOF probe), gen-1's remounts
    // read-only and drives the verify leg's byte-exact compare,
    // gen-2/3 carry the empty slice so their streams are
    // bit-identical to the predecessor's. The mount chain is the
    // honest ext2 -> ext4 -> plain fallback (the kernel carries
    // no CONFIG_EXT2_FS; the ext4 driver binds ext2 volumes via
    // EXT4_USE_FOR_EXT2). The durability point rides inside
    // the helper -- file fsync + directory fsync (`w dsy
    // rc=`), strictly stronger than the bare `sync` applet
    // that wedged the first attempt; the cf9 reset door is a
    // machine reset, not a fs-aware shutdown, so no umount
    // rides the path. Seven commands on the gen-0 critical
    // path and seven on gen-1's; the helper's marks duplex
    // COM1-raw + /dev/hvc0 inside the binary, so the script
    // side only owes the one combined verdict line.
    const W25FM_GEN_SCRIPTS: [&[u8]; 4] = [
        // Re-aim (corr-w25-file-mmap): the bare `sync` applet
        // wedged in-wedge on this carrier (canon run: busybox
        // sync pid=82 in D-state while every queue read drained
        // -> w15 park bound tore the run at gen=0) -- the lane's
        // sync point rides inside the helper instead (file
        // fsync + dir fsync -> `w dsy rc=`).
        b"echo w25fm-g0-start\nmkdir -p /mnt/fm\nmount -t ext2 /dev/vda1 /mnt/fm || mount -t ext4 /dev/vda1 /mnt/fm || mount /dev/vda1 /mnt/fm\nrc=$?\n/usr/bin/w25fmmap w /mnt/fm/fmap.bin /mnt/fm/fbus.bin\nbrc=$?\necho w25fm-mnt-rc=$rc w25fm-brc=$brc w25fm-w-fed > /dev/hvc0\n",
        b"echo w25fm-g1-start\nmkdir -p /mnt/fm\nmount -t ext2 -o ro /dev/vda1 /mnt/fm || mount -t ext4 -o ro /dev/vda1 /mnt/fm || mount -o ro /dev/vda1 /mnt/fm\nrc=$?\n/usr/bin/w25fmmap v /mnt/fm/fmap.bin\nbrc=$?\necho w25fm-mnt-rc=$rc w25fm-vrc=$brc w25fm-v-fed > /dev/hvc0\n",
        b"",
        b"",
    ];
    let mut w25fm_script_off = 0usize;
    // W21 (cf9-reset): the reset-door touch census -- every trapped
    // touch of the chipset reset doors, counted before the dispatch
    // arms so a byte the arm shape drops (a non-pulse 0x64 command,
    // the 0xCF9 prep byte that only latches, a port-0x92 fast-reset
    // write) still names the door the guest's reboot chain actually
    // walks. `d60` is the 8042 data port, `krd`/`kwr` the
    // command/status port by direction, `f92` the fast-reset port
    // this model does not answer, `crd`/`cwr` the LPC reset-control
    // register by direction (the canonical sequence reads 0xCF9
    // back before it writes).
    let mut w21d_d60 = 0u64;
    let mut w21d_krd = 0u64;
    let mut w21d_kwr = 0u64;
    let mut w21d_f92 = 0u64;
    let mut w21d_crd = 0u64;
    let mut w21d_cwr = 0u64;
    let mut w21d_log = 0u64;

    // W15 (exception-delivery): arm the kick watchdog BEFORE the run
    // loop so a no-exit guest spin still surfaces samples. Failure is
    // non-fatal -- the leg runs without it exactly like the sibling did.
    if w15_watchdog_spawn(&mut cur, vcpu_cptr) {
        print("[vmm_smoke] w15 watchdog armed\n");
    } else {
        print("[vmm_smoke] w15 watchdog spawn refused\n");
    }
    let mut w25_iters = 0u64;
    while exits < con::MAX_CONSUMER_EXITS {
        w25_iters += 1;
        w25_spinbeat("run", w25_iters);
        #[cfg(feature = "ext-smp-ipi")]
        {
            if w17r_pending {
                print("[vmm_smoke] ext-smp bound: BSP reboot with AP requires [DECISAO]\n");
                break;
            }
            smp.observe(vm_cptr, &lapic);
            smp.step(&gmap, &mut hpet, &mut ioapic, vcpu_cptr, &mut lapic);
            if smp.complete() {
                break;
            }
        }
        // W17 (clean-reboot): commit a latched reset request once
        // the leg's own inject commits have had one entry to run
        // -- `w15_inj_in_flight` is a leg-local flag cleared on
        // every counted exit's RIP read, so the defer orders only
        // leg-side door commits against the re-author and says
        // nothing about kernel-side parks. W19 (vm-reset-op): the
        // kernel-side parks are now the SYS_VM_RESET transaction's
        // subject -- the op atomically discards every prior-epoch
        // delivery occupant under the all-parked guard and hands
        // back the new boot generation, so the leg's commit path
        // carries no bounded drive-drain of its own. The commit
        // re-stages the authored pages, resets the legacy models,
        // clears the leg's segment shadows, and re-authors the
        // entry state only after the op succeeds; past the bound
        // the doors go dead (the latched request drops
        // uncommitted -- the honest bound for a reboot the model
        // already granted once).
        if w17r_pending {
            if w15_inj_in_flight {
                w17r_defer += 1;
            } else if w17r_commit >= W17R_MAX_RESETS {
                w17r_pending = false;
            } else {
                // W19 (vm-reset-op): the SYS_VM_RESET transaction
                // owns the epoch cut now -- one door call
                // atomically discards every prior-epoch delivery
                // occupant (the VM-level latch, the per-vCPU
                // staged surfaces, the reported exception and
                // qualification, the hlt mark, the backend
                // entry-event/window arm) under the kernel's
                // all-parked guard and returns the new boot
                // generation. The leg commits its model rebuild +
                // `author_vcpu_entry` ONLY on success: a Busy
                // refusal (a vCPU still in flight) defers like
                // the inject-in-flight window, and any other
                // typed refusal drops the request past the bound
                // -- the same honest bound for a reboot the
                // model already granted once.
                match vm_reset(vm_cptr) {
                    // corr-w19vmr (F-W19VMR-REV-1): bound the
                    // INVALID defer -- the same wire code also
                    // carries the op's permanent refusals (a
                    // quarantined `dying` vCPU never un-dies), so
                    // past `W17R_MAX_RESET_DEFERS` passes the
                    // request falls into the shared refusal arm
                    // below and drops counted instead of
                    // deferring forever.
                    Err(e) if e == SYS_ERR_VM_INVALID && w17r_defer < W17R_MAX_RESET_DEFERS => {
                        w17r_defer += 1;
                    }
                    Err(e) => {
                        w17r_refused += 1;
                        print("[vmm_smoke] w19 vm_reset refused ret=");
                        print_hex(e);
                        print("\n");
                        w17r_pending = false;
                    }
                    Ok(generation) => {
                        w17r_commit += 1;
                        w19_last_gen = generation;
                        if w19sb_stage < W19SB_COMMITTED {
                            w19sb_stage = W19SB_COMMITTED;
                        }
                        w19sb_gb0 = guest_bytes;
                        print("[vmm_smoke] w17r reset commit n=");
                        print_u64(w17r_commit);
                        print(" @exits=");
                        print_u64(exits);
                        print(" gen=");
                        print_u64(generation);
                        print("\n");
                        // W22 (blk-persist): freeze the blk
                        // census at the commit point -- boot-1's
                        // write ledger verbatim before the second
                        // boot's chains add to it.
                        w22_b1_out = w14_cen.req_out;
                        w22_b1_wsec = w14_cen.sec_w;
                        w22_b1_flush = w14_cen.req_flush;
                        w22_b1_in = w14_cen.req_in;
                        w22_b1_rsec = w14_cen.sec_r;
                        w22_b1_dsc = w14_cen.dsc;
                        w22_b1_chains = w14_cen.chains;
                        print("[vmm_smoke] w22 b");
                        print_u64(generation);
                        print(" out=");
                        print_u64(w22_b1_out);
                        print(" wsec=");
                        print_u64(w22_b1_wsec);
                        print(" flush=");
                        print_u64(w22_b1_flush);
                        print(" in=");
                        print_u64(w22_b1_in);
                        print(" rsec=");
                        print_u64(w22_b1_rsec);
                        print(" dsc=");
                        print_u64(w22_b1_dsc);
                        print(" chains=");
                        print_u64(w22_b1_chains);
                        print("\n");
                        // The five authored slots are deterministic:
                        // +0 zpage, +1 cmdline, +2 gdt, +3 acpi, +4 lapic
                        // stub. With the flat window live the rewrite goes
                        // through it -- `frame_unmap` would tear the window
                        // mappings of the same caps; without it the slot
                        // remaps at STAGE_VADDR and unmaps.
                        let zp_inputs = ZeroPageInputs {
                            ram_size: plan.ram_size,
                            cmdline_gpa: CMDLINE_GPA,
                            cmdline_len: (CMDLINE.len() - 1) as u32,
                            initrd_gpa: plan.initrd_gpa as u32,
                            initrd_size: initrd_member.byte_len as u32,
                            acpi_rsdp_gpa: acpi_img_layout.rsdp,
                        };
                        let authored_fill = |idx: usize, page: &mut [u8; 4096]| -> bool {
                            match idx {
                                0 => {
                                    zeropage::build(page, &bz, &zp_inputs).is_ok() && {
                                        w17r_reserve_payload(
                                            page,
                                            plan.kernel_end_gpa,
                                            plan.initrd_gpa,
                                            plan.initrd_end_gpa,
                                        );
                                        true
                                    }
                                }
                                1 => {
                                    page[..CMDLINE.len()].copy_from_slice(CMDLINE);
                                    true
                                }
                                2 => {
                                    let mut gd = [0u8; gdt::BOOT_GDT_LEN];
                                    gdt::build(&mut gd);
                                    let tss = gdt::encode_descriptor(
                                        con::TSS_GPA as u32,
                                        con::TSS_LIMIT as u32,
                                        con::TSS_DESC_ACCESS,
                                        0,
                                    );
                                    gd[gdt::DESC_LEN..2 * gdt::DESC_LEN]
                                        .copy_from_slice(&tss.to_le_bytes());
                                    page[..gdt::BOOT_GDT_LEN].copy_from_slice(&gd);
                                    true
                                }
                                3 => {
                                    let mut img = [0u8; acpi::ACPI_IMAGE_LEN];
                                    if acpi::emit_all(
                                        &mut img,
                                        ACPI_GPA as u64,
                                        &[0],
                                        plan.ram_size,
                                    )
                                    .is_err()
                                    {
                                        return false;
                                    }
                                    page[..acpi::ACPI_IMAGE_LEN].copy_from_slice(&img);
                                    true
                                }
                                _ => true, // +4 lapic stub stays a zero page.
                            }
                        };
                        let authored_gpas = [
                            ZPAGE_GPA as u64,
                            CMDLINE_GPA as u64,
                            GDT_GPA as u64,
                            ACPI_GPA as u64,
                            con::LAPIC_STUB_GPA,
                        ];
                        let mut restaged = true;
                        for (i, gpa) in authored_gpas.iter().enumerate() {
                            let one = if w11_win_ok {
                                let page =
                                    unsafe { &mut *((W11_GVA_BASE + gpa) as *mut [u8; 4096]) };
                                page.fill(0);
                                authored_fill(i, page)
                            } else {
                                w17_restage_frame(con::AUTHORED_SLOT_BASE + i as u64, |p| {
                                    authored_fill(i, p)
                                })
                            };
                            restaged = restaged && one;
                        }
                        if !restaged {
                            print("[vmm_smoke] w17r restage failed\n");
                            break;
                        }
                        // The legacy models reset like silicon's warm reset
                        // -- the virtio transports, the disk image, the RTC,
                        // and the gmem/flat windows persist (card RAM and
                        // battery state survive a warm boot); the guest's
                        // status-0 driver reset re-negotiates each
                        // transport in-model.
                        uart_rx = uart16550::Uart16550::new();
                        uart = con::Uart::new();
                        pit2 = con::Pit2::new();
                        pit = pit::Pit::new();
                        pic = pic::PicPair::new();
                        hpet = hpet::Hpet::new();
                        ioapic = ioapic_guest::IoApic::new();
                        lapic = con::Lapic::new();
                        w11_cf8.reset();
                        w13_host = pcihost::PciHostBridge::new();
                        w17r_cf9_shadow = 0;
                        efer = 0;
                        fs_base = 0;
                        gs_base = 0;
                        // W24 (third-reset-bound): the stale-delivery
                        // streak is per-boot evidence -- a fresh
                        // generation's identical-rip storm counts
                        // from zero (the commit itself is the guest
                        // progress the streak measures against).
                        w24_dlv_rip = u64::MAX;
                        w24_dlv_vec = 0xff;
                        w24_dlv_streak = 0;
                        // The new generation's scripts stage
                        // fresh -- re-arm the feed markers.
                        w24_door_fed = false;
                        w24_s17_fed = false;
                        w24_m_fed = false;
                        // W25 (fileio-persist): the file feed's
                        // latch re-arms the same way.
                        w25fp_fed = false;
                        // W25 (file-mmap): the mmap feed's latch
                        // re-arms the same way.
                        w25fm_fed = false;
                        // PCI program state clears like silicon: BAR
                        // shadows re-arm empty and the doorbell trackers
                        // forget the old GPAs. The stale gmem routes do
                        // NOT stay mapped -- a fresh generation assigns
                        // BARs wherever its allocator puts them, and a
                        // gen-2 BAR3/notify commit landing on a gen-1
                        // route writes into a sibling device's pin frame
                        // (observed: rng's gen-2 BAR3 at a stale blk
                        // BAR3 GPA routed rng's MSI-X table writes into
                        // blk's pin page; blk's completions then
                        // injected rng's vectors and the boot read
                        // parked on IRQ_NONE). Unmap each tracked route
                        // before the trackers forget it; the pin frames
                        // and their flat-window VAs stay -- they are
                        // the model's own state.
                        let mut stale_unmap = 0u64;
                        for g in [
                            w11_bar3_gpa,
                            w12_bar3_gpa,
                            w13_bar3_gpa,
                            w11_notify_gpa,
                            w13_notify_gpa,
                        ] {
                            if g != 0 && gmem_unmap(gmem_cptr, g).is_ok() {
                                stale_unmap += 1;
                            }
                        }
                        if w12_notify_base != 0 {
                            let mut bits = w12_notify_map;
                            while bits != 0 {
                                let i = u64::from(bits.trailing_zeros());
                                if gmem_unmap(gmem_cptr, w12_notify_base + (i << 12))
                                    .is_ok()
                                {
                                    stale_unmap += 1;
                                }
                                bits &= bits - 1;
                            }
                        }
                        print("[vmm_smoke] w17r stale unmap n=");
                        print_u64(stale_unmap);
                        print("\n");
                        w11_bar3_shadow = 0;
                        w11_bar3_written = false;
                        w11_bar3_probe = false;
                        w11_bar3_gpa = 0;
                        w11_notify_gpa = 0;
                        w12_bar3_shadow = 0;
                        w12_bar3_written = false;
                        w12_bar3_probe = false;
                        w12_bar3_gpa = 0;
                        w12_notify_map = 0;
                        w12_notify_base = 0;
                        w13_bar3_shadow = 0;
                        w13_bar3_written = false;
                        w13_bar3_probe = false;
                        w13_bar3_gpa = 0;
                        w13_notify_gpa = 0;
                        #[cfg(feature = "w22-virtio-console")]
                        {
                            w22_bar3_shadow = 0;
                            w22_bar3_written = false;
                            w22_bar3_probe = false;
                            w22_bar3_gpa = 0;
                            w22_notify_map = 0;
                            w22_notify_base = 0;
                        }
                        // The ended boot's bound-detector and census latches
                        // must not fire on the fresh one.
                        w15_kernel_seen = false;
                        w15_prev_kernel = false;
                        w15_kernel_hi = false;
                        // Re-aim (w21-cf9-reset): the post-userspace bound
                        // belongs to a generation that HAS reached
                        // userspace -- boot-1's stale latch counted the
                        // fresh boot's kernel-init churn (PCI probes, CPUID
                        // storms) toward the 8192-exit streak and killed
                        // gen-2 mid-init. Disarm until the new generation
                        // latches its own userspace rip. (The assignment
                        // set is the w23 lane's superset below -- same
                        // four latches plus the exception forensics.)
                        loop_rip = u64::MAX;
                        loop_class = u64::MAX;
                        loop_streak = 0;
                        timer_last_rip = u64::MAX;
                        timer_streak = 0;
                        halt_streak = 0;
                        extint_streak = 0;
                        extint_ring_len = 0;
                        w16_tick_credit = 0;
                        w17_warn_exits = 0;
                        w15_halt_probe_pending = true;
                        w17r_gen_exits = exits;
                        // W21 (cf9-reset): the delivery log's print
                        // budget re-arms per generation too -- a
                        // stalled second boot's deliveries are the
                        // evidence, not the ended boot's. Same for
                        // the held-ipi and held-decision budgets.
                        w10_inject_log = 0;
                        w17_ipi_gate = 0;
                        w14_blk.tr_irq = 0;
                        w14_net.tr_irq = 0;
                        w14_rng.tr_irq = 0;
                        // F-W21CF9-REV-2 (corr-w21-cf9-reset): the
                        // per-device `w14 tbl` MSI-X-table print cap
                        // (`c.tr_tbl < 12` in w14_poll) is the same
                        // class of diagnostic budget -- cumulative
                        // across generations until re-armed here, a
                        // long run could starve a later boot's table
                        // evidence. w14_con never polls a table
                        // (cfg-only census), so it carries no budget
                        // to re-arm.
                        w14_blk.tr_tbl = 0;
                        w14_net.tr_tbl = 0;
                        w14_rng.tr_tbl = 0;
                        w17r_starve_rip = u64::MAX;
                        w17r_starve_n = 0;
                        // W23 (post-userspace-bound): the frontier
                        // census rides the same per-boot rule -- the
                        // ended boot's ring-3 sighting must not count
                        // the fresh boot's bring-up churn as
                        // post-userspace work. Re-arm the boundary so
                        // the bound measures THIS boot: kernel exits
                        // start streaking only after THIS boot's own
                        // ring-3 entry, and the `w15 userspace`
                        // crossing print fires again for it. The
                        // armed-exception forensics latch is the same
                        // class of per-boot state (one deep dump +
                        // 16 delivery lines per boot).
                        w15_first_user_rip = u64::MAX;
                        w15_first_user_exit = 0;
                        w15_last_user_rip = 0;
                        w15_post_streak = 0;
                        w15_exc_dumped = false;
                        w15_exc_lines = 0;
                        // The W18 frame census is the same class: its
                        // slots key off guest stack-top addresses that
                        // name the ENDED boot's tasks -- carried over,
                        // a bound-time `w18 live` prints the old boot's
                        // parked frames as if they were the fresh
                        // boot's (the nr=169 sys_reboot frame the
                        // previous lane read as proof of boot-2
                        // userspace was exactly this residue). Re-arm
                        // the table so each boot's census is its own.
                        w18.samples = 0;
                        w18.slot_n = 0;
                        w18.slot_ovf = 0;
                        w18.nr_seen = [0; 512];
                        w18.nr_done = [0; 512];
                        w18.nr_err = [0; 512];
                        w18.first_ret = [u64::MAX; 4];
                        // Re-feed the W17 script on the rebooted guest so the
                        // second boot issues its own `reboot -f` (latched,
                        // then dropped past the commit bound) and sysrq doors.
                        w17r_script_off = 0;
                        // W20: re-feed the shell probe the same way --
                        // each boot's /bin/sh gets its own round-trip
                        // before the reboot bytes land.
                        w20_script_off = 0;
                        // W21 (cf9-reset): advance the door phase and
                        // restage the door cursor -- each boot types
                        // its own door write (cf9 -> kbd -> none).
                        w21_phase =
                            (w21_phase + 1).min(W21_DOOR_SCRIPTS.len() - 1);
                        w21_script_off = 0;
                        // W24 (boot-gen3): the new generation's
                        // marker script stages fresh too.
                        w24_script_off = 0;
                        // W25 (fileio-persist): the new
                        // generation's file script stages fresh
                        // too -- gen-1's slice is the read-back.
                        w25fp_script_off = 0;
                        // W25 (file-mmap): the new generation's
                        // mmap script stages fresh too -- gen-1's
                        // slice is the byte-verify leg.
                        w25fm_script_off = 0;
                        if !author_vcpu_entry(vcpu_cptr) {
                            print("[vmm_smoke] w17r re-author failed\n");
                            break;
                        }
                        print("[vmm_smoke] w17r re-authored: flat-32 entry\n");
                        if w19sb_stage < W19SB_RE_AUTHORED {
                            w19sb_stage = W19SB_RE_AUTHORED;
                        }
                        // W19 (second-boot): the member head and the
                        // `ltr` site are the bytes the second entry
                        // fetches first -- print them before entry so
                        // the log records what was actually there.
                        w19sb_probe(&gmap, vcpu_cptr, true);
                        // W24 (boot-gen3): the surviving-state
                        // ledger, verbatim, before the POST wipes
                        // it -- what the ended generation left in
                        // guest RAM, the disk backing's marker
                        // sector, and the virtio transports'
                        // negotiated state the commit leaves live
                        // in-model. The gen-1 print is the
                        // pre-write baseline the later commits
                        // diff against.
                        if w11_win_ok {
                            w24g3_state_pre(w17r_commit as u64, plan.initrd_gpa);
                            print("[vmm_smoke] w24g3 vstate g");
                            print_u64(w17r_commit as u64);
                            print(" blk st=0x");
                            print_hex(u64::from(
                                w11_blk.transport().device_status(),
                            ));
                            print(" feat=0x");
                            print_hex(w11_blk.transport().features_accepted());
                            print(" net st=0x");
                            print_hex(u64::from(
                                w12_net.transport().device_status(),
                            ));
                            print(" feat=0x");
                            print_hex(w12_net.transport().features_accepted());
                            print(" rng st=0x");
                            print_hex(u64::from(
                                w13_rng.transport().device_status(),
                            ));
                            print(" feat=0x");
                            print_hex(w13_rng.transport().features_accepted());
                            print("\n");
                        }
                        // A real reset re-POSTs RAM; the door keeps
                        // it by contract. Re-zero the uncommitted
                        // spans so boot-N sees the same fresh memory
                        // boot-1 did (two dirty-RAM walls evidence
                        // the divergence already: the busy-TSS `ltr`
                        // and the code-page `retf`).
                        w19sb_rambo(&plan);
                        // W22 (second-boot-bound): member page 0's
                        // boot-1 residue, verbatim, before the
                        // restore overwrites it -- the census that
                        // falsified the page-0-residue theory (the
                        // page used to sit in the window's index-0
                        // cptr hole, so the snapshot could not see
                        // it and boot-2 re-executed whatever it
                        // carried).
                        if w19sb_snap_n != 0 {
                            w22_page0_dirty();
                        }
                        // And re-POST the payload image itself: the
                        // member's frames carry boot-1's in-place
                        // mutations (the self-relocated `lgdt`
                        // pseudo-descriptor and the busy TSS -- the
                        // two named walls) back into boot-2's reads.
                        w19sb_snap_restore(w19sb_snap_n);
                        // W24 (boot-gen3): the post-POST ledger --
                        // the same pages after the wipe, so the
                        // RAM-freshness claim reads as evidence
                        // (nz=0 on the POST spans, nz>0 on the
                        // initrd span the restore preserved).
                        if w11_win_ok {
                            w24g3_state_post(w17r_commit as u64, plan.initrd_gpa);
                        }
                        w17r_pending = false;
                    }
                }
            }
        }
        let mut exit = 0u64;
        let mut p0 = 0u64;
        let mut p1 = 0u64;
        #[cfg(feature = "ext-smp-ipi")]
        {
            smp.bsp_entries += 1;
        }
        // W25 (exit-freeze): the in-flight marker -- the last
        // `w25 enter` line with no following exit output names the
        // `vcpu_run` call the freeze wedged inside (the w24 record's
        // kernel tail already narrows it to the VMCS arm window, and
        // this marker makes the syscall-side verdict byte-exact).
        // Stride-printed so the run's log volume stays flat.
        if exits % W25_ENTER_STRIDE == 0 {
            print("[vmm_smoke] w25 enter ");
            print_u64(exits);
            print("\n");
        }
        match vcpu_run(vcpu_cptr, &mut exit, &mut p0, &mut p1) {
            Ok(()) => {
                // W7 (linux-guest-init): the entry-fail storm — KVM's
                // guest-state re-check bounces a nested `vmresume` at a
                // frozen RIP between real exits (reason=0x8000_0021).
                // These are flap exits, not guest progress: print the
                // same marker and resume WITHOUT counting them, so
                // `exits` stays the honest forward-progress measure.
                if exit == VCPU_RUN_EXIT_UNKNOWN && p0 == 0x8000_0021 {
                    print("[vmm_smoke] w4 exit ");
                    print_u64(exit);
                    print(" p0=");
                    print_hex(p0);
                    print("\n");
                    // W20 (pdptr-shadow): a flap exit that persists is
                    // not a flap -- the composed guest state is
                    // enter-invalid (HW's PDPTE re-check rejected the
                    // entry), and no guest-visible event exists for the
                    // verdict. Bound the leg on the sustained streak
                    // instead of storming on a dead entry image.
                    w20_efail_streak += 1;
                    if w20_efail_streak >= 64 {
                        print("[vmm_smoke] w20 bound: entry-check fail n=");
                        print_u64(w20_efail_streak);
                        print("\n");
                        break;
                    }
                    continue;
                }
                w20_efail_streak = 0;
                exits += 1;
                // W25 (exit-freeze): publish the census for the
                // watchdog sentinel -- a relaxed store per counted
                // exit keeps the stall verdict honest (flap exits
                // deliberately excluded; they are not guest progress).
                W25_EXITS_SNAPSHOT.store(exits, Ordering::Relaxed);
                // W16 (intx-isr): debit the producer credit on every
                // exit in the serviced loop -- same quantum as the
                // park's per-poll debit, so one credit names one
                // cadence period on either side of the halt line.
                w16_tick_credit = w16_tick_credit.saturating_add(1);
                // W16 (nohz-broadcast): reason 7, the interrupt-window
                // exit -- the hypervisor armed it when a staged vector
                // met a blocked guest (the `sti; hlt` shadow that ate
                // every committed wake as an entry-fail); the window
                // opening means the deferred vector lands on the next
                // entry. Counted like any real exit -- it retires the
                // boundary instruction the shadow covered.
                if exit == VCPU_RUN_EXIT_UNKNOWN && p0 == 0x7 {
                    w16_window_exits += 1;
                    if w16_window_log < 16 {
                        w16_window_log += 1;
                        print("[vmm_smoke] w16 irq-window exit @exits=");
                        print_u64(exits);
                        print("\n");
                    }
                }
                // W15: the first counted exit after a committed
                // wake delivery is the genuinely-resumed exit --
                // counted here, at the exit path the resumed vCPU
                // produces, not at the delivery commit itself.
                if w15_resume_pending {
                    w15_resume_pending = false;
                    w15_resumed_exits += 1;
                }
                // W15 (syscall-delivery): ring census on the exit's
                // own RIP -- one door read per counted exit, the
                // same per-exit price the leg's other instruments
                // pay.
                // A failed read skips the census arms -- the exit
                // stays counted but nothing is classified; rip=0 is
                // never synthesized into the return bucket, and the
                // inject debit stays armed for the next countable
                // exit.
                let w15_rip = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP);
                if let Ok(w15_rip) = w15_rip {
                    let w15_kernel = w15_rip >= 0xffff_8000_0000_0000;
                    if w15_kernel {
                        w15_kernel_seen = true;
                    }
                    if w15_kernel_seen && w15_kernel != w15_prev_kernel {
                        if w15_kernel {
                            if w15_inj_in_flight {
                                // The leg committed an inject during
                                // the previous exit's service -- this
                                // kernel landing is the injected
                                // vector, not a guest-initiated call.
                                w15_inj_entries += 1;
                            } else {
                                w15_sys_entries += 1;
                                if w15_entry_site_n < w15_entry_sites.len()
                                    && !w15_entry_sites[..w15_entry_site_n]
                                        .contains(&w15_rip)
                                {
                                    w15_entry_sites[w15_entry_site_n] =
                                        w15_rip;
                                    w15_entry_site_n += 1;
                                    print("[vmm_smoke] w15 sys entry rip=");
                                    print_hex(w15_rip);
                                    print(" exits=");
                                    print_u64(exits);
                                    print("\n");
                                } else if w15_entry_site_n
                                    == w15_entry_sites.len()
                                    && !w15_entry_sites.contains(&w15_rip)
                                {
                                    w15_site_ovf += 1;
                                }
                            }
                        } else {
                            w15_sys_returns += 1;
                            if w15_return_site_n
                                < w15_return_sites.len()
                                && !w15_return_sites
                                    [..w15_return_site_n]
                                    .contains(&w15_rip)
                            {
                                w15_return_sites[w15_return_site_n] =
                                    w15_rip;
                                w15_return_site_n += 1;
                                print("[vmm_smoke] w15 sys ret rip=");
                                print_hex(w15_rip);
                                print(" exits=");
                                print_u64(exits);
                                print("\n");
                            } else if w15_return_site_n
                                == w15_return_sites.len()
                                && !w15_return_sites.contains(&w15_rip)
                            {
                                w15_site_ovf += 1;
                            }
                        }
                        w15_prev_kernel = w15_kernel;
                    }
                    // W19 (second-boot): post-commit rip bands
                    // name how far the rebooted guest climbed --
                    // the authored stub (<1MiB), the member text
                    // (<16MiB), the relocated/decompressed text
                    // (>=16MiB), then the LMA kernel; userspace is
                    // a low rip after kernel-hi, and any serial
                    // byte past the commit baseline is console.
                    if w17r_commit != 0 {
                        if w15_rip >= 0xffff_8000_0000_0000 {
                            if w19sb_stage < W19SB_KERNEL_HI {
                                w19sb_stage = W19SB_KERNEL_HI;
                            }
                            w19sb_saw_hi = true;
                        } else if w15_rip >= 0x100_0000 {
                            if w19sb_stage < W19SB_DECOMP_HIGH {
                                w19sb_stage = W19SB_DECOMP_HIGH;
                            }
                        } else if w15_rip >= 0x10_0000 {
                            if w19sb_stage < W19SB_MEMBER_TEXT {
                                w19sb_stage = W19SB_MEMBER_TEXT;
                            }
                        } else if w19sb_stage < W19SB_ENTERED {
                            w19sb_stage = W19SB_ENTERED;
                        }
                        if w19sb_saw_hi && w15_rip < 0x8000_0000 {
                            // corr-w19sb (F-W19SB-REV-2): the bare
                            // <2GiB band was a tautology -- saw_hi
                            // rides in from boot 1 and the first
                            // post-commit exit at any low rip (the
                            // re-entered entry stub itself) latched
                            // `userspace` before a single ring-3
                            // exit. Require real CPL3 evidence on
                            // the sampled exit: cs RPL==3.
                            let cs_sel = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_SEL).unwrap_or(0);
                            if cs_sel & 3 == 3 && w19sb_stage < W19SB_USERSPACE {
                                w19sb_stage = W19SB_USERSPACE;
                            }
                        }
                        if guest_bytes > w19sb_gb0 && w19sb_stage < W19SB_CONSOLE {
                            w19sb_stage = W19SB_CONSOLE;
                        }
                    }
                    w15_inj_in_flight = false;
                }
                pit2.tick();
                // W15 (exception-delivery): progress heartbeat --
                // every 65536 exits name the live RIP/RSP/CS so a
                // guest wedged mid-boot shows WHERE it spins (the
                // halt census only fires on halt exits; a jiffies-
                // dead busy-wait exits never).
                if (exits & 0xFFFF) == 0 {
                    // A failed RIP read skips the beat -- rip=0 is
                    // never printed.
                    if let Ok(rip_h) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) {
                        let rsp_h = vcpu_reg_read(vcpu_cptr, VCPU_REG_RSP).unwrap_or(0);
                        let cs_h = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_SEL).unwrap_or(0);
                        print("[vmm_smoke] w15 beat @exit=");
                        print_u64(exits);
                        print(" rip=");
                        print_hex(rip_h);
                        print(" rsp=");
                        print_hex(rsp_h);
                        print(" cs=");
                        print_hex(cs_h);
                        print("\n");
                    }
                }
                // W15 (init-runs): classify the exit's guest RIP --
                // kernel-high gates the userspace count (see the
                // census decls); the init band is the ELF's own
                // PT_LOAD extent; post-userspace kernel streaks
                // bound the panic spin the tight-loop bound can't
                // see (it alternates RIPs).
                {
                    // A failed RIP read skips the census arms --
                    // the exit stays counted but nothing is
                    // classified; rip=0 is never synthesized into
                    // the user bucket.
                    if let Ok(rip15) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) {
                        if rip15 >= 0xFFFF_8000_0000_0000 {
                            w15_kernel_hi = true;
                            // W18 (syscall-census): the running
                            // task's stack-top pt_regs at this
                            // kernel-mode exit -- the only window
                            // into a live guest syscall. A failed
                            // RSP/CR3 read just skips the sample.
                            if let Ok(rsp18) =
                                vcpu_reg_read(vcpu_cptr, VCPU_REG_RSP)
                            {
                                if let Ok(cr318) =
                                    vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3)
                                {
                                    w18_frame_sample(
                                        &gmap, cr318, rsp18, exits, &mut w18,
                                    );
                                }
                            }
                            if w15_first_user_rip != u64::MAX {
                                w15_post_streak += 1;
                                if w15_post_streak >= 8192 {
                                    print("[vmm_smoke] w15 post-userspace bound: ");
                                    print_u64(w15_post_streak);
                                    print(" kernel exits, last user rip=");
                                    print_hex(w15_last_user_rip);
                                    print("\n");
                                    w15_pid1_census(&gmap, vcpu_cptr);
                                    w16_task_census(&gmap, vcpu_cptr);
                                    // W18: every task's parked
                                    // frame verbatim -- pid1's is
                                    // the frontier syscall.
                                    w18_frame_walk(&gmap, vcpu_cptr);
                                    w18_slots_live(&w18.slots, w18.slot_n);
                                    break;
                                }
                            }
                        } else if w15_kernel_hi {
                            w15_post_streak = 0;
                            w15_user_exits += 1;
                            if w15_first_user_rip == u64::MAX {
                                w15_first_user_rip = rip15;
                                w15_first_user_exit = exits;
                                print("[vmm_smoke] w15 userspace: rip=");
                                print_hex(rip15);
                                print(" @exit=");
                                print_u64(exits);
                                print("\n");
                            }
                            w15_last_user_rip = rip15;
                            if (0x40_0000..0x4B_8000).contains(&rip15) {
                                w15_init_exits += 1;
                            }
                        }
                    }
                }
                // W10: the guest declined x2APIC ("IRQ remapping
                // doesn't support X2APIC mode") and programs the
                // LAPIC through the 0xFEE0_0000 MMIO stub page —
                // poll the register window, debit the model, then
                // write the live TMCCT back so calibrate_APIC_clock
                // sees a moving countdown.
                let lapic_page = unsafe { &mut *core::ptr::addr_of_mut!(LAPIC_PAGE) };
                let mut lapic_dirty = false;
                if !cfg!(feature = "ext-smp-ipi")
                    && gmap.read(con::LAPIC_STUB_GPA, lapic_page) == 4096
                {
                    lapic.mmio_sync(&lapic_page);
                    // W16: the EOI register is write-only -- reads
                    // return 0 -- so a nonzero dword here is the
                    // guest's acknowledgment; count it and clear it,
                    // like the write-back TMCCT below.
                    let eo = &lapic_page[con::Lapic::MMIO_EOI..con::Lapic::MMIO_EOI + 4];
                    if eo != &[0, 0, 0, 0] {
                        w16_lapic_eoi += 1;
                        lapic_page[con::Lapic::MMIO_EOI..con::Lapic::MMIO_EOI + 4]
                            .copy_from_slice(&[0, 0, 0, 0]);
                        lapic_dirty = true;
                    }
                    lapic.tick();
                    let t = lapic.tmcct_value().to_le_bytes();
                    if lapic_page[con::Lapic::MMIO_TMCCT
                        ..con::Lapic::MMIO_TMCCT + 4]
                        != t
                    {
                        lapic_page[con::Lapic::MMIO_TMCCT
                            ..con::Lapic::MMIO_TMCCT + 4]
                            .copy_from_slice(&t);
                        lapic_dirty = true;
                    }
                    if lapic_dirty {
                        let _ = gmap.write(con::LAPIC_STUB_GPA, lapic_page);
                    }
                } else {
                    lapic.tick();
                }
                // W10 ICR census — first sends observed on the ICR
                // (either interface) print here; answers whether the
                // guest issues its self-IPI at all (local-IPI test).
                let (icr_seen, last_icr) = lapic.icr_state();
                if icr_seen != last_icr_seen && icr_prints < 8 {
                    icr_prints += 1;
                    last_icr_seen = icr_seen;
                    print("[vmm_smoke] w10 icr v=");
                    print_hex(last_icr);
                    print(" n=");
                    print_u64(u64::from(icr_seen));
                    print("\n");
                    // W13 decode census — every send's disposition
                    // (delivered latch / named park / remote drop /
                    // unresolved dest / misprogrammed) rides the
                    // same print budget so the log shows where each
                    // send went. `und` is the cluster-model logical
                    // bucket (destination UNRESOLVED on this flat
                    // model — corr-w13-self-ipi, F-W13SIPI-REV-3).
                    let t = lapic.icr_tally();
                    print("[vmm_smoke] w13 icr fx=");
                    print_u64(u64::from(t.fixed));
                    print(" lo=");
                    print_u64(u64::from(t.lowest));
                    print(" nmi=");
                    print_u64(u64::from(t.nmi));
                    print(" smi=");
                    print_u64(u64::from(t.smi));
                    print(" init=");
                    print_u64(u64::from(t.init));
                    print(" sipi=");
                    print_u64(u64::from(t.sipi));
                    print(" ext=");
                    print_u64(u64::from(t.extint));
                    print(" rem=");
                    print_u64(u64::from(t.remote));
                    print(" und=");
                    print_u64(u64::from(t.undecoded));
                    print(" ill=");
                    print_u64(u64::from(t.illegal));
                    print("\n");
                }
                // W12: the PIT + RTC debit the same quantum -- ch0
                // edges assert pin 2 and RTC fires pin 8 through the
                // IO-APIC like the HPET comparators, gated off while
                // the HPET owns the legacy routes.
                {
                    let pit_edges = pit.advance(pit::PIT_TICKS_PER_EXIT);
                    let rtc_fires = rtc.advance(rtc::RTC_MILLITICKS_PER_EXIT);
                    w12_pit_edges += u64::from(pit_edges);
                    w12_rtc_fires += u64::from(rtc_fires);
                    if !hpet.legacy_irq0_claimed() {
                        for _ in 0..pit_edges {
                            let _ = ioapic.assert_line(pit::PIT_IRQ0_PIN);
                            // W13: the same edge feeds the PIC's
                            // master IR0 -- on silicon both
                            // controllers see the line.
                            pic.raise_line(pic::PIC_IRQ_PIT);
                        }
                        for _ in 0..rtc_fires {
                            let _ = ioapic.assert_line(rtc::RTC_IRQ_PIN);
                            pic.raise_line(pic::PIC_IRQ_RTC);
                        }
                    }
                }
                // W11: the HPET counter's per-exit quantum; fires
                // assert IO-APIC pins (latched in `out` until the
                // guest can take the vector).
                {
                    let (fires, n) = hpet.advance(hpet::HPET_TICKS_PER_EXIT);
                    for f in fires.iter().take(n).flatten() {
                        let outcome = ioapic.assert_line(f.pin);
                        // W13 (corr): the same fire reaches the
                        // 8259A pair on the legacy wires -- a route
                        // onto pin 2 carries the IRQ0 line, pin 8
                        // the IRQ8 line; both drive the PIC's
                        // inputs on silicon, not only the IO-APIC.
                        match f.pin {
                            2 => pic.raise_line(pic::PIC_IRQ_PIT),
                            8 => pic.raise_line(pic::PIC_IRQ_RTC),
                            _ => {}
                        }
                        if w11_mmio_logs < 64 {
                            w11_mmio_logs += 1;
                            print("[vmm_smoke] w11 fire t=");
                            print_u64(f.timer as u64);
                            print(" pin=");
                            print_u64(f.pin as u64);
                            print(" out=");
                            print_u64(match outcome {
                                ioapic_guest::IoOutcome::Inject { .. } => 1,
                                ioapic_guest::IoOutcome::Coalesced { .. } => 2,
                                ioapic_guest::IoOutcome::MaskedDrop { .. } => 3,
                                ioapic_guest::IoOutcome::PendLatch { .. } => 4,
                                _ => 5,
                            });
                            print("\n");
                        }
                    }
                }
                // W13 (uart16550-rx): the wire leg -- one queued byte
                // shifts into RBR per serviced exit (the Pit2-class
                // ~10 ms quantum, not baud-accurate); a byte
                // completing while RBR is unread is an overrun
                // (LSR.OE, new byte lost). A rising INTR edge asserts
                // IO-APIC pin 4 -- the same merged door the
                // HPET/PIT/RTC legs ride; the RTE's mask/level/vector
                // policy stays inside the shared model. On silicon
                // the IRQ4 line also wires the master 8259's IR4
                // input in parallel, so the same edge twin-raises the
                // PIC like the PIT/RTC lines (corr-w13-uart16550-rx --
                // a PIC-mode guest with RTE[4] masked still receives
                // IRQ4 through the pair).
                uart_rx.advance();
                if uart_rx.take_irq_edge() {
                    let out = ioapic.assert_line(uart16550::UART_IRQ_PIN);
                    pic.raise_line(pic::PIC_IRQ_UART);
                    w13_irq_asserts += 1;
                    if w13_irq_asserts <= 16 {
                        print("[vmm_smoke] w13 irq4 out=");
                        print_u64(match out {
                            ioapic_guest::IoOutcome::Inject { .. } => 1,
                            ioapic_guest::IoOutcome::Coalesced { .. } => 2,
                            ioapic_guest::IoOutcome::MaskedDrop { .. } => 3,
                            ioapic_guest::IoOutcome::PendLatch { .. } => 4,
                            ioapic_guest::IoOutcome::DeliverNow { .. } => 5,
                            _ => 6,
                        });
                        print("\n");
                    }
                }
                // W21: the RTE[4] mask transition watch -- the
                // guest's request_irq(4) end (8250 setup_irq ->
                // irqchip RTE program) shows as masked->clear here;
                // a masked pin at run end names the polling-port
                // bound the THRE-less model forces.
                {
                    let r4m = ioapic_guest::IoApic::decode_rte(
                        uart16550::UART_IRQ_PIN,
                        ioapic.rte(uart16550::UART_IRQ_PIN),
                    )
                    .masked;
                    if r4m != w21_rte4_masked_prev {
                        w21_rte4_masked_prev = r4m;
                        if !r4m {
                            w21_rte4_unmasks += 1;
                        }
                        print("[vmm_smoke] w21 rte4 masked=");
                        print_u64(u64::from(r4m));
                        print(" @exit=");
                        print_u64(exits);
                        print("\n");
                    }
                }
                // W13: the scripted input leg arms once the guest's
                // receiver is armed. Re-aim (w21-console-open):
                // IER.RDAI latched alone is the readiness signal --
                // the gate's old RTE[4]-unmasked term presumed an
                // irq-bound port, but irq4 is undeliverable here
                // (PIC guest-disabled :149 and RTE[4] masked, so
                // autoconfig_irq's probe sees zero assertions ->
                // 8250_port.c:1264 port->irq = 0: w21's rte4u=0
                // census) and the driver drains via the backup
                // polling timer (serial8250_timeout ~4 Hz: urd[IIR]
                // 1->857 this run). Re-aim (corr-w21-console-open):
                // and only once the port is CLAIMED -- rdai_armed()
                // alone is also true inside the probe's IER=ALL_INTR
                // window and the startup RBR flushes, which silently
                // discard RBR; rx_claimed() requires RDAI held
                // RDAI_QUIESCE serviced exits, past either window.
                // Feeding therefore paces one wire byte per receiver
                // drain -- queue only when the wire queue is empty
                // AND RBR was read -- so the single-byte RBR can
                // never overrun the polled drain. The scripts run
                // in strict FIFO (w13 -> w14 -> w15 -> w20 -> w17)
                // so concurrent feeds can't interleave bytewise.
                if w13_script_off < W13_SCRIPT.len()
                    && uart_rx.rdai_armed()
                    && uart_rx.rx_claimed()
                    && w15_first_user_rip != u64::MAX
                    && uart_rx.wire_pending() == 0
                    && uart_rx.lsr() & uart16550::LSR_DR == 0
                {
                    let n = uart_rx.queue_input(&W13_SCRIPT[w13_script_off..w13_script_off + 1]);
                    if n > 0 && !w13_script_queued {
                        w13_script_queued = true;
                        print("[vmm_smoke] w13 script armed n=");
                        print_u64(n as u64);
                        print("\n");
                    }
                    w13_script_off += n;
                }
                // W14: the staged blk-probe feed -- same paced arm
                // gate. W24 (third-reset-bound): the blk-probe
                // stream now rides the TAIL of the input FIFO --
                // its `dd|od|dd`/`sync` lines can park the guest's
                // block path on this carrier (the observed bound:
                // a killable bio wait behind an unreaped chain),
                // which starves every byte queued behind it. The
                // reset doors cannot afford a guest-side blk
                // dependency, so the door + reboot scripts stage
                // first and the probes ride after them. `rxq`
                // counts bytes the wire actually took.
                if w14_script_off < W14_SCRIPT.len()
                    && w17r_script_off == W17_SCRIPT.len()
                    && uart_rx.rdai_armed()
                    && uart_rx.rx_claimed()
                    && uart_rx.wire_pending() == 0
                    && uart_rx.lsr() & uart16550::LSR_DR == 0
                {
                    let n = uart_rx.queue_staged(&W14_SCRIPT[w14_script_off..w14_script_off + 1]);
                    w14_script_off += n;
                    w14_cen.rxq += n as u64;
                }
                // W15 (net-bind): the net-probe feed -- same paced
                // arm gate. W24 (third-reset-bound): staged
                // directly behind the w13 bytes now -- the net
                // probe's commands are all bounded (udhcpc -n,
                // ping -c1 -W2), so it keeps its evidence slot
                // ahead of the reset doors while the unbounded
                // w14 blk pipeline moves to the tail; `scq`
                // counts the queued bytes.
                if w15_script_off < W15_SCRIPT.len()
                    && w13_script_off == W13_SCRIPT.len()
                    && uart_rx.rdai_armed()
                    && uart_rx.rx_claimed()
                    && uart_rx.wire_pending() == 0
                    && uart_rx.lsr() & uart16550::LSR_DR == 0
                {
                    let n = uart_rx.queue_staged(&W15_SCRIPT[w15_script_off..w15_script_off + 1]);
                    w15_script_off += n;
                    w15_cen.scq += n as u64;
                }
                // W20 (shell-interact): the shell-probe feed -- the
                // same paced arm gate, staged behind the w15 bytes
                // in FIFO order and ahead of the reboot driver's.
                // `scq` counts the queued bytes.
                if w20_script_off < W20_SCRIPT.len()
                    && w15_script_off == W15_SCRIPT.len()
                    && uart_rx.rdai_armed()
                    && uart_rx.rx_claimed()
                    && uart_rx.wire_pending() == 0
                    && uart_rx.lsr() & uart16550::LSR_DR == 0
                {
                    let n = uart_rx.queue_staged(&W20_SCRIPT[w20_script_off..w20_script_off + 1]);
                    w20_script_off += n;
                    w20_scq += n as u64;
                }
                // W24 (boot-gen3): the per-generation marker feed
                // -- the same paced arm gate, staged behind the
                // w20 bytes and ahead of the generation's door
                // phase so a gen-2 disk write lands before its
                // own reset and gen-3's readback stream precedes
                // its reboot driver. The slice is the current
                // generation's script; gen-0/1 are empty, so the
                // gate is vacuous there.
                let w24_script = W24_GEN_SCRIPTS
                    [(w17r_commit as usize).min(W24_GEN_SCRIPTS.len() - 1)];
                if w24_script_off < w24_script.len()
                    && w20_script_off == W20_SCRIPT.len()
                    && uart_rx.rdai_armed()
                    && uart_rx.rx_claimed()
                    && uart_rx.wire_pending() == 0
                    && uart_rx.lsr() & uart16550::LSR_DR == 0
                {
                    let n = uart_rx
                        .queue_staged(&w24_script[w24_script_off..w24_script_off + 1]);
                    w24_script_off += n;
                }
                // W25 (fileio-persist): the per-generation
                // file-persistence feed -- the same paced arm
                // gate, staged behind the w24 marker bytes and
                // ahead of the generation's door phase so gen-0's
                // mount/write lands before `cf9rst` and gen-1's
                // read-back precedes its own reset driver. The
                // slice is the current generation's script;
                // gen-2/3 are empty, so the gate is vacuous
                // there.
                let w25fp_script = W25FP_GEN_SCRIPTS
                    [(w17r_commit as usize).min(W25FP_GEN_SCRIPTS.len() - 1)];
                if w25fp_script_off < w25fp_script.len()
                    && w20_script_off == W20_SCRIPT.len()
                    && w24_script_off == w24_script.len()
                    && uart_rx.rdai_armed()
                    && uart_rx.rx_claimed()
                    && uart_rx.wire_pending() == 0
                    && uart_rx.lsr() & uart16550::LSR_DR == 0
                {
                    let n = uart_rx
                        .queue_staged(&w25fp_script[w25fp_script_off..w25fp_script_off + 1]);
                    w25fp_script_off += n;
                    w25fp_stq += n as u64;
                }
                // W25 (file-mmap): the per-generation
                // mmap-persistence feed -- the same paced arm
                // gate, staged behind the w25fp bytes and ahead
                // of the generation's door phase so gen-0's
                // mount + MAP_SHARED write-through lands before
                // `cf9rst` and gen-1's read-back precedes its own
                // reset driver. The slice is the current
                // generation's script; gen-2/3 are empty, so the
                // gate is vacuous there.
                let w25fm_script = W25FM_GEN_SCRIPTS
                    [(w17r_commit as usize).min(W25FM_GEN_SCRIPTS.len() - 1)];
                if w25fm_script_off < w25fm_script.len()
                    && w20_script_off == W20_SCRIPT.len()
                    && w24_script_off == w24_script.len()
                    && w25fp_script_off == w25fp_script.len()
                    && uart_rx.rdai_armed()
                    && uart_rx.rx_claimed()
                    && uart_rx.wire_pending() == 0
                    && uart_rx.lsr() & uart16550::LSR_DR == 0
                {
                    let n = uart_rx
                        .queue_staged(&w25fm_script[w25fm_script_off..w25fm_script_off + 1]);
                    w25fm_script_off += n;
                    w25fm_stq += n as u64;
                }
                // W21 (cf9-reset): the native-door probe feed --
                // the same paced arm gate, staged behind the w20
                // bytes in FIFO order and ahead of the reboot
                // driver's so the door write lands before
                // `reboot -f` in each boot. The slice is the
                // current generation's script. W25
                // (fileio-persist + file-mmap): the same guard
                // now also waits on both lane feeds so the
                // generation's mount/write or read-back precedes
                // the door write.
                let w21_script =
                    W21_DOOR_SCRIPTS[w21_phase.min(W21_DOOR_SCRIPTS.len() - 1)];
                if w21_script_off < w21_script.len()
                    && w20_script_off == W20_SCRIPT.len()
                    && w24_script_off == w24_script.len()
                    && w25fp_script_off == w25fp_script.len()
                    && w25fm_script_off == w25fm_script.len()
                    && uart_rx.rdai_armed()
                    && uart_rx.rx_claimed()
                    && uart_rx.wire_pending() == 0
                    && uart_rx.lsr() & uart16550::LSR_DR == 0
                {
                    let n = uart_rx
                        .queue_staged(&w21_script[w21_script_off..w21_script_off + 1]);
                    w21_script_off += n;
                }
                // W24 (third-reset-bound): feed-completion markers
                // -- a parked run names which scripts reached the
                // wire before the bound fired.
                // W24 (boot-gen3): the marker feed's completion
                // marker -- the same per-generation latch, so a
                // parked run names whether the marker/readback
                // bytes reached the wire before the bound.
                if w24_script_off == w24_script.len() && !w24_m_fed {
                    w24_m_fed = true;
                    print("[vmm_smoke] w24 m fed gen=");
                    print_u64(w17r_commit as u64);
                    print(" @exits=");
                    print_u64(exits);
                    print("\n");
                }
                // W25 (fileio-persist): the file feed's completion
                // marker -- the same per-generation latch, so a
                // parked run names whether the mount/write or
                // read-back bytes reached the wire.
                if w25fp_script_off == w25fp_script.len() && !w25fp_fed {
                    w25fp_fed = true;
                    print("[vmm_smoke] w25fp fed gen=");
                    print_u64(w17r_commit as u64);
                    print(" @exits=");
                    print_u64(exits);
                    print("\n");
                }
                // W25 (file-mmap): the mmap feed's completion
                // marker -- the same per-generation latch, so a
                // parked run names whether the mount/mmap-write
                // or read-back bytes reached the wire.
                if w25fm_script_off == w25fm_script.len() && !w25fm_fed {
                    w25fm_fed = true;
                    print("[vmm_smoke] w25fm fed gen=");
                    print_u64(w17r_commit as u64);
                    print(" @exits=");
                    print_u64(exits);
                    print("\n");
                }
                if w21_script_off == w21_script.len() && !w24_door_fed {
                    w24_door_fed = true;
                    print("[vmm_smoke] w24 door fed gen=");
                    // F-W24TR-REV-3: print the boot generation,
                    // not the clamped door-script index -- the
                    // vacuous phase-2 feed read `gen=2` vs the
                    // `w24 s17 fed` sibling marker.
                    print_u64(w17r_commit as u64);
                    print(" @exits=");
                    print_u64(exits);
                    print("\n");
                }
                if w17r_script_off == W17_SCRIPT.len() && !w24_s17_fed {
                    w24_s17_fed = true;
                    print("[vmm_smoke] w24 s17 fed gen=");
                    print_u64(w17r_commit as u64);
                    print(" @exits=");
                    print_u64(exits);
                    print("\n");
                }
                // W17 (clean-reboot): the reboot-driver feed, last
                // in FIFO order -- gated on the w20 script being
                // fully staged so the reset request can never
                // interleave into the shell probe's bytes. W21
                // (cf9-reset): the same guard now also waits on the
                // door-probe script so the generation's door write
                // precedes the guest's own reboot path.
                if w17r_script_off < W17_SCRIPT.len()
                    && w20_script_off == W20_SCRIPT.len()
                    && w21_script_off == w21_script.len()
                    && uart_rx.rdai_armed()
                    && uart_rx.rx_claimed()
                    && uart_rx.wire_pending() == 0
                    && uart_rx.lsr() & uart16550::LSR_DR == 0
                {
                    let n = uart_rx.queue_staged(&W17_SCRIPT[w17r_script_off..w17r_script_off + 1]);
                    w17r_script_off += n;
                }
                // W11 (virtio-blk): requestq poll — the doorbell's
                // role is advisory (a kick can hide inside a noisy
                // exit storm or a skipped-IRET lane), so every
                // serviced exit drains pending avail buffers one
                // chain per step. Gated on the queue being enabled
                // (engine live) and the device not latched
                // NEEDS_RESET — a protocol violation parks polling
                // until the driver performs the status-0 reset.
                if w11_present
                    && w11_blk.transport().queue_engine(blk::Q_REQ).is_some()
                    && !w11_blk.transport().needs_reset()
                {
                    w11_service(
                        &mut w11_blk,
                        &mut w11_disk,
                        &mut w11_scratch,
                        w11_win_len,
                        &mut lapic,
                        &mut w14_blk,
                        &mut w11_svc_log,
                        &mut w14_cen,
                    );
                }
                // W12 (virtio-net): transmitq poll — same advisory-
                // doorbell ruling as blk: a missed kick can never
                // stall transmits. The rxq poll below it fires only
                // while the wire holds a staged answer — the model
                // holds posted buffers while `rx_len()==0`.
                if w12_present
                    && w12_net.transport().queue_engine(net::Q_TX).is_some()
                    && !w12_net.transport().needs_reset()
                {
                    w12_service(
                        &mut w12_net,
                        w12_wire,
                        &mut w12_scratch,
                        w11_win_len,
                        &mut lapic,
                        &mut w14_net,
                        &mut w12_svc_log,
                        &mut *w15_cen,
                    );
                }
                // W15 (net-bind): the rxq's symmetric poll — same
                // missed-kick ruling as tx; gated on the wire
                // holding a staged answer so an empty queue costs
                // nothing (answers stage only on solicitation).
                if w12_present
                    && w12_wire.rx_len() > 0
                    && w12_net.transport().queue_engine(net::Q_RX).is_some()
                    && !w12_net.transport().needs_reset()
                {
                    w15_cen.rxp += 1;
                    w12_service_rx(
                        &mut w12_net,
                        w12_wire,
                        &mut w12_scratch,
                        w11_win_len,
                        &mut lapic,
                        &mut w14_net,
                        &mut w12_svc_log,
                        &mut *w15_cen,
                    );
                }
                // W13 (virtio-rng): requestq poll -- same advisory-
                // doorbell ruling as blk/net: a missed kick can never
                // stall a fill. Gated on the queue being enabled and
                // the device not latched NEEDS_RESET.
                if w13_present
                    && w13_rng.transport().queue_engine(rng::Q_REQ).is_some()
                    && !w13_rng.transport().needs_reset()
                {
                    w13_service(
                        &mut w13_rng,
                        &mut w13_entropy,
                        &mut w13_scratch,
                        w11_win_len,
                        &mut lapic,
                        &mut w14_rng,
                        &mut w13_svc_log,
                        &mut w19_rng_req,
                    );
                }
                // W22 (virtio-console): transmitq poll -- the same
                // advisory-doorbell ruling as the siblings; the rxq
                // poll below it fires only while staged input
                // remains so an empty FIFO costs nothing.
                #[cfg(feature = "w22-virtio-console")]
                {
                    if w22_present
                        && w22_con.transport().queue_engine(console::Q_TX).is_some()
                        && !w22_con.transport().needs_reset()
                    {
                        w22_service_tx(
                            w22_con,
                            &mut w22_sink,
                            &mut w22_scratch,
                            w11_win_len,
                            &mut lapic,
                            &mut w14_con,
                            &mut w22_svc_log,
                            &mut w22_led,
                        );
                    }
                    if w22_present
                        && w22_con.rx_pending_len() > 0
                        && w22_con.transport().queue_engine(console::Q_RX).is_some()
                        && !w22_con.transport().needs_reset()
                    {
                        w22_service_rx(
                            w22_con,
                            &mut w22_scratch,
                            w11_win_len,
                            &mut lapic,
                            &mut w14_con,
                            &mut w22_svc_log,
                            &mut w22_led,
                        );
                    }
                    // W25 (guest-shell): the scripted login feed --
                    // every push keys on text the transmitq service
                    // just landed (the mark gate makes a static
                    // tail free), so the step runs once after the
                    // tx/rx polls.
                    if w22_present {
                        w25_sh_step(&mut w25_sh_feed, w22_con, &w22_sink);
                    }
                }
                // W14 (virtio MSI-X): per-exit census poll -- the
                // pinned BAR3 pages are guest RAM, so table/PBA
                // writes land without an exit; the poll-diff is the
                // honest write evidence (vector fields are sampled
                // every exit -- the common-cfg io writes leave no
                // observable gap).
                if w11_present {
                    w14_poll(w11_blk.transport(), w11_win_len, &mut w14_blk);
                    w15_blk_bind_poll(w11_blk.transport(), &mut w15_blk_bind);
                }
                if w12_present {
                    w14_poll(w12_net.transport(), w11_win_len, &mut w14_net);
                }
                if w13_present {
                    w14_poll(w13_rng.transport(), w11_win_len, &mut w14_rng);
                }
                #[cfg(feature = "w22-virtio-console")]
                if w22_present {
                    w14_poll(w22_con.transport(), w11_win_len, &mut w14_con);
                }
                // W9 (native-halt-console): edge watch on the rb-alloc
                // count global — sample on every exit (the timer arm
                // starves during exception storms). The setter's
                // `movl $0x40` should land right after the Command-line
                // record; a later return to 0 names an overwrite;
                // never-0x40 means the store never executed.
                // W9 trap flip-back: the faulted write retired under
                // RWX; re-arm the read-only watch for the next writer.
                if trap_armed && trap_through {
                    if gmem_unmap(gmem_cptr, W9_TRAP_GPA).is_err()
                        || gmem_map(
                            gmem_cptr,
                            trap_frame,
                            W9_TRAP_GPA,
                            GMAP_PERM_READ | GMAP_PERM_EXEC,
                        )
                        .is_err()
                    {
                        print("[vmm_smoke] w9 trap re-arm failed\n");
                        trap_armed = false;
                    }
                    trap_through = false;
                }
                if exits >= 4 {
                    let wcr3 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3).unwrap_or(0);
                    // g0 = nr_pages (expect 0x40), g1 = the 0x2430
                    // word (0x825ab6fc), g2 = the rep-stos start
                    // (0x825ab708). Any expected value appearing then
                    // vanishing names an overwrite; none ever
                    // appearing means the setter never ran.
                    const WATCH_VAS: [u64; 3] = [
                        0xffff_ffff_825a_b7bc,
                        0xffff_ffff_825a_b6fc,
                        0xffff_ffff_825a_b708,
                    ];
                    for (wi, wva) in WATCH_VAS.iter().enumerate() {
                        if let Some(pa) = w9_walk(&gmap, wcr3, *wva) {
                            let v = gmap.read_u64(pa).unwrap_or(u64::MAX);
                            if (v, pa) != watch_g0[wi] {
                                print("[vmm_smoke] w9 watch g[");
                                print_u64(wi as u64);
                                print("] pa=");
                                print_hex(pa);
                                print(" v=");
                                print_hex(v);
                                print(" @exit=");
                                print_u64(exits);
                                print("\n");
                                watch_g0[wi] = (v, pa);
                            }
                        }
                    }
                    // W10+W11 fused: the tick/interrupt source chain,
                    // in delivery order -- (1) ICR self-NMI first
                    // (not IF-maskable); (2) LAPIC LVT-timer due /
                    // latched IPI under IF=1; (3) the guest-armed
                    // i8254 ch0, asserted on IO-APIC pin 2 -- the
                    // RTE[2] verdict gates whether a vector commits
                    // (Inject/DeliverNow drain the programmed
                    // vector; MaskedDrop/PendLatch/filtered consume
                    // the edge on the wire and commit nothing),
                    // with the 8259 IR0 twin-raise feeding the PIC
                    // path regardless; (4) the pre-w10 cadence
                    // asserts the same pin-2 wire ONLY while the
                    // guest has not armed ch0 -- it keeps the w9
                    // tick shape for the pre-MADT-program window
                    // and stands down the moment a real source
                    // exists. HPET's legacy-replacement claim
                    // stands down both PIT and cadence legs (w11).
                    let rf =
                        vcpu_reg_read(vcpu_cptr, VCPU_REG_RFLAGS).unwrap_or(0);
                    // corr-w10-guest-tick (F-W10GT-REV-4): pending
                    // bits are consumed only when the inject commits —
                    // peek to pick the vector, take behind the ok, so
                    // an IF-clear window or a refused inject leaves
                    // every latch for the next exit instead of
                    // dropping the latched edge/IPI/NMI. (W13's impl
                    // names `pending_nmi`/`pending_ipi` read the same
                    // latches as corr's `peek_*` — both spellings stay
                    // live because each lane's pin suite anchors one.)
                    // W24 (cpuhp-online): while the AP is populated
                    // but pre-ONLINE (`smp.ap_broadcast_noisy`) the
                    // door's >=32 broadcast stages every commit on
                    // the AP too -- the recurring BSP-bound sources
                    // (due/cadence/ioapic/pic) would storm it before
                    // its lapic_events handler exists, so those
                    // picks park for the window. The `ipi` latch is
                    // NOT gated: it carries the AP's own remote
                    // sends (`smp_call_function_single`, the
                    // tsc-sync kick) which the BSP must deliver.
                    // NMI (vec 2, <32) still flows.
                    let ap_noisy = {
                        #[cfg(feature = "ext-smp-ipi")]
                        {
                            smp.ap_broadcast_noisy()
                        }
                        #[cfg(not(feature = "ext-smp-ipi"))]
                        {
                            false
                        }
                    };
                    let want_vector = if lapic.pending_nmi() {
                        lapic.peek_nmi()
                    } else if rf & 0x200 != 0 && !ap_noisy {
                        // W17: the IPI/MSI latch wins ties over the
                        // recurring timer `due` -- a latched message
                        // edge cannot be re-generated, while `due`
                        // re-arms on the very next deadline fire and
                        // only waits one window. The previous
                        // due-first pick starved a held MSI edge
                        // permanently: every IF=1 window in the idle
                        // park coincides with a fresh deadline latch,
                        // so the completion vector never committed
                        // (F-W17UB-2).
                        let ipi = lapic.pending_ipi();
                        debug_assert_eq!(ipi, lapic.peek_ipi());
                        if ipi.is_some() {
                            ipi
                        } else {
                            lapic.peek_due()
                        }
                    } else if rf & 0x200 != 0 {
                        // W24: gated window -- the `ipi` latch
                        // alone still commits (remote sends are
                        // the AP's progress signal); dues stay
                        // parked on their latch.
                        lapic.pending_ipi()
                    } else {
                        // W17: an armed IPI latch held behind IF=0
                        // names the gate a completion vector waits on
                        // (bounded -- an idle park would print it every
                        // pass).
                        if let Some(v) = lapic.pending_ipi() {
                            if w17_ipi_gate < 4 {
                                w17_ipi_gate += 1;
                                print("[vmm_smoke] w17 door ipi=0x");
                                print_hex(u64::from(v));
                                print(" held if=0\n");
                            }
                        }
                        None
                    };
                    if let Some(vector) = want_vector {
                        // corr-w16-intx-isr (F-W16XI-REV-1):
                        // every commit is door-occupancy aware --
                        // the refusing door turns an occupied
                        // staged_inject / pending_vector slot into
                        // InjectOccupied; the peeked latches keep
                        // their resolves for the next exit and the
                        // collision counts in `w16_deferred`.
                        let ok =
                            vm_inject_interrupt(vm_cptr, vector).is_ok();
                        if ok {
                            w15_inj_in_flight = true;
                            // Consume the latch that offered this
                            // vector — the same priority order the
                            // peeks used above. W14: `take_ipi_kind`
                            // reports the latch's producer so
                            // MSI-sourced vectors count separately
                            // from ICR self-IPIs.
                            if lapic.peek_nmi().is_some() {
                                // corr-w14-virtio-msix
                                // (F-W14MSIX-REV-4): the NMI leg
                                // carries producer attribution
                                // too -- an MSI-sourced NMI
                                // delivery counts into
                                // `msi_delivered` beside the
                                // `ipi` leg.
                                if lapic.nmi_from_msi() {
                                    w14_msi_inj += 1;
                                }
                                let _ = lapic.take_nmi();
                                w23_src[3] += 1;
                                w23_inj_trace(
                                    &mut w23_inj_log, "nmi", vector, exits,
                                );
                            } else if let Some((_, src)) = lapic.take_ipi_kind() {
                                // W17: consume order mirrors the
                                // pick order (ipi before due) so an
                                // ipi commit never drains the timer
                                // latch under it (F-W17UB-2).
                                if src == con::IpiSrc::Msi {
                                    w14_msi_inj += 1;
                                }
                                w23_src[4] += 1;
                                w23_inj_trace(
                                    &mut w23_inj_log, "ipi", vector, exits,
                                );
                            } else if lapic.due() {
                                let _ = lapic.take_due();
                                // W16: a real tick delivered --
                                // the synthetic cadence stands
                                // down (the credit, not a stamp,
                                // is what unstarves the park).
                                w16_tick_credit = 0;
                                w23_src[5] += 1;
                                w23_inj_trace(
                                    &mut w23_inj_log, "due", vector, exits,
                                );
                            }
                        } else {
                            // Refused door -- nothing was taken;
                            // the same latches re-offer the
                            // vector on the next pass.
                            w16_deferred += 1;
                        }
                        // W21 (cf9-reset): non-timer deliveries print
                        // unconditionally -- device vectors are rare
                        // enough that they need no budget, and a
                        // stalled generation's lost completion is the
                        // evidence this log exists to catch.
                        if (w10_inject_log < 16 && vector == 0xec)
                            || vector != 0xec
                            || !ok
                        {
                            w10_inject_log += 1;
                            print("[vmm_smoke] w10 inject vec=");
                            print_hex(u64::from(vector));
                            print(" exits=");
                            print_u64(exits);
                            print(" ok=");
                            print_u64(ok as u64);
                            print("\n");
                        }
                    }
                    // W11: drain latched device injects while the
                    // guest can take an external interrupt -- the same
                    // IF gate the feeder uses.
                    // W16 (intx-isr): the door is a single Option slot
                    // -- one `staged_inject` per entry -- so the
                    // drain takes at most one latched (pin,vec) per
                    // pass and leaves the rest latched; the PIC leg
                    // rides its own pass (the ioapic loop's nested
                    // shape had it starve while ioapic held pending
                    // work, and silently overwrite when both held
                    // one). While the door is still in flight the
                    // drain only peeks, so a latched take cannot be
                    // eaten by a refused entry.
                    // corr-w16-nohz-broadcast (F-W16NB-REV-1): the door
                    // now refuses visibly while an inject slot is
                    // occupied -- pop-then-commit would drop the popped
                    // vector on a refusal. Peek to pick, `take_pending`
                    // only behind a committed inject -- the same
                    // consume-after-commit rule the LAPIC pick rides.
                    if rf & 0x200 != 0 && !ap_noisy {
                        if !w15_inj_in_flight {
                            while let Some((pin, vec)) = ioapic.peek_pending() {
                                w11_injects += 1;
                                w16_injects += 1;
                                if pin == uart16550::UART_IRQ_PIN {
                                    w13_injects += 1;
                                }
                                if pin == pit::PIT_IRQ0_PIN {
                                    w16_tick_credit = 0;
                                }
                                if w11_injects <= 32 {
                                    print("[vmm_smoke] w11 inj pin=");
                                    print_u64(pin as u64);
                                    print(" vec=");
                                    print_hex(u64::from(vec));
                                    print("\n");
                                }
                                if vm_inject_interrupt(vm_cptr, vec).is_err() {
                                    // Refused door -- the peeked
                                    // latch stays armed and the
                                    // collision counts.
                                    w16_deferred += 1;
                                    break;
                                }
                                // corr-w16-intx-isr
                                // (F-W16XI-REV-2): the pre-union
                                // loop header popped the latch
                                // before the commit --
                                // `while let Some((pin, vec)) = ioapic.take_pending()`
                                // -- so a refused door ate the
                                // taken vector; the loop above
                                // rides `peek_pending()` to
                                // pick, commits, and only now
                                // takes.
                                let _ = ioapic.take_pending();
                                w15_inj_in_flight = true;
                                w23_src[1] += 1;
                                w23_inj_trace(
                                    &mut w23_inj_log, "io", vec, exits,
                                );
                                break;
                            }
                            // W13: the PIC pair's resolved INT output
                            // drains through the same door — each
                            // latched (line, ICW2+irq) rides
                            // `vm_inject_interrupt` in FIFO order; the
                            // leg rides its own pass so ioapic work
                            // cannot starve it.
                            if !w15_inj_in_flight && !ap_noisy {
                                while let Some((irq, vec)) = pic.peek_pending() {
                                    w13_pic_injects += 1;
                                    w16_injects += 1;
                                    if irq == pic::PIC_IRQ_PIT {
                                        w16_tick_credit = 0;
                                    }
                                    if w13_pic_injects <= 32 {
                                        print("[vmm_smoke] w13 inj irq=");
                                        print_u64(u64::from(irq));
                                        print(" vec=");
                                        print_hex(u64::from(vec));
                                        print("\n");
                                    }
                                    if vm_inject_interrupt(vm_cptr, vec).is_err() {
                                        w16_deferred += 1;
                                        break;
                                    }
                                    // Same heal for the PIC leg
                                    // (F-W16XI-REV-2) -- the
                                    // pre-union header was
                                    // `while let Some((irq, vec)) = pic.take_pending()`.
                                    let _ = pic.take_pending();
                                    w15_inj_in_flight = true;
                                    w23_src[2] += 1;
                                    w23_inj_trace(
                                        &mut w23_inj_log, "pic", vec, exits,
                                    );
                                    break;
                                }
                            }
                        } else if ioapic.peek_pending().is_some()
                            || pic.peek_pending().is_some()
                        {
                            // A latched resolve met a full door --
                            // counted, not eaten: the pending entry
                            // stays latched for the next pass.
                            w16_deferred += 1;
                        }
                    }
                    // IRQ0 tick: the guest-armed PIT ch0 is the real
                    // source once it fires (w10); the w9 cadence
                    // survives only while ch0 stays unarmed. Both legs
                    // assert the modeled pin and let the RTE[2]
                    // verdict gate the commit (a masked line drops
                    // on the wire), and stand down once the HPET
                    // claims the legacy line.
                    // W12: the real-PIT model's own ch0 edges own IRQ0
                    // once the guest arms a periodic mode -- the cadence
                    // stands down like under the HPET claim (never a
                    // double tick). (Under the fused port dispatch the
                    // guest's ch0 program lands on `pit`; `pit2`'s ch0
                    // is the model leg kept for the pin suite.)
                    // corr-w10-guest-tick (F-W10GT-REV-4): `irq0_due()`
                    // is checked before the IF gate; `take_irq0()`
                    // runs on every reached fire -- a masked RTE
                    // consumes the edge on the wire, so only an
                    // IF-clear window leaves the latched edge for
                    // the next exit.
                    let pit0_fired = pit2.irq0_due();
                    if (pit0_fired
                        || (pit2.state().0 == 0 && w16_tick_credit >= W9_IRQ_PERIOD))
                        && !hpet.legacy_irq0_claimed()
                        && !pit.irq0_claimed()
                        && rf & 0x200 != 0
                    {
                        // W16: bounded fire log -- each cadence
                        // fire names its credit at the time, the
                        // honest trace the drain's deferral
                        // ledger cannot show.
                        if w16_fire_log < 16 {
                            w16_fire_log += 1;
                            print("[vmm_smoke] w16intx fire pin=2 credit=");
                            print_u64(w16_tick_credit);
                            print(" @exits=");
                            print_u64(exits);
                            print("\n");
                        }
                        let fire_outcome = ioapic.assert_line(2);
                        w23_fire_trace(
                            &mut w23_fire_log,
                            fire_outcome,
                            ioapic.rte(2),
                            exits,
                        );
                        match fire_outcome {
                            ioapic_guest::IoOutcome::Inject { .. }
                            | ioapic_guest::IoOutcome::DeliverNow { .. } => {
                                w23_out[0] += 1;
                                // RTE[2] gave a real vector -- the
                                // drain above delivers it.
                            }
                            // W23 (irq-storm): a masked edge drops
                            // on the wire -- silicon never delivers
                            // a vector for an RTE the guest left
                            // masked. The old masked-RTE arm
                            // fabricated `vec30` commits through the
                            // inject door and each one printed a
                            // `No irq handler for 0.48` guest line --
                            // the storm this lane names. A
                            // level+masked edge stays pended in the
                            // ioapic IRR instead and lands on the
                            // unmask (the model's own
                            // write->DeliverNow path).
                            ioapic_guest::IoOutcome::MaskedDrop { .. } => {
                                w23_out[1] += 1
                            }
                            ioapic_guest::IoOutcome::PendLatch { .. } => {
                                w23_out[2] += 1
                            }
                            _ => w23_out[3] += 1,
                        }
                        // The ch0 pulse went on the wire whatever
                        // the RTE did -- consume it, retire the
                        // period's credit, and feed the 8259 IR0
                        // twin (the twin-raise convention every
                        // device edge follows in this leg): a guest
                        // probing the 8259 path still gets its IRQ0
                        // through the pair.
                        pit2.take_irq0();
                        w16_tick_credit = 0;
                        pic.raise_line(pic::PIC_IRQ_PIT);
                    }
                }
                // W24 (third-reset-bound): a guest-instruction exit
                // between two identical exceptions proves forward
                // progress -- the staged inject landed and the guest
                // executed an instruction boundary. Reset the
                // stale-delivery streak: the next identical exception
                // is a fresh fault, not another delivery fault.
                // Every instruction-boundary exit kind the ABI
                // carries clears the streak -- pio, msr, cpuid,
                // ept/npf/nested-pf (MMIO progress surfaces as an
                // EPT/NPF exit; the ABI names no MMIO kind),
                // invalid-instruction, debug, or an unclassified
                // exit. EXCEPTION refaults (the streak's own coin),
                // SHUTDOWN teardowns, HALT/PAUSE parks,
                // EXTERNAL_INTERRUPT deliveries, and the leg's own
                // KICK/TIMER wakeups are not guest progress, so
                // they leave the streak alone.
                if matches!(
                    exit,
                    VCPU_RUN_EXIT_IO | VCPU_RUN_EXIT_MSR | VCPU_RUN_EXIT_UNKNOWN
                        | VCPU_RUN_EXIT_CPUID
                        | VCPU_RUN_EXIT_EPT_VIOLATION
                        | VCPU_RUN_EXIT_NPF
                        | VCPU_RUN_EXIT_NESTED_PAGING_FAILURE
                        | VCPU_RUN_EXIT_INVALID_INSTRUCTION
                        | VCPU_RUN_EXIT_DEBUG
                ) {
                    w24_dlv_streak = 0;
                    w24_dlv_rip = u64::MAX;
                    w24_dlv_vec = 0xff;
                }
                match exit {
                    VCPU_RUN_EXIT_IO => {
                        let port = con::io_port(p0);
                        // W21: ISA serial windows this leg does not
                        // serve (COM2/3/4) -- counted before the
                        // dispatch so both reads and writes land;
                        // a hit means the guest's 8250 reached for
                        // a port the model never registered.
                        match port {
                            0x2f8..=0x2ff => w21_comx[0] += 1,
                            0x3e8..=0x3ef => w21_comx[1] += 1,
                            0x2e8..=0x2ef => w21_comx[2] += 1,
                            _ => {}
                        }
                        if matches!(port, 0x2f8..=0x2ff | 0x3e8..=0x3ef | 0x2e8..=0x2ef)
                            && w21_comx_log < 24
                        {
                            w21_comx_log += 1;
                            print("[vmm_smoke] w21 comx p=");
                            print_hex(u64::from(port));
                            print(if con::io_is_write(p0) {
                                " wr v="
                            } else {
                                " rd"
                            });
                            if con::io_is_write(p0) {
                                print_hex(p1 & 0xff);
                            }
                            print(" @exit=");
                            print_u64(exits);
                            print("\n");
                        }
                        // W21 (cf9-reset): the reset-door touch
                        // census -- every trapped touch of the door
                        // ports lands here before the dispatch arms,
                        // so a byte the arm shape drops (the 0xCF9
                        // prep byte, a non-pulse 0x64 command, a
                        // 0x92 fast-reset write) still names which
                        // door the guest's reboot chain walks. The
                        // bounded print gives the first touches a
                        // verbatim transcript.
                        match (port, con::io_is_write(p0)) {
                            (0x60, _) => w21d_d60 += 1,
                            (0x64, false) => w21d_krd += 1,
                            (0x64, true) => w21d_kwr += 1,
                            (0x92, _) => w21d_f92 += 1,
                            (W17R_CF9_PORT, false) => w21d_crd += 1,
                            (W17R_CF9_PORT, true) => w21d_cwr += 1,
                            _ => {}
                        }
                        if matches!(port, 0x60 | 0x64 | 0x92 | W17R_CF9_PORT)
                            && w21d_log < 24
                        {
                            w21d_log += 1;
                            print("[vmm_smoke] w21rst door p=");
                            print_hex(u64::from(port));
                            print(if con::io_is_write(p0) {
                                " wr v="
                            } else {
                                " rd"
                            });
                            if con::io_is_write(p0) {
                                print_hex(p1 & 0xff);
                            }
                            print(" @exit=");
                            print_u64(exits);
                            print("\n");
                        }
                        if con::io_is_write(p0) {
                            if (con::SERIAL_PORT..=con::SERIAL_PORT + 7)
                                .contains(&port)
                            {
                                // W13: the full 16550 register file
                                // decodes here -- THR (DLAB-clear +0)
                                // still feeds the line-buffered host
                                // sink; IER/FCR/LCR/MCR/SCR latch in
                                // the model (the leg's old
                                // `uart_scratch` byte lives in its
                                // SCR); DLL/DLM steer under DLAB.
                                let off = (port - con::SERIAL_PORT) as u8;
                                // W20: the register-write trace that
                                // names the input-side bound class
                                // (bounded): LCR writes show the
                                // DLAB door the guest latched, IER
                                // writes show whether RDAI (bit0)
                                // ever armed, FCR/MCR/SCR writes
                                // show the 8250 probe touching the
                                // port at all. Zero hits means the
                                // serial leg never ran; RDAI never
                                // latched means no read-side open.
                                // W21: the per-offset census is
                                // unbounded (the print cap is what
                                // masked w20's tail); the trace
                                // prints rise to 160 so the open's
                                // startup burst past the probe's
                                // ~48 writes still lands verbatim.
                                w20_uwd[off as usize & 7] += 1;
                                if off != 0 && w20_ier_log < 160 {
                                    w20_ier_log += 1;
                                    print("[vmm_smoke] w20 uwr off=");
                                    print_u64(off as u64);
                                    print(" v=");
                                    print_hex(p1 & 0xff);
                                    print(" @exit=");
                                    print_u64(exits);
                                    print("\n");
                                }
                                if let Some(byte) =
                                    uart_rx.reg_write(off, p1 as u8)
                                {
                                    guest_bytes += 1;
                                    // W14: a THR byte emitted after
                                    // wire input both arrived and was
                                    // drained is post-drain TX --
                                    // echo-class (ECHO + any reader
                                    // reply) but not echo-verified:
                                    // the gate never closes once
                                    // open, so post-input printk
                                    // bytes count too.
                                    if uart_rx.rx_delivered() > 0
                                        && uart_rx.rbr_reads() > 0
                                    {
                                        w14_tx_echo += 1;
                                    }
                                    if let Some(n) = uart.feed(byte) {
                                        // W14: the round-trip scans
                                        // -- a line carrying either
                                        // staged script's token, or
                                        // the staged init's marker,
                                        // is the verbatim echo
                                        // evidence.
                                        if uart.line(n)
                                            .contains("w13-rx")
                                            || uart.line(n)
                                                .contains("w14-probe")
                                            || uart.line(n)
                                                .contains("w14dd")
                                            || uart.line(n)
                                                .contains("w14-done")
                                        {
                                            w14_rx_lines += 1;
                                        }
                                        if uart.line(n).contains(
                                            "veridian-ldd guest: /init reached",
                                        ) {
                                            w14_init_seen += 1;
                                        }
                                        // W20 (shell-interact): the
                                        // shell round-trip -- a line
                                        // carrying either probe
                                        // token is the staged bytes'
                                        // guest-side execution
                                        // evidence; a line carrying
                                        // the shell's `/ #` prompt
                                        // fragment is the interactive
                                        // spawn's emission (the
                                        // prompt never ends in a
                                        // newline -- it opens the
                                        // line it prefixes).
                                        if uart.line(n)
                                            .contains("w20-alive")
                                            || uart.line(n)
                                                .contains("w20-done")
                                        {
                                            w20_rx_lines += 1;
                                        }
                                        if uart.line(n).contains("/ #")
                                        {
                                            w20_prompt += 1;
                                        }
                                        // W15 (blk-mount): the
                                        // guest's own virtio-blk
                                        // evidence -- a probe line,
                                        // a device name, a claim,
                                        // a vda block line.
                                        if w15_blk_line_hit(uart.line(n))
                                        {
                                            w15_blk_bind.vlines += 1;
                                        }
                                        // W16: the guest's own
                                        // unregistered-vector tell --
                                        // `do_IRQ` prints this when a
                                        // delivered vector has no
                                        // handler; it names an
                                        // inject the chain carried
                                        // that the guest could not
                                        // route.
                                        if uart.line(n).contains(
                                            "No irq handler",
                                        ) {
                                            w16_noirq += 1;
                                        }
                                        // W25 (process-lifecycle):
                                        // the lifecycle chain's
                                        // marker lines -- each is a
                                        // fork/exec/wait step the
                                        // door carried verbatim;
                                        // `cx` singles out the
                                        // child's exit marker so the
                                        // census can say the wire
                                        // itself ordered exit before
                                        // wait-return.
                                        if uart.line(n).contains("w25pl ") {
                                            w25p_pl += 1;
                                        }
                                        if uart.line(n).contains("w25pc ") {
                                            w25p_pc += 1;
                                            if uart.line(n).contains("w25pc exit") {
                                                w25p_cx += 1;
                                            }
                                        }
                                        if uart.line(n).contains("w25ph ") {
                                            w25p_ph += 1;
                                        }
                                        // W25 (signal-delivery):
                                        // the signal chain's stage
                                        // markers -- each is an
                                        // install/send/deliver/
                                        // handler/sigreturn/fatal
                                        // step the door carried
                                        // verbatim. `w25sg ins fail`
                                        // is the persona's abort
                                        // mark, not an install.
                                        if uart.line(n).contains("w25sg ins ")
                                            && !uart.line(n).contains("ins fail")
                                        {
                                            w25sg_ins += 1;
                                        }
                                        if uart.line(n).contains("w25sg snd ") {
                                            w25sg_snd += 1;
                                        }
                                        if uart.line(n).contains("w25sg dlv ") {
                                            w25sg_dlv += 1;
                                        }
                                        if uart.line(n).contains("w25sg hdl ") {
                                            w25sg_hdl += 1;
                                        }
                                        if uart.line(n).contains("w25sg ret ") {
                                            w25sg_ret += 1;
                                        }
                                        if uart.line(n).contains("w25sg seg ") {
                                            w25sg_seg += 1;
                                        }
                                        // W25 (fork-exec): the
                                        // fork+exec+wait chain's
                                        // stage markers -- each
                                        // is a fork/COW/exec/
                                        // reap/ECHILD/separation
                                        // step the door carried
                                        // verbatim. `w25fx frk fail`
                                        // is the persona's abort
                                        // mark, not a fork stage
                                        // (corr-w25-fork-exec,
                                        // F-W25FX-REV-2).
                                        if uart.line(n).contains("w25fx frk ")
                                            && !uart.line(n).contains("frk fail")
                                        {
                                            w25fx_frk += 1;
                                        }
                                        if uart.line(n).contains("w25fx cwr ") {
                                            w25fx_cwr += 1;
                                        }
                                        if uart.line(n).contains("w25fx exe ") {
                                            w25fx_exe += 1;
                                        }
                                        if uart.line(n).contains("w25fx wat ") {
                                            w25fx_wat += 1;
                                        }
                                        if uart.line(n).contains("w25fx ech ") {
                                            w25fx_ech += 1;
                                        }
                                        if uart.line(n).contains("w25fx cow ") {
                                            w25fx_cow += 1;
                                        }
                                        // W25 (mount-fs): fold the
                                        // persona's stage mark into its
                                        // ledger (no-op on other lines).
                                        w25mf.line(uart.line(n));
                                        // W25 (fileio-persist):
                                        // the file-persistence
                                        // markers -- mount
                                        // verdicts, the per-gen
                                        // completion lines, the
                                        // compare verdict, and
                                        // every line the file
                                        // marker text appears
                                        // on (command echo +
                                        // cat output alike).
                                        if uart.line(n).contains("w25fp-mnt-rc=") {
                                            w25fp_mnt += 1;
                                        }
                                        if uart.line(n).contains("w25fp-wr-done") {
                                            w25fp_wr += 1;
                                        }
                                        if uart.line(n).contains("w25fp-rd-done") {
                                            w25fp_rd += 1;
                                        }
                                        if uart.line(n).contains("w25fp-file-match=1") {
                                            w25fp_ok += 1;
                                        }
                                        if uart.line(n).contains("W25FP-FILE-MARKER") {
                                            w25fp_mk += 1;
                                        }
                                        // W25 (file-mmap): the
                                        // mmap lane's stage
                                        // markers on the uart
                                        // wire -- the helper's
                                        // COM1-raw copies land
                                        // here whole-line, the
                                        // script verdict line's
                                        // hvc0-only copy does
                                        // not.
                                        if uart.line(n).contains("w25fm-mnt-rc=0") {
                                            w25fm_mnt += 1;
                                        }
                                        if uart.line(n).contains("w25fm w map va=") {
                                            w25fm_map += 1;
                                        }
                                        if uart.line(n).contains("w25fm w wr ") {
                                            w25fm_wrt += 1;
                                        }
                                        if uart.line(n).contains("w25fm w syn ") {
                                            w25fm_syn += 1;
                                        }
                                        if uart.line(n).contains("w25fm w fsy ") {
                                            w25fm_fsy += 1;
                                        }
                                        if uart.line(n).contains("w25fm w dsy ") {
                                            w25fm_dsy += 1;
                                        }
                                        if uart.line(n).contains("w25fm w prv ") {
                                            w25fm_prv += 1;
                                        }
                                        if uart.line(n).contains("w25fm w bus ") {
                                            w25fm_bus += 1;
                                        }
                                        if uart.line(n).contains("w25fm v rd ") {
                                            w25fm_vrd += 1;
                                        }
                                        if uart.line(n).contains("w25fm v-done match=1") {
                                            w25fm_ok += 1;
                                        }
                                        if uart.line(n).contains("W25FM-SHARED") {
                                            w25fm_mk += 1;
                                        }
                                        if uart.line(n).contains("w25fm-w-fed") {
                                            w25fm_wf += 1;
                                        }
                                        if uart.line(n).contains("w25fm-v-fed") {
                                            w25fm_vf += 1;
                                        }
                                        // W25 (mmap-fault): the
                                        // fault-delivery chain's
                                        // stage markers -- each is
                                        // an install/map/demand/
                                        // protect/deliver/verdict/
                                        // re-arm/unmap step the
                                        // door carried verbatim.
                                        // The `<stage> fail`
                                        // abort marks never count
                                        // as their stages.
                                        if uart.line(n).contains("w25mm ins ")
                                            && !uart.line(n).contains("ins fail")
                                        {
                                            w25mm_ins += 1;
                                        }
                                        if uart.line(n).contains("w25mm map ")
                                            && !uart.line(n).contains("map fail")
                                        {
                                            w25mm_map += 1;
                                        }
                                        if uart.line(n).contains("w25mm dmd ") {
                                            w25mm_dmd += 1;
                                        }
                                        if uart.line(n).contains("w25mm ptn ")
                                            && !uart.line(n).contains("ptn fail")
                                        {
                                            w25mm_ptn += 1;
                                        }
                                        if uart.line(n).contains("w25mm dlv ") {
                                            w25mm_dlv += 1;
                                        }
                                        if uart.line(n).contains("w25mm adr ") {
                                            w25mm_adr += 1;
                                        }
                                        if uart.line(n).contains("w25mm rw2 ")
                                            && !uart.line(n).contains("rw2 fail")
                                        {
                                            w25mm_rw2 += 1;
                                        }
                                        if uart.line(n).contains("w25mm unm ")
                                            && !uart.line(n).contains("unm fail")
                                        {
                                            w25mm_unm += 1;
                                        }
                                        // W25 (unix-socket): the
                                        // AF_UNIX chain's stage
                                        // markers -- socketpair,
                                        // select/poll readiness
                                        // flips, both byte-exact
                                        // drains, the SCM_RIGHTS
                                        // send/recv pair, and the
                                        // shared-offset proof. The
                                        // `<stage> fail` abort
                                        // marks never count.
                                        if uart.line(n).contains("w25ux sp ")
                                            && !uart.line(n).contains("sp fail")
                                        {
                                            w25ux_sp += 1;
                                        }
                                        if uart.line(n).contains("w25ux sel ")
                                            && !uart.line(n).contains("sel fail")
                                        {
                                            w25ux_sel += 1;
                                        }
                                        if uart.line(n).contains("w25ux a2b ")
                                            && !uart.line(n).contains("a2b fail")
                                        {
                                            w25ux_a2b += 1;
                                        }
                                        if uart.line(n).contains("w25ux pol ")
                                            && !uart.line(n).contains("pol fail")
                                        {
                                            w25ux_pol += 1;
                                        }
                                        if uart.line(n).contains("w25ux b2a ")
                                            && !uart.line(n).contains("b2a fail")
                                        {
                                            w25ux_b2a += 1;
                                        }
                                        if uart.line(n).contains("w25ux scs ")
                                            && !uart.line(n).contains("scs fail")
                                        {
                                            w25ux_scs += 1;
                                        }
                                        if uart.line(n).contains("w25ux scr ")
                                            && !uart.line(n).contains("scr fail")
                                        {
                                            w25ux_scr += 1;
                                        }
                                        if uart.line(n).contains("w25ux off ")
                                            && !uart.line(n).contains("off fail")
                                        {
                                            w25ux_off += 1;
                                        }
                                        // W25 (fd-notify): the
                                        // notification chain's
                                        // stage markers -- each
                                        // is a create/arm/wait/
                                        // read/raise/drain step
                                        // the door carried
                                        // verbatim. The
                                        // `<stage> fail` abort
                                        // marks never count as
                                        // their stages.
                                        if uart.line(n).contains("w25fd tcr ")
                                            && !uart.line(n).contains("tcr fail")
                                        {
                                            w25fd_tcr += 1;
                                        }
                                        if uart.line(n).contains("w25fd tst ")
                                            && !uart.line(n).contains("tst fail")
                                        {
                                            w25fd_tst += 1;
                                        }
                                        if uart.line(n).contains("w25fd pol ") {
                                            w25fd_pol += 1;
                                        }
                                        if uart.line(n).contains("w25fd twt ") {
                                            w25fd_twt += 1;
                                        }
                                        if uart.line(n).contains("w25fd tpr ") {
                                            w25fd_tpr += 1;
                                        }
                                        if uart.line(n).contains("w25fd efd ")
                                            && !uart.line(n).contains("efd fail")
                                        {
                                            w25fd_efd += 1;
                                        }
                                        if uart.line(n).contains("w25fd acc ") {
                                            w25fd_acc += 1;
                                        }
                                        if uart.line(n).contains("w25fd sem ")
                                            && !uart.line(n).contains("sem fail")
                                        {
                                            w25fd_sem += 1;
                                        }
                                        if uart.line(n).contains("w25fd sct ") {
                                            w25fd_sct += 1;
                                        }
                                        if uart.line(n).contains("w25fd sbk ")
                                            && !uart.line(n).contains("sbk fail")
                                        {
                                            w25fd_sbk += 1;
                                        }
                                        if uart.line(n).contains("w25fd ins ")
                                            && !uart.line(n).contains("ins fail")
                                        {
                                            w25fd_ins += 1;
                                        }
                                        if uart.line(n).contains("w25fd sfd ")
                                            && !uart.line(n).contains("sfd fail")
                                        {
                                            w25fd_sfd += 1;
                                        }
                                        if uart.line(n).contains("w25fd kil ")
                                            && !uart.line(n).contains("kil fail")
                                        {
                                            w25fd_kil += 1;
                                        }
                                        if uart.line(n).contains("w25fd srd ") {
                                            w25fd_srd += 1;
                                        }
                                        if uart.line(n).contains("w25fd sdr ") {
                                            w25fd_sdr += 1;
                                        }
                                        if uart.line(n).contains("w25fd dlv ") {
                                            w25fd_dlv += 1;
                                        }
                                        // W25 (pthread): the
                                        // same stage-marker
                                        // scans. The `<stage>
                                        // fail` abort marks
                                        // never count as their
                                        // stages.
                                        if uart.line(n).contains("w25pt map ")
                                            && !uart.line(n).contains("map fail")
                                        {
                                            w25pt_map += 1;
                                        }
                                        if uart.line(n).contains("w25pt tl0 ") {
                                            w25pt_tl0 += 1;
                                        }
                                        if uart.line(n).contains("w25pt crt ")
                                            && !uart.line(n).contains("crt fail")
                                        {
                                            w25pt_crt += 1;
                                        }
                                        if uart.line(n).contains("w25pt jn ") {
                                            w25pt_jn += 1;
                                        }
                                        if uart.line(n).contains("w25pt mtx ") {
                                            w25pt_mtx += 1;
                                        }
                                        if uart.line(n).contains("w25pt tls ") {
                                            w25pt_tls += 1;
                                        }
                                        if uart.line(n).contains("w25pt det ") {
                                            w25pt_det += 1;
                                        }
                                        if uart.line(n).contains("w25pt shm ") {
                                            w25pt_shm += 1;
                                        }
                                        if uart.line(n).contains("w25pt unm ")
                                            && !uart.line(n).contains("unm fail")
                                        {
                                            w25pt_unm += 1;
                                        }
                                        // W25 (epoll): the
                                        // multiplexing chain's
                                        // stage markers -- each
                                        // is a create/ctl/arm/
                                        // wait/read/write/drain
                                        // step the door carried
                                        // verbatim. The
                                        // `<stage> fail` abort
                                        // marks never count as
                                        // their stages.
                                        if uart.line(n).contains("w25ep epc ")
                                            && !uart.line(n).contains("epc fail")
                                        {
                                            w25ep_epc += 1;
                                        }
                                        if uart.line(n).contains("w25ep tfd ")
                                            && !uart.line(n).contains("tfd fail")
                                        {
                                            w25ep_tfd += 1;
                                        }
                                        if uart.line(n).contains("w25ep add ")
                                            && !uart.line(n).contains("add fail")
                                        {
                                            w25ep_add += 1;
                                        }
                                        if uart.line(n).contains("w25ep arm ")
                                            && !uart.line(n).contains("arm fail")
                                        {
                                            w25ep_arm += 1;
                                        }
                                        if uart.line(n).contains("w25ep wt1 ") {
                                            w25ep_wt1 += 1;
                                        }
                                        if uart.line(n).contains("w25ep lvl ") {
                                            w25ep_lvl += 1;
                                        }
                                        if uart.line(n).contains("w25ep trd ") {
                                            w25ep_trd += 1;
                                        }
                                        if uart.line(n).contains("w25ep mod ")
                                            && !uart.line(n).contains("mod fail")
                                        {
                                            w25ep_mod += 1;
                                        }
                                        if uart.line(n).contains("w25ep efd ")
                                            && !uart.line(n).contains("efd fail")
                                        {
                                            w25ep_efd += 1;
                                        }
                                        if uart.line(n).contains("w25ep ead ")
                                            && !uart.line(n).contains("ead fail")
                                        {
                                            w25ep_ead += 1;
                                        }
                                        if uart.line(n).contains("w25ep evl ") {
                                            w25ep_evl += 1;
                                        }
                                        if uart.line(n).contains("w25ep del ")
                                            && !uart.line(n).contains("del fail")
                                        {
                                            w25ep_del += 1;
                                        }
                                        if uart.line(n).contains("w25ep sp ")
                                            && !uart.line(n).contains("sp fail")
                                        {
                                            w25ep_sp += 1;
                                        }
                                        if uart.line(n).contains("w25ep eta ")
                                            && !uart.line(n).contains("eta fail")
                                        {
                                            w25ep_eta += 1;
                                        }
                                        if uart.line(n).contains("w25ep et1 ") {
                                            w25ep_et1 += 1;
                                        }
                                        if uart.line(n).contains("w25ep et2 ") {
                                            w25ep_et2 += 1;
                                        }
                                        if uart.line(n).contains("w25ep et3 ") {
                                            w25ep_et3 += 1;
                                        }
                                        // W25 (fifo-pipe): the
                                        // named-pipe chain's
                                        // stage markers (space-
                                        // form `w25fp <stage>`;
                                        // the `w25fp-`-dash
                                        // namespace above is
                                        // w25-fileio-persist's).
                                        // `<stage> fail` abort
                                        // marks never count.
                                        if uart.line(n).contains("w25fp init ")
                                            && !uart.line(n).contains("init fail")
                                        {
                                            w25fp_ini += 1;
                                        }
                                        if uart.line(n).contains("w25fp pw ")
                                            && !uart.line(n).contains("pw fail")
                                        {
                                            w25fp_pw += 1;
                                        }
                                        if uart.line(n).contains("w25fp mnt ")
                                            && !uart.line(n).contains("mnt fail")
                                        {
                                            w25fp_mntr += 1;
                                        }
                                        if uart.line(n).contains("w25fp mkn ")
                                            && !uart.line(n).contains("mkn fail")
                                        {
                                            w25fp_mkn += 1;
                                        }
                                        if uart.line(n).contains("w25fp stt ")
                                            && !uart.line(n).contains("stt fail")
                                        {
                                            w25fp_stt += 1;
                                        }
                                        if uart.line(n).contains("w25fp frk ")
                                            && !uart.line(n).contains("frk fail")
                                        {
                                            w25fp_frk += 1;
                                        }
                                        if uart.line(n).contains("w25fp chk ") {
                                            w25fp_chk += 1;
                                        }
                                        if uart.line(n).contains("w25fp opw ")
                                            && !uart.line(n).contains("opw fail")
                                        {
                                            w25fp_opw += 1;
                                        }
                                        if uart.line(n).contains("w25fp wrr ") {
                                            w25fp_wrr += 1;
                                        }
                                        if uart.line(n).contains("w25fp nbr ")
                                            && !uart.line(n).contains("nbr fail")
                                        {
                                            w25fp_nbr += 1;
                                        }
                                        if uart.line(n).contains("w25fp nbb ") {
                                            w25fp_nbb += 1;
                                        }
                                        if uart.line(n).contains("w25fp pol ") {
                                            w25fp_pol += 1;
                                        }
                                        if uart.line(n).contains("w25fp b2a ") {
                                            w25fp_b2a += 1;
                                        }
                                        if uart.line(n).contains("w25fp rep ") {
                                            w25fp_rep += 1;
                                        }
                                        if uart.line(n).contains("w25fp all ") {
                                            w25fp_all += 1;
                                        }
                                        // w25fc: the forked
                                        // child side -- `orw`
                                        // the pre-open mark,
                                        // `ord`/`rdd` the fifo1
                                        // open-return + payload
                                        // drain, `o2w`/`w2r` the
                                        // fifo2 writer open +
                                        // payload write.
                                        if uart.line(n).contains("w25fc orw") {
                                            w25fc_orw += 1;
                                        }
                                        if uart.line(n).contains("w25fc ord ") {
                                            w25fc_ord += 1;
                                        }
                                        if uart.line(n).contains("w25fc rdd ") {
                                            w25fc_rdd += 1;
                                        }
                                        if uart.line(n).contains("w25fc o2w ") {
                                            w25fc_o2w += 1;
                                        }
                                        if uart.line(n).contains("w25fc w2r ") {
                                            w25fc_w2r += 1;
                                        }
                                        // w25lk: the fcntl-lock
                                        // parent side -- the
                                        // mount/open/lock chain,
                                        // the wake poll, the
                                        // split/merge probes,
                                        // the OFD verdict, the
                                        // reap + aggregate.
                                        if uart.line(n).contains("w25lk init ")
                                            && !uart.line(n).contains("init fail")
                                        {
                                            w25lk_ini += 1;
                                        }
                                        if uart.line(n).contains("w25lk pw ")
                                            && !uart.line(n).contains("pw fail")
                                        {
                                            w25lk_pw += 1;
                                        }
                                        if uart.line(n).contains("w25lk mnt ")
                                            && !uart.line(n).contains("mnt fail")
                                        {
                                            w25lk_mnt += 1;
                                        }
                                        if uart.line(n).contains("w25lk opn ")
                                            && !uart.line(n).contains("opn fail")
                                        {
                                            w25lk_opn += 1;
                                        }
                                        if uart.line(n).contains("w25lk lk1 ")
                                            && !uart.line(n).contains("lk1 fail")
                                        {
                                            w25lk_lk1 += 1;
                                        }
                                        if uart.line(n).contains("w25lk frk ")
                                            && !uart.line(n).contains("frk fail")
                                        {
                                            w25lk_frk += 1;
                                        }
                                        if uart.line(n).contains("w25lk chk ") {
                                            w25lk_chk += 1;
                                        }
                                        if uart.line(n).contains("w25lk unl ") {
                                            w25lk_unl += 1;
                                        }
                                        if uart.line(n).contains("w25lk spl ") {
                                            w25lk_spl += 1;
                                        }
                                        if uart.line(n).contains("w25lk mrg ") {
                                            w25lk_mrg += 1;
                                        }
                                        if uart.line(n).contains("w25lk ofd ") {
                                            w25lk_ofd += 1;
                                        }
                                        if uart.line(n).contains("w25lk rep ") {
                                            w25lk_rep += 1;
                                        }
                                        if uart.line(n).contains("w25lk all ") {
                                            w25lk_all += 1;
                                        }
                                        // w25lc: the forked
                                        // child side -- `cnf`
                                        // the -EAGAIN conflict,
                                        // `own` the owner probe,
                                        // `lkw` the bare
                                        // pre-block mark, `wkw`
                                        // the woken acquire,
                                        // `spx`/`mgx` the split
                                        // and re-lock.
                                        if uart.line(n).contains("w25lc cnf ") {
                                            w25lc_cnf += 1;
                                        }
                                        if uart.line(n).contains("w25lc own ") {
                                            w25lc_own += 1;
                                        }
                                        if uart.line(n).contains("w25lc lkw") {
                                            w25lc_lkw += 1;
                                        }
                                        if uart.line(n).contains("w25lc wkw ") {
                                            w25lc_wkw += 1;
                                        }
                                        if uart.line(n).contains("w25lc spx ") {
                                            w25lc_spx += 1;
                                        }
                                        if uart.line(n).contains("w25lc mgx ") {
                                            w25lc_mgx += 1;
                                        }
                                        // W25 (inotify): the fs-
                                        // notification chain's
                                        // stage markers
                                        // (`w25in <stage>`).
                                        // `<stage> fail` abort
                                        // marks never count as
                                        // their stages.
                                        if uart.line(n).contains("w25in init ")
                                            && !uart.line(n).contains("init fail")
                                        {
                                            w25in_ini += 1;
                                        }
                                        if uart.line(n).contains("w25in pw ")
                                            && !uart.line(n).contains("pw fail")
                                        {
                                            w25in_pw += 1;
                                        }
                                        if uart.line(n).contains("w25in mnt ")
                                            && !uart.line(n).contains("mnt fail")
                                        {
                                            w25in_mnt += 1;
                                        }
                                        if uart.line(n).contains("w25in mkd ")
                                            && !uart.line(n).contains("mkd fail")
                                        {
                                            w25in_mkd += 1;
                                        }
                                        if uart.line(n).contains("w25in ino ")
                                            && !uart.line(n).contains("ino fail")
                                        {
                                            w25in_ino += 1;
                                        }
                                        if uart.line(n).contains("w25in adw ")
                                            && !uart.line(n).contains("adw fail")
                                        {
                                            w25in_adw += 1;
                                        }
                                        if uart.line(n).contains("w25in cre ") {
                                            w25in_cre += 1;
                                        }
                                        if uart.line(n).contains("w25in mod ") {
                                            w25in_mod += 1;
                                        }
                                        if uart.line(n).contains("w25in att ") {
                                            w25in_att += 1;
                                        }
                                        if uart.line(n).contains("w25in mov ") {
                                            w25in_mov += 1;
                                        }
                                        if uart.line(n).contains("w25in del ") {
                                            w25in_del += 1;
                                        }
                                        if uart.line(n).contains("w25in ega ") {
                                            w25in_ega += 1;
                                        }
                                        if uart.line(n).contains("w25in rmw ") {
                                            w25in_rmw += 1;
                                        }
                                        if uart.line(n).contains("w25in sup ") {
                                            w25in_sup += 1;
                                        }
                                        if uart.line(n).contains("w25in all ") {
                                            w25in_all += 1;
                                        }
                                        // W25 (sysv-shm): the
                                        // shm IPC chain's stage
                                        // markers (space-form
                                        // `w25ss <stage>`; the
                                        // `w25sc` needles are the
                                        // forked child's side).
                                        // `<stage> fail` abort
                                        // marks never count.
                                        if uart.line(n).contains("w25ss init ")
                                            && !uart.line(n).contains("init fail")
                                        {
                                            w25ss_ini += 1;
                                        }
                                        if uart.line(n).contains("w25ss get ")
                                            && !uart.line(n).contains("get fail")
                                        {
                                            w25ss_get += 1;
                                        }
                                        if uart.line(n).contains("w25ss at ")
                                            && !uart.line(n).contains("at fail")
                                        {
                                            w25ss_at += 1;
                                        }
                                        if uart.line(n).contains("w25ss frk ")
                                            && !uart.line(n).contains("frk fail")
                                        {
                                            w25ss_frk += 1;
                                        }
                                        if uart.line(n).contains("w25ss nt3 ") {
                                            w25ss_nt3 += 1;
                                        }
                                        if uart.line(n).contains("w25ss b2a ") {
                                            w25ss_b2a += 1;
                                        }
                                        if uart.line(n).contains("w25ss rp ") {
                                            w25ss_rp += 1;
                                        }
                                        if uart.line(n).contains("w25ss nt1 ") {
                                            w25ss_nt1 += 1;
                                        }
                                        if uart.line(n).contains("w25ss dt ") {
                                            w25ss_dt += 1;
                                        }
                                        if uart.line(n).contains("w25ss nt0 ") {
                                            w25ss_nt0 += 1;
                                        }
                                        if uart.line(n).contains("w25ss rm ") {
                                            w25ss_rm += 1;
                                        }
                                        if uart.line(n).contains("w25ss rmv ") {
                                            w25ss_rmv += 1;
                                        }
                                        if uart.line(n).contains("w25ss all ") {
                                            w25ss_all += 1;
                                        }
                                        // w25sc: the forked
                                        // child side -- `cat` the
                                        // independent attach,
                                        // `chk` the byte-exact
                                        // verify of the parent's
                                        // pattern, `wr` the
                                        // return-pattern write,
                                        // `cdt` the own-attach
                                        // shmdt.
                                        if uart.line(n).contains("w25sc cat ")
                                            && !uart.line(n).contains("cat fail")
                                        {
                                            w25sc_cat += 1;
                                        }
                                        if uart.line(n).contains("w25sc chk ") {
                                            w25sc_chk += 1;
                                        }
                                        if uart.line(n).contains("w25sc wr ") {
                                            w25sc_wr += 1;
                                        }
                                        if uart.line(n).contains("w25sc cdt ") {
                                            w25sc_cdt += 1;
                                        }
                                        // W25 (posix-mq): the message-
                                        // queue chain's stage markers
                                        // (`w25mq <stage>`). `opn fail`
                                        // is the only abort mark and
                                        // never counts as its stage.
                                        if uart.line(n).contains("w25mq init ") {
                                            w25mq_ini += 1;
                                        }
                                        if uart.line(n).contains("w25mq opn ")
                                            && !uart.line(n).contains("opn fail")
                                        {
                                            w25mq_opn += 1;
                                        }
                                        if uart.line(n).contains("w25mq att ") {
                                            w25mq_att += 1;
                                        }
                                        if uart.line(n).contains("w25mq ega ") {
                                            w25mq_ega += 1;
                                        }
                                        if uart.line(n).contains("w25mq snd ") {
                                            w25mq_snd += 1;
                                        }
                                        if uart.line(n).contains("w25mq ful ") {
                                            w25mq_ful += 1;
                                        }
                                        if uart.line(n).contains("w25mq rcv ") {
                                            w25mq_rcv += 1;
                                        }
                                        if uart.line(n).contains("w25mq nfy ") {
                                            w25mq_nfy += 1;
                                        }
                                        if uart.line(n).contains("w25mq tmo ") {
                                            w25mq_tmo += 1;
                                        }
                                        if uart.line(n).contains("w25mq inh ") {
                                            w25mq_inh += 1;
                                        }
                                        if uart.line(n).contains("w25mq unl ") {
                                            w25mq_unl += 1;
                                        }
                                        if uart.line(n).contains("w25mq all ") {
                                            w25mq_all += 1;
                                        }
                                        // W25 (splice): the
                                        // zero-copy chain's
                                        // stage markers
                                        // (`w25sp <stage>`).
                                        // `<stage> fail` abort
                                        // marks never count as
                                        // their stages.
                                        if uart.line(n).contains("w25sp init ") {
                                            w25sp_ini += 1;
                                        }
                                        if uart.line(n).contains("w25sp pw ")
                                            && !uart.line(n).contains("pw fail")
                                        {
                                            w25sp_pw += 1;
                                        }
                                        if uart.line(n).contains("w25sp mnt ")
                                            && !uart.line(n).contains("mnt fail")
                                        {
                                            w25sp_mnt += 1;
                                        }
                                        if uart.line(n).contains("w25sp mkf ")
                                            && !uart.line(n).contains("mkf fail")
                                        {
                                            w25sp_mkf += 1;
                                        }
                                        if uart.line(n).contains("w25sp pip ")
                                            && !uart.line(n).contains("pip fail")
                                        {
                                            w25sp_pip += 1;
                                        }
                                        if uart.line(n).contains("w25sp sp1 ") {
                                            w25sp_sp1 += 1;
                                        }
                                        if uart.line(n).contains("w25sp sp2 ") {
                                            w25sp_sp2 += 1;
                                        }
                                        if uart.line(n).contains("w25sp cmp ") {
                                            w25sp_cmp += 1;
                                        }
                                        if uart.line(n).contains("w25sp ein ") {
                                            w25sp_ein += 1;
                                        }
                                        if uart.line(n).contains("w25sp eou ") {
                                            w25sp_eou += 1;
                                        }
                                        if uart.line(n).contains("w25sp vms ") {
                                            w25sp_vms += 1;
                                        }
                                        if uart.line(n).contains("w25sp tee ") {
                                            w25sp_tee += 1;
                                        }
                                        if uart.line(n).contains("w25sp all ") {
                                            w25sp_all += 1;
                                        }
                                        print("[guest] ");
                                        print(uart.line(n));
                                        if !uart.line(n).ends_with('\n') {
                                            print("\n");
                                        }
                                        uart.clear();
                                    }
                                }
                            } else if port == pit::PIT_CH0_PORT {
                                if pit_prog_log < 32 {
                                    pit_prog_log += 1;
                                    print("[vmm_smoke] w10 pit out 0x40=");
                                    print_hex(p1 & 0xff);
                                    print(" @exit=");
                                    print_u64(exits);
                                    print("\n");
                                }
                                // W12: the modeled i8254 owns ch0 —
                                // `pit2`'s ch0 leg is model-level
                                // only under the fused dispatch.
                                pit.write_data(0, p1);
                            } else if port == pit::PIT_CH1_PORT {
                                pit.write_data(1, p1);
                            } else if port == con::PIT_MODE_PORT {
                                if pit_prog_log < 32 {
                                    pit_prog_log += 1;
                                    print("[vmm_smoke] w10 pit out 0x43=");
                                    print_hex(p1 & 0xff);
                                    print(" @exit=");
                                    print_u64(exits);
                                    print("\n");
                                }
                                // W12: the command byte's channel
                                // select decides -- ch2 stays on the
                                // pinned `Pit2` calibration consumer;
                                // ch0/ch1 and the read-back command
                                // land on the modeled part.
                                if pit::cmd_channel(p1) == 2 {
                                    pit2.write_mode(p1);
                                } else {
                                    pit.write_mode(p1);
                                }
                            } else if port == con::PIT2_DATA_PORT {
                                if pit_prog_log < 32 {
                                    pit_prog_log += 1;
                                    print("[vmm_smoke] w10 pit out 0x42=");
                                    print_hex(p1 & 0xff);
                                    print(" @exit=");
                                    print_u64(exits);
                                    print("\n");
                                }
                                pit2.write_data(1, p1);
                            } else if port == con::PORT_B {
                                pit2.write_gate(p1);
                            } else if port == rtc::RTC_INDEX_PORT {
                                // W25 (rtc-wallclock): count the
                                // index select and print it decoded
                                // under the shared budget.
                                w25r_idx += 1;
                                if w25r_log < W25RTC_LOG_BUDGET {
                                    w25r_log += 1;
                                    print("[vmm_smoke] w25rtc io 0x70 wr sel=");
                                    print(w25rtc_reg_name(p1 as u8));
                                    print(" v=");
                                    print_hex(p1 & 0xff);
                                    print(" @exit=");
                                    print_u64(exits);
                                    print("\n");
                                }
                                rtc.write_index(p1);
                            } else if port == rtc::RTC_DATA_PORT {
                                w25r_dwr += 1;
                                if w25r_log < W25RTC_LOG_BUDGET {
                                    w25r_log += 1;
                                    print("[vmm_smoke] w25rtc io 0x71 wr reg=");
                                    print(w25rtc_reg_name(rtc.index_byte()));
                                    print(" v=");
                                    print_hex(p1 & 0xff);
                                    print(" @exit=");
                                    print_u64(exits);
                                    print("\n");
                                }
                                rtc.write_data(p1);
                            } else if port == pic::PIC_MASTER_CMD_PORT {
                                // W16: i8259 ICW/OCW traffic was a
                                // write shadow for the model (the
                                // leg logged and dropped it, the
                                // pair's ports below never ran) --
                                // the guest's own PIC programming
                                // now reaches the pair, so its mask
                                // and init state are real.
                                if pit_prog_log < 32 {
                                    pit_prog_log += 1;
                                    print("[vmm_smoke] w10 pic out ");
                                    print_hex(port as u64);
                                    print("=");
                                    print_hex(p1 & 0xff);
                                    print(" @exit=");
                                    print_u64(exits);
                                    print("\n");
                                }
                                pic.write_cmd(true, p1);
                            } else if port == pic::PIC_MASTER_DATA_PORT {
                                if pit_prog_log < 32 {
                                    pit_prog_log += 1;
                                    print("[vmm_smoke] w10 pic out ");
                                    print_hex(port as u64);
                                    print("=");
                                    print_hex(p1 & 0xff);
                                    print(" @exit=");
                                    print_u64(exits);
                                    print("\n");
                                }
                                pic.write_data(true, p1);
                            } else if port == pic::PIC_SLAVE_CMD_PORT {
                                if pit_prog_log < 32 {
                                    pit_prog_log += 1;
                                    print("[vmm_smoke] w10 pic out ");
                                    print_hex(port as u64);
                                    print("=");
                                    print_hex(p1 & 0xff);
                                    print(" @exit=");
                                    print_u64(exits);
                                    print("\n");
                                }
                                pic.write_cmd(false, p1);
                            } else if port == pic::PIC_SLAVE_DATA_PORT {
                                if pit_prog_log < 32 {
                                    pit_prog_log += 1;
                                    print("[vmm_smoke] w10 pic out ");
                                    print_hex(port as u64);
                                    print("=");
                                    print_hex(p1 & 0xff);
                                    print(" @exit=");
                                    print_u64(exits);
                                    print("\n");
                                }
                                pic.write_data(false, p1);
                            } else if port == pic::ELCR0_PORT {
                                pic.write_elcr(0, p1);
                            } else if port == pic::ELCR1_PORT {
                                pic.write_elcr(1, p1);
                            } else if port == W17R_KBD_PORT {
                                // W17 (clean-reboot): the 8042
                                // command port -- a pulse command
                                // (0xF0..=0xFF) with bit0 clear
                                // asserts the system-reset line;
                                // `reboot -f` writes 0xFE here
                                // before falling to CF9. Other
                                // command bytes still drop dead --
                                // no kbd model beyond the reset
                                // door.
                                let v = p1 as u8;
                                if v >= 0xF0 && v & 1 == 0 {
                                    w17r_reqs += 1;
                                    w17r_kbd += 1;
                                    w17r_pending = true;
                                    if w17r_req_log < 8 {
                                        w17r_req_log += 1;
                                        print("[vmm_smoke] w17r reset req kbd v=");
                                        print_u64(u64::from(v));
                                        print(" @exits=");
                                        print_u64(exits);
                                        print("\n");
                                    }
                                }
                            } else if port == W17R_CF9_PORT {
                                // W17 (clean-reboot): PCI reset
                                // control -- on silicon the LPC
                                // interface owns 0xCF9 (it is NOT a
                                // CF8 byte lane: CF8 answers only a
                                // dword at 0xCF8), so the arm must
                                // sit ahead of the config window's
                                // latch decomposition or a reset
                                // write corrupts the latch. W21
                                // (cf9-reset): the assert bit is
                                // bit2 -- ICH-class reset control
                                // fires only on a write that sets
                                // FULL_RST (QEMU's
                                // ich9_rst_cnt_write latches
                                // `val & 0xA` and resets on the
                                // bit-2 write), so the canonical
                                // sequence's 0x02 prep byte now
                                // shadows for readback and the
                                // 0x06/0x0E assert byte takes the
                                // reset. Every write shadows.
                                let v = p1 as u8;
                                w17r_cf9_shadow = v;
                                if v & 4 != 0 {
                                    w17r_reqs += 1;
                                    w17r_cf9 += 1;
                                    w17r_pending = true;
                                    if w17r_req_log < 8 {
                                        w17r_req_log += 1;
                                        print("[vmm_smoke] w17r reset req cf9 v=");
                                        print_u64(u64::from(v));
                                        print(" @exits=");
                                        print_u64(exits);
                                        print("\n");
                                    }
                                }
                            } else if (W25_PM1A_EVT_PORT..W25_PM1A_CNT_PORT)
                                .contains(&port)
                            {
                                // W25 (acpi-poweroff): PM1a_EVT --
                                // the 4-byte event block ACPICA
                                // splits into PM1_STS @0xB000 and
                                // PM1_EN @0xB002 (16-bit each). The
                                // guest's ACPI init and sleep prep
                                // write status clears (WAKE_STATUS
                                // then the all-ones fixed-event
                                // scrub) and enable arms (the
                                // PWRBTN/RTC/GLOBAL fixed events)
                                // here; the model keeps each half's
                                // last written word byte-lane by
                                // byte-lane so the read side is
                                // honest for unaligned sizes too.
                                w25_evt_w += 1;
                                let size = con::io_size(p0) as u64;
                                for i in 0..size {
                                    let a = port.wrapping_add(i as u16);
                                    let b = ((p1 >> (8 * i)) & 0xff) as u16;
                                    if a < W25_PM1A_EVT_PORT + 2 {
                                        let sh =
                                            8 * u32::from(a - W25_PM1A_EVT_PORT);
                                        w25_pm1a_evt_sts = (w25_pm1a_evt_sts
                                            & !(0xffu16 << sh))
                                            | (b << sh);
                                    } else {
                                        let sh = 8
                                            * u32::from(a - W25_PM1A_EVT_PORT - 2);
                                        w25_pm1a_evt_en = (w25_pm1a_evt_en
                                            & !(0xffu16 << sh))
                                            | (b << sh);
                                    }
                                }
                                if w25_pm_log < W25_PM_LOG_BUDGET {
                                    w25_pm_log += 1;
                                    print("[vmm_smoke] w25 pm1 evt wr p=");
                                    print_hex(u64::from(port));
                                    print(" v=");
                                    print_hex(p1);
                                    print(" @exits=");
                                    print_u64(exits);
                                    print("\n");
                                }
                            } else if (W25_PM1A_CNT_PORT..W25_PM1A_CNT_PORT + 2)
                                .contains(&port)
                            {
                                // W25 (acpi-poweroff): PM1a_CNT --
                                // PM1_CNT, the fixed 16-bit control
                                // register. The guest's boot-time
                                // `acpi_enable` lands SCI_EN
                                // through this arm; the poweroff
                                // path's `acpi_hw_legacy_sleep`
                                // splits the door into write#1
                                // (SLP_TYP<<10) then write#2
                                // (SLP_TYP<<10 | SLP_EN<<13). On
                                // silicon the SLP_EN-bearing write
                                // enters the sleep state the type
                                // bits name -- for S5 that is the
                                // machine powering off mid-write.
                                // Every write latches byte-lanes
                                // (unaligned sizes stay honest);
                                // only the door value prints
                                // unconditionally -- the census
                                // counts the rest under the bound.
                                w25_cnt_w += 1;
                                let size = con::io_size(p0) as u64;
                                for i in 0..size {
                                    let a = port.wrapping_add(i as u16)
                                        - W25_PM1A_CNT_PORT;
                                    let b = ((p1 >> (8 * i)) & 0xff) as u16;
                                    let sh = 8 * u32::from(a);
                                    w25_pm1a_cnt = (w25_pm1a_cnt & !(0xffu16 << sh))
                                        | (b << sh);
                                }
                                if w25_pm1a_cnt & W25_SLP_EN != 0 {
                                    w25_slp_en_n += 1;
                                    w25_slp_typ = ((w25_pm1a_cnt
                                        >> W25_SLP_TYP_SHIFT)
                                        & W25_SLP_TYP_MASK)
                                        as u8;
                                    print("[vmm_smoke] w25 s5 door wr v=");
                                    print_hex(u64::from(w25_pm1a_cnt));
                                    print(" typ=");
                                    print_u64(u64::from(w25_slp_typ));
                                    print(" @exits=");
                                    print_u64(exits);
                                    print("\n");
                                    if w25_slp_typ == 5 {
                                        // The S5 transition commits:
                                        // on silicon the CPU drops
                                        // into the powered-off state
                                        // at this write, so the leg
                                        // parks the vCPU instead of
                                        // re-entering it -- the
                                        // post-door stall's WAKE_STS
                                        // poll never runs here.
                                        w25_s5_exits = exits;
                                    }
                                } else if w25_pm_log < W25_PM_LOG_BUDGET {
                                    w25_pm_log += 1;
                                    print("[vmm_smoke] w25 pm1 cnt wr v=");
                                    print_hex(u64::from(w25_pm1a_cnt));
                                    print(" @exits=");
                                    print_u64(exits);
                                    print("\n");
                                }
                            } else if (W25_SLP_CTL_PORT..W25_SLP_STS_PORT + 4)
                                .contains(&port)
                            {
                                // W25 (acpi-poweroff): the V5
                                // extended-sleep window --
                                // SLEEP_CONTROL @0xB008 is the door
                                // byte `acpi_hw_extended_sleep`
                                // writes ((slp_typ<<2)|SLP_EN<<5,
                                // one write, type and enable
                                // together); SLEEP_STATUS @0xB00C
                                // takes the WAK_STS-clear write
                                // first (bit0, write-1-to-clear --
                                // the latch stays 0, silicon-style).
                                // Byte lanes outside the two
                                // registers are the dead-window
                                // fill. The door write prints
                                // unconditionally; the rest fall
                                // under the bound.
                                w25_xslp_w += 1;
                                let size = con::io_size(p0) as u64;
                                for i in 0..size {
                                    let a = port.wrapping_add(i as u16);
                                    let b = ((p1 >> (8 * i)) & 0xff) as u8;
                                    if a == W25_SLP_CTL_PORT {
                                        w25_xslp_ctl = b;
                                    } else if a == W25_SLP_STS_PORT {
                                        if w25_pm_log < W25_PM_LOG_BUDGET
                                        {
                                            w25_pm_log += 1;
                                            print("[vmm_smoke] w25 slp sts wr v=");
                                            print_hex(u64::from(b));
                                            print(" @exits=");
                                            print_u64(exits);
                                            print("\n");
                                        }
                                    }
                                }
                                if w25_xslp_ctl & W25_XSLP_EN != 0 {
                                    w25_slp_en_n += 1;
                                    w25_slp_typ = (w25_xslp_ctl
                                        >> W25_XSLP_TYP_SHIFT)
                                        & W25_XSLP_TYP_MASK;
                                    print("[vmm_smoke] w25 s5 door wr v=");
                                    print_hex(u64::from(w25_xslp_ctl));
                                    print(" typ=");
                                    print_u64(u64::from(w25_slp_typ));
                                    print(" @exits=");
                                    print_u64(exits);
                                    print("\n");
                                    if w25_slp_typ == 5 {
                                        // Same contract as the
                                        // legacy door: on silicon
                                        // the SLP_EN write powers
                                        // the machine off
                                        // mid-instruction, so the
                                        // leg parks the vCPU at
                                        // this exit instead of
                                        // re-entering into the
                                        // post-door WAK_STS stall.
                                        w25_s5_exits = exits;
                                    }
                                } else if w25_pm_log < W25_PM_LOG_BUDGET {
                                    w25_pm_log += 1;
                                    print("[vmm_smoke] w25 slp ctl wr v=");
                                    print_hex(u64::from(w25_xslp_ctl));
                                    print(" @exits=");
                                    print_u64(exits);
                                    print("\n");
                                }
                            } else if (PCI_CONFIG_ADDR_PORT..PCI_CONFIG_DATA_PORT + 4)
                                .contains(&port)
                            {
                                // W13 (pci-hostbridge): the honest
                                // mech-1 transaction — the access's
                                // byte lanes partition between the
                                // CF8 latch window (0xCF8..0xCFC) and
                                // the CFC data window (0xCFC..0xD00);
                                // lanes past 0xCFF drop dead.
                                let size = con::io_size(p0) as u8;
                                let mut val = p1 as u32;
                                if port < PCI_CONFIG_DATA_PORT {
                                    let n =
                                        (PCI_CONFIG_DATA_PORT - port).min(u16::from(size)) as u8;
                                    w11_cf8.write((port - PCI_CONFIG_ADDR_PORT) as u8, n, val);
                                    w13_pci.latch_writes += 1;
                                    // W15: the latch transcript —
                                    // the first 24 latch values
                                    // name the scan's target
                                    // sequence verbatim.
                                    if w15_cen.tr_c8 < 24 {
                                        w15_cen.tr_c8 += 1;
                                        print("[vmm_smoke] w15 cf8 wr v=");
                                        print_hex(u64::from(val));
                                        print(" n=");
                                        print_u64(u64::from(n));
                                        print("\n");
                                    }
                                    // The value word only carries four
                                    // lanes -- a 4-lane latch write
                                    // leaves none for the data window.
                                    val = val.checked_shr(u32::from(n) * 8).unwrap_or(0);
                                }
                                let cfc_port = port.max(PCI_CONFIG_DATA_PORT);
                                let cfc_n = (u64::from(port) + u64::from(size))
                                    .min(0xD00)
                                    .saturating_sub(u64::from(cfc_port))
                                    as u8;
                                if cfc_n != 0 {
                                    w13_pci.data_writes += 1;
                                    let (pci_slot, off) = w11_cfg_decode(&w11_cf8, cfc_port);
                                    match pci_slot {
                                        0 if w11_present => {
                                            w13_pci.blk += 1;
                                            w14_blk.cfg_wr += 1;
                                            w17_blk.cfw += 1;
                                            w17_cfg_trace(
                                                &mut w17_blk,
                                                "blk",
                                                true,
                                                off,
                                                cfc_n,
                                                u64::from(val),
                                            );
                                            w14_cfg_field(
                                                &mut w14_blk,
                                                off,
                                                cfc_n,
                                                val,
                                            );
                                            w11_cfg_write(
                                                &mut w11_blk,
                                                gmem_cptr,
                                                &mut cur,
                                                &mut slot,
                                                off,
                                                cfc_n,
                                                val,
                                                plan.ram_size,
                                                &mut w11_bar3_shadow,
                                                &mut w11_bar3_written,
                                                &mut w11_bar3_probe,
                                                &mut w11_bar3_gpa,
                                                &mut w11_bar3_pin_slot,
                                                &mut w11_bar3_log,
                                                &mut w11_win_len,
                                                &mut gmap,
                                            );
                                        }
                                        1 if w12_present => {
                                            w13_pci.net += 1;
                                            w14_net.cfg_wr += 1;
                                            w15_cen.cfw += 1;
                                            w15_cfg_trace(
                                                &mut *w15_cen,
                                                true,
                                                off,
                                                cfc_n,
                                                u64::from(val),
                                            );
                                            w14_cfg_field(
                                                &mut w14_net,
                                                off,
                                                cfc_n,
                                                val,
                                            );
                                            w12_cfg_write(
                                                &mut W12PciDev::Net(&mut w12_net),
                                                "w12",
                                                plan.ram_size + W12_BAR3_PIN_OFF,
                                                gmem_cptr,
                                                &mut cur,
                                                &mut slot,
                                                off,
                                                cfc_n,
                                                val,
                                                &mut w12_bar3_shadow,
                                                &mut w12_bar3_written,
                                                &mut w12_bar3_probe,
                                                &mut w12_bar3_gpa,
                                                &mut w12_bar3_pin_slot,
                                                &mut w12_bar3_log,
                                                &mut w11_win_len,
                                                &mut gmap,
                                            );
                                        }
                                        2 => {
                                            w13_pci.host += 1;
                                            if w13_host.cfg_write(off, cfc_n, val).is_err() {
                                                w13_pci.malformed += 1;
                                            }
                                        }
                                        3 if w13_present => {
                                            w13_pci.rng += 1;
                                            w14_rng.cfg_wr += 1;
                                            w17_rng.cfw += 1;
                                            w17_cfg_trace(
                                                &mut w17_rng,
                                                "rng",
                                                true,
                                                off,
                                                cfc_n,
                                                u64::from(val),
                                            );
                                            w14_cfg_field(
                                                &mut w14_rng,
                                                off,
                                                cfc_n,
                                                val,
                                            );
                                            w12_cfg_write(
                                                &mut W12PciDev::Rng(&mut w13_rng),
                                                "w13",
                                                plan.ram_size + W13_BAR3_PIN_OFF,
                                                gmem_cptr,
                                                &mut cur,
                                                &mut slot,
                                                off,
                                                cfc_n,
                                                val,
                                                &mut w13_bar3_shadow,
                                                &mut w13_bar3_written,
                                                &mut w13_bar3_probe,
                                                &mut w13_bar3_gpa,
                                                &mut w13_bar3_pin_slot,
                                                &mut w13_bar3_log,
                                                &mut w11_win_len,
                                                &mut gmap,
                                            );
                                        }
                                        #[cfg(feature = "w22-virtio-console")]
                                        4 if w22_present => {
                                            w13_pci.con += 1;
                                            w14_con.cfg_wr += 1;
                                            w22_io.cfw += 1;
                                            w17_cfg_trace(
                                                &mut w22_io,
                                                "con",
                                                true,
                                                off,
                                                cfc_n,
                                                u64::from(val),
                                            );
                                            w14_cfg_field(&mut w14_con, off, cfc_n, val);
                                            w12_cfg_write(
                                                &mut W12PciDev::Con(&mut *w22_con),
                                                "w22",
                                                plan.ram_size + W22_BAR3_PIN_OFF,
                                                gmem_cptr,
                                                &mut cur,
                                                &mut slot,
                                                off,
                                                cfc_n,
                                                val,
                                                &mut w22_bar3_shadow,
                                                &mut w22_bar3_written,
                                                &mut w22_bar3_probe,
                                                &mut w22_bar3_gpa,
                                                &mut w22_bar3_pin_slot,
                                                &mut w22_bar3_log,
                                                &mut w11_win_len,
                                                &mut gmap,
                                            );
                                        }
                                        _ => {
                                            if w11_cf8.enabled() {
                                                w13_pci.absent += 1;
                                            } else {
                                                w13_pci.disabled += 1;
                                            }
                                        }
                                    }
                                }
                            } else {
                                // Device I/O BARs — each model's own
                                // 256-byte window; the first hit owns
                                // the port, else the write is dead.
                                let blk_hit = w11_present && {
                                    let iob = w11_blk.transport().io_bar_base();
                                    iob != 0
                                        && u64::from(port).wrapping_sub(u64::from(iob))
                                            < 0x100
                                };
                                let net_hit = !blk_hit && w12_present && {
                                    let iob = w12_net.transport().io_bar_base();
                                    iob != 0
                                        && u64::from(port).wrapping_sub(u64::from(iob))
                                            < 0x100
                                };
                                let rng_hit = !blk_hit && !net_hit && w13_present && {
                                    let iob = w13_rng.transport().io_bar_base();
                                    iob != 0
                                        && u64::from(port).wrapping_sub(u64::from(iob))
                                            < 0x100
                                };
                                #[cfg(feature = "w22-virtio-console")]
                                let con_hit = !blk_hit && !net_hit && !rng_hit && w22_present && {
                                    let iob = w22_con.transport().io_bar_base();
                                    iob != 0
                                        && u64::from(port).wrapping_sub(u64::from(iob))
                                            < 0x100
                                };
                                if blk_hit {
                                    w17_io(
                                        &mut w17_blk,
                                        "blk",
                                        true,
                                        u64::from(port).wrapping_sub(u64::from(
                                            w11_blk.transport().io_bar_base(),
                                        )),
                                        con::io_size(p0) as u8,
                                        u64::from(p1 as u32),
                                    );
                                    if let Err(e) = w11_blk.io_write(
                                        port,
                                        con::io_size(p0) as u8,
                                        p1 as u32,
                                    ) {
                                        if w11_svc_log < 16 {
                                            w11_svc_log += 1;
                                            print("[vmm_smoke] w11 io_write err ");
                                            print_hex(u64::from(port));
                                            print(" <- ");
                                            print_hex(p1);
                                            print("\n");
                                        }
                                        let _ = e;
                                    }
                                } else if net_hit {
                                    w15_io(
                                        &mut *w15_cen,
                                        true,
                                        u64::from(port).wrapping_sub(u64::from(
                                            w12_net.transport().io_bar_base(),
                                        )),
                                        con::io_size(p0) as u8,
                                        u64::from(p1 as u32),
                                    );
                                    if let Err(e) = w12_net.io_write(
                                        port,
                                        con::io_size(p0) as u8,
                                        p1 as u32,
                                    ) {
                                        if w12_svc_log < 16 {
                                            w12_svc_log += 1;
                                            print("[vmm_smoke] w12 io_write err ");
                                            print_hex(u64::from(port));
                                            print(" <- ");
                                            print_hex(p1);
                                            print("\n");
                                        }
                                        let _ = e;
                                    }
                                } else if rng_hit {
                                    w17_io(
                                        &mut w17_rng,
                                        "rng",
                                        true,
                                        u64::from(port).wrapping_sub(u64::from(
                                            w13_rng.transport().io_bar_base(),
                                        )),
                                        con::io_size(p0) as u8,
                                        u64::from(p1 as u32),
                                    );
                                    if let Err(e) = w13_rng.io_write(
                                        port,
                                        con::io_size(p0) as u8,
                                        p1 as u32,
                                    ) {
                                        if w13_svc_log < 16 {
                                            w13_svc_log += 1;
                                            print("[vmm_smoke] w13 io_write err ");
                                            print_hex(u64::from(port));
                                            print(" <- ");
                                            print_hex(p1);
                                            print("\n");
                                        }
                                        let _ = e;
                                    }
                                }
                                #[cfg(feature = "w22-virtio-console")]
                                if con_hit {
                                    w17_io(
                                        &mut w22_io,
                                        "con",
                                        true,
                                        u64::from(port).wrapping_sub(u64::from(
                                            w22_con.transport().io_bar_base(),
                                        )),
                                        con::io_size(p0) as u8,
                                        u64::from(p1 as u32),
                                    );
                                    if let Err(e) =
                                        w22_con.io_write(port, con::io_size(p0) as u8, p1 as u32)
                                    {
                                        if w22_svc_log < 16 {
                                            w22_svc_log += 1;
                                            print("[vmm_smoke] w22 io_write err ");
                                            print_hex(u64::from(port));
                                            print(" <- ");
                                            print_hex(p1);
                                            print("\n");
                                        }
                                        let _ = e;
                                    }
                                }
                            }
                        } else {
                            let v = if port == 0x61 {
                                // PIT port B: bit5 = ch2 OUT — the
                                // real latch now (w10): the old
                                // per-read toggle ended the
                                // calibrate wait on its first
                                // sample.
                                pit2.read_port_b()
                            } else if (con::SERIAL_PORT..=con::SERIAL_PORT + 7).contains(&port) {
                                // W13: the 16550 register file --
                                // RBR drain (clears DR), computed
                                // LSR/IIR (LSR.OE read-clears),
                                // latched IER/LCR/MCR/SCR reads,
                                // MSR pin image, DLL/DLM under DLAB.
                                // W16: an IIR (+2) read is the
                                // guest's ISR-status touch -- the
                                // handler's own first act inside the
                                // IRQ4 vector.
                                if (port - con::SERIAL_PORT) as u8 == 2 {
                                    w16_iir_reads += 1;
                                }
                                // W20: the read-side census by
                                // register -- LSR/IIR/RBR reads are
                                // the bound-driver's polling shape.
                                let uoff = (port - con::SERIAL_PORT) as usize;
                                w20_urd[uoff & 7] += 1;
                                u64::from(uart_rx.reg_read(
                                    (port - con::SERIAL_PORT) as u8,
                                ))
                            } else if port == pit::PIT_CH0_PORT {
                                pit.read_data(0)
                            } else if port == pit::PIT_CH1_PORT {
                                pit.read_data(1)
                            } else if port == con::PIT2_DATA_PORT {
                                pit2.read(1)
                            } else if port == rtc::RTC_INDEX_PORT {
                                w25r_ird += 1;
                                let iv = u64::from(rtc.index_byte());
                                if w25r_log < W25RTC_LOG_BUDGET {
                                    w25r_log += 1;
                                    print("[vmm_smoke] w25rtc io 0x70 rd v=");
                                    print_hex(iv);
                                    print(" sel=");
                                    print(w25rtc_reg_name(iv as u8));
                                    print(" @exit=");
                                    print_u64(exits);
                                    print("\n");
                                }
                                iv
                            } else if port == rtc::RTC_DATA_PORT {
                                // W25 (rtc-wallclock): the read side
                                // census splits by the latched index
                                // -- reg-A reads are UIP polls, the
                                // calendar/century indices are the
                                // BCD fields, B/C/D the status regs,
                                // the rest plain CMOS RAM.
                                w25r_drd += 1;
                                let ridx = rtc.index_byte() & 0x7f;
                                match ridx {
                                    0x0a => w25r_uip += 1,
                                    0x00..=0x09 | 0x32 => {
                                        w25r_bcd += 1;
                                    }
                                    0x0b..=0x0d => w25r_sts += 1,
                                    _ => w25r_ram += 1,
                                }
                                let rv = rtc.read_data();
                                if w25r_log < W25RTC_LOG_BUDGET {
                                    w25r_log += 1;
                                    print("[vmm_smoke] w25rtc io 0x71 rd reg=");
                                    print(w25rtc_reg_name(ridx));
                                    print(" v=");
                                    print_hex(rv & 0xff);
                                    if ridx == 0x0a {
                                        print(" uip=");
                                        print_u64((rv >> 7) & 1);
                                    }
                                    print(" @exit=");
                                    print_u64(exits);
                                    print("\n");
                                }
                                rv
                            } else if port == pic::PIC_MASTER_CMD_PORT {
                                pic.read_cmd(true)
                            } else if port == pic::PIC_MASTER_DATA_PORT {
                                pic.read_data(true)
                            } else if port == pic::PIC_SLAVE_CMD_PORT {
                                pic.read_cmd(false)
                            } else if port == pic::PIC_SLAVE_DATA_PORT {
                                pic.read_data(false)
                            } else if port == pic::ELCR0_PORT {
                                pic.read_elcr(0)
                            } else if port == pic::ELCR1_PORT {
                                pic.read_elcr(1)
                            } else if port == W17R_CF9_PORT {
                                // W17 (clean-reboot): the LPC reset
                                // register reads back its latched
                                // byte -- again NOT a CF8 lane, so
                                // it sits ahead of the window.
                                u64::from(w17r_cf9_shadow)
                            } else if port == W17R_KBD_PORT {
                                // W17 (clean-reboot): the 8042
                                // status register -- a read-only
                                // face for the reset door's poll
                                // (`kb_wait` spins on IBF until it
                                // can write the pulse). System flag
                                // set, both buffers empty; data
                                // port writes never fill IBF in
                                // this model. A dead 0xFF here made
                                // the guest probe skip i8042 -- the
                                // arm trades that for a bounded
                                // failed-init but keeps the
                                // reset-path poll honest.
                                0x04
                            } else if (W25_PM1A_EVT_PORT..W25_PM1A_CNT_PORT)
                                .contains(&port)
                            {
                                // W25 (acpi-poweroff): PM1a_EVT --
                                // the read face of the event block:
                                // PM1_STS @0xB000, PM1_EN @0xB002,
                                // each a 16-bit latch the write arm
                                // composes byte-lane by byte-lane
                                // (a non-aligned access still
                                // answers honestly).
                                w25_evt_r += 1;
                                let mut v = 0u64;
                                let size = con::io_size(p0) as u64;
                                for i in 0..size {
                                    let a = port.wrapping_add(i as u16);
                                    let b = if a < W25_PM1A_EVT_PORT + 2 {
                                        (w25_pm1a_evt_sts
                                            >> (8 * u32::from(a - W25_PM1A_EVT_PORT)))
                                            & 0xff
                                    } else {
                                        (w25_pm1a_evt_en
                                            >> (8 * u32::from(a - W25_PM1A_EVT_PORT - 2)))
                                            & 0xff
                                    };
                                    v |= u64::from(b) << (8 * i);
                                }
                                v
                            } else if (W25_PM1A_CNT_PORT..W25_PM1A_CNT_PORT + 2)
                                .contains(&port)
                            {
                                // W25 (acpi-poweroff): PM1a_CNT --
                                // PM1_CNT, the control word
                                // `acpi_hw_register_read`
                                // (PM1_CONTROL) comes back for
                                // right before the split SLP_TYP/
                                // SLP_EN write pair. The latched
                                // value is what silicon would
                                // return -- SCI_EN included, which
                                // the guest's own enable write set.
                                w25_cnt_r += 1;
                                let mut v = 0u64;
                                let size = con::io_size(p0) as u64;
                                for i in 0..size {
                                    let a = port.wrapping_add(i as u16) - W25_PM1A_CNT_PORT;
                                    v |= u64::from((w25_pm1a_cnt >> (8 * u32::from(a))) & 0xff)
                                        << (8 * i);
                                }
                                v
                            } else if (W25_SLP_CTL_PORT..W25_SLP_STS_PORT + 4)
                                .contains(&port)
                            {
                                // W25 (acpi-poweroff): the extended-
                                // sleep pair's read face --
                                // SLEEP_CONTROL returns its latch
                                // (`acpi_hw_extended_sleep`'s
                                // post-door WAK_STS poll reads the
                                // pair back); SLEEP_STATUS reads
                                // WAK_STS=0 -- the clear write
                                // consumed it.
                                w25_xslp_r += 1;
                                let mut v = 0u64;
                                let size = con::io_size(p0) as u64;
                                for i in 0..size {
                                    let a = port.wrapping_add(i as u16);
                                    let b = if a == W25_SLP_CTL_PORT {
                                        w25_xslp_ctl
                                    } else if a == W25_SLP_STS_PORT {
                                        0
                                    } else {
                                        0xff
                                    };
                                    v |= u64::from(b) << (8 * i);
                                }
                                v
                            } else if (PCI_CONFIG_ADDR_PORT..PCI_CONFIG_DATA_PORT + 4)
                                .contains(&port)
                            {
                                // W13 (pci-hostbridge): the same lane
                                // partition as the write side — CF8
                                // lanes answer from the latch, CFC
                                // lanes dispatch to the latched
                                // function, lanes past 0xCFF read the
                                // dead-bus fill.
                                let size = con::io_size(p0) as u8;
                                let mut v = 0u64;
                                let mut lanes = 0u8;
                                if port < PCI_CONFIG_DATA_PORT {
                                    let n =
                                        (PCI_CONFIG_DATA_PORT - port).min(u16::from(size)) as u8;
                                    v |= u64::from(
                                        w11_cf8.read((port - PCI_CONFIG_ADDR_PORT) as u8, n),
                                    );
                                    w13_pci.latch_reads += 1;
                                    lanes += n;
                                }
                                let cfc_port = port.max(PCI_CONFIG_DATA_PORT);
                                let cfc_n = (u64::from(port) + u64::from(size))
                                    .min(0xD00)
                                    .saturating_sub(u64::from(cfc_port))
                                    as u8;
                                if cfc_n != 0 {
                                    w13_pci.data_reads += 1;
                                    let (pci_slot, off) = w11_cfg_decode(&w11_cf8, cfc_port);
                                    let w = match pci_slot {
                                        0 if w11_present => {
                                            w13_pci.blk += 1;
                                            w14_blk.cfg_rd += 1;
                                            w17_blk.cfr += 1;
                                            let w = w11_cfg_read(
                                                &mut w11_blk,
                                                off,
                                                cfc_n,
                                                w11_bar3_shadow,
                                                w11_bar3_written,
                                                w11_bar3_probe,
                                            );
                                            w17_cfg_trace(
                                                &mut w17_blk,
                                                "blk",
                                                false,
                                                off,
                                                cfc_n,
                                                w,
                                            );
                                            w
                                        }
                                        1 if w12_present => {
                                            w13_pci.net += 1;
                                            w14_net.cfg_rd += 1;
                                            w15_cen.cfr += 1;
                                            let w = w12_cfg_read(
                                                &W12PciDev::Net(&mut w12_net),
                                                off,
                                                cfc_n,
                                                w12_bar3_shadow,
                                                w12_bar3_written,
                                                w12_bar3_probe,
                                            );
                                            w15_cfg_trace(
                                                &mut *w15_cen, false, off, cfc_n, w,
                                            );
                                            w
                                        }
                                        2 => {
                                            w13_pci.host += 1;
                                            match w13_host.cfg_read(off, cfc_n) {
                                                Ok(w) => u64::from(w),
                                                Err(_) => {
                                                    w13_pci.malformed += 1;
                                                    con::bus_in_default(u64::from(cfc_n))
                                                }
                                            }
                                        }
                                        3 if w13_present => {
                                            w13_pci.rng += 1;
                                            w14_rng.cfg_rd += 1;
                                            w17_rng.cfr += 1;
                                            let w = w12_cfg_read(
                                                &W12PciDev::Rng(&mut w13_rng),
                                                off,
                                                cfc_n,
                                                w13_bar3_shadow,
                                                w13_bar3_written,
                                                w13_bar3_probe,
                                            );
                                            w17_cfg_trace(
                                                &mut w17_rng,
                                                "rng",
                                                false,
                                                off,
                                                cfc_n,
                                                w,
                                            );
                                            w
                                        }
                                        #[cfg(feature = "w22-virtio-console")]
                                        4 if w22_present => {
                                            w13_pci.con += 1;
                                            w14_con.cfg_rd += 1;
                                            w22_io.cfr += 1;
                                            let w = w12_cfg_read(
                                                &W12PciDev::Con(&mut *w22_con),
                                                off,
                                                cfc_n,
                                                w22_bar3_shadow,
                                                w22_bar3_written,
                                                w22_bar3_probe,
                                            );
                                            w17_cfg_trace(&mut w22_io, "con", false, off, cfc_n, w);
                                            w
                                        }
                                        _ => {
                                            if w11_cf8.enabled() {
                                                w13_pci.absent += 1;
                                            } else {
                                                w13_pci.disabled += 1;
                                            }
                                            con::bus_in_default(u64::from(cfc_n))
                                        }
                                    };
                                    v |= w << (u64::from(lanes) * 8);
                                    lanes += cfc_n;
                                }
                                // Lanes past 0xCFF (a straddling
                                // access) read the dead-bus fill —
                                // one 0xFF byte per dead lane.
                                let dead_n = size.saturating_sub(lanes);
                                if dead_n != 0 {
                                    let fill = if dead_n >= 8 {
                                        u64::MAX
                                    } else {
                                        (1u64 << (u32::from(dead_n) * 8)) - 1
                                    };
                                    v |= fill.checked_shl(u32::from(lanes) * 8).unwrap_or(0);
                                }
                                v
                            } else {
                                // Device I/O BARs — each model's own
                                // 256-byte window; the first hit owns
                                // the port, else the read is dead-bus.
                                let blk_hit = w11_present && {
                                    let iob = w11_blk.transport().io_bar_base();
                                    iob != 0
                                        && u64::from(port).wrapping_sub(u64::from(iob))
                                            < 0x100
                                };
                                let net_hit = !blk_hit && w12_present && {
                                    let iob = w12_net.transport().io_bar_base();
                                    iob != 0
                                        && u64::from(port).wrapping_sub(u64::from(iob))
                                            < 0x100
                                };
                                let rng_hit = !blk_hit && !net_hit && w13_present && {
                                    let iob = w13_rng.transport().io_bar_base();
                                    iob != 0
                                        && u64::from(port).wrapping_sub(u64::from(iob))
                                            < 0x100
                                };
                                #[cfg(feature = "w22-virtio-console")]
                                let con_hit = !blk_hit && !net_hit && !rng_hit && w22_present && {
                                    let iob = w22_con.transport().io_bar_base();
                                    iob != 0
                                        && u64::from(port).wrapping_sub(u64::from(iob))
                                            < 0x100
                                };
                                if blk_hit {
                                    let rv = match w11_blk.io_read(
                                        port,
                                        con::io_size(p0) as u8,
                                    ) {
                                        Ok(v) => u64::from(v),
                                        Err(e) => {
                                            if w11_svc_log < 16 {
                                                w11_svc_log += 1;
                                                print("[vmm_smoke] w11 io_read err ");
                                                print_hex(u64::from(port));
                                                print("\n");
                                            }
                                            let _ = e;
                                            con::bus_in_default(con::io_size(p0))
                                        }
                                    };
                                    w17_io(
                                        &mut w17_blk,
                                        "blk",
                                        false,
                                        u64::from(port).wrapping_sub(u64::from(
                                            w11_blk.transport().io_bar_base(),
                                        )),
                                        con::io_size(p0) as u8,
                                        rv,
                                    );
                                    rv
                                } else if net_hit {
                                    let rv = match w12_net.io_read(
                                        port,
                                        con::io_size(p0) as u8,
                                    ) {
                                        Ok(v) => u64::from(v),
                                        Err(e) => {
                                            if w12_svc_log < 16 {
                                                w12_svc_log += 1;
                                                print("[vmm_smoke] w12 io_read err ");
                                                print_hex(u64::from(port));
                                                print("\n");
                                            }
                                            let _ = e;
                                            con::bus_in_default(con::io_size(p0))
                                        }
                                    };
                                    w15_io(
                                        &mut *w15_cen,
                                        false,
                                        u64::from(port).wrapping_sub(u64::from(
                                            w12_net.transport().io_bar_base(),
                                        )),
                                        con::io_size(p0) as u8,
                                        rv,
                                    );
                                    rv
                                } else if rng_hit {
                                    let rv = match w13_rng.io_read(
                                        port,
                                        con::io_size(p0) as u8,
                                    ) {
                                        Ok(v) => u64::from(v),
                                        Err(e) => {
                                            if w13_svc_log < 16 {
                                                w13_svc_log += 1;
                                                print("[vmm_smoke] w13 io_read err ");
                                                print_hex(u64::from(port));
                                                print("\n");
                                            }
                                            let _ = e;
                                            con::bus_in_default(con::io_size(p0))
                                        }
                                    };
                                    w17_io(
                                        &mut w17_rng,
                                        "rng",
                                        false,
                                        u64::from(port).wrapping_sub(u64::from(
                                            w13_rng.transport().io_bar_base(),
                                        )),
                                        con::io_size(p0) as u8,
                                        rv,
                                    );
                                    rv
                                } else {
                                    // W22: the console I/O BAR read
                                    // sits inside the dead-bus else
                                    // (an `else if` arm cannot carry
                                    // the feature gate).
                                    #[cfg(feature = "w22-virtio-console")]
                                    if con_hit {
                                        let rv = match w22_con.io_read(
                                            port,
                                            con::io_size(p0) as u8,
                                        ) {
                                            Ok(v) => u64::from(v),
                                            Err(e) => {
                                                if w22_svc_log < 16 {
                                                    w22_svc_log += 1;
                                                    print("[vmm_smoke] w22 io_read err ");
                                                    print_hex(u64::from(port));
                                                    print("\n");
                                                }
                                                let _ = e;
                                                con::bus_in_default(con::io_size(p0))
                                            }
                                        };
                                        w17_io(
                                            &mut w22_io,
                                            "con",
                                            false,
                                            u64::from(port).wrapping_sub(u64::from(
                                                w22_con.transport().io_bar_base(),
                                            )),
                                            con::io_size(p0) as u8,
                                            rv,
                                        );
                                        rv
                                    } else {
                                        con::bus_in_default(con::io_size(p0))
                                    }
                                    #[cfg(not(feature = "w22-virtio-console"))]
                                    con::bus_in_default(con::io_size(p0))
                                }
                            };
                            if vcpu_reg_write(vcpu_cptr, VCPU_REG_RAX, v).is_err() {
                                print("[vmm_smoke] w4 in-reply write failed\n");
                                break;
                            }
                        }
                        // W25 (acpi-poweroff): an S5 door write on
                        // this exit commits the park -- on silicon
                        // the SLP_TYP=5 + SLP_EN write powers the
                        // machine off mid-instruction, so the leg
                        // stops re-entering the vCPU and falls to
                        // the teardown census instead of letting
                        // the guest's post-door stall poll
                        // WAKE_STS into an unbounded halt storm.
                        if w25_s5_exits != u64::MAX {
                            break;
                        }
                    }
                    VCPU_RUN_EXIT_CPUID => {
                        let leaf = con::cpuid_leaf(p0);
                        let sub = con::cpuid_subleaf(p0);
                        #[cfg(not(feature = "ext-smp-ipi"))]
                        let (a, b, cx, d) = con::cpuid_result(leaf, sub);
                        #[cfg(feature = "ext-smp-ipi")]
                        let (a, b, cx, d) = crate::boot::smp::cpuid(0, leaf, sub);
                        let ok = vcpu_reg_write(vcpu_cptr, VCPU_REG_RAX, a).is_ok()
                            && vcpu_reg_write(vcpu_cptr, VCPU_REG_RBX, b).is_ok()
                            && vcpu_reg_write(vcpu_cptr, VCPU_REG_RCX, cx).is_ok()
                            && vcpu_reg_write(vcpu_cptr, VCPU_REG_RDX, d).is_ok();
                        if !ok {
                            print("[vmm_smoke] w4 cpuid reply failed\n");
                            break;
                        }
                    }
                    VCPU_RUN_EXIT_MSR => {
                        let msr = con::msr_index(p0);
                        // W8 (sparse-init-null): name the park bound —
                        // the MSR census maps which registers the guest
                        // pokes immediately before `native_halt`.
                        print("[vmm_smoke] w8 msr ");
                        print(if con::msr_is_write(p0) { "w" } else { "r" });
                        print_hex(u64::from(msr));
                        if con::msr_is_write(p0) {
                            print("=");
                            print_hex(p1);
                        }
                        print("\n");
                        if con::msr_is_write(p0) {
                            match con::msr_write_kind(msr) {
                                con::MsrWrite::Efer => {
                                    // Union (corr-w8-sparse-init-null
                                    // + corr-w7-linux-guest-init):
                                    // forward the door write again —
                                    // the swallow existed because a
                                    // verbatim authored EFER wedged
                                    // nested entry at the CR0.PG
                                    // commit, but under the unioned
                                    // `sreg_effective` compose the VMX
                                    // layer strips LMA off the door
                                    // word and re-derives it from
                                    // authored LME && landed CR0.PG,
                                    // so the forward is now safe AND
                                    // lands the authored SCE/LME/NXE
                                    // the swallow dropped. The shadow
                                    // stays so `rdmsr` replies see the
                                    // authored word.
                                    // W21 (efer-door): only legal
                                    // operands arrive here -- the
                                    // vmxrun fold already refused a
                                    // reserved-bit/LME-under-PG write
                                    // with #GP(0) before this MSR
                                    // exit was reported, so the door
                                    // forward stays verbatim.
                                    efer = p1;
                                    w21_efer_writes += 1;
                                    if vcpu_sreg_write(vcpu_cptr, VCPU_SREG_EFER, p1).is_err() {
                                        print("[vmm_smoke] w8 efer write failed\n");
                                        break;
                                    }
                                    // W15 (syscall-delivery): the
                                    // moment the authored EFER arms
                                    // SCE -- syscall becomes
                                    // architecturally live for the
                                    // guest on the next entry.
                                    if p1 & 1 != 0 && !w15_efer_sce_seen {
                                        w15_efer_sce_seen = true;
                                        print("[vmm_smoke] w15 efer sce armed exits=");
                                        print_u64(exits);
                                        print("\n");
                                    }
                                }
                                con::MsrWrite::FsBase => {
                                    fs_base = p1;
                                    let _ =
                                        vcpu_sreg_write(vcpu_cptr, VCPU_SREG_FS_BASE, p1);
                                }
                                con::MsrWrite::GsBase => {
                                    gs_base = p1;
                                    let _ =
                                        vcpu_sreg_write(vcpu_cptr, VCPU_SREG_GS_BASE, p1);
                                }
                                con::MsrWrite::Unsupported => {
                                    unsupported_msr += 1;
                                    if unsupported_msr <= 4 {
                                        print("[vmm_smoke] w4 msr write unsupported ");
                                        print_hex(u64::from(msr));
                                        print("=");
                                        print_hex(p1);
                                        print("\n");
                                    }
                                }
                                con::MsrWrite::Apic => {
                                    // W10: the x2APIC window —
                                    // register-file write (APIC_BASE
                                    // enable bits, LVTT arm, TMICT,
                                    // DCR, SVR, EOI, ICR shadow…).
                                    lapic.write(msr, p1);
                                }
                                con::MsrWrite::Swallow => {}
                            }
                        } else {
                            let v = match con::msr_read_kind(msr) {
                                con::MsrWrite::Efer => efer,
                                con::MsrWrite::FsBase => fs_base,
                                con::MsrWrite::GsBase => gs_base,
                                con::MsrWrite::Apic => lapic.read(msr),
                                _ => 0,
                            };
                            if vcpu_reg_write(vcpu_cptr, VCPU_REG_RAX, v & 0xffff_ffff).is_err() {
                                break;
                            }
                            // rdmsr lands EDX:EAX -- the reply writes
                            // the pair, not just the low half: RAX
                            // takes v's low dword and RDX the high
                            // dword (the door's own model returns
                            // 64-bit values on this path -- the ICR
                            // pair, TSCD, apic_base, the fs/gs base
                            // shadows -- so zeroing RDX would
                            // truncate them; unmodeled MSRs still
                            // read EDX=0). The stale-RDX fix stands
                            // under the pair shape: a caller that
                            // probes an unmodeled MSR (`rdmsrq_safe`)
                            // used to read the guest's pre-exit RDX
                            // as the high dword, so a benign-zero
                            // answer became a garbage 64-bit value --
                            // the guest's uncore discovery parsed
                            // `base = stale_rdx << 32` as a phys and
                            // WARNed inside __ioremap_caller forever.
                            if vcpu_reg_write(vcpu_cptr, VCPU_REG_RDX, v >> 32).is_err() {
                                break;
                            }
                        }
                    }
                    VCPU_RUN_EXIT_EPT_VIOLATION | VCPU_RUN_EXIT_NPF => {
                        // W11 (hpet-ioapic): the device windows are
                        // never mapped, so every guest MMIO access
                        // lands here before the generic repeat census.
                        // A serviced access = progress (the repeat
                        // census resets; the tail streak logic still
                        // runs); an undecoded one falls through to the
                        // repeat bound.
                        let mmio_win = (ioapic_guest::IOAPIC_GPA
                            ..ioapic_guest::IOAPIC_GPA + ioapic_guest::IOAPIC_WINDOW)
                            .contains(&p0)
                            || (hpet::HPET_GPA..hpet::HPET_GPA + hpet::HPET_WINDOW)
                                .contains(&p0);
                        let mmio_win = mmio_win
                            || (cfg!(feature = "ext-smp-ipi")
                                && (con::LAPIC_STUB_GPA..con::LAPIC_STUB_GPA + 4096).contains(&p0));
                        let mut serviced = false;
                        if mmio_win {
                            serviced = w11_mmio_service(
                                &gmap,
                                vcpu_cptr,
                                p0,
                                &mut hpet,
                                &mut ioapic,
                                &mut lapic,
                                &mut w11_mmio_logs,
                                &mut w11_undecoded,
                                &mut w15_hpet_log,
                            );
                            if serviced {
                                ept_repeat_gpa = u64::MAX;
                                ept_repeat = 0;
                            }
                        }
                        if !mmio_win && trap_armed && (p0 & !0xFFF) == W9_TRAP_GPA {
                            if trap_logs < 160 {
                                trap_logs += 1;
                                print("[vmm_smoke] w9 trap wrip=");
                                if let Ok(wrip) =
                                    vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP)
                                {
                                    print_hex(wrip);
                                } else {
                                    print("<unread>");
                                }
                                print(" gpa=");
                                print_hex(p0);
                                print("\n");
                            }
                            if gmem_unmap(gmem_cptr, W9_TRAP_GPA).is_err()
                                || gmem_map(
                                    gmem_cptr,
                                    trap_frame,
                                    W9_TRAP_GPA,
                                    GMAP_PERM_READ
                                        | GMAP_PERM_WRITE
                                        | GMAP_PERM_EXEC,
                                )
                                .is_err()
                            {
                                print("[vmm_smoke] w9 trap flip failed\n");
                                trap_armed = false;
                            }
                            trap_through = true;
                            continue;
                        }
                        // W11 (virtio-blk): the notify BAR's page —
                        // the doorbell write cannot retire unmapped
                        // (the exit does not advance RIP), so the
                        // page is gmem-mapped lazily on first use and
                        // the requestq is serviced right after. A
                        // failed map is a bounded named bound, never
                        // an infinite NPF loop.
                        let nb = if w11_present {
                            w11_blk.transport().notify_bar_base()
                        } else {
                            0
                        };
                        if w11_present && nb != 0 && (p0 & !0xFFF) == nb {
                            if w11_notify_gpa != nb {
                                if cur.frame(slot)
                                    && gmem_map(
                                        gmem_cptr,
                                        slot,
                                        nb,
                                        GMAP_PERM_READ | GMAP_PERM_WRITE,
                                    )
                                    .is_ok()
                                {
                                    w11_notify_gpa = nb;
                                    slot += 1;
                                    w14_cen.maps += 1;
                                    print("[vmm_smoke] w11 notify page gmem gpa=");
                                    print_hex(nb);
                                    print("\n");
                                } else {
                                    if w11_notify_log < 8 {
                                        w11_notify_log += 1;
                                        print("[vmm_smoke] w11 notify map failed gpa=");
                                        print_hex(nb);
                                        print("\n");
                                    }
                                    if w11_notify_log >= 8 {
                                        print("[vmm_smoke] w11 notify map bound\n");
                                        break;
                                    }
                                    continue;
                                }
                            }
                            w14_cen.bell += 1;
                            w17_blk.bell += 1;
                            w11_service(
                                &mut w11_blk,
                                &mut w11_disk,
                                &mut w11_scratch,
                                w11_win_len,
                                &mut lapic,
                                &mut w14_blk,
                                &mut w11_svc_log,
                                &mut w14_cen,
                            );
                            continue;
                        }
                        // The guest-visible BAR3 page: armed bases are
                        // gmem-mapped eagerly at write time, so a hit
                        // here means the eager map failed (the named
                        // bound) — same anti-loop guard as notify.
                        if w11_present
                            && w11_bar3_gpa != 0
                            && (p0 & !0xFFF) == w11_bar3_gpa
                        {
                            if w11_bar3_log < 8 {
                                w11_bar3_log += 1;
                                print("[vmm_smoke] w11 bar3 npf gpa=");
                                print_hex(p0);
                                print(" (eager map failed)\n");
                            }
                            if w11_bar3_log >= 8 {
                                print("[vmm_smoke] w11 bar3 npf bound\n");
                                break;
                            }
                            continue;
                        }
                        // W12 (virtio-net): the notify BAR's doorbell
                        // pages — two NOTIFY_MULTIPLIER-strided pages
                        // (rxq then txq), each gmem-mapped lazily on
                        // first NPF like blk's. A hit on the txq's
                        // page drains the transmitq; a hit on the
                        // rxq's routes the model's `service_rx` —
                        // the kick means "buffers posted", so the
                        // unconfigured-queue routed check and a real
                        // backend's fill path must run from the
                        // hardware arm; under `W12Wire` the service
                        // yields idle and buffers stay held.
                        let nb2 = if w12_present {
                            w12_net.transport().notify_bar_base()
                        } else {
                            0
                        };
                        if w12_present
                            && nb2 != 0
                            && (p0 & !0xFFF).wrapping_sub(nb2) < W12_NOTIFY_LEN
                        {
                            let page = p0 & !0xFFF;
                            if w12_notify_base != nb2 {
                                w12_notify_base = nb2;
                                w12_notify_map = 0;
                            }
                            // W19: every doorbell-page NPF counts —
                            // the arm fault plus each post-arm kick,
                            // so the kick census is complete even
                            // before the queue is configured.
                            w15_cen.npf += 1;
                            let page_bit = 1u64 << ((page - nb2) >> 12);
                            if w12_notify_map & page_bit == 0 {
                                if cur.frame(slot)
                                    && gmem_map(
                                        gmem_cptr,
                                        slot,
                                        page,
                                        GMAP_PERM_READ | GMAP_PERM_WRITE,
                                    )
                                    .is_ok()
                                {
                                    w12_notify_map |= page_bit;
                                    slot += 1;
                                    print("[vmm_smoke] w12 notify page gmem gpa=");
                                    print_hex(page);
                                    print("\n");
                                } else {
                                    if w12_notify_log < 8 {
                                        w12_notify_log += 1;
                                        print("[vmm_smoke] w12 notify map failed gpa=");
                                        print_hex(page);
                                        print("\n");
                                    }
                                    if w12_notify_log >= 8 {
                                        print("[vmm_smoke] w12 notify map bound\n");
                                        break;
                                    }
                                    continue;
                                }
                            }
                            if page == nb2 + 0x1000 {
                                w15_cen.txk += 1;
                                // W19: the kick lands verbatim —
                                // queue + gpa, bounded like the
                                // service prints.
                                if w12_svc_log < 16 {
                                    w12_svc_log += 1;
                                    print("[vmm_smoke] w19 bell q=1 gpa=");
                                    print_hex(page);
                                    print("\n");
                                }
                                w12_service(
                                    &mut w12_net,
                                    w12_wire,
                                    &mut w12_scratch,
                                    w11_win_len,
                                    &mut lapic,
                                    &mut w14_net,
                                    &mut w12_svc_log,
                                    &mut *w15_cen,
                                );
                            } else {
                                // page == nb2 — the rxq doorbell:
                                // the kick posts buffers AND arms
                                // the wire's serve path (the NIC's
                                // receive path is up); W21 stages
                                // nothing here — answers wait for
                                // observed solicitations.
                                w15_cen.rxk += 1;
                                if w12_svc_log < 16 {
                                    w12_svc_log += 1;
                                    print("[vmm_smoke] w19 bell q=0 gpa=");
                                    print_hex(page);
                                    print("\n");
                                }
                                w12_wire.rx_armed = true;
                                w12_service_rx(
                                    &mut w12_net,
                                    w12_wire,
                                    &mut w12_scratch,
                                    w11_win_len,
                                    &mut lapic,
                                    &mut w14_net,
                                    &mut w12_svc_log,
                                    &mut *w15_cen,
                                );
                            }
                            continue;
                        }
                        // Same dead-arm bound as blk's BAR3 NPF guard —
                        // named in the ADR, unreachable by construction.
                        if w12_present
                            && w12_bar3_gpa != 0
                            && (p0 & !0xFFF) == w12_bar3_gpa
                        {
                            if w12_bar3_log < 8 {
                                w12_bar3_log += 1;
                                print("[vmm_smoke] w12 bar3 npf gpa=");
                                print_hex(p0);
                                print(" (eager map failed)\n");
                            }
                            if w12_bar3_log >= 8 {
                                print("[vmm_smoke] w12 bar3 npf bound\n");
                                break;
                            }
                            continue;
                        }
                        // W13 (virtio-rng): the notify BAR's page -- one
                        // doorbell (the single requestq), gmem-mapped
                        // lazily on first NPF, blk's single-cursor
                        // scheme, same bounded map-failure bound. The
                        // doorbell drains the requestq right after.
                        let nb3 = if w13_present {
                            w13_rng.transport().notify_bar_base()
                        } else {
                            0
                        };
                        if w13_present && nb3 != 0 && (p0 & !0xFFF) == nb3 {
                            if w13_notify_gpa != nb3 {
                                if cur.frame(slot)
                                    && gmem_map(
                                        gmem_cptr,
                                        slot,
                                        nb3,
                                        GMAP_PERM_READ | GMAP_PERM_WRITE,
                                    )
                                    .is_ok()
                                {
                                    w13_notify_gpa = nb3;
                                    slot += 1;
                                    print("[vmm_smoke] w13 notify page gmem gpa=");
                                    print_hex(nb3);
                                    print("\n");
                                } else {
                                    if w13_notify_log < 8 {
                                        w13_notify_log += 1;
                                        print("[vmm_smoke] w13 notify map failed gpa=");
                                        print_hex(nb3);
                                        print("\n");
                                    }
                                    if w13_notify_log >= 8 {
                                        print("[vmm_smoke] w13 notify map bound\n");
                                        break;
                                    }
                                    continue;
                                }
                            }
                            w17_rng.bell += 1;
                            w13_service(
                                &mut w13_rng,
                                &mut w13_entropy,
                                &mut w13_scratch,
                                w11_win_len,
                                &mut lapic,
                                &mut w14_rng,
                                &mut w13_svc_log,
                                &mut w19_rng_req,
                            );
                            continue;
                        }
                        // Same dead-arm bound as blk/net's BAR3 NPF
                        // guard -- named in the ADR, unreachable by
                        // construction.
                        if w13_present
                            && w13_bar3_gpa != 0
                            && (p0 & !0xFFF) == w13_bar3_gpa
                        {
                            if w13_bar3_log < 8 {
                                w13_bar3_log += 1;
                                print("[vmm_smoke] w13 bar3 npf gpa=");
                                print_hex(p0);
                                print(" (eager map failed)\n");
                            }
                            if w13_bar3_log >= 8 {
                                print("[vmm_smoke] w13 bar3 npf bound\n");
                                break;
                            }
                            continue;
                        }
                        // W22 (virtio-console): the console notify
                        // BAR's doorbell pages -- two
                        // NOTIFY_MULTIPLIER-strided pages (receiveq
                        // then transmitq), net's lazy bitmask scheme
                        // verbatim. A txq-page kick drains the
                        // transmitq to the hvc0 door; an rxq-page
                        // kick means "buffers posted" and re-serves
                        // staged input.
                        #[cfg(feature = "w22-virtio-console")]
                        {
                            let nb4 = if w22_present {
                                w22_con.transport().notify_bar_base()
                            } else {
                                0
                            };
                            if w22_present
                                && nb4 != 0
                                && (p0 & !0xFFF).wrapping_sub(nb4) < W22_NOTIFY_LEN
                            {
                                let page = p0 & !0xFFF;
                                if w22_notify_base != nb4 {
                                    w22_notify_base = nb4;
                                    w22_notify_map = 0;
                                }
                                w22_led.bell += 1;
                                let page_bit = 1u64 << ((page - nb4) >> 12);
                                if w22_notify_map & page_bit == 0 {
                                    if cur.frame(slot)
                                        && gmem_map(
                                            gmem_cptr,
                                            slot,
                                            page,
                                            GMAP_PERM_READ | GMAP_PERM_WRITE,
                                        )
                                        .is_ok()
                                    {
                                        w22_notify_map |= page_bit;
                                        slot += 1;
                                        print("[vmm_smoke] w22 notify page gmem gpa=");
                                        print_hex(page);
                                        print("\n");
                                    } else {
                                        if w22_notify_log < 8 {
                                            w22_notify_log += 1;
                                            print("[vmm_smoke] w22 notify map failed gpa=");
                                            print_hex(page);
                                            print("\n");
                                        }
                                        if w22_notify_log >= 8 {
                                            print("[vmm_smoke] w22 notify map bound\n");
                                            break;
                                        }
                                        continue;
                                    }
                                }
                                if page == nb4 + 0x1000 {
                                    w22_led.txk += 1;
                                    if w22_svc_log < 16 {
                                        w22_svc_log += 1;
                                        print("[vmm_smoke] w22 bell q=1 gpa=");
                                        print_hex(page);
                                        print("\n");
                                    }
                                    w22_service_tx(
                                        w22_con,
                                        &mut w22_sink,
                                        &mut w22_scratch,
                                        w11_win_len,
                                        &mut lapic,
                                        &mut w14_con,
                                        &mut w22_svc_log,
                                        &mut w22_led,
                                    );
                                } else {
                                    // page == nb4 -- the receiveq
                                    // doorbell: buffers posted.
                                    w22_led.rxk += 1;
                                    if w22_svc_log < 16 {
                                        w22_svc_log += 1;
                                        print("[vmm_smoke] w22 bell q=0 gpa=");
                                        print_hex(page);
                                        print("\n");
                                    }
                                    w22_service_rx(
                                        w22_con,
                                        &mut w22_scratch,
                                        w11_win_len,
                                        &mut lapic,
                                        &mut w14_con,
                                        &mut w22_svc_log,
                                        &mut w22_led,
                                    );
                                }
                                // W25 (guest-shell): a doorbell may
                                // have just landed the session's
                                // trigger text -- feed on the same
                                // observed-wire keying.
                                w25_sh_step(&mut w25_sh_feed, w22_con, &w22_sink);
                                continue;
                            }
                            // Same dead-arm bound as the siblings'
                            // BAR3 NPF guards -- unreachable by
                            // construction.
                            if w22_present && w22_bar3_gpa != 0 && (p0 & !0xFFF) == w22_bar3_gpa {
                                if w22_bar3_log < 8 {
                                    w22_bar3_log += 1;
                                    print("[vmm_smoke] w22 bar3 npf gpa=");
                                    print_hex(p0);
                                    print(" (eager map failed)\n");
                                }
                                if w22_bar3_log >= 8 {
                                    print("[vmm_smoke] w22 bar3 npf bound\n");
                                    break;
                                }
                                continue;
                            }
                        }
                        if !serviced {
                            if p0 != ept_repeat_gpa {
                                ept_repeat_gpa = p0;
                                ept_repeat = 0;
                                if ept_logged < con::MAX_EPT_LOG {
                                    ept_logged += 1;
                                    print("[vmm_smoke] w4 ept violation gpa=");
                                    print_hex(p0);
                                    print("\n");
                                }
                            } else {
                                ept_repeat += 1;
                                if ept_repeat > 1024 {
                                    print("[vmm_smoke] w4 ept repeat bound gpa=");
                                    print_hex(p0);
                                    print("\n");
                                    break;
                                }
                            }
                        }
                    }
                    VCPU_RUN_EXIT_HALT | VCPU_RUN_EXIT_PAUSE => {
                        // W9 (native-halt-console): the first halt
                        // dumps the guest-side park picture (IF, IDT,
                        // stack); the run then resumes — a caller that
                        // loops back to the same halt rip with no
                        // intervening exit class is the bound; any
                        // other exit in between means the guest is
                        // still doing work.
                        if !halt_dumped {
                            halt_dumped = true;
                            print("[vmm_smoke] w4 guest halt after exits=");
                            print_u64(exits);
                            print("\n");
                            // W13: the pci census lands BEFORE the
                            // halt census -- `w9_halt_census`
                            // overflows the domain stack at this
                            // bound and the mechanism evidence must
                            // reach the log first.
                            w13_pci_census(
                                &w13_pci,
                                w13_host.ro_writes(),
                                w13_host.malformed(),
                            );
                            w14_census_print(w11_present, &w11_blk, &w14_cen);
                            if w11_present {
                                w15_blk_bind_print(&w11_blk, &w15_blk_bind);
                            }
                            // W15: the net-bind ledger lands with
                            // the pci/blk census — ahead of the
                            // stack bound the halt census carries.
                            w15net_done(&w12_net, w12_wire, w15_cen, &w14_net);
                            w17io_done("blk", &w17_blk);
                            w17io_done("rng", &w17_rng);
                            #[cfg(feature = "w22-virtio-console")]
                            {
                                w22con_done(w22_present, w22_con, &w22_sink, &w22_led);
                                w24hvc0_done(w24_hvc0in);
                                w25sh_done(&w25_sh_feed);
                                w17io_done("con", &w22_io);
                            }
                            w9_halt_census(&gmap, vcpu_cptr);
                            // W14: the echo ledger on the park path
                            // -- a guest halted before the census
                            // block still reports what the RX leg
                            // reached.
                            w14_echo_census(
                                &uart_rx,
                                w13_injects,
                                w14_tx_echo,
                                w14_rx_lines,
                                w14_init_seen,
                            );
                            // W20: the shell round-trip ledger on
                            // the same park waypoint -- a shell
                            // spawned then parked still reports
                            // what the probe reached.
                            w20_census_print(
                                w20_scq,
                                w20_script_off,
                                W20_SCRIPT.len(),
                                w20_rx_lines,
                                w20_prompt,
                                w20_ier_log,
                                &w20_urd,
                                &w20_uwd,
                                &w21_comx,
                                w21_rte4_unmasks,
                                w21_rte4_masked_prev,
                            );
                        }
                        halt_streak += 1;
                        if halt_streak >= 48 {
                            print("[vmm_smoke] w9 halt loop bound: ");
                            print_u64(halt_streak);
                            print(" consecutive halt-class exits\n");
                            // W15 (init-runs): pid-1's park state at
                            // the bound -- the blocked stack names
                            // the site; the stack-top pt_regs carries
                            // the userspace verdict either way.
                            w15_pid1_census(&gmap, vcpu_cptr);
                            // W16 (pf-delivery): the buildroot
                            // payload's own anchors -- the Alpine
                            // probe above resolves garbage under
                            // this image; this walk names every
                            // task plus the blocked chains.
                            w16_task_census(&gmap, vcpu_cptr);
                            // W18 (syscall-census): the parked
                            // frames at the halt bound -- the same
                            // verbatim (nr, rip, args) set the
                            // post-userspace bound prints.
                            w18_frame_walk(&gmap, vcpu_cptr);
                            w18_slots_live(&w18.slots, w18.slot_n);
                            // W15 (exception-delivery): the tick
                            // sources at the park -- a hlt-idle
                            // guest starved of jiffies names which
                            // clock the guest armed and our model
                            // never fired (lvtt/svr/tmict/tmcct,
                            // ch0, hpet/rtc program, rte dump).
                            w10_lapic_dump(&gmap, &lapic, &pit2);
                            w15_tick_census(&pit, &rtc, &hpet, &ioapic);
                            w15_lapic_stub_scan(&gmap);
                            // corr-w15-exception-delivery
                            // (F-W15ED-REV-4): name the
                            // unhandled-vector class the ioapic
                            // ledger missed -- the removed
                            // W9-cadence vec30 door (guest
                            // `No irq handler for 0.48`;
                            // `delivered` tallies only the rte2
                            // out-latch route). W23 (irq-storm):
                            // the fabricating arm is gone, so
                            // this census is a tripwire that
                            // must print n=0.
                            print("[vmm_smoke] w15 tick w9inj vec=0x30 n=");
                            print_u64(w15_vec30_injects);
                            print("\n");
                            break;
                        }
                        // W15 (halt-wake): a HLTed vCPU makes no
                        // exits -- the exit-debited model freezes
                        // dead until it makes one, so resuming
                        // blindly just burns the loop bound (the
                        // sti;hlt idle pair re-halts a few insns
                        // later, an interrupt wait never serviced).
                        // Park in-model instead: the parked leg
                        // debits the same service quantum each poll,
                        // and the loop leaves only when a
                        // deliverable vector exists -- an NMI-class
                        // latch at any RFLAGS.IF, or any pending
                        // external vector while IF=1 (HLT wakes on
                        // INTR or NMI; with IF=0 only an NMI can
                        // wake it). The staged vector enters with
                        // the next vcpu_run: the guest resumes into
                        // its handler, the way a halted core
                        // completes hlt on silicon. PAUSE exits keep
                        // the old resume -- a pause spin is a hint,
                        // not an interrupt wait.
                        if exit == VCPU_RUN_EXIT_HALT {
                            w15_halt_entries += 1;
                            if w15_halt_entries == 1 {
                                // The park dump answers the wake
                                // question verbatim -- which sources
                                // the guest armed (LVTT/SVR, the pit2
                                // channels, the page registers) at
                                // the moment it halted.
                                w10_lapic_dump(&gmap, &lapic, &pit2);
                                // W17: the producer-absence side of
                                // the same park -- the ioapic lines
                                // the guest armed for its missing
                                // producer, and every blocked task's
                                // stack naming its sleep site.
                                w17_halt_probe(&gmap, vcpu_cptr, &ioapic);
                                w15_halt_probe_pending = false;
                            } else if w15_halt_probe_pending
                                && exits.wrapping_sub(w17r_gen_exits) >= 12_000
                            {
                                // W21 (cf9-reset): the same dump on
                                // a late park of a post-reset
                                // generation -- if the fresh boot
                                // stalls mid-init, its blocked-task
                                // walk names the sleep site the boot
                                // died waiting on.
                                w15_halt_probe_pending = false;
                                w10_lapic_dump(&gmap, &lapic, &pit2);
                                w17_halt_probe(&gmap, vcpu_cptr, &ioapic);
                                // W21 (cf9-reset): each transport's
                                // BAR3 decode -- a gen-2 re-enum that
                                // re-orders the BAR3 pages silently
                                // aliases each device's msix table
                                // onto a sibling's writes.
                                print("[vmm_smoke] w21 bars blk=");
                                print_hex(w11_blk.transport().msix_bar_base());
                                print(" rng=");
                                print_hex(w13_rng.transport().msix_bar_base());
                                print(" net=");
                                print_hex(w12_net.transport().msix_bar_base());
                                print("\n");
                                w21_vecirq_dump(&gmap, vcpu_cptr);
                            }
                            // RFLAGS is frozen while the vCPU parks
                            // -- read it once for the whole loop.
                            let rf = vcpu_reg_read(vcpu_cptr, VCPU_REG_RFLAGS).unwrap_or(0);
                            let mut park = W15Park {
                                pit2: &mut pit2,
                                lapic: &mut lapic,
                                pit: &mut pit,
                                rtc: &mut rtc,
                                hpet: &mut hpet,
                                ioapic: &mut ioapic,
                                pic: &mut pic,
                                uart_rx: &mut uart_rx,
                                script: W13_SCRIPT,
                                script_queued: &mut w13_script_queued,
                                w13_script_off: &mut w13_script_off,
                                w14_script: W14_SCRIPT,
                                w14_script_off: &mut w14_script_off,
                                w15_script: W15_SCRIPT,
                                w15_script_off: &mut w15_script_off,
                                w17_script: W17_SCRIPT,
                                w17_script_off: &mut w17r_script_off,
                                w20_script: W20_SCRIPT,
                                w20_script_off: &mut w20_script_off,
                                w20_scq: &mut w20_scq,
                                w21_script: W21_DOOR_SCRIPTS
                                    [w21_phase.min(W21_DOOR_SCRIPTS.len() - 1)],
                                w21_script_off: &mut w21_script_off,
                                w24_script: W24_GEN_SCRIPTS[
                                    (w17r_commit as usize)
                                        .min(W24_GEN_SCRIPTS.len() - 1)
                                ],
                                w24_script_off: &mut w24_script_off,
                                w25fp_script: W25FP_GEN_SCRIPTS[
                                    (w17r_commit as usize)
                                        .min(W25FP_GEN_SCRIPTS.len() - 1)
                                ],
                                w25fp_script_off: &mut w25fp_script_off,
                                w25fp_stq: &mut w25fp_stq,
                                w25fm_script: W25FM_GEN_SCRIPTS[
                                    (w17r_commit as usize)
                                        .min(W25FM_GEN_SCRIPTS.len() - 1)
                                ],
                                w25fm_script_off: &mut w25fm_script_off,
                                w25fm_stq: &mut w25fm_stq,
                                first_user_rip: &w15_first_user_rip,
                                pit_edges: &mut w12_pit_edges,
                                rtc_fires: &mut w12_rtc_fires,
                                irq_asserts: &mut w13_irq_asserts,
                                tick_credit: &mut w16_tick_credit,
                                win_len: w11_win_len,
                                w11_present,
                                w12_present,
                                w13_present,
                                blk: &mut w11_blk,
                                disk: &mut w11_disk,
                                blk_scratch: &mut w11_scratch,
                                blk_msix: &mut w14_blk,
                                blk_log: &mut w11_svc_log,
                                blk_cen: &mut w14_cen,
                                blk_bind: &mut w15_blk_bind,
                                net: &mut w12_net,
                                wire: w12_wire,
                                net_scratch: &mut w12_scratch,
                                net_msix: &mut w14_net,
                                net_log: &mut w12_svc_log,
                                net_cen: &mut *w15_cen,
                                rng: &mut w13_rng,
                                entropy: &mut w13_entropy,
                                rng_scratch: &mut w13_scratch,
                                rng_msix: &mut w14_rng,
                                rng_log: &mut w13_svc_log,
                                rng_req: &mut w19_rng_req,
                                #[cfg(feature = "w22-virtio-console")]
                                con_present: w22_present,
                                #[cfg(feature = "w22-virtio-console")]
                                con: w22_con,
                                #[cfg(feature = "w22-virtio-console")]
                                con_sink: &mut w22_sink,
                                #[cfg(feature = "w22-virtio-console")]
                                con_scratch: &mut w22_scratch,
                                #[cfg(feature = "w22-virtio-console")]
                                con_msix: &mut w14_con,
                                #[cfg(feature = "w22-virtio-console")]
                                con_log: &mut w22_svc_log,
                                #[cfg(feature = "w22-virtio-console")]
                                con_led: &mut w22_led,
                                #[cfg(feature = "w22-virtio-console")]
                                con_feed: &mut w25_sh_feed,
                            };
                            let mut polls = 0u64;
                            let mut park_bound = false;
                            let park_t0_tsc = con::guest_tsc();
                            loop {
                                w15_park_service(&mut park);
                                polls += 1;
                                w15_park_polls += 1;
                                w25_spinbeat("park", polls);
                                // W24 (cpuhp-online): a parked
                                // vCPU's slice does not suspend its
                                // sibling's. The inject door stages
                                // every >=32 commit on EVERY
                                // populated vCPU and refuses while
                                // any staged slot is occupied; a
                                // bringup AP spinning IF=0 inside
                                // the cpuhp handshake reparks each
                                // staged ext-int it cannot take
                                // (the run arm's defer arm re-arms
                                // `staged_inject`), so the door
                                // stays latched behind a vector
                                // the sibling can never consume
                                // and the parked BSP's own wake
                                // dies at the door. Running the
                                // AP's slice each poll ages its
                                // parked head to the tail demote
                                // (~1 free window per 32 consume
                                // passes) and carries it through
                                // the handshake once the BSP-side
                                // SHOULD_ONLINE write lands.
                                #[cfg(feature = "ext-smp-ipi")]
                                {
                                    smp.step(
                                        &gmap,
                                        &mut *park.hpet,
                                        &mut *park.ioapic,
                                        vcpu_cptr,
                                        &mut *park.lapic,
                                    );
                                    w24_park_steps += 1;
                                    // An AP bound inside the park
                                    // slice ends the ledger here --
                                    // the main loop's `complete()`
                                    // check takes over the teardown.
                                    if smp.complete() {
                                        break;
                                    }
                                }
                                // W17 (producer-absence): a commit
                                // from this exit's own service pass
                                // fills the door's one slot -- the
                                // parked vCPU never re-enters while
                                // polling, so every fresh pick's
                                // inject refuses `slot occupied` and
                                // the staged vector (the armed
                                // producer the guest halted for,
                                // e.g. an LVTT deadline fire) cannot
                                // land. The occupant is itself the
                                // deliverable wake: resume so the
                                // entry drains it. Latched pending
                                // work stays latched for the pass
                                // after the drain.
                                // Sole in-flight check in this loop
                                // (corr-w17pa, F-W17PA-REV-2/4): the
                                // model-latch pick below cannot see
                                // a committed occupant -- the drain
                                // consumed the latch at commit -- so
                                // this arm owns resume + drain
                                // census + the progress reset. A
                                // second arm anywhere in the loop
                                // would shadow rather than
                                // double-resume (`w15_resume_pending`
                                // is an idempotent bool latch): keep
                                // exactly one. Door refusals census
                                // at the refusing
                                // `vm_inject_interrupt` callsites in
                                // the serviced-exit chain -- the
                                // park pick is not the refusal
                                // counter.
                                if w15_inj_in_flight {
                                    w15_slot_drains += 1;
                                    w15_resume_pending = true;
                                    halt_streak = 0;
                                    break;
                                }
                                // Deliverable pick -- the same
                                // priority order the serviced-exit
                                // chain drains: the NMI latch first
                                // (not IF-maskable), then under
                                // IF=1 the LVTT-due vector, the
                                // latched IPI, the resolved ioapic
                                // and pic vectors, then the armed
                                // pit0 leg -- its fire rides the
                                // same verdict gate (an unmasked
                                // RTE commits through the ioapic
                                // out-latch; a masked or filtered
                                // edge drops on the wire and picks
                                // none).
                                // W24 (cpuhp-online): same broadcast
                                // storm gate on the park path --
                                // NMI rides, BSP-bound sources park.
                                let ap_noisy = {
                                    #[cfg(feature = "ext-smp-ipi")]
                                    {
                                        smp.ap_broadcast_noisy()
                                    }
                                    #[cfg(not(feature = "ext-smp-ipi"))]
                                    {
                                        false
                                    }
                                };
                                let wake: Option<(u8, u8)> = if park.lapic.peek_nmi().is_some() {
                                    Some((2, 1))
                                } else if rf & 0x200 != 0
                                    && (!ap_noisy || park.lapic.pending_ipi().is_some())
                                {
                                    // W24: the `ipi` latch is never
                                    // storm-gated -- it carries the
                                    // AP's remote sends the BSP
                                    // must deliver to advance. The
                                    // recurring sources park under
                                    // the gate.
                                    if let Some(v) = park.lapic.pending_ipi() {
                                        Some((v, 3))
                                    } else if let Some(v) = park.lapic.peek_due() {
                                        Some((v, 2))
                                    } else if let Some((_, v)) = park.ioapic.peek_pending() {
                                        Some((v, 4))
                                    } else if let Some((_, v)) = park.pic.peek_pending() {
                                        Some((v, 5))
                                    } else if (park.pit2.irq0_due()
                                        || *park.tick_credit >= W9_IRQ_PERIOD)
                                        && !park.hpet.legacy_irq0_claimed()
                                        && !park.pit.irq0_claimed()
                                    {
                                        // W16 (intx-isr): the
                                        // cadence leg inside the
                                        // park -- the serviced
                                        // cadence cannot run while
                                        // the vCPU is halted, and
                                        // the guest-armed i8253
                                        // never fired in this boot,
                                        // so a starved IRQ0
                                        // producer is the whole
                                        // nohz-idle bound. The
                                        // credit keeps the same
                                        // 48-quantum period in
                                        // polls.
                                        if w16_fire_log < 16 {
                                            w16_fire_log += 1;
                                            print("[vmm_smoke] w16intx park fire pin=2 credit=");
                                            print_u64(*park.tick_credit);
                                            print(" @poll=");
                                            print_u64(polls);
                                            print("\n");
                                        }
                                        let fire_outcome =
                                            park.ioapic.assert_line(2);
                                        w23_fire_trace(
                                            &mut w23_fire_log,
                                            fire_outcome,
                                            park.ioapic.rte(2),
                                            exits,
                                        );
                                        let wake_outcome = match fire_outcome {
                                            ioapic_guest::IoOutcome::Inject { .. }
                                            | ioapic_guest::IoOutcome::DeliverNow { .. } => {
                                                w23_out[0] += 1;
                                                park.ioapic.peek_pending().map(|(_, v)| (v, 4))
                                            }
                                            // W23 (irq-storm): the
                                            // park twin of the
                                            // serviced arm -- a
                                            // masked edge drops on
                                            // the wire and must not
                                            // fabricate a 0x30 wake
                                            // for a halted guest
                                            // that never armed it
                                            // (the `0.48` storm's
                                            // second producer).
                                            ioapic_guest::IoOutcome::MaskedDrop {
                                                ..
                                            } => {
                                                w23_out[1] += 1;
                                                None
                                            }
                                            ioapic_guest::IoOutcome::PendLatch {
                                                ..
                                            } => {
                                                w23_out[2] += 1;
                                                None
                                            }
                                            _ => {
                                                w23_out[3] += 1;
                                                None
                                            }
                                        };
                                        // The ch0 pulse went on
                                        // the wire whatever the
                                        // RTE did -- consume it,
                                        // retire the period's
                                        // credit, and feed the
                                        // 8259 IR0 twin.
                                        let _ = park.pit2.take_irq0();
                                        *park.tick_credit = 0;
                                        // The same edge feeds
                                        // the PIC's IR0 -- the
                                        // twin-raise convention.
                                        park.pic.raise_line(pic::PIC_IRQ_PIT);
                                        wake_outcome
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                };
                                if let Some((vec, src)) = wake {
                                    // Same door, same
                                    // consume-after-commit rule --
                                    // peek picked the vector, the
                                    // latch is taken only behind a
                                    // committed inject.
                                    // corr-w16-intx-isr
                                    // (F-W16XI-REV-1): the door's
                                    // own refusal is the
                                    // occupancy read -- an
                                    // occupied staged_inject /
                                    // pending_vector slot returns
                                    // InjectOccupied; a refused
                                    // commit keeps every latched
                                    // source for the next poll.
                                    if vm_inject_interrupt(vm_cptr, vec).is_ok() {
                                        w15_inj_in_flight = true;
                                        w23_src[6] += 1;
                                        w23_inj_trace(
                                            &mut w23_inj_log, "wake", vec, exits,
                                        );
                                        match src {
                                            1 => {
                                                if park.lapic.nmi_from_msi() {
                                                    w14_msi_inj += 1;
                                                }
                                                let _ = park.lapic.take_nmi();
                                            }
                                            2 => {
                                                let _ = park.lapic.take_due();
                                                // A real tick
                                                // delivered -- the
                                                // synthetic cadence
                                                // stands down.
                                                *park.tick_credit = 0;
                                            }
                                            3 => {
                                                // Supersedes
                                                // `park.lapic.take_ipi()`
                                                // -- the producer
                                                // tag folds into
                                                // `w14_msi_inj`.
                                                let ipi = park.lapic.take_ipi_kind();
                                                if let Some((_, con::IpiSrc::Msi)) = ipi {
                                                    w14_msi_inj += 1;
                                                }
                                            }
                                            4 => {
                                                let take = park.ioapic.take_pending();
                                                w16_injects += 1;
                                                if let Some((p, _)) = take {
                                                    if p == pit::PIT_IRQ0_PIN {
                                                        *park.tick_credit = 0;
                                                    }
                                                }
                                            }
                                            5 => {
                                                let take = park.pic.take_pending();
                                                w16_injects += 1;
                                                if let Some((g, _)) = take {
                                                    if g == pic::PIC_IRQ_PIT {
                                                        *park.tick_credit = 0;
                                                    }
                                                }
                                            }
                                            _ => {
                                                park.pit2.take_irq0();
                                                // W23 (irq-storm):
                                                // src 6 was the
                                                // masked-RTE
                                                // vec30 fallback
                                                // -- unreachable
                                                // since the fire
                                                // no longer
                                                // fabricates it;
                                                // kept as a
                                                // tripwire so a
                                                // returning pick
                                                // still accounts.
                                                w16_vec30 += 1;
                                                *park.tick_credit = 0;
                                            }
                                        }
                                        w15_wake_deliveries += 1;
                                        #[cfg(feature = "ext-smp-ipi")]
                                        {
                                            w24_park_commits += 1;
                                        }
                                        w15_resume_pending = true;
                                        // A delivered wake is forward
                                        // progress -- same reset the
                                        // non-halt-exit reset carried.
                                        halt_streak = 0;
                                        if w15_wake_log < 16 {
                                            w15_wake_log += 1;
                                            print("[vmm_smoke] w15 wake vec=");
                                            print_hex(u64::from(vec));
                                            print(" src=");
                                            print_u64(u64::from(src));
                                            print(" entry=");
                                            print_u64(w15_halt_entries);
                                            print(" polls=");
                                            print_u64(polls);
                                            print("\n");
                                        }
                                        break;
                                    }
                                    // Refused -- the latch stays
                                    // latched for the next poll
                                    // (the bound below names the
                                    // outcome if it never
                                    // commits); the collision
                                    // counts in `w16_deferred`.
                                    // W24 (post-exec-io): a
                                    // refusal IS the door's own
                                    // report that a committed
                                    // occupant still waits for a
                                    // consume slot -- mark it
                                    // in-flight so the drain arm
                                    // gives the occupant the next
                                    // entry (the only channel
                                    // that re-gates it); each
                                    // drain delivers or reparks,
                                    // and a still-held latch
                                    // retries the commit behind
                                    // it.
                                    w16_deferred += 1;
                                    w15_inj_in_flight = true;
                                    #[cfg(feature = "ext-smp-ipi")]
                                    {
                                        w24_park_refused += 1;
                                    }
                                }
                                // W24 (guest-tick): the poll
                                // bound names "nothing can ever
                                // wake" -- an armed TSC deadline
                                // is not that; its own expiry is
                                // the bound.
                                if polls >= W15_PARK_POLL_BOUND
                                    && !park.lapic.deadline_armed()
                                {
                                    park_bound = true;
                                    break;
                                }
                                // Armed: bound on the
                                // deadline's real expiry + ~1 s
                                // grace (a stranded arm -- LVTT
                                // masked mid-wait -- still ends
                                // named), capped at ~10 s for
                                // deadlines beyond the carrier's
                                // horizon.
                                if park.lapic.deadline_armed() {
                                    w24_apolls += 1;
                                    let tnow = con::guest_tsc();
                                    if tnow
                                        > park
                                            .lapic
                                            .tsc_deadline()
                                            .saturating_add(W24_DUE_GRACE_TSC)
                                        || tnow.saturating_sub(park_t0_tsc)
                                            > W24_ARMED_PARK_TSC
                                    {
                                        park_bound = true;
                                        break;
                                    }
                                }
                            }
                            if park_bound {
                                print("[vmm_smoke] w15 park bound: ");
                                print_u64(polls);
                                print(" polls without a deliverable vector if=");
                                print_u64((rf >> 9) & 1);
                                print("\n");
                                // W24 (third-reset-bound): a park
                                // after every staged byte was
                                // consumed means the guest's read
                                // path swallowed the tty input --
                                // name the model-side claim/RBR
                                // state plus every script offset
                                // so the swallowed-bytes picture
                                // is observable verbatim.
                                {
                                    let (
                                        ier,
                                        lsr,
                                        rbr,
                                        qlen,
                                        hold,
                                        rdr,
                                        ov,
                                        dlv,
                                        claim,
                                        line,
                                    ) = park.uart_rx.w24_park_state();
                                    print("[vmm_smoke] w24 park: ier=");
                                    print_u64(ier as u64);
                                    print(" lsr=");
                                    print_u64(lsr as u64);
                                    print(" rbr=");
                                    print_u64(rbr as u64);
                                    print(" q=");
                                    print_u64(qlen as u64);
                                    print(" hold=");
                                    print_u64(hold);
                                    print(" rd=");
                                    print_u64(rdr);
                                    print(" oe=");
                                    print_u64(ov);
                                    print(" dlv=");
                                    print_u64(dlv);
                                    print(" claim=");
                                    print_u64(claim as u64);
                                    print(" line=");
                                    print_u64(line as u64);
                                    print(" s13=");
                                    print_u64(*park.w13_script_off as u64);
                                    print(" s14=");
                                    print_u64(*park.w14_script_off as u64);
                                    print(" s15=");
                                    print_u64(*park.w15_script_off as u64);
                                    print(" s20=");
                                    print_u64(*park.w20_script_off as u64);
                                    print(" door=");
                                    print_u64(*park.w21_script_off as u64);
                                    print(" s17=");
                                    print_u64(*park.w17_script_off as u64);
                                    print("\n");
                                }
                                // W24 (init-progress): the feed
                                // gate's five terms at the bound --
                                // a stalled staged-input leg names
                                // which gate (arm, quiesce, wire,
                                // RBR) actually held.
                                print("[vmm_smoke] w15 park uart: ier=0x");
                                print_hex(park.uart_rx.ier() as u64);
                                print(" hold=");
                                print_u64(park.uart_rx.rdai_hold());
                                print(" wire=");
                                print_u64(park.uart_rx.wire_pending() as u64);
                                print(" dr=");
                                print_u64(park.uart_rx.rbr_full() as u64);
                                print(" over=");
                                print_u64(park.uart_rx.overruns());
                                print(" edges=");
                                print_u64(park.uart_rx.irq_edges());
                                print(" claimed=");
                                print_u64(park.uart_rx.rx_claimed() as u64);
                                print("\n");
                                // W24 (init-progress): the blk
                                // req-queue's ring view at the
                                // bound -- post-completion, the
                                // guest-side used.idx/entry tells
                                // whether the last svc's publish
                                // reached guest memory at all.
                                if w11_present
                                    && w11_blk
                                        .transport()
                                        .queue_engine(blk::Q_REQ)
                                        .is_some()
                                {
                                    let ring_mem = unsafe {
                                        core::slice::from_raw_parts_mut(
                                            W11_GVA_BASE as *mut u8,
                                            w11_win_len as usize,
                                        )
                                    };
                                    let mut ring_mem = GuestMem::new(ring_mem);
                                    w21_blk_ring_dump(&w11_blk, &mut ring_mem);
                                }
                                // W16 (pf-delivery): a dry park
                                // means no armed source can ever
                                // wake the guest -- the blocked
                                // task chain names which wait
                                // froze.
                                w16_task_census(&gmap, vcpu_cptr);
                                break;
                            }
                        }
                        continue;
                    }
                    VCPU_RUN_EXIT_SHUTDOWN => {
                        // W17 (clean-reboot): a triple fault IS the
                        // reset chain's last door -- latch the same
                        // request the port doors set, bounded by the
                        // same cap; past the cap the leg keeps the
                        // old shutdown-bound behavior. (If a
                        // re-author cannot revive the VMCS activity
                        // state, the next vcpu_run lands back here
                        // and the bound closes the run honestly.)
                        if w17r_commit < W17R_MAX_RESETS {
                            w17r_reqs += 1;
                            w17r_triple += 1;
                            w17r_pending = true;
                            if w17r_req_log < 8 {
                                w17r_req_log += 1;
                                print("[vmm_smoke] w17r reset req triple @exits=");
                                print_u64(exits);
                                print("\n");
                            }
                            continue;
                        }
                        print("[vmm_smoke] w4 guest shutdown after exits=");
                        print_u64(exits);
                        // Honest bound telemetry: the stopped RIP
                        // names how far the guest got (a pre-IDT
                        // triple terminates at the fault site).
                        print(" rip=");
                        if let Ok(rip) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) {
                            print_hex(rip);
                        } else {
                            print("<unread>");
                        }
                        print("\n");
                        break;
                    }
                    VCPU_RUN_EXIT_INVALID_INSTRUCTION => {
                        print("[vmm_smoke] w4 invalid instruction at exits=");
                        print_u64(exits);
                        print("\n");
                        break;
                    }
                    VCPU_RUN_EXIT_EXCEPTION => {
                        // W9: the deadly-exception census — with the
                        // armed bitmap every guest fault exits at its
                        // site; log vector+rip for the first 64 so the
                        // fatal fault names itself (the tight-loop
                        // bound then fires on the retry stream).
                        exc_samples += 1;
                        // W21 (efer-door): vector-0x0d census -- the
                        // fold-refused EFER WRMSR arrives through the
                        // same exception arm as a trapped guest #GP.
                        if p0 & 0xFF == 0x0d {
                            w21_gp += 1;
                        }
                        // W19 (second-boot): post-commit exceptions
                        // dump the live guest bytes at the fault rip
                        // plus the GDTR slot the last selector decode
                        // touched -- the log then cites what silicon
                        // fetched, not what the leg believes it staged.
                        if w17r_commit != 0 && w19sb_probe_n < 8 {
                            w19sb_probe_n += 1;
                            w19sb_probe(&gmap, vcpu_cptr, false);
                        }
                        // W17 (producer-absence): the WARN-ud2 exits
                        // at __ioremap_caller.cold recur when the
                        // caller retries a bad phys — on the third
                        // occurrence dump the live kernel stack (the
                        // running task IS the sleeping site here:
                        // its frames name the ioremap caller) plus
                        // the ioapic lines the guest armed.
                        if vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP)
                            .unwrap_or(0)
                            == 0xffff_ffff_8120_5f43
                        {
                            w17_warn_exits += 1;
                            if w17_warn_exits == 3 {
                                let cr3 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3)
                                    .unwrap_or(0);
                                let rsp = vcpu_reg_read(vcpu_cptr, VCPU_REG_RSP)
                                    .unwrap_or(0);
                                print("[vmm_smoke] w17 warn rsp=");
                                print_hex(rsp);
                                print("\n");
                                for i in 0u64..96 {
                                    let Some(w) =
                                        w9_read_lin_u64(&gmap, cr3, rsp + i * 8)
                                    else {
                                        break;
                                    };
                                    if (0xffff_ff80_0000_0000
                                        ..=0xffff_ffff_ffff_ffff)
                                        .contains(&w)
                                    {
                                        print("[vmm_smoke] w17 wstk+");
                                        print_hex(i * 8);
                                        print("=");
                                        print_hex(w);
                                        print("\n");
                                    }
                                }
                                w17_halt_probe(&gmap, vcpu_cptr, &ioapic);
                            }
                        }
                        // W17 (producer-absence): the downstream
                        // bound -- the ptdump rodata check's per-entry
                        // WARN (`note_page` `__SCT__WARN_trap`) is a
                        // `rodata=off` artifact, not a leg bug: the
                        // storm class is proven after a bounded warn
                        // count, so the census tail can close the run.
                        if vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP)
                            .unwrap_or(0)
                            == 0xffff_ffff_812f_3695
                        {
                            w17_rodata_warns += 1;
                            if w17_rodata_warns == W17_RODATA_WARN_BOUND {
                                print("[vmm_smoke] w17 rodata bound: ");
                                print_u64(w17_rodata_warns);
                                print(" ptdump warns -- rodata=off storm\n");
                                w17_halt_probe(&gmap, vcpu_cptr, &ioapic);
                                break;
                            }
                        }
                        // W15 (exception-delivery): the frontier
                        // census -- the first armed exception exit
                        // past the userspace crossing names every
                        // input the ring-3 -> ring-0 delivery
                        // consumed (live CPL, the TSS the stack
                        // switch read, the gate decode); the compact
                        // per-delivery line rides the first 16.
                        if w15_first_user_rip != u64::MAX {
                            if !w15_exc_dumped {
                                w15_exc_dumped = true;
                                w15_exc_forensics(&gmap, vcpu_cptr, p0 & 0xFF);
                            }
                            if w15_exc_lines < 16 {
                                w15_exc_lines += 1;
                                // A failed RIP read skips the
                                // delivery line's rip field --
                                // rip=0 is never printed.
                                if let Ok(rip_e) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) {
                                    let rsp_e = vcpu_reg_read(vcpu_cptr, VCPU_REG_RSP).unwrap_or(0);
                                    let cs_a = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_AR).unwrap_or(0);
                                    print("[vmm_smoke] w15 excd v=");
                                    print_hex(p0 & 0xFF);
                                    print(" rip=");
                                    print_hex(rip_e);
                                    print(" rsp=");
                                    print_hex(rsp_e);
                                    print(" cpl=");
                                    print_u64((cs_a >> 5) & 3);
                                    print("\n");
                                }
                            }
                        }
                        if exc_samples <= 64 {
                            print("[vmm_smoke] w4 exception vector=");
                            print_hex(p0 & 0xFF);
                            print(" rip=");
                            match vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) {
                                Ok(rip) => {
                                    print_hex(rip);
                                    // W10: dump the faulting bytes --
                                    // text_poke can leave the live code
                                    // different from the vmlinux image the
                                    // map was built from.
                                    if exc_samples <= 4 {
                                        let cr3 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3)
                                            .unwrap_or(0);
                                        let mut bytes = [0u8; 16];
                                        let mut got = 0usize;
                                        for i in 0..2u64 {
                                            if let Some(w) = w9_read_lin_u64(
                                                &gmap,
                                                cr3,
                                                rip.wrapping_add(i * 8),
                                            ) {
                                                bytes[i as usize * 8..i as usize * 8 + 8]
                                                    .copy_from_slice(&w.to_le_bytes());
                                                got += 8;
                                            }
                                        }
                                        if got > 0 {
                                            print(" bytes=");
                                            for b in bytes.iter().take(got) {
                                                print_hex(u64::from(*b));
                                            }
                                        }
                                        print("\n");
                                    }
                                }
                                Err(_) => {
                                    print("<unread>\n");
                                }
                            }
                        }
                        // W10: reflect the trapped fault — on real hw
                        // it lands on the guest's IDT (extable fixups
                        // and die paths resolve it there); leaving it
                        // unreflected re-executes the faulting
                        // instruction forever — the storms w9 observed.
                        // corr-w10-guest-tick (F-W10GT-REV-3): the
                        // door conveys the vector; the error code the
                        // kernel packed into p0's high bits re-pairs
                        // kernel-side on the vCPU's reported_exception
                        // for the intr-info bit-11 + 0x4018 write.
                        let vec8 = (p0 & 0xFF) as u8;
                        let _err_code = if p0 >> 8 == u64::MAX {
                            None
                        } else {
                            Some(p0 >> 8)
                        };
                        // W24 (third-reset-bound): consecutive
                        // same-(rip,vec) exception exits are observed
                        // delivery faults -- an identical rip means
                        // the injected event provably never landed
                        // (zero guest progress between exits).
                        // Silicon collapses the whole cascade --
                        // delivery fault, generated #DF, triple --
                        // inside one pass; this model replays
                        // stage-1 forever. Post-commit, a streak at
                        // the bound IS the triple: promote the
                        // inject verdict so the reset door latches
                        // what hardware already showed. Restricted
                        // to post-commit state: the reboot
                        // trampoline is the regime whose delivery
                        // windows are provably dead, and pre-reset
                        // same-rip refaults (a handler fixing the
                        // page between exits) stay untouched.
                        let w24_arm_rip =
                            vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP).unwrap_or(u64::MAX);
                        if w17r_commit != 0 {
                            if w24_arm_rip == w24_dlv_rip && vec8 == w24_dlv_vec {
                                w24_dlv_streak += 1;
                            } else {
                                w24_dlv_streak = 0;
                                w24_dlv_rip = w24_arm_rip;
                                w24_dlv_vec = vec8;
                            }
                        }
                        // The forensic dump fires on the FIRST
                        // confirmed bounce of a trampoline-region
                        // storm (streak==1): the exit is now proven
                        // a re-delivery at the same instruction, so
                        // the dump names the state the cascade is
                        // looping on -- once per storm site, bounded
                        // across the run.
                        if w17r_commit != 0
                            && w24_dlv_streak == 1
                            && w24_dexc_n < W24_DEXC_BUDGET
                            && w24_arm_rip < 0x10_0000
                        {
                            w24_dexc_n += 1;
                            w24_dexc_probe(&gmap, vcpu_cptr, vec8, _err_code, exits);
                        }
                        // W16 (pf-delivery): a vector-14 exit is
                        // this lane's deliverable -- print the
                        // trapped site plus the error code the
                        // kernel re-pairs on the inject door (the
                        // guest's own CR2 is hardware-preserved
                        // across the exit, so do_page_fault reads
                        // the faulting VA verbatim).
                        if vec8 == 14 {
                            w16_pf_exits += 1;
                            if w16_pf_exits <= 48 {
                                let rip_pf = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP)
                                    .unwrap_or(0);
                                let rsp_pf = vcpu_reg_read(vcpu_cptr, VCPU_REG_RSP)
                                    .unwrap_or(0);
                                let cs_pf = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_AR)
                                    .unwrap_or(0);
                                print("[vmm_smoke] w16 pfd rip=");
                                print_hex(rip_pf);
                                print(" rsp=");
                                print_hex(rsp_pf);
                                print(" cpl=");
                                print_u64((cs_pf >> 5) & 3);
                                print(" err=");
                                match _err_code {
                                    Some(e) => print_hex(e),
                                    None => {
                                        print("none");
                                    }
                                }
                                print("\n");
                            }
                        }
                        // The debit flag sets only behind a
                        // committed inject -- a rejected reflect
                        // must not mark the next kernel landing
                        // (the sibling sites' is_ok() gate).
                        // corr-w16-intx-isr (F-W16XI-REV-1): the
                        // door's own refusal is the occupancy
                        // read -- an occupied staged_inject /
                        // pending_vector slot returns
                        // InjectOccupied; the fault re-presents
                        // on the next entry's re-execution and
                        // the collision counts in `w16_deferred`.
                        // corr-w16-pf-delivery (F-W16PF-REV-1):
                        // the commit marker sits behind is_ok()
                        // again -- the union had parked it on the
                        // refusal arm; a refused reflect prints
                        // `w16 ref` beside its defer bump, so
                        // neither literal lies about which arm
                        // ran.
                        // W19 (reset-trampoline): deliverability
                        // cascade -- a reflected vector whose IDT
                        // gate read faults on delivery never lands;
                        // the bounce re-exits here at the same RIP
                        // forever (the 4096-exit rip=0x9a03b wedge).
                        // `w19_deliver_verdict` walks the cascade
                        // silicon runs in-guest -- delivery fault,
                        // then #DF, then triple fault -- so an
                        // unreachable IDT lands the run on the reset
                        // door real hardware takes, not on the
                        // tight-loop bound. It also gates every
                        // inject on the reported exception's
                        // error-code pairing: a vector the door
                        // cannot carry this pass (unpaired
                        // code-carrying under PE=1, paired under
                        // PE=0+UG -- SDM 26.2.1.3) bounds instead of
                        // aborting at the next VM-entry. An
                        // escalated inject skips the `w16 inj`
                        // literal -- the `w19 dlvry` line names what
                        // was injected.
                        // W19 (second-boot): a post-commit #GP whose
                        // faulting bytes are register-form `ltr`
                        // names the one guest invariant the reset
                        // door's RAM-preserving contract leaves
                        // violated for the re-entered image -- the
                        // ended boot's own LTR wrote the busy bit
                        // into the in-image descriptor table, so the
                        // new boot's identical LTR #GPs where the
                        // first passed. Scrub that descriptor's busy
                        // bit and re-enter instead of reflecting:
                        // the retry loads an available TSS exactly
                        // like boot 1's did. Anything else falls
                        // through to the deliverability cascade.
                        if w17r_commit != 0 && vec8 == 13 && w19sb_scrubs < 8 {
                            if w19sb_ltr_scrub(&gmap, vcpu_cptr) {
                                w19sb_scrubs += 1;
                                if w19sb_stage < W19SB_LTR_SCRUB {
                                    w19sb_stage = W19SB_LTR_SCRUB;
                                }
                                continue;
                            }
                        }
                        // W24 (third-reset-bound): the observed
                        // delivery fault. The cascade's probes are a
                        // *prediction* of delivery -- when silicon
                        // reports the same exception at the same rip
                        // `W24_DLVRY_BOUNCE_BOUND` passes running,
                        // the prediction is disproven by observation:
                        // every identical exit is another failed
                        // delivery, and the stages past it (#DF, then
                        // triple) fault identically on silicon. The
                        // honest terminal is the reset door -- promote
                        // the doomed inject to the triple the cascade
                        // converges to. The gate is surgical:
                        // post-commit only, supervisor delivery
                        // (CPL0 -- a userspace demand-fault storm at
                        // one rip is a handler fixing pages, not a
                        // dead delivery), and a trampoline-region rip
                        // (<0x100000 -- the only post-commit code
                        // there is the reboot teardown this bound
                        // names).
                        let inj_vec = match w19_deliver_verdict(
                            &gmap, vcpu_cptr, vec8, _err_code,
                        ) {
                            // W24 (third-reset-bound): the observed
                            // delivery bounce. A post-commit streak
                            // of identical (rip,vec) exception exits
                            // is consecutive delivery faults -- the
                            // cascade's predictions answered Inject
                            // but silicon faulted every pass and
                            // would already have collapsed
                            // fault->#DF->triple in one pass. Promote
                            // to the Triple arm's own latch: the
                            // bound, the req, the print are the same
                            // -- only the evidence differs (a
                            // first-pass deterministic verdict vs a
                            // proven replay). Gates stay surgical:
                            // post-commit only (the streak counts
                            // only when a commit already landed), a
                            // supervisor delivery (CPL0 -- a
                            // userspace demand-fault storm at one
                            // rip is a handler fixing pages, not a
                            // dead delivery), and a trampoline-region
                            // rip (<0x100000 -- the only post-commit
                            // code there is the reboot teardown this
                            // bound names).
                            W19Dlvry::Inject(_) | W19Dlvry::BoundDf
                                if w24_dlv_streak >= W24_DLVRY_BOUNCE_BOUND
                                    && w24_arm_rip < 0x10_0000
                                    && vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_AR)
                                        .map(|ar| (ar >> 5) & 3 == 0)
                                        .unwrap_or(false) =>
                            {
                                if !w19_esc_dumped {
                                    w19_esc_dumped = true;
                                    w19_wedge_census(&gmap, vcpu_cptr);
                                }
                                if w19_esc_lines < 16 {
                                    w19_esc_lines += 1;
                                    print("[vmm_smoke] w24 dlvry: stale-delivery");
                                    print(" v=");
                                    print_hex(u64::from(vec8));
                                    print(" rip=");
                                    print_hex(w24_arm_rip);
                                    print(" streak=");
                                    print_u64(w24_dlv_streak);
                                    print(" -> triple\n");
                                }
                                if w17r_commit < W17R_MAX_RESETS {
                                    w17r_reqs += 1;
                                    w17r_triple += 1;
                                    w17r_pending = true;
                                    if w17r_req_log < 8 {
                                        w17r_req_log += 1;
                                        print(
                                            "[vmm_smoke] w17r reset req triple @exits=",
                                        );
                                        print_u64(exits);
                                        print("\n");
                                    }
                                    continue;
                                }
                                print(
                                    "[vmm_smoke] w19 bound: triple past reset door\n",
                                );
                                break;
                            }

                            W19Dlvry::Inject(vv) => {
                                if vv != vec8 {
                                    if !w19_esc_dumped {
                                        w19_esc_dumped = true;
                                        w19_wedge_census(&gmap, vcpu_cptr);
                                    }
                                    if w19_esc_lines < 16 {
                                        w19_esc_lines += 1;
                                        print("[vmm_smoke] w19 dlvry v=");
                                        print_hex(u64::from(vec8));
                                        print(" -> inj v=");
                                        print_hex(u64::from(vv));
                                        print("\n");
                                    }
                                }
                                vv
                            }
                            W19Dlvry::Triple => {
                                // The cascade proved the terminal
                                // state: vec's delivery faulted and
                                // the generated #DF's delivery
                                // faulted -- that IS the hardware
                                // triple fault. A synthesized #DF
                                // carries no pairable code, so
                                // latch the reset door directly --
                                // the same request the SHUTDOWN arm
                                // makes. Past the reset bound the
                                // door is dead: silicon would
                                // reset-loop forever, and a guest
                                // whose every delivery triples has
                                // no run to continue -- the leg
                                // ends at the bound instead of
                                // riding the exit cap.
                                if !w19_esc_dumped {
                                    w19_esc_dumped = true;
                                    w19_wedge_census(&gmap, vcpu_cptr);
                                }
                                if w19_esc_lines < 16 {
                                    w19_esc_lines += 1;
                                    print("[vmm_smoke] w19 dlvry v=");
                                    print_hex(u64::from(vec8));
                                    print(" -> triple\n");
                                }
                                if w17r_commit < W17R_MAX_RESETS {
                                    w17r_reqs += 1;
                                    w17r_triple += 1;
                                    w17r_pending = true;
                                    if w17r_req_log < 8 {
                                        w17r_req_log += 1;
                                        print(
                                            "[vmm_smoke] w17r reset req triple @exits=",
                                        );
                                        print_u64(exits);
                                        print("\n");
                                    }
                                    continue;
                                }
                                print(
                                    "[vmm_smoke] w19 bound: triple past reset door\n",
                                );
                                break;
                            }
                            W19Dlvry::BoundDf => {
                                // Gate 8 is reachable but an
                                // injected #DF cannot be carried
                                // this pass -- the plain reflect is
                                // itself legal (the verdict emits
                                // BoundDf only then), so it
                                // re-runs the delivery cascade in
                                // silicon and lands the #DF handler
                                // gate 8 proved. The bound names
                                // the missing mechanism verbatim.
                                if w19_esc_lines < 16 {
                                    w19_esc_lines += 1;
                                    print("[vmm_smoke] w19 bound: gate8 ok,");
                                    print(" no DF door\n");
                                }
                                vec8
                            }
                            W19Dlvry::BoundDoor => {
                                // The cascade picked a vector the
                                // door cannot legally carry this
                                // pass and no reflect remains that
                                // silicon could escalate -- bound
                                // on the same reset door the triple
                                // arm rides (the bounded end for a
                                // guest whose delivery is
                                // inexpressible), not on the doomed
                                // inject the w16 pfprobe abort
                                // recorded.
                                if !w19_esc_dumped {
                                    w19_esc_dumped = true;
                                    w19_wedge_census(&gmap, vcpu_cptr);
                                }
                                if w19_esc_lines < 16 {
                                    w19_esc_lines += 1;
                                    print("[vmm_smoke] w19 bound:");
                                    print(" inject door cannot pair v=");
                                    print_hex(u64::from(vec8));
                                    print("\n");
                                }
                                if w17r_commit < W17R_MAX_RESETS {
                                    w17r_reqs += 1;
                                    w17r_pending = true;
                                    if w17r_req_log < 8 {
                                        w17r_req_log += 1;
                                        print(
                                            "[vmm_smoke] w17r reset req bound @exits=",
                                        );
                                        print_u64(exits);
                                        print("\n");
                                    }
                                    continue;
                                }
                                print(
                                    "[vmm_smoke] w19 bound: door past reset door\n",
                                );
                                break;
                            }
                        };
                        // W19 (reset-trampoline): the unescalated
                        // reflect keeps the pinned door shape
                        // verbatim -- `vec8` on the call, `w16 inj` /
                        // `w16 ref` on the is_ok / refusal arms. An
                        // escalated vector crosses the same door
                        // under its own name (never `w16 inj`).
                        let inj_ok = if inj_vec == vec8 {
                            if vm_inject_interrupt(vm_cptr, vec8).is_ok() {
                                w15_inj_in_flight = true;
                                w23_src[7] += 1;
                                w23_inj_trace(
                                    &mut w23_inj_log, "refl", vec8, exits,
                                );
                                if vec8 == 14 && w16_pf_exits <= 48 {
                                    print("[vmm_smoke] w16 inj v=0xe\n");
                                }
                                true
                            } else {
                                if vec8 == 14 && w16_pf_exits <= 48 {
                                    print("[vmm_smoke] w16 ref v=0xe\n");
                                }
                                w16_deferred += 1;
                                false
                            }
                        } else if vm_inject_interrupt(vm_cptr, inj_vec).is_ok()
                        {
                            w15_inj_in_flight = true;
                            w23_src[7] += 1;
                            w23_inj_trace(
                                &mut w23_inj_log, "refl", inj_vec, exits,
                            );
                            true
                        } else {
                            w16_deferred += 1;
                            false
                        };
                        if !inj_ok {
                            // W17 (clean-reboot): refused injects at
                            // one trapped rip are the armed-slot
                            // deadlock -- the guest cannot advance
                            // without the delivery the occupied slot
                            // refuses. Bound the storm so the run
                            // closes with census rather than riding
                            // the exit cap into the QEMU timeout. A
                            // failed rip read classifies nothing --
                            // the pass simply doesn't count.
                            if let Ok(starve_rip) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP)
                            {
                                if starve_rip != w17r_starve_rip {
                                    w17r_starve_rip = starve_rip;
                                    w17r_starve_n = 0;
                                }
                                w17r_starve_n += 1;
                                if w17r_starve_n >= W17R_STARVE_BOUND {
                                    print("[vmm_smoke] w17r starve bound: ");
                                    print_u64(w17r_starve_n);
                                    print(" refused injects rip=");
                                    print_hex(starve_rip);
                                    print(" vec=");
                                    print_u64(u64::from(vec8));
                                    print("\n");
                                    break;
                                }
                            }
                        }
                    }
                    VCPU_RUN_EXIT_EXTERNAL_INTERRUPT => {
                        extint_samples += 1;
                        // A failed RIP read skips this sample -- rip=0 is
                        // never fed to the streak ring.
                        let Ok(rip) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) else {
                            continue;
                        };
                        let mut seen = false;
                        for k in 0..extint_ring_len {
                            if extint_ring[k] == rip {
                                seen = true;
                                break;
                            }
                        }
                        if seen {
                            extint_streak += 1;
                        } else {
                            extint_streak = 0;
                            if extint_ring_len < extint_ring.len() {
                                extint_ring[extint_ring_len] = rip;
                                extint_ring_len += 1;
                            }
                        }
                        if extint_samples <= 8 || extint_samples % 64 == 0 {
                            let rflag = vcpu_reg_read(vcpu_cptr, VCPU_REG_RFLAGS).unwrap_or(0);
                            print("[vmm_smoke] w9 extint rip=");
                            print_hex(rip);
                            print(" if=");
                            print_u64((rflag >> 9) & 1);
                            print("\n");
                            // Mini frame trace — the first kernel-text
                            // words above RSP name the caller chain of
                            // whatever exit-free path is running.
                            let rsp = vcpu_reg_read(vcpu_cptr, VCPU_REG_RSP).unwrap_or(0);
                            let cr3 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3).unwrap_or(0);
                            let mut named = 0u64;
                            for i in 0..24u64 {
                                let Some(w) =
                                    w9_read_lin_u64(&gmap, cr3, rsp.wrapping_add(i * 8))
                                else {
                                    break;
                                };
                                if (0xffff_ff80_0000_0000..=0xffff_ffff_ffff_ffff)
                                    .contains(&w)
                                {
                                    print("[vmm_smoke] w9 extint stk+");
                                    print_hex(i * 8);
                                    print("=");
                                    print_hex(w);
                                    print("\n");
                                    named += 1;
                                    if named >= 4 {
                                        break;
                                    }
                                }
                            }
                        }
                        // A parked guest recurs on a tiny RIP set — the
                        // first long streak runs the full census and a
                        // still-longer one is the honest bound.
                        if !extint_dumped && extint_streak >= 16 {
                            extint_dumped = true;
                            print("[vmm_smoke] w9 extint park census\n");
                            w9_halt_census(&gmap, vcpu_cptr);
                        }
                        if extint_dumped && extint_streak >= 96 {
                            print("[vmm_smoke] w9 extint park bound: same rip set across ");
                            print_u64(extint_streak);
                            print(" host-irq samples\n");
                            break;
                        }
                    }
                    VCPU_RUN_EXIT_TIMER | VCPU_RUN_EXIT_KICK => {
                        // W9 (native-halt-console): each preemption-timer
                        // expiry is one guest-RIP sample. A running guest
                        // keeps landing on new text; a parked one recurs
                        // on a single rip — a streak of those names the
                        // bound, then dumps the census + a short stack.
                        timer_samples += 1;
                        // A failed RIP read skips this sample -- rip=0 is
                        // never fed to the streak.
                        let Ok(rip) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) else {
                            continue;
                        };
                        if rip == timer_last_rip {
                            timer_streak += 1;
                        } else {
                            timer_streak = 0;
                            timer_last_rip = rip;
                        }
                        if timer_samples <= 8 || timer_samples % 32 == 0 {
                            let rflag = vcpu_reg_read(vcpu_cptr, VCPU_REG_RFLAGS).unwrap_or(0);
                            print("[vmm_smoke] w9 timer rip=");
                            print_hex(rip);
                            print(" if=");
                            print_u64((rflag >> 9) & 1);
                            print(" n=");
                            print_u64(timer_samples);
                            print("\n");
                            // Caller chain — the first kernel-text words
                            // above RSP name whoever re-arms the delay
                            // (same scan the extint arm used).
                            let rsp = vcpu_reg_read(vcpu_cptr, VCPU_REG_RSP).unwrap_or(0);
                            let cr3 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3).unwrap_or(0);
                            let mut named = 0u64;
                            for i in 0..32u64 {
                                let Some(w) =
                                    w9_read_lin_u64(&gmap, cr3, rsp.wrapping_add(i * 8))
                                else {
                                    break;
                                };
                                if (0xffff_ff80_0000_0000..=0xffff_ffff_ffff_ffff)
                                    .contains(&w)
                                {
                                    print("[vmm_smoke] w9 timer stk+");
                                    print_hex(i * 8);
                                    print("=");
                                    print_hex(w);
                                    print("\n");
                                    named += 1;
                                    if named >= 6 {
                                        break;
                                    }
                                }
                            }
                        }
                        if !timer_dumped && (timer_streak >= 32 || timer_samples >= 96)
                        {
                            timer_dumped = true;
                            print("[vmm_smoke] w9 timer park census rip=");
                            print_hex(rip);
                            print("\n");
                            w9_halt_census(&gmap, vcpu_cptr);
                            w10_lapic_dump(&gmap, &lapic, &pit2);
                        }
                        // W10: a same-rip streak can be a wall-clock
                        // `delay_tsc` loop, not a wedge — each rdtsc
                        // exits once, so the streak counts ~10 ms
                        // quanta, not iterations. 2048 streaks ≈ 20 s
                        // of one bounded delay; a real wedge still
                        // stops, just slower.
                        if timer_dumped && (timer_streak >= 2048 || timer_samples >= 4096)
                        {
                            print("[vmm_smoke] w9 timer park bound: ");
                            print_u64(timer_streak);
                            print(" samples at rip=");
                            print_hex(rip);
                            print("\n");
                            // W16 (pf-delivery): same blocked-chain
                            // verdict on the timer-sampler park.
                            w16_task_census(&gmap, vcpu_cptr);
                            break;
                        }
                    }
                    _ => {
                        print("[vmm_smoke] w4 exit ");
                        print_u64(exit);
                        print(" p0=");
                        print_hex(p0);
                        print("\n");
                        // W7 (linux-guest-init): a CR-access unknown
                        // (p0=0x1c) marks a compose transition — dump
                        // the door image so the entered state is
                        // auditable against the next entry.
                        if p0 == 0x1c {
                            dump_guest_state(vcpu_cptr);
                        }
                    }
                }
                if exit != VCPU_RUN_EXIT_HALT
                    && exit != VCPU_RUN_EXIT_PAUSE
                    && exit != VCPU_RUN_EXIT_EXTERNAL_INTERRUPT
                {
                    halt_streak = 0;
                    // Tight-loop bound: same class + same rip over and
                    // over — a spin through intercepted instructions,
                    // not forward progress.
                    let Ok(rip_now) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) else {
                        continue;
                    };
                    if rip_now == loop_rip && exit == loop_class {
                        loop_streak += 1;
                    } else {
                        loop_streak = 0;
                        loop_rip = rip_now;
                        loop_class = exit;
                    }
                    if loop_streak >= 4096 {
                        print("[vmm_smoke] w9 tight-loop bound: ");
                        print_u64(loop_streak);
                        print(" exits at rip=");
                        print_hex(rip_now);
                        print(" class=");
                        print_u64(exit);
                        print("\n");
                        // W17: the negotiation ledgers land at the
                        // loop bound too -- a driver-core park inside
                        // an idle loop still names its depth (the
                        // stack-bound census is the only arm that
                        // must trail these prints).
                        w13_pci_census(&w13_pci, w13_host.ro_writes(), w13_host.malformed());
                        w14_census_print(w11_present, &w11_blk, &w14_cen);
                        if w11_present {
                            w15_blk_bind_print(&w11_blk, &w15_blk_bind);
                        }
                        w15net_done(&w12_net, w12_wire, w15_cen, &w14_net);
                        w17io_done("blk", &w17_blk);
                        w17io_done("rng", &w17_rng);
                        #[cfg(feature = "w22-virtio-console")]
                        {
                            w22con_done(w22_present, w22_con, &w22_sink, &w22_led);
                            w24hvc0_done(w24_hvc0in);
                            w25sh_done(&w25_sh_feed);
                            w17io_done("con", &w22_io);
                            w14_msix_done("con", &w14_con);
                        }
                        w14_msix_done("blk", &w14_blk);
                        w14_msix_done("net", &w14_net);
                        w14_msix_done("rng", &w14_rng);
                        w9_halt_census(&gmap, vcpu_cptr);
                        w10_lapic_dump(&gmap, &lapic, &pit2);
                        break;
                    }
                }
            }
            Err(e) => {
                print("[vmm_smoke] w4 vcpu_run FAILED rc=");
                print_hex(e);
                print("\n");
                break;
            }
        }
    }
    if exits >= con::MAX_CONSUMER_EXITS {
        print("[vmm_smoke] w4 exit bound reached\n");
    }
    if uart.pending() > 0 {
        // W14: the same round-trip scans on the tail flush -- a
        // prompt or an echoed fragment that never saw its `\n`
        // lands here.
        if uart.line(uart.pending()).contains("w13-rx")
            || uart.line(uart.pending()).contains("w14-probe")
            || uart.line(uart.pending()).contains("w14dd")
            || uart.line(uart.pending()).contains("w14-done")
        {
            w14_rx_lines += 1;
        }
        if uart
            .line(uart.pending())
            .contains("veridian-ldd guest: /init reached")
        {
            w14_init_seen += 1;
        }
        // W20: the same shell round-trip scans on the tail flush --
        // the prompt itself never ends in a newline, so a spawned
        // shell's marker lands here when the run closes mid-line.
        if uart.line(uart.pending()).contains("w20-alive")
            || uart.line(uart.pending()).contains("w20-done")
        {
            w20_rx_lines += 1;
        }
        if uart.line(uart.pending()).contains("/ #") {
            w20_prompt += 1;
        }
        if w15_blk_line_hit(uart.line(uart.pending())) {
            w15_blk_bind.vlines += 1;
        }
        // W25 (process-lifecycle): the same chain-marker scans on
        // the tail flush -- a final marker truncated mid-line still
        // counts against its side's ledger.
        if uart.line(uart.pending()).contains("w25pl ") {
            w25p_pl += 1;
        }
        if uart.line(uart.pending()).contains("w25pc ") {
            w25p_pc += 1;
            if uart.line(uart.pending()).contains("w25pc exit") {
                w25p_cx += 1;
            }
        }
        if uart.line(uart.pending()).contains("w25ph ") {
            w25p_ph += 1;
        }
        // W25 (signal-delivery): the same stage-marker scans on
        // the tail flush -- a final marker truncated mid-line
        // still counts against its stage's ledger. The `ins fail`
        // abort mark never counts as an install.
        if uart.line(uart.pending()).contains("w25sg ins ")
            && !uart.line(uart.pending()).contains("ins fail")
        {
            w25sg_ins += 1;
        }
        if uart.line(uart.pending()).contains("w25sg snd ") {
            w25sg_snd += 1;
        }
        if uart.line(uart.pending()).contains("w25sg dlv ") {
            w25sg_dlv += 1;
        }
        if uart.line(uart.pending()).contains("w25sg hdl ") {
            w25sg_hdl += 1;
        }
        if uart.line(uart.pending()).contains("w25sg ret ") {
            w25sg_ret += 1;
        }
        if uart.line(uart.pending()).contains("w25sg seg ") {
            w25sg_seg += 1;
        }
        // W25 (fork-exec): the same stage-marker scans on the
        // tail flush -- a final marker truncated mid-line still
        // counts against its stage's ledger. `w25fx frk fail`
        // is the persona's abort mark, not a fork stage
        // (corr-w25-fork-exec, F-W25FX-REV-2).
        if uart.line(uart.pending()).contains("w25fx frk ")
            && !uart.line(uart.pending()).contains("frk fail")
        {
            w25fx_frk += 1;
        }
        if uart.line(uart.pending()).contains("w25fx cwr ") {
            w25fx_cwr += 1;
        }
        if uart.line(uart.pending()).contains("w25fx exe ") {
            w25fx_exe += 1;
        }
        if uart.line(uart.pending()).contains("w25fx wat ") {
            w25fx_wat += 1;
        }
        if uart.line(uart.pending()).contains("w25fx ech ") {
            w25fx_ech += 1;
        }
        if uart.line(uart.pending()).contains("w25fx cow ") {
            w25fx_cow += 1;
        }
        // W25 (mount-fs): fold the persona's stage mark into its
        // ledger (no-op on other lines).
        w25mf.line(uart.line(uart.pending()));
        // W25 (fileio-persist): the same marker scans on the
        // tail flush.
        if uart.line(uart.pending()).contains("w25fp-mnt-rc=") {
            w25fp_mnt += 1;
        }
        if uart.line(uart.pending()).contains("w25fp-wr-done") {
            w25fp_wr += 1;
        }
        if uart.line(uart.pending()).contains("w25fp-rd-done") {
            w25fp_rd += 1;
        }
        if uart.line(uart.pending()).contains("w25fp-file-match=1") {
            w25fp_ok += 1;
        }
        if uart.line(uart.pending()).contains("W25FP-FILE-MARKER") {
            w25fp_mk += 1;
        }
        // W25 (file-mmap): the same stage scans on the tail
        // flush -- a final marker truncated mid-line still
        // counts against its stage's ledger.
        if uart.line(uart.pending()).contains("w25fm-mnt-rc=0") {
            w25fm_mnt += 1;
        }
        if uart.line(uart.pending()).contains("w25fm w map va=") {
            w25fm_map += 1;
        }
        if uart.line(uart.pending()).contains("w25fm w wr ") {
            w25fm_wrt += 1;
        }
        if uart.line(uart.pending()).contains("w25fm w syn ") {
            w25fm_syn += 1;
        }
        if uart.line(uart.pending()).contains("w25fm w fsy ") {
            w25fm_fsy += 1;
        }
        if uart.line(uart.pending()).contains("w25fm w dsy ") {
            w25fm_dsy += 1;
        }
        if uart.line(uart.pending()).contains("w25fm w prv ") {
            w25fm_prv += 1;
        }
        if uart.line(uart.pending()).contains("w25fm w bus ") {
            w25fm_bus += 1;
        }
        if uart.line(uart.pending()).contains("w25fm v rd ") {
            w25fm_vrd += 1;
        }
        if uart.line(uart.pending()).contains("w25fm v-done match=1") {
            w25fm_ok += 1;
        }
        if uart.line(uart.pending()).contains("W25FM-SHARED") {
            w25fm_mk += 1;
        }
        if uart.line(uart.pending()).contains("w25fm-w-fed") {
            w25fm_wf += 1;
        }
        if uart.line(uart.pending()).contains("w25fm-v-fed") {
            w25fm_vf += 1;
        }
        // W25 (mmap-fault): the same stage-marker scans on the
        // tail flush -- a final marker truncated mid-line still
        // counts against its stage's ledger. The `<stage> fail`
        // abort marks never count as their stages.
        if uart.line(uart.pending()).contains("w25mm ins ")
            && !uart.line(uart.pending()).contains("ins fail")
        {
            w25mm_ins += 1;
        }
        if uart.line(uart.pending()).contains("w25mm map ")
            && !uart.line(uart.pending()).contains("map fail")
        {
            w25mm_map += 1;
        }
        if uart.line(uart.pending()).contains("w25mm dmd ") {
            w25mm_dmd += 1;
        }
        if uart.line(uart.pending()).contains("w25mm ptn ")
            && !uart.line(uart.pending()).contains("ptn fail")
        {
            w25mm_ptn += 1;
        }
        if uart.line(uart.pending()).contains("w25mm dlv ") {
            w25mm_dlv += 1;
        }
        if uart.line(uart.pending()).contains("w25mm adr ") {
            w25mm_adr += 1;
        }
        if uart.line(uart.pending()).contains("w25mm rw2 ")
            && !uart.line(uart.pending()).contains("rw2 fail")
        {
            w25mm_rw2 += 1;
        }
        if uart.line(uart.pending()).contains("w25mm unm ")
            && !uart.line(uart.pending()).contains("unm fail")
        {
            w25mm_unm += 1;
        }
        // W25 (unix-socket): the AF_UNIX chain's stage markers,
        // mirrored for the tail flush -- same needles and the
        // same `<stage> fail` exclusions as the live-line arm.
        if uart.line(uart.pending()).contains("w25ux sp ")
            && !uart.line(uart.pending()).contains("sp fail")
        {
            w25ux_sp += 1;
        }
        if uart.line(uart.pending()).contains("w25ux sel ")
            && !uart.line(uart.pending()).contains("sel fail")
        {
            w25ux_sel += 1;
        }
        if uart.line(uart.pending()).contains("w25ux a2b ")
            && !uart.line(uart.pending()).contains("a2b fail")
        {
            w25ux_a2b += 1;
        }
        if uart.line(uart.pending()).contains("w25ux pol ")
            && !uart.line(uart.pending()).contains("pol fail")
        {
            w25ux_pol += 1;
        }
        if uart.line(uart.pending()).contains("w25ux b2a ")
            && !uart.line(uart.pending()).contains("b2a fail")
        {
            w25ux_b2a += 1;
        }
        if uart.line(uart.pending()).contains("w25ux scs ")
            && !uart.line(uart.pending()).contains("scs fail")
        {
            w25ux_scs += 1;
        }
        if uart.line(uart.pending()).contains("w25ux scr ")
            && !uart.line(uart.pending()).contains("scr fail")
        {
            w25ux_scr += 1;
        }
        if uart.line(uart.pending()).contains("w25ux off ")
            && !uart.line(uart.pending()).contains("off fail")
        {
            w25ux_off += 1;
        }
        // W25 (fd-notify): the same stage-marker scans on the
        // tail flush -- a final marker truncated mid-line still
        // counts against its stage's ledger. The `<stage> fail`
        // abort marks never count as their stages.
        if uart.line(uart.pending()).contains("w25fd tcr ")
            && !uart.line(uart.pending()).contains("tcr fail")
        {
            w25fd_tcr += 1;
        }
        if uart.line(uart.pending()).contains("w25fd tst ")
            && !uart.line(uart.pending()).contains("tst fail")
        {
            w25fd_tst += 1;
        }
        if uart.line(uart.pending()).contains("w25fd pol ") {
            w25fd_pol += 1;
        }
        if uart.line(uart.pending()).contains("w25fd twt ") {
            w25fd_twt += 1;
        }
        if uart.line(uart.pending()).contains("w25fd tpr ") {
            w25fd_tpr += 1;
        }
        if uart.line(uart.pending()).contains("w25fd efd ")
            && !uart.line(uart.pending()).contains("efd fail")
        {
            w25fd_efd += 1;
        }
        if uart.line(uart.pending()).contains("w25fd acc ") {
            w25fd_acc += 1;
        }
        if uart.line(uart.pending()).contains("w25fd sem ")
            && !uart.line(uart.pending()).contains("sem fail")
        {
            w25fd_sem += 1;
        }
        if uart.line(uart.pending()).contains("w25fd sct ") {
            w25fd_sct += 1;
        }
        if uart.line(uart.pending()).contains("w25fd sbk ")
            && !uart.line(uart.pending()).contains("sbk fail")
        {
            w25fd_sbk += 1;
        }
        if uart.line(uart.pending()).contains("w25fd ins ")
            && !uart.line(uart.pending()).contains("ins fail")
        {
            w25fd_ins += 1;
        }
        if uart.line(uart.pending()).contains("w25fd sfd ")
            && !uart.line(uart.pending()).contains("sfd fail")
        {
            w25fd_sfd += 1;
        }
        if uart.line(uart.pending()).contains("w25fd kil ")
            && !uart.line(uart.pending()).contains("kil fail")
        {
            w25fd_kil += 1;
        }
        if uart.line(uart.pending()).contains("w25fd srd ") {
            w25fd_srd += 1;
        }
        if uart.line(uart.pending()).contains("w25fd sdr ") {
            w25fd_sdr += 1;
        }
        if uart.line(uart.pending()).contains("w25fd dlv ") {
            w25fd_dlv += 1;
        }
        // W25 (pthread): the same stage-marker scans on the
        // tail flush -- a final marker truncated mid-line
        // still counts against its stage's ledger. The
        // `<stage> fail` abort marks never count as their
        // stages.
        if uart.line(uart.pending()).contains("w25pt map ")
            && !uart.line(uart.pending()).contains("map fail")
        {
            w25pt_map += 1;
        }
        if uart.line(uart.pending()).contains("w25pt tl0 ") {
            w25pt_tl0 += 1;
        }
        if uart.line(uart.pending()).contains("w25pt crt ")
            && !uart.line(uart.pending()).contains("crt fail")
        {
            w25pt_crt += 1;
        }
        if uart.line(uart.pending()).contains("w25pt jn ") {
            w25pt_jn += 1;
        }
        if uart.line(uart.pending()).contains("w25pt mtx ") {
            w25pt_mtx += 1;
        }
        if uart.line(uart.pending()).contains("w25pt tls ") {
            w25pt_tls += 1;
        }
        if uart.line(uart.pending()).contains("w25pt det ") {
            w25pt_det += 1;
        }
        if uart.line(uart.pending()).contains("w25pt shm ") {
            w25pt_shm += 1;
        }
        if uart.line(uart.pending()).contains("w25pt unm ")
            && !uart.line(uart.pending()).contains("unm fail")
        {
            w25pt_unm += 1;
        }
        // W25 (epoll): the same stage-marker scans on the
        // tail flush -- a final marker truncated mid-line
        // still counts against its stage's ledger. The
        // `<stage> fail` abort marks never count as their
        // stages.
        if uart.line(uart.pending()).contains("w25ep epc ")
            && !uart.line(uart.pending()).contains("epc fail")
        {
            w25ep_epc += 1;
        }
        if uart.line(uart.pending()).contains("w25ep tfd ")
            && !uart.line(uart.pending()).contains("tfd fail")
        {
            w25ep_tfd += 1;
        }
        if uart.line(uart.pending()).contains("w25ep add ")
            && !uart.line(uart.pending()).contains("add fail")
        {
            w25ep_add += 1;
        }
        if uart.line(uart.pending()).contains("w25ep arm ")
            && !uart.line(uart.pending()).contains("arm fail")
        {
            w25ep_arm += 1;
        }
        if uart.line(uart.pending()).contains("w25ep wt1 ") {
            w25ep_wt1 += 1;
        }
        if uart.line(uart.pending()).contains("w25ep lvl ") {
            w25ep_lvl += 1;
        }
        if uart.line(uart.pending()).contains("w25ep trd ") {
            w25ep_trd += 1;
        }
        if uart.line(uart.pending()).contains("w25ep mod ")
            && !uart.line(uart.pending()).contains("mod fail")
        {
            w25ep_mod += 1;
        }
        if uart.line(uart.pending()).contains("w25ep efd ")
            && !uart.line(uart.pending()).contains("efd fail")
        {
            w25ep_efd += 1;
        }
        if uart.line(uart.pending()).contains("w25ep ead ")
            && !uart.line(uart.pending()).contains("ead fail")
        {
            w25ep_ead += 1;
        }
        if uart.line(uart.pending()).contains("w25ep evl ") {
            w25ep_evl += 1;
        }
        if uart.line(uart.pending()).contains("w25ep del ")
            && !uart.line(uart.pending()).contains("del fail")
        {
            w25ep_del += 1;
        }
        if uart.line(uart.pending()).contains("w25ep sp ")
            && !uart.line(uart.pending()).contains("sp fail")
        {
            w25ep_sp += 1;
        }
        if uart.line(uart.pending()).contains("w25ep eta ")
            && !uart.line(uart.pending()).contains("eta fail")
        {
            w25ep_eta += 1;
        }
        if uart.line(uart.pending()).contains("w25ep et1 ") {
            w25ep_et1 += 1;
        }
        if uart.line(uart.pending()).contains("w25ep et2 ") {
            w25ep_et2 += 1;
        }
        if uart.line(uart.pending()).contains("w25ep et3 ") {
            w25ep_et3 += 1;
        }
        // W25 (fifo-pipe): the named-pipe chain's stage markers
        // (space-form `w25fp <stage>`; the `w25fp-`-dash
        // namespace above is w25-fileio-persist's). `<stage>
        // fail` abort marks never count.
        if uart.line(uart.pending()).contains("w25fp init ")
            && !uart.line(uart.pending()).contains("init fail")
        {
            w25fp_ini += 1;
        }
        if uart.line(uart.pending()).contains("w25fp pw ")
            && !uart.line(uart.pending()).contains("pw fail")
        {
            w25fp_pw += 1;
        }
        if uart.line(uart.pending()).contains("w25fp mnt ")
            && !uart.line(uart.pending()).contains("mnt fail")
        {
            w25fp_mntr += 1;
        }
        if uart.line(uart.pending()).contains("w25fp mkn ")
            && !uart.line(uart.pending()).contains("mkn fail")
        {
            w25fp_mkn += 1;
        }
        if uart.line(uart.pending()).contains("w25fp stt ")
            && !uart.line(uart.pending()).contains("stt fail")
        {
            w25fp_stt += 1;
        }
        if uart.line(uart.pending()).contains("w25fp frk ")
            && !uart.line(uart.pending()).contains("frk fail")
        {
            w25fp_frk += 1;
        }
        if uart.line(uart.pending()).contains("w25fp chk ") {
            w25fp_chk += 1;
        }
        if uart.line(uart.pending()).contains("w25fp opw ")
            && !uart.line(uart.pending()).contains("opw fail")
        {
            w25fp_opw += 1;
        }
        if uart.line(uart.pending()).contains("w25fp wrr ") {
            w25fp_wrr += 1;
        }
        if uart.line(uart.pending()).contains("w25fp nbr ")
            && !uart.line(uart.pending()).contains("nbr fail")
        {
            w25fp_nbr += 1;
        }
        if uart.line(uart.pending()).contains("w25fp nbb ") {
            w25fp_nbb += 1;
        }
        if uart.line(uart.pending()).contains("w25fp pol ") {
            w25fp_pol += 1;
        }
        if uart.line(uart.pending()).contains("w25fp b2a ") {
            w25fp_b2a += 1;
        }
        if uart.line(uart.pending()).contains("w25fp rep ") {
            w25fp_rep += 1;
        }
        if uart.line(uart.pending()).contains("w25fp all ") {
            w25fp_all += 1;
        }
        // w25fc: the forked child side -- `orw` the pre-open
        // mark, `ord`/`rdd` the fifo1 open-return + payload
        // drain, `o2w`/`w2r` the fifo2 writer open + payload
        // write.
        if uart.line(uart.pending()).contains("w25fc orw") {
            w25fc_orw += 1;
        }
        if uart.line(uart.pending()).contains("w25fc ord ") {
            w25fc_ord += 1;
        }
        if uart.line(uart.pending()).contains("w25fc rdd ") {
            w25fc_rdd += 1;
        }
        if uart.line(uart.pending()).contains("w25fc o2w ") {
            w25fc_o2w += 1;
        }
        if uart.line(uart.pending()).contains("w25fc w2r ") {
            w25fc_w2r += 1;
        }
        // w25lk: the fcntl-lock parent side -- the mount/open/
        // lock chain, the wake poll, the split/merge probes,
        // the OFD verdict, the reap + aggregate. `<stage> fail`
        // abort marks never count.
        if uart.line(uart.pending()).contains("w25lk init ")
            && !uart.line(uart.pending()).contains("init fail")
        {
            w25lk_ini += 1;
        }
        if uart.line(uart.pending()).contains("w25lk pw ")
            && !uart.line(uart.pending()).contains("pw fail")
        {
            w25lk_pw += 1;
        }
        if uart.line(uart.pending()).contains("w25lk mnt ")
            && !uart.line(uart.pending()).contains("mnt fail")
        {
            w25lk_mnt += 1;
        }
        if uart.line(uart.pending()).contains("w25lk opn ")
            && !uart.line(uart.pending()).contains("opn fail")
        {
            w25lk_opn += 1;
        }
        if uart.line(uart.pending()).contains("w25lk lk1 ")
            && !uart.line(uart.pending()).contains("lk1 fail")
        {
            w25lk_lk1 += 1;
        }
        if uart.line(uart.pending()).contains("w25lk frk ")
            && !uart.line(uart.pending()).contains("frk fail")
        {
            w25lk_frk += 1;
        }
        if uart.line(uart.pending()).contains("w25lk chk ") {
            w25lk_chk += 1;
        }
        if uart.line(uart.pending()).contains("w25lk unl ") {
            w25lk_unl += 1;
        }
        if uart.line(uart.pending()).contains("w25lk spl ") {
            w25lk_spl += 1;
        }
        if uart.line(uart.pending()).contains("w25lk mrg ") {
            w25lk_mrg += 1;
        }
        if uart.line(uart.pending()).contains("w25lk ofd ") {
            w25lk_ofd += 1;
        }
        if uart.line(uart.pending()).contains("w25lk rep ") {
            w25lk_rep += 1;
        }
        if uart.line(uart.pending()).contains("w25lk all ") {
            w25lk_all += 1;
        }
        // w25lc: the forked child side -- `cnf` the -EAGAIN
        // conflict, `own` the owner probe, `lkw` the bare
        // pre-block mark, `wkw` the woken acquire, `spx`/`mgx`
        // the split and re-lock.
        if uart.line(uart.pending()).contains("w25lc cnf ") {
            w25lc_cnf += 1;
        }
        if uart.line(uart.pending()).contains("w25lc own ") {
            w25lc_own += 1;
        }
        if uart.line(uart.pending()).contains("w25lc lkw") {
            w25lc_lkw += 1;
        }
        if uart.line(uart.pending()).contains("w25lc wkw ") {
            w25lc_wkw += 1;
        }
        if uart.line(uart.pending()).contains("w25lc spx ") {
            w25lc_spx += 1;
        }
        if uart.line(uart.pending()).contains("w25lc mgx ") {
            w25lc_mgx += 1;
        }
        // W25 (inotify): the same stage-marker scans on the tail
        // flush -- a final marker truncated mid-line still counts
        // against its stage's ledger. `<stage> fail` abort marks
        // never count as their stages.
        if uart.line(uart.pending()).contains("w25in init ")
            && !uart.line(uart.pending()).contains("init fail")
        {
            w25in_ini += 1;
        }
        if uart.line(uart.pending()).contains("w25in pw ")
            && !uart.line(uart.pending()).contains("pw fail")
        {
            w25in_pw += 1;
        }
        if uart.line(uart.pending()).contains("w25in mnt ")
            && !uart.line(uart.pending()).contains("mnt fail")
        {
            w25in_mnt += 1;
        }
        if uart.line(uart.pending()).contains("w25in mkd ")
            && !uart.line(uart.pending()).contains("mkd fail")
        {
            w25in_mkd += 1;
        }
        if uart.line(uart.pending()).contains("w25in ino ")
            && !uart.line(uart.pending()).contains("ino fail")
        {
            w25in_ino += 1;
        }
        if uart.line(uart.pending()).contains("w25in adw ")
            && !uart.line(uart.pending()).contains("adw fail")
        {
            w25in_adw += 1;
        }
        if uart.line(uart.pending()).contains("w25in cre ") {
            w25in_cre += 1;
        }
        if uart.line(uart.pending()).contains("w25in mod ") {
            w25in_mod += 1;
        }
        if uart.line(uart.pending()).contains("w25in att ") {
            w25in_att += 1;
        }
        if uart.line(uart.pending()).contains("w25in mov ") {
            w25in_mov += 1;
        }
        if uart.line(uart.pending()).contains("w25in del ") {
            w25in_del += 1;
        }
        if uart.line(uart.pending()).contains("w25in ega ") {
            w25in_ega += 1;
        }
        if uart.line(uart.pending()).contains("w25in rmw ") {
            w25in_rmw += 1;
        }
        if uart.line(uart.pending()).contains("w25in sup ") {
            w25in_sup += 1;
        }
        if uart.line(uart.pending()).contains("w25in all ") {
            w25in_all += 1;
        }
        // W25 (sysv-shm): same needles as the exit-loop site --
        // the parent's `w25ss` stage lines and the child's
        // `w25sc` lines; `<stage> fail` aborts never count.
        if uart.line(uart.pending()).contains("w25ss init ")
            && !uart.line(uart.pending()).contains("init fail")
        {
            w25ss_ini += 1;
        }
        if uart.line(uart.pending()).contains("w25ss get ")
            && !uart.line(uart.pending()).contains("get fail")
        {
            w25ss_get += 1;
        }
        if uart.line(uart.pending()).contains("w25ss at ")
            && !uart.line(uart.pending()).contains("at fail")
        {
            w25ss_at += 1;
        }
        if uart.line(uart.pending()).contains("w25ss frk ")
            && !uart.line(uart.pending()).contains("frk fail")
        {
            w25ss_frk += 1;
        }
        if uart.line(uart.pending()).contains("w25ss nt3 ") {
            w25ss_nt3 += 1;
        }
        if uart.line(uart.pending()).contains("w25ss b2a ") {
            w25ss_b2a += 1;
        }
        if uart.line(uart.pending()).contains("w25ss rp ") {
            w25ss_rp += 1;
        }
        if uart.line(uart.pending()).contains("w25ss nt1 ") {
            w25ss_nt1 += 1;
        }
        if uart.line(uart.pending()).contains("w25ss dt ") {
            w25ss_dt += 1;
        }
        if uart.line(uart.pending()).contains("w25ss nt0 ") {
            w25ss_nt0 += 1;
        }
        if uart.line(uart.pending()).contains("w25ss rm ") {
            w25ss_rm += 1;
        }
        if uart.line(uart.pending()).contains("w25ss rmv ") {
            w25ss_rmv += 1;
        }
        if uart.line(uart.pending()).contains("w25ss all ") {
            w25ss_all += 1;
        }
        if uart.line(uart.pending()).contains("w25sc cat ")
            && !uart.line(uart.pending()).contains("cat fail")
        {
            w25sc_cat += 1;
        }
        if uart.line(uart.pending()).contains("w25sc chk ") {
            w25sc_chk += 1;
        }
        if uart.line(uart.pending()).contains("w25sc wr ") {
            w25sc_wr += 1;
        }
        if uart.line(uart.pending()).contains("w25sc cdt ") {
            w25sc_cdt += 1;
        }
        if uart.line(uart.pending()).contains("w25mq init ") {
            w25mq_ini += 1;
        }
        if uart.line(uart.pending()).contains("w25mq opn ")
            && !uart.line(uart.pending()).contains("opn fail")
        {
            w25mq_opn += 1;
        }
        if uart.line(uart.pending()).contains("w25mq att ") {
            w25mq_att += 1;
        }
        if uart.line(uart.pending()).contains("w25mq ega ") {
            w25mq_ega += 1;
        }
        if uart.line(uart.pending()).contains("w25mq snd ") {
            w25mq_snd += 1;
        }
        if uart.line(uart.pending()).contains("w25mq ful ") {
            w25mq_ful += 1;
        }
        if uart.line(uart.pending()).contains("w25mq rcv ") {
            w25mq_rcv += 1;
        }
        if uart.line(uart.pending()).contains("w25mq nfy ") {
            w25mq_nfy += 1;
        }
        if uart.line(uart.pending()).contains("w25mq tmo ") {
            w25mq_tmo += 1;
        }
        if uart.line(uart.pending()).contains("w25mq inh ") {
            w25mq_inh += 1;
        }
        if uart.line(uart.pending()).contains("w25mq unl ") {
            w25mq_unl += 1;
        }
        if uart.line(uart.pending()).contains("w25mq all ") {
            w25mq_all += 1;
        }
        // W25 (splice): same needles as the exit-loop site --
        // the `w25sp` stage lines; `<stage> fail` aborts never
        // count.
        if uart.line(uart.pending()).contains("w25sp init ") {
            w25sp_ini += 1;
        }
        if uart.line(uart.pending()).contains("w25sp pw ")
            && !uart.line(uart.pending()).contains("pw fail")
        {
            w25sp_pw += 1;
        }
        if uart.line(uart.pending()).contains("w25sp mnt ")
            && !uart.line(uart.pending()).contains("mnt fail")
        {
            w25sp_mnt += 1;
        }
        if uart.line(uart.pending()).contains("w25sp mkf ")
            && !uart.line(uart.pending()).contains("mkf fail")
        {
            w25sp_mkf += 1;
        }
        if uart.line(uart.pending()).contains("w25sp pip ")
            && !uart.line(uart.pending()).contains("pip fail")
        {
            w25sp_pip += 1;
        }
        if uart.line(uart.pending()).contains("w25sp sp1 ") {
            w25sp_sp1 += 1;
        }
        if uart.line(uart.pending()).contains("w25sp sp2 ") {
            w25sp_sp2 += 1;
        }
        if uart.line(uart.pending()).contains("w25sp cmp ") {
            w25sp_cmp += 1;
        }
        if uart.line(uart.pending()).contains("w25sp ein ") {
            w25sp_ein += 1;
        }
        if uart.line(uart.pending()).contains("w25sp eou ") {
            w25sp_eou += 1;
        }
        if uart.line(uart.pending()).contains("w25sp vms ") {
            w25sp_vms += 1;
        }
        if uart.line(uart.pending()).contains("w25sp tee ") {
            w25sp_tee += 1;
        }
        if uart.line(uart.pending()).contains("w25sp all ") {
            w25sp_all += 1;
        }
        print("[guest] ");
        print(uart.line(uart.pending()));
        print("\n");
        uart.clear();
    }
    #[cfg(feature = "ext-smp-ipi")]
    {
        // w25-vcpu-inject: the leg's teardown probe rides the
        // real ICR decode once, at census time, so `icr=` and
        // `bound=` stay frozen names. `lapic` is the BSP's unit.
        smp.w25inj_probe(&mut lapic);
        smp.finish(exits, &lapic);
    }
    print("[vmm_smoke] w4 run done: exits=");
    print_u64(exits);
    print(" guest_bytes=");
    print_u64(guest_bytes);
    print(" unsupported_msrs=");
    print_u64(unsupported_msr);
    print("\n");
    // W11 census: how far the trap-and-emulate path got -- serviced
    // accesses, fired comparators, drained injects, undecoded insns.
    print("[vmm_smoke] w11 done: mmio_logs=");
    print_u64(w11_mmio_logs);
    print(" hpet_fired=");
    print_u64(hpet.fired());
    print(" ioapic_delivered=");
    print_u64(ioapic.delivered());
    print(" undecoded=");
    print_u64(w11_undecoded);
    print("\n");
    // W12 census (union): the legacy-timing legs -- ch0 IRQ0 edges
    // produced by the PIT model, RTC IRQ8 fires (periodic +
    // update-ended), the emulated wall-clock seconds the CMOS clock
    // advanced, plus the virtio-net presented/drain/reset counters.
    print("[vmm_smoke] w12 done: pit_edges=");
    print_u64(w12_pit_edges);
    print(" rtc_fires=");
    print_u64(w12_rtc_fires);
    print(" rtc_seconds=");
    print_u64(rtc.seconds_elapsed());
    print(" pit_claimed=");
    print_u64(pit.irq0_claimed() as u64);
    print(" present=");
    print_u64(if w12_present { 1 } else { 0 });
    print(" tx_chunks=");
    print_u64(w12_wire.tx_chunks);
    print(" tx_bytes=");
    print_u64(w12_wire.tx_bytes);
    print(" needs_reset=");
    print_u64(if w12_net.transport().needs_reset() { 1 } else { 0 });
    print(" notify_pages=");
    print_u64(u64::from(w12_notify_map.count_ones()));
    print("\n");
    // W13 census: the PIC pair's ledger — device-line asserts seen,
    // vectors actually handed to the inject door, deliveries still
    // latched (pending or IF-held), spurious IR2 resolves, and the
    // guest's final mask pair.
    print("[vmm_smoke] w13 done: pic_raises=");
    print_u64(pic.raises());
    print(" pic_injects=");
    print_u64(w13_pic_injects);
    print(" pic_out=");
    print_u64(u64::from(pic.pending_out()));
    print(" pic_spurious=");
    print_u64(pic.spurious());
    print(" pic_imr=");
    print_hex(u64::from(pic.imr16()));
    print("\n");
    // W13 census: the UART RX datapath -- wire->RBR deliveries, guest
    // drains, overruns, INTR rising edges seen by the door, pin-4
    // injects the drain delivered, and whether the scripted input
    // armed.
    print("[vmm_smoke] w13 done: rx_delivered=");
    print_u64(uart_rx.rx_delivered());
    print(" rbr_reads=");
    print_u64(uart_rx.rbr_reads());
    print(" oe=");
    print_u64(uart_rx.overruns());
    print(" irq_edges=");
    print_u64(uart_rx.irq_edges());
    print(" inj4=");
    print_u64(w13_injects);
    print(" armed=");
    print_u64(w13_script_queued as u64);
    print("\n");
    // W14 (console-echo) census: the echo leg's end-to-end ledger
    // -- the same UART counters plus the echo-class TX / token /
    // init-marker fields the w13 line does not carry.
    w14_echo_census(
        &uart_rx,
        w13_injects,
        w14_tx_echo,
        w14_rx_lines,
        w14_init_seen,
    );
    // W20 (shell-interact) census: the staged probe's e2e ledger --
    // queued/accepted bytes, script cursor, token lines, prompt
    // emissions.
    w20_census_print(
        w20_scq,
        w20_script_off,
        W20_SCRIPT.len(),
        w20_rx_lines,
        w20_prompt,
        w20_ier_log,
        &w20_urd,
        &w20_uwd,
        &w21_comx,
        w21_rte4_unmasks,
        w21_rte4_masked_prev,
    );
    // W13 (pci-hostbridge) census: the CF8/CFC mechanism ledger —
    // latch traffic, data-window traffic, the dispatch outcome mix,
    // malformed cycles, and the host bridge's RO-drop count.
    w13_pci_census(&w13_pci, w13_host.ro_writes(), w13_host.malformed());
    // W13 census: the virtio-rng leg -- presented flag, backend fill
    // calls and bytes produced (the deterministic source's ledger --
    // NON-CRYPTOGRAPHIC, named in the ADR), latched reset, doorbell
    // page armed.
    print("[vmm_smoke] w13 done: rng_present=");
    print_u64(if w13_present { 1 } else { 0 });
    print(" rng_fills=");
    print_u64(w13_entropy.fills);
    print(" rng_bytes=");
    print_u64(w13_entropy.bytes);
    print(" rng_needs_reset=");
    print_u64(if w13_rng.transport().needs_reset() {
        1
    } else {
        0
    });
    print(" rng_notify=");
    print_u64(if w13_notify_gpa != 0 { 1 } else { 0 });
    print(" req=");
    print_u64(w19_rng_req);
    print("\n");
    // W14 census (virtio-blk E2E): the datapath ledger -- queue live,
    // doorbell maps + kicks, chain completions and idle polls, the
    // decoded request-type buckets, sectors moved in/out, status
    // bytes, door decisions applied through the inject door, named
    // service errors, the staged probe script's accepted bytes, and
    // the NEEDS_RESET latch at teardown.
    w14_census_print(w11_present, &w11_blk, &w14_cen);
    // W15 (blk-mount) census: the bind-progression verdict -- the
    // spec status byte's bit accumulator, transitions, the
    // FEATURES_OK latch and feature bitmaps, the guest-line tokens.
    if w11_present {
        w15_blk_bind_print(&w11_blk, &w15_blk_bind);
    }
    // W22 (blk-persist) census: the per-boot datapath split -- the
    // reset-commit snapshot vs the run totals split the ledger into
    // boot-1 and boot-2 figures; the image-backing delta against the
    // initramfs' pristine member copy names which sectors actually
    // landed on the backing; and each diverged sector dumps verbatim
    // (`w22 img wb`) so a host tool can apply them onto the authored
    // image file -- the write-back channel this architecture has.
    let mut delta_secs = 0u64;
    let mut wb_lines = 0u64;
    if w11_present && w22_img_len != 0 {
        print("[vmm_smoke] w22 b2 in=");
        print_u64(w14_cen.req_in - w22_b1_in);
        print(" rsec=");
        print_u64(w14_cen.sec_r - w22_b1_rsec);
        print(" dsc=");
        print_u64(w14_cen.dsc - w22_b1_dsc);
        print(" chains=");
        print_u64(w14_cen.chains - w22_b1_chains);
        print("\n");
        let hex = b"0123456789abcdef";
        for sec in 0..(w22_img_len / 512) {
            let same = unsafe {
                let live = core::slice::from_raw_parts(
                    (W11_DISK_VA + sec * 512) as *const u8,
                    512,
                );
                let pri = core::slice::from_raw_parts(
                    (w22_img_ref_va + sec * 512) as *const u8,
                    512,
                );
                live == pri
            };
            if !same {
                delta_secs += 1;
                if wb_lines < 16 {
                    print("[vmm_smoke] w22 img wb sec=");
                    print_hex(sec);
                    print(" ");
                    let mut buf = [0u8; 1024];
                    for i in 0..512usize {
                        let v = unsafe {
                            *((W11_DISK_VA + sec * 512 + i as u64)
                                as *const u8)
                        };
                        buf[i * 2] = hex[(v >> 4) as usize];
                        buf[i * 2 + 1] = hex[(v & 15) as usize];
                    }
                    // SAFETY: buf is all ASCII hex.
                    unsafe {
                        print(core::str::from_utf8_unchecked(&buf));
                    }
                    print("\n");
                    wb_lines += 1;
                }
            }
        }
        print("[vmm_smoke] w22 img delta_sectors=");
        print_u64(delta_secs);
        print(" dumped=");
        print_u64(wb_lines);
        print("\n");
    }
    print("[vmm_smoke] w22 done: img=");
    print_u64(if w22_img_len != 0 { 1 } else { 0 });
    print(" sectors=");
    print_u64(w11_sectors);
    print(" b1_out=");
    print_u64(w22_b1_out);
    print(" b1_wsec=");
    print_u64(w22_b1_wsec);
    print(" b1_flush=");
    print_u64(w22_b1_flush);
    print(" b2_in=");
    print_u64(w14_cen.req_in - w22_b1_in);
    print(" b2_rsec=");
    print_u64(w14_cen.sec_r - w22_b1_rsec);
    print("\n");
    // w25-blk-write-path census: the guest's own write datapath,
    // judged on the live W11 backing. `out`/`wsec`/`flush` come
    // from the shared w14 counters (run totals -- single boot,
    // so no b1/b2 split applies); `wb` is the teardown img-delta
    // count; `pat` re-derives each window sector byte-for-byte
    // inside the backing frames.
    if w11_present {
        let mut w25_pat = 0u64;
        for sec in W25_WIN_LO..W25_WIN_HI {
            if w25_pattern_sector(sec) {
                w25_pat += 1;
            }
        }
        print("[vmm_smoke] w25 done: img=");
        print_u64(if w22_img_len != 0 { 1 } else { 0 });
        print(" out=");
        print_u64(w14_cen.req_out);
        print(" wsec=");
        print_u64(w14_cen.sec_w);
        print(" flush=");
        print_u64(w14_cen.req_flush);
        print(" wb=");
        print_u64(delta_secs);
        print(" pat=");
        print_u64(w25_pat);
        print(" serr=");
        print_u64(w14_cen.serr);
        print("\n");
    }

    // W14 (virtio MSI-X): per-function delivery-chain census -- every
    // ledger field as run-totals, one line per presented function;
    // the lapic-sink line is the message-write door's own tally.
    w14_msix_done("blk", &w14_blk);
    w14_msix_done("net", &w14_net);
    w14_msix_done("rng", &w14_rng);
    #[cfg(feature = "w22-virtio-console")]
    w14_msix_done("con", &w14_con);
    let mt = lapic.msi_tally();
    print("[vmm_smoke] w14 done: msi_delivered=");
    print_u64(w14_msi_inj);
    print(" msi_seen=");
    print_u64(u64::from(mt.seen));
    print(" latched=");
    print_u64(u64::from(mt.latched));
    print(" nonapic=");
    print_u64(u64::from(mt.nonapic));
    print(" remote=");
    print_u64(u64::from(mt.remote));
    print(" undec=");
    print_u64(u64::from(mt.undecoded));
    print(" illegal=");
    print_u64(u64::from(mt.illegal));
    print(" parked=");
    print_u64(u64::from(mt.parked));
    print("\n");
    // W15 (halt-wake) census: HLT exits that entered the park path,
    // committed wake deliveries through the inject door, resumes out
    // of the park, and the polls the parked leg debited.
    print("[vmm_smoke] w15 done: halt_entries=");
    print_u64(w15_halt_entries);
    print(" wake_deliveries=");
    print_u64(w15_wake_deliveries);
    print(" resumed_exits=");
    print_u64(w15_resumed_exits);
    print(" park_polls=");
    print_u64(w15_park_polls);
    print(" slot_drains=");
    print_u64(w15_slot_drains);
    print("\n");
    // W24 (cpuhp-online): the park-interleave ledger -- AP slices run
    // inside BSP halt polls and the door-open/refuse split the
    // parked wake commits landed on.
    #[cfg(feature = "ext-smp-ipi")]
    {
        print("[vmm_smoke] w24 done: park_steps=");
        print_u64(w24_park_steps);
        print(" park_commits=");
        print_u64(w24_park_commits);
        print(" park_refused=");
        print_u64(w24_park_refused);
        print("\n");
    }
    // W15 (init-runs): the frontier tail -- kernel-high seen?
    // userspace/init exits? first/last user RIP. `first_rip` stays
    // u64::MAX when no ring-3 exit ever landed.
    print("[vmm_smoke] w15 done: kernel_hi=");
    print_u64(w15_kernel_hi as u64);
    print(" user_exits=");
    print_u64(w15_user_exits);
    print(" init_exits=");
    print_u64(w15_init_exits);
    print(" first_rip=");
    print_hex(w15_first_user_rip);
    print(" @exit=");
    print_u64(w15_first_user_exit);
    print(" last_rip=");
    print_hex(w15_last_user_rip);
    print(" exc_lines=");
    print_u64(w15_exc_lines);
    print("\n");
    // W16 (pf-delivery): the trapped-#PF total -- the run's headline
    // figure for the lane (deliveries the guest's own #PF handler
    // consumed; the resolve-and-continue verdict rides the task
    // census + the guest's continued execution, not this count).
    print("[vmm_smoke] w16 done: pf_exits=");
    print_u64(w16_pf_exits);
    print("\n");

    // W16 (nohz-broadcast) census: reason-7 interrupt-window exits
    // observed -- each one is a deferred staged vector finding an
    // interruptible guest boundary after a commit that the prior
    // shape would have eaten as a nested-check entry-fail.
    print("[vmm_smoke] w16 done: window_exits=");
    print_u64(w16_window_exits);
    print("\n");

    // W16 (intx-isr) census: the both-sides INTx chain ledger.
    // `io_raise`/`pic_raise` are the models' own input-side
    // counters (lines presented); `io_dlv`/`pic_dlv` the resolved
    // vectors each handed the drain; `io_out`/`pic_out` the
    // still-latched work at run end; `inj` the door commits for
    // line-class vectors (serviced drain + park wakes); `vec30`
    // the masked-RTE fallback commits; `defer` the passes a
    // latched entry met a full door; `entered` kernel-landing
    // exits counted after a committed inject; `pic_eoi`/`lapic_eoi`
    // the guest's EOI acknowledgments on each controller model;
    // `iir_rd` the guest's ISR-status reads; `deassert` the UART
    // INTR level's falling edges; `noirq` the guest's own
    // unregistered-vector prints; `credit` the producer credit at
    // run end.
    print("[vmm_smoke] w16intx done: io_raise=");
    print_u64(ioapic.asserts());
    print(" io_out=");
    print_u64(u64::from(ioapic.pending_out()));
    print(" io_dlv=");
    print_u64(ioapic.delivered());
    print(" pic_raise=");
    print_u64(pic.raises());
    print(" pic_dlv=");
    print_u64(pic.delivered());
    print(" pic_out=");
    print_u64(u64::from(pic.pending_out()));
    print(" pic_eoi=");
    print_u64(pic.eois());
    print(" inj=");
    print_u64(w16_injects);
    print(" vec30=");
    print_u64(w16_vec30);
    print(" defer=");
    print_u64(w16_deferred);
    print(" entered=");
    print_u64(w15_inj_entries);
    print(" lapic_eoi=");
    print_u64(w16_lapic_eoi);
    print(" iir_rd=");
    print_u64(w16_iir_reads);
    print(" deassert=");
    print_u64(uart_rx.irq_falls());
    print(" noirq=");
    print_u64(w16_noirq);
    print(" wake=");
    print_u64(w15_wake_deliveries);
    print(" credit=");
    print_u64(w16_tick_credit);
    print("\n");

    // W23 (irq-storm) census: every committed door inject by its
    // producer class (`w23_src` index key sits with the
    // declarations), the pin-2 assert outcome classes, the REDTBL
    // rows the guest left unmasked, and the PIC pair's latch
    // state. A storm line the guest printed but no class counted
    // names a door the attribution missed -- that is the deliverable
    // this block exists to disprove.
    print("[vmm_smoke] w23 done: vec30=");
    print_u64(w23_src[0]);
    print(" io=");
    print_u64(w23_src[1]);
    print(" pic=");
    print_u64(w23_src[2]);
    print(" nmi=");
    print_u64(w23_src[3]);
    print(" ipi=");
    print_u64(w23_src[4]);
    print(" due=");
    print_u64(w23_src[5]);
    print(" wake=");
    print_u64(w23_src[6]);
    print(" refl=");
    print_u64(w23_src[7]);
    print(" out acc=");
    print_u64(w23_out[0]);
    print(" mdrop=");
    print_u64(w23_out[1]);
    print(" pend=");
    print_u64(w23_out[2]);
    print(" filt=");
    print_u64(w23_out[3]);
    // W24 (guest-tick): real TSC-deadline fires latched + park
    // polls spent on armed deadlines -- the fire/delivery split
    // is the lane's own census (fires must not exceed due+wake
    // on a run where every fire delivered).
    print(" fires=");
    print_u64(lapic.tsc_fires());
    print(" apolls=");
    print_u64(w24_apolls);
    print("\n");
    print("[vmm_smoke] w23 rte:");
    for pin in 0..ioapic_guest::PIN_COUNT {
        let r = ioapic_guest::IoApic::decode_rte(pin, ioapic.rte(pin));
        if !r.masked || r.vector != 0 {
            print(" ");
            print_u64(u64::from(pin));
            print("=v0x");
            print_hex(u64::from(r.vector));
            if r.masked {
                print(",m");
            }
            if r.level {
                print(",l");
            }
        }
    }
    print(" pend=0x");
    print_hex(u64::from(ioapic.pend_bits()));
    print(" irr=0x");
    print_hex(u64::from(ioapic.irr_bits()));
    print("\n");
    let (w23_icw2m, w23_icw2s) = pic.icw2_pair();
    let (w23_lq, w23_lv) = pic.last_delivery();
    print("[vmm_smoke] w23 pic: init=");
    print_u64(pic.initialized() as u64);
    print(" icw2=0x");
    print_hex(u64::from(w23_icw2m));
    print("/0x");
    print_hex(u64::from(w23_icw2s));
    print(" imr=0x");
    print_hex(u64::from(pic.imr16()));
    print(" spur=");
    print_u64(pic.spurious());
    print(" last irq=");
    print_u64(u64::from(w23_lq));
    print(" vec=0x");
    print_hex(u64::from(w23_lv));
    print("\n");

    // W15 (syscall-delivery) census: guest-initiated low->high
    // crossings (syscall/sysenter entries), high->low crossings
    // (returns -- the recorded site is the first user RIP after the
    // kernel span, the kernel->user landing evidence), the
    // inject-debited landings, the EFER.SCE arm flag, and the
    // distinct-site fills (site_ovf counts drops past the caps).
    print("[vmm_smoke] w15 sys done: entries=");
    print_u64(w15_sys_entries);
    print(" returns=");
    print_u64(w15_sys_returns);
    print(" injected=");
    print_u64(w15_inj_entries);
    print(" efer_sce=");
    print_u64(w15_efer_sce_seen as u64);
    print(" esites=");
    print_u64(w15_entry_site_n as u64);
    print(" rsites=");
    print_u64(w15_return_site_n as u64);
    print(" site_ovf=");
    print_u64(w15_site_ovf);
    print("\n");
    // W15 (net-bind) census: the e2e ledger — enumeration, the
    // negotiation-surface classes, doorbell kicks, model-door
    // chains in both directions, inject-door dispositions, and
    // the staged script's queued bytes.
    w15net_done(&w12_net, w12_wire, w15_cen, &w14_net);
    // W17 (userspace-bind) census: the blk/rng slots' negotiation
    // ledgers land beside the net line -- cfg/io totals, the
    // register-class depth, doorbell kicks.
    w17io_done("blk", &w17_blk);
    w17io_done("rng", &w17_rng);
    #[cfg(feature = "w22-virtio-console")]
    {
        // W24: drain the wire tail before the census counts lines --
        // an unterminated shell prompt or response fragment still
        // buffered in the assembler is guest output the wire
        // carried; emit it as the closing `[VMM][hvc0]` line (the
        // mid-waypoint census sites keep their unflushed count).
        w22_sink.flush();
        w22con_done(w22_present, w22_con, &w22_sink, &w22_led);
        w24hvc0_done(w24_hvc0in);
        w25sh_done(&w25_sh_feed);
        w17io_done("con", &w22_io);
    }

    // W17 (clean-reboot) census: the reset-door ledger -- latched
    // requests per door, commits run, defers on a busy inject door
    // (w19: or a busy SYS_VM_RESET transaction), typed refusals of
    // the op, any still-latched request at run end, the last
    // committed boot generation, and the staged reboot-script's
    // queued bytes.
    print("[vmm_smoke] w17r done: reqs=");
    print_u64(w17r_reqs);
    print(" kbd=");
    print_u64(w17r_kbd);
    print(" cf9=");
    print_u64(w17r_cf9);
    print(" triple=");
    print_u64(w17r_triple);
    print(" commit=");
    print_u64(w17r_commit);
    print(" defer=");
    print_u64(w17r_defer);
    print(" refused=");
    print_u64(w17r_refused);
    print(" gen=");
    print_u64(w19_last_gen);
    print(" pending=");
    print_u64(if w17r_pending { 1 } else { 0 });
    print(" script=");
    print_u64(w17r_script_off as u64);
    print("/");
    print_u64(W17_SCRIPT.len() as u64);
    print("\n");

    // W19 (second-boot): the lane's own tail -- reset commits, the
    // named stage the rebooted guest reached, the busy-TSS scrubs
    // spent, and the exit counter where the run closed.
    print("[vmm_smoke] w19sb done: resets=");
    print_u64(w17r_commit);
    print(" stage=");
    print(W19SB_STAGE_NAMES[w19sb_stage as usize]);
    print(" exits=");
    print_u64(exits);
    print(" scrubs=");
    print_u64(w19sb_scrubs);
    print("\n");

    // W21 (efer-door) census: vector-0x0d exception exits the run
    // delivered (the fold-refused EFER WRMSR rides this count beside
    // the guest's own GPFs) and the legal EFER writes the msr arm
    // applied.
    print("[vmm_smoke] w21 done: gp=");
    print_u64(w21_gp);
    print(" efer_ok=");
    print_u64(w21_efer_writes);
    print("\n");

    // W21 (cf9-reset) census: the reset-door touch ledger -- every
    // trapped touch of the door ports by direction, latched or not.
    // The w17r line above carries the firing side (reqs/commit/gen);
    // this carries the reaching side -- which door the guest's own
    // reboot path and the staged probes actually wrote.
    print("[vmm_smoke] w21cf9 done: d60=");
    print_u64(w21d_d60);
    print(" krd=");
    print_u64(w21d_krd);
    print(" kwr=");
    print_u64(w21d_kwr);
    print(" f92=");
    print_u64(w21d_f92);
    print(" crd=");
    print_u64(w21d_crd);
    print(" cwr=");
    print_u64(w21d_cwr);
    print("\n");

    // W25 (acpi-poweroff) census: the PM1a fixed-register ledger --
    // event-block writes/reads (the guest's init status clears and
    // enable arms), control-block writes/reads
    // (`acpi_hw_register_read` is served the latch), the count of
    // SLP_EN-bearing writes, the decoded SLP_TYP of the last enable
    // write, and the exit stamp the S5 door parked the vCPU at --
    // `none` names the guest never reaching the door (the
    // poweroff-request absence itself is the verdict), a number
    // names a clean S5 park. Every PM1a touch is counted; only the
    // pre-door traffic prints under the bound.
    print("[vmm_smoke] w25 done: evt_w=");
    print_u64(w25_evt_w);
    print(" evt_r=");
    print_u64(w25_evt_r);
    print(" cnt_w=");
    print_u64(w25_cnt_w);
    print(" cnt_r=");
    print_u64(w25_cnt_r);
    print(" xslp_w=");
    print_u64(w25_xslp_w);
    print(" xslp_r=");
    print_u64(w25_xslp_r);
    print(" slp_en=");
    print_u64(w25_slp_en_n);
    print(" slp_typ=");
    print_u64(u64::from(w25_slp_typ));
    print(" s5_exits=");
    if w25_s5_exits == u64::MAX {
        print("none");
    } else {
        print_u64(w25_s5_exits);
    }
    print("\n");

    // W25 (rtc-wallclock) census: the 0x70/0x71 door ledger --
    // every index select (0x70 write) and index read-back, every
    // 0x71 data read and write, with the read side split by the
    // latched index class: reg-A reads are UIP polls, the calendar
    // indices 0x00..=0x09 + the century byte 0x32 are the BCD
    // fields served, B/C/D the status regs, the rest CMOS RAM.
    // `drd = uip+bcd+sts+ram` holds by construction.
    print("[vmm_smoke] w25rtc done: idx=");
    print_u64(w25r_idx);
    print(" ird=");
    print_u64(w25r_ird);
    print(" drd=");
    print_u64(w25r_drd);
    print(" dwr=");
    print_u64(w25r_dwr);
    print(" uip=");
    print_u64(w25r_uip);
    print(" bcd=");
    print_u64(w25r_bcd);
    print(" sts=");
    print_u64(w25r_sts);
    print(" ram=");
    print_u64(w25r_ram);
    print("\n");

    // W25 (process-lifecycle) census: the lifecycle persona's
    // marker-line ledger, leg-verified -- every `pl`/`pc`/`ph`
    // line the UART door carried, with `cx` the child-exit-marker
    // subset. pl=6/pc=2/ph=1/cx=1 on a clean chain run; any short
    // count names the step the wire never saw.
    print("[vmm_smoke] w25p done: pl=");
    print_u64(w25p_pl);
    print(" pc=");
    print_u64(w25p_pc);
    print(" ph=");
    print_u64(w25p_ph);
    print(" cx=");
    print_u64(w25p_cx);
    print("\n");

    // W25 (signal-delivery) census: the signal persona's
    // marker-line ledger, leg-verified -- every `ins`/`snd`/`dlv`/
    // `hdl`/`ret`/`seg` line the UART door carried, one per stage
    // on a clean chain run; any short count names the signal-path
    // step the wire never saw.
    print("[vmm_smoke] w25sig done: ins=");
    print_u64(w25sg_ins);
    print(" snd=");
    print_u64(w25sg_snd);
    print(" dlv=");
    print_u64(w25sg_dlv);
    print(" hdl=");
    print_u64(w25sg_hdl);
    print(" ret=");
    print_u64(w25sg_ret);
    print(" seg=");
    print_u64(w25sg_seg);
    print("\n");

    // W25 (fork-exec) census: the fork+execve+waitpid persona's
    // marker-line ledger, leg-verified -- every `frk`/`cwr`/`exe`/
    // `wat`/`ech`/`cow` line the UART door carried, one per stage
    // on a clean chain run; any short count names the lifecycle
    // step the wire never saw.
    print("[vmm_smoke] w25fx done: frk=");
    print_u64(w25fx_frk);
    print(" cwr=");
    print_u64(w25fx_cwr);
    print(" exe=");
    print_u64(w25fx_exe);
    print(" wat=");
    print_u64(w25fx_wat);
    print(" ech=");
    print_u64(w25fx_ech);
    print(" cow=");
    print_u64(w25fx_cow);
    print("\n");

    // W25 (mount-fs) census: the mount persona's stage-mark
    // ledger plus the leg-side proofs. Every stage field is the
    // persona's own number verbatim off the wire (u64::MAX =
    // the stage never emitted, so a stubbed leg cannot pass);
    // `marks` counts the `w25mf` lines the wire carried. The
    // leg-side `img`/`part`/`sbm`/`fsec` are measured on the
    // live W11 backing and the REQ_IN ledger: `part` re-reads
    // the MBR entry (0x83 type, LBA 128, 1920 sectors), `sbm`
    // the 0xEF53 magic at the fs superblock, `fsec` the
    // partition-window read sectors -- the datapath proof the
    // mount's VFS traffic crossed.
    let mut w25mf_img = 0u64;
    let mut w25mf_part = 0u64;
    let mut w25mf_sbm = 0u64;
    if w11_present && w22_img_len != 0 {
        w25mf_img = 1;
        // The MBR partition record verbatim off live sector 0:
        // entry at +446, type @+4, lba/size u32le @+8/@+12.
        let pent = unsafe {
            core::slice::from_raw_parts(
                (W11_DISK_VA + 446) as *const u8,
                16,
            )
        };
        if pent[4] == 0x83
            && u32::from_le_bytes([pent[8], pent[9], pent[10], pent[11]])
                == W25MF_FS_LBA as u32
            && u32::from_le_bytes([
                pent[12],
                pent[13],
                pent[14],
                pent[15],
            ]) == 1920
        {
            w25mf_part = 1;
        }
        // The fs superblock magic verbatim off the live backing:
        // fs base = W25MF_FS_LBA * 512; superblock at +1024;
        // s_magic u16le at +56 inside it.
        let sboff = W25MF_FS_LBA * 512 + 1024 + 56;
        let m0 = unsafe { *((W11_DISK_VA + sboff) as *const u8) };
        let m1 = unsafe { *((W11_DISK_VA + sboff + 1) as *const u8) };
        if m0 == 0x53 && m1 == 0xef {
            w25mf_sbm = 1;
        }
    }
    print("[vmm_smoke] w25mf done: mnt=");
    print_u64(w25mf.mnt);
    print(" mtab=");
    print_u64(w25mf.mtab);
    print(" opn=");
    print_u64(w25mf.opn);
    print(" fd=");
    print_u64(w25mf.fd);
    print(" rd=");
    print_u64(w25mf.rd);
    print(" rdn=");
    print_u64(w25mf.rdn);
    print(" stt=");
    print_u64(w25mf.stt);
    print(" stz=");
    print_u64(w25mf.stz);
    print(" den=");
    print_u64(w25mf.den);
    print(" dnn=");
    print_u64(w25mf.dnn);
    print(" dh=");
    print_u64(w25mf.dh);
    print(" dw=");
    print_u64(w25mf.dw);
    print(" r2=");
    print_u64(w25mf.r2);
    print(" r2n=");
    print_u64(w25mf.r2n);
    print(" cmp=");
    print_u64(w25mf.cmp);
    print(" umn=");
    print_u64(w25mf.umn);
    print(" post=");
    print_u64(w25mf.post);
    print(" fin=");
    print_u64(w25mf.fin);
    print(" marks=");
    print_u64(w25mf.marks);
    print(" pw=");
    print_u64(w25mf.pw);
    print(" p1s=");
    print_u64(w25mf.p1s);
    print(" p1z=");
    print_u64(w25mf.p1z);
    print(" img=");
    print_u64(w25mf_img);
    print(" part=");
    print_u64(w25mf_part);
    print(" sbm=");
    print_u64(w25mf_sbm);
    print(" fsec=");
    print_u64(w14_cen.fsec);
    print("\n");

    // W25 (fileio-persist) census: the file-persistence ledger,
    // leg-verified -- `img` whether the initramfs staged a
    // disk.img member, `gen` the boot generation the run ended
    // on, `stq` the staged feed bytes, `mnt`/`wr`/`rd` the mount
    // verdict and per-generation completion lines the wire
    // carried, `ok` the gen-1 byte-identical compare verdict,
    // `mk` every wire line the file marker text appeared on
    // (command echoes + cat outputs), `bksec` the live-backing
    // sector the needle scan found the file's payload in
    // (`none` when absent), `bkref` the same scan over the
    // staged image's pristine copy -- 0 proves the bytes the
    // backing carries arrived through the guest's fs layer, not
    // the packed image.
    let w25fp_bksec = if w11_present && w22_img_len != 0 {
        match w25fp_find(W11_DISK_VA, w22_img_len) {
            Some(off) => off / 512,
            None => u64::MAX,
        }
    } else {
        u64::MAX
    };
    let mut w25fp_bkref = 0u64;
    if w22_img_ref_va != 0 && w22_img_len != 0 {
        let mut at = 0u64;
        while at < w22_img_len {
            match w25fp_find(w22_img_ref_va + at, w22_img_len - at) {
                Some(off) => {
                    w25fp_bkref += 1;
                    at += off + W25FP_NEEDLE.len() as u64;
                }
                None => break,
            }
        }
    }
    // The hvc0 door's verbatim copies fold into the same
    // tallies -- a verdict that survived only on the console
    // channel still counts (feature-off builds add zero).
    #[cfg(feature = "w22-virtio-console")]
    {
        w25fp_mnt += w22_sink.w25fp_mnt;
        w25fp_wr += w22_sink.w25fp_wr;
        w25fp_rd += w22_sink.w25fp_rd;
        w25fp_ok += w22_sink.w25fp_ok;
        w25fp_mk += w22_sink.w25fp_mk;
    }
    print("[vmm_smoke] w25fp done: img=");
    print_u64(if w22_img_len != 0 { 1 } else { 0 });
    print(" gen=");
    print_u64(w17r_commit as u64);
    print(" stq=");
    print_u64(w25fp_stq);
    print(" mnt=");
    print_u64(w25fp_mnt);
    print(" wr=");
    print_u64(w25fp_wr);
    print(" rd=");
    print_u64(w25fp_rd);
    print(" ok=");
    print_u64(w25fp_ok);
    print(" mk=");
    print_u64(w25fp_mk);
    print(" bksec=");
    if w25fp_bksec == u64::MAX {
        print("none");
    } else {
        print_u64(w25fp_bksec);
    }
    print(" bkref=");
    print_u64(w25fp_bkref);
    print("\n");

    // W25 (file-mmap) census: the mmap-persistence ledger,
    // leg-verified -- `img` whether the initramfs staged a
    // disk.img member, `gen` the boot generation the run ended
    // on, `stq` the staged feed bytes, `mnt` the mount verdict
    // lines, `map`/`wrt`/`syn`/`fsy` the gen-0 helper's stage
    // marks (each duplexed COM1-raw + hvc0, so each mark counts
    // once per door), `prv`/`bus` the MAP_PRIVATE-COW and
    // SIGBUS-beyond-EOF negative legs, `vrd` the gen-1 read-back
    // mark, `ok` the byte-identical compare verdict, `mk` every
    // wire line the shared tag appeared on, `wf`/`vf` the
    // per-generation script verdict lines, `bksec` the live-
    // backing sector the shared-tag scan landed in (`none` when
    // absent), `bkref` the same scan over the staged image's
    // pristine copy -- 0 proves the tag bytes reached the backing
    // through the guest's fs layer, not the packed image -- and
    // `bkp` the live-backing count of the private tag: nonzero
    // would name a COW page written back to the fs.
    let w25fm_bksec = if w11_present && w22_img_len != 0 {
        match w25fm_find(W25FM_NEEDLE, W11_DISK_VA, w22_img_len) {
            Some(off) => off / 512,
            None => u64::MAX,
        }
    } else {
        u64::MAX
    };
    let mut w25fm_bkref = 0u64;
    if w22_img_ref_va != 0 && w22_img_len != 0 {
        let mut at = 0u64;
        while at < w22_img_len {
            match w25fm_find(W25FM_NEEDLE, w22_img_ref_va + at, w22_img_len - at) {
                Some(off) => {
                    w25fm_bkref += 1;
                    at += off + W25FM_NEEDLE.len() as u64;
                }
                None => break,
            }
        }
    }
    let mut w25fm_bkp = 0u64;
    if w11_present && w22_img_len != 0 {
        let mut at = 0u64;
        while at < w22_img_len {
            match w25fm_find(W25FM_PNEEDLE, W11_DISK_VA + at, w22_img_len - at) {
                Some(off) => {
                    w25fm_bkp += 1;
                    at += off + W25FM_PNEEDLE.len() as u64;
                }
                None => break,
            }
        }
    }
    // The hvc0 door's verbatim copies fold into the same
    // tallies -- a verdict that survived only on the console
    // channel still counts (feature-off builds add zero).
    #[cfg(feature = "w22-virtio-console")]
    {
        w25fm_mnt += w22_sink.w25fm_mnt;
        w25fm_map += w22_sink.w25fm_map;
        w25fm_wrt += w22_sink.w25fm_wrt;
        w25fm_syn += w22_sink.w25fm_syn;
        w25fm_fsy += w22_sink.w25fm_fsy;
        w25fm_dsy += w22_sink.w25fm_dsy;
        w25fm_prv += w22_sink.w25fm_prv;
        w25fm_bus += w22_sink.w25fm_bus;
        w25fm_vrd += w22_sink.w25fm_vrd;
        w25fm_ok += w22_sink.w25fm_ok;
        w25fm_mk += w22_sink.w25fm_mk;
        w25fm_wf += w22_sink.w25fm_wf;
        w25fm_vf += w22_sink.w25fm_vf;
    }
    print("[vmm_smoke] w25fm done: img=");
    print_u64(if w22_img_len != 0 { 1 } else { 0 });
    print(" gen=");
    print_u64(w17r_commit as u64);
    print(" stq=");
    print_u64(w25fm_stq);
    print(" mnt=");
    print_u64(w25fm_mnt);
    print(" map=");
    print_u64(w25fm_map);
    print(" wrt=");
    print_u64(w25fm_wrt);
    print(" syn=");
    print_u64(w25fm_syn);
    print(" fsy=");
    print_u64(w25fm_fsy);
    print(" dsy=");
    print_u64(w25fm_dsy);
    print(" prv=");
    print_u64(w25fm_prv);
    print(" bus=");
    print_u64(w25fm_bus);
    print(" vrd=");
    print_u64(w25fm_vrd);
    print(" ok=");
    print_u64(w25fm_ok);
    print(" mk=");
    print_u64(w25fm_mk);
    print(" wf=");
    print_u64(w25fm_wf);
    print(" vf=");
    print_u64(w25fm_vf);
    print(" bksec=");
    if w25fm_bksec == u64::MAX {
        print("none");
    } else {
        print_u64(w25fm_bksec);
    }
    print(" bkref=");
    print_u64(w25fm_bkref);
    print(" bkp=");
    print_u64(w25fm_bkp);
    print("\n");

    // W25 (mmap-fault) census: the fault-delivery persona's
    // marker-line ledger, leg-verified -- every `ins`/`map`/
    // `dmd`/`ptn`/`dlv`/`adr`/`rw2`/`unm` line the UART door
    // carried (dlv/adr count both probes), any short count names
    // the fault-path step the wire never saw.
    print("[vmm_smoke] w25mm done: ins=");
    print_u64(w25mm_ins);
    print(" map=");
    print_u64(w25mm_map);
    print(" dmd=");
    print_u64(w25mm_dmd);
    print(" ptn=");
    print_u64(w25mm_ptn);
    print(" dlv=");
    print_u64(w25mm_dlv);
    print(" adr=");
    print_u64(w25mm_adr);
    print(" rw2=");
    print_u64(w25mm_rw2);
    print(" unm=");
    print_u64(w25mm_unm);
    print("\n");

    // W25 (unix-socket) census: the AF_UNIX persona's marker
    // ledger, leg-verified -- every `sp`/`sel`/`a2b`/`pol`/`b2a`/
    // `scs`/`scr`/`off` line the UART door carried. Any short
    // count names the unix-socket step the wire never saw: the
    // pair's creation, either readiness flip, either drain, the
    // fd handoff's send or receive, or the shared-offset proof.
    print("[vmm_smoke] w25ux done: sp=");
    print_u64(w25ux_sp);
    print(" sel=");
    print_u64(w25ux_sel);
    print(" a2b=");
    print_u64(w25ux_a2b);
    print(" pol=");
    print_u64(w25ux_pol);
    print(" b2a=");
    print_u64(w25ux_b2a);
    print(" scs=");
    print_u64(w25ux_scs);
    print(" scr=");
    print_u64(w25ux_scr);
    print(" off=");
    print_u64(w25ux_off);
    print("\n");

    // W25 (fd-notify) census: the fd-notification persona's
    // marker-line ledger, leg-verified -- every `tcr`/`tst`/
    // `pol`/`twt`/`tpr`/`efd`/`acc`/`sem`/`sct`/`sbk`/`ins`/
    // `sfd`/`kil`/`srd`/`sdr`/`dlv` line the UART door carried
    // (dlv is the handler's own emit, expected 0: the fd, not a
    // handler frame, carried the signal), any short count names
    // the notification step the wire never saw.
    print("[vmm_smoke] w25fd done: tcr=");
    print_u64(w25fd_tcr);
    print(" tst=");
    print_u64(w25fd_tst);
    print(" pol=");
    print_u64(w25fd_pol);
    print(" twt=");
    print_u64(w25fd_twt);
    print(" tpr=");
    print_u64(w25fd_tpr);
    print(" efd=");
    print_u64(w25fd_efd);
    print(" acc=");
    print_u64(w25fd_acc);
    print(" sem=");
    print_u64(w25fd_sem);
    print(" sct=");
    print_u64(w25fd_sct);
    print(" sbk=");
    print_u64(w25fd_sbk);
    print(" ins=");
    print_u64(w25fd_ins);
    print(" sfd=");
    print_u64(w25fd_sfd);
    print(" kil=");
    print_u64(w25fd_kil);
    print(" srd=");
    print_u64(w25fd_srd);
    print(" sdr=");
    print_u64(w25fd_sdr);
    print(" dlv=");
    print_u64(w25fd_dlv);
    print("\n");

    // W25 (pthread) census: the UART-carried stage ledger --
    // every `map`/`tl0`/`crt`/`jn`/`mtx`/`tls`/`det`/`shm`/`unm`
    // line the door carried (crt counts both creates), any
    // short count names the stage the wire never saw.
    print("[vmm_smoke] w25pt done: map=");
    print_u64(w25pt_map);
    print(" tl0=");
    print_u64(w25pt_tl0);
    print(" crt=");
    print_u64(w25pt_crt);
    print(" jn=");
    print_u64(w25pt_jn);
    print(" mtx=");
    print_u64(w25pt_mtx);
    print(" tls=");
    print_u64(w25pt_tls);
    print(" det=");
    print_u64(w25pt_det);
    print(" shm=");
    print_u64(w25pt_shm);
    print(" unm=");
    print_u64(w25pt_unm);
    print("\n");

    // W25 (epoll) census: the epoll persona's marker-line
    // ledger, leg-verified -- every `epc`/`tfd`/`add`/`arm`/
    // `wt1`/`lvl`/`trd`/`mod`/`efd`/`ead`/`evl`/`del`/`sp`/
    // `eta`/`et1`/`et2`/`et3` line the UART door carried, any
    // short count names the multiplexing step the wire never
    // saw.
    print("[vmm_smoke] w25ep done: epc=");
    print_u64(w25ep_epc);
    print(" tfd=");
    print_u64(w25ep_tfd);
    print(" add=");
    print_u64(w25ep_add);
    print(" arm=");
    print_u64(w25ep_arm);
    print(" wt1=");
    print_u64(w25ep_wt1);
    print(" lvl=");
    print_u64(w25ep_lvl);
    print(" trd=");
    print_u64(w25ep_trd);
    print(" mod=");
    print_u64(w25ep_mod);
    print(" efd=");
    print_u64(w25ep_efd);
    print(" ead=");
    print_u64(w25ep_ead);
    print(" evl=");
    print_u64(w25ep_evl);
    print(" del=");
    print_u64(w25ep_del);
    print(" sp=");
    print_u64(w25ep_sp);
    print(" eta=");
    print_u64(w25ep_eta);
    print(" et1=");
    print_u64(w25ep_et1);
    print(" et2=");
    print_u64(w25ep_et2);
    print(" et3=");
    print_u64(w25ep_et3);
    print("\n");

    // W25 (fifo-pipe) census: the named-pipe marker-line ledger,
    // leg-verified -- every `pw`/`mnt`/`mkn`/`stt`/`frk`/`chk`/
    // `opw`/`wrr`/`nbr`/`nbb`/`pol`/`b2a`/`rep`/`all` parent line
    // and every `orw`/`ord`/`rdd`/`o2w`/`w2r` child line the UART
    // door carried; any short count names the FIFO step the wire
    // never saw. Prints strictly after w25-fileio-persist's own
    // `w25fp done: img=` census (the `w25fp-`-dash namespace is
    // theirs; this ledger is the space-form `w25fp <stage>` /
    // `w25fc` stream).
    print("[vmm_smoke] w25fp done: ini=");
    print_u64(w25fp_ini);
    print(" pw=");
    print_u64(w25fp_pw);
    print(" mnt=");
    print_u64(w25fp_mntr);
    print(" mkn=");
    print_u64(w25fp_mkn);
    print(" stt=");
    print_u64(w25fp_stt);
    print(" frk=");
    print_u64(w25fp_frk);
    print(" chk=");
    print_u64(w25fp_chk);
    print(" opw=");
    print_u64(w25fp_opw);
    print(" wrr=");
    print_u64(w25fp_wrr);
    print(" nbr=");
    print_u64(w25fp_nbr);
    print(" nbb=");
    print_u64(w25fp_nbb);
    print(" pol=");
    print_u64(w25fp_pol);
    print(" b2a=");
    print_u64(w25fp_b2a);
    print(" rep=");
    print_u64(w25fp_rep);
    print(" all=");
    print_u64(w25fp_all);
    print(" orw=");
    print_u64(w25fc_orw);
    print(" ord=");
    print_u64(w25fc_ord);
    print(" rdd=");
    print_u64(w25fc_rdd);
    print(" o2w=");
    print_u64(w25fc_o2w);
    print(" w2r=");
    print_u64(w25fc_w2r);
    print("\n");

    // W25 (fcntl-lock) census: the POSIX advisory record-lock
    // marker-line ledger, leg-verified -- every parent
    // `pw`/`mnt`/`opn`/`lk1`/`frk`/`chk`/`unl`/`spl`/`mrg`/`ofd`/
    // `rep`/`all` line and every child `cnf`/`own`/`lkw`/`wkw`/
    // `spx`/`mgx` line the UART door carried; any short count
    // names the fcntl step the wire never saw. Prints strictly
    // after w25-fifo-pipe's own `w25fp done` census (the
    // `w25fp`/`w25fc` namespaces are theirs; this ledger is the
    // `w25lk`/`w25lc` stream).
    print("[vmm_smoke] w25lk done: ini=");
    print_u64(w25lk_ini);
    print(" pw=");
    print_u64(w25lk_pw);
    print(" mnt=");
    print_u64(w25lk_mnt);
    print(" opn=");
    print_u64(w25lk_opn);
    print(" lk1=");
    print_u64(w25lk_lk1);
    print(" frk=");
    print_u64(w25lk_frk);
    print(" chk=");
    print_u64(w25lk_chk);
    print(" unl=");
    print_u64(w25lk_unl);
    print(" spl=");
    print_u64(w25lk_spl);
    print(" mrg=");
    print_u64(w25lk_mrg);
    print(" ofd=");
    print_u64(w25lk_ofd);
    print(" rep=");
    print_u64(w25lk_rep);
    print(" all=");
    print_u64(w25lk_all);
    print(" cnf=");
    print_u64(w25lc_cnf);
    print(" own=");
    print_u64(w25lc_own);
    print(" lkw=");
    print_u64(w25lc_lkw);
    print(" wkw=");
    print_u64(w25lc_wkw);
    print(" spx=");
    print_u64(w25lc_spx);
    print(" mgx=");
    print_u64(w25lc_mgx);
    print("\n");

    // W25 (inotify) census: the fs-notification marker-line
    // ledger, leg-verified -- every `init`/`pw`/`mnt`/`mkd`/
    // `ino`/`adw`/`cre`/`mod`/`att`/`mov`/`del`/`ega`/`rmw`/`sup`/
    // `all` line the UART door carried; any short count names the
    // watch-lifecycle step the wire never saw.
    print("[vmm_smoke] w25in done: ini=");
    print_u64(w25in_ini);
    print(" pw=");
    print_u64(w25in_pw);
    print(" mnt=");
    print_u64(w25in_mnt);
    print(" mkd=");
    print_u64(w25in_mkd);
    print(" ino=");
    print_u64(w25in_ino);
    print(" adw=");
    print_u64(w25in_adw);
    print(" cre=");
    print_u64(w25in_cre);
    print(" mod=");
    print_u64(w25in_mod);
    print(" att=");
    print_u64(w25in_att);
    print(" mov=");
    print_u64(w25in_mov);
    print(" del=");
    print_u64(w25in_del);
    print(" ega=");
    print_u64(w25in_ega);
    print(" rmw=");
    print_u64(w25in_rmw);
    print(" sup=");
    print_u64(w25in_sup);
    print(" all=");
    print_u64(w25in_all);
    print("\n");

    // W25 (sysv-shm) census: the SysV shared-memory marker-line
    // ledger, leg-verified -- every `init`/`get`/`at`/`frk`/
    // `nt3`/`b2a`/`rp`/`nt1`/`dt`/`nt0`/`rm`/`rmv`/`all` parent
    // line and every `cat`/`chk`/`wr`/`cdt` child line the UART
    // door carried; a short count names the shm stage the wire
    // never saw (get=0 is the honest ENOSYS bound).
    print("[vmm_smoke] w25ss done: ini=");
    print_u64(w25ss_ini);
    print(" get=");
    print_u64(w25ss_get);
    print(" at=");
    print_u64(w25ss_at);
    print(" frk=");
    print_u64(w25ss_frk);
    print(" nt3=");
    print_u64(w25ss_nt3);
    print(" b2a=");
    print_u64(w25ss_b2a);
    print(" rp=");
    print_u64(w25ss_rp);
    print(" nt1=");
    print_u64(w25ss_nt1);
    print(" dt=");
    print_u64(w25ss_dt);
    print(" nt0=");
    print_u64(w25ss_nt0);
    print(" rm=");
    print_u64(w25ss_rm);
    print(" rmv=");
    print_u64(w25ss_rmv);
    print(" all=");
    print_u64(w25ss_all);
    print(" cat=");
    print_u64(w25sc_cat);
    print(" chk=");
    print_u64(w25sc_chk);
    print(" wr=");
    print_u64(w25sc_wr);
    print(" cdt=");
    print_u64(w25sc_cdt);
    print("\n");

    // W25 (posix-mq) census: the message-queue marker-line ledger,
    // leg-verified -- every `init`/`opn`/`att`/`ega`/`snd`/`ful`/
    // `rcv`/`nfy`/`tmo`/`inh`/`unl`/`all` line the UART door
    // carried; any short count names the mq step the wire never saw.
    print("[vmm_smoke] w25mq done: ini=");
    print_u64(w25mq_ini);
    print(" opn=");
    print_u64(w25mq_opn);
    print(" att=");
    print_u64(w25mq_att);
    print(" ega=");
    print_u64(w25mq_ega);
    print(" snd=");
    print_u64(w25mq_snd);
    print(" ful=");
    print_u64(w25mq_ful);
    print(" rcv=");
    print_u64(w25mq_rcv);
    print(" nfy=");
    print_u64(w25mq_nfy);
    print(" tmo=");
    print_u64(w25mq_tmo);
    print(" inh=");
    print_u64(w25mq_inh);
    print(" unl=");
    print_u64(w25mq_unl);
    print(" all=");
    print_u64(w25mq_all);
    print("\n");

    // W25 (splice) census: the zero-copy marker-line ledger,
    // leg-verified -- every `init`/`pw`/`mnt`/`mkf`/`pip`/`sp1`/
    // `sp2`/`cmp`/`ein`/`eou`/`vms`/`tee`/`all` line the UART
    // door carried; a short count names the splice stage the
    // wire never saw.
    print("[vmm_smoke] w25sp done: ini=");
    print_u64(w25sp_ini);
    print(" pw=");
    print_u64(w25sp_pw);
    print(" mnt=");
    print_u64(w25sp_mnt);
    print(" mkf=");
    print_u64(w25sp_mkf);
    print(" pip=");
    print_u64(w25sp_pip);
    print(" sp1=");
    print_u64(w25sp_sp1);
    print(" sp2=");
    print_u64(w25sp_sp2);
    print(" cmp=");
    print_u64(w25sp_cmp);
    print(" ein=");
    print_u64(w25sp_ein);
    print(" eou=");
    print_u64(w25sp_eou);
    print(" vms=");
    print_u64(w25sp_vms);
    print(" tee=");
    print_u64(w25sp_tee);
    print(" all=");
    print_u64(w25sp_all);
    print("\n");

    // W18 (syscall-census) census: the exit-sampled frame ledger --
    // samples, slots, per-nr seen/done/err, the first staged
    // errno-band return a live frame carried (nr=MAX means none
    // was caught between samples; the -ENOSYS entry stamp is
    // excluded, so a genuine -ENOSYS completion is unobservable
    // on a live frame), and the live-slot dump.
    print("[vmm_smoke] w18 done: samples=");
    print_u64(w18.samples);
    print(" slots=");
    print_u64(w18.slot_n as u64);
    print(" ovf=");
    print_u64(w18.slot_ovf);
    print("\n");
    let mut w18_nr_lines = 0u64;
    let mut w18_nr_trunc = 0u64;
    for nr in 0..w18.nr_seen.len() {
        if w18.nr_seen[nr] == 0 && w18.nr_done[nr] == 0 {
            continue;
        }
        if w18_nr_lines >= 48 {
            w18_nr_trunc += 1;
            continue;
        }
        w18_nr_lines += 1;
        print("[vmm_smoke] w18 nr=");
        print_u64(nr as u64);
        print(" seen=");
        print_u64(w18.nr_seen[nr]);
        print(" done=");
        print_u64(w18.nr_done[nr]);
        print(" err=");
        print_u64(w18.nr_err[nr]);
        print("\n");
    }
    if w18_nr_trunc != 0 {
        print("[vmm_smoke] w18 done: ");
        print_u64(w18_nr_trunc);
        print(" nr lines truncated\n");
    }
    print("[vmm_smoke] w18 first-ret nr=");
    print_u64(w18.first_ret[0]);
    print(" ip=");
    print_hex(w18.first_ret[1]);
    print(" ax=");
    print_hex(w18.first_ret[2]);
    print(" @exit=");
    print_u64(w18.first_ret[3]);
    print("\n");
    print("[vmm_smoke] w18 err bound: band excl -ENOSYS entry stamp; real -ENOSYS completion unobservable live\n");
    w18_slots_live(&w18.slots, w18.slot_n);

    // ── 8. Teardown — revoke the cap-dense windows so the §9 destroy
    //       pass stays inside its candidate bound (the 30.6 shape 8c
    //       already walks). ──────────────────────────────────────────
    let _ = cnode_revoke(info.window_slot);
    for w in 0..=zwin {
        let _ = cnode_revoke(con::ZERO_WIN_SLOT_BASE + w);
    }
    for s in con::AUTHORED_SLOT_BASE..slot + 1 {
        let _ = cnode_revoke(s);
    }
    let _ = vm_cptr;
}

/// W7 (linux-guest-init): dump the full door image — every sreg slot
/// plus the RIP/RSP/RFLAGS regs — at a compose transition (the
/// p0=0x1c CR-access unknowns), so the state the next `vmresume`
/// enters with is auditable in the leg log. Reads are best-effort:
/// a refused slot prints 0 rather than aborting the dump.
fn dump_guest_state(vcpu_cptr: u64) {
    let sreg = |id: u64| vcpu_sreg_read(vcpu_cptr, id).unwrap_or(0);
    let reg = |id: u64| vcpu_reg_read(vcpu_cptr, id).unwrap_or(0);
    print("[vmm_smoke] w7 state cr0-pg: rip=");
    print_hex(reg(VCPU_REG_RIP));
    print(" efer=");
    print_hex(sreg(VCPU_SREG_EFER));
    print(" cr0=");
    print_hex(sreg(VCPU_SREG_CR0));
    print(" cr3=");
    print_hex(sreg(VCPU_SREG_CR3));
    print(" cr4=");
    print_hex(sreg(VCPU_SREG_CR4));
    print(" cs=");
    print_hex(sreg(VCPU_SREG_CS_SEL));
    print(" cs.ar=");
    print_hex(sreg(VCPU_SREG_CS_AR));
    print(" ss=");
    print_hex(sreg(VCPU_SREG_SS_SEL));
    print(" ss.ar=");
    print_hex(sreg(VCPU_SREG_SS_AR));
    print(" tr=");
    print_hex(sreg(VCPU_SREG_TR_SEL));
    print(" tr.ar=");
    print_hex(sreg(VCPU_SREG_TR_AR));
    print(" gdtr=");
    print_hex(sreg(VCPU_SREG_GDTR_BASE));
    print("/");
    print_hex(sreg(VCPU_SREG_GDTR_LIMIT));
    print(" idtr=");
    print_hex(sreg(VCPU_SREG_IDTR_BASE));
    print("/");
    print_hex(sreg(VCPU_SREG_IDTR_LIMIT));
    print(" rsp=");
    print_hex(reg(VCPU_REG_RSP));
    print(" rflags=");
    print_hex(reg(VCPU_REG_RFLAGS));
    print("\n");
    for (name, sel, base, lim, ar) in [
        ("es", VCPU_SREG_ES_SEL, VCPU_SREG_ES_BASE, VCPU_SREG_ES_LIMIT, VCPU_SREG_ES_AR),
        ("cs", VCPU_SREG_CS_SEL, VCPU_SREG_CS_BASE, VCPU_SREG_CS_LIMIT, VCPU_SREG_CS_AR),
        ("ss", VCPU_SREG_SS_SEL, VCPU_SREG_SS_BASE, VCPU_SREG_SS_LIMIT, VCPU_SREG_SS_AR),
        ("ds", VCPU_SREG_DS_SEL, VCPU_SREG_DS_BASE, VCPU_SREG_DS_LIMIT, VCPU_SREG_DS_AR),
        ("fs", VCPU_SREG_FS_SEL, VCPU_SREG_FS_BASE, VCPU_SREG_FS_LIMIT, VCPU_SREG_FS_AR),
        ("gs", VCPU_SREG_GS_SEL, VCPU_SREG_GS_BASE, VCPU_SREG_GS_LIMIT, VCPU_SREG_GS_AR),
        ("ldtr", VCPU_SREG_LDTR_SEL, VCPU_SREG_LDTR_BASE, VCPU_SREG_LDTR_LIMIT, VCPU_SREG_LDTR_AR),
        ("tr", VCPU_SREG_TR_SEL, VCPU_SREG_TR_BASE, VCPU_SREG_TR_LIMIT, VCPU_SREG_TR_AR),
    ] {
        print("[vmm_smoke] w7 seg ");
        print(name);
        print(": sel=");
        print_hex(sreg(sel));
        print(" base=");
        print_hex(sreg(base));
        print(" lim=");
        print_hex(sreg(lim));
        print(" ar=");
        print_hex(sreg(ar));
        print("\n");
    }
}

/// W19 (second-boot): re-POST the guest RAM on every reset commit.
/// SYS_VM_RESET keeps guest RAM by contract, but a real reboot wipes
/// it -- and the preserved boot-1 bytes already produced two named
/// walls: the in-image GDT's busy TSS (`ltr` at member+0xfd), and a
/// page of boot-1 kernel text where the second boot's new GDT lands
/// (`retf` at member+0x264 loading a type-0 "descriptor"). The zero
/// spans are exactly what the plan's zero runs committed -- every
/// GPA outside the kernel member, the initrd, and the five authored
/// pages -- so boot-2's scratch/BSS reads see fresh memory while its
/// payload images persist. Writes go through the flat window (the
/// same caps the commit maps into gmem).
/// W19 (second-boot): snapshot the member's staged bytes while the
/// flat window shows them pristine -- before the first entry runs.
/// The member is writable guest RAM and SYS_VM_RESET keeps it, so
/// boot-1's in-place mutations persist into boot-2 where the image
/// assumes fresh bytes: the `lgdt` pseudo-descriptor self-relocates
/// with `add [rax+2], rax` (second application lands the GDTR base
/// on a non-GDT page -> the `retf` #GP at member+0x264) and LTR
/// marks the in-image TSS descriptor busy (the `ltr` #GP at
/// member+0xfd). The snap frames are grant-band 2 MiB frames at
/// W11_SNAP_VA (8 nodes, not ~3545 PT_LOAD pages -- the stage band
/// cannot carry the member in .bss).
fn w19sb_snap_store(member: con::MemberView, snap_pages: u64) -> u64 {
    let want = member.page_count;
    let n = core::cmp::min(want, snap_pages);
    unsafe {
        core::ptr::copy_nonoverlapping(
            (W11_GVA_BASE + KERNEL_GPA as u64) as *const u8,
            W11_SNAP_VA as *mut u8,
            n as usize * 4096,
        );
    }
    print("[vmm_smoke] w19sb member snap=");
    print_u64(n);
    print("p");
    if n < want {
        print(" TRUNC");
    }
    print("\n");
    n
}

/// W19 (second-boot): write the snapshot back over the member span.
/// W22 (second-boot-bound): members stage at
/// `PAYLOAD_WINDOW_DATA_BASE` onward, so the radix-12 window's
/// index-0 hole (a cap parked there is unresolvable through the cptr
/// encoding) no longer hides member page 0 -- the flat alias is the
/// real frame and the restore spans every snapshotted page.
fn w19sb_snap_restore(snap_pages: u64) {
    if snap_pages == 0 {
        return;
    }
    unsafe {
        core::ptr::copy_nonoverlapping(
            W11_SNAP_VA as *const u8,
            (W11_GVA_BASE + KERNEL_GPA as u64) as *mut u8,
            snap_pages as usize * 4096,
        );
    }
    print("[vmm_smoke] w19sb member restored=");
    print_u64(snap_pages);
    print("p\n");
}

/// W22 (second-boot-bound): the member page-0 residue census. Diffs
/// the page's current guest-facing bytes (what boot-1 left in it) at
/// the window alias against the snapshot's pristine page, printing
/// the divergent count and the first 16 bytes verbatim -- the
/// material cause the loop bound ran on, recorded at commit time.
/// Reads only; the restore writes the pristine page back right
/// after.
fn w22_page0_dirty() {
    let base = W11_GVA_BASE + KERNEL_GPA as u64;
    let mut dirty = 0u64;
    for i in 0..4096u64 {
        let a = unsafe { *((base + i) as *const u8) };
        let b = unsafe { *((W11_SNAP_VA + i) as *const u8) };
        if a != b {
            dirty += 1;
        }
    }
    print("[vmm_smoke] w22 page0 dirty=");
    print_u64(dirty);
    print("b head=");
    for i in 0..16u64 {
        if i != 0 {
            print(":");
        }
        print_hex(unsafe { *((base + i) as *const u8) } as u64);
    }
    print("\n");
}

/// W24 (boot-gen3): nonzero-byte census of one guest-physical page
/// through the flat window, plus its first 16 bytes -- the same
/// read-only flat-window idiom `w22_page0_dirty` uses, factored so
/// both sides of the reset commit print the same shape.
fn w24g3_page_census(gpa: u64) -> (u64, [u8; 16]) {
    let base = W11_GVA_BASE + gpa;
    let mut nz = 0u64;
    let mut head = [0u8; 16];
    for i in 0..4096u64 {
        let b = unsafe { *((base + i) as *const u8) };
        if i < 16 {
            head[i as usize] = b;
        }
        if b != 0 {
            nz += 1;
        }
    }
    (nz, head)
}

/// W24 (boot-gen3): print a census's 16-byte head in the
/// colon-separated form `w22 page0` already logs.
fn w24g3_head(head: &[u8; 16]) {
    print(" head=");
    for (i, b) in head.iter().enumerate() {
        if i != 0 {
            print(":");
        }
        print_hex(u64::from(*b));
    }
}

/// W24 (boot-gen3): the pre-POST ledger at a reset commit -- the
/// ended generation's residue in guest RAM before `w19sb_rambo`
/// re-POSTs it. The three pinned pages sit inside the wiped spans
/// (0x50000 the low-RAM devmem marker site, 0x100000 the second
/// kernel-image page where the gen-2 guest's uncompressed code
/// ran, 0x400000 arbitrary committed RAM); the initrd page is the
/// preserved-span control. The disk probe reads marker sector 8's
/// backing bytes directly -- the VMM-private disk frames survive
/// the commit by design, so whatever the ended generation's
/// writes landed is exactly what the next boot's driver reads.
fn w24g3_state_pre(generation: u64, initrd_gpa: u64) {
    for gpa in [0x50000u64, 0x1_00000, 0x40_0000] {
        let (nz, head) = w24g3_page_census(gpa);
        print("[vmm_smoke] w24g3 rampre g");
        print_u64(generation);
        print(" gpa=0x");
        print_hex(gpa);
        print(" nz=");
        print_u64(nz);
        w24g3_head(&head);
        print("\n");
    }
    let (nz, head) = w24g3_page_census(initrd_gpa);
    print("[vmm_smoke] w24g3 rampre g");
    print_u64(generation);
    print(" gpa=0x");
    print_hex(initrd_gpa);
    print("(initrd) nz=");
    print_u64(nz);
    w24g3_head(&head);
    print("\n");
    let sec_va = W11_DISK_VA + 8 * 512;
    let mut dnz = 0u64;
    let mut dhead = [0u8; 16];
    for i in 0..512u64 {
        let b = unsafe { *((sec_va + i) as *const u8) };
        if i < 16 {
            dhead[i as usize] = b;
        }
        if b != 0 {
            dnz += 1;
        }
    }
    print("[vmm_smoke] w24g3 disksec g");
    print_u64(generation);
    print(" s=8 nz=");
    print_u64(dnz);
    w24g3_head(&dhead);
    print("\n");
}

/// W24 (boot-gen3): the post-POST ledger -- the same pages after
/// the RAM wipe and payload restore, so the RAM-freshness claim
/// reads as evidence: nz=0 on the POST spans the guest's old
/// bytes lived in, nz>0 on the initrd span the restore kept.
fn w24g3_state_post(generation: u64, initrd_gpa: u64) {
    for gpa in [0x50000u64, 0x1_00000, 0x40_0000] {
        let (nz, _head) = w24g3_page_census(gpa);
        print("[vmm_smoke] w24g3 rampost g");
        print_u64(generation);
        print(" gpa=0x");
        print_hex(gpa);
        print(" nz=");
        print_u64(nz);
        print("\n");
    }
    let (nz, _head) = w24g3_page_census(initrd_gpa);
    print("[vmm_smoke] w24g3 rampost g");
    print_u64(generation);
    print(" gpa=0x");
    print_hex(initrd_gpa);
    print("(initrd) nz=");
    print_u64(nz);
    print("\n");
}

fn w19sb_rambo(plan: &con::GpaPlan) {
    // The same coverage `zero_runs` emitted at staging: every GPA
    // outside the authored band, the kernel member, and the staged
    // initrd re-POSTs; the payload images and authored pages keep
    // their committed bytes.
    let (runs, n) = con::zero_runs(plan);
    let mut wiped = 0u64;
    for run in runs.iter().take(n) {
        let hi = run.gpa + run.pages * 4096;
        let mut p = run.gpa;
        while p < hi {
            let n = core::cmp::min(hi - p, 0x100000);
            unsafe {
                core::ptr::write_bytes((W11_GVA_BASE + p) as *mut u8, 0, n as usize);
            }
            p += n;
        }
        wiped += run.pages;
    }
    print("[vmm_smoke] w19sb ram wiped=");
    print_u64(wiped);
    print("p\n");
}

/// W19 (second-boot): translate a guest LINEAR `va` through the
/// tables at `cr3`. Returns the physical frame address, or 0 when
/// the walk misses a present leaf -- the same shape `vmx` reports a
/// guest-physical candidate with.
fn w19sb_walk(gmap: &GpaMap, cr3: u64, va: u64) -> u64 {
    let mut ent = cr3 & !0xFFF;
    for lvl in (1..=4).rev() {
        let mut w = [0u8; 8];
        // corr-w19sb (F-W19SB-REV-1): level `lvl` indexes with its
        // OWN bits -- `12 + 9 * (lvl - 1)` is the canonical 39/30/
        // 21/12 shift per level (the same form `w19_dump_walk`
        // uses). The prior form shifted the index right by one
        // whole level, so each gread hit the wrong entry or a
        // non-present one and the walk always missed.
        let idx = ((va >> (12 + 9 * (lvl - 1))) & 0x1FF) * 8;
        if w19sb_gread(gmap, ent + idx, &mut w) != 8 {
            return 0;
        }
        let e = u64::from_le_bytes(w);
        if e & 1 == 0 {
            return 0;
        }
        if lvl == 1 || e & 0x80 != 0 {
            let pgsz = if lvl == 2 { 0x200000u64 } else { 0x40000000u64 };
            return if lvl == 1 {
                (e & !0xFFF) + (va & 0xFFF)
            } else {
                (e & !(pgsz - 1)) + (va & (pgsz - 1))
            };
        }
        ent = e & !0xFFF;
    }
    0
}

/// W19 (second-boot): read guest-physical `gpa` through the W11
/// flat window when it is live (the commit arm's own idiom -- the
/// scratch-map legacy path's caps do not survive SYS_VM_RESET, so
/// post-commit `gmap.read` returns 0 even for recorded spans).
/// Falls back to `gmap.read` only when the window never armed.
fn w19sb_gread(gmap: &GpaMap, gpa: u64, out: &mut [u8]) -> usize {
    if gmap.mem_pages != 0 && gpa >= gmap.mem_base && gpa < gmap.mem_base + 4096 {
        // Kernel member page 0: the payload window's slot-0 frame --
        // unresolvable through the cptr encoding (index 0 shares the
        // containing cnode's cptr) and covered by a scratch frame in
        // the flat window. Its guest-visible bytes (file[skip..])
        // differ from PAYLOAD_HDR_VADDR (file page 0) -- refuse
        // rather than return misleading bytes.
        return 0;
    }
    if gpa >= W11_GVA_SPAN {
        // Above guest RAM the flat window holds only authored device
        // frames (LAPIC stub, BAR3); the legacy path still covers the
        // recorded spans.
        return gmap.read(gpa, out);
    }
    unsafe {
        core::ptr::copy_nonoverlapping(
            (W11_GVA_BASE + gpa) as *const u8,
            out.as_mut_ptr(),
            out.len(),
        );
    }
    out.len()
}

/// W19 (second-boot): write guest-physical `gpa` through the same
/// flat window -- the scrub's in-place busy-bit clear.
fn w19sb_gwrite(gmap: &GpaMap, gpa: u64, buf: &[u8]) -> usize {
    if gmap.mem_pages != 0 && gpa >= gmap.mem_base && gpa < gmap.mem_base + 4096 {
        // Member page 0 maps read-only to us -- never a scrub target.
        return 0;
    }
    if gpa >= W11_GVA_SPAN {
        return gmap.write(gpa, buf);
    }
    unsafe {
        core::ptr::copy_nonoverlapping(buf.as_ptr(), (W11_GVA_BASE + gpa) as *mut u8, buf.len());
    }
    buf.len()
}

/// W19 (second-boot): post-commit forensics. `at_commit` prints the
/// member head plus the `ltr` site the fresh entry fetches first
/// (each `refused` when `w19sb_gread` declines the read -- which it
/// always does under this member layout: both GPAs land on member
/// page 0); otherwise it prints the live regs, the bytes at the
/// fault rip, and the GDTR slot the TR selector decodes -- what
/// silicon read, pulled straight out of the flat window.
fn w19sb_probe(gmap: &GpaMap, vcpu_cptr: u64, at_commit: bool) {
    let mut b = [0u8; 16];
    if at_commit {
        // corr (w23-second-pass, F-W23SP-REV-3): under this member
        // layout both reads land on member page 0, which
        // `w19sb_gread` refuses by design -- two empty fields read
        // as "the probe returned nothing", not "the probe was
        // refused". Emit a refusal marker per field so the two
        // stay distinguishable (`w19sb staged head=refused
        // ltrsite=refused` under the armed snapshot).
        let n = w19sb_gread(gmap, KERNEL_GPA as u64, &mut b);
        if n == 0 {
            print("[vmm_smoke] w19sb staged head=refused");
        } else {
            print("[vmm_smoke] w19sb staged head=");
            for x in b.iter().take(n) {
                print_hex(u64::from(*x));
            }
        }
        print(" ltrsite=");
        let m = w19sb_gread(gmap, KERNEL_GPA as u64 + 0xf0, &mut b);
        if m == 0 {
            print("refused");
        } else {
            for x in b.iter().take(m) {
                print_hex(u64::from(*x));
            }
        }
        print("\n");
        return;
    }
    let rip = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP).unwrap_or(0);
    let rsp = vcpu_reg_read(vcpu_cptr, VCPU_REG_RSP).unwrap_or(0);
    let rax = vcpu_reg_read(vcpu_cptr, VCPU_REG_RAX).unwrap_or(0);
    let rbx = vcpu_reg_read(vcpu_cptr, VCPU_REG_RBX).unwrap_or(0);
    let rcx = vcpu_reg_read(vcpu_cptr, VCPU_REG_RCX).unwrap_or(0);
    let rdx = vcpu_reg_read(vcpu_cptr, VCPU_REG_RDX).unwrap_or(0);
    let rfl = vcpu_reg_read(vcpu_cptr, VCPU_REG_RFLAGS).unwrap_or(0);
    let gdtr = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_GDTR_BASE).unwrap_or(0);
    // corr-w19sb (F-W19SB-REV-1/5): the faulted guest runs paged,
    // so rip/rsp/gdtr are LINEAR addresses. Read CR3 up front and
    // walk each linear address through the guest's own tables
    // before the byte reads -- treating them as GPAs dumped the
    // wrong frames (or nothing) every time.
    let cr3 = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3).unwrap_or(0);
    print("[vmm_smoke] w19sb probe rip=");
    print_hex(rip);
    print(" rsp=");
    print_hex(rsp);
    let mut rip_gpa = rip;
    if cr3 != 0 {
        let r = w19sb_walk(gmap, cr3, rip);
        if r != 0 {
            rip_gpa = r;
        }
    }
    print(" ripb@");
    print_hex(rip_gpa);
    print("=");
    let n = w19sb_gread(gmap, rip_gpa, &mut b);
    for x in b.iter().take(n) {
        print_hex(u64::from(*x));
    }
    if gdtr != 0 {
        // The ltr fault's TARGET slot is rax's selector, not the
        // pre-ltr TR -- read the descriptor the instruction trips on.
        // gdtr is linear: resolve through the guest's tables first.
        let tss_lin = gdtr.wrapping_add(rax & 0xFFFF & !0x7);
        let mut tss_gpa = tss_lin;
        if cr3 != 0 {
            let r = w19sb_walk(gmap, cr3, tss_lin);
            if r != 0 {
                tss_gpa = r;
            }
        }
        print(" tss@");
        print_hex(tss_lin);
        print(">");
        print_hex(tss_gpa);
        print("=");
        let m = w19sb_gread(gmap, tss_gpa, &mut b[..8]);
        for x in b.iter().take(m) {
            print_hex(u64::from(*x));
        }
    }
    print("\n");
    // Whole member page 0 around the fault -- the exit stream claims
    // RDMSR/WRMSR/CR ops run in this band; dump the real bytes so the
    // faulting instruction decodes, not a 16-byte slice at rip.
    print("[vmm_smoke] w19sb page0=");
    let mut pg = [0u8; 256];
    let pn = w19sb_gread(gmap, gmap.mem_base, &mut pg);
    for (i, x) in pg.iter().take(pn).enumerate() {
        if i % 32 == 0 && i != 0 {
            print("\n            +");
            print_hex(i as u64);
            print(":");
        }
        print_hex(u64::from(*x));
    }
    print("\n");
    // The faulted guest runs paged (the entry door forges a PG-legal
    // shadow when EFER.LME lands) -- rip is a VA. Walk the guest
    // tables at CR3 to the real frame and dump the bytes there.
    if cr3 != 0 {
        let va = rip;
        let phys = w19sb_walk(gmap, cr3, va);
        if phys != 0 {
            print("[vmm_smoke] w19sb va=");
            print_hex(va);
            print(" -> gpa=");
            print_hex(phys);
            print(" code=");
            let m = w19sb_gread(gmap, phys, &mut b);
            for x in b.iter().take(m) {
                print_hex(u64::from(*x));
            }
            print("\n");
        }
        let _ = phys;
        let _ = va;
    }
    // retf-#GP forensics: the descriptor the far return installs
    // (CS from the pushed frame) plus the pushed frame itself.
    if gdtr != 0 {
        // The whole active GDT -- which slots the boot rebuilt and
        // which still carry boot-1 leftovers. gdtr is linear: resolve
        // through the guest's tables first.
        let mut gp = gdtr;
        if cr3 != 0 {
            let r = w19sb_walk(gmap, cr3, gdtr);
            if r != 0 {
                gp = r;
            }
        }
        let mut gt = [0u8; 48];
        print("[vmm_smoke] w19sb gdt@");
        print_hex(gdtr);
        print(">");
        print_hex(gp);
        print("=");
        let gn = w19sb_gread(gmap, gp, &mut gt);
        for (i, x) in gt.iter().take(gn).enumerate() {
            if i % 8 == 0 && i != 0 {
                print("/");
            }
            print_hex(u64::from(*x));
        }
        print("\n");
        // rsp is linear too -- resolve it the same way before the
        // stack read (was: treated as a raw GPA).
        let mut stk_gpa = rsp;
        if cr3 != 0 {
            let r = w19sb_walk(gmap, cr3, rsp);
            if r != 0 {
                stk_gpa = r;
            }
        }
        let mut stk = [0u8; 24];
        print("[vmm_smoke] w19sb stk@");
        print_hex(rsp);
        print(">");
        print_hex(stk_gpa);
        print("=");
        let sn = w19sb_gread(gmap, stk_gpa, &mut stk);
        for x in stk.iter().take(sn) {
            print_hex(u64::from(*x));
        }
        let pushed_cs = u64::from_le_bytes([
            stk[8], stk[9], stk[10], stk[11], stk[12], stk[13], stk[14], stk[15],
        ]);
        // gdtr is LINEAR -- the CPU reads the descriptor through the
        // guest's own page tables, not at the raw GPA. Resolve
        // linear->physical before dumping or the dump reads the
        // wrong frame when the guest's PTs diverge from identity.
        let dlin = gdtr.wrapping_add(pushed_cs & 0xFFFF & !0x7);
        let mut dg = dlin;
        if cr3 != 0 {
            let r = w19sb_walk(gmap, cr3, dlin);
            if r != 0 {
                dg = r;
            }
        }
        let mut dd = [0u8; 8];
        print(" retcs@");
        print_hex(dlin);
        print(">");
        print_hex(dg);
        print("=");
        let mn = w19sb_gread(gmap, dg, &mut dd);
        for x in dd.iter().take(mn) {
            print_hex(u64::from(*x));
        }
        print("\n");
    }
    // The full reg/sreg picture at the fault -- which VMCS field the
    // #GP verdict cites (boot1's w7 census is the passing reference).
    print("[vmm_smoke] w19sb regs rax=");
    print_hex(rax);
    print(" rbx=");
    print_hex(rbx);
    print(" rcx=");
    print_hex(rcx);
    print(" rdx=");
    print_hex(rdx);
    print(" rfl=");
    print_hex(rfl);
    print("\n[vmm_smoke] w19sb seg cr0=");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR0).unwrap_or(0));
    print(" cr3=");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR3).unwrap_or(0));
    print(" cr4=");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CR4).unwrap_or(0));
    print(" efer=");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_EFER).unwrap_or(0));
    print(" gdtr=");
    print_hex(gdtr);
    print("/");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_GDTR_LIMIT).unwrap_or(0));
    print(" idtr=");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_IDTR_BASE).unwrap_or(0));
    print("/");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_IDTR_LIMIT).unwrap_or(0));
    print(" tr.ar=");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_TR_AR).unwrap_or(0));
    print("\n[vmm_smoke] w19sb seg cs=");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_SEL).unwrap_or(0));
    print("/");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_BASE).unwrap_or(0));
    print("/");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_LIMIT).unwrap_or(0));
    print("/");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_CS_AR).unwrap_or(0));
    print(" ds=");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_DS_SEL).unwrap_or(0));
    print("/");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_DS_BASE).unwrap_or(0));
    print("/");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_DS_LIMIT).unwrap_or(0));
    print("/");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_DS_AR).unwrap_or(0));
    print(" ss=");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_SS_SEL).unwrap_or(0));
    print("/");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_SS_BASE).unwrap_or(0));
    print("/");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_SS_LIMIT).unwrap_or(0));
    print("/");
    print_hex(vcpu_sreg_read(vcpu_cptr, VCPU_SREG_SS_AR).unwrap_or(0));
    print("\n");
}

/// W19 (second-boot): `ltr` on a stale-busy TSS is the one guest
/// invariant the reset door's RAM-preserving contract leaves
/// violated for the re-entered image -- the ended boot's LTR
/// marked the in-image descriptor busy, and the new boot's
/// identical LTR #GPs on it where the first boot passed.
/// Decode the register-form `ltr` (0f 00 /3, mod=3), name the
/// descriptor via live GDTR + the decoded selector, and clear
/// byte5 bit1 (the busy bit). Returns true when a busy TSS
/// descriptor was scrubbed -- the caller re-enters at the same
/// rip instead of reflecting, and the retry loads an available
/// TSS exactly like boot 1's did.
fn w19sb_ltr_scrub(gmap: &GpaMap, vcpu_cptr: u64) -> bool {
    // The faulting instruction sits in the kernel member's page 0 --
    // the payload window's slot-0 frame, unresolvable through the
    // cptr encoding, so no byte-level `ltr` decode is possible. The
    // semantic signature is sufficient: a #GP whose RAX holds a GDT
    // selector pointing at a *busy* TSS descriptor can only be `ltr`
    // tripping on boot-1's leftover busy bit (guest RAM survives the
    // reset door; clearing the bit is the correct post-reset state
    // even if some other instruction raced it).
    let rax = vcpu_reg_read(vcpu_cptr, VCPU_REG_RAX).unwrap_or(0);
    let sel = rax & 0xFFFF;
    if sel < 8 || sel & 0x7 != 0 {
        return false; // not a GDT-indexed selector operand
    }
    let gdtr = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_GDTR_BASE).unwrap_or(0);
    let lim = vcpu_sreg_read(vcpu_cptr, VCPU_SREG_GDTR_LIMIT).unwrap_or(0);
    if gdtr == 0 || sel + 7 > lim {
        return false;
    }
    let desc_gpa = gdtr.wrapping_add(sel & !0x7);
    let mut d = [0u8; 8];
    if w19sb_gread(gmap, desc_gpa, &mut d) != 8 {
        return false;
    }
    // System descriptor, busy-TSS type (0x3 16-bit, 0xB 32-bit):
    // byte5 bit1 is the busy bit -- clear it in place.
    if d[5] & 0x10 != 0 || (d[5] & 0xF) != 0xB && (d[5] & 0xF) != 0x3 {
        return false;
    }
    let cleared = d[5] & !0x02;
    if w19sb_gwrite(gmap, desc_gpa + 5, &[cleared]) != 1 {
        return false;
    }
    print("[vmm_smoke] w19sb ltr-scrub sel=");
    print_hex(sel);
    print(" desc@");
    print_hex(desc_gpa);
    print(" b5=");
    print_hex(u64::from(d[5]));
    print("->");
    print_hex(u64::from(cleared));
    print("\n");
    true
}

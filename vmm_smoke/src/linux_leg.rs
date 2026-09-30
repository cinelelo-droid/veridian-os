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
//! members and the grant band at 208.. hands this domain its retype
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
use crate::boot::{acpi, bzimage::BzImage, gdt, zeropage};
use crate::boot::{ACPI_GPA, CMDLINE_GPA, GDT_GPA, KERNEL_GPA, ZPAGE_GPA};
use crate::{print, print_hex, print_u64};
use libveridian::syscalls::{
    cnode_move, cnode_revoke, frame_unmap, gmem_map, gmem_map_range, retype,
    vcpu_reg_read, vcpu_reg_write, vcpu_run, vcpu_sreg_read, vcpu_sreg_write,
    vspace_map_frame,
};
use libveridian::{
    CAP_TYPE_CNODE, CAP_TYPE_FRAME, FRAME_MAP_WRITE, GMAP_PERM_EXEC, GMAP_PERM_READ,
    GMAP_PERM_WRITE, VCPU_REG_R10, VCPU_REG_R11, VCPU_REG_R12, VCPU_REG_R13, VCPU_REG_R14,
    VCPU_REG_R15, VCPU_REG_R8, VCPU_REG_R9, VCPU_REG_RAX, VCPU_REG_RBP, VCPU_REG_RBX,
    VCPU_REG_RCX, VCPU_REG_RDI, VCPU_REG_RDX, VCPU_REG_RFLAGS, VCPU_REG_RIP, VCPU_REG_RSI,
    VCPU_REG_RSP, VCPU_RUN_EXIT_CPUID, VCPU_RUN_EXIT_EPT_VIOLATION, VCPU_RUN_EXIT_EXCEPTION,
    VCPU_RUN_EXIT_EXTERNAL_INTERRUPT, VCPU_RUN_EXIT_HALT, VCPU_RUN_EXIT_INVALID_INSTRUCTION,
    VCPU_RUN_EXIT_IO, VCPU_RUN_EXIT_MSR, VCPU_RUN_EXIT_NPF, VCPU_RUN_EXIT_PAUSE,
    VCPU_RUN_EXIT_SHUTDOWN, VCPU_RUN_EXIT_TIMER, VCPU_RUN_EXIT_UNKNOWN, VCPU_SREG_CR0,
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

/// Scratch VA the leg stages authored guest pages through (same
/// convention as the blob staging in `main.rs`).
const STAGE_VADDR: u64 = 0x0000_4000_0000_0000;

/// The guest cmdline — serial console + `earlycon` (the first honest
/// evidence bytes: Alpine 6.6 carries no legacy earlyprintk driver,
/// so the earlyprintk leg never produces a byte) + the initrd `/init`.
const CMDLINE: &[u8] = b"console=ttyS0,115200 earlycon=uart,io,0x3f8,115200 nokaslr\0";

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
            for _ in 0..take {
                if !cur.frame(con::CONSUMER_WORK_SLOT) {
                    print("[vmm_smoke] w4 zero-frame retype: grant band spent\n");
                    return;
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

    // ── 5. Authored pages ────────────────────────────────────────────
    let acpi_img_layout = acpi::layout(ACPI_GPA as u64);
    let mut slot = con::AUTHORED_SLOT_BASE;
    // Zero page — `boot_params` over the header copy.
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
    }) {
        print("[vmm_smoke] w4 zero-page frame failed\n");
        return;
    }
    if gmem_map(gmem_cptr, slot, ZPAGE_GPA as u64, perms_rw).is_err() {
        print("[vmm_smoke] w4 zero-page gmem_map failed\n");
        return;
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
    }) || gmem_map(gmem_cptr, slot, GDT_GPA as u64, perms_rw).is_err()
    {
        print("[vmm_smoke] w4 gdt frame failed\n");
        return;
    }
    slot += 1;
    // ACPI band page — RSDP/XSDT/FADT/MADT/DSDT at 0xF0000.
    if !authored_frame(&mut cur, slot, |page| {
        let mut img = [0u8; acpi::ACPI_IMAGE_LEN];
        if acpi::emit_all(&mut img, ACPI_GPA as u64, &[0]).is_err() {
            return false;
        }
        page[..acpi::ACPI_IMAGE_LEN].copy_from_slice(&img);
        true
    }) || gmem_map(gmem_cptr, slot, ACPI_GPA as u64, perms_rw).is_err()
    {
        print("[vmm_smoke] w4 acpi frame failed\n");
        return;
    }
    slot += 1;
    // LAPIC MMIO stub — a zero page swallowing legacy lapic probes.
    if !cur.frame(slot) || gmem_map(gmem_cptr, slot, con::LAPIC_STUB_GPA, perms_rw).is_err() {
        print("[vmm_smoke] w4 lapic stub frame failed\n");
        return;
    }
    slot += 1;
    print("[vmm_smoke] w4 gmem committed: kernel+initrd+zeros+authored\n");

    // ── 6. vcpu authoring — flat-32 protected-mode entry ─────────────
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
            return;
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
            return;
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
            return;
        }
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
    let mut pit_count = 0u64;
    let mut uart_scratch = 0u64;
    let mut exits = 0u64;
    let mut ept_logged = 0u64;
    let mut ept_repeat_gpa = u64::MAX;
    let mut ept_repeat = 0u64;
    let mut unsupported_msr = 0u64;
    let mut guest_bytes = 0u64;
    // W8 (sparse-init-null): the 8254 ch2 counter the guest's
    // `pit_calibrate_tsc` polls — one tick per serviced exit at the
    // service-latency rate (see `Pit2`).
    let mut pit2 = con::Pit2::new();
    while exits < con::MAX_CONSUMER_EXITS {
        let mut exit = 0u64;
        let mut p0 = 0u64;
        let mut p1 = 0u64;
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
                    continue;
                }
                exits += 1;
                pit2.tick();
                match exit {
                    VCPU_RUN_EXIT_IO => {
                        let port = con::io_port(p0);
                        if con::io_is_write(p0) {
                            if port == con::SERIAL_PORT {
                                let byte = p1 as u8;
                                guest_bytes += 1;
                                if let Some(n) = uart.feed(byte) {
                                    print("[guest] ");
                                    print(uart.line(n));
                                    if !uart.line(n).ends_with('\n') {
                                        print("\n");
                                    }
                                    uart.clear();
                                }
                            } else if port == con::SERIAL_PORT + 7 {
                                // 16550 SCR — the serial-core probe
                                // writes a byte and reads it back.
                                uart_scratch = p1;
                            } else if port == con::PIT_MODE_PORT {
                                pit2.write_mode();
                            } else if port == con::PIT2_DATA_PORT {
                                pit2.write_data(p1);
                            } else if port == con::PORT_B {
                                pit2.write_gate(p1);
                            }
                        } else {
                            let v = if port == 0x61 {
                                // PIT ch2 gate: bit5 carries the OUT
                                // signal — toggle it on every read so
                                // the calibrate loop sees edges.
                                let out_bit = (pit_count & 1) << 5;
                                pit_count = pit_count.wrapping_add(1);
                                out_bit
                            } else if port == con::SERIAL_PORT + 7 {
                                uart_scratch
                            } else if port == con::SERIAL_PORT + 2 {
                                // 16550 IIR — no FIFOs present.
                                0x01
                            } else if port == con::SERIAL_PORT + 6 {
                                // 16550 MSR — DSR|CD (and friends) up.
                                0xB0
                            } else if (con::SERIAL_PORT..=con::SERIAL_PORT + 7).contains(&port) {
                                con::uart_in(port)
                            } else if port == con::PIT2_DATA_PORT {
                                pit2.read()
                            } else {
                                con::bus_in_default(con::io_size(p0))
                            };
                            if vcpu_reg_write(vcpu_cptr, VCPU_REG_RAX, v).is_err() {
                                print("[vmm_smoke] w4 in-reply write failed\n");
                                break;
                            }
                        }
                    }
                    VCPU_RUN_EXIT_CPUID => {
                        let leaf = con::cpuid_leaf(p0);
                        let sub = con::cpuid_subleaf(p0);
                        let (a, b, cx, d) = con::cpuid_result(leaf, sub);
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
                                    efer = p1;
                                    if vcpu_sreg_write(vcpu_cptr, VCPU_SREG_EFER, p1).is_err() {
                                        print("[vmm_smoke] w8 efer write failed\n");
                                        break;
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
                                con::MsrWrite::Swallow => {}
                            }
                        } else {
                            let v = match con::msr_read_kind(msr) {
                                con::MsrWrite::Efer => efer,
                                con::MsrWrite::FsBase => fs_base,
                                con::MsrWrite::GsBase => gs_base,
                                _ => 0,
                            };
                            if vcpu_reg_write(vcpu_cptr, VCPU_REG_RAX, v).is_err() {
                                break;
                            }
                        }
                    }
                    VCPU_RUN_EXIT_EPT_VIOLATION | VCPU_RUN_EXIT_NPF => {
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
                    VCPU_RUN_EXIT_HALT | VCPU_RUN_EXIT_PAUSE => {
                        print("[vmm_smoke] w4 guest halt after exits=");
                        print_u64(exits);
                        print("\n");
                        break;
                    }
                    VCPU_RUN_EXIT_SHUTDOWN => {
                        print("[vmm_smoke] w4 guest shutdown after exits=");
                        print_u64(exits);
                        // Honest bound telemetry: the stopped RIP
                        // names how far the guest got (a pre-IDT
                        // triple terminates at the fault site).
                        let rip = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP).unwrap_or(0);
                        print(" rip=");
                        print_hex(rip);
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
                        // Bounded: the early-IDT-less guest's faults
                        // log; a triple fault exits as SHUTDOWN.
                        if exits < 64 {
                            print("[vmm_smoke] w4 exception vector=");
                            print_hex(p0 & 0xFF);
                            print("\n");
                        }
                    }
                    VCPU_RUN_EXIT_EXTERNAL_INTERRUPT | VCPU_RUN_EXIT_TIMER => {}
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
        print("[guest] ");
        print(uart.line(uart.pending()));
        print("\n");
        uart.clear();
    }
    print("[vmm_smoke] w4 run done: exits=");
    print_u64(exits);
    print(" guest_bytes=");
    print_u64(guest_bytes);
    print(" unsupported_msrs=");
    print_u64(unsupported_msr);
    print("\n");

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

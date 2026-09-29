//! W4 (KI-2) — the domain-side Linux-bzImage consumer's pure surface:
//! the gpa plan, the payload-info page decode, the CPUID/MSR/UART
//! emulation tables, and the `SYS_VCPU_RUN` payload decode. Everything
//! here is host-pin-testable (pure `no_std`, no libveridian types —
//! the contract literals are re-declared per the `pt/mod.rs` convention
//! and the r_w4 pins cross-check them against `libveridian::payload`);
//! the syscall-driving leg lives in `crate::linux_leg`.

use super::bzimage::{BzImage, XLF_KERNEL_64};
use super::{ACPI_GPA, GDT_GPA, KERNEL_GPA, ZPAGE_GPA};

// ── init↔consumer contract (mirror of `libveridian::payload`) ────────

/// Child CNode slot the payload window CNode cap lands at.
pub const PAYLOAD_WINDOW_SLOT: u64 = 200;
/// First child slot of the untyped grant band.
pub const PAYLOAD_GRANT_BASE: u64 = 208;
/// Untyped caps granted this profile (the whole ADAPTER pool — vmm
/// spawns first, the assistant's `mem_grant` is behind it).
pub const PAYLOAD_GRANT_COUNT: u64 = 24;
/// Read-only info page — `DomainPayloadInfo` image, 4 KiB.
pub const PAYLOAD_INFO_VADDR: usize = 0x6000_0000_0000;
/// Read-only file page 0 of member 0 (the bzImage boot-protocol
/// header) — all header fields live in `[0x1F1, hdr_end)` ⊂ 4 KiB.
pub const PAYLOAD_HDR_VADDR: usize = 0x6000_0000_1000;
/// `DOMAIN_PAYLOAD_INFO_MAGIC` ("WINDPAYL" little-endian).
pub const PAYLOAD_MAGIC: u64 = 0x5749_4E44_5041_594C;
/// `DOMAIN_PAYLOAD_INFO_VERSION`.
pub const PAYLOAD_VERSION: u64 = 1;
/// `DOMAIN_PAYLOAD_MAX_MEMBERS`.
pub const PAYLOAD_MAX_MEMBERS: u64 = 8;
/// Serialized member record stride — `repr(C)` `DomainPayloadMemberInfo`
/// (4 × u64 + [u8; 24]).
pub const MEMBER_REC_LEN: usize = 56;
/// `members` offset inside the info page (6 × u64 header).
pub const MEMBER_FIRST_OFF: usize = 48;

// ── Info-page decode ────────────────────────────────────────────────

/// One member record decoded from the info page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberView {
    pub first_slot: u64,
    pub page_count: u64,
    pub byte_len: u64,
    pub skip: u64,
}

/// The decoded info page — window cnode slot, grant band, members.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InfoView {
    pub window_slot: u64,
    pub grant_base: u64,
    pub grant_count: u64,
    pub members: [MemberView; PAYLOAD_MAX_MEMBERS as usize],
    pub member_count: u64,
}

fn info_u64(page: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        page[off],
        page[off + 1],
        page[off + 2],
        page[off + 3],
        page[off + 4],
        page[off + 5],
        page[off + 6],
        page[off + 7],
    ])
}

/// Parse the info page: magic + version + bounds on every member
/// record (declared slots within the radix-12 window, byte_len ≤
/// page_count × 4 KiB, skip ≤ member's staged range). `None` refuses.
pub fn parse_info_page(page: &[u8; 4096]) -> Option<InfoView> {
    if info_u64(page, 0) != PAYLOAD_MAGIC || info_u64(page, 8) != PAYLOAD_VERSION {
        return None;
    }
    let window_slot = info_u64(page, 16);
    let member_count = info_u64(page, 24);
    let grant_base = info_u64(page, 32);
    let grant_count = info_u64(page, 40);
    if member_count == 0 || member_count > PAYLOAD_MAX_MEMBERS {
        return None;
    }
    let Some(grant_end) = grant_base.checked_add(grant_count) else {
        return None;
    };
    if grant_count == 0 || grant_end > 4096 {
        return None;
    }
    let mut members = [MemberView {
        first_slot: 0,
        page_count: 0,
        byte_len: 0,
        skip: 0,
    }; PAYLOAD_MAX_MEMBERS as usize];
    let mut end_slot = 0u64;
    for (i, m) in members.iter_mut().enumerate() {
        if i as u64 >= member_count {
            break;
        }
        let off = MEMBER_FIRST_OFF + i * MEMBER_REC_LEN;
        let first_slot = info_u64(page, off);
        let page_count = info_u64(page, off + 8);
        let byte_len = info_u64(page, off + 16);
        let skip = info_u64(page, off + 24);
        if page_count == 0
            || first_slot != end_slot
            || page_count > 4096 - first_slot
            || byte_len > page_count * 4096
            || byte_len == 0
            || skip > byte_len
        {
            return None;
        }
        *m = MemberView {
            first_slot,
            page_count,
            byte_len,
            skip,
        };
        end_slot = first_slot + page_count;
    }
    Some(InfoView {
        window_slot,
        grant_base,
        grant_count,
        members,
        member_count,
    })
}

// ── The gpa plan ─────────────────────────────────────────────────────

/// What the parsed header demands the guest RAM span cover — the
/// kernel relocates itself to `pref_address` and `init_size` is the
/// footprint counted from the load address it lands on, so RAM must
/// reach `pref_address + init_size` (and trivially the staged end).
pub const RAM_ALIGN: u64 = 4 * 1024 * 1024;

/// The honest RAM plan for this payload pair — derived, not fixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpaPlan {
    /// Guest RAM span committed to the EPT map.
    pub ram_size: u64,
    /// `KERNEL_GPA` + the staged member-0 page span (the protected-mode
    /// image end, page-aligned).
    pub kernel_end_gpa: u64,
    /// initrd gpa — `ram_size - initrd_pages * 4096` rounded DOWN to the
    /// 2 MiB leaf edge: both ends of the flanking zero runs land
    /// leaf-aligned so the arena pays huge leaves, not 4 KiB frames,
    /// for the guest's largest zero span.
    pub initrd_gpa: u64,
    /// initrd span end — leaf-aligned up; the pad between the staged
    /// cpio and this edge is never committed (the guest reads only
    /// `ramdisk_size` bytes from `initrd_gpa`).
    pub initrd_end_gpa: u64,
    /// Window slots for member 0 (the protected image).
    pub kernel_pages: u64,
    /// Window slots for member 1 (the initrd cpio).
    pub initrd_pages: u64,
    /// Window slot where member 1 starts.
    pub initrd_first_slot: u64,
}

/// Compute the plan. `free_bytes` is the grant-band's honest remaining
/// capacity (the retype budget the whole guest RAM must fit inside).
/// `None` when the pair can't fit — the named bound, not a silent
/// clamp.
pub fn plan_layout(
    bz: &BzImage,
    kernel_pages: u64,
    _initrd_len: u64,
    initrd_pages: u64,
    free_bytes: u64,
) -> Option<GpaPlan> {
    let kernel_end = KERNEL_GPA as u64 + kernel_pages * 4096;
    let initrd_end_len = initrd_pages * 4096;
    // The kernel's own bound: whichever of preferred-address+init_size
    // or the staged end is larger; plus the initrd band on top.
    let need = core::cmp::max(bz.pref_address() + u64::from(bz.init_size()), kernel_end);
    let need = need + initrd_end_len;
    let ram_size = need.div_ceil(RAM_ALIGN) * RAM_ALIGN;
    // corr F-W4BZ-REV-6: the flat-32 entry plan only holds for a
    // 64-bit bzImage that loads at KERNEL_GPA — refuse a header that
    // asks otherwise rather than staging it at the wrong gpa.
    if bz.code32_start() != KERNEL_GPA || bz.xloadflags() & XLF_KERNEL_64 == 0 {
        return None;
    }
    // The band pays the committed RAM span; the staged spans already
    // live inside `ram_size` — pricing them again double-counts.
    if ram_size > free_bytes {
        return None;
    }
    // Leaf-align the initrd span: the flanking zero runs' edges then
    // land on 2 MiB boundaries and the guest's ~38 MiB zero interior
    // stages as ~19 PD-PS leaves instead of ~10 K 4 KiB frames — the
    // CDT arena's priced bound (~4 K nodes live at staging) cannot
    // carry per-page frames for a span this size. The tail pad
    // between the staged cpio and the boundary stays unmapped — the
    // guest never reads past `ramdisk_size`.
    let initrd_gpa = (ram_size - initrd_end_len) & !(0x20_0000 - 1);
    let initrd_end_gpa = (initrd_gpa + initrd_end_len + 0x20_0000 - 1) & !(0x20_0000 - 1);
    Some(GpaPlan {
        ram_size,
        kernel_end_gpa: kernel_end,
        initrd_gpa,
        initrd_end_gpa,
        kernel_pages,
        initrd_pages,
        initrd_first_slot: kernel_pages,
    })
}

/// A `(gpa_start, page_count)` committed run of retyped zero frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZeroRun {
    pub gpa: u64,
    pub pages: u64,
}

/// The zero-fill coverage — every guest page NOT carrying authored
/// content (zpage/cmdline/gdt/acpi band page, kernel, initrd). Emitted
/// in ascending gpa order; `n` bounds the live prefix of the fixed
/// array.
pub fn zero_runs(plan: &GpaPlan) -> ([ZeroRun; 6], usize) {
    let mut runs = [ZeroRun { gpa: 0, pages: 0 }; 6];
    let mut n = 0usize;
    let mut push = |gpa: u64, end: u64| {
        if end > gpa {
            runs[n] = ZeroRun {
                gpa,
                pages: (end - gpa) / 4096,
            };
            n += 1;
        }
    };
    push(0, ZPAGE_GPA as u64);
    push(GDT_GPA as u64 + 4096, ACPI_GPA as u64);
    push(ACPI_GPA as u64 + 4096, super::ACPI_BAND_END);
    push(plan.kernel_end_gpa, plan.initrd_gpa);
    push(plan.initrd_end_gpa, plan.ram_size);
    (runs, n)
}

// ── x86 emulation tables ─────────────────────────────────────────────

/// COM1 — the guest's serial line (earlyprintk=serial,0x3f8,115200).
pub const SERIAL_PORT: u16 = 0x3F8;
/// COM1 LSR (port 5) — THRE|TEMT always set: the transmitter is empty,
/// so `outb(0x3f8)` never blocks the guest.
pub const UART_LSR_READY: u64 = 0x60;

/// Reply for an `in` on a COM1 register — LSR ready, everything else 0.
pub fn uart_in(port: u16) -> u64 {
    if port == SERIAL_PORT + 5 {
        UART_LSR_READY
    } else {
        0
    }
}

/// Default `in` reply off the declared surface — a floating bus reads
/// all-ones for the port width (the x86 dead-bus convention).
pub fn bus_in_default(size: u64) -> u64 {
    match size {
        1 => 0xFF,
        2 => 0xFFFF,
        4 => 0xFFFF_FFFF,
        _ => 0xFFFF_FFFF,
    }
}

/// What an MSR write needs from the door surface — the reply decision
/// is pure; `linux_leg` binds it to `VCPU_SREG_*` writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsrWrite {
    /// Benign — log and resume (most boot-time MSRs land here).
    Swallow,
    /// `MSR_EFER` — applies through the sreg door so guest paging
    /// evolution is real state.
    Efer,
    /// `MSR_FS_BASE` — applies through `VCPU_SREG_FS_BASE`.
    FsBase,
    /// `MSR_GS_BASE` — applies through `VCPU_SREG_GS_BASE`.
    GsBase,
    /// A register the door surface cannot express (KERNEL_GS_BASE /
    /// STAR / LSTAR / SFMASK): swallowed, and the leg's honest bound —
    /// guest userspace syscall entry needs LSTAR+KGS live, which this
    /// surface cannot author. Recorded, not faked.
    Unsupported,
}

/// `SYS_VCPU_RUN` MSR-exit decode — `p0 = index | (write << 32)`.
pub fn msr_index(p0: u64) -> u32 {
    p0 as u32
}
pub fn msr_is_write(p0: u64) -> bool {
    (p0 >> 32) & 1 != 0
}
/// `SYS_VCPU_RUN` IO-exit decode — `p0 = port | (size << 16) | (write << 24)`.
pub fn io_port(p0: u64) -> u16 {
    p0 as u16
}
pub fn io_size(p0: u64) -> u64 {
    (p0 >> 16) & 0xFF
}
pub fn io_is_write(p0: u64) -> bool {
    (p0 >> 24) & 1 != 0
}
/// `SYS_VCPU_RUN` CPUID-exit decode — `p0 = (subleaf << 32) | leaf`.
pub fn cpuid_leaf(p0: u64) -> u32 {
    p0 as u32
}
pub fn cpuid_subleaf(p0: u64) -> u32 {
    (p0 >> 32) as u32
}

/// The CPUID table the guest sees — a flat feature set answering what
/// a 64-bit entry path requires (LM, NX, SYSCALL) plus the benign
/// baseline the bzImage probes. Unknown leaves read zero.
pub fn cpuid_result(leaf: u32, _subleaf: u32) -> (u64, u64, u64, u64) {
    match leaf {
        0 => (0x0000_000D, 0x756E_6547, 0x6C65_746E, 0x4965_6E69),
        1 => {
            // EDX: FPU VME DE PSE TSC MSR PAE MCE CX8 APIC SEP MTRR PGE
            // MCA CMOV PAT CLFLUSH MMX FXSR SSE SSE2 — a warm baseline.
            let edx: u64 = (1 << 0) | (1 << 3) | (1 << 4) | (1 << 5) | (1 << 6)
                | (1 << 7) | (1 << 8) | (1 << 9) | (1 << 11) | (1 << 12)
                | (1 << 13) | (1 << 14) | (1 << 15) | (1 << 16) | (1 << 19)
                | (1 << 23) | (1 << 24) | (1 << 25) | (1 << 26);
            // ECX: SSE3 PCLMUL SSSE3 SSE4.1 SSE4.2 MOVBE POPCNT x2APIC
            // TSCD — modest and all-emulable.
            let ecx: u64 = (1 << 0) | (1 << 1) | (1 << 9) | (1 << 19) | (1 << 20)
                | (1 << 22) | (1 << 23) | (1 << 24) | (1 << 21);
            (1, 0, ecx, edx)
        }
        7 => {
            // EBX: FSGSBASE BMI1 BMI2 SMEP — INVPCID stays out of the
            // advertised word (the carrier has no INVPCID emulation,
            // so the kernel must not take that path).
            (0, (1 << 0) | (1 << 3) | (1 << 7) | (1 << 8), 0, 0)
        }
        0x8000_0000 => (0x8000_0008, 0, 0, 0),
        0x8000_0001 => {
            // EDX: SYSCALL(bit11) | NX(bit20) | LM(bit29) | RDTSCP(27).
            let edx: u64 = (1 << 11) | (1 << 20) | (1 << 27) | (1 << 29)
                | (1 << 0) | (1 << 8) | (1 << 26) | (1 << 29);
            (0, 0, 0, edx)
        }
        0x8000_0002..=0x8000_0004 => {
            // Brand string "VeridianOS guest" — 48B across three leaves.
            let brand = b"VeridianOS guest kernel\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00";
            let base = (leaf - 0x8000_0002) as usize * 16;
            let w = |o: usize| -> u64 {
                u64::from(u32::from_le_bytes([
                    brand[base + o],
                    brand[base + o + 1],
                    brand[base + o + 2],
                    brand[base + o + 3],
                ]))
            };
            (w(0), w(4), w(8), w(12))
        }
        0x8000_0007 => (0, 0, 0, 1 << 8), // EDX bit 8 — invariant TSC.
        0x8000_0008 => (0x0000_3028, 0, 0, 0), // phys 48 / virt 40.
        _ => (0, 0, 0, 0),
    }
}

/// The MSR-write disposition — which writes bind to real guest state
/// (EFER/FS/GS via the sreg door) and which are swallowed or the named
/// wedge.
pub fn msr_write_kind(msr: u32) -> MsrWrite {
    match msr {
        0xC000_0080 => MsrWrite::Efer,
        0xC000_0100 => MsrWrite::FsBase,
        0xC000_0101 => MsrWrite::GsBase,
        0xC000_0102 | 0xC000_0081 | 0xC000_0082 | 0xC000_0083 => MsrWrite::Unsupported,
        _ => MsrWrite::Swallow,
    }
}

/// The MSR-read reply — EFER/FS/GS read the door-authored image the
/// caller tracks (`reply` is `None` for them so `linux_leg` answers
/// from its shadow); everything else is a benign zero.
pub fn msr_read_kind(msr: u32) -> MsrWrite {
    msr_write_kind(msr)
}

// ── Guest UART line discipline ───────────────────────────────────────

/// Line-buffered COM1 sink — the leg feeds guest bytes, the driver
/// drains whole lines for the serial log's `[guest]` prefix.
pub struct Uart {
    buf: [u8; 512],
    len: usize,
}

impl Uart {
    pub const fn new() -> Self {
        Uart {
            buf: [0; 512],
            len: 0,
        }
    }

    /// Feed one guest byte; returns the line length to flush when the
    /// guest emitted `\n` or the buffer filled (the caller reads
    /// `line()` then `clear()`).
    pub fn feed(&mut self, byte: u8) -> Option<usize> {
        if byte == b'\r' {
            return None;
        }
        if self.len < self.buf.len() {
            self.buf[self.len] = byte;
            self.len += 1;
        }
        if byte == b'\n' || self.len == self.buf.len() {
            return Some(self.len);
        }
        None
    }

    /// The buffered bytes as `&str` (the guest stream is ASCII; any
    /// stray byte renders as `?` — sanitized in place).
    pub fn line(&mut self, len: usize) -> &str {
        let n = len.min(self.buf.len());
        for b in self.buf[..n].iter_mut() {
            if !b.is_ascii() {
                *b = b'?';
            }
        }
        unsafe { core::str::from_utf8_unchecked(&self.buf[..n]) }
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Bytes still buffered without a newline — flushed at leg end.
    pub fn pending(&self) -> usize {
        self.len
    }
}

// ── Entry-state constants for the flat-32 door authoring ─────────────

/// Flat-32 code segment AR — `0xC09B` (P|DPL0|S|exec/read, 32-bit,
/// 4 KiB granularity). `VCPU_SREG_*` encodings verbatim.
pub const CODE_AR_32: u64 = 0xC09B;
/// Flat-32 data segment AR — `0xC093`.
pub const DATA_AR_32: u64 = 0xC093;
/// LDTR unusable — bit 16 set.
pub const SEG_UNUSABLE_AR: u64 = 0x1_0000;
/// A busy 32-bit TSS descriptor's access byte — GDT index 1.
pub const TSS_DESC_ACCESS: u8 = 0x8B;
/// TR access rights for entry — busy 32-bit TSS (`type 0xB`, P).
pub const TR_AR_ENTRY: u64 = 0x008B;
/// The guest-visible TSS image lives inside the GDT frame's tail half
/// (0x9000 page — mapped authored either way).
pub const TSS_GPA: u64 = 0x9800;
/// TR selector — GDT index 1.
pub const TSS_SEL: u16 = 0x08;
/// TSS descriptor limit (the 104-byte 32-bit TSS's minimum).
pub const TSS_LIMIT: u64 = 0x67;

// ── Leg bounds ───────────────────────────────────────────────────────

/// Exit-loop cap — decompression + deep `start_kernel` should finish
/// far under this; a hang surfaces as the bound trip, not a hang.
pub const MAX_CONSUMER_EXITS: u64 = 4_000_000;
/// EPT-violation log cap — the first few faults name the wedge.
pub const MAX_EPT_LOG: u64 = 16;
/// Consumer-owned root slots above the grant band (window cnode is
/// 200, grants 208..232 — these stay below/above per ADR-0005).
pub const ZERO_WIN_SLOT_BASE: u64 = 240;
/// Radix-12 zero-window cnodes — three cover ~50 MiB of guest zeros.
pub const ZERO_WIN_COUNT: u64 = 4;
/// Scratch slot the consumer retypes single frames through.
pub const CONSUMER_WORK_SLOT: u64 = 244;
/// Authored-page slot band (zpage/cmdline/gdt/acpi/lapic-stub).
pub const AUTHORED_SLOT_BASE: u64 = 245;
/// LAPIC MMIO stub — a zero page swallowing legacy lapic probes at
/// 0xFEE0_0000 (the MADT declares x2APIC-only, but the stub keeps a
/// stray MMIO read from surfacing as an EPT wedge).
pub const LAPIC_STUB_GPA: u64 = 0xFEE0_0000;

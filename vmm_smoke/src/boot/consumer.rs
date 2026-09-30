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
    /// initrd span end — leaf-aligned up. Placement edge only: the
    /// staged cpio ends `initrd_pages` pages after `initrd_gpa` and the
    /// pad between that staged end and this edge is zero-committed
    /// like any other non-authored page — the e820 map advertises the
    /// whole span to `ram_size` as usable, so every byte under
    /// `ram_size` must be EPT-backed or memblock's top-down
    /// allocations land on unmapped guest physical pages.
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
    // between the staged cpio and the boundary is NOT free to leave
    // unmapped: the e820 usable span runs to `ram_size`, so the
    // guest's top-down memblock allocations (early page tables, the
    // sparsemem `mem_section` arrays) land there first — an unmapped
    // pad is a hardware-visible black hole inside "usable" RAM.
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
    // Zeros resume at the STAGED initrd end, not the leaf-aligned
    // `initrd_end_gpa`: the pad in between is e820-usable guest RAM
    // and must be backed, or memblock top-down allocations there
    // fault on every access (w7's sparse_init NULL-deref — the
    // guest's `mem_section` arrays landed on unmapped pages).
    push(
        plan.initrd_gpa + plan.initrd_pages * 4096,
        plan.ram_size,
    );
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

// ── PIT channel 2 (the `pit_calibrate_tsc` consumer) ─────────────────

/// PIT ch2 data port — the kernel arms mode/reload here, then polls
/// the counter to calibrate TSC.
pub const PIT2_DATA_PORT: u16 = 0x42;
/// PIT mode/command port — a write arms ch2 counting and resets the
/// lobyte/hibyte read-back flip-flop.
pub const PIT_MODE_PORT: u16 = 0x43;
/// Port B — bit0 is the ch2 gate input.
pub const PORT_B: u16 = 0x61;
/// Ticks the channel spends per serviced exit: a `SYS_VCPU_RUN`
/// round trip costs ~10 ms of wall time, and the 8254 runs at
/// 1.19318 MHz — ≈11,932 counts. The model debits that much per
/// serviced exit so the counter moves at the hardware-true rate the
/// poll loop is sampling.
pub const PIT2_TICKS_PER_EXIT: u64 = 11_932;

/// Minimal 8254 channel-2 counter — gate, reload latch, and the
/// lobyte/hibyte read-back flip-flop. Only what `pit_calibrate_tsc`
/// reads: `out 0x61` (gate on) -> `out 0x43` (mode0 lobyte/hibyte) ->
/// `out 0x42` x2 (reload) -> `in 0x42` poll. A dead-bus 0xff reply
/// never moves, so the guest's 50,000-iteration bound burned exits
/// at service latency instead of seeing the counter walk.
pub struct Pit2 {
    gate: bool,
    armed: bool,
    high_next: bool,
    lo: u64,
    reload: u64,
    count: u64,
}

impl Pit2 {
    pub const fn new() -> Self {
        Pit2 {
            gate: false,
            armed: false,
            high_next: false,
            lo: 0,
            reload: 0x1_0000,
            count: 0,
        }
    }

    /// `out 0x61` — bit0 drives the gate input.
    pub fn write_gate(&mut self, value: u64) {
        self.gate = value & 1 != 0;
    }

    /// `out 0x43` — channel 2 / lobyte-then-hibyte mode: arm counting
    /// and restart the read-back flip-flop on the low byte.
    pub fn write_mode(&mut self) {
        self.armed = true;
        self.high_next = false;
    }

    /// `out 0x42` — lobyte then hibyte assemble the reload latch; the
    /// counter restarts from it once the high byte lands.
    pub fn write_data(&mut self, value: u64) {
        if self.high_next {
            self.reload = (((value & 0xFF) << 8) | self.lo) & 0xFFFF;
            if self.reload == 0 {
                self.reload = 0x1_0000;
            }
            self.count = self.reload;
            self.high_next = false;
        } else {
            self.lo = value & 0xFF;
            self.high_next = true;
        }
    }

    /// One serviced exit's worth of real time, gated + armed. The
    /// counter wraps at the reload latch like the 8254's mode 0 —
    /// modulo the reload, so latches smaller than a whole exit's debit
    /// (or debits spanning several periods) wrap instead of u64
    /// underflowing (F-W8SIN-REV-2: the old `reload - (TICKS - count)`
    /// arm dove negative for latch < ~11.9k).
    pub fn tick(&mut self) {
        if self.gate && self.armed {
            let mut ticks = PIT2_TICKS_PER_EXIT;
            while ticks >= self.count {
                ticks -= self.count;
                self.count = self.reload;
            }
            self.count -= ticks;
        }
    }

    /// `in 0x42` — lobyte/hibyte read-back of the running count.
    pub fn read(&mut self) -> u64 {
        let byte = if self.high_next {
            (self.count >> 8) & 0xFF
        } else {
            self.count & 0xFF
        };
        self.high_next = !self.high_next;
        byte
    }
}

// ── PIT channel 0 (the `i8253` clockevent source, W11) ─────────────────

/// PIT ch0 data port — the guest's clockevent programs mode 2/3 here;
/// the W11 leg polls the terminal count to raise IRQ0.
pub const PIT0_DATA_PORT: u16 = 0x40;

/// Channel-0 select bits in the 0x43 mode word (`out 0x43`):
/// bits 7:6 = 00 → ch0 (vs 10 → ch2, which `Pit2` owns).
pub const PIT_MODE_CH0_SEL: u64 = 0b00 << 6;

/// Periodic channel-0 counter — mode-2/3 rate-generator semantics the
/// guest's `i8253` clockevent needs: reload latch, terminal-count flag,
/// and the lobyte/hibyte flip-flop. Only ch0-select mode words arm it;
/// ch2/generic mode words leave it disarmed (the `Pit2` ch2 model keeps
/// sole ownership of the shared mode port's other selects).
pub struct Pit0 {
    armed: bool,
    high_next: bool,
    lo: u64,
    reload: u64,
    count: u64,
    expired: bool,
}

impl Pit0 {
    pub const fn new() -> Self {
        Pit0 {
            armed: false,
            high_next: false,
            lo: 0,
            reload: 0,
            count: 0,
            expired: false,
        }
    }

    /// `out 0x43` with a ch0-select mode word — arm periodic counting
    /// and restart the read-back flip-flop on the low byte.
    pub fn write_mode(&mut self) {
        self.armed = true;
        self.high_next = false;
        self.expired = false;
    }

    /// `out 0x40` — lobyte then hibyte assemble the reload latch; the
    /// counter restarts from it once the high byte lands. A zero latch
    /// means 0x1_0000 per the 8254 convention.
    pub fn write_data(&mut self, value: u64) {
        if self.high_next {
            self.reload = (((value & 0xFF) << 8) | self.lo) & 0xFFFF;
            if self.reload == 0 {
                self.reload = 0x1_0000;
            }
            self.count = self.reload;
            self.high_next = false;
            self.expired = false;
        } else {
            self.lo = value & 0xFF;
            self.high_next = true;
        }
    }

    /// One serviced exit's worth of real time (same service-latency
    /// debit as `Pit2`: ≈11,932 counts per `SYS_VCPU_RUN` round trip).
    /// Periodic: the counter wraps at the reload latch and latches the
    /// terminal-count flag once per period for the IRQ0 feeder.
    pub fn tick(&mut self) {
        if !self.armed || self.reload == 0 {
            return;
        }
        let mut ticks = PIT2_TICKS_PER_EXIT;
        while ticks >= self.count {
            ticks -= self.count;
            self.count = self.reload;
            self.expired = true;
        }
        self.count -= ticks;
    }

    /// `in 0x40` — lobyte/hibyte read-back of the running count.
    pub fn read(&mut self) -> u64 {
        let byte = if self.high_next {
            (self.count >> 8) & 0xFF
        } else {
            self.count & 0xFF
        };
        self.high_next = !self.high_next;
        byte
    }

    /// Consume one pending terminal count — the IRQ0 feeder calls this
    /// after `tick()`; `true` = raise IRQ0 this exit.
    pub fn take_expired(&mut self) -> bool {
        if self.expired {
            self.expired = false;
            true
        } else {
            false
        }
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
            // EBX[23:16]: logical processors per package (1 vcpu) —
            // the guest's smp_num_siblings source. EBX[15:8]:
            // CLFLUSH line size in 8-byte units = 8 (64B) — the guest
            // recomputes x86_cache_alignment from this; a zero answer
            // leaves it 0 and the ring-buffer allocator's
            // roundup-by-alignment math folds to kzalloc(0) → the
            // fortify memset panic (w9-native-halt-console bound).
            let ebx: u64 = (1 << 16) | (8 << 8);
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
            (1, ebx, ecx, edx)
        }
        4 => {
            // Deterministic cache parameters, sub-leaf 0 = one L1 data
            // cache, 64B line; sub-leaf >= 1 reports "no more caches"
            // (EAX.type = 0) so the guest's enumeration loop ends.
            match _subleaf {
                0 => (0x21, 0x0140_003f, 0x3ff, 0),
                _ => (0, 0, 0, 0),
            }
        }
        7 => {
            // EBX: FSGSBASE BMI1 BMI2 SMEP — the kernel probes these
            // for the low-level feature word. INVPCID stays out of
            // the advertised word (the carrier has no INVPCID
            // emulation): advertising it arms the guest's invpcid
            // TLB flushes, which raise #UD unless leaf1's PCID bit
            // also let the guest set CR4.PCIDE — this table does not
            // expose PCID, so INVPCID must not appear either (the w9
            // native_halt park was that early invpcid_flush_all #UD →
            // early_idt, halting with IF=0 before trap_init).
            (0, (1 << 0) | (1 << 3) | (1 << 7) | (1 << 8), 0, 0)
        }
        // W11 (guest-clock): TSC frequency leaves so the guest's
        // tsc_khz computes without reference-clock hardware. Leaf
        // 0x15: denominator=1, numerator=120, crystal=25 MHz →
        // TSC = 25 MHz × 120/1 = 3.0 GHz exactly. Leaf 0x16: base
        // 3000 MHz (max/bus identical — a fixed-frequency guest TSC;
        // the invariant-TSC leaf 0x80000007 bit 8 stays the stability
        // claim). The rate matches the host class the W9
        // preemption-quantum (30M TSC ≈ 10 ms) already assumes.
        0x15 => (1, 120, 25_000_000, 0),
        0x16 => (3000, 3000, 100, 0),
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
        0x8000_0006 => (0, 0, 0x0400_0840, 0), // L2: 1 MB, 8-way, 64B line.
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

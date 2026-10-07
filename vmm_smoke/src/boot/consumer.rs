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
/// First child slot of the untyped grant band — w13-guest-oom: the
/// band relocated from 208 (the zero-window/work/authored machinery
/// at 240+ fences a count larger than 32 at the old base).
pub const PAYLOAD_GRANT_BASE: u64 = 512;
/// Untyped caps granted this profile (the whole ADAPTER pool — vmm
/// spawns first, the assistant's `mem_grant` is behind it).
pub const PAYLOAD_GRANT_COUNT: u64 = 72;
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
/// `DomainPayloadInfo` member layout base -- the re-declared mirror of
/// `libveridian::payload::DOMAIN_PAYLOAD_WINDOW_BASE` (window index 0
/// shares its cptr with the containing CNode and is unresolvable, so
/// member frames pack contiguously from index 1).
pub const PAYLOAD_WINDOW_DATA_BASE: u64 = 1;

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
    let mut end_slot = PAYLOAD_WINDOW_DATA_BASE;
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

/// Guest-RAM floor (256 MiB): the plan must carry the guest's working
/// set — kernel image + initramfs + page tables + slab + userspace —
/// not just the staged spans. w13-guest-oom: a plan sized to the
/// payload `need` alone landed the Alpine guest at 52 MiB e820 RAM
/// (~16 MiB managed after kernel reservations) and its page allocator
/// deadlocked at t+248s guest-time; the floor is the honest bound the
/// 72-slot grant band carries end-to-end (~2722 staged pages + ~750
/// zero/window/object caps inside 288 MiB of pool room).
pub const GUEST_RAM_FLOOR: u64 = 256 * 1024 * 1024;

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
    // or the staged end is larger; plus the initrd band on top. The
    // working-set floor rides above that: the guest needs room for its
    // own allocator, not just the committed spans — a plan at the
    // payload need alone deadlocks its page allocator (w13-guest-oom).
    let need = core::cmp::max(bz.pref_address() + u64::from(bz.init_size()), kernel_end);
    let need = need + initrd_end_len;
    let ram_size = core::cmp::max(need.div_ceil(RAM_ALIGN) * RAM_ALIGN, GUEST_RAM_FLOOR);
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
        initrd_first_slot: kernel_pages + PAYLOAD_WINDOW_DATA_BASE,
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
/// PIT ch0 data port — the `clockevent_i8253` periodic tick source.
pub const PIT0_DATA_PORT: u16 = 0x40;
/// PIT mode/command port — a write arms ch2 counting and resets the
/// lobyte/hibyte read-back flip-flop.
pub const PIT_MODE_PORT: u16 = 0x43;
/// Port B — bit0 is the ch2 gate input.
pub const PORT_B: u16 = 0x61;
/// Raw 8254 input ticks per serviced exit. ~10 ms of wall time pass
/// per `SYS_VCPU_RUN` round trip, so at the part's 1.19318 MHz input
/// clock one exit is ~11,932 ticks — the same quantum the real i8254
/// model debits (`pit::PIT_TICKS_PER_EXIT = 11_932`).
///
/// The model's count registers run in coarser *service grains*, not
/// raw input ticks: the guest-side calibration loops sample the
/// counter through the exit latency — for `pit_verify_msb`'s
/// two-byte read to see a stable MSB the debit must stay under 256
/// counts/exit, and for `pit_calibrate_tsc`'s `pitcnt >= loopmin`
/// sanity bound (loopmin = 5000 against a 59,659 latch) the expiry
/// must take at least ~5,000 reads. `PIT2_TICKS_PER_GRAIN` converts
/// the raw quantum into the ~11 grains/exit debit that lands inside
/// both windows.
pub const PIT2_TICKS_PER_EXIT: u64 = 11_932;
/// Input ticks per service grain — `PIT2_TICKS_PER_EXIT / 1_084`
/// yields the ~11 grains/exit debit the calibration windows bound.
pub const PIT2_TICKS_PER_GRAIN: u64 = 1_084;
/// Service grains debited per serviced exit —
/// `PIT2_TICKS_PER_EXIT / PIT2_TICKS_PER_GRAIN` (11).
pub const PIT2_GRAINS_PER_EXIT: u64 = PIT2_TICKS_PER_EXIT / PIT2_TICKS_PER_GRAIN;

/// Minimal 8254 PIT — channel 2 (the `pit_calibrate_tsc` /
/// `quick_pit_calibrate` consumer: `out 0x61` gate → `out 0x43` mode
/// → `out 0x42` ×2 reload → `in 0x42`/`in 0x61` polls, OUT2 rising on
/// terminal count) plus channel 0 (the `clockevent_i8253` periodic
/// tick whose terminal count is the IRQ0 virtual-wire source —
/// w10-guest-tick). The w8sine shape grew: `write_mode`/`read`/
/// `write_data` now take the channel the port selects (0x40 → ch0,
/// 0x42 → ch2; 0x43 picks by control-byte channel bits).
pub struct Pit2 {
    gate: bool,
    ch: [PitChan; 2],
    /// Ch0 terminal counts latched until the leg injects IRQ0.
    irq0_pending: bool,
    /// Channel the last control word selected — `0x42` data bytes
    /// program whichever channel the mode word named, so a sel==1
    /// (unmodelled DRAM-refresh) program drops here instead of
    /// clobbering the ch2 slot (F-W10GT-REV-8). `None` = unselected
    /// or sel==1.
    data_sel: Option<usize>,
}

/// One 8254 channel: control mode, reload latch, running count,
/// lobyte/hibyte read-back flip-flop, and the OUT latch (mode 0:
/// rises on terminal count; mode 2/3: pulse → reload → repeat).
#[derive(Clone, Copy)]
struct PitChan {
    armed: bool,
    periodic: bool,
    high_next: bool,
    lo: u64,
    reload: u64,
    count: u64,
    out: bool,
    /// Count-latch image — the access==0 control word freezes the
    /// running count for the next two `in` bytes (then unlatches).
    latched: Option<u16>,
}

impl PitChan {
    const fn new() -> Self {
        PitChan {
            armed: false,
            periodic: false,
            high_next: false,
            lo: 0,
            reload: 0x1_0000,
            count: 0,
            out: false,
            latched: None,
        }
    }
}

impl Pit2 {
    pub const fn new() -> Self {
        Pit2 {
            gate: false,
            ch: [PitChan::new(), PitChan::new()],
            irq0_pending: false,
            data_sel: None,
        }
    }

    /// `out 0x61` — bit0 drives the ch2 gate input.
    pub fn write_gate(&mut self, value: u64) {
        self.gate = value & 1 != 0;
    }

    /// `out 0x43` — control word: [7:6] channel (00 → ch0 here,
    /// 10 → ch2; 01 is the unmodelled DRAM-refresh channel and 11 is
    /// read-back — neither loads a count), [5:4] access (00 latches
    /// the running count for read-back, 11 = lo/hi), [3:1] mode
    /// (2/3 periodic — 6/7 alias them on real silicon). Arms
    /// counting and restarts the read-back flip-flop on the low
    /// byte.
    pub fn write_mode(&mut self, value: u64) {
        let sel = ((value >> 6) & 3) as usize;
        let access = (value >> 4) & 3;
        let mode = (value >> 1) & 7;
        if sel == 3 {
            return;
        }
        if sel == 1 {
            // Channel 1 (DRAM refresh on PC/AT) is unmodelled — the
            // select still lands so its data writes drop here
            // instead of reaching the ch2 slot.
            self.data_sel = None;
            return;
        }
        let idx = if sel == 0 { 0 } else { 1 };
        self.data_sel = Some(idx);
        if access == 0 {
            // Count-latch: freeze the running count for the next two
            // `in` bytes on this channel's data port.
            let c = &mut self.ch[idx];
            c.latched = Some(c.count.min(0xFFFF) as u16);
            c.high_next = false;
            return;
        }
        let c = &mut self.ch[idx];
        c.armed = true;
        // Modes 6/7 are silicon aliases of 2/3 — bit1 selects the
        // rate-generator/periodic class.
        c.periodic = (mode >> 1) & 1 == 1;
        c.high_next = false;
        c.out = false;
        c.latched = None;
        // Access mode 1/2 (lobyte-only / hibyte-only) is rare in the
        // 6.6 boot path; the lo/hi latch assembly stays the model's
        // single shape.
        let _ = access;
    }

    /// `out 0x40` (ch0) / `out 0x42` (ch2) — lobyte then hibyte
    /// assemble the reload latch; the counter restarts from it once
    /// the high byte lands. The byte feeds the channel the last
    /// control word selected (`data_sel`), not the port index — a
    /// sel==1 program drops rather than clobbering ch2.
    pub fn write_data(&mut self, _idx: usize, value: u64) {
        let Some(sel) = self.data_sel else { return };
        let c = &mut self.ch[sel];
        if c.high_next {
            c.reload = (((value & 0xFF) << 8) | c.lo) & 0xFFFF;
            if c.reload == 0 {
                c.reload = 0x1_0000;
            }
            c.count = c.reload;
            c.high_next = false;
        } else {
            c.lo = value & 0xFF;
            c.high_next = true;
        }
    }

    /// One serviced exit's worth of model time. Ch2 runs while the
    /// guest holds the gate high and is armed; its OUT latch rises on
    /// terminal count and stays — `pit_calibrate_tsc` polls
    /// `in 0x61` bit5 for exactly that edge, and `pit_expect_msb`
    /// watches the MSB walk. Ch0 (the IRQ0 source) is periodic: each
    /// wrap latches one pending tick until the leg injects it.
    pub fn tick(&mut self) {
        // Mode-0 counts through zero after OUT rises — the latch is
        // observational only. Gating on `!out` froze the counter the
        // first time an arm beat a latch write (count=0 → spurious
        // terminal on tick one), and expect_msb spun to its 50000
        // bound reading a static MSB.
        if self.gate && self.ch[1].armed {
            let c = &mut self.ch[1];
            if Self::count_down(c) {
                c.out = true;
            }
        }
        if self.ch[0].armed && Self::count_down(&mut self.ch[0]) {
            self.irq0_pending = true;
            if !self.ch[0].periodic {
                self.ch[0].armed = false;
                self.ch[0].out = true;
            }
        }
    }

    /// Ch0's pending IRQ0 — `clockevent_i8253` ticks `jiffies_64`.
    pub fn irq0_due(&self) -> bool {
        self.irq0_pending
    }

    /// Consume the latched IRQ0 (the leg's inject fired).
    pub fn take_irq0(&mut self) {
        self.irq0_pending = false;
    }

    /// Subtract one exit's debit; true on terminal count. Periodic
    /// channels wrap at the reload latch; one-shots wrap through
    /// 0xFFFF like hardware (OUT already latched separately). Modulo
    /// walking keeps debits spanning several periods exact —
    /// F-W8SIN-REV-2's underflow stays dead. An armed channel whose
    /// count never loaded runs the silicon's 0 → 65,536 epoch — it
    /// does not report a terminal count on the first exit
    /// (F-W10GT-REV-9).
    fn count_down(c: &mut PitChan) -> bool {
        let mut ticks = PIT2_TICKS_PER_EXIT / PIT2_TICKS_PER_GRAIN;
        let mut hit = false;
        while ticks > 0 {
            // count==0 is the 65,536 epoch, not an instant terminal.
            let left = if c.count == 0 { 0x1_0000 } else { c.count };
            if ticks >= left {
                ticks -= left;
                hit = true;
                c.count = if c.periodic { c.reload } else { 0x1_0000 };
            } else {
                c.count = left - ticks;
                ticks = 0;
            }
        }
        hit
    }

    /// `in 0x40` (ch0) / `in 0x42` (ch2) — lobyte/hibyte read-back of
    /// the running count, or of the count-latch image while one is
    /// held (clears after the high byte).
    pub fn read(&mut self, idx: usize) -> u64 {
        let c = &mut self.ch[idx & 1];
        let word = c.latched.map(u64::from).unwrap_or(c.count);
        let byte = if c.high_next {
            (word >> 8) & 0xFF
        } else {
            word & 0xFF
        };
        if c.high_next {
            c.latched = None;
        }
        c.high_next = !c.high_next;
        byte
    }

    /// Park-census snapshot: ch0 (armed, count, pending IRQ0) and
    /// ch2 (armed, count, gate, OUT2) — names which arm step never
    /// ran when the guest parks.
    pub fn state(&self) -> (u64, u64, u64, u64, u64, u64, u64) {
        (
            self.ch[0].armed as u64,
            self.ch[0].count,
            self.irq0_pending as u64,
            self.ch[1].armed as u64,
            self.ch[1].count,
            self.gate as u64,
            self.ch[1].out as u64,
        )
    }

    /// `in 0x61` — the NMI/keyboard status port: bit0 echoes the ch2
    /// gate, bit5 carries OUT2 (`pit_calibrate_tsc`'s expiry poll).
    /// The w9 toggle hack (bit5 alternating per read) made the wait
    /// loop exit on the first sample — a guaranteed calibration
    /// failure; this is the real latch now.
    pub fn read_port_b(&self) -> u64 {
        (self.gate as u64) | ((self.ch[1].out as u64) << 5)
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
    /// STAR / LSTAR / SFMASK): swallowed. W15 (syscall-delivery):
    /// those indexes now pass through in-guest under the VMCS MSR
    /// bitmap + hardware swap lists (kernel-owned, owner ruling) --
    /// this arm is only the fallback disposition on a platform whose
    /// capability fold drops the bitmap bit; on armed runs these
    /// writes never exit at all.
    Unsupported,
    /// x2APIC window (APIC_BASE 0x1B / TSC_DEADLINE 0x6E0 /
    /// 0x800..=0x8FF) — the w10 LAPIC register file + LVT timer model
    /// (`Lapic`), the leg's interrupt source.
    Apic,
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
        0 => (0x0000_0016, 0x756E_6547, 0x6C65_746E, 0x4965_6E69),
        1 => {
            // EBX[23:16]: logical processors per package (1 vcpu) —
            // the guest's smp_num_siblings source. EBX[15:8]:
            // CLFLUSH line size in 8-byte units = 8 (64B) — the guest
            // recomputes x86_cache_alignment from this; a zero answer
            // leaves it 0 and the ring-buffer allocator's
            // roundup-by-alignment math folds to kzalloc(0) → the
            // fortify memset panic (w9-native-halt-console bound).
            let ebx: u64 = (1 << 16) | (8 << 8);
            // EXT-ENUM F-5: MCE/MCA/MTRR/PAT have only zero/drop MSR
            // replies on this dispatcher, so they are not advertised.
            let edx = super::enumeration::LEAF1_EDX;
            // ECX: SSE3 PCLMUL SSSE3 SSE4.1 SSE4.2 MOVBE POPCNT x2APIC
            // TSCD — modest and all-emulable.
            let ecx = super::enumeration::LEAF1_ECX;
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

        7 if _subleaf == 0 => {
            // EBX: FSGSBASE BMI1 BMI2 SMEP — the kernel probes these
            // for the low-level feature word. INVPCID stays out of
            // the advertised word (the carrier has no INVPCID
            // emulation): advertising it arms the guest's invpcid
            // TLB flushes, which raise #UD unless leaf1's PCID bit
            // also let the guest set CR4.PCIDE — this table does not
            // expose PCID, so INVPCID must not appear either (the w9
            // native_halt park was that early invpcid_flush_all #UD →
            // early_idt, halting with IF=0 before trap_init).
            (0, super::enumeration::LEAF7_EBX, 0, 0)
        }
        0x15 => {
            // Nominal TSC frequency: crystal Hz × numerator /
            // denominator. The guest TSC is the host TSC passed
            // through (~2.4 GHz) — 25 MHz × 96 = 2.4 GHz. This is
            // what lets `cpu_khz_from_cpuid` preset lpj_fine so
            // `calibrate_delay` skips its jiffies wait (the w10
            // first-tick bound): honest hypervisor truth, not a
            // device-model shim.
            (1, 96, 25_000_000, 0)
        }
        0x16 => {
            // Processor frequency info — base MHz in EAX (the
            // secondary lpj preset source when 0x15's crystal is
            // absent; both agree at 2400).
            (2400, 2400, 0, 0)
        }
        0x8000_0000 => (0x8000_0008, 0, 0, 0),
        0x8000_0001 => {
            // EDX: SYSCALL(bit11) | NX(bit20) | LM(bit29).
            // RDTSCP (bit 27) is deliberately absent: the vmcs12
            // secondary controls don't set enable-RDTSCP, so L2's
            // `rdtscp` #UDs — the guest patched `rdtsc_ordered` onto
            // it and swapper died in `delay_tsc` (the v17 oops:
            // `Code: ... <0f> 01 f9 ...`, "Attempted to kill init").
            // With the bit clear the alternatives stay on `rdtsc`,
            // which exits cleanly.
            let edx = super::enumeration::EXT1_EDX;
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
        0x8000_0007 => (0, 0, 0, 1 << 8),      // EDX bit 8 — invariant TSC.
        0x8000_0008 => (0x0000_3028, 0, 0, 0), // phys 40 / virt 48 (SPEC-ENUM-2).
        _ => (0, 0, 0, 0),
    }
}

/// The MSR-write disposition — which writes bind to real guest state
/// (EFER/FS/GS via the sreg door) and which are swallowed or the named
/// wedge.
pub fn msr_write_kind(msr: u32) -> MsrWrite {
    if msr == LAPIC_BASE_MSR || msr == LAPIC_TSCD_MSR || (LAPIC_MSR_FIRST..=LAPIC_MSR_LAST).contains(&msr) {
        return MsrWrite::Apic;
    }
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

// ── w10 LAPIC (x2APIC) LVT timer — W10-GUEST-TICK lane ─────────────
//
// The leg's interrupt SOURCE (w9 proved delivery; nothing sourced an
// interrupt until this model). An x2APIC register file + LVT timer
// debited per serviced exit — Pit2's convention. The guest declined
// x2APIC ("IRQ remapping doesn't support X2APIC mode") and drives the
// 0xFEE0_0000 MMIO page — a committed guest-RAM stub the leg polls per
// exit (`mmio_sync`); the MSR window carries the same register file.
//
// Recorded bounds (ADR W10_GUEST_TICK): TPR stored but unarbitrated
// (single-vector source), EOI swallowed (edge injection carries no IRR
// bit), IRR/TMR/ISR read 0, SELF_IPI MSR swallowed. ICR self-shorthand
// sends deliver: the BSP leg is the only destination, so a self-IPI
// (or an explicit physical-dest-0 fixed send) latches a pending
// injection — DM=NMI bypasses the guest's RFLAGS.IF exactly like hw.

/// MSR `IA32_APIC_BASE` — modeled bits: BSP (8), x2APIC-enable (10,
/// guest-set during `x2apic_enable`), global-enable (11), and the
/// 0xFEE0_0000 base field pinned to what the MADT declares.
pub const LAPIC_BASE_MSR: u32 = 0x1b;
/// MSR `IA32_TSC_DEADLINE` — LVTT mode-10 comparator value.
pub const LAPIC_TSCD_MSR: u32 = 0x6e0;
/// First MSR of the x2APIC register-file window.
pub const LAPIC_MSR_FIRST: u32 = 0x800;
/// Last MSR of the x2APIC register-file window.
pub const LAPIC_MSR_LAST: u32 = 0x8ff;
/// LVT timer register (`LVTT`).
pub const LAPIC_LVTT: u32 = 0x832;
/// Timer initial-count (`TMICT`).
pub const LAPIC_TMICT: u32 = 0x838;
/// Timer current-count (`TMCCT`, read).
pub const LAPIC_TMCCT: u32 = 0x839;
/// Timer divide-config (`DCR`).
pub const LAPIC_DCR: u32 = 0x83e;
/// Interrupt Command Register (`ICR`, x2APIC; `0x300`/`0x310` xAPIC).
pub const LAPIC_ICR: u32 = 0x830;
/// Spurious vector + software enable (`SVR`).
pub const LAPIC_SVR: u32 = 0x80f;
/// End-of-interrupt register (`EOI`, x2APIC; `0x0b0` xAPIC MMIO).
pub const LAPIC_EOI: u32 = 0x80b;
/// LAPIC ID register — xAPIC keeps the id in bits 31:24, x2APIC
/// the full 32; the w13 physical-destination compare reads it.
pub const LAPIC_ID: u32 = 0x802;
/// Logical + destination-format registers — the logical-form
/// targeted decode (flat vs cluster) consults both (w13).
pub const LAPIC_LDR: u32 = 0x80d;
pub const LAPIC_DFR: u32 = 0x80e;
/// Version register (`LVER`) — read-only on both windows (x2APIC
/// MSR 0x803, xAPIC MMIO offset 0x30); the architected
/// `0x0005_0014` always reads back (F-ENUM-6).
pub const LAPIC_VER: u32 = 0x803;
/// LAPIC ticks debited per serviced exit — ≈250 MHz emulated LAPIC
/// bus at the ~10 ms/exit service latency (`PIT2_TICKS_PER_EXIT`'s
/// convention). Self-calibrating: `calibrate_APIC_clock` measures
/// LAPIC ticks inside a PIT-ch2 window, both debited per exit.
pub const LAPIC_TICKS_PER_EXIT: u64 = 2_500_000;
/// The guest's own TSC, read on the host -- guest `rdtsc`
/// executes natively (RDTSC exiting is not armed in either proc
/// control; the pin controls carry the VMX preemption timer
/// alone; the SVM side writes `set_tsc_offset(0)`) and CPUID
/// 0x15 advertises the host's real 2.4 GHz, so a deadline the
/// guest arms is an absolute value on THIS clock -- the fire is
/// `rdtsc() >= deadline`, not a per-exit accumulator's count.
/// w24 root-cause: the removed accumulator anchor set the
/// running count to the deadline at write time, so every arm
/// fired on the next tick() call -- each delivery ran
/// `hrtimer_interrupt` before its real expiry, the reprogram
/// loop never reached a tick boundary, and jiffies stayed 0 for
/// the entire boot.
#[inline]
pub fn guest_tsc() -> u64 {
    // SAFETY: `rdtsc` is an always-available read on x86_64 -- no
    // side effects, no privileged state touched.
    unsafe { core::arch::x86_64::_rdtsc() }
}

/// x2APIC register file + LVT timer.
pub struct Lapic {
    /// `IA32_APIC_BASE` shadow — BSP + base pinned, bits 10/11
    /// guest-writable.
    apic_base: u64,
    /// Register file — offsets 0x800..=0x8FF shadowed as u32s.
    regs: [u32; 0x100],
    /// LVTT initial/current count + armed TSC deadline + the
    /// real-fire census.
    tmict: u64,
    tmcct: u64,
    tsc_deadline: u64,
    tsc_fires: u64,
    /// Last TMICT value observed through the xAPIC MMIO window — the
    /// stub page is guest RAM, so arms are detected by polling.
    mmio_tmict_last: u32,
    /// Last ICRL value observed through the xAPIC MMIO window — a
    /// write is a send; same-value edge detection suffices for the
    /// leg's one-shot self-NMI tests.
    mmio_icrl_last: u32,
    /// Fire latch — the IRR bit the leg's inject site consumes.
    pending: bool,
    /// The LVTT vector latched at FIRE time — on silicon the IRR
    /// bit IS the latched vector, not a pointer back into LVTT: a
    /// reprogrammed LVTT cannot move a pending fire
    /// (F-W13SIPI-REV-6).
    due_vec: u8,
    /// ICR-latched fixed-mode self-IPI vector — IF-gated delivery.
    /// W24 corr (F-W24CH-REV-1): this is the FRONT of an IRR-style
    /// pending set -- the highest-vector pending send; distinct
    /// lower vectors wait in `ipi_q` below.
    ipi: Option<u8>,
    /// W24 corr (F-W24CH-REV-1): the pending set behind the `ipi`
    /// front. On silicon every pending fixed/LowestPriority
    /// interrupt holds its own IRR bit and the highest vector
    /// delivers first; a send arriving while `ipi` is occupied
    /// queues here (distinct vectors only -- a repeat of a pending
    /// vector coalesces on the already-set bit). Bounded at
    /// `IPI_Q_CAP`; a push past the bound counts `ipi_drop`.
    ipi_q: [(u8, IpiSrc); IPI_Q_CAP],
    ipi_q_len: usize,
    /// Counted losses on the pending set -- vectors pushed past
    /// the bound, a named drop, never a silent overwrite.
    ipi_drop: u32,
    /// ICR-latched DM=NMI delivery — unmaskable, lands at IF=0.
    nmi_pending: bool,
    /// Census: sends observed on ICR and the last raw value — the
    /// leg reads these to prove whether the guest issued the
    /// self-IPI at all (the local-IPI timeout's root question).
    icr_seen: u32,
    last_icr: u64,
    /// W13 ICR decode tallies — every send is accounted by
    /// disposition so a send the model does not deliver still
    /// shows in the census instead of vanishing.
    icr_fixed: u32,
    /// LowestPriority folds into the fixed latch on a single-vCPU
    /// model (degenerate arbitration); counted separately so the
    /// log shows which form the guest used.
    icr_lowest: u32,
    icr_nmi: u32,
    /// Named parks: SMI (no SMM model), INIT (a live BSP reset is
    /// out of scope), SIPI (no APs), ExtINT (needs the i8259 PIC
    /// vector path — the LINT wiring is read, delivery parked).
    icr_parked_smi: u32,
    icr_parked_init: u32,
    icr_parked_sipi: u32,
    icr_parked_extint: u32,
    /// Targeted sends resolved to a destination set not containing
    /// the BSP (all-excluding-self, remote APIC id, empty logical
    /// mask) — dropped by name.
    icr_remote: u32,
    /// Sends whose destination the model cannot resolve — the
    /// cluster-model logical form (DFR[31:28] != 0xF) is UNRESOLVED
    /// on this flat model and may well name the BSP: a named
    /// undecoded bucket, not `remote` (F-W13SIPI-REV-3).
    icr_undecoded: u32,
    /// Misprogrammed shapes — reserved DM, vector <16 on
    /// Fixed/Lowest, trigger-level on non-INIT. Each malformed send
    /// counts here exactly once, never in a second bucket: the
    /// census is a partition (F-W13SIPI-REV-2).
    icr_illegal: u32,
    /// ICR high half for MSR read-back — 0x830 is a 64-bit register
    /// on silicon; the u32 reg file keeps the low half, this field
    /// keeps the destination half (F-W13SIPI-REV-4).
    icr_hi: u32,
    /// The guest has programmed SVR at least once — an explicit
    /// `LAPIC_SVR` MSR write, or a nonzero page value the mmio
    /// poller can prove was written (an all-zero stub page is
    /// indistinguishable from never-programmed). Keys the ICR
    /// surface's software-enable gate (F-W13SIPI-REV-1).
    svr_programmed: bool,
    /// W14: which producer last latched `ipi` -- the leg reports
    /// MSI-X deliveries separately from ICR self-IPIs; the flag
    /// rides the front latch and clears with it, while entries
    /// in `ipi_q` carry their own producer (F-W24CH-REV-1).
    ipi_from_msi: bool,
    /// W14 corr: which producer last latched `nmi_pending` -- the
    /// same single-slot discipline as `ipi_from_msi` so the drain
    /// can attribute an MSI-sourced NMI delivery
    /// (F-W14MSIX-REV-4).
    nmi_from_msi: bool,
    /// W14 MSI/X message-write tallies -- every DMA-write the sink
    /// was offered lands in exactly one bucket (non-APIC-window,
    /// remote, undecoded, illegal, park, or latched).
    msi_seen: u32,
    msi_latched: u32,
    msi_nonapic: u32,
    msi_remote: u32,
    msi_undec: u32,
    msi_illegal: u32,
    msi_parked: u32,
    /// W24 (cpuhp-online): a send that resolved `Remote` latches
    /// here for the leg to forward onto the destination vCPU's
    /// lapic -- real silicon posts the IPI over the APIC bus; this
    /// model has no bus, so the sender's lapic keeps one outbound
    /// slot and the drain lands it as the sibling's `ipi`/`nmi`
    /// latch. `(dm, vector)`: dm 4 rides the receiver's NMI leg,
    /// Fixed/Lowest the IF-gated `ipi` latch; INIT/SIPI-level
    /// remote sends stay census-only (parked).
    remote_ipi: Option<(u8, u8)>,
    /// W24 corr (F-W24CH-REV-1): the FIFO behind `remote_ipi` --
    /// the APIC bus serializes each send, so a Remote-resolved
    /// ICR write arriving while the head slot is undrained queues
    /// here in arrival order instead of overwriting. Bounded at
    /// `REMOTE_IPI_Q_CAP`; a push past the bound counts
    /// `remote_ipi_drop`.
    remote_ipi_q: [(u8, u8); REMOTE_IPI_Q_CAP],
    remote_ipi_q_len: usize,
    /// Counted losses on the outbound mailbox -- sends pushed
    /// past the FIFO's bound, named not silent.
    remote_ipi_drop: u32,
}

/// W13 ICR census snapshot — send count, the last raw ICR value,
/// and per-disposition tallies. The leg prints the deltas beside
/// the `w10 icr v=` line so the serial log shows *where* each send
/// went, not just that one arrived.
pub struct IcrTally {
    pub seen: u32,
    pub fixed: u32,
    pub lowest: u32,
    pub nmi: u32,
    pub smi: u32,
    pub init: u32,
    pub sipi: u32,
    pub extint: u32,
    pub remote: u32,
    /// Sends whose destination stayed unresolved (cluster-model
    /// logical) — named, not folded into `remote`.
    pub undecoded: u32,
    pub illegal: u32,
    pub last: u64,
}

/// W14 MSI/X message-write disposition -- every offered message
/// lands in exactly one bucket, the same partition discipline the
/// ICR surface uses (F-W13SIPI-REV-2).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MsiOutcome {
    /// Fixed/LowestPriority latched the IF-gated `ipi` vector, or
    /// NMI latched the unmaskable leg -- delivery drains through the
    /// same door as every other latch.
    Latched,
    /// `addr[31:20] != 0xFEE` -- outside the local-APIC window the
    /// write is an ordinary DMA store in guest RAM; interrupt-wise
    /// it is dropped by name.
    NonApic,
    /// Destination set resolved away from the BSP.
    Remote,
    /// Destination unresolved on this model (cluster-model logical,
    /// or a logical write under x2APIC whose 8-bit MDA field cannot
    /// carry the 32-bit cluster|mask dest).
    Undecoded,
    /// Malformed message -- reserved DM, vector <16 on
    /// Fixed/Lowest, level-trigger on a non-INIT mode.
    Illegal,
    /// SMI/INIT/ExtINT -- named parks (no SMM, no live reset, no
    /// PIC vector path), same bound as the ICR surface.
    Parked,
}

/// W14 MSI/X census snapshot -- mirror of the [`IcrTally`] surface
/// for the message-write door.
pub struct MsiTally {
    pub seen: u32,
    pub latched: u32,
    pub nonapic: u32,
    pub remote: u32,
    pub undecoded: u32,
    pub illegal: u32,
    pub parked: u32,
}

/// W14: which producer latched the consumed `ipi` vector -- the leg
/// counts MSI-X deliveries separately from ICR self-IPIs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IpiSrc {
    Icr,
    Msi,
}

/// Destination resolution for a shorthand-0 targeted send — the
/// model distinguishes a send resolved away from the BSP (`Remote`)
/// from one it cannot resolve at all (`Undecoded`, the cluster-model
/// logical form): the two are different dispositions
/// (F-W13SIPI-REV-3).
enum IcrDest {
    Bsp,
    Remote,
    Undecoded,
}

/// W24 corr (F-W24CH-REV-1): bound on the IRR-style pending set
/// behind the `ipi` front -- eight distinct waiting vectors beyond
/// the front is deep enough that a push past it is a real loss
/// worth counting (silicon's IRR is 256 bits; this model's doors
/// drain a vector per committed inject).
const IPI_Q_CAP: usize = 8;

/// W24 corr (F-W24CH-REV-1): bound on the outbound remote-IPI
/// FIFO behind `remote_ipi` -- the lane's carrier drives three
/// sends on the mailbox; four queued sends beyond the head slot
/// covers the burst with slack, and past that a send is a
/// counted drop.
const REMOTE_IPI_Q_CAP: usize = 4;

impl Lapic {
    pub fn new() -> Self {
        // BSP (bit 8) + APIC global enable (bit 11) + the pinned
        // 0xFEE0_0000 base — x2APIC-enable (bit 10) is the guest's
        // own write.
        let apic_base = 0xFEE0_0000u64 | (1 << 11) | (1 << 8);
        let mut regs = [0u32; 0x100];
        // LVER: version 0x14, MaxLVT = 5 (entries 0..=5 present).
        regs[(0x803 - 0x800) as usize] = 0x0005_0014;
        // DFR: reset-flat (0xFFFF_FFFF) so an unprogrammed DFR
        // decodes flat — the cluster-model park only triggers on an
        // active cluster write (w13 logical decode).
        regs[(0x80e - 0x800) as usize] = 0xffff_ffff;
        // Masked LVT entries read back masked — LINT0/LINT1 start
        // masked as on reset.
        regs[(0x835 - 0x800) as usize] = 1 << 16;
        regs[(0x836 - 0x800) as usize] = 1 << 16;
        Self {
            apic_base,
            regs,
            tmict: 0,
            tmcct: 0,
            tsc_deadline: 0,
            tsc_fires: 0,
            mmio_tmict_last: 0,
            mmio_icrl_last: 0,
            pending: false,
            due_vec: 0,
            ipi: None,
            ipi_q: [(0, IpiSrc::Icr); IPI_Q_CAP],
            ipi_q_len: 0,
            ipi_drop: 0,
            nmi_pending: false,
            icr_seen: 0,
            last_icr: 0,
            icr_fixed: 0,
            icr_lowest: 0,
            icr_nmi: 0,
            icr_parked_smi: 0,
            icr_parked_init: 0,
            icr_parked_sipi: 0,
            icr_parked_extint: 0,
            icr_remote: 0,
            icr_undecoded: 0,
            icr_illegal: 0,
            icr_hi: 0,
            svr_programmed: false,
            ipi_from_msi: false,
            nmi_from_msi: false,
            msi_seen: 0,
            msi_latched: 0,
            msi_nonapic: 0,
            msi_remote: 0,
            msi_undec: 0,
            msi_illegal: 0,
            msi_parked: 0,
            remote_ipi: None,
            remote_ipi_q: [(0, 0); REMOTE_IPI_Q_CAP],
            remote_ipi_q_len: 0,
            remote_ipi_drop: 0,
        }
    }

    /// xAPIC MMIO register offsets (relative to `LAPIC_STUB_GPA`).
    pub const MMIO_ID: usize = 0x020;
    /// EOI register -- write-only on silicon (reads return 0), so
    /// the leg counts a nonzero dword here as the guest's
    /// acknowledgment and clears it, like the write-back TMCCT.
    pub const MMIO_EOI: usize = 0x0b0;
    /// Logical + destination-format registers — the shorthand-0
    /// logical decode is only honest if the guest's own mask
    /// programming is read (w13).
    pub const MMIO_LDR: usize = 0x0d0;
    pub const MMIO_DFR: usize = 0x0e0;
    pub const MMIO_SVR: usize = 0x0f0;
    /// Interrupt Command Register low — a write here is a send.
    pub const MMIO_ICRL: usize = 0x300;
    /// LVT LINT pins — an ExtINT ICR send routes here if wired
    /// (ExtINT delivery itself stays a named park; no PIC).
    pub const MMIO_LINT0: usize = 0x350;
    pub const MMIO_LINT1: usize = 0x360;
    /// Interrupt Command Register high — physical destination field.
    pub const MMIO_ICRH: usize = 0x310;
    pub const MMIO_LVTT: usize = 0x320;
    pub const MMIO_TMICT: usize = 0x380;
    pub const MMIO_TMCCT: usize = 0x390;
    pub const MMIO_DCR: usize = 0x3e0;

    /// Poll the guest's LAPIC MMIO window — the `0xFEE0_0000` stub
    /// page is ordinary guest RAM, so the guest's xAPIC register
    /// stores land in it verbatim. xAPIC and x2APIC share the LVT /
    /// SVR / DCR / TMICT bit layouts, so the observed program feeds
    /// the same register file (`regs` offsets are the x2APIC MSR
    /// indices; `mmio_reg` maps the xAPIC page offset).
    ///
    /// Arm semantics: hw reloads TMCCT from TMICT on every TMICT
    /// write — a write to the same value in one-shot mode is still a
    /// re-arm, which polling cannot distinguish; the `tmcct == 0`
    /// arm-after-drain leg covers it.
    pub fn mmio_sync(&mut self, page: &[u8; 4096]) {
        let rd = |o: usize| {
            u32::from_le_bytes([page[o], page[o + 1], page[o + 2], page[o + 3]])
        };
        *self.reg(Self::mmio_to_msr(Self::MMIO_ID)) = rd(Self::MMIO_ID);
        *self.reg(Self::mmio_to_msr(Self::MMIO_LDR)) = rd(Self::MMIO_LDR);
        *self.reg(Self::mmio_to_msr(Self::MMIO_DFR)) = rd(Self::MMIO_DFR);
        *self.reg(Self::mmio_to_msr(Self::MMIO_SVR)) = rd(Self::MMIO_SVR);
        *self.reg(Self::mmio_to_msr(Self::MMIO_LVTT)) = rd(Self::MMIO_LVTT);
        *self.reg(Self::mmio_to_msr(Self::MMIO_DCR)) = rd(Self::MMIO_DCR);
        // A nonzero SVR in the page is a proven guest program —
        // mark it so the ICR surface's software-enable gate reads
        // the guest's own bit 8. An all-zero page is ambiguous
        // (never-programmed vs programmed-0) and does not mark
        // (F-W13SIPI-REV-1).
        if rd(Self::MMIO_SVR) != 0 {
            self.svr_programmed = true;
        }
        *self.reg(Self::mmio_to_msr(Self::MMIO_LINT0)) = rd(Self::MMIO_LINT0);
        *self.reg(Self::mmio_to_msr(Self::MMIO_LINT1)) = rd(Self::MMIO_LINT1);
        let icrl = rd(Self::MMIO_ICRL);
        if icrl != 0 && icrl != self.mmio_icrl_last {
            self.mmio_icrl_last = icrl;
            // Same store as the MSR door: the hi half the send
            // pairs with is kept for ICR read-back
            // (F-W13SIPI-REV-4).
            self.icr_hi = rd(Self::MMIO_ICRH);
            self.note_icr(icrl as u64 | (u64::from(self.icr_hi) << 32));
        }
        let t = rd(Self::MMIO_TMICT);
        if !self.deadline_mode() && (t != self.mmio_tmict_last || (t != 0 && self.tmcct == 0)) {
            self.mmio_tmict_last = t;
            self.tmict = t as u64;
            self.tmcct = t as u64;
        }
    }

    /// xAPIC page offset → x2APIC MSR index (registers the model
    /// shares between the two interfaces).
    fn mmio_to_msr(off: usize) -> u32 {
        // xAPIC reg N lives at page offset N*16 (0x320 → 0x832,
        // 0x0F0 → 0x80F, 0x3E0 → 0x83E).
        LAPIC_MSR_FIRST + (off / 0x10) as u32
    }

    /// The live TMCCT value — the leg writes it back at
    /// `MMIO_TMCCT` so `calibrate_APIC_clock` sees a countdown that
    /// actually moves.
    pub fn tmcct_value(&self) -> u32 {
        if self.deadline_mode() {
            0
        } else {
            self.tmcct as u32
        }
    }

    fn deadline_mode(&self) -> bool {
        (self.regs[(LAPIC_LVTT - LAPIC_MSR_FIRST) as usize] >> 17) & 3 == 2
    }

    #[cfg(feature = "ext-smp-ipi")]
    pub fn ap() -> Self {
        let mut lapic = Self::new();
        lapic.apic_base &= !(1 << 8);
        lapic.regs[(0x802 - LAPIC_MSR_FIRST) as usize] = 1 << 24;
        lapic
    }

    #[cfg(feature = "ext-smp-ipi")]
    pub fn icr_x2apic_enabled(&self) -> bool {
        self.x2apic_enabled()
    }

    #[cfg(feature = "ext-smp-ipi")]
    pub fn xapic_read(&self, off: u64) -> u64 {
        match off {
            0x20 => u64::from(self.local_apic_id()) << 24,
            0x390 => u64::from(self.tmcct_value()),
            0x300 => self.last_icr & 0xffff_efff,
            0x310 => u64::from(self.icr_hi),
            0x0..=0x3f0 if off & 15 == 0 => u64::from(self.regs[(off >> 4) as usize]),
            _ => 0,
        }
    }

    #[cfg(feature = "ext-smp-ipi")]
    pub fn xapic_write(&mut self, off: u64, value: u64) {
        match off {
            0x20 | 0x30 | 0x390 => {}
            0x310 => self.icr_hi = value as u32,
            0x300 => self.write(
                LAPIC_ICR,
                value as u32 as u64 | (u64::from(self.icr_hi) << 32),
            ),
            0x0..=0x3f0 if off & 15 == 0 => self.write(0x800 + (off >> 4) as u32, value),
            _ => {}
        }
    }

    /// Debug census tuple: (lvtt, svr, tmict, tmcct, pending).
    pub fn state(&self) -> (u32, u32, u64, u64, bool) {
        (
            self.regs[(LAPIC_LVTT - LAPIC_MSR_FIRST) as usize],
            self.regs[(LAPIC_SVR - LAPIC_MSR_FIRST) as usize],
            self.tmict,
            self.tmcct,
            self.pending,
        )
    }

    fn reg(&mut self, msr: u32) -> &mut u32 {
        &mut self.regs[(msr - LAPIC_MSR_FIRST) as usize]
    }

    pub fn write(&mut self, msr: u32, value: u64) {
        match msr {
            LAPIC_BASE_MSR => {
                #[cfg(feature = "ext-smp-ipi")]
                let id = self.local_apic_id();
                // Bits 10 (x2APIC en) + 11 (global en) guest-writable;
                // BSP role and MMIO base remain pinned.
                self.apic_base = (self.apic_base & !(0b11 << 10)) | (value & (0b11 << 10));
                #[cfg(feature = "ext-smp-ipi")]
                {
                    self.regs[(0x802 - LAPIC_MSR_FIRST) as usize] =
                        if self.x2apic_enabled() { id } else { id << 24 };
                }
            }
            LAPIC_TSCD_MSR => {
                // W24 (guest-tick): the value is an ABSOLUTE
                // deadline on the guest's own TSC (it read real
                // rdtsc); the comparator in `tick()` fires when
                // that clock reaches it. Zero disarms, same as hw.
                self.write_deadline_at(value, guest_tsc());
            }
            LAPIC_TMICT => {
                // Intel SDM: initial-count writes are ignored in deadline mode.
                if self.deadline_mode() { return; }
                // Arm: hw reloads TMCCT from TMICT on the write.
                self.tmict = value & 0xffff_ffff;
                self.tmcct = self.tmict;
            }
            LAPIC_ICR => {
                // The 64-bit store: the lo half lands in the reg
                // file, the destination half in `icr_hi`, so an
                // x2APIC read of 0x830 restores the pair
                // (F-W13SIPI-REV-4).
                *self.reg(msr) = value as u32;
                self.icr_hi = (value >> 32) as u32;
                self.note_icr(value);
            }
            LAPIC_EOI => {
                // F-IRQ-6 (corr-w25-irq-delivery-fixes): the EOI write
                // retires the highest in-service vector and broadcasts
                // its identity on the interrupt bus -- each IOAPIC
                // applies it as the remote-IRR clear plus the
                // still-asserted level retrigger.
                *self.reg(msr) = value as u32;
                if let Some(vector) = super::eoi_bus::retire() {
                    super::eoi_bus::issue(vector);
                }
            }
            LAPIC_SVR => {
                *self.reg(msr) = value as u32;
                self.svr_programmed = true;
            }
            // F-ENUM-6 (w25-enum6-fixes): VERSION is read-only on
            // both windows -- the store is dropped, the policy the
            // file already applies to a non-binding write (TMICT
            // under deadline mode; the `_` arm's swallow), so the
            // architected 0x0005_0014 always reads back.
            LAPIC_VER => {}
            LAPIC_MSR_FIRST..=LAPIC_MSR_LAST => {
                *self.reg(msr) = value as u32;
            }
            _ => {}
        }
    }

    pub fn read(&mut self, msr: u32) -> u64 {
        match msr {
            LAPIC_BASE_MSR => self.apic_base,
            LAPIC_TSCD_MSR => self.tsc_deadline,
            LAPIC_TMCCT => u64::from(self.tmcct_value()),
            // ICR reads restore both halves; delivery status (bit
            // 12) is RO-idle on this model — masked on read, never
            // echoed from the guest's write (F-W13SIPI-REV-4).
            LAPIC_ICR => {
                (u64::from(self.icr_hi) << 32)
                    | u64::from(self.regs[(LAPIC_ICR - LAPIC_MSR_FIRST) as usize] & !(1 << 12))
            }
            // x2APIC ID read: the numeric id, not the register-file's
            // interface format -- an xAPIC-shaped seed read through
            // the MSR window would hand the guest `1<<24`.
            LAPIC_ID => u64::from(self.local_apic_id()),
            LAPIC_MSR_FIRST..=LAPIC_MSR_LAST => *self.reg(msr) as u64,
            _ => 0,
        }
    }

    /// Arm on the sampled TSC. An already-past deadline is eligible at
    /// the write, including a write just before the TSC wraps to zero.
    pub fn write_deadline_at(&mut self, value: u64, now: u64) {
        self.tsc_deadline = value;
        if self.deadline_mode() {
            self.tick_at(now);
        }
    }

    /// xAPIC DCR divisor selected by architectural bits 3, 1, 0.
    fn divisor(&self) -> u64 {
        // Architectural selector bits are 3, 1, 0; bit 2 is reserved.
        let dcr = self.regs[(LAPIC_DCR - LAPIC_MSR_FIRST) as usize] & 0xb;
        match dcr {
            0 => 2,
            1 => 4,
            2 => 8,
            3 => 16,
            8 => 32,
            9 => 64,
            10 => 128,
            _ => 1,
        }
    }

    /// Per-serviced-exit debit — same cadence as `Pit2::tick`.
    pub fn tick(&mut self) {
        self.tick_at(guest_tsc());
    }

    /// One service quantum with an explicit comparator sample. Masking
    /// suppresses new requests, never the underlying counter or expiry.
    pub fn tick_at(&mut self, now: u64) {
        let lvtt = self.regs[(LAPIC_LVTT - LAPIC_MSR_FIRST) as usize];
        let masked = lvtt & (1 << 16) != 0;
        let vector = lvtt & 0xff;
        // A masked/vectorless LVT expires silently — the latch only
        // sets when the fire can actually assert.
        let can_fire = !masked && vector >= 16;
        match (lvtt >> 17) & 0b11 {
            0b10 => {
                // TSC-deadline -- one-shot comparator on the
                // guest's REAL TSC: the armed deadline fires when
                // host time reaches it, not on the next exit.
                if self.tsc_deadline != 0 && now >= self.tsc_deadline {
                    self.tsc_deadline = 0;
                    if can_fire && !self.pending {
                        self.pending = true;
                        self.due_vec = vector as u8;
                        self.tsc_fires += 1;
                    }
                }
            }
            0 | 1 => {
                // One-shot (00) / periodic (01) use the service clock.
                if self.tmict == 0 || self.tmcct == 0 {
                    return;
                }
                let elapse = LAPIC_TICKS_PER_EXIT / self.divisor();
                if self.tmcct <= elapse {
                    if can_fire && !self.pending {
                        self.pending = true;
                        self.due_vec = vector as u8;
                    }
                    if lvtt & (0b01 << 17) != 0 {
                        // Periodic: wrap MODULO the reload — a debit
                        // spanning several periods (divisor-1 or a
                        // small program, elapse > tmict) keeps the
                        // residue instead of underflowing u64.
                        let rem = (elapse - self.tmcct) % self.tmict;
                        self.tmcct = self.tmict - rem;
                    } else {
                        self.tmcct = 0;
                    }
                } else {
                    self.tmcct -= elapse;
                }
            }
            // Reserved timer mode has no modeled expiry.
            _ => {}
        }
    }

    /// Local APIC id as a NUMBER. The register file carries the
    /// interface's own encoding — xAPIC keeps the id in ID[31:24],
    /// x2APIC the full 32 bits — and the model's AP seeding writes
    /// the xAPIC form. Normalizing here is what lets the guest's
    /// `cpuid_to_apicid` search resolve a nonzero id for the second
    /// vCPU: a raw-read leak leaves the xAPIC MMIO read shifted
    /// twice (id reads 0, the AP adopts cpu0's slot).
    pub fn local_apic_id(&self) -> u32 {
        let raw = self.regs[(LAPIC_ID - LAPIC_MSR_FIRST) as usize];
        if self.x2apic_enabled() {
            raw
        } else {
            raw >> 24
        }
    }

    /// x2APIC mode — the guest's own `IA32_APIC_BASE` bit-10 write
    /// decides which destination encoding the ICR decode applies.
    fn x2apic_enabled(&self) -> bool {
        self.apic_base & (1 << 10) != 0
    }

    /// APIC software enable for the ICR surface — keyed on the
    /// guest's OWN program (F-W13SIPI-REV-1): an explicit SVR
    /// write (MSR door, or a nonzero page value the poller can
    /// prove) makes bit 8 the gate; the never-programmed fixture
    /// window reads live, the way every pinned `Lapic::new()`
    /// drive treats the unit. (`due()`'s own gate is stricter —
    /// it reads the raw SVR bit 8, unprogrammed = parked, the
    /// silicon reset shape.)
    fn svr_enabled(&self) -> bool {
        !self.svr_programmed || self.regs[(LAPIC_SVR - LAPIC_MSR_FIRST) as usize] & (1 << 8) != 0
    }

    /// Global-unit enable for the ICR latch surface:
    /// `IA32_APIC_BASE` bit 11 — or the x2APIC bit the guest paired
    /// it with. EN=0/EXTD=1 is a silicon-illegal combination (the
    /// MSR write #GPs) that the model stores verbatim; an
    /// x2APIC-mode unit is read as live. Global-disable with EXTD
    /// clear still disables outright.
    fn icr_enabled(&self) -> bool {
        (self.apic_base & (1 << 11) != 0 || self.x2apic_enabled()) && self.svr_enabled()
    }

    /// shorthand-0 destination decode over the single-BSP model --
    /// dispatches the shorthand forms (self / all-including-self /
    /// all-excluding-self), then shares the physical / logical arms
    /// with the W14 MSI sink via [`Self::dest_targeted`]. xAPIC
    /// callers pass the 8-bit field (`icrh[31:24]`); x2APIC callers
    /// pass the full 32-bit field.
    fn icr_self_targeted(&self, icrl: u32, icrh: u32) -> IcrDest {
        match (icrl >> 18) & 3 {
            1 | 2 => IcrDest::Bsp,
            3 => IcrDest::Remote,
            _ => {
                if self.x2apic_enabled() {
                    self.dest_targeted(icrl & (1 << 11) != 0, icrh)
                } else {
                    self.dest_targeted(icrl & (1 << 11) != 0, (icrh >> 24) & 0xff)
                }
            }
        }
    }

    /// Destination-set membership of a shorthand-0 send or an MSI
    /// message -- physical compares the local APIC id (the field is
    /// the sender's id form: 8-bit for xAPIC writes, 32-bit for
    /// x2APIC); logical splits flat vs cluster on DFR[31:28] (0xF
    /// flat -- `dest & ldr-mask != 0`; cluster is a named undecoded
    /// disposition, not remote -- F-W13SIPI-REV-3). The
    /// unprogrammed-LDR window (LDR=0, early boot) falls back to the
    /// flat bit-0 convention the w10 selftest relies on.
    fn dest_targeted(&self, logical: bool, dest: u32) -> IcrDest {
        if !logical {
            // Physical -- the id compare is exact; the w10
            // `dest8 & 1` that also accepted APIC1 is corrected
            // (there is no APIC1).
            let id = self.local_apic_id();
            let hit = if self.x2apic_enabled() {
                dest == id
            } else {
                dest == id & 0xff
            };
            return if hit { IcrDest::Bsp } else { IcrDest::Remote };
        }
        if self.x2apic_enabled() {
            // x2APIC logical: dest = cluster16|mask16, LDR carries
            // the same encoding on this model.
            let ldr = self.regs[(LAPIC_LDR - LAPIC_MSR_FIRST) as usize];
            if (dest >> 16) == (ldr >> 16) && (dest & 0xffff) & (ldr & 0xffff) != 0 {
                IcrDest::Bsp
            } else {
                IcrDest::Remote
            }
        } else {
            let dfr = self.regs[(LAPIC_DFR - LAPIC_MSR_FIRST) as usize];
            if dfr >> 28 != 0xf {
                // Cluster-model sends: the destination set is
                // UNRESOLVED on this model (the guest runs flat;
                // cluster decode is not modeled) -- `undecoded`,
                // never `remote` (F-W13SIPI-REV-3).
                return IcrDest::Undecoded;
            }
            if dest == 0 {
                return IcrDest::Remote;
            }
            let ldr8 = (self.regs[(LAPIC_LDR - LAPIC_MSR_FIRST) as usize] >> 24) & 0xff;
            // LDR=0 (unprogrammed) falls back to the flat bit-0
            // convention -- the w10-proven BSP bit.
            if dest & (if ldr8 == 0 { 1 } else { ldr8 }) != 0 {
                IcrDest::Bsp
            } else {
                IcrDest::Remote
            }
        }
    }

    /// A send arriving on ICR — the full write decode (w13).
    /// Defined disposition precedence (corr-w13-self-ipi,
    /// F-W13SIPI-REV-2): each send lands in exactly ONE census
    /// bucket — a malformed shape (trigger-level on a non-INIT
    /// send, reserved DM, vector<16 on Fixed/Lowest) counts
    /// `illegal` first; an unresolved destination (cluster-model
    /// logical) counts `undecoded`; a resolved set not containing
    /// the BSP counts `remote`; the rest dispatch by delivery mode
    /// (Fixed/LowestPriority latch the IF-gated self-IPI vector,
    /// NMI latches the unmaskable leg, SMI/INIT/SIPI/ExtINT are
    /// counted parks — no SMM, no APs, no PIC vector). The
    /// `illegal` count does not gate delivery: a trigger-level send
    /// still latches per spec-edge below (silicon ignores the bit
    /// for non-INIT modes); vector<16 and reserved DM are
    /// unlatchable shapes. INIT's assert/deassert split rides the
    /// level bit in the recorded value.
    fn note_icr(&mut self, value: u64) {
        self.icr_seen = self.icr_seen.saturating_add(1);
        self.last_icr = value;
        let icrl = value as u32;
        let vector = (icrl & 0xff) as u8;
        let dm = (icrl >> 8) & 7;
        // Level (14)/trigger (15): INIT-assert is the only level
        // send (level=1/trigger=1); INIT-deassert and every other
        // mode are spec-edge.
        let level_triggered = icrl & (1 << 15) != 0;
        let malformed =
            (level_triggered && dm != 5) || dm == 3 || ((dm == 0 || dm == 1) && vector < 16);
        let dest = self.icr_self_targeted(icrl, (value >> 32) as u32);
        if malformed {
            self.icr_illegal = self.icr_illegal.saturating_add(1);
        } else {
            match dest {
                IcrDest::Undecoded => self.icr_undecoded = self.icr_undecoded.saturating_add(1),
                IcrDest::Remote => self.icr_remote = self.icr_remote.saturating_add(1),
                IcrDest::Bsp => match dm {
                    // Fixed / LowestPriority — on a lone vCPU the
                    // arbitration is degenerate: self wins either
                    // way. (`lowest` counted separately so the
                    // census shows which form the guest used.)
                    0 => self.icr_fixed = self.icr_fixed.saturating_add(1),
                    1 => self.icr_lowest = self.icr_lowest.saturating_add(1),
                    2 => self.icr_parked_smi = self.icr_parked_smi.saturating_add(1),
                    4 => self.icr_nmi = self.icr_nmi.saturating_add(1),
                    5 => self.icr_parked_init = self.icr_parked_init.saturating_add(1),
                    6 => self.icr_parked_sipi = self.icr_parked_sipi.saturating_add(1),
                    7 => self.icr_parked_extint = self.icr_parked_extint.saturating_add(1),
                    // DM=3 is malformed — counted above.
                    _ => {}
                },
            }
        }
        // Delivery latch: a send resolved to the BSP latches if its
        // mode carries a vector — the malformed *count* does not
        // gate the latch (spec-edge for trigger-level), but
        // vector<16 and reserved DM are unlatchable shapes.
        if let IcrDest::Remote = dest {
            // W24 (cpuhp-online): the sibling-CPU send — the leg
            // drains `remote_ipi` onto the destination vCPU's lapic.
            // Without it an AP's `smp_call_function_single(cpu0)`
            // (the tsc-sync `start_sync` kick) dies on the floor and
            // `start_count` never reaches 2.
            // W24 corr (F-W24CH-REV-1): the head slot keeps the
            // lane's shape; a send arriving while it is undrained
            // queues FIFO into `remote_ipi_q` (the serialized
            // APIC-bus analogue), and a push past the bound counts
            // `remote_ipi_drop` -- no send silently overwrites
            // another.
            match dm {
                0 | 1 => {
                    if vector >= 16 {
                        if self.remote_ipi.is_none() {
                            self.remote_ipi = Some((dm as u8, vector));
                        } else {
                            self.remote_ipi_q_push(dm as u8, vector);
                        }
                    }
                }
                4 => {
                    if self.remote_ipi.is_none() {
                        self.remote_ipi = Some((dm as u8, vector));
                    } else {
                        self.remote_ipi_q_push(dm as u8, vector);
                    }
                }
                _ => {}
            }
        }
        if let IcrDest::Bsp = dest {
            match dm {
                0 | 1 => {
                    if vector >= 16 {
                        self.latch_ipi_vec(vector, IpiSrc::Icr);
                    }
                }
                4 => self.nmi_pending = true,
                _ => {}
            }
            // The ICR door produced this NMI latch -- the producer
            // flag clears (same last-writer discipline as
            // `ipi_from_msi`).
            if dm == 4 {
                self.nmi_from_msi = false;
            }
        }
    }

    /// W14: an MSI/MSI-X message-write arrives at the local APIC --
    /// on silicon the device posts a 32-bit DMA store into the
    /// `0xFEE0_0000..=0xFEEF_FFFF` window (`addr[31:20] == 0xFEE`)
    /// and the APIC consumes it as an interrupt request. The same
    /// partition discipline as `note_icr`: every offered message
    /// lands in exactly ONE bucket -- `nonapic` first (outside the
    /// window the store is guest RAM, not an interrupt), then
    /// `illegal` (reserved DM, vector<16 on Fixed/Lowest, level
    /// trigger on a non-INIT mode), `undecoded` (unresolvable
    /// destination), `remote` (resolved away from the BSP), `parked`
    /// (SMI/INIT/ExtINT -- no SMM, no live reset, no PIC vector), or
    /// `latched` (Fixed/Lowest -> the IF-gated `ipi` latch, NMI ->
    /// the unmaskable leg). The enable gate mirrors the ICR surface:
    /// a latch while the unit is disabled stays latent, never lost
    /// (F-W13SIPI-REV-1). Address layout: `[19:12]` carries the
    /// destination low byte, bit 3 the redirection hint, bit 2 the
    /// destination mode (physical/logical); under x2APIC the
    /// kernel-programmed layout widens the id -- DestID[31:8] at
    /// `addr_hi[31:8]` = `addr[63:40]`, `addr_hi[7:0]` reserved
    /// (F-W14MSIX-REV-2). The hint selects the lowest-priority
    /// agent WITHIN the decoded destination set -- it never bypasses
    /// membership: a set that excludes the BSP routes `Remote`
    /// either way, and on a lone-vCPU model the arbitration is
    /// degenerate (the BSP wins any set it belongs to)
    /// (F-W14MSIX-REV-1).
    pub fn msi_write(&mut self, addr: u64, data: u32) -> MsiOutcome {
        self.msi_seen = self.msi_seen.saturating_add(1);
        if (addr >> 20) & 0xFFF != 0xFEE {
            self.msi_nonapic = self.msi_nonapic.saturating_add(1);
            return MsiOutcome::NonApic;
        }
        let vector = (data & 0xFF) as u8;
        let dm = (data >> 8) & 7;
        let level_triggered = data & (1 << 15) != 0;
        let malformed = (level_triggered && dm != 5)
            || dm == 3
            || dm == 6
            || ((dm == 0 || dm == 1) && vector < 16);
        let dest8 = ((addr >> 12) & 0xFF) as u32;
        // The destination set decodes the same way with or without
        // the redirection hint (addr[3]): RH arbitrates
        // lowest-priority WITHIN the set -- on a lone-vCPU model the
        // BSP wins any set it belongs to, and a set that excludes
        // the BSP routes Remote (F-W14MSIX-REV-1).
        let dest = if addr & 0x4 == 0 {
            // Physical destination -- under x2APIC the widened id
            // takes DestID[31:8] from `addr_hi[31:8]` verbatim
            // (`addr_hi[7:0]` is reserved and ignored
            // (F-W14MSIX-REV-2)); xAPIC uses the plain 8-bit field.
            let d = if self.x2apic_enabled() {
                dest8 | ((addr >> 32) as u32 & 0xFFFF_FF00)
            } else {
                dest8
            };
            self.dest_targeted(false, d)
        } else if self.x2apic_enabled() {
            // A logical-mode message under x2APIC: the 8-bit MDA
            // field cannot carry the 32-bit cluster|mask dest -- the
            // destination is unresolvable on this model.
            IcrDest::Undecoded
        } else {
            self.dest_targeted(true, dest8)
        };
        let outcome = if malformed {
            self.msi_illegal = self.msi_illegal.saturating_add(1);
            MsiOutcome::Illegal
        } else {
            match dest {
                IcrDest::Undecoded => {
                    self.msi_undec = self.msi_undec.saturating_add(1);
                    MsiOutcome::Undecoded
                }
                IcrDest::Remote => {
                    self.msi_remote = self.msi_remote.saturating_add(1);
                    MsiOutcome::Remote
                }
                IcrDest::Bsp => match dm {
                    0 | 1 | 4 => {
                        self.msi_latched = self.msi_latched.saturating_add(1);
                        MsiOutcome::Latched
                    }
                    // 2 SMI, 5 INIT, 7 ExtINT -- named parks.
                    _ => {
                        self.msi_parked = self.msi_parked.saturating_add(1);
                        MsiOutcome::Parked
                    }
                },
            }
        };
        // Delivery latch -- same spec-edge shape as ICR: the malformed
        // count does not gate the latch (silicon ignores the trigger
        // bit for non-INIT modes); vector<16 and reserved DM are
        // unlatchable forms.
        if let IcrDest::Bsp = dest {
            match dm {
                0 | 1 => {
                    if vector >= 16 {
                        self.latch_ipi_vec(vector, IpiSrc::Msi);
                    }
                }
                4 => self.nmi_pending = true,
                _ => {}
            }
            // The message door produced this NMI latch -- the
            // producer flag records MSI (F-W14MSIX-REV-4).
            if dm == 4 {
                self.nmi_from_msi = true;
            }
        }
        outcome
    }

    /// W14 MSI/X census -- the message-write door's own ledger.
    pub fn msi_tally(&self) -> MsiTally {
        MsiTally {
            seen: self.msi_seen,
            latched: self.msi_latched,
            nonapic: self.msi_nonapic,
            remote: self.msi_remote,
            undecoded: self.msi_undec,
            illegal: self.msi_illegal,
            parked: self.msi_parked,
        }
    }

    /// W13 decode census — the leg diffs it against the `w10 icr
    /// v=` line to print the disposition of each send.
    pub fn icr_tally(&self) -> IcrTally {
        IcrTally {
            seen: self.icr_seen,
            fixed: self.icr_fixed,
            lowest: self.icr_lowest,
            nmi: self.icr_nmi,
            smi: self.icr_parked_smi,
            init: self.icr_parked_init,
            sipi: self.icr_parked_sipi,
            extint: self.icr_parked_extint,
            remote: self.icr_remote,
            undecoded: self.icr_undecoded,
            illegal: self.icr_illegal,
            last: self.last_icr,
        }
    }

    /// W13 peek — the leg decides the inject vector from these
    /// (paired with the `take_*` consume below, which runs only
    /// after `vm_inject_interrupt` commits). F-4 ordering: a latch
    /// never dies before the inject lands. The whole surface is
    /// gated on the same enables `due()` enforces
    /// (F-W13SIPI-REV-1): a disabled unit offers nothing — the
    /// latch itself stays latent, it is never cleared by the gate.
    pub fn pending_nmi(&self) -> bool {
        self.icr_enabled() && self.nmi_pending
    }

    /// Peek at the latched fixed/LowestPriority self-IPI vector.
    pub fn pending_ipi(&self) -> Option<u8> {
        if self.icr_enabled() {
            self.ipi
        } else {
            None
        }
    }

    /// Raw pending-set reads (w25-vcpu-inject): `pending_ipi`
    /// and `pending_nmi` answer the delivery question
    /// (`icr_enabled`-gated -- a guest that programmed SVR with
    /// bit 8 clear shows nothing). The w25 census asks the latch
    /// question instead: `ipi_latched` returns the front of the
    /// IRR-style pending set (highest vector) and `nmi_latched`
    /// the unmaskable arm's flag, regardless of SVR/TPR state --
    /// a unit the guest disabled mid-run still shows the
    /// demonstration. Neither clears anything -- peek form of
    /// `take_ipi`/`take_nmi` minus the enable gate.
    pub fn ipi_latched(&self) -> Option<u8> {
        self.ipi
    }

    /// Unmaskable arm's raw latch -- `nmi_latched` mirrors
    /// `ipi_latched` for the dm=4 leg (see `ipi_latched`).
    pub fn nmi_latched(&self) -> bool {
        self.nmi_pending
    }

    /// The vector a latched timer fire would inject — the
    /// FIRE-time latch, not a live LVTT re-read
    /// (F-W13SIPI-REV-6); peek form of `take_due`, no latch
    /// cleared.
    pub fn due_vector(&self) -> Option<u8> {
        if self.due() {
            Some(self.due_vec)
        } else {
            None
        }
    }

    /// An NMI send latched from ICR or the W14 message sink --
    /// delivered on the next entry regardless of guest IF (NMI is
    /// not maskable). Under a disabled unit the consume is refused
    /// without clearing the latch — the send is latent, not lost
    /// (F-W13SIPI-REV-1). The producer flag clears with the latch.
    pub fn take_nmi(&mut self) -> Option<u8> {
        if self.icr_enabled() && self.nmi_pending {
            self.nmi_pending = false;
            self.nmi_from_msi = false;
            Some(2)
        } else {
            None
        }
    }

    /// W14 corr: the producer flag riding the pending NMI latch --
    /// the leg reads it immediately before the `take_nmi` consume
    /// so an MSI-sourced NMI delivery counts into `msi_delivered`
    /// beside the `ipi` leg (F-W14MSIX-REV-4). The flag clears on
    /// consume and on an ICR-produced latch, so it always names
    /// the last latch's producer.
    pub fn nmi_from_msi(&self) -> bool {
        self.nmi_from_msi
    }

    /// A fixed-mode self-IPI — consumed IF-gated like the timer
    /// latch; gated on `icr_enabled` like the peeks.
    pub fn take_ipi(&mut self) -> Option<u8> {
        self.take_ipi_kind().map(|(v, _)| v)
    }

    /// W14: `take_ipi` carrying the latch's producer -- the leg
    /// counts MSI-X deliveries (`IpiSrc::Msi`) apart from ICR
    /// self-IPIs; the single-slot flag clears with the consume.
    /// W24 corr (F-W24CH-REV-1): on a consume the pending set's
    /// next-highest vector promotes to the front -- the IRR
    /// winner takes the delivery slot the consumed one held.
    pub fn take_ipi_kind(&mut self) -> Option<(u8, IpiSrc)> {
        if self.icr_enabled() {
            let out = self.ipi.take().map(|v| {
                let src = if self.ipi_from_msi {
                    IpiSrc::Msi
                } else {
                    IpiSrc::Icr
                };
                self.ipi_from_msi = false;
                (v, src)
            });
            if let Some((v, _)) = out {
                // F-IRQ-6: a delivered fixed vector entered service --
                // the ISR record the EOI write retires.
                super::eoi_bus::enter_service(v);
                if let Some((v, src)) = self.ipi_q_pop_max() {
                    self.ipi = Some(v);
                    self.ipi_from_msi = src == IpiSrc::Msi;
                }
            }
            out
        } else {
            None
        }
    }

    /// ICR census: (sends observed, last raw ICR value).
    pub fn icr_state(&self) -> (u32, u64) {
        (self.icr_seen, self.last_icr)
    }

    /// W24: drain the sender's outbound remote-IPI slot -- the
    /// leg forwards each `(dm, vector)` to the destination vCPU's
    /// lapic via `latch_remote_ipi`. Same consume discipline as
    /// the other latches: gated on the unit's enable so a send
    /// observed while disabled stays latent, never lost.
    /// W24 corr (F-W24CH-REV-1): drains FIFO -- the head slot
    /// first, then the queued sends in arrival order; every send
    /// a distinct read, none overwritten.
    pub fn take_remote_ipi(&mut self) -> Option<(u8, u8)> {
        if self.icr_enabled() {
            let head = self.remote_ipi.take();
            if head.is_some() && self.remote_ipi_q_len > 0 {
                self.remote_ipi = Some(self.remote_ipi_q[0]);
                self.remote_ipi_q.copy_within(1..self.remote_ipi_q_len, 0);
                self.remote_ipi_q_len -= 1;
            }
            head
        } else {
            None
        }
    }

    /// W24 corr (F-W24CH-REV-1): push a Remote-resolved send into
    /// the outbound FIFO behind the head slot; a push past the
    /// bound counts `remote_ipi_drop` -- a named loss, never a
    /// silent overwrite.
    fn remote_ipi_q_push(&mut self, dm: u8, vector: u8) {
        if self.remote_ipi_q_len < REMOTE_IPI_Q_CAP {
            self.remote_ipi_q[self.remote_ipi_q_len] = (dm, vector);
            self.remote_ipi_q_len += 1;
        } else {
            self.remote_ipi_drop = self.remote_ipi_drop.saturating_add(1);
        }
    }

    /// W24 corr: sends lost to a full outbound FIFO -- the leg's
    /// census prints them, never silently.
    pub fn remote_ipi_dropped(&self) -> u32 {
        self.remote_ipi_drop
    }

    /// W24: the receiving side of the remote-IPI mailbox -- a
    /// cross-CPU send lands on this lapic exactly like a
    /// self-targeted send of the same mode: Fixed/LowestPriority
    /// (dm 0|1) rides the IF-gated `ipi` latch, NMI (dm 4) the
    /// unmaskable leg, both flagged non-MSI producers.
    /// W24 corr (F-W24CH-REV-1): the fixed/Lowest arm no longer
    /// overwrites -- the IRR-style pending set keeps distinct
    /// vectors and a push past the bound counts `ipi_drop`.
    pub fn latch_remote_ipi(&mut self, dm: u8, vector: u8) {
        match dm {
            4 => {
                self.nmi_pending = true;
                self.nmi_from_msi = false;
            }
            _ => self.latch_ipi_vec(vector, IpiSrc::Icr),
        }
    }

    /// W24 corr (F-W24CH-REV-1): latch a fixed/LowestPriority
    /// vector with its producer under IRR semantics -- a repeat of
    /// a vector already pending coalesces on the set bit (IRR),
    /// a higher vector takes the `ipi` front (the pending set's
    /// delivery order), and a distinct lower vector waits in
    /// `ipi_q`. A push past the bound counts `ipi_drop`.
    fn latch_ipi_vec(&mut self, vector: u8, src: IpiSrc) {
        if self.ipi == Some(vector) || self.ipi_q_contains(vector) {
            return;
        }
        match self.ipi {
            None => {
                self.ipi = Some(vector);
                self.ipi_from_msi = src == IpiSrc::Msi;
            }
            Some(front) if vector > front => {
                let front_src = if self.ipi_from_msi {
                    IpiSrc::Msi
                } else {
                    IpiSrc::Icr
                };
                self.ipi_q_push((front, front_src));
                self.ipi = Some(vector);
                self.ipi_from_msi = src == IpiSrc::Msi;
            }
            Some(_) => self.ipi_q_push((vector, src)),
        }
    }

    /// W24 corr: vectors lost to a full pending set -- the leg's
    /// census prints them, never silently.
    pub fn ipi_dropped(&self) -> u32 {
        self.ipi_drop
    }

    /// True when `vector` already pends anywhere in the set --
    /// the IRR coalescing check (a repeated send sets no new bit).
    fn ipi_q_contains(&self, vector: u8) -> bool {
        self.ipi_q[..self.ipi_q_len]
            .iter()
            .any(|(v, _)| *v == vector)
    }

    /// Push a distinct pending vector into the set; a push past
    /// the bound counts `ipi_drop`.
    fn ipi_q_push(&mut self, entry: (u8, IpiSrc)) {
        if self.ipi_q_len < IPI_Q_CAP {
            self.ipi_q[self.ipi_q_len] = entry;
            self.ipi_q_len += 1;
        } else {
            self.ipi_drop = self.ipi_drop.saturating_add(1);
        }
    }

    /// Remove and return the highest-vector pending entry -- the
    /// IRR winner that promotes into a consumed front's slot.
    fn ipi_q_pop_max(&mut self) -> Option<(u8, IpiSrc)> {
        if self.ipi_q_len == 0 {
            return None;
        }
        let mut hi = 0usize;
        for i in 1..self.ipi_q_len {
            if self.ipi_q[i].0 > self.ipi_q[hi].0 {
                hi = i;
            }
        }
        let out = self.ipi_q[hi];
        self.ipi_q.copy_within(hi + 1..self.ipi_q_len, hi);
        self.ipi_q_len -= 1;
        Some(out)
    }

    /// W24: a TSC deadline is armed -- the park loop reads this
    /// to bound an armed wait by the deadline's real expiry.
    pub fn deadline_armed(&self) -> bool {
        self.tsc_deadline != 0
    }

    /// W24: the armed absolute deadline (0 = disarmed).
    pub fn tsc_deadline(&self) -> u64 {
        self.tsc_deadline
    }

    /// W24: real TSC-deadline fires latched this run -- the
    /// lane's own census beside `due`/`take_due` deliveries.
    pub fn tsc_fires(&self) -> u64 {
        self.tsc_fires
    }

    /// IRR-style pending check — IA32_APIC_BASE bit 11 (APIC global
    /// enable) gates the unit outright, then SVR bit 8 (APIC
    /// software-enable) gates delivery; vector + mask re-checked at
    /// consume time.
    pub fn due(&self) -> bool {
        if !self.pending {
            return false;
        }
        if self.apic_base & (1 << 11) == 0 {
            return false;
        }
        let svr = self.regs[(LAPIC_SVR - LAPIC_MSR_FIRST) as usize];
        if svr & (1 << 8) == 0 {
            return false;
        }
        let lvtt = self.regs[(LAPIC_LVTT - LAPIC_MSR_FIRST) as usize];
        lvtt & 0xff != 0 && lvtt & (1 << 16) == 0
    }

    /// The vector the leg should inject — clears the latch,
    /// returns the FIRE-time vector (F-W13SIPI-REV-6).
    pub fn take_due(&mut self) -> Option<u8> {
        if self.due() {
            self.pending = false;
            super::eoi_bus::enter_service(self.due_vec);
            Some(self.due_vec)
        } else {
            None
        }
    }

    /// Non-consuming view of the latched NMI — the leg peeks to pick
    /// the vector and `take_nmi`s only behind a committed inject
    /// (F-W10GT-REV-4). Gated like the rest of the ICR surface
    /// (F-W13SIPI-REV-1).
    pub fn peek_nmi(&self) -> Option<u8> {
        if self.icr_enabled() && self.nmi_pending {
            Some(2)
        } else {
            None
        }
    }

    /// Non-consuming view of the latched self-IPI vector.
    pub fn peek_ipi(&self) -> Option<u8> {
        if self.icr_enabled() {
            self.ipi
        } else {
            None
        }
    }

    /// Non-consuming view of the due vector — the FIRE-time latch.
    pub fn peek_due(&self) -> Option<u8> {
        if self.due() {
            Some(self.due_vec)
        } else {
            None
        }
    }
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
/// Consumer-owned root slots (window cnode is 200, the grant band is
/// 512..584 — these stay below/above per ADR-0005).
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

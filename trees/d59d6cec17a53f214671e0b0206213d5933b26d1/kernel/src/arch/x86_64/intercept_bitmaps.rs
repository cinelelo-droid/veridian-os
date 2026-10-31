//! Intercept-bitmap indexing for the VMX and SVM hypervisor backends —
//! the R0.5 §2.1 `Vm::set_msr_intercept` / `Vm::set_io_intercept`
//! programming layer (lane04 round-2: closes the A2
//! `UnsupportedBackendFeature` gap).
//!
//! One source of truth for the port/MSR → (byte, bit) translation both
//! backends share. Pure and dependency-free so host tests mount it by
//! path (same contract as `uart16550`/`uart16550_com2`/`pit_accum`);
//! the module compiles unconditionally — `pub` pure functions are never
//! dead code.
//!
//! ## Hardware layouts (pinned by host tests)
//!
//! **VMX MSR bitmap** (SDM Vol. 3 §24.6.9): one 4 KiB page, four 1 KiB
//! sub-maps in natural-width order — bit `n` of a sub-map names MSR
//! index `n` (low window `0x0000_0000..=0x0000_1FFF`) or
//! `0xC000_0000 + n` (high window `0xC000_0000..=0xC000_1FFF`):
//!
//! | byte range      | access | MSR window        |
//! |-----------------|--------|-------------------|
//! | `0x000..=0x3FF` | read   | `0x0000..=0x1FFF` |
//! | `0x400..=0x7FF` | read   | `0xC000_0000..=`  |
//! | `0x800..=0xBFF` | write  | `0x0000..=0x1FFF` |
//! | `0xC00..=0xFFF` | write  | `0xC000_0000..=`  |
//!
//! MSRs outside both windows are not bitmap-addressable: hardware
//! VM-exits on them unconditionally whether or not `use MSR bitmaps`
//! stands (SDM Vol. 3 §25.1.3 — out-of-range ECX is its own exit
//! condition), so a selective record for one is unrepresentable and is
//! refused with [`InterceptBitmapError::MsrOutOfCoverage`].
//!
//! **VMX I/O bitmaps** (SDM Vol. 3 §24.6.4): two 4 KiB pages.
//! Bitmap A covers ports `0x0000..=0x7FFF`, bitmap B covers
//! `0x8000..=0xFFFF`; a set bit VM-exits on accesses covering that port.
//! Neither map distinguishes IN from OUT — direction narrowing is a
//! post-exit decision the exit qualification carries; the bitmap can
//! only express per-port granularity.
//!
//! **SVM IOPM** (AMD APM Vol. 2 / Pacifica spec §2.6): a 12 KiB table
//! holding `64K + 3` linear port bits — bit `p` intercepts port `p`.
//! The `+3` tail covers bytes a wide access past `0xFFFF` would touch;
//! every access's *first* bit is a real port bit, so the tail is kept
//! zeroed (the ring-3 port operand can never start there).
//!
//! **SVM MSRPM** (APM Vol. 2): 8 KiB, three live 2 KiB sub-maps of
//! 2 bits per MSR (bit 0 = read intercept, bit 1 = write):
//!
//! | byte range       | MSR window                  |
//! |------------------|-----------------------------|
//! | `0x0000..=0x07FF`| `0x0000_0000..=0x0000_1FFF` |
//! | `0x0800..=0x0FFF`| `0xC000_0000..=0xC000_1FFF` |
//! | `0x1000..=0x17FF`| `0xC001_0000..=0xC001_1FFF` |
//! | `0x1800..=0x1FFF`| reserved                    |
//!
//! SVM covers the AMD-specific `0xC001_xxxx` window VMX lacks —
//! coverage is genuinely backend-dependent, which is why the
//! [`VmObject`]-level validation stays backend-agnostic and coverage
//! refusal happens here.
//!
//! [`VmObject`]: crate::vm::VmObject

/// VMX MSR bitmap page size (SDM §24.6.9 — exactly one 4 KiB page).
pub const VMX_MSR_BITMAP_LEN: usize = 4096;
/// VMX I/O bitmap page size — each of A and B is exactly one 4 KiB page
/// covering 32 Ki ports at 1 bit per port.
pub const VMX_IO_BITMAP_LEN: usize = 4096;
/// First port indexed by VMX I/O bitmap B.
pub const VMX_IO_BITMAP_B_BASE_PORT: u16 = 0x8000;

/// SVM IOPM consulted window: `0x10000` ports / 8 = 8 KiB of live bits.
/// The table allocation is 12 KiB (three pages, `IOPM_ORDER`-rounded
/// order-2 upstream); bytes past this window hold only the never-hit
/// wide-access tail bits and stay zeroed.
pub const SVM_IOPM_LEN: usize = 8192;
/// SVM IOPM minimum table extent (APM Vol. 2 — 12 KiB, mirrors the
/// `guest.iopm.bytes < 3 * PAGE_SIZE` precondition in `svm.rs`).
pub const SVM_IOPM_MIN_ALLOC: usize = 12 * 1024;
/// SVM MSRPM extent (APM Vol. 2 — 8 KiB = `MSRPM_ORDER` order-1 page pair).
pub const SVM_MSRPM_LEN: usize = 8192;

/// The largest MSR index covered by a low-half window (`0x1FFF`).
const MSR_WINDOW_LOW_BITS: u32 = 0x1fff;
/// Base of the VMX/SVM "high" MSR window both bitmaps index.
const MSR_WINDOW_HIGH_BASE: u32 = 0xC000_0000;
/// SVM-only MSR window base (`0xC001_xxxx` — VMX has no map for it).
const MSR_WINDOW_SVM_EXT_BASE: u32 = 0xC001_0000;

/// Errors of the bitmap-indexing layer. The `vm.rs` surface maps them
/// onto typed `VmmError`s (`InvalidMsr`/`InvalidPort` for caller-visible
/// coverage faults; `ProbeFailed` for the impossible short-window
/// invariant breach).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterceptBitmapError {
    /// The caller-provided window is smaller than the bitmap's hardware
    /// extent — an allocation-invariant breach, never a caller fault.
    BitmapTooShort,
    /// The MSR index has no bitmap representation in this backend's
    /// map (VMX covers `0x0000..=0x1FFF` + `0xC000_0000..=0xC000_1FFF`;
    /// SVM adds `0xC001_0000..=0xC001_1FFF`).
    MsrOutOfCoverage,
    /// `port + size` overflows the 16-bit I/O space (a 4-byte record at
    /// port `0xFFFE` names no real span).
    PortSpanOverflow,
    /// A decoded record carried a port width outside `{1, 2, 4}` — the
    /// tracker only ever stores validated flags, so this is a
    /// corruption telltale, not user input.
    BadRecordSpan,
}

// ─── Pure index math ────────────────────────────────────────────────────

/// Locate `msr`'s bit in the 4 KiB VMX MSR bitmap. `write` selects the
/// write half (`0x800..`/`0xC00..`); `false` names the read half.
/// Returns `(byte_offset, bit_mask)` or `None` when the MSR is outside
/// bitmap coverage.
pub const fn vmx_msr_bit(msr: u32, write: bool) -> Option<(usize, u8)> {
    // Sub-map base within the 4 KiB page: read-low 0x000, read-high
    // 0x400, write-low 0x800, write-high 0xC00.
    let half_base = if write { 0x800usize } else { 0x000usize };
    let window_base = if msr <= MSR_WINDOW_LOW_BITS {
        half_base
    } else if msr >= MSR_WINDOW_HIGH_BASE
        && msr <= MSR_WINDOW_HIGH_BASE + MSR_WINDOW_LOW_BITS
    {
        half_base + 0x400
    } else {
        return None;
    };
    let idx = msr & MSR_WINDOW_LOW_BITS;
    let byte = window_base + (idx as usize >> 3);
    Some((byte, 1u8 << (idx & 7)))
}

/// Locate `msr`'s bit pair in the 8 KiB SVM MSRPM. `write` selects the
/// second bit of the pair (read = bit 0, write = bit 1). Returns
/// `(byte_offset, bit_mask)` or `None` outside the three live windows.
pub const fn svm_msrpm_bit(msr: u32, write: bool) -> Option<(usize, u8)> {
    let window_base = if msr <= MSR_WINDOW_LOW_BITS {
        0x0000usize
    } else if msr >= MSR_WINDOW_HIGH_BASE && msr <= MSR_WINDOW_HIGH_BASE + MSR_WINDOW_LOW_BITS {
        0x0800
    } else if msr >= MSR_WINDOW_SVM_EXT_BASE
        && msr <= MSR_WINDOW_SVM_EXT_BASE + MSR_WINDOW_LOW_BITS
    {
        0x1000
    } else {
        return None;
    };
    // Two bits per MSR: bit index = idx * 2 (+1 for write).
    let idx = msr & MSR_WINDOW_LOW_BITS;
    let pair_bit = (idx & 3) * 2;
    let byte = window_base + (idx as usize >> 2);
    let mask = 1u8 << (pair_bit + write as u32);
    Some((byte, mask))
}

/// Locate `port`'s bit across the two 4 KiB VMX I/O bitmaps.
/// Returns `(is_bitmap_b, byte_offset, bit_mask)` — the byte is relative
/// to the selected page's base.
pub const fn vmx_io_bit(port: u16) -> (bool, usize, u8) {
    let is_b = port >= VMX_IO_BITMAP_B_BASE_PORT;
    // Bitmap B indexes `port & 0x7FFF` — identical to `port - 0x8000`.
    let idx = (port & 0x7fff) as usize;
    (is_b, idx >> 3, 1u8 << (idx & 7))
}

/// Locate `port`'s bit in the SVM IOPM. Returns `(byte_offset, bit_mask)`
/// within the 8 KiB consulted window.
pub const fn svm_iopm_bit(port: u16) -> (usize, u8) {
    let idx = port as usize;
    (idx >> 3, 1u8 << (idx & 7))
}

/// Test a previously located bit — the read-side twin used by tests and
/// by any future dump/diagnostics path.
pub fn bit_is_set(map: &[u8], byte: usize, mask: u8) -> bool {
    map.get(byte).map(|cell| cell & mask != 0).unwrap_or(false)
}

// ─── Programming ────────────────────────────────────────────────────────

/// Write one located bit. Bounds-checked against the provided window so
/// a short allocation fails instead of corrupting a neighbor page.
fn write_bit(map: &mut [u8], loc: (usize, u8), set: bool) -> Result<(), InterceptBitmapError> {
    let (byte, mask) = loc;
    let cell = map.get_mut(byte).ok_or(InterceptBitmapError::BitmapTooShort)?;
    if set {
        *cell |= mask;
    } else {
        *cell &= !mask;
    }
    Ok(())
}

/// Program one VMX MSR record into the MSR bitmap page. Each direction
/// bit is set iff the record requests it — updating a record re-programs
/// both halves, so the bitmap stays an exact function of the tracker.
pub fn vmx_msr_program(
    page: &mut [u8],
    msr: u32,
    read: bool,
    write: bool,
) -> Result<(), InterceptBitmapError> {
    if page.len() < VMX_MSR_BITMAP_LEN {
        return Err(InterceptBitmapError::BitmapTooShort);
    }
    let read_loc = vmx_msr_bit(msr, false).ok_or(InterceptBitmapError::MsrOutOfCoverage)?;
    let write_loc = vmx_msr_bit(msr, true).ok_or(InterceptBitmapError::MsrOutOfCoverage)?;
    write_bit(page, read_loc, read)?;
    write_bit(page, write_loc, write)
}

/// Program one SVM MSR record into the MSRPM — same exact-function
/// discipline as [`vmx_msr_program`].
pub fn svm_msrpm_program(
    page: &mut [u8],
    msr: u32,
    read: bool,
    write: bool,
) -> Result<(), InterceptBitmapError> {
    if page.len() < SVM_MSRPM_LEN {
        return Err(InterceptBitmapError::BitmapTooShort);
    }
    let read_loc = svm_msrpm_bit(msr, false).ok_or(InterceptBitmapError::MsrOutOfCoverage)?;
    let write_loc = svm_msrpm_bit(msr, true).ok_or(InterceptBitmapError::MsrOutOfCoverage)?;
    write_bit(page, read_loc, read)?;
    write_bit(page, write_loc, write)
}

/// Set the port bits of one decoded record across the VMX A/B pages.
/// `records` items are `(port, size)` — direction cannot be expressed
/// (hardware is per-port) and size is the access width in bytes.
fn vmx_io_cover(io_a: &mut [u8], io_b: &mut [u8], port: u16, size: u8) -> Result<(), InterceptBitmapError> {
    if !matches!(size, 1 | 2 | 4) {
        return Err(InterceptBitmapError::BadRecordSpan);
    }
    // u32 arithmetic: a size-4 record at port `0xFFFC` legitimately ends
    // at `0x1_0000`; u16 addition would wrap to port 0.
    let end = port as u32 + size as u32;
    if end > 0x1_0000 {
        return Err(InterceptBitmapError::PortSpanOverflow);
    }
    for p in port as u32..end {
        let (is_b, byte, mask) = vmx_io_bit(p as u16);
        write_bit(if is_b { &mut *io_b } else { &mut *io_a }, (byte, mask), true)?;
    }
    Ok(())
}

/// Rebuild the VMX I/O bitmaps so they equal exactly the union of
/// `records`. Rebuild-from-tracker (not incremental patching) keeps the
/// programmed map a pure function of the policy table — an updated
/// record *shrinks* coverage correctly and overlapping records union.
pub fn vmx_io_rebuild(
    io_a: &mut [u8],
    io_b: &mut [u8],
    records: &[(u16, u8)],
) -> Result<(), InterceptBitmapError> {
    if io_a.len() < VMX_IO_BITMAP_LEN || io_b.len() < VMX_IO_BITMAP_LEN {
        return Err(InterceptBitmapError::BitmapTooShort);
    }
    io_a[..VMX_IO_BITMAP_LEN].fill(0);
    io_b[..VMX_IO_BITMAP_LEN].fill(0);
    for &(port, size) in records {
        vmx_io_cover(io_a, io_b, port, size)?;
    }
    Ok(())
}

/// Rebuild the SVM IOPM window — the SVM twin of [`vmx_io_rebuild`].
/// Only the `SVM_IOPM_LEN` consulted bytes are cleared/set; the table's
/// tail (the `64K+3` guard bits and any order-roundup padding) is left
/// untouched — it is never consulted because every access's first bit
/// is a real port bit.
pub fn svm_iopm_rebuild(iopm: &mut [u8], records: &[(u16, u8)]) -> Result<(), InterceptBitmapError> {
    if iopm.len() < SVM_IOPM_LEN {
        return Err(InterceptBitmapError::BitmapTooShort);
    }
    iopm[..SVM_IOPM_LEN].fill(0);
    for &(port, size) in records {
        if !matches!(size, 1 | 2 | 4) {
            return Err(InterceptBitmapError::BadRecordSpan);
        }
        let end = port as u32 + size as u32;
        if end > 0x1_0000 {
            return Err(InterceptBitmapError::PortSpanOverflow);
        }
        for p in port as u32..end {
            let loc = svm_iopm_bit(p as u16);
            write_bit(iopm, loc, true)?;
        }
    }
    Ok(())
}

// ─── VMX launch-prep control-word policy ────────────────────────────────

/// VMX primary processor-based control: "unconditional I/O exiting"
/// (SDM Vol. 3 §24.6.2, bit 24). When set, every guest IN/OUT/INS/OUTS
/// causes a VM-exit and the I/O bitmaps are never consulted. The
/// VM-entry checks also forbid it standing together with
/// `use I/O bitmaps` — the swap is a real either/or, never a layering.
pub const CPU_BASED_UNCOND_IO_EXITING: u32 = 1 << 24;
/// "use I/O bitmaps" (§24.6.2, bit 25) — the processor consults the
/// `VMCS_CTRL_IO_BITMAP_A`/`_B` pages per port access.
pub const CPU_BASED_USE_IO_BITMAPS: u32 = 1 << 25;
/// "use MSR bitmaps" (§24.6.2, bit 28) — the processor consults the
/// `VMCS_CTRL_MSR_BITMAP` page per covered RDMSR/WRMSR. Without it every
/// MSR access exits — and MSRs outside the two covered windows exit
/// unconditionally either way, so the map can only *filter* the covered
/// ranges, never extend them.
pub const CPU_BASED_USE_MSR_BITMAPS: u32 = 1 << 28;

/// §2.1 launch-prep control-word policy: resolve the I/O/MSR exit-mode
/// bits of the primary processor-based VM-execution control word from
/// the armed bitmap-pointer set (physical addresses, `0` = field not
/// armed). The returned bits are OR'd into the desired control word the
/// caller passes to `adjust_control`.
///
/// * `use I/O bitmaps` arms only when BOTH halves are named — the
///   VM-entry checks require `VMCS_CTRL_IO_BITMAP_A`/`_B` 4 KiB-aligned
///   while the bit stands, so a partial pair could never enter anyway.
///   In that arm `unconditional I/O exiting` MUST clear: bit 24 makes
///   the hardware ignore the maps entirely (and the entry checks reject
///   `unconditional` + `use bitmaps` together). A partial pair therefore
///   keeps unconditional exiting — coverage is never silently dropped.
/// * `use MSR bitmaps` arms iff the MSR page is named. Absent the bit
///   every RDMSR/WRMSR exits — the identical coverage an all-ones map
///   delivers — so an unarmed page loses nothing.
///
/// The pointer fields name pages, not contents: once launch prep has
/// written them the maps are consulted live per access, so
/// `VmObject::set_*_intercept` updates take effect without these
/// control bits ever being re-written.
pub const fn vmx_bitmap_proc_bits(io_a_phys: u64, io_b_phys: u64, msr_phys: u64) -> u32 {
    let mut bits = 0u32;
    if io_a_phys != 0 && io_b_phys != 0 {
        bits |= CPU_BASED_USE_IO_BITMAPS;
    } else {
        bits |= CPU_BASED_UNCOND_IO_EXITING;
    }
    if msr_phys != 0 {
        bits |= CPU_BASED_USE_MSR_BITMAPS;
    }
    bits
}

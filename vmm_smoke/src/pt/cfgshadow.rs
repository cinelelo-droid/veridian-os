//! The guest-visible config-space shadow (P32-R3 shadow leg, P32-R4
//! write whitelist).
//!
//! At claim time the VMM pulls the real function's config header —
//! one `SYS_DEVICE_CFG` read per dword — into a 256 B image. From then
//! on every guest config access is served from the image; the only
//! door call a guest write can ever cause is the row-75 masked
//! `PCI_COMMAND` write (IO|MEM|BME|INTX_DISABLE).
//!
//! The write whitelist:
//! - **BARs** — shadow only. A full-dword write to an advertised
//!   memory BAR either arms the size probe (all address bits set) or
//!   programs the guest-chosen base; the emitted
//!   [`WriteVerdict::BarProgram`] is the BAR mirror's cue. The real
//!   BARs never change — no door write exists for them.
//! - **I/O BARs** — deny-and-document (33.3 / DQ-33-2): the shadow
//!   serves the real dword read-only; a guest write is a histogrammed
//!   drop, never forwarded and never shadowed into the image. The
//!   record keeps `BarIo` un-mirrored — no `IO_INTERCEPTS` arm exists
//!   (a fabricated I/O model was rejected); Linux `e1000e` never
//!   enables the I/O BAR anyway (`pci_enable_device_mem` claims
//!   `IORESOURCE_MEM` windows only), so the honest surface already
//!   covers the real driver's program.
//! - **`PCI_COMMAND`** — the write is merged against the shadowed
//!   command word and forwarded via `device_cfg_write_command`; the
//!   kernel applies the `0x0407` door mask itself. Shadow bytes update
//!   only on door success.
//! - **`PCI_STATUS`** — W1C bytes are ignored by contract
//!   ([`WriteVerdict::StatusIgnored`]).
//! - **Authored MSI/MSI-X caps** (36.4 / A-36-2 — DQ-33-4's excision
//!   closes): the build walks the real chain and keeps EVERY cap in
//!   the guest-visible list — the image's `CAP_PTR`/`next` links are
//!   the real chain verbatim, never spliced. MSI (`0x05`) and MSI-X
//!   (`0x11`) dwords serve real registers on read; on write the
//!   message-signaled fields are authored:
//!   - MSI cap: the guest-programmable fields shadow into the image
//!     (msg-ctrl Enable + MME, the message address dwords, message
//!     data, PVM mask, extended data — the door can't reach them;
//!     the model's bind → notify → inject path delivers instead),
//!     [`WriteVerdict::MsiProgrammed`].
//!   - MSI-X cap dword 0 (id/next/msg-ctrl): Enable + Function Mask
//!     forward through 36.4's bounded door extension
//!     (`device_cfg_write_msix_mc`, mask `0xC000_0000`) —
//!     [`WriteVerdict::MsixMcForwarded`]; the table-BIR and PBA
//!     dwords stay real-and-read-only.
//!   - MSI-X table page policy: passthrough — a mirrored BAR serving
//!     the table page maps it real, and a guest-written raw address
//!     faults at the IOMMU either way (P36-R3); the authored-write
//!     path is the vmm's own (row-77 pair into the real entry through
//!     the claim's IoMem — the `msi` model's committed leg).
//! - **Curated BARs** (33.3 / DQ-33-4): a memory BAR the caller
//!   doesn't advertise (`declared_len[i] == 0`) is shadowed
//!   unassigned — its image dwords are zeroed at build so reads return
//!   `0` exactly like an unimplemented BAR (never a fabricated
//!   extent), and a guest write drops as `Excised`.
//! - **Everything else** — read-only; the write is dropped and the
//!   [`DropHistogram`] counts it by [`DropClass`].
//!
//! Hostile shapes — a size outside `{1,2,4}`, a naturally-misaligned
//! offset, an access spanning past the 256 B image — are typed
//! refusals (`Err` + histogram count), never silently dropped.

#![forbid(unsafe_code)]

use super::PtDoor;

/// Bytes of config space the shadow serves (type-0 header +
/// capability list live in the first 256; extended space above
/// `0x100` is out of scope — reads there refuse, the door row serves
/// offsets `< 0x1000` but the model claims only the legacy page).
pub const CFG_BYTES: usize = 256;

/// BAR dword region — `0x10..0x28`.
pub const BAR_OFF: usize = 0x10;
/// Six type-0 BARs.
pub const BAR_COUNT: usize = 6;

/// Expansion-ROM BAR dword (`0x30`) — a seventh shadow row outside
/// the BAR region proper (38.2 / DQ-38-4(a)): same probe/program
/// semantics as a memory BAR, different bit layout — bit 0 is the
/// *enable* flag (held in the image, never set in the base), bits
/// 10:0 are address LSBs, no type field.
pub const ROM_OFF: usize = 0x30;
/// The ROM row's index inside the per-slot arrays (`[BAR_COUNT]`).
pub const ROM_BAR_INDEX: usize = BAR_COUNT;
/// Per-slot array extent — the six type-0 BARs plus the ROM row.
pub const SLOT_COUNT: usize = BAR_COUNT + 1;

/// `PCI_COMMAND` byte offset.
pub const COMMAND_OFF: usize = 0x04;
/// `PCI_STATUS` byte offset (W1C — ignored writes).
pub const STATUS_OFF: usize = 0x06;
/// Capability-list pointer byte.
pub const CAP_PTR_OFF: usize = 0x34;
/// First legal capability offset — caps live above the 64-byte
/// type-0 header; a `next`/initial pointer below it is malformed
/// (it would walk header dwords as caps).
pub const CAP_MIN_OFF: usize = 0x40;
/// `INTERRUPT_LINE` byte.
pub const INT_LINE_OFF: usize = 0x3C;
/// `INTERRUPT_PIN` byte.
pub const INT_PIN_OFF: usize = 0x3D;

/// Row-75 door mask on `PCI_COMMAND`: IO | MEM | BME | INTX_DISABLE.
pub const COMMAND_DOOR_MASK: u16 = 0x0407;

/// PCI capability IDs the shadow treats specially.
pub const CAP_ID_MSI: u8 = 0x05;
/// MSI-X capability ID.
pub const CAP_ID_MSIX: u8 = 0x11;

/// An MSI-X capability structure is 12 bytes: id/next/msg_ctrl/
/// table-BIR+offset/PBA-BIR+offset.
pub const MSIX_CAP_LEN: usize = 12;

/// 36.4's bounded door mask on the MSI-X message-control dword:
/// Enable (msg-ctrl bit 15 → dword bit 31) + Function Mask (bit 14 →
/// bit 30); every other bit of the containing dword is read-only
/// (cap id, `next`, table size).
pub const MSIX_MC_DOOR_MASK: u32 = 0xC000_0000;

/// Cap-list walk guard: capability pointers are dword-aligned and
/// point above the type-0 header, so 32 steps is a hard bound against
/// a hostile/self-looping `next` chain.
pub const CAP_WALK_BOUND: usize = 32;

/// Capability offsets recorded during the walk.
pub const CAP_RECORD_MAX: usize = 16;

/// `PCI_COMMAND` writable field, host-word form — same mask the door
/// applies; the shadow merges against it so a guest can never see a
/// bit it could not have set.
pub const COMMAND_SHADOW_MASK: u16 = 0x0407;

/// What happened to a guest config write. The caller's journal +
/// the histogram are the drop evidence — this verdict drives action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteVerdict {
    /// A size-probe armed on `bar`: subsequent BAR reads answer the
    /// ~(declared-extent − 1) mask + type bits (DQ-32-6: the declared
    /// extent, not the real BAR size).
    BarProbe { bar: u8 },
    /// `bar` was (re)programmed to `base` — the guest's chosen GPA for
    /// a memory BAR (or port for an I/O BAR). `base == 0` unassigns.
    /// The BAR mirror owns what this means.
    BarProgram { bar: u8, base: u64 },
    /// `PCI_COMMAND` forwarded through the masked-write door; `command`
    /// is the post-mask value the door was asked to commit.
    CommandForwarded { command: u16 },
    /// A `PCI_STATUS` W1C write — ignored per PCI convention.
    StatusIgnored,
    /// A guest write into an authored MSI cap's programmable fields
    /// (36.4): shadowed into the image — delivery is the model's
    /// bind → notify → inject path, never a door write (the row-75
    /// door can't reach MSI registers).
    MsiProgrammed { cap: u8 },
    /// An MSI-X msg-ctrl write forwarded through 36.4's bounded door
    /// extension; `mc` is the masked dword (Enable + Function Mask)
    /// the door was asked to commit.
    MsixMcForwarded { cap: u8, mc: u32 },
    /// Refused by policy — counted in [`DropHistogram`] under `class`.
    Dropped { class: DropClass },
}

/// Refused-write classes — the histogram's columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropClass {
    /// Access size outside `{1,2,4}` — e.g. an 8-byte write.
    BadSize = 0,
    /// `offset % size != 0` — the write misaligns its own width.
    Misaligned = 1,
    /// `offset + size` runs past the 256-byte image.
    OutOfRange = 2,
    /// A sub-dword write inside the BAR region.
    BarPartial = 3,
    /// A dword-aligned write to an absent/reserved BAR slot.
    AbsentBar = 4,
    /// A write to a whitelisted-else offset — every non-BAR,
    /// non-command, non-status offset including kept capability
    /// structures (PCI_EXP is real-and-read-only) and addresses past
    /// the walked list.
    ReadOnly = 5,
    /// The `PCI_COMMAND`/MSI-X msg-ctrl forward was refused by the
    /// door itself.
    DoorRefused = 6,
    /// A write landing on an excised surface (33.3 / P33-R4): the span
    /// of a BAR slot curated unassigned. (Pre-36.4 this class also
    /// covered the spliced-out MSI/MSI-X caps — DQ-33-4 closed by
    /// A-36-2.) Appended last — the class indices the histogram
    /// columns use stay stable.
    Excised = 7,
}

/// Number of histogram columns.
pub const DROP_CLASSES: usize = 8;

/// Counts of refused guest writes by [`DropClass`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DropHistogram {
    counts: [u32; DROP_CLASSES],
}

impl DropHistogram {
    fn note(&mut self, class: DropClass) {
        self.counts[class as usize] = self.counts[class as usize].saturating_add(1);
    }
    /// Count for one class.
    #[must_use]
    pub fn count(&self, class: DropClass) -> u32 {
        self.counts[class as usize]
    }
    /// Total refused writes.
    #[must_use]
    pub fn total(&self) -> u32 {
        self.counts.iter().sum()
    }
}

/// Per-BAR decoded kind — from the claim-time image's type bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarKind {
    /// All-zero dword — unimplemented.
    Absent,
    /// 32-bit memory BAR.
    Mem32,
    /// 64-bit memory BAR — occupies this slot and the next.
    Mem64High,
    /// The high dword slot of a 64-bit BAR.
    Mem64,
    /// I/O-port BAR — never mirrored (DQ-32-10).
    Io,
    /// Reserved memory-type encoding in bits 2:1.
    Reserved,
    /// Expansion-ROM row (index [`ROM_BAR_INDEX`]) — always 32-bit
    /// memory; a nonzero dword at `0x30` decodes here regardless of
    /// the low bits' contents (the ROM dword has no type field).
    Rom,
}

/// Shadow build / access errors — every variant is a typed refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowError {
    /// Vendor dword read back `0xFFFF` — no function at the handle.
    NoDevice,
    /// PCI sizing requires a whole-page power-of-two authored extent.
    InvalidBarExtent { bar: u8, len: u32 },
    /// A `SYS_DEVICE_CFG` read refused during the build.
    DoorRead { offset: u16, code: u64 },
    /// The `PCI_COMMAND` door refused a forwarded write.
    DoorWrite { code: u64 },
    /// Access size outside `{1,2,4}`.
    BadAccessSize { size: u8 },
    /// `offset % size != 0`.
    Misaligned { offset: u16, size: u8 },
    /// Access extends past the 256-byte shadow.
    OutOfRange { offset: u16, size: u8 },
}

impl core::fmt::Display for ShadowError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidBarExtent { .. } => {
                write!(f, "BAR extent is not a whole-page power of two")
            }
            Self::NoDevice => write!(f, "no function at the device handle"),
            Self::DoorRead { .. } => write!(f, "DEVICE_CFG read refused"),
            Self::DoorWrite { .. } => write!(f, "DEVICE_CFG command write refused"),
            Self::BadAccessSize { .. } => write!(f, "bad access size"),
            Self::Misaligned { .. } => write!(f, "misaligned config access"),
            Self::OutOfRange { .. } => write!(f, "config offset out of range"),
        }
    }
}

impl super::PtError for ShadowError {}

/// The 256-byte guest-visible config shadow.
#[derive(Debug)]
pub struct CfgShadow {
    /// The claim-time image plus shadowed-write state — curated
    /// (un-advertised mem BARs zeroed) at build time; the cap chain is
    /// the real one verbatim (36.4 — DQ-33-4's splice is gone).
    image: [u8; CFG_BYTES],
    /// Guest-visible capability offsets — the walked chain verbatim
    /// (dword-aligned, `< 0x100`); 36.4: every walked cap is visible.
    caps: [u8; CAP_RECORD_MAX],
    /// Number of valid `caps` entries.
    cap_count: usize,
    /// Excised capability offsets (journal — DQ-33-4's `CapHidden`
    /// surface). 36.4: empty — MSI/MSI-X are authored caps now; the
    /// journal shape stays for whatever a future ruling hides.
    hidden: [u8; CAP_RECORD_MAX],
    /// Number of valid `hidden` entries.
    hidden_count: usize,
    /// The walked message-signaled caps `(offset, id)` — MSI
    /// (`0x05`) and MSI-X (`0x11`) — the authored-write surfaces the
    /// `write` policy dispatches on.
    authored: [(u8, u8); CAP_RECORD_MAX],
    /// Number of valid `authored` entries.
    authored_count: usize,
    /// The walk hit its step guard or a malformed `next` — evidence bit.
    cap_walk_truncated: bool,
    /// MSI-X cap offset, when walked — evidence + the bounded door
    /// write's target dword.
    msix: Option<u8>,
    /// Per-dword excision mask — bit `d` set when dword `d` sits on a
    /// curated BAR slot. Write-time drop classification (P33-R4).
    excised_dwords: u64,
    /// Per-slot decoded kind — the REAL decode (evidence), even for
    /// curated slots whose image dwords read zero; slot
    /// [`ROM_BAR_INDEX`] is the ROM row (38.2).
    bar_kind: [BarKind; SLOT_COUNT],
    /// Programmed guest base per BAR slot (the shadowed BAR content's
    /// decoded base; `None` = never programmed).
    bar_base: [u64; SLOT_COUNT],
    /// Per-slot prefetchable flag — the memory BAR's bit-3 cell the
    /// type decode drops (38.2: a prefetchable BAR is a real shape,
    /// not a distinct kind; the flag is evidence + the mirror's
    /// leaf-selection input).
    bar_prefetchable: [bool; SLOT_COUNT],
    /// Per-dword size-probe latch; each half of a 64-bit BAR is independent.
    bar_probe: [bool; SLOT_COUNT],
    /// Declared authored extent per slot in bytes (the 32.2 authoring
    /// leg's `pages * 0x1000`; `0` = not authored / not mirrorable) —
    /// DQ-32-6's advertised size. Slot [`ROM_BAR_INDEX`] carries the
    /// authored ROM window's extent when the record has one.
    declared_len: [u32; SLOT_COUNT],
    /// The drop histogram.
    drops: DropHistogram,
}

/// MSI capability extent in bytes, decoded from its message-control
/// word (PCI Local Bus §6.8.1): header + 32-bit address + data = 10,
/// +4 when 64-bit addressing (bit 7), +8 for the mask/pending dwords
/// under per-vector masking (bit 8), +2 for extended message data
/// (bit 9).
fn msi_cap_len(msg_ctrl: u16) -> usize {
    10 + 4 * usize::from(msg_ctrl & 0x0080 != 0)
        + 8 * usize::from(msg_ctrl & 0x0100 != 0)
        + 2 * usize::from(msg_ctrl & 0x0200 != 0)
}

/// Writable-bit mask for the MSI-cap dword `rel` bytes from the cap
/// base (36.4 authored-write policy, PCI Local Bus §6.8.1): msg-ctrl
/// Enable + MME (`0x0071` in the dword's high half), the message
/// address dwords (lo — and hi when bit 7 sets 64-bit), message data
/// (low 16), the PVM mask dword when bit 8 is set, and the extended
/// message-data u16 when bit 9 is set (RW — always the high half of
/// its containing dword). Id/next, MMC, the 64-bit/PVM/ext flag
/// bits, and pending stay read-only.
fn msi_dword_mask(image: &[u8; CFG_BYTES], cap: usize, rel: usize) -> u32 {
    let ctrl = u16::from_le_bytes([image[cap + 2], image[cap + 3]]);
    let is64 = ctrl & 0x0080 != 0;
    let data_off = if is64 { 12 } else { 8 };
    let mut mask = match rel {
        0 => 0x0071_0000,
        4 => 0xFFFF_FFFF,
        8 if is64 => 0xFFFF_FFFF,
        r if r == data_off => 0x0000_FFFF,
        r if ctrl & 0x0100 != 0 && r == data_off + 4 => 0xFFFF_FFFF,
        _ => 0,
    };
    if ctrl & 0x0200 != 0 && rel == (msi_cap_len(ctrl) - 2) & !3 {
        mask |= 0xFFFF_0000;
    }
    mask
}

/// Mark every dword covering `[off, off + len)` in the excision mask
/// (byte offsets inside the 256-byte image; the mask is one bit per
/// dword index).
fn excise_span(excised: &mut u64, off: u8, len: usize) {
    let start = usize::from(off) / 4;
    let end = (usize::from(off) + len).min(CFG_BYTES).saturating_sub(1) / 4;
    for d in start..=end.min(63) {
        *excised |= 1u64 << d;
    }
}

/// Decode a BAR dword into its kind (and consume-ness).
fn bar_kind_of(dword: u32) -> BarKind {
    if dword == 0 {
        return BarKind::Absent;
    }
    if dword & 0x01 != 0 {
        return BarKind::Io;
    }
    match (dword >> 1) & 0x03 {
        0 => BarKind::Mem32,
        2 => BarKind::Mem64,
        _ => BarKind::Reserved,
    }
}

/// The memory BAR's prefetchable bit (BAR dword bit 3) — evidence
/// only; QEMU's modern virtio devices ride prefetchable Mem64 bars.
fn bar_prefetchable_of(kind: BarKind, dword: u32) -> bool {
    matches!(kind, BarKind::Mem32 | BarKind::Mem64) && dword & 0x08 != 0
}

impl CfgShadow {
    /// Pull the real header: 64 `DEVICE_CFG` dword reads.
    ///
    /// `declared_len[i]` is slot `i`'s authored extent (bytes) — what
    /// the 32.2 leg committed to the record's `mmio[]`, a whole-page
    /// power of two (otherwise InvalidBarExtent); index [`ROM_BAR_INDEX`] is the authored
    /// ROM window's extent. The shadow advertises exactly this at
    /// probe time, never the real BAR size (DQ-32-6).
    pub fn build(
        door: &mut impl PtDoor,
        declared_len: [u32; SLOT_COUNT],
    ) -> Result<Self, ShadowError> {
        let mut image = [0u8; CFG_BYTES];
        for i in 0..(CFG_BYTES / 4) {
            let offset = (i * 4) as u16;
            let dword = door
                .device_cfg_read(offset)
                .map_err(|code| ShadowError::DoorRead { offset, code })?;
            if i == 0 && dword as u16 == 0xFFFF {
                return Err(ShadowError::NoDevice);
            }
            image[i * 4..i * 4 + 4].copy_from_slice(&dword.to_le_bytes());
        }

        let mut bar_kind = [BarKind::Absent; SLOT_COUNT];
        let mut bar_base = [0u64; SLOT_COUNT];
        let mut bar_prefetchable = [false; SLOT_COUNT];
        let mut i = 0;
        while i < BAR_COUNT {
            let off = BAR_OFF + 4 * i;
            let dword = u32::from_le_bytes(image[off..off + 4].try_into().unwrap_or([0; 4]));
            match bar_kind_of(dword) {
                BarKind::Mem64 if i + 1 < BAR_COUNT => {
                    let hi_off = off + 4;
                    let hi =
                        u32::from_le_bytes(image[hi_off..hi_off + 4].try_into().unwrap_or([0; 4]));
                    bar_kind[i] = BarKind::Mem64;
                    bar_kind[i + 1] = BarKind::Mem64High;
                    bar_prefetchable[i] = bar_prefetchable_of(BarKind::Mem64, dword);
                    bar_base[i] = (u64::from(hi) << 32) | u64::from(dword & 0xFFFF_FFF0);
                    i += 2;
                }
                BarKind::Mem64 => {
                    // A low half in the last slot has no legal pair.
                    bar_kind[i] = BarKind::Reserved;
                    i += 1;
                }
                kind => {
                    bar_kind[i] = kind;
                    bar_prefetchable[i] = bar_prefetchable_of(kind, dword);
                    bar_base[i] = match kind {
                        BarKind::Mem32 | BarKind::Mem64 => u64::from(dword & 0xFFFF_FFF0),
                        BarKind::Io => u64::from(dword & 0xFFFF_FFFC),
                        _ => 0,
                    };
                    i += 1;
                }
            }
        }
        // 38.2 (DQ-38-4(a)): the ROM row — the dword at `0x30` decodes
        // as a 32-bit memory row verbatim. A nonzero dword is a real
        // ROM BAR (base `& !0x7FF`, enable at bit 0); zero is Absent.
        // An UNAUTHORED row (a ROM the record didn't window — the
        // e1000's unaligned all-ones dword) stays real-and-read-only
        // like an I/O BAR: served bytes are the hardware's own.
        let rom_dword =
            u32::from_le_bytes(image[ROM_OFF..ROM_OFF + 4].try_into().unwrap_or([0; 4]));
        bar_kind[ROM_BAR_INDEX] = if rom_dword == 0 {
            BarKind::Absent
        } else {
            BarKind::Rom
        };
        bar_base[ROM_BAR_INDEX] = u64::from(rom_dword & !0x7FF);

        // Capability-list walk — dword-aligned `next` pointers above
        // the type-0 header (>= `CAP_MIN_OFF`), bounded, loop-guarded.
        // 36.4 (DQ-33-4 closes by A-36-2): the walked chain is served
        // VERBATIM — no splice, no link rewrite; MSI/MSI-X caps are
        // authored caps recorded in `authored` for the write policy.
        // A non-power-of-two prefix cannot be represented by a PCI
        // sizing mask. Refuse it instead of shrinking the claimed window.
        for bar in 0..SLOT_COUNT {
            let len = declared_len[bar];
            if len != 0 && (!len.is_power_of_two() || len < 0x1000) {
                return Err(ShadowError::InvalidBarExtent {
                    bar: bar as u8,
                    len,
                });
            }
        }
        let mut caps = [0u8; CAP_RECORD_MAX];
        let mut cap_count = 0usize;
        let mut authored = [(0u8, 0u8); CAP_RECORD_MAX];
        let mut authored_count = 0usize;
        let mut msix = None;
        let mut cap_walk_truncated = false;
        let has_caps = image[STATUS_OFF] & 0x10 != 0;
        let mut ptr = if has_caps { image[CAP_PTR_OFF] } else { 0 };
        if !has_caps {
            image[CAP_PTR_OFF] = 0;
        }
        let mut visited = 0u64;
        let mut previous = None;
        while ptr != 0 {
            let at = usize::from(ptr);
            let header_ok = at >= CAP_MIN_OFF && ptr % 4 == 0 && at + 4 <= CFG_BYTES;
            let mut extent = 4;
            if header_ok {
                extent = match image[at] {
                    CAP_ID_MSIX => MSIX_CAP_LEN,
                    CAP_ID_MSI => msi_cap_len(u16::from_le_bytes([image[at + 2], image[at + 3]])),
                    0x09 => usize::from(image[at + 2]).max(4),
                    _ => 4,
                };
            }
            let valid = header_ok
                && at + extent <= CFG_BYTES
                && visited & (1u64 << (at / 4)) == 0
                && cap_count < CAP_RECORD_MAX;
            if !valid {
                cap_walk_truncated = true;
                if let Some(prev) = previous {
                    image[prev + 1] = 0;
                } else {
                    image[CAP_PTR_OFF] = 0;
                }
                break;
            }
            let id = image[at];
            caps[cap_count] = ptr;
            cap_count += 1;
            // Reserve the entire known structure, including padding.
            for d in at / 4..(at + extent).div_ceil(4) {
                visited |= 1u64 << d;
            }
            if id == CAP_ID_MSI || id == CAP_ID_MSIX {
                authored[authored_count] = (ptr, id);
                authored_count += 1;
                if id == CAP_ID_MSIX {
                    msix = Some(ptr);
                }
            }
            previous = Some(at);
            ptr = image[at + 1];
        }
        let hidden = [0u8; CAP_RECORD_MAX];
        let hidden_count = 0usize;
        let mut excised_dwords = 0u64;

        // Curated BARs (DQ-33-4): a memory BAR the caller does not
        // advertise (`declared_len == 0`) reads unassigned — zero its
        // image dwords and mark them excised so a guest write drops
        // under the excision class. I/O BARs are never curated
        // (DQ-33-2: the real dword stays, deny-and-document); absent
        // and reserved slots have nothing to hide. The decoded
        // `bar_kind`/`bar_base` keep the REAL shape — evidence is
        // honest; only the guest-facing bytes lie ("unimplemented").
        let mut bar = 0usize;
        while bar < BAR_COUNT {
            let is_mem = matches!(bar_kind[bar], BarKind::Mem32 | BarKind::Mem64);
            if is_mem && declared_len[bar] == 0 {
                image[BAR_OFF + 4 * bar..BAR_OFF + 4 * bar + 4].fill(0);
                excise_span(&mut excised_dwords, (BAR_OFF + 4 * bar) as u8, 4);
                if bar_kind[bar] == BarKind::Mem64 && bar + 1 < BAR_COUNT {
                    image[BAR_OFF + 4 * bar + 4..BAR_OFF + 4 * bar + 8].fill(0);
                    excise_span(&mut excised_dwords, (BAR_OFF + 4 * bar + 4) as u8, 4);
                    bar += 1;
                }
            }
            bar += 1;
        }

        Ok(Self {
            image,
            caps,
            cap_count,
            hidden,
            hidden_count,
            authored,
            authored_count,
            cap_walk_truncated,
            msix,
            excised_dwords,
            bar_kind,
            bar_base,
            bar_prefetchable,
            bar_probe: [false; SLOT_COUNT],
            declared_len,
            drops: DropHistogram::default(),
        })
    }

    /// The GUEST-VISIBLE capability chain — the walked chain verbatim
    /// (36.4: MSI/MSI-X are authored caps, no longer excised).
    #[must_use]
    pub fn capabilities(&self) -> &[u8] {
        &self.caps[..self.cap_count.min(CAP_RECORD_MAX)]
    }

    /// The excised capability offsets — the journal's `CapHidden`
    /// surface. 36.4: always empty (DQ-33-4 closed by A-36-2).
    #[must_use]
    pub fn hidden_caps(&self) -> &[u8] {
        &self.hidden[..self.hidden_count]
    }

    /// The walked message-signaled caps `(offset, id)` — the
    /// authored-write surfaces (MSI shadowed fields; the MSI-X
    /// msg-ctrl dword's Enable/FunctionMask pair via the door).
    #[must_use]
    pub fn authored_caps(&self) -> &[(u8, u8)] {
        &self.authored[..self.authored_count]
    }

    /// `true` when the walk abandoned the list — hostile or malformed.
    #[must_use]
    pub fn cap_walk_truncated(&self) -> bool {
        self.cap_walk_truncated
    }

    /// MSI-X cap offset when the real chain carried one — guest-
    /// visible (36.4) and the bounded door write's target.
    #[must_use]
    pub fn msix_cap(&self) -> Option<u8> {
        self.msix
    }

    /// The caller-declared advertised extent for `bar` in bytes —
    /// `0` for unadvertised (curated) or I/O BARs; `bar ==`
    /// [`ROM_BAR_INDEX`] is the authored ROM window's extent.
    #[must_use]
    pub fn declared_len(&self, bar: usize) -> u32 {
        self.declared_len[bar]
    }

    /// Decoded BAR kind — `bar ==` [`ROM_BAR_INDEX`] gives the ROM row
    /// ([`BarKind::Rom`] or [`BarKind::Absent`]).
    #[must_use]
    pub fn bar_kind(&self, bar: usize) -> BarKind {
        self.bar_kind[bar]
    }

    /// The BAR slot's decoded base — real base from the claim-time
    /// image until the guest programs it; the ROM row's is
    /// `dword & !0x7FF`.
    #[must_use]
    pub fn bar_base(&self, bar: usize) -> u64 {
        self.bar_base[bar]
    }

    /// The slot's prefetchable flag — the memory BAR's bit-3 cell
    /// (38.2's evidence + leaf-selection input).
    #[must_use]
    pub fn bar_prefetchable(&self, bar: usize) -> bool {
        self.bar_prefetchable[bar]
    }

    /// The ROM dword verbatim from the claim-time image.
    #[must_use]
    pub fn rom_dword(&self) -> u32 {
        u32::from_le_bytes(
            self.image[ROM_OFF..ROM_OFF + 4]
                .try_into()
                .unwrap_or([0; 4]),
        )
    }

    /// Bitmask of the slots whose authored BAR is prefetchable —
    /// the 38.2 shadow-built line's `pref=` field.
    #[must_use]
    pub fn prefetch_mask(&self) -> u8 {
        let mut mask = 0u8;
        for (i, p) in self.bar_prefetchable.iter().enumerate() {
            if *p {
                mask |= 1 << i;
            }
        }
        mask
    }

    /// The guest-programmed INTx routing pair, verbatim.
    #[must_use]
    pub fn interrupt_line(&self) -> u8 {
        self.image[INT_LINE_OFF]
    }

    /// `INTERRUPT_PIN` from the image.
    #[must_use]
    pub fn interrupt_pin(&self) -> u8 {
        self.image[INT_PIN_OFF]
    }

    /// The shadowed `PCI_COMMAND` word.
    #[must_use]
    pub fn command(&self) -> u16 {
        u16::from_le_bytes([self.image[COMMAND_OFF], self.image[COMMAND_OFF + 1]])
    }

    /// Refused-write histogram.
    #[must_use]
    pub fn drops(&self) -> DropHistogram {
        self.drops
    }

    /// The BAR index owning BAR-region byte offset `off` — itself, or
    /// the 64-bit owner for a high-dword slot.
    fn bar_owner(&self, bar: usize) -> Option<usize> {
        match self.bar_kind[bar] {
            BarKind::Mem64High if bar > 0 => Some(bar - 1),
            // A slot-0 high half is unreachable by construction.
            BarKind::Mem64High => None,
            BarKind::Mem32 | BarKind::Mem64 | BarKind::Io | BarKind::Reserved => Some(bar),
            // Rom lives only at index 6 — outside the BAR region this
            // helper is called on.
            BarKind::Absent | BarKind::Rom => None,
        }
    }

    /// The probe-mode mask for `owner` — ~(declared-1), per dword half.
    fn probe_mask(&self, owner: usize) -> u64 {
        if self.declared_len[owner] == 0 {
            return 0;
        }
        !(u64::from(self.declared_len[owner]) - 1)
    }

    /// Read `size ∈ {1,2,4}` bytes of guest config space.
    ///
    /// BAR reads under an armed probe answer the declared-extent mask
    /// plus the BAR's type bits; everything else is the image bytes.
    pub fn read(&self, offset: u16, size: u8) -> Result<u32, ShadowError> {
        let off = usize::from(offset);
        let sz = usize::from(size);
        if size != 1 && size != 2 && size != 4 {
            return Err(ShadowError::BadAccessSize { size });
        }
        if off
            .checked_add(sz)
            .ok_or(ShadowError::OutOfRange { offset, size })?
            > CFG_BYTES
        {
            return Err(ShadowError::OutOfRange { offset, size });
        }
        if off % sz != 0 {
            return Err(ShadowError::Misaligned { offset, size });
        }
        let mut buf = [0u8; 4];
        buf[..sz].copy_from_slice(&self.image[off..off + sz]);
        for (i, b) in buf[..sz].iter_mut().enumerate() {
            let at = off + i;
            // The ROM row answers its own probe under the declared
            // extent — mask in bits 31:11, the low 11 bytes
            // (enable + reserved) verbatim from the image (38.2 /
            // DQ-38-4(a): a real ROM probe's answer shape).
            if (ROM_OFF..ROM_OFF + 4).contains(&at) && self.bar_probe[ROM_BAR_INDEX] {
                let mask = self.probe_mask(ROM_BAR_INDEX);
                let orig = self.rom_dword();
                let probe32 = (mask as u32) | (orig & 0x7FF);
                *b = probe32.to_le_bytes()[at % 4];
                continue;
            }
            if !(BAR_OFF..BAR_OFF + 4 * BAR_COUNT).contains(&at) {
                continue;
            }
            let bar = (at - BAR_OFF) / 4;
            if let Some(owner) = self.bar_owner(bar) {
                if self.bar_probe[bar] {
                    let mask = self.probe_mask(owner);
                    // Probe reads return ~(declared-1) fused with the
                    // image's flag nibble — exactly the shape real
                    // hardware gives for the DECLARED extent (DQ-32-6).
                    let orig = u32::from_le_bytes(
                        self.image[BAR_OFF + 4 * bar..BAR_OFF + 4 * bar + 4]
                            .try_into()
                            .unwrap_or([0; 4]),
                    );
                    let probe64 = if self.bar_kind[owner] == BarKind::Mem64 && bar == owner + 1 {
                        (mask >> 32) as u32
                    } else {
                        (mask as u32) | (orig & 0x0F)
                    };
                    *b = probe64.to_le_bytes()[at % 4];
                }
            }
        }
        Ok(u32::from_le_bytes(buf))
    }

    /// Write `size ∈ {1,2,4}` bytes of guest config space.
    ///
    /// Whitelisted offsets act per their verdict; everything else is
    /// counted in the histogram and dropped. Hostile access shapes
    /// (bad size, misalignment, out-of-range) are counted AND return a
    /// typed `Err`.
    pub fn write(
        &mut self,
        door: &mut impl PtDoor,
        offset: u16,
        size: u8,
        value: u32,
    ) -> Result<WriteVerdict, ShadowError> {
        let off = usize::from(offset);
        let sz = usize::from(size);
        if size != 1 && size != 2 && size != 4 {
            self.drops.note(DropClass::BadSize);
            return Err(ShadowError::BadAccessSize { size });
        }
        let within = off.checked_add(sz).is_some_and(|end| end <= CFG_BYTES);
        if !within {
            self.drops.note(DropClass::OutOfRange);
            return Err(ShadowError::OutOfRange { offset, size });
        }
        if off % sz != 0 {
            self.drops.note(DropClass::Misaligned);
            return Err(ShadowError::Misaligned { offset, size });
        }

        // ── BAR region ────────────────────────────────────────────
        if (BAR_OFF..BAR_OFF + 4 * BAR_COUNT).contains(&off) {
            let bar = (off - BAR_OFF) / 4;
            // A curated (unadvertised) slot drops under the excision
            // class before any kind dispatch — P33-R4.
            if self.excised_dwords >> (off >> 2) & 1 == 1 {
                self.drops.note(DropClass::Excised);
                return Ok(WriteVerdict::Dropped {
                    class: DropClass::Excised,
                });
            }
            let Some(owner) = self.bar_owner(bar) else {
                self.drops.note(DropClass::AbsentBar);
                return Ok(WriteVerdict::Dropped {
                    class: DropClass::AbsentBar,
                });
            };
            if self.bar_kind[owner] == BarKind::Reserved {
                self.drops.note(DropClass::AbsentBar);
                return Ok(WriteVerdict::Dropped {
                    class: DropClass::AbsentBar,
                });
            }
            if size != 4 || off % 4 != 0 {
                self.drops.note(DropClass::BarPartial);
                return Ok(WriteVerdict::Dropped {
                    class: DropClass::BarPartial,
                });
            }
            // DQ-33-2 deny-and-document: an I/O BAR's shadow dword is
            // read-only — the write is dropped, never shadowed, never
            // forwarded. (Linux `e1000e` never enables the I/O BAR:
            // `pci_enable_device_mem` claims IORESOURCE_MEM windows
            // only.)
            if self.bar_kind[owner] == BarKind::Io {
                self.drops.note(DropClass::ReadOnly);
                return Ok(WriteVerdict::Dropped {
                    class: DropClass::ReadOnly,
                });
            }
            let lo = bar == owner;
            let mask = self.probe_mask(owner);
            let field_mask = if lo { mask as u32 } else { (mask >> 32) as u32 };
            // All-writable-bits-set arms the probe (only when a mask
            // exists — an un-authored BAR has no extent to advertise).
            let address_bits = if lo { 0xFFFF_FFF0 } else { u32::MAX };
            if field_mask != 0 && value & address_bits == address_bits {
                self.bar_probe[bar] = true;
                return Ok(WriteVerdict::BarProbe { bar: owner as u8 });
            }
            self.bar_probe[bar] = false;
            // The low type bits are RO — the stored dword keeps the
            // claim-time image's flag nibble (type + prefetchable),
            // never the guest's value.
            let field_lo = match self.bar_kind[owner] {
                BarKind::Io => 0xFFFF_FFFC,
                _ => 0xFFFF_FFF0,
            };
            let stored = if lo {
                let original =
                    u32::from_le_bytes(self.image[off..off + 4].try_into().unwrap_or([0; 4]));
                (value & field_mask & field_lo) | (original & !field_lo)
            } else {
                value & field_mask
            };
            self.image[off..off + 4].copy_from_slice(&stored.to_le_bytes());
            let lo_val = u32::from_le_bytes(
                self.image[BAR_OFF + 4 * owner..BAR_OFF + 4 * owner + 4]
                    .try_into()
                    .unwrap_or([0; 4]),
            );
            let hi_val = if self.bar_kind[owner] == BarKind::Mem64 {
                u32::from_le_bytes(
                    self.image[BAR_OFF + 4 * owner + 4..BAR_OFF + 4 * owner + 8]
                        .try_into()
                        .unwrap_or([0; 4]),
                )
            } else {
                0
            };
            let base = (u64::from(hi_val) << 32) | u64::from(lo_val & field_lo);
            self.bar_base[owner] = base;
            return Ok(WriteVerdict::BarProgram {
                bar: owner as u8,
                base,
            });
        }

        // ── ROM BAR row (38.2 / DQ-38-4(a)) ─────────────────────
        // The `0x30` dword is outside the BAR region but lives by
        // the same rules on an AUTHORED ROM window: full-dword
        // writes arm the probe (all writable address bits set) or
        // program the guest base — the enable bit and reserved low
        // bits shadow verbatim. An UNADVERTISED row keeps the real
        // dword read-only (deny-and-document, the I/O convention);
        // an absent row drops as an absent BAR would.
        if off == ROM_OFF && off % 4 == 0 {
            match self.bar_kind[ROM_BAR_INDEX] {
                BarKind::Absent => {
                    self.drops.note(DropClass::AbsentBar);
                    return Ok(WriteVerdict::Dropped {
                        class: DropClass::AbsentBar,
                    });
                }
                BarKind::Rom => {
                    if self.declared_len[ROM_BAR_INDEX] == 0 {
                        self.drops.note(DropClass::ReadOnly);
                        return Ok(WriteVerdict::Dropped {
                            class: DropClass::ReadOnly,
                        });
                    }
                    if size != 4 {
                        self.drops.note(DropClass::BarPartial);
                        return Ok(WriteVerdict::Dropped {
                            class: DropClass::BarPartial,
                        });
                    }
                    let mask = self.probe_mask(ROM_BAR_INDEX) as u32;
                    if mask != 0 && value & !0x7FF == !0x7FF {
                        self.bar_probe[ROM_BAR_INDEX] = true;
                        return Ok(WriteVerdict::BarProbe {
                            bar: ROM_BAR_INDEX as u8,
                        });
                    }
                    self.bar_probe[ROM_BAR_INDEX] = false;
                    let stored = (value & mask & !0x7FF) | (value & 1);
                    self.image[off..off + 4].copy_from_slice(&stored.to_le_bytes());
                    let base = u64::from(stored & !0x7FF);
                    self.bar_base[ROM_BAR_INDEX] = base;
                    return Ok(WriteVerdict::BarProgram {
                        bar: ROM_BAR_INDEX as u8,
                        base,
                    });
                }
                _ => unreachable!("ROM row decodes only to Absent|Rom"),
            }
        }

        // ── PCI_COMMAND word ──────────────────────────────────────
        if off < COMMAND_OFF + 2 && off + sz > COMMAND_OFF {
            let current = self.command();
            let bytes = value.to_le_bytes();
            let mut merged = current.to_le_bytes();
            for i in 0..sz {
                let at = off + i;
                if (COMMAND_OFF..COMMAND_OFF + 2).contains(&at) {
                    merged[at - COMMAND_OFF] = bytes[i];
                }
            }
            let masked = u16::from_le_bytes(merged) & COMMAND_DOOR_MASK;
            match door.device_cfg_write_command(masked) {
                Ok(()) => {
                    let committed = (current & !COMMAND_SHADOW_MASK) | masked;
                    self.image[COMMAND_OFF..COMMAND_OFF + 2]
                        .copy_from_slice(&committed.to_le_bytes());
                    return Ok(WriteVerdict::CommandForwarded { command: masked });
                }
                Err(code) => {
                    self.drops.note(DropClass::DoorRefused);
                    return Err(ShadowError::DoorWrite { code });
                }
            }
        }

        // ── PCI_STATUS W1C ────────────────────────────────────────
        if off + sz <= STATUS_OFF + 2 && off + sz > STATUS_OFF {
            return Ok(WriteVerdict::StatusIgnored);
        }

        // ── authored message-signaled caps (36.4 / A-36-2) ────────
        // Every legal write lands inside exactly one dword — find
        // the authored cap span (if any) containing it.
        let doff = off & !3;
        let mut touched = 0u32;
        for i in 0..sz {
            touched |= 0xFFu32 << ((off + i - doff) * 8);
        }
        for &(cap, id) in &self.authored[..self.authored_count] {
            let cap_u = usize::from(cap);
            let span = if id == CAP_ID_MSIX {
                MSIX_CAP_LEN
            } else {
                msi_cap_len(u16::from_le_bytes([
                    self.image[cap_u + 2],
                    self.image[cap_u + 3],
                ]))
            };
            if doff < cap_u || doff >= cap_u + span {
                continue;
            }
            let cur = u32::from_le_bytes(self.image[doff..doff + 4].try_into().unwrap_or([0; 4]));
            let mut merged = cur.to_le_bytes();
            for (i, byte) in value.to_le_bytes().iter().enumerate().take(sz) {
                merged[off + i - doff] = *byte;
            }
            let merged = u32::from_le_bytes(merged);
            if id == CAP_ID_MSIX {
                if doff == cap_u {
                    // The msg-ctrl dword — the bounded door write
                    // (Enable + Function Mask); shadow commits only
                    // on door success, same convention as
                    // PCI_COMMAND. A write reaching no permitted bit
                    // is a read-only drop, not a door call.
                    if touched & MSIX_MC_DOOR_MASK == 0 {
                        self.drops.note(DropClass::ReadOnly);
                        return Ok(WriteVerdict::Dropped {
                            class: DropClass::ReadOnly,
                        });
                    }
                    let mc = merged & MSIX_MC_DOOR_MASK;
                    match door.device_cfg_write_msix_mc(cap.into(), mc) {
                        Ok(()) => {
                            self.image[doff..doff + 4]
                                .copy_from_slice(&((cur & !MSIX_MC_DOOR_MASK) | mc).to_le_bytes());
                            return Ok(WriteVerdict::MsixMcForwarded { cap, mc });
                        }
                        Err(code) => {
                            self.drops.note(DropClass::DoorRefused);
                            return Err(ShadowError::DoorWrite { code });
                        }
                    }
                }
                // Table-BIR/PBA dwords — real-and-read-only.
                self.drops.note(DropClass::ReadOnly);
                return Ok(WriteVerdict::Dropped {
                    class: DropClass::ReadOnly,
                });
            }
            let fmask = msi_dword_mask(&self.image, cap_u, doff - cap_u);
            if touched & fmask == 0 {
                self.drops.note(DropClass::ReadOnly);
                return Ok(WriteVerdict::Dropped {
                    class: DropClass::ReadOnly,
                });
            }
            let stored = (cur & !fmask) | (merged & fmask);
            self.image[doff..doff + 4].copy_from_slice(&stored.to_le_bytes());
            return Ok(WriteVerdict::MsiProgrammed { cap });
        }

        // ── excised span — dropped under the excision class ───────
        // A curated BAR's dwords — the excised surface does not exist
        // for the guest; nothing is stored (P33-R4).
        if (0..sz).any(|i| self.excised_dwords >> ((off + i) >> 2) & 1 == 1) {
            self.drops.note(DropClass::Excised);
            return Ok(WriteVerdict::Dropped {
                class: DropClass::Excised,
            });
        }

        self.drops.note(DropClass::ReadOnly);
        Ok(WriteVerdict::Dropped {
            class: DropClass::ReadOnly,
        })
    }
}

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
//! - **BARs** — shadow only. A full-dword write either arms the size
//!   probe (all address bits set) or programs the guest-chosen base;
//!   the emitted [`WriteVerdict::BarProgram`] is the BAR mirror's
//!   cue. The real BARs never change — no door write exists for them.
//! - **`PCI_COMMAND`** — the write is merged against the shadowed
//!   command word and forwarded via `device_cfg_write_command`; the
//!   kernel applies the `0x0407` door mask itself. Shadow bytes update
//!   only on door success.
//! - **`PCI_STATUS`** — W1C bytes are ignored by contract
//!   ([`WriteVerdict::StatusIgnored`]).
//! - **MSI-X capability** — the whole 12-byte cap region is
//!   shadowed-only (P32-R3): writes land in the image, reads return
//!   them, nothing reaches the device (§11 MSI/MSI-X-authored IRQs are
//!   deferred — INTx only).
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
/// MSI-X capability ID — the cap is shadowed-only.
pub const CAP_ID_MSIX: u8 = 0x11;

/// An MSI-X capability structure is 12 bytes: id/next/msg_ctrl/
/// table-BIR+offset/PBA-BIR+offset.
pub const MSIX_CAP_LEN: usize = 12;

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
    /// A write inside the MSI-X cap region — shadowed into the image,
    /// never forwarded (§11 deferral: MSI-X delivery is not modeled).
    MsixShadowed,
    /// A `PCI_STATUS` W1C write — ignored per PCI convention.
    StatusIgnored,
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
    /// non-command, non-status, non-MSI-X offset including capability
    /// structures other than MSI-X and addresses past the walked list.
    ReadOnly = 5,
    /// The `PCI_COMMAND` forward was refused by the door itself.
    DoorRefused = 6,
}

/// Number of histogram columns.
pub const DROP_CLASSES: usize = 7;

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
}

/// Shadow build / access errors — every variant is a typed refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowError {
    /// Vendor dword read back `0xFFFF` — no function at the handle.
    NoDevice,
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
pub struct CfgShadow {
    /// The claim-time image plus shadowed-write state.
    image: [u8; CFG_BYTES],
    /// Walked capability offsets (dword-aligned, `< 0x100`).
    caps: [u8; CAP_RECORD_MAX],
    /// Number of valid `caps` entries.
    cap_count: usize,
    /// The walk hit its step guard or a malformed `next` — evidence bit.
    cap_walk_truncated: bool,
    /// MSI-X cap offset, when walked.
    msix: Option<u8>,
    /// Per-slot decoded kind.
    bar_kind: [BarKind; BAR_COUNT],
    /// Programmed guest base per BAR slot (the shadowed BAR content's
    /// decoded base; `None` = never programmed).
    bar_base: [u64; BAR_COUNT],
    /// Per-BAR size-probe latch.
    bar_probe: [bool; BAR_COUNT],
    /// Declared authored extent per BAR in bytes (the 32.2 authoring
    /// leg's `pages * 0x1000`; `0` = not authored / not mirrorable) —
    /// DQ-32-6's advertised size.
    declared_len: [u32; BAR_COUNT],
    /// The drop histogram.
    drops: DropHistogram,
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

impl CfgShadow {
    /// Pull the real header: 64 `DEVICE_CFG` dword reads.
    ///
    /// `declared_len[i]` is BAR `i`'s authored extent (bytes) — what
    /// the 32.2 leg committed to the record's `mmio[]`, always a whole
    /// number of 4 KiB pages. The shadow advertises exactly this at
    /// probe time, never the real BAR size (DQ-32-6).
    pub fn build(door: &mut impl PtDoor, declared_len: [u32; BAR_COUNT]) -> Result<Self, ShadowError> {
        let mut image = [0u8; CFG_BYTES];
        for i in 0..(CFG_BYTES / 4) {
            let offset = (i * 4) as u16;
            let dword = door
                .device_cfg_read(offset)
                .map_err(|code| ShadowError::DoorRead { offset, code })?;
            if i == 0 && dword == 0xFFFF_FFFF {
                return Err(ShadowError::NoDevice);
            }
            image[i * 4..i * 4 + 4].copy_from_slice(&dword.to_le_bytes());
        }

        let mut bar_kind = [BarKind::Absent; BAR_COUNT];
        let mut bar_base = [0u64; BAR_COUNT];
        let mut i = 0;
        while i < BAR_COUNT {
            let off = BAR_OFF + 4 * i;
            let dword = u32::from_le_bytes(image[off..off + 4].try_into().unwrap_or([0; 4]));
            match bar_kind_of(dword) {
                BarKind::Mem64 if i + 1 < BAR_COUNT => {
                    let hi_off = off + 4;
                    let hi = u32::from_le_bytes(
                        image[hi_off..hi_off + 4].try_into().unwrap_or([0; 4]),
                    );
                    bar_kind[i] = BarKind::Mem64;
                    bar_kind[i + 1] = BarKind::Mem64High;
                    bar_base[i] = (u64::from(hi) << 32) | u64::from(dword & 0xFFFF_FFF0);
                    i += 2;
                }
                kind => {
                    bar_kind[i] = kind;
                    bar_base[i] = match kind {
                        BarKind::Mem32 | BarKind::Mem64 => u64::from(dword & 0xFFFF_FFF0),
                        BarKind::Io => u64::from(dword & 0xFFFF_FFFC),
                        _ => 0,
                    };
                    i += 1;
                }
            }
        }

        // Capability-list walk — dword-aligned `next` pointers above
        // the type-0 header (>= `CAP_MIN_OFF`), bounded, loop-guarded.
        let mut caps = [0u8; CAP_RECORD_MAX];
        let mut cap_count = 0usize;
        let mut msix = None;
        let mut cap_walk_truncated = false;
        let mut ptr = image[CAP_PTR_OFF] & 0xFC;
        let mut steps = 0usize;
        while ptr != 0 {
            if usize::from(ptr) < CAP_MIN_OFF
                || usize::from(ptr) + 4 > CFG_BYTES
                || steps >= CAP_WALK_BOUND
            {
                cap_walk_truncated = true;
                break;
            }
            if cap_count < CAP_RECORD_MAX {
                caps[cap_count] = ptr;
            }
            cap_count = cap_count.saturating_add(1);
            let id = image[usize::from(ptr)];
            if id == CAP_ID_MSIX {
                msix = Some(ptr);
            }
            let next = image[usize::from(ptr) + 1] & 0xFC;
            if next == ptr {
                cap_walk_truncated = true;
                break;
            }
            ptr = next;
            steps += 1;
        }

        Ok(Self {
            image,
            caps,
            cap_count,
            cap_walk_truncated,
            msix,
            bar_kind,
            bar_base,
            bar_probe: [false; BAR_COUNT],
            declared_len,
            drops: DropHistogram::default(),
        })
    }

    /// The walked capability list (offsets into the image).
    #[must_use]
    pub fn capabilities(&self) -> &[u8] {
        &self.caps[..self.cap_count.min(CAP_RECORD_MAX)]
    }

    /// `true` when the walk abandoned the list — hostile or malformed.
    #[must_use]
    pub fn cap_walk_truncated(&self) -> bool {
        self.cap_walk_truncated
    }

    /// MSI-X cap offset when the list carried one.
    #[must_use]
    pub fn msix_cap(&self) -> Option<u8> {
        self.msix
    }

    /// Decoded BAR kind.
    #[must_use]
    pub fn bar_kind(&self, bar: usize) -> BarKind {
        self.bar_kind[bar]
    }

    /// The BAR slot's decoded base — real base from the claim-time
    /// image until the guest programs it.
    #[must_use]
    pub fn bar_base(&self, bar: usize) -> u64 {
        self.bar_base[bar]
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
            BarKind::Absent => None,
        }
    }

    /// Whether the write offset falls inside the MSI-X cap region.
    fn in_msix(&self, off: usize) -> bool {
        match self.msix {
            Some(cap) => (usize::from(cap)..usize::from(cap) + MSIX_CAP_LEN).contains(&off),
            None => false,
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
        if off.checked_add(sz).ok_or(ShadowError::OutOfRange { offset, size })? > CFG_BYTES {
            return Err(ShadowError::OutOfRange { offset, size });
        }
        if off % sz != 0 {
            return Err(ShadowError::Misaligned { offset, size });
        }
        let mut buf = [0u8; 4];
        buf[..sz].copy_from_slice(&self.image[off..off + sz]);
        for (i, b) in buf[..sz].iter_mut().enumerate() {
            let at = off + i;
            if !(BAR_OFF..BAR_OFF + 4 * BAR_COUNT).contains(&at) {
                continue;
            }
            let bar = (at - BAR_OFF) / 4;
            if let Some(owner) = self.bar_owner(bar) {
                if self.bar_probe[owner] {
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
        let within = off
            .checked_add(sz)
            .is_some_and(|end| end <= CFG_BYTES);
        if !within {
            self.drops.note(DropClass::OutOfRange);
            return Err(ShadowError::OutOfRange { offset, size });
        }
        if off % sz != 0 {
            self.drops.note(DropClass::Misaligned);
            return Err(ShadowError::Misaligned { offset, size });
        }

        // ── BAR region ────────────────────────────────────────────
        if (BAR_OFF..BAR_OFF + 4 * BAR_COUNT).contains(&off) && off % 4 == 0 {
            let bar = (off - BAR_OFF) / 4;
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
            if size != 4 {
                self.drops.note(DropClass::BarPartial);
                return Ok(WriteVerdict::Dropped {
                    class: DropClass::BarPartial,
                });
            }
            let lo = bar == owner;
            let mask = self.probe_mask(owner);
            let field_mask = if lo { mask as u32 } else { (mask >> 32) as u32 };
            // All-writable-bits-set arms the probe (only when a mask
            // exists — an un-authored BAR has no extent to advertise).
            if field_mask != 0 && value & field_mask == field_mask {
                self.bar_probe[owner] = true;
                return Ok(WriteVerdict::BarProbe { bar: owner as u8 });
            }
            self.bar_probe[owner] = false;
            // The low type bits are RO — the stored dword keeps the
            // claim-time image's flag nibble (type + prefetchable),
            // never the guest's value.
            let field_lo = match self.bar_kind[owner] {
                BarKind::Io => 0xFFFF_FFFC,
                _ => 0xFFFF_FFF0,
            };
            let stored = if lo {
                let original = u32::from_le_bytes(
                    self.image[off..off + 4].try_into().unwrap_or([0; 4]),
                );
                (value & field_lo) | (original & !field_lo)
            } else {
                value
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

        // ── MSI-X cap region — shadowed only ──────────────────────
        if (0..sz).any(|i| self.in_msix(off + i)) {
            let bytes = value.to_le_bytes();
            for i in 0..sz {
                if self.in_msix(off + i) {
                    self.image[off + i] = bytes[i];
                }
            }
            return Ok(WriteVerdict::MsixShadowed);
        }

        self.drops.note(DropClass::ReadOnly);
        Ok(WriteVerdict::Dropped {
            class: DropClass::ReadOnly,
        })
    }
}

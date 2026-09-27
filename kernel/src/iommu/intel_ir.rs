//! Interrupt-remapping table model + enable sequence (Phase 25.8, R0.7).
//!
//! Pure companion to `intel_encoding.rs`/`intel_caps.rs`: no unsafe, no
//! MMIO — the register writes are abstracted behind [`IrRegs`] so the
//! ordering logic is host-testable on synthetic registers. Carries:
//!
//! - **Direct-mapped IRTE indexing**: the IRTE index IS the VT-d
//!   source-id (`bus<<8 | dev<<3 | fn` via `intel_encoding::vtd_source_id`),
//!   mirroring AMD-Vi's device-id-indexed IR convention. The table is
//!   sized by `ir_table_size_sel` to the largest source-id the unit can
//!   be asked to verify, bounded by [`IR_TABLE_MAX_SIZE_SEL`].
//! - **§5.4 enable sequence** (P25-R5): `IrEnable` walks
//!   IRTA-write → GCMD.SIRTP → GSTS.IRTPS poll → GCMD.IRE → GSTS.IRES
//!   poll, refusing to start when the cached ECAP.IR bit is clear
//!   (fail closed — the §5.1 attach gate stays shut on such a unit).
//!   GCMD is a *desired-state* register (QEMU reads it as 0 and clears
//!   every bit not carried in a write), so the machine accumulates the
//!   committed mask and hands it back via [`IrEnable::gcmd_mask`].
//!
//! # DQ-25-8 — MSI/MSI-X message-address policy (documented minimum)
//!
//! The §5.1 attach gate needs only: IR enabled on the unit AND the
//! device's source-id IRTE present+SID-bound. The delivery payload is
//! parked at attach time ([`IRTE_ATTACH_VECTOR`]/[`IRTE_ATTACH_DEST`],
//! fixed delivery, edge trigger, physical destination, `SVT=ALL`,
//! `SQ=FULL`): an assigned device's MSI/MSI-X cannot fire remappable
//! requests until the VMM writes an *IR-indexed* message address
//! (`intel_encoding::encode_remappable_msi_address`), which is the
//! MSI-config lane's job (§5.3). **Compatibility-format MSI is not
//! permitted for assigned devices** — `GCMD.CFI` stays clear, so a
//! compat-format request faults instead of delivering unverified. The
//! §5.2 G3 fixed-window exception is unchanged: host-inventory virtio
//! devices are not attach subjects and keep untranslated MSI.

use super::intel_encoding::{
    GCMD_IRE, GCMD_SIRTP, GSTS_IRES, GSTS_IRTPS, irta_entry_count,
};

/// Largest IRTA size field this phase encodes: S=10 selects 2048 IRTE
/// slots (a 32 KiB table). Source-ids beyond the table cannot be entered
/// and fail closed at the §5.1 gate.
pub const IR_TABLE_MAX_SIZE_SEL: u8 = 10;

/// Source-id ceiling a whole-segment (`include_all`) unit covers with
/// the size bound above.
pub const IR_TABLE_MAX_SID: u16 = (irta_entry_count(IR_TABLE_MAX_SIZE_SEL) - 1) as u16;

/// Bytes per interrupt-remapping table entry.
pub const IRTE_BYTES: u32 = 16;

/// Parked vector written into attach-time IRTEs (see module docs): the
/// payload is provisional — the MSI-config lane replaces it with the
/// guest-bound vector when the remappable-format message address is
/// written. Chosen in the lowest-priority band, above the kernel's
/// 250–252 IPI vectors and below the APIC spurious vector 0xFF.
pub const IRTE_ATTACH_VECTOR: u8 = 0xFD;

/// Parked destination: physical mode, the bootstrap processor.
pub const IRTE_ATTACH_DEST: u32 = 0;

/// Smallest legal IRTA size field covering `max_source_id` (inclusive) —
/// the table must hold index `max_source_id` under direct-mapped
/// indexing, i.e. `entries > max_source_id`. `None` when no encodable
/// table covers it (fail closed).
pub const fn ir_table_size_sel(max_source_id: u16) -> Option<u8> {
    if max_source_id > IR_TABLE_MAX_SID {
        return None;
    }
    let mut sel = 0u8;
    while irta_entry_count(sel) <= max_source_id as u32 {
        sel += 1;
        if sel > IR_TABLE_MAX_SIZE_SEL {
            return None;
        }
    }
    Some(sel)
}

/// PMM buddy order covering `entries` IRTE slots (`entries * 16` bytes).
/// Sub-page tables still take one page.
pub const fn ir_table_order(size_sel: u8) -> usize {
    // entries = 2^(sel+1); bytes = 2^(sel+5); pages = 2^(sel-7).
    size_sel.saturating_sub(7) as usize
}

/// Direct-mapped IRTE index for `source_id`: the index IS the source-id.
/// `None` when the table has no slot for it — callers fail closed.
pub const fn irte_index(source_id: u16, entries: u32) -> Option<u32> {
    if (source_id as u32) < entries {
        Some(source_id as u32)
    } else {
        None
    }
}

/// Byte offset of IRTE slot `index` from the table base.
pub const fn irte_offset(index: u32) -> u64 {
    index as u64 * IRTE_BYTES as u64
}

/// A-36-2 / DQ-36-4(a): the kernel-owned MSI/MSI-X IRTE band — the
/// free tail of the direct-mapped table above the largest source-id
/// the unit can be asked to verify (`base = max_sid + 1` at enable,
/// capped at 64 slots by the bitmap width). The attach-time sid-indexed
/// parked entries are never in the band: `alloc`/`free` only move
/// indices `>= base`, so an authored entry can never overwrite the
/// `program_device_irte` park (P36-R3).
///
/// Allocation is top-down — `alloc` takes the highest free index — so
/// the band is a free-list, and a whole-segment (`include_all`) unit
/// gets an empty band by construction (`base` lands past the table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IrteBand {
    /// First allocatable index.
    base: u32,
    /// Bit `i` set = index `base + i` free.
    free_map: u64,
    /// Live band slots: `min(entries - base, 64)`.
    capacity: u32,
    /// a-class2-corr (F-CLASS-2-2): each slot's owner tag — a
    /// mint-time generation (`stamp_seq`) the route it rode on
    /// carries. `alloc` stamps it, `free` clears it, `owner` reports
    /// it while allocated — the ISR-side quiesce re-checks it under
    /// SMOKE_MANAGER so a teardown+rebind landing in the
    /// registry-drop→write window can never have its fresh IRTE's
    /// present bit clobbered by the evicted route's write (a
    /// vector-keyed tag could alias: teardown frees the vector in
    /// the same window, so a rebind can re-mint it on this slot).
    owner: [u64; 64],
    /// Monotonic per-band mint counter — the owner tag for the next
    /// `alloc` (starts at 1; `0` is the unowned sentinel).
    /// class2-r2 (R-CLASS2-CORR-1-4): the counter SATURATES, it does
    /// not wrap — `saturating_add` pins it at `u64::MAX`, and
    /// `alloc_stamped` refuses (None) at the ceiling rather than mint
    /// a tag that could alias a live slot's. 2^64 mints on one band is
    /// unreachable in this system's lifetime regardless.
    stamp_seq: u64,
}

impl IrteBand {
    /// No band — the IR-absent/include-all shape: every `alloc` fails.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            base: 0,
            free_map: 0,
            capacity: 0,
            owner: [0; 64],
            stamp_seq: 1,
        }
    }

    /// Band over `[base, entries)` clamped to 64 slots. `base >=
    /// entries` (an include_all unit's tail) produces the empty band.
    #[must_use]
    pub const fn new(base: u32, entries: u32) -> Self {
        let capacity = if entries > base {
            let room = entries - base;
            if room > 64 {
                64
            } else {
                room
            }
        } else {
            0
        };
        let free_map = if capacity >= 64 {
            u64::MAX
        } else {
            (1u64 << capacity) - 1
        };
        Self {
            base,
            free_map,
            capacity,
            owner: [0; 64],
            stamp_seq: 1,
        }
    }

    /// Live band slots (`0` on an IR-absent or include-all unit).
    #[must_use]
    pub const fn capacity(&self) -> u32 {
        self.capacity
    }

    /// Free slots still in the band.
    #[must_use]
    pub const fn remaining(&self) -> u32 {
        self.free_map.count_ones()
    }

    /// Whether `index` is a band slot (regardless of its free state).
    #[must_use]
    pub const fn contains(&self, index: u32) -> bool {
        index >= self.base && index < self.base + self.capacity
    }

    /// Whether `index` is a band slot currently allocated.
    #[must_use]
    pub fn is_allocated(&self, index: u32) -> bool {
        self.contains(index) && (self.free_map & (1 << (index - self.base))) == 0
    }

    /// Top-down allocation: the highest free index. `None` on an
    /// exhausted or empty band.
    pub fn alloc(&mut self) -> Option<u32> {
        self.alloc_stamped().map(|(index, _)| index)
    }

    /// a-class2-corr (F-CLASS-2-2): `alloc` + the mint's owner tag —
    /// a per-band generation the caller records on the route it
    /// mints. `free` clears the tag and `owner` reports it while the
    /// slot stays allocated, so a stale route's claim can never be
    /// satisfied by a re-mint.
    /// class2-r2 (R-CLASS2-CORR-1-4): the generation refuses at the
    /// `u64::MAX` ceiling (the band reports `CapacityFull`-shaped
    /// exhaustion) rather than stamp a tag that could alias a live
    /// slot's — saturation would pin every later mint at MAX.
    pub fn alloc_stamped(&mut self) -> Option<(u32, u64)> {
        if self.free_map == 0 {
            return None;
        }
        if self.stamp_seq == u64::MAX {
            return None;
        }
        let bit = 63 - self.free_map.leading_zeros();
        self.free_map &= !(1u64 << bit);
        let stamp = self.stamp_seq;
        self.stamp_seq = self.stamp_seq.saturating_add(1);
        self.owner[bit as usize] = stamp;
        Some((self.base + bit, stamp))
    }

    /// a-class2-corr (F-CLASS-2-2): the slot's owner tag — `Some`
    /// only while `index` stays allocated, `None` once `free`d (the
    /// tag clears in the same move, so a rebind can never satisfy
    /// the stale route's claim).
    #[must_use]
    pub fn owner(&self, index: u32) -> Option<u64> {
        if self.is_allocated(index) {
            Some(self.owner[(index - self.base) as usize])
        } else {
            None
        }
    }

    /// Return `index` to the free list (idempotent for in-band indices;
    /// an out-of-band index — e.g. the sid-direct park — is ignored).
    /// The owner tag clears with the allocation bit.
    pub fn free(&mut self, index: u32) {
        if self.contains(index) {
            self.free_map |= 1 << (index - self.base);
            self.owner[(index - self.base) as usize] = 0;
        }
    }
}

/// The register surface the §5.4 sequence needs — one IRTA write, GCMD
/// writes (desired-state semantics), GSTS polls. `intel_vtd::VtdRegs`
/// implements this against MMIO; host tests drive it with synthetic
/// registers to pin the ordering.
pub trait IrRegs {
    /// Write the IRTA register (table base + size + EIME).
    fn write_irta(&mut self, value: u64);
    /// Write GCMD — *desired-state*: every committed control bit must be
    /// carried in `value` (QEMU reads GCMD as 0 and drops unwritten bits).
    fn write_gcmd(&mut self, value: u32);
    /// Read GSTS for status polling.
    fn read_gsts(&mut self) -> u32;
}

/// Where the §5.4 sequence failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IrEnableError {
    /// ECAP.IR was clear — the precondition is absent; no register was
    /// written. Fail closed.
    InterruptRemapAbsent,
    /// GSTS.IRTPS did not latch within the poll bound after GCMD.SIRTP.
    SirtpTimeout,
    /// GSTS.IRES did not latch within the poll bound after GCMD.IRE.
    IreTimeout,
}

/// The machine's current position in the §5.4 sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IrEnableStage {
    /// Program the IR table base (IRTA).
    WriteIrta,
    /// Commit the table pointer (GCMD.SIRTP).
    IssueSirtp,
    /// Poll GSTS.IRTPS.
    PollIrtps,
    /// Enable interrupt remapping (GCMD.IRE) — only after the table
    /// pointer is latched valid (§5.4 step 4 ordering).
    IssueIre,
    /// Poll GSTS.IRES.
    PollIres,
    /// Terminal: IR is enabled on the unit.
    Enabled,
    /// Terminal: a poll timed out — the unit stays IR-absent.
    Failed,
}

/// §5.4 state machine: one instance per unit-enable attempt. Create via
/// [`IrEnable::begin`], drive via [`IrEnable::step`]/[`IrEnable::run`].
#[derive(Debug)]
pub struct IrEnable {
    irta: u64,
    /// Accumulated GCMD desired-state mask — begins at the caller's
    /// already-committed bits (GCMD.SRTP after the root-table install).
    gcmd: u32,
    stage: IrEnableStage,
    polls_left: usize,
    poll_limit: usize,
    error: Option<IrEnableError>,
}

impl IrEnable {
    /// §5.4 step 1: `ir_supported` is the cached ECAP.IR bit — clear
    /// fails closed with [`IrEnableError::InterruptRemapAbsent`] before
    /// any register write. `irta` is `encode_irta` output for an already
    /// allocated+zeroed table; `gcmd_base` carries the committed GCMD
    /// bits so the writes preserve them (desired-state register).
    pub fn begin(
        ir_supported: bool,
        irta: u64,
        gcmd_base: u32,
        poll_limit: usize,
    ) -> Result<Self, IrEnableError> {
        if !ir_supported {
            return Err(IrEnableError::InterruptRemapAbsent);
        }
        Ok(Self {
            irta,
            gcmd: gcmd_base,
            stage: IrEnableStage::WriteIrta,
            polls_left: 0,
            poll_limit,
            error: None,
        })
    }

    /// GCMD mask the caller must carry into its subsequent writes once
    /// enabled (desired-state register — dropping SIRTP/IRE undoes them).
    pub const fn gcmd_mask(&self) -> u32 {
        self.gcmd
    }

    /// Current stage.
    pub const fn stage(&self) -> IrEnableStage {
        self.stage
    }

    /// The recorded failure, when `stage() == Failed`.
    pub const fn error(&self) -> Option<IrEnableError> {
        self.error
    }

    /// Drive one stage transition and return the resulting stage.
    pub fn step(&mut self, regs: &mut impl IrRegs) -> IrEnableStage {
        match self.stage {
            IrEnableStage::WriteIrta => {
                regs.write_irta(self.irta);
                self.stage = IrEnableStage::IssueSirtp;
            }
            IrEnableStage::IssueSirtp => {
                self.gcmd |= GCMD_SIRTP;
                regs.write_gcmd(self.gcmd);
                self.polls_left = self.poll_limit;
                self.stage = IrEnableStage::PollIrtps;
            }
            IrEnableStage::PollIrtps => {
                if regs.read_gsts() & GSTS_IRTPS != 0 {
                    self.stage = IrEnableStage::IssueIre;
                } else if self.polls_left == 0 {
                    self.error = Some(IrEnableError::SirtpTimeout);
                    self.stage = IrEnableStage::Failed;
                } else {
                    self.polls_left -= 1;
                }
            }
            IrEnableStage::IssueIre => {
                self.gcmd |= GCMD_IRE;
                regs.write_gcmd(self.gcmd);
                self.polls_left = self.poll_limit;
                self.stage = IrEnableStage::PollIres;
            }
            IrEnableStage::PollIres => {
                if regs.read_gsts() & GSTS_IRES != 0 {
                    self.stage = IrEnableStage::Enabled;
                } else if self.polls_left == 0 {
                    self.error = Some(IrEnableError::IreTimeout);
                    self.stage = IrEnableStage::Failed;
                } else {
                    self.polls_left -= 1;
                }
            }
            IrEnableStage::Enabled | IrEnableStage::Failed => {}
        }
        self.stage
    }

    /// Drive to a terminal stage. `Err` names the failed leg; a failed
    /// unit is IR-absent — the §5.1 gate stays closed on it.
    pub fn run(&mut self, regs: &mut impl IrRegs) -> Result<(), IrEnableError> {
        loop {
            match self.step(regs) {
                IrEnableStage::Enabled => return Ok(()),
                IrEnableStage::Failed => {
                    return Err(self.error.unwrap_or(IrEnableError::IreTimeout));
                }
                _ => {}
            }
        }
    }
}

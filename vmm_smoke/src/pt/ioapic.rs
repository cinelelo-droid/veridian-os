//! The RAM-backed IOAPIC model (P32-R6).
//!
//! The guest sees a 24-pin IOAPIC at `0xFEC0_0000`; the page is guest
//! RAM — no decoder, `Npf` faults carry no data — so the page holds
//! the indirect register file laid **flat**: register index `i` at
//! byte offset `i * 4`. Pin `n`'s redirection entry lives at the
//! architectural indices (`0x10 + 2n` lo, `0x11 + 2n` hi) → offsets
//! `0x40 + 8n` / `0x44 + 8n`. The architectural IOREGSEL/`IOWIN` cell
//! offsets (`0x00`/`0x10`) coincide with indices 0 and 4 — guest
//! select+window writes land there as inert scratch. See `mod.rs` for
//! why the flat layout is the only self-consistent reading.
//!
//! The model caches **nothing** page-derived: every `notify`/`eoi`
//! re-decodes the RTE from the page image — the P31-R3 MSI-X technique
//! verbatim. What the model owns is the *in-flight* state (`irr` — the
//! remote-IRR set a real IOAPIC tracks internally): guest writes to
//! the page's RTE remote-IRR bit are observed but never authoritative
//! (R-LDD-6 — the guest may not clear delivery state by editing its
//! RAM).
//!
//! The chain: claimed `Interrupt` singleton `INTERRUPT_BIND` → the
//! notification fires `notify` → `VM_INJECT_INTERRUPT(RTE vector)` →
//! guest EOI (x2APIC `0x80B` exit) calls `eoi` → `IRQ_ACK` re-arms the
//! line. Level-triggered: no re-inject while a line is in-flight; a
//! pre-EOI notify coalesces.
//!
//! 36.5 (A-36-3) authored-trigger semantics: the trigger mode the RTE
//! carries is the authored one, so `notify` now keys on it — a
//! **masked level** assert latches `pend` (the line stays asserted;
//! the next unmasked notify delivers it), while a **masked edge**
//! assert drops (n-32-1 verbatim). A stale `pend` — the RTE went edge
//! or re-routed while masked — is dropped, never delivered.

#![forbid(unsafe_code)]

use super::PtDoor;

/// Pins on the modeled IOAPIC.
pub const PIN_COUNT: u8 = 24;
/// The mapped page's size.
pub const PAGE_BYTES: usize = 0x1000;

/// Architectural IOREGSEL cell offset (inert scratch — see `mod.rs`).
pub const REGSEL_OFF: usize = 0x00;
/// Architectural IOWIN cell offset (inert scratch).
pub const IOWIN_OFF: usize = 0x10;
/// First redirection-table indirect index.
pub const RDT_BASE: u8 = 0x10;

/// Indirect index `i` lives at byte offset `i * 4`.
const fn reg_off(idx: u8) -> usize {
    idx as usize * 4
}

/// Pin `n`'s RTE lo/hi byte offsets in the flat image.
pub const fn rte_off(pin: u8) -> (usize, usize) {
    (
        reg_off(RDT_BASE + 2 * pin),
        reg_off(RDT_BASE + 2 * pin + 1),
    )
}

/// Delivery-mode field encodings (RTE lo bits 10:8).
pub const DELIVERY_FIXED: u8 = 0b000;

/// RTE field decode — the model's reconstruction of one redirection
/// entry from the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rte {
    /// IDT vector (bits 7:0).
    pub vector: u8,
    /// Delivery mode (bits 10:8) — only [`DELIVERY_FIXED`] is routed.
    pub delivery: u8,
    /// Destination mode (bit 11) — `true` = logical.
    pub logical_dest: bool,
    /// Polarity (bit 13) — `true` = active-low.
    pub active_low: bool,
    /// Remote IRR as the page carries it (bit 14) — observed, never
    /// authoritative: the model tracks in-flight lines itself.
    pub remote_irr: bool,
    /// Trigger mode (bit 15) — `true` = level.
    pub level: bool,
    /// Interrupt masked (bit 16).
    pub masked: bool,
    /// Destination (hi bits 31:24): APIC id (physical) or logical
    /// destination field.
    pub dest: u8,
}

/// Decode pin `n`'s RTE from the page image — `None` on a short page.
#[must_use]
pub fn rte(page: &[u8], pin: u8) -> Option<Rte> {
    if pin >= PIN_COUNT || page.len() < PAGE_BYTES {
        return None;
    }
    let (lo_off, hi_off) = rte_off(pin);
    let lo = u32::from_le_bytes(page[lo_off..lo_off + 4].try_into().unwrap_or([0; 4]));
    let hi = u32::from_le_bytes(page[hi_off..hi_off + 4].try_into().unwrap_or([0; 4]));
    Some(Rte {
        vector: lo as u8,
        delivery: ((lo >> 8) & 0x07) as u8,
        logical_dest: lo & (1 << 11) != 0,
        active_low: lo & (1 << 13) != 0,
        remote_irr: lo & (1 << 14) != 0,
        level: lo & (1 << 15) != 0,
        masked: lo & (1 << 16) != 0,
        dest: (hi >> 24) as u8,
    })
}

/// Write a fully-formed RTE pair into the page image — the *guest's*
/// programming surface (used by pins and by the K-phase payload alike;
/// the model itself never writes the page).
pub fn program_rte(page: &mut [u8], pin: u8, lo: u32, hi: u32) -> Result<(), InjectError> {
    if pin >= PIN_COUNT || page.len() < PAGE_BYTES {
        return Err(InjectError::ShortPage);
    }
    let (lo_off, hi_off) = rte_off(pin);
    page[lo_off..lo_off + 4].copy_from_slice(&lo.to_le_bytes());
    page[hi_off..hi_off + 4].copy_from_slice(&hi.to_le_bytes());
    Ok(())
}

/// What `notify` decided — the pin evidence surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotifyOutcome {
    /// Delivered: `VM_INJECT_INTERRUPT(vector)` was issued.
    Injected { pin: u8, vector: u8 },
    /// The pin's RTE is masked — the assertion is dropped (the device
    /// keeps its line asserted; a later unmask re-notifies).
    Masked { pin: u8 },
    /// A level line already in flight — the notification coalesced
    /// (no re-inject until guest EOI + `IRQ_ACK`).
    Coalesced { pin: u8 },
    /// Non-fixed delivery mode — the model routes Fixed only.
    UnsupportedDelivery { pin: u8, mode: u8 },
    /// Logical destination mode — only physical APIC-id dests are
    /// modeled (single-vCPU guests).
    LogicalDest { pin: u8, dest: u8 },
    /// A vector below `0x10` would collide with CPU exception entries
    /// — refused, not injected.
    BogusVector { pin: u8, vector: u8 },
    /// `notify` before [`IoApic::bind`].
    Unbound,
}

/// What `eoi` decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EoiOutcome {
    /// Pins cleared and the singleton re-armed via `IRQ_ACK`; `mask`
    /// is the bitmask of pins whose in-flight bit was cleared.
    Acked { pins: u32 },
    /// No in-flight pin's current vector matched — nothing acked
    /// (EOI of a stale/spurious vector; the device line stays
    /// in-flight).
    NoMatch { vector: u8 },
    /// `eoi` before [`IoApic::bind`].
    Unbound,
}

/// Chain errors — typed, door codes carried verbatim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InjectError {
    /// The bound GSI/pin is outside the 24-pin table.
    LineOutOfRange { pin: u8 },
    /// Page image shorter than [`PAGE_BYTES`].
    ShortPage,
    /// A door call refused — code verbatim.
    Door { code: u64 },
}

impl core::fmt::Display for InjectError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::LineOutOfRange { .. } => write!(f, "GSI outside the 24-pin table"),
            Self::ShortPage => write!(f, "IOAPIC page image too short"),
            Self::Door { .. } => write!(f, "interrupt chain door refused"),
        }
    }
}

impl super::PtError for InjectError {}

/// The model: one bound Interrupt singleton + the in-flight set.
pub struct IoApic {
    /// The claim's Interrupt cptr (bind target).
    irq_cptr: u64,
    /// The ISA/GSI line → pin (identity mapping).
    pin: u8,
    /// Whether `INTERRUPT_BIND` has been issued.
    bound: bool,
    /// In-flight level lines — the model's authoritative remote-IRR
    /// (bit `p` set = pin `p` delivered, awaiting EOI).
    irr: u32,
    /// Masked level asserts awaiting delivery (36.5 / A-36-3 authored
    /// semantics): bit `p` set = the device asserts pin `p` and the RTE
    /// was masked — the assertion is latched, not dropped (level lines
    /// self-heal on re-assert; n-32-1). An edge-triggered masked assert
    /// drops instead — nothing latched, matching observed behavior.
    pend: u32,
}

impl IoApic {
    /// An unbound model — `notify`/`eoi` report `Unbound` until
    /// [`Self::bind`] runs.
    #[must_use]
    pub fn new() -> Self {
        Self {
            irq_cptr: 0,
            pin: 0,
            bound: false,
            irr: 0,
            pend: 0,
        }
    }

    /// `INTERRUPT_BIND` the claimed singleton to the control thread's
    /// notification. `line` is the declared GSI — the identity pin.
    pub fn bind(
        &mut self,
        door: &mut impl PtDoor,
        irq_cptr: u64,
        line: u16,
        notification: u64,
        badge: u64,
    ) -> Result<(), InjectError> {
        if line >= u16::from(PIN_COUNT) {
            return Err(InjectError::LineOutOfRange { pin: line as u8 });
        }
        door.interrupt_bind(irq_cptr, notification, badge)
            .map_err(|code| InjectError::Door { code })?;
        self.irq_cptr = irq_cptr;
        self.pin = line as u8;
        self.bound = true;
        self.irr = 0;
        self.pend = 0;
        Ok(())
    }

    /// In-flight level lines (model-owned remote-IRR).
    #[must_use]
    pub fn in_flight(&self) -> u32 {
        self.irr
    }

    /// Masked level asserts latched for delivery (36.5 / A-36-3) —
    /// the authored level line's pending bit the verdict legs print.
    #[must_use]
    pub fn pending(&self) -> u32 {
        self.pend
    }

    /// The bound pin (valid after `bind`).
    #[must_use]
    pub fn bound_pin(&self) -> u8 {
        self.pin
    }

    /// A device interrupt assertion: re-decode the pin's RTE from the
    /// page, then deliver or refuse by the decoded state.
    ///
    /// Decision order: bound → in-flight → masked → delivery →
    /// dest-mode → vector sanity → inject. A level line sets its
    /// in-flight bit on delivery; edge lines inject per notify.
    /// 36.5 (A-36-3): the masked arm keys on the authored trigger —
    /// level latches `pend` (the assertion survives masking), edge
    /// drops (n-32-1 verbatim).
    pub fn notify(
        &mut self,
        door: &mut impl PtDoor,
        page: &[u8],
    ) -> Result<NotifyOutcome, InjectError> {
        if !self.bound {
            return Ok(NotifyOutcome::Unbound);
        }
        let pin = self.pin;
        let Some(rte) = rte(page, pin) else {
            return Err(InjectError::ShortPage);
        };
        if self.irr & (1 << pin) != 0 {
            return Ok(NotifyOutcome::Coalesced { pin });
        }
        if rte.masked {
            if rte.level {
                // Level line asserted while masked: the device holds
                // the line — latch it pending so the next unmasked
                // notify delivers the assertion (not a fresh edge).
                self.pend |= 1 << pin;
            }
            // Edge line asserted while masked: dropped — n-32-1's
            // masked-edge convention, now the authored-edge arm.
            return Ok(NotifyOutcome::Masked { pin });
        }
        if rte.delivery != DELIVERY_FIXED {
            return Ok(NotifyOutcome::UnsupportedDelivery {
                pin,
                mode: rte.delivery,
            });
        }
        if rte.logical_dest {
            return Ok(NotifyOutcome::LogicalDest {
                pin,
                dest: rte.dest,
            });
        }
        if rte.vector < 0x10 {
            return Ok(NotifyOutcome::BogusVector {
                pin,
                vector: rte.vector,
            });
        }
        door.vm_inject(rte.vector)
            .map_err(|code| InjectError::Door { code })?;
        // A pended level assert is consumed by this delivery; a stale
        // pend (the RTE went edge or re-routed while masked) drops
        // silently — it must never deliver as an edge assertion.
        self.pend &= !(1 << pin);
        if rte.level {
            self.irr |= 1 << pin;
        }
        Ok(NotifyOutcome::Injected {
            pin,
            vector: rte.vector,
        })
    }

    /// Guest EOI — the x2APIC `0x80B` exit hands us the vector. Every
    /// in-flight pin re-decodes its RTE *now* (the RTE may have been
    /// re-programmed between inject and EOI — the match is against the
    /// current vector, the DQ-32-1 lag made explicit); matching pins
    /// clear their in-flight bit and the singleton is re-armed with
    /// `IRQ_ACK`.
    pub fn eoi(
        &mut self,
        door: &mut impl PtDoor,
        page: &[u8],
        vector: u8,
    ) -> Result<EoiOutcome, InjectError> {
        if !self.bound {
            return Ok(EoiOutcome::Unbound);
        }
        if page.len() < PAGE_BYTES {
            return Err(InjectError::ShortPage);
        }
        let mut cleared = 0u32;
        for pin in 0..PIN_COUNT {
            if self.irr & (1 << pin) == 0 {
                continue;
            }
            let Some(rte) = rte(page, pin) else {
                return Err(InjectError::ShortPage);
            };
            if rte.vector == vector {
                self.irr &= !(1 << pin);
                cleared |= 1 << pin;
            }
        }
        if cleared == 0 {
            return Ok(EoiOutcome::NoMatch { vector });
        }
        door.irq_ack(self.irq_cptr)
            .map_err(|code| InjectError::Door { code })?;
        Ok(EoiOutcome::Acked { pins: cleared })
    }
}

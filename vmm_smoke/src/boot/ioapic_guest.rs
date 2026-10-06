//! Guest-visible IO-APIC at `0xFEC0_0000` for the linux_leg carrier
//! (w11-hpet-ioapic). Distinct from `pt/ioapic.rs`: that model is a
//! flat RAM image whose index==offset layout exists only because the
//! harness pokes it directly -- a real guest programs the part through
//! the IOREGSEL/IOWIN indirection, so this model carries the indirect
//! register file (ID/VER/ARBID + a 24-entry REDTBL) and serves the
//! two architectural MMIO registers.
//!
//! Interrupt semantics (see the ADR): Fixed delivery, physical dest
//! only -- an unmasked assert injects the RTE vector once per edge;
//! level-triggered lines model IRR (re-assert coalesces) and pend
//! (masked asserts latch, delivered on unmask through the same
//! filters an assert applies). EOI is w10's scope -- IRR never
//! clears guest-side, so a level line delivers once per unmask
//! window. Non-Fixed/logical/sub-0x10 vectors are named outcome
//! variants, not injected.
//!
//! Pure `no_std` model: the leg binds the outcomes to
//! `vm_inject_interrupt`; host tests drive the registers directly.

/// Architectural MMIO registers inside the part's window.
pub const IOREGSEL_OFF: u64 = 0x00;
pub const IOWIN_OFF: u64 = 0x10;
/// x2APIC-era EOI register -- present only when VER >= 0x20.
pub const EOIR_OFF: u64 = 0x40;

pub const IOAPIC_GPA: u64 = 0xFEC0_0000;
pub const IOAPIC_WINDOW: u64 = 0x1000;
/// 24 redirection entries -- the 82489DX-class pin count QEMU
/// advertises and the number the emitted MADT ISO records assume.
pub const PIN_COUNT: u8 = 24;

/// Indirect register indices.
pub const REG_ID: u8 = 0x00;
pub const REG_VER: u8 = 0x01;
pub const REG_ARB: u8 = 0x02;
pub const REG_RED_LO: u8 = 0x10;
pub const REG_RED_HI: u8 = 0x11;

/// VER[15:0] = 0x11 (82489DX class -- no EOIR), VER[23:16] = 23
/// (max redirection index; PIN_COUNT - 1).
pub const IOAPIC_VER: u32 = (23 << 16) | 0x11;

// REDTBL qword field masks (bit positions match the architectural
// redirection entry: low dword bits 0-31, high dword dest fields).
const RTE_VECTOR: u64 = 0xFF;
const RTE_DELIVERY: u64 = 0x7 << 8;
const RTE_DEST_LOGICAL: u64 = 1 << 11;
const RTE_DELIV_STATUS: u64 = 1 << 12; // RO
const RTE_ACTIVE_LOW: u64 = 1 << 13;
const RTE_REMOTE_IRR: u64 = 1 << 14; // RO (level mode)
const RTE_LEVEL: u64 = 1 << 15;
const RTE_MASKED: u64 = 1 << 16;
/// Writable window in the low dword -- RO bits (deliv-status,
/// remote-IRR) are dropped on write.
const RTE_LO_WRITABLE: u64 = !(RTE_DELIV_STATUS | RTE_REMOTE_IRR) & 0xFFFF_FFFF;

const DELIVERY_FIXED: u64 = 0;

/// Decoded view of one redirection entry -- the leg reads `vector`,
/// `level`, `masked`, `dest`, `logical` for its inject path.
#[derive(Debug, Clone, Copy)]
pub struct Rte {
    pub vector: u8,
    pub delivery: u8,
    pub logical_dest: bool,
    pub active_low: bool,
    pub level: bool,
    pub masked: bool,
    pub dest: u8,
}

/// Result of an assert / write that may imply an injection; the leg
/// turns `Inject`/`DeliverNow` into a `vm_inject_interrupt` call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoOutcome {
    /// Inject `vector` for `pin` now.
    Inject { pin: u8, vector: u8 },
    /// Level line re-asserted while IRR set -- delivered already.
    Coalesced { pin: u8 },
    /// Edge assert on a masked pin -- dropped like hardware does.
    MaskedDrop { pin: u8 },
    /// Level assert on a masked pin -- latched, fires on unmask.
    PendLatch { pin: u8 },
    /// An unmasking REDTBL write met a pending level assert.
    DeliverNow { pin: u8, vector: u8 },
    /// Delivery mode other than Fixed -- logged bound, no inject.
    UnsupportedDelivery { pin: u8, mode: u8 },
    /// Logical destination mode -- physical-only model bound.
    LogicalDest { pin: u8 },
    /// Vector below the architectural 0x10 floor.
    BogusVector { pin: u8, vector: u8 },
    /// Pin out of range / access to a dead line.
    OutOfRange { pin: u8 },
}

/// The register file: IOREGSEL latch, ID, the 24-entry REDTBL, plus
/// the bookkeeping (`irr` level in-flight, `pend` masked latch,
/// `out` resolved-but-undelivered injects -- the LAPIC-IRR analog,
/// drained by the leg under its RFLAGS.IF gate) and a delivery
/// census the leg surfaces in its own log line.
pub struct IoApic {
    regsel: u8,
    id: u32,
    redtbl: [u64; PIN_COUNT as usize],
    irr: u32,
    pend: u32,
    out: u32,
    // Accepted requests keep their vector even if the guest rewrites RTE.
    out_vectors: [u8; PIN_COUNT as usize],
    // F-IRQ-6: the physical line state -- a still-asserted level input
    // retriggers at EOI, a deasserted one stays retired.
    asserted: u32,
    asserts: u64,
    delivered: u64,
    last: (u8, u8),
}

impl IoApic {
    /// Power-on state: every RTE masked, vector zeroed, id = 0.
    pub const fn new() -> Self {
        IoApic {
            regsel: 0,
            id: 0,
            redtbl: [RTE_MASKED; PIN_COUNT as usize],
            irr: 0,
            pend: 0,
            out: 0,
            out_vectors: [0; PIN_COUNT as usize],
            asserted: 0,
            asserts: 0,
            delivered: 0,
            last: (0, 0),
        }
    }

    /// Census: line raises the part saw (`assert_line` calls
    /// whose pin was in range -- the device-side half of the
    /// line-raise -> resolve -> door chain the w16 census prints).
    pub fn asserts(&self) -> u64 {
        self.asserts
    }
    /// Census: how many interrupts this part has handed the door.
    pub fn delivered(&self) -> u64 {
        self.delivered
    }
    /// Census: resolved injects still latched for delivery.
    pub fn pending_out(&self) -> u32 {
        self.out
    }
    /// Census: masked level asserts still latched for unmask.
    pub fn pend_bits(&self) -> u32 {
        self.pend
    }
    /// Census: level deliveries still in IRR (never EOI-cleared).
    pub fn irr_bits(&self) -> u32 {
        self.irr
    }
    /// Census: last (pin, vector) handed out.
    pub fn last_delivery(&self) -> (u8, u8) {
        self.last
    }
    /// Raw REDTBL read-back for the leg's census prints.
    pub fn rte(&self, pin: u8) -> u64 {
        if pin < PIN_COUNT {
            self.redtbl[pin as usize]
        } else {
            0
        }
    }

    pub fn decode_rte(pin: u8, qword: u64) -> Rte {
        let _ = pin;
        Rte {
            vector: (qword & RTE_VECTOR) as u8,
            delivery: ((qword & RTE_DELIVERY) >> 8) as u8,
            logical_dest: qword & RTE_DEST_LOGICAL != 0,
            active_low: qword & RTE_ACTIVE_LOW != 0,
            level: qword & RTE_LEVEL != 0,
            masked: qword & RTE_MASKED != 0,
            dest: (qword >> 56) as u8,
        }
    }

    /// MMIO read -- only IOREGSEL/IOWIN are architectural; every other
    /// offset reads 0 (EOIR absent at VER 0x11).
    pub fn mmio_read(&self, off: u64, size: u8) -> u64 {
        let _ = size;
        match off {
            IOREGSEL_OFF => self.regsel as u64,
            IOWIN_OFF => self.indirect_read(self.regsel) as u64,
            _ => 0,
        }
    }

    /// MMIO write; returns the outcome when the write itself implies
    /// a delivery (unmask meeting a pending level assert).
    pub fn mmio_write(&mut self, off: u64, value: u64, size: u8) -> Option<IoOutcome> {
        self.apply_eoi();
        match off {
            IOREGSEL_OFF => {
                self.regsel = (value & 0xFF) as u8;
                None
            }
            IOWIN_OFF => self.indirect_write(self.regsel, value as u32),
            _ => {
                let _ = size;
                None
            }
        }
    }

    fn indirect_read(&self, reg: u8) -> u32 {
        match reg {
            REG_ID => self.id,
            REG_VER => IOAPIC_VER,
            REG_ARB => self.id,
            r if (REG_RED_LO..REG_RED_LO + 2 * PIN_COUNT).contains(&r) => {
                let idx = ((r - REG_RED_LO) >> 1) as usize;
                let rte = self.redtbl[idx];
                let mut lo = (rte & 0xFFFF_FFFF) as u32;
                // Reflect in-flight level state in remote-IRR for the
                // guest's sanity read-backs.
                if rte & RTE_LEVEL != 0 && self.irr & (1 << idx) != 0 {
                    lo |= RTE_REMOTE_IRR as u32;
                }
                if r & 1 == 0 {
                    lo
                } else {
                    (rte >> 32) as u32
                }
            }
            _ => 0,
        }
    }

    fn indirect_write(&mut self, reg: u8, value: u32) -> Option<IoOutcome> {
        match reg {
            REG_ID => {
                self.id = (self.id & !0x0F00_0000) | (value & 0x0F00_0000);
                None
            }
            r if (REG_RED_LO..REG_RED_LO + 2 * PIN_COUNT).contains(&r) => {
                let pin = (r - REG_RED_LO) >> 1;
                let idx = pin as usize;
                let before = self.redtbl[idx];
                let after = if r & 1 == 0 {
                    // Low dword: writable window only; RO bits carried.
                    (before & !0xFFFF_FFFF)
                        | ((value as u64 & RTE_LO_WRITABLE) | (before & !RTE_LO_WRITABLE & 0xFFFF_FFFF))
                } else {
                    (before & 0xFFFF_FFFF) | ((value as u64) << 32)
                };
                self.redtbl[idx] = after;
                // Pend delivery: the low-dword write is the one that
                // can clear the mask bit. The unmask attempts the same
                // delivery filters `assert_line` enforces, in the same
                // order -- a filtered RTE keeps the pend latched and
                // yields the named outcome instead of latching `out`.
                if r & 1 == 0 {
                    let rte = Self::decode_rte(pin, after);
                    if !rte.masked && self.pend & (1 << idx) != 0 {
                        if rte.delivery != DELIVERY_FIXED as u8 {
                            return Some(IoOutcome::UnsupportedDelivery {
                                pin,
                                mode: rte.delivery,
                            });
                        }
                        if rte.logical_dest {
                            return Some(IoOutcome::LogicalDest { pin });
                        }
                        if rte.vector < 0x10 {
                            return Some(IoOutcome::BogusVector {
                                pin,
                                vector: rte.vector,
                            });
                        }
                        self.pend &= !(1 << idx);
                        if rte.level {
                            self.irr |= 1 << idx;
                        }
                        self.latch_out(pin, rte.vector);
                        self.last = (pin, rte.vector);
                        return Some(IoOutcome::DeliverNow {
                            pin,
                            vector: rte.vector,
                        });
                    }
                }
                None
            }
            _ => None,
        }
    }

    /// Assert `pin` -- the leg's device sources (HPET comparators, the
    /// W9 PIT feeder's IRQ0 line) call this; the outcome decides
    /// whether the leg issues `vm_inject_interrupt`.
    pub fn assert_line(&mut self, pin: u8) -> IoOutcome {
        self.apply_eoi();
        if pin >= PIN_COUNT {
            return IoOutcome::OutOfRange { pin };
        }
        self.asserts += 1;
        self.asserted |= 1 << pin;
        let idx = pin as usize;
        let rte = Self::decode_rte(pin, self.redtbl[idx]);
        // An in-flight level request cannot gain a second pending token
        // through a mask/assert/unmask cycle. Only EOI can retire remote IRR.
        if rte.level && self.irr & (1 << idx) != 0 {
            return IoOutcome::Coalesced { pin };
        }
        if rte.masked {
            if rte.level {
                self.pend |= 1 << idx;
                return IoOutcome::PendLatch { pin };
            }
            return IoOutcome::MaskedDrop { pin };
        }
        if rte.delivery != DELIVERY_FIXED as u8 {
            return IoOutcome::UnsupportedDelivery {
                pin,
                mode: rte.delivery,
            };
        }
        if rte.logical_dest {
            return IoOutcome::LogicalDest { pin };
        }
        if rte.vector < 0x10 {
            return IoOutcome::BogusVector {
                pin,
                vector: rte.vector,
            };
        }
        if rte.level && self.irr & (1 << idx) != 0 {
            return IoOutcome::Coalesced { pin };
        }
        if rte.level {
            self.irr |= 1 << idx;
        }
        self.latch_out(pin, rte.vector);
        self.last = (pin, rte.vector);
        IoOutcome::Inject {
            pin,
            vector: rte.vector,
        }
    }

    /// Non-consuming view of the lowest resolved inject -- the leg
    /// peeks to pick the vector and `take_pending`s only behind a
    /// committed `vm_inject_interrupt` (the consume-after-commit
    /// rule the LAPIC `peek_*` surface already carries). W15 uses
    /// it to score the parked vCPU's wake check without dropping
    /// the latched pin. F-IRQ-6: the peek applies pending bus EOIs
    /// first -- an EOI-cleared remote-IRR must not read as
    /// delivered-still-waiting.
    pub fn peek_pending(&mut self) -> Option<(u8, u8)> {
        self.apply_eoi();
        if self.out == 0 {
            return None;
        }
        let pin = self.out.trailing_zeros() as u8;
        let vector = self.out_vectors[pin as usize];
        Some((pin, vector))
    }

    /// Drain one resolved inject (lowest pin first -- no priority
    /// ordering at this bound) for the leg's `vm_inject_interrupt`
    /// door. The leg calls this only while the guest can take an
    /// external interrupt (RFLAGS.IF), so a fire that lands while
    /// IF=0 waits latched like the LAPIC IRR does. F-IRQ-6: pending
    /// bus EOIs apply first, and a taken vector entered service at
    /// its destination -- the ISR record the EOI write retires.
    pub fn take_pending(&mut self) -> Option<(u8, u8)> {
        self.apply_eoi();
        if self.out == 0 {
            return None;
        }
        let pin = self.out.trailing_zeros() as u8;
        self.out &= !(1 << pin);
        let vector = self.out_vectors[pin as usize];
        self.delivered += 1;
        super::eoi_bus::enter_service(vector);
        Some((pin, vector))
    }

    fn latch_out(&mut self, pin: u8, vector: u8) {
        // Multiple edges before delivery coalesce on the pending bit.
        // The first accepted vector owns that bit until commit.
        if self.out & (1 << pin) == 0 {
            self.out_vectors[pin as usize] = vector;
            self.out |= 1 << pin;
        }
    }

    /// The RTE's resolved delivery destination for `pin` -- the LAPIC
    /// id (vcpu table slot) a physical-dest entry names. The leg maps
    /// it to the destination vCPU's cptr for the designate-kick that
    /// isolates the `vm_inject_interrupt` commit (F-IRQ-7).
    pub fn dest_of(&self, pin: u8) -> u8 {
        Self::decode_rte(pin, self.rte(pin)).dest
    }

    /// Drop the line -- the level input's deassert arm (F-IRQ-6): an
    /// EOI landing on a quiesced input stays retired; only a
    /// still-asserted one retriggers. The masked latch is the line
    /// state, not a queued edge -- it drops with the line.
    pub fn deassert_line(&mut self, pin: u8) {
        if pin >= PIN_COUNT {
            return;
        }
        self.asserted &= !(1 << pin);
        self.pend &= !(1 << pin);
    }

    /// Apply a bus EOI broadcast (F-IRQ-6): every level pin that
    /// latched `vector` drops its remote-IRR, and a still-asserted
    /// input re-resolves through the same filters `assert_line`
    /// applies -- the architectural level retrigger. Masked entries
    /// take the `pend` latch; filtered entries stay named outcomes.
    pub fn eoi(&mut self, vector: u8) {
        for pin in 0..PIN_COUNT {
            let idx = pin as usize;
            if self.irr & (1 << idx) == 0 {
                continue;
            }
            let rte = Self::decode_rte(pin, self.redtbl[idx]);
            if !rte.level || rte.vector != vector {
                continue;
            }
            self.irr &= !(1 << idx);
            if self.asserted & (1 << idx) == 0 {
                continue;
            }
            if rte.masked {
                self.pend |= 1 << idx;
                continue;
            }
            if rte.delivery != DELIVERY_FIXED as u8
                || rte.logical_dest
                || rte.vector < 0x10
            {
                continue;
            }
            self.latch_out(pin, rte.vector);
            self.last = (pin, rte.vector);
        }
    }

    /// Drain pending bus EOIs -- called at the top of every
    /// resolve/deliver touch so a broadcast lands before its first
    /// observable effect.
    pub fn apply_eoi(&mut self) {
        while let Some(vector) = super::eoi_bus::take_eoi() {
            self.eoi(vector);
        }
    }
}

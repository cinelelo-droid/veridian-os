//! Guest-visible dual i8259A PIC — master at `0x20`/`0x21`, slave at
//! `0xA0`/`0xA1` cascaded on master IR2 — for the linux_leg carrier
//! (w13-pic-8259). This is the legacy front-end the w11/w12 lanes
//! named as their bound: device IRQ lines (the PIT's ch0 OUT, the
//! RTC's periodic/update IRQ8, future INTx sources) assert the PIC
//! pair, and the pair's INT output is what a non-APIC guest's CPU
//! actually sees — ICW2-base + irq vectors riding the same
//! `vm_inject_interrupt` door the IO-APIC path uses, drained only
//! while RFLAGS.IF.
//!
//! Register model per unit: ICW1-4 init sequence (0x20-family write
//! with bit4 set opens the sequence; ICW2 vector base, ICW3 cascade
//! word, ICW4 mode byte follow on the data port in order), OCW1 =
//! IMR on the data port once init completes, OCW2 on the command
//! port (nonspecific/specific EOI, rotate-on-EOI, set-priority,
//! rotate-in-AEOI set/clear), OCW3 on the command port (read-IRR /
//! read-ISR select, special mask, poll). IRR is the pending request
//! file, ISR the in-service stack, and resolution is fully-nested:
//! a pending line pre-empts only when its priority strictly beats
//! every in-service line.
//!
//! Delivery shape matches `ioapic_guest`: `raise_line` resolves at
//! assert time — the winner's IRR bit clears, its ISR bit sets, and
//! (line, vector) latches into `out` for the leg to drain under its
//! IF gate. Resolve-at-assert vs silicon's INTA-at-ack is the same
//! observable ordering here: the leg acks every latched vector in
//! FIFO drain once IF allows, and a masked/EOI'd line stays latched
//! like a taken INTA does on silicon.
//!
//! Cascade: the slave's INT output presents on the master's
//! ICW3-programmed cascade input (IR2 on this platform; a master
//! the guest declared single -- SNGL or ICW3 = 0 -- has no cascade
//! input at all). A slave winner commits master IR2 in-service
//! *and* the slave's own line, and the delivered vector is the
//! slave's ICW2+irq. If the cascade line wins resolution while the
//! slave holds no deliverable request the cascade INTA hands off
//! to the slave, and the *slave* answers its own `ICW2|7` -- the
//! architected spurious IRQ15 (the leg never sources a real line
//! on IR7/IR15 in that window).
//!
//! Init gating: a unit that never completed an ICW sequence (or
//! sits mid-sequence) holds INT deasserted like silicon -- pending
//! edges latch IRR and resolve only once the unit's init lands.
//! ICW1's request-file reset also retires that unit's resolved-
//! but-undrained deliveries: a stale vector never survives re-init
//! to drain under a new ICW2 base.
//!
//! Named bounds: LTIM/ELCR (`0x4D0`/`0x4D1`) -- the ELCR0 bits for
//! IRQ0/1/2 are hardwired edge like platform silicon (writes to
//! them drop, reads return 0), the rest store verbatim, but every
//! leg source is edge-class anyway (PCI INTx pins advertise
//! `irq_pin=0` in this machine — no level source exists to
//! deassert); the OCW3 poll-read is an INTA -- it applies the full
//! in-service arbitration and commits the reported line's ISR bit
//! while consuming its IRR bit -- but nothing polls the pair
//! in-band; SFNM/buffered-mode ICW4 bits are stored, not
//! behaviorally split; the programmed ICW2 base is trusted
//! verbatim — a guest that leaves the 0x08 boot vectors collides
//! with CPU exceptions on silicon and the model does not police
//! that misprogramming; OCW2 bit patterns are 8259A-exact.

/// Master command port.
pub const PIC_MASTER_CMD_PORT: u16 = 0x20;
/// Master data port (IMR / ICW2-4).
pub const PIC_MASTER_DATA_PORT: u16 = 0x21;
/// Slave command port.
pub const PIC_SLAVE_CMD_PORT: u16 = 0xA0;
/// Slave data port.
pub const PIC_SLAVE_DATA_PORT: u16 = 0xA1;
/// Edge/level control registers (ISA trigger-mode bytes).
pub const ELCR0_PORT: u16 = 0x4D0;
pub const ELCR1_PORT: u16 = 0x4D1;

/// The PIT ch0 OUT line — master IR0.
pub const PIC_IRQ_PIT: u8 = 0;
/// The RTC periodic/update line — slave IR0 (global line 8).
pub const PIC_IRQ_RTC: u8 = 8;
/// The COM1 UART line — master IR4 (IRQ4 wires to this input in
/// parallel with the IO-APIC's GSI4 RTE).
pub const PIC_IRQ_UART: u8 = 4;

const EXPECT_ICW2: u8 = 1;
const EXPECT_ICW3: u8 = 2;
const EXPECT_ICW4: u8 = 4;

/// Priority rank of `line` under the rotation floor `low`: the line
/// after `low` is rank 0 (highest), `low` itself rank 7 (lowest).
fn rank(line: u8, low: u8) -> u8 {
    line.wrapping_sub(low).wrapping_add(7) & 7
}

/// Highest-priority set bit of `mask` under `low` — the 8259A's
/// priority-resolver scan.
fn top_line(mask: u8, low: u8) -> Option<u8> {
    let mut best = None;
    let mut best_rank = 8u8;
    for i in 0..8u8 {
        if mask & (1 << i) != 0 {
            let r = rank(i, low);
            if r < best_rank {
                best_rank = r;
                best = Some(i);
            }
        }
    }
    best
}

/// The min-rank set bit of `isr` — the currently-serviced (most
/// recently delivered, highest-priority) in-service line.
fn in_service_rank(isr: u8, low: u8) -> u8 {
    let mut r = 8u8;
    for i in 0..8u8 {
        if isr & (1 << i) != 0 {
            r = r.min(rank(i, low));
        }
    }
    r
}

/// One 8259A unit: init sequencer, the three request registers,
/// the OCW3 latches, and the rotation/priority state.
struct Pic {
    icw2: u8,
    icw3: u8,
    icw4: u8,
    expect: u8,
    irr: u8,
    isr: u8,
    imr: u8,
    read_isr: bool,
    special_mask: bool,
    poll: bool,
    ltim: bool,
    single: bool,
    auto_eoi: bool,
    rotate_aeoi: bool,
    low: u8,
    init_done: bool,
    eois: u64,
}

impl Pic {
    const fn new() -> Self {
        Pic {
            icw2: 0,
            icw3: 0,
            icw4: 0,
            expect: 0,
            irr: 0,
            isr: 0,
            imr: 0,
            read_isr: false,
            special_mask: false,
            poll: false,
            ltim: false,
            single: false,
            auto_eoi: false,
            rotate_aeoi: false,
            // Power-on priority: IR0 highest .. IR7 lowest.
            low: 7,
            init_done: false,
            eois: 0,
        }
    }

    /// This unit's deliverable request: highest-priority unmasked
    /// IRR line that outranks the in-service stack (or that the
    /// special mask releases -- SMM lifts only the lines *not* in
    /// service; an in-service level stays masked on silicon). A
    /// unit that never completed an ICW sequence (or sits
    /// mid-sequence) holds INT deasserted like silicon.
    fn winner(&self) -> Option<u8> {
        if !self.init_done {
            return None;
        }
        let mut cand = self.irr & !self.imr;
        if self.special_mask {
            cand &= !self.isr;
        }
        let w = top_line(cand, self.low)?;
        if self.isr != 0 && !self.special_mask && rank(w, self.low) >= in_service_rank(self.isr, self.low)
        {
            return None;
        }
        Some(w)
    }

    fn write_cmd(&mut self, v: u8) {
        if v & 0x10 != 0 {
            // ICW1: opens the init sequence and resets the request
            // state (silicon clears IRR/ISR/IMR and restores the
            // default priority on every ICW1).
            self.expect = EXPECT_ICW2;
            if v & 0x02 == 0 {
                self.expect |= EXPECT_ICW3; // SNGL=0 -> cascade word expected
            }
            if v & 0x01 != 0 {
                self.expect |= EXPECT_ICW4;
            }
            self.ltim = v & 0x08 != 0;
            self.single = v & 0x02 != 0;
            self.irr = 0;
            self.isr = 0;
            self.imr = 0;
            self.read_isr = false;
            self.special_mask = false;
            self.poll = false;
            self.auto_eoi = false;
            self.rotate_aeoi = false;
            self.low = 7;
            self.init_done = false;
            return;
        }
        if v & 0x08 != 0 {
            // OCW3: ESMM/SMM special mask, poll command, RR/RIS
            // read-select for the next command-port read.
            if v & 0x40 != 0 {
                self.special_mask = v & 0x20 != 0;
            }
            if v & 0x02 != 0 {
                self.read_isr = v & 0x01 != 0;
            }
            if v & 0x04 != 0 {
                self.poll = true;
            }
            return;
        }
        // OCW2: R|SL|EOI bits 7:5, level bits 2:0.
        let r = v & 0x80 != 0;
        let sl = v & 0x40 != 0;
        let eoi = v & 0x20 != 0;
        let lvl = v & 0x07;
        if eoi {
            // W16: the guest's EOI acknowledgment -- counted on
            // the unit like `raise_line`'s input-side census so
            // the leg can name deliver->EOI without tracing.
            self.eois += 1;
        }
        match (r, sl, eoi) {
            (false, false, true) => {
                // Nonspecific EOI: clear the highest-priority
                // in-service bit.
                if let Some(b) = top_line(self.isr, self.low) {
                    self.isr &= !(1 << b);
                }
            }
            (false, true, true) => {
                self.isr &= !(1 << lvl); // specific EOI
            }
            (true, false, true) => {
                // Rotate on nonspecific EOI: the cleared line
                // becomes the priority floor.
                if let Some(b) = top_line(self.isr, self.low) {
                    self.isr &= !(1 << b);
                    self.low = b;
                }
            }
            (true, true, true) => {
                // Rotate on specific EOI.
                self.isr &= !(1 << lvl);
                self.low = lvl;
            }
            (true, true, false) => {
                self.low = lvl; // set-priority command
            }
            (true, false, false) => {
                self.rotate_aeoi = true;
            }
            (false, false, false) => {
                self.rotate_aeoi = false;
            }
            (false, true, false) => {} // reserved — silicon NOP
        }
    }

    fn write_data(&mut self, v: u8) {
        if self.expect & EXPECT_ICW2 != 0 {
            // The low three bits are the IRQ's own offset — the
            // base must be 8-aligned in cascade mode.
            self.icw2 = v & 0xF8;
            self.expect &= !EXPECT_ICW2;
        } else if self.expect & EXPECT_ICW3 != 0 {
            self.icw3 = v;
            self.expect &= !EXPECT_ICW3;
        } else if self.expect & EXPECT_ICW4 != 0 {
            self.icw4 = v;
            self.auto_eoi = v & 0x02 != 0;
            self.expect &= !EXPECT_ICW4;
        } else {
            // OCW1: the mask register -- a data write outside the
            // sequence is never an init completion.
            self.imr = v;
            return;
        }
        if self.expect == 0 {
            self.init_done = true;
        }
    }

    fn read_cmd(&mut self) -> u8 {
        if self.poll {
            // The poll-read IS an interrupt acknowledge on silicon:
            // bit7 = interrupt pending, bits 2:0 the winning line --
            // chosen by the same arbitration a delivery applies
            // (mask + in-service gate, SMM releasing only the
            // non-in-service lines) -- and the reported line commits
            // IRR -> ISR like a taken INTA.
            self.poll = false;
            if !self.init_done {
                return 0;
            }
            let mut cand = self.irr & !self.imr;
            if self.special_mask {
                cand &= !self.isr;
            }
            return match top_line(cand, self.low) {
                Some(w)
                    if self.isr == 0
                        || self.special_mask
                        || rank(w, self.low) < in_service_rank(self.isr, self.low) =>
                {
                    self.irr &= !(1 << w);
                    self.isr |= 1 << w;
                    0x80 | w
                }
                _ => 0,
            };
        }
        if self.read_isr {
            self.isr
        } else {
            self.irr
        }
    }
}

/// The cascaded pair plus the delivery latch the leg drains and a
/// delivery census surfaced in the leg's own log line.
pub struct PicPair {
    master: Pic,
    slave: Pic,
    elcr: u16,
    out: u16,
    raises: u64,
    spurious: u64,
    delivered: u64,
    last: (u8, u8),
}

impl PicPair {
    /// Power-on: both units at their reset state (uninitialized —
    /// the guest's init_8259A owns the ICW sequence).
    pub const fn new() -> Self {
        PicPair {
            master: Pic::new(),
            slave: Pic::new(),
            elcr: 0,
            out: 0,
            raises: 0,
            spurious: 0,
            delivered: 0,
            last: (0, 0),
        }
    }

    /// Census: line assertions seen by the pair.
    pub fn raises(&self) -> u64 {
        self.raises
    }
    /// Census: resolved vectors handed to the leg's inject door.
    pub fn delivered(&self) -> u64 {
        self.delivered
    }
    /// Census: guest OCW2 EOI acknowledgments across both units
    /// (the ISR tail the w16 chain census names `pic_eoi=`).
    pub fn eois(&self) -> u64 {
        self.master.eois + self.slave.eois
    }
    /// Census: resolved-but-undrained deliveries (the INT line held
    /// while the guest's IF is low).
    pub fn pending_out(&self) -> u16 {
        self.out
    }
    /// Census: IR2-resolves that met an empty slave (spurious path).
    pub fn spurious(&self) -> u64 {
        self.spurious
    }
    /// Census: last (global irq, vector) handed out.
    pub fn last_delivery(&self) -> (u8, u8) {
        self.last
    }
    /// Both units' init sequences completed at least once (a fresh
    /// or mid-ICW pair reports false -- edges still latch IRR, but
    /// an uninitialized unit never resolves a delivery).
    pub fn initialized(&self) -> bool {
        self.master.init_done && self.slave.init_done
    }
    /// The pair's INT output toward the CPU: asserted while resolved
    /// deliveries wait at the inject door (the `out` latch IS the
    /// INT line in this resolve-at-assert model — a request blocked
    /// by mask or in-service priority never raises it).
    pub fn int_asserted(&self) -> bool {
        self.out != 0
    }
    /// The packed IMR pair (master low byte) for the leg census.
    pub fn imr16(&self) -> u16 {
        u16::from(self.master.imr) | (u16::from(self.slave.imr) << 8)
    }
    /// The vector bases each unit latched in ICW2 (master, slave) --
    /// the leg's storm census names the vector an IRn line resolves
    /// to through `icw2 + irq` without exposing the pair's latches.
    pub fn icw2_pair(&self) -> (u8, u8) {
        (self.master.icw2, self.slave.icw2)
    }
    /// Raw register reads for the leg's census prints.
    pub fn regs(&self) -> (u8, u8, u8, u8, u8, u8) {
        (
            self.master.irr,
            self.master.isr,
            self.master.imr,
            self.slave.irr,
            self.slave.isr,
            self.slave.imr,
        )
    }

    /// The cascade line the slave's INT output rides — the master
    /// ICW3 bitmap's set bit (IR2 on this platform), or `None` when
    /// the master is declared single (SNGL, or ICW3 programmed with
    /// no slave bits): a single master has no cascade input and
    /// never delivers slave lines.
    fn cascade_line(&self) -> Option<u8> {
        if self.master.single || self.master.icw3 == 0 {
            None
        } else {
            Some(self.master.icw3.trailing_zeros() as u8)
        }
    }

    /// Assert `irq` (0..=15 global) — one edge on the line. The
    /// IRR bit latches; resolution decides whether it wins now.
    /// Out-of-range calls are ignored -- and not counted as raises.
    pub fn raise_line(&mut self, irq: u8) {
        match irq {
            0..=7 => self.master.irr |= 1 << irq,
            8..=15 => self.slave.irr |= 1 << (irq - 8),
            _ => return,
        }
        self.raises += 1;
        self.resolve();
    }

    /// Command-port write: `master_side` selects the unit (0x20 /
    /// 0xA0). ICW1 opens init; OCW3 latches read-select/mask modes;
    /// OCW2 runs the EOI/rotation matrix.
    pub fn write_cmd(&mut self, master_side: bool, value: u64) {
        let v = (value & 0xFF) as u8;
        if v & 0x10 != 0 {
            // ICW1's request-file reset retires the unit's latched
            // deliveries too: a resolved-but-undrained vector must
            // not survive re-init to drain under the new ICW2 base.
            if master_side {
                self.out &= 0xFF00;
            } else {
                self.out &= 0x00FF;
            }
        }
        let u = if master_side {
            &mut self.master
        } else {
            &mut self.slave
        };
        u.write_cmd(v);
        self.resolve();
    }

    /// Data-port write (0x21 / 0xA1): ICW2-4 while init is open,
    /// OCW1 (the mask) afterwards — an unmask releases pending
    /// lines like silicon.
    pub fn write_data(&mut self, master_side: bool, value: u64) {
        let u = if master_side {
            &mut self.master
        } else {
            &mut self.slave
        };
        u.write_data((value & 0xFF) as u8);
        self.resolve();
    }

    /// Command-port read: the poll byte while a poll command is
    /// outstanding, else IRR or ISR per the OCW3 read-select.
    pub fn read_cmd(&mut self, master_side: bool) -> u64 {
        let u = if master_side {
            &mut self.master
        } else {
            &mut self.slave
        };
        u64::from(u.read_cmd())
    }

    /// Data-port read: the mask register.
    pub fn read_data(&self, master_side: bool) -> u64 {
        u64::from(if master_side {
            self.master.imr
        } else {
            self.slave.imr
        })
    }

    /// ELCR read (0x4D0 = IRQ0-7, 0x4D1 = IRQ8-15).
    pub fn read_elcr(&self, idx: u8) -> u64 {
        u64::from(if idx == 0 {
            (self.elcr & 0xFF) as u8
        } else {
            (self.elcr >> 8) as u8
        })
    }

    /// ELCR write -- trigger-mode bytes, with the IRQ0/1/2 bits of
    /// ELCR0 hardwired edge like platform silicon (writes to bits
    /// 2:0 drop, reads return 0); edge semantics are modeled for
    /// all lines either way (see the header's bounds).
    pub fn write_elcr(&mut self, idx: u8, value: u64) {
        let v = (value & 0xFF) as u16;
        if idx == 0 {
            self.elcr = (self.elcr & 0xFF00) | (v & 0xF8);
        } else {
            self.elcr = (self.elcr & 0x00FF) | (v << 8);
        }
    }

    /// Resolve pending requests into the delivery latch. Any number
    /// of independent lines may win in one pass (each moves IRR->ISR
    /// and latches a vector); the loop stops when the top candidate
    /// can no longer preempt the in-service stack. A master that
    /// never completed an ICW sequence (or sits mid-sequence) holds
    /// the whole pair's INT deasserted -- pending edges stay latched
    /// in IRR and deliver once init lands.
    fn resolve(&mut self) {
        if !self.master.init_done {
            return;
        }
        let cascade = self.cascade_line();
        loop {
            // The slave's INT output asserts the master's cascade
            // line while the slave holds a deliverable request and
            // the line is not already in service -- re-armed every
            // pass, so an AEOI cascade delivery that consumed the
            // master IR2 bit above re-presents a further pending
            // slave line instead of stranding it.
            if let Some(c) = cascade {
                if self.slave.winner().is_some() && self.master.isr & (1 << c) == 0 {
                    self.master.irr |= 1 << c;
                }
            }
            let m = &mut self.master;
            let mut cand = m.irr & !m.imr;
            if m.special_mask {
                // SMM releases only the lines NOT in service; an
                // in-service level stays masked on silicon.
                cand &= !m.isr;
            }
            if cand == 0 {
                return;
            }
            let Some(w) = top_line(cand, m.low) else {
                return;
            };
            if m.isr != 0
                && !m.special_mask
                && rank(w, m.low) >= in_service_rank(m.isr, m.low)
            {
                return;
            }
            if Some(w) == cascade {
                match self.slave.winner() {
                    Some(sw) => {
                        self.master.irr &= !(1 << w);
                        self.master.isr |= 1 << w;
                        self.slave.irr &= !(1 << sw);
                        self.slave.isr |= 1 << sw;
                        if self.slave.auto_eoi {
                            self.slave.isr &= !(1 << sw);
                            if self.slave.rotate_aeoi {
                                self.slave.low = sw;
                            }
                        }
                        if self.master.auto_eoi {
                            self.master.isr &= !(1 << w);
                            if self.master.rotate_aeoi {
                                self.master.low = w;
                            }
                        }
                        self.out |= 1 << (8 + sw);
                    }
                    None => {
                        // The cascade line won with an empty slave --
                        // the cascade INTA hands off to the slave,
                        // which answers its own spurious shape
                        // (global 15, slave.icw2 | 7) without
                        // committing slave ISR.
                        self.master.irr &= !(1 << w);
                        self.spurious += 1;
                        self.out |= 1 << 15;
                    }
                }
            } else {
                self.master.irr &= !(1 << w);
                self.master.isr |= 1 << w;
                if self.master.auto_eoi {
                    self.master.isr &= !(1 << w);
                    if self.master.rotate_aeoi {
                        self.master.low = w;
                    }
                }
                self.out |= 1 << w;
            }
        }
    }

    /// Non-consuming view of the lowest resolved delivery -- same
    /// peek/commit discipline as `IoApic::peek_pending`: the leg
    /// picks the vector first and `take_pending`s only behind a
    /// committed `vm_inject_interrupt` (W15's parked wake check).
    pub fn peek_pending(&self) -> Option<(u8, u8)> {
        if self.out == 0 {
            return None;
        }
        let g = self.out.trailing_zeros() as u8;
        let vec = if g < 8 {
            self.master.icw2 | g
        } else {
            self.slave.icw2 | (g - 8)
        };
        Some((g, vec))
    }

    /// Drain one resolved delivery (lowest global line first — the
    /// ioapic_guest convention: no priority ordering at the drain).
    /// The leg calls this only while the guest can take an external
    /// interrupt (RFLAGS.IF), so a vector resolved under IF=0 waits
    /// latched like the INT line does on silicon.
    pub fn take_pending(&mut self) -> Option<(u8, u8)> {
        if self.out == 0 {
            return None;
        }
        let g = self.out.trailing_zeros() as u8;
        self.out &= !(1 << g);
        let vec = if g < 8 {
            self.master.icw2 | g
        } else {
            self.slave.icw2 | (g - 8)
        };
        self.delivered += 1;
        self.last = (g, vec);
        Some((g, vec))
    }
}

//! Guest-visible 16550-class UART at COM1 (`0x3F8..=0x3FF`) for the
//! linux_leg carrier (w13-uart16550-rx) -- the receiver half the
//! leg's console never had: until this lane the surface was TX-only
//! (`consumer::Uart` line-buffered guest output to the host log,
//! `uart_in` answered LSR=THRE|TEMT and zero on RBR/IER/LCR/MCR), so
//! the guest's serial driver saw RX-ready never set and IRQ4 never
//! asserted -- a shell or getty could never echo because no byte
//! ever arrived on RBR.
//!
//! Register-file scope: the full 8-register file decodes here --
//! RBR/THR at +0 (DLAB -> DLL), IER/DLM at +1, IIR read / FCR write
//! at +2, LCR at +3 (bit 7 = DLAB gates the divisor latch), MCR at
//! +4 (a 5-bit latch -- DTR/RTS/OUT1/OUT2/LOOP; bit 4 LOOP parked,
//! bit 3 OUT2 gates the interrupt output like the PC-AT tri-state,
//! bits 5..7 read 0), LSR at +5 (DR/OE real, THRE/TEMT always
//! high -- the TX sink drains instantly, same bound the TX leg
//! carried), MSR at +6 (the wired-high pin image `0xB0`: CTS|DSR|
//! DCD, delta bits zero), SCR at +7 (the scratch probe byte -- the
//! leg's `uart_scratch` latch moves inside this register file).
//!
//! Interrupt semantics: the model's INTR output is a level -- high
//! while any enabled interrupt class is pending, low on
//! drain/disable. Enabled sources in priority order: receiver line
//! status (INT-ID 011 while IER.RLSI and LSR.OE), then received-data
//! (INT-ID 010 while IER.RDAI and LSR.DR), then transmitter-empty
//! (INT-ID 001 while IER.THREI -- THR is always empty, the sink
//! drains at write, so the class pends whenever enabled). The
//! modem-status class is never generated (named parked leg -- the
//! modem deltas never move). THRE is NOT parked: Linux's
//! `autoconfig_irq` pokes THR and collects the transmitter-empty
//! interrupt to bind the port's IRQ, so the class is live -- the
//! poke raises the real INTR edge and the leg drains it onto the
//! IO-APIC/PIC pair. Delivery is still impossible on this guest:
//! the edge pends masked (`w13 irq4 out=3` MaskedDrop in the
//! committed log) because the guest disabled the legacy PIC before
//! the probe and ioapic RTE[4] stays masked -- `request_irq(4)` only
//! runs on a nonzero probe result, which is circular. probe_irq_off
//! collects nothing, `8250_port.c:1264` writes port->irq = 0 (a
//! polling port), serial8250_init_mctrl skips the OUT2 raise under
//! irq==0, and the port drains via `serial8250_timeout` -- the
//! correct outcome on a
//! masked-PIC boot, exactly what real hardware reports (the irq
//! would pend in IRR undelivered).
//! INTR is additionally gated by MCR.OUT2 -- the PC-AT convention
//! where the serial port's interrupt output is tri-stated until the
//! driver raises OUT2 (Linux's serial8250 startup always does). The
//! leg edge-syncs the level into `ioapic_guest::IoApic::
//! assert_line(UART_IRQ_PIN)` -- IRQ4 rides GSI4 identity (no MADT
//! ISO overrides it) -- so the mask/pend/vector policy stays inside
//! the shared IO-APIC model, the same door the HPET/PIT/RTC legs
//! use; a level-programmed RTE re-delivery past the first assert
//! parks on the EOI leg the ioapic's IRR model names (w10's scope).
//! On silicon the IRQ4 line wires to BOTH interrupt sinks in
//! parallel -- the master 8259's IR4 input and the IO-APIC's GSI4
//! RTE -- so the leg's edge twin-raises `pic::PIC_IRQ_UART` beside
//! `assert_line(UART_IRQ_PIN)`, the same convention the merged
//! PIT/RTC device lines follow; a PIC-mode guest (RTE[4] masked,
//! IMR IR4 unmasked) receives the interrupt through the 8259 pair.
//!
//! Input source: a bounded host-side wire queue -- the leg queues a
//! scripted byte stream once the guest's receiver is claimed (the
//! paced arm gate: IER.RDAI held continuously across
//! `RDAI_QUIESCE` serviced exits -- the probe/flush windows the
//! driver can silently discard RBR in -- plus an empty wire queue
//! and a guest-read RBR), and `advance()` moves at most one queued
//! byte into RBR per serviced exit -- the Pit2-class ~10 ms service
//! quantum, not baud-accurate pacing (named bound).
//! A byte completing while RBR still holds an unread byte is an
//! overrun: LSR.OE sets, the NEW byte is lost, RBR retains the old
//! one (non-FIFO 16550 semantics).
//!
//! Pure `no_std` model: the leg binds the register decode and the
//! IRQ edge; host tests drive the registers directly.

/// COM1's interrupt line on the PC-AT -- IRQ4 -> IO-APIC pin 4
/// (GSI4 identity; the MADT's only ISO is IRQ0->GSI2).
pub const UART_IRQ_PIN: u8 = 4;

// -- Register decode ------------------------------------------------

/// LCR bit 7 -- DLAB: while set, ports +0/+1 decode the divisor
/// latch (DLL/DLM) instead of RBR/THR and IER.
pub const LCR_DLAB: u8 = 0x80;
/// MCR bit 4 -- internal loopback (stored; the data-path loop is the
/// named parked leg).
pub const MCR_LOOP: u8 = 0x10;
/// MCR bit 3 -- OUT2: gates the part's interrupt output on the
/// PC-AT wiring (INTR tri-states while clear).
pub const MCR_OUT2: u8 = 0x08;
/// MCR latch mask -- the register is 5 bits on silicon
/// (DTR/RTS/OUT1/OUT2/LOOP); bits 5..7 drop on write and read 0.
pub const MCR_MASK: u8 = 0x1F;

/// IER bit 0 -- received-data-available interrupt enable.
pub const IER_RDAI: u8 = 0x01;
/// IER bit 1 -- transmitter-holding-register-empty interrupt enable.
/// Live class: THR is always empty in this model, so the pending
/// follows the enable bit like silicon's level.
pub const IER_THREI: u8 = 0x02;
/// IER bit 2 -- receiver-line-status interrupt enable (gates the
/// OE/PE/FE/BI class).
pub const IER_RLSI: u8 = 0x04;
/// IER bit 3 -- modem-status interrupt enable (latched; never
/// generated -- parked leg).
pub const IER_MSI: u8 = 0x08;

/// LSR bit 0 -- data ready: RBR holds an unread byte.
pub const LSR_DR: u8 = 0x01;
/// LSR bit 1 -- overrun error: a byte completed while RBR was still
/// unread; read-clear.
pub const LSR_OE: u8 = 0x02;
/// LSR bit 5 -- THR empty: always high, the host sink drains the
/// byte at write time.
pub const LSR_THRE: u8 = 0x20;
/// LSR bit 6 -- transmitter empty: always high with it.
pub const LSR_TEMT: u8 = 0x40;

/// IIR pending codes (bit 0 = !pending; INT-ID sits in bits 3:1;
/// bits 7:6 report FIFO presence and stay 00 -- the part reports
/// no-FIFO like the w7 probe already advertised).
pub const IIR_NONE: u8 = 0x01;
/// INT-ID 011 -- receiver line status (OE set under IER.RLSI).
pub const IIR_RLS: u8 = 0x06;
/// INT-ID 010 -- received data available (DR set under IER.RDAI).
pub const IIR_RDA: u8 = 0x04;
/// INT-ID 001 -- THR empty: live under IER.THREI (THR never holds
/// a byte, so enabling the class pends it -- what the 8250 driver's
/// irq autoconfig and iir_txen test both need to observe).
pub const IIR_THRE: u8 = 0x02;
/// INT-ID 000 -- modem status: never generated (named parked leg).
pub const IIR_MS: u8 = 0x00;

/// MSR wired image -- DCD|DSR|CTS high (no modem deltas move).
pub const MSR_PO_PINS: u8 = 0xB0;

/// Host-side wire queue bound -- the scripted input leg.
pub const RXQ_CAP: usize = 32;

/// F-W21CO-REV-3 (corr-w21-console-open): the feed's arm needs
/// "the port is claimed past the driver's transient windows", but
/// `rdai_armed()` alone is also true inside them --
/// `autoconfig_irq`'s IER=ALL_INTR probe (8250_port.c:1250) and the
/// open/startup RBR flushes (:2278/:2312) both read-and-discard RBR
/// while RDAI is set, so a staged byte landing there is silently
/// eaten. Both windows are bounded bursts adjacent to an RDAI edge
/// (2 and 20 serviced exits wide on the committed carrier run),
/// so the gate adds this quiescence: feeds require RDAI held
/// continuously for this many `advance()` ticks since its last
/// edge.
pub const RDAI_QUIESCE: u64 = 64;

/// The modeled register file: divisor latch, IER/FCR/LCR/MCR stores,
/// one-byte RBR with an overrun flag, the SCR probe byte, the wire
/// queue the leg's scripted input lands in, and the INTR level with
/// its edge latch (the leg drains edges into the IO-APIC door).
pub struct Uart16550 {
    dll: u8,
    dlm: u8,
    ier: u8,
    fcr: u8,
    lcr: u8,
    mcr: u8,
    scr: u8,
    rbr: u8,
    rbr_full: bool,
    lsr_oe: bool,
    rxq: [u8; RXQ_CAP],
    rxq_len: usize,
    line: bool,
    edge: bool,
    rx_delivered: u64,
    rbr_reads: u64,
    overruns: u64,
    irq_edges: u64,
    irq_falls: u64,
    rdai_hold: u64,
}

impl Uart16550 {
    /// Power-on state: RBR empty, IER zeroed, scratch 0 -- matching
    /// the w7 surface this replaces (`in` on a powered-off-touched
    /// 16550 reads 0 off RBR/IER/LCR/MCR, 0x60 on LSR).
    pub const fn new() -> Self {
        Uart16550 {
            dll: 0,
            dlm: 0,
            ier: 0,
            fcr: 0,
            lcr: 0,
            mcr: 0,
            scr: 0,
            rbr: 0,
            rbr_full: false,
            lsr_oe: false,
            rxq: [0; RXQ_CAP],
            rxq_len: 0,
            line: false,
            edge: false,
            rx_delivered: 0,
            rbr_reads: 0,
            overruns: 0,
            irq_edges: 0,
            irq_falls: 0,
            rdai_hold: 0,
        }
    }

    // -- census -----------------------------------------------------
    /// Bytes moved off the wire queue into RBR.
    pub fn rx_delivered(&self) -> u64 {
        self.rx_delivered
    }
    /// Guest `in 0x3F8` count (DLAB-clear reads; includes empty reads
    /// -- the register reads whether or not DR was set).
    pub fn rbr_reads(&self) -> u64 {
        self.rbr_reads
    }
    /// Overrun events: a wire byte completed while RBR was unread.
    pub fn overruns(&self) -> u64 {
        self.overruns
    }
    /// Rising edges on the modeled INTR line.
    pub fn irq_edges(&self) -> u64 {
        self.irq_edges
    }
    /// Falling edges on the modeled INTR line -- the deassertion
    /// half of the raise -> deliver -> EOI -> deassert chain.
    pub fn irq_falls(&self) -> u64 {
        self.irq_falls
    }
    /// Bytes still queued on the host-side wire (not yet shifted in).
    pub fn wire_pending(&self) -> usize {
        self.rxq_len
    }
    /// Current INTR level (the PC-AT OUT2 gate applied).
    pub fn irq_level(&self) -> bool {
        self.line
    }
    /// IER.RDAI armed -- the leg's script-input arm term.
    pub fn rdai_armed(&self) -> bool {
        self.ier & IER_RDAI != 0
    }
    /// Port claimed past the transient windows: IER.RDAI has stayed
    /// armed for at least `RDAI_QUIESCE` consecutive serviced exits
    /// since its last edge -- long enough that autoconfig_irq's
    /// probe window and the startup RBR flushes (the discard
    /// windows an `rdai_armed()`-only gate can feed into) are provably
    /// retired. The leg's staged feeds require this term so a
    /// staged byte can never be silently eaten by a flush.
    pub fn rx_claimed(&self) -> bool {
        self.ier & IER_RDAI != 0 && self.rdai_hold >= RDAI_QUIESCE
    }
    /// Raw IER store -- park-bound diagnostics name the arm term.
    pub fn ier(&self) -> u8 {
        self.ier
    }
    /// Serviced-exit count since the last IER.RDAI edge -- the
    /// `rx_claimed()` quiesce term's live value.
    pub fn rdai_hold(&self) -> u64 {
        self.rdai_hold
    }
    /// RBR holds an unread byte (LSR.DR term of the feed gates).
    pub fn rbr_full(&self) -> bool {
        self.rbr_full
    }

    // -- input source -----------------------------------------------
    /// Queue host bytes onto the wire (the leg's scripted input leg
    /// lands here). Bounded: returns the count actually queued; any
    /// remainder past `RXQ_CAP` is dropped -- the caller names the
    /// dropped tail, not a silent drain.
    pub fn queue_input(&mut self, bytes: &[u8]) -> usize {
        let take = bytes.len().min(RXQ_CAP - self.rxq_len);
        self.rxq[self.rxq_len..self.rxq_len + take]
            .copy_from_slice(&bytes[..take]);
        self.rxq_len += take;
        take
    }

    /// W14 (virtio-blk E2E): the staged input producer -- same
    /// bounded accept as `queue_input` (the wire queue is still
    /// RXQ_CAP-deep) but named for the leg's chunked feed, which
    /// calls once per serviced exit until a whole script has been
    /// accepted. Returns the count actually queued.
    pub fn queue_staged(&mut self, bytes: &[u8]) -> usize {
        self.queue_input(bytes)
    }

    /// One serviced exit's worth of wire delivery: the head of the
    /// queue shifts into RBR -- or, if RBR still holds an unread
    /// byte, the byte is lost to overrun (LSR.OE sets; RBR keeps the
    /// old byte -- non-FIFO 16550 semantics). At most one byte per
    /// call: the Pit2-class ~10 ms service quantum stands in for the
    /// wire pace (named bound -- not baud-accurate).
    /// Also the RDAI-hold tick: one serviced exit with IER.RDAI
    /// armed advances the claim quiescence the staged feeds gate on
    /// (`rx_claimed`; an IER write that moves the RDAI bit resets
    /// it -- every transient arm window restarts the count).
    pub fn advance(&mut self) {
        if self.ier & IER_RDAI != 0 {
            self.rdai_hold = self.rdai_hold.saturating_add(1);
        }
        if self.rxq_len == 0 {
            return;
        }
        let b = self.rxq[0];
        self.rxq.copy_within(1..self.rxq_len, 0);
        self.rxq_len -= 1;
        if self.rbr_full {
            self.lsr_oe = true;
            self.overruns += 1;
        } else {
            self.rbr = b;
            self.rbr_full = true;
            self.rx_delivered += 1;
        }
        self.refresh_irq();
    }

    // -- interrupt output -------------------------------------------
    /// Highest-priority pending enabled class -> IIR INT-ID bits.
    /// PC-AT order: RLS (OE under RLSI) outranks RDA outranks THRE;
    /// MS is never generated (parked leg -- static modem). THRE
    /// pends whenever IER.THREI is set -- THR is always empty (the
    /// TX sink drains at write), matching the part's level report;
    /// serial8250 clears THREI when its TX ring drains, which is
    /// what drops the level.
    fn pending_iid(&self) -> Option<u8> {
        if self.ier & IER_RLSI != 0 && self.lsr_oe {
            Some(IIR_RLS)
        } else if self.ier & IER_RDAI != 0 && self.rbr_full {
            Some(IIR_RDA)
        } else if self.ier & IER_THREI != 0 {
            Some(IIR_THRE)
        } else {
            None
        }
    }

    /// Recompute the INTR level after any state change: asserted
    /// while an enabled class is pending AND MCR.OUT2 gates it out
    /// (PC-AT wiring). A 0->1 transition latches one edge for the
    /// leg's `assert_line` call; holding high is not a new edge.
    fn refresh_irq(&mut self) {
        let lvl = self.mcr & MCR_OUT2 != 0 && self.pending_iid().is_some();
        if lvl && !self.line {
            self.edge = true;
            self.irq_edges += 1;
        }
        if !lvl && self.line {
            self.irq_falls += 1;
        }
        self.line = lvl;
    }

    /// Drain the latched rising edge (one per 0->1 transition of the
    /// level). The leg calls this once per exit and hands a true to
    /// `ioapic.assert_line(UART_IRQ_PIN)`.
    pub fn take_irq_edge(&mut self) -> bool {
        let e = self.edge;
        self.edge = false;
        e
    }

    // -- register file ----------------------------------------------
    /// Computed IIR: INT-ID of the highest pending enabled class, or
    /// bit0 set when nothing pends. FIFO presence bits stay 00 -- the
    /// part reports as a no-FIFO 16550 (the FCR write latches but
    /// never takes the FIFO online; named parked leg).
    pub fn iir(&self) -> u8 {
        match self.pending_iid() {
            Some(id) => id,
            None => IIR_NONE,
        }
    }

    /// Computed LSR: DR tracks RBR occupancy, OE latches until this
    /// read, THRE/TEMT always high (the TX sink drains at write).
    /// PE/FE/BI never set -- no error-injection leg exists (parked).
    pub fn lsr(&self) -> u8 {
        let mut v = LSR_THRE | LSR_TEMT;
        if self.rbr_full {
            v |= LSR_DR;
        }
        if self.lsr_oe {
            v |= LSR_OE;
        }
        v
    }

    /// W24 (third-reset-bound): park-time snapshot for the feed
    /// forensics -- one tuple so a parked run names the claim/RBR
    /// state that swallowed the staged bytes: (ier, lsr, rbr_full,
    /// staged bytes still queued, rdai_hold, rbr_reads, overruns,
    /// rx_delivered, claimed, line-mode).
    pub fn w24_park_state(&self) -> (u8, u8, bool, usize, u64, u64, u64, u64, bool, bool) {
        (
            self.ier,
            self.lsr(),
            self.rbr_full,
            self.rxq_len,
            self.rdai_hold,
            self.rbr_reads,
            self.overruns,
            self.rx_delivered,
            self.rx_claimed(),
            self.line,
        )
    }

    /// `in` on a COM1 register (offset 0..=7 past `0x3F8`).
    /// DLAB steers +0/+1 to the divisor latch -- notably: reading +0
    /// with DLAB set returns DLL and does NOT drain RBR.
    pub fn reg_read(&mut self, off: u8) -> u8 {
        let v = match off {
            0 => {
                if self.lcr & LCR_DLAB != 0 {
                    self.dll
                } else {
                    self.rbr_full = false;
                    self.rbr_reads += 1;
                    self.rbr
                }
            }
            1 => {
                if self.lcr & LCR_DLAB != 0 {
                    self.dlm
                } else {
                    self.ier
                }
            }
            2 => self.iir(),
            3 => self.lcr,
            4 => self.mcr,
            5 => {
                let v = self.lsr();
                self.lsr_oe = false;
                v
            }
            6 => MSR_PO_PINS,
            _ => self.scr,
        };
        self.refresh_irq();
        v
    }

    /// `out` on a COM1 register. Returns the transmitted byte when a
    /// non-DLAB +0 write lands on THR -- the leg feeds it to the
    /// line-buffered `consumer::Uart` sink (the TX half is unchanged:
    /// bytes still drain straight to the host log). LSR/MSR writes
    /// drop like silicon.
    pub fn reg_write(&mut self, off: u8, v: u8) -> Option<u8> {
        let tx = match off {
            0 => {
                if self.lcr & LCR_DLAB != 0 {
                    self.dll = v;
                    None
                } else {
                    Some(v)
                }
            }
            1 => {
                if self.lcr & LCR_DLAB != 0 {
                    self.dlm = v;
                } else {
                    let new = v & 0x0F;
                    // An RDAI edge (arm or drop) restarts the claim
                    // quiescence -- a transient arm like the probe's
                    // IER=ALL_INTR window never reaches RDAI_QUIESCE.
                    if (self.ier ^ new) & IER_RDAI != 0 {
                        self.rdai_hold = 0;
                    }
                    self.ier = new;
                }
                None
            }
            2 => {
                self.fcr = v;
                None
            }
            3 => {
                self.lcr = v;
                None
            }
            4 => {
                self.mcr = v & MCR_MASK;
                None
            }
            7 => {
                self.scr = v;
                None
            }
            _ => None,
        };
        self.refresh_irq();
        tx
    }
}

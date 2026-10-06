//! Guest-visible i8254 PIT at ports `0x40..=0x43` for the linux_leg
//! carrier (w12-pit-rtc). Distinct from `consumer::Pit2`: that model
//! is the pinned ch2-only consumer `pit_calibrate_tsc` polls -- this
//! one is the full three-channel part (mode-command decode, per-mode
//! counters, latch/read-back), which is what the guest's i8253
//! clockevent programs: `out 0x43` (ch0, lobyte/hibyte, mode) ->
//! `out 0x40` x2 (reload) -> periodic IRQ0.
//!
//! Time source: the leg's service-latency convention -- one serviced
//! `SYS_VCPU_RUN` exit ~= 10 ms, so `advance` debits
//! [`PIT_TICKS_PER_EXIT`] at the 8254's 1.19318 MHz (the
//! `Pit2`-class quantum, named in the W11 ADR "time source").
//!
//! IRQ0 fires are returned to the caller as edge counts; the leg
//! hands each to `ioapic_guest::IoApic::assert_line(PIT_IRQ0_PIN)`
//! -- pin 2 is the MADT ISO's IRQ0->GSI2 target -- which owns the
//! REDTBL decode -> inject decision. A masked edge drops like
//! silicon; the guest's unprogrammed-RTE window is the named bound,
//! not a modeled PIC.
//!
//! Channel scope: all three channels decode and count (a real 8254
//! has no way to answer a ch2 program differently), but the leg
//! keeps routing ch2's port traffic to the pinned `Pit2` -- the
//! calibration consumer's proven semantics; only ch0/ch1 traffic
//! lands here. Mode classes: 0/2/3 modeled exactly (oneshot expiry
//! edge, rate-gen + square-wave period edges); 1/4/5 reduce to the
//! mode-0 oneshot shape (named bound -- no leg consumer programs
//! them). BCD reloads decode per the command's BCD bit.

/// Channel 0 data port -- IRQ0 source.
pub const PIT_CH0_PORT: u16 = 0x40;
/// Channel 1 data port -- legacy DRAM-refresh line, counted but
/// never routed (a dead line on this platform).
pub const PIT_CH1_PORT: u16 = 0x41;
/// Channel 2 data port -- present for model completeness; the leg
/// serves guest ch2 traffic through `consumer::Pit2` instead.
pub const PIT_CH2_PORT: u16 = 0x42;
/// Mode/command port.
pub const PIT_CMD_PORT: u16 = 0x43;
/// IRQ0's IO-APIC line under the w11 MADT ISO (IRQ0 -> GSI2).
pub const PIT_IRQ0_PIN: u8 = 2;

/// Ticks debited per serviced exit: the `Pit2`-class ~10 ms service
/// quantum at the 8254's 1.19318 MHz input clock.
pub const PIT_TICKS_PER_EXIT: u64 = 11_932;

// Command-word fields (0x43 write).
const CMD_READBACK: u8 = 3;
const ACCESS_LATCH: u8 = 0;
const ACCESS_LO: u8 = 1;
const ACCESS_HI: u8 = 2;
const ACCESS_LO_HI: u8 = 3;

/// The channel a `0x43` mode-command selects (bits 7:6) -- `3` is
/// the read-back command, not a channel. The leg consults this to
/// keep ch2 routed to `Pit2`.
pub fn cmd_channel(cmd: u64) -> u8 {
    ((cmd >> 6) & 0x3) as u8
}

/// One counter channel: arm state, access flip-flop, reload
/// latch, running count, the latch-command image, and the oneshot
/// expiry latch. (The gate input is tied high on the PC's ch0/ch1
/// -- it is not modeled.)
#[derive(Clone, Copy)]
pub struct Channel {
    armed: bool,
    loaded: bool,
    mode: u8,
    access: u8,
    bcd: bool,
    high_next: bool,
    lo: u32,
    reload: u32,
    count: u64,
    count_latch: Option<u32>,
    status_latch: Option<u8>,
    fired: bool,
    out: bool,
}

impl Channel {
    const fn new() -> Self {
        Channel {
            armed: false,
            loaded: false,
            mode: 0,
            access: ACCESS_LO_HI,
            bcd: false,
            high_next: false,
            lo: 0,
            reload: 0x1_0000,
            count: 0,
            count_latch: None,
            status_latch: None,
            fired: false,
            out: false,
        }
    }

    /// Periodic source: modes 2 (rate generator) and 3 (square
    /// wave) self-reload and edge per period; the rest are oneshot
    /// shapes at this bound.
    fn periodic(&self) -> bool {
        self.mode == 2 || self.mode == 3
    }

    fn status_byte(&self) -> u8 {
        ((self.out as u8) << 7)
            | ((!self.loaded as u8) << 6)
            | (self.access << 4)
            | (self.mode << 1)
            | self.bcd as u8
    }
}

/// The three-channel part plus a delivery census the leg surfaces
/// in its own log line.
pub struct Pit {
    chans: [Channel; 3],
    /// Census: ch0 IRQ0 edges handed to the leg for pin-2 asserts.
    ch0_edges: u64,
}

impl Pit {
    pub const fn new() -> Self {
        Pit {
            chans: [Channel::new(); 3],
            ch0_edges: 0,
        }
    }

    /// Census: how many IRQ0 edges this part has produced.
    pub fn ch0_edges(&self) -> u64 {
        self.ch0_edges
    }

    /// The leg's feeder gate: once the guest has armed ch0 in a
    /// periodic mode (reload loaded), the PIT -- not the cadence
    /// feeder -- owns IRQ0. Mode-0 arms stay feeder-compatible: a
    /// oneshot cannot sustain a tick source alone.
    pub fn irq0_claimed(&self) -> bool {
        self.chans[0].armed && self.chans[0].loaded && self.chans[0].periodic()
    }

    /// Read-back of a channel's OUT pin for pins/inspection.
    pub fn out(&self, ch: usize) -> bool {
        self.chans[ch].out
    }

    /// `out 0x43` -- the mode/command word. Channel field 0..=2 arms
    /// that channel; field 3 is the read-back command (count and/or
    /// status latches for the masked channels).
    pub fn write_mode(&mut self, cmd: u64) {
        let word = (cmd & 0xFF) as u8;
        let ch = (word >> 6) & 0x3;
        let access = (word >> 4) & 0x3;
        if ch == CMD_READBACK {
            // Read-back: bit5=0 latches counts, bit4=0 latches
            // status, bits 3:1 the channel mask (bit0 reserved).
            for i in 0..3usize {
                if word & (1 << (i + 1)) != 0 {
                    if word & (1 << 5) == 0 {
                        self.chans[i].count_latch = Some(self.chans[i].count as u32);
                    }
                    if word & (1 << 4) == 0 {
                        self.chans[i].status_latch = Some(self.chans[i].status_byte());
                    }
                }
            }
            return;
        }
        let c = &mut self.chans[ch as usize];
        if access == ACCESS_LATCH {
            // Count-latch command: freeze the read-back image.
            c.count_latch = Some(c.count as u32);
            return;
        }
        // Modes 6/7 alias 2/3 on real silicon.
        let mut mode = (word >> 1) & 0x7;
        if mode == 6 {
            mode = 2;
        } else if mode == 7 {
            mode = 3;
        }
        c.mode = mode;
        c.access = access;
        c.bcd = word & 1 != 0;
        c.armed = true;
        c.fired = false;
        c.high_next = false;
        c.lo = 0;
        c.count_latch = None;
        c.status_latch = None;
        // A control word does not stop or clear the counter on
        // silicon: a running channel keeps decrementing the old
        // count in the new mode until the new reload lands; only
        // OUT takes its new initial state immediately.
        c.out = mode == 2 || mode == 3;
    }

    /// BCD-pair decode for BCD-armed reloads (0x9999 max -> 9999).
    fn bcd16(v: u32) -> u32 {
        ((v >> 12) & 0xF) * 1000 + ((v >> 8) & 0xF) * 100 + ((v >> 4) & 0xF) * 10 + (v & 0xF)
    }

    /// `out 0x40..=0x42` -- per-channel data write; the access mode
    /// decides lo-only/hi-only/lo-then-hi assembly. A completed
    /// latch reloads the counter (mode 0 on the next count, modes
    /// 2/3 immediately -- same observable state at exit quantum).
    pub fn write_data(&mut self, ch: usize, value: u64) {
        let v = (value & 0xFF) as u32;
        let c = &mut self.chans[ch];
        let complete = match c.access {
            ACCESS_LO => {
                c.reload = if c.bcd { Self::bcd16(v) } else { v };
                true
            }
            ACCESS_HI => {
                c.reload = if c.bcd { Self::bcd16(v << 8) } else { v << 8 };
                true
            }
            _ => {
                if c.high_next {
                    let mut latch = ((v << 8) | c.lo) & 0xFFFF;
                    if c.bcd {
                        latch = Self::bcd16(latch);
                    }
                    c.reload = latch;
                    c.high_next = false;
                    true
                } else {
                    c.lo = v;
                    c.high_next = true;
                    false
                }
            }
        };
        if complete {
            if c.reload == 0 {
                c.reload = 0x1_0000;
            }
            c.count = u64::from(c.reload);
            c.loaded = true;
            c.fired = false;
            c.out = c.mode == 2 || c.mode == 3;
        }
    }

    /// `in 0x40..=0x42` -- read-back: a pending status latch first,
    /// then the latched count image, else the live count -- all
    /// through the access-mode flip-flop.
    pub fn read_data(&mut self, ch: usize) -> u64 {
        let c = &mut self.chans[ch];
        if let Some(s) = c.status_latch.take() {
            return u64::from(s);
        }
        let image = c.count_latch.unwrap_or(c.count as u32);
        let byte = match c.access {
            ACCESS_LO => image & 0xFF,
            ACCESS_HI => (image >> 8) & 0xFF,
            _ => {
                if c.high_next {
                    (image >> 8) & 0xFF
                } else {
                    image & 0xFF
                }
            }
        };
        match c.access {
            // A LO/HI channel's latch serves its single programmed
            // byte, then releases -- live reads resume next `in`.
            ACCESS_LO | ACCESS_HI => {
                c.count_latch = None;
            }
            _ => {
                c.high_next = !c.high_next;
                // Both bytes of a latched image served -> release it.
                if !c.high_next {
                    c.count_latch = None;
                }
            }
        }
        u64::from(byte & 0xFF)
    }

    /// Advance every armed+loaded channel `ticks` counts and return
    /// the number of ch0 rising edges (IRQ0 pulses) crossed.
    /// Periodic modes re-arm at wrap and edge per period; oneshot
    /// shapes edge once at expiry then sit quiet until a re-arm --
    /// the `fired` latch, like the HPET oneshot's.
    pub fn advance(&mut self, ticks: u64) -> u32 {
        let mut edges = 0u32;
        for (i, c) in self.chans.iter_mut().enumerate() {
            if !c.armed || !c.loaded {
                continue;
            }
            let mut t = ticks;
            if c.periodic() {
                let reload = u64::from(c.reload);
                while t >= c.count {
                    t -= c.count;
                    c.count = reload;
                    if i == 0 {
                        edges = edges.saturating_add(1);
                    }
                }
                c.count -= t;
                if c.mode == 2 {
                    // Rate generator: low for the last input clock of
                    // each period, high after the reload/rising edge.
                    c.out = c.count != 1;
                } else if c.mode == 3 {
                    // Square wave: OUT rides high through the
                    // period's upper half and low through the
                    // lower -- the flip lands at N/2 (odd N gives
                    // the (N+1)/2 high phase like silicon).
                    c.out = c.count > reload / 2;
                }
            } else {
                // Oneshot shape: at expiry OUT rises, the edge
                // latches once, and the counter wraps to 0xFFFF
                // and keeps decrementing -- post-expiry read-back
                // returns the wrapped-down image like silicon.
                if !c.fired && t >= c.count {
                    t -= c.count;
                    c.count = 0x1_0000;
                    c.fired = true;
                    c.out = true;
                    if i == 0 {
                        edges = edges.saturating_add(1);
                    }
                }
                c.count = c.count.saturating_sub(t);
            }
        }
        self.ch0_edges += u64::from(edges);
        edges
    }
}

//! Guest-visible HPET at `0xFED0_0000` for the linux_leg carrier
//! (w11-hpet-ioapic). The register block guests actually program:
//! GEN_CAP / GEN_CFG / GEN_INT_STATUS / MAIN_CNT plus three timer
//! blocks (CFG + COMP each), legacy-replacement capable.
//!
//! The counter's clock is the leg's service-latency convention (the
//! `Pit2` class): one serviced `SYS_VCPU_RUN` exit ~= 10 ms of
//! emulated time, so `advance` debits [`HPET_TICKS_PER_EXIT`] at the
//! advertised 100 MHz -- honest emulated time, not wall time (ADR sect. 
//! "time source").
//!
//! Comparator fires are returned to the caller as route pins; the leg
//! hands them to `ioapic_guest::IoApic::assert_line`, which owns the
//! REDTBL decode -> inject decision. Level-triggered interrupt status
//! sits in GEN_INT_STATUS (bit per timer) until software writes 1 to
//! clear.

pub const HPET_GPA: u64 = 0xFED0_0000;
pub const HPET_WINDOW: u64 = 0x1000;

/// Register offsets within the window.
pub const GEN_CAP: u64 = 0x000;
pub const GEN_CFG: u64 = 0x010;
pub const GEN_INT_STATUS: u64 = 0x020;
pub const MAIN_CNT: u64 = 0x0F0;
pub const TIMER_BASE: u64 = 0x100;
pub const TIMER_STRIDE: u64 = 0x20;
pub const TIMER_CFG_OFF: u64 = 0x00;
pub const TIMER_COMP_OFF: u64 = 0x08;

pub const TIMER_COUNT: usize = 3;
/// Advertised counter period: 10_000_000 fs = 100 MHz.
pub const COUNTER_CLK_PERIOD_FS: u64 = 10_000_000;
/// Counter debit per serviced exit -- the Pit2-class 10 ms quantum
/// (`PIT2_TICKS_PER_EXIT = 11_932` at 1.19318 MHz) at this part's
/// 100 MHz.
pub const HPET_TICKS_PER_EXIT: u64 = 1_000_000;

// GEN_CAP bit fields (vendor/rev leg fixed: 0x8086 / 0).
const CAP_REV: u64 = 0;
const CAP_NUM_TIM: u64 = ((TIMER_COUNT as u64) - 1) << 8;
const CAP_COUNT_SIZE: u64 = 1 << 13; // 64-bit counter
const CAP_LEG_RT: u64 = 1 << 15;
const CAP_VENDOR: u64 = 0x8086 << 16;
const CAP_PERIOD: u64 = COUNTER_CLK_PERIOD_FS << 32;
pub const GEN_CAP_VALUE: u64 =
    CAP_REV | CAP_NUM_TIM | CAP_COUNT_SIZE | CAP_LEG_RT | CAP_VENDOR | CAP_PERIOD;

// GEN_CFG bits.
pub const CFG_ENABLE: u64 = 1 << 0;
pub const CFG_LEG_RT: u64 = 1 << 1;

// Timer Tn_CFG fields (guest-writable window; the rest is RO data).
pub const TN_INT_TYPE_LEVEL: u64 = 1 << 1;
pub const TN_INT_ENB: u64 = 1 << 2;
pub const TN_TYPE_PERIODIC: u64 = 1 << 3; // RO cap bit (advertised = supported)
pub const TN_PER_INT_CAP: u64 = 1 << 4; // RO cap
pub const TN_SIZE_CAP: u64 = 1 << 5; // RO cap: 64-bit
pub const TN_VAL_SET: u64 = 1 << 6;
pub const TN_32MODE: u64 = 1 << 8;
pub const TN_ROUTE_SHIFT: u64 = 9;
pub const TN_ROUTE_MASK: u64 = 0x1F << TN_ROUTE_SHIFT;
/// Writable window of Tn_CFG: type/enb/periodic-mode/val_set/32mode/
/// route. Periodic-mode bit (3) is writable *as the mode selector*
/// because PER_INT_CAP is advertised -- the cap bits (4,5) stay RO.
pub const TN_CFG_WRITABLE: u64 =
    TN_INT_TYPE_LEVEL | TN_INT_ENB | TN_TYPE_PERIODIC | TN_VAL_SET | TN_32MODE | TN_ROUTE_MASK;
/// RO cap bits OR'd into every Tn_CFG read: periodic capable + 64-bit
/// counter (the mode-select bit 3 itself is the writable half).
pub const TN_CFG_RO: u64 = TN_PER_INT_CAP | TN_SIZE_CAP;
/// int_route_cap (cfg bits 32-63): pins 0-23 routable.
pub const TN_ROUTE_CAP: u64 = 0x00FF_FFFF << 32;

/// One comparator's state. `accum` is the armed period;
/// `val_set_period_next` is the internal two-phase marker: after the
/// first COMP write under TN_VAL_SET lands the comparator (and
/// self-clears the visible bit), the next COMP write programs the
/// period. Each periodic fire adds `accum` to the comparator;
/// `accum == 0` (incl. a genuine zero period) fires once like a
/// oneshot.
#[derive(Clone, Copy)]
pub struct Timer {
    pub cfg: u64,
    pub comp: u64,
    pub accum: u64,
    /// VAL_SET two-phase tracker: true while the next COMP write is the
    /// *period* (the comparator write already landed and self-cleared
    /// the visible bit). Set by the comparator write, cleared by the
    /// period write or a fresh VAL_SET arm.
    val_set_period_next: bool,
    /// Oneshot fire latch -- a fired oneshot stays quiet until COMP is
    /// reprogrammed.
    fired: bool,
}

impl Timer {
    const fn new() -> Self {
        Timer {
            cfg: 0,
            comp: 0,
            accum: 0,
            val_set_period_next: false,
            fired: false,
        }
    }
    fn enabled(&self) -> bool {
        self.cfg & TN_INT_ENB != 0
    }
    fn periodic(&self) -> bool {
        self.cfg & TN_TYPE_PERIODIC != 0
    }
    fn level(&self) -> bool {
        self.cfg & TN_INT_TYPE_LEVEL != 0
    }
}

/// A comparator fire surfaced to the leg: which IO-APIC pin and
/// whether the line is level-triggered (the IO-APIC's RTE decides the
/// final semantics; this is the timer's own config for the census).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fire {
    pub timer: usize,
    pub pin: u8,
    pub level: bool,
}

/// The register block + counter + comparators + bookkeeping census
/// (`fired` counts fires so the leg can print a one-line verdict).
pub struct Hpet {
    gen_cfg: u64,
    gen_int_status: u64,
    counter: u64,
    timers: [Timer; TIMER_COUNT],
    fired: u64,
}

impl Hpet {
    pub const fn new() -> Self {
        Hpet {
            gen_cfg: 0,
            gen_int_status: 0,
            counter: 0,
            timers: [Timer::new(); TIMER_COUNT],
            fired: 0,
        }
    }

    pub fn fired(&self) -> u64 {
        self.fired
    }
    pub fn counter(&self) -> u64 {
        self.counter
    }

    /// The leg's feeder gate: once the guest has armed timer0 on the
    /// legacy-replacement route, the HPET -- not the PIT IRQ0 feeder --
    /// owns the tick.
    pub fn legacy_irq0_claimed(&self) -> bool {
        self.gen_cfg & CFG_ENABLE != 0
            && self.gen_cfg & CFG_LEG_RT != 0
            && self.timers[0].enabled()
    }

    /// Which IO-APIC pin a fired timer drives: leg-rt routes timer0 ->
    /// pin 2 (the IRQ0 override) and timer1 -> pin 8 (RTC); otherwise
    /// the timer's int_route_cnf field, pinned to the 24-line cap.
    /// Takes the cfg directly so `advance`'s mutable walk never
    /// double-borrows the timer array.
    fn route_pin(gen_cfg: u64, t: usize, cfg: u64) -> Option<u8> {
        if gen_cfg & CFG_LEG_RT != 0 && t == 0 {
            return Some(2);
        }
        if gen_cfg & CFG_LEG_RT != 0 && t == 1 {
            return Some(8);
        }
        let pin = ((cfg & TN_ROUTE_MASK) >> TN_ROUTE_SHIFT) as u8;
        if pin < 24 {
            Some(pin)
        } else {
            None
        }
    }

    /// Advance the counter `ticks` (the leg's per-exit quantum);
    /// returns the fires to route, up to TIMER_COUNT.
    pub fn advance(&mut self, ticks: u64) -> ([Option<Fire>; TIMER_COUNT], usize) {
        let mut fires = [None; TIMER_COUNT];
        let mut n = 0usize;
        if self.gen_cfg & CFG_ENABLE == 0 {
            return (fires, 0);
        }
        let prev = self.counter;
        self.counter = self.counter.wrapping_add(ticks);
        for (t, timer) in self.timers.iter_mut().enumerate() {
            if !timer.enabled() || timer.comp == 0 {
                continue;
            }
            // Crossing test: comp in (prev, counter] fires; an enabled
            // comparator with comp <= counter fires on the first advance
            // after arm (F-W11HI-REV-2 — the honest "fire immediately"
            // case: hardware fires when the counter equals-or-passes the
            // comparator, so a comp programmed at-or-behind a running
            // counter must not stay armed-but-dead forever).
            let crossed = if self.counter >= prev {
                (timer.comp > prev && timer.comp <= self.counter)
                    || timer.comp <= prev
            } else {
                // counter wrapped (64-bit)
                timer.comp > prev || timer.comp <= self.counter
            };
            if !crossed {
                continue;
            }
            if timer.periodic() {
                // Period is the value the guest last wrote while
                // VAL_SET was set; a zero period fires once (guest bug,
                // but hardware-like: treat as oneshot).
                if timer.accum != 0 {
                    timer.comp = timer.comp.wrapping_add(timer.accum);
                }
            } else {
                if timer.fired {
                    continue;
                }
                timer.fired = true;
            }
            if timer.level() {
                self.gen_int_status |= 1 << t;
            }
            if let Some(pin) = Self::route_pin(self.gen_cfg, t, timer.cfg) {
                fires[n] = Some(Fire {
                    timer: t,
                    pin,
                    level: timer.level(),
                });
                n += 1;
            }
            self.fired += 1;
        }
        (fires, n)
    }

    /// The 8-byte register slot containing `off` -- guests access the
    /// file in dwords, so a read/write at `reg+4` addresses the slot's
    /// high half. Returns `None` for unmapped offsets.
    fn slot(off: u64) -> Option<u64> {
        match off {
            0x00..=0x07 => Some(GEN_CAP),
            0x10..=0x17 => Some(GEN_CFG),
            0x20..=0x27 => Some(GEN_INT_STATUS),
            0xF0..=0xF7 => Some(MAIN_CNT),
            o if o >= TIMER_BASE && o < TIMER_BASE + TIMER_STRIDE * TIMER_COUNT as u64 => {
                let rel = o - TIMER_BASE;
                let roff = rel % TIMER_STRIDE;
                match roff {
                    0..=7 => Some(o - roff + TIMER_CFG_OFF),
                    8..=15 => Some(o - (roff - TIMER_COMP_OFF)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The qword backing a slot (timer CFG reads OR in the RO cap
    /// fields; reserved slots read 0).
    fn reg_read(&self, slot: u64) -> u64 {
        match slot {
            GEN_CAP => GEN_CAP_VALUE,
            GEN_CFG => self.gen_cfg,
            GEN_INT_STATUS => self.gen_int_status,
            MAIN_CNT => self.counter,
            s if s >= TIMER_BASE => {
                let t = ((s - TIMER_BASE) / TIMER_STRIDE) as usize;
                let timer = &self.timers[t];
                if s % TIMER_STRIDE == TIMER_CFG_OFF {
                    (timer.cfg & TN_CFG_WRITABLE) | TN_CFG_RO | TN_ROUTE_CAP
                } else {
                    // Tn_COMP
                    if timer.cfg & TN_32MODE != 0 {
                        timer.comp & 0xFFFF_FFFF
                    } else {
                        timer.comp
                    }
                }
            }
            _ => 0,
        }
    }

    /// Apply a (fully merged) qword write to a slot. Field masks and
    /// write-1-to-clear semantics live here; the caller composes the
    /// qword so partial-width writes land in the right half.
    fn reg_write(&mut self, slot: u64, merged: u64, raw: u64) {
        match slot {
            GEN_CFG => self.gen_cfg = merged & 0x3,
            GEN_INT_STATUS => {
                // W1C -- the *written* bits clear, never the untouched
                // half a dword write carried through the merge.
                self.gen_int_status &= !raw;
            }
            MAIN_CNT => self.counter = merged,
            s if s >= TIMER_BASE => {
                let t = ((s - TIMER_BASE) / TIMER_STRIDE) as usize;
                let timer = &mut self.timers[t];
                if s % TIMER_STRIDE == TIMER_CFG_OFF {
                    let was_val_set = timer.cfg & TN_VAL_SET != 0;
                    timer.cfg = (timer.cfg & !TN_CFG_WRITABLE) | (merged & TN_CFG_WRITABLE);
                    // Re-arming VAL_SET starts a fresh two-phase sequence:
                    // the next COMP write reads as the comparator.
                    if timer.cfg & TN_VAL_SET != 0 && !was_val_set {
                        timer.val_set_period_next = false;
                    }
                } else {
                    let mut val = merged;
                    if timer.cfg & TN_32MODE != 0 {
                        val &= 0xFFFF_FFFF;
                    }
                    if timer.val_set_period_next && timer.periodic() {
                        // Second write of the VAL_SET sequence: programs
                        // the period only (the comparator landed on the
                        // first write).
                        timer.accum = val;
                        timer.val_set_period_next = false;
                    } else if timer.cfg & TN_VAL_SET != 0 && timer.periodic() {
                        // VAL_SET two-phase sequence (F-W11HI-REV-3):
                        // the first COMP write programs the comparator
                        // and hardware self-clears TN_VAL_SET; it also
                        // arms the period with the same value so the
                        // canonical single-write periodic setup (the
                        // impl pin's COMP=2M-then-fire case — real
                        // guests program periodic with one write)
                        // reloads correctly. A second write re-arms the
                        // period alone (above).
                        timer.comp = val;
                        timer.accum = val;
                        timer.cfg &= !TN_VAL_SET;
                        timer.val_set_period_next = true;
                    } else {
                        timer.comp = val;
                    }
                    timer.fired = false;
                }
            }
            _ => {}
        }
    }

    /// MMIO read; `size` in bytes (4 or 8 -- dword reads dominate, a
    /// 64-bit `movq` read returns both halves). Out-of-window and
    /// reserved offsets read 0.
    pub fn mmio_read(&self, off: u64, size: u8) -> u64 {
        let Some(slot) = Self::slot(off) else { return 0 };
        let shift = (off - slot) * 8;
        let mask = if size >= 8 { u64::MAX } else { (1u64 << (size * 8)) - 1 };
        (self.reg_read(slot) >> shift) & mask
    }

    /// MMIO write; non-register offsets and RO fields are dropped.
    pub fn mmio_write(&mut self, off: u64, value: u64, size: u8) {
        let Some(slot) = Self::slot(off) else { return };
        let shift = (off - slot) * 8;
        let mask = if size >= 8 { u64::MAX } else { (1u64 << (size * 8)) - 1 };
        let merged = (self.reg_read(slot) & !(mask << shift)) | ((value & mask) << shift);
        self.reg_write(slot, merged, (value & mask) << shift);
    }
}

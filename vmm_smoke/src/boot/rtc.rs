//! Guest-visible MC146818 RTC/CMOS at ports `0x70`/`0x71` for the
//! linux_leg carrier (w12-pit-rtc) -- the index/data register file a
//! guest probes for wall-clock time (BCD seconds/minutes/hours/
//! day/month/year), the divider+periodic interrupt (IRQ8), and the
//! NMI-enable bit carried in the index latch's bit 7.
//!
//! Time source: the same service-latency convention the PIT/HPET
//! legs use -- one serviced `SYS_VCPU_RUN` exit ~= 10 ms, debited to
//! the RTC's 32768 Hz divider input as
//! [`RTC_MILLITICKS_PER_EXIT`] (327.68 ticks in milli-tick units so
//! the fractional residue accumulates honestly instead of
//! truncating ~68 ticks every 100 exits).
//!
//! Interrupt path: `advance` returns the IRQ8 assertion count --
//! one per periodic-divider fire while RegB.PIE, plus one per
//! update-ended second boundary while RegB.UIE -- and the leg hands
//! each to `ioapic_guest::IoApic::assert_line(RTC_IRQ_PIN)` under
//! the same IF gate every device line rides. Alarm (AIE/AF) matches
//! are stored state, not fired -- the named bound (no leg consumer
//! programs an alarm); `RegC` still reports and clears PF/UF
//! hardware-true.
//!
//! Clock fields advance under `!SET` with proleptic-Gregorian
//! rollover (leap years honored) and re-encode on read per RegB.DM
//! (binary vs BCD) and RegB.24/12 -- the guest's `mc146818`
//! readers see the shapes real silicon emits.

/// Index port -- bits 6:0 select the register, bit 7 is the
/// NMI-enable flag (set = NMI disabled; honored by persisting it
/// and answering `nmi_disabled`).
pub const RTC_INDEX_PORT: u16 = 0x70;
/// Data port -- reads/writes the register the index selects.
pub const RTC_DATA_PORT: u16 = 0x71;
/// IRQ8's IO-APIC line (identity-mapped -- no MADT ISO override).
pub const RTC_IRQ_PIN: u8 = 8;

/// Divider-input debit per serviced exit in milli-ticks: the
/// `Pit2`-class ~10 ms service quantum at 32768 Hz is 327.68
/// ticks -- 1/1000-tick resolution keeps the residue honest.
pub const RTC_MILLITICKS_PER_EXIT: u64 = 327_680;

// Register indices in the 128-byte file.
pub const REG_SECONDS: u8 = 0x00;
pub const REG_SECONDS_ALARM: u8 = 0x01;
pub const REG_MINUTES: u8 = 0x02;
pub const REG_MINUTES_ALARM: u8 = 0x03;
pub const REG_HOURS: u8 = 0x04;
pub const REG_HOURS_ALARM: u8 = 0x05;
pub const REG_DOW: u8 = 0x06;
pub const REG_DOM: u8 = 0x07;
pub const REG_MONTH: u8 = 0x08;
pub const REG_YEAR: u8 = 0x09;
pub const REG_A: u8 = 0x0A;
pub const REG_B: u8 = 0x0B;
pub const REG_C: u8 = 0x0C;
pub const REG_D: u8 = 0x0D;
/// Century byte (the ACPI-era extension at 0x32).
pub const REG_CENTURY: u8 = 0x32;

// RegA fields.
const REGA_UIP: u8 = 1 << 7;
const REGA_RATE_MASK: u8 = 0x0F;
// RegB fields.
pub const REGB_SET: u8 = 1 << 7;
pub const REGB_PIE: u8 = 1 << 6;
pub const REGB_AIE: u8 = 1 << 5;
pub const REGB_UIE: u8 = 1 << 4;
pub const REGB_DM_BINARY: u8 = 1 << 2;
pub const REGB_24H: u8 = 1 << 1;
// RegC fields (read clears).
pub const REGC_IRQF: u8 = 1 << 7;
pub const REGC_PF: u8 = 1 << 6;
pub const REGC_AF: u8 = 1 << 5;
pub const REGC_UF: u8 = 1 << 4;
// RegD.
const REGD_VRT: u8 = 1 << 7;

/// Power-on wall clock -- a fixed, deterministic date (the model
/// has no host wall clock; named honestly).
const SEED: (u8, u8, u8, u8, u8, u8) = (0, 0, 0, 4, 1, 1); // Thu 2026-01-01 00:00:00
const SEED_YEAR: u8 = 26;
const SEED_CENTURY: u8 = 0x20;

fn bin_to_bcd(v: u8) -> u8 {
    (v / 10) << 4 | (v % 10)
}

fn bcd_to_bin(v: u8) -> u8 {
    (v >> 4) * 10 + (v & 0x0F)
}

/// Days in `month` of year `2000 + year` (proleptic Gregorian).
fn month_days(year: u8, month: u8) -> u8 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 => {
            let y = 2000 + u32::from(year);
            if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 31,
    }
}

/// The index latch, the register file, the divider/periodic
/// accumulators, and the wall-clock fields plus a delivery census
/// the leg surfaces in its log line.
pub struct Rtc {
    index: u8,
    reg_a: u8,
    reg_b: u8,
    reg_c: u8,
    cmos: [u8; 128],
    /// Fractional divider residue in milli-ticks (< 1000).
    div_mticks: u64,
    /// Divider ticks into the current second (< 32768).
    sec_ticks: u32,
    /// Free-running divider phase, independent of the selected output tap.
    per_acc: u64,
    /// Census: emulated seconds the clock has advanced.
    seconds_elapsed: u64,
    /// Census: IRQ8 assertions handed to the leg.
    irq_fires: u64,
    sec: u8,
    min: u8,
    hour: u8,
    dow: u8,
    dom: u8,
    month: u8,
    year: u8,
}

impl Rtc {
    pub const fn new() -> Self {
        Rtc {
            index: 0,
            reg_a: 0x26, // 32768 Hz divider running, rate 6 (1024 Hz)
            reg_b: 0x02, // 24h mode, BCD data (the power-on default)
            reg_c: 0,
            cmos: {
                let mut c = [0u8; 128];
                // The BIOS-convention century byte at 0x32 is plain
                // CMOS RAM like 0x0E..=0x31: it stores and reads
                // verbatim (DM applies to the ten calendar
                // registers only), seeded once at power-on.
                c[REG_CENTURY as usize] = SEED_CENTURY;
                c
            },
            div_mticks: 0,
            sec_ticks: 0,
            per_acc: 0,
            seconds_elapsed: 0,
            irq_fires: 0,
            sec: SEED.0,
            min: SEED.1,
            hour: SEED.2,
            dow: SEED.3,
            dom: SEED.4,
            month: SEED.5,
            year: SEED_YEAR,
        }
    }

    /// Census: IRQ8 assertions produced.
    pub fn irq_fires(&self) -> u64 {
        self.irq_fires
    }
    /// Census: wall-clock seconds elapsed under the emulated quantum.
    pub fn seconds_elapsed(&self) -> u64 {
        self.seconds_elapsed
    }
    /// The NMI-enable bit (index bit 7) -- 1 = NMI disabled.
    pub fn nmi_disabled(&self) -> bool {
        self.index & 0x80 != 0
    }
    /// The raw index latch for the 0x70 read-back leg.
    pub fn index_byte(&self) -> u8 {
        self.index
    }

    /// `out 0x70` -- bits 6:0 select the register; bit 7 is the
    /// NMI-enable flag, honored by persisting it.
    pub fn write_index(&mut self, value: u64) {
        self.index = (value & 0xFF) as u8;
    }

    /// `out 0x71` -- write the selected register. Time registers
    /// decode per DM into the wall-clock fields; A/B land verbatim
    /// (UIP is read-only); C/D are read-only on real silicon; the
    /// rest is CMOS RAM.
    pub fn write_data(&mut self, value: u64) {
        let v = (value & 0xFF) as u8;
        let idx = self.index & 0x7F;
        let binary = self.reg_b & REGB_DM_BINARY != 0;
        let dec = |v: u8| if binary { v } else { bcd_to_bin(v) };
        match idx {
            REG_SECONDS => self.sec = dec(v).min(59),
            REG_MINUTES => self.min = dec(v).min(59),
            REG_HOURS => {
                let mut h = dec(v & 0x7F);
                if self.reg_b & REGB_24H == 0 {
                    // 12h mode: bit7 is PM.
                    h = if v & 0x80 != 0 {
                        if h % 12 == 0 { 12 } else { h % 12 + 12 }
                    } else {
                        h % 12
                    };
                }
                self.hour = h.min(23);
            }
            REG_DOW => self.dow = dec(v).clamp(1, 7),
            REG_DOM => self.dom = dec(v).clamp(1, 31),
            REG_MONTH => self.month = dec(v).clamp(1, 12),
            REG_YEAR => self.year = dec(v),
            REG_A => {
                let was_reset = self.reg_a & 0x60 == 0x60;
                self.reg_a = v & 0x7F;
                if self.reg_a & 0x60 == 0x60 {
                    // DV=110/111 holds the divider chain in reset.
                    self.div_mticks = 0;
                    self.per_acc = 0;
                    self.sec_ticks = 0;
                } else if was_reset {
                    // MC146818: first calendar update after release is 0.5 s.
                    self.sec_ticks = 16_384;
                }
            }
            REG_B => {
                self.reg_b = v;
                // Entering SET mid-second drops the in-flight
                // partial second like silicon does.
                if v & REGB_SET != 0 {
                    self.sec_ticks = 0;
                }
            }
            REG_C | REG_D => {}
            _ => self.cmos[idx as usize] = v,
        }
    }

    /// `in 0x71` -- read the selected register. RegC reads the flag
    /// byte then clears it (the hardware IRQ-acknowledge semantic);
    /// RegD reports VRT.
    pub fn read_data(&mut self) -> u64 {
        let idx = self.index & 0x7F;
        let binary = self.reg_b & REGB_DM_BINARY != 0;
        let enc = |v: u8| if binary { v } else { bin_to_bcd(v) };
        u64::from(match idx {
            REG_SECONDS => enc(self.sec),
            REG_MINUTES => enc(self.min),
            REG_HOURS => {
                if self.reg_b & REGB_24H != 0 {
                    enc(self.hour)
                } else {
                    let pm = self.hour >= 12;
                    let h12 = match self.hour % 12 {
                        0 => 12,
                        h => h,
                    };
                    enc(h12) | ((pm as u8) << 7)
                }
            }
            REG_DOW => enc(self.dow),
            REG_DOM => enc(self.dom),
            REG_MONTH => enc(self.month),
            REG_YEAR => enc(self.year),
            REG_A => {
                // UIP: 244 us before the second boundary ~= the last
                // 8 divider ticks; 0 while SET (updates halted).
                let uip = if self.reg_b & REGB_SET == 0 && self.sec_ticks >= 32760 {
                    REGA_UIP
                } else {
                    0
                };
                uip | (self.reg_a & !REGA_UIP)
            }
            REG_B => self.reg_b,
            REG_C => {
                // IRQF is the OR of the enabled flag sources; the
                // read then clears every flag bit like hardware.
                let mut c = self.reg_c & 0x70;
                if (self.reg_c & REGC_PF != 0 && self.reg_b & REGB_PIE != 0)
                    || (self.reg_c & REGC_AF != 0 && self.reg_b & REGB_AIE != 0)
                    || (self.reg_c & REGC_UF != 0 && self.reg_b & REGB_UIE != 0)
                {
                    c |= REGC_IRQF;
                }
                self.reg_c = 0;
                c
            }
            REG_D => REGD_VRT,
            _ => self.cmos[idx as usize],
        })
    }

    /// Advance the divider input `mticks` milli-ticks and return the
    /// number of IRQ8 assertions crossed: one per periodic fire
    /// while PIE, plus one per second boundary while UIE. Flag bits
    /// land in RegC regardless of routing (silicon sets PF even
    /// when the IRQ is masked off the bus) -- the leg decides the
    /// pin assertion.
    pub fn advance(&mut self, mticks: u64) -> u32 {
        if self.reg_a & 0x60 == 0x60 {
            return 0;
        }
        self.div_mticks += mticks;
        let ticks = self.div_mticks / 1000;
        self.div_mticks %= 1000;
        let mut fires = 0u32;

        // Periodic interrupt: RS divides the 32768 Hz input by
        // 2^(RS-1) -- the fire period is `1 << (RS-1)` divider
        // ticks and the fire rate `32768 >> (RS-1)` Hz (RS=6 -> 32
        // ticks -> 1024 Hz; RS=11 -> 1024 ticks -> 32 Hz).
        let rate = self.reg_a & REGA_RATE_MASK;
        let phase = self.per_acc;
        // Output selection never invents elapsed clocks. Keep the chain
        // running with RS=0 as well; a rate change selects another tap.
        self.per_acc = (self.per_acc + ticks) % 32_768;
        let period = match rate {
            0 => None,
            // 32.768 kHz time-base aliases from MC146818 Table 5.
            1 => Some(128),
            2 => Some(256),
            _ => Some(1u64 << (u32::from(rate) - 1)),
        };
        if let Some(period) = period {
            let n = (phase % period + ticks) / period;
            if n > 0 {
                self.reg_c |= REGC_PF;
                if self.reg_b & REGB_PIE != 0 {
                    fires = fires.saturating_add(n.min(u64::from(u32::MAX)) as u32);
                }
            }
        }

        // Wall clock: SET halts the time-of-day update (the divider
        // and periodic legs keep running).
        if self.reg_b & REGB_SET == 0 {
            self.sec_ticks = self.sec_ticks.wrapping_add(ticks as u32);
            let whole = self.sec_ticks / 32768;
            self.sec_ticks %= 32768;
            if whole > 0 {
                self.seconds_elapsed += u64::from(whole);
                self.tick_seconds(whole);
                self.reg_c |= REGC_UF;
                if self.reg_b & REGB_UIE != 0 {
                    // UF pulses once per second boundary crossed.
                    fires = fires.saturating_add(whole);
                }
            }
        }

        self.irq_fires += u64::from(fires);
        fires
    }

    /// Advance the wall-clock fields `n` seconds with full rollover.
    fn tick_seconds(&mut self, mut n: u32) {
        while n > 0 {
            n -= 1;
            self.sec += 1;
            if self.sec >= 60 {
                self.sec = 0;
                self.min += 1;
                if self.min >= 60 {
                    self.min = 0;
                    self.hour += 1;
                    if self.hour >= 24 {
                        self.hour = 0;
                        self.dow = self.dow % 7 + 1;
                        self.dom += 1;
                        if self.dom > month_days(self.year, self.month) {
                            self.dom = 1;
                            self.month += 1;
                            if self.month > 12 {
                                self.month = 1;
                                self.year = self.year.wrapping_add(1);
                            }
                        }
                    }
                }
            }
        }
    }
}

//! Pins for lane `w12-pit-rtc` -- the legacy timing path every guest
//! probes: the i8254 PIT (ports 0x40-0x43, ch0 periodic IRQ0) and
//! the MC146818 RTC/CMOS (ports 0x70/0x71, BCD wall clock, divider +
//! periodic IRQ8, index-latch NMI bit) in the `vmm_smoke` harness.
//!
//!   * `vmm_smoke/src/boot/pit.rs` -- the full three-channel 8254:
//!     mode-command decode (channel select, lo/hi access, modes
//!     0-5 + read-back), reload latch, running count, latch/status
//!     read-back. ch0 periodic edges ride IO-APIC pin 2 (the MADT
//!     ISO's IRQ0->GSI2); `irq0_claimed` suppresses the W9 cadence
//!     feeder once a periodic arm lands. Counter debits
//!     `PIT_TICKS_PER_EXIT` = 11_932 per serviced exit -- the
//!     Pit2-class ~10 ms quantum at 1.19318 MHz.
//!   * `vmm_smoke/src/boot/rtc.rs` -- the MC146818 register file:
//!     index/data ports, BCD/binary wall clock with Gregorian
//!     rollover, divider + periodic IRQ8 (32768>>RS-1), RegC flag
//!     read-clears, RegD VRT, NMI-enable bit in the index latch.
//!     Divider debits `RTC_MILLITICKS_PER_EXIT` = 327_680 mticks
//!     (327.68 ticks) per serviced exit.
//!
//! Routing: fires assert `ioapic_guest` lines under the same
//! RFLAGS.IF drain the HPET's ride; both legs gate off while
//! `hpet.legacy_irq0_claimed()` (LEG_RT disconnects IRQ0/IRQ8 from
//! the legacy parts on silicon). Ch2 port traffic stays on the
//! pinned `Pit2` calibration consumer; the command byte's channel
//! field decides. No ACPI surface change: PIT/RTC are port-probed
//! legacy ISA parts, not table-discovered (the HW-reduced FADT
//! keeps its flags verbatim).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_boot::ioapic_guest::{self, IoApic, IoOutcome};
    use crate::vmm_boot::pit::{self, Pit};
    use crate::vmm_boot::rtc::{self, Rtc};

    const PIT_RS: &str = "vmm_smoke/src/boot/pit.rs";
    const RTC_RS: &str = "vmm_smoke/src/boot/rtc.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const MOD_RS: &str = "vmm_smoke/src/boot/mod.rs";
    const LANE_DOC: &str = "docs/tracku/W12_PIT_RTC.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w12-pit-rtc.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// The command-byte channel field decides the route: ch2 stays on
    /// the Pit2 consumer, ch0/ch1 and read-back land on the model.
    #[test]
    fn pit_command_channel_decode() {
        assert_eq!(pit::cmd_channel(0x36), 0); // ch0 lo/hi mode 3
        assert_eq!(pit::cmd_channel(0xB4), 2); // ch2 lo/hi mode 2
        assert_eq!(pit::cmd_channel(0xB0), 2); // ch2 lo/hi mode 0
        assert_eq!(pit::cmd_channel(0xE0), 3); // read-back cmd
                                               // Mode-command with access==0 is the count latch, not an arm.
        let mut p = Pit::new();
        p.write_mode(0x00); // ch0, access field 0 -> count latch
        assert!(!p.irq0_claimed(), "a latch command is not an arm");
    }

    /// ch0 mode-3 arm + reload -> periodic edges at the reload period
    /// against the per-exit quantum; the claim flips the feeder gate.
    #[test]
    fn pit_ch0_mode3_periodic_edges() {
        let mut p = Pit::new();
        assert_eq!(p.advance(pit::PIT_TICKS_PER_EXIT), 0);
        p.write_mode(0x36); // ch0, lo/hi, mode 3
        assert!(!p.irq0_claimed(), "mode word alone is not an arm");
        p.write_data(0, 0xA9); // reload 0x04A9 = 1193 -> ~1 kHz
        p.write_data(0, 0x04);
        assert!(p.irq0_claimed());
        // 11_932 ticks / 1193-tick period = 10 edges per exit.
        let edges = p.advance(pit::PIT_TICKS_PER_EXIT);
        assert_eq!(edges, 10, "edges={edges}");
        assert_eq!(p.ch0_edges(), 10);
    }

    /// Mode 0 is a oneshot: one edge at expiry, then quiet until a
    /// re-arm -- and it must NOT claim the feeder's line.
    #[test]
    fn pit_ch0_mode0_oneshot() {
        let mut p = Pit::new();
        p.write_mode(0x30); // ch0, lo/hi, mode 0
        p.write_data(0, 0x00);
        p.write_data(0, 0x01); // reload 256
        assert!(!p.irq0_claimed(), "oneshot arms do not own IRQ0");
        assert_eq!(p.advance(100), 0);
        assert_eq!(p.advance(200), 1);
        assert_eq!(p.advance(10_000), 0, "oneshot edge latches");
    }

    /// Count read-back honors the lo/hi flip-flop and the latch
    /// command freezes the read image; the read-back command latches
    /// status (bit6 = null-count before the reload lands).
    #[test]
    fn pit_readback_and_latch() {
        let mut p = Pit::new();
        p.write_mode(0x36); // ch0 lo/hi mode 3
        p.write_data(0, 0x00);
        p.write_data(0, 0x10); // reload 4096
        p.advance(100); // count = 3996 = 0x0F9C
                        // Read-back cmd: bits 5:4 = 0 latch count+status, mask bit1
                        // selects ch0.
        p.write_mode(0xC0 | 0x02);
        // Status byte first: OUT high (mode 3), loaded -> bit6 0,
        // access 3 << 4, mode 3 << 1.
        assert_eq!(p.read_data(0), 0x80 | (3 << 4) | (3 << 1));
        // Latched image: 0x0F9C lo then hi.
        assert_eq!(p.read_data(0), 0x9C);
        assert_eq!(p.read_data(0), 0x0F);
        // Live reads resume at the flip-flop's lo byte after the
        // latch drains.
        assert!(p.read_data(0) <= 0xFF);
    }

    /// The ioapic hand-off: a ch0 edge asserts pin 2 and the RTE's
    /// own vector rides the inject path -- the w11 contract verbatim.
    #[test]
    fn pit_edge_to_ioapic_pin2() {
        let mut p = Pit::new();
        let mut ap = IoApic::new();
        // RTE[2]: edge, unmasked, vector 0x30.
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 2 * 2) as u64, 4);
        ap.mmio_write(ioapic_guest::IOWIN_OFF, 0x30, 4);
        p.write_mode(0x36);
        p.write_data(0, 0x00);
        p.write_data(0, 0x01);
        let edges = p.advance(300);
        assert_eq!(edges, 1);
        assert!(matches!(
            ap.assert_line(pit::PIT_IRQ0_PIN),
            IoOutcome::Inject {
                pin: 2,
                vector: 0x30
            }
        ));
        assert_eq!(ap.take_pending(), Some((2, 0x30)));
    }

    /// RTC index/data round-trip on the BCD wall clock, and the
    /// NMI-enable bit persists in the index latch.
    #[test]
    fn rtc_bcd_wall_clock_and_nmi_bit() {
        let mut r = Rtc::new();
        // Index write: bit7 = NMI disable, bits 6:0 = register.
        r.write_index(0x80 | rtc::REG_SECONDS as u64);
        assert!(r.nmi_disabled());
        assert_eq!(r.read_data(), 0); // seeded 00:00:00
        r.write_index(rtc::REG_YEAR as u64);
        assert_eq!(r.read_data(), 0x26); // BCD 2026
        r.write_index(rtc::REG_MONTH as u64);
        assert_eq!(r.read_data(), 0x01); // January
        r.write_index(rtc::REG_HOURS as u64);
        r.write_data(0x23); // program 23h, BCD
        r.write_index(rtc::REG_HOURS as u64);
        assert_eq!(r.read_data(), 0x23);
        // NMI-enable honored: clear bit7 -> nmi_disabled clears too.
        r.write_index(rtc::REG_SECONDS as u64);
        assert!(!r.nmi_disabled());
    }

    /// Binary-mode (DM) reads and the 12h encoding with the PM bit.
    #[test]
    fn rtc_dm_and_12h_modes() {
        let mut r = Rtc::new();
        r.write_index(rtc::REG_B as u64);
        r.write_data(rtc::REGB_DM_BINARY as u64 | rtc::REGB_24H as u64);
        r.write_index(rtc::REG_YEAR as u64);
        assert_eq!(r.read_data(), 26, "binary mode reads raw");
        // 12h mode: 23h -> 11 PM.
        r.write_index(rtc::REG_B as u64);
        r.write_data(rtc::REGB_DM_BINARY as u64); // 24h clear
        r.write_index(rtc::REG_HOURS as u64);
        r.write_data(0x80 | 11); // 11 PM in 12h encoding -> hour 23
        r.write_index(rtc::REG_HOURS as u64);
        assert_eq!(r.read_data(), 0x80 | 11);
        r.write_index(rtc::REG_HOURS as u64);
        r.write_data(0x80 | 12); // 12 PM -> hour 12
        r.write_index(rtc::REG_HOURS as u64);
        assert_eq!(r.read_data(), 0x80 | 12);
    }

    /// The divider+periodic leg: RS divides the 32768 Hz input by
    /// 2^(RS-1) -- RS=11 runs a 1024-divider-tick period (32 Hz),
    /// so the ~327-tick exits stay quiet until the accumulator
    /// crosses one period, then PF lands and RegC reads IRQF then
    /// clear.
    /// (Re-aim (corr-w12-pit-rtc): the original assert baked the
    /// rate formula `32768 >> (RS-1)` in as the period -- the
    /// F-W12PR-REV-1 inversion; re-pointed at the true period.)
    #[test]
    fn rtc_periodic_irq8_and_regc() {
        let mut r = Rtc::new();
        // Program RegA: 32768 Hz divider, rate 11.
        r.write_index(rtc::REG_A as u64);
        r.write_data(0x20 | 11);
        // Enable PIE.
        r.write_index(rtc::REG_B as u64);
        r.write_data(rtc::REGB_PIE as u64 | 0x02);
        // Re-aim (corr-w12-pit-rtc): RS=11 -> period `1 << 10` =
        // 1024 ticks, so ~327-tick exits cross it only on the 4th.
        for _ in 0..3 {
            assert_eq!(r.advance(rtc::RTC_MILLITICKS_PER_EXIT), 0);
        }
        let fires = r.advance(rtc::RTC_MILLITICKS_PER_EXIT);
        assert_eq!(fires, 1, "fires={fires}");
        assert_eq!(r.irq_fires(), 1);
        r.write_index(rtc::REG_C as u64);
        let c = r.read_data();
        assert_eq!(c & 0xF0, rtc::REGC_IRQF as u64 | rtc::REGC_PF as u64);
        assert_eq!(r.read_data(), 0, "RegC read cleared the flags");
        // PIE off: PF still lands (silicon sets the flag) but no fire.
        r.write_index(rtc::REG_B as u64);
        r.write_data(0x02);
        // Re-aim (corr-w12-pit-rtc): four exits cross one 1024-tick
        // period -> PF latches once while the fire leg stays masked.
        for _ in 0..4 {
            assert_eq!(r.advance(rtc::RTC_MILLITICKS_PER_EXIT), 0);
        }
        r.write_index(rtc::REG_C as u64);
        assert_eq!(r.read_data() & 0x40, 0x40, "PF latched");
    }

    /// Wall clock advances under !SET with rollover, freezes under
    /// SET, and the UIE second-boundary fire counts once.
    #[test]
    fn rtc_seconds_rollover_and_set() {
        let mut r = Rtc::new();
        r.write_index(rtc::REG_SECONDS as u64);
        r.write_data(0x59);
        r.write_index(rtc::REG_MINUTES as u64);
        r.write_data(0x59);
        r.write_index(rtc::REG_HOURS as u64);
        r.write_data(0x23);
        r.write_index(rtc::REG_B as u64);
        r.write_data(rtc::REGB_UIE as u64 | 0x02);
        // ~10 ms per exit -> 100 exits per second; run 105.
        let mut fires = 0u32;
        for _ in 0..105 {
            fires += r.advance(rtc::RTC_MILLITICKS_PER_EXIT);
        }
        assert!(r.seconds_elapsed() >= 1);
        assert!(fires >= 1, "UIE second-boundary fire");
        r.write_index(rtc::REG_SECONDS as u64);
        assert_eq!(r.read_data(), 0);
        r.write_index(rtc::REG_MINUTES as u64);
        assert_eq!(r.read_data(), 0);
        r.write_index(rtc::REG_HOURS as u64);
        assert_eq!(r.read_data(), 0); // wrapped past midnight
        r.write_index(rtc::REG_DOM as u64);
        assert_eq!(r.read_data(), 2); // day advanced
                                      // SET freezes the time-of-day.
        r.write_index(rtc::REG_B as u64);
        r.write_data(rtc::REGB_SET as u64 | 0x02);
        let before = r.seconds_elapsed();
        r.advance(rtc::RTC_MILLITICKS_PER_EXIT * 200);
        assert_eq!(r.seconds_elapsed(), before, "SET halts updates");
        // RegD VRT.
        r.write_index(rtc::REG_D as u64);
        assert_eq!(r.read_data(), 0x80);
    }

    /// The leg's wiring: dispatch arms, per-exit advance, the feeder
    /// gate, the census line, and the module mounts.
    #[test]
    fn leg_wiring_and_source_anchors() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "pit::Pit::new()",
            "rtc::Rtc::new()",
            "pit.advance(pit::PIT_TICKS_PER_EXIT)",
            "rtc.advance(rtc::RTC_MILLITICKS_PER_EXIT)",
            "ioapic.assert_line(pit::PIT_IRQ0_PIN)",
            "ioapic.assert_line(rtc::RTC_IRQ_PIN)",
            "pit.irq0_claimed()",
            "pit::cmd_channel(p1) == 2",
            "rtc.write_index(p1)",
            "rtc.write_data(p1)",
            "pit.write_data(0, p1)",
            "pit.read_data(0)",
            "rtc.read_data()",
            "[vmm_smoke] w12 done: pit_edges=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let boot = read_anchor(MOD_RS);
        for m in ["pub mod pit;", "pub mod rtc;"] {
            assert!(boot.contains(m), "boot/mod.rs missing {m}");
        }
        let p = read_anchor(PIT_RS);
        for needle in [
            "PIT_CH0_PORT: u16 = 0x40",
            "PIT_CMD_PORT: u16 = 0x43",
            "PIT_IRQ0_PIN: u8 = 2",
            "PIT_TICKS_PER_EXIT",
            "irq0_claimed",
            "cmd_channel",
        ] {
            assert!(p.contains(needle), "pit.rs missing {needle}");
        }
        let r = read_anchor(RTC_RS);
        for needle in [
            "RTC_INDEX_PORT: u16 = 0x70",
            "RTC_DATA_PORT: u16 = 0x71",
            "RTC_IRQ_PIN: u8 = 8",
            "RTC_MILLITICKS_PER_EXIT",
            "nmi_disabled",
            "month_days",
        ] {
            assert!(r.contains(needle), "rtc.rs missing {needle}");
        }
    }

    /// Lane doc names the contract, the bounds, and the evidence.
    #[test]
    fn lane_doc_names_contract_and_bounds() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "0x40",
            "0x43",
            "0x70",
            "0x71",
            "mode 3",
            "BCD",
            "IRQ0",
            "IRQ8",
            "NMI",
            "PIT_TICKS_PER_EXIT",
            "RTC_MILLITICKS_PER_EXIT",
            "parked",
        ] {
            assert!(doc.contains(needle), "W12_PIT_RTC.md missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own
    /// sidecar fields, TRACK-U census at the lane tip.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w12-pit-rtc |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w12_pit_rtc;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "feat/w12-pit-rtc", "GATES", "RESULT"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */
            /* Re-aim (w12-pit-rtc): +1 lane END row at tip */ /* Re-aim (corr-w12-pit-rtc): merged tip 551 + ipc-fase3 chain x3 + rev + corr END rows */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_w12_pit_rtc::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}

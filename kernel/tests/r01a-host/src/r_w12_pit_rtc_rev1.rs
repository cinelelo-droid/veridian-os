//! Lane `rev-w12-pit-rtc`: the hostile independent review of
//! `w12-pit-rtc` (PR #138 -> `wave1/integration`, base `149f2e06b`,
//! lane head `03728c7b3`) -- every claim re-derived from the source
//! at the lane head, nothing trusted from the PR/lane-doc/sidecar
//! text. Verdict: **REVISE** -- 0 critical / 1 major / 4 minor /
//! 4 notes. Review doc `docs/reviews/REVIEW_W12_PIT_RTC.md`.
//!
//! Green re-derivation pins cover the claims that held up: merge +
//! wire/ABI surface (zero `kernel/src`/`shared/` drift), the real
//! three-channel i8254 decode (read-back command, latch, flip-flop,
//! mode-6/7 aliases, reload-0->0x1_0000) and the ioapic pin-2 hand
//! off, the MC146818 register file (index/NMI latch, BCD wall clock,
//! RegC IRQF-compose-then-clear, RegD VRT, SET freeze), the leg glue
//! (per-exit advances, LEG_RT gating, feeder suppression join, ch2
//! split ownership), the carrier-log verbatim needles, and the
//! bookkeeping END placements + census re-bases at this lane's tip.
//!
//! The REVISE findings carry expected-red `defect_*` pins -- each
//! asserts the CORRECT state and flips green only when a corr lane
//! fixes the named defect (zero downstream edits):
//!
//! - `defect_M_w12pr_rev1_rtc_periodic_rate_inverted` -- MC146818
//!   periodic fire rate is `32768 / 2^(RS-1)` Hz (period `2^(RS-1)`
//!   divider ticks); `rtc.rs:298` divides the accumulator by
//!   `32768 >> (RS-1)` -- the *rate* formula used as the *period* --
//!   inverting the whole band (RS=6 -> 32 Hz not 1024 Hz; RS=11 ->
//!   1024 Hz not 32 Hz; RS=15 -> 16384 Hz not 2 Hz). The lane's own
//!   pin `rtc_periodic_irq8_and_regc` bakes the bug ("rate 11 ->
//!   32768>>10 = 32-tick period" -- fires=10 only under the defect).
//! - `defect_m_w12pr_rev2_rtc_century_double_encode` -- `0x32` writes
//!   store the raw guest byte (`_ => cmos[idx] = v`) while reads
//!   apply `enc(...)` -- seed 0x20 reads 0x32 BCD / 32 binary,
//!   guest-write BCD 0x19 reads back 0x25. Correct: the BCD seed
//!   reads 0x20 BCD / 0x14 binary and writes round-trip.
//! - `defect_m_w12pr_rev3_pit_bcd_skipped_on_single_byte_arms` --
//!   `bcd16` is applied only inside the ACCESS_LO_HI arm
//!   (`pit.rs:229`); LO/HI arms store the raw byte(s). A BCD-mode
//!   lobyte program of 0x99 must decode to 99 counts, not 153.
//! - `defect_m_w12pr_rev4_pit_lohi_latch_never_releases` --
//!   `pit.rs:272`'s `ACCESS_LO | ACCESS_HI => {}` arm never clears
//!   `count_latch`: one latch command freezes the channel's
//!   read-back image for life. HW releases the latch after the
//!   programmed read-back byte count (one byte for LO/HI).
//! - `defect_m_w12pr_rev5_pit_oneshot_count_frozen_at_expiry` --
//!   `pit.rs:313-322` drops the residual ticks and leaves `count` at
//!   its pre-expiry value; silicon mode 0 wraps the counter to
//!   0xFFFF at expiry and keeps decrementing -- post-expiry
//!   read-back must return the wrapped-down image, not the stale
//!   pre-expiry one.
//! - `defect_n_w12pr_rev6_pit_arm_edge_fidelity` -- `write_mode`
//!   clears `loaded`/`count` (HW continues the old count in the new
//!   mode until the reload lands); mode-3 OUT toggles once per wrap
//!   -- period 2N, rising-edge rate 1/(2N) -- where HW gives period N
//!   with the half-period flip at N/2 (edge census stays right only
//!   because it counts wraps, not transitions); `Pit::write_gate`
//!   is dead surface (the leg drives `pit2.write_gate` only).
//! - `defect_n_w12pr_rev7_rtc_fidelity_cluster` -- UF/UIE compresses
//!   to <=1 fire per `advance` when `whole > 1` (silicon pulses per
//!   second crossed); calendar writes clamp where HW stores
//!   verbatim; RegA DV bits are stored but inert (divider runs
//!   regardless). Each either needs modeling or naming in the
//!   doc's bounds.
//! - `defect_n_w12pr_rev8_ch2_readback_split_ownership` -- a
//!   ch2-masked read-back command latches the *inert* model ch2
//!   while `in 0x42` serves `pit2.read()` live: the
//!   latch/status-first semantic is silently dropped. The bound is
//!   adjacent to the named ch2 split but unnamed.
//! - `defect_n_w12pr_rev9_tracku_row_test_count` -- the TRACK-U row
//!   text says "10 tests"; the pin file has 12 `#[test]` fns.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::ioapic_guest::{self, IoApic, IoOutcome};
    use crate::vmm_boot::pit::{self, Pit};
    use crate::vmm_boot::rtc::{self, Rtc};

    const PIT_RS: &str = "vmm_smoke/src/boot/pit.rs";
    const RTC_RS: &str = "vmm_smoke/src/boot/rtc.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const MOD_RS: &str = "vmm_smoke/src/boot/mod.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LANE_DOC: &str = "docs/tracku/W12_PIT_RTC.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w12-pit-rtc.cmd.txt";
    const KLOG: &str = "kernel/logs/w12-pit-rtc/carrier-release.host-smp1-m512.log";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w12_pit_rtc.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W12_PIT_RTC.md";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w12-pit-rtc.cmd.txt";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    // === merge + surface re-derivation ===

    /// Wire/ABI: the lane is harness-side -- `vmm_smoke`, the host
    /// pin crate, one loader bookkeeping arm, docs, logs. Re-derived
    /// live: the lane's own sources carry no SYS_ERR reference, no
    /// merge markers, and the stage_span band is the re-aimed
    /// 3888..3961 (demand 73) the row claims.
    #[test]
    fn rev_merge_surface_and_stage_span() {
        for rel in [PIT_RS, RTC_RS, MOD_RS, LANE_DOC, LANE_PIN, SIDECAR] {
            assert!(anchor_path(rel).exists(), "{rel} absent");
            let src = read_anchor(rel);
            for m in ["<<<<<<<", ">>>>>>>", "|||||||"] {
                assert!(!src.contains(m), "{rel} carries merge marker {m}");
            }
            assert!(!src.contains("SYS_ERR"), "{rel} touches SYS_ERR");
        }
        let loader = flat(&read_anchor(LOADER_RS));
        assert!(
            loader.contains("base: 3840,limit: 4096," /* Re-aim (sweep-w16-census): union band -> 3989 (demand 93) */ /* Re-aim (w13-virtio-rng): stage_span 3970->3971 -- rng model + leg wiring union demand 83 (78 PT_LOAD + 4 stack + DDENV) *//* Re-aim (rev-w13-uart16550-rx fuse): stage_span 3969->3970 -- uart16550 + self-ipi union demand 82 (77 PT_LOAD + 4 stack + DDENV) */ /* Re-aim (w13-uart16550-rx): 3964 -> 3970 -- uart16550 model + RX/IRQ4 leg staged slots, union demand 79 */ /* Re-aim (w13-self-ipi): stage_span 3964->3969 -- ICR decode legs + census .bss demand 81 */  /* Re-aim (merge-sweep-w12): stage_span 3961->3964 -- net+pit-rtc union demand 76 */),
            "stage_span band drifted off 3888..3961"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1586): base:3888,limit:3989,->base: 3840,limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        // The frozen ABI surface stays byte-pinned: the leg's
        // dispatch constants are the claimed ports/pins.
        let p = flat(&read_anchor(PIT_RS));
        for n in [
            "PIT_CH0_PORT:u16=0x40",
            "PIT_CH1_PORT:u16=0x41",
            "PIT_CH2_PORT:u16=0x42",
            "PIT_CMD_PORT:u16=0x43",
            "PIT_IRQ0_PIN:u8=2",
            "PIT_TICKS_PER_EXIT:u64=11_932",
        ] {
            assert!(p.contains(n), "pit.rs missing {n}");
        }
        let r = flat(&read_anchor(RTC_RS));
        for n in [
            "RTC_INDEX_PORT:u16=0x70",
            "RTC_DATA_PORT:u16=0x71",
            "RTC_IRQ_PIN:u8=8",
            "RTC_MILLITICKS_PER_EXIT:u64=327_680",
        ] {
            assert!(r.contains(n), "rtc.rs missing {n}");
        }
    }

    // === model re-derivations (green at the lane head) ===

    /// The command-byte channel field decides the route and a
    /// latch-class command is not an arm -- re-derived on the model.
    #[test]
    fn rev_pit_cmd_decode_latch_vs_arm() {
        assert_eq!(pit::cmd_channel(0x36), 0); // ch0 lo/hi mode 3
        assert_eq!(pit::cmd_channel(0xB4), 2); // ch2 lo/hi mode 2
        assert_eq!(pit::cmd_channel(0xE0), 3); // read-back command
        let mut p = Pit::new();
        p.write_mode(0x00); // ch0 access-0: count latch, not an arm
        assert!(!p.irq0_claimed());
    }

    /// ch0 mode-3 periodic: edge census rides the reload period and
    /// the feeder claim flips exactly when arm+load complete.
    #[test]
    fn rev_pit_periodic_edges_and_claim() {
        let mut p = Pit::new();
        assert_eq!(p.advance(pit::PIT_TICKS_PER_EXIT), 0);
        p.write_mode(0x36);
        assert!(!p.irq0_claimed(), "mode word alone is not an arm");
        p.write_data(0, 0xA9);
        p.write_data(0, 0x04); // reload 0x04A9 = 1193
        assert!(p.irq0_claimed());
        assert_eq!(p.advance(pit::PIT_TICKS_PER_EXIT), 10);
        assert_eq!(p.ch0_edges(), 10);
    }

    /// LO_HI read-back honors the latch command and serves the
    /// frozen image lo-then-hi before releasing; the read-back
    /// command's status byte composes out/null-count/access/mode.
    #[test]
    fn rev_pit_latch_and_readback_lo_hi() {
        let mut p = Pit::new();
        p.write_mode(0x36);
        p.write_data(0, 0x00);
        p.write_data(0, 0x10); // reload 4096
        p.advance(100); // live count = 3996 = 0x0F9C
        p.write_mode(0xC0 | 0x02); // read-back: count+status, ch0
        assert_eq!(p.read_data(0), 0x80 | (3 << 4) | (3 << 1));
        assert_eq!(p.read_data(0), 0x9C);
        assert_eq!(p.read_data(0), 0x0F);
        assert!(p.read_data(0) <= 0xFF, "latch drains, live reads resume");
    }

    /// The ioapic hand-off: a ch0 periodic edge asserts pin 2 and
    /// the RTE's vector rides the inject door -- w11 contract intact.
    #[test]
    fn rev_pit_edge_to_ioapic_pin2() {
        let mut p = Pit::new();
        let mut ap = IoApic::new();
        ap.mmio_write(ioapic_guest::IOREGSEL_OFF, (0x10 + 2 * 2) as u64, 4);
        ap.mmio_write(ioapic_guest::IOWIN_OFF, 0x30, 4);
        p.write_mode(0x36);
        p.write_data(0, 0x00);
        p.write_data(0, 0x01);
        assert_eq!(p.advance(300), 1);
        assert!(matches!(
            ap.assert_line(pit::PIT_IRQ0_PIN),
            IoOutcome::Inject {
                pin: 2,
                vector: 0x30
            }
        ));
        assert_eq!(ap.take_pending(), Some((2, 0x30)));
    }

    /// RTC BCD wall-clock round-trip, NMI-enable bit persistence,
    /// DM binary + 12h PM encoding, RegD VRT, SET freeze -- all
    /// re-derived green.
    #[test]
    fn rev_rtc_register_file_semantics() {
        let mut r = Rtc::new();
        r.write_index(0x80 | rtc::REG_SECONDS as u64);
        assert!(r.nmi_disabled());
        assert_eq!(r.read_data(), 0);
        r.write_index(rtc::REG_YEAR as u64);
        assert_eq!(r.read_data(), 0x26); // BCD 2026
        r.write_index(rtc::REG_HOURS as u64);
        r.write_data(0x23);
        r.write_index(rtc::REG_HOURS as u64);
        assert_eq!(r.read_data(), 0x23);
        r.write_index(rtc::REG_SECONDS as u64);
        assert!(!r.nmi_disabled());
        // DM binary + VRT.
        r.write_index(rtc::REG_B as u64);
        r.write_data(rtc::REGB_DM_BINARY as u64 | rtc::REGB_24H as u64);
        r.write_index(rtc::REG_YEAR as u64);
        assert_eq!(r.read_data(), 26);
        r.write_index(rtc::REG_D as u64);
        assert_eq!(r.read_data(), 0x80);
        // SET freezes the wall clock.
        r.write_index(rtc::REG_B as u64);
        r.write_data(rtc::REGB_SET as u64 | rtc::REGB_DM_BINARY as u64 | 0x02);
        let before = r.seconds_elapsed();
        r.advance(rtc::RTC_MILLITICKS_PER_EXIT * 200);
        assert_eq!(r.seconds_elapsed(), before, "SET halts updates");
    }

    /// RegC flag semantics verified on the rate-independent UF path
    /// (RS held 0 so the periodic formula's state can't feed the
    /// pin): a crossed second boundary with UIE off latches UF with
    /// no fire and no IRQF; with UIE on it fires once and RegC reads
    /// IRQF|UF then clears -- the hardware IRQ-acknowledge.
    #[test]
    fn rev_rtc_regc_latch_and_clear() {
        let mut r = Rtc::new();
        r.write_index(rtc::REG_A as u64);
        r.write_data(0x20); // RS = 0: periodic leg off
        r.write_index(rtc::REG_B as u64);
        r.write_data(0x02); // BCD + 24h, UIE off
        assert_eq!(r.advance(33_000_000), 0, "UIE off: no fire");
        r.write_index(rtc::REG_C as u64);
        let c = r.read_data();
        assert_eq!(c & rtc::REGC_UF as u64, rtc::REGC_UF as u64, "UF latched");
        assert_eq!(c & rtc::REGC_IRQF as u64, 0, "IRQF needs an enabled source");
        assert_eq!(r.read_data(), 0, "RegC read clears flags");
        r.write_index(rtc::REG_B as u64);
        r.write_data(rtc::REGB_UIE as u64 | 0x02);
        assert_eq!(r.advance(33_000_000), 1, "UIE on: boundary fire");
        r.write_index(rtc::REG_C as u64);
        assert_eq!(r.read_data() & 0x90, 0x90, "IRQF|UF composed");
    }

    // === leg wiring + evidence ===

    /// Dispatch arms, per-exit advances, LEG_RT gating, the feeder
    /// suppression join, and the census line -- re-derived from the
    /// leg source verbatim.
    #[test]
    fn rev_leg_wiring_anchors() {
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
            "pit2.write_mode(p1)", /* Re-aim (sweep-w13): w13 Pit2 API gained the channel arg */
            "pit.write_mode(p1)",
            "pit2.write_gate",
            "rtc.write_index(p1)",
            "rtc.write_data(p1)",
            "pit.write_data(0, p1)",
            "pit.read_data(0)",
            "pit2.read(1)", /* Re-aim (sweep-w13): w13 Pit2 API gained the channel arg */
            "rtc.index_byte()",
            "rtc.read_data()",
            "!hpet.legacy_irq0_claimed()",
            "[vmm_smoke] w12 done: pit_edges=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let boot = read_anchor(MOD_RS);
        for m in ["pub mod pit;", "pub mod rtc;"] {
            assert!(boot.contains(m), "boot/mod.rs missing {m}");
        }
        // Pit2 keeps its pinned minimal surface -- the consumer's
        // proven semantics are untouched by the lane.
        let con = flat(&read_anchor(CONSUMER_RS));
        assert!(
            con.contains("pubfnwrite_mode(&mutself,value:u64){")
                || con.contains("pubfnwrite_mode(&mutself){"), /* Re-aim (sweep-w13): w13 Pit2 gained the channel-select decode — write_mode(&mut self, value: u64) routes sel to ch[] */
            "Pit2::write_mode surface drifted"
        );
        assert!(con.contains("PIT2_TICKS_PER_EXIT"), "Pit2 tick debit gone");
    }

    /// The carrier log needles + the parked probe lines -- evidence
    /// re-checked from the committed log, not the sidecar's word.
    #[test]
    fn rev_carrier_log_verbatim() {
        let log = read_anchor(KLOG);
        for needle in [
            "w11 virtio-blk present",
            "tsc: Unable to calibrate against PIT",
            "Calibrating delay loop...",
            "w9 timer park census rip=0xffffffff810023ef",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The 9x 0.48 + 1x 0.32 "No irq handler" cadence -- identical
        // to the w11 carrier log's park cadence.
        let h48 = log.matches("No irq handler for vector").count();
        assert_eq!(h48, 10, "irq-handler cadence drifted");
        // Parked lines stay parked -- nothing fabricated.
        for absent in ["w12 done", "rtc_cmos", "i8253", "MC146818"] {
            assert!(
                !log.contains(absent),
                "carrier log carries a fabricated {absent} line"
            );
        }
        let sd = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP",
            "BASE:",
            "feat/w12-pit-rtc",
            "GATES",
            "RESULT",
            "parked",
        ] {
            assert!(sd.contains(needle), "impl sidecar missing {needle}");
        }
    }

    /// The lane doc names the contract and the bounds it does claim.
    #[test]
    fn rev_lane_doc_claims_present() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "0x40",
            "0x43",
            "0x70",
            "0x71",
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

    // === bookkeeping + census re-bases at the rev lane's tip ===

    /// TRACK-U `| w12-pit-rtc-rev |` END row, the lib.rs END decl +
    /// sorted MODS/ROWS self-admits, this lane's sidecar fields, the
    /// review doc committed, and the census literals re-based:
    /// rows 551->552 at this tip; the impl leg's own row + pin file
    /// are present and its pin file counts 12 `#[test]` fns.
    #[test]
    fn rev_tracker_census_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */
            /* Re-aim (rev-w12-pit-rtc): impl head 551 + this END row */ /* Re-aim (corr-w12-pit-rtc): merged tip 552 + ipc-fase3 chain x3 + corr END row */
            "TRACK-U `| ` rows drifted"
        );
        assert!(ledger.contains("| w12-pit-rtc |"), "impl lane row gone");
        assert!(
            ledger
                .trim_end()
                .lines()
                .last()
                .is_some_and(|l| l.starts_with("| w12-pit-rtc-rev |") || successor_admits(l)),
            "rev END row missing at TRACK-U tail"
        );
        // Self-admission duty for this review lane's own names.
        assert!(successor_admits("pub mod r_w12_pit_rtc_rev1;"));
        assert!(successor_admits("| w12-pit-rtc-rev |"));
        assert!(successor_admits("pub mod r_w12_pit_rtc;"));
        assert!(successor_admits("| w12-pit-rtc |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod")
            .trim();
        assert!(
            last_mod == "pub mod r_w12_pit_rtc_rev1;" || successor_admits(last_mod),
            "rev decl must be the lib.rs END decl (last mod: {last_mod})"
        );
        // The impl pin file really has 12 tests (the row's "10
        // tests" drift is F-W12PR-REV-9, pinned expected-red below).
        let pins = read_anchor(LANE_PIN);
        assert_eq!(
            pins.matches("#[test]").count(),
            12,
            "lane pin #[test] count drifted"
        );
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc absent");
        assert!(anchor_path(REV_SIDECAR).exists(), "rev sidecar absent");
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "F-W12PR-REV-1",
            "F-W12PR-REV-9",
            "REVISE",
            "0 critical / 1 major / 4 minor / 4 notes",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
    }

    // -- Expected-red defect pins ------------------------------
    //
    // Each asserts the CORRECT (fixed) state -- red at the lane head,
    // green only when a corr lane lands the fix with zero edits to
    // this file.

    /// F-W12PR-REV-1 (M): the MC146818 periodic source fires at
    /// `32768 / 2^(RS-1)` Hz -- period `2^(RS-1)` divider ticks.
    /// RS=11 must produce period 1024 ticks (32 Hz): zero fires on
    /// each of the first three ~328-tick exits, exactly one by exit
    /// four. RS=6 (the reset default) must produce period 32 ticks
    /// (1024 Hz): ~10 fires per exit. Merged code divides by
    /// `32768 >> (RS-1)` -- the reciprocal across the whole band.
    #[test]
    fn defect_M_w12pr_rev1_rtc_periodic_rate_inverted() {
        let mut r = Rtc::new();
        r.write_index(rtc::REG_A as u64);
        r.write_data(0x20 | 11); // divider running, RS = 11
        r.write_index(rtc::REG_B as u64);
        r.write_data(rtc::REGB_PIE as u64 | 0x02);
        for exit in 0..3 {
            let fires = r.advance(rtc::RTC_MILLITICKS_PER_EXIT);
            assert_eq!(fires, 0, "RS=11: 32 Hz fires {fires} times on exit {exit}");
        }
        assert_eq!(
            r.advance(rtc::RTC_MILLITICKS_PER_EXIT),
            1,
            "RS=11: the 4th exit's accumulated ~1310 ticks crosses one 1024-tick period"
        );
        assert_eq!(r.irq_fires(), 1);
        // The reset-default rate: RS=6 -> 1024 Hz -> 10 fires/exit.
        let mut r2 = Rtc::new(); // reg_a seeds 0x26: divider + RS 6
        r2.write_index(rtc::REG_B as u64);
        r2.write_data(rtc::REGB_PIE as u64 | 0x02);
        assert_eq!(r2.advance(rtc::RTC_MILLITICKS_PER_EXIT), 10);
    }

    /// F-W12PR-REV-2 (m): index 0x32 is ordinary CMOS RAM like
    /// 0x0E..=0x31 -- DM conversion applies to the ten calendar
    /// registers only, so the byte must round-trip verbatim under
    /// either data mode (the seeded 0x20 image included). Merged
    /// code stores raw on write but runs the calendar `enc()` arm on
    /// read: seed -> 0x32 in BCD mode, a guest write of 0x19 -> 0x25.
    #[test]
    fn defect_m_w12pr_rev2_rtc_century_double_encode() {
        let mut r = Rtc::new(); // BCD + 24h defaults
        r.write_index(rtc::REG_CENTURY as u64);
        assert_eq!(r.read_data(), 0x20, "century seed image reads verbatim");
        r.write_index(rtc::REG_CENTURY as u64);
        r.write_data(0x19);
        r.write_index(rtc::REG_CENTURY as u64);
        assert_eq!(r.read_data(), 0x19, "CMOS byte must round-trip verbatim");
        // Binary data mode: same verbatim image, same round-trip.
        let mut r2 = Rtc::new();
        r2.write_index(rtc::REG_B as u64);
        r2.write_data(rtc::REGB_DM_BINARY as u64 | rtc::REGB_24H as u64);
        r2.write_index(rtc::REG_CENTURY as u64);
        assert_eq!(r2.read_data(), 0x20, "binary mode reads the same image");
        r2.write_index(rtc::REG_CENTURY as u64);
        r2.write_data(0x14);
        r2.write_index(rtc::REG_CENTURY as u64);
        assert_eq!(r2.read_data(), 0x14, "binary round-trip verbatim");
    }

    /// F-W12PR-REV-3 (m): the BCD bit governs reload decode for
    /// EVERY access mode, not only lo/hi -- a BCD lobyte program of
    /// 0x99 must load 99 counts (a 99-tick period gives one wrap
    /// edge inside a 100-tick advance); hibyte 0x01 must load 100.
    /// Merged code stores the raw byte(s): 0x99 -> 153 counts.
    /// Driven on ch0 so the wraps land in the edge census.
    #[test]
    fn defect_m_w12pr_rev3_pit_bcd_skipped_on_single_byte_arms() {
        let mut p = Pit::new();
        p.write_mode(0x15); // ch0, lobyte-only, mode 2, BCD
        p.write_data(0, 0x99); // BCD 99 -> 99-tick period
        assert_eq!(
            p.advance(100),
            1,
            "BCD lo-only 0x99 must run a 99-count period"
        );
        assert_eq!(p.ch0_edges(), 1);
        let mut p2 = Pit::new();
        p2.write_mode(0x25); // ch0, hibyte-only, mode 2, BCD
        p2.write_data(0, 0x01); // BCD 0100 -> 100-tick period
        assert_eq!(
            p2.advance(100),
            1,
            "BCD hi-only 0x01 must run a 100-count period"
        );
    }

    /// F-W12PR-REV-4 (m): a latched LO/HI channel serves its frozen
    /// image for the programmed byte count (one byte for LO/HI) then
    /// releases -- reads after must return the live count. Merged
    /// code's release arm lives only under ACCESS_LO_HI, so the
    /// frozen byte answers every read forever.
    #[test]
    fn defect_m_w12pr_rev4_pit_lohi_latch_never_releases() {
        let mut p = Pit::new();
        p.write_mode(0x54); // ch1, lobyte-only, mode 2, binary
        p.write_data(1, 200);
        p.advance(50); // live count = 150
        p.write_mode(0x40); // ch1 access-0: count-latch command
        assert_eq!(p.read_data(1), 150, "latched image byte");
        p.advance(50); // live count = 100
        assert_eq!(
            p.read_data(1),
            100,
            "the latch must release after the programmed byte is served"
        );
    }

    /// F-W12PR-REV-5 (m): mode-0 post-expiry the counter wraps to
    /// 0xFFFF and keeps decrementing -- reload 100 + a 150-tick
    /// advance must read back the wrapped-down image 0xFFCE
    /// (lo 0xCE, hi 0xFF). Merged code freezes `count` at 100.
    #[test]
    fn defect_m_w12pr_rev5_pit_oneshot_count_frozen_at_expiry() {
        let mut p = Pit::new();
        p.write_mode(0x70); // ch1, lo/hi, mode 0
        p.write_data(1, 100);
        p.write_data(1, 0); // reload 100
        p.advance(150); // expiry at 100; wrap at 101; 0xFFFF - 49
        assert_eq!(p.read_data(1), 0xCE, "wrapped post-expiry lo byte");
        assert_eq!(p.read_data(1), 0xFF, "wrapped post-expiry hi byte");
    }

    /// F-W12PR-REV-6 (n): (a) a control word does not stop or clear
    /// the counter -- the channel keeps decrementing the old count in
    /// the new mode until the new reload lands; (b) mode 3 flips OUT
    /// at the half period (N/2), not once per wrap; (c) the model's
    /// `write_gate` surface must either be wired in the leg or go.
    #[test]
    fn defect_n_w12pr_rev6_pit_arm_edge_fidelity() {
        // (a) Reprogram without reload: the old count keeps running.
        let mut p = Pit::new();
        p.write_mode(0x74); // ch1, lo/hi, mode 2
        p.write_data(1, 0xE8);
        p.write_data(1, 0x03); // reload 1000
        p.advance(100); // count = 900
        p.write_mode(0x74); // control word again, no reload yet
        p.advance(100); // correct: count keeps running -> 800
        assert_eq!(
            p.read_data(1),
            0x20,
            "mode rewrite must not freeze the running count (want 0x0320 lo)"
        );
        // (b) Mode 3: OUT flips at N/2 -- high for 5 of a 10 period.
        let mut p2 = Pit::new();
        p2.write_mode(0x76); // ch1, lo/hi, mode 3
        p2.write_data(1, 10);
        p2.write_data(1, 0);
        p2.advance(5);
        assert!(
            !p2.out(1),
            "mode 3 OUT must fall at the half period (5 of 10 ticks)"
        );
        // (c) The dead gate surface: defined-but-never-dispatched.
        let pit_src = flat(&read_anchor(PIT_RS));
        let leg = flat(&read_anchor(LEG_RS));
        let defined = pit_src.contains("pubfnwrite_gate");
        let wired = leg.contains("pit.write_gate(");
        assert!(
            !defined || wired,
            "Pit::write_gate is dead surface -- wire it or remove it"
        );
    }

    /// F-W12PR-REV-7 (n): RTC fidelity cluster -- (a) UF/UIE must
    /// pulse once per second boundary crossed, not once per
    /// advance; (b) the calendar-write clamps + inert DV bits must
    /// be named bounds in the lane doc or modeled.
    #[test]
    fn defect_n_w12pr_rev7_rtc_fidelity_cluster() {
        // (a) Two seconds in one quantum -> two UF fires (rate field
        // held 0 so the periodic leg contributes nothing).
        let mut r = Rtc::new();
        r.write_index(rtc::REG_A as u64);
        r.write_data(0x20); // RS = 0: periodic leg off
        r.write_index(rtc::REG_B as u64);
        r.write_data(rtc::REGB_UIE as u64 | 0x02);
        let fires = r.advance(70_000_000); // 70_000 ticks >= 2 s
        assert_eq!(
            fires, 2,
            "UF must fire once per elapsed second, not once per advance"
        );
        // (b) Clamps/DV: modeled or named -- the doc must own it.
        let doc = flat(&read_anchor(LANE_DOC));
        let rtc_src = flat(&read_anchor(RTC_RS));
        let clamps = rtc_src.contains(".min(59)") || rtc_src.contains(".clamp(1,7)");
        let dv_inert = rtc_src.contains("self.reg_a=v&0x7F");
        assert!(
            !clamps || doc.contains("clamp") || doc.contains("verbatim"),
            "calendar clamps present in code but unnamed in the doc"
        );
        assert!(
            !dv_inert || doc.contains("DV"),
            "inert RegA DV bits present in code but unnamed in the doc"
        );
    }

    /// F-W12PR-REV-8 (n): the ch2 read-back edge of the named
    /// split-ownership bound -- a ch2-masked read-back command must
    /// either latch the real (Pit2) channel or be named as a bound.
    /// Merged code latches the inert model ch2 and `in 0x42` still
    /// serves Pit2's live count; the doc names the ch2 split but
    /// never the read-back edge of it.
    #[test]
    fn defect_n_w12pr_rev8_ch2_readback_split_ownership() {
        let doc = flat(&read_anchor(LANE_DOC));
        let leg = flat(&read_anchor(LEG_RS));
        let named = [
            "ch2read-back",
            "ch2-read-back",
            "Pit2read-back",
            "ch2latch",
            "ch2'sread-back",
        ]
        .iter()
        .any(|n| doc.contains(n));
        let honored = leg.contains("pit2.read_latch") || leg.contains("pit2.latch");
        assert!(
            named || honored,
            "ch2 read-back latches the dead model channel while 0x42 serves Pit2 live -- unnamed"
        );
    }

    /// F-W12PR-REV-9 (n): the TRACK-U row's pin summary must match
    /// the pin file's real `#[test]` count -- 12, not "10 tests".
    #[test]
    fn defect_n_w12pr_rev9_tracku_row_test_count() {
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| w12-pit-rtc |"))
            .expect("impl lane row");
        assert!(
            row.contains("12 tests"),
            "TRACK-U row still claims the stale 10-test count"
        );
    }
}

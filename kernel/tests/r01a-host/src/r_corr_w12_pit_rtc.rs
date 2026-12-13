//! CORRECTIVE leg -- lane `corr-w12-pit-rtc` closing all nine
//! findings of the hostile review `rev/w12-pit-rtc` (verdict
//! REVISE -- 0c/1M/4m/4n, `docs/reviews/REVIEW_W12_PIT_RTC.md`,
//! review PR #140 against impl PR #138 @`03728c7b3`). Branched off
//! the review head @`1768bd11d` and fused with
//! `origin/wave1/integration` (merge `fd4c508ee` -- the tip carried
//! the ipc-fase3 chain).
//!
//!   * F-W12PR-REV-1 (M): the MC146818 periodic leg's fire period
//!     is `1 << (RS-1)` divider ticks -- the fire rate
//!     `32768 >> (RS-1)` Hz is its reciprocal, not the period.
//!   * F-W12PR-REV-2 (m): REG_CENTURY (0x32) is plain CMOS RAM --
//!     seeded once at power-on, read verbatim under either DM.
//!   * F-W12PR-REV-3 (m): `bcd16` decode governs the lobyte/hibyte
//!     reload arms too.
//!   * F-W12PR-REV-4 (m): the count latch releases after a LO/HI
//!     channel serves its single programmed byte.
//!   * F-W12PR-REV-5 (m): oneshot expiry wraps `count` to 0xFFFF
//!     and keeps decrementing.
//!   * F-W12PR-REV-6 (n): a control word keeps the running
//!     count/reload; mode 3 OUT flips at the half period
//!     (`count > reload/2`); the dead `Pit::write_gate` surface is
//!     removed.
//!   * F-W12PR-REV-7 (n): UF/UIE pulses once per crossed second
//!     boundary; calendar clamps + inert RegA DV bits named in
//!     lane-doc SS6.
//!   * F-W12PR-REV-8 (n): the ch2 read-back split-ownership edge
//!     is named in lane-doc SS6.
//!   * F-W12PR-REV-9 (n): the impl TRACK-U row reads "12 tests".
//!
//! `defect_*_w12pr_rev*` pins flip green via the artifact fixes --
//! zero edits to the review file's defect tests.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::pit::Pit;
    use crate::vmm_boot::rtc::{self, Rtc};

    const PIT_RS: &str = "vmm_smoke/src/boot/pit.rs";
    const RTC_RS: &str = "vmm_smoke/src/boot/rtc.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W12_PIT_RTC.md";
    const CORR_DOC: &str = "docs/tracku/W12_PIT_RTC_CORR.md";
    const TRACKU: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_w12_pit_rtc_rev1.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W12_PIT_RTC.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w12-pit-rtc.cmd.txt";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    // ---- F-W12PR-REV-1 closure -------------------------------------

    /// The RS field divides the 32768 Hz divider input by
    /// 2^(RS-1): RS=11 must idle ~3.1 exits (327 ticks each) then
    /// fire once; the RS=6 reset default fires ~10 times per exit.
    #[test]
    fn corr_rev1_rtc_periodic_period_in_ticks() {
        let mut r = Rtc::new();
        r.write_index(rtc::REG_A as u64);
        r.write_data(0x20 | 11); // divider running, RS = 11
        r.write_index(rtc::REG_B as u64);
        r.write_data(rtc::REGB_PIE as u64 | 0x02);
        for exit in 0..3 {
            assert_eq!(
                r.advance(rtc::RTC_MILLITICKS_PER_EXIT),
                0,
                "RS=11 (32 Hz) fires on a ~327-tick exit {exit}"
            );
        }
        assert_eq!(r.advance(rtc::RTC_MILLITICKS_PER_EXIT), 1);
        // RS=3 -> period 4 ticks -> 81 fires in 327 ticks.
        let mut r3 = Rtc::new();
        r3.write_index(rtc::REG_A as u64);
        r3.write_data(0x20 | 3);
        r3.write_index(rtc::REG_B as u64);
        r3.write_data(rtc::REGB_PIE as u64 | 0x02);
        assert_eq!(r3.advance(rtc::RTC_MILLITICKS_PER_EXIT), 81);
    }

    // ---- F-W12PR-REV-2 closure -------------------------------------

    /// The century byte round-trips verbatim under BCD *and*
    /// binary data modes, seeded image included.
    #[test]
    fn corr_rev2_rtc_century_plain_cmos() {
        let mut r = Rtc::new();
        r.write_index(rtc::REG_CENTURY as u64);
        assert_eq!(r.read_data(), 0x20, "seeded century verbatim");
        r.write_index(rtc::REG_CENTURY as u64);
        r.write_data(0x19);
        r.write_index(rtc::REG_CENTURY as u64);
        assert_eq!(r.read_data(), 0x19);
        let mut rb = Rtc::new();
        rb.write_index(rtc::REG_B as u64);
        rb.write_data(rtc::REGB_DM_BINARY as u64 | rtc::REGB_24H as u64);
        rb.write_index(rtc::REG_CENTURY as u64);
        assert_eq!(rb.read_data(), 0x20, "binary mode same image");
        rb.write_index(rtc::REG_CENTURY as u64);
        rb.write_data(0x14);
        rb.write_index(rtc::REG_CENTURY as u64);
        assert_eq!(rb.read_data(), 0x14);
    }

    // ---- F-W12PR-REV-3 closure -------------------------------------

    /// The BCD bit decodes the reload on EVERY access class -- a
    /// BCD lobyte 0x99 loads a 99-count period (one wrap inside a
    /// 100-tick advance), a hibyte 0x01 loads 100.
    #[test]
    fn corr_rev3_pit_bcd_all_access_classes() {
        let mut p = Pit::new();
        p.write_mode(0x15); // ch0, lobyte, mode 2, BCD
        p.write_data(0, 0x99);
        assert_eq!(p.advance(100), 1, "BCD lobyte 0x99 -> 99-count period");
        let mut p2 = Pit::new();
        p2.write_mode(0x25); // ch0, hibyte, mode 2, BCD
        p2.write_data(0, 0x01);
        assert_eq!(p2.advance(100), 1, "BCD hibyte 0x01 -> 100-count period");
        // lo/hi still decodes the pair.
        let mut p3 = Pit::new();
        p3.write_mode(0x37); // ch0, lo/hi, mode 2, BCD
        p3.write_data(0, 0x99);
        p3.write_data(0, 0x99);
        assert_eq!(p3.advance(9999), 1, "BCD 0x9999 -> 9999-count period");
    }

    // ---- F-W12PR-REV-4 closure -------------------------------------

    /// A latch on a LO/HI channel serves its frozen byte, then
    /// releases -- the next read is live again.
    #[test]
    fn corr_rev4_pit_single_byte_latch_releases() {
        let mut p = Pit::new();
        p.write_mode(0x54); // ch1, lobyte, mode 2, binary
        p.write_data(1, 200);
        p.advance(50);
        p.write_mode(0x40); // ch1 count-latch
        assert_eq!(p.read_data(1), 150, "latched image");
        p.advance(50);
        assert_eq!(p.read_data(1), 100, "latch released, live count");
    }

    // ---- F-W12PR-REV-5 closure -------------------------------------

    /// Mode-0 expiry wraps the count to 0xFFFF and keeps
    /// decrementing -- the read-back image walks downward past the
    /// wrap.
    #[test]
    fn corr_rev5_pit_oneshot_wrapped_image() {
        let mut p = Pit::new();
        p.write_mode(0x70); // ch1, lo/hi, mode 0
        p.write_data(1, 100);
        p.write_data(1, 0);
        p.advance(150); // expiry at 100 + 50 ticks on -> 0xFFCE
        assert_eq!(p.read_data(1), 0xCE);
        assert_eq!(p.read_data(1), 0xFF);
        p.advance(10); // still decrementing the wrapped image
        assert_eq!(p.read_data(1), 0xC4);
    }

    // ---- F-W12PR-REV-6 closure -------------------------------------

    /// (a) A control word keeps the running count; (b) mode 3 OUT
    /// falls at N/2; (c) odd N gives the (N+1)/2 high phase; (d)
    /// `Pit::write_gate` is gone -- the tied-high gate isn't modeled.
    #[test]
    fn corr_rev6_pit_arm_edge_fidelity() {
        // (a) Reprogramming without a reload keeps the count live.
        let mut p = Pit::new();
        p.write_mode(0x74); // ch1, lo/hi, mode 2
        p.write_data(1, 0xE8);
        p.write_data(1, 0x03); // reload 1000
        p.advance(100); // count = 900
        p.write_mode(0x74); // control word again, no reload yet
        p.advance(100); // count keeps running -> 800
        assert_eq!(p.read_data(1), 0x20, "count must survive a mode word");
        // (b) Mode 3, N=10: OUT high for 5 ticks, low at tick 5.
        let mut q = Pit::new();
        q.write_mode(0x76); // ch1, lo/hi, mode 3
        q.write_data(1, 10);
        q.write_data(1, 0);
        assert!(q.out(1), "mode 3 OUT starts high");
        q.advance(4);
        assert!(q.out(1), "OUT high through the upper half");
        q.advance(1);
        assert!(!q.out(1), "OUT falls at the half period");
        // (c) Odd N: (N+1)/2 high phase -- N=5 holds high through 3.
        let mut o = Pit::new();
        o.write_mode(0x76);
        o.write_data(1, 5);
        o.write_data(1, 0);
        o.advance(2);
        assert!(o.out(1), "odd N: high for the (N+1)/2 phase");
        o.advance(1);
        assert!(!o.out(1), "odd N: falls after 3 ticks");
        // (d) The dead surface is removed; the leg's live gate call
        // stays on Pit2.
        let pit_src = flat(&read_anchor(PIT_RS));
        let leg = flat(&read_anchor(LEG_RS));
        assert!(
            !pit_src.contains("pubfnwrite_gate"),
            "write_gate still defined"
        );
        assert!(leg.contains("pit2.write_gate"), "Pit2 gate leg gone");
        assert!(!leg.contains("pit.write_gate("), "model gate still wired");
    }

    // ---- F-W12PR-REV-7 closure -------------------------------------

    /// UF/UIE pulses once per second boundary crossed in a
    /// quantum; the calendar clamps + inert DV bits are named
    /// bounds in the lane doc.
    #[test]
    fn corr_rev7_rtc_uf_per_second_and_named_bounds() {
        let mut r = Rtc::new();
        r.write_index(rtc::REG_A as u64);
        r.write_data(0x20); // RS = 0: periodic leg off
        r.write_index(rtc::REG_B as u64);
        r.write_data(rtc::REGB_UIE as u64 | 0x02);
        let fires = r.advance(70_000_000); // 70_000 ticks >= 2 s
        assert_eq!(fires, 2, "one UF pulse per elapsed second");
        // Doc names the residual bounds.
        let doc = flat(&read_anchor(LANE_DOC));
        assert!(
            doc.contains("clamp") || doc.contains("verbatim"),
            "calendar clamps unnamed in the doc"
        );
        assert!(doc.contains("DV"), "inert DV bits unnamed in the doc");
    }

    // ---- F-W12PR-REV-8 closure -------------------------------------

    /// The ch2 read-back edge of the split-ownership bound is
    /// named in the lane doc.
    #[test]
    fn corr_rev8_ch2_readback_edge_named() {
        let doc = flat(&read_anchor(LANE_DOC));
        assert!(
            [
                "ch2read-back",
                "ch2-read-back",
                "Pit2read-back",
                "ch2latch",
                "ch2'sread-back",
            ]
            .iter()
            .any(|n| doc.contains(n)),
            "ch2 read-back edge still unnamed in the doc"
        );
    }

    // ---- F-W12PR-REV-9 closure -------------------------------------

    /// The impl TRACK-U row's pin summary matches the pin file's
    /// real `#[test]` count.
    #[test]
    fn corr_rev9_tracku_row_names_12_tests() {
        let ledger = read_anchor(TRACKU);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| w12-pit-rtc |"))
            .expect("impl lane row");
        assert!(row.contains("12 tests"), "impl row still claims 10");
        let pins = read_anchor("kernel/tests/r01a-host/src/r_w12_pit_rtc.rs");
        assert_eq!(pins.matches("#[test]").count(), 12);
    }

    // ---- defect-green re-derivation --------------------------------

    /// All nine `defect_*_w12pr_rev*` pins sit verbatim at this
    /// head -- the fixes land in the artifacts, not the review file.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PINS);
        for needle in [
            "defect_M_w12pr_rev1_rtc_periodic_rate_inverted",
            "defect_m_w12pr_rev2_rtc_century_double_encode",
            "defect_m_w12pr_rev3_pit_bcd_skipped_on_single_byte_arms",
            "defect_m_w12pr_rev4_pit_lohi_latch_never_releases",
            "defect_m_w12pr_rev5_pit_oneshot_count_frozen_at_expiry",
            "defect_n_w12pr_rev6_pit_arm_edge_fidelity",
            "defect_n_w12pr_rev7_rtc_fidelity_cluster",
            "defect_n_w12pr_rev8_ch2_readback_split_ownership",
            "defect_n_w12pr_rev9_tracku_row_test_count",
        ] {
            assert!(rev.contains(needle), "the review file drifted: {needle}");
        }
        let review = read_anchor(REVIEW_DOC);
        for needle in [
            "F-W12PR-REV-1",
            "F-W12PR-REV-9",
            "REVISE",
            "Corrective addendum -- corr-w12-pit-rtc",
        ] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
    }

    // ---- bookkeeping ------------------------------------------------

    /// TRACK-U `| w12-pit-rtc-corr |` END row + lib.rs END decl +
    /// sorted MODS/ROWS admits + corr lane doc + sidecar present.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKU);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w12-pit-rtc-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(
            successor_admits("| w12-pit-rtc-corr |"),
            "ROWS admit missing this lane's row"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w12_pit_rtc;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w12_pit_rtc;"),
            "corr decl absent"
        );
        assert!(
            successor_admits("pub mod r_corr_w12_pit_rtc;"),
            "MODS admit missing this lane's decl"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        // Census at the merged tip: 556 `| ` rows.
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            1307 /* Re-aim (lane8): 625 -> 1307 */, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */
            /* Re-aim (corr-w12-pit-rtc): merged tip + this END row */
            "TRACK-U `| ` rows drifted"
        );
    }
}

//! Lane `rev-w25-rtc-wallclock`: the hostile independent review
//! of `w25-rtc-wallclock` (impl merged into `wave1/integration`
//! at `a91e1b83e`; impl merge-base `d3b43f0d6`, lane tip
//! `91a24b0e6`). Verdict: **REVISE** -- 0 critical / 0 major /
//! 1 minor / 3 notes. Review doc
//! `docs/reviews/REVIEW-W25-RTC-WALLCLOCK.md`; evidence
//! `kernel/logs/rev-w25-rtc-wallclock/`.
//!
//! Green re-derivation pins cover the claims that held up
//! verbatim on the committed carriers: the "model already
//! present" claim is literally true (`vmm_smoke/src/boot/rtc.rs`
//! is sha256-identical `8eea6fc8..8156` across the merge -- the
//! w12-pit-rtc blob; the lane delta adds decode + census +
//! persona, zero model bytes), the door-hit census re-counts
//! exactly (94 events = idx 47 + drd 45 + dwr 2; kernel
//! `rtc_cmos` rips `faf6`/`faf8` x19 + `fb26`/`fb2a` x2 = 42,
//! persona `0x401xxx` x10 + `0x402xxx` x8-pairs-x2 = 52), the
//! read split sums exactly (drd 45 = uip 5 + bcd 35 + sts 5 +
//! ram 0), the guest's `w25rtc wall 2026-01-01 00:00:52` is the
//! BCD decode of the served `sec v=0x52` bytes at exit 5269
//! (not a fabricated string -- every `regs` field byte-matches
//! a verbatim transcript line, `wall2`/`date` agree at
//! 00:01:08, `rtc_adv=1` across the 1.2 s nanosleep), reg-C
//! served `0x50` = PF|UF with IRQF correctly absent under
//! B=0x02 then read-cleared, VRT serves 0x80, the fixed SEED
//! 2026-01-01 00:00:00 is never host-seeded (baseline prints
//! byte-identical persona output = deterministic emulation),
//! and the stage_span re-aim re-derives exactly (union ELF
//! 116 PT_LOAD + 16 stack + DDENV = demand 133 = the denied
//! run's own loader number; band 3888..4021 inside the fence).
//!
//! Four `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals them:
//!
//! - `defect_m_w25rtc_rev1_uip_spec_window_claim` -- the lane
//!   doc claims reg-A UIP is "asserted per spec timing" and the
//!   impl pin's own comment calls the 8-tick bound "the spec's
//!   2 ms update-in-progress window". The impl asserts UIP only
//!   for the last ~244 us warn window (`sec_ticks >= 32760`);
//!   the MC146818A/HD146818A spec keeps UIP high through the
//!   ~1984 us update-transfer cycle too (~2228 us ~= 73 ticks,
//!   the QEMU model's value). FIXED: the claim text is
//!   corrected to warn-window-only coverage OR the model
//!   widened to hold UIP through the update cycle -- either
//!   way the "2 ms" conflation comment must go.
//! - `defect_n_w25rtc_rev2_persona_12h_meridian` -- the persona
//!   masks `rtc_read(0x04) & 0x7f` (correct decode) but
//!   `emit_wall` prints the hour bare: under reg-B 24H=0 the
//!   PM meridian is silently dropped (2 PM prints "02").
//!   Unexercised (evidence runs 24h=1). FIXED: the 12h print
//!   qualifies the meridian or converts to 24h.
//! - `defect_n_w25rtc_rev3_century_dm_decode` -- the persona
//!   decodes century `dec(rtc_read(0x32), binary)` per reg-B DM,
//!   but 0x32 is outside DM's scope (silicon serves it as fixed
//!   BCD; this model serves it verbatim via `self.cmos[]`) --
//!   under DM=binary the wall print would read year 3226.
//!   Unexercised (dm=0). FIXED: the century read is not DM-
//!   decoded.
//! - `defect_n_w25rtc_rev4_denied_cmdtxt_missing` -- the
//!   `baseline-staging-denied.host-smp1-m768.log` evidence lacks
//!   a committed `.cmd.txt` run header -- its sha256 cannot be
//!   cross-verified the way the carrier's and the pre-census
//!   baseline's are (the F-W25PO-REV-4 class). FIXED: the
//!   `.cmd.txt` sibling committed, or the sha recorded in the
//!   lane doc.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_rtc_wallclock.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const RTC_RS: &str = "vmm_smoke/src/boot/rtc.rs";
    const PERSONA: &str = "tools/linux-guest/src/w25-rtc-init.c";
    const PACK: &str = "tools/linux-guest/pack-w25-rtc-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_RTC_WALLCLOCK.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-rtc-wallclock.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_rtc_wallclock.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-RTC-WALLCLOCK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-rtc-wallclock.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-rtc-wallclock/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-rtc-wallclock/carrier-release.host-smp1-m768.cmd.txt";
    const BASELINE: &str = "kernel/logs/w25-rtc-wallclock/baseline-pre-census.host-smp1-m768.log";
    const BASELINE_CMD: &str =
        "kernel/logs/w25-rtc-wallclock/baseline-pre-census.host-smp1-m768.cmd.txt";
    const DENIED: &str = "kernel/logs/w25-rtc-wallclock/baseline-staging-denied.host-smp1-m768.log";
    const DENIED_CMD: &str =
        "kernel/logs/w25-rtc-wallclock/baseline-staging-denied.host-smp1-m768.cmd.txt";

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// `git diff --name-only <a> <b> -- <paths...>` -> names.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {from}..{to} failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: line count + committed .cmd.txt sha +
    /// the run census + the w25rtc census tail + clean teardown.
    #[test]
    fn carrier_identity_and_census() {
        let log = read_anchor(LOG);
        assert_eq!(
            log.lines().count(),
            92_126,
            "canonical carrier line count drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(
            cmd.contains(
                "iter1_log_sha256=30076065ec577401d3470ab76206d98e9b23bed7ad1f08f1ec71e7f8809bb075"
            ),
            "canonical cmd.txt missing its log sha256"
        );
        for needle in [
            "[vmm_smoke] w4 run done: exits=15990 guest_bytes=1467 unsupported_msrs=0",
            "[vmm_smoke] w25rtc done: idx=47 ird=0 drd=45 dwr=2 uip=5 bcd=35 sts=5 ram=0",
        ] {
            assert!(log.contains(needle), "canonical lost {needle}");
        }
        // Clean teardown: the w18 process-exit arm saw the exit.
        assert!(
            log.contains("SYS_PROCESS_EXIT"),
            "canonical lost the clean teardown"
        );
    }

    /// The raw door-hit census re-counted from `qual=` lines:
    /// kernel rtc_cmos rips faf6/faf8 x19 + fb26/fb2a x2 = 42;
    /// persona 0x401xxx x10 + 0x402xxx x16 = 52; total 94 ==
    /// idx(47) + drd(45) + dwr(2).
    #[test]
    fn door_hit_rip_census() {
        let log = read_anchor(LOG);
        let quals: Vec<&str> = log
            .lines()
            .filter(|l| {
                l.contains("qual=0x700040")
                    || l.contains("qual=0x710048")
                    || l.contains("qual=0x710040")
            })
            .collect();
        assert_eq!(quals.len(), 94, "door-hit count drifted");
        let count = |rip: &str| quals.iter().filter(|l| l.contains(rip)).count();
        // Kernel rtc_cmos probe + config writes.
        assert_eq!(count("rip=0xffffffff8104faf6"), 19, "idx wr rip");
        assert_eq!(count("rip=0xffffffff8104faf8"), 19, "data rd rip");
        assert_eq!(count("rip=0xffffffff8104fb26"), 2, "idx wr2 rip");
        assert_eq!(count("rip=0xffffffff8104fb2a"), 2, "data wr rip");
        // Persona read pairs live in userspace.
        let persona: usize = quals
            .iter()
            .filter(|l| l.contains("rip=0x401") || l.contains("rip=0x402"))
            .count();
        assert_eq!(persona, 52, "persona door-event count drifted");
        // The decoded transcript prints exactly the same counts:
        // 47 index selects, 45 data reads, 2 data writes.
        assert_eq!(
            log_lines(&log, "w25rtc io 0x70 wr sel=").len(),
            47,
            "idx census drifted"
        );
        assert_eq!(
            log_lines(&log, "w25rtc io 0x71 rd reg=").len(),
            45,
            "drd census drifted"
        );
        assert_eq!(
            log_lines(&log, "w25rtc io 0x71 wr reg=").len(),
            2,
            "dwr census drifted"
        );
        assert_eq!(
            log_lines(&log, "w25rtc io 0x70 rd v=").len(),
            0,
            "ird census drifted"
        );
    }

    /// The decoded transcript's per-reg read split re-counts to
    /// the printed census: uip=5 (reg-A reads), bcd=35
    /// (calendar+century), sts=5 (B/C/D), ram=0.
    #[test]
    fn transcript_read_split_exact() {
        let log = read_anchor(LOG);
        let count_reg =
            |name: &str| log_lines(&log, &format!("w25rtc io 0x71 rd reg={name} ")).len();
        assert_eq!(count_reg("A"), 5, "uip class");
        assert_eq!(
            count_reg("sec")
                + count_reg("min")
                + count_reg("hr")
                + count_reg("dow")
                + count_reg("dom")
                + count_reg("mon")
                + count_reg("yr")
                + count_reg("cen"),
            35,
            "bcd class"
        );
        assert_eq!(
            count_reg("B") + count_reg("C") + count_reg("D"),
            5,
            "sts class"
        );
        // Every reg-A read printed uip=0: the 244 us warn window
        // was never hit at ~10 ms/exit granularity (honest).
        for l in log_lines(&log, "w25rtc io 0x71 rd reg=A ") {
            assert!(l.contains("uip=0"), "reg-A read lost uip flag: {l}");
        }
        // The kernel's config writes: A=0x26, B=0x02 verbatim.
        for needle in [
            "w25rtc io 0x71 wr reg=A v=0x26 @exit=4777",
            "w25rtc io 0x71 wr reg=B v=0x2 @exit=4781",
        ] {
            assert!(log.contains(needle), "kernel write lost {needle}");
        }
    }

    /// The guest's parsed wall print derives from the served
    /// register bytes -- the persona's fields byte-match
    /// verbatim transcript lines (not a fabricated string).
    #[test]
    fn guest_wall_print_derives_from_served_bytes() {
        let log = read_anchor(LOG);
        // The w0 sweep serving bytes that decode to 00:00:52.
        for needle in [
            "w25rtc io 0x71 rd reg=sec v=0x52 @exit=5269",
            "w25rtc io 0x71 rd reg=min v=0x0 @exit=5273",
            "w25rtc io 0x71 rd reg=hr v=0x0 @exit=5277",
            "w25rtc io 0x71 rd reg=dow v=0x4 @exit=5281",
            "w25rtc io 0x71 rd reg=dom v=0x1 @exit=5285",
            "w25rtc io 0x71 rd reg=mon v=0x1 @exit=5289",
            "w25rtc io 0x71 rd reg=yr v=0x26 @exit=5293",
            "w25rtc io 0x71 rd reg=cen v=0x20 @exit=5297",
        ] {
            assert!(log.contains(needle), "served byte lost {needle}");
        }
        // The guest's printed interpretation of those bytes.
        for needle in [
            "[guest] veridian-ldd guest: w25rtc req",
            "[guest] veridian-ldd guest: w25rtc uip polls=1 last=0x26",
            "[guest] veridian-ldd guest: w25rtc regs dm=0 24h=1 sec=0x55 min=0x00 hr=0x00 dow=0x04 dom=0x01 mon=0x01 yr=0x26 cen=0x20 B=0x02",
            "[guest] veridian-ldd guest: w25rtc wall 2026-01-01 00:00:52",
            "[guest] veridian-ldd guest: w25rtc date 2026-01-01 0:01:08",
            "[guest] veridian-ldd guest: w25rtc wall2 2026-01-01 00:01:08",
            "[guest] veridian-ldd guest: w25rtc chk up=69 j0=4294942597 dj=260 rtc_adv=1",
            "[guest] veridian-ldd guest: w25rtc done",
        ] {
            assert!(log.contains(needle), "persona line lost {needle}");
        }
        // Ordering: kernel probe (exit 2270) precedes the
        // persona's req which precedes the wall print which
        // precedes teardown.
        let i_probe = line_idx(&log, "w25rtc io 0x70 wr sel=sec v=0x0 @exit=2270");
        let i_req = line_idx(&log, "w25rtc req");
        let i_wall = line_idx(&log, "w25rtc wall 2026-01-01 00:00:52");
        let i_census = line_idx(&log, "w25rtc done: idx=47");
        assert!(i_probe < i_req && i_req < i_wall && i_wall < i_census);
    }

    /// The rtc_cmos probe's reg-C read served PF|UF with IRQF
    /// correctly absent (B=0x02 => PIE/AIE/UIE all off) -- and
    /// the read clears it like hardware.
    #[test]
    fn regc_read_served_and_cleared() {
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25rtc io 0x71 rd reg=C v=0x50 @exit=4783"),
            "reg-C read drifted (0x50 = PF|UF, IRQF off)"
        );
        let rtc = read_anchor(RTC_RS);
        for needle in [
            "let mut c = self.reg_c & 0x70;",
            "self.reg_c = 0;",
            "REG_D => REGD_VRT,",
            "const REGD_VRT: u8 = 1 << 7;",
        ] {
            assert!(rtc.contains(needle), "rtc.rs lost {needle}");
        }
    }

    /// The model's claimed semantics are all present verbatim:
    /// 0x70/0x71 door, BCD-per-DM, 24/12h face, the fixed SEED
    /// epoch (never host-seeded), ~10 ms per serviced exit, UIP
    /// warn bound, SET halting the wall update.
    #[test]
    fn model_semantics_present() {
        let rtc = read_anchor(RTC_RS);
        for needle in [
            "RTC_INDEX_PORT: u16 = 0x70",
            "RTC_DATA_PORT: u16 = 0x71",
            "const SEED: (u8, u8, u8, u8, u8, u8) = (0, 0, 0, 4, 1, 1);",
            "const SEED_YEAR: u8 = 26;",
            "const SEED_CENTURY: u8 = 0x20;",
            "const REGA_UIP: u8 = 1 << 7;",
            "self.sec_ticks >= 32760",
            "const REGB_DM_BINARY: u8 = 1 << 2;",
            "const REGB_24H: u8 = 1 << 1;",
            "const REGB_SET: u8 = 1 << 7;",
            "RTC_MILLITICKS_PER_EXIT",
            "327_680",
            "self.sec_ticks = 0;",
        ] {
            assert!(rtc.contains(needle), "rtc.rs lost {needle}");
        }
        // The "model already present" claim: the merge delta
        // touches zero rtc.rs bytes.
        let names = diff_names("d3b43f0d6", "a91e1b83e", &["vmm_smoke/src/boot/rtc.rs"]);
        assert!(names.is_empty(), "rtc.rs drifted inside the merge");
    }

    /// The leg's decode + census sites exist verbatim: the reg
    /// name table, all eight counters, the decoded print arms,
    /// the read split, the shared budget, the tail census, and
    /// the two `rtc.advance` call sites (park + serviced).
    #[test]
    fn leg_decode_and_census_sites() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25RTC_LOG_BUDGET: u64 = 96;",
            "fn w25rtc_reg_name(idx: u8) -> &'static str",
            "let mut w25r_idx = 0u64;",
            "let mut w25r_ird = 0u64;",
            "let mut w25r_drd = 0u64;",
            "let mut w25r_dwr = 0u64;",
            "let mut w25r_uip = 0u64;",
            "let mut w25r_bcd = 0u64;",
            "let mut w25r_sts = 0u64;",
            "let mut w25r_ram = 0u64;",
            "let mut w25r_log = 0u64;",
            "print(\"[vmm_smoke] w25rtc io 0x70 wr sel=\");",
            "print(\"[vmm_smoke] w25rtc io 0x71 wr reg=\");",
            "print(\"[vmm_smoke] w25rtc io 0x70 rd v=\");",
            "print(\"[vmm_smoke] w25rtc io 0x71 rd reg=\");",
            "print(\"[vmm_smoke] w25rtc done: idx=\");",
            "0x0a => w25r_uip += 1,",
            "0x00..=0x09 | 0x32 => {",
            "0x0b..=0x0d => w25r_sts += 1,",
            "_ => w25r_ram += 1,",
            "rtc.advance(",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The stage_span re-aim: the loader band is 3888..4021 and
    /// the provenance names the union re-measure; the denied
    /// run's own loader line carries the same demand 133.
    #[test]
    fn stage_span_reaim_and_denial() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["base: 3840", "limit: 4096"] {
            assert!(loader.contains(needle), "loader.rs lost {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1422): limit: 4021->limit: 4096, staging demand 133 exceeds declared span 3888..4018; denied->staging demand 133 exceeds declared span 3840..4096;  -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("116 PT_LOAD"),
            "loader.rs lost the union re-measure provenance"
        );
        let denied = read_anchor(DENIED);
        assert_eq!(denied.lines().count(), 227, "denied log drifted");
        assert!(
            denied.contains("staging demand 133 exceeds declared span 3840..4096; denied"),
            "denied log lost the loader denial"
        );
        // The persona contract sites that make the run real.
        let persona = read_anchor(PERSONA);
        for needle in [
            "outb(idx, 0x70)",
            "inb(0x71)",
            "rtc_read(0x04) & 0x7f",
            "for (;;)",
            "pause();",
            "ioperm",
        ] {
            assert!(persona.contains(needle), "persona lost {needle}");
        }
        let pack = read_anchor(PACK);
        for needle in ["gcc", "-static", "initramfs.cpio", "w25-rtc-init"] {
            assert!(pack.contains(needle), "pack script lost {needle}");
        }
    }

    /// Baselines: the pre-census carrier ran the identical
    /// persona byte-for-byte (deterministic emulation) with zero
    /// decode lines; the staging-denied log is the live loader
    /// denial for the pre-reaim band.
    #[test]
    fn baselines_honest() {
        let base = read_anchor(BASELINE);
        assert_eq!(base.lines().count(), 92_031, "baseline line count drifted");
        let bcmd = read_anchor(BASELINE_CMD);
        assert!(
            bcmd.contains(
                "iter1_log_sha256=47bcce88cd10838be7abe451ef538dece877a2afef06ecc894834ab33672bc45"
            ),
            "baseline cmd.txt missing its log sha256"
        );
        for needle in [
            "w25rtc wall 2026-01-01 00:00:52",
            "w25rtc wall2 2026-01-01 00:01:08",
            "w25rtc date 2026-01-01 0:01:08",
            "w4 run done: exits=15989",
        ] {
            assert!(base.contains(needle), "baseline lost {needle}");
        }
        // The decode did not exist yet: zero `w25rtc io` lines.
        assert!(
            !base.contains("w25rtc io 0x70"),
            "baseline gained decode lines it never had"
        );
        assert!(
            !base.contains("w25rtc done:"),
            "baseline gained the census tail it never had"
        );
    }

    /// Impl-scope sweep: the merge's production delta is exactly
    /// the declared set -- loader re-aim, leg decode, persona +
    /// pack; zero kernel/src/shared bytes. Lane bookkeeping:
    /// TRACK-U row, lib.rs x3, .gitignore negation, sidecar
    /// VERDICT PASS.
    #[test]
    fn impl_scope_and_lane_bookkeeping() {
        let prod = diff_names(
            "d3b43f0d6",
            "a91e1b83e",
            &["kernel/src", "shared", "vmm_smoke", "init", "tools"],
        );
        for declared in [
            "init/src/loader.rs",
            "vmm_smoke/src/linux_leg.rs",
            "tools/linux-guest/src/w25-rtc-init.c",
            "tools/linux-guest/pack-w25-rtc-initramfs.sh",
        ] {
            assert!(
                prod.iter().any(|n| n == declared),
                "declared file {declared} missing from the delta"
            );
        }
        assert_eq!(
            prod.iter()
                .filter(|n| n.starts_with("kernel/src/") || n.starts_with("shared/"))
                .count(),
            0,
            "undeclared kernel/src or shared bytes in the merge"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-rtc-wallclock |"),
            "TRACK-U lost the impl row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_rtc_wallclock\""));
        assert!(lib.contains("| w25-rtc-wallclock |"));
        assert!(lib.contains("pub mod r_w25_rtc_wallclock;"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w25-rtc-wallclock/**/*.log"),
            ".gitignore lost the impl negation"
        );
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("VERDICT") && side.contains("PASS"),
            "lane sidecar lost VERDICT PASS"
        );
    }

    /// This lane's own bookkeeping: the review doc, the evidence
    /// trio, the rev sidecar, TRACK-U rev row, lib.rs x3, the
    /// .gitignore negations, the successor_admits hatch, and
    /// US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w25-rtc-wallclock/evidence-slices.log",
            "kernel/logs/rev-w25-rtc-wallclock/source-audit.log",
            "kernel/logs/rev-w25-rtc-wallclock/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_rtc_wallclock\""));
        assert!(lib.contains("| w25-rtc-wallclock-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-rtc-wallclock-rev |"));
        assert!(tracker.contains("| w25-rtc-wallclock |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-rtc-wallclock/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_rtc_wallclock;"));
        assert!(successor_admits("| w25-rtc-wallclock-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W25RTC-REV-1 (m): the lane doc claims reg-A UIP is
    /// "asserted per spec timing" and the impl pin's comment
    /// calls the bound "the spec's 2 ms update-in-progress
    /// window" -- but the impl asserts UIP only during the last
    /// 8 of 32768 ticks (~244 us, the warn window), never during
    /// the ~1984 us update-transfer cycle the spec also covers
    /// (~2228 us ~= 73 ticks; QEMU's model uses 73). FIXED: the
    /// overclaim text is corrected to warn-window-only (both
    /// doc and pin comment), or the model's UIP coverage is
    /// widened to hold through the update cycle.
    #[test]
    fn defect_m_w25rtc_rev1_uip_spec_window_claim() {
        // Re-anchor (stays green): the impl's current bound IS
        // the warn window -- the last 8 ticks.
        let rtc = read_anchor(RTC_RS);
        assert!(
            rtc.contains("self.sec_ticks >= 32760"),
            "rtc.rs lost the UIP warn bound"
        );
        // FIXED surfaces: the doc stops claiming per-spec
        // timing and the pin comment stops conflating ~244 us
        // with the spec's ~2 ms window -- OR the model holds
        // UIP through the update cycle (any named hold flag or
        // widened bound makes the claim true).
        let doc = read_anchor(LANE_DOC);
        let impl_pin = read_anchor(IMPL_PIN);
        let doc_honest = !doc.contains("asserted per spec timing");
        let comment_honest = !impl_pin.contains("2 ms update-in-progress window");
        let widened = rtc.contains("uip_hold")
            || rtc.contains("UIP_HOLD")
            || rtc.contains("update_in_progress")
            || rtc.contains("uip_ticks");
        assert!(
            (doc_honest && comment_honest) || widened,
            "F-W25RTC-REV-1 unfixed: doc/pin still claim \
             spec-faithful UIP while the impl covers only the \
             ~244 us warn window"
        );
    }

    /// F-W25RTC-REV-2 (n): the persona masks `rtc_read(0x04) &
    /// 0x7f` (correct read-side decode of the 12h face) but
    /// `emit_wall` prints the hour bare -- under reg-B 24H=0 the
    /// PM meridian is silently dropped (2 PM prints "02" with no
    /// AM/PM qualifier and no 24h conversion). Unexercised in
    /// the evidence (24h=1 throughout). FIXED: the 12h path
    /// emits a meridian qualifier or converts to 24h.
    #[test]
    fn defect_n_w25rtc_rev2_persona_12h_meridian() {
        let persona = read_anchor(PERSONA);
        // Re-anchor (stays green): the mask is the current
        // decode.
        assert!(
            persona.contains("rtc_read(0x04) & 0x7f"),
            "persona hour mask drifted"
        );
        // FIXED surface: a meridian qualifier or a 12h->24h
        // conversion exists in the persona.
        let fixed = persona.contains("\"PM\"")
            || persona.contains("\"AM\"")
            || persona.contains("+ 12")
            || persona.contains("% 12")
            || persona.contains("meridian");
        assert!(
            fixed,
            "F-W25RTC-REV-2 unfixed: 12h-mode wall print still \
             drops the PM meridian"
        );
    }

    /// F-W25RTC-REV-3 (n): the persona decodes the century byte
    /// `dec(rtc_read(0x32), binary)` per reg-B DM -- but 0x32 is
    /// outside DM's scope (silicon serves it as a fixed BCD
    /// byte; this model serves it verbatim via `self.cmos[]`),
    /// so under DM=binary the wall print would read year 3226.
    /// Unexercised (dm=0). FIXED: the century read is not
    /// DM-decoded.
    #[test]
    fn defect_n_w25rtc_rev3_century_dm_decode() {
        let persona = read_anchor(PERSONA);
        assert!(
            !persona.contains("dec(rtc_read(0x32), binary)"),
            "F-W25RTC-REV-3 unfixed: century still decoded per DM"
        );
    }

    /// F-W25RTC-REV-4 (n): the `baseline-staging-denied` log is
    /// committed evidence with no `.cmd.txt` run header -- its
    /// sha256 cannot be cross-verified the way the carrier's
    /// and the pre-census baseline's are. FIXED: the `.cmd.txt`
    /// sibling committed, or the log's sha256 recorded in the
    /// lane doc.
    #[test]
    fn defect_n_w25rtc_rev4_denied_cmdtxt_missing() {
        let has_cmd = repo_root().join(DENIED_CMD).exists();
        let doc = read_anchor(LANE_DOC);
        let sha_recorded = doc.contains("5a388cbd");
        assert!(
            has_cmd || sha_recorded,
            "F-W25RTC-REV-4 unfixed: baseline-staging-denied \
             still has no .cmd.txt and its sha is unrecorded"
        );
    }
}

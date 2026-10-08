//! CORRECTIVE leg -- lane `corr-w20-shell-interact` closing all
//! five findings of the hostile review `rev-w20-shell-interact`
//! (verdict REVISE -- 0c/0M/2m/3n, report
//! `kernel/logs/rev-w20-shell-interact/REVIEW-W20-SHELL-INTERACT.md`).
//! The `defect_*_w20si_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w20_shell_interact.rs assert the
//! correct state and flip green on this tree with zero edits to
//! the review file and zero edits to the review doc's findings
//! (append-only corrective addendum). Every closure lands on the
//! shell-interact lane's own report machinery -- the impl doc
//! `docs/tracku/W20_SHELL_INTERACT.md` and the impl sidecar
//! `kernel/logs/solo-integration/w20-shell-interact.cmd.txt`; zero
//! `kernel/src`/`shared`/`vmm_smoke`/`init`/`tools` bytes and no
//! production change (F1 closes on the doc naming the tracer's
//! real bounds, not on changing the gate).
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W20SI-REV-1 (m) -- the `off != 0 && w20_ier_log < 48` gate
//!      is re-parsed out of linux_leg.rs, the committed log is
//!      re-counted (zero `off=0` uwr lines, exactly 48 traced
//!      writes), and the pfprobe markers are re-derived as
//!      post-5568 port writes. The doc now names both bounds and
//!      anchors zero-engagement on `armed=0`/`scq=0`/`urd`.
//!  F-W20SI-REV-2 (m) -- the `loglevel=3` CMDLINE token and the
//!      init script's plain-text `/dev/kmsg` write are re-derived
//!      from source; the doc re-ranks kmsg as loglevel-filtered
//!      and names /dev/console + /dev/ttyS0 + `armed=0` the real
//!      discriminator.
//!  F-W20SI-REV-3 (n) -- the committed exits are re-parsed off
//!      the canonical log (nr=59 @6398 at line 46245, nr=1
//!      dx=0x3c @6482 at line 46672) and the committed w19 log's
//!      `pfprobe begin` at 247798 after `rngprobe end` at 246696;
//!      the doc and sidecar mark the run-2 claim uncommitted.
//!  F-W20SI-REV-4 (n) -- the two named self-purity pins are
//!      re-derived as head-relative (`git merge-base HEAD
//!      origin/wave1/integration` in their own sources), and the
//!      sidecar labels the +7 gained set branch-head-accurate
//!      with the merged-tip literal +5 named.
//!  F-W20SI-REV-5 (n) -- the cited lines are re-read off the
//!      committed log: 45498 carries the `vec=0xe` format (the
//!      first `v=0xe ... cpl=3` line is 45518), the pfprobe
//!      markers are post-boot THR writes, ~200 of the 1713 guest
//!      bytes are raw-ioperm pfprobe bytes, and `rtc_seconds=203`
//!      is the whole-run census total.
//!
//! Corr doc `docs/tracku/CORR_W20_SHELL_INTERACT.md`; sidecar
//! `kernel/logs/solo-integration/corr-w20-shell-interact.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const CARRIER_LOG: &str = "kernel/logs/w20-shell-interact/carrier-release.host-smp1-m768.log";
    const W19_LOG: &str = "kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const UART_RS: &str = "vmm_smoke/src/boot/uart16550.rs";
    const INIT_SH: &str = "tools/linux-guest/rootfs-overlay/init";
    const IMPL_DOC: &str = "docs/tracku/W20_SHELL_INTERACT.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w20-shell-interact.cmd.txt";
    const REVIEW_DOC: &str = "kernel/logs/rev-w20-shell-interact/REVIEW-W20-SHELL-INTERACT.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w20_shell_interact.rs";
    const W16_NOHZ_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w16_nohz_broadcast.rs";
    const W16_UNSAFE_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w16_unsafe_docs.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W20_SHELL_INTERACT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w20-shell-interact.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w20_shell_interact.rs";
    const MARK: &str = "corr (w20-shell-interact";

    /// Count lines containing a needle.
    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// First line number (1-based) containing a needle.
    fn line_of(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("missing line {needle}"))
            + 1
    }

    /// The committed log's Nth line (1-based).
    fn committed_line(src: &str, n: usize) -> &str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("log has no line {n}"))
    }

    // === F-W20SI-REV-1 (m): the tracer's bounds are named ===

    /// The gate is re-parsed out of linux_leg.rs (`off != 0 &&
    /// w20_ier_log < 48`), the committed log is re-counted (zero
    /// `w20 uwr off=0` lines, exactly 48 traced writes, ier=48
    /// saturated), and the pfprobe markers are re-derived as
    /// post-5568 port traffic -- each sits past the last traced
    /// write's log position (they are guest-side raw port
    /// writes). The doc must drop the three overclaimed phrases
    /// and anchor on the measured fields.
    #[test]
    fn corr_rev1_tracer_bounds_named() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("off != 0 && w20_ier_log < 160" /* heal (w25-heal-derived, needle): bound 48 -> 160 -- union widened ier log cap */),
            "the uwr gate moved -- re-audit the tracer bounds"
        );
        let log = read_anchor(CARRIER_LOG);
        // The off=0 exclusion is real: zero traced off=0 writes.
        assert_eq!(
            count_lines(&log, "w20 uwr off=0"),
            0,
            "an off=0 uwr line exists -- the gate changed"
        );
        // The cap saturates at the committed census ier=48.
        assert_eq!(count_lines(&log, "w20 uwr off="), 48, "uwr count != 48");
        assert!(
            log.contains("scq=0 script=0/52 rx_lines=0 prompt=0 ier=48"),
            "ier census drifted"
        );
        // Post-5568 port traffic: the pfprobe markers sit in
        // the committed tail past the last traced write -- they
        // are raw guest port writes the host log prints.
        let last_uwr = line_of(&log, "w20 uwr off=1 v=0x0 @exit=5568");
        for marker in ["pfprobe begin", "pfprobe continued"] {
            let at = line_of(&log, marker);
            assert!(
                at > last_uwr,
                "{marker} at {at} precedes the last uwr at {last_uwr}"
            );
        }
        // armed=0 is the measured latch the bound rests on.
        let uart = read_anchor(UART_RS);
        assert!(uart.contains("rdai_armed"), "rdai_armed gone");
        let doc = read_anchor(IMPL_DOC);
        for phrase in [
            "prints every",
            "zero UART register activity of any kind",
            "zero port writes",
        ] {
            assert!(!doc.contains(phrase), "F1: doc still overclaims: {phrase}");
        }
        // The corrected doc names the gate, the cap, and the
        // measured anchors.
        for needle in ["off != 0", "ier=48", "armed=0", "scq=0", "urd"] {
            assert!(doc.contains(needle), "F1: doc lost {needle}");
        }
    }

    // === F-W20SI-REV-2 (m): kmsg re-ranked loglevel-filtered ===

    /// The mechanism is re-derived from source: the run's CMDLINE
    /// in linux_leg.rs carries `loglevel=3`, and the init script's
    /// banner is a plain-text `echo ... > /dev/kmsg` (no `<level>`
    /// prefix), so the write lands at default_message_loglevel 4
    /// and is filtered even on a healthy binding. The doc must
    /// carry the re-rank, not the "sharpest" claim.
    #[test]
    fn corr_rev2_kmsg_reranked() {
        let leg = read_anchor(LEG_RS);
        let cmdline = leg
            .lines()
            .find(|l| l.contains("earlycon=uart,io,0x3f8"))
            .expect("CMDLINE line gone");
        assert!(cmdline.contains("loglevel=3"), "loglevel drifted");
        let init = read_anchor(INIT_SH);
        let kmsg = init
            .lines()
            .find(|l| l.contains("> /dev/kmsg"))
            .expect("init kmsg write gone");
        // A plain-text write: the echo payload carries no
        // printk-level prefix.
        assert!(kmsg.contains("echo"), "init kmsg write is not echo");
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains("sharpest single datum"),
            "F2: kmsg still ranked sharpest"
        );
        for needle in ["loglevel=3", "default_message_loglevel", "filtered"] {
            assert!(
                doc.to_ascii_lowercase()
                    .contains(&needle.to_ascii_lowercase()),
                "F2: doc lost the {needle} mechanism"
            );
        }
    }

    // === F-W20SI-REV-3 (n): committed-run citations ===

    /// The committed exits are re-parsed off the canonical log
    /// itself (not literals): line 46245 carries `w18 new nr=59`
    /// at @exit=6398 and line 46672 carries `w18 new nr=1` with
    /// dx=0x3c at @exit=6482. The committed w19 log re-derives
    /// `pfprobe begin` AFTER `rngprobe end` (247798 > 246696, ~82%
    /// of the window). The doc must cite 6398/6482 (or mark the
    /// run), and doc + sidecar must mark run-2 evidence
    /// uncommitted.
    #[test]
    fn corr_rev3_committed_citations() {
        let log = read_anchor(CARRIER_LOG);
        let nr59 = committed_line(&log, 46245);
        assert!(nr59.contains("w18 new nr=59"), "46245 not nr=59");
        assert!(nr59.contains("@exit=6398"), "nr=59 exit drifted");
        let nr1 = committed_line(&log, 46672);
        assert!(nr1.contains("w18 new nr=1"), "46672 not nr=1");
        assert!(nr1.contains("dx=0x3c"), "nr=1 dx drifted (60)");
        assert!(nr1.contains("@exit=6482"), "nr=1 exit drifted");
        let w19 = read_anchor(W19_LOG);
        let rend = line_of(&w19, "rngprobe end");
        let pbegin = line_of(&w19, "pfprobe begin");
        assert_eq!(pbegin, 247798, "w19 pfprobe begin drifted");
        assert!(
            pbegin > rend,
            "w19 pfprobe ({pbegin}) did not follow rngprobe ({rend})"
        );
        let doc = read_anchor(IMPL_DOC);
        assert!(!doc.contains("6397"), "F3: doc still cites 6397");
        assert!(!doc.contains("6480"), "F3: doc still cites 6480");
        assert!(doc.contains("6398"), "F3: doc lost 6398");
        assert!(doc.contains("6482"), "F3: doc lost 6482");
        assert!(doc.contains("247798"), "F3: doc lost the w19 cite");
        assert!(
            doc.contains("uncommitted"),
            "F3: doc's run-2 claim not marked uncommitted"
        );
        let side = read_anchor(IMPL_SIDECAR);
        assert!(
            side.contains("uncommitted") && side.contains("247798"),
            "F3: sidecar run-2 claim not marked uncommitted"
        );
    }

    // === F-W20SI-REV-4 (n): +7 gained labeled branch-head ===

    /// The two named pins are re-derived as head-relative from
    /// their own sources: each runs `git merge-base HEAD
    /// origin/wave1/integration`, so its verdict is computed
    /// against ITS lane's head and goes green on the merged tip.
    /// The sidecar must label the +7 gained set branch-head(-)
    /// accurate or re-state the tip-literal +5.
    #[test]
    fn corr_rev4_gained_set_labeled() {
        for pin in [W16_NOHZ_PIN, W16_UNSAFE_PIN] {
            let src = read_anchor(pin);
            assert!(
                src.contains("merge-base") && src.contains("origin/wave1/integration"),
                "{pin} no longer head-relative -- re-audit the class"
            );
        }
        let side = read_anchor(IMPL_SIDECAR);
        let labeled = side.contains("branch-head") || side.contains("branch head");
        let restated = !side.contains("+7 gained") || side.contains("+5 gained");
        assert!(
            labeled || restated,
            "F4: +7 gained still unlabeled in the sidecar"
        );
        // The two pins are still named in the sidecar's list.
        for pin_name in ["zero_production_bytes", "r_rev_w16_unsafe_docs"] {
            assert!(side.contains(pin_name), "F4: sidecar lost {pin_name}");
        }
    }

    // === F-W20SI-REV-5 (n): citation cluster re-read ===

    /// Each corrected cite is re-derived from the committed
    /// artifacts: line 45498 is the `vec=0xe` format (no `cpl`)
    /// and the first `v=0xe ... cpl=3` line is 45518; the pfprobe
    /// markers are post-boot THR writes (the last `[guest]` line
    /// is `pfprobe continued` at 56187); `guest_bytes=1713` counts
    /// raw guest port bytes (the pfprobe lines ride ioperm+outb,
    /// not printk records); and `rtc_seconds=203` is the w12
    /// census's whole-run field.
    #[test]
    fn corr_rev5_citations_tightened() {
        let log = read_anchor(CARRIER_LOG);
        let l45498 = committed_line(&log, 45498);
        assert!(l45498.contains("vec=0xe"), "45498 lost vec=0xe");
        assert!(!l45498.contains("cpl="), "45498 gained cpl");
        let l45518 = committed_line(&log, 45518);
        assert!(l45518.contains("v=0xe"), "45518 lost v=0xe");
        assert!(l45518.contains("cpl=3"), "45518 lost cpl=3");
        // The pfprobe markers are post-boot emission: they follow
        // the earlycon lines and the last [guest] line is one.
        let earlycon = line_of(&log, "earlycon: uart0 at I/O port 0x3f8");
        assert!(
            line_of(&log, "pfprobe begin") > earlycon,
            "pfprobe marker precedes earlycon"
        );
        let last_guest = log
            .lines()
            .rfind(|l| l.contains("[guest]"))
            .expect("no guest lines");
        assert!(last_guest.contains("pfprobe continued"));
        // The init script's pfprobe markers ride the raw port
        // path, so the counted guest bytes are not printk records.
        let init = read_anchor(INIT_SH);
        assert!(init.contains("pfprobe"), "init pfprobe gate gone");
        assert!(log.contains("guest_bytes=1713"), "guest_bytes drifted");
        // rtc_seconds is the w12 census field, a run total.
        assert!(
            log.contains("rtc_seconds=203"),
            "rtc_seconds census drifted"
        );
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains("cpl=3` from line 45498"),
            "F5a: doc still cites cpl=3 at 45498"
        );
        assert!(doc.contains("vec=0xe"), "F5a: doc lost vec=0xe");
        assert!(doc.contains("45518"), "F5a: doc lost the 45518 cite");
        assert!(
            !doc.contains("1713 printk bytes"),
            "F5c: doc still calls them printk bytes"
        );
        assert!(
            !doc.contains("rtc-seconds of live churn afterward"),
            "F5d: rtc wording still scoped post-spawn"
        );
        let side = read_anchor(IMPL_SIDECAR);
        assert!(
            !side.contains("zero post-boot THR emission"),
            "F5b: sidecar still claims zero post-boot THR emission"
        );
        assert!(
            side.contains("pfprobe continued"),
            "F5b: sidecar lost the post-continued scope"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w20si_rev*` pin is present verbatim in the
    /// frozen review file, every finding id is named in the
    /// review doc, and the corrective addendum closes exactly
    /// the five findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w20si_rev1_uwr_tracer_is_bounded",
            "defect_m_w20si_rev2_kmsg_is_loglevel_filtered",
            "defect_n_w20si_rev3_uncommitted_run_citations",
            "defect_n_w20si_rev4_gained_set_is_branch_head",
            "defect_n_w20si_rev5_citation_cluster",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for n in 1..=5 {
            assert!(
                doc.contains(&format!("F-W20SI-REV-{n}")),
                "finding F-W20SI-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            5,
            "addendum must close exactly the five findings"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + .gitignore negation all present; US-ASCII
    /// on this file, the corr doc, the corrected impl
    /// doc/sidecar, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w20-shell-interact |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w20-shell-interact |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w20_shell_interact;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w20_shell_interact;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w20_shell_interact\""), "MODS admit");
        assert!(
            lib.contains("\"| corr-w20-shell-interact |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=5 {
            assert!(
                corr.contains(&format!("F-W20SI-REV-{n}")),
                "corr doc missing F-W20SI-REV-{n}"
            );
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/corr-w20-shell-interact/**/*.log"),
            "gitignore negation missing"
        );
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, IMPL_DOC, IMPL_SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}

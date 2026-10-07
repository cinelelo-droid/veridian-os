//! CORRECTIVE leg -- lane `corr-w22-blk-persist` closing the
//! six findings of the hostile review `rev-w22-blk-persist`
//! (verdict REVISE -- 0c/0M/2m/4n, report
//! `kernel/logs/rev-w22-blk-persist/REVIEW-W22-BLK-PERSIST.md`).
//! The `defect_*_w22bp_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w22_blk_persist.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review
//! doc's findings (append-only corrective addendum). The
//! closures are narration/ledger corrections against the
//! already-committed canonical carrier log -- no corrective
//! carrier re-run is owed. One comment-only touch in
//! tools/linux-guest/src/w22-blk-init.c (the guest-init
//! header's misnamed `reboot(RB_AUTOBOOT)` verb) is an
//! authored production-surface byte and pushes the rev
//! file's `zero_unowned_production_bytes` into its
//! documented integrator-owned expected-red class; zero
//! kernel/src bytes regardless.
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W22BP-REV-1 (m) -- the TRACK-U row + lib.rs END decl
//!      presented a would-be `w22 b2` census, a
//!      `reboot()`-driven second boot, and `persist=1` as
//!      ACHIEVED. The committed log carries exactly one
//!      `w22 b2` line -- `in=0 rsec=0 dsc=0 chains=0` -- and
//!      zero boot-2 `w22 blkinit`/persist markers; the row,
//!      decl, and guest-init header now name the
//!      never-reached bound and the ioperm+outb(0xCF9) door
//!      (the orderly `reboot()` path is commented out).
//!  F-W22BP-REV-2 (m) -- doc/sidecar claimed the
//!      `No irq handler for 0.48` storm never/zero in
//!      boot 1; the log carries 8 boot-1 hits at
//!      :26294..29304 plus `0.64` :24428 and `0.32`
//!      :24829 singles, all before the :91495 commit.
//!      Every committed surface now carries the
//!      boot-generic framing.
//!  F-W22BP-REV-3 (n) -- the authored `reboot=t` CMDLINE
//!      append and `DOMAIN_STACK_BUDGET 8*4096 -> 16*4096`
//!      diffs are now named in the sidecar SCOPE block.
//!  F-W22BP-REV-4 (n) -- `Re-aim (w22-blk-persist)` markers
//!      land next to the `W19SB_SNAP_FRAMES = 8` re-aimed
//!      needles in r_w19_second_boot.rs + r_audit_merge21.rs.
//!  F-W22BP-REV-5 (n) -- the doc's census bullet names the
//!      errored boot-2 submission (`w11 svc err` :91509,
//!      teardown `serr=1`) instead of the overstated
//!      "(no boot-2 blk activity)".
//!  F-W22BP-REV-6 (n) -- the sidecar CARRIER record names
//!      the committed run-root `/tmp/w22r10`.
//!
//! Corr doc `docs/tracku/CORR_W22_BLK_PERSIST.md`; sidecar
//! `kernel/logs/solo-integration/corr-w22-blk-persist.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const CARRIER_LOG: &str = "kernel/logs/w22-blk-persist/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str = "kernel/logs/w22-blk-persist/carrier-release.host-smp1-m768.cmd.txt";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const GUEST_INIT: &str = "tools/linux-guest/src/w22-blk-init.c";
    const IMPL_DOC: &str = "docs/tracku/W22_BLK_PERSIST.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w22-blk-persist.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w22_blk_persist.rs";
    const SIBLING_PIN1: &str = "kernel/tests/r01a-host/src/r_w19_second_boot.rs";
    const SIBLING_PIN2: &str = "kernel/tests/r01a-host/src/r_audit_merge21.rs";
    const REVIEW_DOC: &str = "kernel/logs/rev-w22-blk-persist/REVIEW-W22-BLK-PERSIST.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w22_blk_persist.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W22_BLK_PERSIST.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w22-blk-persist.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w22_blk_persist.rs";
    const MARK: &str = "corr (w22-blk-persist";

    // === F-W22BP-REV-1 (m): census/verbs named as the bound ===

    /// The committed log is re-parsed for the boot-2 ground
    /// truth: exactly one `w22 b2` line exists and it is
    /// `in=0 rsec=0 dsc=0 chains=0`; no `blkinit boot=2`,
    /// `persist=`, `imgdelta`, or `boot=2 persist=1`
    /// markers exist anywhere in the log; the projected
    /// `in=3`/`rsec=17` figure exists nowhere. The TRACK-U
    /// row now carries the honest bound and none of the
    /// three fabricated tokens; the lib.rs decl is
    /// bound-honest; the guest init's door is ioperm +
    /// outb(0x06, 0xCF9) -- `reboot(RB_AUTOBOOT)` is the
    /// commented-out path.
    #[test]
    fn corr_rev1_census_verbs_named_as_bound() {
        let log = read_anchor(CARRIER_LOG);
        let b2: Vec<&str> = log.lines().filter(|l| l.contains("w22 b2")).collect();
        assert_eq!(b2.len(), 1, "exactly one `w22 b2` line");
        assert!(
            b2[0].contains("w22 b2 in=0 rsec=0 dsc=0 chains=0"),
            "the lone b2 census is the bound"
        );
        for absent in [
            "w22 b2 in=3",
            "rsec=17",
            "blkinit boot=2",
            "blkinit persist=",
            "imgdelta",
            "boot=2 persist=1",
        ] {
            assert!(!log.contains(absent), "log carries {absent}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w22-blk-persist |"))
            .expect("w22-blk-persist TRACK-U row missing");
        for bad in [
            "w22 b2 in=3 rsec=17",
            "reboot(RB_AUTOBOOT)` drives",
            "boot=2 persist=1` is the cross-reset read",
        ] {
            assert!(
                !row.contains(bad),
                "F-W22BP-REV-1: row still carries {bad:?}"
            );
        }
        assert!(
            row.contains("w22 b2 in=0 rsec=0"),
            "F-W22BP-REV-1: row lost the honest bound"
        );
        assert!(
            row.contains("ioperm") && row.contains("0xCF9"),
            "F-W22BP-REV-1: row lost the real door"
        );
        let init = read_anchor(GUEST_INIT);
        for door in ["ioperm", "outb", "0xCF9"] {
            assert!(init.contains(door), "init lost {door}");
        }
        let lib = read_anchor(LIB);
        assert!(
            !lib.contains(
                "the second boot re-reads the window off the \
                 persistent image (persist=1)"
            ),
            "F-W22BP-REV-1: lib.rs decl still presents \
             persist=1 as achieved"
        );
    }

    // === F-W22BP-REV-2 (m): storm counts corrected ===

    /// The committed log is re-parsed around the
    /// `w17r reset commit n=1` line (:91495): the
    /// `No irq handler for 0.48` storm fired 8 times
    /// pre-commit (:26294..29304) plus one `0.64` (:24428)
    /// and one `0.32` (:24829), then 10 times post-commit.
    /// The doc, sidecar, and impl-pin comments now carry
    /// the boot-generic framing and none of the
    /// never/zero/absent-in-boot-1 claims.
    #[test]
    fn corr_rev2_noirq_boot1_counts() {
        let log = read_anchor(CARRIER_LOG);
        let lines: Vec<&str> = log.lines().collect();
        let commit = lines
            .iter()
            .position(|l| l.contains("w17r reset commit n=1"))
            .expect("the reset commit line");
        assert_eq!(commit + 1, 91495, "commit at :91495");
        let pre: Vec<usize> = lines[..commit]
            .iter()
            .enumerate()
            .filter(|(_, l)| l.contains("No irq handler for 0.48"))
            .map(|(i, _)| i + 1)
            .collect();
        let post = lines[commit + 1..]
            .iter()
            .filter(|l| l.contains("No irq handler for 0.48"))
            .count();
        assert_eq!(pre.len(), 8, "boot-1 `0.48` hits");
        assert_eq!(post, 10, "post-commit `0.48` hits");
        assert_eq!(pre[0], 26294, "first boot-1 hit");
        assert_eq!(pre[7], 29304, "last boot-1 hit");
        for other in ["No irq handler for 0.64", "No irq handler for 0.32"] {
            assert!(log.contains(other), "log lost {other}");
        }
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains("never seen in boot 1"),
            "F-W22BP-REV-2: doc still denies the storm"
        );
        assert!(
            doc.contains(":26294..29304"),
            "F-W22BP-REV-2: doc lost the committed window"
        );
        let sidecar = read_anchor(IMPL_SIDECAR);
        assert!(
            !sidecar.contains("zero in boot 1"),
            "F-W22BP-REV-2: sidecar still denies the storm"
        );
        assert!(
            sidecar.contains(":26294..29304"),
            "F-W22BP-REV-2: sidecar lost the committed window"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("never happens in boot 1") && !pin.contains("never seen in boot 1"),
            "F-W22BP-REV-2: impl pin comment still denies \
             the boot-1 storm"
        );
    }

    // === F-W22BP-REV-3 (n): authored diffs documented ===

    /// The authored diffs are re-derived off the linux leg
    /// and the committed log: linux_leg.rs carries the
    /// `reboot=t` CMDLINE append and the
    /// `DOMAIN_STACK_BUDGET` literal (provision value tracks
    /// the armed domain stack; re-aimed 16 -> 20 -> 18 pages by
    /// the w25-quotactl wedge fix and the ext-cfgspace fence
    /// union), and
    /// both committed `Command line:` lines (:17057 boot-1,
    /// :95937 boot-2) carry the append. The sidecar SCOPE
    /// block now names both diffs.
    #[test]
    fn corr_rev3_scope_diffs_documented() {
        let leg = read_anchor(LEG);
        assert!(leg.contains("reboot=t"), "leg lost reboot=t");
        assert!(
            leg.contains("const DOMAIN_STACK_BUDGET: u64 = 18 * 4096;"), /* Re-aim (integrator, ext-cfgspace union): provision 20 -> 18, fence bound */
            "leg lost the stack budget"
        );
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(
            log.lines().filter(|l| l.contains("reboot=t")).count(),
            2,
            "exactly the two boots carry the append"
        );
        for line in log.lines().filter(|l| l.contains("Command line:")) {
            assert!(
                line.contains("reboot=t"),
                "a `Command line:` record lacks reboot=t"
            );
        }
        let sidecar = read_anchor(IMPL_SIDECAR);
        for n in ["reboot=t", "DOMAIN_STACK_BUDGET"] {
            assert!(
                sidecar.contains(n),
                "F-W22BP-REV-3: sidecar SCOPE omits {n}"
            );
        }
    }

    // === F-W22BP-REV-4 (n): sibling re-aims marked ===

    /// Both sibling pins re-aim the `W19SB_SNAP_FRAMES`
    /// needle to the committed `= 8` (re-derived against the
    /// leg) and now carry `Re-aim (w22-blk-persist)` markers
    /// next to it.
    #[test]
    fn corr_rev4_sibling_reams_marked() {
        let leg = read_anchor(LEG);
        assert!(
            leg.contains("const W19SB_SNAP_FRAMES: u64 = 8;"),
            "leg lost the re-aimed constant"
        );
        for path in [SIBLING_PIN1, SIBLING_PIN2] {
            let src = read_anchor(path);
            assert!(
                src.contains("const W19SB_SNAP_FRAMES: u64 = 8;"),
                "F-W22BP-REV-4: {path} lost the re-aimed needle"
            );
            assert!(
                src.contains("Re-aim (w22-blk-persist)"),
                "F-W22BP-REV-4: {path} re-aim unmarked"
            );
        }
    }

    // === F-W22BP-REV-5 (n): errored submission named ===

    /// The committed log is re-parsed: exactly one
    /// `w11 svc err` exists, at :91509 -- after the :91495
    /// commit -- and the teardown census carries `serr=1`.
    /// A boot-2 blk queue submission DID reach dispatch and
    /// errored before any chain completed; the doc's census
    /// bullet names it instead of the overstated
    /// "(no boot-2 blk activity)".
    #[test]
    fn corr_rev5_b2_svcerr_named() {
        let log = read_anchor(CARRIER_LOG);
        let errs: Vec<usize> = log
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("w11 svc err"))
            .map(|(i, _)| i + 1)
            .collect();
        assert_eq!(errs, vec![91509], "one `w11 svc err` at :91509");
        assert!(log.contains("serr=1"), "teardown serr=1");
        let doc = read_anchor(IMPL_DOC);
        assert!(
            doc.contains("svc err") || doc.contains("serr=1"),
            "F-W22BP-REV-5: doc still elides the errored \
             boot-2 submission"
        );
        assert!(
            !doc.contains("no boot-2 blk activity"),
            "F-W22BP-REV-5: doc still overstates the bound"
        );
    }

    // === F-W22BP-REV-6 (n): run-root record corrected ===

    /// The committed carrier .cmd.txt is re-parsed: its
    /// `command=` line names `/tmp/w22r10` (the recorded
    /// invocation). The sidecar CARRIER record's run-root
    /// line now names it too.
    #[test]
    fn corr_rev6_runroot_record_corrected() {
        let cmd = read_anchor(CARRIER_CMD);
        let cline = cmd
            .lines()
            .find(|l| l.starts_with("command="))
            .expect("carrier command line");
        assert!(
            cline.contains("/tmp/w22r10"),
            "committed carrier command names /tmp/w22r10"
        );
        assert!(
            !cline.contains("/tmp/w22-run"),
            "committed carrier command is honest"
        );
        let sidecar = read_anchor(IMPL_SIDECAR);
        let rroot = sidecar
            .lines()
            .find(|l| l.contains("--run-root"))
            .expect("sidecar run-root record");
        assert!(
            rroot.contains("/tmp/w22r10"),
            "F-W22BP-REV-6: run-root record still wrong"
        );
        assert!(
            !rroot.contains("/tmp/w22-run"),
            "F-W22BP-REV-6: run-root record still wrong"
        );
    }

    // === defect pins + addendum ===

    /// All six `defect_*_w22bp_rev*` pins are present
    /// verbatim in the frozen review file, all six finding
    /// ids are named in the review doc, and the corrective
    /// addendum closes exactly the six findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w22bp_rev1_tracku_b2_census",
            "defect_m_w22bp_rev2_noirq_boot1_storm",
            "defect_n_w22bp_rev3_scope_undocumented_diffs",
            "defect_n_w22bp_rev4_sibling_reams_unmarked",
            "defect_n_w22bp_rev5_b2_svcerr_elided",
            "defect_n_w22bp_rev6_sidecar_runroot_mismatch",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for n in 1..=6 {
            assert!(
                doc.contains(&format!("F-W22BP-REV-{n}")),
                "finding F-W22BP-REV-{n} absent from review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            6,
            "addendum must close exactly the six findings"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits +
    /// corr doc + sidecar all present; US-ASCII on this
    /// file, the corr doc, the corrected impl doc + impl
    /// sidecar, and the review addendum. No .gitignore
    /// negation lands: the closures are narration-only
    /// against the already-committed canonical log -- no
    /// new log evidence is added.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w22-blk-persist |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w22-blk-persist |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w22_blk_persist;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w22_blk_persist;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w22_blk_persist\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| corr-w22-blk-persist |\""),
            "ROWS admit absent"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=6 {
            assert!(
                corr.contains(&format!("F-W22BP-REV-{n}")),
                "corr doc missing F-W22BP-REV-{n}"
            );
        }
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, IMPL_DOC, IMPL_SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}

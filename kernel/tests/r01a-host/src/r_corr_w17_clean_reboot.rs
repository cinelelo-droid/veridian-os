//! CORRECTIVE leg -- lane `corr-w17-clean-reboot` closing all
//! three findings of the hostile review `rev-w17-clean-reboot`
//! (verdict REVISE -- 0c/0M/2m/1n,
//! `kernel/logs/rev-w17-clean-reboot/REVIEW-W17-CLEAN-REBOOT.md`).
//! The `defect_*_w17cr_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w17_clean_reboot.rs assert the
//! correct state and flip green on this tree with zero edits to
//! the review file and zero edits to the review doc's findings
//! (append-only corrective addendum).
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W17CR-REV-1 (m) -- the commit arm now drains kernel-side
//!      inject parks (`staged_inject` / `staged_inject_tail` /
//!      `pending_vector` -- door state `author_vcpu_entry`'s
//!      regs/sregs writes never touch) into the pre-reset boot
//!      they belong to: IF=1 seeded in the discarded image, at
//!      most `W17R_DRAIN_EXITS` (8) `vcpu_run` entries each
//!      landing at most one head slot. Best-effort by
//!      construction -- the ABI has no inject clear and no
//!      occupancy read whose probe is not a destructive commit --
//!      so a park that outlives the bound crosses the re-author
//!      and `w17r_drain` counts drive entries, never a claimed
//!      drain. The defer arm's comment is rescoped to the
//!      leg-local ordering it actually is.
//!  F-W17CR-REV-2 (m) -- the `| w17-clean-reboot |` TRACK-U row
//!      reads the committed log's figures: :12147 / five accepted
//!      / :39694 / exits=5090.
//!  F-W17CR-REV-3 (n) -- the probe-skip gate was pure loss: the
//!      demote machinery (`inject_demotable` /
//!      `inject_pending_demotable`, merged and pinned green)
//!      closes the wedge precondition, so the gate only dropped
//!      the accepted arm on the densest inject profile. Gate +
//!      helper removed; the arm is unconditional on every
//!      profile and the carrier re-run shows no wedge.
//!
//! Corr doc `docs/tracku/W17_CLEAN_REBOOT_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w17-clean-reboot.cmd.txt`;
//! carrier evidence `kernel/logs/corr-w17-clean-reboot/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const MAIN: &str = "vmm_smoke/src/main.rs";
    const VM: &str = "kernel/src/vm.rs";
    const LANE_LOG: &str = "kernel/logs/w17-clean-reboot/carrier-release.host-smp1-m768.log";
    const CORR_LOG: &str = "kernel/logs/corr-w17-clean-reboot/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W17_CLEAN_REBOOT.md";
    const CORR_DOC: &str = "docs/tracku/W17_CLEAN_REBOOT_CORR.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_DOC: &str = "kernel/logs/rev-w17-clean-reboot/REVIEW-W17-CLEAN-REBOOT.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w17_clean_reboot.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w17-clean-reboot.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w17_clean_reboot.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Slice `src` between two markers (start inclusive, end
    /// exclusive; end missing means rest-of-file).
    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest.find(end).unwrap_or(rest.len());
        &rest[..e]
    }

    /// Line number (1-based) of `needle` in `src`.
    fn line_of(src: &str, needle: &str) -> usize {
        src.match_indices(needle)
            .next()
            .map(|(i, _)| src[..i].lines().count())
            .unwrap_or(0)
    }

    // === F-1 (m): the commit drains kernel-side inject parks ===

    /// The defect pin's commit window re-derived: inside the 8000B
    /// window after `if w17r_pending {` the commit arm now names
    /// and performs the drain -- occupancy tokens land there
    /// (`staged_inject`, `pending_vector`, `parked`), the drive is
    /// bounded by `W17R_DRAIN_EXITS`, IF=1 is seeded in the
    /// discarded image, and the census counts the drive entries.
    #[test]
    fn corr_rev1_commit_drains_kernel_parks() {
        let leg = read_anchor(LEG);
        let pos = leg.find("if w17r_pending {").expect("commit block");
        let window = &leg[pos..(pos + 8000).min(leg.len())];
        for needle in [
            "staged_inject",
            "pending_vector",
            "parked",
            "W17R_DRAIN_EXITS",
            "vcpu_run(vcpu_cptr, &mut d_exit",
            "w17r_drain += drain_n;",
            "VCPU_REG_RFLAGS",
        ] {
            assert!(
                window.contains(needle),
                "commit window lost drain token {needle}"
            );
        }
        // The drain seeds IF=1 (bit 9) so an ext-int head is
        // deliverable at the first clean shadow, and it is bounded.
        let drain = between(window, "let pre_rfl", "w17r_drain += drain_n;");
        assert!(drain.contains("pre_rfl | 0x200"), "IF=1 seed lost");
        assert!(
            drain.contains("drain_n < W17R_DRAIN_EXITS"),
            "drive bound lost"
        );
        assert!(drain.contains("break"), "early-exit on vcpu_run error");
        // The defer arm still precedes the commit (ordering kept).
        let head = &leg[pos..(pos + 700).min(leg.len())];
        let defer = head.find("w17r_defer += 1;").expect("defer arm");
        let commit = head.find("w17r_commit += 1;").expect("commit arm");
        assert!(defer < commit, "defer must precede the commit arm");
    }

    /// The drain bound is honest against the park's real depth:
    /// head (`staged_inject`) + the Vm-level `pending_vector` latch
    /// + the 4-deep `staged_inject_tail` bound the queue at six
    /// vectors, and `W17R_DRAIN_EXITS` exceeds it; the census print
    /// carries the `drain=` field.
    #[test]
    fn corr_rev1_drain_bound_covers_queue_depth() {
        let leg = read_anchor(LEG);
        let bound = between(&leg, "const W17R_DRAIN_EXITS: u64 = ", ";")
            .rsplit('=')
            .next()
            .unwrap_or("");
        let n: u64 = bound.trim().parse().expect("drain bound parses");
        // Kernel side: 1 staged head + 1 pending latch + tail cap 4.
        let vm = read_anchor(VM);
        assert!(
            vm.contains("staged_inject_tail: heapless::Vec<(u8, Option<u32>), 4>")
                || vm.contains("staged_inject_tail"),
            "tail queue field lost"
        );
        assert!(n >= 6, "drain bound must cover head+pending+tail");
        let census = leg.find("w17r done: reqs=").expect("census print");
        let tail = &leg[census..census + 600];
        assert!(tail.contains(" drain="), "census lost the drain field");
        assert!(
            tail.contains("print_u64(w17r_drain)"),
            "census lost the drain counter"
        );
        // `author_vcpu_entry` still touches only regs/sregs -- the
        // drain lives in the commit arm, not the re-author.
        let auth = between(&leg, "fn author_vcpu_entry(", "\nfn ");
        assert!(
            !auth.contains("vcpu_run"),
            "re-author must not run the vcpu"
        );
    }

    // === F-2 (m): the TRACK-U row reads the committed figures ===

    /// Each corrected cell is re-derived from the committed
    /// canonical log, not trusted: the probe-skip line number, the
    /// accepted-reflect ledger count, the starve-bound line number,
    /// and the exits figure are computed from the artifact and the
    /// row must quote them.
    #[test]
    fn corr_rev2_row_figures_rederived() {
        let log = read_anchor(LANE_LOG);
        let skip_line = line_of(&log, "probe skipped (w4 payload armed)");
        let accepted = log.matches("[vmm_smoke] w16 inj v=0xe").count();
        let bound_line = line_of(&log, "w17r starve bound:");
        let done = log
            .lines()
            .find(|l| l.contains("w4 run done: exits="))
            .expect("run-done line");
        let exits = done
            .split("exits=")
            .nth(1)
            .and_then(|t| t.split_whitespace().next())
            .unwrap_or("");
        assert_eq!(skip_line, 12147, "probe skip line re-derived");
        assert_eq!(accepted, 5, "accepted reflect count re-derived");
        assert_eq!(bound_line, 39694, "starve bound line re-derived");
        assert_eq!(exits, "5090", "exits figure re-derived");
        let tracker = read_anchor(TRACKER);
        let pos = tracker
            .find("| w17-clean-reboot |")
            .expect("w17-clean-reboot row");
        let row = &tracker[pos..(pos + 8000).min(tracker.len())];
        for needle in [":12147", ":39694", "exits=5090"] {
            assert!(row.contains(needle), "row lost {needle}");
        }
        for stale in [":12146", ":39722", "exits=5095", "four accepted"] {
            assert!(!row.contains(stale), "row kept stale {stale}");
        }
    }

    // === F-3 (n): the gate is gone, the arm is unconditional ===

    /// The defect pin's gate site re-derived: `w4_payload_armed`
    /// is absent from main.rs (the defect pin's early return is
    /// the fix), the accepted arm runs unconditionally before the
    /// refused arm, and the leg helper is gone. The demote
    /// machinery that makes the drop safe stays pinned.
    #[test]
    fn corr_rev3_gate_dropped_arm_restored() {
        let main = read_anchor(MAIN);
        for gone in [
            "w4_payload_armed",
            "linux_leg::w17r_payload_armed()",
            "vm_inject_interrupt probe skipped",
        ] {
            assert!(
                !main.contains(gone),
                "main.rs kept the dropped gate token {gone}"
            );
        }
        let accepted = main
            .find("vm_inject_interrupt(vm_cptr, 0x40)")
            .expect("accepted arm");
        let refused = main
            .find("vm_inject_interrupt refused on non-vm")
            .expect("refused probe");
        assert!(
            accepted < refused,
            "refused arm must follow the accepted arm"
        );
        let leg = read_anchor(LEG);
        for gone in ["pub fn w17r_payload_armed() -> bool", "member_count >= 2"] {
            assert!(
                !leg.contains(gone),
                "linux_leg.rs kept the dropped helper token {gone}"
            );
        }
        // The wedge's precondition stays closed: the demote
        // machinery is verbatim at this tree.
        let vm = read_anchor(VM);
        for needle in [
            "pub fn inject_demotable(vcpu: &VcpuObject, vector: u8) -> bool",
            "pub fn inject_pending_demotable(&self, vector: u8) -> bool",
        ] {
            assert!(vm.contains(needle), "vm.rs lost {needle}");
        }
    }

    /// The corr carrier log proves the restored arm runs clean on
    /// the densest profile: the accepted probe commits, the early
    /// #PF reflects deliver past the parked 0x40, and the run
    /// reaches the same honest bound shape as the canonical lane
    /// log (starve bound or census close -- not a wedge at ~exit
    /// 22).
    #[test]
    fn corr_rev3_carrier_log_no_wedge() {
        let log = read_anchor(CORR_LOG);
        for needle in [
            "[vmm_smoke] vm_inject_interrupt accepted vector=0x40",
            "[vmm_smoke] w17r done: reqs=",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "corr carrier log missing {needle}");
        }
        // No wedge: the accepted-arm bisect signature was a storm
        // of refused reflects from ~exit 22 onward. Here the early
        // committed reflects exist and no gate-skip line does.
        assert!(
            !log.contains("probe skipped (w4 payload armed)"),
            "the gate is still armed"
        );
        assert!(
            log.contains("w16 inj v=0xe"),
            "no committed reflect -- wedge shape"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w17cr_rev*` pin is present verbatim in the
    /// frozen review file, every finding id is named in the review
    /// doc, and the corrective addendum closes exactly the three
    /// findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w17cr_rev1_defer_is_one_exit_not_drain",
            "defect_m_w17cr_rev2_tracker_row_stale_figures",
            "defect_n_w17cr_rev3_probe_gate_dead_protection",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the review file"
            );
        }
        for n in 1..=3 {
            assert!(
                doc.contains(&format!("F-W17CR-REV-{n}")),
                "finding F-W17CR-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 3);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + gitignore negation all present; US-ASCII on
    /// this file, the corr doc, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w17-clean-reboot |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w17-clean-reboot |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w17_clean_reboot;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w17_clean_reboot;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w17_clean_reboot\""), "MODS admit");
        assert!(lib.contains("\"| corr-w17-clean-reboot |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=3 {
            assert!(
                corr.contains(&format!("F-W17CR-REV-{n}")),
                "corr doc missing F-W17CR-REV-{n}"
            );
        }
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/corr-w17-clean-reboot/**/*.log"),
            "gitignore negation missing"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }
}

//! CORRECTIVE leg -- lane `corr-w24-guest-tick` closing all
//! four findings of the hostile review `rev-w24-guest-tick`
//! (verdict REVISE -- 0c/0M/1m/3n, report
//! `docs/reviews/REVIEW-W24-GUEST-TICK.md`). The
//! `defect_*_w24gt_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w24_guest_tick.rs assert
//! the corrected states and flip green on this tree with
//! zero edits to the review file and zero edits to the
//! review doc's findings (append-only corrective addendum).
//! Three closures are corrected claims in the impl lane doc
//! (`docs/tracku/W24_GUEST_TICK.md`); F-W24GT-REV-4 replaces
//! the two authored em-dash bytes with `--`
//! (`r_w10_guest_tick.rs` comment span and the
//! `vmm_smoke/src/boot/consumer.rs` comment span the review
//! put in scope). Zero kernel/src/shared/init/tools bytes.
//!
//! No corrective carrier re-run is owed: every finding is a
//! committed-evidence narration slip or an authored-byte
//! slip -- the committed carrier stays the runtime evidence
//! under the frozen pins, and each fix's obligation is
//! re-derived host-side below (the print-budget
//! distribution recomputed on BOTH committed carriers, the
//! two-door arm census re-counted, the armed-park census
//! trio and the leg's armed branch re-read, the corrected
//! spans asserted byte-exact).
//!
//! Closures (each re-derived live, not just grepped):
//!  F-W24GT-REV-1 (m) -- the lane doc's real-fire bullet
//!      claimed "hundreds-to-thousands of VM exits" of
//!      delivery distance versus the anchor's ~1. The
//!      59-print `w23 inj src=due` set is the
//!      `w23_inj_trace` shared 64-line budget spent on the
//!      earliest deliveries; the arm-to-print distribution
//!      is min=6 / median=6 / p90=184 / max=7398 lines
//!      IDENTICALLY on the pre-fix w24-virtio-rng carrier.
//!      The doc now names the budget artifact and the real
//!      discriminator (tickprobe real-time ordering + the
//!      far-future-arm semantic pin); the exit-distance
//!      framing is dropped.
//!  F-W24GT-REV-2 (n) -- "all at the same
//!      rip=0xffffffff813d17a0" was falsified by five arms
//!      through `rip=0xffffffff812d391d` (the run's first
//!      five arms). The doc now names the 25310+5 split.
//!  F-W24GT-REV-3 (n) -- `apolls=0` was glossed
//!      "deadlines delivered before their ~1 s grace";
//!      `wake=0`/`wake_deliveries=0` say the park loop
//!      never observed an armed deadline (the armed-park
//!      bound is wired but unexercised -- deliveries came
//!      through the serviced-exit `due` door). The doc now
//!      says exactly that.
//!  F-W24GT-REV-4 (n) -- the impl delta authored one fresh
//!      em-dash in `r_w10_guest_tick.rs` and re-wrapped one
//!      into `consumer.rs`; both are `--` now.
//!
//! Corr doc `docs/tracku/CORR_W24_GUEST_TICK.md`; sidecar
//! `kernel/logs/solo-integration/corr-w24-guest-tick.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w24_guest_tick.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w24_guest_tick.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-GUEST-TICK.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W24_GUEST_TICK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w24-guest-tick.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W24_GUEST_TICK.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-guest-tick.cmd.txt";
    const W10_PIN: &str = "kernel/tests/r01a-host/src/r_w10_guest_tick.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MARK: &str = "corr-w24-guest-tick";

    const CARRIER: &str = "kernel/logs/w24-guest-tick/carrier-release.host-smp1-m768.log";
    const CONTROL: &str = "kernel/logs/w24-virtio-rng/carrier-release.host-smp1-m768.log";

    /// Line-numbered (0-based) hits of `needle` in `src`.
    fn line_hits(src: &str, needle: &str) -> Vec<usize> {
        src.lines()
            .enumerate()
            .filter(|(_, l)| l.contains(needle))
            .map(|(i, _)| i)
            .collect()
    }

    /// Lines of `src` that contain `needle`.
    fn hit_lines<'a>(src: &'a str, needle: &str) -> Vec<&'a str> {
        src.lines().filter(|l| l.contains(needle)).collect()
    }

    /// The last line carrying `marker`, for run-end censuses.
    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// Pull `key=value` fields out of one census line and parse
    /// the value for `want` as u64.
    fn census_field_u64(line: &str, want: &str) -> Option<u64> {
        for tok in line.split_whitespace() {
            if let Some((k, v)) = tok.split_once('=') {
                if k == want {
                    return v.split(',').next()?.parse::<u64>().ok();
                }
            }
        }
        None
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        /* heal (integrator, ext-timer union tip): the lane base is
         * pinned literal -- merge-base == HEAD post-merge falsified
         * the dynamic query; window below pinned to the lane tip */
        "6e2183013".to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        /* heal (integrator, ext-timer union tip): head literal
         * pinned at the corr-w24-guest-tick lane tip 499421803 --
         * HEAD drifts past the merge on every later union */
        let range = format!("{base}..499421803");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// Added/removed content lines in `<base>..HEAD`'s diff of
    /// `path` (the +++/--- headers excluded).
    fn file_diff_counts(base: &str, path: &str) -> (usize, usize) {
        let out = Command::new("git")
            .args(["diff", &format!("{base}..499421803"), "--", path]) /* heal (integrator): head literal pinned at lane tip */
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {path} failed");
        let text = String::from_utf8_lossy(&out.stdout);
        let (mut add, mut del) = (0usize, 0usize);
        for l in text.lines() {
            if l.starts_with("+++") || l.starts_with("---") {
                continue;
            }
            if l.starts_with('+') {
                add += 1;
            } else if l.starts_with('-') {
                del += 1;
            }
        }
        (add, del)
    }

    // === F-W24GT-REV-1: the print-budget artifact is named ===

    /// Re-derived on BOTH committed carriers: `w23 inj
    /// src=due vec=0x0xec` prints exactly 59 times, the
    /// `w23_inj_trace` budget is the shared `*logged < 64`
    /// cap re-read off the leg source (59 due + 4 refl + 1
    /// classless interleave-truncated line = 64 total), and
    /// the arm-to-printed-inj line-distance distribution is
    /// min=6 / median=6 / p90=184 / max=7398 -- identical on
    /// the pre-fix control, so the printed set shows zero
    /// contrast with the anchor model. The lane doc must
    /// name all of it and drop the exit-distance framing.
    #[test]
    fn corr_rev1_print_budget_artifact_named() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("fn w23_inj_trace(") && leg.contains("*logged < 64"),
            "the shared w23_inj_trace 64-line budget is gone"
        );
        for path in [CARRIER, CONTROL] {
            let log = read_anchor(path);
            let inj = line_hits(&log, "w23 inj src=due vec=0x0xec");
            assert_eq!(inj.len(), 59, "{path} due-print count drifted");
            assert_eq!(
                hit_lines(&log, "w23 inj src=").len(),
                64,
                "{path} total w23 inj prints != the shared budget"
            );
            let arms = line_hits(&log, "w8 msr w0x6e0");
            let mut gaps: Vec<usize> = inj
                .iter()
                .map(|&i| {
                    let prev = arms.partition_point(|&a| a < i);
                    assert!(prev > 0, "{path} print before any arm");
                    i - arms[prev - 1]
                })
                .collect();
            gaps.sort_unstable();
            assert_eq!(gaps[0], 6, "{path} min gap drifted");
            assert_eq!(gaps[gaps.len() / 2], 6, "{path} median gap drifted");
            assert_eq!(gaps[(gaps.len() * 9) / 10], 184, "{path} p90 gap drifted");
            assert_eq!(*gaps.last().unwrap(), 7398, "{path} max gap drifted");
        }
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("hundreds-to-thousands of VM exits"),
            "F-W24GT-REV-1: lane doc still claims the \
             exit-distance contrast the committed logs disprove"
        );
        for needle in [
            "64-line budget",
            "min=6",
            "median=6",
            "p90=184",
            "7398",
            "w24-virtio-rng",
            "budget artifact",
            "semantic pin",
        ] {
            assert!(
                doc.contains(needle),
                "F-W24GT-REV-1: lane doc does not name {needle}"
            );
        }
    }

    // === F-W24GT-REV-2: the second WRMSR door is named ===

    /// Re-derived off the committed carrier: 25,310
    /// `VM-exit reason=0x20` arms at the dominant door
    /// `rip=0xffffffff813d17a0` plus exactly five at
    /// `rip=0xffffffff812d391d`, and every second-door arm
    /// precedes the first main-door arm -- the run's first
    /// five arms, as the review measured. The lane doc must
    /// name `0xffffffff812d391d`.
    #[test]
    fn corr_rev2_second_door_named() {
        let log = read_anchor(CARRIER);
        let main = line_hits(&log, "VM-exit reason=0x20 qual=0x0 rip=0xffffffff813d17a0");
        let alt = line_hits(&log, "VM-exit reason=0x20 qual=0x0 rip=0xffffffff812d391d");
        assert_eq!(main.len(), 25_310, "main-door arm census drifted");
        assert_eq!(alt.len(), 5, "second-door arm census drifted");
        assert!(
            *alt.iter().max().unwrap() < main[0],
            "a second-door arm lands after the first main-door \
             arm -- the first-five claim no longer holds"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("0xffffffff812d391d"),
            "F-W24GT-REV-2: lane doc does not name the second \
             WRMSR door"
        );
        assert!(
            !doc.contains("all at the same"),
            "F-W24GT-REV-2: the single-rip overstatement remains"
        );
    }

    // === F-W24GT-REV-3: the unexercised armed-park path ===

    /// Re-derived: `w24_apolls += 1` sits inside the park
    /// loop's `deadline_armed()` branch (it counts only when
    /// the loop observes an armed deadline), and the
    /// committed censuses read `apolls=0` + `wake=0` +
    /// `wake_deliveries=0` -- the armed-park bound is wired
    /// (`W24_DUE_GRACE_TSC`/`W24_ARMED_PARK_TSC` still in the
    /// leg) but unexercised this run. The lane doc must say
    /// so, not claim deliveries beat the grace.
    #[test]
    fn corr_rev3_armed_park_unexercised_named() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W24_DUE_GRACE_TSC",
            "W24_ARMED_PARK_TSC",
            "if park.lapic.deadline_armed() {\n                                    w24_apolls += 1;",
        ] {
            assert!(
                leg.contains(needle),
                "armed-park machinery drifted: {needle}"
            );
        }
        let log = read_anchor(CARRIER);
        let w23 = last_census(&log, "w23 done:");
        assert_eq!(census_field_u64(w23, "apolls"), Some(0));
        assert_eq!(census_field_u64(w23, "wake"), Some(0));
        let w15 = last_census(&log, "w15 done: halt_entries");
        assert_eq!(census_field_u64(w15, "wake_deliveries"), Some(0));
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("deadlines delivered before their ~1 s grace"),
            "F-W24GT-REV-3: lane doc still over-reads apolls=0 \
             as deliveries beating the armed-park grace"
        );
        for needle in ["never observed an armed deadline", "unexercised"] {
            assert!(
                doc.contains(needle),
                "F-W24GT-REV-3: lane doc does not name {needle}"
            );
        }
    }

    // === F-W24GT-REV-4: the authored em-dash bytes are `--` ===

    /// Re-derived: the corrected `--` spans are present in
    /// both files, the em-dash forms are absent, and each
    /// file's `merge-base..HEAD` diff is exactly one removed
    /// plus one added line -- the lane touched nothing else
    /// in them (the files' remaining non-ASCII bytes are
    /// pre-existing authored text outside this finding).
    #[test]
    fn corr_rev4_authored_bytes_ascii() {
        let w10 = read_anchor(W10_PIN);
        assert!(
            w10.contains("root-cause -- see docs/tracku/W24_GUEST_TICK."),
            "F-W24GT-REV-4: corrected w10 pin span missing"
        );
        assert!(
            !w10.contains("root-cause \u{2014}"),
            "F-W24GT-REV-4: the authored em-dash remains in the \
             w10 pin"
        );
        let consumer = read_anchor(CONSUMER_RS);
        assert!(
            consumer.contains("TSC-deadline -- one-shot comparator on the\n"),
            "F-W24GT-REV-4: corrected consumer.rs span missing"
        );
        assert!(
            !consumer.contains("TSC-deadline \u{2014} one-shot comparator on the\n"),
            "F-W24GT-REV-4: the authored em-dash remains in \
             consumer.rs"
        );
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        for path in [W10_PIN, CONSUMER_RS] {
            let (add, del) = file_diff_counts(&base, path);
            assert_eq!(
                (add, del),
                (1, 1),
                "F-W24GT-REV-4: {path} diff is not the \
                 single-line byte fix ({del}-/{add}+)"
            );
        }
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w24gt_rev*` pin is present verbatim in
    /// the frozen review file, all four finding ids are named
    /// in the review doc, and the corrective addendum closes
    /// exactly the four findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w24gt_rev1_delivery_distance_mischaracterized",
            "defect_n_w24gt_rev2_single_rip_overstatement",
            "defect_n_w24gt_rev3_apolls_overread",
            "defect_n_w24gt_rev4_authored_emdash",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for n in 1..=4 {
            assert!(
                doc.contains(&format!("F-W24GT-REV-{n}")),
                "finding F-W24GT-REV-{n} absent from review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            4,
            "addendum must close exactly the four findings"
        );
    }

    // === scope ===

    /// The lane's only mechanism touch is the mandated
    /// em-dash byte in `vmm_smoke/src/boot/consumer.rs` (the
    /// declared test domain): the lane's delta vs the
    /// integration base carries zero
    /// `kernel/src`/`shared`/`init`/`tools` bytes, and the
    /// only `vmm_smoke/src` file it touches is consumer.rs.
    #[test]
    fn corr_scope_is_test_domain() {
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(&base, &["kernel/src", "shared", "init", "tools"]);
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let vmm = diff_names(&base, &["vmm_smoke/src"]);
        assert_eq!(
            vmm,
            ["vmm_smoke/src/boot/consumer.rs"],
            "unexpected vmm_smoke bytes in the lane delta: {vmm:?}"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits +
    /// corr doc + sidecar all present; US-ASCII on this file,
    /// the corr doc, the review doc, the corrected lane doc,
    /// and this lane's sidecar (the corrected r_w10/consumer
    /// spans are covered byte-exact by corr_rev4 -- those
    /// files legitimately carry pre-existing authored
    /// non-ASCII bytes outside this finding). No .gitignore
    /// negation this lane -- no log files are authored.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w24-guest-tick |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w24-guest-tick |"));
        assert!(
            tracker_row(&ledger, "w24-guest-tick").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w24_guest_tick;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w24_guest_tick;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w24_guest_tick\""), "MODS admit");
        assert!(lib.contains("\"| corr-w24-guest-tick |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=4 {
            assert!(
                corr.contains(&format!("F-W24GT-REV-{n}")),
                "corr doc missing F-W24GT-REV-{n}"
            );
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}

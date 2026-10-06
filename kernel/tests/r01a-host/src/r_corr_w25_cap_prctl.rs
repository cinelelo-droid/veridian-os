//! CORRECTIVE leg -- lane `corr-w25-cap-prctl` closing the
//! three open findings of the hostile review
//! `rev-w25-cap-prctl` (verdict REVISE -- 0C/0M/0m/4nn,
//! report `docs/tracku/reviews/w25-cap-prctl.md`; this lane
//! branched off `origin/wave1/integration` tip `6e4860ef8`
//! -- the review's own merge, which already carried the F-4
//! diff3-marker heal). The `defect_n_w25cap_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_cap_prctl.rs`
//! assert the corrected states; this module re-derives the
//! healed states host-side. Zero edits to the review pin
//! file and zero edits to the review doc's findings (an
//! append-only `## Corrective addendum
//! (corr-w25-cap-prctl)` section closes the report).
//!
//! Findings + closures:
//!  F-W25CAP-REV-1 (nn) -- "the sixteen w25cp census
//!      arms" miscount recorded on three surfaces: the
//!      lane doc `docs/tracku/W25_CAP_PRCTL.md`, the
//!      loader's armed cap-prctl clause
//!      (`init/src/loader.rs` stage_span mega-line), and
//!      the impl pin's own doc comments
//!      (`r_w25_cap_prctl.rs` machinery + stage_span
//!      notes). The committed machinery arms FIFTEEN mark
//!      scans per site: the fourteen stage marks plus the
//!      `bnd` refusal-door counter (30 `contains("w25cp `
//!      arms across the two drain sites; 18 counter decls
//!      = 15 stage+bnd + cg/cs/pc; the pin's own :138
//!      comment always said "the same fifteen scans").
//!      CLOSED: all three surfaces record fifteen.
//!  F-W25CAP-REV-2 (nn) -- the lane sidecar's `get`
//!      bullet (`kernel/logs/solo-integration/
//!      w25-cap-prctl.cmd.txt`) glossed the capget
//!      effective+permitted masks `e=ffffffff p=ffffffff
//!      e2=000001ff p2=000001ff` as "a full bounding set".
//!      The bounding set (`cap_bset`) is the separate
//!      kernel object the `brd` stage reads via
//!      `PR_CAPBSET_READ` (rc=1 for CAP_SYS_BOOT, -EINVAL
//!      for cap 64). Same gloss class charged on
//!      rev-w25-keyctl (clk=). CLOSED: the bullet names
//!      the live effective+permitted mask pair.
//!  F-W25CAP-REV-3 (nn) -- the lane doc claimed the comm
//!      name doors "were all unexercised until this
//!      persona" and the impl pin's doc comment claimed
//!      "the per-task prctl doors were unexercised" --
//!      overbroad: `w25-acct`'s kid already ran
//!      `prctl(PR_SET_NAME,"w25ackid")` with the kernel's
//!      acct_v3 record verifying `comm=w25ackid ok=1`
//!      (and w25-landlock + w25-seccomp ran
//!      PR_SET_NO_NEW_PRIVS). Only the PR_GET_NAME
//!      read-back door was genuinely novel. CLOSED: both
//!      surfaces scope the novelty to the read-back and
//!      disclose w25-acct's prior SET exercise.
//!
//! `defect_n_w25cap_rev4_gitignore_markers` was already
//! green at this lane's base -- the review's own merge
//! dropped the committed diff3 markers in the union; no
//! corr touch owed.
//!
//! All three fixes are record-surface wording -- the
//! committed carrier
//! (`kernel/logs/w25-cap-prctl/carrier-release.host-smp1-m768.log`)
//! already carries the truth and stays the runtime
//! evidence under the frozen pins; no corrective carrier
//! re-run or persona re-pack is owed.
//!
//! Corr doc `docs/tracku/CORR_W25_CAP_PRCTL.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-cap-prctl.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-cap-prctl/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_cap_prctl.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_cap_prctl.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_cap_prctl.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-cap-prctl.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_CAP_PRCTL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-cap-prctl.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-cap-prctl.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_CAP_PRCTL.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOG: &str = "kernel/logs/w25-cap-prctl/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-cap-prctl/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-cap-prctl-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-cap-prctl-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-cap-prctl-initramfs.sh";
    const ACCT_INIT: &str = "tools/linux-guest/src/w25-acct-init.c";
    const ACCT_LOG: &str = "kernel/logs/w25-acct/carrier-release.host-smp1-m768.log";
    const DIFF: &str = "kernel/logs/corr-w25-cap-prctl/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-cap-prctl/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-cap-prctl/head-failed.txt";
    const MARK: &str = "corr-w25-cap-prctl";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`6e4860ef8` -- the review's own merge); head = this
    /// lane's last content commit `LANE_HEAD`. The anchor
    /// commit above `LANE_HEAD` touches only this pin
    /// file's window literals, so the window still covers
    /// every authored byte outside that anchor.
    const LANE_HEAD: &str = "fb433b13d02fe6cefeb85abe28a01d9d444bf6dd";
    fn merge_base() -> String {
        "6e4860ef8f001a01adc7835788c32d27a3541c04".to_string()
    }

    /// `git diff --name-only <base>..<LANE_HEAD> -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// Removed/added content lines of a `git diff -U0` body.
    fn diff_lines(diff: &str) -> (Vec<String>, Vec<String>) {
        let mut removed = Vec::new();
        let mut added = Vec::new();
        for l in diff.lines() {
            if l.starts_with("---") || l.starts_with("+++") {
                continue;
            }
            if let Some(b) = l.strip_prefix('-') {
                removed.push(b.trim_end().to_string());
            } else if let Some(b) = l.strip_prefix('+') {
                added.push(b.trim_end().to_string());
            }
        }
        (removed, added)
    }

    // === F-W25CAP-REV-1 (nn): the census arms are FIFTEEN
    //        scans per site (14 stage marks + `bnd`), and
    //        all three miscounting surfaces now record it.

    /// Re-derived from `vmm_smoke/src/linux_leg.rs`: the
    /// leg arms `contains("w25cp <stage> ")` scans for the
    /// fourteen stage marks ini/get/set/inv/esr/snm/gnm/
    /// brd/bin/dmp/bad/cls/cnt/all plus the `bnd` refusal
    /// door -- fifteen needles at EACH of the two drain
    /// sites (the THR-line drain and the tail-flush
    /// mirror), 30 arms total; the counter decl block is
    /// eighteen `let mut w25cp_` decls = 15 stage+bnd +
    /// cg/cs/pc ledger counters. The healed surfaces: the
    /// lane doc records "the fifteen w25cp census arms",
    /// the loader's armed cap-prctl clause records
    /// "fifteen w25cp census arms", and the impl pin's
    /// comments record "the fifteen per-stage marker
    /// scans" / "the fifteen ... w25cp arms" -- the "sixteen"
    /// miscount (copy-pasted from the w25-mount-api clause)
    /// is gone from all three.
    #[test]
    fn corr_rev1_census_arms_fifteen() {
        let leg = read_anchor(LEG_RS);
        assert_eq!(
            leg.matches("contains(\"w25cp ").count(),
            30,
            "arm census drifted: expected 15 needles x 2 drain sites"
        );
        assert_eq!(
            leg.matches("let mut w25cp_").count(),
            18,
            "counter decl census drifted: expected 15 stage+bnd + 3 ledger"
        );
        for stage in [
            "ini", "get", "set", "inv", "esr", "snm", "gnm", "brd", "bin", "dmp", "bad", "bnd",
            "cls", "cnt", "all",
        ] {
            let needle = format!("contains(\"w25cp {stage} \")");
            assert_eq!(
                leg.matches(&needle).count(),
                2,
                "needle {needle} not armed at both drain sites"
            );
        }
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("the fifteen w25cp census arms"),
            "lane doc does not record the fifteen-arm census"
        );
        assert!(
            !doc.contains("sixteen"),
            "the sixteen miscount survives in the lane doc"
        );
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("fifteen w25cp census arms"),
            "loader clause does not record the fifteen-arm census"
        );
        assert!(
            !loader.contains("sixteen w25cp census arms"),
            "the sixteen miscount survives in the loader clause"
        );
        assert!(loader.contains("157 PT_LOAD"), "armed clause premise gone");
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("the fifteen per-stage marker scans"),
            "impl pin machinery comment not healed"
        );
        assert!(
            !pin.contains("sixteen"),
            "the sixteen miscount survives in the impl pin"
        );
        // The pin's own machinery comment at :138 always
        // carried the truth -- verify it still does.
        assert!(
            pin.contains("the same fifteen scans"),
            "impl pin's :138 truth anchor moved"
        );
    }

    // === F-W25CAP-REV-2 (nn): the `get` bullet names the
    //        real effective+permitted masks; the bounding
    //        set gloss is gone.

    /// Re-derived from `w25-cap-prctl-uart.h`: capget is nr
    /// 125, prctl nr 157, `PR_CAPBSET_READ` 23 -- the `brd`
    /// stage's door -- and CAP_SYS_BOOT 22. The carrier's
    /// `w25cp brd cap=22 rc=1` mark is the real bounding-set
    /// read (cap_bset), while the `get` mark's `e=`/`p=`/
    /// `e2=`/`p2=` words are the effective and permitted
    /// masks of pid 1. The healed sidecar bullet names the
    /// live effective+permitted mask pair and drops the
    /// "full bounding set" gloss; the `brd` bullet's
    /// "bounding-set read" phrasing stands (it is the true
    /// one).
    #[test]
    fn corr_rev2_get_bullet_real_masks() {
        let h = read_anchor(UART_H);
        for needle in [
            "W25CP_PR_CAPBSET_READ 23",
            "W25CP_SYS_capget",
            "W25CP_CAP_SYS_BOOT",
        ] {
            assert!(h.contains(needle), "uart.h missing {needle}");
        }
        let log = read_anchor(LOG);
        assert_eq!(
            log.matches("w25cp brd cap=22 rc=1 ok=1").count(),
            1,
            "the brd bounding-set read moved off the carrier"
        );
        let s = read_anchor(LANE_SIDECAR);
        let at = s.find("get =").expect("get bullet missing");
        let win = &s[at..(at + 900).min(s.len())];
        assert!(
            win.contains("e=ffffffff"),
            "get bullet no longer records the masks"
        );
        assert!(
            win.contains("effective") && win.contains("permitted"),
            "the real effective/permitted masks are not named"
        );
        assert!(
            !win.contains("bounding set"),
            "the bounding-set gloss survives in the get bullet"
        );
        // The true bounding-set read at `brd` stands.
        let brd = s.find("brd =").expect("brd bullet missing");
        let bwin = &s[brd..(brd + 400).min(s.len())];
        assert!(
            bwin.contains("PR_CAPBSET_READ") && bwin.contains("bounding-set"),
            "the brd bullet lost its true bounding-set read"
        );
    }

    // === F-W25CAP-REV-3 (nn): the comm/prctl novelty claim
    //        is scoped to the read-back door and names
    //        w25-acct's prior PR_SET_NAME exercise.

    /// Re-derived: `w25-acct`'s persona already exercised
    /// the comm-SET door --
    /// `w25_prctl(W25_PR_SET_NAME, (unsigned long)name, ...)`
    /// at `w25-acct-init.c` with `static const char name[16]
    /// = "w25ackid"`, and its carrier carries the kernel's
    /// own acct_v3 verification `comm=w25ackid ok=1`;
    /// w25-landlock + w25-seccomp ran PR_SET_NO_NEW_PRIVS.
    /// Only the PR_GET_NAME read-back door was novel on this
    /// lane. The healed surfaces scope the claim: the lane
    /// doc names "the comm-name read-back" among the
    /// unexercised doors AND discloses w25-acct's prior SET
    /// exercise; the impl pin's doc comment does the same
    /// ("the novel per-task door" = the read-back).
    #[test]
    fn corr_rev3_comm_door_scoped() {
        // Re-anchor the premise: w25-acct exercised
        // PR_SET_NAME, kernel-verified.
        let acct = read_anchor(ACCT_INIT);
        for needle in [
            "W25_PR_SET_NAME",
            "\"w25ackid\"",
            "w25_prctl(W25_PR_SET_NAME",
        ] {
            assert!(
                acct.contains(needle),
                "acct's PR_SET_NAME door moved: {needle}"
            );
        }
        let alog = read_anchor(ACCT_LOG);
        assert!(
            alog.contains("comm=w25ackid ok=1"),
            "the kernel-verified comm=w25ackid record is absent"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("w25-acct"),
            "lane doc does not disclose w25-acct's prior PR_SET_NAME"
        );
        assert!(
            doc.contains("read-back") && doc.contains("PR_GET_NAME"),
            "lane doc does not scope novelty to the read-back door"
        );
        let buggy_doc = doc.contains("the comm name") && doc.contains("unexercised until");
        assert!(
            !buggy_doc,
            "lane doc still claims the comm doors all unexercised"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("w25-acct"),
            "impl pin does not disclose w25-acct's prior PR_SET_NAME"
        );
        assert!(
            pin.contains("read-back"),
            "impl pin does not scope novelty to the read-back door"
        );
        let buggy_pin = pin.contains("per-task prctl doors") && pin.contains("unexercised");
        assert!(
            !buggy_pin,
            "impl pin still claims all per-task prctl doors unexercised"
        );
        // The true mark-prefix novelty stands: no capget/
        // capset/prctl mark existed before this lane.
        assert!(
            doc.contains("no capget/capset/prctl mark"),
            "the true mark-prefix novelty claim moved"
        );
    }

    // === The defect pins + finding ids are intact; the
    //        append-only addendum closes exactly the three
    //        open findings (F-4 was already healed at the
    //        base).

    /// The `defect_n_w25cap_rev*` pin names exist verbatim
    /// in the frozen review pin file, the review doc's own
    /// finding headings stand, and the append-only
    /// corrective addendum names the F-W25CAP-REV-* ids and
    /// marks exactly the three open findings CLOSED --
    /// F-4's marker heal rode in with the merge and is
    /// named in the addendum's defect-pins paragraph.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25cap_rev1_census_arm_count",
            "defect_n_w25cap_rev2_sidecar_bset_gloss",
            "defect_n_w25cap_rev3_comm_door_novelty",
            "defect_n_w25cap_rev4_gitignore_markers",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "### F-W25CAP-REV-1",
            "### F-W25CAP-REV-2",
            "### F-W25CAP-REV-3",
            "### F-W25CAP-REV-4",
        ] {
            assert!(doc.contains(id), "finding heading {id} absent");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-cap-prctl)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in [
            "F-W25CAP-REV-1",
            "F-W25CAP-REV-2",
            "F-W25CAP-REV-3",
            "F-W25CAP-REV-4",
        ] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            3,
            "the addendum must close exactly the three open findings"
        );
    }

    // === Scope guard: record surfaces only -- the sole
    //        `init/` byte is the one-word heal inside the
    //        loader mega-line's cap-prctl clause; the
    //        frozen pins, the persona, and the evidence
    //        untouched; the review doc append-only; the
    //        TRACKER delta row-confined; every healed
    //        surface confined to its fix sites.

    /// The lane delta over the literal window
    /// `6e4860ef8..LANE_HEAD` touches no `kernel/src`,
    /// `shared`, `libveridian`, `vmm_smoke`, or `tools`
    /// bytes; `init/` is exactly the one-word `w25cp` arm
    /// heal inside the loader's cap-prctl clause; the
    /// frozen review pin file, the persona sources, the
    /// pack script, and the committed carrier artifacts are
    /// byte-identical; the review doc delta is append-only;
    /// the TRACKER delta is confined to the new
    /// `| corr-w25-cap-prctl |` END row; each healed
    /// surface's delta is exactly its fix sites; everything
    /// else sits on declared record surfaces.
    #[test]
    fn corr_scope_record_surfaces_only() {
        let base = merge_base();
        assert!(!base.is_empty(), "no merge-base pinned");
        for dir in ["kernel/src", "shared", "libveridian", "vmm_smoke", "tools"] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // init/ delta = exactly the loader mega-line's
        // cap-prctl clause heal (one word, one line).
        let init_names = diff_names(&base, &["init"]);
        assert_eq!(
            init_names,
            vec![LOADER_RS.to_string()],
            "init delta exceeds the loader heal: {init_names:?}"
        );
        let (removed, added) = diff_lines(&diff_text(&base, LOADER_RS));
        assert_eq!(removed.len(), 1, "loader delta removes {removed:?}");
        assert_eq!(added.len(), 1, "loader delta adds {added:?}");
        assert!(
            removed[0].contains("sixteen w25cp census arms")
                && added[0].contains("fifteen w25cp census arms"),
            "loader heal is not the sixteen -> fifteen arm-count word"
        );
        let (lr, la) = (
            removed[0].replace("sixteen w25cp census arms", "X"),
            added[0].replace("fifteen w25cp census arms", "X"),
        );
        assert_eq!(lr, la, "loader mega-line changed beyond the arm count");
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN, LOG, LOG_CMD, INIT_C, UART_H, PACK_SH, ACCT_INIT, ACCT_LOG,
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only over the
        // merge base -- the findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The TRACKER delta adds only the corr END row
        // (plus the blank separator lines the append
        // carries); the impl + rev rows stand verbatim.
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| corr-w25-cap-prctl |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // The lane doc delta is exactly the two healed
        // clauses; no added line carries a stale literal.
        let (doc_removed, doc_added) = diff_lines(&diff_text(&base, LANE_DOC));
        let expected_doc_removed: Vec<String> = [
            "capset round-trip, the bounding-set read, the comm name",
            "doors, and the dumpable mutation were all unexercised until",
            "this persona.",
            "demand 173 (the sixteen w25cp census arms + the cg/cs/pc",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            doc_removed, expected_doc_removed,
            "lane doc delta exceeded the fix sites"
        );
        for l in &doc_added {
            assert!(
                !l.contains("sixteen") && !l.contains("the comm name"),
                "lane doc add keeps a stale literal: {l:?}"
            );
        }
        // The impl pin delta is exactly the healed comment
        // sites; no added line carries a stale literal.
        let (pin_removed, pin_added) = diff_lines(&diff_text(&base, IMPL_PIN));
        let expected_pin_removed: Vec<String> = [
            "//! read, the capset round-trip, and the per-task prctl doors",
            "//! were unexercised. This lane's persona (one static binary",
            "    /// present at tip: the sixteen per-stage marker scans in",
            "    /// DDENV, feature w22-virtio-console on) -- the sixteen",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            pin_removed, expected_pin_removed,
            "impl pin delta exceeded the fix sites"
        );
        for l in &pin_added {
            assert!(
                !l.contains("sixteen") && !l.contains("per-task prctl doors"),
                "impl pin add keeps a stale literal: {l:?}"
            );
        }
        // The impl sidecar's delta is exactly the stale
        // gloss lines this lane replaced; no added line
        // carries the bounding-set gloss back.
        let (sc_removed, sc_added) = diff_lines(&diff_text(&base, LANE_SIDECAR));
        let expected_sc_removed: Vec<String> = [
            "          p2=000001ff -- a full bounding set on the payload",
            "          kernel's init, all 41 caps -- and chw=1 reports",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            sc_removed, expected_sc_removed,
            "sidecar delta exceeded the fix site: {sc_removed:?}"
        );
        for l in &sc_added {
            assert!(
                !l.contains("bounding set"),
                "sidecar add keeps a stale literal: {l:?}"
            );
        }
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LANE_DOC,
            LIB_RS,
            SELF_RS,
            IMPL_PIN,
            LOADER_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-cap-prctl/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files
    /// exist, US-ASCII authored surfaces, the review
    /// addendum marked, and the `.gitignore` negations
    /// for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-cap-prctl |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-cap-prctl");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-cap-prctl").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_cap_prctl;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_cap_prctl;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_cap_prctl\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-cap-prctl |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_blk_write_path <
        // r_corr_w25_cap_prctl < r_corr_w25_chroot_pivot.
        let mine = line_idx(&lib, "\"r_corr_w25_cap_prctl\"");
        let prev = line_idx(&lib, "\"r_corr_w25_blk_write_path\"");
        let next = line_idx(&lib, "\"r_corr_w25_chroot_pivot\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-cap-prctl-rev |.
        let rev_row = line_idx(&lib, "\"| w25-cap-prctl-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-cap-prctl |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25CAP-REV-1",
            "F-W25CAP-REV-2",
            "F-W25CAP-REV-3",
            "F-W25CAP-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level
        // there).
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LANE_DOC,
            IMPL_PIN,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_cap_prctl") || l.contains("corr-w25-cap-prctl"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-cap-prctl/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-cap-prctl/**/*.log",
            "!kernel/logs/corr-w25-cap-prctl/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}

//! CORRECTIVE leg -- lane `corr-w25-broker-dropbomb` closing
//! the single open finding of the hostile review
//! `rev-w25-broker-dropbomb` (verdict REVISE -- 0C/0M/0m/1n;
//! report `docs/tracku/reviews/w25-broker-dropbomb.md`, merged
//! PR #719 into `wave1-integration` (dash); this lane branched
//! off `origin/wave1-integration` tip `a31977f03` -- the review
//! had already merged, so no fuse was needed. The remote also
//! carries `wave1/integration` (slash) at `1f5e79d42` without
//! the merges; the PR base is the slash branch). The defect pin
//! `defect_n_w25bdb_rev1_bind_window_overclaim` in
//! `kernel/tests/r01a-host/src/r_rev_w25_broker_dropbomb.rs`
//! asserts the healed state; this module re-derives it
//! host-side. Zero edits to the review pin file, zero edits to
//! the review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-broker-dropbomb)` section closes the
//! report), and ZERO kernel/src bytes -- the heal is a
//! pin-file-only re-needle of the fix lane's own sibling pin.
//!
//! Finding + closure:
//!  F-BDB-REV-1 (n) -- fix pin `fix_pu5_sibling_consumers_clean`
//!      (r_fix_w25_broker_dropbomb.rs) needled
//!      `bomb:session.bomb,` inside a `pub fn bind_driver<` ..
//!      `/// F-11: revocation applies` window spanning all three
//!      sibling-consumer fns, so the literal it measured landed
//!      only at the activate pair's rebuild sites (:506/:545)
//!      while the assert named bind_driver's own carry --
//!      vacuous for that claim in both directions.
//!      CLOSED by the dispatched split: the bind-scoped window
//!      `pub fn bind_driver<` .. `pub fn activate_device<` now
//!      needles bind_driver's true carry
//!      `Ok(session.transition(driver))` -- the armed bomb rides
//!      inside `transition()` (session.rs:102
//!      `bomb: self.bomb`) -- and BOTH Err-arm tuple returns
//!      (disarm-on-error is the by-value session return; the
//!      InvalidStateTransition arm the review noted was never
//!      asserted is pinned too), while the activate pair's own
//!      window owns the `bomb:session.bomb,` count (exactly 2).
//!      Dispatch file-name drift disclosed: the pin lives in
//!      `r_fix_w25_broker_dropbomb.rs`, not the dispatch's
//!      `r_fix_w25_sys2_atomicity.rs`.
//!
//! Corr doc `docs/tracku/CORR_W25_BROKER_DROPBOMB.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-broker-dropbomb.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-broker-dropbomb/`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_broker_dropbomb.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD.
    /// Placeholder until the records commit lands, then frozen
    /// to its sha.
    const LANE_HEAD: &str = "TBD-UNSET";
    /// The `origin/wave1-integration` (dash) tip this lane
    /// branched off -- the dispatch's BASE; the review merge
    /// already sat inside it.
    const BASE: &str = "a31977f03";
    const FIX_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_broker_dropbomb.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_broker_dropbomb.rs";
    const BROKER_RS: &str = "kernel/src/platform/broker/broker.rs";
    const SESSION_RS: &str = "kernel/src/platform/broker/session.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-broker-dropbomb.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_BROKER_DROPBOMB.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_BROKER_DROPBOMB.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-broker-dropbomb.cmd.txt";
    const FIX_SIDECAR: &str = "kernel/logs/solo-integration/w25-broker-dropbomb.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-broker-dropbomb.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const MARK: &str = "corr-w25-broker-dropbomb";
    /// The defect pin this lane flips green.
    const DEFECT: &str = "defect_n_w25bdb_rev1_bind_window_overclaim";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// `code` with `//` line comments stripped (a needle scan
    /// must not trip on prose the author wrote).
    fn code_only(code: &str) -> String {
        code.lines()
            .map(|l| l.split("//").next().unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// First line carrying `needle` (1-based).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// `(start, end)` line numbers of the window opening at the
    /// line carrying `open` .. the line before the line carrying
    /// `next` -- the sibling-window idiom.
    fn fn_window(text: &str, open: &str, next: &str) -> (usize, usize) {
        let start = line_idx(text, open);
        let end = line_idx(text, next);
        assert!(start < end, "window inverted: {open} .. {next}");
        (start, end)
    }

    /// The raw (unstripped) text of the window.
    fn window_text(text: &str, open: &str, next: &str) -> String {
        let (start, end) = fn_window(text, open, next);
        text.lines()
            .skip(start - 1)
            .take(end - start)
            .collect::<Vec<_>>()
            .join("\n")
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
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only BASE..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane window
    /// (changed lines only count for scope guards).
    fn diff_text(path: &str) -> String {
        let range = format!("{BASE}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-BDB-REV-1 (n): bind_driver's own carry is the
    //        transition() result, and the healed pin asserts it
    //        in a bind-scoped window; the activate field literal
    //        moved to the window that owns it.

    /// Production-side re-derivation of the finding's premises:
    /// inside bind_driver's OWN window (`pub fn bind_driver<` ..
    /// `pub fn activate_device<`) the armed session moves via
    /// `Ok(session.transition(driver))` -- zero
    /// `bomb:session.bomb,` literals, zero defuses -- and both
    /// Err arms return the session by value; the activate pair's
    /// window carries the `bomb: session.bomb,` field literal
    /// exactly twice (:506/:545); session.rs's `transition()` is
    /// the move (`bomb: self.bomb`). None of this required a
    /// kernel/src byte -- the pinned behavior was already sound.
    #[test]
    fn corr_rev1_bind_carry_true() {
        let src = read_anchor(BROKER_RS);
        let bind = window_text(&src, "pub fn bind_driver<", "pub fn activate_device<");
        let bindc = flat(&code_only(&bind));
        assert!(
            bindc.contains("Ok(session.transition(driver))"),
            "bind_driver's own carry is no longer transition()"
        );
        assert_eq!(
            bindc.matches("bomb:session.bomb,").count(),
            0,
            "premise drifted: bind_driver carries the field literal"
        );
        assert!(
            bindc.contains("Err(e)=>returnErr((e,session))"),
            "lookup Err arm lost the by-value session return"
        );
        assert!(
            bindc.contains("Err((BrokerError::InvalidStateTransition,session))"),
            "Provisioned gate lost the by-value session return"
        );
        assert_eq!(
            bindc.matches("session.bomb.defuse()").count(),
            0,
            "bind_driver disarms a session it must move or return"
        );
        let act = window_text(
            &src,
            "pub fn activate_device<",
            "/// F-11: revocation applies",
        );
        let actc = flat(&code_only(&act));
        assert_eq!(
            actc.matches("bomb:session.bomb,").count(),
            2,
            "activate pair's field-carry count drifted from 2"
        );
        let sess = flat(&code_only(&read_anchor(SESSION_RS)));
        assert!(
            sess.contains("bomb:self.bomb,"),
            "transition() no longer carries the armed bomb forward"
        );
    }

    /// The healed pin fn now proves bind_driver's OWN carry: its
    /// bind window closes at `pub fn activate_device<` and
    /// needles `Ok(session.transition(driver))` plus both Err-arm
    /// tuple returns (the InvalidStateTransition arm the review
    /// flagged as never asserted), while the `bomb:session.bomb,`
    /// literal survives only as a counted needle inside the
    /// activate-named window it actually measures. This is the
    /// FIXED state `defect_n_w25bdb_rev1_bind_window_overclaim`
    /// asserts -- the disjunction holds on code, not comments.
    #[test]
    fn corr_rev1_healed_pin_shape() {
        let fix = read_anchor(FIX_RS);
        let fnc = code_only(&window_text(
            &fix,
            "fn fix_pu5_sibling_consumers_clean()",
            "fn fix_pu5_disarm_protocol_unchanged()",
        ));
        // The defect pin's own heal condition -- green here.
        assert!(
            fnc.contains("session.transition")
                || fnc.contains("bomb:self.bomb")
                || fnc.contains("activate"),
            "heal absent from the pin's own body"
        );
        // The stronger landed shape: the bind window is split at
        // activate_device and needled with the true carry.
        assert!(
            fnc.contains("\"pub fn activate_device<\""),
            "the bind window was not split at activate_device"
        );
        assert!(
            fnc.contains("Ok(session.transition(driver))"),
            "the true carry needle is missing"
        );
        assert!(
            fnc.contains("Err((BrokerError::InvalidStateTransition,session))"),
            "the second Err-arm tuple return is unasserted"
        );
        // The old overclaim needle survives only inside the
        // counted activate-window assert (`actc.matches(..)`), not
        // as a bind-window contains().
        assert!(
            !fnc.contains("bindc.contains(\"bomb:session.bomb,\")"),
            "the field literal is still needled in the bind window"
        );
        assert!(
            fnc.contains("actc.matches(\"bomb:session.bomb,\")"),
            "the activate window does not own the literal count"
        );
    }

    /// The defect pin stands verbatim in the frozen review pin
    /// file, the finding id is verbatim in the review doc, and
    /// the append-only corrective addendum closes exactly
    /// F-BDB-REV-1.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [DEFECT] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("F-BDB-REV-1"), "finding id missing");
        let addendum = doc
            .split("## Corrective addendum (corr-w25-broker-dropbomb)")
            .nth(1)
            .expect("corrective addendum missing");
        assert!(
            addendum.contains("F-BDB-REV-1"),
            "addendum missing F-BDB-REV-1"
        );
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            1,
            "the addendum must close exactly the one finding"
        );
    }

    // === Window identity: the pinned constants name real
    //        commits; the lane window is BASE..LANE_HEAD.

    /// `BASE` is the wave1-integration (dash) tip this lane
    /// branched off; `LANE_HEAD` resolves once frozen to the
    /// records commit. The literal window is `BASE..LANE_HEAD`.
    #[test]
    fn corr_window_identity() {
        let base_full = git(&["rev-parse", BASE]).trim().to_string();
        assert!(
            base_full.starts_with(BASE),
            "BASE no longer resolves: {base_full}"
        );
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C1");
        // LANE_HEAD descends from BASE -- the window is the
        // lane's own authored delta.
        let mb = git(&["merge-base", BASE, LANE_HEAD]).trim().to_string();
        assert!(
            mb.starts_with(BASE),
            "LANE_HEAD does not descend from BASE: {mb}"
        );
    }

    // === Scope: ZERO kernel/src (and zero production-side)
    //        bytes -- the heal is a pin-file re-needle; the
    //        review pin file is frozen verbatim; the review doc
    //        delta is append-only.

    /// Literal-window scope guard over `BASE..LANE_HEAD`.
    #[test]
    fn corr_scope_records_only() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C1");
        // Zero production bytes of any kind.
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "init",
            "pm",
            "tools",
        ] {
            let names = diff_names(&[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen surfaces byte-identical inside the window: the
        // review pin file + the fix lane's doc/sidecar +
        // the review's own records.
        for p in [
            REV_PIN,
            FIX_DOC,
            FIX_SIDECAR,
            REV_SIDECAR,
            "kernel/logs/rev-w25-broker-dropbomb",
            "kernel/logs/w25-broker-dropbomb",
        ] {
            assert!(
                diff_names(&[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only -- the findings
        // stand verbatim (the corrective addendum is appended).
        for l in diff_text(REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The TRACKER delta adds only this lane's END row.
        for l in diff_text(TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| corr-w25-broker-dropbomb |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // The lib.rs delta inside the window is exactly the
        // sorted MODS + pair-adjacent ROWS admits (the END decl
        // rides the freeze commit, outside this literal window).
        for l in diff_text(LIB_RS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("lib.rs delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("r_corr_w25_broker_dropbomb")
                            || b.contains("corr-w25-broker-dropbomb")
                            || b.trim_start().starts_with("//"),
                        "lib.rs delta touched another admit: {b:?}"
                    );
                }
            }
        }
        // The .gitignore delta is add-only negation lines and
        // comments for this lane's log paths.
        for l in diff_text(GITIGNORE).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!(".gitignore delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("corr-w25-broker-dropbomb")
                            || b.trim_start().starts_with('#'),
                        ".gitignore delta touched foreign patterns: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            FIX_RS, SELF_RS, REVIEW_DOC, CORR_DOC, TRACKER, LIB_RS, GITIGNORE, SIDECAR,
        ];
        for f in diff_names(&["."]) {
            assert!(
                declared.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-broker-dropbomb/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3 admits,
    //        corr doc + sidecar exist, authored surfaces
    //        US-ASCII, review addendum marked, gate evidence
    //        committed under kernel/logs/corr-w25-broker-dropbomb/
    //        with the .gitignore negations keeping it
    //        committable.

    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-broker-dropbomb |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-broker-dropbomb");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_broker_dropbomb;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_broker_dropbomb;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_broker_dropbomb\""), "MODS admit");
        assert!(
            lib.contains("\"| corr-w25-broker-dropbomb |\""),
            "ROWS admit"
        );
        // Sorted MODS seat: "r_corr_w25_bpf" <
        // "r_corr_w25_broker_dropbomb" < "r_corr_w25_cachestat".
        let mine = line_idx(&lib, "\"r_corr_w25_broker_dropbomb\"");
        let prev = line_idx(&lib, "\"r_corr_w25_bpf\"");
        let next = line_idx(&lib, "\"r_corr_w25_cachestat\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // "| w25-broker-dropbomb-rev |".
        let rev_row = line_idx(&lib, "\"| w25-broker-dropbomb-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-broker-dropbomb |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        assert!(corr.contains("F-BDB-REV-1"), "corr doc missing F-BDB-REV-1");
        assert!(corr.contains(MARK), "corr doc unmarked");
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB carry pre-existing non-ASCII
        // bytes -- line-level there).
        for path in [SELF_RS, FIX_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_corr_w25_broker_dropbomb") || l.contains("corr-w25-broker-dropbomb")
        }) {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-broker-dropbomb/ -- the .gitignore
        // negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-broker-dropbomb/suite-module.log",
            "kernel/logs/corr-w25-broker-dropbomb/suite-head.log",
            "kernel/logs/corr-w25-broker-dropbomb/suite-base.log",
            "kernel/logs/corr-w25-broker-dropbomb/head-failed.txt",
            "kernel/logs/corr-w25-broker-dropbomb/base-failed.txt",
            "kernel/logs/corr-w25-broker-dropbomb/head-only.txt",
            "kernel/logs/corr-w25-broker-dropbomb/base-only.txt",
            "kernel/logs/corr-w25-broker-dropbomb/abi-freeze.txt",
            "kernel/logs/corr-w25-broker-dropbomb/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-broker-dropbomb/**/*.{log,txt}",
            "!kernel/logs/corr-w25-broker-dropbomb/**/*.log",
            "!kernel/logs/corr-w25-broker-dropbomb/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-broker-dropbomb.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}

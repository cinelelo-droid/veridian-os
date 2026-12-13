//! CORRECTIVE leg -- lane `corr-w25-acrev` closing the three OPEN
//! findings of the hostile records-only re-verification
//! `rev-audit-component` (verdict SOUND -- 0c/0M/0m/3n, report
//! `docs/tracku/reviews/rev-audit-component.md`, merge `3f52ba61b`
//! = PR #863 reviewing the w25-audit-component + corr-w25-component
//! pair). This lane branched off `wave1-integration` tip
//! `3f52ba61b`. The armed defect pins
//! `defect_n_acrev1..3` in
//! `kernel/tests/r01a-host/src/r_rev_audit_component.rs` name the
//! corrected states -- this module re-derives the healed state
//! host-side. Zero edits to the review pin, every other frozen
//! pin, the frozen finding texts, and production `kernel/src`.
//! The ledger rows are updated in place (the F-AC-REV-1..3
//! assignee/status cells; the F-CMP-3/F-CMP-5 healable Site
//! cells), and the review doc closes by an append-only
//! `## Corrective addendum (corr-w25-acrev)` section.
//!
//! Findings + closures:
//!
//!  F-AC-REV-1 (n) -- stale site cites: F-CMP-3's ledger row +
//!     AUDIT_COMPONENT.md + `kernel/logs/w25-audit-component/
//!     sites.txt` cited the pre-heal ustar positions; F-CMP-5's
//!     row/doc/sites cited the pre-heal collection arm. The
//!     corr-w25-component heal MOVED every site, so the cites
//!     were re-derived on the live tree: `ustar.rs:127-136`
//!     (magic gate + POSIX checksum consult `header[148..156]`)
//!     + `:145-192` (typeflag dispatch -- pax 'x'/'g' consumed
//!     via `pax_path_override`, '0' member gate, member_name
//!     binding, advance loop) and `validator.rs:167-170` +
//!     `collection.rs:103-108` (split gate `bytes.len() < 6`
//!     -> `ManifestTruncated` ahead of the magic compare ->
//!     `BadMagic`). CLOSED: ledger Site cells + doc cites +
//!     sites receipt corrected, each carrying an in-place
//!     `Re-aim (corr-w25-acrev)` tag.
//!  F-AC-REV-2 (n) -- misattributed re-aim comments in
//!     `r_audit_component.rs::census_re_derived_at_pin_point`:
//!     they attested two fused legs (+2/+2/+7); the honest
//!     authored->merge delta is +1/+1/+1 via rev-corr-sched-nits
//!     alone (rev-corr-ld2-residues already sat inside pinned
//!     base f36095297; corr-w25-sched-nits' END rewrite was the
//!     net-0 F-SN-REV-1 cure). CLOSED: the three comments
//!     rewritten in place; constants 1_264/1_478/1_630 verbatim.
//!  F-AC-REV-3 (n) -- armed pins under-covering declared heals:
//!     `defect_cmp_3_ustar_checksum_pax` greened on a
//!     literal-preserving pax refusal; `defect_cmp_5_diagnostic_
//!     class_drift` never consulted COLLECTION. CLOSED: cmp_3
//!     now also discharges on an explicit pax consult (`b'x'` /
//!     `pax_path_override`); cmp_5 also requires the collection
//!     split gate (`if bytes.len() < 6` -> `ManifestTruncated`
//!     ahead of `bytes[0..4] != MANIFEST_MAGIC` -> `BadMagic`).
//!     Both flip green via the real landed literals.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_acrev.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "2a780a46f214cf9eb78953b25ef0b875b9783d9d";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`3f52ba61b`, the
    /// rev-audit-component merge).
    const LANE_FORK: &str = "3f52ba61b";
    /// The healed records surface: the audit lane's own pin (its
    /// census comments + two armed defect fns; a records surface
    /// -- zero kernel/src bytes).
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_component.rs";
    /// The frozen pin arming this lane's three defects (never
    /// edited by this lane).
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_audit_component.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/rev-audit-component.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_ACREV.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_COMPONENT.md";
    const AUDIT_SITES: &str = "kernel/logs/w25-audit-component/sites.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-acrev.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-acrev";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const USTAR: &str = "kernel/src/component/ustar.rs";
    const VALIDATOR: &str = "kernel/src/component/validator.rs";
    const COLLECTION: &str = "kernel/src/component/collection.rs";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-acrev";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-acrev";
    /// The armed defect-pin names (bare -- no `fn ` prefix so this
    /// file contributes ZERO defect-site census occurrences).
    const PIN_ACREV1: &str = "defect_n_acrev1_stale_site_cites";
    const PIN_ACREV2: &str = "defect_n_acrev2_reaim_comment_misattribution";
    const PIN_ACREV3: &str = "defect_n_acrev3_pin_heal_coverage_gap";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent) --
    /// the same `pos` the armed defect pins run.
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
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

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The zero-context line diff `LANE_FORK..LANE_HEAD -- path`
    /// as (removed line texts, added line texts).
    fn window_lines(path: &str) -> (Vec<String>, Vec<String>) {
        let d = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            path,
        ]);
        let removed = d
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .map(|l| l[1..].to_string())
            .collect();
        let added = d
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .map(|l| l[1..].to_string())
            .collect();
        (removed, added)
    }

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file is
    /// non-empty and lacks a trailing newline -- the dir_loc recipe
    /// the census pins assert.
    fn wc_loc(path: &std::path::Path) -> usize {
        let bytes = std::fs::read(path).expect("src file read");
        let text = String::from_utf8_lossy(&bytes);
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative).
    fn dir_loc(dir: &str) -> usize {
        let mut total = 0usize;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    total += wc_loc(&p);
                }
            }
        }
        total
    }

    /// Split a `| id | sev | text | site | assignee | status |`
    /// ledger row from the right (the finding text may itself
    /// carry `||`): returns (prefix through the text cell, site,
    /// assignee, status).
    fn tail4(row: &str) -> (&str, &str, &str, &str) {
        let parts: Vec<&str> = row.rsplitn(5, '|').collect();
        // parts = ["", status, assignee, site, prefix]
        (parts[4], parts[3], parts[2], parts[1])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries non-ASCII bytes");
    }

    /// F-AC-REV-1 healed: the F-CMP-3/F-CMP-5 ledger Site cells,
    /// the AUDIT_COMPONENT.md cite lines, and the sites.txt
    /// receipt now carry the healed live positions -- re-derived
    /// here, not merely re-asserted: every cited span is checked
    /// against the live source it names.
    #[test]
    fn healed_cites_live_on_records() {
        let ledger = read_anchor(LEDGER);
        let r3 = ledger
            .lines()
            .find(|l| l.starts_with("| F-CMP-3 |"))
            .expect("F-CMP-3 row");
        let r5 = ledger
            .lines()
            .find(|l| l.starts_with("| F-CMP-5 |"))
            .expect("F-CMP-5 row");
        // The healed cites, in place.
        assert!(
            r3.contains("kernel/src/component/ustar.rs:127-136,145-192"),
            "F-CMP-3 row lost the healed ustar span: {r3}"
        );
        assert!(
            r5.contains("kernel/src/component/validator.rs:167-170")
                && r5.contains("kernel/src/component/collection.rs:103-108"),
            "F-CMP-5 row lost the healed spans: {r5}"
        );
        // Both healed cells carry the in-place provenance tag.
        for row in [r3, r5] {
            assert!(
                row.contains(&format!("Re-aim ({MARK})")),
                "healed Site cell lacks the lane re-aim tag: {row}"
            );
        }
        let d = read_anchor(AUDIT_DOC);
        for needle in [
            "ustar.rs:127-136",
            "(:145-192)",
            "validator.rs:167-170",
            "collection.rs:103-108",
        ] {
            assert!(d.contains(needle), "audit doc lost healed cite {needle}");
        }
        let s = read_anchor(AUDIT_SITES);
        for needle in [
            "ustar.rs:127-136",
            "validator.rs:167-170",
            "collection.rs:103-108",
            &format!("Re-aim ({MARK})") as &str,
        ] {
            assert!(s.contains(needle), "sites receipt lost {needle}");
        }
        // And the live positions the cites name are the real ones:
        // the magic gate + checksum consult sit inside :127-136,
        // the pax/typeflag dispatch inside :145-192.
        let u = read_anchor(USTAR);
        let gate = line_idx(&u, "&header[257..263] != USTAR_MAGIC");
        let consult = line_idx(&u, "header_checksum(header)");
        let pax = line_idx(&u, "typeflag == b'x' || typeflag == b'g'");
        let member = line_idx(&u, "typeflag == b'0' || typeflag == 0");
        assert!(
            (127..=136).contains(&gate),
            "magic gate not inside cited span"
        );
        assert!(
            (127..=136).contains(&consult),
            "checksum consult not inside cited span"
        );
        assert!(
            (145..=192).contains(&pax) && (145..=192).contains(&member),
            "typeflag dispatch outside cited span"
        );
        let v = read_anchor(VALIDATOR);
        let cnt = line_idx(&v, "fn validate_component_count");
        assert!((167..=170).contains(&cnt), "count arm outside cited span");
        let c = read_anchor(COLLECTION);
        let short = line_idx(&c, "if bytes.len() < 6 {");
        let magic = line_idx(&c, "if bytes[0..4] != MANIFEST_MAGIC {");
        assert!(
            (103..=108).contains(&short) && (103..=108).contains(&magic),
            "split frame gate outside cited span"
        );
    }

    /// F-AC-REV-2 healed: the three census re-aim comments in
    /// `r_audit_component.rs` now attest the honest single-leg
    /// +1/+1/+1 delta via rev-corr-sched-nits alone, and the
    /// re-aimed constants are byte-verbatim.
    #[test]
    fn honest_attribution_comments() {
        let a = read_anchor(AUDIT_PIN);
        // The corrected attribution text, in place.
        for needle in [
            "rev-corr-sched-nits' END row fused\n        // after this lane's fork -> +1 live",
            "the same fused END decl -> +1 live",
            "rev-corr-sched-nits' pin file\n                // fused after fork -> +1 defect site",
            &format!("Re-aim ({MARK}): F-AC-REV-2") as &str,
        ] {
            assert!(
                a.contains(needle),
                "corrected attribution missing: {needle}"
            );
        }
        // The misattributed phrasing is gone (the armed pin's own
        // needles, re-derived).
        for stale in [
            "rev-corr-ld2-residues + rev-corr-sched-nits",
            "same two fused END decls",
            "+7 defect sites fused",
        ] {
            assert!(
                !a.contains(stale),
                "misattributed comment still present: {stale}"
            );
        }
        // Constants verbatim.
        for k in ["1_264", "1_478", "1_630"] {
            assert!(a.contains(k), "census constant {k} lost");
        }
    }

    /// F-AC-REV-3 healed: `defect_cmp_3_ustar_checksum_pax` now
    /// also discharges on an explicit pax consult, and
    /// `defect_cmp_5_diagnostic_class_drift` now consults
    /// COLLECTION's split gate -- both still green via the real
    /// landed literals.
    #[test]
    fn strengthened_defect_fns_cover_declared_heals() {
        let a = read_anchor(AUDIT_PIN);
        let n3 = ["fn ", "defect_cmp_3_ustar_checksum_pax"].concat();
        let n5 = ["fn ", "defect_cmp_5_diagnostic_class_drift"].concat();
        let i3 = pos(&a, &n3);
        let i5 = pos(&a, &n5);
        assert!(
            i3 != usize::MAX && i5 != usize::MAX,
            "armed defect fn missing"
        );
        // cmp_3 carries the explicit-pax arm.
        let w3 = &a[i3..a.len().min(i3 + 2_500)];
        for needle in [
            "b'x'",
            "pax_path_override",
            &format!("Re-aim ({MARK})") as &str,
        ] {
            assert!(w3.contains(needle), "cmp_3 lacks strengthened arm {needle}");
        }
        // cmp_5 carries the collection consult.
        let w5 = &a[i5..a.len().min(i5 + 2_500)];
        for needle in [
            "read_anchor(COLLECTION)",
            "if bytes.len() < 6 {",
            "if bytes[0..4] != MANIFEST_MAGIC {",
            "ManifestError::ManifestTruncated",
            &format!("Re-aim ({MARK})") as &str,
        ] {
            assert!(w5.contains(needle), "cmp_5 lacks collection arm {needle}");
        }
        // And the strengthened arms hold on the live sources --
        // the same literals the healed kernel files carry.
        let u = read_anchor(USTAR);
        assert!(
            u.contains("header[148")
                && u.contains("header_checksum")
                && u.contains("pax_path_override")
                && u.contains("b'x'"),
            "landed heal literals absent from ustar.rs"
        );
        let c = read_anchor(COLLECTION);
        let b = pos(&c, "let bytes = &file[start..end];");
        assert_ne!(b, usize::MAX, "collection frame arm drifted");
        let w2 = &c[b..c.len().min(b + 1_200)];
        let short = pos(w2, "if bytes.len() < 6 {");
        let magic = pos(w2, "if bytes[0..4] != MANIFEST_MAGIC {");
        assert!(
            short < magic && w2[short.min(w2.len())..].contains("ManifestError::ManifestTruncated"),
            "collection split gate not in healed shape"
        );
    }

    /// The armed defect pins flip green via the healed literals --
    /// their own assert logic re-derived against the live record
    /// surfaces, and the frozen review pin is byte-verbatim vs the
    /// lane fork (this lane never edits it).
    #[test]
    fn armed_pins_flip_via_heal() {
        let ledger = read_anchor(LEDGER);
        let r3 = ledger
            .lines()
            .find(|l| l.starts_with("| F-CMP-3 |"))
            .expect("F-CMP-3 row");
        let r5 = ledger
            .lines()
            .find(|l| l.starts_with("| F-CMP-5 |"))
            .expect("F-CMP-5 row");
        let d = read_anchor(AUDIT_DOC);
        // defect_n_acrev1's wants, verbatim re-derived.
        assert!(
            !r3.contains("121-125")
                && !r5.contains("collection.rs:96-97")
                && !d.contains("121-125")
                && !d.contains("collection.rs:96-97"),
            "defect_n_acrev1 stays red at the healed tip"
        );
        // defect_n_acrev2's wants.
        let a = read_anchor(AUDIT_PIN);
        for stale in [
            "rev-corr-ld2-residues + rev-corr-sched-nits",
            "same two fused END decls",
            "+7 defect sites fused",
        ] {
            assert!(!a.contains(stale), "defect_n_acrev2 stays red: {stale}");
        }
        // defect_n_acrev3's window wants.
        let i3 = pos(&a, &["fn ", "defect_cmp_3_ustar_checksum_pax"].concat());
        let i5 = pos(&a, &["fn ", "defect_cmp_5_diagnostic_class_drift"].concat());
        assert!(
            i3 != usize::MAX && i5 != usize::MAX,
            "armed defect fn missing"
        );
        let w3 = &a[i3..a.len().min(i3 + 1_200)];
        let w5 = &a[i5..a.len().min(i5 + 1_200)];
        assert!(
            w3.contains("b'x'"),
            "defect_n_acrev3 cmp_3 window lacks b'x'"
        );
        assert!(
            w5.contains("COLLECTION"),
            "defect_n_acrev3 cmp_5 window lacks COLLECTION"
        );
        // The frozen pin is byte-verbatim inside the lane window.
        let frozen = git(&["show", &format!("{LANE_FORK}:{REV_PIN}")]);
        assert_eq!(
            frozen,
            read_anchor(REV_PIN),
            "frozen review pin edited inside the lane window"
        );
        let rev = read_anchor(REV_PIN);
        for pin in [PIN_ACREV1, PIN_ACREV2, PIN_ACREV3] {
            assert!(rev.contains(pin), "armed defect pin {pin} missing");
        }
        // And neither frozen pin carries this lane's re-aim tag.
        assert!(
            !rev.contains(&format!("Re-aim ({MARK}")),
            "frozen review pin carries this lane's re-aim tag"
        );
    }

    /// Records-only window: every file in LANE_FORK..LANE_HEAD is
    /// on the lane's sanctioned touch list; zero kernel/src bytes;
    /// the frozen review pin untouched; the review-doc delta is
    /// append-only; the ledger delta is exactly the five healed
    /// rows; the audit-pin delta is confined to comments and the
    /// two defect fns.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "PENDING-RECORDS-COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            diff_names(LANE_FORK, &["kernel/src"]).is_empty(),
            "corr lane touched kernel/src production bytes"
        );
        for frozen in [REV_PIN] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // Whole-window name set is on the sanctioned list.
        let sanctioned = [
            LEDGER,
            AUDIT_DOC,
            AUDIT_SITES,
            AUDIT_PIN,
            TRACKER,
            LIB_RS,
            GITIGNORE,
            REVIEW_DOC,
            CORR_DOC,
            SIDECAR,
            SELF_RS,
        ];
        for f in diff_names(LANE_FORK, &["."]) {
            assert!(
                sanctioned.contains(&f.as_str()) || f.starts_with(&format!("{EVID_DIR}/")),
                "lane window touched unsanctioned file {f}"
            );
        }
        // The review doc delta is append-only.
        let rev = read_anchor(REVIEW_DOC);
        let old = git(&["show", &format!("{LANE_FORK}:{REVIEW_DOC}")]);
        assert!(rev.starts_with(&old), "review doc delta is not append-only");
        // The ledger delta is exactly the five healed rows: every
        // removed/added line is a F-CMP-3/F-CMP-5/F-AC-REV-* row.
        let (removed, added) = window_lines(LEDGER);
        assert_eq!(
            (removed.len(), added.len()),
            (5, 5),
            "ledger delta beyond the five healed rows"
        );
        for line in removed.iter().chain(added.iter()) {
            assert!(
                line.starts_with("| F-CMP-3 |")
                    || line.starts_with("| F-CMP-5 |")
                    || line.starts_with("| F-AC-REV-"),
                "ledger delta touched an unrelated row: {line}"
            );
        }
        // The audit-doc delta: removed lines are exactly the stale
        // cite lines; added lines are corrected cites or live
        // inside this lane's two re-aim comment blocks.
        let (removed, added) = window_lines(AUDIT_DOC);
        for line in &removed {
            assert!(
                line.contains("ustar.rs:56-58")
                    || line.contains(":121-125")
                    || line.contains("validator.rs:159-162")
                    || line.contains("collection.rs:96-97"),
                "audit doc removed a non-cite line: {line}"
            );
        }
        let live = read_anchor(AUDIT_DOC);
        let block_starts: Vec<usize> = live
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("<!-- Re-aim (corr-w25-acrev)"))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(block_starts.len(), 2, "re-aim comment blocks not in place");
        let lines: Vec<&str> = live.lines().collect();
        let in_block = |l: &str| -> bool {
            block_starts.iter().any(|&s| {
                let end = (s..lines.len())
                    .find(|&i| lines[i].contains("-->"))
                    .unwrap_or(lines.len() - 1);
                lines[s..=end].contains(&l)
            })
        };
        for line in &added {
            assert!(
                line.is_empty()
                    || line.contains("ustar.rs:127-136")
                    || line.contains(":145-192")
                    || line.contains("validator.rs:167-170")
                    || line.contains("collection.rs:103-108")
                    || in_block(line),
                "audit doc gained an unsanctioned line: {line}"
            );
        }
        // The sites receipt delta: exactly the F-CMP-3/F-CMP-5
        // site lines, each way.
        let (removed, added) = window_lines(AUDIT_SITES);
        assert_eq!(
            (removed.len(), added.len()),
            (2, 2),
            "sites receipt delta beyond the two site lines"
        );
        for line in removed.iter().chain(added.iter()) {
            assert!(
                line.starts_with("F-CMP-3 site:") || line.starts_with("F-CMP-5 site:"),
                "sites receipt touched an unrelated line: {line}"
            );
        }
        // The audit-pin delta: every removed/added line is a
        // comment line or sits inside the two defect-fn spans.
        let (removed, added) = window_lines(AUDIT_PIN);
        let old_pin = git(&["show", &format!("{LANE_FORK}:{AUDIT_PIN}")]);
        let span_of = |text: &str, f: &str, next: &str| -> (usize, usize) {
            let s = pos(text, &["fn ", f].concat());
            assert_ne!(s, usize::MAX, "defect fn {f} missing");
            let e = pos(&text[s..], &["fn ", next].concat()) + s;
            (s, e)
        };
        let in_fn_span = |text: &str, line: &str, f: &str, next: &str| -> bool {
            let (s, e) = span_of(text, f, next);
            text[s..e].lines().any(|l| l == line)
        };
        for line in &removed {
            assert!(
                line.trim_start().starts_with("//")
                    || in_fn_span(
                        &old_pin,
                        line,
                        "defect_cmp_3_ustar_checksum_pax",
                        "defect_cmp_4_bootset_no_drop_guard"
                    )
                    || in_fn_span(
                        &old_pin,
                        line,
                        "defect_cmp_5_diagnostic_class_drift",
                        "defective_sites_verbatim_at_pin"
                    ),
                "audit pin removed outside comments/defect fns: {line}"
            );
        }
        let new_pin = read_anchor(AUDIT_PIN);
        for line in &added {
            assert!(
                line.trim_start().starts_with("//")
                    || in_fn_span(
                        &new_pin,
                        line,
                        "defect_cmp_3_ustar_checksum_pax",
                        "defect_cmp_4_bootset_no_drop_guard"
                    )
                    || in_fn_span(
                        &new_pin,
                        line,
                        "defect_cmp_5_diagnostic_class_drift",
                        "defective_sites_verbatim_at_pin"
                    ),
                "audit pin gained outside comments/defect fns: {line}"
            );
        }
        // TRACK-U and .gitignore deltas are append-only.
        let (removed, added) = window_lines(TRACKER);
        assert!(removed.is_empty(), "TRACK-U lost a line");
        for line in &added {
            assert!(
                line.starts_with(&format!("| {ROW} |")),
                "TRACK-U gained an unsanctioned line: {line}"
            );
        }
        let (removed, added) = window_lines(GITIGNORE);
        assert!(removed.is_empty(), ".gitignore lost a line");
        let gi = read_anchor(GITIGNORE);
        let block_start = line_idx(&gi, "# corr-w25-acrev: lane evidence");
        let gi_lines: Vec<&str> = gi.lines().collect();
        for line in &added {
            assert!(
                line.is_empty() || gi_lines[block_start - 1..].contains(&line.as_str()),
                ".gitignore gained outside the lane block: {line}"
            );
        }
    }

    /// The ledger wants: the three healed rows carry this lane's
    /// assignee cell and the MERGED status; the F-CMP-3/F-CMP-5
    /// non-Site cells stay verbatim vs fork (assignee + status +
    /// finding text); all finding texts are byte-verbatim.
    #[test]
    fn ledger_wants() {
        let ledger = read_anchor(LEDGER);
        for fid in ["F-AC-REV-1", "F-AC-REV-2", "F-AC-REV-3"] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("{fid} row missing"));
            assert!(
                row.contains(&format!("| {MARK} | MERGED |")),
                "{fid} row not flipped: {row}"
            );
        }
        // Finding texts verbatim vs fork: every F-AC-REV-* text
        // cell is byte-identical, and the F-CMP-3/F-CMP-5 rows
        // changed ONLY the Site cell (col 4) -- assignee, status
        // and finding text verbatim.
        let old = git(&["show", &format!("{LANE_FORK}:{LEDGER}")]);
        for fid in [
            "F-AC-REV-1",
            "F-AC-REV-2",
            "F-AC-REV-3",
            "F-CMP-3",
            "F-CMP-5",
        ] {
            let o = old
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("fork {fid} row missing"));
            let n = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("live {fid} row missing"));
            // The finding text may itself carry `||` (F-CMP-5
            // does) -- split the row from the right.
            let (op, osite, oass, ostat) = tail4(o);
            let (np, nsite, nass, nstat) = tail4(n);
            assert_eq!(op, np, "{fid} id/sev/text prefix mutated");
            if fid.starts_with("F-AC-REV-") {
                // Site cell verbatim; only assignee + status
                // flipped OPEN -> MERGED by this lane.
                assert_eq!(osite, nsite, "{fid} Site cell mutated");
                assert_eq!(ostat, " OPEN ", "{fid} fork status drifted");
            } else {
                // Only the Site cell changed; assignee + status
                // stay corr-w25-component | MERGED.
                assert_eq!(oass, nass, "{fid} assignee cell mutated");
                assert_eq!(ostat, nstat, "{fid} status cell mutated");
                assert!(nstat.contains("MERGED"), "{fid} status not MERGED");
            }
        }
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// defect-site occurrences across the suite, `dir_loc`
    /// kernel/src + kernel/src/arch -- all re-derived at the lane
    /// head (corr lanes author zero production bytes and zero
    /// defect pins). This file carries ZERO defect-site text by
    /// construction (the census needle is assembled), so `mine`
    /// is 0.
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(
            rows, 1_307 /* Re-aim (lane8): 1_270 -> 1_307 */, /* Re-aim (corr-w25-acrev): 1_269 +1 own END row */
            "TRACK-U row census drifted"
        );
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(
            decls, 1_530 /* Re-aim (lane8): 1_484 -> 1_530 */, /* Re-aim (corr-w25-acrev): 1_483 +1 own END decl */
            "lib.rs decl census drifted"
        );
        let needle = ["fn ", "defect_"].concat();
        let mut sites = 0usize;
        for e in std::fs::read_dir(anchor_path("kernel/tests/r01a-host/src")).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "rs").unwrap_or(false) {
                sites += std::fs::read_to_string(&p)
                    .unwrap()
                    .matches(&needle)
                    .count();
            }
        }
        let mine = read_anchor(SELF_RS).matches(&needle).count();
        assert_eq!(mine, 0, "this pin must carry zero defect-site text");
        assert_eq!(
            sites,
            1_664 + mine, /* Re-aim (corr-w25-acrev): fork count, own pin adds 0 */
            "defect-site census drifted"
        );
        assert_eq!(dir_loc("kernel/src"), 175_763, "kernel/src dir_loc drifted");
        assert_eq!(
            dir_loc("kernel/src/arch"),
            21_661,
            "kernel/src/arch dir_loc drifted"
        );
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS seat between
    /// r_corr_w25_acfix_rev and r_corr_w25_audit_mega2,
    /// pair-adjacent ROWS after the rev-audit-component row, END
    /// decl + successor_admits hatch), corr doc + sidecar +
    /// evidence present, review-doc addendum in place, .gitignore
    /// negations, gate evidence files, and ASCII on every
    /// authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with(&format!("| {ROW} |")) || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, ROW);
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands after
        // the review lane's row.
        assert!(
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| rev-audit-component |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_acrev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_acrev;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_acrev\""), "MODS admit absent");
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_acrev\"");
        let prev = line_idx(&lib, "\"r_corr_w25_acfix_rev\"");
        let next = line_idx(&lib, "\"r_corr_w25_audit_mega2\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the audit-component
        // review row.
        let rev_row_idx = line_idx(&lib, "\"| rev-audit-component |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        // The review doc carries the append-only corrective
        // addendum marking every finding CLOSED.
        let rev = read_anchor(REVIEW_DOC);
        let mark = "## Corrective addendum (corr-w25-acrev)";
        assert!(rev.contains(mark), "addendum heading absent");
        let add = &rev[rev.find(mark).unwrap()..];
        for needle in [
            "F-AC-REV-1 | CLOSED",
            "F-AC-REV-2 | CLOSED",
            "F-AC-REV-3 | CLOSED",
            PIN_ACREV1,
            PIN_ACREV2,
            PIN_ACREV3,
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-AC-REV-1",
            "F-AC-REV-2",
            "F-AC-REV-3",
            "CLOSED",
            "ustar.rs:127-136",
            "collection.rs:103-108",
            "Gates",
        ] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Gate logs land under kernel/logs/corr-w25-acrev/ -- the
        // .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-acrev/suite.txt",
            "kernel/logs/corr-w25-acrev/rev-flip.txt",
            "kernel/logs/corr-w25-acrev/audit-suite.txt",
            "kernel/logs/corr-w25-acrev/abi-freeze.txt",
            "kernel/logs/corr-w25-acrev/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-acrev/**/*.{log,txt}",
            "!kernel/logs/corr-w25-acrev/**/*.log",
            "!kernel/logs/corr-w25-acrev/**/*.txt",
            "!kernel/logs/solo-integration/corr-acrev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored;
        // the shared carriers (TRACKER/LIB/LEDGER/.gitignore)
        // carry pre-existing non-ASCII bytes -- line-level there.
        for path in [
            SELF_RS,
            CORR_DOC,
            AUDIT_DOC,
            AUDIT_SITES,
            AUDIT_PIN,
            REVIEW_DOC,
            SIDECAR,
        ] {
            assert_ascii(path);
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_acrev") || l.contains(&format!("| {ROW} |")))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let findings = read_anchor(LEDGER);
        for line in findings
            .lines()
            .filter(|l| l.starts_with("| F-AC-REV-") || l.contains(&format!("Re-aim ({MARK})")))
        {
            assert!(line.is_ascii(), "non-ASCII healed line in ledger");
        }
        let gitignore = read_anchor(GITIGNORE);
        for line in gitignore
            .lines()
            .filter(|l| l.contains("corr-w25-acrev") || l.contains("corr-acrev"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in .gitignore");
        }
    }
}

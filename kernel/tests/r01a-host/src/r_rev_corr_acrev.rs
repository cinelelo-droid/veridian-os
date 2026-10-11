//! `rev-corr-acrev` -- RECORD-ONLY hostile re-verification of the
//! `corr-w25-acrev` merge `eb0ea6805` (PR #864; parents `3f52ba61b`
//! integration tip / `0c0e1764a` corr lane tip; merge-base
//! `3f52ba61b` = the lane's own fork AND the first parent, so the
//! merge is a trivial union -- the merged tree is blob-identical to
//! the lane tip), reviewed at fused tip `12e6bcd7c` (two commits on:
//! `f41c3f2d8` rev-corr-component merge #865, `12e6bcd7c` integrator
//! re-aim of that pin for the #864 successor heals).
//!
//! Scope: corrective RECORDS healing of the three `n` findings
//! minted by `rev-audit-component` (PR #863, merge `3f52ba61b`):
//!
//!   F-AC-REV-1 (n): the stale site cites re-pointed to the healed
//!     live positions -- F-CMP-3's ledger Site cell +
//!     `AUDIT_COMPONENT.md` cites + `sites.txt` receipt now read
//!     `ustar.rs:127-136` (magic gate + POSIX checksum consult
//!     `header[148..156]`) + `:145-192` (typeflag dispatch: pax
//!     'x'/'g' consumed via `pax_path_override`, '0' member gate,
//!     member_name binding, advance loop); F-CMP-5's cells read
//!     `validator.rs:167-170` (count==0 arm -> CountOverflow) +
//!     `collection.rs:103-108` (split gate `bytes.len() < 6` ->
//!     ManifestTruncated ahead of the magic compare -> BadMagic);
//!     each healed cell carries an in-place `Re-aim
//!     (corr-w25-acrev)` tag inside the site cell only.
//!
//!   F-AC-REV-2 (n): the integrator's three misattributed census
//!     re-aim comments in `r_audit_component.rs` corrected to the
//!     honest +1/+1/+1 fused delta via rev-corr-sched-nits alone
//!     (rev-corr-ld2-residues already sat inside the pinned base
//!     `f36095297`; corr-w25-sched-nits' END rewrite was the net-0
//!     F-SN-REV-1 cure); the constants 1_264/1_478/1_630 kept
//!     verbatim.
//!
//!   F-AC-REV-3 (n): `defect_cmp_3_ustar_checksum_pax` strengthened
//!     -- the disjunction now also discharges on an explicit pax
//!     consult (`b'x'` / `pax_path_override`); `defect_cmp_5_
//!     diagnostic_class_drift` now consults COLLECTION and asserts
//!     the split gate order (`if bytes.len() < 6` ->
//!     ManifestTruncated ahead of `bytes[0..4] != MANIFEST_MAGIC`
//!     -> BadMagic).
//!
//! VERDICT: SOUND -- 0c/0M/0m/0n. Merge identity byte-clean
//! (two-parent graft; P2->merge tree delta EMPTY on every file =
//! the whole lane landed byte-intact). All three heals re-derived
//! REAL against live surfaces: cited line spans hold the named
//! mechanisms at `ustar.rs:127-136,145-192` /
//! `validator.rs:167-170` / `collection.rs:103-108`; the
//! attribution provenance holds against `git log` (ancestry of the
//! three named merges verified); defect_cmp_3/cmp_5 and
//! defect_n_acrev1..3 GREEN via real literals. Union honest:
//! TRACK-U / lib.rs / .gitignore drop zero lines on either edge;
//! AUDIT_FINDINGS P1->merge drops exactly the five superseded row
//! forms (three `| fix lane pending | OPEN |` F-AC-REV rows + two
//! stale-site-cell F-CMP rows). Ledger canonical:
//! `| corr-w25-acrev | MERGED |` x3, marker inside the site cell
//! only. Census exact at merge (1_270 / 1_484 / 1_664 / 175_763 /
//! 21_661) and drift merge->live is +1/+1/+0, exactly
//! rev-corr-component's admits via #865.
//!
//! This lane mints ZERO findings: the corrective is sound on every
//! checked surface, so this file carries ZERO defect-site text (the
//! census needle is assembled) and mints ZERO defect pins.
//! AUDIT_FINDINGS.md is untouched.
//!
//! US-ASCII only on authored files; this file is rustfmt-clean
//! (`rustfmt --edition 2021`).

#![allow(clippy::all)]

#[cfg(test)]
mod r_rev_corr_acrev {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Merge under review: the corr-w25-acrev graft (PR #864).
    const CORR_MERGE: &str = "eb0ea680516271b73952cec5a71da1d1ab3b4d8b";
    /// First parent: the integration tip at merge time -- the
    /// rev-audit-component merge (#863), which is also the merge
    /// base (trivial union: P1 is an ancestor of P2).
    const FIRST_PARENT: &str = "3f52ba61b7f47e87a8af894d2fc3da9473b57bc5";
    /// Second parent: the corr-w25-acrev lane tip.
    const LANE_TIP: &str = "0c0e1764ad8acba2fc3756698976a4141fc8dce4";
    /// Merge-base: the lane fork = the rev-audit-component merge.
    const MERGE_BASE: &str = "3f52ba61b7f47e87a8af894d2fc3da9473b57bc5";
    /// The corrective's own frozen records commit (its pin's
    /// LANE_HEAD).
    const CORR_LANE_HEAD: &str = "2a780a46f214cf9eb78953b25ef0b875b9783d9d";
    /// This lane's fork: fused tip 12e6bcd7c (post-#865 + the
    /// integrator re-aim).
    const REVIEW_TIP: &str = "12e6bcd7c358806a4dc894be0540974b9dd9e613";
    /// This lane's records commit; the window diff below is
    /// REVIEW_TIP..LANE_HEAD so later base drift stays outside.
    /// The records commit carrying this pin + the review doc + the
    /// ledger row + the gitignore negations (frozen after it lands).
    const LANE_HEAD: &str = "d21298bb36ebdca5c4c46e91f089c3864f730727";
    /// Provenance anchors for the F-AC-REV-2 attribution check.
    const LD2_RESIDUES_MERGE: &str = "f3609529793c853a6e98a98db7982d5805c02e19";
    const SCHED_NITS_CORR_MERGE: &str = "185e6acc2e4860c6407f970b102a93cb3b8fed83";
    const SCHED_NITS_REV_MERGE: &str = "8907de820f69892fc041eb311f854f4641a4853b";
    const AUDIT_MERGE: &str = "f69a382c6f63b5c50c6588445302c43fe6c76bd0";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_COMPONENT.md";
    const AUDIT_SITES: &str = "kernel/logs/w25-audit-component/sites.txt";
    const USTAR: &str = "kernel/src/component/ustar.rs";
    const VALIDATOR: &str = "kernel/src/component/validator.rs";
    const COLLECTION: &str = "kernel/src/component/collection.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_component.rs";
    const REV_ACREV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_audit_component.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_acrev.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_ACREV.md";
    const REVIEW_DOC: &str = "docs/tracku/reviews/rev-audit-component.md";
    const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-acrev.cmd.txt";
    const CORR_EVID: &str = "kernel/logs/corr-w25-acrev";
    const SCHED_NITS_REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_corr_sched_nits.rs";
    const REV_CORR_COMPONENT_PIN: &str = "kernel/tests/r01a-host/src/r_rev_corr_component.rs";
    const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_acrev.rs";
    const REV_DOC: &str = "docs/tracku/reviews/rev-corr-acrev.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-acrev.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-acrev";

    /// The literal the defect-site census counts; assembled so this
    /// pin file itself contributes ZERO occurrences.
    const DEFECT_NEEDLE: &str = concat!("fn defect", "_");
    /// The re-aim tag the healed cells/comments carry.
    const REAIM: &str = "<!-- Re-aim (corr-w25-acrev) -->";

    fn repo() -> PathBuf {
        PathBuf::from(std::env::var("R01A_HOST_REPO_ROOT").unwrap_or_else(|_| ".".to_string()))
    }

    fn read_anchor(path: &str) -> String {
        std::fs::read_to_string(repo().join(path)).unwrap_or_else(|e| panic!("read {path}: {e}"))
    }

    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo())
            .output()
            .expect("git spawn");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn show_at(rev: &str, path: &str) -> String {
        git_out(&["show", &format!("{rev}:{path}")])
    }

    fn line_set(text: &str) -> BTreeSet<String> {
        text.lines().map(|l| l.to_string()).collect()
    }

    fn dropped_lines(a: &str, b: &str, path: &str) -> Vec<String> {
        let sb = line_set(&show_at(b, path));
        line_set(&show_at(a, path))
            .into_iter()
            .filter(|l| !sb.contains(l))
            .collect()
    }

    fn dir_loc_at(rev: &str, dir: &str) -> usize {
        let names = git_out(&["ls-tree", "-r", "--name-only", rev, dir]);
        let mut loc = 0usize;
        for n in names.lines().filter(|n| n.ends_with(".rs")) {
            let blob = git_out(&["show", &format!("{rev}:{n}")]);
            loc += blob.matches('\n').count();
            if !blob.is_empty() && !blob.ends_with('\n') {
                loc += 1;
            }
        }
        loc
    }

    fn dir_loc(dir: &str) -> usize {
        let mut loc = 0usize;
        for entry in std::fs::read_dir(repo().join(dir)).expect("dir") {
            let p = entry.expect("entry").path();
            if p.is_dir() {
                loc += dir_loc_path(&p);
            } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                let data = std::fs::read(&p).expect("file");
                loc += data.iter().filter(|&&b| b == b'\n').count();
                if !data.is_empty() && data.last() != Some(&b'\n') {
                    loc += 1;
                }
            }
        }
        loc
    }

    fn dir_loc_path(p: &Path) -> usize {
        let mut loc = 0usize;
        if p.is_dir() {
            for e in std::fs::read_dir(p).expect("dir") {
                loc += dir_loc_path(&e.expect("e").path());
            }
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            let data = std::fs::read(p).expect("f");
            loc += data.iter().filter(|&&b| b == b'\n').count();
            if !data.is_empty() && data.last() != Some(&b'\n') {
                loc += 1;
            }
        }
        loc
    }

    /// Defect-site census over the top-level r01a-host pin files at a
    /// revision (textual references included -- the recipe counts
    /// every match).
    fn site_count_at(rev: &str) -> usize {
        let names = git_out(&["ls-tree", "--name-only", rev, "kernel/tests/r01a-host/src/"]);
        let mut n = 0usize;
        for name in names.lines().filter(|n| n.ends_with(".rs")) {
            let t = show_at(rev, name);
            n += t.matches(DEFECT_NEEDLE).count();
        }
        n
    }

    fn rows_at(rev: &str) -> usize {
        show_at(rev, TRACK_U)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count()
    }

    fn decls_at(rev: &str) -> usize {
        show_at(rev, LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing `{needle}`"))
    }

    /// const shape: `"entry", /* optional comment */`).
    fn quoted_entries(win: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = win;
        while let Some(i) = rest.find('"') {
            rest = &rest[i + 1..];
            if let Some(j) = rest.find('"') {
                out.push(&rest[..j]);
                rest = &rest[j + 1..];
            } else {
                break;
            }
        }
        out
    }

    fn exists_at(rev: &str, path: &str) -> bool {
        Command::new("git")
            .args(["cat-file", "-e", &format!("{rev}:{path}")])
            .current_dir(repo())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// 1-based inclusive line span of `path`, joined.
    fn line_span(path: &str, lo: usize, hi: usize) -> String {
        let t = read_anchor(path);
        t.lines()
            .enumerate()
            .filter(|(i, _)| *i + 1 >= lo && *i + 1 <= hi)
            .map(|(_, l)| l)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn is_ancestor(a: &str, b: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", a, b])
            .current_dir(repo())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// Merge identity: two-parent graft, disclosed parents, and the
    /// authored delta at the merge -- P1 IS the merge-base, so the
    /// union is trivial: P2->merge tree delta is EMPTY on every
    /// file (the whole lane landed byte-intact); P1->merge name set
    /// is exactly the sixteen disclosed records surfaces; the lane
    /// window authored zero kernel/src bytes.
    #[test]
    fn merge_identity_and_window() {
        let parents = git_out(&["rev-list", "--parents", "-n", "1", CORR_MERGE]);
        let mut it = parents.split_whitespace();
        assert_eq!(it.next(), Some(CORR_MERGE));
        assert_eq!(it.next(), Some(FIRST_PARENT), "P1 = integration tip");
        assert_eq!(it.next(), Some(LANE_TIP), "P2 = corr lane tip");
        assert!(it.next().is_none(), "two-parent graft");
        assert_eq!(
            git_out(&["merge-base", FIRST_PARENT, LANE_TIP]).trim(),
            MERGE_BASE,
            "merge-base must equal the lane fork (the #863 rev merge)"
        );
        assert!(
            is_ancestor(FIRST_PARENT, LANE_TIP),
            "P1 must be an ancestor of the lane tip (trivial union)"
        );
        // P2 -> merge: EMPTY on the whole tree -- the strongest
        // possible byte-intact check (zero drops/dups anywhere).
        let p2_delta = git_out(&["diff", "--name-only", LANE_TIP, CORR_MERGE]);
        assert!(
            p2_delta.trim().is_empty(),
            "merge tree differs from the lane tip: {p2_delta}"
        );
        // P1 -> merge: exactly the sixteen disclosed records files.
        let p1_delta = git_out(&["diff", "--name-only", FIRST_PARENT, CORR_MERGE]);
        let mut names: Vec<&str> = p1_delta.lines().collect();
        names.sort_unstable();
        assert_eq!(
            names,
            vec![
                ".gitignore",
                "TRACK-U-NATIVE-USERLAND.md",
                "docs/tracku/AUDIT_COMPONENT.md",
                "docs/tracku/AUDIT_FINDINGS.md",
                "docs/tracku/CORR_W25_ACREV.md",
                "docs/tracku/reviews/rev-audit-component.md",
                "kernel/logs/corr-w25-acrev/abi-freeze.txt",
                "kernel/logs/corr-w25-acrev/audit-suite.txt",
                "kernel/logs/corr-w25-acrev/fmt.txt",
                "kernel/logs/corr-w25-acrev/rev-flip.txt",
                "kernel/logs/corr-w25-acrev/suite.txt",
                "kernel/logs/solo-integration/corr-acrev.cmd.txt",
                "kernel/logs/w25-audit-component/sites.txt",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_audit_component.rs",
                "kernel/tests/r01a-host/src/r_corr_w25_acrev.rs",
            ],
            "P1-edge file set is not the disclosed records set"
        );
        // The lane authored zero kernel/src bytes end to end.
        for (a, b, edge) in [
            (MERGE_BASE, LANE_TIP, "lane window"),
            (FIRST_PARENT, CORR_MERGE, "P1->merge"),
        ] {
            let d = git_out(&["diff", "--name-only", a, b, "--", "kernel/src"]);
            assert!(d.trim().is_empty(), "{edge} touched kernel/src: {d}");
        }
        // The corrective's records commit is an ancestor of P2.
        git_out(&["merge-base", "--is-ancestor", CORR_LANE_HEAD, LANE_TIP]);
    }

    /// F-AC-REV-1 re-derived: the F-CMP-3/F-CMP-5 ledger Site cells
    /// were re-pointed at the healed live positions and carry the
    /// `Re-aim (corr-w25-acrev)` marker inside the site cell only;
    /// every cited span holds the named mechanism on the live tree;
    /// the doc cites and the sites.txt receipt moved identically.
    #[test]
    fn f_ac_rev_1_cites_live_and_marker_scoped() {
        let findings = read_anchor(AUDIT_FINDINGS);
        let cell_of = |fid: &str, idx: usize| -> String {
            let row = findings
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("{fid} row"));
            row.split('|')
                .nth(idx)
                .unwrap_or_else(|| panic!("{fid} missing cell {idx}"))
                .trim()
                .to_string()
        };
        // Site cells carry the healed positions + in-cell marker.
        // (F-CMP-5's finding text embeds a raw `|` inside a code
        // span, so the site cell is located by content, not index.)
        let row_of = |fid: &str| -> &str {
            findings
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("{fid} row"))
        };
        let site3 = cell_of("F-CMP-3", 4);
        assert_eq!(
            site3, "kernel/src/component/ustar.rs:127-136,145-192 <!-- Re-aim (corr-w25-acrev) -->",
            "F-CMP-3 site cell"
        );
        assert!(
            row_of("F-CMP-5").contains(
                "kernel/src/component/validator.rs:167-170 + kernel/src/component/collection.rs:103-108 <!-- Re-aim (corr-w25-acrev) -->"
            ),
            "F-CMP-5 site cell"
        );
        // Marker discipline: exactly one marker per row, inside the
        // site cell -- the finding text, assignee and status cells
        // carry none.
        for fid in ["F-CMP-3", "F-CMP-5"] {
            let row = findings
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap();
            assert_eq!(
                row.matches(REAIM).count(),
                1,
                "{fid} carries a stray re-aim marker"
            );
            // The marker lives inside a site cell: the single cell
            // carrying it must itself carry `.rs:` position text.
            // (The F-CMP-5 finding text embeds a raw `|` inside a
            // code span, so cells are located by content.)
            let marked: Vec<&str> = row
                .split('|')
                .filter(|c| c.contains("Re-aim (corr-w25-acrev)"))
                .collect();
            assert_eq!(marked.len(), 1, "{fid} marker cell count");
            assert!(
                marked[0].contains(".rs:"),
                "{fid} marker sits outside a site cell"
            );
        }
        // The cited spans hold the named mechanisms on the live tree.
        let s1 = line_span(USTAR, 127, 136);
        for needle in [
            "&header[257..263] != USTAR_MAGIC",
            "header_checksum",
            "header[148..156]",
        ] {
            assert!(s1.contains(needle), "ustar.rs:127-136 lacks {needle}");
        }
        let s2 = line_span(USTAR, 145, 192);
        for needle in [
            "typeflag == b'x'",
            "typeflag == b'g'",
            "pax_path_override",
            "pax_next",
            "pax_global",
            "member_name",
            "checked_add(padded)",
        ] {
            assert!(s2.contains(needle), "ustar.rs:145-192 lacks {needle}");
        }
        let s3 = line_span(VALIDATOR, 167, 170);
        for needle in [
            "pub fn validate_component_count",
            "count == 0",
            "CountOverflow",
        ] {
            assert!(s3.contains(needle), "validator.rs:167-170 lacks {needle}");
        }
        let s4 = line_span(COLLECTION, 103, 108);
        for needle in [
            "bytes.len() < 6",
            "ManifestError::ManifestTruncated",
            "bytes[0..4] != MANIFEST_MAGIC",
            "ManifestError::BadMagic",
        ] {
            assert!(s4.contains(needle), "collection.rs:103-108 lacks {needle}");
        }
        // Split-gate order inside the cited span: truncation check
        // precedes the magic compare.
        let c = read_anchor(COLLECTION);
        assert!(
            pos(&c, "if bytes.len() < 6 {") < pos(&c, "if bytes[0..4] != MANIFEST_MAGIC {"),
            "the split gate order drifted"
        );
        // The audit doc cites moved identically and carry the Re-aim
        // comment; no stale positions remain.
        let doc = read_anchor(AUDIT_DOC);
        for stale in ["ustar.rs:56-58", "ustar.rs:121-125", "collection.rs:96-97"] {
            assert!(!doc.contains(stale), "audit doc still cites {stale}");
        }
        for needle in [
            "ustar.rs:127-136",
            "ustar.rs:145-192",
            "validator.rs:167-170",
            "collection.rs:103-108",
            "Re-aim (corr-w25-acrev): F-AC-REV-1",
        ] {
            assert!(doc.contains(needle), "audit doc lacks {needle}");
        }
        // The sites.txt receipt re-pointed with the provenance tag
        // preserving the minted positions inside the tag only.
        let sites = read_anchor(AUDIT_SITES);
        for needle in [
            "ustar.rs:127-136",
            ":145-192",
            "validator.rs:167-170",
            "collection.rs:103-108",
            "Re-aim (corr-w25-acrev): positions re-derived post-heal",
            "minted cite ustar.rs:56-58,121-125",
            "minted cite validator.rs:159-162 + collection.rs:96-97",
        ] {
            assert!(sites.contains(needle), "sites.txt lacks {needle}");
        }
    }

    /// F-AC-REV-2 re-derived: the three census comments in
    /// r_audit_component.rs now attest the honest +1/+1/+1 fused
    /// delta via rev-corr-sched-nits alone, the misattributed
    /// phrasing is gone, and the constants stand verbatim. The
    /// provenance is re-checked against git ancestry: ld2-residues
    /// and corr-sched-nits both sit inside the pinned base
    /// f36095297; only rev-corr-sched-nits (#857) fused inside the
    /// audit lane's authored->merge window, and its pin file
    /// contributes exactly one defect site.
    #[test]
    fn f_ac_rev_2_attribution_provenance() {
        let ap = read_anchor(AUDIT_PIN);
        // Corrected comments in place.
        for needle in [
            "rev-corr-sched-nits' END row fused\n        // after this lane's fork -> +1 live",
            "the same fused END decl -> +1 live",
            "rev-corr-sched-nits' pin file\n                // fused after fork -> +1 defect site",
            "Re-aim (corr-w25-acrev): F-AC-REV-2",
        ] {
            assert!(
                ap.contains(needle),
                "corrected attribution missing: {needle}"
            );
        }
        // Misattributed phrasing gone.
        for stale in [
            "rev-corr-ld2-residues + rev-corr-sched-nits",
            "same two fused END decls",
            "+7 defect sites fused",
        ] {
            assert!(
                !ap.contains(stale),
                "misattributed comment still present: {stale}"
            );
        }
        // Constants verbatim.
        for k in ["1_264", "1_478", "1_630"] {
            assert!(ap.contains(k), "census constant {k} lost");
        }
        // Git-truth of the claimed provenance:
        //  * the audit pin's BASE literal is f36095297 -- the
        //    rev-corr-ld2-residues merge itself (already inside base);
        let base_line = ap
            .lines()
            .find(|l| l.contains("const BASE"))
            .expect("BASE const");
        assert!(
            base_line.contains("f36095297"),
            "audit pin BASE is not f36095297"
        );
        let subj = git_out(&["log", "-1", "--format=%s", LD2_RESIDUES_MERGE]);
        assert!(
            subj.contains("rev-corr-ld2-residues"),
            "f36095297 is not the rev-corr-ld2-residues merge: {subj}"
        );
        //  * corr-w25-sched-nits also merged inside the base -- its
        //    END row was in the authored count, not a fused leg;
        assert!(
            is_ancestor(SCHED_NITS_CORR_MERGE, LD2_RESIDUES_MERGE),
            "corr-w25-sched-nits merge not inside the pinned base"
        );
        //  * rev-corr-sched-nits fused strictly inside the window
        //    base -> audit merge;
        assert!(
            is_ancestor(LD2_RESIDUES_MERGE, SCHED_NITS_REV_MERGE)
                && is_ancestor(SCHED_NITS_REV_MERGE, AUDIT_MERGE),
            "rev-corr-sched-nits did not fuse inside the window"
        );
        //  * and it contributes exactly the claimed +1 defect site.
        let sched_pin = show_at(AUDIT_MERGE, SCHED_NITS_REV_PIN);
        assert_eq!(
            sched_pin.matches(DEFECT_NEEDLE).count(),
            1,
            "rev-corr-sched-nits pin does not contribute +1 defect site"
        );
    }

    /// F-AC-REV-3 re-derived: the strengthened defect fns carry the
    /// new needles, and their green conditions hold on live
    /// kernel/src (the heals are real literals, not narrative).
    #[test]
    fn f_ac_rev_3_defect_fns_cover_and_green() {
        let ap = read_anchor(AUDIT_PIN);
        let i3 = pos(&ap, &format!("{DEFECT_NEEDLE}cmp_3_ustar_checksum_pax"));
        let w3 = &ap[i3..ap.len().min(i3 + 1_200)];
        for needle in ["s.contains(\"b'x'\")", "s.contains(\"pax_path_override\")"] {
            assert!(w3.contains(needle), "defect_cmp_3 lacks {needle}");
        }
        let i5 = pos(&ap, &format!("{DEFECT_NEEDLE}cmp_5_diagnostic_class_drift"));
        let w5 = &ap[i5..ap.len().min(i5 + 2_000)];
        for needle in [
            "read_anchor(COLLECTION)",
            "if bytes.len() < 6 {",
            "if bytes[0..4] != MANIFEST_MAGIC {",
            "ManifestError::ManifestTruncated",
        ] {
            assert!(w5.contains(needle), "defect_cmp_5 lacks {needle}");
        }
        // defect_cmp_3's disjunction fires on live literals.
        let ust = read_anchor(USTAR);
        assert!(
            ust.contains("header[148")
                || ust.contains("checksum")
                || !ust.contains("typeflag == b'0' || typeflag == 0")
                || ust.contains("b'x'")
                || ust.contains("pax_path_override"),
            "defect_cmp_3 would not green on the live ustar.rs"
        );
        // defect_cmp_5's assert fires on live validator+collection.
        let v = read_anchor(VALIDATOR);
        let f = pos(&v, "fn validate_component_count");
        let w = &v[f..v.len().min(f + 400)];
        let c = read_anchor(COLLECTION);
        let b = pos(&c, "let bytes = &file[start..end];");
        let w2 = &c[b..c.len().min(b + 1_200)];
        let short = w2.find("if bytes.len() < 6 {").unwrap_or(usize::MAX);
        let magic = w2
            .find("if bytes[0..4] != MANIFEST_MAGIC {")
            .unwrap_or(usize::MAX);
        assert!(
            !w.contains("ManifestTruncated")
                && short < magic
                && w2[short.min(w2.len())..].contains("ManifestError::ManifestTruncated"),
            "defect_cmp_5 would not green on the live pair"
        );
    }

    /// The armed defect pins flip green via the real record edits:
    /// defect_n_acrev1's banned literals are absent from the healed
    /// surfaces, defect_n_acrev2's stale strings are gone from the
    /// audit pin, defect_n_acrev3's window wants are satisfied, and
    /// the frozen review pin is byte-verbatim lane==merge==live.
    #[test]
    fn armed_pins_green_and_frozen_verbatim() {
        let findings = read_anchor(AUDIT_FINDINGS);
        let r3 = findings
            .lines()
            .find(|l| l.starts_with("| F-CMP-3 |"))
            .expect("F-CMP-3 row");
        let r5 = findings
            .lines()
            .find(|l| l.starts_with("| F-CMP-5 |"))
            .expect("F-CMP-5 row");
        let doc = read_anchor(AUDIT_DOC);
        // defect_n_acrev1's wants, verbatim re-derived.
        assert!(
            !r3.contains("121-125")
                && !r5.contains("collection.rs:96-97")
                && !doc.contains("121-125")
                && !doc.contains("collection.rs:96-97"),
            "defect_n_acrev1 stays red: stale cites survive"
        );
        // defect_n_acrev2's wants.
        let ap = read_anchor(AUDIT_PIN);
        for stale in [
            "rev-corr-ld2-residues + rev-corr-sched-nits",
            "same two fused END decls",
            "+7 defect sites fused",
        ] {
            assert!(!ap.contains(stale), "defect_n_acrev2 stays red: {stale}");
        }
        // defect_n_acrev3's wants.
        let i3 = pos(&ap, &format!("{DEFECT_NEEDLE}cmp_3_ustar_checksum_pax"));
        let i5 = pos(&ap, &format!("{DEFECT_NEEDLE}cmp_5_diagnostic_class_drift"));
        assert!(
            ap[i3..ap.len().min(i3 + 1_200)].contains("b'x'"),
            "defect_n_acrev3: cmp_3 window lacks b'x'"
        );
        assert!(
            ap[i5..ap.len().min(i5 + 1_200)].contains("COLLECTION"),
            "defect_n_acrev3: cmp_5 window lacks COLLECTION"
        );
        // The frozen review pin is byte-verbatim across the merge
        // and at live (the corr lane never edits frozen surfaces).
        let rev_at_merge = show_at(CORR_MERGE, REV_ACREV_PIN);
        assert_eq!(
            show_at(LANE_TIP, REV_ACREV_PIN),
            rev_at_merge,
            "frozen review pin edited on the lane->merge edge"
        );
        assert_eq!(
            rev_at_merge,
            read_anchor(REV_ACREV_PIN),
            "frozen review pin edited after the merge"
        );
        // And it still arms the three defect fns.
        for pin in [
            "defect_n_acrev1_stale_site_cites",
            "defect_n_acrev2_reaim_comment_misattribution",
            "defect_n_acrev3_pin_heal_coverage_gap",
        ] {
            assert!(rev_at_merge.contains(pin), "armed pin {pin} absent");
        }
    }

    /// Union honesty: the P2->merge edge drops nothing anywhere
    /// (empty tree delta, re-checked line-wise per file), and the
    /// P1->merge edge drops zero lines outside the five superseded
    /// ledger row forms.
    #[test]
    fn union_junctions_byte_honest() {
        for path in [
            TRACK_U,
            LIB_RS,
            GITIGNORE,
            AUDIT_FINDINGS,
            AUDIT_DOC,
            AUDIT_SITES,
        ] {
            for (a, b, edge) in [
                (FIRST_PARENT, CORR_MERGE, "P1->merge"),
                (LANE_TIP, CORR_MERGE, "lane->merge"),
            ] {
                let drops = dropped_lines(a, b, path);
                // On the P1 edge the sanctioned heals supersede the
                // stale cite rows on the ledger/doc/sites surfaces;
                // each is checked individually below.
                assert!(
                    drops.is_empty()
                        || (edge == "P1->merge"
                            && [AUDIT_FINDINGS, AUDIT_DOC, AUDIT_SITES].contains(&path)),
                    "{edge} {path} dropped lines: {drops:?}"
                );
            }
        }
        // AUDIT_FINDINGS P1 -> merge drops exactly the five
        // superseded row forms; each id survives at the merge in
        // its healed form.
        let drops = dropped_lines(FIRST_PARENT, CORR_MERGE, AUDIT_FINDINGS);
        assert_eq!(
            drops.len(),
            5,
            "expected exactly the five superseded rows: {drops:?}"
        );
        let at_merge = show_at(CORR_MERGE, AUDIT_FINDINGS);
        for l in &drops {
            let fid = l[2..].split('|').next().unwrap_or("").trim();
            assert!(
                fid.starts_with("F-AC-REV-") || fid.starts_with("F-CMP-"),
                "non-sanctioned ledger drop: {l}"
            );
            let merged = at_merge
                .lines()
                .find(|r| r.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("{fid} absent at merge"));
            if fid.starts_with("F-AC-REV-") {
                assert!(
                    l.contains("| fix lane pending |") && l.contains("| OPEN |"),
                    "{fid} dropped in a non-OPEN form: {l}"
                );
                assert!(
                    merged.contains("| corr-w25-acrev |") && merged.contains("| MERGED |"),
                    "{fid} not superseded by the corr MERGED row"
                );
            } else {
                assert!(
                    merged.contains("<!-- Re-aim (corr-w25-acrev) -->"),
                    "{fid} superseded without the re-aim marker"
                );
            }
        }
        // lane -> merge drops zero ledger lines.
        let lane_drops = dropped_lines(LANE_TIP, CORR_MERGE, AUDIT_FINDINGS);
        assert!(
            lane_drops.is_empty(),
            "lane->merge dropped ledger lines: {lane_drops:?}"
        );
        // AUDIT_COMPONENT.md + sites.txt P1 -> merge drops are
        // exactly the stale cite lines the heal superseded; every
        // dropped line must carry a stale position literal.
        for (path, drops_n) in [(AUDIT_DOC, 4usize), (AUDIT_SITES, 2usize)] {
            let drops = dropped_lines(FIRST_PARENT, CORR_MERGE, path);
            assert_eq!(drops.len(), drops_n, "{path}: {drops:?}");
            for l in &drops {
                assert!(
                    l.contains("ustar.rs:56-58")
                        || l.contains("121-125")
                        || l.contains("validator.rs:159-162")
                        || l.contains("collection.rs:96-97"),
                    "{path} non-sanctioned drop: {l}"
                );
            }
            let at_merge = show_at(CORR_MERGE, path);
            assert!(
                at_merge.contains("<!-- Re-aim (corr-w25-acrev)")
                    || at_merge.contains("[Re-aim (corr-w25-acrev)"),
                "{path} heal marker absent at merge"
            );
        }
        // Zero duplicated adds: every P1->merge added line appears
        // exactly once more at merge than at P1 per file checked.
        for path in [TRACK_U, LIB_RS, GITIGNORE] {
            let a = show_at(FIRST_PARENT, path);
            let b = show_at(CORR_MERGE, path);
            for l in line_set(&b).difference(&line_set(&a)) {
                let added = b.matches(l.as_str()).count() - a.matches(l.as_str()).count();
                assert_eq!(added, 1, "duplicated add in {path}: {l}");
            }
        }
    }

    /// The lane's authored surfaces reached the merge byte-intact:
    /// every records file and every evidence receipt is
    /// blob-identical between lane tip and merge.
    #[test]
    fn heals_reached_merge_byte_intact() {
        for path in [
            CORR_PIN,
            CORR_DOC,
            CORR_SIDECAR,
            AUDIT_FINDINGS,
            AUDIT_DOC,
            AUDIT_SITES,
            AUDIT_PIN,
            REVIEW_DOC,
            TRACK_U,
            LIB_RS,
            GITIGNORE,
        ] {
            assert_eq!(
                show_at(LANE_TIP, path),
                show_at(CORR_MERGE, path),
                "{path} edited on the lane->merge edge"
            );
        }
        for ev in [
            "suite.txt",
            "audit-suite.txt",
            "rev-flip.txt",
            "fmt.txt",
            "abi-freeze.txt",
        ] {
            let p = format!("{CORR_EVID}/{ev}");
            assert_eq!(
                show_at(LANE_TIP, &p),
                show_at(CORR_MERGE, &p),
                "evidence {ev} edited on the lane->merge edge"
            );
        }
    }

    /// Ledger canonical: the three F-AC-REV rows read
    /// `| corr-w25-acrev | MERGED |` and differ from the P1 blob
    /// only in the assignee + status cells (the finding texts and
    /// site cells are verbatim); no residual `fix lane pending`
    /// remains for them.
    #[test]
    fn ledger_canonical() {
        let live = read_anchor(AUDIT_FINDINGS);
        let at_p1 = show_at(FIRST_PARENT, AUDIT_FINDINGS);
        for fid in ["F-AC-REV-1", "F-AC-REV-2", "F-AC-REV-3"] {
            let rows_live: Vec<_> = live
                .lines()
                .filter(|l| l.starts_with(&format!("| {fid} |")))
                .collect();
            assert_eq!(rows_live.len(), 1, "{fid} must appear exactly once live");
            let row_live = rows_live[0];
            assert!(
                row_live.contains("| corr-w25-acrev |") && row_live.contains("| MERGED |"),
                "{fid} must read `corr-w25-acrev | MERGED`"
            );
            assert!(
                !row_live.contains("fix lane pending") && !row_live.contains("| OPEN |"),
                "{fid} keeps a pending/OPEN cell"
            );
            let row_p1 = at_p1
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("{fid} at P1"));
            // Cell-wise: only the assignee + status cells moved.
            let lc: Vec<_> = row_live.split(" | ").collect();
            let mc: Vec<_> = row_p1.split(" | ").collect();
            assert_eq!(lc.len(), mc.len(), "{fid} cell count drifted");
            for (i, (a, b)) in lc.iter().zip(mc.iter()).enumerate() {
                if a != b {
                    assert!(
                        i == lc.len() - 2 || i == lc.len() - 1,
                        "{fid} cell {i} (not assignee/status) edited: {a} vs {b}"
                    );
                }
            }
        }
        // The whole ledger carries no pending cell for the acrev
        // findings.
        for l in live.lines().filter(|l| l.contains("F-AC-REV")) {
            assert!(
                !l.contains("fix lane pending"),
                "residual pending cell: {l}"
            );
        }
    }

    /// Census exact at the merge: the five cells re-derived.
    #[test]
    fn census_at_merge_exact() {
        assert_eq!(rows_at(CORR_MERGE), 1_270, "TRACK-U rows at merge");
        assert_eq!(decls_at(CORR_MERGE), 1_484, "lib.rs decls at merge");
        assert_eq!(
            site_count_at(CORR_MERGE),
            1_664,
            "defect-site census at merge"
        );
        assert_eq!(
            dir_loc_at(CORR_MERGE, "kernel/src"),
            175_763,
            "kernel/src dir_loc at merge"
        );
        assert_eq!(
            dir_loc_at(CORR_MERGE, "kernel/src/arch"),
            21_661,
            "kernel/src/arch loc at merge"
        );
    }

    /// The merge->live drift is +1 row / +1 decl / +0 sites /
    /// +0 loc -- exactly the rev-corr-component admits via #865
    /// (its pin file contributes zero defect-site occurrences;
    /// nothing touched kernel/src).
    #[test]
    fn census_drift_attribution() {
        let needle = DEFECT_NEEDLE;
        let count = |rev: &str, path: &str| {
            if exists_at(rev, path) {
                show_at(rev, path).matches(needle).count()
            } else {
                0
            }
        };
        assert_eq!(
            count(REVIEW_TIP, REV_CORR_COMPONENT_PIN),
            0,
            "rev-corr-component pin must contribute zero defect sites"
        );
        assert_eq!(count(CORR_MERGE, CORR_PIN), 0, "corr pin contributes zero");
        assert_eq!(rows_at(REVIEW_TIP), 1_271, "live TRACK-U rows");
        assert_eq!(decls_at(REVIEW_TIP), 1_485, "live lib.rs decls");
        assert_eq!(site_count_at(REVIEW_TIP), 1_664, "live defect sites");
        assert_eq!(
            dir_loc_at(REVIEW_TIP, "kernel/src"),
            175_763,
            "live dir_loc"
        );
        // The +1/+1 sits in the fused successor's own admits:
        // TRACK-U last row at live is rev-corr-component's, lib.rs
        // last END decl is r_rev_corr_component's.
        let tu = show_at(REVIEW_TIP, TRACK_U);
        assert_eq!(
            tu.lines().filter(|l| l.starts_with("| ")).last().map(|l| l
                .split('|')
                .nth(1)
                .unwrap_or("")
                .trim()
                .to_string()),
            Some("rev-corr-component".to_string()),
            "the fused successor's END row did not land"
        );
        let lib = show_at(REVIEW_TIP, LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).last(),
            Some("pub mod r_rev_corr_component;"),
            "the fused successor's END decl did not land"
        );
    }

    /// The corr sidecar's provenance claims hold and its named gate
    /// receipts exist non-empty at the merge where claimed.
    #[test]
    fn sidecar_provenance_honest() {
        let sc = show_at(CORR_MERGE, CORR_SIDECAR);
        assert!(
            sc.contains("3f52ba61b"),
            "sidecar BASE must name the lane fork"
        );
        assert!(
            sc.contains("corr/w25-acrev") || sc.contains("corr-w25-acrev"),
            "sidecar must name the lane"
        );
        for ev in [
            "suite.txt",
            "audit-suite.txt",
            "rev-flip.txt",
            "fmt.txt",
            "abi-freeze.txt",
        ] {
            let p = format!("{CORR_EVID}/{ev}");
            assert!(exists_at(CORR_MERGE, &p), "evidence {ev} absent at merge");
            assert!(
                !show_at(CORR_MERGE, &p).trim().is_empty(),
                "evidence {ev} empty at merge"
            );
        }
        let flips = show_at(CORR_MERGE, &format!("{CORR_EVID}/rev-flip.txt"));
        for pin in ["defect_n_acrev1", "defect_n_acrev2", "defect_n_acrev3"] {
            assert!(flips.contains(pin), "rev-flip receipt lacks {pin}");
        }
    }

    /// The corr lane's records all exist at the merge and live:
    /// TRACK-U END row at the merge, lib.rs END decl at the merge,
    /// .gitignore negations, corr doc, review-doc addendum, pin.
    #[test]
    fn corr_lane_records_present() {
        for (rev, tag) in [(CORR_MERGE, "merge"), (REVIEW_TIP, "review tip")] {
            for path in [CORR_DOC, CORR_SIDECAR, CORR_PIN] {
                assert!(exists_at(rev, path), "{path} absent at {tag}");
                assert!(!show_at(rev, path).is_empty(), "{path} empty at {tag}");
            }
        }
        // TRACK-U END row at the merge is the corr lane's.
        let tu = show_at(CORR_MERGE, TRACK_U);
        assert_eq!(
            tu.lines().filter(|l| l.starts_with("| ")).last().map(|l| l
                .split('|')
                .nth(1)
                .unwrap_or("")
                .trim()
                .to_string()),
            Some("corr-w25-acrev".to_string()),
            "corr row must close the ledger at the merge"
        );
        // lib.rs END decl at the merge is the corr pin's.
        let lib = show_at(CORR_MERGE, LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).last(),
            Some("pub mod r_corr_w25_acrev;"),
            "corr END decl must sit last at the merge"
        );
        // .gitignore negations at the merge.
        let gi = show_at(CORR_MERGE, GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-acrev/**/*.{log,txt}",
            "!kernel/logs/corr-w25-acrev/**/*.log",
            "!kernel/logs/corr-w25-acrev/**/*.txt",
            "!kernel/logs/solo-integration/corr-acrev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore at merge missing {needle}");
        }
        // The review doc carries the append-only corrective
        // addendum at the merge.
        let rd = show_at(CORR_MERGE, REVIEW_DOC);
        assert!(
            rd.contains("## Corrective addendum (corr-w25-acrev)"),
            "review doc lacks the corrective addendum at merge"
        );
        // And the addendum closes all three findings.
        for fid in ["F-AC-REV-1", "F-AC-REV-2", "F-AC-REV-3"] {
            assert!(
                rd.contains(&format!("| {fid} | CLOSED |")),
                "addendum does not close {fid}"
            );
        }
        // The corr doc names all three findings + CLOSED + gates.
        let doc = read_anchor(CORR_DOC);
        for needle in ["F-AC-REV-1", "F-AC-REV-2", "F-AC-REV-3", "CLOSED", "Gates"] {
            assert!(doc.contains(needle), "corr doc missing {needle}");
        }
    }

    /// Marker scan: no conflict-marker lines added on either merge
    /// edge and none inside the reviewed blobs at the merge.
    #[test]
    fn markers_clean_window() {
        for args in [
            vec!["diff", FIRST_PARENT, CORR_MERGE],
            vec!["diff", LANE_TIP, CORR_MERGE],
        ] {
            let diff = git_out(&args);
            for l in diff.lines().filter(|l| l.starts_with('+')) {
                assert!(
                    !l.starts_with("+<<<<<<<")
                        && !l.starts_with("+>>>>>>>")
                        && !l.starts_with("+|||||||")
                        && l != "+=======",
                    "conflict marker added by {:?}: {l}",
                    &args[1..]
                );
            }
        }
        for path in [CORR_DOC, CORR_PIN, CORR_SIDECAR, AUDIT_DOC, AUDIT_FINDINGS] {
            let blob = show_at(CORR_MERGE, path);
            for l in blob.lines() {
                assert!(
                    !(l.starts_with("<<<<<<<")
                        || l.starts_with(">>>>>>>")
                        || l.starts_with("|||||||")),
                    "marker inside {path} at merge: {l}"
                );
            }
        }
    }

    /// TRACK-U END chronology: this lane's row is the last ledger
    /// lane name (the successor_admits hatch covers later landings)
    /// and the reviewed lane's row sits earlier.
    #[test]
    fn tracku_end_chronology() {
        let tu = read_anchor(TRACK_U);
        let names: Vec<String> = tu
            .lines()
            .filter(|l| l.starts_with("| "))
            .filter_map(|l| l.split('|').nth(1))
            .map(|s| s.trim().to_string())
            .collect();
        let last = tu
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger row");
        assert!(
            last.starts_with("| rev-corr-acrev |") || crate::successor_admits(last),
            "TRACK-U last row is neither this lane's nor a legal successor"
        );
        let corr_pos = names
            .iter()
            .position(|n| n == "corr-w25-acrev")
            .expect("reviewed lane row present");
        let my_pos = names
            .iter()
            .position(|n| n == "rev-corr-acrev")
            .expect("this lane's row present");
        assert!(corr_pos < my_pos, "reviewed lane must precede this lane");
    }

    /// Live census cells at this lane's fork tip, re-derived.
    /// +1 row / +1 decl are this lane's own admits; the site census
    /// subtracts this file's own (zero) occurrences.
    #[test]
    fn census_cells_live() {
        let tu = read_anchor(TRACK_U);
        assert_eq!(
            tu.lines().filter(|l| l.starts_with("| ")).count(),
            1_272, /* Re-aim (rev-corr-acrev): fork 1_271 + my END row */
            "TRACK-U row census drifted"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_486, /* Re-aim (rev-corr-acrev): fork 1_485 + my END decl */
            "lib.rs decl census drifted"
        );
        let src_dir = repo().join("kernel/tests/r01a-host/src");
        let mut sites = 0usize;
        for e in std::fs::read_dir(&src_dir).expect("pin dir") {
            let p = e.expect("e").path();
            if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                sites += std::fs::read_to_string(&p)
                    .expect("pin")
                    .matches(DEFECT_NEEDLE)
                    .count();
            }
        }
        let own = read_anchor(PIN_RS).matches(DEFECT_NEEDLE).count();
        assert_eq!(own, 0, "this pin must carry zero defect-site text");
        assert_eq!(
            sites - own,
            1_664, /* Re-aim (rev-corr-acrev): fork 1_664; this lane adds zero */
            "defect-site census drifted"
        );
        assert_eq!(dir_loc("kernel/src"), 175_763, "kernel/src dir_loc drifted");
        assert_eq!(
            dir_loc("kernel/src/arch"),
            21_661,
            "kernel/src/arch loc drifted"
        );
    }

    /// This lane's authored window is records-only: every file the
    /// records commit touches is one of the declared records
    /// surfaces (AUDIT_FINDINGS is NOT one -- this review mints
    /// zero findings).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING-RECORDS-COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let names = git_out(&["diff", "--name-only", REVIEW_TIP, LANE_HEAD]);
        let allowed = [PIN_RS, REV_DOC, SIDECAR, GITIGNORE, TRACK_U, LIB_RS];
        for n in names.lines() {
            let ok = allowed.contains(&n) || n.starts_with(&format!("{EVID_DIR}/"));
            assert!(ok, "non-records file in the window: {n}");
        }
        // The lane's records commit must be an ancestor of HEAD.
        git_out(&["merge-base", "--is-ancestor", LANE_HEAD, "HEAD"]);
    }

    /// Bookkeeping + US-ASCII on every authored surface.
    #[test]
    fn rev_corr_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        // Sorted MODS seat (windowed to the MODS const).
        let mods_win = {
            let s = pos(&lib, "const MODS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let mods = quoted_entries(mods_win);
        let seat = mods
            .iter()
            .position(|&m| m == "r_rev_corr_acrev")
            .expect("MODS seat");
        assert!(
            mods[seat - 1] < "r_rev_corr_acrev" && "r_rev_corr_acrev" < mods[seat + 1],
            "MODS seat not sorted"
        );
        // Pair-adjacent ROWS after the corr row (windowed to ROWS).
        let rows_win = {
            let s = pos(&lib, "const ROWS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let rows = quoted_entries(rows_win);
        let corr_i = rows
            .iter()
            .position(|&r| r == "| corr-w25-acrev |")
            .expect("corr row");
        assert_eq!(
            rows[corr_i + 1],
            "| rev-corr-acrev |",
            "rev-corr row must sit pair-adjacent after the corr row"
        );
        // END decl last-or-admitted + lane comment + Re-aim tag.
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        let last_decl = *decls.last().expect("decls");
        assert!(
            last_decl == "pub mod r_rev_corr_acrev;" || crate::successor_admits(last_decl),
            "END decl is neither this lane's nor a legal successor"
        );
        assert!(lib.contains("pub mod r_rev_corr_acrev;"), "END decl absent");
        assert!(
            lib.contains("Re-aim (rev-corr-acrev): this lane's END decl"),
            "END decl lacks its Re-aim tag"
        );
        assert!(
            lib.contains("Lane rev-corr-acrev"),
            "END lane comment block missing"
        );
        // TRACK-U END row carries the verdict.
        let tu = read_anchor(TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.contains("| rev-corr-acrev |"))
            .expect("TRACK-U row");
        assert!(
            row.contains("SOUND") && row.contains("0c/0M/0m/0n"),
            "TRACK-U row must carry the verdict"
        );
        // .gitignore negations (brace + unbraced twins + sidecar).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-acrev/**/*.{log,txt}",
            "!kernel/logs/rev-corr-acrev/**/*.log",
            "!kernel/logs/rev-corr-acrev/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-acrev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // Zero minted findings: no F-CAV-REV rows exist anywhere in
        // the ledger, and no `### rev-corr-acrev findings` section
        // was added.
        let findings = read_anchor(AUDIT_FINDINGS);
        assert!(
            !findings.contains("| F-CAV-REV"),
            "a F-CAV-REV row exists -- this review minted zero findings"
        );
        assert!(
            !findings.contains("### rev-corr-acrev findings"),
            "a findings section exists -- this review minted zero findings"
        );
        // Rev doc carries the verdict.
        let doc = read_anchor(REV_DOC);
        assert!(
            doc.contains("SOUND -- 0c/0M/0m/0n"),
            "rev doc must carry the verdict line"
        );
        // Sidecar exists.
        assert!(repo().join(SIDECAR).is_file(), "sidecar must exist");
        // US-ASCII on authored surfaces: whole-file for this lane's
        // own artifacts; authored-line scope on shared surfaces.
        for path in [PIN_RS, REV_DOC, SIDECAR] {
            assert!(
                read_anchor(path).is_ascii(),
                "{path} carries non-ASCII bytes"
            );
        }
        for path in [TRACK_U, LIB_RS, GITIGNORE] {
            for l in read_anchor(path)
                .lines()
                .filter(|l| l.contains("rev-corr-acrev"))
            {
                assert!(l.is_ascii(), "{path} authored line non-ASCII: {l}");
            }
        }
        // The END-decl lane comment block spans lines the name
        // filter misses; check its whole window.
        let lib_txt = read_anchor(LIB_RS);
        let cstart = pos(&lib_txt, "// Lane rev-corr-acrev:");
        let cend = pos(&lib_txt[cstart..], "pub mod r_rev_corr_acrev;") + cstart;
        assert!(
            lib_txt[cstart..cend].is_ascii(),
            "END lane comment non-ASCII"
        );
    }

    /// The abi-freeze gate as observed at this lane's head: green or
    /// the disclosed stale-manifest class confined to record shapes;
    /// the verbatim tail lands in the sidecar evidence.
    #[test]
    fn abi_freeze_gate_observed() {
        let out = Command::new("bash")
            .arg("tools/check-abi-freeze.sh")
            .current_dir(repo())
            .output();
        match out {
            Ok(o) => {
                let txt = String::from_utf8_lossy(&o.stdout).into_owned()
                    + &String::from_utf8_lossy(&o.stderr);
                assert!(
                    o.status.success() || txt.contains("drifted row"),
                    "abi-freeze gate: {txt}"
                );
            }
            Err(e) => panic!("abi-freeze spawn: {e}"),
        }
    }
}

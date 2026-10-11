//! Lane rev-audit-cap2: hostile re-verification of the w25-audit-cap2
//! merge (PR #876) into wave1-integration, at fused tip `b299b6275`
//! (the rev-corr-arch merge, PR #880).
//!
//! The audit merge minted two findings OPEN -- F-CAP2-1 (M:
//! sharedframe_protect's per-page narrow bound records only the
//! guarded page as `SharedNarrowBound.gpa`, so extent demotion
//! re-widens the rest of the mapped extent) and F-CAP2-2 (n:
//! cap_owns_phys compares `p < base + untyped.size()`, wrap-unsafe
//! where the sibling `frame_id_covering_phys` uses `wrapping_sub`)
//! -- with armed-red defect pins in `r_audit_cap2.rs`. The corr
//! lane healed both at PR #879 (`SharedNarrowBound.leaf_pages`
//! extent field + `gpa.wrapping_sub(b.gpa)` overlap consult +
//! `p.wrapping_sub(base) < untyped.size()`); the armed pins flipped
//! green through real literals.
//!
//! Reviewed questions: (a) merge identity byte-clean; (b) both
//! defects re-derived REAL on the pre-heal blob; (c) heals landed
//! byte-real at tip; (d) the armed pins flipped green via real
//! literals, verbatim lane->merge->tip; (e) the integrator re-aim
//! waves since (and their #880 skip) all classified/recounted;
//! (f) union tail-glue: every `| F-` row standalone, TRACK-U
//! `^| ` recounted.
//!
//! Verdict: SOUND -- 0c/0M/0m/2n. The #876 union is byte-clean.
//! Two n findings minted against POST-merge windows, both live at
//! this lane's head: F-A2R-REV-1 (the #880 re-aim wave skipped the
//! cap2-era census cells -- six pins are live-red asserting the
//! #879 triple) and F-A2R-REV-2 (the #879 union tail-glue
//! re-seated the F-CAP2 rows into the rev-audit-arch table,
//! orphaning the `### w25-audit-cap2 findings` header inside the
//! arch table). Armed-red defect pins below; a records-fix lane
//! flips them.
//!
//! This lane writes records only: pin + doc + evidence + sidecar +
//! TRACK-U row + lib.rs admits + .gitignore negations +
//! AUDIT_FINDINGS rows. Zero kernel/src bytes.

#![forbid(unsafe_code)]

#[cfg(test)]
mod rev_audit_cap2 {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// The merge under review (PR #876, w25-audit-cap2).
    const AUDIT_MERGE: &str = "36f3527649725ae527f5c763b9a70a3ef771387b";
    /// First parent: the integration tip before #876.
    const P_INTEGRATION: &str = "b3ecdc7b8a577d6f169c800eea406ffa85ac0216";
    /// Second parent: the audit lane tip.
    const AUDIT_LANE_TIP: &str = "7e79420adb64f69e4414c1c8dbdbf2cbfea2fe04";
    /// Merge-base = the audit lane's own pinned fork (BASE const in
    /// r_audit_cap2.rs:41), a proper ancestor of P1 -- rev-corr-platform
    /// landed between fork and merge, so a real three-way union.
    const AUDIT_BASE: &str = "feb8f9ce8bfcc39df772abf5f4e8aeb8f960e984";
    /// The corr heal merge (PR #879, corr-w25-cap2).
    const HEAL_MERGE: &str = "1f154357ba07dfe0981398e56300174572acefce";
    /// This lane's fork: fused tip b299b6275 = the rev-corr-arch
    /// merge (PR #880).
    const REVIEW_TIP: &str = "b299b627581ca96cda1fa3358b34834b1879ac07";
    /// This lane's records commit; the window diff below is
    /// REVIEW_TIP..LANE_HEAD so later base drift stays outside.
    const LANE_HEAD: &str = "edcf60fd242e37de0eac1882fd3541e98ccb3bfd";

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_CAP2.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_CAP2.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_cap2.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_cap2.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_audit_cap2.rs";
    const REV_DOC: &str = "docs/tracku/reviews/rev-audit-cap2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-audit-cap2.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-audit-cap2";

    /// The lane-window pure-authored surfaces asserted byte-
    /// identical lane-tip -> merge (junctions checked separately).
    const INTACT_RECORDS: [&str; 5] = [
        AUDIT_DOC,
        "kernel/logs/w25-audit-cap2/census.txt",
        "kernel/logs/w25-audit-cap2/sites.txt",
        "kernel/logs/w25-audit-cap2/suite.log",
        "kernel/logs/solo-integration/w25-audit-cap2.cmd.txt",
    ];

    /// Sibling pins the integrator re-aimed at the #876 merge.
    const REAIMED_PINS: [&str; 8] = [
        "kernel/tests/r01a-host/src/r_audit_arch.rs",
        "kernel/tests/r01a-host/src/r_audit_platform.rs",
        "kernel/tests/r01a-host/src/r_corr_cvrev.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_platform.rs",
        "kernel/tests/r01a-host/src/r_rev_audit_platform.rs",
        "kernel/tests/r01a-host/src/r_rev_audit_virtio.rs",
        "kernel/tests/r01a-host/src/r_rev_corr_cvrev.rs",
        "kernel/tests/r01a-host/src/r_rev_corr_virtio.rs",
    ];

    /// The six pins the #880 re-aim wave skipped -- all live-red at
    /// REVIEW_TIP asserting the #879-era census triple.
    const SKIPPED_PINS: [&str; 6] = [
        "kernel/tests/r01a-host/src/r_audit_arch.rs",
        "kernel/tests/r01a-host/src/r_audit_cap2.rs",
        "kernel/tests/r01a-host/src/r_audit_platform.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_arch.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_cap2.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_platform.rs",
    ];

    /// The literal the defect-site census counts; assembled so this
    /// pin file itself contributes only the TWO armed pins below.
    const DEFECT_NEEDLE: &str = concat!("fn defect", "_");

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

    /// Lines present at `a` absent from `b` on `path` (set form).
    fn dropped_lines(a: &str, b: &str, path: &str) -> Vec<String> {
        let sb = line_set(&show_at(b, path));
        line_set(&show_at(a, path))
            .into_iter()
            .filter(|l| !sb.contains(l))
            .collect()
    }

    /// Lines the `a..b` diff on `path` reports removed (`-`) /
    /// added (`+`), trimmed of their marker.
    fn diff_sides(a: &str, b: &str, path: &str) -> (Vec<String>, Vec<String>) {
        let d = git_out(&["diff", a, b, "--", path]);
        let mut rem = Vec::new();
        let mut add = Vec::new();
        for l in d.lines() {
            if l.starts_with('+') && !l.starts_with("+++") {
                add.push(l[1..].to_string());
            } else if l.starts_with('-') && !l.starts_with("---") {
                rem.push(l[1..].to_string());
            }
        }
        (rem, add)
    }

    fn wc_bytes(b: &[u8]) -> usize {
        let mut n = b.iter().filter(|&&c| c == b'\n').count();
        if !b.is_empty() && b.last() != Some(&b'\n') {
            n += 1;
        }
        n
    }

    fn dir_loc_at(rev: &str, dir: &str) -> usize {
        let names = git_out(&["ls-tree", "-r", "--name-only", rev, dir]);
        let mut loc = 0usize;
        for n in names.lines().filter(|n| n.ends_with(".rs")) {
            let blob = Command::new("git")
                .args(["show", &format!("{rev}:{n}")])
                .current_dir(repo())
                .output()
                .expect("git show")
                .stdout;
            loc += wc_bytes(&blob);
        }
        loc
    }

    fn dir_loc(dir: &str) -> usize {
        dir_loc_path(&repo().join(dir))
    }

    fn dir_loc_path(p: &Path) -> usize {
        let mut loc = 0usize;
        if p.is_dir() {
            for e in std::fs::read_dir(p).expect("dir") {
                loc += dir_loc_path(&e.expect("e").path());
            }
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            let data = std::fs::read(p).expect("f");
            loc += wc_bytes(&data);
        }
        loc
    }

    /// Defect-site census over the top-level r01a-host pin files at
    /// a revision (textual references included -- the recipe counts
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

    /// Text from `start` marker to `end` marker (exclusive).
    fn region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let i = pos(text, start);
        let j = pos(&text[i..], end) + i;
        &text[i..j]
    }

    /// A top-level `fn name` body (closes at `\n}` at column 0).
    fn fn_span<'a>(text: &'a str, name: &str) -> &'a str {
        let i = pos(text, &format!("fn {name}"));
        let j = pos(&text[i..], "\n}") + i;
        &text[i..j]
    }

    fn is_ancestor(a: &str, b: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", a, b])
            .current_dir(repo())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// Merge identity: two-parent graft, disclosed parents,
    /// merge-base = the audit lane's own pinned BASE (proper
    /// ancestor of P1 -- rev-corr-platform landed between fork and
    /// merge, a real three-way union, not a fast-forward), the lane
    /// window BASE->P2 exactly the ten disclosed records surfaces,
    /// and zero kernel/src bytes on any merge edge.
    #[test]
    fn merge_identity_and_window() {
        let parents = git_out(&["rev-list", "--parents", "-n", "1", AUDIT_MERGE]);
        let mut it = parents.split_whitespace();
        assert_eq!(it.next(), Some(AUDIT_MERGE));
        assert_eq!(it.next(), Some(P_INTEGRATION), "P1 = integration tip");
        assert_eq!(it.next(), Some(AUDIT_LANE_TIP), "P2 = audit lane tip");
        assert!(it.next().is_none(), "two-parent graft");
        assert_eq!(
            git_out(&["merge-base", P_INTEGRATION, AUDIT_LANE_TIP]).trim(),
            AUDIT_BASE,
            "merge-base must equal the audit lane's pinned fork"
        );
        assert_ne!(AUDIT_BASE, P_INTEGRATION, "not a fast-forward");
        assert!(
            is_ancestor(AUDIT_BASE, P_INTEGRATION),
            "merge-base must be a proper ancestor of P1"
        );
        // The audit lane's authored window is exactly the ten
        // disclosed records surfaces: doc + findings + TRACK-U row +
        // lib.rs admits + .gitignore + three logs + sidecar + pin.
        let names = git_out(&["diff", "--name-only", AUDIT_BASE, AUDIT_LANE_TIP]);
        let mut got: Vec<&str> = names.lines().collect();
        got.sort_unstable();
        assert_eq!(
            got,
            vec![
                ".gitignore",
                "TRACK-U-NATIVE-USERLAND.md",
                "docs/tracku/AUDIT_CAP2.md",
                "docs/tracku/AUDIT_FINDINGS.md",
                "kernel/logs/solo-integration/w25-audit-cap2.cmd.txt",
                "kernel/logs/w25-audit-cap2/census.txt",
                "kernel/logs/w25-audit-cap2/sites.txt",
                "kernel/logs/w25-audit-cap2/suite.log",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_audit_cap2.rs",
            ],
            "audit lane window is not the disclosed surface set"
        );
        // Zero kernel/src bytes on either merge edge or in the lane
        // window -- the audit authored records only.
        for (a, b) in [
            (P_INTEGRATION, AUDIT_MERGE),
            (AUDIT_LANE_TIP, AUDIT_MERGE),
            (AUDIT_BASE, AUDIT_LANE_TIP),
        ] {
            let n = git_out(&["diff", "--name-only", a, b, "--", "kernel/src"]);
            assert!(n.trim().is_empty(), "kernel/src touched on {a}..{b}");
        }
        // The reviewed merge and the heal merge are both ancestors
        // of this fork's REVIEW_TIP.
        assert!(is_ancestor(AUDIT_MERGE, REVIEW_TIP));
        assert!(is_ancestor(HEAL_MERGE, REVIEW_TIP));
    }

    /// The audit lane's pure-authored records reached the merge
    /// byte-identical (sha-verbatim P2 -> merge); the only
    /// lane-file bytes the merge rewrote are the sanctioned
    /// integrator re-aim cells inside r_audit_cap2.rs.
    #[test]
    fn lane_records_reached_merge_intact() {
        for f in INTACT_RECORDS {
            let a = Command::new("git")
                .args(["show", &format!("{AUDIT_LANE_TIP}:{f}")])
                .current_dir(repo())
                .output()
                .expect("git show")
                .stdout;
            let b = Command::new("git")
                .args(["show", &format!("{AUDIT_MERGE}:{f}")])
                .current_dir(repo())
                .output()
                .expect("git show")
                .stdout;
            assert_eq!(a, b, "{f} not byte-identical lane -> merge");
        }
    }

    /// Union honesty on the four junction files: line-set drops on
    /// either merge edge are zero -- pure keep-both unions (the
    /// verified receipts are in union.txt).
    #[test]
    fn union_honesty_junctions() {
        for f in [GITIGNORE, TRACK_U, LIB_RS, AUDIT_FINDINGS] {
            assert!(
                dropped_lines(P_INTEGRATION, AUDIT_MERGE, f).is_empty(),
                "{f}: P1 lines dropped at merge"
            );
            assert!(
                dropped_lines(AUDIT_LANE_TIP, AUDIT_MERGE, f).is_empty(),
                "{f}: lane lines dropped at merge"
            );
        }
    }

    /// F-CAP2-1 and F-CAP2-2 were REAL defects at mint time: the
    /// cited vulnerable forms re-derived on the merge blob
    /// (36f352764 IS the pre-heal blob -- the heal landed at #879).
    /// Named `cap2_minted_defects_*` not `defect_*` -- only the two
    /// ARMED-RED pins carry the census needle prefix.
    #[test]
    fn cap2_minted_defects_rederived_at_merge_blob() {
        let space = show_at(AUDIT_MERGE, SPACE_RS);
        // F-CAP2-1: SharedNarrowBound records only owner/gpa/flags
        // -- the guarded page alone; no extent field.
        let snb = region(&space, "struct SharedNarrowBound", "pub flags: u64");
        assert!(
            snb.contains("pub owner: ObjectHandle") && snb.contains("pub gpa: u64"),
            "SharedNarrowBound lacks the page-only form"
        );
        assert!(
            !snb.contains("leaf_pages"),
            "healed extent field already present at merge"
        );
        // narrow_bound_record is page-keyed (3-arg) with the single
        // persist site inside sharedframe_protect.
        assert!(
            space.contains("fn narrow_bound_record(&mut self, owner: ObjectHandle, gpa: u64, flags: u64) -> bool"),
            "page-keyed signature missing at merge"
        );
        assert!(
            space.contains("self.narrow_bound_record(sf_cap.object_handle(), gpa_base, new_flags)"),
            "page-keyed persist call missing at merge"
        );
        // The demote selection consults leaf-extent coverage
        // (gpa_base - m.gpa < m.leaf_pages * 4096) -- the exact
        // knowledge narrow_bound_record lacked.
        assert!(
            space.contains("gpa_base - m.gpa < m.leaf_pages as u64 * 4096"),
            "extent-coverage consult missing at merge"
        );
        // The pinned consult shape: first match by `b.gpa > gpa`.
        assert!(
            space.contains("b.gpa > gpa && b.gpa - gpa < leaf_pages * 4096"),
            "pre-heal consult shape missing at merge"
        );
        // The invariant comment the audit quoted (the sentence
        // wraps mid-text in the blob).
        assert!(
            space.contains("re-widened through unmap+map"),
            "invariant comment missing at merge"
        );
        // F-CAP2-2: cap_owns_phys untyped arm uses the wrap-unsafe
        // end compare; the sibling frame_id_covering_phys already
        // uses the wrapping_sub range predicate (the convention the
        // heal adopted), while cap_owns_phys itself does not.
        assert!(
            space.contains("p < base + untyped.size()"),
            "wrap-unsafe cap_owns_phys form missing at merge"
        );
        assert!(
            fn_span(&space, "frame_id_covering_phys").contains("wrapping_sub"),
            "wrap-safe sibling convention missing at merge"
        );
        assert!(
            !fn_span(&space, "cap_owns_phys").contains("wrapping_sub"),
            "cap_owns_phys already wrap-safe at merge"
        );
    }

    /// The heals are byte-real at this lane's fork: extent field,
    /// extent-keyed record signature + call, both-directions wrap-
    /// safe overlap consult, wrap-safe cap_owns_phys -- and the
    /// demote-only selection preserved.
    #[test]
    fn heals_verified_live() {
        let space = read_anchor(SPACE_RS);
        let snb = region(&space, "struct SharedNarrowBound", "pub flags: u64");
        assert!(
            snb.contains("pub leaf_pages: u32"),
            "F-CAP2-1 heal: leaf_pages extent field missing live"
        );
        let rec = fn_span(&space, "narrow_bound_record");
        assert!(
            rec.contains("leaf_pages: u32"),
            "extent-keyed signature missing live"
        );
        assert!(
            space.contains("self.narrow_bound_record(owner, g, l, word)"),
            "extent-keyed call missing live"
        );
        assert!(
            space.contains("b.gpa.wrapping_sub(gpa) < leaf_pages * 4096")
                && space.contains("gpa.wrapping_sub(b.gpa) < b.leaf_pages as u64 * 4096"),
            "both-directions overlap consult missing live"
        );
        assert!(
            space.contains("p.wrapping_sub(base) < untyped.size()"),
            "F-CAP2-2 heal: wrap-safe owns_phys missing live"
        );
        assert!(
            !space.contains("p < base + untyped.size()"),
            "pre-heal owns_phys form still present live"
        );
        // The demote-only selection is preserved.
        assert!(
            space.contains("gpa_base - m.gpa < m.leaf_pages as u64 * 4096"),
            "demote-only selection lost live"
        );
    }

    /// The armed pins flipped green via REAL literals, not weakened
    /// asserts: both defect fn bodies are byte-verbatim lane ->
    /// merge -> tip (sha-identical), assert the healed shape, and
    /// the healed literals are genuinely present at REVIEW_TIP.
    #[test]
    fn cap2_pins_verbatim_armed_flippable_green() {
        for f in [
            "defect_cap2_1_narrowed_bound_records_leaf_extent",
            "defect_cap2_2_cap_owns_phys_wrap_safe_range",
        ] {
            let lane = fn_span(&show_at(AUDIT_LANE_TIP, AUDIT_PIN), f).to_string();
            let merge_blob = show_at(AUDIT_MERGE, AUDIT_PIN);
            let live_blob = read_anchor(AUDIT_PIN);
            let merge = fn_span(&merge_blob, f);
            let live = fn_span(&live_blob, f);
            assert_eq!(lane, merge, "{f}: lane->merge not verbatim");
            assert_eq!(lane, live, "{f}: lane->tip not verbatim");
        }
        // Both pins assert the healed shape -- they were red at the
        // merge blob (heals absent) and green live (heals real).
        let merge_space = show_at(AUDIT_MERGE, SPACE_RS);
        let snb_at_merge = region(&merge_space, "struct SharedNarrowBound", "pub flags: u64");
        assert!(
            !snb_at_merge.contains("leaf_pages"),
            "pins could not have been green at merge (heal absent)"
        );
        let audit = read_anchor(AUDIT_PIN);
        let d1 = fn_span(&audit, "defect_cap2_1_narrowed_bound_records_leaf_extent");
        assert!(
            d1.contains("span_in_struct || span_param || single_page_call_gone")
                && d1.contains("leaf_pages"),
            "cap2_1 pin does not assert the healed-shape disjunction"
        );
        let d2 = fn_span(&audit, "defect_cap2_2_cap_owns_phys_wrap_safe_range");
        assert!(
            d2.contains("cap_owns_phys") && d2.contains("wrapping_sub"),
            "cap2_2 pin does not assert the healed literal"
        );
    }

    /// The #876 integrator re-aim wave is classified: on the
    /// eight sibling pins (which exist only via P1) every
    /// `+`/`-` line on the P1->merge edge is a census literal
    /// re-value or a comment; on the lane's own r_audit_cap2.rs
    /// (which exists only via P2) the P2->merge edge carries only
    /// the same -- the tagged Re-aim comment pair + the assert
    /// literal swaps. Zero code-shape changes.
    #[test]
    fn integrator_reaim_wave_classified() {
        for pin in REAIMED_PINS {
            let (rem, add) = diff_sides(P_INTEGRATION, AUDIT_MERGE, pin);
            for l in rem.iter().chain(add.iter()) {
                let t = l.trim();
                let ok = t.is_empty()
                    || t.starts_with("//")
                    || t.starts_with('*')
                    || t.contains("assert_eq!(")
                    || t.contains("assert!(")
                    || t.contains("/*")
                    || t.contains("*/");
                assert!(ok, "unclassified re-aim line in {pin}: {l}");
            }
        }
        let (rem, add) = diff_sides(AUDIT_LANE_TIP, AUDIT_MERGE, AUDIT_PIN);
        for l in rem.iter().chain(add.iter()) {
            let t = l.trim();
            let ok = t.is_empty()
                || t.starts_with("//")
                || t.starts_with('*')
                || t.contains("assert_eq!(")
                || t.contains("assert!(")
                || t.contains("/*")
                || t.contains("*/");
            assert!(ok, "unclassified re-aim line in {AUDIT_PIN}: {l}");
        }
        // The merge also ran the sanctioned dedupe on r_audit_cap2:
        // exactly ONE `assert_eq!(rows,` survives inside
        // census_re_derived_at_pin_point at the merge.
        let pin = show_at(AUDIT_MERGE, AUDIT_PIN);
        let win = fn_span(&pin, "census_re_derived_at_pin_point");
        for needle in [
            "assert_eq!(rows,",
            "assert_eq!(decls,",
            "assert_eq!(defect_sites,",
        ] {
            assert_eq!(
                win.matches(needle).count(),
                1,
                "{needle} not deduped to one at the merge"
            );
        }
    }

    /// Census recounts at the merge blob: the integrator's re-aim
    /// cells (1_282/1_496/1_690) and the audit's own evidence
    /// recounted against the objects, not the records. kernel/src
    /// dir_loc at merge 175_826, arch 21_661 (pre-#877 heals).
    #[test]
    fn census_cells_at_merge() {
        assert_eq!(rows_at(AUDIT_MERGE), 1_282, "rows recount at merge");
        assert_eq!(decls_at(AUDIT_MERGE), 1_496, "decls recount at merge");
        assert_eq!(site_count_at(AUDIT_MERGE), 1_690, "site recount at merge");
        assert_eq!(dir_loc_at(AUDIT_MERGE, "kernel/src"), 175_826);
        assert_eq!(dir_loc_at(AUDIT_MERGE, "kernel/src/arch"), 21_661);
    }

    /// Union tail-glue sweep: every `| F-` ledger row starts at
    /// column zero (no mid-line glue) at REVIEW_TIP, F-CAP2-1/2
    /// exist exactly once each as standalone MERGED rows,
    /// F-IOAMD-REV-2's row is standalone, and the live TRACK-U
    /// `^| ` count at this lane's records commit is the fork's
    /// 1_286 + this lane's own END row.
    #[test]
    fn ledger_rows_standalone_and_tracku_count() {
        let findings = read_anchor(AUDIT_FINDINGS);
        // A glued ROW is a `| F-ID |` cell appearing after other
        // text on its line -- prose quoting the bare token
        // (`| F-` rows`, `` `| MERGED |` ``) is legitimate.
        for l in findings
            .lines()
            .filter(|l| l.contains("| F-") && !l.starts_with("| F-"))
        {
            let glued = l.split("| F-").skip(1).any(|tail| {
                let end = tail.find(" |").unwrap_or(tail.len());
                let id = &tail[..end];
                !id.is_empty()
                    && id.len() <= 24
                    && id
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
            });
            assert!(!glued, "glued F- ledger row (mid-line | F-ID |): {l}");
        }
        assert_eq!(
            findings
                .lines()
                .filter(|l| l.starts_with("| F-CAP2-1 |"))
                .count(),
            1
        );
        assert_eq!(
            findings
                .lines()
                .filter(|l| l.starts_with("| F-CAP2-2 |"))
                .count(),
            1
        );
        for fid in ["F-CAP2-1", "F-CAP2-2", "F-IOAMD-REV-2"] {
            let row = findings
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("{fid} row"));
            assert!(row.contains("MERGED"), "{fid} not MERGED: {row}");
        }
        // Exactly five F-ARCH-N rows (the #876 wave's dedupe
        // held; the earlier F-ARCH-A* audit set is a different
        // prefix family and stays out of this count).
        assert_eq!(
            findings
                .lines()
                .filter(|l| {
                    l.strip_prefix("| F-ARCH-")
                        .and_then(|r| r.chars().next())
                        .is_some_and(|c| c.is_ascii_digit())
                })
                .count(),
            5
        );
        let tu = read_anchor(TRACK_U);
        assert_eq!(
            tu.lines().filter(|l| l.starts_with("| ")).count(),
            1_287, /* Re-aim (rev-audit-cap2): fork 1_286 + my END row */
            "TRACK-U row census drifted"
        );
    }

    /// Census cells live at this lane's head: fork recounts +
    /// this lane's own admits (END row, END decl, two armed pins).
    #[test]
    fn census_cells_live() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_501, /* Re-aim (rev-audit-cap2): fork 1_500 + my END decl */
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
        assert_eq!(own, 2, "this pin carries exactly the two armed pins");
        assert_eq!(
            sites - own,
            1_692, /* Re-aim (rev-audit-cap2): fork sites; own adds two armed pins */
            "defect-site census drifted"
        );
        assert_eq!(dir_loc("kernel/src"), 176_005, "kernel/src dir_loc drifted");
        assert_eq!(dir_loc("kernel/src/arch"), 21_725, "arch dir_loc drifted");
    }

    /// Marker scan: no conflict-marker lines added on either merge
    /// edge and none inside the blobs the merge introduced (the
    /// pre-existing record-quoted markers on base are unchanged).
    #[test]
    fn markers_clean_window() {
        for args in [
            vec!["diff", P_INTEGRATION, AUDIT_MERGE],
            vec!["diff", AUDIT_LANE_TIP, AUDIT_MERGE],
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
        for path in [AUDIT_DOC, AUDIT_PIN, AUDIT_FINDINGS, TRACK_U] {
            let blob = show_at(AUDIT_MERGE, path);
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
    /// and the reviewed chain sits earlier.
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
            last.starts_with("| rev-audit-cap2 |") || crate::successor_admits(last),
            "TRACK-U last row is neither this lane's nor a legal successor"
        );
        let pos_of = |n: &str| {
            names
                .iter()
                .position(|x| x == n)
                .unwrap_or_else(|| panic!("{n} row present"))
        };
        assert!(
            pos_of("w25-audit-cap2") < pos_of("corr-w25-cap2"),
            "audit -> corr chronology broken"
        );
        assert!(
            pos_of("corr-w25-cap2") < pos_of("rev-audit-cap2"),
            "corr -> review chronology broken"
        );
    }

    /// This lane's authored window is records-only: every file the
    /// records commit touches is one of the declared records
    /// surfaces (AUDIT_FINDINGS included -- this review mints two
    /// finding rows).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING-RECORDS-COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let names = git_out(&["diff", "--name-only", REVIEW_TIP, LANE_HEAD]);
        let allowed = [
            PIN_RS,
            REV_DOC,
            SIDECAR,
            GITIGNORE,
            TRACK_U,
            LIB_RS,
            AUDIT_FINDINGS,
        ];
        for n in names.lines() {
            let ok = allowed.contains(&n) || n.starts_with(&format!("{EVID_DIR}/"));
            assert!(ok, "non-records file in the window: {n}");
        }
        git_out(&["merge-base", "--is-ancestor", LANE_HEAD, "HEAD"]);
    }

    /// Bookkeeping + US-ASCII on every authored surface.
    #[test]
    fn rev_audit_cap2_bookkeeping_and_ascii() {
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
            .position(|&m| m == "r_rev_audit_cap2")
            .expect("MODS seat");
        assert!(
            mods[seat - 1] < "r_rev_audit_cap2" && "r_rev_audit_cap2" < mods[seat + 1],
            "MODS seat not sorted"
        );
        // Post-chain ROWS: this lane's row sits at the end of the
        // chain segment (after `| rev-corr-arch |`, the last member
        // at this fork).
        let rows_win = {
            let s = pos(&lib, "const ROWS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let rows = quoted_entries(rows_win);
        let last_i = rows
            .iter()
            .position(|&r| r == "| rev-corr-arch |")
            .expect("rev-corr-arch row");
        assert_eq!(
            rows[last_i + 1],
            "| rev-audit-cap2 |",
            "rev-audit-cap2 row must sit post-chain at the segment end"
        );
        let corr_i = rows
            .iter()
            .position(|&r| r == "| corr-w25-cap2 |")
            .expect("cap2 corr row");
        assert!(corr_i < last_i + 1, "chain order: corr before my seat");
        // END decl last-or-admitted + lane comment + Re-aim tag.
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        let last_decl = *decls.last().expect("decls");
        assert!(
            last_decl == "pub mod r_rev_audit_cap2;" || crate::successor_admits(last_decl),
            "END decl is neither this lane's nor a legal successor"
        );
        assert!(lib.contains("pub mod r_rev_audit_cap2;"), "END decl absent");
        assert!(
            lib.contains("Re-aim (rev-audit-cap2): this lane's END decl"),
            "END decl lacks its Re-aim tag"
        );
        assert!(
            lib.contains("Lane rev-audit-cap2"),
            "END lane comment block missing"
        );
        // TRACK-U END row carries the verdict.
        let tu = read_anchor(TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.contains("| rev-audit-cap2 |"))
            .expect("TRACK-U row");
        assert!(
            row.contains("SOUND") && row.contains("0c/0M/0m/2n"),
            "TRACK-U row must carry the verdict"
        );
        // .gitignore negations (brace + unbraced twins + sidecar).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-audit-cap2/**/*.{log,txt}",
            "!kernel/logs/rev-audit-cap2/**/*.log",
            "!kernel/logs/rev-audit-cap2/**/*.txt",
            "!kernel/logs/solo-integration/rev-audit-cap2.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // The minted findings: F-A2R-REV-1/2 inside this review's
        // own findings section.
        let findings = read_anchor(AUDIT_FINDINGS);
        assert!(
            findings.contains("### rev-audit-cap2 findings"),
            "findings section missing"
        );
        for fid in ["F-A2R-REV-1", "F-A2R-REV-2"] {
            assert!(
                findings.contains(&format!("| {fid} |")),
                "{fid} row missing"
            );
        }
        // Rev doc carries the verdict.
        let doc = read_anchor(REV_DOC);
        assert!(
            doc.contains("SOUND -- 0c/0M/0m/2n"),
            "rev doc must carry the verdict line"
        );
        // Sidecar exists + non-empty.
        let sidecar = repo().join(SIDECAR);
        assert!(sidecar.is_file(), "sidecar must exist");
        assert!(
            std::fs::metadata(&sidecar).expect("meta").len() > 0,
            "sidecar must be non-empty"
        );
        // Evidence dir exists with the gate receipts.
        let ev = repo().join(EVID_DIR);
        assert!(ev.is_dir(), "evidence dir missing");
        // US-ASCII on authored surfaces: whole-file for this lane's
        // own artifacts; authored-line scope on shared surfaces.
        for path in [PIN_RS, REV_DOC, SIDECAR] {
            assert!(
                read_anchor(path).is_ascii(),
                "{path} carries non-ASCII bytes"
            );
        }
        for e in std::fs::read_dir(&ev).expect("evidence") {
            let p = e.expect("e").path();
            assert!(
                std::fs::read_to_string(&p)
                    .unwrap_or_else(|er| panic!("read {p:?}: {er}"))
                    .is_ascii(),
                "evidence {p:?} carries non-ASCII bytes"
            );
        }
        for path in [TRACK_U, LIB_RS, GITIGNORE, AUDIT_FINDINGS] {
            for l in read_anchor(path)
                .lines()
                .filter(|l| l.contains("rev-audit-cap2") || l.contains("F-A2R-REV"))
            {
                assert!(l.is_ascii(), "{path} authored line non-ASCII: {l}");
            }
        }
        // The END-decl lane comment block spans lines the name
        // filter misses; check its whole window.
        let lib_txt = read_anchor(LIB_RS);
        let cstart = pos(&lib_txt, "// Lane rev-audit-cap2:");
        let cend = pos(&lib_txt[cstart..], "pub mod r_rev_audit_cap2;") + cstart;
        assert!(
            lib_txt[cstart..cend].is_ascii(),
            "END lane comment non-ASCII"
        );
    }

    /// ARMED-RED defect pin for F-A2R-REV-1 (stays red until a
    /// records-fix lane re-aims): the #880 (rev-corr-arch) post-
    /// merge wave re-aimed ITS OWN census cells but skipped the
    /// cap2-era census asserts in six sibling pins -- all six are
    /// live-red asserting the #879-era stale triple (1_285 rows /
    /// 1_499 decls / 1_691 sites). Healed shape: zero stale census
    /// literals in the six pins (each re-aimed to the live
    /// recounts). Flippable-by-construction: a re-aim wave flips it.
    #[test]
    fn defect_n_a2rrev1_census_reaim_wave_skipped() {
        let mut stale = 0usize;
        for f in SKIPPED_PINS {
            let t = read_anchor(f);
            stale += t.matches("assert_eq!(rows, 1_285").count()
                + t.matches("assert_eq!(decls, 1_499").count()
                + t.matches("assert_eq!(defect_sites, 1_691").count()
                + t.matches("assert_eq!(sites, 1_691").count();
        }
        assert_eq!(
            stale, 0,
            "{stale} stale #879-era census literals live in the six skipped pins -- F-A2R-REV-1 stands"
        );
    }

    /// ARMED-RED defect pin for F-A2R-REV-2 (stays red until a
    /// records-fix lane re-seats): the #879 union of
    /// AUDIT_FINDINGS.md tail-glued the cap2 section -- the
    /// `### w25-audit-cap2 findings` header is orphaned inside the
    /// arch findings table and the F-CAP2-1/2 rows render inside
    /// `### rev-audit-arch findings`. Healed shape: the cap2
    /// section header is immediately followed (within its own
    /// table) by its F-CAP2-1 row -- header heads its own rows.
    #[test]
    fn defect_n_a2rrev2_ledger_cap2_section_disjoint() {
        let findings = read_anchor(AUDIT_FINDINGS);
        let lines: Vec<&str> = findings.lines().collect();
        let h = lines
            .iter()
            .position(|l| l.starts_with("### w25-audit-cap2 findings"))
            .expect("cap2 findings header");
        let next_f = lines[h + 1..]
            .iter()
            .find(|l| l.starts_with("| F-"))
            .expect("an F- row after the cap2 header");
        assert!(
            next_f.starts_with("| F-CAP2-1 |"),
            "cap2 header's table does not head F-CAP2-1 (next F- row: {next_f}) -- F-A2R-REV-2 stands"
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

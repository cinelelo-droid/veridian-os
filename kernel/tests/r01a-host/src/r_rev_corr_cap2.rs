//! `rev-corr-cap2` -- RECORD-ONLY hostile re-verification of the
//! `corr-w25-cap2` merge `1f154357b` (PR #879) into
//! `wave1-integration`.
//!
//! Merge under review: the PR #879 graft -- parents `21b33d7a9`
//! (the integration tip, the post-#877/#878 chain) and `e0b0fc662`
//! (the corr lane's tip); merge-base `36f352764` = the
//! w25-audit-cap2 merge (PR #876), the corr lane's pinned fork --
//! a proper ancestor of P1, so the union is a real three-way.
//! Reviewed at fused tip `c7c29dac9` (the rev-audit-cap2 merge,
//! PR #881 -- two records-only landings, #880+#881, on top of the
//! reviewed graft; heals stay LIVE).
//!
//! Scope of the corrective under review: heal the two findings
//! `w25-audit-cap2` minted (verdict 0c/1M/0m/1n):
//! - F-CAP2-1 (M): the persisted narrowed bound was keyed at the
//!   named page while the demotion it records is leaf-scoped, so
//!   a sub-extent unmap+map re-widened inside the demoted leaf.
//!   Healed: `SharedNarrowBound.leaf_pages` extent field +
//!   extent-keyed `narrow_bound_record(owner, gpa, leaf_pages,
//!   flags)` + per-demoted-leaf extent records with a fresh-count
//!   capacity pre-check + overlap consult in
//!   `sharedframe_effective_bound`/`narrowed_bound_for`.
//! - F-CAP2-2 (n): `cap_owns_phys` untyped arm `p < base +
//!   untyped.size()` wrap-unsafe -> `p.wrapping_sub(base) <
//!   untyped.size()`.
//!
//! VERDICT: REVISE -- 0c/0M/0m/3n.
//! Merge identity byte-clean (two-parent graft; P2->merge = the
//! nine-file corr landing, P1->merge = union on five shared
//! surfaces); both heals byte-real and live; all corr-lane
//! record surfaces present non-empty and byte-identical lane
//! tip -> merge; every claimed number re-derived exact at merge
//! (TRACK-U rows 1_285 / `pub mod` decls 1_499 / defect sites
//! 1_691 / kernel/src 176_005 / arch 21_725 / cap 20_773 /
//! spine 20_492) and fork drift +2/+2/+3 = the #880+#881
//! successor admits; every integrator re-aim honest; host gate
//! green at fork. Union junction line-set == base U lane on all
//! five shared surfaces modulo exactly the three n-class
//! drops/misfiles below (every other drop a sanctioned
//! supersession); zero added conflict markers; `git diff
//! --check` clean.
//!
//! Findings minted (all n-class -- records scars of the diff3
//! union, none touching function):
//! - F-C2R-REV-1 (n): `.gitignore` corr-w25-cap2 block
//!   positionally lost its authored 2-line comment tail
//!   (`# tracked (corr lane; git 2.34.1 needs the` /
//!   `# unbraced twins -- the brace form does not expand).`);
//!   identical-text twins of the neighbouring blocks' closing
//!   comments deduplicated. Negations intact. OPEN.
//! - F-C2R-REV-2 (n): `lib.rs` END-decl comment block for
//!   `r_corr_w25_cap2` positionally lost `// successor_admits
//!   hatch.` -- the sentence truncates mid-word at "carries
//!   the" before the Re-aim tag. OPEN.
//! - F-C2R-REV-3 (n): the two `| F-CAP2-* | ... | corr-w25-cap2
//!   | MERGED |` rows were relocated out of
//!   `### w25-audit-cap2 findings` to file-end under
//!   `### rev-audit-arch findings`; the cap2 section header
//!   orphaned above the F-ARCH rows. Rows byte-identical.
//!   Independently sighted as F-A2R-REV-2 and already cured by
//!   the #881 integrator landing -- minted MERGED-at-mint; the
//!   defect pin below asserts the FIXED state and executes
//!   GREEN at this lane's head.
//!
//! Each finding carries an armed `defect_n_c2rrev*` pin
//! asserting the FIXED state (red until healed; F-C2R-REV-3's
//! already green via the landed cure).
//!
//! This pin is US-ASCII + rustfmt-clean.
#![allow(clippy::all)]

#[cfg(test)]
mod r_rev_corr_cap2 {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// The graft under review (PR #879).
    const CORR_MERGE: &str = "1f154357ba07dfe0981398e56300174572acefce";
    /// First parent: the integration tip at merge time.
    const FIRST_PARENT: &str = "21b33d7a9acf3c1c43fcfa2608fb3c416c38a99a";
    /// Second parent: the corr-w25-cap2 lane tip.
    const LANE_TIP: &str = "e0b0fc6620b238901a3054f1adb539a4c1aa1d28";
    /// Merge-base: the w25-audit-cap2 merge (PR #876) -- the
    /// lane's pinned fork, a proper ancestor of P1.
    const MERGE_BASE: &str = "36f3527649725ae527f5c763b9a70a3ef771387b";
    /// This lane's fork: the rev-audit-cap2 merge (PR #881) --
    /// two records-only landings on top of the reviewed graft.
    const REVIEW_TIP: &str = "c7c29dac9cce6f394798429ad782302931586b02";
    /// This lane's records commit; the window diff below is
    /// REVIEW_TIP..LANE_HEAD so later base drift stays outside.
    const LANE_HEAD: &str = "4b32f9ba04a98d3b736cb1635d0715063c8073d7";

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const AUDIT_CAP2_PIN: &str = "kernel/tests/r01a-host/src/r_audit_cap2.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_cap2.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_CAP2.md";
    const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-cap2.cmd.txt";
    const CORR_EVID_DIR: &str = "kernel/logs/corr-w25-cap2";
    const REV_PLATFORM_PIN: &str = "kernel/tests/r01a-host/src/r_rev_corr_platform.rs";
    const AUDIT_CAP2_DOC: &str = "docs/tracku/AUDIT_CAP2.md";
    const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_cap2.rs";
    const REV_DOC: &str = "docs/tracku/reviews/rev-corr-cap2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-cap2.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-cap2";

    /// The literal the defect-site census counts; assembled so
    /// this pin file contributes only its three real defect fns.
    const DEFECT_NEEDLE: &str = concat!("fn defect", "_");

    /// Shared junction surfaces the merge union-resolved.
    const SHARED_FILES: [&str; 5] = [GITIGNORE, TRACK_U, AUDIT_FINDINGS, LIB_RS, AUDIT_CAP2_PIN];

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

    /// `git_out` without the success assert -- for commands whose
    /// findings are carried by a non-zero exit (`diff --check`).
    fn git_out_raw(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo())
            .output()
            .expect("git spawn");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn show_at(rev: &str, path: &str) -> String {
        git_out(&["show", &format!("{rev}:{path}")])
    }

    fn exists_at(rev: &str, path: &str) -> bool {
        Command::new("git")
            .args(["cat-file", "-e", &format!("{rev}:{path}")])
            .current_dir(repo())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn is_ancestor(a: &str, b: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", a, b])
            .current_dir(repo())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn names_changed(a: &str, b: &str) -> BTreeSet<String> {
        git_out(&["diff", "--name-only", a, b])
            .lines()
            .map(|l| l.to_string())
            .collect()
    }

    fn line_set(text: &str) -> BTreeSet<String> {
        text.lines().map(|l| l.to_string()).collect()
    }

    /// Lines present in `a`'s blob of `path` but absent from
    /// `b`'s -- a line-SET diff, blind to positional moves of
    /// identical-text twins (those need the block-window pins).
    fn dropped_lines(a: &str, b: &str, path: &str) -> Vec<String> {
        let sb = line_set(&show_at(b, path));
        line_set(&show_at(a, path))
            .into_iter()
            .filter(|l| !sb.contains(l))
            .collect()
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

    /// TRACK-U `| ` ledger rows at a revision.
    fn rows_at(rev: &str) -> usize {
        show_at(rev, TRACK_U)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count()
    }

    /// `pub mod ` decls in lib.rs at a revision.
    fn decls_at(rev: &str) -> usize {
        show_at(rev, LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count()
    }

    /// Defect-site census over the top-level r01a-host pin files
    /// at a revision (textual references included -- the recipe
    /// counts every match).
    fn site_count_at(rev: &str) -> usize {
        let names = git_out(&["ls-tree", "--name-only", rev, "kernel/tests/r01a-host/src/"]);
        let mut n = 0usize;
        for name in names.lines().filter(|n| n.ends_with(".rs")) {
            n += show_at(rev, name).matches(DEFECT_NEEDLE).count();
        }
        n
    }

    fn site_count_live() -> usize {
        let mut n = 0usize;
        for e in std::fs::read_dir(repo().join("kernel/tests/r01a-host/src")).expect("src dir") {
            let p = e.expect("e").path();
            if p.extension().and_then(|s| s.to_str()) == Some("rs") {
                n += std::fs::read_to_string(&p)
                    .expect("pin")
                    .matches(DEFECT_NEEDLE)
                    .count();
            }
        }
        n
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing {needle}"))
    }

    /// 0-based index of the line containing `needle`.
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("missing {needle}"))
    }

    /// Text from `start_marker` to the next occurrence of
    /// `end_marker` (or EOF).
    fn region<'a>(text: &'a str, start_marker: &str, end_marker: &str) -> &'a str {
        let s = pos(text, start_marker);
        let rest = &text[s..];
        match rest[1..].find(end_marker).map(|i| i + 1) {
            Some(i) => &rest[..i],
            None => rest,
        }
    }

    /// The ledger also carries `| F-* | P1 |`-style audit tables
    /// that legitimately open with `| F-` but are not findings.
    fn frow_shape(seg: &str) -> bool {
        let Some(e) = seg.find(" |") else {
            return false;
        };
        let id = &seg[..e];
        let rest = seg[e + 2..].trim_start();
        !id.is_empty()
            && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && ["c ", "M ", "m ", "n ", "nn ", "cc ", "Cc "]
                .iter()
                .any(|s| rest.starts_with(s))
    }

    /// glued-row detector: a severity-shaped row-start anywhere
    /// (column zero or mid-line). Compared against the column-zero
    /// count -- a surplus means two rows share one physical line.
    fn frow_starts(text: &str) -> usize {
        text.match_indices("| F-")
            .filter(|(i, _)| frow_shape(&text[i + 4..(i + 44).min(text.len())]))
            .count()
    }

    /// Column-zero severity-shaped row count.
    fn frow_rows(text: &str) -> usize {
        text.lines()
            .filter(|l| l.starts_with("| F-") && frow_shape(&l[4..l.len().min(44)]))
            .count()
    }

    /// The merge graft: two parents in declared order, the stated
    /// merge-base, the reviewed merge a proper ancestor of this
    /// lane's fork, and the between-window (merge -> fork)
    /// touching zero non-record files -- the #880/#881 records-only
    /// landings only.
    #[test]
    fn merge_identity_and_drift() {
        let line = git_out(&["rev-list", "--parents", "-n", "1", CORR_MERGE]);
        let f: Vec<&str> = line.split_whitespace().collect();
        assert_eq!(f[0], CORR_MERGE);
        assert_eq!(f[1], FIRST_PARENT, "first parent drifted");
        assert_eq!(f[2], LANE_TIP, "second parent drifted");
        assert_eq!(f.len(), 3, "not a two-parent graft");
        assert_eq!(
            git_out(&["merge-base", FIRST_PARENT, LANE_TIP]).trim(),
            MERGE_BASE,
            "merge-base drifted"
        );
        assert!(
            is_ancestor(MERGE_BASE, FIRST_PARENT),
            "base not ancestor of P1"
        );
        assert!(is_ancestor(MERGE_BASE, LANE_TIP), "base not ancestor of P2");
        assert!(
            is_ancestor(CORR_MERGE, REVIEW_TIP),
            "reviewed merge not ancestor of fork"
        );
        assert!(
            is_ancestor(FIRST_PARENT, CORR_MERGE) && is_ancestor(LANE_TIP, CORR_MERGE),
            "graft parents not ancestors of the merge"
        );
        // The between-window is exactly the two records-only
        // landings (rev-corr-arch #880 + rev-audit-cap2 #881):
        // zero kernel/src or other non-record bytes.
        for n in names_changed(CORR_MERGE, REVIEW_TIP) {
            assert!(
                n.starts_with("kernel/tests/r01a-host")
                    || n.starts_with("docs/")
                    || n.starts_with("kernel/logs/")
                    || n == GITIGNORE
                    || n == TRACK_U,
                "merge->fork drift touched a non-record file: {n}"
            );
        }
    }

    /// F-CAP2-1 (M): the heal is byte-real at the merge blob AND
    /// live -- extent field on the persisted bound, extent-keyed
    /// record signature, per-leaf record loop with the fresh-count
    /// capacity pre-check, overlap consult in both readers, and the
    /// pre-heal page-keyed forms gone file-wide.
    #[test]
    fn heal_f_cap2_1_byte_real() {
        for (tag, text) in [
            ("merge", show_at(CORR_MERGE, SPACE_RS)),
            ("live", read_anchor(SPACE_RS)),
        ] {
            assert!(
                text.contains("pub leaf_pages: u32"),
                "no leaf_pages extent field at {tag}"
            );
            assert!(
                text.contains("gpa.wrapping_sub(b.gpa) < b.leaf_pages as u64 * 4096"),
                "narrowed_bound_for overlap consult missing at {tag}"
            );
            assert!(
                text.contains("b.gpa.wrapping_sub(gpa) < leaf_pages * 4096"),
                "effective_bound in-extent arm missing at {tag}"
            );
            assert!(
                text.contains("|| gpa.wrapping_sub(b.gpa) < b.leaf_pages as u64 * 4096"),
                "effective_bound bound-overlap arm missing at {tag}"
            );
            assert!(
                text.contains("self.narrow_bound_record(owner, g, l, word)"),
                "per-leaf extent record call missing at {tag}"
            );
            assert!(
                text.contains("fresh > free"),
                "fresh-count capacity pre-check missing at {tag}"
            );
            // Pre-heal page-keyed forms gone.
            assert!(
                !text.contains("narrow_bound_record(sf_cap.object_handle(), gpa_base, new_flags)"),
                "page-keyed record literal survives at {tag}"
            );
            assert!(
                !text.contains("b.gpa > gpa && b.gpa - gpa < leaf_pages * 4096"),
                "page-keyed consult literal survives at {tag}"
            );
        }
        // The record signature is extent-keyed: `leaf_pages: u32`
        // inside the `fn narrow_bound_record` window.
        let f = read_anchor(SPACE_RS);
        let rec = region(&f, "fn narrow_bound_record", "    fn ");
        assert!(
            rec.contains("leaf_pages: u32"),
            "record signature not extent-keyed"
        );
        assert!(
            rec.contains("b.leaf_pages == leaf_pages"),
            "extent-keyed dedup check missing"
        );
    }

    /// F-CAP2-2 (n): `cap_owns_phys` untyped arm carries the
    /// wrap-safe `wrapping_sub` range predicate at merge and live;
    /// the wrap-unsafe end compare is gone inside the fn window.
    #[test]
    fn heal_f_cap2_2_byte_real() {
        for (tag, text) in [
            ("merge", show_at(CORR_MERGE, SPACE_RS)),
            ("live", read_anchor(SPACE_RS)),
        ] {
            assert!(
                text.contains("p.wrapping_sub(base) < untyped.size()"),
                "wrap-safe predicate missing at {tag}"
            );
            let arm = region(&text, "fn cap_owns_phys", "\n    fn ");
            assert!(
                !arm.contains("p < base + untyped.size()"),
                "wrap-unsafe end compare survives inside cap_owns_phys at {tag}"
            );
        }
    }

    /// Every corr-lane record exists non-empty at the merge: doc
    /// and sidecar byte-identical lane tip -> merge, evidence dir
    /// populated, TRACK-U END row + ledger rows verbatim. The PIN
    /// is the one lane record the merge itself edited -- the
    /// disclosed `Re-aim (integrator, PR #879 merge)` rewrites of
    /// its stale census literals + pair-adjacency admit -- so its
    /// lane->merge line-set drop is pinned to exactly those stale
    /// lines, and every re-aimed literal re-derives at the merge.
    #[test]
    fn corr_lane_records_present() {
        for p in [CORR_DOC, CORR_SIDECAR] {
            assert!(exists_at(CORR_MERGE, p), "{p} missing at merge");
            assert_eq!(
                show_at(CORR_MERGE, p),
                show_at(LANE_TIP, p),
                "{p} drifted lane tip -> merge"
            );
        }
        assert!(exists_at(CORR_MERGE, CORR_PIN), "corr pin missing at merge");
        // The disclosed integrator re-aim: exactly the stale census
        // literals + the strict-adjacency admit are dropped lane->
        // merge; everything else is verbatim.
        let lane_pin = show_at(LANE_TIP, CORR_PIN);
        let merge_pin = show_at(CORR_MERGE, CORR_PIN);
        let dropped = line_set(&lane_pin)
            .difference(&line_set(&merge_pin))
            .cloned()
            .collect::<BTreeSet<_>>();
        for stale in [
            "assert_eq!(rows, 1_283",
            "assert_eq!(decls, 1_497",
            "assert_eq!(sites, 1_690 + mine",
            "assert_eq!(dir_loc(\"kernel/src\"), 175_941",
            "audit_row_idx + 1,",
        ] {
            assert!(
                dropped.iter().any(|l| l.contains(stale)),
                "expected stale line not in lane->merge drop set: {stale}"
            );
        }
        assert!(
            dropped.iter().all(|l| l.contains("1_283")
                || l.contains("1_497")
                || l.contains("1_690")
                || l.contains("175_941")
                || l.contains("Pair-adjacent ROWS")
                || l.contains("audit_row_idx + 1")
                || l.contains("corr row not pair-adjacent")
                || l.trim() == "assert_eq!("
                || l.trim() == "my_row,"
                || l.trim() == ");"),
            "undisclosed lane->merge pin drop: {dropped:?}"
        );
        assert!(
            merge_pin.contains("Re-aim (integrator, PR #879 merge)"),
            "integrator re-aim provenance missing in merged pin"
        );
        for reaimed in [
            "assert_eq!(rows, 1_285",
            "assert_eq!(decls, 1_499",
            "assert_eq!(sites, 1_691 + mine",
            "assert_eq!(dir_loc(\"kernel/src\"), 176_005",
            "my_row == audit_row_idx + 3",
        ] {
            assert!(
                merge_pin.contains(reaimed),
                "re-aimed literal absent at merge: {reaimed}"
            );
        }
        assert!(
            show_at(CORR_MERGE, CORR_PIN).len() > 10_000,
            "corr pin suspiciously small"
        );
        assert!(
            !show_at(CORR_MERGE, CORR_SIDECAR).trim().is_empty(),
            "corr sidecar empty at merge"
        );
        let ev = git_out(&["ls-tree", "-r", "--name-only", CORR_MERGE, CORR_EVID_DIR]);
        assert!(
            ev.lines().count() >= 3,
            "corr evidence dir thin at merge: {ev}"
        );
        // TRACK-U END row byte-identical lane -> merge and present
        // live.
        let lane_row = show_at(LANE_TIP, TRACK_U)
            .lines()
            .find(|l| l.starts_with("| corr-w25-cap2 |"))
            .expect("lane row")
            .to_string();
        for (tag, text) in [
            ("merge", show_at(CORR_MERGE, TRACK_U)),
            ("live", read_anchor(TRACK_U)),
        ] {
            assert!(
                text.lines().any(|l| l == lane_row),
                "corr TRACK-U row not byte-identical at {tag}"
            );
        }
        // .gitignore negations (brace + unbraced twins + sidecar).
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/corr-w25-cap2/**/*.{log,txt}",
            "!kernel/logs/corr-w25-cap2/**/*.log",
            "!kernel/logs/corr-w25-cap2/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-cap2.cmd.txt",
        ] {
            assert!(gi.contains(n), "negation missing live: {n}");
        }
        // Ledger rows `| corr-w25-cap2 | MERGED |` byte-identical
        // to the lane's own flip (set-wise -- F-C2R-REV-3 covers
        // the positional misfile, cured by #881).
        for id in ["| F-CAP2-1 |", "| F-CAP2-2 |"] {
            let lane_text = show_at(LANE_TIP, AUDIT_FINDINGS);
            let live_text = read_anchor(AUDIT_FINDINGS);
            let lane_row = lane_text
                .lines()
                .find(|l| l.starts_with(id))
                .unwrap_or_else(|| panic!("{id} absent at lane tip"));
            let live_row = live_text
                .lines()
                .find(|l| l.starts_with(id))
                .unwrap_or_else(|| panic!("{id} absent live"));
            assert_eq!(lane_row, live_row, "{id} row text drifted");
            assert!(
                live_row.contains("| corr-w25-cap2 | MERGED |"),
                "{id} not stamped MERGED by the corr lane"
            );
        }
        // lib.rs admits byte-present at merge: sorted MODS seat,
        // ROWS row, END decl.
        let lib_m = show_at(CORR_MERGE, LIB_RS);
        for n in [
            "\"r_corr_w25_cap2\"",
            "\"| corr-w25-cap2 |\"",
            "pub mod r_corr_w25_cap2;",
            "/* Re-aim (corr-w25-cap2): this lane's END decl */",
        ] {
            assert!(lib_m.contains(n), "lib.rs admit missing at merge: {n}");
        }
    }

    /// The integrator's post-merge edits are honest: every claimed
    /// census cell re-derives exact at the merge, the
    /// pair-adjacency admit allows the arch-chain interleaving
    /// (corr at audit+3), the F-IOAMD-REV-2 row is byte-verbatim,
    /// r_audit_cap2's union-duplicated census asserts are deduped
    /// to exactly one each, and r_rev_corr_platform's END-row
    /// admits name this lane.
    #[test]
    fn integrator_reaims_honest() {
        // Census cells re-derived at the merge blob.
        assert_eq!(rows_at(CORR_MERGE), 1_285, "merge-time TRACK-U rows");
        assert_eq!(decls_at(CORR_MERGE), 1_499, "merge-time pub mod decls");
        assert_eq!(site_count_at(CORR_MERGE), 1_691, "merge-time defect sites");
        // Pair-adjacency admit in the merge's lib.rs: the corr row
        // seats audit+3 through the arch-chain interleaving.
        let lib_m = show_at(CORR_MERGE, LIB_RS);
        let ai = line_idx(&lib_m, "\"| w25-audit-cap2 |\"");
        let rows: Vec<&str> = lib_m.lines().skip(ai).take(4).collect();
        assert!(
            rows[1].contains("\"| corr-w25-arch |\"")
                && rows[2].contains("\"| rev-audit-arch |\"")
                && rows[3].contains("\"| corr-w25-cap2 |\""),
            "pair-adjacency seat broken: {rows:?}"
        );
        // F-IOAMD-REV-2 row byte-identical P1 -> merge -> live.
        for id in ["| F-IOAMD-REV-2 |"] {
            let p1_text = show_at(FIRST_PARENT, AUDIT_FINDINGS);
            let p1 = p1_text
                .lines()
                .find(|l| l.starts_with(id))
                .unwrap_or_else(|| panic!("{id} absent at P1"));
            for (tag, text) in [
                ("merge", show_at(CORR_MERGE, AUDIT_FINDINGS)),
                ("live", read_anchor(AUDIT_FINDINGS)),
            ] {
                let t = text
                    .lines()
                    .find(|l| l.starts_with(id))
                    .unwrap_or_else(|| panic!("{id} absent at {tag}"));
                assert_eq!(p1, t, "{id} not verbatim at {tag}");
            }
        }
        // r_audit_cap2 census asserts deduped to exactly one each
        // and re-aimed to merge truth.
        let ac = show_at(CORR_MERGE, AUDIT_CAP2_PIN);
        for want in [
            "assert_eq!(rows, 1_285",
            "assert_eq!(decls, 1_499",
            "assert_eq!(defect_sites, 1_691",
            "assert_eq!(src, 176_005",
            "assert_eq!(cap, 20_773",
            "assert_eq!(spine, 20_492",
        ] {
            assert_eq!(
                ac.matches(want).count(),
                1,
                "census assert not deduped to one re-aimed copy: {want}"
            );
        }
        // END-row admits in r_rev_corr_platform name this lane and
        // the interleaved rev-audit-arch row.
        let rp = show_at(CORR_MERGE, REV_PLATFORM_PIN);
        assert!(
            rp.contains("corr-w25-cap2"),
            "END admit lacks corr-w25-cap2"
        );
        assert!(
            rp.contains("rev-audit-arch"),
            "END admit lacks rev-audit-arch"
        );
        // The corrective addendum landed in AUDIT_CAP2.md.
        let doc = show_at(CORR_MERGE, AUDIT_CAP2_DOC);
        assert!(
            doc.contains("Corrective addendum (corr-w25-cap2)"),
            "audit doc addendum missing at merge"
        );
    }

    /// Union junction audit over the five shared surfaces: every
    /// lane-side line-set drop is the disclosed sanitized set
    /// (stale superseded literals), every P1-side drop is a
    /// sanctioned supersession, and the only positionally lost
    /// authored lines are the two F-C2R-REV-1/2 comment drops the
    /// defect pins charge.
    #[test]
    fn union_junctions_line_sets() {
        // .gitignore: set-diff blind both ways -- the eaten comment
        // twins exist elsewhere in the file. The positional loss
        // is proven here (lane head block carries the tail, merge
        // block truncates) and charged by defect_n_c2rrev1.
        let block = |rev: &str| {
            let t = show_at(rev, GITIGNORE);
            let s = pos(&t, "# corr-w25-cap2: lane evidence + sidecar must stay");
            let e = pos(
                &t[s..],
                "!kernel/logs/solo-integration/corr-w25-cap2.cmd.txt",
            ) + s;
            t[s..e].to_string()
        };
        assert!(block(LANE_TIP).contains("# tracked (corr lane; git 2.34.1 needs the"));
        assert!(block(LANE_TIP).contains("# unbraced twins -- the brace form does not expand)."));
        assert!(!block(CORR_MERGE).contains("# tracked (corr lane; git 2.34.1 needs the"));
        assert!(!block(CORR_MERGE).contains("# unbraced twins -- the brace form does not expand)."));
        assert!(dropped_lines(LANE_TIP, CORR_MERGE, GITIGNORE).is_empty());
        assert!(dropped_lines(FIRST_PARENT, CORR_MERGE, GITIGNORE).is_empty());
        // TRACK-U: the only lane-side drop is the stale
        // w25-audit-arch row superseded by P1's re-aimed one.
        let drops = dropped_lines(LANE_TIP, CORR_MERGE, TRACK_U);
        assert!(
            drops.iter().all(|l| l.starts_with("| w25-audit-arch |")),
            "unexpected TRACK-U lane drops: {drops:?}"
        );
        assert!(dropped_lines(FIRST_PARENT, CORR_MERGE, TRACK_U).is_empty());
        // AUDIT_FINDINGS: lane-side drops are exactly the five
        // stale F-ARCH OPEN rows (superseded by MERGED stamps);
        // P1-side drops are exactly the two stale F-CAP2 OPEN rows.
        let drops = dropped_lines(LANE_TIP, CORR_MERGE, AUDIT_FINDINGS);
        assert_eq!(drops.len(), 5, "unexpected findings lane drops: {drops:?}");
        assert!(drops
            .iter()
            .all(|l| l.starts_with("| F-ARCH-") && l.contains("| fix lane pending | OPEN |")));
        let drops = dropped_lines(FIRST_PARENT, CORR_MERGE, AUDIT_FINDINGS);
        assert_eq!(drops.len(), 2, "unexpected findings P1 drops: {drops:?}");
        assert!(drops
            .iter()
            .all(|l| l.starts_with("| F-CAP2-") && l.contains("| fix lane pending | OPEN |")));
        // lib.rs: set-diff clean both ways; the positional hatch
        // loss is proven + charged by defect_n_c2rrev2.
        let decl_block = |rev: &str| {
            let t = show_at(rev, LIB_RS);
            let d = pos(&t, "pub mod r_corr_w25_cap2;");
            let s = pos(
                &t,
                "// +1 END row | corr-w25-cap2 | pair-adjacent to the audit row.",
            );
            t[s..d].to_string()
        };
        assert!(decl_block(LANE_TIP).contains("successor_admits hatch."));
        assert!(!decl_block(CORR_MERGE).contains("successor_admits hatch."));
        assert!(dropped_lines(LANE_TIP, CORR_MERGE, LIB_RS).is_empty());
        assert!(dropped_lines(FIRST_PARENT, CORR_MERGE, LIB_RS).is_empty());
        // r_audit_cap2: lane-side drops are the four stale census
        // literals superseded by the integrator recount; P1-side
        // drops are the nine stale pre-heal/census literals the
        // re-aim wave retired.
        let drops = dropped_lines(LANE_TIP, CORR_MERGE, AUDIT_CAP2_PIN);
        assert_eq!(drops.len(), 4, "unexpected cap2-pin lane drops: {drops:?}");
        assert!(drops.iter().all(|l| {
            ["1_283", "1_497", "1_690", "175_941"]
                .iter()
                .any(|v| l.contains(v))
        }));
        let drops = dropped_lines(FIRST_PARENT, CORR_MERGE, AUDIT_CAP2_PIN);
        assert_eq!(drops.len(), 9, "unexpected cap2-pin P1 drops: {drops:?}");
        assert!(drops.iter().all(|l| {
            [
                "20_377",
                "20_658",
                "1_284",
                "1_498",
                "175_890",
                "narrow_bound_record(sf_cap",
                "b.gpa - gpa <",
                "p < base + untyped.size()",
                "F-CAP2-2:",
            ]
            .iter()
            .any(|v| l.contains(v))
        }));
    }

    /// Every `| F-` finding row in the merged ledger is a
    /// standalone physical line -- the diff3 tail-glue never glued
    /// a row mid-line (368 rows at merge, every `| F-` row-start
    /// sits at column zero).
    #[test]
    fn ledger_rows_standalone() {
        let af = show_at(CORR_MERGE, AUDIT_FINDINGS);
        let rows = af.lines().filter(|l| l.starts_with("| F-")).count();
        assert_eq!(rows, 368, "| F- row census drifted at merge");
        assert_eq!(
            frow_starts(&af),
            frow_rows(&af),
            "a severity-shaped `| F-` row-start sits mid-line (glued) at merge"
        );
        // And live -- recount rather than trust.
        let live = read_anchor(AUDIT_FINDINGS);
        assert_eq!(
            frow_starts(&live),
            frow_rows(&live),
            "a severity-shaped `| F-` row-start sits mid-line (glued) live"
        );
    }

    /// TRACK-U `| ` row census re-derived at merge = 1_285, the
    /// END chain is chronological (audit -> corr -> rev -> corr
    /// -> rev), and the merge added zero conflict markers or
    /// whitespace errors on any junction.
    #[test]
    fn tracku_rows_and_markers() {
        assert_eq!(rows_at(CORR_MERGE), 1_285);
        for marker in ["<<<<<<<", ">>>>>>>", "|||||||"] {
            for f in SHARED_FILES {
                for (tag, text) in [
                    ("lane", show_at(LANE_TIP, f)),
                    ("merge", show_at(CORR_MERGE, f)),
                ] {
                    // Real diff3 markers start the line; backtick-
                    // quoted literals inside prose rows are the
                    // ledger's own documented findings.
                    assert!(
                        !text.lines().any(|l| l.starts_with(marker)),
                        "column-zero conflict marker {marker} in {f} at {tag}"
                    );
                }
            }
        }
        // `git diff --check` on both junctions: the only flagged
        // paths are the corr lane's own evidence receipts --
        // verbatim pasted artifacts whose trailing whitespace is a
        // faithful copy of the captured output, not a scar (the
        // same sanctioned class the merge-audit lanes screen as
        // carrier-log tails). Zero flags outside kernel/logs/.
        for (tag, base) in [("P1", FIRST_PARENT), ("lane", LANE_TIP)] {
            let out = git_out_raw(&["diff", "--check", base, CORR_MERGE]);
            // `diff --check` emits `path:line: message.` headers and
            // `+...` echo lines of the offending content.
            for l in out
                .lines()
                .filter(|l| !l.starts_with('+') && l.contains(": "))
            {
                let path = l.split(':').next().unwrap_or("");
                assert!(
                    path.starts_with("kernel/logs/"),
                    "diff --check flag outside evidence receipts ({tag}->merge): {l}"
                );
            }
        }
    }

    /// The audit pin's `defect_cap2_1`/`defect_cap2_2` arms assert
    /// the HEALED state and flip green via real literals -- the
    /// asserted literals exist in the live tree.
    #[test]
    fn armed_pins_flippable_green_real_literals() {
        let ac = show_at(CORR_MERGE, AUDIT_CAP2_PIN);
        for sig in [
            concat!("fn defect", "_cap2_1_narrowed_bound_records_leaf_extent"),
            concat!("fn defect", "_cap2_2_cap_owns_phys_wrap_safe_range"),
        ] {
            assert!(ac.contains(sig), "armed pin {sig} missing at merge");
        }
        // The fns assert via real literals, not constants: every
        // want-needle they name re-derives live.
        let f = read_anchor(SPACE_RS);
        for want in [
            "leaf_pages",
            "gpa.wrapping_sub(b.gpa) < b.leaf_pages as u64 * 4096",
            "p.wrapping_sub(base) < untyped.size()",
        ] {
            assert!(f.contains(want), "defect-pin want {want} fails live");
        }
        // The pins' pre-heal needles are gone (the flip is real).
        for gone in [
            "narrow_bound_record(sf_cap.object_handle(), gpa_base, new_flags)",
            "p < base + untyped.size()",
        ] {
            assert!(!f.contains(gone), "pre-heal literal {gone} still live");
        }
    }

    /// Live census cells: fork recounts + this lane's own admits.
    /// rows = 1_287 (fork) + 1 (this row) + 1 (w25-audit-mm
    /// successor merge #882) = 1_289; decls = 1_501 + 1 + 1 =
    /// 1_503; defect sites = 1_694 (fork) + 5 (audit-mm defect
    /// pins) + 3 = 1_702 -- this pin contributes exactly three
    /// defect-fn occurrences. (Re-aim (integrator, PR #883 merge))
    #[test]
    fn census_cells_live() {
        assert_eq!(rows_at(REVIEW_TIP), 1_287, "fork TRACK-U rows");
        assert_eq!(
            read_anchor(TRACK_U)
                .lines()
                .filter(|l| l.starts_with("| "))
                .count(),
            1_289,
            "live rows = fork + my row + audit-mm successor row"
        );
        assert_eq!(decls_at(REVIEW_TIP), 1_501, "fork pub mod decls");
        assert_eq!(
            read_anchor(LIB_RS)
                .lines()
                .filter(|l| l.starts_with("pub mod "))
                .count(),
            1_503,
            "live decls = fork + my decl + audit-mm successor decl"
        );
        assert_eq!(site_count_at(REVIEW_TIP), 1_694, "fork defect-site census");
        let mine = read_anchor(PIN_RS).matches(DEFECT_NEEDLE).count();
        assert_eq!(mine, 3, "this pin's defect-fn count");
        assert_eq!(
            site_count_live(),
            1_699 + mine,
            "live defect-site census = fork + audit-mm's 5 + my pins"
        );
        assert_eq!(dir_loc("kernel/src"), 176_005, "kernel/src dir_loc live");
        assert_eq!(dir_loc("kernel/src/arch"), 21_725, "arch dir_loc live");
        assert_eq!(dir_loc("kernel/src/cap"), 20_773, "cap dir_loc live");
    }

    /// This lane's window diff is records-only: every file in
    /// REVIEW_TIP..LANE_HEAD is a declared record surface or a
    /// file under this lane's evidence dir.
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let allowed: BTreeSet<String> = [
            PIN_RS,
            REV_DOC,
            SIDECAR,
            GITIGNORE,
            TRACK_U,
            LIB_RS,
            AUDIT_FINDINGS,
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        for n in names_changed(REVIEW_TIP, LANE_HEAD) {
            assert!(
                allowed.contains(&n) || n.starts_with(&format!("{EVID_DIR}/")),
                "window diff touched a non-record file: {n}"
            );
        }
    }

    /// This lane's own bookkeeping: the TRACK-U `| rev-corr-cap2 |`
    /// END row (post-chain after `| rev-audit-cap2 |`), the sorted
    /// MODS seat, the post-chain ROWS seat, the END decl + Re-aim
    /// tag + `successor_admits hatch.` comment, the .gitignore
    /// negations, the review doc, the sidecar, the evidence dir,
    /// and the minted ledger section with its three rows.
    #[test]
    fn rev_corr_bookkeeping() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        // TRACK-U: last `| ` row is this lane's, seated at END.
        let tu = read_anchor(TRACK_U);
        let last = tu.lines().rfind(|l| l.starts_with("| ")).expect("no rows");
        assert!(
            last.starts_with("| rev-corr-cap2 |"),
            "my row not at TRACK-U END: {last}"
        );
        assert!(last.is_ascii(), "my TRACK-U row non-ASCII");
        assert!(last.contains("REVISE"), "my row lacks the verdict");
        assert!(
            tu.lines().any(|l| l.starts_with("| corr-w25-cap2 |")),
            "corr row missing"
        );
        // lib.rs admits.
        let lib = read_anchor(LIB_RS);
        let mods_win = {
            let s = pos(&lib, "const MODS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let (i_arch, i_mine, i_next) = (
            pos(&mods_win, "\"r_rev_corr_arch\""),
            pos(&mods_win, "\"r_rev_corr_cap2\""),
            pos(&mods_win, "\"r_rev_corr_cap_lifecycle_rev\""),
        );
        assert!(
            i_arch < i_mine && i_mine < i_next,
            "sorted MODS seat broken: {i_arch} < {i_mine} < {i_next}"
        );
        let rows_win = {
            let s = pos(&lib, "const ROWS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let (i_ra2, i_myrow, i_capspace) = (
            pos(&rows_win, "\"| rev-audit-cap2 |\""),
            pos(&rows_win, "\"| rev-corr-cap2 |\""),
            pos(&rows_win, "\"| w25-audit-capspace |\""),
        );
        assert!(
            i_ra2 < i_myrow && i_myrow < i_capspace,
            "post-chain ROWS seat broken: {i_ra2} < {i_myrow} < {i_capspace}"
        );
        assert!(lib.contains("pub mod r_rev_corr_cap2;"), "END decl missing");
        let d = pos(&lib, "pub mod r_rev_corr_cap2;");
        let before = &lib[..d];
        let bs = before.rfind("pub mod ").unwrap_or(0);
        let block = &before[bs..];
        assert!(
            block.contains("successor_admits hatch."),
            "my decl comment lacks the hatch"
        );
        assert!(
            block.contains("/* Re-aim (rev-corr-cap2): this lane's END decl */"),
            "my decl lacks the Re-aim tag"
        );
        // .gitignore negations (brace + unbraced twins + sidecar).
        let gi = read_anchor(GITIGNORE);
        for n in [
            "# rev-corr-cap2: lane evidence + sidecar must stay",
            "!kernel/logs/rev-corr-cap2/**/*.{log,txt}",
            "!kernel/logs/rev-corr-cap2/**/*.log",
            "!kernel/logs/rev-corr-cap2/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-cap2.cmd.txt",
        ] {
            assert!(gi.contains(n), "negation missing: {n}");
        }
        // Review doc + sidecar + evidence dir.
        assert!(read_anchor(REV_DOC).len() > 500, "review doc thin");
        assert!(!read_anchor(SIDECAR).trim().is_empty(), "sidecar empty");
        let ev = std::fs::read_dir(repo().join(EVID_DIR)).expect("evidence dir");
        assert!(ev.count() >= 3, "evidence dir thin");
        // Minted ledger section + three rows.
        let af = read_anchor(AUDIT_FINDINGS);
        let sec = region(&af, "### rev-corr-cap2 findings", "\n### ");
        for id in ["| F-C2R-REV-1 |", "| F-C2R-REV-2 |", "| F-C2R-REV-3 |"] {
            assert!(sec.contains(id), "minted row {id} missing");
        }
        for row in af.lines().filter(|l| l.starts_with("| F-C2R-REV-")) {
            assert!(row.is_ascii(), "non-ASCII minted row");
        }
        assert!(
            af.matches("| F-C2R-REV-1 | n |").count() == 1
                && af.matches("| F-C2R-REV-1 | n |").next().is_some(),
            "F-C2R-REV-1 row missing"
        );
    }

    /// Gate evidence receipts exist non-empty under this lane's
    /// evidence dir: suite run, heal literals, union junctions,
    /// census recounts, marker scan, drops receipts.
    #[test]
    fn evidence_receipts_present() {
        for f in [
            "suite.txt",
            "heals-live.txt",
            "union.txt",
            "census.txt",
            "markers.txt",
            "drops.txt",
            "us-ascii.txt",
            "fmt.txt",
        ] {
            let p = repo().join(EVID_DIR).join(f);
            let data = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("evidence {f}: {e}"));
            assert!(!data.trim().is_empty(), "evidence {f} empty");
        }
    }

    /// Every lane-authored surface is US-ASCII.
    #[test]
    fn us_ascii_authored() {
        for (tag, text) in [
            ("pin", read_anchor(PIN_RS)),
            ("doc", read_anchor(REV_DOC)),
            ("sidecar", read_anchor(SIDECAR)),
        ] {
            assert!(text.is_ascii(), "{tag} non-ASCII");
        }
        let tu = read_anchor(TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.starts_with("| rev-corr-cap2 |"))
            .expect("my row");
        assert!(row.is_ascii(), "my TRACK-U row non-ASCII");
        let gi = read_anchor(GITIGNORE);
        let gi_block = region(
            &gi,
            "# rev-corr-cap2:",
            "!kernel/logs/solo-integration/rev-corr-cap2.cmd.txt",
        );
        assert!(gi_block.is_ascii(), "my .gitignore block non-ASCII");
        let lib = read_anchor(LIB_RS);
        let d = pos(&lib, "pub mod r_rev_corr_cap2;");
        let bs = lib[..d]
            .rfind("\n// rev-corr-cap2")
            .map(|i| i + 1)
            .unwrap_or(0);
        assert!(lib[bs..d].is_ascii(), "my decl comment non-ASCII");
        let af = read_anchor(AUDIT_FINDINGS);
        let sec = region(&af, "### rev-corr-cap2 findings", "\n### ");
        assert!(sec.is_ascii(), "my ledger section non-ASCII");
        for e in std::fs::read_dir(repo().join(EVID_DIR)).expect("evidence dir") {
            let p = e.expect("e").path();
            assert!(
                std::fs::read_to_string(&p)
                    .unwrap_or_else(|er| panic!("evidence read: {er}"))
                    .is_ascii(),
                "evidence file non-ASCII: {p:?}"
            );
        }
    }

    /// F-C2R-REV-1 (n), armed: asserts the union-eaten comment
    /// tail is restored inside the corr-w25-cap2 `.gitignore`
    /// block -- red while the merge's drop stands.
    #[test]
    fn defect_n_c2rrev1_gitignore_comment_tail_eaten() {
        let gi = read_anchor(GITIGNORE);
        let s = pos(&gi, "# corr-w25-cap2: lane evidence + sidecar must stay");
        let e = pos(
            &gi[s..],
            "!kernel/logs/solo-integration/corr-w25-cap2.cmd.txt",
        ) + s;
        let block = &gi[s..e];
        assert!(
            block.contains("# tracked (corr lane; git 2.34.1 needs the"),
            "corr-w25-cap2 .gitignore block still lacks the tracked-comment tail -- F-C2R-REV-1 stands"
        );
        assert!(
            block.contains("# unbraced twins -- the brace form does not expand)."),
            "corr-w25-cap2 .gitignore block still lacks the unbraced-twins note -- F-C2R-REV-1 stands"
        );
    }

    /// F-C2R-REV-2 (n), armed: asserts the union-eaten
    /// `// successor_admits hatch.` is restored inside the
    /// `r_corr_w25_cap2` END-decl comment block -- red while the
    /// truncated "carries the" stands.
    #[test]
    fn defect_n_c2rrev2_librs_hatch_comment_eaten() {
        let lib = read_anchor(LIB_RS);
        let s = pos(
            &lib,
            "// +1 END row | corr-w25-cap2 | pair-adjacent to the audit row.",
        );
        let d = pos(&lib, "pub mod r_corr_w25_cap2;");
        let block = &lib[s..d];
        assert!(
            block.contains("successor_admits hatch."),
            "r_corr_w25_cap2 END-decl comment still truncated at \"carries the\" -- F-C2R-REV-2 stands"
        );
    }

    /// F-C2R-REV-3 (n), armed, already cured by the #881
    /// integrator landing (same defect as F-A2R-REV-2,
    /// independently sighted): asserts the F-CAP2-1/2 rows sit
    /// inside their own `### w25-audit-cap2 findings` section --
    /// GREEN at this lane's head via the landed cure.
    #[test]
    fn defect_n_c2rrev3_ledger_rows_misfiled() {
        let af = read_anchor(AUDIT_FINDINGS);
        let sec = region(&af, "### w25-audit-cap2 findings", "\n### ");
        for id in ["| F-CAP2-1 |", "| F-CAP2-2 |"] {
            assert!(
                sec.contains(id),
                "{id} row still outside `### w25-audit-cap2 findings` -- F-C2R-REV-3 stands"
            );
        }
        // And the cap2 section carries a proper table header now.
        assert!(
            sec.contains("| ID | Sev | Finding | Site | Fix lane | Status |"),
            "cap2 section lacks its table header"
        );
    }
}

//! Lane `rev-integrator-union`: the hostile independent
//! verification of the INTEGRATOR's chronological-union merges
//! on wave1/integration, window 0739b3ed7..a4483279b -- the
//! complete w25 tail: all 13 first-parent spine landings
//! (4 feat impls, 4 rev reviews, 4 corr correctives, 1
//! arch-diag) plus the lane-side fuse f55ae10ac. Review doc
//! docs/tracku/reviews/integrator-union.md; sidecar
//! kernel/logs/solo-integration/rev-integrator-union.cmd.txt;
//! evidence kernel/logs/rev-integrator-union/.
//!
//! Re-derivations (all green): every merge's parents +
//! merge-base re-read from the tree; graft integrity (every
//! lane-authored file byte-identical P2->M except each corr
//! merge's own pin -- the documented heal files); zero file
//! drops both directions; the cross-side edit census (files
//! identical at both parents that the merge edited -- all
//! disclosed); zero real diff3 markers on all 14 trees;
//! decl/seat census 1058==1058 with zero dup decls/MODS;
//! END decls chronological by merge order; the loader
//! mega-line arity (one block, base: 3840 + limit: 4096,
//! single real limit field, zero 4088); the tail-4 ROWS
//! triads pair-adjacent; every `heal (integrator)`/`Re-aim`
//! claim verified at the level of its reason (MERGE_BASE
//! re-anchors = the P1 fuse parent; armed literal 4088->4096
//! matches the radix-12 repartition era; the frozen
//! lane-window heal documents the live-window collapse).
//!
//! Findings (all n class -- bytes are honest everywhere):
//!   F-UNION-REV-1: a83d9fa47's "orphan diff3 markers
//!     removed" misdescribes a cosmetic `====`-banner tail
//!     trim on the fspick END-decl comment; no real marker
//!     line existed at either parent.
//!   F-UNION-REV-2: 580f72c15 silently healed a committed
//!     `|||||||` orphan at .gitignore:2443 + dedup'd 4
//!     duplicate MODS -- correct resolutions, zero disclosure
//!     (f934b5f80 repeats the silent dedup).
//!   F-UNION-REV-3: stale provenance comments in healed
//!     pins -- r_corr_w25_mempolicy_home names fuse parent
//!     `a83d9fa47` (const = ecefc4818, the true P1);
//!     r_corr_w25_mempolicy names `b0b3b029c` (const =
//!     ecefc4818).
//!   F-UNION-REV-4: inherited ROWS defects on tip -- six
//!     families' pair-adjacency violated + a duplicate
//!     `| w25-signalfd |` row; all introduced pre-window
//!     and preserved honestly by the reviewed merges.
//!
//! One expected-red `defect_*` pin per finding asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence. ZERO production bytes authored.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::collections::BTreeSet;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_integrator_union.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/integrator-union.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-integrator-union.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-integrator-union";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LOADER_RS: &str = "init/src/loader.rs";
    const GITIGNORE: &str = ".gitignore";
    const SRC_DIR: &str = "kernel/tests/r01a-host/src";

    /// (merge, P1, P2, merge-base) -- the 13 spine landings of
    /// 0739b3ed7..a4483279b in first-parent order.
    const MERGES: [(&str, &str, &str, &str); 13] = [
        (
            "a4483279b2892f745af7f35b7510f95d9d3ac5d9",
            "ecefc481843e3e986e4f112ad6c4f8d63b1d0b71",
            "f55ae10ac",
            "a83d9fa47",
        ),
        (
            "ecefc481843e3e986e4f112ad6c4f8d63b1d0b71",
            "a83d9fa470bfd2d122fe5ee7454380359c998747",
            "cbdf1670b",
            "f934b5f80",
        ),
        (
            "a83d9fa470bfd2d122fe5ee7454380359c998747",
            "cd2f7c133c97fcbe995c4fdf2965bfd9bdde0e65",
            "e5905de29",
            "96630cbde",
        ),
        (
            "cd2f7c133c97fcbe995c4fdf2965bfd9bdde0e65",
            "b8e1c55b3",
            "b474cb2a4",
            "f934b5f80",
        ),
        ("b8e1c55b3", "96630cbde", "d0b5dedd6", "e1adbd4d9"),
        ("96630cbde", "f934b5f80", "56480bc62", "580f72c15"),
        ("f934b5f80", "2324b0e99", "50d3368f6", "44a513b88"),
        ("2324b0e99", "e1adbd4d9", "a2398e387", "e1adbd4d9"),
        ("e1adbd4d9", "580f72c15", "0e079cb97", "580f72c15"),
        ("580f72c15", "be81cae5d", "3b3aa04b3", "0739b3ed7"),
        ("be81cae5d", "44a513b88", "b14612f33", "83a0cd5d7"),
        ("44a513b88", "71d7a79f4", "91aa2920b", "0739b3ed7"),
        ("71d7a79f4", "0739b3ed7", "a963a6e23", "0739b3ed7"),
    ];

    /// Files the merge disclosed editing INSIDE the lane's own
    /// graft window (lane files differing P2->M): each corr
    /// merge re-anchors only its own corr pin.
    fn disclosed_graft_edits(m: &str) -> BTreeSet<&'static str> {
        match m {
            "a4483279b2892f745af7f35b7510f95d9d3ac5d9" => {
                ["kernel/tests/r01a-host/src/r_corr_w25_mempolicy_home.rs"].into()
            }
            "ecefc481843e3e986e4f112ad6c4f8d63b1d0b71" => {
                ["kernel/tests/r01a-host/src/r_corr_w25_process_madvise.rs"].into()
            }
            "a83d9fa470bfd2d122fe5ee7454380359c998747" => {
                ["kernel/tests/r01a-host/src/r_corr_w25_epoll_pwait2.rs"].into()
            }
            "cd2f7c133c97fcbe995c4fdf2965bfd9bdde0e65" => {
                ["kernel/tests/r01a-host/src/r_corr_w25_fspick.rs"].into()
            }
            _ => BTreeSet::new(),
        }
    }

    /// Files identical at BOTH parents that the merge edited
    /// anyway (cross-side edits, outside the lane window).
    /// Every set here is disclosed in the merge message.
    fn disclosed_cross_edits(m: &str) -> BTreeSet<&'static str> {
        match m {
            "a4483279b2892f745af7f35b7510f95d9d3ac5d9" => {
                ["kernel/tests/r01a-host/src/r_corr_w25_mempolicy.rs"].into()
            }
            "ecefc481843e3e986e4f112ad6c4f8d63b1d0b71" => [
                "kernel/tests/r01a-host/src/r_rev_w25_madvise.rs",
                "kernel/tests/r01a-host/src/r_w25_madvise.rs",
            ]
            .into(),
            "cd2f7c133c97fcbe995c4fdf2965bfd9bdde0e65" => {
                ["kernel/tests/r01a-host/src/r_rev_w25_fspick.rs"].into()
            }
            _ => BTreeSet::new(),
        }
    }

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn names(range: &str) -> BTreeSet<String> {
        git(&["diff", "--name-only", range])
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    fn full(sha: &str) -> String {
        git(&["rev-parse", sha]).trim().to_string()
    }

    // === Merge topology ===

    /// Every merge's parents + merge-base re-read from the
    /// tree -- the sampled window is exactly the 13 spine
    /// landings the review table covers.
    #[test]
    fn merge_topology_rederived() {
        for (m, p1, p2, base) in MERGES {
            let m_full = full(m);
            let p1_full = full(p1);
            let p2_full = full(p2);
            assert_eq!(
                git(&["rev-parse", &format!("{m_full}^1")]).trim(),
                p1_full,
                "{m} P1"
            );
            assert_eq!(
                git(&["rev-parse", &format!("{m_full}^2")]).trim(),
                p2_full,
                "{m} P2"
            );
            let b = git(&["merge-base", &p1_full, &p2_full]).trim().to_string();
            let base_full = full(base);
            assert_eq!(b, base_full, "{m} merge-base");
        }
    }

    // === Graft integrity ===

    /// For each merge: the graft set (lane-window files P1
    /// never touched) must be byte-identical P2->M except the
    /// disclosed heal files. Any other differing graft file =
    /// silently edited lane bytes = finding.
    #[test]
    fn graft_integrity_no_silent_edits() {
        for (m, p1, p2, base) in MERGES {
            let m_full = full(m);
            let p1_full = full(p1);
            let p2_full = full(p2);
            let base_full = full(base);
            let lane = names(&format!("{base_full}..{p2_full}"));
            let p1w = names(&format!("{base_full}..{p1_full}"));
            let graft: BTreeSet<String> = lane.difference(&p1w).cloned().collect();
            let mut differing = BTreeSet::new();
            for f in &graft {
                let out = Command::new("git")
                    .args(["diff", "--quiet", &p2_full, &m_full, "--", f])
                    .current_dir(repo_root())
                    .output()
                    .expect("git diff runs");
                if !out.status.success() {
                    differing.insert(f.clone());
                }
            }
            let disclosed: BTreeSet<String> = disclosed_graft_edits(m)
                .iter()
                .map(|s| s.to_string())
                .collect();
            assert_eq!(
                differing, disclosed,
                "{m}: silent graft edits beyond disclosed heals"
            );
        }
    }

    /// Cross-side edits: files byte-identical at BOTH parents
    /// but differing in M. This is where a hostile union would
    /// plant edits nobody can attribute. All real sets are
    /// disclosed in their merge messages.
    #[test]
    fn cross_side_edits_all_disclosed() {
        for (m, p1, p2, _base) in MERGES {
            let m_full = full(m);
            let p1_full = full(p1);
            let p2_full = full(p2);
            // every file the merge changed vs P1 that is P1==P2
            // identical is a cross-side edit.
            let changed = names(&format!("{p1_full}..{m_full}"));
            let mut cross = BTreeSet::new();
            for f in &changed {
                let quiet = Command::new("git")
                    .args(["diff", "--quiet", &p1_full, &p2_full, "--", f])
                    .current_dir(repo_root())
                    .output()
                    .expect("git diff runs")
                    .status
                    .success();
                if quiet {
                    cross.insert(f.clone());
                }
            }
            let disclosed: BTreeSet<String> = disclosed_cross_edits(m)
                .iter()
                .map(|s| s.to_string())
                .collect();
            assert_eq!(cross, disclosed, "{m}: undisclosed cross-side edits");
        }
    }

    /// Zero file drops, both directions, all 13 merges.
    #[test]
    fn no_file_drops() {
        for (m, p1, p2, _base) in MERGES {
            let m_full = full(m);
            for p in [full(p1), full(p2)] {
                let drops = git(&["diff", "--diff-filter=D", "--name-only", &p, &m_full]);
                assert!(
                    drops.trim().is_empty(),
                    "{m}: files dropped vs parent {p}: {drops}"
                );
            }
        }
    }

    /// Marker debris: zero real diff3 marker lines on the tip
    /// tree. The screened exclusions are the repo's own quoted
    /// evidence (review docs quoting prior marker findings,
    /// evidence slices, sidecar tails, carrier memblock
    /// console strings, the binary fuzz corpus).
    #[test]
    fn marker_sweep_tip_clean() {
        let hits = git_grep_or_empty(&[
            "grep",
            "-l",
            "-E",
            "^(<<<<<<< |>>>>>>> |\\|\\|\\|\\|\\|\\|\\| |=======$)",
            "HEAD",
            "--",
            ".",
            ":(exclude)docs/tracku/reviews/w25-fchmodat2.md",
            ":(exclude)kernel/logs/**/evidence-slices.log",
            ":(exclude)kernel/logs/**/*.cmd.txt",
            ":(exclude)kernel/logs/**/carrier-release*.log",
            ":(exclude)kernel/fuzz/corpus/**",
        ]);
        assert!(
            hits.trim().is_empty(),
            "tip carries real marker lines: {hits}"
        );
    }

    /// `git grep` exit-status-1 tolerant variant -- exit 1
    /// means zero matches, which is the clean state.
    fn git_grep_or_empty(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(
            out.status.success() || out.status.code() == Some(1),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Decl/seat integrity on tip: every `r_*.rs` file has a
    /// `pub mod` decl; zero dangling decls; zero dup MODS.
    #[test]
    fn decl_seat_census() {
        let lib = read_anchor(LIB_RS);
        // decl names: `pub mod <name>;` possibly followed by a
        // trailing `/* heal */`/`Re-aim` comment -- split at `;`.
        let decls: BTreeSet<&str> = lib
            .lines()
            .filter_map(|l| {
                l.trim()
                    .strip_prefix("pub mod ")
                    .and_then(|r| r.split(';').next())
            })
            .map(str::trim)
            .collect();
        let mut files = BTreeSet::new();
        for ent in std::fs::read_dir(repo_root().join(SRC_DIR))
            .unwrap()
            .flatten()
        {
            let name = ent.file_name().to_string_lossy().to_string();
            if name.starts_with("r_") && name.ends_with(".rs") {
                files.insert(name[..name.len() - 3].to_string());
            }
        }
        let decl_names: BTreeSet<String> = decls.iter().map(|s| s.to_string()).collect();
        let missing: Vec<_> = files.difference(&decl_names).collect();
        assert!(missing.is_empty(), "r_*.rs files without decl: {missing:?}");
        // non-r_ decls are legit; only check r_-named decls
        let dangling_r: Vec<_> = decl_names
            .difference(&files)
            .filter(|d| d.starts_with("r_"))
            .collect();
        assert!(dangling_r.is_empty(), "decls without files: {dangling_r:?}");
        // dup MODS entries
        let mut mods = Vec::new();
        for l in lib.lines() {
            if let Some(rest) = l
                .trim()
                .strip_prefix('"')
                .and_then(|r| r.find("r_").map(|i| &r[i..]))
            {
                if let Some(end) = rest.find('"') {
                    mods.push(rest[..end].to_string());
                }
            }
        }
        let set: BTreeSet<_> = mods.iter().collect();
        assert_eq!(mods.len(), set.len(), "dup MODS entries");
    }

    /// Loader mega-line arity: the file carries several
    /// `stage_span`/`claim_span` SlotSpan blocks (staging
    /// spans for other components), but exactly ONE block
    /// carries the radix-12 mega-line `base: 3840` field, and
    /// inside that block exactly one real `limit:` field with
    /// value 4096 -- the repartition era's armed value; zero
    /// `limit: 4088` anywhere (the stale literal folded at
    /// b1b2f4102); no duplicate `limit:` inside the block
    /// (the E0062 class the loader once failed on).
    #[test]
    fn loader_megaline_arity() {
        let loader = read_anchor(LOADER_RS);
        // exactly one `base: 3840,` real field in the file
        let base_hits = loader.lines().filter(|l| l.trim() == "base: 3840,").count();
        assert_eq!(base_hits, 1, "base: 3840 field count");
        // the block containing it has exactly one limit field
        let lines: Vec<&str> = loader.lines().collect();
        let base_i = lines
            .iter()
            .position(|l| l.trim() == "base: 3840,")
            .unwrap();
        let mut limits = Vec::new();
        for l in &lines[base_i..] {
            let t = l.trim();
            if t.starts_with("limit:") {
                // `limit: N,` possibly followed by the /* */ clause
                // chain on the same line -- parse the number up to
                // its terminating comma.
                let rest = t[6..].trim_start();
                if let Some(comma) = rest.find(',') {
                    let num = rest[..comma].trim();
                    if num.chars().all(|c| c.is_ascii_digit()) && !num.is_empty() {
                        limits.push(num.to_string());
                    }
                }
            }
            if t == "}," {
                break;
            }
        }
        assert_eq!(
            limits.len(),
            1,
            "limit fields in the 3840 block (E0062 class)"
        );
        assert_eq!(limits[0], "4096", "armed radix-12 limit");
        // zero stale 4088 literals anywhere in the file
        assert!(
            !loader.lines().any(|l| l.trim().starts_with("limit: 4088")),
            "stale limit: 4088 literal"
        );
        // the clauses chain lives inside /* */ comments on the
        // limit line -- it must not produce a second `limit:`
        // field line (the E0062 literal-parse failure shape).
    }

    /// The tail-4 families the reviewed window seated are all
    /// impl->rev->corr pair-adjacent in ROWS.
    #[test]
    fn rows_tail4_adjacent() {
        let lib = read_anchor(LIB_RS);
        let rows: Vec<String> = lib
            .lines()
            .filter_map(|l| {
                l.trim()
                    .strip_prefix('"')
                    .and_then(|r| r.split('"').next())
                    .map(String::from)
            })
            .filter(|s| s.starts_with("| ") && s.ends_with(" |"))
            .collect();
        for fam in [
            "w25-fspick",
            "w25-epoll-pwait2",
            "w25-process-madvise",
            "w25-mempolicy-home",
        ] {
            let i = rows
                .iter()
                .position(|r| r == &format!("| {fam} |"))
                .expect("impl row");
            assert_eq!(
                rows[i + 1],
                format!("| {fam}-rev |"),
                "{fam} impl->rev adjacency"
            );
            assert_eq!(
                rows[i + 2],
                format!("| {fam}-corr |"),
                "{fam} rev->corr adjacency"
            );
        }
    }

    /// Every disclosed integrator heal lands in the merge
    /// message itself -- the provenance channel is honest
    /// about what it touched.
    #[test]
    fn merge_messages_disclose_heals() {
        let claims: [(&str, &str); 4] = [
            (
                "a4483279b2892f745af7f35b7510f95d9d3ac5d9",
                "MERGE_BASE re-anchor x2",
            ),
            (
                "ecefc481843e3e986e4f112ad6c4f8d63b1d0b71",
                "armed literal 4088->4096 re-anchor",
            ),
            (
                "a83d9fa470bfd2d122fe5ee7454380359c998747",
                "MERGE_BASE re-anchor",
            ),
            (
                "cd2f7c133c97fcbe995c4fdf2965bfd9bdde0e65",
                "rev pair-count widened",
            ),
        ];
        for (m, needle) in claims {
            let msg = git(&["log", "-1", "--format=%B", &full(m)]);
            assert!(
                msg.contains(needle),
                "{m}: merge message lacks disclosed heal '{needle}'"
            );
        }
    }

    /// The healed MERGE_BASE consts equal each merge's P1 --
    /// the live integration tip at fuse time.
    #[test]
    fn heal_anchor_targets_true() {
        let cases: [(&str, &str); 4] = [
            (
                "kernel/tests/r01a-host/src/r_corr_w25_fspick.rs",
                "b8e1c55b3f35821e28f0006a0e72dfe0f2303315",
            ),
            (
                "kernel/tests/r01a-host/src/r_corr_w25_epoll_pwait2.rs",
                "cd2f7c133c97fcbe995c4fdf2965bfd9bdde0e65",
            ),
            (
                "kernel/tests/r01a-host/src/r_corr_w25_mempolicy.rs",
                "ecefc481843e3e986e4f112ad6c4f8d63b1d0b71",
            ),
            (
                "kernel/tests/r01a-host/src/r_corr_w25_mempolicy_home.rs",
                "ecefc481843e3e986e4f112ad6c4f8d63b1d0b71",
            ),
        ];
        for (pin, want) in cases {
            let src = read_anchor(pin);
            let line = src
                .lines()
                .find(|l| l.contains("const MERGE_BASE"))
                .expect("MERGE_BASE const");
            assert!(
                line.contains(want),
                "{pin}: MERGE_BASE not re-anchored to fuse parent {want}: {line}"
            );
        }
        // process_madvise's frozen lane window is a literal
        // merge_base() (not a MERGE_BASE const) -- the
        // documented heal froze it to the dispatch base.
        let pm = read_anchor("kernel/tests/r01a-host/src/r_corr_w25_process_madvise.rs");
        assert!(
            pm.contains("f934b5f80e5b38a536d8cd9f97f71a33410b799c"),
            "frozen dispatch base"
        );
        assert!(
            pm.contains("cbdf1670b90acd891282d0ee8a4b1330ce493b18"),
            "frozen LANE_HEAD"
        );
    }

    // === defect_* pins -- each asserts the FIXED state and
    // stays red until a corrective record heal lands ===

    /// F-UNION-REV-1: a83d9fa47's "orphan diff3 markers
    /// removed" has no committed record naming its true
    /// referent (the `====`-banner tail restyle on the fspick
    /// END-decl comment). FIXED = the lane's corr doc or the
    /// TRACK-U corr row discloses it.
    #[test]
    fn defect_f_union_rev1_banner_restyle_undisclosed() {
        let doc = read_anchor("docs/tracku/CORR_W25_EPOLL_PWAIT2.md");
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-epoll-pwait2-corr |"))
            .unwrap_or("");
        let disclosed =
            doc.contains("banner") || doc.contains("==== restyle") || row.contains("banner");
        assert!(
            disclosed,
            "F-UNION-REV-1 open: no committed record discloses the banner restyle"
        );
    }

    /// F-UNION-REV-2: 580f72c15 healed (a) a committed
    /// `|||||||` orphan at .gitignore:2443 and (b) 4
    /// duplicate MODS entries -- with zero disclosure in the
    /// merge message or any record. FIXED = a committed
    /// record names both silent heals.
    #[test]
    fn defect_f_union_rev2_silent_heals_undisclosed() {
        let doc = read_anchor("docs/tracku/W25_EPOLL_PWAIT2.md");
        let revdoc = read_anchor("docs/tracku/reviews/w25-epoll-pwait2.md");
        let discloses_orphan = doc.contains("||||||| parent of b423afeb2")
            || revdoc.contains("||||||| parent of b423afeb2");
        let discloses_dedup = (doc.contains("dedup") || doc.contains("duplicate MODS"))
            || (revdoc.contains("dedup") || revdoc.contains("duplicate MODS"));
        assert!(
            discloses_orphan && discloses_dedup,
            "F-UNION-REV-2 open: 580f72c15's silent heals undisclosed"
        );
    }

    /// F-UNION-REV-3: the healed corr pins' provenance
    /// comments name superseded anchors -- mempolicy_home's
    /// comment says `a83d9fa47` while its const is
    /// `ecefc4818`; ambient mempolicy's comment says
    /// `b0b3b029c` while its const is `ecefc4818`. FIXED =
    /// comments name the true fuse parent.
    #[test]
    fn defect_f_union_rev3_stale_anchor_comments() {
        let home = read_anchor("kernel/tests/r01a-host/src/r_corr_w25_mempolicy_home.rs");
        let home_comment_stale = home.contains("re-anchored to the fuse parent `a83d9fa47`");
        assert!(
            !home_comment_stale,
            "F-UNION-REV-3 open: mempolicy_home comment names superseded a83d9fa47"
        );
        let ambient = read_anchor("kernel/tests/r01a-host/src/r_corr_w25_mempolicy.rs");
        let ambient_comment_stale = ambient.contains("the pkeys merge `b0b3b029c`");
        assert!(
            !ambient_comment_stale,
            "F-UNION-REV-3 open: ambient mempolicy comment names superseded b0b3b029c"
        );
    }

    /// F-UNION-REV-4: inherited ROWS defects on tip -- six
    /// families' impl->rev pair-adjacency broken plus a
    /// duplicate `| w25-signalfd |` row. FIXED = every named
    /// family adjacent and exactly one signalfd impl row.
    /// (Introduced pre-window; the reviewed merges preserved
    /// them honestly.)
    #[test]
    fn defect_f_union_rev4_rows_adjacency() {
        let lib = read_anchor(LIB_RS);
        let rows: Vec<String> = lib
            .lines()
            .filter_map(|l| {
                l.trim()
                    .strip_prefix('"')
                    .and_then(|r| r.split('"').next())
                    .map(String::from)
            })
            .filter(|s| s.starts_with("| ") && s.ends_with(" |"))
            .collect();
        for fam in [
            "w25-bpf",
            "w25-itimer",
            "w25-perf-event",
            "w25-sched",
            "w25-sendfile",
            "w25-signalfd",
            "w25-futex",
        ] {
            let i = match rows.iter().position(|r| r == &format!("| {fam} |")) {
                Some(i) => i,
                None => continue,
            };
            assert_eq!(
                rows.get(i + 1).map(String::as_str),
                Some(format!("| {fam}-rev |").as_str()),
                "{fam} impl->rev adjacency"
            );
        }
        let sig_rows = rows
            .iter()
            .filter(|r| r.as_str() == "| w25-signalfd |")
            .count();
        assert_eq!(
            sig_rows, 1,
            "F-UNION-REV-4 open: duplicate w25-signalfd impl row"
        );
    }

    // === Own records ===

    /// The review's own records are committed: doc, evidence
    /// dir + 6 logs, sidecar, TRACK-U row, .gitignore
    /// negations, lib.rs seats, this pin file.
    #[test]
    fn own_records_committed() {
        for p in [
            REVIEW_DOC,
            SIDECAR,
            "kernel/logs/rev-integrator-union/merge-map.txt",
            "kernel/logs/rev-integrator-union/per-merge-diff.log",
            "kernel/logs/rev-integrator-union/marker-sweep.log",
            "kernel/logs/rev-integrator-union/decl-census.log",
            "kernel/logs/rev-integrator-union/rows-seating.log",
            "kernel/logs/rev-integrator-union/megaline-arity.log",
            "kernel/logs/rev-integrator-union/heal-catalog.log",
        ] {
            assert!(repo_root().join(p).exists(), "missing record {p}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "VERDICT: REVISE -- 0C/0M/0m/4n",
            "F-UNION-REV-1",
            "F-UNION-REV-2",
            "F-UNION-REV-3",
            "F-UNION-REV-4",
            "a4483279b",
            "580f72c15",
        ] {
            assert!(doc.contains(needle), "review doc missing '{needle}'");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .any(|l| l.starts_with("| w25-integrator-union-rev |")),
            "TRACK-U row"
        );
        let gitignore = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-integrator-union/**/*.log",
            "!kernel/logs/rev-integrator-union/**/*.txt",
        ] {
            assert!(gitignore.contains(needle), ".gitignore negation '{needle}'");
        }
        assert!(
            successor_admits("pub mod r_rev_integrator_union;"),
            "MODS seat"
        );
        assert!(
            successor_admits("| w25-integrator-union-rev |"),
            "ROWS seat"
        );
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r_rev_integrator_union;"), "END decl");
    }

    /// US-ASCII on every line this lane authored.
    #[test]
    fn authored_files_ascii() {
        for p in [SELF_RS, REVIEW_DOC, SIDECAR] {
            let bytes = std::fs::read(repo_root().join(p)).unwrap_or_else(|e| panic!("{p}: {e}"));
            let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
            assert_eq!(bad, 0, "{p} carries {bad} non-ASCII bytes");
        }
        let doc_lines = read_anchor(REVIEW_DOC);
        assert!(doc_lines.contains("integrator"), "review doc self-sanity");
    }
}

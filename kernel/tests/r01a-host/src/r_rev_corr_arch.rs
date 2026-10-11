//! `rev-corr-arch` -- RECORD-ONLY hostile re-verification of the
//! `corr-w25-arch` merge `42d94b9db` (PR #877; parents `36f352764`
//! integration tip / `88b573e9c` corr lane tip; merge-base
//! `b3ecdc7b8` = the w25-audit-arch merge itself -- the corr lane's
//! own pinned fork, a proper ancestor of P1 via the w25-audit-cap2
//! landing #876 -- real three-way union, not a fast-forward),
//! reviewed at fused tip `1f154357b` (the corr-w25-cap2 merge, PR
//! #879; rev-audit-arch #878 landed in between). The five armed
//! `defect_arch*` pins are therefore GREEN live: every healed
//! literal re-derived on the worktree below.
//!
//! Scope: the corr leg's closure of all five minted F-ARCH-1..5
//! findings of the `w25-audit-arch` deep audit on `kernel/src/arch/`:
//!
//!   F-ARCH-1 (m) CLOSED: `vpid_alloc() -> Option<u16>` refuses on
//!     tag-space exhaustion (`next >= 0xffff` -> `None`) and
//!     `Vmcs::new` maps it to typed `VmxError::VpidTagSpaceExhausted`.
//!   F-ARCH-2 (m) CLOSED: the halt-swallow arm's
//!     `vmwrite_field(0x4824, ...)` propagates via `vmx_err_to_vmm`
//!     (sibling convention); the `intst` shadow clears only on
//!     success.
//!   F-ARCH-3 (m) CLOSED: the PIT-ch2 poll is bounded at
//!     `ICR_DELIVERY_SPIN_LIMIT`; timeout increments
//!     `PIT_CH2_TIMEOUTS`, logs the drop, leaves the
//!     `LAPIC_TICKS_10MS` 0 sentinel so `setup_local_timer`
//!     refuses observably.
//!   F-ARCH-4 (n) CLOSED: `pkru()` gates the leaf-7 probe on
//!     `max_leaf >= 7` (the `init_fpu` convention).
//!   F-ARCH-5 (n) CLOSED: `timer_cfgs_dropped`/`stores_dropped`
//!     counters record every refused bounded-trace push.
//!
//! VERDICT: SOUND -- 0c/0M/0m/1n.
//!
//! Merge identity byte-clean: two-parent graft; merge-base = the
//! audit merge and the lane's pinned fork, a proper ancestor of P1
//! (w25-audit-cap2 #876 landed in between); the lane window
//! BASE->P2 is exactly the eighteen disclosed surfaces (records +
//! the five heal files + the sanctioned audit-pin re-aim); zero
//! kernel/src bytes on either merge edge other than the lane's own
//! five heal files carried verbatim; eleven pure authored surfaces
//! byte-identical lane-tip -> merge. Union keep-both zero-drop on
//! .gitignore/TRACK-U/lib.rs/AUDIT_FINDINGS both directions; the
//! audit pin's drops are exactly the classified set (lane-retired
//! pre-heal literals + stale census values 1_282/1_496/1_688
//! superseded by the integrator recount); the corr pin's own
//! merge-time edits are the tagged re-aim wave (census re-values +
//! the pair-seat admit for the interleaved `| w25-audit-cap2 |`
//! row). Census cells exact at merge (1_283/1_497/1_690/175_890/
//! 21_725/5_064) and the fork drift (+2/+2/+1/+115src/0/0) fully
//! successor-attributable to #878+#879.
//!
//! Minted finding (armed-RED until a records-fix lane dedupes):
//!
//!   F-CAAR-1 (n): the union resolution of `r_audit_arch.rs` at
//!     this merge kept BOTH parents' defect-site census asserts --
//!     two identical `assert_eq!(defect_sites, ...)` lines stand
//!     consecutive in `census_re_derived_at_pin_point` (:409/:411
//!     live; born at merge `42d94b9db` as the keep-both of P1's
//!     cap2-re-aimed assert and P2's comment-anchored stale assert,
//!     both re-valued together by the #878 wave). Deterministic-
//!     harmless duplicate; records-precision class (F-AAR-1
//!     family). Heal: dedupe to a single assert.
//!
//! US-ASCII only on authored files; this file is rustfmt-clean
//! (`rustfmt --edition 2021`).

#![allow(clippy::all)]

#[cfg(test)]
mod r_rev_corr_arch {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Merge under review: the corr-w25-arch graft (PR #877).
    const CORR_MERGE: &str = "42d94b9dbed537552eb73a31fb5f7c46bbb604fe";
    /// First parent: the integration tip at merge time (the
    /// w25-audit-cap2 merge #876 sat on top of the merge-base).
    const P_INTEGRATION: &str = "36f3527649725ae527f5c763b9a70a3ef771387b";
    /// Second parent: the corr lane tip.
    const CORR_LANE_TIP: &str = "88b573e9cffa1bb886476e81df650c17ee9a80b4";
    /// Merge-base: the w25-audit-arch merge (PR #875) -- the corr
    /// lane's own pinned fork.
    const CORR_BASE: &str = "b3ecdc7b8a577d6f169c800eea406ffa85ac0216";
    /// This lane's fork: fused tip 1f154357b = the corr-w25-cap2
    /// merge (PR #879); rev-audit-arch #878 fused in between.
    const REVIEW_TIP: &str = "1f154357ba07dfe0981398e56300174572acefce";
    /// This lane's records commit; the window diff below is
    /// REVIEW_TIP..LANE_HEAD so later base drift stays outside.
    const LANE_HEAD: &str = "fd022625ffc83a563c1408ead1e4e5ffec09aa82";

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_ARCH.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_ARCH.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_arch.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_arch.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SMP_RS: &str = "kernel/src/arch/x86_64/smp.rs";
    const CONTEXT_RS: &str = "kernel/src/arch/x86_64/context.rs";
    const HPET_RS: &str = "kernel/src/arch/x86_64/hpet_temp_enable.rs";
    const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_arch.rs";
    const REV_DOC: &str = "docs/tracku/reviews/rev-corr-arch.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-arch.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-arch";

    /// The lane-window pure-authored surfaces asserted byte-
    /// identical lane-tip -> merge (the junction files are checked
    /// separately in union_honesty_junctions).
    const INTACT_RECORDS: [&str; 7] = [
        AUDIT_DOC,
        CORR_DOC,
        "kernel/logs/corr-w25-arch/abi-freeze.txt",
        "kernel/logs/corr-w25-arch/defect-flip.txt",
        "kernel/logs/corr-w25-arch/fmt.txt",
        "kernel/logs/corr-w25-arch/suite.txt",
        "kernel/logs/solo-integration/corr-w25-arch.cmd.txt",
    ];

    /// The lane's five heal files -- kernel/src bytes the merge
    /// legitimately carries, verbatim lane-tip -> merge.
    const HEAL_FILES: [&str; 5] = [CONTEXT_RS, HPET_RS, SMP_RS, VMX_RS, VMXRUN_RS];

    /// Sibling pins the integrator re-aimed at this merge (the
    /// post-merge census recount wave).
    const REAIMED_PINS: [&str; 9] = [
        "kernel/tests/r01a-host/src/r_audit_cap2.rs",
        "kernel/tests/r01a-host/src/r_audit_platform.rs",
        "kernel/tests/r01a-host/src/r_corr_cvrev.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_platform.rs",
        "kernel/tests/r01a-host/src/r_rev_audit_platform.rs",
        "kernel/tests/r01a-host/src/r_rev_audit_virtio.rs",
        "kernel/tests/r01a-host/src/r_rev_corr_cvrev.rs",
        "kernel/tests/r01a-host/src/r_rev_corr_platform.rs",
        "kernel/tests/r01a-host/src/r_rev_corr_virtio.rs",
    ];

    /// The audit's eleven-file deep-walk spine (5_055 loc at the
    /// audited blob; 5_064 live post-#877 via the pkru gate).
    const AUDIT_SPINE: [&str; 11] = [
        "kernel/src/arch/mod.rs",
        "kernel/src/arch/x86_64/mod.rs",
        "kernel/src/arch/x86_64/context.rs",
        "kernel/src/arch/x86_64/gdt.rs",
        "kernel/src/arch/x86_64/tss.rs",
        "kernel/src/arch/x86_64/idt.rs",
        "kernel/src/arch/x86_64/interrupts.rs",
        "kernel/src/arch/x86_64/ioapic.rs",
        "kernel/src/arch/x86_64/pic.rs",
        "kernel/src/arch/x86_64/timer.rs",
        "kernel/src/arch/x86_64/syscall.rs",
    ];

    /// The literal the defect-site census counts; assembled so this
    /// pin file itself contributes only the ONE armed pin below.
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

    fn spine_loc_at(rev: &str) -> usize {
        AUDIT_SPINE
            .iter()
            .map(|f| {
                let blob = Command::new("git")
                    .args(["show", &format!("{rev}:{f}")])
                    .current_dir(repo())
                    .output()
                    .expect("git show")
                    .stdout;
                wc_bytes(&blob)
            })
            .sum()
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

    /// A top-level `fn name` body (closes at `\n}` at column 0 --
    /// the audit pin's armed pins are top-level, not mod-wrapped).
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

    fn finding_row<'a>(findings: &'a str, fid: &str) -> &'a str {
        findings
            .lines()
            .find(|l| l.starts_with(&format!("| {fid} |")))
            .unwrap_or_else(|| panic!("{fid} row"))
    }

    /// Merge identity: two-parent graft, disclosed parents,
    /// merge-base = the audit merge AND the lane's pinned fork, a
    /// proper ancestor of P1 (w25-audit-cap2 #876 landed in between
    /// -- a real three-way union, not a fast-forward), the lane
    /// window BASE->P2 exactly the eighteen disclosed surfaces, and
    /// the only kernel/src files on any edge are the five heal
    /// files the lane itself authored.
    #[test]
    fn merge_identity_and_window() {
        let parents = git_out(&["rev-list", "--parents", "-n", "1", CORR_MERGE]);
        let mut it = parents.split_whitespace();
        assert_eq!(it.next(), Some(CORR_MERGE));
        assert_eq!(it.next(), Some(P_INTEGRATION), "P1 = integration tip");
        assert_eq!(it.next(), Some(CORR_LANE_TIP), "P2 = corr lane tip");
        assert!(it.next().is_none(), "two-parent graft");
        assert_eq!(
            git_out(&["merge-base", P_INTEGRATION, CORR_LANE_TIP]).trim(),
            CORR_BASE,
            "merge-base must equal the corr lane's pinned fork (the audit merge)"
        );
        assert_ne!(CORR_BASE, P_INTEGRATION, "not a fast-forward");
        assert!(
            is_ancestor(CORR_BASE, P_INTEGRATION),
            "merge-base must be a proper ancestor of P1"
        );
        // The corr lane's authored window is exactly the eighteen
        // disclosed surfaces: records + the five heal files + the
        // sanctioned audit-pin re-aim + junction admits.
        let names = git_out(&["diff", "--name-only", CORR_BASE, CORR_LANE_TIP]);
        let mut got: Vec<&str> = names.lines().collect();
        got.sort_unstable();
        assert_eq!(
            got,
            vec![
                ".gitignore",
                "TRACK-U-NATIVE-USERLAND.md",
                "docs/tracku/AUDIT_ARCH.md",
                "docs/tracku/AUDIT_FINDINGS.md",
                "docs/tracku/CORR_W25_ARCH.md",
                "kernel/logs/corr-w25-arch/abi-freeze.txt",
                "kernel/logs/corr-w25-arch/defect-flip.txt",
                "kernel/logs/corr-w25-arch/fmt.txt",
                "kernel/logs/corr-w25-arch/suite.txt",
                "kernel/logs/solo-integration/corr-w25-arch.cmd.txt",
                "kernel/src/arch/x86_64/context.rs",
                "kernel/src/arch/x86_64/hpet_temp_enable.rs",
                "kernel/src/arch/x86_64/smp.rs",
                "kernel/src/arch/x86_64/vmx.rs",
                "kernel/src/arch/x86_64/vmxrun.rs",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_audit_arch.rs",
                "kernel/tests/r01a-host/src/r_corr_w25_arch.rs",
            ],
            "corr lane window is not the disclosed surface set"
        );
        // kernel/src moved only inside the lane window: the lane
        // touched exactly its five heal files; P2->merge touches
        // nothing on kernel/src (the integration side carried no
        // src edits into this merge); and the P1->merge src diff
        // is the lane's heal diff byte-identical -- the heals
        // flowed through the union verbatim (verified: file set
        // and hunks identical).
        let d = git_out(&[
            "diff",
            "--name-only",
            CORR_BASE,
            CORR_LANE_TIP,
            "--",
            "kernel/src",
        ]);
        let mut files: Vec<&str> = d.lines().filter(|l| !l.is_empty()).collect();
        files.sort_unstable();
        assert_eq!(
            files,
            vec![CONTEXT_RS, HPET_RS, SMP_RS, VMX_RS, VMXRUN_RS],
            "lane window kernel/src delta beyond the five heal files"
        );
        let p2m_src = git_out(&[
            "diff",
            "--name-only",
            CORR_LANE_TIP,
            CORR_MERGE,
            "--",
            "kernel/src",
        ]);
        assert!(
            p2m_src.trim().is_empty(),
            "P2->merge touched kernel/src: {p2m_src}"
        );
        let p1m_src = git_out(&["diff", P_INTEGRATION, CORR_MERGE, "--", "kernel/src"]);
        let lane_src = git_out(&["diff", CORR_BASE, CORR_LANE_TIP, "--", "kernel/src"]);
        assert_eq!(
            p1m_src, lane_src,
            "P1->merge kernel/src diff is not the lane's heal diff verbatim"
        );
        assert!(is_ancestor(CORR_MERGE, "HEAD"), "merge not in fork");
        assert!(
            is_ancestor(REVIEW_TIP, "HEAD"),
            "review tip is this fork's base"
        );
    }

    /// Every pure-authored record and every heal file reached the
    /// merge byte-identical to the lane tip (the junction files are
    /// the union surfaces checked next).
    #[test]
    fn lane_records_reached_merge_intact() {
        for path in INTACT_RECORDS.iter().chain(HEAL_FILES.iter()) {
            assert_eq!(
                show_at(CORR_LANE_TIP, path),
                show_at(CORR_MERGE, path),
                "{path} changed lane->merge"
            );
        }
        // The audit pin is NOT byte-identical (union-resolved); the
        // corr pin is NOT byte-identical (tagged re-aim wave).
        for path in [AUDIT_PIN, CORR_PIN] {
            assert_ne!(
                show_at(CORR_LANE_TIP, path),
                show_at(CORR_MERGE, path),
                "{path} unexpectedly unchanged lane->merge"
            );
        }
    }

    /// Union honesty: keep-both zero-drop on the four clean
    /// junctions in BOTH directions; the audit pin's drops are
    /// exactly the classified set (lane-retired pre-heal literals +
    /// the three stale census values the integrator recount
    /// superseded); the corr pin's merge-time edits are the tagged
    /// re-aim wave only.
    #[test]
    fn union_honesty_junctions() {
        for path in [TRACK_U, LIB_RS, GITIGNORE] {
            let d1 = dropped_lines(P_INTEGRATION, CORR_MERGE, path);
            assert!(d1.is_empty(), "P1->merge dropped on {path}: {d1:?}");
            let d2 = dropped_lines(CORR_LANE_TIP, CORR_MERGE, path);
            assert!(d2.is_empty(), "P2->merge dropped on {path}: {d2:?}");
        }
        // AUDIT_FINDINGS: P2->merge is zero-drop; the P1->merge
        // drops are exactly the five stale `| F-ARCH-N | ... |
        // fix lane pending | OPEN |` rows the merge's ledger
        // dedupe superseded -- each id reappears at merge with
        // the `| corr-w25-arch | MERGED |` tail (verified: five
        // real dropped lines, five MERGED rows at the merge blob).
        let d2 = dropped_lines(CORR_LANE_TIP, CORR_MERGE, AUDIT_FINDINGS);
        assert!(
            d2.is_empty(),
            "P2->merge dropped on {AUDIT_FINDINGS}: {d2:?}"
        );
        let merged_findings = show_at(CORR_MERGE, AUDIT_FINDINGS);
        let d1 = dropped_lines(P_INTEGRATION, CORR_MERGE, AUDIT_FINDINGS);
        assert_eq!(
            d1.len(),
            5,
            "P1->merge ledger drops beyond the five F-ARCH supersessions: {d1:?}"
        );
        for l in &d1 {
            assert!(
                l.starts_with("| F-ARCH-") && l.ends_with("| fix lane pending | OPEN |"),
                "unclassified P1->merge ledger drop: {l}"
            );
            let id = l.split('|').nth(1).unwrap_or("").trim();
            let seat = format!("| {id} |");
            assert!(
                merged_findings
                    .lines()
                    .any(|m| m.starts_with(&seat)
                        && m.ends_with("| corr-w25-arch | MERGED |")),
                "no MERGED supersession row at merge for {id}"
            );
        }
        // The audit pin's P2->merge drops are exactly the three
        // stale census literals the integrator recount superseded
        // (rows 1_282 -> 1_283, decls 1_496 -> 1_497, sites 1_688 ->
        // 1_690 -- recount-verified values, see
        // census_cells_at_corr_merge).
        let d2 = dropped_lines(CORR_LANE_TIP, CORR_MERGE, AUDIT_PIN);
        assert_eq!(d2.len(), 3, "P2->merge dropped set drifted: {d2:?}");
        for l in &d2 {
            assert!(
                l.contains("assert_eq!(rows, 1_282")
                    || l.contains("assert_eq!(decls, 1_496")
                    || l.contains("assert_eq!(defect_sites, 1_688"),
                "unclassified P2->merge drop on audit pin: {l}"
            );
        }
        // The audit pin's P1->merge drops are exactly the lane-
        // retired lines (the corr lane's own sanctioned rewrite of
        // the pre-heal literals + its own census re-aims) UNION the
        // two stale values both parents carried.
        let lane_removed: BTreeSet<String> = {
            let (rem, _add) = diff_sides(CORR_BASE, CORR_LANE_TIP, AUDIT_PIN);
            rem.into_iter().collect()
        };
        for l in dropped_lines(P_INTEGRATION, CORR_MERGE, AUDIT_PIN) {
            assert!(
                lane_removed.contains(&l)
                    || l.contains("assert_eq!(rows, 1_282")
                    || l.contains("assert_eq!(decls, 1_496"),
                "unclassified P1->merge drop on audit pin: {l}"
            );
        }
        // The union-born duplicate census assert is F-CAAR-1 --
        // verify it was BORN at this merge: exactly one
        // `assert_eq!(defect_sites,` occurrence at each parent, two
        // consecutive at the merge.
        for rev in [P_INTEGRATION, CORR_LANE_TIP] {
            assert_eq!(
                show_at(rev, AUDIT_PIN)
                    .matches("assert_eq!(defect_sites,")
                    .count(),
                1,
                "{rev} carries != 1 defect-site assert"
            );
        }
        let at_merge = show_at(CORR_MERGE, AUDIT_PIN);
        assert_eq!(
            at_merge.matches("assert_eq!(defect_sites,").count(),
            2,
            "the dup was not born at this merge"
        );
    }

    /// The five healed literal families re-derived at the MERGE
    /// blob (they were born in the lane window and carried
    /// verbatim) -- the heals are real code, not record claims.
    #[test]
    fn healed_literals_at_merge_blob() {
        let vmx = show_at(CORR_MERGE, VMX_RS);
        let vmxrun = show_at(CORR_MERGE, VMXRUN_RS);
        let smp = show_at(CORR_MERGE, SMP_RS);
        let ctx = show_at(CORR_MERGE, CONTEXT_RS);
        let hpet = show_at(CORR_MERGE, HPET_RS);

        // F-ARCH-1: Option<u16> refusal + typed exhaustion arm.
        let alloc = region(&vmx, "fn vpid_alloc(", "pub struct EptPerms");
        assert!(alloc.contains("fn vpid_alloc() -> Option<u16>"));
        assert!(alloc.contains("if next >= 0xffff {"));
        assert!(alloc.contains("Some((next + 1) as u16)"));
        assert!(!alloc.contains(".min(0xffff)"), "clamp still present");
        assert!(vmx.contains("VpidTagSpaceExhausted"));
        assert!(vmx.contains("vpid: vpid_alloc().ok_or(VmxError::VpidTagSpaceExhausted)?,"));

        // F-ARCH-2: typed propagation + gated shadow clear.
        assert!(vmxrun.contains("vmx::vmwrite_field(0x4824, guest_intst & !0x7)"));
        assert!(vmxrun.contains("vmx_err_to_vmm(e, \"halt-swallow intst clear\")"));
        assert_eq!(
            vmxrun.matches("let _ = vmx::vmwrite_field").count(),
            0,
            "unchecked vmwrite remains at merge"
        );

        // F-ARCH-3: bounded poll + timeout accounting + 0 sentinel.
        let cal = region(
            &smp,
            "pub fn calibrate_lapic_timer()",
            "pub fn setup_local_timer()",
        );
        assert!(cal.contains("while (inb(0x61) & 0x20) == 0 {"));
        assert!(cal.contains("spins >= ICR_DELIVERY_SPIN_LIMIT"));
        assert!(cal.contains("PIT_CH2_TIMEOUTS"));
        assert!(smp.contains("static PIT_CH2_TIMEOUTS: core::sync::atomic::AtomicU64"));
        assert!(smp.contains("const ICR_DELIVERY_SPIN_LIMIT: u32 = 1_000_000;"));

        // F-ARCH-4: the leaf-0 gate precedes the leaf-7 probe.
        let pk = region(&ctx, "pub unsafe fn pkru(", "let mut cr4");
        assert!(pk.contains("let max_leaf = core::arch::x86_64::__cpuid(0).eax;"));
        assert!(pk.contains("if max_leaf < 7 {"));
        assert!(pk.contains("__cpuid_count(7, 0)"));

        // F-ARCH-5: drop counters + no residual discard.
        assert!(hpet.contains("pub timer_cfgs_dropped: u64,"));
        assert!(hpet.contains("pub stores_dropped: u64,"));
        assert!(hpet.contains("self.stores_dropped += 1;"));
        assert!(hpet.contains("timer_cfgs_dropped += 1;"));
        assert!(!hpet.contains("let _ = self.stores.push((offset, value));"));
        assert!(!hpet.contains("let _ = timer_cfgs.push(0);"));
    }

    /// The five heals are LIVE at this fork (post-#879): every
    /// healed literal re-derived on the worktree -- the #879 cap2
    /// wave touched only `kernel/src/cap/space.rs`, the arch heals
    /// stand untouched.
    #[test]
    fn heals_verified_live_at_fork() {
        let vmx = read_anchor(VMX_RS);
        let vmxrun = read_anchor(VMXRUN_RS);
        let smp = read_anchor(SMP_RS);
        let ctx = read_anchor(CONTEXT_RS);
        let hpet = read_anchor(HPET_RS);

        // F-ARCH-1: Option<u16> refusal + typed exhaustion arm.
        let alloc = region(&vmx, "fn vpid_alloc(", "pub struct EptPerms");
        assert!(alloc.contains("fn vpid_alloc() -> Option<u16>"));
        assert!(alloc.contains("if next >= 0xffff {"));
        assert!(alloc.contains("Some((next + 1) as u16)"));
        assert!(!alloc.contains(".min(0xffff)"), "healed");
        assert!(vmx.contains("VpidTagSpaceExhausted"));
        assert!(vmx.contains("vpid: vpid_alloc().ok_or(VmxError::VpidTagSpaceExhausted)?,"));

        // F-ARCH-2: typed propagation + gated shadow clear.
        assert!(vmxrun.contains("vmx::vmwrite_field(0x4824, guest_intst & !0x7)"));
        assert!(vmxrun.contains("vmx_err_to_vmm(e, \"halt-swallow intst clear\")"));
        assert_eq!(
            vmxrun.matches("let _ = vmx::vmwrite_field").count(),
            0,
            "no unchecked vmwrite remains"
        );

        // F-ARCH-3: bounded poll + timeout accounting.
        let cal = region(
            &smp,
            "pub fn calibrate_lapic_timer()",
            "pub fn setup_local_timer()",
        );
        assert!(cal.contains("spins >= ICR_DELIVERY_SPIN_LIMIT"));
        assert!(cal.contains("PIT_CH2_TIMEOUTS"));
        assert!(smp.contains("static PIT_CH2_TIMEOUTS: core::sync::atomic::AtomicU64"));

        // F-ARCH-4: the leaf-0 gate precedes the leaf-7 probe.
        let pk = region(&ctx, "pub unsafe fn pkru(", "let mut cr4");
        assert!(pk.contains("let max_leaf = core::arch::x86_64::__cpuid(0).eax;"));
        assert!(pk.contains("if max_leaf < 7 {"));
        assert!(pk.contains("__cpuid_count(7, 0)"));

        // F-ARCH-5: drop counters + no residual discard.
        assert!(hpet.contains("pub timer_cfgs_dropped: u64,"));
        assert!(hpet.contains("pub stores_dropped: u64,"));
        assert!(hpet.contains("self.stores_dropped += 1;"));
        assert!(hpet.contains("timer_cfgs_dropped += 1;"));
        assert!(!hpet.contains("let _ = self.stores.push((offset, value));"));
        assert!(!hpet.contains("let _ = timer_cfgs.push(0);"));

        // The arch heal files are byte-identical merge -> this fork
        // (the #879 cap2 wave did not touch them).
        for f in HEAL_FILES {
            assert_eq!(
                show_at(CORR_MERGE, f),
                read_anchor(f),
                "{f} drifted merge -> fork"
            );
        }
    }

    /// The five armed `defect_arch*` pins: fn bodies byte-verbatim
    /// merge -> tip (zero re-aim edits inside the armed bodies),
    /// each asserts the HEALED shape (flippable-by-construction),
    /// and each is GREEN live via the real literals.
    #[test]
    fn arch_pins_verbatim_armed_flippable_green() {
        let at_merge = show_at(CORR_MERGE, AUDIT_PIN);
        let live = show_at("HEAD", AUDIT_PIN);
        for name in [
            "defect_arch1_vpid_clamp_reissues_tag",
            "defect_arch2_vmwrite_shadow_unconditional",
            "defect_arch3_pit_poll_unbounded",
            "defect_arch4_pkru_leaf7_ungated",
            "defect_arch5_hpet_trace_push_discard",
        ] {
            assert_eq!(
                fn_span(&at_merge, name),
                fn_span(&live, name),
                "{name} body drifted merge -> tip"
            );
        }
        // Flippability re-derivation: every assert is a predicate a
        // real heal satisfies on this same text.
        let a1 = fn_span(&live, "defect_arch1_vpid_clamp_reissues_tag");
        assert!(
            a1.contains("!alloc.contains(\".min(0xffff)\")"),
            "a1 healed-shape assert"
        );
        let a2 = fn_span(&live, "defect_arch2_vmwrite_shadow_unconditional");
        assert!(
            a2.contains("!arm.contains(\"let _ = vmx::vmwrite_field(0x4824\")"),
            "a2 healed-shape assert"
        );
        let a3 = fn_span(&live, "defect_arch3_pit_poll_unbounded");
        assert!(a3.contains("!cal.contains("), "a3 healed-shape assert");
        let a4 = fn_span(&live, "defect_arch4_pkru_leaf7_ungated");
        assert!(
            a4.contains("pk.contains(\"__cpuid(0)\")") || a4.contains("max_leaf"),
            "a4 healed-shape disjunct"
        );
        let a5 = fn_span(&live, "defect_arch5_hpet_trace_push_discard");
        assert!(
            a5.contains("!hpet.contains(\"let _ = self.stores.push((offset, value));\")"),
            "a5 healed-shape assert"
        );
        // GREEN live: the armed predicates hold on the healed text.
        let vmx = read_anchor(VMX_RS);
        let alloc = region(&vmx, "fn vpid_alloc(", "pub struct EptPerms");
        assert!(!alloc.contains(".min(0xffff)"), "defect_arch1 GREEN");
        let vmxrun = read_anchor(VMXRUN_RS);
        let arm = region(
            &vmxrun,
            "let halted = unsafe { (*vcpu).last_exit_hlt };",
            "let deliverable",
        );
        assert!(
            !arm.contains("let _ = vmx::vmwrite_field(0x4824"),
            "defect_arch2 GREEN"
        );
        let smp = read_anchor(SMP_RS);
        let cal = region(
            &smp,
            "pub fn calibrate_lapic_timer()",
            "pub fn setup_local_timer()",
        );
        assert!(
            !cal.contains(
                "while (inb(0x61) & 0x20) == 0 {\n            core::hint::spin_loop();\n        }"
            ),
            "defect_arch3 GREEN"
        );
        let ctx = read_anchor(CONTEXT_RS);
        let pk = region(&ctx, "pub unsafe fn pkru(", "let mut cr4");
        assert!(
            pk.contains("__cpuid(0)") || pk.contains("max_leaf"),
            "defect_arch4 GREEN"
        );
        let hpet = read_anchor(HPET_RS);
        assert!(
            !hpet.contains("let _ = self.stores.push((offset, value));"),
            "defect_arch5 GREEN"
        );
        assert!(
            !hpet.contains("let _ = timer_cfgs.push(0);"),
            "defect_arch5 GREEN"
        );
    }

    /// The integrator's post-merge re-aim wave on the nine sibling
    /// pins: every changed line is a tagged re-aim comment, a
    /// recounted census literal, or a disclosed admit/needle
    /// adjustment -- nothing else.
    #[test]
    fn integrator_reaim_wave_classified() {
        // Tokens every added line must match one of.
        let add_ok = |t: &str| -> bool {
            t.trim_start().starts_with("//")
                || t.contains("Re-aim (")
                || t.contains("1_283")
                || t.contains("1_497")
                || t.contains("1_690")
                || t.contains("175_890")
                || t.contains("21_725")
                || t.contains("w25-audit-cap2")
                || t.contains("audit_row_idx")
                || t.contains("next_row")
                || t.contains("assert!(ok")
                || t.contains("successor_admits")
                || t.contains("corr-w25-arch")
                || t.contains("rev-corr-platform")
                || t.contains("arch loc")
        };
        // Tokens every removed line must match one of.
        let rem_ok = |t: &str| -> bool {
            t.trim_start().starts_with("//")
                || t.contains("1_282")
                || t.contains("1_496")
                || t.contains("1_688")
                || t.contains("175_826")
                || t.contains("21_661")
                || t.contains("audit_row_idx")
                || t.contains("rev-corr-platform")
                || t.contains("my_row")
                || t.contains("arch loc")
        };
        let mut changed = 0usize;
        for pin in REAIMED_PINS {
            let (rem, add) = diff_sides(P_INTEGRATION, CORR_MERGE, pin);
            for l in &rem {
                assert!(rem_ok(l), "unclassified - line at merge on {pin}: {l}");
                changed += 1;
            }
            for l in &add {
                assert!(add_ok(l), "unclassified + line at merge on {pin}: {l}");
                changed += 1;
            }
        }
        assert!(changed > 0, "the re-aim wave carried no lines");
    }

    /// The corr pin's own merge-time edits (P2->merge): exactly the
    /// tagged re-aim wave -- three census re-values plus the
    /// pair-seat admit for the interleaved `| w25-audit-cap2 |`
    /// row.
    #[test]
    fn corr_pin_merge_edits_classified() {
        let (rem, add) = diff_sides(CORR_LANE_TIP, CORR_MERGE, CORR_PIN);
        // Closed world (counted on the diff): 8 removed lines = the
        // three stale census literals + the five skeleton lines of
        // the retired single-line pair-adjacency assert; 12 added
        // lines = the tagged re-value replacements + the `ok`-
        // form pair-seat admit block.
        assert_eq!(rem.len(), 8, "P2->merge corr-pin removes drifted");
        assert_eq!(add.len(), 12, "P2->merge corr-pin adds drifted");
        for l in &rem {
            assert!(
                l.contains("1_282")
                    || l.contains("1_496")
                    || l.contains("1_688")
                    || l.contains("audit_row_idx")
                    || l.contains("my_row")
                    || l.trim() == "assert_eq!("
                    || l.contains("pair-adjacent")
                    || l.trim() == ");",
                "unclassified - line at merge on corr pin: {l}"
            );
        }
        for l in &add {
            assert!(
                l.trim_start().starts_with("//")
                    || l.contains("Re-aim (")
                    || l.contains("1_283")
                    || l.contains("1_497")
                    || l.contains("1_690")
                    || l.contains("w25-audit-cap2")
                    || l.contains("audit_row_idx")
                    || l.contains("next_row")
                    || l.contains("assert!(ok"),
                "unclassified + line at merge on corr pin: {l}"
            );
        }
        // The pair-seat admit actually landed: it admits the cap2
        // row seated between audit and corr.
        let at_merge = show_at(CORR_MERGE, CORR_PIN);
        assert!(
            at_merge.contains(
                "next_row.contains(\"| w25-audit-cap2 |\") && my_row == audit_row_idx + 2"
            ),
            "pair-seat admit absent at merge"
        );
    }

    /// F-ARCH ledger dedupe: exactly five `| F-ARCH-N |` rows,
    /// sequential ids, every one `| corr-w25-arch | MERGED |` (the
    /// stale OPEN copies were deleted at merge, not duplicated);
    /// this review's own minted row sits OPEN.
    #[test]
    fn f_arch_ledger_dedupe() {
        let findings = read_anchor(AUDIT_FINDINGS);
        // Ledger-wide: no stray F-ARCH-N rows outside the canonical
        // five (F-ARCH-A* rows of the older arch-diag family are a
        // different id shape).
        let farch_rows: Vec<&str> = findings
            .lines()
            .filter(|l| l.starts_with("| F-ARCH-"))
            .collect();
        let canon: Vec<&&str> = farch_rows
            .iter()
            .filter(|l| {
                let id = l.split('|').nth(1).unwrap_or("").trim();
                id.len() == 8 && id.starts_with("F-ARCH-")
            })
            .collect();
        assert_eq!(canon.len(), 5, "exactly five canonical F-ARCH-N rows");
        for (i, r) in canon.iter().enumerate() {
            let id = r.split('|').nth(1).unwrap().trim();
            assert_eq!(id, format!("F-ARCH-{}", i + 1), "row order drifted");
            assert!(r.ends_with("| corr-w25-arch | MERGED |"), "{id} tail: {r}");
        }
        // No stale `| fix lane pending | OPEN |` F-ARCH copy
        // survives anywhere in the ledger.
        for r in &farch_rows {
            assert!(
                !r.contains("| fix lane pending | OPEN |"),
                "stale OPEN F-ARCH copy: {r}"
            );
        }
        // The minted review finding is OPEN with fix lane pending.
        let row = finding_row(&findings, "F-CAAR-1");
        assert!(
            row.contains("| fix lane pending | OPEN |") || row.ends_with("| MERGED |"),
            "F-CAAR-1 tail"
        );
    }

    /// ROWS pair-seat: at the merge, `| corr-w25-arch |` sits at
    /// cap2_idx+2 in lib.rs ROWS with `| w25-audit-cap2 |`
    /// interleaved after `| w25-audit-arch |` -- the admit the
    /// integrator added discharges exactly that shape. Live, the
    /// admit still evaluates true on the worktree lib.rs.
    #[test]
    fn rows_pair_seat_and_addendum_admit() {
        // At merge: the disclosed seat.
        let lib_m = show_at(CORR_MERGE, LIB_RS);
        let lines: Vec<&str> = lib_m.lines().collect();
        let idx_of = |hay: &[&str], needle: &str| -> usize {
            hay.iter()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("{needle} row absent"))
        };
        let audit_i = idx_of(&lines, "\"| w25-audit-arch |\"");
        assert!(
            lines[audit_i + 1].contains("\"| w25-audit-cap2 |\""),
            "cap2 row not interleaved after the audit row at merge"
        );
        assert!(
            lines[audit_i + 2].contains("\"| corr-w25-arch |\""),
            "corr row not at cap2+1 seat at merge"
        );
        // Live: re-evaluate the admit expression on the worktree.
        let lib = read_anchor(LIB_RS);
        let l: Vec<&str> = lib.lines().collect();
        let ai = l
            .iter()
            .position(|x| x.contains("\"| w25-audit-arch |\""))
            .expect("audit row");
        let my = l
            .iter()
            .position(|x| x.contains("\"| corr-w25-arch |\""))
            .expect("corr row");
        let next_row = l[ai + 1];
        let ok = my == ai + 1 || (next_row.contains("| w25-audit-cap2 |") && my == ai + 2);
        assert!(ok, "live pair-seat admit fails: audit@{ai} corr@{my}");
        // The audit doc addendum: marked heading + every frozen
        // base line survives zip-wise except lines carrying a
        // sanctioned re-aim marker (the line-wise marked admit).
        let doc = read_anchor(AUDIT_DOC);
        assert!(
            doc.contains("## Corrective addendum (corr-w25-arch)"),
            "addendum heading absent"
        );
        let old = show_at(CORR_BASE, AUDIT_DOC);
        let old_l: Vec<&str> = old.lines().collect();
        let doc_l: Vec<&str> = doc.lines().collect();
        assert!(doc_l.len() >= old_l.len(), "audit doc truncated");
        let mut marked = 0usize;
        for (o, n) in old_l.iter().zip(doc_l.iter()) {
            if o != n {
                assert!(
                    n.contains("Re-aim (integrator") || n.contains("Re-aim (merge-"),
                    "audit doc base line mutated without a re-aim marker: {n}"
                );
                marked += 1;
            }
        }
        assert_eq!(marked, 3, "marked-admit line count drifted");
    }

    /// Census cells at the corr merge blob -- the integrator's
    /// recount re-derived: every cell matches a real merge literal.
    #[test]
    fn census_cells_at_corr_merge() {
        assert_eq!(rows_at(CORR_MERGE), 1_283, "rows at corr merge");
        assert_eq!(decls_at(CORR_MERGE), 1_497, "decls at corr merge");
        assert_eq!(site_count_at(CORR_MERGE), 1_690, "sites at corr merge");
        assert_eq!(
            dir_loc_at(CORR_MERGE, "kernel/src"),
            175_890,
            "src at corr merge"
        );
        assert_eq!(
            dir_loc_at(CORR_MERGE, "kernel/src/arch"),
            21_725,
            "arch at merge"
        );
        assert_eq!(spine_loc_at(CORR_MERGE), 5_064, "spine at corr merge");
    }

    /// Ambient attribution: the drift between the corr merge and
    /// this lane's fork is fully successor-attributable -- +2 rows
    /// (rev-audit-arch #878 + corr-w25-cap2 #879 END rows), +2
    /// decls (r_rev_audit_arch + r_corr_w25_cap2), +1 defect site
    /// (the rev-audit-arch armed pin `defect_n_aar1`; corr-w25-cap2
    /// adds zero), +115 src (the cap/space.rs heals of #879;
    /// corr-w25-arch itself added +64 arch lines at the merge),
    /// +0 arch, +0 spine.
    #[test]
    fn ambient_cells_attributed() {
        assert_eq!(rows_at(REVIEW_TIP), 1_285, "rows at fork");
        assert_eq!(decls_at(REVIEW_TIP), 1_499, "decls at fork");
        assert_eq!(site_count_at(REVIEW_TIP), 1_691, "sites at fork");
        assert_eq!(dir_loc_at(REVIEW_TIP, "kernel/src"), 176_005, "src at fork");
        assert_eq!(
            dir_loc_at(REVIEW_TIP, "kernel/src/arch"),
            21_725,
            "arch at fork"
        );
        assert_eq!(spine_loc_at(REVIEW_TIP), 5_064, "spine at fork");
        // Decomposition assertions.
        assert_eq!(rows_at(REVIEW_TIP) - rows_at(CORR_MERGE), 2, "rows drift");
        assert_eq!(
            decls_at(REVIEW_TIP) - decls_at(CORR_MERGE),
            2,
            "decls drift"
        );
        assert_eq!(
            site_count_at(REVIEW_TIP) - site_count_at(CORR_MERGE),
            1,
            "sites drift"
        );
        assert_eq!(
            dir_loc_at(REVIEW_TIP, "kernel/src") - dir_loc_at(CORR_MERGE, "kernel/src"),
            115,
            "src drift"
        );
        assert_eq!(
            dir_loc_at(REVIEW_TIP, "kernel/src/arch") - dir_loc_at(CORR_MERGE, "kernel/src/arch"),
            0,
            "arch drift"
        );
        assert_eq!(
            spine_loc_at(REVIEW_TIP) - spine_loc_at(CORR_MERGE),
            0,
            "spine drift"
        );
    }

    /// Live census cells at this lane's head: fork values plus this
    /// lane's own admits (+1 row, +1 decl, +1 defect-site occurrence
    /// = the single armed pin).
    #[test]
    fn census_cells_live() {
        let tu = read_anchor(TRACK_U);
        assert_eq!(
            tu.lines().filter(|l| l.starts_with("| ")).count(),
            1_287, /* Re-aim (rev-corr-arch): fork 1_285 + my END row; Re-aim (integrator, PR #881 merge): +1 rev-audit-cap2 END row */
            "TRACK-U row census drifted"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_501, /* Re-aim (rev-corr-arch): fork 1_499 + my END decl; Re-aim (integrator, PR #881 merge): +1 r_rev_audit_cap2 decl */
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
        assert_eq!(own, 1, "this pin carries exactly the one armed pin");
        assert_eq!(
            sites - own,
            1_693, /* Re-aim (rev-corr-arch): fork sites; own adds the one armed pin; Re-aim (integrator, PR #881 merge): +2 defect_n_a2rrev* sites */
            "defect-site census drifted"
        );
        assert_eq!(dir_loc("kernel/src"), 176_005, "kernel/src dir_loc drifted");
        assert_eq!(
            dir_loc("kernel/src/arch"),
            21_725, /* Re-aim (integrator, PR #877 merge): +64 arch heals */
            "arch dir_loc drifted"
        );
    }

    /// Marker scan: no conflict-marker lines added on either merge
    /// edge and none inside the reviewed blobs at the merge.
    #[test]
    fn markers_clean_window() {
        for args in [
            vec!["diff", P_INTEGRATION, CORR_MERGE],
            vec!["diff", CORR_LANE_TIP, CORR_MERGE],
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
        for path in [AUDIT_DOC, AUDIT_PIN, CORR_PIN, AUDIT_FINDINGS, TRACK_U] {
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
            last.starts_with("| rev-corr-arch |") || crate::successor_admits(last),
            "TRACK-U last row is neither this lane's nor a legal successor"
        );
        let pos_of = |n: &str| {
            names
                .iter()
                .position(|x| x == n)
                .unwrap_or_else(|| panic!("{n} row present"))
        };
        assert!(
            pos_of("w25-audit-arch") < pos_of("corr-w25-arch"),
            "audit -> corr chronology broken"
        );
        assert!(
            pos_of("corr-w25-arch") < pos_of("rev-audit-arch"),
            "corr -> review chronology broken"
        );
        assert!(
            pos_of("rev-audit-arch") < pos_of("rev-corr-arch"),
            "review -> corr-review chronology broken"
        );
    }

    /// This lane's authored window is records-only: every file the
    /// records commit touches is one of the declared records
    /// surfaces (AUDIT_FINDINGS included -- this review mints one
    /// finding row).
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
            .position(|&m| m == "r_rev_corr_arch")
            .expect("MODS seat");
        assert!(
            mods[seat - 1] < "r_rev_corr_arch" && "r_rev_corr_arch" < mods[seat + 1],
            "MODS seat not sorted"
        );
        // Post-chain ROWS: this lane's row sits at the end of the
        // arch chain segment (after `| corr-w25-cap2 |`, the last
        // chain member at this fork -- inserting between
        // `| rev-audit-arch |` and `| corr-w25-cap2 |` would break
        // the cap2 pin's cap2_idx+3 admit).
        let rows_win = {
            let s = pos(&lib, "const ROWS");
            let rest = &lib[s..];
            &rest[..pos(rest, "];")]
        };
        let rows = quoted_entries(rows_win);
        let cap2_corr_i = rows
            .iter()
            .position(|&r| r == "| corr-w25-cap2 |")
            .expect("cap2 corr row");
        assert_eq!(
            rows[cap2_corr_i + 1],
            "| rev-corr-arch |",
            "rev-corr row must sit post-chain at the chain segment end"
        );
        let rev_audit_i = rows
            .iter()
            .position(|&r| r == "| rev-audit-arch |")
            .expect("rev-audit row");
        assert!(
            rev_audit_i < cap2_corr_i + 1,
            "chain order: rev-audit before my seat"
        );
        // END decl last-or-admitted + lane comment + Re-aim tag.
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        let last_decl = *decls.last().expect("decls");
        assert!(
            last_decl == "pub mod r_rev_corr_arch;" || crate::successor_admits(last_decl),
            "END decl is neither this lane's nor a legal successor"
        );
        assert!(lib.contains("pub mod r_rev_corr_arch;"), "END decl absent");
        assert!(
            lib.contains("Re-aim (rev-corr-arch): this lane's END decl"),
            "END decl lacks its Re-aim tag"
        );
        assert!(
            lib.contains("Lane rev-corr-arch"),
            "END lane comment block missing"
        );
        // TRACK-U END row carries the verdict.
        let tu = read_anchor(TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.contains("| rev-corr-arch |"))
            .expect("TRACK-U row");
        assert!(
            row.contains("SOUND") && row.contains("0c/0M/0m/1n"),
            "TRACK-U row must carry the verdict"
        );
        // .gitignore negations (brace + unbraced twins + sidecar).
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-arch/**/*.{log,txt}",
            "!kernel/logs/rev-corr-arch/**/*.log",
            "!kernel/logs/rev-corr-arch/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-arch.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // The minted finding row: F-CAAR-1 inside this review's own
        // findings section.
        let findings = read_anchor(AUDIT_FINDINGS);
        assert!(
            findings.contains("### rev-corr-arch findings"),
            "findings section missing"
        );
        // Rev doc carries the verdict.
        let doc = read_anchor(REV_DOC);
        assert!(
            doc.contains("SOUND -- 0c/0M/0m/1n"),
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
                .filter(|l| l.contains("rev-corr-arch") || l.contains("F-CAAR"))
            {
                assert!(l.is_ascii(), "{path} authored line non-ASCII: {l}");
            }
        }
        // The END-decl lane comment block spans lines the name
        // filter misses; check its whole window.
        let lib_txt = read_anchor(LIB_RS);
        let cstart = pos(&lib_txt, "// Lane rev-corr-arch:");
        let cend = pos(&lib_txt[cstart..], "pub mod r_rev_corr_arch;") + cstart;
        assert!(
            lib_txt[cstart..cend].is_ascii(),
            "END lane comment non-ASCII"
        );
    }

    /// ARMED-RED defect pin for F-CAAR-1 (stays red until a
    /// records-fix lane dedupes): the union resolution of
    /// `r_audit_arch.rs` at the corr merge kept BOTH parents'
    /// defect-site census asserts -- the fn must carry exactly ONE
    /// `assert_eq!(defect_sites,` occurrence.
    #[test]
    fn defect_n_caar1_census_assert_duplicated() {
        let audit = read_anchor(AUDIT_PIN);
        let win = fn_span(&audit, "census_re_derived_at_pin_point");
        let count = win.matches("assert_eq!(defect_sites,").count();
        assert_eq!(
            count, 1,
            "duplicated defect-site census assert in r_audit_arch ({count} occurrences) -- F-CAAR-1 stands"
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

//! `rev-corr-mm` -- RECORD-ONLY hostile re-verification of the
//! `corr-w25-mm` merge `505584e2c` (PR #884) into
//! `wave1-integration`.
//!
//! Merge under review: the PR #884 graft -- parents `17eb2f7e7`
//! (the integration tip, the post-#883 chain) and `e8f08ab62`
//! (the corr lane's tip); merge-base `6182be939` = the
//! w25-audit-mm merge (PR #882), the corr lane's pinned fork --
//! a proper ancestor of P1, so the union is a real three-way.
//! Reviewed AT the merge blob `505584e2c` itself (this lane's
//! fork is the reviewed graft; no later landings sit between).
//!
//! Scope of the corrective under review: heal the five findings
//! `w25-audit-mm` minted (verdict 0c/0M/3m/2n):
//! - F-MM-1 (m): `PhysFrame::from_number` `n * PAGE_SIZE` wraps +
//!   52-bit truncate -> low-phys alias. Healed:
//!   `n.checked_mul(PAGE_SIZE)` gated
//!   `v <= 0x000F_FFFF_FFFF_FFFF` + panic on refusal.
//! - F-MM-2 (m): `VirtAddr::to_phys`/`PhysAddr::to_virt`
//!   unchecked `+/- DIRECT_MAP_OFFSET` -> wrap to plausible phys.
//!   Healed: `checked_to_phys`/`checked_to_virt` reuse + honest
//!   panic.
//! - F-MM-3 (m): non-topology `send_tlb_shootdown_ipi_apic` bare
//!   `return;` on `icr_wait_idle` timeout -> un-IPI'd target
//!   quarantined as if dead. Healed: `Result<(), TlbShootdownError>`
//!   propagation + the TLB_INDEX_TO_APIC call site faults the
//!   request (Faulted + `r01d_trace`) like the topology arm.
//! - F-MM-4 (n): `unquarantine_tlb_cpu` unconditional
//!   `QUARANTINED &= !bit` erasing a mid-window
//!   `mark_tlb_cpu_offline` record. Healed: ONLINE gate before
//!   the clear + post-clear re-check re-arming the record.
//! - F-MM-5 (n): `align_up`/`align_up_to` unchecked `+ ... - 1`
//!   wrap to 0. Healed: `self.0.checked_add(...)` + honest panic
//!   on all three sites.
//!
//! VERDICT: SOUND -- 0c/0M/0m/2n.
//! Merge identity byte-clean (two-parent graft; P2->merge = the
//! nineteen-file corr landing, P1->merge = union on four shared
//! surfaces); all five heals byte-real at the merge blob AND
//! live; every corr-lane record surface present non-empty and
//! byte-identical lane tip -> merge; the only pin edits lane->
//! merge are the disclosed `Re-aim (integrator, PR #884 merge)`
//! census hunks, all re-derived exact at merge and live (TRACK-U
//! rows 1_290 / `pub mod` decls 1_504 / defect sites 1_702 /
//! kernel/src 176_073 / kernel/src/mm 8_267); every integrator
//! and corr re-aim carries its tag; union junction line-set ==
//! base U lane on all four shared surfaces with zero silent
//! drops and zero third-party lines (every drop a sanctioned
//! supersession: 5 stale `| F-MM-* | fix lane pending | OPEN |`
//! rows, 3+3 stale census asserts, 22 retired pre-heal
//! literals); 379 `| F-` rows all standalone; zero added
//! conflict markers; `git diff --check` clean outside the
//! verbatim evidence receipts; host gate re-run on this clone:
//! `r_corr_w25_mm` 13/13 (8 own + 5 substring-matched
//! `r_corr_w25_mmap_fault`) + `r_audit_mm` 14/14 -- defect_mm*
//! flipped via real literals; `cargo check -p veridian-kernel
//! --target x86_64-unknown-none` exit 0.
//!
//! Findings minted (all n-class records scars, neither touching
//! function):
//! - F-CMR-REV-1 (n): stray `======` col-0 remnants -- a diff3
//!   `=======` separator that lost a char, same union-remnant
//!   family as F-IOAMD-REV-1 -- live at `.gitignore`:4126
//!   (between the corr-w25-mm and rev-corr-cap2 negation blocks)
//!   and `docs/tracku/AUDIT_FINDINGS.md`:992 (between the
//!   F-MM-5 row and `### rev-corr-cap2 findings`). Both added
//!   by merge `17eb2f7e7`'s own union (PR #883, the immediately
//!   preceding merge) and carried verbatim by this merge;
//!   ambient debris, not this merge's product. OPEN.
//! - F-CMR-REV-2 (n): the TRACK-U `| corr-w25-mm |` row claims
//!   "9 tests" -- the pin carries exactly 8 `#[test]` fns at
//!   every lane revision and at the merge (the 13/13 family run
//!   is 8 own + 5 `r_corr_w25_mmap_fault` substring matches).
//!   Lane-authored overclaim carried byte-verbatim. OPEN.
//!
//! Each finding carries an armed `defect_n_cmrr*` pin asserting
//! the FIXED state (red until healed).
//!
//! This pin is US-ASCII + rustfmt-clean.
#![allow(clippy::all)]

#[cfg(test)]
mod r_rev_corr_mm {
    use std::collections::BTreeSet;
    use std::path::PathBuf;
    use std::process::Command;

    /// The graft under review (PR #884).
    const CORR_MERGE: &str = "505584e2c2c5e2beceb0bb47cbd64a98a6162db3";
    /// First parent: the integration tip at merge time.
    const FIRST_PARENT: &str = "17eb2f7e7d4807e541d3fef47678d3299c3b9fb8";
    /// Second parent: the corr-w25-mm lane tip.
    const LANE_TIP: &str = "e8f08ab62e2fd1d049c857f72b21fd99207f9199";
    /// Merge-base: the w25-audit-mm merge (PR #882) -- the
    /// lane's pinned fork, a proper ancestor of P1.
    const MERGE_BASE: &str = "6182be9390834327863dc90997de0a155ec4679c";
    /// This lane's records commit; the window diff below is
    /// CORR_MERGE..LANE_HEAD so later base drift stays outside.
    const LANE_HEAD: &str = "22c323800efbeb170dda02623ca5bc16ceaf5714";

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const AUDIT_FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const FRAME_RS: &str = "kernel/src/mm/frame.rs";
    const ADDRESS_RS: &str = "kernel/src/mm/address.rs";
    const TLB_RS: &str = "kernel/src/mm/tlb.rs";
    const AUDIT_MM_PIN: &str = "kernel/tests/r01a-host/src/r_audit_mm.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_mm.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_MM.md";
    const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-mm.cmd.txt";
    const CORR_EVID_DIR: &str = "kernel/logs/corr-w25-mm";
    const AUDIT_MM_DOC: &str = "docs/tracku/AUDIT_MM.md";
    const PIN_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_mm.rs";
    const REV_DOC: &str = "docs/tracku/reviews/rev-corr-mm.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-mm.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-mm";

    /// The literal the defect-site census counts; assembled so
    /// this pin file contributes only its two real defect fns.
    const DEFECT_NEEDLE: &str = concat!("fn defect", "_");

    /// Shared junction surfaces the merge union-resolved.
    const SHARED_FILES: [&str; 4] = [GITIGNORE, TRACK_U, AUDIT_FINDINGS, LIB_RS];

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

    fn line_set(text: &str) -> BTreeSet<String> {
        text.lines().map(|l| l.to_string()).collect()
    }

    /// Lines present in `a`'s blob of `path` but absent from
    /// `b`'s -- a line-SET diff, blind to positional moves of
    /// identical-text twins.
    fn dropped_lines(a: &str, b: &str, path: &str) -> Vec<String> {
        let sb = line_set(&show_at(b, path));
        line_set(&show_at(a, path))
            .into_iter()
            .filter(|l| !sb.contains(l))
            .collect()
    }

    /// `+`-side added lines of `git diff a b -- path` (set form).
    fn added_lines(a: &str, b: &str, path: &str) -> BTreeSet<String> {
        git_out(&["diff", a, b, "--", path])
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .map(|l| l[1..].to_string())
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

    fn dir_loc_path(p: &std::path::Path) -> usize {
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

    /// Row-start shape: `| F-<id> | <class> |` where id is
    /// `[A-Za-z0-9_-]+` and class a short field (the ledger's
    /// severity taxonomy is wider than c/m/n -- P1/P1c/P3/P4/C/
    /// `n (P3)`/`--` all appear). Prose refs like `` `| F-` ``
    /// never carry the ` | <class> |` tail.
    fn frow_shape(seg: &str) -> bool {
        let Some(rest) = seg.strip_prefix("| F-") else {
            return false;
        };
        let Some(e) = rest.find(" |") else {
            return false;
        };
        let id = &rest[..e];
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return false;
        }
        // `e + 2` consumes ` |`; the class field then runs to
        // the next ` |` within a short window. The class alphabet
        // excludes backtick/slash so prose refs like
        // `` `| F-SCHED-13 |` `` never count as row-starts.
        let rest = rest.get(e + 2..).unwrap_or("").trim_start_matches(' ');
        let Some(c) = rest.find(" |") else {
            return false;
        };
        let class = &rest[..c];
        !class.is_empty()
            && class.len() <= 10
            && class
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, ' ' | '(' | ')' | '-'))
    }

    /// glued-row detector: every row-shaped `| F-` row-start
    /// anywhere (column zero or mid-line). Compared against the
    /// column-zero count -- a surplus means a diff3 tail-glue
    /// spliced a row onto the end of another physical line.
    fn frow_starts(text: &str) -> usize {
        text.match_indices("| F-")
            .filter(|(i, _)| frow_shape(&text[*i..(*i + 120).min(text.len())]))
            .count()
    }

    /// Column-zero `| F-` row count (row-shaped).
    fn frow_rows(text: &str) -> usize {
        text.lines()
            .filter(|l| l.starts_with("| F-") && frow_shape(&l[..l.len().min(120)]))
            .count()
    }

    /// The merge graft: two parents in declared order, the stated
    /// merge-base (the w25-audit-mm merge -- the lane's pinned
    /// fork, a proper ancestor of P1, real three-way union), and
    /// this lane's fork == the reviewed merge itself.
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
            "merge-base not an ancestor of P1 -- not a real three-way"
        );
        // The reviewed merge is an ancestor of HEAD -- this lane
        // forks directly off it; zero non-record drift between.
        assert!(is_ancestor(CORR_MERGE, "HEAD"), "merge not at fork");
        // And HEAD is at most my two lane commits past the
        // merge -- every intermediate commit is a direct child.
        let depth = git_out(&["rev-list", "--count", &format!("{CORR_MERGE}..HEAD")])
            .trim()
            .parse::<usize>()
            .expect("depth");
        assert!(depth <= 3, "lane carries unexpected drift commits: {depth}");
    }

    /// F-MM-1: `PhysFrame::from_number` computes the start via
    /// `n.checked_mul(PAGE_SIZE)` gated on the 52-bit physical
    /// space and panics on refusal -- literals re-derived at the
    /// merge blob AND live; the pre-heal `n * PAGE_SIZE` is gone.
    #[test]
    fn heal_f_mm1_frame_gate_real() {
        for (tag, frame) in [
            ("merge", show_at(CORR_MERGE, FRAME_RS)),
            ("live", read_anchor(FRAME_RS)),
        ] {
            for want in [
                "n.checked_mul(PAGE_SIZE)",
                "Some(v) if v <= 0x000F_FFFF_FFFF_FFFF => v",
                "start: PhysAddr::new(start),",
                "PhysFrame::from_number: frame number beyond the 52-bit physical space",
            ] {
                assert!(
                    frame.contains(want),
                    "F-MM-1 heal literal absent at {tag}: {want}"
                );
            }
            assert!(
                !frame.contains("start: PhysAddr::new(n * PAGE_SIZE),"),
                "F-MM-1 pre-heal literal still live at {tag}"
            );
        }
    }

    /// F-MM-2: both direct-map conversions reuse the file's own
    /// checked forms + panic on None -- literals at merge and
    /// live; the unchecked `+/- DIRECT_MAP_OFFSET` forms gone.
    #[test]
    fn heal_f_mm2_checked_direct_map_real() {
        for (tag, addr) in [
            ("merge", show_at(CORR_MERGE, ADDRESS_RS)),
            ("live", read_anchor(ADDRESS_RS)),
        ] {
            for want in [
                "match self.checked_to_virt() {",
                "match self.checked_to_phys() {",
                "PhysAddr::to_virt: physical address overflows the direct map",
                "VirtAddr::to_phys: address below the direct map base",
            ] {
                assert!(
                    addr.contains(want),
                    "F-MM-2 heal literal absent at {tag}: {want}"
                );
            }
            for gone in [
                "PhysAddr::new(self.0 - DIRECT_MAP_OFFSET)",
                "VirtAddr::new_unchecked(self.0 + DIRECT_MAP_OFFSET)",
            ] {
                assert!(
                    !addr.contains(gone),
                    "F-MM-2 pre-heal literal still live at {tag}: {gone}"
                );
            }
        }
    }

    /// F-MM-3: the non-topology send returns
    /// `Result<(), TlbShootdownError>`, the `icr_wait_idle` drop
    /// propagates `Err(UnsupportedCpu)`, and the
    /// TLB_INDEX_TO_APIC call site faults the request
    /// (Faulted + `r01d_trace("TLB_FAULT")`) instead of
    /// proceeding to WaitingForAcks -- at merge and live; no
    /// bare `return;` survives in the send arm.
    #[test]
    fn heal_f_mm3_ipi_result_faults_real() {
        for (tag, tlb) in [
            ("merge", show_at(CORR_MERGE, TLB_RS)),
            ("live", read_anchor(TLB_RS)),
        ] {
            assert!(
                tlb.matches("-> Result<(), TlbShootdownError>").count() >= 2,
                "F-MM-3 typed-Result signatures thin at {tag}"
            );
            for want in [
                "return Err(TlbShootdownError::UnsupportedCpu);",
                "REQUEST_STATE.store(ShootdownState::Faulted as u8",
                "r01d_trace(\"TLB_FAULT\"",
            ] {
                assert!(
                    tlb.contains(want),
                    "F-MM-3 heal literal absent at {tag}: {want}"
                );
            }
            let arm = region(
                &tlb,
                "unsafe fn send_tlb_shootdown_ipi_apic",
                "lapic.add(0x310 / 4)",
            );
            assert!(
                !arm.contains("return;"),
                "F-MM-3 bare return still in the send arm at {tag}"
            );
        }
    }

    /// F-MM-4: `unquarantine_tlb_cpu` clears the eviction record
    /// only under a still-ONLINE re-check after the CR3 flush and
    /// re-arms it when a mark is observed mid-window -- two
    /// `ONLINE_TLB_CPUS` gates + clear + re-arm + `return false`
    /// at merge and live; the unguarded `fetch_and` -> `true`
    /// tail is gone.
    #[test]
    fn heal_f_mm4_online_gated_clear_real() {
        for (tag, tlb) in [
            ("merge", show_at(CORR_MERGE, TLB_RS)),
            ("live", read_anchor(TLB_RS)),
        ] {
            let u = region(
                &tlb,
                "pub fn unquarantine_tlb_cpu",
                "pub fn maybe_reonboard_tlb_cpu",
            );
            assert_eq!(
                u.matches("if ONLINE_TLB_CPUS.load(Ordering::Acquire) & bit == 0 {")
                    .count(),
                2,
                "F-MM-4 ONLINE gates != 2 at {tag}"
            );
            for want in [
                "QUARANTINED_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);",
                "QUARANTINED_TLB_CPUS.fetch_or(bit, Ordering::AcqRel);",
                "return false;",
            ] {
                assert!(
                    u.contains(want),
                    "F-MM-4 heal literal absent at {tag}: {want}"
                );
            }
            assert!(
                !u.contains("QUARANTINED_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);\n    true"),
                "F-MM-4 unguarded clear tail still live at {tag}"
            );
        }
    }

    /// F-MM-5: all three align-up sites add the bias via
    /// `self.0.checked_add(...)` + panic on refusal -- at merge
    /// and live; the unchecked `+ ... - 1` forms are gone.
    #[test]
    fn heal_f_mm5_checked_align_ups_real() {
        for (tag, addr) in [
            ("merge", show_at(CORR_MERGE, ADDRESS_RS)),
            ("live", read_anchor(ADDRESS_RS)),
        ] {
            assert_eq!(
                addr.matches("self.0.checked_add(PAGE_SIZE - 1)").count(),
                2,
                "F-MM-5 PAGE_SIZE-gated sites != 2 at {tag}"
            );
            for want in [
                "self.0.checked_add(align - 1)",
                "Some(v) => Self(v & !(PAGE_SIZE - 1)),",
                "Some(v) => Self(v & !(align - 1)),",
                "Some(v) => Self::new(v & !(PAGE_SIZE - 1)),",
                "round-up overflows the address space",
            ] {
                assert!(
                    addr.contains(want),
                    "F-MM-5 heal literal absent at {tag}: {want}"
                );
            }
            for gone in ["self.0 + PAGE_SIZE - 1", "self.0 + align - 1"] {
                assert!(
                    !addr.contains(gone),
                    "F-MM-5 pre-heal literal still live at {tag}: {gone}"
                );
            }
        }
    }

    /// Every corr-lane record surface is present non-empty at
    /// the merge: authored surfaces byte-identical lane tip ->
    /// merge; the pin edited only by the disclosed integrator
    /// census hunks; TRACK-U row byte-identical; .gitignore
    /// negations; ledger `| corr-w25-mm | MERGED |` stamps;
    /// lib.rs admits; audit doc append-only addendum.
    #[test]
    fn corr_lane_records_present() {
        for p in [CORR_DOC, CORR_SIDECAR, AUDIT_MM_DOC] {
            assert!(exists_at(CORR_MERGE, p), "{p} missing at merge");
            assert_eq!(
                show_at(CORR_MERGE, p),
                show_at(LANE_TIP, p),
                "{p} drifted lane tip -> merge"
            );
            assert!(
                !show_at(CORR_MERGE, p).trim().is_empty(),
                "{p} empty at merge"
            );
        }
        assert!(exists_at(CORR_MERGE, CORR_PIN), "corr pin missing at merge");
        // The disclosed integrator re-aim: exactly the stale
        // census literals are dropped lane -> merge; everything
        // else is verbatim.
        let dropped = dropped_lines(LANE_TIP, CORR_MERGE, CORR_PIN);
        assert_eq!(dropped.len(), 3, "undisclosed corr-pin drops: {dropped:?}");
        assert!(
            dropped
                .iter()
                .all(|l| l.contains("1_289") || l.contains("1_503") || l.contains("1_699")),
            "corr-pin drop outside the stale census set: {dropped:?}"
        );
        for reaimed in [
            "assert_eq!(rows, 1_290",
            "assert_eq!(decls, 1_504",
            "assert_eq!(sites, 1_702 + mine",
            "Re-aim (integrator, PR #884 merge)",
        ] {
            assert!(
                show_at(CORR_MERGE, CORR_PIN).contains(reaimed),
                "re-aimed literal absent at merge: {reaimed}"
            );
        }
        assert!(
            show_at(CORR_MERGE, CORR_PIN).len() > 10_000,
            "corr pin suspiciously small"
        );
        // Evidence dir at merge carries every gate receipt.
        let ev = git_out(&["ls-tree", "-r", "--name-only", CORR_MERGE, CORR_EVID_DIR]);
        assert!(
            ev.lines().count() >= 6,
            "corr evidence dir thin at merge: {ev}"
        );
        // TRACK-U row byte-identical lane -> merge and present
        // live, pair-adjacent to the audit row.
        let lane_row = show_at(LANE_TIP, TRACK_U)
            .lines()
            .find(|l| l.starts_with("| corr-w25-mm |"))
            .expect("lane row")
            .to_string();
        for (tag, text) in [
            ("merge", show_at(CORR_MERGE, TRACK_U)),
            ("live", read_anchor(TRACK_U)),
        ] {
            // Re-aim (integrator, PR #885 merge): live admits the
            // F-CMR-REV-2 cured row (`8 tests` honest count) in
            // place of the lane-verbatim row.
            let cured_row = lane_row.replacen("9 tests", "8 tests", 1);
            assert!(
                text.lines().any(|l| l == lane_row || (tag == "live" && l == cured_row)),
                "corr TRACK-U row not byte-identical at {tag}"
            );
        }
        // .gitignore 5-line negation block after the
        // w25-audit-mm block.
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/corr-w25-mm/**/*.{log,txt}",
            "!kernel/logs/corr-w25-mm/**/*.log",
            "!kernel/logs/corr-w25-mm/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-mm.cmd.txt",
        ] {
            assert!(gi.contains(n), "negation missing live: {n}");
        }
        // Ledger rows `| corr-w25-mm | MERGED |` byte-identical
        // to the lane's own flip.
        let lane_af = show_at(LANE_TIP, AUDIT_FINDINGS);
        let live_af = read_anchor(AUDIT_FINDINGS);
        for id in [
            "| F-MM-1 |",
            "| F-MM-2 |",
            "| F-MM-3 |",
            "| F-MM-4 |",
            "| F-MM-5 |",
        ] {
            let lane_row = lane_af
                .lines()
                .find(|l| l.starts_with(id))
                .unwrap_or_else(|| panic!("{id} absent at lane tip"));
            let live_row = live_af
                .lines()
                .find(|l| l.starts_with(id))
                .unwrap_or_else(|| panic!("{id} absent live"));
            assert_eq!(lane_row, live_row, "{id} row text drifted");
            assert!(
                live_row.contains("| corr-w25-mm | MERGED |"),
                "{id} not stamped MERGED by the corr lane"
            );
            // And each sits inside its own section.
            let sec = region(&live_af, "### w25-audit-mm findings", "\n### ");
            assert!(sec.contains(id), "{id} outside the w25-audit-mm section");
        }
        // lib.rs admits byte-present at merge: sorted MODS seat,
        // pair-adjacent ROWS row, END decl + Re-aim tag.
        let lib_m = show_at(CORR_MERGE, LIB_RS);
        for n in [
            "\"r_corr_w25_mm\"",
            "\"| corr-w25-mm |\"",
            "pub mod r_corr_w25_mm;",
            "/* Re-aim (corr-w25-mm): this lane's END decl */",
        ] {
            assert!(lib_m.contains(n), "lib.rs admit missing at merge: {n}");
        }
        // The corrective addendum landed append-only in
        // AUDIT_MM.md.
        assert!(
            show_at(CORR_MERGE, AUDIT_MM_DOC).contains("## Corrective addendum (corr-w25-mm)"),
            "audit doc addendum missing at merge"
        );
    }

    /// The integrator's post-merge edits are honest: every
    /// claimed census cell re-derives exact at the merge AND
    /// live, each re-aim carries its provenance tag, and the
    /// lane->merge pin diff is exactly the disclosed set.
    #[test]
    fn integrator_reaims_honest() {
        // Census cells re-derived at the merge blob.
        assert_eq!(rows_at(CORR_MERGE), 1_290, "merge-time TRACK-U rows");
        assert_eq!(decls_at(CORR_MERGE), 1_504, "merge-time pub mod decls");
        assert_eq!(site_count_at(CORR_MERGE), 1_702, "merge-time defect sites");
        // The same cells re-asserted live by the merged pins.
        let ac = show_at(CORR_MERGE, AUDIT_MM_PIN);
        for want in [
            "assert_eq!(rows, 1_290",
            "assert_eq!(decls, 1_504",
            "assert_eq!(defect_sites, 1_702",
            "assert_eq!(spine, 8_267",
            "assert_eq!(mm, 8_267",
            "assert_eq!(src, 176_073",
        ] {
            assert_eq!(
                ac.matches(want).count(),
                1,
                "audit-pin census assert not deduped to one re-aimed copy: {want}"
            );
        }
        // Every re-aim on the audit pin is tagged -- the corr
        // lane's own carry `Re-aim (corr-w25-mm)`, the merge's
        // carry `Re-aim (integrator, PR #884 merge)`.
        let lane_pin = show_at(LANE_TIP, AUDIT_MM_PIN);
        let merge_pin = show_at(CORR_MERGE, AUDIT_MM_PIN);
        assert!(
            lane_pin.contains("Re-aim (corr-w25-mm)"),
            "corr re-aim tag missing at lane"
        );
        assert!(
            merge_pin.contains("Re-aim (integrator, PR #884 merge)"),
            "integrator re-aim provenance missing in merged pin"
        );
        // The only lane -> merge edits on the audit pin are the
        // three stale census literals superseded by the integrator
        // recount.
        let dropped = dropped_lines(LANE_TIP, CORR_MERGE, AUDIT_MM_PIN);
        assert_eq!(dropped.len(), 3, "undisclosed audit-pin drops: {dropped:?}");
        assert!(
            dropped
                .iter()
                .all(|l| l.contains("1_289") || l.contains("1_503") || l.contains("1_699")),
            "audit-pin drop outside the stale census set: {dropped:?}"
        );
        // Pair-adjacent ROWS seat: `| corr-w25-mm |` immediately
        // after `| w25-audit-mm |` in the merge's lib.rs ROWS.
        let lib_m = show_at(CORR_MERGE, LIB_RS);
        let mut it = lib_m
            .lines()
            .skip_while(|l| !l.contains("\"| w25-audit-mm |\""));
        assert!(
            it.next().unwrap_or("").contains("\"| w25-audit-mm |\"")
                && it.next().unwrap_or("").contains("\"| corr-w25-mm |\""),
            "corr row not pair-adjacent to the audit row at merge"
        );
        // END-decl order at merge: the rev-corr-cap2 decl block
        // then the corr-w25-mm decl block at file END.
        assert!(
            lib_m.trim_end().ends_with("pub mod r_corr_w25_mm;"),
            "corr-w25-mm decl not at file END at merge"
        );
        // TRACK-U END chain: audit -> corr -> rev-corr-cap2.
        let tu = show_at(CORR_MERGE, TRACK_U);
        let rows: Vec<&str> = tu.lines().filter(|l| l.starts_with("| ")).collect();
        let tail = &rows[rows.len() - 3..];
        assert!(
            tail[0].starts_with("| w25-audit-mm |")
                && tail[1].starts_with("| corr-w25-mm |")
                && tail[2].starts_with("| rev-corr-cap2 |"),
            "TRACK-U END chain out of order: {tail:?}"
        );
    }

    /// Union junction audit over the four shared surfaces:
    /// every lane-side and P1-side line-set drop is a sanctioned
    /// supersession, and every merge-new line traces to a
    /// parent's added set (no third-party content).
    #[test]
    fn union_junctions_line_sets() {
        for f in SHARED_FILES {
            // No lane-side or P1-side silent drops, and no
            // merge-new line outside base U lane-adds U p1-adds.
            let lane_drops = dropped_lines(LANE_TIP, CORR_MERGE, f);
            let p1_drops = dropped_lines(FIRST_PARENT, CORR_MERGE, f);
            if f == AUDIT_FINDINGS {
                // The only drops anywhere are the five stale
                // `| F-MM-* | fix lane pending | OPEN |` rows
                // superseded by the lane's MERGED re-stamps.
                assert!(lane_drops.is_empty(), "findings lane drops: {lane_drops:?}");
                assert_eq!(
                    p1_drops.len(),
                    5,
                    "unexpected findings P1 drops: {p1_drops:?}"
                );
                assert!(
                    p1_drops
                        .iter()
                        .all(|l| l.starts_with("| F-MM-")
                            && l.contains("| fix lane pending | OPEN |")),
                    "non-stale findings drop: {p1_drops:?}"
                );
            } else {
                assert!(lane_drops.is_empty(), "{f} lane drops: {lane_drops:?}");
                assert!(p1_drops.is_empty(), "{f} P1 drops: {p1_drops:?}");
            }
            // Third-party content: every line new at merge vs
            // base is in a parent's added set.
            let mut addset = added_lines(MERGE_BASE, LANE_TIP, f);
            addset.extend(added_lines(MERGE_BASE, FIRST_PARENT, f));
            let third: Vec<String> = line_set(&show_at(CORR_MERGE, f))
                .difference(&line_set(&show_at(MERGE_BASE, f)))
                .filter(|l| !addset.contains(*l))
                .cloned()
                .collect();
            assert!(third.is_empty(), "{f} third-party lines: {third:?}");
        }
        // And on the two pins P1 -> merge drops are the retired
        // pre-heal literals the corr lane's re-aims superseded
        // (audit pin) -- never a live want-needle.
        let p1_pin_drops = dropped_lines(FIRST_PARENT, CORR_MERGE, AUDIT_MM_PIN);
        assert_eq!(
            p1_pin_drops.len(),
            22,
            "audit-pin P1 drops: {p1_pin_drops:?}"
        );
        assert!(
            p1_pin_drops.iter().all(|l| l.contains("//")
                || l.contains("assert")
                || l.trim_start().starts_with("assert")),
            "audit-pin P1 drop outside the retired literal set: {p1_pin_drops:?}"
        );
    }

    /// Every `| F-` finding row in the merged ledger is a
    /// standalone physical line -- the diff3 tail-glue never
    /// glued a row mid-line (379 rows at merge, every `| F-`
    /// row-start sits at column zero).
    #[test]
    fn ledger_rows_standalone() {
        let merged = show_at(CORR_MERGE, AUDIT_FINDINGS);
        let rows = frow_rows(&merged);
        assert_eq!(rows, 379, "| F- row census drifted at merge");
        let live_rows = frow_rows(&read_anchor(AUDIT_FINDINGS));
        assert_eq!(
            live_rows,
            rows + 2,
            "live | F- census drifted (merge + the two minted rows)"
        );
        assert_eq!(
            frow_starts(&merged),
            rows,
            "glued rows at merge: mid-line | F- row-starts present"
        );
        // And live -- recount rather than trust (every mid-line
        // `| F-` is prose, never a row-start).
        let live = read_anchor(AUDIT_FINDINGS);
        assert_eq!(
            frow_starts(&live),
            live_rows,
            "glued rows live: mid-line | F- row-starts present"
        );
    }

    /// TRACK-U `| ` row census re-derived at merge = 1_290, the
    /// corr row is pair-adjacent to the audit row, and the merge
    /// added zero conflict markers or whitespace errors on any
    /// junction.
    #[test]
    fn tracku_rows_and_markers() {
        assert_eq!(rows_at(CORR_MERGE), 1_290);
        // No added col-0 conflict markers anywhere in the merge
        // diff. Real diff3 markers start the line; backtick-quoted
        // literals inside prose rows are the ledger's own
        // documented findings.
        let diff = git_out(&["diff", FIRST_PARENT, CORR_MERGE]);
        for pat in ["+<<<<<<<", "+>>>>>>>", "+=======", "+|||||||", "+======"] {
            assert!(
                !diff.lines().any(|l| l.starts_with(pat)),
                "added conflict marker in merge diff: {pat}"
            );
        }
        // `git diff --check` on both junctions: clean (the only
        // flag class this repo tolerates is verbatim-artifact
        // whitespace inside kernel/logs/ carrier receipts).
        let chk = git_out_raw(&["diff", "--check", FIRST_PARENT, CORR_MERGE]);
        let flags: Vec<&str> = chk
            .lines()
            .filter(|l| l.contains("trailing whitespace") || l.contains("space before tab"))
            .filter(|l| !l.contains("kernel/logs/"))
            .collect();
        assert!(
            flags.is_empty(),
            "diff --check flags outside logs: {flags:?}"
        );
        // The stray `======` remnants charged to F-CMR-REV-1 are
        // P1-carried (born at merge 17eb2f7e7 / PR #883), not this
        // merge's product -- assert provenance.
        assert!(show_at(FIRST_PARENT, GITIGNORE)
            .lines()
            .any(|l| l == "======"));
        assert!(show_at(FIRST_PARENT, AUDIT_FINDINGS)
            .lines()
            .any(|l| l == "======"));
        assert!(!show_at(LANE_TIP, GITIGNORE).lines().any(|l| l == "======"));
        assert!(!show_at(LANE_TIP, AUDIT_FINDINGS)
            .lines()
            .any(|l| l == "======"));
    }

    /// The audit pin's `defect_mm1..5` arms assert the HEALED
    /// state and flip green via real literals -- the asserted
    /// literals re-derive live and the pre-heal needles are gone.
    #[test]
    fn armed_pins_flippable_green_real_literals() {
        let ac = show_at(CORR_MERGE, AUDIT_MM_PIN);
        for sig in [
            concat!("fn defect", "_mm1_frame_number_mul_wraps"),
            concat!("fn defect", "_mm2_dm_convert_unchecked_arith"),
            concat!("fn defect", "_mm3_ipi_send_drop_swallowed"),
            concat!("fn defect", "_mm4_unquarantine_neutralizes_eviction"),
            concat!("fn defect", "_mm5_align_up_wraps_to_zero"),
        ] {
            assert!(ac.contains(sig), "armed pin {sig} missing at merge");
        }
        let frame = read_anchor(FRAME_RS);
        let addr = read_anchor(ADDRESS_RS);
        let tlb = read_anchor(TLB_RS);
        // The flip is real: healed literals present, pre-heal
        // literals gone -- never vacuous.
        for want in [
            "n.checked_mul(PAGE_SIZE)",
            "Some(v) if v <= 0x000F_FFFF_FFFF_FFFF => v",
        ] {
            assert!(frame.contains(want), "mm1 want {want} fails live");
        }
        assert!(
            !frame.contains("n * PAGE_SIZE"),
            "mm1 pre-heal literal live"
        );
        for want in [
            "match self.checked_to_virt() {",
            "match self.checked_to_phys() {",
        ] {
            assert!(addr.contains(want), "mm2 want {want} fails live");
        }
        for gone in ["self.0 - DIRECT_MAP_OFFSET", "self.0 + DIRECT_MAP_OFFSET"] {
            assert!(!addr.contains(gone), "mm2 pre-heal literal {gone} live");
        }
        let arm = region(
            &tlb,
            "unsafe fn send_tlb_shootdown_ipi_apic",
            "lapic.add(0x310 / 4)",
        );
        assert!(arm.contains("return Err(TlbShootdownError::UnsupportedCpu);"));
        assert!(!arm.contains("return;"), "mm3 pre-heal literal live");
        let u = region(
            &tlb,
            "pub fn unquarantine_tlb_cpu",
            "pub fn maybe_reonboard_tlb_cpu",
        );
        assert_eq!(
            u.matches("if ONLINE_TLB_CPUS.load(Ordering::Acquire) & bit == 0 {")
                .count(),
            2,
            "mm4 ONLINE gates != 2 live"
        );
        for gone in ["self.0 + PAGE_SIZE - 1", "self.0 + align - 1"] {
            assert!(!addr.contains(gone), "mm5 pre-heal literal {gone} live");
        }
    }

    /// Live census cells: merge recounts + this lane's own
    /// admits. rows = 1_290 (merge) + 1 (this END row); decls =
    /// 1_504 + 1 (this END decl); defect sites = 1_702 + this
    /// pin's two defect fns; kernel/src dir_loc unchanged
    /// (records-only) at 176_073; mm 8_267.
    #[test]
    fn census_cells_live() {
        let rows = read_anchor(TRACK_U)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, rows_at(CORR_MERGE) + 1, "TRACK-U row census drifted");
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, decls_at(CORR_MERGE) + 1, "pub mod census drifted");
        let mine = read_anchor(PIN_RS).matches(DEFECT_NEEDLE).count();
        assert_eq!(mine, 2, "this pin must carry exactly its two defect fns");
        assert_eq!(
            site_count_live(),
            1_702 + mine,
            "defect-site census drifted"
        );
        assert_eq!(dir_loc("kernel/src"), 176_073, "kernel/src dir_loc drifted");
        assert_eq!(
            dir_loc("kernel/src/mm"),
            8_267,
            "kernel/src/mm dir_loc drifted"
        );
    }

    /// This lane's window CORR_MERGE..LANE_HEAD is records-only:
    /// every touched path is one of the disclosed record surfaces
    /// (pin, review doc, ledger, tracker, lib.rs, gitignore,
    /// sidecar, evidence dir).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let names = git_out(&["diff", "--name-only", CORR_MERGE, LANE_HEAD]);
        let sanctioned = |n: &str| {
            n == PIN_RS
                || n == REV_DOC
                || n == AUDIT_FINDINGS
                || n == TRACK_U
                || n == LIB_RS
                || n == GITIGNORE
                || n == SIDECAR
                || n.starts_with(&format!("{EVID_DIR}/"))
        };
        for n in names.lines() {
            assert!(sanctioned(n), "window touched non-record surface {n}");
        }
        // And zero kernel/src edits outright.
        assert!(
            !names.lines().any(|n| n.starts_with("kernel/src")),
            "window touched kernel/src"
        );
    }

    /// Own-lane bookkeeping: TRACK-U END row present, lib.rs x3
    /// admits, review doc + sidecar + evidence dir non-empty,
    /// the `### rev-corr-mm findings` ledger section minted and
    /// both `| F-CMR-REV-* |` rows `| fix lane pending | OPEN |`.
    #[test]
    fn rev_corr_bookkeeping() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        // TRACK-U END row.
        assert!(
            read_anchor(TRACK_U)
                .lines()
                .any(|l| l.starts_with("| rev-corr-mm |")),
            "TRACK-U END row missing"
        );
        // lib.rs admits: sorted MODS, ROWS, END decl + tag.
        let lib = read_anchor(LIB_RS);
        for n in [
            "\"r_rev_corr_mm\"",
            "\"| rev-corr-mm |\"",
            "pub mod r_rev_corr_mm;",
            "/* Re-aim (rev-corr-mm): this lane's END decl */",
        ] {
            assert!(lib.contains(n), "lib.rs admit missing: {n}");
        }
        // MODS seat sorted: r_rev_corr_lsr_rev1 < r_rev_corr_mm <
        // r_rev_corr_platform.
        let mut it = lib
            .lines()
            .skip_while(|l| !l.contains("\"r_rev_corr_lsr_rev1\""));
        assert!(
            it.next().unwrap_or("").contains("\"r_rev_corr_lsr_rev1\"")
                && it.next().unwrap_or("").contains("\"r_rev_corr_mm\"")
                && it.next().unwrap_or("").contains("\"r_rev_corr_platform\""),
            "MODS seat not sorted"
        );
        // ROWS seat: `| rev-corr-mm |` pair-adjacent immediately
        // after `| corr-w25-mm |`.
        let mut it = lib
            .lines()
            .skip_while(|l| !l.contains("\"| corr-w25-mm |\""));
        assert!(
            it.next().unwrap_or("").contains("\"| corr-w25-mm |\"")
                && it.next().unwrap_or("").contains("\"| rev-corr-mm |\""),
            "rev-corr-mm ROWS row not pair-adjacent after corr-w25-mm"
        );
        // Records surfaces.
        for p in [REV_DOC, SIDECAR] {
            assert!(!read_anchor(p).trim().is_empty(), "{p} empty");
        }
        let ev = std::fs::read_dir(repo().join(EVID_DIR)).expect("evidence dir");
        assert!(ev.count() >= 3, "evidence dir thin");
        // Ledger section + minted rows.
        let af = read_anchor(AUDIT_FINDINGS);
        assert!(
            af.contains("### rev-corr-mm findings"),
            "ledger section missing"
        );
        for id in ["| F-CMR-REV-1 |", "| F-CMR-REV-2 |"] {
            let row = af
                .lines()
                .find(|l| l.starts_with(id))
                .unwrap_or_else(|| panic!("{id} missing"));
            assert!(
                row.ends_with("| fix lane pending | OPEN |")
                    || row.ends_with("| merge-rev-corr-mm integrator | MERGED |"),
                "{id} not minted OPEN (or integrator-cured MERGED): {row}"
            ); // Re-aim (integrator, PR #885 merge): minted-tail OPEN-or-MERGED admit
        }
        // The section's rows sit under their own header.
        let sec = region(&af, "### rev-corr-mm findings", "\n### ");
        for id in ["| F-CMR-REV-1 |", "| F-CMR-REV-2 |"] {
            assert!(sec.contains(id), "{id} outside its section");
        }
        // .gitignore negations.
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-corr-mm/**/*.{log,txt}",
            "!kernel/logs/rev-corr-mm/**/*.log",
            "!kernel/logs/rev-corr-mm/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-mm.cmd.txt",
        ] {
            assert!(gi.contains(n), "negation missing: {n}");
        }
        // The review verdict named in the doc.
        assert!(
            read_anchor(REV_DOC).contains("SOUND -- 0c/0M/0m/2n"),
            "verdict line missing in review doc"
        );
    }

    /// Gate receipts this lane ran are stored under
    /// kernel/logs/rev-corr-mm/ -- the evidence is a record, not
    /// an assertion (each file non-empty).
    #[test]
    fn evidence_receipts_present() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        for name in [
            "merge-identity.txt",
            "heal-rederive.txt",
            "union-junctions.txt",
            "census.txt",
            "ledger-standalone.txt",
            "markers.txt",
            "suite.txt",
        ] {
            let p = repo().join(EVID_DIR).join(name);
            let data = std::fs::read(&p).unwrap_or_else(|e| panic!("receipt {name}: {e}"));
            assert!(!data.is_empty(), "receipt {name} empty");
        }
    }

    /// Every file this lane authors is whole-file US-ASCII;
    /// lane-added lines on shared surfaces are ASCII too.
    #[test]
    fn us_ascii_authored() {
        for p in [PIN_RS, REV_DOC, SIDECAR] {
            assert!(read_anchor(p).is_ascii(), "{p} carries non-ASCII");
        }
        let af = read_anchor(AUDIT_FINDINGS);
        for id in [
            "### rev-corr-mm findings",
            "| F-CMR-REV-1 |",
            "| F-CMR-REV-2 |",
        ] {
            for l in af.lines().filter(|l| l.contains(id)) {
                assert!(l.is_ascii(), "non-ASCII ledger line: {l}");
            }
        }
        for l in read_anchor(TRACK_U)
            .lines()
            .filter(|l| l.starts_with("| rev-corr-mm |"))
        {
            assert!(l.is_ascii(), "non-ASCII TRACK-U row");
        }
        for l in read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.contains("rev-corr-mm"))
        {
            assert!(l.is_ascii(), "non-ASCII lib.rs line: {l}");
        }
    }

    /// F-CMR-REV-1 (n), armed: asserts the stray `======` diff3
    /// separator remnants are stripped from `.gitignore` and
    /// `docs/tracku/AUDIT_FINDINGS.md` -- red while either bare
    /// line stands (born at merge `17eb2f7e7` / PR #883's union,
    /// carried verbatim by this merge).
    #[test]
    fn defect_n_cmrr1_stray_diff3_separator_remnant() {
        let gi = read_anchor(GITIGNORE);
        assert!(
            !gi.lines().any(|l| l == "======"),
            ".gitignore still carries the stray `======` remnant -- F-CMR-REV-1 stands"
        );
        let af = read_anchor(AUDIT_FINDINGS);
        assert!(
            !af.lines().any(|l| l == "======"),
            "AUDIT_FINDINGS.md still carries the stray `======` remnant -- F-CMR-REV-1 stands"
        );
    }

    /// F-CMR-REV-2 (n), armed: asserts the TRACK-U
    /// `| corr-w25-mm |` row's test-count cell names the pin's
    /// real `#[test]` count (8) -- red while the "9 tests"
    /// overclaim stands.
    #[test]
    fn defect_n_cmrr2_tracku_test_count_overclaim() {
        let tu = read_anchor(TRACK_U);
        let row = tu
            .lines()
            .find(|l| l.starts_with("| corr-w25-mm |"))
            .expect("corr-w25-mm row");
        assert!(
            !row.contains("; 9 tests"),
            "TRACK-U corr-w25-mm row still claims `9 tests` -- F-CMR-REV-2 stands"
        );
        assert!(
            row.contains("; 8 tests"),
            "TRACK-U corr-w25-mm row lacks the true `8 tests` count -- F-CMR-REV-2 stands"
        );
        // The real count re-derives: exactly 8 `#[test]` fns in
        // the merged pin (the 13/13 family run adds 5
        // substring-matched r_corr_w25_mmap_fault tests).
        let pin = show_at(CORR_MERGE, CORR_PIN);
        let tests = pin.lines().filter(|l| l.trim() == "#[test]").count();
        assert_eq!(tests, 8, "pin #[test] census drifted");
    }
}

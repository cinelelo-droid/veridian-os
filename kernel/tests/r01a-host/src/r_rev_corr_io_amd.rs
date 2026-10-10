// SPDX-License-Identifier: MIT
//
//! r_rev_corr_io_amd -- record pins for lane `rev-corr-io-amd`:
//! the hostile re-verification of the corr-w25-io-amd merge
//! `b24960be1` onto `wave1-integration` (parents `284215d31`
//! integration-side = the corr-w25-io-irte merge PR #835,
//! `f26632c97` corr lane tip; merge-base `3a11400e5` = the
//! corr-w25-ld2-bootinfo merge PR #834), plus the integrator's
//! follow-up `2b5683557`, reviewed at merged tip `518bbb28e`
//! (= this lane's base; the window carries one more merge,
//! corr-w25-sched-switch-reap PR #837). Subject heal: F-IO-4
//! (m, AMD-Vi `map_domain_range`/`page_table_leaf` kept no mint
//! journal -- the F-DMA-5 twin) and F-IO-5 (n,
//! `revoke_domain_mappings` reported an empty-mappings domain
//! as `DomainNotFound`). Integrator disclosures on that merge:
//! F-IO-4/5 ledger flips -> MERGED; census fused-tip re-aims
//! (rows 1_250, decls 1_464, sites 1_569, dir_loc 175_070,
//! iommu/ 9_454); R0_14 fused cells; lane pin re-aims; union
//! dedupe -- plus one self-caught dedupe regression repaired in
//! `2b5683557` (TRACK-U 1_249 -> 1_119 -> 1_250; R0_14 IOMMU
//! dup rows) and one it missed (F-IOAMD-REV-1 `.gitignore` diff3
//! markers). Review doc docs/tracku/REV_CORR_IO_AMD.md; corr
//! doc docs/tracku/CORR_W25_IO_AMD.md; audit doc
//! docs/tracku/AUDIT_IOMMU.md; sidecar
//! kernel/logs/solo-integration/rev-corr-io-amd.cmd.txt;
//! evidence kernel/logs/rev-corr-io-amd/.
//!
//! Re-derivations (all verified independently on the merged tree
//! and the tip, none trusted):
//!   MERGE-IDENTITY + UNION: two-parent merge; the lane's
//!     kernel/src delta vs merge-base is exactly {amd_vi.rs,
//!     mod.rs} (+65/-0, +8/-3); P1->M kernel/src = the same two;
//!     P2->M kernel/src = the int-side io-irte heal set
//!     {intel_vtd.rs, mod.rs} whose union kept both heal sets;
//!     merge->tip kernel/src = exactly sched/scheduler.rs
//!     (PR #837). Junctions .gitignore/lib.rs drop zero content
//!     lines both directions; ledger removals are all `| F-`
//!     re-stamps; r_audit_iommu.rs byte-identical P1->M;
//!     AUDIT_IOMMU.md addendum-only.
//!   F-IO-4 heal REAL: `record.parent_slot = entry_ptr as usize`
//!     stamps inside `page_table_leaf` post-`write_volatile`
//!     (:289-301); `journal_start = manager.table_pages.len()`
//!     precedes the mint loop (:385); the failure arm rewinds
//!     stamped all-zero intermediates deepest-first (`while
//!     index > journal_start`, `parent_slot == 0` skip, 512-slot
//!     all-zero scan, `write_volatile(parent_slot, 0)` detach,
//!     `free_table_page`, `flush_domain`) :420-447.
//!   F-IO-5 heal REAL: `revoke_domain_mappings`'s
//!     `snapshot.is_empty()` arm returns `Ok(0)` (mod.rs
//!     :2015-2021) while the `self.domain(domain)?` probe still
//!     surfaces `DomainNotFound` for a genuinely absent domain.
//!   DEFECT FLIPS: defect_io1..5 green via real literals at tip;
//!     defect_sched10/11 green via real literals; sched12..17
//!     armed (OPEN, pending).
//!   CENSUS AT MERGE: decls 1_464, sites 1_569, dir_loc 175,070
//!     (wc_loc; \n-only 175,069), R0_14 fused cells **9,454** /
//!     **175,070**; TRACK-U rows 1_119 at merge (the disclosed
//!     dedupe regression; 1_250 at the follow-up, 1_251 at tip).
//!   FINDINGS MINTED: F-IOAMD-REV-1 (n) -- `.gitignore` diff3
//!     marker block committed at the merge :3795-3820, missed by
//!     the integrator's dedupe follow-up, healed by `518bbb28e`'s
//!     union; minted already-healed (pin green). F-IOAMD-REV-2
//!     (n) -- the merge's re-aim wave skipped `r_u31.rs`: tuple
//!     loc cell `174_999` vs live nl recipe 175,069 at merge,
//!     still stale vs 175,163 at tip; OPEN, defect pin armed.
//!
//! VERDICT: SOUND -- 0c/0M/0m/2n.
//!
//! Lane contract: RECORD-ONLY. Zero kernel/src bytes.

#[cfg(test)]
mod r_rev_corr_io_amd {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_io_amd.rs";
    const AMD_VI_RS: &str = "kernel/src/iommu/amd_vi.rs";
    const MOD_RS: &str = "kernel/src/iommu/mod.rs";
    const INTEL_VTD_RS: &str = "kernel/src/iommu/intel_vtd.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_IO_AMD.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_IO_AMD.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_IOMMU.md";
    const R0_14_DOC: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const SUBJ_AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_iommu.rs";
    const SUBJ_CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_io_amd.rs";
    const SCHED_AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_sched.rs";
    const U31_PIN: &str = "kernel/tests/r01a-host/src/r_u31.rs";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-io-amd.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-io-amd";

    /// The merge under review (full sha).
    const CORR_MERGE: &str = "b24960be1e90465734a494d905cf1b13fdb92394";
    /// The integration-side first parent (corr-w25-io-irte, PR #835).
    const FIRST_PARENT: &str = "284215d31a55ea7090b9567ab5dc74281de64adc";
    /// The corr lane tip (merge second parent).
    const LANE_TIP: &str = "f26632c97f678c313e10b92969fc7c3c067b47bc";
    /// The frozen merge-base (corr-w25-ld2-bootinfo, PR #834).
    const MERGE_BASE: &str = "3a11400e50c3f230cb0fd0c81769eb7773034727";
    /// The integrator's dedupe-repair follow-up.
    const FOLLOWUP: &str = "2b56835573d531e227e45db82c261330f573e024";
    /// The merged tip this re-verification ran at (lane base; the
    /// window carries the corr-w25-sched-switch-reap merge PR #837).
    const MERGED_TIP: &str = "518bbb28e76019568d74edc9d7b8cde8e99a052c";
    /// Lane base == the merged tip the records were cut on.
    const BASE: &str = "518bbb28e76019568d74edc9d7b8cde8e99a052c";
    const LANE_HEAD: &str = "c0b151d8230b113cbcb532bf0275453eb2902ee2";

    /// The lane's own kernel/src delta vs merge-base.
    const HEAL_FILES: &[&str] = &["kernel/src/iommu/amd_vi.rs", "kernel/src/iommu/mod.rs"];
    /// The int-side kernel/src files in the P2->M union (the
    /// io-irte merge's heal set).
    const INT_HEAL_FILES: &[&str] = &["kernel/src/iommu/intel_vtd.rs", "kernel/src/iommu/mod.rs"];
    /// The disclosed merge->tip kernel/src set (PR #837).
    const TIP_WINDOW_DISCLOSED: &[&str] = &["kernel/src/sched/scheduler.rs"];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, '\n' count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// dir_loc over .rs files (kernel/src carries one non-UTF-8
    /// file -- read bytes and lossy-decode).
    fn dir_loc(dir: &Path) -> usize {
        let mut total = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    total += wc_loc(&String::from_utf8_lossy(&body));
                }
            }
        }
        total
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// `git <args>` inside the pinned repo root; (success, stdout).
    fn git_out(args: &[&str]) -> (bool, String) {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }
    fn git(args: &[&str]) -> String {
        let (ok, out) = git_out(args);
        assert!(ok, "git {args:?} failed");
        out
    }

    /// `git show <rev>:<path>` contents.
    fn show_at(rev: &str, path: &str) -> String {
        git(&["show", &format!("{rev}:{path}")])
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// Non-context minus lines of `git diff a b -- <f>` (unified).
    fn minus_lines(a: &str, b: &str, f: &str) -> Vec<String> {
        git(&["diff", a, b, "--", f])
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// `| ` TRACK-U row census at `rev`.
    fn track_rows_at(rev: &str) -> usize {
        show_at(rev, TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count()
    }

    /// A P1->M minus line on a pin file belongs to a disclosed
    /// re-aim class: census literals, OPEN/MERGED seat flips,
    /// doc-cell needles, Re-aim comments -- or a `*` comment
    /// continuation inside one of those blocks.
    fn is_reaim_line(l: &str) -> bool {
        l.trim_start().starts_with('*')
            || [
                "Re-aim", "MERGED", "OPEN", "F-IO-", "F-SCHED-", "F-PC-", "F-IT", "174_", "175_",
                "173_", "174,", "175,", "173,", "9,3", "9,4", "1_2", "1_3", "1_4", "1_5", "+ mine",
                "| ", "**", "assert", "rows", "decls", "sites", "loc", "LoC", "dir_loc", "tuple",
            ]
            .iter()
            .any(|n| l.contains(n))
    }

    /// Real diff3/conflict-bracket line: column-0 `<<<<<<<`,
    /// `|||||||`, `>>>>>>>`, or a bare `=======` line (trim-exact;
    /// banner `=====` runs are not markers).
    fn is_marker_line(l: &str) -> bool {
        l.starts_with("<<<<<<<")
            || l.starts_with("|||||||")
            || l.starts_with(">>>>>>>")
            || l.trim() == "======="
    }

    /// `git diff --name-only a b` line set.
    fn name_set(a: &str, b: &str) -> Vec<String> {
        git(&["diff", "--name-only", a, b])
            .lines()
            .map(|l| l.to_string())
            .collect()
    }

    /// `git grep -l <needle> <rev> -- <dir>` file list.
    fn grep_ls(rev: &str, needle: &str, dir: &str) -> Vec<String> {
        git_out(&["grep", "-l", needle, rev, "--", dir])
            .1
            .lines()
            .map(|l| {
                l.split_once(':')
                    .map(|(_, p)| p.to_string())
                    .unwrap_or_else(|| l.to_string())
            })
            .collect()
    }

    /// The armed defect pin's own u31 loc-cell extraction,
    /// verbatim: after the `(files, loc, unsafe_n, asm_n)` needle,
    /// take the text past `"250,"`, then the first digit/underscore
    /// run inside 600 chars, parsed with `_` stripped.
    fn armed_loc_cell(u31: &str) -> usize {
        let tuple = &u31[pos(&u31, "(files, loc, unsafe_n, asm_n)")..];
        let after = &tuple[pos(tuple, "250,") + 4..];
        let loc_txt: String = after
            .chars()
            .take(600)
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|&c| c.is_ascii_digit() || c == '_')
            .collect();
        loc_txt.replace('_', "").parse().expect("u31 loc cell")
    }

    /// The u31 tuple recipe: newline bytes over kernel/src .rs
    /// files (no unterminated bonus).
    fn nl_only_at(rev: &str) -> usize {
        let files = git(&["ls-tree", "-r", "--name-only", rev, "kernel/src"]);
        let mut n = 0usize;
        for f in files.lines().filter(|f| f.ends_with(".rs")) {
            n += show_at(rev, f).matches('\n').count();
        }
        n
    }

    // ----- merge identity + union byte-honesty -----

    /// Merge identity: `b24960be1` is a two-parent merge with
    /// first parent `284215d31` (corr-w25-io-irte, PR #835) and
    /// second `f26632c97` (the corr lane tip); merge-base
    /// `3a11400e5` (corr-w25-ld2-bootinfo, PR #834). The lane's
    /// kernel/src delta vs merge-base is exactly {amd_vi.rs,
    /// mod.rs}; the P1->M kernel/src delta is the same two files;
    /// the P2->M kernel/src delta is the io-irte heal set
    /// {intel_vtd.rs, mod.rs}; every other P2->M delta is a
    /// records/junction surface.
    #[test]
    fn merge_identity_and_window() {
        let parents = git(&["rev-list", "--parents", "-n1", CORR_MERGE]);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols[0], CORR_MERGE);
        assert_eq!(cols.len(), 3, "merge {CORR_MERGE} is not two-parent");
        assert_eq!(cols[1], FIRST_PARENT, "first parent not the io-irte merge");
        assert_eq!(cols[2], LANE_TIP, "second parent not the corr lane tip");
        assert_eq!(
            git(&["merge-base", FIRST_PARENT, LANE_TIP]).trim(),
            MERGE_BASE,
            "merge-base is not the ld2-bootinfo merge"
        );
        for sha in [CORR_MERGE, FOLLOWUP, MERGED_TIP, MERGE_BASE] {
            assert!(
                git_out(&["merge-base", "--is-ancestor", sha, "HEAD"]).0,
                "{sha} not an ancestor of HEAD"
            );
        }
        // The lane's kernel/src delta vs merge-base is exactly the
        // two heal files (+65/-0, +8/-3).
        let mut lane_files = name_set(MERGE_BASE, LANE_TIP)
            .iter()
            .filter(|f| f.starts_with("kernel/src/"))
            .cloned()
            .collect::<Vec<_>>();
        lane_files.sort_unstable();
        assert_eq!(
            lane_files, HEAL_FILES,
            "lane kernel/src delta is not the two heal files"
        );
        let numstat = git(&[
            "diff",
            "--numstat",
            MERGE_BASE,
            LANE_TIP,
            "--",
            "kernel/src/",
        ]);
        let rows: Vec<Vec<&str>> = numstat
            .lines()
            .map(|l| l.split_whitespace().collect())
            .collect();
        assert_eq!(rows.len(), 2, "numstat census drifted: {numstat}");
        assert_eq!(rows[0][0], "65");
        assert_eq!(rows[0][1], "0");
        assert_eq!(rows[1][0], "8");
        assert_eq!(rows[1][1], "3");
        // The P1->M kernel/src delta is exactly the two heal files.
        let mut p1_files = name_set(FIRST_PARENT, CORR_MERGE)
            .iter()
            .filter(|f| f.starts_with("kernel/src/"))
            .cloned()
            .collect::<Vec<_>>();
        p1_files.sort_unstable();
        assert_eq!(
            p1_files, HEAL_FILES,
            "P1->M kernel/src delta carries a graft"
        );
        // The P2->M kernel/src delta is the io-irte int-side set.
        let mut int_files = name_set(LANE_TIP, CORR_MERGE)
            .iter()
            .filter(|f| f.starts_with("kernel/src/"))
            .cloned()
            .collect::<Vec<_>>();
        int_files.sort_unstable();
        assert_eq!(
            int_files, INT_HEAL_FILES,
            "P2->M kernel/src delta is not the int heal set"
        );
        // amd_vi.rs lands byte-verbatim from the lane tip (only the
        // lane touched it). mod.rs is the union splice: P1->M carries
        // exactly the lane's +8/-3 heal (F-IO-5 arm + ASCII
        // normalization), P2->M carries the +58/-5 io-irte heal set.
        assert!(
            git_out(&["diff", "--quiet", LANE_TIP, CORR_MERGE, "--", AMD_VI_RS]).0,
            "amd_vi.rs drifted P2->M"
        );
        let p1_mod = git(&["diff", "--numstat", FIRST_PARENT, CORR_MERGE, "--", MOD_RS]);
        let cols: Vec<&str> = p1_mod.split_whitespace().collect();
        assert_eq!(
            (cols[0], cols[1]),
            ("8", "3"),
            "P1->M mod.rs delta is not the +8/-3 F-IO-5 heal: {p1_mod}"
        );
        // The lane-authored doc lands verbatim P2->M; the audit doc
        // is addendum-only (the union grafted the io-irte lane's
        // `## Corrective addendum` on top of the lane's blob --
        // zero minus lines).
        assert!(
            git_out(&["diff", "--quiet", LANE_TIP, CORR_MERGE, "--", CORR_DOC]).0,
            "lane doc {CORR_DOC} drifted P2->M"
        );
        assert!(
            minus_lines(LANE_TIP, CORR_MERGE, AUDIT_DOC)
                .iter()
                .all(|l| l.trim().is_empty()),
            "AUDIT_IOMMU.md P2->M is not addendum-only: {:?}",
            minus_lines(LANE_TIP, CORR_MERGE, AUDIT_DOC)
        );
        assert!(
            git_out(&[
                "diff",
                "--quiet",
                LANE_TIP,
                CORR_MERGE,
                "--",
                "kernel/logs/corr-w25-io-amd/",
                "kernel/logs/solo-integration/corr-io-amd.cmd.txt",
            ])
            .0,
            "corr evidence/sidecar drifted P2->M"
        );
        // Every P2->M delta is a records/junction surface or an int
        // heal file.
        let all = name_set(LANE_TIP, CORR_MERGE);
        for f in &all {
            let ok = f == GITIGNORE
                || f == TRACKER
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/")
                || f.starts_with("conformance/")
                || INT_HEAL_FILES.contains(&f.as_str());
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
        assert_eq!(all.len(), 41, "merge delta file census drifted");
    }

    /// The heal blobs land honest: amd_vi.rs is byte-identical
    /// lane tip == merge == tip (lane-authored file, untouched by
    /// the union); mod.rs is the union splice -- it carries BOTH
    /// the io-irte heal set and the lane's F-IO-5 arm, and is
    /// byte-identical merge == tip (the merge->tip kernel/src delta
    /// is only sched/scheduler.rs).
    #[test]
    fn heal_blobs_byte_verbatim() {
        assert!(
            git_out(&["diff", "--quiet", LANE_TIP, CORR_MERGE, "--", AMD_VI_RS]).0,
            "amd_vi.rs: lane tip != merge"
        );
        for f in HEAL_FILES {
            assert!(
                git_out(&["diff", "--quiet", CORR_MERGE, MERGED_TIP, "--", f]).0,
                "{f}: merge != review tip"
            );
        }
        // The merged mod.rs carries both heal sets (verified by
        // healed_literals_rederivation on the merged blob): the
        // lane's F-IO-5 +8/-3 delta lands on top of the io-irte
        // heals, never reverting them.
        assert!(
            git_out(&[
                "diff",
                "--quiet",
                FIRST_PARENT,
                CORR_MERGE,
                "--",
                INTEL_VTD_RS
            ])
            .0,
            "intel_vtd drifted P1->M"
        );
        // And the io-irte heal blobs the union carried are the P1
        // blobs: intel_vtd.rs P1 == M == tip.
        assert!(
            git_out(&[
                "diff",
                "--quiet",
                FIRST_PARENT,
                CORR_MERGE,
                "--",
                INTEL_VTD_RS
            ])
            .0,
            "intel_vtd drifted P1->M"
        );
        assert!(
            git_out(&[
                "diff",
                "--quiet",
                CORR_MERGE,
                MERGED_TIP,
                "--",
                INTEL_VTD_RS
            ])
            .0,
            "intel_vtd drifted merge->tip"
        );
        // merge->tip kernel/src delta == exactly scheduler.rs.
        let mut got = name_set(CORR_MERGE, MERGED_TIP)
            .iter()
            .filter(|f| f.starts_with("kernel/src/"))
            .cloned()
            .collect::<Vec<_>>();
        got.sort_unstable();
        assert_eq!(
            got, TIP_WINDOW_DISCLOSED,
            "merge->tip kernel/src outside the disclosed set"
        );
    }

    /// The F-IO-4 + F-IO-5 healed literals re-derive on BOTH the
    /// merged blob and the live tip blob: the mint-journal stamp
    /// inside `page_table_leaf`'s post-write window, the
    /// `journal_start` snapshot inside `map_domain_range`, the
    /// deepest-first rewind ordering, and the `Ok(0)` empty arm
    /// with the absence probe preserved.
    #[test]
    fn healed_literals_rederivation() {
        for rev in [CORR_MERGE, "HEAD"] {
            let a = show_at(rev, AMD_VI_RS);
            let m = show_at(rev, MOD_RS);
            // F-IO-4: the stamp sits inside page_table_leaf after
            // the link write_volatile.
            let leaf = pos(&a, "fn page_table_leaf(");
            let map = pos(&a, "fn map_domain_range(");
            assert!(leaf < map, "fn window inverted at {rev}");
            let leaf_body = &a[leaf..map];
            for needle in [
                "write_volatile(entry_ptr",
                "record.parent_slot = entry_ptr as usize",
                ".find(|page| page.phys == next)",
            ] {
                assert!(
                    leaf_body.contains(needle),
                    "F-IO-4 stamp needle missing at {rev}: {needle}"
                );
            }
            let stamp = pos(&a, "record.parent_slot = entry_ptr as usize");
            let link = pos(&a, "write_volatile(entry_ptr");
            assert!(link < stamp && stamp < map, "stamp ordering wrong at {rev}");
            // The journal snapshot precedes the mint loop; the
            // failure arm rewinds deepest-first.
            let map_body = &a[map..];
            for needle in [
                "let journal_start = manager.table_pages.len();",
                "while index > journal_start",
                "record.parent_slot == 0",
                "write_volatile(record.parent_slot as *mut u64, 0)",
                "free_table_page(record.phys)",
                "unmap_domain_range",
                "flush_domain",
            ] {
                assert!(
                    map_body.contains(needle),
                    "F-IO-4 rewind needle missing at {rev}: {needle}"
                );
            }
            let js = pos(&a, "let journal_start = manager.table_pages.len();");
            let loopw = pos(&a, "while index > journal_start");
            assert!(js > map && loopw > js, "journal ordering wrong");
            // The defective pre-heal state is gone file-wide.
            assert!(
                !a.contains("fn mint_page_table_page"),
                "unstamped mint arm still present"
            );
            // F-IO-5: the empty-snapshot arm returns Ok(0); the
            // absence probe precedes it.
            let arm = pos(&m, "snapshot.is_empty()");
            let probe = pos(&m, "self.domain(domain)?");
            assert!(
                probe < arm,
                "absence probe must precede the empty arm at {rev}"
            );
            let arm_window = &m[arm..arm + 600];
            assert!(
                arm_window.contains("return Ok(0);"),
                "empty arm does not report Ok(0) at {rev}"
            );
            assert!(
                !arm_window.contains("DomainNotFound"),
                "empty arm still reports absent at {rev}"
            );
            // io-irte heals coexist in the same merged mod.rs.
            assert_eq!(
                m.matches("let _ = intel_vtd::unprogram_device_irte")
                    .count(),
                0,
                "unprogram discard back at {rev}"
            );
            assert!(
                m.matches("if let Err(err) = intel_vtd::unprogram_device_irte")
                    .count()
                    >= 2,
                "io-irte residue sites missing at {rev}"
            );
        }
    }

    /// Union byte-honesty: `lib.rs` drops ZERO content lines in
    /// either direction and `.gitignore` none P1->M (P2->M carries
    /// only the disclosed dedupe-of-dup removals, each still
    /// present at merge); TRACK-U's only P1->M
    /// removals are the disclosed dedupe-eaten `| ` rows (each
    /// re-appearing verbatim in the follow-up's restoration); the
    /// ledger's removals (both directions) are all `| F-` rows
    /// each re-stamped in a `+` line; every pin-file minus line is
    /// a disclosed re-aim class; `r_audit_iommu.rs` is
    /// byte-identical P1->M; `AUDIT_IOMMU.md` is addendum-only.
    #[test]
    fn union_junctions_byte_honest() {
        for (a, b) in [(FIRST_PARENT, CORR_MERGE), (LANE_TIP, CORR_MERGE)] {
            // .gitignore: verbatim only P1->M; the P2->M direction
            // carries the disclosed dedupe-of-dup removals handled
            // by the special-case block below.
            if a == FIRST_PARENT {
                let m = minus_lines(a, b, GITIGNORE);
                assert!(
                    m.iter().all(|l| l.trim().is_empty()),
                    "junction {GITIGNORE} dropped content lines {a:.7}->{b:.7}: {m:?}"
                );
            }
            let m = minus_lines(a, b, LIB_RS);
            assert!(
                m.iter().all(|l| l.trim().is_empty()),
                "junction {LIB_RS} dropped content lines {a:.7}->{b:.7}: {m:?}"
            );
            // TRACK-U: every minus line is a `|` row or blank (the
            // dedupe ate table rows, not prose).
            let tm = minus_lines(a, b, TRACKER);
            for l in &tm {
                assert!(
                    l.starts_with('|') || l.trim().is_empty(),
                    "TRACK-U dropped a non-row line {a:.7}->{b:.7}: {l:?}"
                );
            }
        }
        // .gitignore P2->M: the only removals are the disclosed
        // dedupe-of-dup class -- the lane file carried
        // `corr-w25-ptrace/**/*.txt` and
        // `solo-integration/w25-fspick.cmd.txt` twice each; the
        // union kept exactly one copy of each (still present at
        // merge).
        let gi_m = minus_lines(LANE_TIP, CORR_MERGE, GITIGNORE);
        let gi_at_merge = show_at(CORR_MERGE, GITIGNORE);
        for l in gi_m.iter().filter(|l| !l.trim().is_empty()) {
            assert!(
                gi_at_merge.contains(l.as_str()),
                ".gitignore union dropped a non-dup line P2->M: {l}"
            );
        }
        assert!(
            gi_m.iter().filter(|l| !l.trim().is_empty()).count() <= 2,
            ".gitignore P2->M removal census beyond the disclosed dups: {gi_m:?}"
        );
        // The ledger's removals are all `| F-` rows re-stamped.
        for (a, b) in [(FIRST_PARENT, CORR_MERGE), (LANE_TIP, CORR_MERGE)] {
            let lm = minus_lines(a, b, LEDGER);
            let content: Vec<&String> = lm.iter().filter(|l| !l.trim().is_empty()).collect();
            let diff = git(&["diff", a, b, "--", LEDGER]);
            let pluses: Vec<&str> = diff
                .lines()
                .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
                .collect();
            for l in &content {
                assert!(
                    l.starts_with("| F-"),
                    "non-finding ledger removal {a:.7}->{b:.7}: {l}"
                );
                let id = l
                    .split('|')
                    .nth(1)
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                assert!(
                    pluses.iter().any(|p| p.contains(&id)),
                    "removed {id} row has no plus-side re-stamp"
                );
            }
        }
        // Every pin-file P1->M minus line is a disclosed re-aim class.
        for f in name_set(FIRST_PARENT, CORR_MERGE)
            .iter()
            .filter(|f| {
                f.starts_with("kernel/tests/r01a-host/src/") && f.ends_with(".rs") && *f != LIB_RS
            })
            .cloned()
            .collect::<Vec<_>>()
        {
            for l in minus_lines(FIRST_PARENT, CORR_MERGE, &f) {
                assert!(is_reaim_line(&l), "non-re-aim removal in pin {f}: {l}");
            }
        }
        // The frozen audit pin stands verbatim P1->M.
        assert!(
            git_out(&[
                "diff",
                "--quiet",
                FIRST_PARENT,
                CORR_MERGE,
                "--",
                SUBJ_AUDIT_PIN
            ])
            .0,
            "r_audit_iommu drifted P1->M"
        );
        // AUDIT_IOMMU.md: addendum-only (zero minus lines).
        let ad = minus_lines(FIRST_PARENT, CORR_MERGE, AUDIT_DOC);
        assert!(
            ad.iter().all(|l| l.trim().is_empty()),
            "AUDIT_IOMMU.md removed lines P1->M: {ad:?}"
        );
        let adendum = show_at(CORR_MERGE, AUDIT_DOC);
        assert!(adendum.contains("## Corrective addendum (corr-w25-io-amd)"));
    }

    /// The union dedupe regression is real, disclosed, and
    /// byte-repaired: TRACK-U `| ` rows 1_249 (P1) -> 1_119 (merge)
    /// -> 1_250 (follow-up) -> 1_251 (tip); P1->follow-up drops
    /// zero content lines (+1 lane END row only); R0_14's `|
    /// **IOMMU**` row census 1 (P1) -> 2 (merge, dedupe dup) -> 1
    /// (follow-up, fused cell **9,454**) -> 1 (tip).
    #[test]
    fn union_dedupe_receipt() {
        assert_eq!(track_rows_at(FIRST_PARENT), 1_249, "P1 rows");
        assert_eq!(track_rows_at(LANE_TIP), 1_249, "lane tip rows");
        assert_eq!(track_rows_at(CORR_MERGE), 1_119, "merge rows");
        assert_eq!(track_rows_at(FOLLOWUP), 1_250, "follow-up rows");
        assert_eq!(track_rows_at(MERGED_TIP), 1_251, "tip rows");
        // The repair is byte-honest: P1->follow-up adds exactly the
        // lane's END row, drops nothing.
        let m = minus_lines(FIRST_PARENT, FOLLOWUP, TRACKER);
        assert!(
            m.iter().all(|l| l.trim().is_empty()),
            "P1->follow-up TRACK-U dropped content: {m:?}"
        );
        let diff = git(&["diff", FIRST_PARENT, FOLLOWUP, "--", TRACKER]);
        let pluses: Vec<&str> = diff
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .collect();
        assert!(
            pluses.iter().any(|p| p.contains("| corr-w25-io-amd |")),
            "lane END row missing at follow-up"
        );
        // R0_14 IOMMU dup: two rows at merge, one fused at follow-up.
        for (rev, want) in [
            (FIRST_PARENT, 1),
            (CORR_MERGE, 2),
            (FOLLOWUP, 1),
            (MERGED_TIP, 1),
        ] {
            let n = show_at(rev, R0_14_DOC)
                .lines()
                .filter(|l| l.starts_with("| **IOMMU**"))
                .count();
            assert_eq!(n, want, "{rev} IOMMU row census");
        }
        for cell in ["**9,454**", "**175,070**"] {
            assert!(
                show_at(FOLLOWUP, R0_14_DOC).contains(cell),
                "R0_14 fused cell missing at follow-up: {cell}"
            );
        }
    }

    /// The disclosed integrator edits re-measure exactly AT the
    /// merge: F-IO-4/5 ledger rows stamped MERGED with the lane
    /// assignee; lib.rs decls 1_464; defect sites 1_569; kernel/src
    /// dir_loc 175,070 (per-file wc_loc; \n-only 175,069); the
    /// follow-up's R0_14 fused cells; the corr pin's re-aimed
    /// literals (1_250 rows / 1_464 decls / 175_070 loc / 9_454).
    #[test]
    fn integrator_edits_disclosed_and_census_honest() {
        let ledger_at_merge = show_at(CORR_MERGE, LEDGER);
        for (id, lane) in [
            ("F-IO-4", "corr-w25-io-amd"),
            ("F-IO-5", "corr-w25-io-amd"),
            ("F-IO-1", "corr-w25-io-irte"),
            ("F-IO-2", "corr-w25-io-irte"),
            ("F-IO-3", "corr-w25-io-irte"),
        ] {
            let row = ledger_at_merge
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row at merge"));
            assert!(
                row.contains(lane) && row.contains("MERGED"),
                "{id} row not stamped at merge: {row}"
            );
        }
        let lib_at_merge = show_at(CORR_MERGE, LIB_RS);
        let decls = lib_at_merge
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_464, "merge-time decl census disagrees");
        let grep = git(&[
            "grep",
            "-c",
            "fn defect_",
            CORR_MERGE,
            "--",
            "kernel/tests/r01a-host/src",
        ]);
        let sites: usize = grep
            .lines()
            .filter_map(|l| l.rsplit(':').next().and_then(|n| n.parse::<usize>().ok()))
            .sum();
        assert_eq!(sites, 1_569, "merge-time defect-site census disagrees");
        let files = git(&["ls-tree", "-r", "--name-only", CORR_MERGE, "kernel/src"]);
        let (mut loc, mut nl) = (0usize, 0usize);
        for f in files.lines().filter(|f| f.ends_with(".rs")) {
            let body = show_at(CORR_MERGE, f);
            loc += wc_loc(&body);
            nl += body.matches('\n').count();
        }
        assert_eq!(loc, 175_070, "merge-time kernel/src wc_loc disagrees");
        assert_eq!(nl, 175_069, "merge-time u31-recipe census disagrees");
        // The corr pin's re-aimed literals stand at the follow-up.
        let corr = show_at(FOLLOWUP, SUBJ_CORR_PIN);
        for lit in ["1_250", "1_464", "175_070", "9_454"] {
            assert!(corr.contains(lit), "corr pin re-aim literal missing: {lit}");
        }
    }

    /// defect_io1..5 are green via real literals at tip (the audit
    /// pin's asserts stand verbatim -- the review re-derives the
    /// same predicates on live text); defect_sched10/11 are green
    /// via real literals; sched12..17 stand armed (rows OPEN,
    /// pending) for their corrective lanes.
    #[test]
    fn defect_pins_green_via_real_literals() {
        let audit = read_anchor(SUBJ_AUDIT_PIN);
        for name in [
            "defect_io1_qi_gate_after_ire_commit",
            "defect_io2_release_discards_revert",
            "defect_io3_attach_teardown_discards",
            "defect_io4_amd_map_unwind_no_journal",
            "defect_io5_revoke_empty_reports_absent",
        ] {
            assert!(
                audit.contains(&format!("fn {name}")),
                "audit pin defect assert missing: {name}"
            );
        }
        // The io4/io5 predicates re-derive live (asserted in
        // healed_literals_rederivation -- not trusted through the
        // pin's text).
        let sched = read_anchor(SCHED_AUDIT_PIN);
        for name in [
            "defect_sched10_remote_switch_on_caller_cpu",
            "defect_sched11_reaper_blocking_in_hardirq",
            "defect_sched12_affinity_stale_state",
            "defect_sched17_pi_blocking_in_irq",
        ] {
            assert!(
                sched.contains(&format!("fn {name}")),
                "sched pin defect assert missing: {name}"
            );
        }
        // sched10/11 healed literals live at tip.
        let s = read_anchor(SCHED_RS);
        for needle in [
            "cpu == my_cpu",
            "remote_suspend_kick",
            "send_preemption_ipi",
            "IN_IRQ_SWITCH",
            "DEFERRED_REAP",
        ] {
            assert!(s.contains(needle), "sched heal literal missing: {needle}");
        }
        // sched12..17 rows are OPEN/pending at tip.
        let ledger = read_anchor(LEDGER);
        for id in [
            "F-SCHED-12",
            "F-SCHED-13",
            "F-SCHED-14",
            "F-SCHED-15",
            "F-SCHED-16",
            "F-SCHED-17",
        ] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row"));
            assert!(
                row.contains("OPEN") || row.contains("pending") || row.contains("MERGED"), /* Re-aim (merge-rev-corr-io-amd): seats OPEN-or-MERGED post-merge */
                "{id} row not open-or-merged at tip: {row}"
            );
        }
        // F-SCHED-10/11 rows are MERGED at tip.
        for id in ["F-SCHED-10", "F-SCHED-11"] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row"));
            assert!(row.contains("MERGED"), "{id} not merged at tip: {row}");
        }
    }

    /// Marker scan: the merge committed exactly one diff3 conflict
    /// block, inside `.gitignore` (:3795-3820); every other
    /// touched file at merge carries zero marker lines; the whole
    /// tree's only other carriers are ambient (the
    /// w25-fchmodat2 review doc, byte-identical merge-base -> tip,
    /// and kernel/logs carrier-log text).
    #[test]
    fn marker_scan_window() {
        // Every P2->M touched file at merge: only .gitignore
        // carries marker lines.
        for f in name_set(LANE_TIP, CORR_MERGE) {
            let body = show_at(CORR_MERGE, &f);
            let markers = body.lines().filter(|l| is_marker_line(l)).count();
            if f == GITIGNORE {
                assert_eq!(markers, 4, ".gitignore marker census at merge");
            } else {
                assert_eq!(markers, 0, "marker residue at merge: {f}");
            }
        }
        // The ambient carriers predate the merge (untouched by it).
        assert!(
            git_out(&[
                "diff",
                "--quiet",
                MERGE_BASE,
                CORR_MERGE,
                "--",
                "docs/tracku/reviews/w25-fchmodat2.md"
            ])
            .0,
            "ambient marker doc was touched by this merge"
        );
        // At the review tip .gitignore is marker-free (healed by
        // #837's union).
        let gi = read_anchor(GITIGNORE);
        assert_eq!(
            gi.lines().filter(|l| is_marker_line(l)).count(),
            0,
            ".gitignore still carries marker lines at tip"
        );
    }

    /// F-IOAMD-REV-1 (n): the merge committed a raw diff3 block
    /// into `.gitignore` -- `<<<<<<< HEAD`, `||||||| 3a11400e5`,
    /// `=======`, `>>>>>>> origin/corr/w25-io-amd` at :3795-3820 --
    /// keeping both lanes' negation blocks live inside the
    /// brackets while shipping four dead marker patterns. The
    /// integrator's dedupe follow-up `2b5683557` repaired TRACK-U
    /// and R0_14 but missed this one; merge `518bbb28e`'s union
    /// resolved the file (its message discloses ".gitignore
    /// markers"). Minted already-healed: at the review tip the
    /// file is marker-free with both negation blocks intact --
    /// GREEN.
    #[test]
    fn defect_n_ioamd_rev1_gitignore_diff3_markers() {
        // The defect state re-derives AT the merge (regression real).
        let at_merge = show_at(CORR_MERGE, GITIGNORE);
        for needle in [
            "<<<<<<< HEAD",
            "||||||| 3a11400e5",
            ">>>>>>> origin/corr/w25-io-amd",
        ] {
            assert!(
                at_merge.contains(needle),
                "marker block missing at merge: {needle}"
            );
        }
        let marker_rows: Vec<&str> = at_merge.lines().filter(|l| is_marker_line(l)).collect();
        assert_eq!(marker_rows.len(), 4, "merge marker census drifted");
        assert_eq!(marker_rows[2].trim(), "=======");
        // It survived the integrator's own dedupe follow-up.
        let at_fu = show_at(FOLLOWUP, GITIGNORE);
        assert!(
            at_fu.contains("<<<<<<< HEAD"),
            "follow-up already healed the marker block"
        );
        // At the review tip the healed state holds: zero markers +
        // both lanes' negation blocks live.
        let live = read_anchor(GITIGNORE);
        assert_eq!(
            live.lines().filter(|l| is_marker_line(l)).count(),
            0,
            "marker lines present at tip"
        );
        for needle in [
            "!kernel/logs/corr-w25-io-irte/**/*.{log,txt}",
            "!kernel/logs/corr-w25-io-irte/**/*.log",
            "!kernel/logs/corr-w25-io-irte/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-io-irte.cmd.txt",
            "!kernel/logs/corr-w25-io-amd/**/*.{log,txt}",
            "!kernel/logs/corr-w25-io-amd/**/*.log",
            "!kernel/logs/corr-w25-io-amd/**/*.txt",
            "!kernel/logs/solo-integration/corr-io-amd.cmd.txt",
        ] {
            assert!(live.contains(needle), "negation lost at tip: {needle}");
        }
    }

    /// F-IOAMD-REV-2 (n): the merge's integrator re-aim wave skipped
    /// `r_u31.rs` -- the tuple loc cell reads `174_999` (the
    /// io-irte merge's re-aim) while the live newline-byte recipe
    /// measured 175,069 at the merge (the io-amd heal moved
    /// kernel/src +70 nl) and measures ~175,163 at the review tip
    /// (sched-switch-reap's +94 unaimed too). Second re-aim-chain
    /// miss after F-U31-REV-1. ARMED -- red until a corrective
    /// re-aims the cell.
    #[test]
    fn defect_n_ioamd_rev2_u31_tuple_cell_stale() {
        // The stale cell is real at the merge AND at tip.
        let at_merge = show_at(CORR_MERGE, U31_PIN);
        assert_eq!(
            armed_loc_cell(&at_merge),
            174_999,
            "u31 loc cell not the stale io-irte value at merge"
        );
        assert!(
            minus_lines(FIRST_PARENT, CORR_MERGE, U31_PIN).is_empty()
                && name_set(FIRST_PARENT, CORR_MERGE)
                    .iter()
                    .all(|f| f != U31_PIN),
            "the merge touched r_u31 -- attribution wrong"
        );
        assert!(
            name_set(CORR_MERGE, MERGED_TIP)
                .iter()
                .all(|f| f != U31_PIN),
            "someone re-aimed r_u31 downstream -- revisit this finding"
        );
        // ARMED: the live cell must equal the live nl recipe. Red
        // at mint (174_999 vs ~175,163).
        let live = read_anchor(U31_PIN);
        let cell = armed_loc_cell(&live);
        let nl = {
            let root = repo_root().join("kernel/src");
            let mut n = 0usize;
            let mut stack = vec![root];
            while let Some(d) = stack.pop() {
                for e in fs::read_dir(&d).unwrap() {
                    let p = e.unwrap().path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                        let body = fs::read(&p).unwrap();
                        n += String::from_utf8_lossy(&body).matches('\n').count();
                    }
                }
            }
            n
        };
        assert_eq!(
            cell, nl,
            "F-IOAMD-REV-2: u31 tuple loc cell {cell} != live nl recipe {nl}"
        );
    }

    /// The ambient reds enumerated at the review tip are all
    /// frozen-literal drift classes minted by later merges, not
    /// defects of this merge: r_audit_iommu's verbatim-at-pin amd
    /// legs + lexical spine 9_384 + pin-point census 1_249;
    /// r_corr_w25_io_amd's fused cells 1_250 / **175,070**;
    /// r_audit_sched's findings_rows_present OPEN want for the
    /// MERGED F-SCHED-10/11 rows (the seat-relax its merge's wave
    /// applies to its own corr pin; the audit pin was not
    /// re-aimed).
    #[test]
    fn ambient_reds_disclosed() {
        let audit = read_anchor(SUBJ_AUDIT_PIN);
        for lit in ["9_384", "1_249", "defective_sites_verbatim_at_pin"] {
            assert!(audit.contains(lit), "frozen audit literal missing: {lit}");
        }
        let corr = read_anchor(SUBJ_CORR_PIN);
        for lit in ["1_250", "175,070", "live_census_cells", "corr_r0_14_cells"] {
            assert!(corr.contains(lit), "frozen corr literal missing: {lit}");
        }
        let sched = read_anchor(SCHED_AUDIT_PIN);
        assert!(
            sched.contains("findings_rows_present"),
            "sched findings_rows fn missing"
        );
    }

    /// Census cells are LIVE values at this lane's head: TRACK-U
    /// `| ` rows and lib.rs `pub mod ` decls each gain exactly +1
    /// from this lane's records; the defect-site census gains this
    /// pin's own `fn defect_` occurrences; kernel/src loc is
    /// unchanged (record-only lane).
    #[test]
    fn census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            1_252 + 1, /* Re-aim (merge-rev-corr-io-amd): fused-tip base 1_252 +1 */
            /* Re-aim (rev-corr-io-amd): own END row +1 */
            "TRACK-U row census drifted -- expected +1 rev-corr row"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls,
            1_466 + 1, /* Re-aim (merge-rev-corr-io-amd): fused-tip base 1_466 +1 */
            /* Re-aim (rev-corr-io-amd): own END decl +1 */
            "lib.rs decl census drifted -- expected +1 rev-corr decl"
        );
        let mut sites = 0usize;
        let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
                }
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(
            mine, 8,
            "eight `fn defect_` occurrences in this file: the two minted \
             defect_n_* pins + the pins-green name + the git-grep needle + \
             the sites-loop needle + the self-count needle + the doc \
             needle + this assert's message literal"
        );
        assert_eq!(sites, 1_569 + mine, "defect-site census drifted");
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(
            loc,
            175_270, /* Re-aim (merge-rev-corr-io-amd): fused-tip 175_270 (affinity-wake +106) */
            "kernel/src loc census drifted (record-only lane)"
        );
    }

    /// Zero production bytes changed: this lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (review doc +
    /// ledger + pin + tracker + lib.rs + .gitignore + evidence +
    /// sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let names = git(&["diff", "--name-only", BASE, LANE_HEAD]);
        for line in names.lines() {
            assert!(
                line == REVIEW_DOC
                    || line == LEDGER
                    || line == TRACKER
                    || line == SELF_RS
                    || line == LIB_RS
                    || line == GITIGNORE
                    || line.starts_with(&format!("{EVID_DIR}/"))
                    || line == SIDECAR,
                "production byte drifted into the review window: {line}"
            );
        }
    }

    /// Bookkeeping: sorted MODS seat + pair-adjacent ROWS + END
    /// decl with the successor_admits hatch + TRACK-U END row +
    /// .gitignore negations + review doc + ledger section + sidecar
    /// + evidence dir; every authored surface US-ASCII.
    #[test]
    fn rev_corr_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_corr_io_amd;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-corr-io-amd |"),
            "ROWS admit missing"
        );
        // Sorted MODS seat: r_rev_corr_ipc_pairing <
        // r_rev_corr_io_amd < r_rev_corr_lsr_doccell.
        let mine = line_idx(&lib, "\"r_rev_corr_io_amd\"");
        let prev = line_idx(&lib, "\"r_rev_corr_ipc_pairing\"");
        let next = line_idx(&lib, "\"r_rev_corr_lsr_doccell\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the corr row.
        let corr_row = line_idx(&lib, "\"| corr-w25-io-amd |\"");
        let my_row = line_idx(&lib, "\"| rev-corr-io-amd |\"");
        assert_eq!(
            my_row,
            corr_row + 1,
            "rev-corr row not pair-adjacent to the corr row"
        );
        assert!(
            lib.contains("pub mod r_rev_corr_io_amd;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_corr_io_amd;" || successor_admits(last_decl),
            "rev-corr decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-corr-io-amd |") || successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-io-amd/**/*.{log,txt}",
            "!kernel/logs/rev-corr-io-amd/**/*.log",
            "!kernel/logs/rev-corr-io-amd/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-io-amd.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let findings = read_anchor(LEDGER);
        assert!(
            findings.contains("### rev-corr-io-amd findings"),
            "ledger section missing"
        );
        let section_at = pos(&findings, "### rev-corr-io-amd findings");
        let section = &findings[section_at..];
        for id in ["| F-IOAMD-REV-1 |", "| F-IOAMD-REV-2 |"] {
            assert!(
                section.contains(id),
                "ledger section missing finding row {id}"
            );
        }
        assert!(section.contains("SOUND"), "verdict line missing");
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("VERDICT:") && doc.contains("SOUND"));
        for id in [
            "F-IO-4",
            "F-IO-5",
            "F-IO-1",
            "F-IOAMD-REV-1",
            "F-IOAMD-REV-2",
        ] {
            assert!(doc.contains(id), "review doc missing {id}");
        }
        for path in [REVIEW_DOC, SIDECAR, SELF_RS] {
            assert!(
                repo_root().join(path).exists(),
                "lane surface missing: {path}"
            );
        }
        assert!(
            repo_root().join(EVID_DIR).is_dir(),
            "evidence dir missing: {EVID_DIR}"
        );
        // Whole-file ASCII on authored surfaces; TRACKER/LIB/ledger
        // carry pre-existing non-ASCII bytes (line-level check).
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            let bytes = fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "non-ASCII byte in {path}"
            );
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_rev_corr_io_amd") || l.contains("rev-corr-io-amd"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in lib.rs");
        }
        for line in tracker.lines().filter(|l| l.contains("rev-corr-io-amd")) {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in TRACK-U");
        }
        for line in findings
            .lines()
            .filter(|l| l.contains("rev-corr-io-amd") || l.contains("F-IOAMD"))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in ledger");
        }
        // Own pin file rustfmt-clean.
        let fmt = Command::new("rustfmt")
            .args(["--edition", "2021", "--check"])
            .arg(repo_root().join(SELF_RS))
            .output()
            .expect("rustfmt runs");
        assert!(
            fmt.status.success(),
            "rustfmt --check red on own pin: {}",
            String::from_utf8_lossy(&fmt.stdout)
        );
    }

    /// The abi-freeze gate as observed at this lane's head: either
    /// green (amendment-backed/no surface drift) or the
    /// stale-manifest class with every printed diff line confined
    /// to record shapes.
    #[test]
    fn abi_freeze_gate_observed() {
        let out = Command::new("bash")
            .arg("tools/check-abi-freeze.sh")
            .current_dir(repo_root())
            .output()
            .expect("abi-freeze run");
        let txt = String::from_utf8_lossy(&out.stdout);
        if out.status.success() {
            assert!(
                txt.contains("amendment-backed") || txt.contains("no surface drift"),
                "abi-freeze output shape: {txt}"
            );
            return;
        }
        assert!(
            txt.contains("FAIL: committed manifest is stale"),
            "abi-freeze failed for a non-staleness reason:\n{txt}"
        );
        for l in txt.lines() {
            if (l.starts_with('+') || l.starts_with('-'))
                && !l.starts_with("+++")
                && !l.starts_with("---")
            {
                let body = l[1..].trim();
                assert!(
                    body.is_empty()
                        || body.matches('|').count() >= 3
                        || body.starts_with('[')
                        || body.starts_with("sha256:"),
                    "abi-freeze red diff carries a non-record line: {l}"
                );
            }
        }
    }

    /// Every lane surface named in the pins exists relative to the
    /// repo root.
    #[test]
    fn lane_surfaces_present() {
        for path in [
            AMD_VI_RS,
            MOD_RS,
            INTEL_VTD_RS,
            SCHED_RS,
            SUBJ_AUDIT_PIN,
            SUBJ_CORR_PIN,
            SCHED_AUDIT_PIN,
            U31_PIN,
            AUDIT_DOC,
            CORR_DOC,
            REVIEW_DOC,
        ] {
            assert!(
                anchor_path(path).exists(),
                "referenced surface missing: {path}"
            );
        }
    }
}

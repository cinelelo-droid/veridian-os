// SPDX-License-Identifier: MIT
//
//! r_rev_corr_io_irte -- record pins for lane
//! `rev-corr-io-irte`: the hostile re-verification of the
//! corr-w25-io-irte merge `284215d31` onto `wave1/integration`
//! (parents `3a11400e5` integration-side, `e97de199b` corr lane
//! tip; merge-base `c5fe9808c` -- the lane's own fork point),
//! reviewed at merged tip `2fcdfc209` (= this lane's base; slash
//! and dash refs agree). Subject heals: F-IO-1 (m,
//! `enable_unit_ir` committed GCMD.SIRTP/IRE to hardware BEFORE
//! the ECAP.QI guard -- an IR-but-no-QI unit armed interrupt
//! remapping over an orphaned all-zero IRTE table whose IEC
//! writes could never be flushed), F-IO-2 (m, `release_msi_route`
//! discarded `unprogram_msi_irte` via `let _ =` -- the owner
//! verdict carried no hardware-revert verdict, a failed IEC freed
//! the band slot + vector beside a possibly-stale cached route),
//! F-IO-3 (n, attach-side IRTE teardown arms discarded
//! `unprogram_device_irte` via `let _ =` while the sibling
//! `unprogram_irte_under_lease` logged residue). Review doc
//! docs/tracku/REV_CORR_IO_IRTE.md; subject review doc
//! docs/tracku/AUDIT_IOMMU.md; corr doc
//! docs/tracku/CORR_W25_IO_IRTE.md; sidecar
//! kernel/logs/solo-integration/rev-corr-io-irte.cmd.txt;
//! evidence kernel/logs/rev-corr-io-irte/.
//!
//! Re-derivations (all verified independently on the merged tree,
//! none trusted):
//!   MERGE-IDENTITY + UNION CLEAN: two-parent merge; first parent
//!     `3a11400e5` (the corr-w25-ld2-bootinfo merge), second
//!     `e97de199b` (the lane tip); merge-base `c5fe9808c` = the
//!     lane's fork point. The first-parent->merge kernel/src delta
//!     is exactly `intel_vtd.rs` +19/-14 + `iommu/mod.rs` +58/-5
//!     (the disclosed heal, iommu/ +58 net); the lane-tip->merge
//!     kernel/src delta is exactly `loader/mod.rs` + `main.rs` --
//!     the ld2-bootinfo content unioned in from the first parent's
//!     tree via graft merge `1615a85c6` (blobs == first-parent
//!     blobs `b0d0e8dac`/`1348ddf9e`); the heal blobs are
//!     byte-identical lane-tip == merge; `intel_vtd.rs` rides
//!     unchanged merge->tip (`mod.rs` gains the sibling io-amd
//!     F-IO-4/5 heal via merge `b24960be1`). All 60 delta files
//!     are records surfaces (docs/*, kernel/tests/*, kernel/logs/*,
//!     junctions); junctions drop zero content lines -- .gitignore's
//!     two minus lines are relocated negations still present at
//!     merge, TRACK-U/lib.rs drop zero, the ledger's five removals
//!     are the `| F-LD2-1 |`/`| F-LD2-3 |`/`| F-IO-1..3 |` rows
//!     re-resolved by the union (each armed OPEN in the lane's
//!     copy), R0_14's five removals are the fused cells (iommu/,
//!     loader/, top-level, total, IOMMU section), AUDIT_IOMMU.md
//!     drops zero (the addendum appended cleanly).
//!   HEALS REAL at tip: `if !ecap_qi(caps.ecap)` (intel_vtd.rs:1206)
//!     serial-logs + returns `Err(UnsafeToEnable)` BEFORE
//!     `ir_table_size_sel`/`allocate_table_block`/`IrEnable::begin`/
//!     `machine.run(regs)` (:1214/:1215/:1222/:1223) -- the IRTE
//!     table is never allocated and the unit never arms;
//!     `release_msi_route`'s `if let Err(err) =
//!     intel_vtd::unprogram_msi_irte(..)` arm frees the band slot,
//!     serial-logs `route release residue`, returns `false`
//!     (mod.rs:1357-1370); both attach arms ride `if let Err(err) =
//!     intel_vtd::unprogram_device_irte(..)` with `gate refusal
//!     residue` (:2804) and `attach unwind residue` (:2842); zero
//!     `let _ =` discards remain on the unprogram family
//!     kernel/src-wide.
//!   DEFECT FLIPS REAL: `defect_io1_qi_gate_after_ire_commit`
//!     asserts `qi < run` (the healed order), `defect_io2_` /
//!     `defect_io3_` assert zero `let _ =` discards -- all verbatim
//!     (the merge's audit-pin minus-lines are disclosed Re-aim
//!     classes only) and green via the real literals.
//!   DISCLOSURES HONEST: F-IO-1/2/3 ledger rows
//!     `corr-w25-io-irte | MERGED |` (F-IO-4/5 stamped by the
//!     sibling corr-w25-io-amd at tip); the audit doc's corrective
//!     addendum carries three `| F-IO-* | CLOSED |` rows; zero stray
//!     `+`-prefixed remnants at merge or tip; census re-measured
//!     exact AT the merge (rows 1_249 / decls 1_463 / defect sites
//!     1_569 / newline loc 174_999 / dir_loc 175_000 / u31 unsafe
//!     836 / asm 171 / R0_14 iommu cell **9,384**).
//!   MERGE->TIP DISCLOSED: every kernel/src delta attributes to a
//!     documented merge -- io-amd `b24960be1` (amd_vi.rs + mod.rs),
//!     sched-switch-reap `518bbb28e` (scheduler.rs),
//!     sched-affinity-wake `5dcf9b86f` (sc.rs + scheduler.rs); the
//!     integrator commits `2b5683557` + `2fcdfc209` are
//!     records-only for kernel/src; `intel_vtd.rs` byte-identical
//!     merge->tip.
//!   NEW FINDING F-U31-REV-2 (n): `r_u31::u31_lib_end_and_recount`'s
//!     tuple pins (250, 174_999, 836, 171) but the live recipe at
//!     review tip measures (250, 175_269, 842, 171) -- the io-amd
//!     (+70 loc/+2 unsafe), sched-switch-reap (+94/+1) and
//!     sched-affinity-wake (+106/+3) merges each ran their own
//!     janitorial re-aim passes and none touched `r_u31.rs` -- the
//!     same missed-cell class as F-U31-REV-1, three consecutive
//!     misses in the re-aim chain. Expected-red pin
//!     `defect_n_u31rev2_u31_cells_stale` armed.
//!
//! VERDICT: SOUND -- 0c/0M/0m/1n. One n finding minted (stale
//! census cells, fix lane pending); everything else clean.
//!
//! Lane contract: RECORD-ONLY. Zero kernel/src bytes.

#[cfg(test)]
mod r_rev_corr_io_irte {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_io_irte.rs";
    const INTEL_VTD_RS: &str = "kernel/src/iommu/intel_vtd.rs";
    const IOMMU_MOD_RS: &str = "kernel/src/iommu/mod.rs";
    const AMD_VI_RS: &str = "kernel/src/iommu/amd_vi.rs";
    const LOADER_MOD_RS: &str = "kernel/src/loader/mod.rs";
    const MAIN_RS: &str = "kernel/src/main.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const SC_RS: &str = "kernel/src/sched/sc.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_IO_IRTE.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_IOMMU.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_IO_IRTE.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_iommu.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_io_irte.rs";
    const LD2_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_ld2_bootinfo.rs";
    const U31_PIN: &str = "kernel/tests/r01a-host/src/r_u31.rs";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-io-irte.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-io-irte";

    /// The merge under review (full sha) -- "Merge corr-w25-io-irte
    /// (PR #835)".
    const CORR_MERGE: &str = "284215d31a55ea7090b9567ab5dc74281de64adc";
    /// The integration-side first parent (the corr-w25-ld2-bootinfo
    /// merge, already carrying the ld2 graft `1615a85c6`).
    const FIRST_PARENT: &str = "3a11400e50c3f230cb0fd0c81769eb7773034727";
    /// The corr lane tip (merge second parent).
    const LANE_TIP: &str = "e97de199b9d64d33a3fdea5ea75cbc0d7a215859";
    /// The frozen merge-base -- the lane's fork point off the
    /// integration tip.
    const MERGE_BASE: &str = "c5fe9808c337bd91ebff2143c46a495c89c3c0b6";
    /// The merged tip this re-verification ran at (= lane base).
    const MERGED_TIP: &str = "2fcdfc2094a6be8e3670163d34f7918db88260ed";
    /// The subsequent documented merges covering the merge->tip
    /// kernel/src window.
    const IO_AMD_MERGE: &str = "b24960be1e90465734a494d905cf1b13fdb92394";
    const SCHED_REAP_MERGE: &str = "518bbb28e76019568d74edc9d7b8cde8e99a052c";
    const SCHED_AFFIN_MERGE: &str = "5dcf9b86fe019a8a5bc97f4340dce1ff368717b9";
    /// The integrator records-only follow-up commit.
    const JANITORIAL: &str = "2b56835573d531e227e45db82c261330f573e024";
    /// Lane base == reviewed merged tip; LANE_HEAD is filled after
    /// the content commit (records surfaces land first).
    const BASE: &str = MERGED_TIP;
    const LANE_HEAD: &str = "7187f296e8f79773ae4858761e2eba8344eb0706";

    /// wc-style line count under the merge26 convention: lossy
    /// decode, '\n' count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// dir_loc over .rs files (kernel/src carries one non-UTF-8 file
    /// -- read bytes and lossy-decode).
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

    /// The r_u31 recipe: newline-byte count only (no unterminated
    /// bonus) over .rs files.
    fn nl_loc(dir: &Path) -> usize {
        let mut total = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    total += fs::read(&p)
                        .unwrap()
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count();
                }
            }
        }
        total
    }

    /// The u31 unsafe recipe: `unsafe {` + `unsafe fn` +
    /// `unsafe impl` occurrences over kernel/src .rs files.
    fn unsafe_recipe(dir: &Path) -> usize {
        let mut total = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    let t = String::from_utf8_lossy(&body);
                    total += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                }
            }
        }
        total
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// The fn body enclosing byte offset `at`: from the enclosing
    /// `fn ` opener's line start to the next column-0 `}`.
    fn fn_body_at(text: &str, at: usize) -> &str {
        let upto = at + 3;
        let i = text[..upto].rfind("fn ").expect("enclosing fn");
        let fstart = text[..i].rfind('\n').map(|n| n + 1).unwrap_or(0);
        let j = text[at..].find("\n}").expect("fn close");
        &text[fstart..at + j + 2]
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

    /// The blob sha of `path` at `rev` (empty when absent).
    fn blob_at(rev: &str, path: &str) -> String {
        git(&["rev-parse", &format!("{rev}:{path}")])
            .trim()
            .to_string()
    }

    /// File text at `rev` via `git show rev:path`.
    fn at_rev(rev: &str, path: &str) -> String {
        git(&["show", &format!("{rev}:{path}")])
    }

    // ----- merge identity + union byte-honesty -----

    /// Merge identity: `284215d31` is a two-parent merge with first
    /// parent `3a11400e5` (the corr-w25-ld2-bootinfo merge) and
    /// second `e97de199b` (the corr lane tip); the merge-base is
    /// `c5fe9808c` -- the lane's own fork point. The
    /// first-parent->merge kernel/src delta is exactly `intel_vtd.rs`
    /// +19/-14 + `iommu/mod.rs` +58/-5 (the disclosed heal, iommu/
    /// +58 net to 9_384); the lane-tip->merge kernel/src delta is
    /// exactly `loader/mod.rs` + `main.rs` -- the ld2-bootinfo
    /// content unioned in from the first parent's tree (blobs ==
    /// `b0d0e8dac`/`1348ddf9e`, grafted by `1615a85c6` inside the
    /// first parent); the heal blobs are byte-identical lane-tip ==
    /// merge; `intel_vtd.rs` is byte-identical merge->tip. Every
    /// other delta file is a records surface.
    #[test]
    fn merge_identity_and_window() {
        let parents = git(&["rev-list", "--parents", "-n1", CORR_MERGE]);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {CORR_MERGE} is not two-parent");
        assert_eq!(
            cols[1], FIRST_PARENT,
            "first parent not the ld2-bootinfo merge"
        );
        assert_eq!(cols[2], LANE_TIP, "second parent not the corr lane tip");
        for sha in [CORR_MERGE, MERGED_TIP, MERGE_BASE] {
            assert!(
                git_out(&["merge-base", "--is-ancestor", sha, "HEAD"]).0,
                "{sha} not an ancestor of HEAD"
            );
        }
        let mb = git(&["merge-base", FIRST_PARENT, LANE_TIP]);
        assert_eq!(
            mb.trim(),
            MERGE_BASE,
            "merge-base is not the lane fork c5fe9808c"
        );
        // The first-parent->merge kernel/src delta is exactly the
        // F-IO-1/2/3 heal: intel_vtd.rs +19/-14, iommu/mod.rs +58/-5.
        let num = git(&[
            "diff",
            "--numstat",
            FIRST_PARENT,
            CORR_MERGE,
            "--",
            "kernel/src/",
        ]);
        let mut rows: Vec<&str> = num.lines().collect();
        rows.sort();
        assert_eq!(
            rows,
            vec![
                "19\t14\tkernel/src/iommu/intel_vtd.rs",
                "58\t5\tkernel/src/iommu/mod.rs"
            ],
            "P1->merge kernel/src delta is not exactly the heal: {num}"
        );
        // The lane-tip->merge kernel/src delta is exactly
        // loader/mod.rs + main.rs -- the ld2-bootinfo content
        // unioned in from the first parent's tree (the lane forked
        // before 3a11400e5's ld2 graft merged).
        let ksrc = git(&[
            "diff",
            "--name-only",
            LANE_TIP,
            CORR_MERGE,
            "--",
            "kernel/src/",
        ]);
        let mut graft: Vec<&str> = ksrc.lines().collect();
        graft.sort();
        assert_eq!(
            graft,
            vec![LOADER_MOD_RS, MAIN_RS],
            "lane-tip->merge kernel/src delta beyond the ld2 graft: {ksrc}"
        );
        for f in [LOADER_MOD_RS, MAIN_RS] {
            assert_eq!(
                blob_at(FIRST_PARENT, f),
                blob_at(CORR_MERGE, f),
                "{f} did not land the first-parent blob verbatim"
            );
        }
        // The heal blobs are byte-identical lane-tip == merge.
        for f in [INTEL_VTD_RS, IOMMU_MOD_RS] {
            assert_eq!(
                blob_at(LANE_TIP, f),
                blob_at(CORR_MERGE, f),
                "{f} drifted lane-tip -> merge"
            );
        }
        // intel_vtd rides unchanged merge->tip (mod.rs gains the
        // sibling io-amd F-IO-4/5 heal via b24960be1 -- asserted in
        // merge_to_tip_window_disclosed).
        assert_eq!(
            blob_at(CORR_MERGE, INTEL_VTD_RS),
            blob_at(MERGED_TIP, INTEL_VTD_RS),
            "intel_vtd drifted merge -> tip"
        );
        // Lane-authored surfaces are byte-identical lane-tip->merge.
        for f in [CORR_DOC] {
            assert!(
                git_out(&["diff", "--quiet", LANE_TIP, CORR_MERGE, "--", f]).0,
                "lane surface {f} drifted tip->merge"
            );
        }
        // The corr lane's evidence dir + sidecar land verbatim too.
        assert!(
            git_out(&[
                "diff",
                "--quiet",
                LANE_TIP,
                CORR_MERGE,
                "--",
                "kernel/logs/corr-w25-io-irte/",
                "kernel/logs/solo-integration/corr-w25-io-irte.cmd.txt",
            ])
            .0,
            "corr evidence/sidecar drifted tip->merge"
        );
        // Every other lane-tip->merge delta is a records union
        // surface: docs, pins, kernel/logs (the ld2 lane's evidence
        // unioned in from the first parent's tree), the junctions --
        // plus the single loader+main graft above.
        let all = git(&["diff", "--name-only", LANE_TIP, CORR_MERGE]);
        for f in all.lines() {
            let ok = f.starts_with("docs/")
                || f.starts_with("kernel/tests/")
                || f.starts_with("kernel/logs/")
                || f == GITIGNORE
                || f == TRACKER
                || f == LOADER_MOD_RS
                || f == MAIN_RS;
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
        assert_eq!(all.lines().count(), 60, "merge delta file census drifted");
    }

    /// Union byte-honesty on the junctions: .gitignore's two minus
    /// lines are relocated negations (both still present at merge);
    /// TRACK-U drops zero lines; lib.rs drops zero lines; the
    /// ledger's five removals are the `| F-LD2-1 |`/`| F-LD2-3 |`/
    /// `| F-IO-1..3 |` rows re-resolved by the union (each armed
    /// OPEN in the lane's copy); R0_14's five removals are the fused
    /// cells (iommu/ cluster, loader/ cluster, top-level, total,
    /// IOMMU section row); AUDIT_IOMMU drops zero (the addendum
    /// appended cleanly). Pin removals lane-tip->merge are the
    /// disclosed classes only, per-file census asserted.
    #[test]
    fn union_junctions_byte_honest() {
        // .gitignore: two minus lines, both relocated negations that
        // are still present at merge (the union re-sorted the lane's
        // evidence block against the P1 side).
        let m = minus_lines(LANE_TIP, CORR_MERGE, GITIGNORE);
        assert_eq!(m.len(), 2, ".gitignore minus census drifted: {m:?}");
        for l in &m {
            let t = l.trim();
            assert!(
                t == "!kernel/logs/corr-w25-ptrace/**/*.txt"
                    || t == "!kernel/logs/solo-integration/w25-fspick.cmd.txt",
                ".gitignore dropped a content line at merge: {l}"
            );
            assert!(
                git(&["show", &format!("{CORR_MERGE}:{GITIGNORE}")]).contains(t),
                "relocated .gitignore line vanished at merge: {l}"
            );
        }
        // TRACK-U drops zero lines (pure +1-row union).
        let t = minus_lines(LANE_TIP, CORR_MERGE, TRACKER);
        assert!(
            t.iter().all(|l| l.trim().is_empty()),
            "TRACK-U dropped content lines at merge: {t:?}"
        );
        // lib.rs drops zero lines (pure union -- the lane's MODS/ROWS
        // admits land cleanly).
        let lib_minus = minus_lines(LANE_TIP, CORR_MERGE, LIB_RS);
        assert_eq!(
            lib_minus.len(),
            0,
            "lib.rs minus census drifted: {lib_minus:?}"
        );
        // Ledger removals confined to the five re-resolved finding
        // rows -- every one a `| F-` row, ids enumerated, each armed
        // OPEN in the lane's copy.
        let ledger_minus = minus_lines(LANE_TIP, CORR_MERGE, LEDGER);
        assert_eq!(
            ledger_minus.len(),
            5,
            "ledger removal census drifted: {ledger_minus:?}"
        );
        for (i, id) in ["F-LD2-1", "F-LD2-3", "F-IO-1", "F-IO-2", "F-IO-3"]
            .iter()
            .enumerate()
        {
            let l = &ledger_minus[i];
            assert!(l.starts_with("| F-"), "non-finding ledger removal: {l}");
            assert!(
                l.contains(&format!("| {id} |")),
                "ledger removal outside the disclosed re-resolution set: {l}"
            );
            assert!(l.contains("OPEN"), "re-resolved row was not armed: {l}");
        }
        // R0_14 removals confined to the five fused cells (iommu/
        // cluster, loader/ cluster, top-level, **total**, **IOMMU**
        // section row).
        let r0_minus = minus_lines(LANE_TIP, CORR_MERGE, R0_14);
        assert_eq!(
            r0_minus.len(),
            5,
            "R0_14 removal census drifted: {r0_minus:?}"
        );
        for l in &r0_minus {
            assert!(
                l.starts_with("| `iommu/`")
                    || l.starts_with("| `loader/`")
                    || l.starts_with("| top-level")
                    || l.starts_with("| **total**")
                    || l.starts_with("| **IOMMU**"),
                "R0_14 removal outside the fused cells: {l}"
            );
        }
        // The audit doc drops zero lines -- the corrective addendum
        // appended cleanly.
        let doc_minus = minus_lines(LANE_TIP, CORR_MERGE, AUDIT_DOC);
        assert_eq!(
            doc_minus.len(),
            0,
            "audit doc removal census drifted: {doc_minus:?}"
        );
        // Pin removals per file, lane-tip->merge, disclosed classes.
        let cases: &[(&str, usize)] = &[
            (AUDIT_PIN, 9),
            (CORR_PIN, 5),
            (LD2_PIN, 0),
            (U31_PIN, 2),
            ("kernel/tests/r01a-host/src/r_corr_w25_lsr_doccell.rs", 16),
            ("kernel/tests/r01a-host/src/r34_6.rs", 14),
            ("kernel/tests/r01a-host/src/r_corr_w25_u31_rev1.rs", 10),
            (
                "kernel/tests/r01a-host/src/r_rev_corr_vcpu_lifecycle_order.rs",
                9,
            ),
            ("kernel/tests/r01a-host/src/r_rev_corr_lsr_rev1.rs", 9),
            ("kernel/tests/r01a-host/src/r_corr_w25_vmx_rip_order.rs", 7),
            ("kernel/tests/r01a-host/src/r_corr_w25_lsr_rev1.rs", 7),
            ("kernel/tests/r01a-host/src/r_rev_corr_u31_rev1.rs", 6),
            ("kernel/tests/r01a-host/src/r_audit_loader2.rs", 6),
            ("kernel/tests/r01a-host/src/r_rev_corr_ipc_doors.rs", 5),
            ("kernel/tests/r01a-host/src/r_corr_w25_space_doors.rs", 5),
            ("kernel/tests/r01a-host/src/r_corr_w25_ipc_pairing.rs", 5),
            ("kernel/tests/r01a-host/src/r_audit_space_doors.rs", 5),
            ("kernel/tests/r01a-host/src/r_corr_w25_pmm_freedoc.rs", 4),
            ("kernel/tests/r01a-host/src/r_audit_vm_runloop.rs", 4),
            ("kernel/tests/r01a-host/src/r_audit_sched.rs", 4),
            ("kernel/tests/r01a-host/src/r_audit_ipc_threads.rs", 4),
            ("kernel/tests/r01a-host/src/r_rev_corr_vmx_rip_order.rs", 3),
            ("kernel/tests/r01a-host/src/r_rev_corr_space_doors.rs", 3),
            ("kernel/tests/r01a-host/src/r_rev_corr_pmm_freedoc.rs", 3),
            ("kernel/tests/r01a-host/src/r_rev_corr_lsr_doccell.rs", 3),
            (
                "kernel/tests/r01a-host/src/r_rev_corr_vcpu_pending_relatch.rs",
                2,
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_w25_fix_loader_spawn.rs",
                1,
            ),
            ("kernel/tests/r01a-host/src/r_rev_fix_vmx_worldswitch.rs", 1),
            ("kernel/tests/r01a-host/src/r_rev_fix_pmm_cdt.rs", 1),
            ("kernel/tests/r01a-host/src/r_rev_fix_ipc_threads.rs", 1),
            ("kernel/tests/r01a-host/src/r_rev_fix_cap_lifecycle.rs", 1),
            ("kernel/tests/r01a-host/src/r_rev_corr_pmm_cdt.rs", 1),
            (
                "kernel/tests/r01a-host/src/r_rev_corr_cap_lifecycle_rev.rs",
                1,
            ),
            ("kernel/tests/r01a-host/src/r_rev_audit_ipc_threads.rs", 1),
            ("kernel/tests/r01a-host/src/r_fix_w25_ipc_threads.rs", 1),
            (
                "kernel/tests/r01a-host/src/r_corr_w25_vcpu_pending_relatch.rs",
                1,
            ),
            (
                "kernel/tests/r01a-host/src/r_corr_w25_vcpu_lifecycle_order.rs",
                1,
            ),
            ("kernel/tests/r01a-host/src/r_corr_w25_ipc_doors.rs", 1),
            (
                "kernel/tests/r01a-host/src/r_corr_w25_fix_vmx_worldswitch_rev.rs",
                1,
            ),
            (
                "kernel/tests/r01a-host/src/r_corr_w25_fix_cap_lifecycle_rev.rs",
                1,
            ),
        ];
        for (f, want) in cases {
            let m = minus_lines(LANE_TIP, CORR_MERGE, f);
            assert_eq!(&m.len(), want, "pin {f} removal census drifted: {m:?}");
        }
        // The audit pin's nine removals are the disclosed re-aim
        // classes only.
        let audit_minus = minus_lines(LANE_TIP, CORR_MERGE, AUDIT_PIN);
        for l in &audit_minus {
            assert!(
                l.contains("| OPEN |")
                    || l.contains("| MERGED |")
                    || l.contains("let _ =")
                    || l.contains("unprogram_msi_irte")
                    || l.contains("unprogram_device_irte")
                    || l.contains("9_326")
                    || l.contains("1_248")
                    || l.contains("1_462")
                    || l.contains("174_942")
                    || l.contains("175_000")
                    || l.contains("2,")
                    || l.contains("run < qi")
                    || l.contains("Re-aim")
                    || l.contains("assert")
                    || l.contains("pin-time defect count")
                    || l.trim().starts_with("//")
                    || l.trim() == ");"
                    || l.trim() == "}",
                "audit pin removal is not a disclosed re-aim literal: {l}"
            );
        }
        // The corr pin's five removals are the disclosed classes:
        // the `| OPEN |`-only want re-aimed to OPEN-or-MERGED, the
        // census cells re-derived at the merge, the healed literal
        // needle swapped in.
        let corr_minus = minus_lines(LANE_TIP, CORR_MERGE, CORR_PIN);
        for l in &corr_minus {
            assert!(
                l.contains("| OPEN |")
                    || l.contains("1_248")
                    || l.contains("1_462")
                    || l.contains("174_863")
                    || l.contains("let_=intel_vtd::unprogram_device_irte")
                    || l.contains("assert")
                    || l.trim().starts_with("//")
                    || l.trim() == ");"
                    || l.trim() == "}",
                "corr pin removal is not a disclosed re-aim literal: {l}"
            );
        }
        // The u31 pin's two removals are the tuple's loc + unsafe
        // cells re-derived at the merge.
        let u31_minus = minus_lines(LANE_TIP, CORR_MERGE, U31_PIN);
        assert!(
            u31_minus
                .iter()
                .all(|l| l.contains("174_804") || l.contains("834")),
            "u31 removal outside the disclosed tuple cells: {u31_minus:?}"
        );
        // Every remaining pin-file minus line is a census literal /
        // Re-aim comment / assert wrapper / disclosed needle literal.
        let all_pins = git(&[
            "diff",
            "--name-only",
            LANE_TIP,
            CORR_MERGE,
            "--",
            "kernel/tests/",
        ]);
        let named: Vec<&str> = cases.iter().map(|(f, _)| *f).chain([LIB_RS]).collect();
        for f in all_pins.lines() {
            if named.iter().any(|n| n == &f) {
                continue;
            }
            let m = minus_lines(LANE_TIP, CORR_MERGE, f);
            for l in &m {
                let t = l.trim();
                let needle_literal = l.contains("pos(")
                    || l.contains("matches(")
                    || l.contains("contains(")
                    || l.contains("ends_with")
                    || l.contains(".expect(")
                    || l.contains(".as_mut()")
                    || l.contains("domains[")
                    || l.contains("table[")
                    || l.contains("flat_")
                    || l.contains("findings[")
                    || l.contains("section_at")
                    || l.contains("tail.starts_with")
                    || l.contains("r.ends_with")
                    || l.contains("line.ends_with")
                    || l.contains("let section")
                    || l.contains("vec![")
                    || l.contains("lit")
                    || l.contains("window")
                    || l.contains("armed_loc_cell")
                    || l.contains("dir_loc")
                    || l.contains("unsafe")
                    || l.contains("u31");
                assert!(
                    l.chars().any(|c| c.is_ascii_digit())
                        || l.contains("Re-aim")
                        || l.contains("assert")
                        || l.contains("| ")
                        || l.contains("let_")
                        || l.contains("let _")
                        || t.starts_with("//")
                        || t.is_empty()
                        || t == ");"
                        || t == "}"
                        || t == ")"
                        || needle_literal,
                    "pin {f} removal is not a disclosed literal class: {l}"
                );
            }
        }
    }

    // ----- F-IO-1/2/3 heals: positional re-derivation -----

    /// F-IO-1 (m): `enable_unit_ir` now refuses an IR-but-no-QI
    /// unit BEFORE any IRTE table allocation or register commit --
    /// `if !ecap_qi(caps.ecap)` serial-logs and returns
    /// `Err(UnsafeToEnable)` ahead of `ir_table_size_sel`,
    /// `allocate_table_block`, `IrEnable::begin` and
    /// `machine.run(regs)`. The `interrupt_remap` early `Ok(None)`
    /// arm stays ahead of the gate (IR-absent units don't need QI).
    /// F-IO-2 (m): `release_msi_route`'s
    /// `if let Err(err) = intel_vtd::unprogram_msi_irte(..)` arm
    /// frees the band slot for the self-healing re-mint, serial-logs
    /// `route release residue`, returns `false` so the caller
    /// refuses the vector free. F-IO-3 (n): both attach teardown
    /// arms ride `if let Err(err) = intel_vtd::unprogram_device_irte(..)`
    /// logging `gate refusal residue` / `attach unwind residue`.
    #[test]
    fn io_heals_real() {
        let vtd = read_anchor(INTEL_VTD_RS);
        let eui = fn_body_at(&vtd, pos(&vtd, "fn enable_unit_ir"));
        // F-IO-1: the interrupt_remap early Ok(None) arm precedes
        // the ecap_qi gate; the gate precedes every allocation and
        // register commit.
        let ir_arm = pos(eui, "if !caps.caps.interrupt_remap");
        let qi = pos(eui, "if !ecap_qi(caps.ecap)");
        let sel = pos(eui, "ir_table_size_sel(max_sid)");
        let alloc = pos(eui, "allocate_table_block(");
        let begin = pos(eui, "IrEnable::begin(");
        let run = pos(eui, "machine.run(regs)");
        for (name, p) in [
            ("interrupt_remap arm", ir_arm),
            ("ecap_qi gate", qi),
            ("size sel", sel),
            ("table alloc", alloc),
            ("IrEnable begin", begin),
            ("machine.run", run),
        ] {
            assert_ne!(p, usize::MAX, "enable_unit_ir lost its {name}");
        }
        assert!(
            ir_arm < qi && qi < sel && sel < alloc && alloc < begin && begin < run,
            "F-IO-1 heal misplaced: need ir-arm < qi-gate < sel < \
             alloc < begin < run (ir={ir_arm} qi={qi} sel={sel} \
             alloc={alloc} begin={begin} run={run})"
        );
        // The gate fails closed: serial-log + Err(UnsafeToEnable),
        // and no register commit can precede it.
        let gate = &eui[qi..sel];
        assert!(
            gate.contains("serial_println")
                && gate.contains("return Err(IommuError::UnsafeToEnable)"),
            "ecap_qi gate does not fail closed: {gate}"
        );
        assert!(
            !eui[..qi].contains("machine.run") && !eui[..qi].contains("IrEnable::begin"),
            "a register commit precedes the QI gate"
        );
        // The early Ok(None) arm returns before any gate work.
        assert!(
            eui[ir_arm..qi].contains("return Ok(None)"),
            "IR-absent early arm lost its Ok(None)"
        );
        // F-IO-2: the release arm folds the hardware-revert verdict
        // into the owner verdict.
        let m = read_anchor(IOMMU_MOD_RS);
        let rel = fn_body_at(&m, pos(&m, "fn release_msi_route"));
        let call = pos(rel, "intel_vtd::unprogram_msi_irte(");
        assert_ne!(
            call,
            usize::MAX,
            "release_msi_route lost the unprogram call"
        );
        assert!(
            rel[..call].ends_with("if let Err(err) =\n                ")
                || rel[..call].ends_with("if let Err(err) = "),
            "the revert call is not under the if-let-Err arm"
        );
        let residue = pos(rel, "route release residue");
        assert!(residue > call, "release arm missing the residue serial log");
        assert!(
            rel[residue..].contains("return false"),
            "release arm does not refuse the vector free"
        );
        assert!(
            !rel.contains("let _ = intel_vtd::unprogram_msi_irte"),
            "release_msi_route still discards the revert verdict"
        );
        // F-IO-3: every IRTE teardown residue site sits inside an
        // if-let-Err arm (three unprogram_device_irte call sites in
        // mod.rs -- all `if let Err(err) =` guarded).
        let calls: Vec<usize> = {
            let mut v = Vec::new();
            let mut at = 0usize;
            while let Some(p) = m[at..].find("unprogram_device_irte(") {
                v.push(at + p);
                at += p + 20;
            }
            v
        };
        for call in &calls {
            // All three call sites ride `if let Err(err) =` on the
            // same statement (single-line or wrapped two-line
            // shape).
            let start = call.saturating_sub(120);
            let win = &m[start..*call];
            assert!(
                win.contains("if let Err(err) ="),
                "an unprogram_device_irte call is not if-let-Err guarded"
            );
        }
        for lit in ["gate refusal residue", "attach unwind residue"] {
            let site = pos(&m, lit);
            assert_ne!(site, usize::MAX, "mod.rs lost the {lit} literal");
            let iferr = m[..site].rfind("if let Err(err)").unwrap_or(usize::MAX);
            assert!(
                iferr != usize::MAX && site - iferr < 900,
                "{lit} is not inside its if-let-Err arm"
            );
        }
    }

    /// New-defect sweep over the heal machinery itself. F-IO-1:
    /// the gate is unreachable for IR-absent units only via the
    /// early `Ok(None)` arm -- nothing between the early arm and
    /// the gate can commit (no second `machine.run`/`IrEnable::begin`/
    /// `allocate_table_block` before the gate). F-IO-2: the band
    /// slot free + residue log + `return false` all sit inside the
    /// err arm, and the happy-path free ordering is verbatim
    /// (owner check still precedes the revert). F-IO-3: every
    /// `unprogram_device_irte` call site in kernel/src is either
    /// the `if let Err` shape or the sibling lease path -- the
    /// file-wide `let _ =` census is zero (asserted in io_heals_real;
    /// re-derived here against the flattened body).
    #[test]
    fn io_heal_sweep_sound() {
        let vtd = read_anchor(INTEL_VTD_RS);
        let eui = fn_body_at(&vtd, pos(&vtd, "fn enable_unit_ir"));
        let qi = pos(eui, "if !ecap_qi(caps.ecap)");
        // No commit verb can appear before the gate inside the body.
        for banned in [
            "machine.run",
            "IrEnable::begin",
            "allocate_table_block",
            "encode_irta",
        ] {
            assert!(
                !eui[..qi].contains(banned),
                "{banned} precedes the QI gate -- F-IO-1 heal unsound"
            );
        }
        // Only the interrupt_remap early arm precedes the gate.
        let early = &eui[..qi];
        let returns: Vec<&str> = early
            .lines()
            .filter(|l| l.trim_start().starts_with("return "))
            .collect();
        assert!(
            returns.iter().all(|l| l.contains("Ok(None)")),
            "a non-Ok(None) return precedes the QI gate: {returns:?}"
        );
        // F-IO-2: within the err arm the order is free-band ->
        // serial residue -> return false; the `if let` opens the arm.
        let m = read_anchor(IOMMU_MOD_RS);
        let rel = fn_body_at(&m, pos(&m, "fn release_msi_route"));
        let iferr = pos(rel, "if let Err(err)");
        let arm = &rel[iferr..];
        let free = pos(arm, "irte_band.free(");
        let log = pos(arm, "route release residue");
        let rf = pos(arm, "return false");
        assert!(
            free != usize::MAX && log != usize::MAX && rf != usize::MAX && free < log && log < rf,
            "release err-arm order drifted (free={free} log={log} rf={rf})"
        );
        // The owner check still precedes the revert arm in the body.
        let owner = pos(rel, "return false");
        assert!(
            owner < iferr,
            "owner-check ordering drifted before the revert arm"
        );
        // F-IO-3 sweep: every `unprogram_device_irte` call site in
        // kernel/src rides `if let Err` or is a definition site --
        // the `let _ =` census must be zero even flattened.
        let mut discard_sites = 0usize;
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    let t = String::from_utf8_lossy(&body);
                    discard_sites += t
                        .matches("let _ = intel_vtd::unprogram_device_irte")
                        .count();
                    discard_sites += t.matches("let _ = intel_vtd::unprogram_msi_irte").count();
                }
            }
        }
        assert_eq!(
            discard_sites, 0,
            "a `let _ =` discard survives on the unprogram family"
        );
    }

    /// The defect flips are honest: the audit pin's `defect_io1/2/3`
    /// asserts are verbatim (the merge's audit-pin minus-lines are
    /// the disclosed re-aim classes only) and flip green on the real
    /// healed literals; the corr pin's re-derivations stand
    /// verbatim; the sibling F-IO-4/5 heals ride amd_vi.rs + mod.rs
    /// at tip via `b24960be1`.
    #[test]
    fn defect_flips_via_real_literals() {
        let audit = read_anchor(AUDIT_PIN);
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
        // defect_io1 needles the healed order literal -- verbatim.
        assert!(
            audit.contains("qi < run"),
            "audit pin's defect_io1 healed-order assert edited"
        );
        // defect_io2/3 needle the discard literals -- verbatim.
        for lit in [
            "let _ = intel_vtd::unprogram_msi_irte",
            "let _ = intel_vtd::unprogram_device_irte",
        ] {
            assert!(
                audit.contains(lit),
                "audit pin's discard needle edited: {lit}"
            );
        }
        // The corr pin's re-derivations stand verbatim.
        let corr = read_anchor(CORR_PIN);
        for name in [
            "healed_shapes_rederived",
            "sweep_same_class_discards",
            "corr_window_scope",
            "audit_doc_addendum",
        ] {
            assert!(
                corr.contains(&format!("fn {name}")),
                "corr pin's heal re-derivation missing: {name}"
            );
        }
        // The sibling heals' literals ride at tip (F-IO-4 journal
        // stamp + F-IO-5 empty-arm in amd_vi.rs/mod.rs via b24960be1).
        let amd = read_anchor(AMD_VI_RS);
        assert!(
            amd.contains("parent_slot"),
            "F-IO-4 journal stamp literal missing in amd_vi"
        );
        let m = read_anchor(IOMMU_MOD_RS);
        assert!(
            m.contains("revoke_domain_mappings"),
            "F-IO-5 revoke surface missing in mod.rs"
        );
    }

    /// The disclosed integrator edits are exactly what landed: the
    /// F-IO-1/2/3 ledger rows carry the corr lane's assignee cell
    /// plus the stamped MERGED status (F-IO-4/5 stamped MERGED by
    /// the sibling corr-w25-io-amd at tip); the audit doc's
    /// corrective addendum closes all three; zero `+`-prefixed diff
    /// remnants at merge or tip.
    #[test]
    fn integrator_edits_disclosed() {
        let ledger = read_anchor(LEDGER);
        for (id, lane) in [
            ("F-IO-1", "corr-w25-io-irte"),
            ("F-IO-2", "corr-w25-io-irte"),
            ("F-IO-3", "corr-w25-io-irte"),
            ("F-IO-4", "corr-w25-io-amd"),
            ("F-IO-5", "corr-w25-io-amd"),
        ] {
            assert!(
                ledger.lines().any(|l| l.starts_with(&format!("| {id} |"))
                    && l.contains(lane)
                    && l.ends_with("| MERGED |")),
                "ledger row not stamped MERGED for {id} by {lane}"
            );
        }
        let doc = read_anchor(AUDIT_DOC);
        assert!(
            doc.contains("## Corrective addendum (corr-w25-io-irte)"),
            "audit doc lost the corrective addendum"
        );
        for id in ["F-IO-1", "F-IO-2", "F-IO-3"] {
            assert!(
                doc.contains(&format!("| {id} | CLOSED |")),
                "audit doc lost the CLOSED row for {id}"
            );
        }
        // Zero stray `+`-prefixed diff remnants at merge and tip.
        let at_merge = at_rev(CORR_MERGE, AUDIT_DOC);
        assert_eq!(
            at_merge.lines().filter(|l| l.starts_with('+')).count(),
            0,
            "stray + remnant census at merge drifted"
        );
        assert_eq!(
            doc.lines().filter(|l| l.starts_with('+')).count(),
            0,
            "stray + remnants at tip"
        );
    }

    /// Census honesty: every disclosed census literal re-measures
    /// exactly AT the merge commit -- TRACK-U `| ` rows 1_249,
    /// lib.rs `pub mod ` decls 1_463, defect-site census 1_569,
    /// kernel/src newline loc 174_999 / dir_loc 175_000 / u31
    /// unsafe recipe 836 / asm 171, and the R0_14 fused iommu/
    /// cell **9,384**.
    #[test]
    fn census_honest_at_merge() {
        let rows = at_rev(CORR_MERGE, TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_249, "merge-time TRACK-U row census disagrees");
        let decls = at_rev(CORR_MERGE, LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_463, "merge-time decl census disagrees");
        let sites_out = git(&[
            "grep",
            "-c",
            "fn defect_",
            CORR_MERGE,
            "--",
            "kernel/tests/r01a-host/src/*.rs",
        ]);
        let sites: usize = sites_out
            .lines()
            .filter_map(|l| l.rsplit(':').next().and_then(|n| n.parse::<usize>().ok()))
            .sum();
        assert_eq!(sites, 1_569, "merge-time defect-site census disagrees");
        // kernel/src loc/unsafe/asm at merge via a per-file `git
        // show` walk.
        let mut nl = 0usize;
        let mut dl = 0usize;
        let mut uns = 0usize;
        let mut asm = 0usize;
        let files = git(&["ls-tree", "-r", "--name-only", CORR_MERGE, "kernel/src"]);
        for f in files.lines().filter(|f| f.ends_with(".rs")) {
            let body = git(&["show", &format!("{CORR_MERGE}:{f}")]);
            nl += body.matches('\n').count();
            dl += wc_loc(&body);
            uns += body.matches("unsafe {").count()
                + body.matches("unsafe fn").count()
                + body.matches("unsafe impl").count();
            asm += body.matches("asm!").count();
        }
        assert_eq!(nl, 174_999, "merge-time newline loc census disagrees");
        assert_eq!(dl, 175_000, "merge-time dir_loc census disagrees");
        assert_eq!(uns, 836, "merge-time u31 unsafe recipe disagrees");
        assert_eq!(asm, 171, "merge-time asm recipe disagrees");
        // The R0_14 fused iommu/ cell at merge.
        let r0 = at_rev(CORR_MERGE, R0_14);
        for needle in ["**9,384**"] {
            assert!(r0.contains(needle), "R0_14 merge cell missing {needle}");
        }
    }

    /// Marker scan: `^(<{7}|>{7}|\|{7})` across the merge window
    /// (every file the merge touched) is empty.
    #[test]
    fn marker_scan_window_empty() {
        let names = git(&["diff", "--name-only", FIRST_PARENT, CORR_MERGE]);
        let mut args = vec!["grep", "-n", "-E", "^(<{7}|>{7}|\\|{7})", CORR_MERGE, "--"];
        for f in names.lines() {
            args.push(f);
        }
        let (ok, out) = git_out(&args);
        assert!(
            !ok || out.trim().is_empty(),
            "conflict marker in the merge window:\n{out}"
        );
    }

    /// The merge->tip kernel/src window is fully disclosed: every
    /// delta attributes to a documented merge -- io-amd `b24960be1`
    /// (amd_vi.rs + mod.rs), sched-switch-reap `518bbb28e`
    /// (scheduler.rs), sched-affinity-wake `5dcf9b86f` (sc.rs +
    /// scheduler.rs). The integrator commits `2b5683557` and
    /// `2fcdfc209` are records-only for kernel/src. `intel_vtd.rs`
    /// is byte-identical merge->tip.
    #[test]
    fn merge_to_tip_window_disclosed() {
        for sha in [IO_AMD_MERGE, SCHED_REAP_MERGE, SCHED_AFFIN_MERGE] {
            assert!(
                git_out(&["merge-base", "--is-ancestor", sha, "HEAD"]).0,
                "{sha} not an ancestor of HEAD"
            );
            assert!(
                git_out(&["merge-base", "--is-ancestor", CORR_MERGE, sha]).0,
                "the reviewed merge is not an ancestor of {sha}"
            );
        }
        let names = git(&[
            "diff",
            "--name-only",
            CORR_MERGE,
            MERGED_TIP,
            "--",
            "kernel/src/",
        ]);
        let mut got: Vec<&str> = names.lines().collect();
        got.sort();
        assert_eq!(
            got,
            vec![AMD_VI_RS, IOMMU_MOD_RS, SC_RS, SCHED_RS],
            "merge->tip kernel/src delta outside the disclosed set"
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
            "intel_vtd not byte-identical merge->tip"
        );
        // The disclosed attribution is honest: io-amd's P1->merge
        // touches amd_vi.rs + mod.rs; sched-switch-reap's touches
        // scheduler.rs; sched-affinity-wake's touches sc.rs +
        // scheduler.rs.
        let ioamd = git(&[
            "diff",
            "--name-only",
            &format!("{IO_AMD_MERGE}^1"),
            IO_AMD_MERGE,
            "--",
            "kernel/src/",
        ]);
        let mut ioamd_files: Vec<&str> = ioamd.lines().collect();
        ioamd_files.sort();
        assert_eq!(
            ioamd_files,
            vec![AMD_VI_RS, IOMMU_MOD_RS],
            "io-amd merge touched an undisclosed kernel file: {ioamd}"
        );
        let reap = git(&[
            "diff",
            "--name-only",
            &format!("{SCHED_REAP_MERGE}^1"),
            SCHED_REAP_MERGE,
            "--",
            "kernel/src/",
        ]);
        assert_eq!(
            reap.trim(),
            SCHED_RS,
            "sched-switch-reap merge touched an undisclosed kernel file: {reap}"
        );
        let affin = git(&[
            "diff",
            "--name-only",
            &format!("{SCHED_AFFIN_MERGE}^1"),
            SCHED_AFFIN_MERGE,
            "--",
            "kernel/src/",
        ]);
        let mut affin_files: Vec<&str> = affin.lines().collect();
        affin_files.sort();
        assert_eq!(
            affin_files,
            vec![SC_RS, SCHED_RS],
            "sched-affinity-wake merge touched an undisclosed kernel file: {affin}"
        );
        // The integrator commits are records-only for kernel/src.
        for sha in [JANITORIAL, MERGED_TIP] {
            let k = git(&[
                "diff",
                "--name-only",
                &format!("{sha}^1"),
                sha,
                "--",
                "kernel/src/",
            ]);
            assert!(
                k.trim().is_empty(),
                "integrator commit {sha} touched kernel/src: {k}"
            );
        }
    }

    /// Census cells are LIVE values at this lane's head: TRACK-U
    /// `| ` rows and lib.rs `pub mod ` decls each gain exactly +1
    /// from this lane's records; the defect-site census gains this
    /// pin's own occurrences; kernel/src dir_loc is unchanged
    /// (record-only).
    #[test]
    fn census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            1_252 + 2, /* Re-aim (merge-rev-corr-io-irte integrator): fused-tip base 1_252 + both rev END rows */
            "TRACK-U row census drifted -- expected +2 rev-corr rows over base 1_252"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls,
            1_466 + 2, /* Re-aim (merge-rev-corr-io-irte integrator): fused-tip base 1_466 + both rev decls */
            "lib.rs decl census drifted -- expected +2 rev-corr decls over base 1_466"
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
            mine, 6,
            "six `fn defect_` occurrences in this file: defect_flips + \
             defect_n_u31rev2 fn names + the sites-loop needle + the \
             self-count needle + the git-grep needle + this assert's \
             message literal"
        );
        assert_eq!(
            sites,
            1_577 + mine, /* Re-aim (merge-rev-corr-io-irte integrator): fused-tip base 1_577 (io-amd rev pin +8) */
            "defect-site census drifted"
        );
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(loc, 175_270, "kernel/src loc census drifted");
    }

    /// Zero production bytes changed: this lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (review doc +
    /// findings ledger + pin + tracker + lib.rs + .gitignore +
    /// evidence + sidecar).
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

    /// Bookkeeping: sorted MODS seat + pair-adjacent ROWS + END decl
    /// with the successor_admits hatch + TRACK-U END row +
    /// .gitignore negations + review doc + ledger section +
    /// F-U31-REV-2 finding row + sidecar + evidence dir; every
    /// authored surface US-ASCII.
    #[test]
    fn rev_corr_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_corr_io_irte;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-corr-io-irte |"),
            "ROWS admit missing"
        );
        // Sorted MODS seat: r_rev_corr_cap_lifecycle_rev <
        // r_rev_corr_io_irte < r_rev_corr_ipc_doors.
        let mine = line_idx(&lib, "\"r_rev_corr_io_irte\"");
        let prev = line_idx(&lib, "\"r_rev_corr_cap_lifecycle_rev\"");
        let next = line_idx(&lib, "\"r_rev_corr_ipc_doors\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the corr row.
        let corr_row = line_idx(&lib, "\"| corr-w25-io-irte |\"");
        let my_row = line_idx(&lib, "\"| rev-corr-io-irte |\"");
        assert_eq!(
            my_row,
            corr_row + 1,
            "rev-corr row not pair-adjacent to the corr row"
        );
        assert!(
            lib.contains("pub mod r_rev_corr_io_irte;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_corr_io_irte;" || successor_admits(last_decl),
            "rev-corr decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-corr-io-irte |") || successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-io-irte/**/*.{log,txt}",
            "!kernel/logs/rev-corr-io-irte/**/*.log",
            "!kernel/logs/rev-corr-io-irte/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-io-irte.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let findings = read_anchor(LEDGER);
        assert!(
            findings.contains("### rev-corr-io-irte findings"),
            "ledger section missing"
        );
        // One finding minted: F-U31-REV-2 (n), OPEN under a fix
        // lane's assignee.
        let section_at = pos(&findings, "### rev-corr-io-irte findings");
        let section = &findings[section_at..];
        assert!(
            section.contains("SOUND"),
            "ledger section must record the verdict"
        );
        let f_rows: Vec<&str> = section
            .lines()
            .skip(1)
            .take_while(|l| !l.starts_with("### "))
            .filter(|l| l.starts_with("| F-"))
            .collect();
        assert_eq!(
            f_rows.len(),
            1,
            "section must carry exactly the F-U31-REV-2 row"
        );
        assert!(
            f_rows[0].contains("F-U31-REV-2")
                && (f_rows[0].contains("fix lane pending")
                    || f_rows[0].contains("merge-rev-corr-io-irte integrator"))
                && (f_rows[0].ends_with("| OPEN |") || f_rows[0].ends_with("| MERGED |")), /* Re-aim (merge-rev-corr-io-irte integrator): F-U31-REV-2 healed at merge */
            "F-U31-REV-2 row malformed: {}",
            f_rows[0]
        );
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("VERDICT:") && doc.contains("SOUND"));
        for id in [
            "F-IO-1",
            "F-IO-2",
            "F-IO-3",
            "F-IO-4",
            "F-IO-5",
            "F-U31-REV-2",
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
        // Whole-file ASCII on authored surfaces; TRACKER/LIB carry
        // pre-existing non-ASCII bytes (line-level check there).
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            let bytes = fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "non-ASCII byte in {path}"
            );
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_rev_corr_io_irte") || l.contains("rev-corr-io-irte"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in lib.rs");
        }
        for line in tracker.lines().filter(|l| l.contains("rev-corr-io-irte")) {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in TRACK-U");
        }
        for line in findings.lines().filter(|l| l.contains("rev-corr-io-irte")) {
            assert!(line.is_ascii(), "non-ASCII lane line in ledger");
        }
    }

    /// EXPECTED-RED defect pin for F-U31-REV-2 (n): the u31 census
    /// tuple pins (250, 174_999, 836, 171) but the live recipe at
    /// review tip measures (250, 175_269, 842, 171) -- the
    /// corr-w25-io-amd merge `b24960be1` grew kernel/src +70 loc/+2
    /// unsafe (amd_vi mint-rewind + revoke legs), sched-switch-reap
    /// `518bbb28e` +94/+1, sched-affinity-wake `5dcf9b86f` +106/+3,
    /// and none of the three merges' janitorial re-aim passes
    /// touched `r_u31.rs` -- the same missed-cell class as
    /// F-U31-REV-1 (which corr-w25-u31-rev1 closed), three
    /// consecutive misses in the re-aim chain. Healed state
    /// asserted here: the tuple's pinned loc + unsafe cells equal
    /// the live recipes.
    #[test]
    fn defect_n_u31rev2_u31_cells_stale() {
        let u31 = read_anchor(U31_PIN);
        let tuple = &u31[pos(&u31, "(files, loc, unsafe_n, asm_n)")..];
        // The expected-side cells are the first digit-leading
        // tokens on their own lines inside the assert (comment
        // chains all start with `/*`): [files, loc, unsafe, asm].
        let cells: Vec<usize> = tuple
            .lines()
            .take(40)
            .filter_map(|l| {
                let t = l.trim();
                let tok: String = t
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '_')
                    .collect();
                if tok.is_empty() {
                    None
                } else {
                    tok.replace('_', "").parse().ok()
                }
            })
            .collect();
        assert!(cells.len() >= 4, "u31 tuple cells not parseable: {cells:?}");
        let pinned_loc = cells[1];
        let pinned_unsafe = cells[2];
        let live_loc = nl_loc(&repo_root().join("kernel/src"));
        let live_unsafe = unsafe_recipe(&repo_root().join("kernel/src"));
        assert_eq!(
            (pinned_loc, pinned_unsafe),
            (live_loc, live_unsafe),
            "u31 tuple cells stale ({pinned_loc},{pinned_unsafe} vs \
             live {live_loc},{live_unsafe}) -- re-aim missed by the \
             io-amd/sched merges"
        );
    }

    /// The abi-freeze gate as observed at this lane's head: either
    /// green (amendment-backed/no surface drift) or the
    /// stale-manifest class with every printed diff line confined to
    /// record shapes.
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
}

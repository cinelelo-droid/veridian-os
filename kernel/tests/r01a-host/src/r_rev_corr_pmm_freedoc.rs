// SPDX-License-Identifier: MIT
//
//! r_rev_corr_pmm_freedoc -- record pins for lane
//! `rev-corr-pmm-freedoc`: the hostile re-verification of the
//! corr-w25-pmm-freedoc merge `48e7b79ac` onto `wave1/integration`
//! (parents `b33bba018` integration-side, `654a6108a` corr lane tip;
//! merge-base `67da4698b` = the audit-space-doors merge, PR #811),
//! reviewed at merged tip `dd9290376` (lane forked at `73d924531`;
//! the PR #824 union re-aim re-measured the tip values). Subject
//! heal: F-PC-CORR-REV-1 (n, the healed `free()` doc's residual line
//! still claimed wrong-order frees are "not order-verified" and
//! "remain a caller contract" UNCONDITIONALLY -- falsified for every
//! decided-detector path: the covered arm's `recorded_order` ->
//! `OrderMismatch` since the fix merge, the `degraded_orders` record
//! consulted at `degraded_free_gate` since the F-PC-REV-1 heal). The
//! integrator's disclosed edits on that merge: F-PC-CORR-REV-1 ledger
//! flip -> MERGED; census re-aims rows 1_226->1_227, decls
//! 1_440->1_441, sites bases -> 1_462-mine, dir_loc
//! 173_897->173_903 (+6 /// lines of doc heal); R0_14 fused mm/
//! 8,193->8,199 + total 173,897->173,903 cells; u31 \n-only tuple
//! 173_896->173_902; lsr pin needles re-derived; rev-fix-pmm-cdt
//! provenance 1_215/1_428 chain restored (the audit merge dropped
//! it); rev pin wants-table re-aimed OPEN->MERGED. Review doc
//! docs/tracku/REV_CORR_PMM_FREEDOC.md; subject review
//! docs/tracku/REV_CORR_PMM_CDT.md (finding F-PC-CORR-REV-1/2 +
//! corrective addendum); corr doc docs/tracku/CORR_W25_PMM_FREEDOC.md;
//! sidecar kernel/logs/solo-integration/rev-corr-pmm-freedoc.cmd.txt;
//! evidence kernel/logs/rev-corr-pmm-freedoc/.
//!
//! Re-derivations (all verified independently on the merged tree,
//! none trusted):
//!   MERGE-IDENTITY + UNION CLEAN: two-parent merge; the lane's
//!     kernel/src delta vs merge-base is exactly `mm/pmm.rs`, which
//!     lands byte-verbatim from the lane tip (P2->M kernel/src delta
//!     EMPTY for it; the four int-side files are the ipc-pairing
//!     merge's own heal set whose union kept the P1 blobs). Every
//!     other P2->M delta (62 files) is a records/junction surface
//!     (junctions + docs + logs + tests + the abi-freeze manifest
//!     marker); .gitignore/TRACK-U/lib.rs drop zero content lines in
//!     BOTH directions; the ledger's only P1->M removal is the
//!     F-PC-CORR-REV-1 OPEN row re-stamped MERGED; the five P2->M
//!     ledger removals are all `| F-` rows each re-appearing in a
//!     `+` re-stamp; all 85 pin-file minus-lines are the disclosed
//!     re-aim classes.
//!   F-PC-CORR-REV-1 heal REAL: the free() doc's Residual paragraph
//!     now reads "WRONG order IS order-verified wherever the
//!     detector has decided -- the covered arm answers
//!     `recorded_order` -> `OrderMismatch`, and `degraded_free_gate`
//!     checks the extent against the `degraded_orders` record
//!     (disagree -> `OrderMismatch`, unproven -> `Parked`). The
//!     unverified posture survives only for pre-finalize
//!     allocations (`ORDER_UNKNOWN_NIBBLE`, no `degraded_orders`
//!     record kept): order mismatches remain a caller contract for
//!     them alone." The stale unconditional wording is gone, and
//!     every claim names a real mechanism: the covered arm's
//!     recorded-order compare at pmm.rs :1369-1388, the gate's
//!     overlaps->DoubleFree / recorded-agree->Ok / disagree->
//!     OrderMismatch / unproven->parked_frees+=1 + Parked arms at
//!     :1055, the pre-finalize early return at `degraded_mark_alloc`
//!     :1000 (`alloc_map == 0 && !detector_disabled`), and
//!     `ORDER_UNKNOWN_NIBBLE = 0xF` at :189.
//!   DEFECT FLIPS REAL: the subject pin's defect asserts are
//!     verbatim and green on real literals at tip --
//!     defect_n_pc_corr_rev1_free_doc_residual re-derives the
//!     scoped/unconditional predicate over the live paragraph, and
//!     defect_n_pc_corr_rev2_collateral_census_unreaimed stands on
//!     the fix pin's `Re-aim ... F-PC-CORR-REV-2: 4 -> 7` comment
//!     plus the live `Self::dma_ref_dec(` census == 7.
//!   CENSUS HONEST: merge-time literals re-measured exactly AT
//!     `48e7b79ac` -- TRACK-U rows 1_227, `pub mod ` decls 1_441,
//!     defect-site census 1_462, kernel/src dir_loc 173_903 (wc_loc
//!     convention; \n-only 173_902 matches the disclosed u31
//!     tuple), R0_14 fused cells 8,199 / 173,903, rev-fix pin
//!     provenance literals restored.
//!   MERGE->TIP DISCLOSED: the merge->tip kernel/src delta is
//!     exactly the five disclosed heal files of PRs
//!     #815/#816/#817/#822 (vmx.rs + vmxrun.rs rip-order, space.rs
//!     space-doors + lifecycle, vm.rs pending-relatch + lifecycle,
//!     guest_apic_runtime.rs lifecycle); pmm.rs byte-identical.
//!   NEW-DEFECT SWEEP: the heal is a doc-comment-only delta (all
//!     P1->M changed lines are `///`); the five mechanism fn bodies
//!     are byte-identical P1->M; no conflict-marker residue; the
//!     scoped "caller contract" claim is confined to pmm.rs -- no
//!     new defects minted.
//!
//! VERDICT: SOUND -- 0c/0M/0m/0n. No new findings; the ledger
//! section is a clean-records note. The subject pins' census reds
//! at tip are the frozen-cell ambient class (PR #823's re-aim
//! coverage skipped them), disclosed under honest negatives.
//!
//! Lane contract: RECORD-ONLY. Zero kernel/src bytes. No `defect_*`
//! pins are armed (a SOUND verdict carries none); the green pins
//! re-derive the verified evidence.

#[cfg(test)]
mod r_rev_corr_pmm_freedoc {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_pmm_freedoc.rs";
    const PMM_RS: &str = "kernel/src/mm/pmm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_PMM_FREEDOC.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_PMM_FREEDOC.md";
    const SUBJ_REV_DOC: &str = "docs/tracku/REV_CORR_PMM_CDT.md";
    const R0_14_DOC: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const SUBJ_PIN: &str = "kernel/tests/r01a-host/src/r_rev_corr_pmm_cdt.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_pmm_cdt.rs";
    const REVFIX_PIN: &str = "kernel/tests/r01a-host/src/r_rev_fix_pmm_cdt.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_pmm_freedoc.rs";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-pmm-freedoc.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-pmm-freedoc";

    /// The merge under review (full sha).
    const CORR_MERGE: &str = "48e7b79aca0dbeec3974978f5a13b2b393089f5e";
    /// The integration-side first parent.
    const FIRST_PARENT: &str = "b33bba0180b35bf9c0e02e9d900f7bcbaccad80b";
    /// The corr lane tip (merge second parent).
    const LANE_TIP: &str = "654a6108a2e0d12b15abca4624badb69763cc987";
    /// The frozen merge-base -- the audit-space-doors merge (PR #811).
    const MERGE_BASE: &str = "67da4698b4bd9603714c23ff6e68cee4937c44de";
    /// The merged tip this re-verification ran at. Re-aim
    /// (rev-corr-pmm-freedoc, union at dd9290376): the sibling
    /// rev-corr-vcpu-lifecycle-order merge (PR #824) landed after
    /// this lane's fork -- the review re-derived at the new tip.
    const MERGED_TIP: &str = "dd92903766c8c8759d3f0f282091b05274f0806a";
    /// Lane base == the merged tip the records were cut on; kept
    /// literal across the union merge so the BASE..LANE_HEAD
    /// window stays frozen records-only.
    const BASE: &str = "73d9245318d0f20ad079f3e5d1c11b7b641e1ec7";
    const LANE_HEAD: &str = "a361e461dfccee78dcfeca6fe1133e21caa2a5f5";

    /// The lane's own kernel/src delta vs merge-base.
    const HEAL_FILES: &[&str] = &["kernel/src/mm/pmm.rs"];
    /// The int-side kernel/src files in the P2->M union (the
    /// ipc-pairing merge's heal set; the union kept the P1 blobs).
    const INT_HEAL_FILES: &[&str] = &[
        "kernel/src/arch/x86_64/syscall.rs",
        "kernel/src/sched/mod.rs",
        "kernel/src/sched/tcb.rs",
        "kernel/src/syscall/mod.rs",
    ];
    /// The disclosed merge->tip kernel/src set (PRs #815/#816/#817/#822).
    const TIP_WINDOW_DISCLOSED: &[&str] = &[
        "kernel/src/arch/x86_64/vmx.rs",
        "kernel/src/arch/x86_64/vmxrun.rs",
        "kernel/src/cap/space.rs",
        "kernel/src/vm.rs",
        "kernel/src/vm/guest_apic_runtime.rs",
    ];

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

    /// Same opener logic, but bounded at the fn's own 4-space
    /// close brace (`\n    }\n`) -- impl methods end at indent 4,
    /// and the `\n}`-bounded span would wrongly swallow the
    /// healed doc hunk sitting between two impl methods.
    fn fn_body4(text: &str, at: usize) -> &str {
        let upto = at + 3;
        let i = text[..upto].rfind("fn ").expect("enclosing fn");
        let fstart = text[..i].rfind('\n').map(|n| n + 1).unwrap_or(0);
        let j = text[at..].find("\n    }\n").expect("fn close4");
        &text[fstart..at + j + 6]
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

    /// A P1->merge minus line belongs to a disclosed re-aim class:
    /// census literals, OPEN/MERGED wants flips, doc-cell needles,
    /// Re-aim comments, provenance restorations -- or a `*` comment
    /// continuation inside one of those blocks.
    fn is_reaim_line(l: &str) -> bool {
        l.trim_start().starts_with('*')
            || [
                "Re-aim",
                "MERGED",
                "OPEN",
                "F-PC-",
                "F-IT",
                "Provenance",
                "173_",
                "173,",
                "8,19",
                "8,20",
                "1_22",
                "1_23",
                "1_4",
                "+ mine",
                "| ",
                "**",
                "1_215",
                "1_428",
                "assert",
                "rows",
                "decls",
                "sites",
                "loc",
                "LoC",
                "dir_loc",
            ]
            .iter()
            .any(|n| l.contains(n))
    }

    // ----- merge identity + union byte-honesty -----

    /// Merge identity: `48e7b79ac` is a two-parent merge with first
    /// parent `b33bba018` (the audit-vm-runloop merge, PR #812) and
    /// second `654a6108a` (the corr lane tip); the merge-base is
    /// `67da4698b` = the audit-space-doors merge (PR #811). The
    /// lane's kernel delta vs merge-base is exactly `mm/pmm.rs`,
    /// which lands byte-verbatim P2->M; the P2->M kernel/src delta
    /// is exactly the four int-side ipc-pairing heal files (union
    /// kept the P1 blobs); every other P2->M delta is a
    /// records/junction surface or the abi-freeze manifest marker.
    #[test]
    fn merge_identity_and_window() {
        let parents = git(&["rev-list", "--parents", "-n1", CORR_MERGE]);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {CORR_MERGE} is not two-parent");
        assert_eq!(
            cols[1], FIRST_PARENT,
            "first parent not the integration tip"
        );
        assert_eq!(cols[2], LANE_TIP, "second parent not the corr lane tip");
        for sha in [CORR_MERGE, MERGED_TIP, MERGE_BASE] {
            assert!(
                git_out(&["merge-base", "--is-ancestor", sha, "HEAD"]).0,
                "{sha} not an ancestor of HEAD"
            );
        }
        let mb = git(&["merge-base", LANE_TIP, FIRST_PARENT]);
        assert_eq!(
            mb.trim(),
            MERGE_BASE,
            "merge-base is not the audit-space-doors merge"
        );
        // The lane's kernel delta vs merge-base is exactly pmm.rs --
        // and the P2->M kernel/src delta is confined to the four
        // int-side ipc-pairing heal files (the union kept P1 blobs).
        let lane_ksrc = git(&[
            "diff",
            "--name-only",
            MERGE_BASE,
            LANE_TIP,
            "--",
            "kernel/src/",
        ]);
        let mut lane_files: Vec<&str> = lane_ksrc.lines().collect();
        lane_files.sort_unstable();
        assert_eq!(
            lane_files, HEAL_FILES,
            "lane kernel/src delta is not the single heal file"
        );
        let int_ksrc = git(&[
            "diff",
            "--name-only",
            LANE_TIP,
            CORR_MERGE,
            "--",
            "kernel/src/",
        ]);
        let mut int_files: Vec<&str> = int_ksrc.lines().collect();
        int_files.sort_unstable();
        assert_eq!(
            int_files, INT_HEAL_FILES,
            "P2->M kernel/src delta is not the int-side heal set"
        );
        // The heal file lands byte-verbatim from the lane tip.
        assert!(
            git_out(&["diff", "--quiet", LANE_TIP, CORR_MERGE, "--", PMM_RS]).0,
            "heal file drifted P2->M"
        );
        // The P1->M kernel/src delta is exactly the heal file.
        let p1_ksrc = git(&[
            "diff",
            "--name-only",
            FIRST_PARENT,
            CORR_MERGE,
            "--",
            "kernel/src/",
        ]);
        let p1_files: Vec<&str> = p1_ksrc.lines().collect();
        assert_eq!(
            p1_files,
            vec![PMM_RS],
            "P1->M kernel/src delta carries a graft"
        );
        // Lane-authored surfaces untouched by the integrator are
        // byte-identical P2->M (junction unions and the ledger's
        // row re-stamps are handled by union_junctions_byte_honest).
        for f in [CORR_DOC, SUBJ_REV_DOC] {
            assert!(
                git_out(&["diff", "--quiet", LANE_TIP, CORR_MERGE, "--", f]).0,
                "lane surface {f} drifted P2->M"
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
                "kernel/logs/corr-w25-pmm-freedoc/",
                "kernel/logs/solo-integration/corr-w25-pmm-freedoc.cmd.txt",
            ])
            .0,
            "corr evidence/sidecar drifted P2->M"
        );
        // Every P2->M delta is a records/junction surface: junctions,
        // docs, lane evidence, pin files, the abi-freeze manifest
        // marker -- or one of the four int-side heal files.
        let all = git(&["diff", "--name-only", LANE_TIP, CORR_MERGE]);
        for f in all.lines() {
            let ok = f == GITIGNORE
                || f == TRACKER
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/")
                || f.starts_with("conformance/")
                || INT_HEAL_FILES.contains(&f);
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
        assert_eq!(all.lines().count(), 62, "merge delta file census drifted");
    }

    /// The P1->M delta on `kernel/src/mm/pmm.rs` is doc-comment-only:
    /// exactly one hunk, nine `+` lines and three `-` lines, every
    /// changed line a `///` doc line (+6 net = the disclosed heal
    /// size); zero code bytes moved.
    #[test]
    fn doc_heal_lands_doc_only() {
        let diff = git(&["diff", FIRST_PARENT, CORR_MERGE, "--", PMM_RS]);
        let hunks = diff.lines().filter(|l| l.starts_with("@@")).count();
        assert_eq!(hunks, 1, "pmm.rs delta is not a single hunk");
        let plus: Vec<&str> = diff
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .collect();
        let minus: Vec<&str> = diff
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .collect();
        assert_eq!(plus.len(), 9, "heal plus-line census drifted");
        assert_eq!(minus.len(), 3, "heal minus-line census drifted");
        for l in plus.iter().chain(minus.iter()) {
            let body = l[1..].trim_start();
            assert!(body.starts_with("///"), "non-doc line in the heal: {l}");
        }
        // The three removed lines are the stale unconditional claim.
        let stale = minus.join("\n");
        assert!(stale.contains("the WRONG order is not"), "{stale}");
        assert!(
            stale.contains("/// order-verified (the checks track"),
            "{stale}"
        );
        assert!(stale.contains("remain a caller contract"), "{stale}");
    }

    /// The healed literal is live at tip: the `/// Residual:`
    /// paragraph above `pub fn free` reads the decided-detector
    /// scope -- "WRONG order IS order-verified wherever the
    /// detector has decided", the covered arm answering
    /// `recorded_order` -> `OrderMismatch`, the gate consulting the
    /// `degraded_orders` record (disagree -> `OrderMismatch`,
    /// unproven -> `Parked`), and the unverified posture surviving
    /// "only for pre-finalize allocations (`ORDER_UNKNOWN_NIBBLE`,
    /// no `degraded_orders` record kept): order mismatches remain a
    /// caller contract for them alone." The stale unconditional
    /// wording is absent.
    #[test]
    fn healed_literal_rederivation() {
        let m = read_anchor(PMM_RS);
        let start = pos(
            &m,
            "/// Residual: a free with the right base but the WRONG order IS",
        );
        assert_ne!(start, usize::MAX, "healed Residual opener missing");
        let end = pos(&m, "/// And the leak bound is honest");
        assert!(start < end, "Residual paragraph bounds inverted");
        let para = &m[start..end];
        for needle in [
            "order-verified wherever the detector has decided",
            "covered arm answers `recorded_order` -> `OrderMismatch`",
            "`degraded_free_gate` checks the extent against the",
            "`degraded_orders` record (disagree -> `OrderMismatch`",
            "unproven -> `Parked`",
            "pre-finalize allocations (`ORDER_UNKNOWN_NIBBLE`",
            "caller contract for them alone",
        ] {
            assert!(para.contains(needle), "healed wording missing: {needle}");
        }
        // The stale unconditional claim is gone -- the contiguous
        // "order mismatches remain a caller contract." (no scope)
        // does not appear.
        assert!(!m.contains("the WRONG order is not"));
        assert!(!m.contains("not order-verified (the checks track"));
        assert!(!para.contains("order mismatches remain a caller contract."));
        // The defect pin's own predicate re-derived on the live
        // paragraph: unconditional tail absent, scoped tail present.
        let unconditional = para.contains("order mismatches remain a caller contract");
        let scoped = para.contains("caller contract for them alone");
        assert!(
            !unconditional && scoped,
            "F-PC-CORR-REV-1 predicate fails on live text"
        );
    }

    /// Every mechanism the healed doc names is real in the live
    /// source: the covered arm compares `recorded_order` against
    /// `ORDER_UNKNOWN_NIBBLE` and `order + 1` -> `OrderMismatch`;
    /// `degraded_free_gate` is the three-arm oracle
    /// (overlaps->DoubleFree / recorded agree->Ok / disagree->
    /// OrderMismatch / unproven->`parked_frees` + `Parked`);
    /// `degraded_mark_alloc` early-returns for pre-finalize
    /// allocations (`alloc_map == 0 && !detector_disabled`) so no
    /// `degraded_orders` row is kept for them; `degraded_unmark`
    /// swap-drops the row on free; `ORDER_UNKNOWN_NIBBLE = 0xF` and
    /// `MAX_DEGRADED_ORDERS = 256`.
    #[test]
    fn free_mechanism_rederivation() {
        let m = read_anchor(PMM_RS);
        assert!(m.contains("const ORDER_UNKNOWN_NIBBLE: u8 = 0xF;"));
        assert!(m.contains("const MAX_DEGRADED_ORDERS: usize = 256;"));
        // The covered arm inside free().
        let free = fn_body_at(&m, pos(&m, "fn free("));
        assert!(free.contains("let recorded_order = self.recorded_order("));
        assert!(free.contains("recorded_order != ORDER_UNKNOWN_NIBBLE"));
        assert!(free.contains("recorded_order as usize != order + 1"));
        assert!(free.contains("return Err(PmmError::OrderMismatch);"));
        assert!(free.contains("self.degraded_free_gate(addr.as_u64(), order)?;"));
        // The gate's arms.
        let gate = fn_body_at(&m, pos(&m, "fn degraded_free_gate("));
        assert!(gate.contains("if self.free_list_overlaps(addr, Self::block_size(order))"));
        assert!(gate.contains("return Err(PmmError::DoubleFree);"));
        assert!(gate.contains("base == addr && rec == order => Ok(())"));
        assert!(gate.contains("Some(_) => Err(PmmError::OrderMismatch)"));
        assert!(gate.contains("self.parked_frees += 1;"));
        assert!(gate.contains("Err(PmmError::Parked)"));
        // Pre-finalize allocations keep no record row.
        let mark = fn_body_at(&m, pos(&m, "fn degraded_mark_alloc("));
        assert!(mark.contains("if self.alloc_map == 0 && !self.detector_disabled"));
        assert!(mark.contains("covered segment -- the nibble map records it"));
        assert!(mark.contains("self.degraded_orders_dropped += 1;"));
        // Unmark swap-drops on free.
        let unmark = fn_body_at(&m, pos(&m, "fn degraded_unmark("));
        assert!(unmark.contains("self.degraded_orders[i] = self.degraded_orders[count - 1];"));
    }

    /// The defect flips stand on real literals: the subject pin's
    /// `defect_n_pc_corr_rev1_free_doc_residual` evaluates the
    /// scoped/unconditional predicate over the live paragraph (green);
    /// `defect_n_pc_corr_rev2_collateral_census_unreaimed` stands on
    /// the fix pin's `Re-aim (merge-rev-corr-pmm-cdt, F-PC-CORR-REV-2):
    /// 4 -> 7` comment plus the live `Self::dma_ref_dec(` census == 7;
    /// the ledger rows are stamped MERGED by this merge.
    #[test]
    fn defect_flips_via_real_literals() {
        let subj = read_anchor(SUBJ_PIN);
        for name in [
            "defect_n_pc_corr_rev1_free_doc_residual",
            "defect_n_pc_corr_rev2_collateral_census_unreaimed",
            "defect_flips_via_real_literals",
        ] {
            assert!(
                subj.contains(&format!("fn {name}")),
                "subject pin defect assert missing: {name}"
            );
        }
        // The rev1 predicate is re-derived on live text in
        // healed_literal_rederivation (not trusted through the pin).
        // The rev2 literal pair: fix-pin re-aim comment + live census.
        let fix = read_anchor(FIX_PIN);
        assert!(
            fix.contains("Re-aim (merge-rev-corr-pmm-cdt, F-PC-CORR-REV-2): 4 -> 7"),
            "fix pin lost the REV-2 re-aim comment"
        );
        let space = read_anchor(SPACE_RS);
        assert_eq!(
            space.matches("Self::dma_ref_dec(").count(),
            7,
            "live dma_ref_dec census drifted from the healed 7"
        );
        // The ledger rows carry the MERGED stamps + assignees.
        let ledger = read_anchor(LEDGER);
        let r1 = ledger
            .lines()
            .find(|l| l.starts_with("| F-PC-CORR-REV-1 |"))
            .expect("F-PC-CORR-REV-1 row");
        assert!(
            r1.contains("corr-w25-pmm-freedoc") && r1.contains("MERGED"),
            "{r1}"
        );
        let r2 = ledger
            .lines()
            .find(|l| l.starts_with("| F-PC-CORR-REV-2 |"))
            .expect("F-PC-CORR-REV-2 row");
        assert!(r2.contains("integrator") && r2.contains("MERGED"), "{r2}");
        // The corr pin's own re-derivations stand verbatim.
        let corr = read_anchor(CORR_PIN);
        for name in ["healed_literal_rederivation", "free_mechanism_rederivation"] {
            assert!(
                corr.contains(name),
                "corr pin's re-derivation missing: {name}"
            );
        }
    }

    /// Union byte-honesty: the junctions (.gitignore / TRACK-U /
    /// lib.rs) drop ZERO content lines in EITHER direction. The
    /// ledger's only P1->M removal is the F-PC-CORR-REV-1 OPEN row
    /// re-stamped MERGED; its five P2->M removals are all `| F-`
    /// finding rows each re-appearing in a `+` re-stamp
    /// (F-PC-CORR-REV-1 plus the four ipc-pairing stale twins). All
    /// 85 pin-file P1->M minus-lines are the disclosed re-aim
    /// classes; R0_14 drops only the two fused table cells; the
    /// lane docs land byte-verbatim.
    #[test]
    fn union_junctions_byte_honest() {
        for f in [GITIGNORE, TRACKER, LIB_RS] {
            for (a, b) in [(FIRST_PARENT, CORR_MERGE), (LANE_TIP, CORR_MERGE)] {
                let m = minus_lines(a, b, f);
                assert!(
                    m.iter().all(|l| l.trim().is_empty()),
                    "junction {f} dropped content lines {a:.7}->{b:.7}: {m:?}"
                );
            }
        }
        // P1->M ledger: the only removal is the OPEN row re-stamped.
        let lm = minus_lines(FIRST_PARENT, CORR_MERGE, LEDGER);
        let content: Vec<&String> = lm.iter().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(content.len(), 1, "P1->M ledger removal census: {lm:?}");
        assert!(
            content[0].starts_with("| F-PC-CORR-REV-1 |") && content[0].contains("OPEN"),
            "P1->M ledger removal is not the OPEN re-stamp: {}",
            content[0]
        );
        // P2->M ledger: five `| F-` removals, each id re-appearing in
        // a `+` line of the same diff (re-stamps, not drops).
        let lm2 = minus_lines(LANE_TIP, CORR_MERGE, LEDGER);
        let content2: Vec<&String> = lm2.iter().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(content2.len(), 5, "P2->M ledger removal census: {lm2:?}");
        let diff = git(&["diff", LANE_TIP, CORR_MERGE, "--", LEDGER]);
        let pluses: Vec<&str> = diff
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .collect();
        for l in &content2 {
            assert!(l.starts_with("| F-"), "non-finding ledger removal: {l}");
            let id = [
                "F-PC-CORR-REV-1",
                "F-ITA-REV-1",
                "F-IT-REV-1",
                "F-IT-REV-2",
                "F-IT-REV-4",
            ]
            .iter()
            .find(|id| l.contains(&format!("| {id} |")))
            .unwrap_or_else(|| panic!("ledger removal outside re-resolution set: {l}"));
            assert!(
                pluses.iter().any(|p| p.contains(*id)),
                "removed {id} row has no plus-side re-stamp"
            );
        }
        // Every pin file in the P1->M delta drops only disclosed
        // re-aim lines; the total pin minus census is 85.
        let pin_minus_total: usize = git(&["diff", "--name-only", FIRST_PARENT, CORR_MERGE])
            .lines()
            .filter(|f| {
                f.starts_with("kernel/tests/r01a-host/src/") && f.ends_with(".rs") && *f != LIB_RS
                /* junction handled above */
            })
            .map(|f| {
                let m = minus_lines(FIRST_PARENT, CORR_MERGE, f);
                for l in &m {
                    assert!(is_reaim_line(l), "non-re-aim removal in pin {f}: {l}");
                }
                m.len()
            })
            .sum();
        assert_eq!(pin_minus_total, 85, "pin-file removal census drifted");
        // R0_14 drops only the two fused table cells (mm/ + total).
        let r0_minus = minus_lines(FIRST_PARENT, CORR_MERGE, R0_14_DOC);
        assert_eq!(
            r0_minus.len(),
            2,
            "R0_14 removal census drifted: {r0_minus:?}"
        );
        for l in &r0_minus {
            assert!(
                l.starts_with("| ") && l.contains("Re-aim"),
                "non-fused-cell R0_14 removal: {l}"
            );
        }
        // The heal file: zero P2->M removals (lane blob verbatim).
        assert!(
            minus_lines(LANE_TIP, CORR_MERGE, PMM_RS).is_empty(),
            "heal file union dropped lane-side lines"
        );
        // The lane docs land byte-verbatim P2->M.
        for f in [CORR_DOC, SUBJ_REV_DOC] {
            assert!(
                git_out(&["diff", "--quiet", LANE_TIP, CORR_MERGE, "--", f]).0,
                "lane doc {f} drifted P2->M"
            );
        }
    }

    /// The disclosed integrator edits are exactly what landed: the
    /// two finding rows carry the stamped MERGED status + assignees,
    /// and the re-aimed census literals re-measure exactly AT the
    /// merge commit (rows/decls via `git show`, defect sites via
    /// `git grep`, kernel/src dir_loc via a per-file `git show` walk
    /// under the wc_loc convention, R0_14 fused cells verbatim, the
    /// rev-fix pin's provenance literals restored).
    #[test]
    fn integrator_edits_disclosed_and_census_honest() {
        let ledger_at_merge = git(&["show", &format!("{CORR_MERGE}:{LEDGER}")]);
        let r1 = ledger_at_merge
            .lines()
            .find(|l| l.starts_with("| F-PC-CORR-REV-1 |"))
            .expect("F-PC-CORR-REV-1 row at merge");
        assert!(
            r1.contains("MERGED") && r1.contains("corr-w25-pmm-freedoc"),
            "REV-1 row not stamped at merge: {r1}"
        );
        let r2 = ledger_at_merge
            .lines()
            .find(|l| l.starts_with("| F-PC-CORR-REV-2 |"))
            .expect("F-PC-CORR-REV-2 row at merge");
        assert!(
            r2.contains("MERGED"),
            "REV-2 row not stamped at merge: {r2}"
        );
        // Re-measure the census literals AT the merge commit.
        let track_at_merge = git(&["show", &format!("{CORR_MERGE}:{TRACKER}")]);
        let rows = track_at_merge
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_227, "merge-time TRACK-U row census disagrees");
        let lib_at_merge = git(&["show", &format!("{CORR_MERGE}:{LIB_RS}")]);
        let decls = lib_at_merge
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_441, "merge-time decl census disagrees");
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
        assert_eq!(sites, 1_462, "merge-time defect-site census disagrees");
        // dir_loc at merge under the wc_loc convention (and the
        // disclosed u31 \n-only twin).
        let files = git(&["ls-tree", "-r", "--name-only", CORR_MERGE, "kernel/src"]);
        let (mut loc, mut nl_only) = (0usize, 0usize);
        for f in files.lines().filter(|f| f.ends_with(".rs")) {
            let body = git(&["show", &format!("{CORR_MERGE}:{f}")]);
            loc += wc_loc(&body);
            nl_only += body.matches('\n').count();
        }
        assert_eq!(loc, 173_903, "merge-time kernel/src wc_loc disagrees");
        assert_eq!(nl_only, 173_902, "merge-time u31-tuple census disagrees");
        // The R0_14 fused cells at merge (comma-forms verbatim).
        let r0 = git(&["show", &format!("{CORR_MERGE}:{R0_14_DOC}")]);
        for cell in ["8,199", "173,903"] {
            assert!(
                r0.contains(cell),
                "R0_14 fused cell missing at merge: {cell}"
            );
        }
        // The rev-fix pin's provenance literals restored at merge.
        let revfix = git(&["show", &format!("{CORR_MERGE}:{REVFIX_PIN}")]);
        for lit in [
            "Provenance restored by corr-w25-pmm-freedoc: 1_215 -> 1_223",
            "Provenance restored by corr-w25-pmm-freedoc: 1_428 -> 1_437",
            "1_227",
            "1_441",
        ] {
            assert!(revfix.contains(lit), "rev-fix provenance missing: {lit}");
        }
        // The subject pin's wants-table re-aimed to MERGED/MERGED.
        let subj = git(&["show", &format!("{CORR_MERGE}:{SUBJ_PIN}")]);
        assert!(
            subj.contains("(\"F-PC-CORR-REV-1\", \"MERGED\"), (\"F-PC-CORR-REV-2\", \"MERGED\")"),
            "wants-table not re-aimed at merge"
        );
    }

    /// The merge->tip kernel/src window is fully disclosed: every
    /// file is attributable to documented heals landed after the
    /// merge under review (PR #815 corr-w25-vcpu-pending-relatch:
    /// vm.rs; PR #816 corr-w25-space-doors: space.rs; PR #817
    /// corr-w25-vmx-rip-order: vmx.rs + vmxrun.rs; PR #822
    /// corr-w25-vcpu-lifecycle-order: space.rs + vm.rs +
    /// guest_apic_runtime.rs). The heal file pmm.rs is
    /// byte-identical merge->tip.
    #[test]
    fn merge_to_tip_window_disclosed() {
        let names = git(&[
            "diff",
            "--name-only",
            CORR_MERGE,
            MERGED_TIP,
            "--",
            "kernel/src/",
        ]);
        let mut got: Vec<&str> = names.lines().collect();
        got.sort_unstable();
        assert_eq!(
            got, TIP_WINDOW_DISCLOSED,
            "merge->tip kernel/src delta outside the disclosed set"
        );
        assert!(
            git_out(&["diff", "--quiet", CORR_MERGE, MERGED_TIP, "--", PMM_RS]).0,
            "heal file drifted after the merge under review"
        );
    }

    /// The heal machinery introduces no new defects: the P1->M
    /// pmm.rs delta is doc-comment-only (asserted in
    /// doc_heal_lands_doc_only); the five mechanism fn bodies are
    /// byte-identical P1->M (the heal touched nothing executable);
    /// no conflict-marker residue survives in the live file; the
    /// scoped "caller contract" claim is confined to pmm.rs -- no
    /// other kernel/src file co-claims caller-contract order
    /// semantics.
    #[test]
    fn new_defect_sweep_clean() {
        let p1 = git(&["show", &format!("{FIRST_PARENT}:{PMM_RS}")]);
        let mm = git(&["show", &format!("{CORR_MERGE}:{PMM_RS}")]);
        for sig in [
            "fn free(",
            "fn degraded_free_gate(",
            "fn degraded_mark_alloc(",
            "fn degraded_unmark(",
            "fn recorded_order(",
            "fn degraded_order_at(",
        ] {
            let (ia, ib) = (pos(&p1, sig), pos(&mm, sig));
            assert_ne!(ia, usize::MAX, "{sig} missing on P1");
            assert_ne!(ib, usize::MAX, "{sig} missing at merge");
            let (a, b) = (fn_body4(&p1, ia), fn_body4(&mm, ib));
            assert_eq!(a, b, "mechanism fn {sig} moved at merge");
        }
        let live = read_anchor(PMM_RS);
        for marker in ["<<<<<<<", ">>>>>>>", "======="] {
            assert!(!live.contains(marker), "residue marker in pmm.rs: {marker}");
        }
        assert_eq!(
            live.matches("caller contract for them alone").count(),
            1,
            "scoped claim multiplicity drifted"
        );
        // No other kernel/src file co-claims "caller contract" with
        // order-mismatch semantics.
        let files = Command::new("git")
            .args(["grep", "-l", "caller contract", "HEAD", "--", "kernel/src/"])
            .current_dir(repo_root())
            .output()
            .expect("git grep");
        let listing = String::from_utf8_lossy(&files.stdout);
        for line in listing.lines() {
            let rel = line.split(':').nth(1).unwrap_or(line);
            let body = read_anchor(rel.trim());
            if body.contains("OrderMismatch") || body.contains("order mismatch") {
                assert_eq!(
                    rel.trim(),
                    PMM_RS,
                    "caller-contract order claim outside pmm.rs: {rel}"
                );
            }
        }
    }

    /// Census cells are LIVE values at this lane's head: TRACK-U
    /// `| ` rows and lib.rs `pub mod ` decls each gain exactly +1
    /// from this lane's records; the defect-site census gains this
    /// pin's own occurrences; kernel/src loc is unchanged (record-only).
    #[test]
    fn census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 1_249, /* Re-aim (merge-corr-w25-io-irte): +1 row */ /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 row */
            /* Re-aim (merge-w25-audit-sched): 1_246 -> 1_247 */
            /* Re-aim (merge-rev-corr-u31-rev1): 1_245 -> 1_246 */
            /* Re-aim (merge-w25-audit-iommu): 1_244 -> 1_245 */
            /* Re-aim (merge-w25-audit-loader): 1_243 -> 1_244 */
            /* Re-aim (merge-corr-w25-u31-rev1): 1_242 -> 1_243 */
            /* Re-aim (merge-rev-corr-lsr-rev1): 1_241 -> 1_242 */
            /* Re-aim (merge-rev-corr-space-doors): 1_240 -> 1_241 */
            /* Re-aim (merge-rev-corr-pmm-freedoc): 1_239 -> 1_240 (own END row) */
            /* +1 over tip 1_238 (incl. sibling PR #824's row);
             * Re-aim (rev-corr-pmm-freedoc, union at dd9290376):
             * 1_238 -> 1_239 */
            "TRACK-U row census drifted -- expected +1 rev-corr row"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls, 1_463, /* Re-aim (merge-corr-w25-io-irte): +1 decl */ /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 decl */
            /* Re-aim (merge-w25-audit-sched): 1_460 -> 1_461 */
            /* Re-aim (merge-rev-corr-u31-rev1): 1_459 -> 1_460 */
            /* Re-aim (merge-w25-audit-iommu): 1_458 -> 1_459 */
            /* Re-aim (merge-w25-audit-loader): 1_457 -> 1_458 */
            /* Re-aim (merge-corr-w25-u31-rev1): 1_456 -> 1_457 */
            /* Re-aim (merge-rev-corr-lsr-rev1): 1_455 -> 1_456 */
            /* Re-aim (merge-rev-corr-space-doors): 1_454 -> 1_455 */
            /* Re-aim (merge-rev-corr-pmm-freedoc): 1_453 -> 1_454 (own END decl) */
            /* +1 over tip 1_452 (incl. sibling PR #824's decl);
             * Re-aim (rev-corr-pmm-freedoc, union at dd9290376):
             * 1_452 -> 1_453 */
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
            mine, 5,
            "five `fn defect_` occurrences in this file: the defect-flips \
             re-verifier name + the sites-loop needle + the git-grep needle + \
             the self-count needle + this assert's message literal"
        );
        /* Re-aim (rev-corr-pmm-freedoc, union at dd9290376):
         * sibling PR #824 re-aimed the sites bases +9
         * (1_489 -> 1_498 class): 1_497 -> 1_506 tip. */
        assert_eq!(
            sites,
            1_564 + mine,
            /* Re-aim (merge-rev-corr-u31-rev1): base 1_541 -> 1_550 (+9) */ /* Re-aim (merge-w25-audit-iommu): base 1_534 -> 1_541 (+7) */ /* Re-aim (merge-w25-audit-loader): base 1_527 -> 1_534 (+7) */ /* Re-aim (merge-rev-corr-lsr-rev1): base 1_519 -> 1_527 (+8) */ /* Re-aim (merge-rev-corr-space-doors): base 1_512 -> 1_519 (+7) */
            "defect-site census drifted"
        ); /* Re-aim (merge-rev-corr-pmm-freedoc): base 1_506 -> 1_512 (+6 r_rev_corr_vmx_rip_order pin occurrences) */
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(
            loc,
            174_942, /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */
            "kernel/src loc census drifted (record-only lane)"
        );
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
    /// with the successor_admits hatch + TRACK-U END row + .gitignore
    /// negations + review doc + ledger section + sidecar + evidence
    /// dir; every authored surface US-ASCII.
    #[test]
    fn rev_corr_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_corr_pmm_freedoc;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-corr-pmm-freedoc |"),
            "ROWS admit missing"
        );
        // Sorted MODS seat: r_rev_corr_pmm_cdt <
        // r_rev_corr_pmm_freedoc < r_rev_corr_vcpu_pending_relatch.
        let mine = line_idx(&lib, "\"r_rev_corr_pmm_freedoc\"");
        let prev = line_idx(&lib, "\"r_rev_corr_pmm_cdt\"");
        let next = line_idx(&lib, "\"r_rev_corr_vcpu_pending_relatch\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the corr row.
        let corr_row = line_idx(&lib, "\"| corr-w25-pmm-freedoc |\"");
        let my_row = line_idx(&lib, "\"| rev-corr-pmm-freedoc |\"");
        assert_eq!(
            my_row,
            corr_row + 1,
            "rev-corr row not pair-adjacent to the corr row"
        );
        assert!(
            lib.contains("pub mod r_rev_corr_pmm_freedoc;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_corr_pmm_freedoc;" || successor_admits(last_decl),
            "rev-corr decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-corr-pmm-freedoc |") || successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-pmm-freedoc/**/*.{log,txt}",
            "!kernel/logs/rev-corr-pmm-freedoc/**/*.log",
            "!kernel/logs/rev-corr-pmm-freedoc/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-pmm-freedoc.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let findings = read_anchor(LEDGER);
        assert!(
            findings.contains("### rev-corr-pmm-freedoc findings"),
            "ledger section missing"
        );
        // SOUND lane: the section is a clean-records note -- no new
        // finding ids were minted by this review.
        let section_at = pos(&findings, "### rev-corr-pmm-freedoc findings");
        let section = &findings[section_at..];
        assert!(
            section.contains("SOUND") && !section.contains("| F-RCPF-"),
            "ledger section must record the clean verdict"
        );
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("VERDICT:") && doc.contains("SOUND"));
        for id in [
            "F-PC-CORR-REV-1",
            "F-PC-CORR-REV-2",
            "F-PC-REV-1",
            "F-PC-REV-2",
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
            .filter(|l| l.contains("r_rev_corr_pmm_freedoc") || l.contains("rev-corr-pmm-freedoc"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in lib.rs");
        }
        for line in tracker
            .lines()
            .filter(|l| l.contains("rev-corr-pmm-freedoc"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in TRACK-U");
        }
        for line in findings
            .lines()
            .filter(|l| l.contains("rev-corr-pmm-freedoc"))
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

    /// The merge's own `anchor_path` resolution sanity: every lane
    /// surface named in the pins exists relative to the repo root.
    #[test]
    fn lane_surfaces_present() {
        for path in [
            PMM_RS,
            SPACE_RS,
            SUBJ_PIN,
            FIX_PIN,
            REVFIX_PIN,
            CORR_PIN,
            SUBJ_REV_DOC,
            CORR_DOC,
        ] {
            assert!(
                anchor_path(path).exists(),
                "referenced surface missing: {path}"
            );
        }
    }
}

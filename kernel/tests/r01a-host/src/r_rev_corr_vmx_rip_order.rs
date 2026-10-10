// SPDX-License-Identifier: MIT
//
//! r_rev_corr_vmx_rip_order -- record pins for lane
//! `rev-corr-vmx-rip-order`: the hostile re-verification of the
//! corr-w25-vmx-rip-order merge `b61fea65e` onto
//! `wave1/integration` (parents `aa2e667dc` integration-side,
//! `6a782c819` corr lane tip; merge-base `48e7b79ac` -- the lane's
//! own fork point, two merges of divergence), reviewed at merged
//! tip `73d924531` (= this lane's base; slash and dash refs agree).
//! Subject heal: F-VR-1 (M, `sync_regs_from_vmcs` consumed
//! `regs.rip` BEFORE `advance_guest_rip` wrote the post-retire
//! `VMCS_GUEST_RIP`, so the parked image latched the fault RIP and
//! the next entry's unconditional `apply_regs_to_vmcs` rewound the
//! guest onto the exited instruction -- every arm-advanced exit
//! (CPUID/HLT/IO/RDMSR/WRMSR/CR_ACCESS) re-executed forever and
//! `VcpuReg::Nrip` reads lied). Review doc
//! docs/tracku/REV_CORR_VMX_RIP_ORDER.md; subject review doc
//! docs/tracku/AUDIT_VM_RUNLOOP.md; corr doc
//! docs/tracku/CORR_W25_VMX_RIP_ORDER.md; sidecar
//! kernel/logs/solo-integration/rev-corr-vmx-rip-order.cmd.txt;
//! evidence kernel/logs/rev-corr-vmx-rip-order/.
//!
//! Re-derivations (all verified independently on the merged tree,
//! none trusted):
//!   MERGE-IDENTITY + UNION CLEAN: two-parent merge; first parent
//!     `aa2e667dc` (the corr-w25-vcpu-pending-relatch merge), second
//!     `6a782c819` (the lane tip); merge-base `48e7b79ac` = the
//!     lane's fork point. The first-parent->merge kernel/src delta
//!     is exactly `vmx.rs` +11/-0 + `vmxrun.rs` +22/-5 (net +28, the
//!     disclosed heal); the lane-tip->merge kernel/src delta is
//!     exactly `vm.rs` -- the pending-relatch content unioned in
//!     (blob `79e0980acc` == first-parent blob); the heal blobs are
//!     byte-identical lane-tip == merge == tip. All other delta
//!     files (48) are records surfaces (docs/*, kernel/tests/*,
//!     kernel/logs/*, junctions); junctions drop zero content
//!     lines; the ledger's only removals are the four `| F-VR-1..4`
//!     rows re-resolved by the union; R0_14's only removals are the
//!     four fused cells; the audit doc's two removals are the lane's
//!     own addendum lines refactored into the fused section.
//!   F-VR-1 heal REAL: `regs.rip = vmx::read_guest_rip()` lands
//!     (vmxrun.rs:1519) inside the exit fold AFTER
//!     `vmx::advance_guest_rip()` (:1506) and BEFORE the
//!     HLT/`Pause` early return (:1521) and the record build; the
//!     trio sync keeps its pre-retire seat (:1367, F-VXD-6
//!     ordering intact); `vmx::read_guest_rip()` vmreads
//!     VMCS_GUEST_RIP (vmx.rs:2109-2112); `exit_advances_rip`'s
//!     advancing set is exactly {CPUID, HLT, IO_INSTRUCTION,
//!     RDMSR, WRMSR, CR_ACCESS} (:1633-1644); `apply_regs_to_vmcs`
//!     writes `VMCS_GUEST_RIP <- regs.rip` unconditionally
//!     (vmx.rs:3171) at both call sites (:273, :294);
//!     `VcpuReg::Nrip => self.rip` (vm.rs:4147) now reads the
//!     post-advance truth.
//!   DEFECT FLIP REAL: `defect_vr1_parked_rip_is_post_advance`
//!     asserts `adv < sync || run[adv..].contains("regs.rip")` --
//!     verbatim (the merge's audit-pin minus-lines are disclosed
//!     Re-aim classes only) and green via the real `regs.rip`
//!     refold literal, never an assert edit.
//!   DISCLOSURES HONEST: F-VR-1 ledger row `corr-w25-vmx-rip-order
//!     | MERGED |`; the corrective addendum carries the CLOSED
//!     F-VR-1 row; six stray `+`-prefixed diff remnants present at
//!     the merge are gone at tip (the disclosed janitorial pass);
//!     census re-measured exact AT the merge (rows 1,229 / decls
//!     1,443 / defect sites 1,466 / newline loc 174,034 /
//!     dir_loc 174,035 / u31 unsafe 834 / lexical SCOPE 2,322 /
//!     R0_14 arch 21,661 / total 174,035).
//!   MERGE->TIP DISCLOSED: every kernel/src delta attributes to a
//!     documented merge -- space-doors `8f4e9c906` (cap/space.rs),
//!     lifecycle `0e082167d` (cap/space.rs + vm.rs +
//!     vm/guest_apic_runtime.rs); the janitorial commit and
//!     lsr-rev1 `73d924531` are records-only for kernel/src;
//!     `vmx.rs`/`vmxrun.rs` are byte-identical merge->tip.
//!   NEW FINDING F-U31-REV-1 (n): `r_u31::u31_lib_end_and_recount`'s
//!     tuple loc cell pins `174_753` but the live newline recipe
//!     measures 174,804 -- the lifecycle merge grew kernel/src +51
//!     and neither it nor its janitorial pass re-aimed the tuple
//!     (first miss in an unbroken five-merge re-aim chain); the
//!     cell is stale, the recipe live. Expected-red pin
//!     `defect_n_u31rev1_u31_loc_cell_stale` armed.
//!
//! VERDICT: SOUND -- 0c/0M/0m/1n. One n finding minted (stale
//! census cell, fix lane pending); everything else clean.
//!
//! Lane contract: RECORD-ONLY. Zero kernel/src bytes.

#[cfg(test)]
mod r_rev_corr_vmx_rip_order {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_vmx_rip_order.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const GAPIC_RT_RS: &str = "kernel/src/vm/guest_apic_runtime.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_VMX_RIP_ORDER.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_VM_RUNLOOP.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_VMX_RIP_ORDER.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_vm_runloop.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_vmx_rip_order.rs";
    const PEND_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_vcpu_pending_relatch.rs";
    const LSR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_lsr_doccell.rs";
    const U31_PIN: &str = "kernel/tests/r01a-host/src/r_u31.rs";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-vmx-rip-order.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-vmx-rip-order";

    /// The merge under review (full sha).
    const CORR_MERGE: &str = "b61fea65e90f3f97842efaded8bc13659602da29";
    /// The integration-side first parent (corr-w25-vcpu-pending-
    /// relatch merge, PR #815).
    const FIRST_PARENT: &str = "aa2e667dc58d90c185a9b1c699b0d925f86252dc";
    /// The corr lane tip (merge second parent).
    const LANE_TIP: &str = "6a782c8196a9d53167548f92939520027b93a94e";
    /// The frozen merge-base -- the lane's fork point off the
    /// integration tip (two merges of divergence, unlike the
    /// sibling's trivial fork).
    const MERGE_BASE: &str = "48e7b79aca0dbeec3974978f5a13b2b393089f5e";
    /// The merged tip this re-verification ran at (= lane base;
    /// re-cut once for the corr-w25-lsr-rev1 merge PR #823).
    const MERGED_TIP: &str = "73d9245318d0f20ad079f3e5d1c11b7b641e1ec7";
    /// The subsequent documented merges covering the merge->tip
    /// kernel/src window.
    const SPACE_DOORS_MERGE: &str = "8f4e9c9069b1dc97174f155cc1b3d3e3cf652397";
    const LIFECYCLE_MERGE: &str = "0e082167d3fafa787d073ba956d3eec671afcdca";
    /// Lane base == reviewed merged tip; LANE_HEAD is filled after
    /// the content commit (records surfaces land first).
    const BASE: &str = MERGED_TIP;
    const LANE_HEAD: &str = "e8654bf393f80a8c187e4c34bfdf5d9ad2d17f09";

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

    /// The audit pin's lexical SCOPE recipe: wc-style loc of the
    /// three vm-runloop scope files, at a revision.
    fn scope_loc_at(rev: &str) -> usize {
        [
            "kernel/src/vm/guest_apic_runtime.rs",
            "kernel/src/guest_apic.rs",
            VMXRUN_RS,
        ]
        .iter()
        .map(|f| wc_loc(&at_rev(rev, f)))
        .sum()
    }

    // ----- merge identity + union byte-honesty -----

    /// Merge identity: `b61fea65e` is a two-parent merge with first
    /// parent `aa2e667dc` (the corr-w25-vcpu-pending-relatch merge)
    /// and second `6a782c819` (the corr lane tip); the merge-base is
    /// `48e7b79ac` -- the lane's own fork point (two merges of
    /// divergence). The first-parent->merge kernel/src delta is
    /// exactly `vmx.rs` +11/-0 + `vmxrun.rs` +22/-5 (net +28, the
    /// disclosed F-VR-1 heal); the lane-tip->merge kernel/src delta
    /// is exactly `vm.rs` -- the pending-relatch content unioned in
    /// from the first parent's tree (blob `79e0980acc`); the heal
    /// blobs are byte-identical lane-tip == merge == tip. Every
    /// other delta file is a records surface.
    #[test]
    fn merge_identity_and_window() {
        let parents = git(&["rev-list", "--parents", "-n1", CORR_MERGE]);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {CORR_MERGE} is not two-parent");
        assert_eq!(
            cols[1], FIRST_PARENT,
            "first parent not the pending-relatch merge"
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
            "merge-base is not the lane fork 48e7b79ac"
        );
        // The first-parent->merge kernel/src delta is exactly the
        // F-VR-1 heal: vmx.rs +11/-0, vmxrun.rs +22/-5 (net +28, the
        // disclosed figure).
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
                "11\t0\tkernel/src/arch/x86_64/vmx.rs",
                "22\t5\tkernel/src/arch/x86_64/vmxrun.rs"
            ],
            "P1->merge kernel/src delta is not exactly the heal: {num}"
        );
        // The lane-tip->merge kernel/src delta is exactly vm.rs --
        // the pending-relatch heals unioned in from the first
        // parent's tree (the lane forked before aa2e667dc merged).
        let ksrc = git(&[
            "diff",
            "--name-only",
            LANE_TIP,
            CORR_MERGE,
            "--",
            "kernel/src/",
        ]);
        assert_eq!(
            ksrc.trim(),
            VM_RS,
            "lane-tip->merge kernel/src delta beyond the vm.rs union graft: {ksrc}"
        );
        assert_eq!(
            blob_at(FIRST_PARENT, VM_RS),
            blob_at(CORR_MERGE, VM_RS),
            "vm.rs did not land the first-parent blob verbatim"
        );
        // The heal blobs are byte-identical lane-tip == merge ==
        // reviewed tip.
        for f in [VMX_RS, VMXRUN_RS] {
            assert_eq!(
                blob_at(LANE_TIP, f),
                blob_at(CORR_MERGE, f),
                "{f} drifted lane-tip -> merge"
            );
            assert_eq!(
                blob_at(CORR_MERGE, f),
                blob_at(MERGED_TIP, f),
                "{f} drifted merge -> tip"
            );
        }
        // Lane-authored surfaces are byte-identical lane-tip->merge
        // (junction unions and the re-aimed pin files are handled
        // by union_junctions_byte_honest).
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
                "kernel/logs/corr-w25-vmx-rip-order/",
                "kernel/logs/solo-integration/corr-w25-vmx-rip-order.cmd.txt",
            ])
            .0,
            "corr evidence/sidecar drifted tip->merge"
        );
        // Every other lane-tip->merge delta is a records union
        // surface: docs, pins, kernel/logs (the pending-relatch
        // lane's evidence unioned in from the first parent's tree),
        // the junctions -- plus the single vm.rs graft above.
        let all = git(&["diff", "--name-only", LANE_TIP, CORR_MERGE]);
        for f in all.lines() {
            let ok = f.starts_with("docs/")
                || f.starts_with("kernel/tests/")
                || f.starts_with("kernel/logs/")
                || f == GITIGNORE
                || f == TRACKER
                || f == VM_RS;
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
        assert_eq!(all.lines().count(), 49, "merge delta file census drifted");
    }

    /// Union byte-honesty on the junctions: .gitignore / TRACK-U
    /// drop ZERO content lines lane-tip->merge; lib.rs's only
    /// removals are the two disclosed ROWS lines refactored into the
    /// fused pair (the union keeps the audit seat on both sides --
    /// the dup `| audit-vm-runloop |` seat is the disclosed union
    /// artifact). The ledger's only removals are the four
    /// `| F-VR-1..4 |` rows re-resolved by the union. R0_14's only
    /// removals are the four fused cells (arch cluster / top-level /
    /// total / arch-total). The audit doc's two removals are the
    /// lane's own addendum header + CLOSED row refactored into the
    /// fused section. Pin removals are the disclosed classes only:
    /// the audit pin's seventeen (per-row `| OPEN |` want +
    /// F-VR-2/3/4 defective-evidence needles swapped to healed
    /// literals + census literals + Re-aim comment/wrapper lines);
    /// the lsr pin's twelve (census/doccell literals); the corr
    /// pin's eight (want/census/sibling-assignee); the pairing
    /// pin's five; eleven live pins at four lines each (rows/decls/
    /// sites/loc census re-aims); three live pins at three; fourteen
    /// live pins at one; `r_u31` two (loc + unsafe cells); the
    /// pending-relatch pin zero.
    #[test]
    fn union_junctions_byte_honest() {
        // .gitignore drops zero content lines: the two minus lines
        // are a blank and the relocated `# solo-integration/`
        // comment.
        let m = minus_lines(LANE_TIP, CORR_MERGE, GITIGNORE);
        assert_eq!(m.len(), 2, ".gitignore minus census drifted: {m:?}");
        for l in &m {
            assert!(
                l.trim().is_empty() || l.trim() == "# solo-integration/",
                ".gitignore dropped a content line at merge: {l}"
            );
        }
        assert!(
            git(&["show", &format!("{CORR_MERGE}:{GITIGNORE}")]).contains("# solo-integration/"),
            "the solo-integration comment vanished at merge"
        );
        // TRACK-U drops zero lines (pure +1-row union).
        let t = minus_lines(LANE_TIP, CORR_MERGE, TRACKER);
        assert!(
            t.iter().all(|l| l.trim().is_empty()),
            "TRACK-U dropped content lines at merge: {t:?}"
        );
        // lib.rs drops exactly the two disclosed ROWS lines (the
        // lane's own pair refactored into the fused rows carrying
        // both sides' Re-aim comments).
        let lib_minus = minus_lines(LANE_TIP, CORR_MERGE, LIB_RS);
        assert_eq!(
            lib_minus.len(),
            2,
            "lib.rs minus census drifted: {lib_minus:?}"
        );
        for l in &lib_minus {
            assert!(
                l.contains("\"| audit-vm-runloop |\"")
                    || l.contains("\"| corr-w25-vmx-rip-order |\""),
                "lib.rs removal outside the disclosed ROWS fusion: {l}"
            );
        }
        // Ledger removals confined to the four re-resolved finding
        // rows -- every one a `| F-` row, ids enumerated, each armed
        // OPEN in the lane's copy.
        let ledger_minus = minus_lines(LANE_TIP, CORR_MERGE, LEDGER);
        assert_eq!(
            ledger_minus.len(),
            4,
            "ledger removal census drifted: {ledger_minus:?}"
        );
        for (i, id) in ["F-VR-1", "F-VR-2", "F-VR-3", "F-VR-4"].iter().enumerate() {
            let l = &ledger_minus[i];
            assert!(l.starts_with("| F-"), "non-finding ledger removal: {l}");
            assert!(
                l.contains(&format!("| {id} |")),
                "ledger removal outside the disclosed re-resolution set: {l}"
            );
            assert!(l.contains("OPEN"), "re-resolved row was not armed: {l}");
        }
        // R0_14 removals confined to the four fused cells (the arch
        // cluster row, the top-level row, the total row, the
        // section-3.1 arch-total row).
        let r0_minus = minus_lines(LANE_TIP, CORR_MERGE, R0_14);
        assert_eq!(
            r0_minus.len(),
            4,
            "R0_14 removal census drifted: {r0_minus:?}"
        );
        for l in &r0_minus {
            assert!(
                l.starts_with("| `arch/`")
                    || l.starts_with("| **total**")
                    || l.starts_with("| **arch total**")
                    || l.starts_with("| top-level"),
                "R0_14 removal outside the fused cells: {l}"
            );
        }
        // The audit doc's two removals are the lane's own addendum
        // header + CLOSED row refactored into the fused section.
        let doc_minus = minus_lines(LANE_TIP, CORR_MERGE, AUDIT_DOC);
        assert_eq!(
            doc_minus.len(),
            2,
            "audit doc removal census drifted: {doc_minus:?}"
        );
        assert!(
            doc_minus[0].contains("## Corrective addendum (corr-w25-vmx-rip-order)")
                && doc_minus[1].starts_with("| F-VR-1 | CLOSED |"),
            "audit doc removal outside the addendum fusion: {doc_minus:?}"
        );
        // Pin removals per file, disclosed classes.
        let cases: &[(&str, usize)] = &[
            (AUDIT_PIN, 17),
            (LSR_PIN, 12),
            (CORR_PIN, 8),
            ("kernel/tests/r01a-host/src/r_corr_w25_ipc_pairing.rs", 5),
            (U31_PIN, 2),
            (PEND_PIN, 0),
        ];
        for (f, want) in cases {
            let m = minus_lines(LANE_TIP, CORR_MERGE, f);
            assert_eq!(&m.len(), want, "pin {f} removal census drifted: {m:?}");
        }
        // The audit pin's seventeen removals are the disclosed
        // re-aim classes only.
        let audit_minus = minus_lines(LANE_TIP, CORR_MERGE, AUDIT_PIN);
        for l in &audit_minus {
            assert!(
                l.contains("| OPEN |")
                    || l.contains("let _ =")
                    || l.contains("init_pending")
                    || l.contains("pause_pending")
                    || l.contains("1_228")
                    || l.contains("1_442")
                    || l.contains("1_466")
                    || l.contains("2_322")
                    || l.contains("173_931")
                    || l.contains("Re-aim")
                    || l.contains("assert")
                    || l.trim().starts_with("//")
                    || l.trim() == ");"
                    || l.trim() == "}",
                "audit pin removal is not a disclosed re-aim literal: {l}"
            );
        }
        // The u31 pin's two removals are the tuple's loc + unsafe
        // cells re-derived at the merge.
        let u31_minus = minus_lines(LANE_TIP, CORR_MERGE, U31_PIN);
        assert!(
            u31_minus
                .iter()
                .all(|l| l.contains("173_902") || l.contains("830")),
            "u31 removal outside the disclosed tuple cells: {u31_minus:?}"
        );
        // Every remaining pin-file minus line is a census literal /
        // Re-aim comment / assert wrapper (the eleven x4 / three x3
        // / fourteen x1 re-aim groups).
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
            assert!(
                m.len() == 1 || m.len() == 3 || m.len() == 4,
                "pin {f} removal census outside the disclosed groups: {}",
                m.len()
            );
            for l in &m {
                assert!(
                    l.contains('_') && l.chars().any(|c| c.is_ascii_digit())
                        || l.contains("Re-aim")
                        || l.contains("assert")
                        || l.trim().starts_with("//")
                        || l.trim() == ");"
                        || l.trim() == "}",
                    "pin {f} removal is not a disclosed census literal: {l}"
                );
            }
        }
    }

    // ----- F-VR-1 (M): the post-retire rip re-fold -----

    /// The heal lands `regs.rip = vmx::read_guest_rip()` inside the
    /// exit fold AFTER `vmx::advance_guest_rip()` and BEFORE the
    /// HLT/`Pause` early return and the record build; the trio sync
    /// keeps its pre-retire seat (F-VXD-6 ordering intact);
    /// `vmx::read_guest_rip()` vmreads VMCS_GUEST_RIP; the
    /// `exit_advances_rip` advancing set is exactly
    /// {CPUID, HLT, IO_INSTRUCTION, RDMSR, WRMSR, CR_ACCESS};
    /// `apply_regs_to_vmcs` writes GUEST_RIP unconditionally at both
    /// call sites; `VcpuReg::Nrip` reads the parked image.
    #[test]
    fn vr1_refold_heal_real() {
        let run = read_anchor(VMXRUN_RS);
        let sync = pos(&run, "vmx::sync_regs_from_vmcs(regs, &frame)");
        let adv = pos(&run, "vmx::advance_guest_rip()");
        let refold = pos(&run, "regs.rip = vmx::read_guest_rip()");
        let pause = pos(&run, "return Ok(VmExit::Pause);");
        let record = pos(&run, "let record = VmxExitRecord");
        for (name, p) in [
            ("trio sync", sync),
            ("rip advance", adv),
            ("rip re-fold", refold),
            ("pause early return", pause),
            ("record build", record),
        ] {
            assert_ne!(p, usize::MAX, "vmxrun lost its {name}");
        }
        assert!(
            sync < adv && adv < refold && refold < pause && refold < record,
            "F-VR-1 heal misplaced: need sync < advance < re-fold < \
             pause-return/record (sync={sync} adv={adv} refold={refold} \
             pause={pause} record={record})"
        );
        // The re-fold itself is checked: a vmread failure maps
        // through vmx_err_to_vmm via `?` -- no `let _ =` swallow.
        assert!(
            run[refold..].starts_with(
                "regs.rip = vmx::read_guest_rip()\n        .map_err(|e| vmx_err_to_vmm(e, \"vmcs rip re-fold failed\"))?"
            ),
            "re-fold is not the checked mapping"
        );
        // `exit_advances_rip`'s advancing set is exactly the six
        // named reasons (a `matches!` over six `|` alternates).
        let ear = fn_body_at(&run, pos(&run, "fn exit_advances_rip("));
        for arm in [
            "VM_VMX_EXIT_REASON_CPUID",
            "VM_VMX_EXIT_REASON_HLT",
            "VM_VMX_EXIT_REASON_IO_INSTRUCTION",
            "VM_VMX_EXIT_REASON_RDMSR",
            "VM_VMX_EXIT_REASON_WRMSR",
            "VM_VMX_EXIT_REASON_CR_ACCESS",
        ] {
            assert!(ear.contains(arm), "exit_advances_rip lost its {arm} arm");
        }
        // The advancing set is a `matches!` over exactly the six
        // named alternates -- no `=> true`/`=> false` arms.
        assert!(
            ear.contains("matches!"),
            "exit_advances_rip lost its matches! form"
        );
        let named_reasons = ear.matches("v::VM_VMX_EXIT_REASON_").count();
        assert_eq!(
            named_reasons, 6,
            "exit_advances_rip alternate census drifted"
        );
        // The accessor reads VMCS_GUEST_RIP via vmread.
        let vmx = read_anchor(VMX_RS);
        let rgr = fn_body_at(&vmx, pos(&vmx, "fn read_guest_rip("));
        assert!(
            rgr.contains("vmread(VMCS_GUEST_RIP)"),
            "read_guest_rip does not vmread GUEST_RIP: {rgr}"
        );
        // The advance writes ONLY GUEST_RIP -- rsp/rflags are never
        // written by the retire.
        let agb = fn_body_at(&vmx, pos(&vmx, "fn advance_guest_rip_by("));
        assert!(
            agb.contains("vmwrite_checked(VMCS_GUEST_RIP,"),
            "advance_guest_rip_by lost its GUEST_RIP write"
        );
        for banned in ["VMCS_GUEST_RSP", "VMCS_GUEST_RFLAGS"] {
            assert!(
                !agb.contains(banned),
                "advance_guest_rip_by writes {banned} -- the re-fold would no longer be RIP-only"
            );
        }
        // apply_regs_to_vmcs writes GUEST_RIP unconditionally.
        let apb = fn_body_at(&vmx, pos(&vmx, "fn apply_regs_to_vmcs("));
        let write = pos(
            apb,
            "vmwrite_checked(VMCS_GUEST_RIP, regs.rip, \"guest_rip_regs\")?;",
        );
        assert_ne!(
            write,
            usize::MAX,
            "apply_regs_to_vmcs lost its GUEST_RIP write"
        );
        assert!(
            !apb[..write].contains("if "),
            "GUEST_RIP write is conditional -- a stale parked rip could persist"
        );
        // Both vmxrun call sites apply the parked image.
        assert_eq!(
            run.matches("vmx::apply_regs_to_vmcs(regs)").count(),
            2,
            "apply_regs_to_vmcs call-site census drifted"
        );
        // Nrip reads the parked image.
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("VcpuReg::Nrip => self.rip,"),
            "Nrip no longer reads the parked image"
        );
    }

    /// New-defect sweep over the heal machinery itself. The re-fold
    /// is unconditional on every exit that reaches it: the region
    /// between the trio sync and the re-fold carries no `return`
    /// legs (the only escapes are `?` propagations), so every exit
    /// that ran the sync also re-folds. For non-advancing exits the
    /// re-fold re-reads the same fault RIP the sync latched -- a
    /// no-op. For entry-failed / efer-gp exits the advance is
    /// skipped and the re-fold re-reads the un-advanced truth --
    /// consistent with the sync. The SVM arm boundary is named, not
    /// healed (its own vmcb rip commits inside its own fold).
    #[test]
    fn vr1_refold_sweep_sound() {
        let run = read_anchor(VMXRUN_RS);
        let sync = pos(&run, "vmx::sync_regs_from_vmcs(regs, &frame)");
        let refold = pos(&run, "regs.rip = vmx::read_guest_rip()");
        let window = &run[sync..refold];
        assert!(
            !window.contains("return Ok(")
                && !window.contains("return Err(")
                && !window.contains("return;"),
            "an early return between the sync and the re-fold would \
             skip the fold with the fault RIP parked"
        );
        // The re-fold is outside the advance gate (unconditional
        // for every exit reaching it): the `exit_advances_rip` guard
        // closes before the fold.
        let gate = pos(&run, "exit_advances_rip(ctx.basic_reason)");
        let refold2 = pos(&run, "regs.rip = vmx::read_guest_rip()");
        assert!(
            gate < refold2 && !run[gate..refold2].contains("if "),
            "re-fold must sit outside the advance gate so \
             non-advancing exits re-fold the same latched truth"
        );
        // HLT/Pause arm reaches the early return only after the
        // fold (asserted in vr1_refold_heal_real). The SVM arm is
        // the named boundary: svm_vcpu_run commits vmcb rip inside
        // its own exit fold -- assert the literal exists.
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("set_guest_rip"),
            "SVM arm lost its own vmcb rip commit (named boundary)"
        );
    }

    /// The defect flips are honest: the audit pin's `defect_vr1`
    /// assert is verbatim and needs the real `run[adv..]` `regs.rip`
    /// literal (satisfied by the heal); the corr pin's re-derivations
    /// stand verbatim; the sibling heals (F-VR-2/3/4 via the
    /// pending-relatch union, F-VR-5/6/7 via the later lifecycle
    /// merge) carry their own healed literals at tip.
    #[test]
    fn defect_flips_via_real_literals() {
        let audit = read_anchor(AUDIT_PIN);
        for name in [
            "defect_vr1_parked_rip_is_post_advance",
            "defect_vr2_svm_vintr_bookkeeping_checked",
            "defect_vr3_svm_relatches_entry_pendings",
            "defect_vr4_model_arm_accounts_consumed_inject",
            "defect_vr5_teardown_scrubs_inject_designation",
            "defect_vr6_observe_commits_after_last_fallible",
            "defect_vr7_asid_commits_after_provision",
        ] {
            assert!(
                audit.contains(&format!("fn {name}")),
                "audit pin defect assert missing: {name}"
            );
        }
        // The vr1 assert needles the real literal -- verbatim, no
        // untagged assert edit.
        assert!(
            audit.contains("run[adv..].contains(\"regs.rip\")"),
            "audit pin's defect_vr1 post-advance needle edited"
        );
        // The corr pin's re-derivations stand verbatim.
        let corr = read_anchor(CORR_PIN);
        for name in [
            "healed_literal_rederivation",
            "healed_mechanism_rederivation",
            "heal_scope_diff",
            "corr_defect_pins_verbatim",
            "audit_doc_addendum",
        ] {
            assert!(
                corr.contains(&format!("fn {name}")),
                "corr pin's heal re-derivation missing: {name}"
            );
        }
        // The sibling heals' literals ride in vm.rs at tip.
        let vm = read_anchor(VM_RS);
        for lit in [
            "vmcb.set_int_vector(0).map_err(svm_err_to_vmm)?;",
            "vmcb.set_int_control(0).map_err(svm_err_to_vmm)?;",
            "struct SvmEntryRelatch {",
            "static W17_MODEL_DROP",
        ] {
            assert!(vm.contains(lit), "sibling healed literal missing: {lit}");
        }
    }

    /// The disclosed integrator edits are exactly what landed: the
    /// F-VR-1 ledger row carries the corr lane's assignee cell plus
    /// the stamped MERGED status (F-VR-2/3/4 stamped by
    /// corr-w25-vcpu-pending-relatch, F-VR-5/6/7 stamped MERGED by
    /// the later corr-w25-vcpu-lifecycle-order at tip); the audit
    /// doc's corrective addendum closes F-VR-1; the six stray
    /// `+`-prefixed diff remnants present at the merge are gone at
    /// tip (the disclosed janitorial pass).
    #[test]
    fn integrator_edits_disclosed() {
        let ledger = read_anchor(LEDGER);
        for (id, lane) in [
            ("F-VR-1", "corr-w25-vmx-rip-order"),
            ("F-VR-2", "corr-w25-vcpu-pending-relatch"),
            ("F-VR-3", "corr-w25-vcpu-pending-relatch"),
            ("F-VR-4", "corr-w25-vcpu-pending-relatch"),
            ("F-VR-5", "corr-w25-vcpu-lifecycle-order"),
            ("F-VR-6", "corr-w25-vcpu-lifecycle-order"),
            ("F-VR-7", "corr-w25-vcpu-lifecycle-order"),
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
            doc.contains("## Corrective addendum (corr-w25-vmx-rip-order)")
                && doc.contains("| F-VR-1 | CLOSED |"),
            "audit doc lost the corrective addendum or the CLOSED row"
        );
        // Six stray `+`-prefixed diff remnants were present in the
        // doc AT the merge (the lane's own paste artifact); the
        // integrator's later janitorial pass stripped them -- zero
        // remain at tip.
        let at_merge = at_rev(CORR_MERGE, AUDIT_DOC);
        assert_eq!(
            at_merge.lines().filter(|l| l.starts_with('+')).count(),
            6,
            "stray + remnant census at merge drifted"
        );
        assert_eq!(
            doc.lines().filter(|l| l.starts_with('+')).count(),
            0,
            "stray + remnants survive at tip"
        );
    }

    /// Census honesty: every disclosed census literal re-measures
    /// exactly AT the merge commit -- TRACK-U `| ` rows 1,229,
    /// lib.rs `pub mod ` decls 1,443, defect-site census 1,466,
    /// kernel/src newline loc 174,034 / dir_loc 174,035 / u31
    /// unsafe recipe 834, the audit pin's lexical SCOPE 2,322, and
    /// the R0_14 fused cells (arch 21,661 / top-level 8,290 /
    /// total 174,035).
    #[test]
    fn census_honest_at_merge() {
        let rows = at_rev(CORR_MERGE, TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_229, "merge-time TRACK-U row census disagrees");
        let decls = at_rev(CORR_MERGE, LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_443, "merge-time decl census disagrees");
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
        assert_eq!(sites, 1_466, "merge-time defect-site census disagrees");
        // kernel/src loc at merge via a per-file `git show` walk.
        let mut nl = 0usize;
        let mut dl = 0usize;
        let mut uns = 0usize;
        let files = git(&["ls-tree", "-r", "--name-only", CORR_MERGE, "kernel/src"]);
        for f in files.lines().filter(|f| f.ends_with(".rs")) {
            let body = git(&["show", &format!("{CORR_MERGE}:{f}")]);
            nl += body.matches('\n').count();
            dl += wc_loc(&body);
            uns += body.matches("unsafe {").count()
                + body.matches("unsafe fn").count()
                + body.matches("unsafe impl").count();
        }
        assert_eq!(nl, 174_034, "merge-time newline loc census disagrees");
        assert_eq!(dl, 174_035, "merge-time dir_loc census disagrees");
        assert_eq!(uns, 834, "merge-time u31 unsafe recipe disagrees");
        // The audit pin's lexical SCOPE cell re-measures at merge.
        assert_eq!(
            scope_loc_at(CORR_MERGE),
            2_322,
            "merge-time lexical SCOPE census disagrees"
        );
        // The R0_14 fused cells at merge.
        let r0 = at_rev(CORR_MERGE, R0_14);
        for needle in ["**21,661**", "**174,035**", "**8,290**"] {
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
    /// delta attributes to a documented merge -- space-doors
    /// `8f4e9c906` (cap/space.rs), lifecycle `0e082167d`
    /// (cap/space.rs + vm.rs + vm/guest_apic_runtime.rs). The
    /// janitorial tip commit `775edf04b` and the lsr-rev1 merge
    /// `73d924531` are records-only for kernel/src. The heal files
    /// (vmx.rs/vmxrun.rs) are byte-identical merge->tip.
    #[test]
    fn merge_to_tip_window_disclosed() {
        for sha in [SPACE_DOORS_MERGE, LIFECYCLE_MERGE] {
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
            vec![SPACE_RS, VM_RS, GAPIC_RT_RS],
            "merge->tip kernel/src delta outside the disclosed set"
        );
        for f in [VMX_RS, VMXRUN_RS] {
            assert!(
                git_out(&["diff", "--quiet", CORR_MERGE, MERGED_TIP, "--", f]).0,
                "{f} not byte-identical merge->tip"
            );
        }
        // The disclosed attribution is honest: the space-doors
        // merge touches cap/space.rs only; the lifecycle merge
        // touches cap/space.rs + vm.rs + guest_apic_runtime.rs; the
        // lsr-rev1 merge is records-only for kernel/src.
        let sd = git(&[
            "diff",
            "--name-only",
            &format!("{SPACE_DOORS_MERGE}^1"),
            SPACE_DOORS_MERGE,
            "--",
            "kernel/src/",
        ]);
        assert_eq!(
            sd.lines().collect::<Vec<_>>(),
            vec![SPACE_RS],
            "space-doors merge touched an undisclosed kernel file: {sd}"
        );
        let lc = git(&[
            "diff",
            "--name-only",
            &format!("{LIFECYCLE_MERGE}^1"),
            LIFECYCLE_MERGE,
            "--",
            "kernel/src/",
        ]);
        let mut lc_files: Vec<&str> = lc.lines().collect();
        lc_files.sort();
        assert_eq!(
            lc_files,
            vec![SPACE_RS, VM_RS, GAPIC_RT_RS],
            "lifecycle merge touched an undisclosed kernel file: {lc}"
        );
        let lsr = git(&[
            "diff",
            "--name-only",
            &format!("{MERGED_TIP}^1"),
            MERGED_TIP,
            "--",
            "kernel/src/",
        ]);
        assert!(
            lsr.trim().is_empty(),
            "lsr-rev1 merge touched kernel/src: {lsr}"
        );
    }

    /// Census cells are LIVE values at this lane's head: TRACK-U
    /// `| ` rows and lib.rs `pub mod ` decls each gain exactly +1
    /// from this lane's records; the defect-site census gains this
    /// pin's own occurrences; kernel/src loc is unchanged
    /// (record-only).
    #[test]
    fn census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 1_249, /* Re-aim (merge-corr-w25-io-irte): +1 row */ /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 row */ /* Re-aim (merge-w25-audit-sched): 1_246 -> 1_247 */
            /* Re-aim (merge-rev-corr-u31-rev1): 1_245 -> 1_246 */ /* Re-aim (merge-w25-audit-iommu): 1_244 -> 1_245 */ /* Re-aim (merge-w25-audit-loader): 1_243 -> 1_244 */ /* Re-aim (merge-corr-w25-u31-rev1): 1_242 -> 1_243 */ /* Re-aim (merge-rev-corr-lsr-rev1): 1_241 -> 1_242 */ /* Re-aim (merge-rev-corr-space-doors): 1_240 -> 1_241 */ /* Re-aim (merge-rev-corr-pmm-freedoc): 1_239 -> 1_240 */ /* Re-aim (merge-rev-corr-vmx-rip-order): 1_238 -> 1_239 (own END row) */
            "TRACK-U row census drifted -- expected +1 rev-corr row over base 1_237"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls, 1_463, /* Re-aim (merge-corr-w25-io-irte): +1 decl */ /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 decl */ /* Re-aim (merge-w25-audit-sched): 1_460 -> 1_461 */
            /* Re-aim (merge-rev-corr-u31-rev1): 1_459 -> 1_460 */ /* Re-aim (merge-w25-audit-iommu): 1_458 -> 1_459 */ /* Re-aim (merge-w25-audit-loader): 1_457 -> 1_458 */ /* Re-aim (merge-corr-w25-u31-rev1): 1_456 -> 1_457 */ /* Re-aim (merge-rev-corr-lsr-rev1): 1_455 -> 1_456 */ /* Re-aim (merge-rev-corr-space-doors): 1_454 -> 1_455 */ /* Re-aim (merge-rev-corr-pmm-freedoc): 1_453 -> 1_454 */ /* Re-aim (merge-rev-corr-vmx-rip-order): 1_452 -> 1_453 (own END decl) */
            "lib.rs decl census drifted -- expected +1 rev-corr decl over base 1_450"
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
            "six `fn defect_` occurrences in this file: the defect-flips \
             fn name + the git-grep census needle + the sites-loop needle \
             + the self-count needle + the defect_n_u31rev1 fn name + this \
             assert's message literal"
        );
        assert_eq!(
            sites,
            1_563 + mine,
            /* Re-aim (merge-w25-audit-sched): base 1_549 -> 1_563 (+14) */ /* Re-aim (merge-rev-corr-u31-rev1): base 1_540 -> 1_549 (+9) */ /* Re-aim (merge-w25-audit-iommu): base 1_533 -> 1_540 (+7) */ /* Re-aim (merge-w25-audit-loader): base 1_526 -> 1_533 (+7) */ /* Re-aim (merge-rev-corr-lsr-rev1): base 1_518 -> 1_526 (+8) */ /* Re-aim (merge-rev-corr-space-doors): base 1_511 -> 1_518 (+7) */ /* Re-aim (merge-rev-corr-pmm-freedoc): base 1_506 -> 1_511 (+5 r_rev_corr_pmm_freedoc pin occurrences) */ /* Re-aim (merge-rev-corr-vmx-rip-order): base 1_497 -> 1_506 (+9 r_rev_corr_vcpu_lifecycle_order pin occurrences) */
            "defect-site census drifted"
        );
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(loc, 174_942, /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ "kernel/src loc census drifted");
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
    /// negations + review doc + ledger section + F-U31-REV-1 finding
    /// row + sidecar + evidence dir; every authored surface
    /// US-ASCII.
    #[test]
    fn rev_corr_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_corr_vmx_rip_order;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-corr-vmx-rip-order |"),
            "ROWS admit missing"
        );
        // Sorted MODS seat: r_rev_corr_vcpu_pending_relatch <
        // r_rev_corr_vmx_rip_order < r_rev_corr_vmx_ws.
        let mine = line_idx(&lib, "\"r_rev_corr_vmx_rip_order\"");
        let prev = line_idx(&lib, "\"r_rev_corr_vcpu_pending_relatch\"");
        let next = line_idx(&lib, "\"r_rev_corr_vmx_ws\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the corr row.
        let corr_row = line_idx(&lib, "\"| corr-w25-vmx-rip-order |\"");
        let my_row = line_idx(&lib, "\"| rev-corr-vmx-rip-order |\"");
        assert_eq!(
            my_row,
            corr_row + 1,
            "rev-corr row not pair-adjacent to the corr row"
        );
        assert!(
            lib.contains("pub mod r_rev_corr_vmx_rip_order;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_corr_vmx_rip_order;" || successor_admits(last_decl),
            "rev-corr decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-corr-vmx-rip-order |") || successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-vmx-rip-order/**/*.{log,txt}",
            "!kernel/logs/rev-corr-vmx-rip-order/**/*.log",
            "!kernel/logs/rev-corr-vmx-rip-order/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-vmx-rip-order.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let findings = read_anchor(LEDGER);
        assert!(
            findings.contains("### rev-corr-vmx-rip-order findings"),
            "ledger section missing"
        );
        // One finding minted: F-U31-REV-1 (n), OPEN under a fix
        // lane's assignee.
        let section_at = pos(&findings, "### rev-corr-vmx-rip-order findings");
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
            "section must carry exactly the F-U31-REV-1 row"
        );
        assert!(
            f_rows[0].contains("F-U31-REV-1")
                && (/* Re-aim (merge-corr-w25-u31-rev1): assignee+status evolve in place */(f_rows[0].contains("fix lane pending") && f_rows[0].ends_with("| OPEN |"))
                    || (f_rows[0].contains("corr-w25-u31-rev1")
                        && (f_rows[0].ends_with("| OPEN |") || f_rows[0].ends_with("| MERGED |")))),
            "F-U31-REV-1 row malformed: {}",
            f_rows[0]
        );
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("VERDICT:") && doc.contains("SOUND"));
        for id in [
            "F-VR-1",
            "F-VR-2",
            "F-VR-3",
            "F-VR-4",
            "F-VR-5",
            "F-VR-6",
            "F-VR-7",
            "F-U31-REV-1",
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
        for line in lib.lines().filter(|l| {
            l.contains("r_rev_corr_vmx_rip_order") || l.contains("rev-corr-vmx-rip-order")
        }) {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in lib.rs");
        }
        for line in tracker
            .lines()
            .filter(|l| l.contains("rev-corr-vmx-rip-order"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in TRACK-U");
        }
        for line in findings
            .lines()
            .filter(|l| l.contains("rev-corr-vmx-rip-order"))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in ledger");
        }
    }

    /// EXPECTED-RED defect pin for F-U31-REV-1 (n): the u31 census
    /// tuple's loc cell reads `174_753` but the live newline-byte
    /// recipe measures the current kernel/src total -- the
    /// corr-w25-vcpu-lifecycle-order merge grew kernel/src +51
    /// (cap/space.rs +19, vm.rs +26, guest_apic_runtime.rs +6) and
    /// neither the merge nor its janitorial re-aim pass touched
    /// r_u31.rs -- the first miss in an unbroken five-merge re-aim
    /// chain (space-doors / vmx-rip-order / ipc-pairing /
    /// pmm-freedoc / pending-relatch each re-aimed the cell).
    /// Healed state asserted here: the tuple's pinned loc cell
    /// equals the live recipe.
    #[test]
    fn defect_n_u31rev1_u31_loc_cell_stale() {
        let u31 = read_anchor(U31_PIN);
        let tuple = &u31[pos(&u31, "(files, loc, unsafe_n, asm_n)")..];
        let after = &tuple[pos(tuple, "250,") + 4..];
        let loc_txt: String = after
            .chars()
            .take(600)
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|&c| c.is_ascii_digit() || c == '_')
            .collect();
        let pinned: usize = loc_txt.replace('_', "").parse().expect("u31 loc cell");
        let live = nl_loc(&repo_root().join("kernel/src"));
        assert_eq!(
            pinned, live,
            "u31 tuple loc cell is stale ({pinned} vs live {live}) -- \
             re-aim missed by the lifecycle merge"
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

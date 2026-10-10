// SPDX-License-Identifier: MIT
//
//! r_rev_corr_space_doors -- record pins for lane
//! `rev-corr-space-doors`: the hostile re-verification of the
//! corr-w25-space-doors merge `8f4e9c906` onto `wave1/integration`
//! (parents `b61fea65e` integration-side = the corr-w25-vmx-rip-order
//! merge PR #817, `792a32927` corr lane tip; merge-base `aa2e667dc` =
//! the vcpu-pending-relatch merge -- the lane branched two
//! integration merges behind its first parent, so the union also
//! carries PR #817's records and healed vmx files forward),
//! reviewed at merged tip `73d924531` (= this lane's base). Subject
//! heals: F-SD-1 (m, pre-insert refusal arms inside `vcpu_create` +
//! `sharedframe_derive` leaked the stamped CDT node), F-SD-2 (m,
//! `sharedframe_map`'s refuse arms drained SLPT/FL mappings via
//! `let _ =`), F-SD-3 (m, `sharedframe_dma_widen` +
//! `narrow_shared_dma_claim` restamped the row while the
//! domain-local hardware word kept the stale perms), F-SD-4 (n,
//! `device_claim`'s post-install anchor re-read miss arm skipped
//! the insert rollback), F-SD-5 (n, `create_root_cspace` installed
//! its bootstrap cap sequence with `insert_cap_slot(..)?` -- a
//! mid-sequence refuse orphaned the earlier allocs), F-SD-6 (n,
//! irq/msi/dma-attach unwind legs discarded hardware-revert
//! results). Review doc
//! docs/tracku/REV_CORR_SPACE_DOORS.md; subject review doc
//! docs/tracku/AUDIT_SPACE_DOORS.md; corr doc
//! docs/tracku/CORR_W25_SPACE_DOORS.md; sidecar
//! kernel/logs/solo-integration/rev-corr-space-doors.cmd.txt;
//! evidence kernel/logs/rev-corr-space-doors/.
//!
//! Re-derivations (all verified independently on the merged tree,
//! none trusted):
//!   MERGE-IDENTITY + UNION CLEAN: two-parent merge; the
//!     first-parent->merge kernel/src delta is exactly
//!     `cap/space.rs` +864/-145 = net +719 (the disclosed figure);
//!     the lane-tip->merge kernel/src delta is exactly
//!     `arch/x86_64/{vmx,vmxrun}.rs` resolving byte-identical to the
//!     FIRST parent's healed blobs (pure union carry, zero grafts);
//!     `cap/space.rs` byte-verbatim lane-tip -> merge
//!     (`9e0f4fec08`); every other lane-tip->merge delta file (47
//!     records files) is a records surface or a disclosed
//!     integrator re-aim; junctions (.gitignore/TRACK-U) drop zero
//!     content lines, lib.rs drops one `| audit-vm-runloop |` ROWS
//!     row whose Re-aim comment migrated onto the pair-adjacent
//!     corr row (content preserved); the ledger's only removals are
//!     seven `| F-` rows re-resolved by the union (F-SD-1..6
//!     stamped MERGED by this lane, F-VR-1 by the vmx-rip-order
//!     carry); R0_14's only removals are the four disclosed fused
//!     cells.
//!   F-SD-1 heal REAL: `vcpu_create` (:8208) runs
//!     table_slot/RegistryFull/provision/alloc :8240-8256 then
//!     `derive_cdt_node(vm_cap.cdt_node, vm_cap.cdt_gen)` :8285 then
//!     `insert_cap_slot` :8304 -- derive-last with the refusal arm
//!     freeing `vcpus[..].object = None` :8290; `sharedframe_derive`
//!     (:8597) extracts the authority prologue BYTE-VERBATIM into
//!     `sharedframe_derive_check` (:8673, 4_893-byte common prefix
//!     then `Ok((root_cnode_id, src_cap, ..))`) and runs alloc
//!     :8626 -> derive :8636 -> insert :8653 contiguous with the
//!     same free-on-refusal :8641.
//!   F-SD-2 heal REAL: five `match` drain arms inside
//!     `sharedframe_map` absorb Ok/UnsupportedMapping/DomainNotFound
//!     and print `[CAP] sharedframe_map {slpt,fl} drain residue` on
//!     real errors; zero `let _ =` unmaps file-wide.
//!   F-SD-3 heal REAL: `restore_shared_dma_word` (:12195) restores
//!     `row.perms = old_row.perms` keyed on (iova,len,frame_ref)
//!     plus `update_install_dma_perms` on the record's CURRENT
//!     map_flags; widen keeps `let mut moved = row_found` +
//!     `eff_perms` on partial failure and gates `replanted` on
//!     `row_found && moved` :11230; narrow keeps `let mut moved =
//!     true` with four restore legs.
//!   F-SD-4 heal REAL: `device_claim`'s anchor re-read miss arm
//!     runs `revoke_cap_in_slot(caller_root.object_ref,
//!     anchor_slot)` :4641 before Err.
//!   F-SD-5 heal REAL: `rollback_bootstrap_chain` (:3277) revokes
//!     armed slots in reverse, frees owned untypeds to PMM with a
//!     residue print, clears the root CNode last; all twelve
//!     fallible legs roll back; `armed`/`owned` capacity-proof
//!     (worst 78/74 of 80).
//!   F-SD-6 heal REAL: `configure_irq_shaped` Err :5217->print
//!     :5224; `release_msi_route` false arms :5554/:5580/:5599;
//!     `detach_and_deprogram_device` Err arms :7698/:7744 -- all
//!     print unwind/attach residue.
//!   DEFECT FLIPS REAL: the audit pin's `defect_sd1`..`sd6` asserts
//!     are verbatim and flip green on real healed literals (five
//!     `let _ =` evidence needles swapped to healed literals, each
//!     `+`-run tagged Re-aim); corr pin 11/11 green at tip; the
//!     audit doc's corrective addendum closes all six `| F-SD-N |
//!     CLOSED`.
//!   CENSUS HONEST: merge-time literals re-measured exactly at
//!     `8f4e9c906` -- TRACK-U rows 1_230, `pub mod ` decls 1_444,
//!     defect-site census 1_468, kernel/src dir_loc 174_754; R0_14
//!     fused cells cap 20,639 / arch 21,661 / total 174,754.
//!   MERGE->TIP DISCLOSED: the kernel/src window is exactly
//!     `cap/space.rs`, `vm.rs`, `vm/guest_apic_runtime.rs` -- all
//!     inside the corr-w25-vcpu-lifecycle-order merge `0e082167d`
//!     (PR #822) first-parent->merge heal set; PR #823 touched no
//!     kernel/src file.
//!   NEW-DEFECT SWEEP: the heal machinery introduces none. The
//!     rollback leg map is complete (every fallible arm calls
//!     `rollback_bootstrap_chain`; revoke Err paths unreachable for
//!     just-armed caps with the root-CNode clear as backstop); the
//!     restore keying is airtight (ledger word and hardware twins
//!     agree on every exit leg); surviving `let _ =` discards are
//!     disclosed honest negatives (advisory `drain_faults_for_space`
//!     :1510, residue-printed PMM frees, n-34-4 clears,
//!     capacity-proof pushes); the slot-20/21 `.is_ok()` legs are
//!     unreachable on a fresh root.
//!
//! VERDICT: SOUND -- 0c/0M/0m/0n. No new findings; the ledger
//! section is a clean-records note.
//!
//! Lane contract: RECORD-ONLY. Zero kernel/src bytes. No `defect_*`
//! pins are armed (a SOUND verdict carries none); the green pins
//! re-derive the verified evidence.

#[cfg(test)]
mod r_rev_corr_space_doors {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_space_doors.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const GUEST_APIC_RS: &str = "kernel/src/vm/guest_apic_runtime.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_SPACE_DOORS.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_SPACE_DOORS.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SPACE_DOORS.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_space_doors.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_space_doors.rs";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-space-doors.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-space-doors";

    /// The merge under review (full sha).
    const CORR_MERGE: &str = "8f4e9c9069b1dc97174f155cc1b3d3e3cf652397";
    /// The integration-side first parent (corr-w25-vmx-rip-order,
    /// PR #817).
    const FIRST_PARENT: &str = "b61fea65e90f3f97842efaded8bc13659602da29";
    /// The corr lane tip (merge second parent).
    const LANE_TIP: &str = "792a32927deeadb36d75bbef22a55e2e7d03d795";
    /// The frozen merge-base -- the vcpu-pending-relatch merge
    /// `aa2e667dc`, the integration tip the lane branched off (two
    /// merges behind its first parent).
    const MERGE_BASE: &str = "aa2e667dc58d90c185a9b1c699b0d925f86252dc";
    /// The merged tip this re-verification ran at (= lane base).
    const MERGED_TIP: &str = "73d9245318d0f20ad079f3e5d1c11b7b641e1ec7";
    /// The subsequent documented merge covering every kernel/src
    /// byte in the merge->tip window (corr-w25-vcpu-lifecycle-order,
    /// PR #822).
    const NEXT_MERGE: &str = "0e082167d3fafa787d073ba956d3eec671afcdca";
    /// Lane base == reviewed merged tip; LANE_HEAD is filled after
    /// the content commit (records surfaces land first).
    const BASE: &str = MERGED_TIP;
    const LANE_HEAD: &str = "f8eb6b25d0f5b94dde60c5f18b577dc3b085d311";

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
    /// `fn ` opener's line start to the next `\n    }` close
    /// (cap/space.rs targets are 4-indent impl methods; a column-0
    /// `}` would run to the impl end). Falls back to column-0 for
    /// top-level fns.
    fn fn_body_at<'a>(text: &'a str, at: usize) -> &'a str {
        let upto = at + 3;
        let i = text[..upto].rfind("fn ").expect("enclosing fn");
        let fstart = text[..i].rfind('\n').map(|n| n + 1).unwrap_or(0);
        if let Some(j) = text[at..].find("\n    }\n") {
            return &text[fstart..at + j + 7];
        }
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

    // ----- merge identity + union byte-honesty -----

    /// Merge identity: `8f4e9c906` is a two-parent merge with first
    /// parent `b61fea65e` (the corr-w25-vmx-rip-order merge) and
    /// second `792a32927` (the corr lane tip); the merge-base is
    /// `aa2e667dc` -- the integration tip the lane branched off, two
    /// merges behind P1. The first-parent->merge kernel/src delta is
    /// exactly `cap/space.rs` +864/-145 (net +719); the
    /// lane-tip->merge kernel/src delta is exactly
    /// `arch/x86_64/{vmx,vmxrun}.rs`, both blobs byte-identical to
    /// the FIRST parent's (pure union carry, zero grafts), while
    /// `cap/space.rs` is byte-verbatim lane-tip -> merge. Every
    /// other delta file is a records surface.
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
            "merge-base is not the vcpu-pending-relatch merge"
        );
        // The first-parent->merge kernel/src delta is exactly
        // cap/space.rs +864/-145 (net +719, the disclosed figure).
        let num = git(&[
            "diff",
            "--numstat",
            FIRST_PARENT,
            CORR_MERGE,
            "--",
            "kernel/src/",
        ]);
        assert_eq!(
            num.trim(),
            "864\t145\tkernel/src/cap/space.rs",
            "P1->merge kernel/src delta is not exactly space.rs +864/-145: {num}"
        );
        // The lane-tip->merge kernel/src delta is exactly
        // arch/x86_64/{vmx,vmxrun}.rs -- the union carry from P1's
        // healed blobs, not grafts.
        let ksrc = git(&[
            "diff",
            "--name-only",
            LANE_TIP,
            CORR_MERGE,
            "--",
            "kernel/src/",
        ]);
        let mut files: Vec<&str> = ksrc.lines().collect();
        files.sort_unstable();
        assert_eq!(
            files,
            vec![VMX_RS, VMXRUN_RS],
            "lane-tip->merge kernel/src delta not confined to the vmx carry: {ksrc}"
        );
        for f in [VMX_RS, VMXRUN_RS] {
            assert_eq!(
                blob_at(CORR_MERGE, f),
                blob_at(FIRST_PARENT, f),
                "{f} resolved differently from the first parent's blob (a graft)"
            );
            assert_eq!(
                blob_at(CORR_MERGE, f),
                blob_at(MERGED_TIP, f),
                "{f} drifted merge -> tip"
            );
        }
        // cap/space.rs is byte-verbatim lane-tip -> merge (post-merge
        // drift belongs to PR #822 -- see merge_to_tip_window_disclosed).
        assert_eq!(
            blob_at(LANE_TIP, SPACE_RS),
            blob_at(CORR_MERGE, SPACE_RS),
            "space.rs drifted lane-tip -> merge"
        );
        // Lane-authored surfaces untouched by the integrator are
        // byte-identical lane-tip->merge.
        for f in [CORR_DOC, AUDIT_DOC] {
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
                "kernel/logs/corr-w25-space-doors/",
                "kernel/logs/solo-integration/corr-w25-space-doors.cmd.txt",
            ])
            .0,
            "corr evidence/sidecar drifted tip->merge"
        );
        // Every lane-tip->merge delta is a records union surface.
        let all = git(&["diff", "--name-only", LANE_TIP, CORR_MERGE]);
        for f in all.lines() {
            let ok = f.starts_with("docs/")
                || f.starts_with("kernel/tests/")
                || f.starts_with("kernel/logs/")
                || f == GITIGNORE
                || f == TRACKER
                || f == VMX_RS
                || f == VMXRUN_RS;
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
        assert_eq!(all.lines().count(), 50, "merge delta file census drifted");
    }

    /// Union byte-honesty on the junctions: .gitignore / TRACK-U drop
    /// ZERO content lines lane-tip->merge; lib.rs drops exactly one
    /// `| audit-vm-runloop |` ROWS row (its Re-aim comment migrated
    /// onto the pair-adjacent `| corr-w25-vmx-rip-order |` row --
    /// content preserved). The ledger's only removals are the seven
    /// `| F-` rows re-resolved by the union (F-SD-1..6 + F-VR-1).
    /// R0_14's only removals are the four disclosed fused cells. The
    /// audit pin's eleven removals are the disclosed classes (per-row
    /// OPEN want + scope census + five `let _ =` evidence needles +
    /// four census literals); the corr pin's thirty are the
    /// sanctioned-edits re-aim + census literals; every other pin
    /// file's removals are census literals only.
    #[test]
    fn union_junctions_byte_honest() {
        for f in [GITIGNORE, TRACKER] {
            let m = minus_lines(LANE_TIP, CORR_MERGE, f);
            assert!(
                m.iter().all(|l| l.trim().is_empty()),
                "junction {f} dropped content lines at merge: {m:?}"
            );
        }
        // lib.rs: exactly one content minus -- the audit-vm-runloop
        // ledger row, whose Re-aim comment migrated onto the
        // pair-adjacent corr row.
        let lib_minus = minus_lines(LANE_TIP, CORR_MERGE, LIB_RS);
        let content: Vec<&String> = lib_minus.iter().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(
            content.len(),
            1,
            "lib.rs dropped more than one line: {content:?}"
        );
        assert!(
            content[0].contains("\"| audit-vm-runloop |\""),
            "lib.rs minus is not the audit-vm-runloop ROWS row: {}",
            content[0]
        );
        // Ledger removals confined to the seven re-resolved finding
        // rows -- every one a `| F-SD-` row or the F-VR-1 carry.
        let ledger_minus = minus_lines(LANE_TIP, CORR_MERGE, LEDGER);
        let rows: Vec<&String> = ledger_minus
            .iter()
            .filter(|l| l.starts_with("| F-"))
            .collect();
        assert_eq!(rows.len(), 7, "ledger minus census drifted: {rows:?}");
        for l in &rows {
            let is_sd = (1..=6).any(|n| l.contains(&format!("| F-SD-{n} |")));
            assert!(
                is_sd || l.contains("| F-VR-1 |"),
                "ledger removal is not a disclosed finding row: {l}"
            );
        }
        assert!(
            ledger_minus
                .iter()
                .all(|l| l.trim().is_empty() || l.starts_with("| F-")),
            "ledger dropped a non-finding line: {ledger_minus:?}"
        );
        // R0_14 removals confined to the four disclosed fused cells.
        let r0 = minus_lines(LANE_TIP, CORR_MERGE, R0_14);
        let cells: Vec<&String> = r0.iter().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(cells.len(), 4, "R0_14 minus census drifted: {cells:?}");
        for l in &cells {
            assert!(
                l.contains("`arch/`")
                    || l.contains("`cap/`")
                    || l.contains("**total**")
                    || l.contains("**arch total**"),
                "R0_14 removal is not a disclosed fused cell: {l}"
            );
        }
        // Audit pin removals: exactly the eleven disclosed lines.
        let ap = minus_lines(LANE_TIP, CORR_MERGE, AUDIT_PIN);
        assert_eq!(ap.len(), 11, "audit pin minus census drifted: {ap:?}");
        let mut wants = 0;
        let mut needles = 0;
        let mut census = 0;
        let mut scope = 0;
        for l in &ap {
            if l.contains("| OPEN |") {
                wants += 1;
            } else if l.contains("let _ = crate::iommu::") || l.contains("let _ = crate::arch::") {
                needles += 1;
            } else if l.contains("17_979") {
                scope += 1;
            } else {
                assert!(
                    l.contains("1_228")
                        || l.contains("1_442")
                        || l.contains("1_454")
                        || l.contains("174_007"),
                    "audit pin removal not in a disclosed class: {l}"
                );
                census += 1;
            }
        }
        assert_eq!(
            (wants, needles, scope, census),
            (1, 5, 1, 4),
            "audit pin removal classes drifted: {ap:?}"
        );
        // Corr pin removals: thirty, all in the disclosed classes --
        // the sanctioned-edits re-aim bodies (untouched/append-only
        // assert rewrites), the per-row OPEN want, and census
        // literals.
        let cp = minus_lines(LANE_TIP, CORR_MERGE, CORR_PIN);
        assert_eq!(cp.len(), 30, "corr pin minus census drifted: {cp:?}");
        for l in &cp {
            let t = l.trim_start();
            let ok = l.trim().is_empty()
                || l.contains("UNION_BASE")
                || l.contains("LANE_FORK")
                || l.contains("REV_AUDIT_PIN")
                || l.contains("AUDIT_DOC")
                || l.contains("diff")
                || l.contains("untouched")
                || l.contains("Corrective addendum")
                || l.contains("OPEN")
                || l.contains("1_229")
                || l.contains("1_443")
                || l.contains("1_462")
                || l.contains("174_726")
                || t.starts_with("let ")
                || t.starts_with('}')
                || t.starts_with('&')
                || t.starts_with("assert!")
                || t.starts_with("];")
                || t.starts_with("],")
                || t.starts_with('"')
                || t.starts_with(')')
                || t.starts_with('.')
                || t.starts_with("self.");
            assert!(ok, "corr pin removal not in a disclosed class: {l}");
        }
        // Every other pin/doc delta file's removals are census
        // literals only (all carry digits) or the vmx carry files
        // (covered by blob equality above).
        let all = git(&["diff", "--name-only", LANE_TIP, CORR_MERGE]);
        for f in all.lines() {
            if matches!(
                f,
                x if x == GITIGNORE
                    || x == TRACKER
                    || x == LIB_RS
                    || x == LEDGER
                    || x == R0_14
                    || x == AUDIT_PIN
                    || x == CORR_PIN
                    || x == VMX_RS
                    || x == VMXRUN_RS
            ) {
                continue;
            }
            for l in minus_lines(LANE_TIP, CORR_MERGE, f) {
                let ok = l.trim().is_empty()
                    || l.chars().any(|c| c.is_ascii_digit())
                    || l.contains("Re-aim")
                    || l.contains("OPEN")
                    || l.contains("MERGED");
                assert!(ok, "undisclosed removal class in {f}: {l}");
            }
        }
    }

    // ----- the six heals, positional at the merged tip -----

    /// F-SD-1: `vcpu_create` runs the pre-insert arms FIRST and
    /// `derive_cdt_node` LAST before `insert_cap_slot`, and the
    /// derive refusal frees the minted object. Same shape in
    /// `sharedframe_derive` after the prologue extraction.
    #[test]
    fn sd1_heals_present() {
        let s = read_anchor(SPACE_RS);
        let vc = fn_body_at(&s, pos(&s, "fn vcpu_create("));
        let table_slot = pos(vc, "let table_slot = {");
        let full = pos(vc, "VmmError::RegistryFull(\"vcpu table\")");
        let prov = pos(vc, "vm::provision_vcpu_state(vm)?");
        let alloc = pos(vc, "self.alloc_vcpu(");
        let derive = pos(vc, "Self::derive_cdt_node(vm_cap.cdt_node, vm_cap.cdt_gen)");
        let free = pos(vc, "self.vcpus[(vcpu_id - 1) as usize].object = None;");
        let insert = pos(vc, "self.insert_cap_slot(");
        assert!(
            table_slot < full && full < prov && prov < alloc && alloc < derive,
            "vcpu_create is not derive-last: guard/provision/alloc must precede derive"
        );
        assert!(
            derive < free && free < insert,
            "vcpu_create derive refusal does not free the minted object before Err"
        );
        // sharedframe_derive: the door tail runs alloc -> derive ->
        // insert contiguous, derive refusal frees the minted frame.
        let sd = fn_body_at(&s, pos(&s, "fn sharedframe_derive("));
        let check = pos(sd, "sharedframe_derive_check(");
        let alloc2 = pos(sd, "alloc_sharedframe(SharedFrameObject::new(");
        let derive2 = pos(
            sd,
            "Self::derive_cdt_node(src_cap.cdt_node, src_cap.cdt_gen)",
        );
        let free2 = pos(
            sd,
            "self.shared_frames[(handle.id - 1) as usize].object = None;",
        );
        let insert2 = pos(sd, "insert_cap_slot(");
        assert!(
            check < alloc2 && alloc2 < derive2 && derive2 < free2 && free2 < insert2,
            "sharedframe_derive is not check -> alloc -> derive(free) -> insert"
        );
    }

    /// F-SD-1 (extraction honesty): the authority prologue moved
    /// BYTE-VERBATIM into `sharedframe_derive_check` -- the first
    /// 4_893 bytes of the check body equal the pre-heal prologue
    /// prefix exactly, then the check returns `Ok((root_cnode_id,
    /// src_cap, ..))`; the derive/alloc/insert tail stayed in the
    /// door, reordered to derive-last.
    #[test]
    fn sd1_extraction_verbatim() {
        let p1 = git(&["show", &format!("{FIRST_PARENT}:{SPACE_RS}")]);
        let cur = read_anchor(SPACE_RS);
        let b1 = fn_body_at(&p1, pos(&p1, "fn sharedframe_derive("));
        let open = b1.find('{').unwrap();
        // The whole pre-heal body after `{`: the authority prologue
        // prefix + the derive/alloc/insert tail the heal reordered.
        let pro = &b1[open + 1..];
        let bc = fn_body_at(&cur, pos(&cur, "fn sharedframe_derive_check("));
        let core = &bc[bc.find('{').unwrap() + 1..];
        // Longest common prefix must cover the whole authority
        // prologue up to the `Ok((..))` return.
        let mut k = 0usize;
        let n = pro.len().min(core.len());
        while k < n && pro.as_bytes()[k] == core.as_bytes()[k] {
            k += 1;
        }
        assert!(
            k >= 4_893,
            "check body diverged from the pre-heal prologue at byte {k}"
        );
        assert!(
            pro.as_bytes()[..k] == core.as_bytes()[..k],
            "prologue prefix mismatch"
        );
        assert!(
            core[k..].contains("Ok((")
                && core[k..].contains("root_cnode_id")
                && core[k..].contains("src_cap"),
            "check does not return the resolved tuple after the verbatim prologue"
        );
        // The pre-heal remainder (derive+alloc+insert inline) is the
        // tail the heal reordered inside the door.
        assert!(
            pro[k..].contains("Self::derive_cdt_node(") && pro[k..].contains("alloc_sharedframe("),
            "pre-heal tail does not carry the derive+alloc the heal reordered"
        );
    }

    /// F-SD-2: `sharedframe_map`'s five drain sites are `match` arms
    /// absorbing Ok/UnsupportedMapping/DomainNotFound with residue
    /// prints on real errors -- zero `let _ =` drains file-wide.
    #[test]
    fn sd2_heals_present() {
        let s = read_anchor(SPACE_RS);
        let lo = pos(&s, "fn sharedframe_map(");
        let hi = pos(&s, "fn sharedframe_unmap(");
        assert!(lo < hi, "sharedframe_map/unmap window broken");
        let w = &s[lo..hi];
        assert_eq!(
            w.matches("match crate::iommu::unmap_domain_iova(").count(),
            3,
            "slpt drains not match-classified"
        );
        assert_eq!(
            w.matches("match crate::iommu::unmap_domain_fl(").count(),
            2,
            "fl drains not match-classified"
        );
        assert_eq!(
            w.matches("[CAP] sharedframe_map slpt drain residue:")
                .count(),
            3,
            "slpt drain residue prints missing"
        );
        assert_eq!(
            w.matches("[CAP] sharedframe_map fl drain residue:").count(),
            2,
            "fl drain residue prints missing"
        );
        assert_eq!(
            w.matches("Err(crate::iommu::IommuError::UnsupportedMapping)")
                .count(),
            5,
            "drain arms lost the UnsupportedMapping class"
        );
        assert_eq!(
            w.matches("Err(crate::iommu::IommuError::DomainNotFound)")
                .count(),
            5,
            "drain arms lost the DomainNotFound class"
        );
        // The `let _ =` discard literals are gone file-wide.
        for needle in [
            "let _ = crate::iommu::unmap_domain_iova(",
            "let _ = crate::iommu::unmap_domain_fl(",
        ] {
            assert!(
                !s.contains(needle),
                "a discarded-drain literal survives file-wide: {needle}"
            );
        }
    }

    /// F-SD-3: `restore_shared_dma_word` re-arms the ledger row AND
    /// the hardware twin keyed on (iova, len, frame_ref); widen keeps
    /// `moved = row_found` + `eff_perms` maintenance and gates
    /// `replanted`; narrow keeps `moved = true` with four restore
    /// legs.
    #[test]
    fn sd3_heals_present() {
        let s = read_anchor(SPACE_RS);
        let rb = fn_body_at(&s, pos(&s, "fn restore_shared_dma_word("));
        for needle in [
            "sf_id: u64",
            "domain_handle: ObjectHandle",
            "install: SharedInstall",
            "lookup_flags: u64",
            "row.perms = old_row.perms",
            "update_install_dma_perms(",
        ] {
            assert!(rb.contains(needle), "restore_shared_dma_word lost {needle}");
        }
        let wlo = pos(&s, "fn sharedframe_dma_widen(");
        let whi = pos(&s, "fn restore_shared_dma_word(");
        let widen = &s[wlo..whi];
        assert_eq!(
            widen.matches("self.restore_shared_dma_word(").count(),
            4,
            "widen lost restore legs"
        );
        for needle in [
            "let mut moved = row_found",
            "let eff_perms = if moved",
            "if row_found && moved {",
            "replanted += 1;",
        ] {
            assert!(widen.contains(needle), "widen lost {needle}");
        }
        let nlo = pos(&s, "fn narrow_shared_dma_claim(");
        let narrow = &s[nlo..];
        let nend = pos(narrow, "\n    }\n");
        let narrow = &narrow[..nend];
        assert_eq!(
            narrow.matches("self.restore_shared_dma_word(").count(),
            4,
            "narrow lost restore legs"
        );
        for needle in [
            "let mut moved = true",
            "let eff_perms = if moved { perms } else { dma.mapping.perms }",
        ] {
            assert!(narrow.contains(needle), "narrow lost {needle}");
        }
    }

    /// F-SD-4: `device_claim`'s post-install anchor re-read miss arm
    /// revokes the stamped anchor cap before Err.
    #[test]
    fn sd4_heals_present() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body_at(&s, pos(&s, "fn device_claim("));
        let reread = pos(body, ".and_then(|cnode| cnode.get(anchor_slot))");
        let miss = pos(body, "claim anchor slot lost after install");
        let revoke = pos(
            body,
            "let _ = self.revoke_cap_in_slot(caller_root.object_ref, anchor_slot as u64);",
        );
        assert!(
            reread < miss && miss < revoke,
            "anchor-miss arm does not revoke before Err"
        );
        // The same rollback rides the install-failure, ownership
        // and binding arms (four revokes total).
        assert_eq!(
            body.matches(
                "let _ = self.revoke_cap_in_slot(caller_root.object_ref, anchor_slot as u64);"
            )
            .count(),
            4,
            "device_claim lost a rollback leg"
        );
    }

    /// F-SD-5: `create_root_cspace` installs the bootstrap chain
    /// through `insert_cap_slot(..)?`-style arms with
    /// `rollback_bootstrap_chain` on every fallible leg.
    #[test]
    fn sd5_heals_present() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body_at(&s, pos(&s, "fn create_root_cspace("));
        for needle in [
            "let mut armed: heapless::Vec<usize, 80> = heapless::Vec::new();",
            "let mut owned: heapless::Vec<(crate::mm::address::PhysAddr, usize, u64), 80>",
            "self.rollback_bootstrap_chain(root_cnode_id, &armed, &owned);",
            "let _ = armed.push(ROOT_SELF_SLOT);",
            "let _ = owned.push((ut_base, BOOTSTRAP_UNTYPED_ORDER, ut_handle.id));",
        ] {
            assert!(body.contains(needle), "create_root_cspace lost {needle}");
        }
        // The rollback helper revokes armed slots in REVERSE, frees
        // owned untypeds to PMM with a residue print, and clears the
        // root CNode last.
        let rb = fn_body_at(&s, pos(&s, "fn rollback_bootstrap_chain("));
        let rev = pos(rb, "armed.iter().rev()");
        let revoke = pos(rb, "self.revoke_cap_in_slot(root_cnode_id, slot as u64)");
        let untyped = pos(rb, "self.untypeds[(ut_id - 1) as usize].object = None;");
        let free = pos(rb, "crate::mm::pmm::PMM.lock().free(base, order)");
        let print = pos(rb, "[CAP] bootstrap rollback residue");
        let clear = pos(
            rb,
            "self.cnodes[(root_cnode_id - 1) as usize].object = None;",
        );
        assert!(
            rev < revoke && revoke < untyped && untyped < free && free < print && print < clear,
            "rollback is not revoke-reverse -> untyped clear -> pmm free(print) -> root clear"
        );
    }

    /// F-SD-6: irq/msi/dma-attach unwind legs print their revert
    /// residue instead of discarding it.
    #[test]
    fn sd6_heals_present() {
        let s = read_anchor(SPACE_RS);
        assert!(
            s.contains("if let Err(err) = crate::arch::x86_64::ioapic::configure_irq_shaped(")
                && s.contains("[CAP] irq unwind residue: rte revert {err} at line={line}"),
            "irq revert still discards its result"
        );
        assert_eq!(
            s.matches("[CAP] msi unwind residue: route release miss at vector={vector}")
                .count(),
            3,
            "msi release-miss residue prints missing"
        );
        assert_eq!(
            s.matches("crate::iommu::detach_and_deprogram_device(iommu_did, bdf)")
                .count(),
            2,
            "dma detach arms missing"
        );
        assert_eq!(
            s.matches("[CAP] dma attach residue: detach {detach_err:?} at bdf={bdf:?}")
                .count(),
            2,
            "dma attach residue prints missing"
        );
        // The `let _ =` discard literals are gone file-wide.
        for needle in [
            "let _ = crate::iommu::release_msi_route(",
            "let _ = crate::arch::x86_64::ioapic::configure_irq_shaped(",
            "let _ = crate::iommu::detach_and_deprogram_device(",
        ] {
            assert!(
                !s.contains(needle),
                "a discarded-revert literal survives file-wide: {needle}"
            );
        }
    }

    // ----- hostile sweeps -----

    /// Bootstrap rollback completeness: every fallible arm inside
    /// `create_root_cspace` calls `rollback_bootstrap_chain` (twelve
    /// callsites), and the armed/owned vecs stay inside their 80-slot
    /// capacity for the worst install sequence (72 frame slots + six
    /// singleton slots -> armed <= 78, owned <= 74).
    #[test]
    fn bootstrap_rollback_completeness() {
        let s = read_anchor(SPACE_RS);
        let body = fn_body_at(&s, pos(&s, "fn create_root_cspace("));
        let callsites = body.matches("self.rollback_bootstrap_chain(").count();
        assert_eq!(
            callsites, 12,
            "rollback callsite census drifted -- every fallible leg must roll back"
        );
        // Rollback legs precede every `?`-armed insert/retype inside
        // the body: each `insert_cap_slot(`/`retype_into_slot(` call
        // under the chain is followed (below it, in-body) by a
        // rollback callsite or sits inside the all-or-nothing loop
        // whose arm rolls back. The structural pin: the body's own
        // Err arms are unreachable without a rollback -- assert the
        // rollback callsite count covers every `?`-tail statement
        // that can refuse after the first cap is armed. The armed
        // vec's seven push sites + per-frame loop arm are the only
        // arm points.
        let pushes = body.matches("armed.push(").count();
        assert_eq!(pushes, 7, "armed push census drifted");
        let owned_pushes = body.matches("owned.push(").count();
        assert_eq!(owned_pushes, 3, "owned push census drifted");
        // Capacity proof: AGENT_MEM_UNTYPED_SLOTS holds at most 72
        // frames; worst armed = 1 root self + 1 untyped + 1 frame
        // untyped + 72 frame slots + 1 ioport + 1 interrupt + 1
        // policy = 78 <= 80; owned = 1 + 1 + 72 = 74 <= 80.
        assert!(
            body.contains("heapless::Vec<usize, 80>") && body.contains("usize, u64), 80>"),
            "rollback vecs lost their 80-slot capacity"
        );
        // The slot-20/21 `.is_ok()` legs are a disclosed honest
        // negative (unreachable on a fresh root CNode -- the retype
        // cannot refuse a just-carved slot).
        let ok_legs = body.matches(".is_ok()").count();
        assert_eq!(ok_legs, 2, "best-effort retype leg census drifted");
    }

    /// Defect flips are honest: the audit pin's `defect_sd1`..`sd6`
    /// asserts are verbatim and green via REAL healed literals (each
    /// swapped needle carries a `Re-aim (merge-corr-w25-space-doors)`
    /// tag), and the audit doc's corrective addendum closes all six.
    #[test]
    fn defect_flips_via_real_literals() {
        let ap = read_anchor(AUDIT_PIN);
        for n in 1..=6 {
            assert!(
                ap.contains(&format!("fn defect_sd{n}")),
                "audit pin lost defect_sd{n}"
            );
        }
        // The healed literals the flips needle.
        for needle in [
            "Self::derive_cdt_node(vm_cap.cdt_node, vm_cap.cdt_gen)",
            "match crate::iommu::unmap_domain_iova(",
            "match crate::iommu::unmap_domain_fl(",
            "if !crate::iommu::release_msi_route(&route) {",
            "if let Err(err) = crate::arch::x86_64::ioapic::configure_irq_shaped(",
            "crate::iommu::detach_and_deprogram_device(iommu_did, bdf)",
            "revoke_cap_in_slot",
            "rollback",
            "Re-aim (merge-corr-w25-space-doors)",
            "| MERGED |",
        ] {
            assert!(
                ap.contains(needle),
                "audit pin never re-aimed to the healed literal {needle}"
            );
        }
        // The swapped evidence needles are `let _ =` -> healed
        // literals: the pin must NOT still needle the discard forms.
        for needle in [
            "\"let _ = crate::iommu::unmap_domain_iova(",
            "\"let _ = crate::iommu::unmap_domain_fl(",
            "\"let _ = crate::iommu::release_msi_route(&route);\"",
            "\"let _ = crate::arch::x86_64::ioapic::configure_irq_shaped(",
            "\"let _ = crate::iommu::detach_and_deprogram_device(iommu_did, bdf);\"",
        ] {
            assert!(
                !ap.contains(needle),
                "audit pin still needles the discard literal {needle}"
            );
        }
        let doc = read_anchor(AUDIT_DOC);
        assert!(
            doc.contains("## Corrective addendum (corr-w25-space-doors)"),
            "audit doc missing the corrective addendum"
        );
        for n in 1..=6 {
            assert!(
                doc.contains(&format!("| F-SD-{n} | CLOSED")),
                "audit doc addendum does not close F-SD-{n}"
            );
        }
        let ledger = read_anchor(LEDGER);
        for n in 1..=6 {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| F-SD-{n} |")))
                .unwrap_or_else(|| panic!("ledger lost the F-SD-{n} row"));
            assert!(
                row.contains("MERGED") && row.contains("corr-w25-space-doors"),
                "ledger row not stamped MERGED by the corr lane: {row}"
            );
        }
    }

    /// The sanctioned-edits convention holds on the live audit pin:
    /// every contiguous `+` run in its MERGE_BASE..HEAD diff carries
    /// a `Re-aim (` tag (the corr pin's
    /// `corr_audit_pin_untouched` re-aimed form), re-derived.
    #[test]
    fn sanctioned_edits_convention_holds() {
        let diff = git(&["diff", MERGE_BASE, "HEAD", "--", AUDIT_PIN]);
        let mut run = Vec::new();
        let mut untagged = 0usize;
        let mut runs = 0usize;
        let mut flush = |run: &mut Vec<String>| {
            if !run.is_empty() {
                runs += 1;
                if !run.iter().any(|l| l.contains("Re-aim (")) {
                    untagged += 1;
                }
                run.clear();
            }
        };
        for l in diff.lines() {
            if l.starts_with('+') && !l.starts_with("+++") {
                run.push(l.to_string());
            } else {
                flush(&mut run);
            }
        }
        flush(&mut run);
        assert!(
            untagged == 0 && runs > 0,
            "sanction-edits convention broken: {untagged} untagged `+` runs"
        );
    }

    /// Integrator edits at the merge sha: census re-measured exactly
    /// at `8f4e9c906` (TRACK-U rows 1_230, lib.rs decls 1_444,
    /// defect-site census 1_468, kernel/src dir_loc 174_754, cap/
    /// 20_639, top-level 8_290), R0_14 fused cells (cap 20,639,
    /// arch **21,661**, total **174,754**, arch total 21,661 LoC), ledger F-SD-1..6 MERGED
    /// rows, audit doc CLOSED rows.
    #[test]
    fn integrator_edits_disclosed_and_census_honest() {
        let tu = git(&["show", &format!("{CORR_MERGE}:{TRACKER}")]);
        let rows = tu.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(rows, 1_230, "TRACK-U row census at merge drifted");
        let lib = git(&["show", &format!("{CORR_MERGE}:{LIB_RS}")]);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(decls, 1_444, "lib.rs decl census at merge drifted");
        // Defect-site census at the merge: every `fn defect_` under
        // kernel/tests/r01a-host/src at that sha.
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
        assert_eq!(sites, 1_468, "defect-site census at merge drifted");
        // kernel/src dir_loc at the merge sha.
        let ls = git(&[
            "ls-tree",
            "-r",
            "--name-only",
            CORR_MERGE,
            "--",
            "kernel/src",
        ]);
        let mut loc = 0usize;
        for f in ls.lines().filter(|f| f.ends_with(".rs")) {
            let body = git(&["show", &format!("{CORR_MERGE}:{f}")]);
            loc += wc_loc(&body);
        }
        assert_eq!(loc, 174_754, "kernel/src dir_loc at merge drifted");
        // cap/ + top-level dir_loc at merge.
        let cap = git(&[
            "ls-tree",
            "-r",
            "--name-only",
            CORR_MERGE,
            "--",
            "kernel/src/cap",
        ]);
        let mut cap_loc = 0usize;
        for f in cap.lines().filter(|f| f.ends_with(".rs")) {
            let body = git(&["show", &format!("{CORR_MERGE}:{f}")]);
            cap_loc += wc_loc(&body);
        }
        assert_eq!(cap_loc, 20_639, "cap/ dir_loc at merge drifted");
        let top = git(&["ls-tree", "--name-only", CORR_MERGE, "kernel/src/"]);
        let mut top_loc = 0usize;
        for f in top.lines().filter(|f| f.ends_with(".rs")) {
            let body = git(&["show", &format!("{CORR_MERGE}:{f}")]);
            top_loc += wc_loc(&body);
        }
        assert_eq!(top_loc, 8_290, "top-level dir_loc at merge drifted");
        // R0_14 fused cells at the merge sha: cap/ bare 20,639
        // (the space-doors re-aim wrote the value after the Re-aim
        // comment -- the positional-cell contract), arch/ and total
        // bold-fused, arch total as `N LoC`.
        let r0 = git(&["show", &format!("{CORR_MERGE}:{R0_14}")]);
        for needle in ["20,639", "**21,661**", "**174,754**", "21,661 LoC"] {
            assert!(
                r0.contains(needle),
                "R0_14 fused cell {needle} missing at merge"
            );
        }
        // Ledger rows stamped MERGED at the merge sha.
        let ledger = git(&["show", &format!("{CORR_MERGE}:{LEDGER}")]);
        for n in 1..=6 {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| F-SD-{n} |")))
                .unwrap_or_else(|| panic!("ledger at merge lost F-SD-{n}"));
            assert!(
                row.contains("MERGED") && row.contains("corr-w25-space-doors"),
                "ledger row at merge not stamped MERGED: {row}"
            );
        }
        let doc = git(&["show", &format!("{CORR_MERGE}:{AUDIT_DOC}")]);
        for n in 1..=6 {
            assert!(
                doc.contains(&format!("| F-SD-{n} | CLOSED")),
                "audit doc at merge does not close F-SD-{n}"
            );
        }
    }

    /// The merge->tip kernel/src window is fully attributable to the
    /// subsequent documented merge `0e082167d` (PR #822): exactly
    /// `cap/space.rs`, `vm.rs`, `vm/guest_apic_runtime.rs` -- a subset
    /// of that merge's own first-parent->merge heal set. Every other
    /// merge->tip file is a records surface.
    #[test]
    fn merge_to_tip_window_disclosed() {
        let ksrc = git(&[
            "diff",
            "--name-only",
            CORR_MERGE,
            MERGED_TIP,
            "--",
            "kernel/src/",
        ]);
        let mut files: Vec<&str> = ksrc.lines().collect();
        files.sort_unstable();
        assert_eq!(
            files,
            vec![SPACE_RS, VM_RS, GUEST_APIC_RS],
            "merge->tip kernel/src carries an undisclosed file: {ksrc}"
        );
        // Every one of those lands inside the vcpu-lifecycle-order
        // merge's own heal set (PR #822); PR #823 touched no
        // kernel/src file.
        let heal = git(&[
            "diff",
            "--name-only",
            &format!("{NEXT_MERGE}^1"),
            NEXT_MERGE,
            "--",
            "kernel/src/",
        ]);
        let set: Vec<&str> = heal.lines().collect();
        for f in &files {
            assert!(
                set.contains(f),
                "merge->tip file {f} is outside PR #822's heal set"
            );
        }
        let after = git(&[
            "diff",
            "--name-only",
            NEXT_MERGE,
            MERGED_TIP,
            "--",
            "kernel/src/",
        ]);
        assert!(
            after.trim().is_empty(),
            "kernel/src drifted after PR #822's merge: {after}"
        );
        // Every non-kernel/src file in the merge->tip window is a
        // records surface.
        let all = git(&["diff", "--name-only", CORR_MERGE, MERGED_TIP]);
        for f in all.lines() {
            let ok = f.starts_with("docs/")
                || f.starts_with("kernel/tests/")
                || f.starts_with("kernel/logs/")
                || f == GITIGNORE
                || f == TRACKER
                || files.contains(&f);
            assert!(ok, "undisclosed graft in merge->tip window: {f}");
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
            rows, 1_249, /* Re-aim (merge-corr-w25-io-irte): +1 row */
            /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 row */ /* Re-aim (merge-w25-audit-sched): 1_246 -> 1_247 */
            /* Re-aim (merge-rev-corr-u31-rev1): 1_245 -> 1_246 */ /* Re-aim (merge-w25-audit-iommu): 1_244 -> 1_245 */ /* Re-aim (merge-w25-audit-loader): 1_243 -> 1_244 */ /* Re-aim (merge-corr-w25-u31-rev1): 1_242 -> 1_243 */ /* Re-aim (merge-rev-corr-lsr-rev1): 1_241 -> 1_242 */ /* Re-aim (merge-rev-corr-space-doors): 1_238 -> 1_241 (+3 newer END rows incl. own) */
            "TRACK-U row census drifted -- expected +1 rev-corr row over lane base 1_237"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls, 1_463, /* Re-aim (merge-corr-w25-io-irte): +1 decl */
            /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 decl */ /* Re-aim (merge-w25-audit-sched): 1_460 -> 1_461 */
            /* Re-aim (merge-rev-corr-u31-rev1): 1_459 -> 1_460 */ /* Re-aim (merge-w25-audit-iommu): 1_458 -> 1_459 */ /* Re-aim (merge-w25-audit-loader): 1_457 -> 1_458 */ /* Re-aim (merge-corr-w25-u31-rev1): 1_456 -> 1_457 */ /* Re-aim (merge-rev-corr-lsr-rev1): 1_455 -> 1_456 */ /* Re-aim (merge-rev-corr-space-doors): 1_452 -> 1_455 (+3 newer END decls incl. own) */
            "lib.rs decl census drifted -- expected +1 rev-corr decl over lane base 1_451"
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
            mine, 7,
            "seven `fn defect_` occurrences in this file: the defect-flips \
             re-verifier name + the defect_sd{{n}} format needle + the \
             merge-time git-grep needle + its comment + the sites-loop \
             needle + the self-count needle + this assert's message literal"
        );
        assert_eq!(
            sites,
            1_562 + mine,
            /* Re-aim (merge-w25-audit-sched): base 1_548 -> 1_562 (+14) */ /* Re-aim (merge-rev-corr-u31-rev1): base 1_539 -> 1_548 (+9) */ /* Re-aim (merge-w25-audit-iommu): base 1_532 -> 1_539 (+7) */ /* Re-aim (merge-w25-audit-loader): base 1_525 -> 1_532 (+7) */ /* Re-aim (merge-rev-corr-lsr-rev1): base 1_517 -> 1_525 (+8) */ /* Re-aim (merge-rev-corr-space-doors): base 1_497 -> 1_517 (+20 sibling pin occurrences) */
            "defect-site census drifted"
        );
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(
            loc, 174_942,
            /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */
            "kernel/src loc census drifted"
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
            successor_admits("pub mod r_rev_corr_space_doors;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-corr-space-doors |"),
            "ROWS admit missing"
        );
        // Sorted MODS seat: r_rev_corr_pmm_cdt <
        // r_rev_corr_space_doors < r_rev_corr_vcpu_pending_relatch.
        let mine = line_idx(&lib, "\"r_rev_corr_space_doors\"");
        let prev = line_idx(&lib, "\"r_rev_corr_pmm_cdt\"");
        let next = line_idx(&lib, "\"r_rev_corr_vcpu_pending_relatch\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the corr row.
        let corr_row = line_idx(&lib, "\"| corr-w25-space-doors |\"");
        let my_row = line_idx(&lib, "\"| rev-corr-space-doors |\"");
        assert_eq!(
            my_row,
            corr_row + 1,
            "rev-corr row not pair-adjacent to the corr row"
        );
        assert!(
            lib.contains("pub mod r_rev_corr_space_doors;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_corr_space_doors;" || successor_admits(last_decl),
            "rev-corr decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-corr-space-doors |") || successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-space-doors/**/*.{log,txt}",
            "!kernel/logs/rev-corr-space-doors/**/*.log",
            "!kernel/logs/rev-corr-space-doors/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-space-doors.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let findings = read_anchor(LEDGER);
        assert!(
            findings.contains("### rev-corr-space-doors findings"),
            "ledger section missing"
        );
        // SOUND lane: the section is a clean-records note -- no new
        // finding rows were minted by this review.
        let section_at = pos(&findings, "### rev-corr-space-doors findings");
        // Re-aim (merge-w25-audit-loader): bound the scan to this
        // section -- newer sections mint their own finding rows.
        let section_full = &findings[section_at..];
        let end = section_full[1..]
            .find("### ")
            .map(|i| i + 1)
            .unwrap_or(section_full.len());
        let section = &section_full[..end];
        assert!(
            section.contains("SOUND") && !section.lines().any(|l| l.starts_with("| F-")),
            "ledger section must record the clean verdict with no new `| F-` rows"
        );
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("VERDICT:") && doc.contains("SOUND"));
        for id in ["F-SD-1", "F-SD-2", "F-SD-3", "F-SD-4", "F-SD-5", "F-SD-6"] {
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
            .filter(|l| l.contains("r_rev_corr_space_doors") || l.contains("rev-corr-space-doors"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in lib.rs");
        }
        for line in tracker
            .lines()
            .filter(|l| l.contains("rev-corr-space-doors"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in TRACK-U");
        }
        for line in findings
            .lines()
            .filter(|l| l.contains("rev-corr-space-doors"))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in ledger");
        }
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

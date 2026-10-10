// SPDX-License-Identifier: MIT
//
//! r_rev_corr_vcpu_pending_relatch -- record pins for lane
//! `rev-corr-vcpu-pending-relatch`: the hostile re-verification of
//! the corr-w25-vcpu-pending-relatch merge `aa2e667dc` onto
//! `wave1/integration` (parents `48e7b79aca` integration-side,
//! `8d1e0a328` corr lane tip; merge-base `48e7b79aca` -- the first
//! parent itself, the lane branched off the integration tip
//! directly), reviewed at merged tip `038c3c489` (= this lane's
//! base). Subject heals: F-VR-2 (n, the SVM `VINTR` bookkeeping
//! swallows `Vmcb` write errors via `let _ =` -- a refused
//! set_int_vector(0)/set_int_control(0) leaves a delivered V_IRQ
//! armed for re-inject), F-VR-3 (n, the SVM arm consumes
//! init_pending/pause_pending before entry and never relatches on a
//! refused entry -- the VMX arm's F-VWS-8 shape at
//! vmxrun.rs:1179-1191), F-VR-4 (n, the ModelOnly arm consumes the
//! staged machinery then discards it through `let _ = (...)`;
//! `staged_inject_tail` never consumed). Review doc
//! docs/tracku/REV_CORR_VCPU_PENDING_RELATCH.md; subject review doc
//! docs/tracku/AUDIT_VM_RUNLOOP.md; corr doc
//! docs/tracku/CORR_W25_VCPU_PENDING_RELATCH.md; sidecar
//! kernel/logs/solo-integration/rev-corr-vcpu-pending-relatch.cmd.txt;
//! evidence kernel/logs/rev-corr-vcpu-pending-relatch/.
//!
//! Re-derivations (all verified independently on the merged tree,
//! none trusted):
//!   MERGE-IDENTITY + UNION CLEAN: two-parent merge; the
//!     lane-tip->merge kernel/src delta is EMPTY -- `vm.rs` lands
//!     byte-verbatim (P2 blob == M blob == TIP blob `79e0980acc`);
//!     the first-parent->merge kernel/src delta is exactly `vm.rs`
//!     +108/-4 = net +104. All 21 lane-tip->merge delta files are
//!     records surfaces (docs/* + kernel/tests/*); .gitignore/
//!     TRACK-U/lib.rs drop zero content lines; the ledger's only
//!     removals are the three `| F-VR-2/3/4` finding rows
//!     re-resolved by the union; the pin minus-lines are confined to
//!     the disclosed re-aim classes.
//!   F-VR-2 heal REAL: `vmcb.set_int_vector(0)`/
//!     `set_int_control(0)` map through `svm_err_to_vmm` via `?`
//!     inside the `raw_exitcode == VM_SVM_EXIT_VINTR` leg
//!     (vm.rs:3858-3859) ahead of the mid-flight kick consume;
//!     zero `let _ =` clear literals file-wide.
//!   F-VR-3 heal REAL: `struct SvmEntryRelatch` + `impl Drop`
//!     (:3602/:3608) relatches `init_pending`/`pause_pending` while
//!     armed; declared :3623 before the consumes :3634/:3722; the
//!     only disarm is `raw_exitcode != VM_SVM_EXIT_INVALID` :3819 --
//!     under INVALID every reachable leg (the :3843 early Err and
//!     the late Kick/Pause/Exception/tail returns) stays armed and
//!     relatches, the entry never ran; under a real exitcode every
//!     later `?` and return consumes honestly.
//!   F-VR-4 heal REAL: `static W17_MODEL_DROP: AtomicU64` :1576;
//!     the ModelOnly arm drains `staged_inject_tail` +
//!     `staged_inject_code`/`staged_inject_age` (:2468-2476), clears
//!     them via `ptr::write` (:2479-2484), sums every occupied slot
//!     into `let dropped` (:2486) and lands it via
//!     `W17_MODEL_DROP.fetch_add` (:2494) + bounded serial log; the
//!     `let _ = (...)` discard literal is gone file-wide; the shared
//!     pending latch is taken only under `pending_own`.
//!   DEFECT FLIPS REAL: the audit pin's `defect_vr2`/`vr3`/`vr4`
//!     asserts are verbatim (the merge's audit-pin minus-lines are
//!     the verbatim-sites evidence needles + per-row want + census
//!     cells -- all tagged Re-aim) and each needles a REAL healed
//!     literal -- flips came from the mechanism; corr pin 9/9 green
//!     at tip; `defect_vr1` flipped by the LATER corr-w25-vmx-rip-
//!     order merge `b61fea65e`; vr5/6/7 armed-red pending own lanes.
//!   CENSUS HONEST: merge-time literals re-measured exactly at
//!     `aa2e667dc` -- TRACK-U rows 1_228, `pub mod ` decls 1_442,
//!     defect-site census 1_462, kernel/src dir_loc 174_007; the
//!     disclosed R0_14 fused cells (top-level 8,290 / total
//!     174,007) re-measure exactly.
//!   MERGE->TIP DISCLOSED: every kernel/src delta is attributable to
//!     subsequent documented lanes (corr-w25-vmx-rip-order
//!     `b61fea65e`: arch/x86_64/{vmx,vmxrun}.rs; corr-w25-space-
//!     doors `8f4e9c906`: cap/space.rs); `vm.rs` is byte-identical.
//!   NEW-DEFECT SWEEP: the heal machinery introduces none. The
//!     Drop guard's leg map is sound -- every armed leg either
//!     precedes the entry or cannot prove it ran (INVALID or an
//!     ambiguous exitcode read); every disarmed leg follows a proven
//!     real exit. The guard writes only `= true` (never re-false)
//!     so no double-consume path exists within a run. The model
//!     arm's drain counts every occupied slot including the
//!     previously never-consumed tail/code/age.
//!
//! VERDICT: SOUND -- 0c/0M/0m/0n. No new findings; the ledger
//! section is a clean-records note.
//!
//! Lane contract: RECORD-ONLY. Zero kernel/src bytes. No `defect_*`
//! pins are armed (a SOUND verdict carries none); the green pins
//! re-derive the verified evidence.

#[cfg(test)]
mod r_rev_corr_vcpu_pending_relatch {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_vcpu_pending_relatch.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_VCPU_PENDING_RELATCH.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_VM_RUNLOOP.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_VCPU_PENDING_RELATCH.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_vm_runloop.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_vcpu_pending_relatch.rs";
    const LSR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_lsr_doccell.rs";
    const U31_PIN: &str = "kernel/tests/r01a-host/src/r_u31.rs";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-vcpu-pending-relatch.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-vcpu-pending-relatch";

    /// The merge under review (full sha).
    const CORR_MERGE: &str = "aa2e667dc58d90c185a9b1c699b0d925f86252dc";
    /// The integration-side first parent.
    const FIRST_PARENT: &str = "48e7b79aca0dbeec3974978f5a13b2b393089f5e";
    /// The corr lane tip (merge second parent).
    const LANE_TIP: &str = "8d1e0a3288f6c3952d692b26f89f6a39d40302e1";
    /// The frozen merge-base -- the first parent itself (the lane
    /// branched off the integration tip directly).
    const MERGE_BASE: &str = "48e7b79aca0dbeec3974978f5a13b2b393089f5e";
    /// The merged tip this re-verification ran at (= lane base).
    const MERGED_TIP: &str = "038c3c489b64c362a1adb74768ade7386989d702";
    /// The subsequent documented merges covering the merge->tip
    /// kernel/src window.
    const VMX_RIP_MERGE: &str = "b61fea65e90f3f97842efaded8bc13659602da29";
    const SPACE_DOORS_MERGE: &str = "8f4e9c9069b1dc97174f155cc1b3d3e3cf652397";
    /// Lane base == reviewed merged tip; LANE_HEAD is filled after
    /// the content commit (records surfaces land first).
    const BASE: &str = MERGED_TIP;
    const LANE_HEAD: &str = "2e8f5250afacc303d525cdf2e716e95392d816a6";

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

    /// Merge identity: `aa2e667dc` is a two-parent merge with first
    /// parent `48e7b79aca` (integration) and second `8d1e0a328` (the
    /// corr lane tip); the merge-base is the first parent itself
    /// (the lane branched off the integration tip directly). The
    /// lane-tip->merge kernel/src delta is EMPTY (`vm.rs` lands
    /// byte-verbatim); the first-parent->merge kernel/src delta is
    /// exactly `vm.rs` +108/-4; every lane-tip->merge delta file is
    /// a records surface.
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
            "merge-base is not the first parent itself"
        );
        // The lane-tip->merge kernel/src delta is EMPTY -- vm.rs
        // lands byte-verbatim (P2 blob == M blob == TIP blob).
        let ksrc = git(&[
            "diff",
            "--name-only",
            LANE_TIP,
            CORR_MERGE,
            "--",
            "kernel/src/",
        ]);
        assert!(
            ksrc.trim().is_empty(),
            "kernel/src graft in the lane-tip->merge delta: {ksrc}"
        );
        // The first-parent->merge kernel/src delta is exactly vm.rs
        // +108/-4 (net +104, the disclosed figure).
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
            "108\t4\tkernel/src/vm.rs",
            "P1->merge kernel/src delta is not exactly vm.rs +108/-4: {num}"
        );
        assert_eq!(
            blob_at(LANE_TIP, VM_RS),
            blob_at(CORR_MERGE, VM_RS),
            "vm.rs drifted lane-tip -> merge"
        );
        assert_eq!(
            blob_at(CORR_MERGE, VM_RS),
            blob_at(MERGED_TIP, VM_RS),
            "vm.rs drifted merge -> tip"
        );
        // Lane-authored surfaces untouched by the integrator are
        // byte-identical lane-tip->merge (junction unions and the
        // re-aimed pin files are handled by union_junctions_byte_honest).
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
                "kernel/logs/corr-w25-vcpu-pending-relatch/",
                "kernel/logs/solo-integration/corr-w25-vcpu-pending-relatch.cmd.txt",
            ])
            .0,
            "corr evidence/sidecar drifted tip->merge"
        );
        // Every lane-tip->merge delta is a records union surface:
        // docs or pin files (the integrator's re-aims + the three
        // re-resolved ledger rows + the two R0_14 fused cells).
        let all = git(&["diff", "--name-only", LANE_TIP, CORR_MERGE]);
        for f in all.lines() {
            let ok = f.starts_with("docs/") || f.starts_with("kernel/tests/");
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
        assert_eq!(all.lines().count(), 21, "merge delta file census drifted");
    }

    /// Union byte-honesty on the junctions: .gitignore / TRACK-U /
    /// lib.rs drop ZERO content lines lane-tip->merge (pure unions).
    /// The ledger's only removals are the three `| F-VR-2/3/4 |`
    /// finding rows re-resolved by the union; R0_14's only removals
    /// are the two disclosed fused cells (top-level + total). Pin
    /// removals are the disclosed classes only: the audit pin's
    /// eleven (per-row `| OPEN |` want + the three F-VR-2/3/4
    /// defective-evidence needles swapped to healed literals + four
    /// census literals + assert wrappers); the lsr pin's ten
    /// (census/dir_loc/R0_14 literals); fifteen live pins at three
    /// lines each (rows/decls/dir_loc census re-aims); `r_u31` one
    /// (dir_loc); the corr pin one (`| OPEN |` want -> `| MERGED |`).
    #[test]
    fn union_junctions_byte_honest() {
        for f in [GITIGNORE, TRACKER, LIB_RS] {
            let m = minus_lines(LANE_TIP, CORR_MERGE, f);
            assert!(
                m.iter().all(|l| l.trim().is_empty()),
                "junction {f} dropped content lines at merge: {m:?}"
            );
        }
        // Ledger removals confined to the three re-resolved finding
        // rows -- every one a `| F-VR-` row, ids enumerated.
        let ledger_minus = minus_lines(LANE_TIP, CORR_MERGE, LEDGER);
        let resolved = ["F-VR-2", "F-VR-3", "F-VR-4"];
        assert_eq!(
            ledger_minus.len(),
            3,
            "ledger removal census drifted: {ledger_minus:?}"
        );
        for l in &ledger_minus {
            assert!(l.starts_with("| F-"), "non-finding ledger removal: {l}");
            assert!(
                resolved.iter().any(|id| l.contains(&format!("| {id} |"))),
                "ledger removal outside the disclosed re-resolution set: {l}"
            );
            assert!(l.contains("OPEN"), "re-resolved row was not armed: {l}");
        }
        // R0_14 removals confined to the two fused cells (the
        // top-level row and the total row).
        let r0_minus = minus_lines(LANE_TIP, CORR_MERGE, R0_14);
        assert_eq!(
            r0_minus.len(),
            2,
            "R0_14 removal census drifted: {r0_minus:?}"
        );
        for l in &r0_minus {
            assert!(
                l.contains("top-level") || l.contains("**total**"),
                "R0_14 removal outside the fused cells: {l}"
            );
        }
        // The audit pin's eleven removals are the disclosed re-aim
        // classes: the per-row OPEN want, the F-VR-2/3/4
        // defective-evidence needles swapped to healed literals, the
        // four census cells, and the assert/call wrappers around them.
        let audit_minus = minus_lines(LANE_TIP, CORR_MERGE, AUDIT_PIN);
        assert_eq!(
            audit_minus.len(),
            11,
            "audit pin removals drifted: {audit_minus:?}"
        );
        for l in &audit_minus {
            assert!(
                l.contains("| OPEN |")
                    || l.contains("let _ =")
                    || l.contains("init_pending")
                    || l.contains("pause_pending")
                    || l.contains("1_227")
                    || l.contains("1_441")
                    || l.contains("1_458")
                    || l.contains("173_903")
                    || l.contains("Re-aim")
                    || l.contains("assert")
                    || l.trim() == ");",
                "audit pin removal is not a disclosed re-aim literal: {l}"
            );
        }
        // The corr pin's only removal is the per-row `| OPEN |`
        // want the integrator re-aimed to `| MERGED |`.
        let corr_minus = minus_lines(LANE_TIP, CORR_MERGE, CORR_PIN);
        assert_eq!(
            corr_minus.len(),
            1,
            "corr pin removals are not the single want re-aim: {corr_minus:?}"
        );
        assert!(
            corr_minus[0].contains("OPEN"),
            "corr pin removal is not the OPEN want: {}",
            corr_minus[0]
        );
        // The lsr pin's ten removals are census/dir_loc/R0_14
        // literals re-derived at the merge.
        let lsr_minus = minus_lines(LANE_TIP, CORR_MERGE, LSR_PIN);
        assert_eq!(
            lsr_minus.len(),
            10,
            "lsr pin removals drifted: {lsr_minus:?}"
        );
        for l in &lsr_minus {
            assert!(
                l.contains("1_227")
                    || l.contains("1_441")
                    || l.contains("1_458")
                    || l.contains("173_903")
                    || l.contains("173,903")
                    || l.contains("8,186")
                    || l.contains("Re-aim")
                    || l.contains("assert"),
                "lsr pin removal is not a disclosed census literal: {l}"
            );
        }
        // The fifteen live pins drop exactly three census lines
        // each; `r_u31` drops one dir_loc literal.
        let three_line = [
            "kernel/tests/r01a-host/src/r_audit_ipc_threads.rs",
            "kernel/tests/r01a-host/src/r_audit_space_doors.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_fix_cap_lifecycle_rev.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_fix_vmx_worldswitch_rev.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_ipc_doors.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_ipc_pairing.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_pmm_freedoc.rs",
            "kernel/tests/r01a-host/src/r_fix_w25_ipc_threads.rs",
            "kernel/tests/r01a-host/src/r_rev_audit_ipc_threads.rs",
            "kernel/tests/r01a-host/src/r_rev_corr_pmm_cdt.rs",
            "kernel/tests/r01a-host/src/r_rev_fix_cap_lifecycle.rs",
            "kernel/tests/r01a-host/src/r_rev_fix_ipc_threads.rs",
            "kernel/tests/r01a-host/src/r_rev_fix_pmm_cdt.rs",
            "kernel/tests/r01a-host/src/r_rev_fix_vmx_worldswitch.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_fix_loader_spawn.rs",
        ];
        for f in three_line {
            let m = minus_lines(LANE_TIP, CORR_MERGE, f);
            assert_eq!(m.len(), 3, "{f} removal census drifted: {m:?}");
            for l in &m {
                assert!(
                    l.contains("1_227")
                        || l.contains("1_441")
                        || l.contains("173_903")
                        || l.contains("Re-aim"),
                    "{f} removal is not a disclosed census literal: {l}"
                );
            }
        }
        let u31_minus = minus_lines(LANE_TIP, CORR_MERGE, U31_PIN);
        assert_eq!(u31_minus.len(), 1, "u31 removals drifted: {u31_minus:?}");
        assert!(
            u31_minus[0].contains("173_902"),
            "u31 removal is not the dir_loc literal: {}",
            u31_minus[0]
        );
        // The heal file: zero lane-tip->merge removals (byte-verbatim).
        assert!(
            minus_lines(LANE_TIP, CORR_MERGE, VM_RS).is_empty(),
            "vm.rs union dropped lane-side lines"
        );
    }

    // ----- F-VR-2 (n): the VINTR clears propagate VMCB write errors -----

    /// `fn svm_vcpu_run` clears the consumed V_IRQ inside the
    /// `raw_exitcode == VM_SVM_EXIT_VINTR` leg via
    /// `vmcb.set_int_vector(0).map_err(svm_err_to_vmm)?;` /
    /// `set_int_control(0)` -- the same refusal path every
    /// neighboring VMCB write uses, ahead of the mid-flight kick
    /// consume (the F-VXD-3 ordering is untouched). The defective
    /// `let _ =` clear literals have zero hits file-wide.
    #[test]
    fn vr2_vintr_clears_propagate() {
        let vm = read_anchor(VM_RS);
        assert!(
            !vm.contains("let _ = vmcb.set_int_vector(0);"),
            "F-VR-2 unhealed: swallowed set_int_vector clear survives"
        );
        assert!(
            !vm.contains("let _ = vmcb.set_int_control(0);"),
            "F-VR-2 unhealed: swallowed set_int_control clear survives"
        );
        let body = fn_body_at(&vm, vm.find("fn svm_vcpu_run(").expect("svm_vcpu_run"));
        let vintr_leg = pos(body, "if raw_exitcode == VM_SVM_EXIT_VINTR {");
        let clr_v = pos(body, "vmcb.set_int_vector(0).map_err(svm_err_to_vmm)?;");
        let clr_c = pos(body, "vmcb.set_int_control(0).map_err(svm_err_to_vmm)?;");
        let kick = pos(body, "(*vcpu).kick_pending.swap(false, Ordering::AcqRel)");
        for (name, p) in [
            ("VINTR leg", vintr_leg),
            ("vector clear", clr_v),
            ("control clear", clr_c),
            ("kick consume", kick),
        ] {
            assert_ne!(p, usize::MAX, "svm_vcpu_run lost its {name}");
        }
        assert!(
            vintr_leg < clr_v && clr_v < clr_c && clr_c < kick,
            "F-VR-2 heal misplaced: the checked clears must sit inside the \
             VINTR leg ahead of the kick consume (F-VXD-3 ordering)"
        );
    }

    // ----- F-VR-3 (n): the SvmEntryRelatch Drop guard -----

    /// `struct SvmEntryRelatch` + `impl Drop` write `init_pending =
    /// true`/`pause_pending = true` while `armed` holds; the guard is
    /// declared before the first consume and each flag is set
    /// immediately after its consume (no `?` leg between). The only
    /// disarm is `raw_exitcode != VM_SVM_EXIT_INVALID` after the
    /// entry ran. F-VWS-8 parity: the VMX arm relatches both pendings
    /// verbatim on its entry-fail leg at vmxrun.rs:1179-1191.
    #[test]
    fn vr3_svm_entry_relatch_guard() {
        let vm = read_anchor(VM_RS);
        let body = fn_body_at(&vm, vm.find("fn svm_vcpu_run(").expect("svm_vcpu_run"));
        for needle in [
            "struct SvmEntryRelatch {",
            "impl Drop for SvmEntryRelatch {",
            "if self.armed {",
            "(*self.vcpu).init_pending = true;",
            "(*self.vcpu).pause_pending = true;",
            "let mut relatch = SvmEntryRelatch {",
            "armed: true,",
            "relatch.init = true;",
            "let pause_consumed = unsafe { (*vcpu).pause_pending };",
            "relatch.pause = pause_consumed;",
        ] {
            assert!(body.contains(needle), "F-VR-3 heal lost: {needle}");
        }
        // Guard declared before the first consume; each flag lands
        // immediately after its consume's false-write.
        let decl = pos(body, "let mut relatch = SvmEntryRelatch {");
        let init_false = pos(body, "(*vcpu).init_pending = false;");
        let init_flag = pos(body, "relatch.init = true;");
        let pause_false = pos(body, "(*vcpu).pause_pending = false;");
        let pause_flag = pos(body, "relatch.pause = pause_consumed;");
        assert!(
            decl < init_false && init_false < init_flag,
            "relatch.init must record after the init consume"
        );
        assert!(
            init_flag < pause_false && pause_false < pause_flag,
            "relatch.pause must record after the pause consume"
        );
        // The only disarm follows the entry + the exitcode read.
        let entry = pos(body, "svm_vmrun_stub(");
        let exitread = pos(body, "let raw_exitcode = vmcb.read_exitcode()");
        let disarm = pos(
            body,
            "if raw_exitcode != VM_SVM_EXIT_INVALID {\n        relatch.armed = false;\n    }",
        );
        for (name, p) in [
            ("svm_vmrun_stub entry", entry),
            ("exitcode read", exitread),
            ("disarm gate", disarm),
        ] {
            assert_ne!(p, usize::MAX, "svm_vcpu_run lost its {name}");
        }
        assert!(
            decl < entry && entry < exitread && exitread < disarm,
            "the disarm must follow the entry and the exitcode read"
        );
        // The INVALID early return sits after the disarm-check --
        // the guard stays armed for it and for every late leg an
        // INVALID exitcode can still reach.
        let invalid_ret = pos(
            body,
            "if raw_exitcode == VM_SVM_EXIT_INVALID {\n            return Err(VmmError::ProbeFailed(\"svm invalid entry with guest APIC claim\"));",
        );
        let kick_ret = pos(body, "return Ok(VmExit::Kick);");
        let tail_ok = pos(body, "Ok(svm_exitcode_to_vmexit(&record))");
        for (name, p) in [
            ("INVALID early return", invalid_ret),
            ("Kick return", kick_ret),
            ("tail Ok fold", tail_ok),
        ] {
            assert_ne!(p, usize::MAX, "svm_vcpu_run lost its {name}");
        }
        assert!(
            disarm < invalid_ret && invalid_ret < kick_ret && kick_ret < tail_ok,
            "the INVALID return must sit between the disarm-check and the exit fold"
        );
        // No `let _ =` survives anywhere inside the fn body.
        assert!(
            !body.contains("let _ ="),
            "a `let _ =` discard survives inside svm_vcpu_run"
        );
        // F-VWS-8 parity: the VMX arm relatches both pendings
        // verbatim on its entry-fail leg.
        let vx = read_anchor(VMXRUN_RS);
        for needle in ["init_pending = true", "pause_pending = true"] {
            assert!(
                vx.contains(needle),
                "vmxrun lost the F-VWS-8 relatch: {needle}"
            );
        }
    }

    // ----- F-VR-4 (n): the ModelOnly arm drains into the census -----

    /// `static W17_MODEL_DROP: AtomicU64` is declared once; the
    /// ModelOnly arm inside `pub unsafe fn run` drains
    /// `staged_inject_tail` + `staged_inject_code`/`staged_inject_age`
    /// alongside the head, clears them via `ptr::write`, sums every
    /// occupied slot into `let dropped`, and lands the count via
    /// `W17_MODEL_DROP.fetch_add` + bounded serial log. The defective
    /// `let _ = (...)` discard literal is gone file-wide; the shared
    /// pending latch is taken only under `pending_own`.
    #[test]
    fn vr4_model_arm_census_drains() {
        let vm = read_anchor(VM_RS);
        assert_eq!(
            vm.matches("static W17_MODEL_DROP: AtomicU64").count(),
            1,
            "W17_MODEL_DROP census cell missing or duplicated"
        );
        assert!(
            !vm.contains("let _ = (staged_inject, staged_msr, staged_io, pending_vector);"),
            "F-VR-4 unhealed: the discard literal survives"
        );
        // `pub unsafe fn run` is an impl method -- its close sits at
        // column 4, so slice to the next `\n    }` (fn_body_at's
        // column-0 close would overrun into sibling methods).
        let a = vm.find("pub unsafe fn run(").expect("run method");
        let j = vm[a..].find("\n    }").expect("method close");
        let body = &vm[a..a + j + 6];
        for needle in [
            "VcpuBackendState::ModelOnly { .. }",
            "let (staged_tail, staged_code, staged_age) = unsafe {",
            "(*vcpu).staged_inject_tail",
            "(*vcpu).staged_inject_code = None;",
            "(*vcpu).staged_inject_age = 0;",
            "let dropped = staged_inject.is_some() as u64",
            "staged_tail.len() as u64",
            "staged_code.is_some() as u64",
            "(staged_age != 0) as u64",
            "pending_vector.is_some() as u64",
            "W17_MODEL_DROP.fetch_add(dropped, Ordering::Relaxed)",
            "[HYP] w17 model drop",
            "let pending_own = match pending_vector {",
            "if pending_own {",
            "Ok(VmExit::Halt)",
        ] {
            assert!(body.contains(needle), "F-VR-4 heal lost: {needle}");
        }
        // The drain precedes the count which precedes the census add.
        let drain = pos(body, "let (staged_tail, staged_code, staged_age)");
        let dropped = pos(body, "let dropped = staged_inject.is_some() as u64");
        let add = pos(body, "W17_MODEL_DROP.fetch_add");
        assert!(
            drain < dropped && dropped < add,
            "the drain must precede the census count"
        );
    }

    // ----- the heal machinery's own hostile sweep -----

    /// The Drop guard's leg map is sound: every leg that can return
    /// while armed either precedes the entry or cannot prove it ran
    /// (INVALID, or an ambiguous exitcode/VMCB read); every leg that
    /// follows a proven real exit is disarmed. The guard writes only
    /// `= true` (never re-false) and is the only relatch writer, so
    /// no double-consume path exists within one run.
    #[test]
    fn svm_relatch_leg_map_sound() {
        let vm = read_anchor(VM_RS);
        let body = fn_body_at(&vm, vm.find("fn svm_vcpu_run(").expect("svm_vcpu_run"));
        // Exactly one disarm site, exactly one consume site each.
        assert_eq!(
            body.matches("relatch.armed = false").count(),
            1,
            "a second disarm site exists"
        );
        assert_eq!(
            body.matches("init_pending = false").count(),
            1,
            "a second init_pending consume exists -- double-consume"
        );
        assert_eq!(
            body.matches("pause_pending = false").count(),
            1,
            "a second pause_pending consume exists -- double-consume"
        );
        // The guard writes only `= true`: the pending fields' true-
        // writes inside the fn are the Drop impl's two relatches.
        assert_eq!(
            body.matches("init_pending = true").count(),
            1,
            "an unexpected init_pending re-arm exists"
        );
        assert_eq!(
            body.matches("pause_pending = true").count(),
            1,
            "an unexpected pause_pending re-arm exists"
        );
        // Every `?`/return inside the fn is either before the disarm
        // gate (armed -- correct when the exitcode is unknowable or
        // INVALID) or after it (disarmed -- correct when the entry
        // provably ran). Assert the disarm gate precedes every return
        // site and every VMCB-write `?` after the exitcode read.
        let disarm = pos(body, "relatch.armed = false;");
        for needle in [
            "vmcb.write_u64(0xa8, 0).map_err(svm_err_to_vmm)?;",
            "vmcb.set_int_vector(0).map_err(svm_err_to_vmm)?;",
            "return Ok(VmExit::Kick);",
            "return Ok(VmExit::Pause);",
            "return Ok(VmExit::Exception {",
            "Ok(svm_exitcode_to_vmexit(&record))",
        ] {
            let p = pos(body, needle);
            assert_ne!(p, usize::MAX, "svm_vcpu_run lost {needle}");
            assert!(
                disarm < p,
                "post-entry leg sits before the disarm gate: {needle}"
            );
        }
    }

    // ----- rev-pin flips are real literals, census honest -----

    /// The audit pin's `defect_vr2`/`vr3`/`vr4` asserts stand
    /// verbatim and each needles a REAL healed literal -- the flips
    /// came from the mechanism. `defect_vr1` also stands green at
    /// tip via the LATER corr-w25-vmx-rip-order merge `b61fea65e`
    /// (the reviewed merge's armed disclosure was time-true at
    /// `aa2e667dc`); `defect_vr5`/`vr6`/`vr7` remain armed-red. The
    /// corr pin's heal re-derivations stand verbatim and the ledger
    /// rows carry this merge's MERGED stamps.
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
        for lit in [
            "let _ = vmcb.set_int_vector(0);",
            "let _ = vmcb.set_int_control(0);",
            "init_pending = true",
            "pause_pending = true",
            "let _ = (staged_inject, staged_msr, staged_io, pending_vector);",
        ] {
            assert!(audit.contains(lit), "audit pin lost its {lit} needle");
        }
        // The corr pin's re-derivations stand verbatim.
        let corr = read_anchor(CORR_PIN);
        for name in [
            "corr_vr2_vintr_clears_checked",
            "corr_vr3_svm_entry_relatch",
            "corr_vr4_model_drop_counted",
            "corr_defect_pins_verbatim",
            "review_doc_addendum",
        ] {
            assert!(
                corr.contains(&format!("fn {name}")),
                "corr pin's heal re-derivation missing: {name}"
            );
        }
        // The flip asserts needle live literals: the checked clears
        // sit inside svm_vcpu_run, the relatch writes are present,
        // the discard literal is absent (asserted by the heal tests).
        let vm = read_anchor(VM_RS);
        let body = fn_body_at(&vm, vm.find("fn svm_vcpu_run(").expect("svm_vcpu_run"));
        assert!(
            body.contains("vmcb.set_int_vector(0).map_err(svm_err_to_vmm)?;")
                && body.contains("init_pending = true")
                && body.contains("pause_pending = true"),
            "the defect flips do not needle live code"
        );
    }

    /// The disclosed integrator edits are exactly what landed: the
    /// F-VR-2/3/4 ledger rows carry the corr lane's assignee cell
    /// plus the stamped MERGED status (F-VR-1 is stamped by
    /// corr-w25-vmx-rip-order, F-VR-5/6/7 stay OPEN fix-lane-pending),
    /// the audit doc's corrective addendum closes the three rows,
    /// and the re-aimed census literals re-measure exactly AT the
    /// merge commit (rows/decls via `git show`, defect sites via
    /// `git grep`, kernel/src loc via a per-file `git show` walk of
    /// the merge tree).
    #[test]
    fn integrator_edits_disclosed_and_census_honest() {
        let ledger = read_anchor(LEDGER);
        // The F-VR-* ids are reused by an older virtio-dev family
        // (rows stamped MERGED PR #738); the audit-vm-runloop family
        // is disambiguated by its site cells (kernel/src/vm.rs et al)
        // and lane assignees.
        for id in ["F-VR-2", "F-VR-3", "F-VR-4"] {
            assert!(
                ledger.lines().any(|l| l.starts_with(&format!("| {id} |"))
                    && l.contains("corr-w25-vcpu-pending-relatch")
                    && l.contains("kernel/src/vm.rs")
                    && l.contains("MERGED")),
                "{id} row not stamped by this merge"
            );
        }
        assert!(
            ledger.lines().any(|l| l.starts_with("| F-VR-1 |")
                && l.contains("corr-w25-vmx-rip-order")
                && l.contains("MERGED")),
            "F-VR-1 row not stamped by its own lane"
        );
        // Re-aim (merge-corr-w25-vcpu-lifecycle-order): the lifecycle lane
        // landed and the integrator flipped F-VR-5/6/7 MERGED.
        for id in ["F-VR-5", "F-VR-6", "F-VR-7"] {
            assert!(
                ledger.lines().any(|l| l.starts_with(&format!("| {id} |"))
                    && l.contains("corr-w25-vcpu-lifecycle-order")
                    && l.contains("MERGED")),
                "{id} row not stamped MERGED by its corr lane"
            );
        }
        // The audit doc's corrective addendum closes the three rows.
        let audit_doc = read_anchor(AUDIT_DOC);
        assert!(
            audit_doc.contains("## Corrective addendum (corr-w25-vcpu-pending-relatch)"),
            "audit doc lost the corrective addendum"
        );
        for id in ["F-VR-2", "F-VR-3", "F-VR-4"] {
            assert!(
                audit_doc.contains(&format!("| {id} | CLOSED |")),
                "audit doc addendum missing {id} CLOSED"
            );
        }
        // Re-measure the census literals AT the merge commit.
        let track_at_merge = git(&["show", &format!("{CORR_MERGE}:{TRACKER}")]);
        let rows = track_at_merge
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_228, "merge-time TRACK-U row census disagrees");
        let lib_at_merge = git(&["show", &format!("{CORR_MERGE}:{LIB_RS}")]);
        let decls = lib_at_merge
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_442, "merge-time decl census disagrees");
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
        // dir_loc at merge: per-file wc over the merge tree's .rs
        // files under kernel/src (the lossy-decode + unterminated-tail
        // convention; test.rs's tail needs the +1 edge).
        let files = git(&["ls-tree", "-r", "--name-only", CORR_MERGE, "kernel/src"]);
        let mut loc = 0usize;
        for f in files.lines().filter(|f| f.ends_with(".rs")) {
            let body = git(&["show", &format!("{CORR_MERGE}:{f}")]);
            loc += wc_loc(&body);
        }
        assert_eq!(loc, 174_007, "merge-time kernel/src loc disagrees");
        // The disclosed R0_14 fused cells re-measure exactly at the
        // merge (top-level 8,290 / total 174,007).
        let r0_at_merge = git(&["show", &format!("{CORR_MERGE}:{R0_14}")]);
        assert!(
            r0_at_merge.contains("**8,290**") && r0_at_merge.contains("**174,007**"),
            "merge-time R0_14 fused cells drifted"
        );
        // The merge-time R0_14 top-level fused cell re-measures: the
        // kernel/src top-level .rs files' wc-loc sums to 8,290.
        let top = git(&["ls-tree", "--name-only", CORR_MERGE, "kernel/src/"]);
        let mut top_loc = 0usize;
        for f in top.lines().filter(|f| f.ends_with(".rs")) {
            let body = git(&["show", &format!("{CORR_MERGE}:{f}")]);
            top_loc += wc_loc(&body);
        }
        assert_eq!(top_loc, 8_290, "merge-time top-level fused cell disagrees");
    }

    /// The merge->tip kernel/src window is fully disclosed: every
    /// file in the delta is attributable to the subsequent documented
    /// lanes (corr-w25-vmx-rip-order `b61fea65e` healed F-VR-1 in
    /// arch/x86_64/{vmx,vmxrun}.rs; corr-w25-space-doors `8f4e9c906`
    /// healed F-SD-1..6 in cap/space.rs). `vm.rs` is byte-identical
    /// merge->tip.
    #[test]
    fn merge_to_tip_window_disclosed() {
        for sha in [VMX_RIP_MERGE, SPACE_DOORS_MERGE] {
            assert!(
                git_out(&["merge-base", "--is-ancestor", sha, "HEAD"]).0,
                "{sha} not an ancestor of HEAD"
            );
            assert!(
                git_out(&["merge-base", "--is-ancestor", CORR_MERGE, sha]).0,
                "the reviewed merge is not an ancestor of {sha}"
            );
        }
        let disclosed = [
            "kernel/src/arch/x86_64/vmx.rs",
            "kernel/src/arch/x86_64/vmxrun.rs",
            "kernel/src/cap/space.rs",
        ];
        let names = git(&[
            "diff",
            "--name-only",
            CORR_MERGE,
            MERGED_TIP,
            "--",
            "kernel/src/",
        ]);
        for f in names.lines() {
            assert!(
                disclosed.iter().any(|d| d == &f),
                "merge->tip kernel/src delta outside the disclosed set: {f}"
            );
        }
        assert!(
            git_out(&["diff", "--quiet", CORR_MERGE, MERGED_TIP, "--", VM_RS]).0,
            "vm.rs not byte-identical merge->tip"
        );
        // The disclosed attribution is honest: the vmx/space merges
        // touch their own files, not vm.rs.
        let vx_delta = git(&[
            "diff",
            "--name-only",
            &format!("{VMX_RIP_MERGE}^1"),
            VMX_RIP_MERGE,
            "--",
            "kernel/src/",
        ]);
        for f in vx_delta.lines() {
            assert!(
                f == "kernel/src/arch/x86_64/vmx.rs" || f == "kernel/src/arch/x86_64/vmxrun.rs",
                "vmx-rip-order merge touched an undisclosed kernel file: {f}"
            );
        }
        let sd_delta = git(&[
            "diff",
            "--name-only",
            &format!("{SPACE_DOORS_MERGE}^1"),
            SPACE_DOORS_MERGE,
            "--",
            "kernel/src/",
        ]);
        for f in sd_delta.lines() {
            assert_eq!(
                f, SPACE_RS,
                "space-doors merge touched an undisclosed kernel file: {f}"
            );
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
            rows, 1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */
            "TRACK-U row census drifted -- expected +1 rev-corr row over lane base 1_234"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls, 1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */
            "lib.rs decl census drifted -- expected +1 rev-corr decl over lane base 1_448"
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
             re-verifier name + the sites-loop needle + the git-grep needle \
             + the self-count needle + this assert's message literal"
        );
        assert_eq!(sites, 1_492 + mine, "defect-site census drifted");
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(
            loc,
            174_942, /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */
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
            successor_admits("pub mod r_rev_corr_vcpu_pending_relatch;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-corr-vcpu-pending-relatch |"),
            "ROWS admit missing"
        );
        // Sorted MODS seat: r_rev_corr_pmm_cdt <
        // r_rev_corr_vcpu_pending_relatch < r_rev_corr_vmx_ws.
        let mine = line_idx(&lib, "\"r_rev_corr_vcpu_pending_relatch\"");
        let prev = line_idx(&lib, "\"r_rev_corr_pmm_cdt\"");
        let next = line_idx(&lib, "\"r_rev_corr_vmx_ws\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the corr row.
        let corr_row = line_idx(&lib, "\"| corr-w25-vcpu-pending-relatch |\"");
        let my_row = line_idx(&lib, "\"| rev-corr-vcpu-pending-relatch |\"");
        assert_eq!(
            my_row,
            corr_row + 1,
            "rev-corr row not pair-adjacent to the corr row"
        );
        assert!(
            lib.contains("pub mod r_rev_corr_vcpu_pending_relatch;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_corr_vcpu_pending_relatch;" || successor_admits(last_decl),
            "rev-corr decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-corr-vcpu-pending-relatch |") || successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-vcpu-pending-relatch/**/*.{log,txt}",
            "!kernel/logs/rev-corr-vcpu-pending-relatch/**/*.log",
            "!kernel/logs/rev-corr-vcpu-pending-relatch/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-vcpu-pending-relatch.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let findings = read_anchor(LEDGER);
        assert!(
            findings.contains("### rev-corr-vcpu-pending-relatch findings"),
            "ledger section missing"
        );
        // SOUND lane: the section is a clean-records note -- no new
        // finding rows were minted by this review.
        let section_at = pos(&findings, "### rev-corr-vcpu-pending-relatch findings");
        let tail = &findings[section_at..];
        /* Re-aim (merge-corr-w25-io-irte): bound scan to own section -- newer sections mint `| F-` rows */
        let end = tail[1..].find("### ").map(|i| i + 1).unwrap_or(tail.len());
        let section = &tail[..end];
        assert!(
            section.contains("SOUND") && !section.lines().any(|l| l.starts_with("| F-")),
            "ledger section must record the clean verdict with no new `| F-` rows"
        );
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("VERDICT:") && doc.contains("SOUND"));
        for id in [
            "F-VR-1", "F-VR-2", "F-VR-3", "F-VR-4", "F-VR-5", "F-VR-6", "F-VR-7",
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
            l.contains("r_rev_corr_vcpu_pending_relatch")
                || l.contains("rev-corr-vcpu-pending-relatch")
        }) {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in lib.rs");
        }
        for line in tracker
            .lines()
            .filter(|l| l.contains("rev-corr-vcpu-pending-relatch"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in TRACK-U");
        }
        for line in findings
            .lines()
            .filter(|l| l.contains("rev-corr-vcpu-pending-relatch"))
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

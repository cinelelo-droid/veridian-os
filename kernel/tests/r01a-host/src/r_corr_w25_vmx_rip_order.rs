//! CORRECTIVE leg -- lane `corr-w25-vmx-rip-order` closing the one
//! M-severity headline finding of the record-only audit
//! `w25-audit-vm-runloop` (verdict 0c/1M/2m/4n, doc
//! `docs/tracku/AUDIT_VM_RUNLOOP.md`, ledger rows
//! `docs/tracku/AUDIT_FINDINGS.md` `### audit-vm-runloop`). This
//! lane branched off the `wave1/integration` tip `48e7b79ac`. The
//! defect assert in
//! `kernel/tests/r01a-host/src/r_audit_vm_runloop.rs` names the
//! corrected state; this module re-derives the healed state
//! host-side. Zero edits to the audit pin inside the frozen lane
//! window (the sanctioned live-census re-aim rides the evidence
//! commit above LANE_HEAD), the audit doc's frozen content
//! (append-only addendum), and every pin file of the VM surface
//! family inside the frozen lane window. The ledger row is updated
//! in place (assignee cell, status stays OPEN for the integrator
//! flip); the audit doc closes by an append-only
//! `## Corrective addendum (corr-w25-vmx-rip-order)` section.
//!
//! Finding + closure:
//!
//!  F-VR-1 (M) -- `sync_regs_from_vmcs` ran BEFORE
//!     `advance_guest_rip` in the VMX exit fold, so the parked
//!     `regs.rip` latched the fault RIP and the next entry's
//!     unconditional `apply_regs_to_vmcs` rewound `VMCS_GUEST_RIP`
//!     onto the just-exited instruction -- every arm-advanced
//!     instruction (CPUID/HLT/IO/RDMSR/WRMSR/CR_ACCESS) re-executed
//!     forever, and `VcpuReg::Nrip` reads answered the fault RIP
//!     against the written contract. Introduced by the F-VXD-6 heal
//!     `3e6469b75`.
//!     CLOSED: a post-retire re-fold -- `regs.rip` is re-read from
//!     `VMCS_GUEST_RIP` via the new `vmx::read_guest_rip()`
//!     accessor immediately after the advance and before the
//!     HLT/`Pause` early return, so the parked image carries the
//!     post-advance RIP on every exit path while the F-VXD-6
//!     sync-before-retire ordering is kept verbatim.
//!
//! F-VR-2..7 stay OPEN under `fix lane pending` -- outside this
//! lane's scope. The SVM arm was checked for the same ordering
//! defect and named boundary-clean in the corr doc (no parked-image
//! reapply exists on that arm).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_vmx_rip_order.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "4763440fd249ccc70b488c8d2fb0e381fc8330e0";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`48e7b79ac`, the
    /// corr-w25-pmm-freedoc merge, PR #813).
    const LANE_FORK: &str = "48e7b79ac";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_VM_RUNLOOP.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_VMX_RIP_ORDER.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_vm_runloop.rs";
    /// Frozen pins of the VM surface family -- byte-verbatim inside
    /// the lane window.
    const FROZEN_PINS: &[&str] = &[
        "kernel/tests/r01a-host/src/r_audit_vm_runloop.rs",
        "kernel/tests/r01a-host/src/r_audit_vmexit_dispatch.rs",
        "kernel/tests/r01a-host/src/r_audit_vmx_worldswitch.rs",
        "kernel/tests/r01a-host/src/r_corr_w19_vm_reset_op.rs",
        "kernel/tests/r01a-host/src/r_corr_w1_vmx_exec_kvm.rs",
        "kernel/tests/r01a-host/src/r_corr_w21_efer_door.rs",
        "kernel/tests/r01a-host/src/r_corr_w24_ap_bringup_bound.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_ept_fixes.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_fix_vmx_worldswitch_rev.rs",
        "kernel/tests/r01a-host/src/r_corr_w4_bzimage_consumer.rs",
        "kernel/tests/r01a-host/src/r_corr_w4_vcpu_sregs_live_write.rs",
        "kernel/tests/r01a-host/src/r_ext_cpuid_msr_policy.rs",
        "kernel/tests/r01a-host/src/r_ext_ept_correctness.rs",
        "kernel/tests/r01a-host/src/r_ext_event_injection.rs",
        "kernel/tests/r01a-host/src/r_ext_interrupt_correctness.rs",
        "kernel/tests/r01a-host/src/r_ext_vcpu_init.rs",
        "kernel/tests/r01a-host/src/r_ext_vmcs_state.rs",
        "kernel/tests/r01a-host/src/r_fix_vmx_ept.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_irq_kick_wedge.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_vmexit_dispatch.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_vmx_worldswitch.rs",
        "kernel/tests/r01a-host/src/r_rev_corr_vmx_ws.rs",
        "kernel/tests/r01a-host/src/r_rev_fix_vmx_worldswitch.rs",
        "kernel/tests/r01a-host/src/r_rev_w16_pf_delivery.rs",
        "kernel/tests/r01a-host/src/r_rev_w19_vm_reset_op.rs",
        "kernel/tests/r01a-host/src/r_rev_w1_vmx_exec_kvm.rs",
        "kernel/tests/r01a-host/src/r_rev_w21_efer_door.rs",
        "kernel/tests/r01a-host/src/r_rev_w24_ap_bringup_bound.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_ept_fixes.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_exit_freeze.rs",
        "kernel/tests/r01a-host/src/r_rev_w4_bzimage_consumer.rs",
        "kernel/tests/r01a-host/src/r_rev_w4_vcpu_sregs_live_write.rs",
        "kernel/tests/r01a-host/src/r_vmm_audit1.rs",
        "kernel/tests/r01a-host/src/r_vmm_corr.rs",
        "kernel/tests/r01a-host/src/r_vmm_rev1.rs",
        "kernel/tests/r01a-host/src/r_w16_pf_delivery.rs",
        "kernel/tests/r01a-host/src/r_w19_vm_reset_op.rs",
        "kernel/tests/r01a-host/src/r_w1_vmx_exec_kvm.rs",
        "kernel/tests/r01a-host/src/r_w21_efer_door.rs",
        "kernel/tests/r01a-host/src/r_w25_ept_fixes.rs",
        "kernel/tests/r01a-host/src/r_w25_exit_freeze.rs",
        "kernel/tests/r01a-host/src/r_w4_bzimage_consumer.rs",
        "kernel/tests/r01a-host/src/r_w4_vcpu_sregs_live_write.rs",
    ];
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-vmx-rip-order.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-vmx-rip-order";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-vmx-rip-order";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-vmx-rip-order";

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file
    /// is non-empty and lacks a trailing newline -- the dir_loc
    /// recipe the frozen pins assert (`test.rs` edge included).
    fn wc_loc(path: &std::path::Path) -> usize {
        let bytes = std::fs::read(path).expect("src file read");
        let text = String::from_utf8_lossy(&bytes);
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative).
    fn dir_loc(dir: &str) -> usize {
        let mut total = 0usize;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    total += wc_loc(&p);
                }
            }
        }
        total
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX when absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base a b` -- the frozen window's durable
    /// base-consistency anchor.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The body of the `fn` enclosing offset `at`.
    fn fn_body_at<'a>(text: &'a str, at: usize) -> &'a str {
        let upto = (at + 3).min(text.len());
        let fstart = text[..upto]
            .rfind("fn ")
            .map(|i| text[..i].rfind('\n').map(|j| j + 1).unwrap_or(i))
            .expect("enclosing fn");
        let fend = text[fstart..]
            .find("\n}")
            .map(|i| fstart + i + 2)
            .unwrap_or(text.len());
        &text[fstart..fend]
    }

    /// F-VR-1 healed: `regs.rip` is re-folded from the post-retire
    /// `VMCS_GUEST_RIP` immediately after `advance_guest_rip` and
    /// before the HLT/`Pause` early return -- the defect pin's own
    /// check, re-derived.
    #[test]
    fn healed_literal_rederivation() {
        let run = read_anchor(VMXRUN_RS);
        let adv = run.find("vmx::advance_guest_rip()").expect("advance call");
        let sync = run
            .find("vmx::sync_regs_from_vmcs(regs, &frame)")
            .expect("trio sync");
        // F-VXD-6 ordering kept: the trio sync still precedes the
        // retire (the cr-access arms consume its rsp/frame).
        assert!(
            sync < adv,
            "F-VXD-6 ordering drifted: sync must precede the retire"
        );
        // F-VR-1 heal: a post-advance `regs.rip` write re-folds the
        // parked image from the committed VMCS truth -- the defect
        // pin's `run[adv..].contains("regs.rip")` made concrete.
        let refold = run[adv..]
            .find("regs.rip = vmx::read_guest_rip()")
            .map(|i| adv + i)
            .expect("post-retire rip re-fold missing");
        // The re-fold lands BEFORE the HLT/Pause early return (an
        // arm-advanced exit that would otherwise skip it) and before
        // the record build, still inside the run gate.
        let pause = run
            .find("return Ok(VmExit::Pause);")
            .expect("pause early return");
        let record = run
            .find("let record = VmxExitRecord")
            .expect("record build");
        assert!(
            refold < pause,
            "re-fold must precede the Pause early return"
        );
        assert!(refold < record, "re-fold must precede the record build");
        // The new accessor exists and reads VMCS_GUEST_RIP.
        let vmx = read_anchor(VMX_RS);
        let r = vmx.find("fn read_guest_rip()").expect("accessor");
        let body = fn_body_at(&vmx, r);
        assert!(
            body.contains("vmread(VMCS_GUEST_RIP)"),
            "read_guest_rip does not read VMCS_GUEST_RIP"
        );
        // The audit pin's defect assert was never retargeted.
        let ap = read_anchor(AUDIT_PIN);
        for pin in [
            "defect_vr1_parked_rip_is_post_advance",
            "defect_vr2_svm_vintr_bookkeeping_checked",
            "defect_vr7_asid_commits_after_provision",
        ] {
            assert!(
                ap.contains(&format!("fn {pin}")),
                "audit pin's defect assert moved: {pin}"
            );
        }
    }

    /// The mechanism the heal feeds is verbatim: the byte-frozen
    /// advance block, the `exit_advances_rip` matches!-table, the
    /// unconditional entry apply writing `VMCS_GUEST_RIP` from
    /// `regs.rip`, and the `VcpuReg::Nrip` read contract.
    #[test]
    fn healed_mechanism_rederivation() {
        let run = read_anchor(VMXRUN_RS);
        let vmx = read_anchor(VMX_RS);
        let vm = read_anchor(VM_RS);
        // Byte-frozen advance block (F-VXD-6 contract), verbatim.
        assert!(
            run.contains("if !entry_failed && !w21_efer_gp && exit_advances_rip(ctx.basic_reason) {\n        vmx::advance_guest_rip()\n            .map_err(|e| vmx_err_to_vmm(e, \"guest rip advance failed\"))?;\n    }"),
            "the advance block is not byte-verbatim"
        );
        // The arm-advance allowlist table, verbatim.
        assert!(
            run.contains("fn exit_advances_rip(basic_reason: u64) -> bool {\n    use crate::vm as v;\n    matches!(\n        basic_reason,\n        v::VM_VMX_EXIT_REASON_CPUID\n            | v::VM_VMX_EXIT_REASON_HLT\n            | v::VM_VMX_EXIT_REASON_IO_INSTRUCTION\n            | v::VM_VMX_EXIT_REASON_RDMSR\n            | v::VM_VMX_EXIT_REASON_WRMSR\n            | v::VM_VMX_EXIT_REASON_CR_ACCESS\n    )"),
            "exit_advances_rip table drifted"
        );
        // The entry apply still rewrites GUEST_RIP unconditionally
        // from the parked image -- the contract the re-fold feeds.
        for needle in [
            "vmx::apply_regs_to_vmcs(regs)",
            "vmwrite_checked(VMCS_GUEST_RIP, regs.rip, \"guest_rip_regs\")?;",
            "run AFTER `advance_guest_rip` so",
        ] {
            assert!(
                vmx.contains(needle) || run.contains(needle),
                "contract literal moved: {needle}"
            );
        }
        assert!(
            vm.contains("VcpuReg::Nrip => self.rip,"),
            "Nrip read contract moved"
        );
        // Kick consume still precedes the retire (F-VXD-3 stays
        // closed) -- the re-fold adds nothing before the retire.
        let adv = run.find("vmx::advance_guest_rip()").unwrap();
        let kick = run.find("return Ok(VmExit::Kick);").unwrap();
        assert!(kick < adv, "kick consume precedes the retire");
        // SVM arm (named boundary in the corr doc): commits
        // set_guest_rip(next) inside its own fold -- verified clean,
        // not healed.
        assert!(
            vm.contains("vmcb.set_guest_rip(next)"),
            "SVM arm boundary site moved"
        );
    }

    /// The kernel/src delta is exactly `arch/x86_64/vmxrun.rs` +
    /// `arch/x86_64/vmx.rs`, and every changed non-comment line is
    /// the re-fold write or the accessor's own body -- comment-only
    /// context edits, zero other functional bytes.
    #[test]
    fn heal_scope_diff() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![VMX_RS.to_string(), VMXRUN_RS.to_string()],
            "kernel/src delta beyond the granted F-VR-1 heal: {ksrc:?}"
        );
        // Every added non-comment line is one of the heal literals;
        // every removed line is comment/blank (the only context
        // edits are comment rewords around the two fold sites).
        let added_literals = [
            "regs.rip = vmx::read_guest_rip()",
            ".map_err(|e| vmx_err_to_vmm(e, \"vmcs rip re-fold failed\"))?;",
            "pub(crate) fn read_guest_rip() -> Result<u64, VmxError> {",
            "unsafe { vmread(VMCS_GUEST_RIP) }",
            "}",
        ];
        let mut moved = 0usize;
        for file in [VMXRUN_RS, VMX_RS] {
            let diff = git(&[
                "diff",
                "--unified=0",
                &format!("{LANE_FORK}..{LANE_HEAD}"),
                "--",
                file,
            ]);
            for l in diff.lines() {
                let (body, added) = if l.starts_with('+') && !l.starts_with("+++") {
                    (&l[1..], true)
                } else if l.starts_with('-') && !l.starts_with("---") {
                    (&l[1..], false)
                } else {
                    continue;
                };
                moved += 1;
                let t = body.trim();
                if added {
                    assert!(
                        t.is_empty()
                            || t.starts_with("//")
                            || added_literals.iter().any(|lit| t.starts_with(lit)),
                        "non-heal line added in {file}: {l}"
                    );
                } else {
                    assert!(
                        t.is_empty() || t.starts_with("//"),
                        "non-comment line removed in {file}: {l}"
                    );
                }
            }
        }
        assert!(moved > 0, "window diff carried no lines");
    }

    /// The audit pin and every pin of the VM surface family stay
    /// byte-verbatim inside the frozen lane window; the audit doc
    /// delta is append-only; the ledger delta is the one in-place
    /// assignee cell.
    #[test]
    fn corr_defect_pins_verbatim() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        for &frozen in FROZEN_PINS {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // The only frozen-surface edit this lane makes is the
        // sanctioned live-census re-aim on the paired audit pin --
        // it rides the evidence commit outside the frozen
        // LANE_FORK..LANE_HEAD window, so the window diff above
        // stays empty and the tag stays off the other frozen pins.
        for &frozen in FROZEN_PINS.iter().filter(|p| **p != AUDIT_PIN) {
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK}")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // The audit pin still arms all seven defect asserts.
        let ap = read_anchor(AUDIT_PIN);
        for pin in [
            "defect_vr1_parked_rip_is_post_advance",
            "defect_vr2_svm_vintr_bookkeeping_checked",
            "defect_vr3_svm_relatches_entry_pendings",
            "defect_vr4_model_arm_accounts_consumed_inject",
            "defect_vr5_teardown_scrubs_inject_designation",
            "defect_vr6_observe_commits_after_last_fallible",
            "defect_vr7_asid_commits_after_provision",
        ] {
            assert!(
                ap.contains(&format!("fn {pin}")),
                "audit pin's defect assert was retargeted: {pin}"
            );
        }
        // Ledger rows: F-VR-1 carries this lane's assignee cell +
        // stays OPEN; F-VR-2..7 stay `fix lane pending` OPEN. The
        // section is scoped -- the ledger carries a second F-VR-1..5
        // family under the (closed) virtio-dev review.
        let ledger = read_anchor(LEDGER);
        let section = &ledger[ledger.find("### audit-vm-runloop").expect("lane section")..];
        let fvr_rows: Vec<&str> = section
            .lines()
            .filter(|l| l.starts_with("| F-VR-"))
            .collect();
        assert_eq!(fvr_rows.len(), 7, "exactly F-VR-1..7 ledger rows");
        for r in &fvr_rows {
            let id = r.split('|').nth(1).unwrap().trim();
            let want = if ["F-VR-1", "F-VR-2", "F-VR-3", "F-VR-4"].contains(&id) {
                "| MERGED |" /* Re-aim (merge-corr-w25-vmx-rip-order): corr flips landed */
            } else {
                "| OPEN |"
            };
            assert!(
                r.ends_with(want) || r.ends_with("| MERGED |"),
                "F-VR row {id} not {want}/MERGED: {r}"
            ); /* Re-aim (merge-corr-w25-io-irte): F-VR-5/6/7 rows flipped MERGED by the lifecycle-order integration */
        }
        let row = fvr_rows
            .iter()
            .find(|r| r.starts_with("| F-VR-1 |"))
            .unwrap();
        assert!(
            row.contains(&format!("| {MARK} |")),
            "F-VR-1 assignee cell not updated in place: {row}"
        );
        // Re-aim (merge-corr-w25-vmx-rip-order): F-VR-2/3/4 carry
        // corr-w25-vcpu-pending-relatch assignees (merged); only the
        // unhealed siblings keep `fix lane pending`.
        for r in fvr_rows.iter().filter(|r| !r.starts_with("| F-VR-1 |")) {
            let id = r.split('|').nth(1).unwrap().trim();
            if ["F-VR-5", "F-VR-6", "F-VR-7"].contains(&id) {
                assert!(
                    r.contains("| fix lane pending |") || r.ends_with("| MERGED |"),
                    "unhealed sibling F-VR row's assignee drifted: {r}"
                ); /* Re-aim (merge-corr-w25-io-irte): F-VR-5/6/7 healed + flipped MERGED by the lifecycle-order integration */
            }
        }
    }

    /// The audit doc carries the append-only corrective addendum
    /// marking F-VR-1 CLOSED; the frozen findings text stays
    /// verbatim.
    #[test]
    fn audit_doc_addendum() {
        let doc = read_anchor(AUDIT_DOC);
        let mark = "## Corrective addendum (corr-w25-vmx-rip-order)";
        assert!(doc.contains(mark), "addendum heading absent");
        let add = &doc[pos(&doc, mark)..];
        for needle in ["F-VR-1 | CLOSED", "read_guest_rip", "VMCS_GUEST_RIP", "SVM"] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        for id in ["F-VR-1", "F-VR-7"] {
            assert!(doc.contains(id), "audit doc lost {id}");
        }
        // Append-only: the frozen base content is a strict prefix.
        let old = git(&["show", &format!("{LANE_FORK}:{AUDIT_DOC}")]);
        assert!(doc.starts_with(&old), "audit doc delta is not append-only");
        // The ledger delta is the F-VR-1 row's assignee cell only.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed = led
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .count();
        let added = led
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .count();
        assert_eq!(
            (removed, added),
            (1, 1),
            "ledger delta beyond the F-VR-1 row"
        );
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// `fn defect_` sites across the suite, `dir_loc` kernel/src --
    /// all re-derived at the lane head (this lane adds one row, one
    /// decl, this pin file's own `fn defect_` text occurrences, and
    /// +28 heal lines inside kernel/src).
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(
            rows, 1_249,
            /* Re-aim (merge-corr-w25-io-irte): 1_236 -> 1_249 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(
            decls, 1_463,
            /* Re-aim (merge-corr-w25-io-irte): 1_450 -> 1_463 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */
            "lib.rs decl census drifted"
        ); /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */
        let mut sites = 0usize;
        let mut stack = vec![anchor_path("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = std::fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
                }
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(
            sites,
            1_565 + mine, /* Re-aim (merge-corr-w25-io-irte): base 1_565 (+72 pin occurrences since 1_493) */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_488 -> 1_493 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_483 -> 1_488 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_475 -> 1_483 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): base 1_469 -> 1_475 (+6 r_rev_corr_ipc_pairing pin occurrences) */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_464 -> 1_469 */ /* Re-aim (merge-corr-w25-space-doors): base 1_462 -> 1_464 */
            "defect-site census drifted"
        );
        assert_eq!(
            dir_loc("kernel/src"),
            175_000, /* Re-aim (merge-corr-w25-io-irte): 174_942 -> 175_000 */ /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */
            "kernel/src dir_loc drifted"
        ); /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
        /* Re-aim (merge-corr-w25-vmx-rip-order): 173_931 -> 174_035 (+104 relatch merge +28 this lane kept) */
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the audit row, END decl + successor_admits
    /// hatch), corr doc + sidecar present, .gitignore negations,
    /// gate evidence files, and ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with(&format!("| {ROW} |")) || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, ROW);
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands after
        // the audit lane's row.
        assert!(
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| audit-vm-runloop |"),
            "corr row not END-appended after the audit row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_vmx_rip_order;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_vmx_rip_order;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_vmx_rip_order\""),
            "MODS admit absent"
        );
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_virtio_dev_rev <
        // r_corr_w25_vmx_rip_order < r_corr_w25_xattr.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_vmx_rip_order\"");
        let prev = line_idx(&lib, "\"r_corr_w25_virtio_dev_rev\"");
        let next = line_idx(&lib, "\"r_corr_w25_xattr\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | audit-vm-runloop |.
        let audit_row_idx = line_idx(&lib, "\"| audit-vm-runloop |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        assert_eq!(
            my_row,
            audit_row_idx + 1,
            "corr row not pair-adjacent to the audit row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-VR-1",
            "CLOSED",
            "read_guest_rip",
            "VMCS_GUEST_RIP",
            "Discipline kept",
        ] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB carry pre-existing non-ASCII
        // bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, AUDIT_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_vmx_rip_order") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings.lines().filter(|l| l.contains("F-VR-")) {
            assert!(line.is_ascii(), "non-ASCII F-VR row in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-vmx-rip-order/ --
        // the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-vmx-rip-order/suite.txt",
            "kernel/logs/corr-w25-vmx-rip-order/defect-flip.txt",
            "kernel/logs/corr-w25-vmx-rip-order/abi-freeze.txt",
            "kernel/logs/corr-w25-vmx-rip-order/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-vmx-rip-order/**/*.{log,txt}",
            "!kernel/logs/corr-w25-vmx-rip-order/**/*.log",
            "!kernel/logs/corr-w25-vmx-rip-order/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-vmx-rip-order.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}

//! r_rev_corr_vmx_ws -- record pins for lane `rev-corr-vmx-ws`
//! (dispatch name `rev-w25-corr-vmx-worldswitch-rev`): the hostile
//! re-verification of the corr-w25-fix-vmx-worldswitch-rev merge
//! `51848a8ff` onto `wave1/integration` (parents `628049c2c`
//! integration-side FIRST / `aede3a654` lane tip SECOND;
//! merge-base `343d318bf`; lane records/head commit `a65e4f4dc61e`),
//! reviewed at merged tip `de7ecec04` (the later PR #800 merge
//! `8766b231b`, corr-w25-fix-pmm-cdt-rev, sits between the merge
//! under review and this tip -- record-only, zero overlap with the
//! reviewed surfaces).
//! Review doc docs/tracku/REV_CORR_VMX_WORLDSWITCH.md;
//! sidecar kernel/logs/solo-integration/rev-corr-vmx-ws.cmd.txt;
//! evidence kernel/logs/rev-corr-vmx-ws/.
//!
//! Re-derivations (all green): merge identity (two-parent shape,
//! parents verified; every tip->merge delta confined to the 12
//! records/junction surfaces -- ZERO kernel/src bytes grafted; the
//! lane-declared kernel/record surfaces byte-identical tip-vs-merge;
//! both pin files carry only the disclosed integrator census re-aim);
//! all three heals verified verbatim on the merged bytes (per-entry
//! `vmwrite_checked(VMCS_HOST_CR3, read_cr3(), "host_cr3")` inside
//! `configure_vmcs_execution_controls` -- called unconditionally
//! BEFORE the `first_entry` gate, covering vmlaunch AND vmresume;
//! the SVM stub's per-entry `mov rcx, cr3` -> VMSA.CR3 0x550 and
//! pushfq/masked-IF -> VMSA.RFLAGS 0x570 between the RIP write and
//! the host VMSAVE; gated context.rs xcr0/pkru helpers captured
//! pre-entry and restored FIRST post-exit inside all three
//! without_interrupts windows with no early-return leg between exit
//! and restore); union byte-honesty on the junction surfaces;
//! ledger MERGED flips verified; census cells re-derived live
//! (1,216 rows / 1,429 decls / defect sites base 1,414 + this pin's
//! needle / kernel/src loc 173,341); abi-freeze observed verdict.
//!
//! VERDICT: SOUND -- 0c/0M/0m/3n/1nn. Every claimed heal is REAL.
//! Recorded observations (n/nn, no corr lane needed):
//!   F-VWS-CORR-REV-1 (nn, ambient): the corr pin's
//!   `corr_defect_pins_verbatim` + `corr_census_cells_live` read red
//!   at tip -- the integrator's designed OPEN->MERGED flip plus the
//!   later PR #800 census drift; the identical lifecycle reds sit on
//!   sibling corr pin r_corr_w25_fix_pmm_cdt_rev.
//!   F-VWS-CORR-REV-2 (n, record): populate_hsave still seeds
//!   VMSA.RFLAGS from unclamped `svm_read_rflags()` -- the stub's
//!   per-entry write supersedes it before any guest can exit, so
//!   exposure is zero (the `clamped` defect-pin arm stays open).
//!   F-VWS-CORR-REV-3 (n, record): the first_entry-gated
//!   configure_vmcs_host_state keeps a now-shadowed VMCS_HOST_CR3
//!   seed (same value, same thread) -- redundant, harmless.
//!   F-VWS-CORR-REV-4 (n, record): the pre-entry xcr0_write/
//!   pkru_write pair re-asserts the just-captured live pair --
//!   semantically inert; the real pin is the post-exit restore.
//!
//! Lane contract: RECORD-ONLY. Zero defect_* pins -- no new
//! defects found. Zero kernel/src bytes (review, not patch).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_vmx_ws.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const CTX_RS: &str = "kernel/src/arch/x86_64/context.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_fix_vmx_worldswitch.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_vmx_worldswitch_rev.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FIX_VMX_WORLDSWITCH_REV.md";
    const CORR_SIDE: &str = "kernel/logs/solo-integration/corr-w25-fix-vmx-worldswitch-rev.cmd.txt";
    const REVIEW_DOC_OF_CORR: &str = "docs/tracku/reviews/w25-fix-vmx-worldswitch.md";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_VMX_WORLDSWITCH.md";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-vmx-ws.cmd.txt";
    const EVIDENCE_DIR: &str = "kernel/logs/rev-corr-vmx-ws";

    const MERGE: &str = "51848a8ff";
    const LANE_TIP: &str = "aede3a654";
    const FIRST_PARENT: &str = "628049c2c";
    const MERGE_BASE: &str = "343d318bf";
    const LANE_HEAD: &str = "a65e4f4dc61e";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// wc-style line count under the merge26 convention: lossy decode,
    /// '\n' count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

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

    /// The fn body enclosing byte offset `at`: from the enclosing
    /// `fn ` opener's line start to the next column-0 `}`.
    fn fn_body_at(text: &str, at: usize) -> &str {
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

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Attack 1: merge identity. Parents are (pre-merge integration
    /// tip FIRST, corr lane tip SECOND); the merge-base is the
    /// recorded `343d318bf`; LANE_HEAD is an ancestor of the merge;
    /// every lane-declared surface is byte-identical tip-vs-merge;
    /// every tip->merge kernel/src delta rides the integration side
    /// (here: none at all); all remaining deltas are records/junction
    /// surfaces only -- no graft edits anywhere else.
    #[test]
    fn merge_identity_and_window() {
        let parents = git(&["rev-list", "--parents", "-n1", MERGE]);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {MERGE} is not a two-parent merge");
        assert!(
            cols[1].starts_with(FIRST_PARENT),
            "first parent {} is not the pre-merge integration tip {FIRST_PARENT}",
            cols[1]
        );
        assert!(
            cols[2].starts_with(LANE_TIP),
            "second parent {} is not the corr lane tip {LANE_TIP}",
            cols[2]
        );
        let mb = git(&["merge-base", LANE_TIP, cols[1]]);
        assert!(
            mb.trim().starts_with(MERGE_BASE),
            "merge-base drifted from {MERGE_BASE}: {}",
            mb.trim()
        );
        let anc = Command::new("git")
            .args(["merge-base", "--is-ancestor", LANE_HEAD, MERGE])
            .current_dir(repo_root())
            .status()
            .expect("git is-ancestor");
        assert!(
            anc.success(),
            "corr pin's frozen LANE_HEAD {LANE_HEAD} is not in the merged ancestry"
        );

        // Declared lane surfaces: byte-identical tip-vs-merge.
        let declared = [
            SVM_RS,
            VMX_RS,
            VMXRUN_RS,
            VM_RS,
            CTX_RS,
            CORR_DOC,
            REVIEW_DOC_OF_CORR,
            CORR_SIDE,
        ];
        for f in declared {
            let st = Command::new("git")
                .args(["diff", "--quiet", LANE_TIP, MERGE, "--", f])
                .current_dir(repo_root())
                .status()
                .expect("git diff");
            assert!(st.success(), "lane-declared surface {f} drifted tip->merge");
        }
        for ev in [
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/suite.txt",
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/rev-flip.txt",
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/cargo-check.txt",
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/abi-freeze.txt",
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/fmt.txt",
        ] {
            let st = Command::new("git")
                .args(["diff", "--quiet", LANE_TIP, MERGE, "--", ev])
                .current_dir(repo_root())
                .status()
                .expect("git diff");
            assert!(st.success(), "corr evidence {ev} drifted tip->merge");
        }

        // ZERO kernel/src grafts: tip->merge must be empty, and any
        // residual must sit inside the integration-side set.
        let int_side = git(&[
            "diff",
            "--name-only",
            MERGE_BASE,
            cols[1],
            "--",
            "kernel/src/",
        ]);
        let int_side: Vec<String> = int_side.lines().map(|s| s.to_string()).collect();
        let kern = git(&["diff", "--name-only", LANE_TIP, MERGE, "--", "kernel/src/"]);
        for f in kern.lines() {
            assert!(
                int_side.iter().any(|s| s == f),
                "merge grafts production change {f} absent integration-side"
            );
        }

        // Every remaining delta is a records/junction surface.
        let all = git(&["diff", "--name-only", LANE_TIP, MERGE]);
        for f in all.lines() {
            let ok = f == GITIGNORE
                || f == TRACKER
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/")
                || f.starts_with("conformance/")
                || int_side.iter().any(|s| s == f);
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
    }

    /// F-VWS-REV-1 heal, re-derived verbatim. VMX: the per-entry
    /// controls author writes VMCS_HOST_CR3 = read_cr3() -- and the
    /// call site sits BEFORE the `first_entry` gate in vcpu_run, so
    /// both vmlaunch AND vmresume ride the refresh. SVM: the stub
    /// writes VMSA.CR3 (0x550) from live cr3 between the RIP write
    /// and the host VMSAVE every entry.
    #[test]
    fn heal_rev1_host_cr3_per_entry() {
        let vmx = read_anchor(VMX_RS);
        let i = vmx
            .find("fn configure_vmcs_execution_controls")
            .expect("exec controls");
        let body = fn_body_at(&vmx, i);
        assert!(
            body.contains("vmwrite_checked(VMCS_HOST_CR3, read_cr3(), \"host_cr3\")"),
            "exec controls lost the per-entry host CR3 refresh"
        );
        let vpid = pos(body, "vmwrite_checked(VMCS_VPID, vpid, \"vpid\")");
        let cr3 = pos(body, "VMCS_HOST_CR3, read_cr3()");
        assert!(
            vpid < cr3,
            "host CR3 write must follow the per-entry VPID write"
        );

        // The author runs on EVERY entry: its call site precedes the
        // first_entry computation inside the same vcpu_run fn.
        let arm = read_anchor(VMXRUN_RS);
        let i = arm
            .find("vmx::configure_vmcs_execution_controls(caps")
            .expect("controls call site");
        let vcpu_run = fn_body_at(&arm, i);
        let call = pos(vcpu_run, "vmx::configure_vmcs_execution_controls(");
        let gate = pos(vcpu_run, "let first_entry");
        let launch = pos(vcpu_run, "vmx::vmlaunch_entry(");
        let resume = pos(vcpu_run, "vmx::vmresume_entry(");
        for (name, p) in [
            ("controls call", call),
            ("first_entry gate", gate),
            ("vmlaunch entry", launch),
            ("vmresume entry", resume),
        ] {
            assert_ne!(p, usize::MAX, "vcpu_run missing {name}");
        }
        assert!(
            call < gate && call < launch && call < resume,
            "host CR3 author must run before the first_entry gate and both entries"
        );

        let svm = read_anchor(SVM_RS);
        let i = svm.find("fn svm_vmrun_stub").expect("stub");
        let body = fn_body_at(&svm, i);
        let rip_w = pos(body, "mov [rax + 0x578], rcx");
        let read = pos(body, "mov rcx, cr3");
        let cr3_w = pos(body, "mov [rax + 0x550], rcx");
        let host_vmsave = pos(body, ".byte 0x0f, 0x01, 0xdb");
        for (name, p) in [
            ("rip write", rip_w),
            ("cr3 read", read),
            ("cr3 write", cr3_w),
            ("host vmsave", host_vmsave),
        ] {
            assert_ne!(p, usize::MAX, "stub missing {name}");
        }
        assert!(
            rip_w < read && read < cr3_w && cr3_w < host_vmsave,
            "VMSA.CR3 per-entry write ordering broken"
        );
        // Enable-time seed still authored (superseded per entry).
        let i = svm.find("fn populate_hsave").expect("populate");
        let body = fn_body_at(&svm, i);
        assert!(
            body.contains("vmsa_write_u64(virt, VMCB_SAVE_CR3, read_cr3())"),
            "populate_hsave lost the VMSA.CR3 seed"
        );
    }

    /// F-VWS-REV-2 heal, re-derived verbatim: gated context.rs
    /// helpers; both vmxrun windows AND svm_vcpu_run capture the host
    /// pair pre-entry and restore it FIRST post-exit, before the
    /// guest fxsave mirror.
    #[test]
    fn heal_rev2_xcr0_pkru_pinned_per_window() {
        let arm = read_anchor(VMXRUN_RS);
        assert_eq!(
            arm.matches("let host_xcr0 = context::xcr0()").count(),
            2,
            "each VMX window must capture host XCR0"
        );
        assert_eq!(
            arm.matches("let host_pkru = context::pkru()").count(),
            2,
            "each VMX window must capture host PKRU"
        );
        assert!(
            arm.matches("context::xcr0_write(mask)").count() >= 4
                && arm.matches("context::pkru_write(value)").count() >= 4,
            "each VMX window must bound pre-entry and restore post-exit"
        );
        for entry in ["vmx::vmlaunch_entry(", "vmx::vmresume_entry("] {
            let e = pos(&arm, entry);
            assert_ne!(e, usize::MAX, "missing {entry}");
            let cap = arm[..e].rfind("let host_xcr0 = context::xcr0()");
            let pcap = arm[..e].rfind("let host_pkru = context::pkru()");
            assert!(
                cap.is_some() && pcap.is_some(),
                "{entry} lacks the pre-entry captures"
            );
            let window = &arm[e..];
            let restore = pos(window, "context::xcr0_write(mask)");
            let prestore = pos(window, "context::pkru_write(value)");
            let guest_save = pos(window, "fxsave_vcpu(regs.guest_xstate");
            assert_ne!(
                restore,
                usize::MAX,
                "{entry} lost the post-exit XCR0 restore"
            );
            assert_ne!(
                prestore,
                usize::MAX,
                "{entry} lost the post-exit PKRU restore"
            );
            assert!(
                restore < guest_save && prestore < guest_save,
                "{entry} host pair must restore before the guest fxsave"
            );
        }
        let vm = read_anchor(VM_RS);
        let i = vm.find("fn svm_vcpu_run").expect("svm_vcpu_run");
        let body = fn_body_at(&vm, i);
        let cap = pos(body, "context::xcr0()");
        let pcap = pos(body, "context::pkru()");
        let entry = pos(body, "svm::svm_vmrun_stub(");
        let restore_rel = pos(&body[entry.min(body.len())..], "context::xcr0_write(mask)");
        let prestore_rel = pos(&body[entry.min(body.len())..], "context::pkru_write(value)");
        let restore = if restore_rel == usize::MAX {
            usize::MAX
        } else {
            entry + restore_rel
        };
        let prestore = if prestore_rel == usize::MAX {
            usize::MAX
        } else {
            entry + prestore_rel
        };
        let guest_save = pos(body, "_fxsave64(guest_xstate");
        for (name, p) in [
            ("xcr0 capture", cap),
            ("pkru capture", pcap),
            ("stub entry", entry),
            ("xcr0 restore", restore),
            ("pkru restore", prestore),
            ("guest fxsave", guest_save),
        ] {
            assert_ne!(p, usize::MAX, "svm_vcpu_run missing {name}");
        }
        assert!(
            cap < entry
                && pcap < entry
                && entry < restore
                && entry < prestore
                && restore < guest_save
                && prestore < guest_save,
            "svm_vcpu_run XCR0/PKRU pin ordering broken"
        );
        let ctx = read_anchor(CTX_RS);
        for needle in [
            "pub unsafe fn xcr0()",
            "pub unsafe fn xcr0_write(",
            "pub unsafe fn pkru()",
            "pub unsafe fn pkru_write(",
            "xsave_enabled_mask",
            "_xsetbv(0, mask)",
            "\"rdpkru\"",
            "\"wrpkru\"",
        ] {
            assert!(ctx.contains(needle), "context.rs missing {needle}");
        }
    }

    /// F-VWS-REV-3 heal, re-derived verbatim: the stub writes
    /// VMSA.RFLAGS (0x570) per entry from live flags with IF masked
    /// (and ecx, 0xfffffdff clears IF while preserving the rest).
    #[test]
    fn heal_rev3_vmsa_rflags_masked_per_entry() {
        let svm = read_anchor(SVM_RS);
        let i = svm.find("fn svm_vmrun_stub").expect("stub");
        let body = fn_body_at(&svm, i);
        let push = pos(body, "pushfq");
        let pop = pos(body, "pop rcx");
        let mask = pos(body, "and ecx, 0xfffffdff");
        let write = pos(body, "mov [rax + 0x570], rcx");
        let host_vmsave = pos(body, ".byte 0x0f, 0x01, 0xdb");
        let rip_w = pos(body, "mov [rax + 0x578], rcx");
        for (name, p) in [
            ("pushfq", push),
            ("pop rcx", pop),
            ("IF mask", mask),
            ("rflags write", write),
            ("rip write", rip_w),
            ("host vmsave", host_vmsave),
        ] {
            assert_ne!(p, usize::MAX, "stub missing {name}");
        }
        assert!(
            rip_w < push && push < pop && pop < mask && mask < write && write < host_vmsave,
            "VMSA.RFLAGS per-entry masked write ordering broken"
        );
        // No write to 0x570 anywhere can carry IF=1: the only other
        // site is the populate-time seed (superseded before the
        // first vmrun -- the stub's write precedes the host VMSAVE).
        assert_eq!(
            svm.matches("mov [rax + 0x570], rcx").count(),
            1,
            "a second unmasked VMSA.RFLAGS write appeared"
        );
    }

    /// Attack 4 hostile leg: between the guest-entry call and the
    /// guest-fxsave mirror, each of the three windows carries ONLY the
    /// unconditional host-pair restore -- no `return`, no `?`, no
    /// panic arm can strand a clobbered XCR0/PKRU.
    #[test]
    fn heal_windows_no_early_return() {
        let arm = read_anchor(VMXRUN_RS);
        for entry in [
            "let status = vmx::vmlaunch_entry(&regs.frame);",
            "let status = vmx::vmresume_entry(&regs.frame);",
        ] {
            let e = pos(&arm, entry);
            assert_ne!(e, usize::MAX, "missing {entry}");
            let after = &arm[e + entry.len()..];
            let end = pos(after, "fxsave_vcpu(regs.guest_xstate");
            assert_ne!(end, usize::MAX, "{entry} lost the guest fxsave mirror");
            let seg = &after[..end];
            assert!(
                seg.contains("context::xcr0_write(mask)")
                    && seg.contains("context::pkru_write(value)"),
                "{entry} post-exit window lost the host-pair restore"
            );
            for bad in ["return", "?", "panic", "unwrap(", "expect("] {
                assert!(
                    !seg.contains(bad),
                    "{entry} post-exit window can skip the restore via `{bad}`"
                );
            }
        }
        let vm = read_anchor(VM_RS);
        let entry = "let status = unsafe { svm::svm_vmrun_stub(vmcb.phys(), hsave_pa, frame) };";
        let e = pos(&vm, entry);
        assert_ne!(e, usize::MAX, "missing svm stub call");
        let after = &vm[e + entry.len()..];
        let end = pos(after, "_fxsave64(guest_xstate");
        assert_ne!(end, usize::MAX, "svm window lost the guest fxsave mirror");
        let seg = &after[..end];
        assert!(
            seg.contains("context::xcr0_write(mask)") && seg.contains("context::pkru_write(value)"),
            "svm post-exit window lost the host-pair restore"
        );
        for bad in ["return", "?", "panic", "unwrap(", "expect("] {
            assert!(
                !seg.contains(bad),
                "svm post-exit window can skip the restore via `{bad}`"
            );
        }
    }

    /// Attack 7: the rev pin's three defect_* flips ride REAL healed
    /// literals (asserted present on kernel/src bytes by the heal
    /// pins above) -- and neither the rev pin nor the corr pin took
    /// any edit at the merge beyond the disclosed census-cell re-aim.
    #[test]
    fn rev_defect_flips_real_and_reaim_only() {
        let rev = read_anchor(REV_PIN);
        for f in [
            "defect_m_vws_rev1_host_cr3_snapshot_once",
            "defect_m_vws_rev2_xcr0_pkru_crosses",
            "defect_n_vws_rev3_vmsa_rflags_snapshot",
        ] {
            assert!(rev.contains(f), "rev pin lost defect fn {f}");
        }
        // The re-aim contract: every changed line in either pin's
        // tip->merge diff is a census literal or its message.
        let ok_bits = [
            "1_212", "1_214", "1_425", "1_427", "1_401", "1_404", "1_408", "1_411", "173_001",
            "173_098", "census", "Re-aim",
        ];
        for pin in [REV_PIN, CORR_PIN] {
            let d = git(&["diff", "--unified=0", LANE_TIP, MERGE, "--", pin]);
            for l in d.lines() {
                if (l.starts_with('+') || l.starts_with('-'))
                    && !l.starts_with("+++")
                    && !l.starts_with("---")
                {
                    assert!(
                        ok_bits.iter().any(|b| l.contains(b)),
                        "{pin} merge diff carries a non-census line: {l}"
                    );
                }
            }
        }
    }

    /// Attack 6: union byte-honesty -- every lane contribution and
    /// every integration contribution is present at the merge: the
    /// corr TRACK-U row, the corr END decl, the audit-ipc row + decl,
    /// the ledger MERGED flips (@PENDING at merge, sha-stamped by
    /// e1f8a980d), and the review-doc addendum.
    #[test]
    fn union_honesty_at_merge() {
        let tracker = git(&["show", &format!("{MERGE}:{TRACKER}")]);
        for row in [
            "| corr-w25-fix-vmx-worldswitch-rev |",
            "| audit-ipc-threads |",
            "| rev-w25-fix-vmx-worldswitch |",
        ] {
            assert!(tracker.contains(row), "merge TRACK-U missing {row}");
        }
        let lib = git(&["show", &format!("{MERGE}:{LIB_RS}")]);
        for decl in [
            "pub mod r_corr_w25_fix_vmx_worldswitch_rev;",
            "pub mod r_audit_ipc_threads;",
            "pub mod r_rev_fix_vmx_worldswitch;",
        ] {
            assert!(lib.contains(decl), "merge lib.rs missing {decl}");
        }
        // At the merge the integrator flips rows to MERGED @PENDING;
        // commit e1f8a980d stamps the real sha later (verified below).
        let ledger = git(&["show", &format!("{MERGE}:{LEDGER}")]);
        let flips = ledger
            .matches("| corr-w25-fix-vmx-worldswitch-rev | MERGED @")
            .count();
        assert_eq!(
            flips, 3,
            "ledger F-VWS-REV-1..3 MERGED flips at merge: {flips}/3"
        );
        let ledger_live = read_anchor(LEDGER);
        let stamped = ledger_live
            .matches("| corr-w25-fix-vmx-worldswitch-rev | MERGED @51848a8ff |")
            .count();
        assert_eq!(
            stamped, 3,
            "live ledger lost the sha-stamped MERGED flips: {stamped}/3"
        );
        let review = git(&["show", &format!("{MERGE}:{REVIEW_DOC_OF_CORR}")]);
        assert!(
            review.contains("## Corrective addendum (corr-w25-fix-vmx-worldswitch-rev)"),
            "review doc lost the corr addendum"
        );
        for path in [
            CORR_DOC,
            CORR_SIDE,
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/suite.txt",
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/rev-flip.txt",
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/cargo-check.txt",
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/abi-freeze.txt",
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/fmt.txt",
        ] {
            let st = Command::new("git")
                .args(["cat-file", "-e", &format!("{MERGE}:{path}")])
                .current_dir(repo_root())
                .status()
                .expect("git cat-file");
            assert!(st.success(), "merge tree missing {path}");
        }
    }

    /// The abi-freeze gate runs at this tip: PASS must carry the
    /// amendment-backed / no-drift wording; a FAIL must be the
    /// stale-manifest class only.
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

    /// Attack 8 + census cells live AT THIS TIP under this pin's own
    /// conventions: TRACK-U rows (with this row), `pub mod ` decls in
    /// lib.rs (with this decl), defect-site texts under
    /// kernel/tests/r01a-host/src (base 1,414 live + this pin's own
    /// needle sites), kernel/src wc-metric loc (unchanged -- this
    /// lane is record-only).
    #[test]
    fn census_cells_live_at_tip() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 1_216,
            "TRACK-U row census drifted -- this tip carries 1,215 + this lane's row"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls, 1_429,
            "lib.rs decl census drifted -- this tip carries 1,428 + this lane's decl"
        );
        // The needle rides a concat so this file carries zero
        // literal sites of its own -- a record-only lane authors no
        // defect pins.
        let needle = ["fn ", "defect_"].concat();
        let mut sites = 0usize;
        let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body).matches(&needle).count();
                }
            }
        }
        let mine = read_anchor(SELF_RS).matches(&needle).count();
        assert_eq!(
            mine, 0,
            "this pin authors zero defect pins -- the concat needle leaves no literal site"
        );
        assert_eq!(
            sites,
            1_414 + mine,
            "defect-site census drifted -- base 1,414 live at tip + this pin's {mine}"
        );
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(
            loc, 173_341,
            "kernel/src loc census drifted -- record-only lane adds zero production bytes"
        );
    }

    /// This review's own bookkeeping: sorted MODS admit + pair-adjacent
    /// ROWS admit (after the corr row) + END decl, review doc + sidecar
    /// + evidence dir present, .gitignore negation lines.
    #[test]
    fn rev_corr_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_corr_vmx_ws;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-corr-vmx-ws |"),
            "ROWS admit missing"
        );
        let idx = |needle: &str| {
            lib.lines()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        assert_eq!(
            idx("\"| rev-corr-vmx-ws |\""),
            idx("\"| corr-w25-fix-vmx-worldswitch-rev |\"") + 1,
            "rev-of-corr ROWS row not pair-adjacent after the corr row"
        );
        assert!(
            lib.contains("pub mod r_rev_corr_vmx_ws;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_corr_vmx_ws;" || successor_admits(last_decl),
            "rev-of-corr decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| rev-corr-vmx-ws |"),
            "TRACK-U row missing"
        );
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| rev-corr-vmx-ws |"),
            "TRACK-U row is not the END row: {last_row}"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-vmx-ws/**/*.{log,txt}",
            "!kernel/logs/rev-corr-vmx-ws/**/*.log",
            "!kernel/logs/rev-corr-vmx-ws/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-vmx-ws.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for path in [REVIEW_DOC, SIDECAR, SELF_RS] {
            assert!(
                repo_root().join(path).exists(),
                "lane surface missing: {path}"
            );
        }
        assert!(
            repo_root().join(EVIDENCE_DIR).is_dir(),
            "evidence dir missing: {EVIDENCE_DIR}"
        );
    }

    /// Ledger rows for this lane's findings live under
    /// `### rev-corr-vmx-ws findings` in AUDIT_FINDINGS.md -- all
    /// record-only (n/nn), no corr lane queued.
    #[test]
    fn findings_ledger_rows() {
        let ledger = read_anchor(LEDGER);
        assert!(
            ledger.contains("### rev-corr-vmx-ws findings"),
            "ledger missing the rev-corr-vmx-ws section"
        );
        for id in [
            "F-VWS-CORR-REV-1",
            "F-VWS-CORR-REV-2",
            "F-VWS-CORR-REV-3",
            "F-VWS-CORR-REV-4",
        ] {
            assert!(ledger.contains(id), "ledger missing row {id}");
        }
    }

    /// Added-file hygiene: this lane's own authored surfaces are
    /// US-ASCII (em-dashes are written `--`).
    #[test]
    fn added_files_ascii() {
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            let body =
                fs::read(repo_root().join(path)).unwrap_or_else(|_| panic!("missing {path}"));
            assert!(
                body.iter().all(|b| b.is_ascii()),
                "non-ASCII byte in {path}"
            );
        }
    }
}

//! CORRECTIVE leg -- lane `corr-w25-fix-vmx-worldswitch-rev` closing
//! the three open findings of the hostile review
//! `rev-w25-fix-vmx-worldswitch` (verdict REVISE -- 0c/0M/2m/1n, report
//! `docs/tracku/reviews/w25-fix-vmx-worldswitch.md`, merged PR #796).
//! This lane branched off the `wave1/integration` tip `5c06a0f99`
//! (the review merge itself). The `defect_*_vws_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_fix_vmx_worldswitch.rs` assert
//! the corrected states; this module re-derives the healed states
//! host-side. Zero edits to the review pin, the audit pin, and the
//! fix pin inside the frozen window; the ledger rows already carry
//! this lane's assignee cell and stay OPEN for the integrator flip;
//! the review doc closes by an append-only `## Corrective addendum
//! (corr-w25-fix-vmx-worldswitch-rev)` section.
//!
//! Findings + closures:
//!
//!  F-VWS-REV-1 (m) -- host CR3 was snapshotted once per backend:
//!     SVM `populate_hsave` wrote VMSA.CR3 at BSP enable and the stub's
//!     per-entry writes covered only RIP/RSP; VMX wrote
//!     `VMCS_HOST_CR3` inside the first_entry-only
//!     `configure_vmcs_host_state` -- while the scheduler's per-thread
//!     `mov cr3, pending.new_vspace` makes caller CR3 vary per
//!     SYS_VCPU_RUN. CLOSED: refresh-per-entry on both backends --
//!     `configure_vmcs_execution_controls` (which already runs on
//!     every entry, pre-gate) now vmwrites `VMCS_HOST_CR3 =
//!     read_cr3()` per run, and the SVM stub writes VMSA.CR3 (0x550)
//!     from live CR3 alongside the RIP/RSP pair. The door-check
//!     alternative was rejected: host CR3 must track the entering
//!     thread's vspace -- the same tables the door ran under -- so
//!     refusing divergence would break the legitimate per-thread
//!     callers the scheduler arms.
//!  F-VWS-REV-2 (m) -- live XCR0/PKRU crossed the switch: the F-VWS-3
//!     fxsave mirror covers the FXSAVE footprint only, while host
//!     `fpu_save`/`fpu_restore` run xsave64/xrstor64 under live XCR0
//!     at every thread switch. CLOSED: pin, not intercept -- both
//!     VMX windows and the SVM window capture host XCR0/PKRU
//!     pre-entry, run the guest under the host-provisioned bound
//!     (the only mask the switch can lawfully produce: the host's
//!     own xsave arm), and restore the host pair first post-exit
//!     before the fxsave/fxrstor mirror and any downstream xsave
//!     consumer. context.rs gains the gated xcr0/xcr0_write/
//!     pkru/pkru_write helpers (CPUID+CR4 gated; `None` round-trips
//!     to a no-op on hosts without xsave/PKE). No XSS model.
//!  F-VWS-REV-3 (n) -- SVM VMSA.RFLAGS was the enable-time snapshot;
//!     #VMEXIT restores host RFLAGS from it, so a capture with IF=1
//!     left the post-STGI closure tail interruptible. CLOSED: the
//!     stub writes VMSA.RFLAGS (0x570) per entry from live flags
//!     with IF masked (`pushfq/pop rcx/and ecx,0xfffffdff`), so the
//!     post-#VMEXIT host tail always resumes IF=0 regardless of
//!     entry posture.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_vmx_worldswitch_rev.rs";
    /// The corr lane's own content head -- pins diff the
    /// literal lane window `LANE_FORK..LANE_HEAD`, never a
    /// moving HEAD or a merge-base. Frozen to this lane's
    /// records-commit sha at the freeze commit.
    const LANE_HEAD: &str = "a65e4f4dc61e";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`5c06a0f99`, the
    /// rev-w25-fix-vmx-worldswitch merge, PR #796).
    const LANE_FORK: &str = "5c06a0f99";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const CTX_RS: &str = "kernel/src/arch/x86_64/context.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-vmx-worldswitch.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FIX_VMX_WORLDSWITCH_REV.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_fix_vmx_worldswitch.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_vmx_worldswitch.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_vmx_worldswitch.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-fix-vmx-worldswitch-rev.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const MARK: &str = "corr-w25-fix-vmx-worldswitch-rev";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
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
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base <a> <b>` -- the frozen endpoint pair's
    /// own merge-base; durable, no live resolution.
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

    /// The defect pin's own window helper: rfind the enclosing
    /// `fn ` line before `at`, slice to the next `\n}`.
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

    /// wc-style line count under the merge26 convention: lossy
    /// decode, '\n' count +1 when the last line is unterminated.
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

    // === F-VWS-REV-1 (m): host CR3 refreshed per entry on both
    //        backends -- the VMX leg rides the per-entry controls
    //        author; the SVM leg joins the stub's dynamic pair.

    /// VMX: `configure_vmcs_execution_controls` (which the run arm
    /// calls on every entry, pre-gate) now vmwrites
    /// `VMCS_HOST_CR3 = read_cr3()` -- the first_entry-gated
    /// `configure_vmcs_host_state` write stays as the seed. SVM: the
    /// stub writes VMSA.CR3 (0x550) from live CR3 between the RIP
    /// write and the host-VMSAVE, so every entry tracks the caller's
    /// vspace; the populate-time write stays as the enable seed.
    #[test]
    fn corr_rev1_host_cr3_refreshed_per_entry() {
        let vmx = read_anchor(VMX_RS);
        let i = vmx
            .find("fn configure_vmcs_execution_controls")
            .expect("exec controls");
        let body = fn_body_at(&vmx, i);
        assert!(
            body.contains("vmwrite_checked(VMCS_HOST_CR3, read_cr3(), \"host_cr3\")"),
            "exec controls never refresh VMCS_HOST_CR3 per entry"
        );
        // The per-entry write lands inside the every-entry author,
        // after the VPID write and before the block closes.
        let vpid = pos(body, "vmwrite_checked(VMCS_VPID, vpid, \"vpid\")");
        let cr3 = pos(body, "VMCS_HOST_CR3, read_cr3()");
        assert!(
            vpid < cr3,
            "host CR3 write must follow the per-entry VPID write"
        );
        let svm = read_anchor(SVM_RS);
        let i = svm.find("fn svm_vmrun_stub").expect("stub");
        let body = fn_body_at(&svm, i);
        let rip_w = pos(body, "mov [rax + 0x578], rcx");
        let cr3_w = pos(body, "mov [rax + 0x550], rcx");
        let read = pos(body, "mov rcx, cr3");
        let host_vmsave = pos(body, ".byte 0x0f, 0x01, 0xdb");
        for (name, p) in [
            ("rip write", rip_w),
            ("cr3 write", cr3_w),
            ("cr3 read", read),
            ("host vmsave", host_vmsave),
        ] {
            assert_ne!(p, usize::MAX, "stub missing {name}");
        }
        assert!(
            rip_w < read && read < cr3_w && cr3_w < host_vmsave,
            "VMSA.CR3 write ordering broken: rip {rip_w} read {read} write {cr3_w} vmsave {host_vmsave}"
        );
        // The enable-time seed stays authored (healed_vws1 keeps it
        // pinned); the stub's per-entry write supersedes it.
        let i = svm.find("fn populate_hsave").expect("populate");
        let body = fn_body_at(&svm, i);
        assert!(
            body.contains("vmsa_write_u64(virt, VMCB_SAVE_CR3, read_cr3())"),
            "populate_hsave lost the VMSA.CR3 seed write"
        );
    }

    // === F-VWS-REV-2 (m): host XCR0/PKRU pinned around the guest
    //        window on both backends -- capture pre-entry, bound the
    //        guest to the host-provisioned pair, restore post-exit.

    /// vmxrun.rs: both entry windows (vmlaunch + vmresume) capture
    /// `context::xcr0()`/`context::pkru()` pre-entry and restore the
    /// host pair first post-exit, before the guest-fxsave leg.
    /// vm.rs: the SVM window runs the same pin inside
    /// `without_interrupts`. context.rs: the gated helpers exist.
    #[test]
    fn corr_rev2_xcr0_pkru_pinned_per_window() {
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
            assert!(cap.is_some(), "{entry} entry lacks the pre-entry capture");
            let window = &arm[e..];
            let restore = pos(window, "context::xcr0_write(mask)");
            let guest_save = pos(window, "fxsave_vcpu(regs.guest_xstate");
            assert_ne!(restore, usize::MAX, "{entry} lost the post-exit restore");
            assert!(
                restore < guest_save,
                "{entry} host XCR0 must restore before the guest fxsave"
            );
        }
        let vm = read_anchor(VM_RS);
        let i = vm.find("fn svm_vcpu_run").expect("svm_vcpu_run");
        let body = fn_body_at(&vm, i);
        let cap = pos(body, "context::xcr0()");
        let pcap = pos(body, "context::pkru()");
        let entry = pos(body, "svm::svm_vmrun_stub(");
        // The first xcr0_write in the body is the pre-entry bound;
        // the post-exit restore is the first one AFTER the stub call.
        let restore_rel = pos(&body[entry.min(body.len())..], "context::xcr0_write(mask)");
        let restore = if restore_rel == usize::MAX {
            usize::MAX
        } else {
            entry + restore_rel
        };
        let guest_save = pos(body, "_fxsave64(guest_xstate");
        for (name, p) in [
            ("xcr0 capture", cap),
            ("pkru capture", pcap),
            ("stub entry", entry),
            ("xcr0 restore", restore),
            ("guest fxsave", guest_save),
        ] {
            assert_ne!(p, usize::MAX, "svm_vcpu_run missing {name}");
        }
        assert!(
            cap < entry && entry < restore && restore < guest_save,
            "svm_vcpu_run XCR0 pin ordering broken"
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

    // === F-VWS-REV-3 (n): the stub writes VMSA.RFLAGS (0x570) per
    //        entry from live flags with IF masked.

    /// Between the CR3 write and the host-VMSAVE the stub captures
    /// live flags (`pushfq`/`pop rcx`), masks IF (`and ecx,
    /// 0xfffffdff`), and stores the result into VMSA.RFLAGS -- the
    /// #VMEXIT host restore always lands IF=0, so the post-STGI
    /// closure tail stays uninterruptible regardless of the capture
    /// posture. The populate-time seed stays authored.
    #[test]
    fn corr_rev3_vmsa_rflags_per_entry_if0() {
        let svm = read_anchor(SVM_RS);
        let i = svm.find("fn svm_vmrun_stub").expect("stub");
        let body = fn_body_at(&svm, i);
        for needle in [
            "pushfq",
            "pop rcx",
            "and ecx, 0xfffffdff",
            "mov [rax + 0x570], rcx",
        ] {
            assert!(body.contains(needle), "stub missing {needle}");
        }
        let pushfq = pos(body, "pushfq");
        let rf_w = pos(body, "mov [rax + 0x570], rcx");
        let host_vmsave = pos(body, ".byte 0x0f, 0x01, 0xdb");
        assert!(
            pushfq < rf_w && rf_w < host_vmsave,
            "VMSA.RFLAGS write must precede the host-VMSAVE"
        );
        let i = svm.find("fn populate_hsave").expect("populate");
        let body = fn_body_at(&svm, i);
        assert!(
            body.contains("vmsa_write_u64(virt, VMCB_SAVE_RFLAGS, svm_read_rflags())"),
            "populate_hsave lost the VMSA.RFLAGS seed write"
        );
    }

    /// The review pin's three defect asserts are verbatim -- this
    /// lane carries zero edits to the review pin, the audit pin, and
    /// the fix pin inside the frozen window. The only sanctioned
    /// frozen-surface edit is the rev pin's census re-aim, which
    /// rides the freeze commit OUTSIDE the LANE_FORK..LANE_HEAD
    /// window; the ledger needs no edit (rows were authored carrying
    /// this lane's assignee cell, OPEN).
    #[test]
    fn corr_defect_pins_verbatim() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        for frozen in [REV_PIN, AUDIT_PIN, FIX_PIN] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window edited a frozen surface: {frozen}"
            );
        }
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_vws_rev1_host_cr3_snapshot_once",
            "defect_m_vws_rev2_xcr0_pkru_crosses",
            "defect_n_vws_rev3_vmsa_rflags_snapshot",
        ] {
            assert!(
                rev.contains(&format!("fn {pin}")),
                "rev pin's defect assert was retargeted: {pin}"
            );
        }
        // The audit and fix pins carry no re-aim tag from this lane;
        // the rev pin's only permitted delta is the census re-aim in
        // the freeze commit, which is by construction outside the
        // diffed window above.
        for frozen in [AUDIT_PIN, FIX_PIN] {
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK}")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // The ledger rows carry this lane's assignee cell and stay
        // OPEN for the integrator flip -- authored so at the rev
        // merge, so this lane writes zero ledger rows.
        let ledger = read_anchor(LEDGER);
        for id in ["F-VWS-REV-1", "F-VWS-REV-2", "F-VWS-REV-3"] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains("| corr-w25-fix-vmx-worldswitch-rev |") && row.ends_with("| OPEN |"),
                "{id} row drifted: {row}"
            );
        }
        assert!(
            diff_names(LANE_FORK, &[LEDGER]).is_empty(),
            "this lane must not edit the findings ledger"
        );
    }

    /// The review doc carries the append-only corrective addendum
    /// marking F-VWS-REV-1..3 CLOSED; the original findings stay
    /// verbatim.
    #[test]
    fn review_doc_addendum() {
        let rev = read_anchor(REVIEW_DOC);
        assert!(
            rev.contains("## Corrective addendum (corr-w25-fix-vmx-worldswitch-rev)"),
            "addendum heading absent"
        );
        let add = &rev[pos(
            &rev,
            "## Corrective addendum (corr-w25-fix-vmx-worldswitch-rev)",
        )..];
        for needle in [
            "F-VWS-REV-1 | CLOSED",
            "F-VWS-REV-2 | CLOSED",
            "F-VWS-REV-3 | CLOSED",
            "defect_m_vws_rev1_host_cr3_snapshot_once",
            "defect_m_vws_rev2_xcr0_pkru_crosses",
            "defect_n_vws_rev3_vmsa_rflags_snapshot",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        for id in ["F-VWS-REV-1", "F-VWS-REV-2", "F-VWS-REV-3"] {
            assert!(rev.contains(id), "review doc lost {id}");
        }
        // Append-only: the frozen base content is a strict prefix.
        let old = git(&["show", &format!("{LANE_FORK}:{REVIEW_DOC}")]);
        assert!(rev.starts_with(&old), "review doc delta is not append-only");
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head.
    /// The authored window `LANE_FORK..LANE_HEAD` is frozen,
    /// so its endpoints' own merge-base is the durable
    /// identity anchor (LANE_FORK itself). Scope: kernel/src
    /// delta is exactly the granted five-file heal
    /// (vmx/vmxrun/svm/vm/context); the review pin, audit pin,
    /// and fix pin stay untouched inside the window; the review
    /// doc delta is append-only; the ledger is untouched.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![
                CTX_RS.to_string(),
                SVM_RS.to_string(),
                VMX_RS.to_string(),
                VMXRUN_RS.to_string(),
                VM_RS.to_string()
            ],
            "kernel/src delta beyond the granted heal: {ksrc:?}"
        );
        for frozen in [REV_PIN, AUDIT_PIN, FIX_PIN, LEDGER] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        let mut all = diff_names(LANE_FORK, &[]);
        all.sort();
        for f in &all {
            let declared = matches!(
                f.as_str(),
                SVM_RS
                    | VMX_RS
                    | VMXRUN_RS
                    | VM_RS
                    | CTX_RS
                    | REVIEW_DOC
                    | CORR_DOC
                    | SELF_RS
                    | LIB_RS
                    | TRACKER
                    | GITIGNORE
                    | SIDECAR
                    | FREEZE_DOC
                    | MANIFEST
            ) || f.starts_with("kernel/logs/corr-w25-fix-vmx-worldswitch-rev/");
            assert!(declared, "undeclared surface in lane window: {f}");
        }
    }

    /// Census cells recomputed live at this tip under this pin's own
    /// conventions: TRACK-U rows (with this row), `pub mod ` decls in
    /// lib.rs (with this decl), `fn defect_` text sites under
    /// kernel/tests/r01a-host/src (with this pin's own sites),
    /// kernel/src wc-metric loc (with the heal text).
    #[test]
    fn corr_census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(rows, 1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */ "TRACK-U row census drifted"); /* Re-aim (merge-audit-space-doors): 1_223 -> 1_224 */
 /* Re-aim (merge-corr-w25-ipc-pairing): 1_224 -> 1_225 */
        /* Re-aim (merge-corr-w25-lsr-doccell): 1_214 -> 1_223 */
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(decls, 1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */ "lib.rs decl census drifted"); /* Re-aim (merge-audit-space-doors): 1_437 -> 1_438 */
 /* Re-aim (merge-corr-w25-ipc-pairing): 1_438 -> 1_439 */
        /* Re-aim (merge-corr-w25-lsr-doccell): 1_427 -> 1_437 */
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
        assert_eq!(mine, 3, "this pin's own text sites (doc + 2 matches)");
        assert_eq!(
            sites,
            1_494 + mine /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_489 -> 1_494 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_484 -> 1_489 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_476 -> 1_484 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_447 -> 1_476 (live total 1_479 - mine 3; literal was ambient-stale before this merge) */, /* Re-aim (merge-audit-space-doors): base 1_439 -> 1_447 (+8 audit-space-doors sites) */
            "defect-site census drifted: base 1398 + rev pin's 6 + audit-ipc pin's 7 + this pin's"
        );
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(loc, 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, "kernel/src loc census drifted"); /* Re-aim (merge-corr-w25-lsr-doccell): 173_098 -> 173_804 *//* Re-aim (merge-corr-w25-ipc-pairing): 173_804 -> 173_897 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the review row, END decl), corr doc + sidecar
    /// present, .gitignore negations, gate evidence files, and
    /// ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-fix-vmx-worldswitch-rev |")
                || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-fix-vmx-worldswitch-rev");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands
        // after the review lane's row.
        let rev_row = tracker_row(&ledger, "rev-w25-fix-vmx-worldswitch");
        assert!(!rev_row.is_empty(), "review row missing");
        assert!(
            line_idx(&ledger, "| corr-w25-fix-vmx-worldswitch-rev |")
                > line_idx(&ledger, "| rev-w25-fix-vmx-worldswitch |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_fix_vmx_worldswitch_rev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_fix_vmx_worldswitch_rev;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_fix_vmx_worldswitch_rev\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| corr-w25-fix-vmx-worldswitch-rev |\""),
            "ROWS admit absent"
        );
        // Sorted MODS seat: r_corr_w25_fix_tlb_rev <
        // r_corr_w25_fix_vmx_worldswitch_rev < r_corr_w25_fix_vspace_memory_rev.
        let mine = line_idx(&lib, "\"r_corr_w25_fix_vmx_worldswitch_rev\"");
        let prev = line_idx(&lib, "\"r_corr_w25_fix_tlb_rev\"");
        let next = line_idx(&lib, "\"r_corr_w25_fix_vspace_memory_rev\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | rev-w25-fix-vmx-worldswitch |.
        let rev_row_idx = line_idx(&lib, "\"| rev-w25-fix-vmx-worldswitch |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-fix-vmx-worldswitch-rev |\"");
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-VWS-REV-1", "F-VWS-REV-2", "F-VWS-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane authored
        // or appended to (TRACKER/LIB carry pre-existing
        // non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_corr_w25_fix_vmx_worldswitch_rev")
                || l.contains("corr-w25-fix-vmx-worldswitch-rev")
        }) {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger
            .lines()
            .filter(|l| l.contains("corr-w25-fix-vmx-worldswitch-rev"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        // The F-VWS ledger rows carry ASCII text too.
        let findings = read_anchor(LEDGER);
        for line in findings.lines().filter(|l| l.contains("F-VWS-REV")) {
            assert!(line.is_ascii(), "non-ASCII F-VWS row in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-fix-vmx-worldswitch-rev/
        // -- the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/suite.txt",
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/rev-flip.txt",
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/cargo-check.txt",
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/abi-freeze.txt",
            "kernel/logs/corr-w25-fix-vmx-worldswitch-rev/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-fix-vmx-worldswitch-rev/**/*.{log,txt}",
            "!kernel/logs/corr-w25-fix-vmx-worldswitch-rev/**/*.log",
            "!kernel/logs/corr-w25-fix-vmx-worldswitch-rev/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-fix-vmx-worldswitch-rev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for p in [SVM_RS, VMX_RS, VMXRUN_RS, VM_RS, CTX_RS] {
            assert!(anchor_path(p).exists());
        }
    }
}

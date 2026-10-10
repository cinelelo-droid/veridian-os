//! r_rev_fix_vmx_worldswitch -- record pins for lane
//! `rev-w25-fix-vmx-worldswitch`: the hostile independent review of
//! the fix-w25-vmx-worldswitch merge `170961d5c` onto
//! `wave1/integration` (parents `886bf0321` integration-side,
//! `0a8c8731d` lane tip; merge-base / lane base `b0c7baadd`; lane
//! heal commit `902186326`), reviewed at merged tip `170961d5c`.
//! Review doc docs/tracku/reviews/w25-fix-vmx-worldswitch.md;
//! sidecar kernel/logs/solo-integration/rev-w25-fix-vmx-worldswitch.
//! cmd.txt; evidence kernel/logs/rev-w25-fix-vmx-worldswitch/.
//! (Dispatch spelled the short stem `rev-fix-vmx-worldswitch` /
//! `AUDIT_FIX_VMX_WORLDSWITCH_REV`; committed artifacts follow the
//! sibling full-lane-name convention except this file, which keeps
//! the dispatch's exact name.)
//!
//! Re-derivations (all green): merge identity (two-parent shape;
//! every tip->merge kernel/src delta is present in the
//! merge-base..first-parent integration set -- the PMM-CDT + corr
//! content; every declared heal surface byte-identical tip->merge);
//! all ten healed shapes verified verbatim (populate_hsave at
//! enable + per-entry RIP/RSP stub writes into the exact slots the
//! post-exit code reads; DR0-3/DR6/CR8 save/restore pairs around
//! both VMX entries + SVM twin; fxsave/fxrstor mirror both
//! directions; exit SAVE/LOAD EFER+PAT + entry LOAD EFER/PAT/
//! DEBUGCTL via adjust_control; host CR2 stash/restore with
//! reported_pf_qual capture; per-backend SDM INIT images;
//! vpid_alloc per Vmcs + per-entry VMCS_VPID write; status!=0
//! relatch of init_pending/pause_pending; live-MSR SYSENTER
//! triple; VMX_EXIT_TRACE gate on the per-exit print);
//! abi-freeze observed-verdict pin; census cells re-derived live
//! (1,208 rows / 1,421 decls / defect sites + kernel/src loc --
//! the defect count carries this pin's own literal sites).
//!
//! VERDICT: REVISE -- 0c/0M/2m/1n. Findings:
//!   F-VWS-REV-1 (m): host CR3 is snapshotted once per backend --
//!   SVM VMSA.CR3 at populate_hsave (BSP enable; the stub's
//!   per-entry writes cover only RIP/RSP and VMSAVE does not cover
//!   CR3) and VMX VMCS_HOST_CR3 inside the first_entry-only
//!   configure_vmcs_host_state -- while the scheduler's per-thread
//!   `mov cr3, pending.new_vspace` means caller CR3 varies. A
//!   SYS_VCPU_RUN from a different vspace on an armed backend exits
//!   onto the first-captured tables; nothing at the door refuses a
//!   divergent caller.
//!   F-VWS-REV-2 (m): live XCR0/PKRU still cross the switch -- the
//!   fxsave mirror covers the FXSAVE footprint only and no
//!   xsetbv/wrpkru intercept is armed, while host fpu_save /
//!   fpu_restore run xsave64/xrstor64 under live XCR0
//!   (xsave_enabled_mask, context.rs) at every thread switch. A
//!   guest xsetbv shrink survives the exit and silently reshapes
//!   host FPU saves -- the F-VWS-3(c) leg with a live consumer.
//!   F-VWS-REV-3 (n): SVM VMSA.RFLAGS is the enable-time snapshot
//!   (populate_hsave `svm_read_rflags()` once; never refreshed).
//!   #VMEXIT restores host RFLAGS from it, so a capture with IF=1
//!   (normal dispatch posture) unmasks interrupts inside
//!   svm_vcpu_run's without_interrupts window -- the
//!   fxsave/fxrstor/DR mirror + lapic_exit_vector second half run
//!   interruptible. VMX has no twin (VM-exit forces RFLAGS := 0x2).
//!
//! Lane contract: RECORD-ONLY. One expected-red `defect_*` pin per
//! finding asserts the FIXED state (red until a
//! `corr-w25-fix-vmx-worldswitch-rev` leg heals it); the rest
//! re-pin the verified evidence. Zero kernel/src bytes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_fix_vmx_worldswitch.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const CTX_RS: &str = "kernel/src/arch/x86_64/context.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-vmx-worldswitch.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-vmx-worldswitch.cmd.txt";
    const FIX_MOD: &str = "kernel/tests/r01a-host/src/r_fix_w25_vmx_worldswitch.rs";

    const MERGE: &str = "170961d5c";
    const LANE_TIP: &str = "0a8c8731d";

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

    /// The fn body enclosing byte offset `at` (or starting at `at`
    /// when `at` is the `fn ` keyword itself): from the enclosing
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

    /// Merge identity: parents are (integration tip, lane tip); every
    /// lane-declared surface is byte-identical tip-vs-merge; every
    /// tip->merge kernel/src delta is present in the
    /// merge-base..first-parent integration set (PMM-CDT + corr
    /// content) or confined to records surfaces.
    #[test]
    fn merge_identity_and_window() {
        let out = Command::new("git")
            .args(["rev-list", "--parents", "-n1", MERGE])
            .current_dir(repo_root())
            .output()
            .expect("git rev-list");
        let parents = String::from_utf8_lossy(&out.stdout);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {MERGE} is not a two-parent merge");
        assert!(
            cols[2].starts_with(LANE_TIP),
            "second parent {} is not the lane tip {LANE_TIP}",
            cols[2]
        );

        let first_parent = cols[1];
        let mb = Command::new("git")
            .args(["merge-base", LANE_TIP, first_parent])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base");
        let mb = String::from_utf8_lossy(&mb.stdout).trim().to_string();
        let int_side = Command::new("git")
            .args([
                "diff",
                "--name-only",
                &mb,
                first_parent,
                "--",
                "kernel/src/",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff int-side");
        let int_side: Vec<String> = String::from_utf8_lossy(&int_side.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect();

        // Declared heal surfaces: byte-identical tip-vs-merge.
        let declared = [
            SVM_RS,
            VMX_RS,
            VMXRUN_RS,
            VM_RS,
            "docs/tracku/FIX_W25_VMX_WORLDSWITCH.md",
            FIX_MOD,
        ];
        for f in declared {
            let out = Command::new("git")
                .args(["diff", "--quiet", LANE_TIP, MERGE, "--", f])
                .current_dir(repo_root())
                .output()
                .expect("git diff");
            assert!(out.status.success(), "lane surface {f} drifted tip->merge");
        }

        // Every tip->merge kernel/src delta is integration-side
        // content; everything else is a records surface.
        let out = Command::new("git")
            .args(["diff", "--name-only", LANE_TIP, MERGE, "--", "kernel/src/"])
            .current_dir(repo_root())
            .output()
            .expect("git diff names");
        let names = String::from_utf8_lossy(&out.stdout);
        for f in names.lines() {
            assert!(
                int_side.iter().any(|s| s == f),
                "merge grafts production change {f} not present integration-side"
            );
        }
        let out = Command::new("git")
            .args(["diff", "--name-only", LANE_TIP, MERGE])
            .current_dir(repo_root())
            .output()
            .expect("git diff names");
        let names = String::from_utf8_lossy(&out.stdout);
        for f in names.lines() {
            let ok = f == ".gitignore"
                || f == TRACKER
                || f == "conformance/abi-freeze-1.0.manifest.txt"
                || f == "docs/ring0/ABI-FREEZE-1.0.md"
                || f == "docs/ring0/R0_14_TCB_STATEMENT.md"
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/")
                || int_side.iter().any(|s| s == f);
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
    }

    /// F-VWS-1: populate_hsave authors the VMSA host image once at
    /// BSP enable (segments, GDTR/IDTR, TR via tss_ptr_core, live
    /// CR0/CR3/CR4/EFER/RFLAGS, DR6/DR7 reset, G_PAT + G_* MSRs) and
    /// the stub rewrites VMSA.RIP/RSP every entry before
    /// vmsave/vmload/vmrun -- RSP landing on the pushed-`rdx` slot
    /// `[rsp]` the post-exit code reads back.
    #[test]
    fn healed_vws1_vmsa_populated_every_entry() {
        let svm = read_anchor(SVM_RS);
        let i = svm.find("fn populate_hsave").expect("populate_hsave");
        let body = fn_body_at(&svm, i);
        for needle in [
            "VMCB_SAVE_GDTR",
            "VMCB_SAVE_IDTR",
            "vmsa_write_seg(virt, VMCB_SAVE_TR, tr)",
            "tss_ptr_core(current_cpu_index())",
            "vmsa_write_u64(virt, VMCB_SAVE_CR0, read_cr0())",
            "vmsa_write_u64(virt, VMCB_SAVE_CR3, read_cr3())",
            "vmsa_write_u64(virt, VMCB_SAVE_CR4, read_cr4())",
            "vmsa_write_u64(virt, VMCB_SAVE_EFER, read_msr(IA32_EFER))",
            "vmsa_write_u64(virt, VMCB_SAVE_DR6, DR6_RESET)",
            "vmsa_write_u64(virt, VMCB_SAVE_DR7, DR7_RESET)",
            "vmsa_write_u64(virt, VMCB_SAVE_G_PAT, read_msr(IA32_PAT))",
            "vmsa_write_u64(virt, VMCB_G_KERNEL_GS_BASE, read_msr(IA32_KERNEL_GS_BASE))",
        ] {
            assert!(body.contains(needle), "populate_hsave missing {needle}");
        }
        // ensure_bsp_host_svm populates before publishing hsave_pa.
        let i = svm.find("fn ensure_bsp_host_svm").expect("ensure_bsp");
        let body = fn_body_at(&svm, i);
        let pop = body.find("populate_hsave").expect("populate call");
        let pub_ = body.find("write_vm_hsave_pa").expect("publish");
        assert!(
            pop < pub_,
            "populate_hsave must run before write_vm_hsave_pa"
        );
        // The stub's dynamic pair runs before vmrun every entry.
        let i = svm.find("fn svm_vmrun_stub").expect("stub");
        let body = fn_body_at(&svm, i);
        let rsp_w = body.find("mov [rax + 0x5d8], rsp").expect("rsp write");
        let rip_w = body.find("mov [rax + 0x578], rcx").expect("rip write");
        // VMRUN is emitted as raw bytes (0x0f 0x01 0xd8) after the
        // guest-VMLOAD -- the mnemonic never appears verbatim.
        let vmrun = body.find(".byte 0x0f, 0x01, 0xd8").expect("vmrun .byte");
        assert!(
            rsp_w < vmrun && rip_w < vmrun,
            "VMSA.RIP/RSP writes must precede the VMRUN byte emission"
        );
        assert!(
            body.contains("lea rcx, [rip + 4f]"),
            "stub lost the label-4 RIP rebase"
        );
    }

    /// F-VWS-2: DR0-3/DR6/CR8 save/restore pairs wrap both VMX entry
    /// stubs inside the IRQ-off window; the SVM twin rides
    /// SvmDebugRegs inside svm_vcpu_run's window.
    #[test]
    fn healed_vws2_debug_regs_switched() {
        let arm = read_anchor(VMXRUN_RS);
        let saves = arm.matches("vmx::save_debug_regs()").count();
        let restores = arm.matches("vmx::restore_debug_regs(").count();
        assert!(
            saves >= 2 && restores >= 4,
            "vmxrun.rs DR pair census drifted: {saves} saves / {restores} restores"
        );
        assert!(
            arm.contains("vmx::restore_debug_regs(&regs.guest_debug_regs)"),
            "guest DR image no longer restored pre-entry"
        );
        let vm = read_anchor(VM_RS);
        let i = vm.find("fn svm_vcpu_run").expect("svm_vcpu_run");
        let body = fn_body_at(&vm, i);
        for needle in [
            "svm::svm_save_debug_regs",
            "svm::svm_restore_debug_regs",
            "guest_debug_regs",
        ] {
            assert!(body.contains(needle), "svm_vcpu_run missing {needle}");
        }
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "pub(crate) struct DebugRegs",
            "fn save_debug_regs",
            "fn restore_debug_regs",
        ] {
            assert!(vmx.contains(needle), "vmx.rs missing {needle}");
        }
        let svm = read_anchor(SVM_RS);
        for needle in [
            "pub struct SvmDebugRegs",
            "fn svm_save_debug_regs",
            "fn svm_restore_debug_regs",
        ] {
            assert!(svm.contains(needle), "svm.rs missing {needle}");
        }
    }

    /// F-VWS-3: fxsave/fxrstor mirror swaps VcpuXstateImage images
    /// around both VMX entries; SVM runs _fxsave64/_fxrstor64 inside
    /// the same window.
    #[test]
    fn healed_vws3_xstate_mirrored() {
        let arm = read_anchor(VMXRUN_RS);
        let saves = arm.matches("vmx::fxsave_vcpu(").count();
        let restores = arm.matches("vmx::fxrstor_vcpu(").count();
        assert!(
            saves >= 4 && restores >= 4,
            "vmxrun.rs xstate pair census drifted: {saves}/{restores}"
        );
        assert!(arm.contains("regs.host_xstate.0.as_mut_ptr()"));
        assert!(arm.contains("regs.guest_xstate.0.as_mut_ptr()"));
        let vm = read_anchor(VM_RS);
        let i = vm.find("fn svm_vcpu_run").expect("svm_vcpu_run");
        let body = fn_body_at(&vm, i);
        let hs = body.find("_fxsave64(host_xstate").expect("host fxsave");
        let gr = body.find("_fxrstor64(guest_xstate").expect("guest fxrstor");
        let gs = body.find("_fxsave64(guest_xstate").expect("guest fxsave");
        let hr = body.find("_fxrstor64(host_xstate").expect("host fxrstor");
        assert!(
            hs < gr && gr < gs && gs < hr,
            "svm_vcpu_run lost the save->restore->save->restore mirror order"
        );
        let vmx = read_anchor(VMX_RS);
        for needle in ["fn fxsave_vcpu", "fn fxrstor_vcpu"] {
            assert!(vmx.contains(needle), "vmx.rs missing {needle}");
        }
    }

    /// F-VWS-4: exit controls carry SAVE/LOAD EFER+PAT; entry
    /// controls carry LOAD EFER/PAT/DEBUGCTL -- folded through
    /// adjust_control.
    #[test]
    fn healed_vws4_efer_pat_debugctl_committed() {
        let vmx = read_anchor(VMX_RS);
        let i = vmx
            .find("fn configure_vmcs_execution_controls")
            .expect("exec controls");
        let body = fn_body_at(&vmx, i);
        for needle in [
            "VM_EXIT_SAVE_IA32_PAT",
            "VM_EXIT_LOAD_IA32_PAT",
            "VM_EXIT_SAVE_IA32_EFER",
            "VM_EXIT_LOAD_IA32_EFER",
            "VM_ENTRY_LOAD_IA32_EFER",
            "VM_ENTRY_LOAD_IA32_PAT",
            "VM_ENTRY_LOAD_IA32_DEBUGCTL",
            "adjust_control",
        ] {
            assert!(body.contains(needle), "exec controls missing {needle}");
        }
        let i = vmx
            .find("fn configure_vmcs_host_state")
            .expect("host state");
        let body = fn_body_at(&vmx, i);
        for needle in ["VMCS_HOST_IA32_PAT", "VMCS_HOST_IA32_EFER"] {
            assert!(body.contains(needle), "host state missing {needle}");
        }
    }

    /// F-VWS-5: host CR2 stashed before each entry and restored
    /// after the mirror; the guest fault address recorded into
    /// reported_pf_qual.
    #[test]
    fn healed_vws5_cr2_lifecycle() {
        let arm = read_anchor(VMXRUN_RS);
        let stashes = arm.matches("let host_cr2 = vmx::read_cr2()").count();
        let restores = arm.matches("vmx::write_cr2(host_cr2)").count();
        assert!(
            stashes >= 2 && restores >= 2,
            "vmxrun.rs CR2 pair census drifted: {stashes}/{restores}"
        );
        assert!(
            arm.contains("vmx::write_cr2(guest_cr2.unwrap_or(0))"),
            "guest CR2 no longer applied pre-entry"
        );
        assert!(
            arm.contains("reported_pf_qual = Some(vmx::read_cr2())"),
            "post-exit CR2 capture missing"
        );
    }

    /// F-VWS-6: init_vcpu_delivery authors the SDM INIT image per
    /// backend -- VcpuSregImage::author_init_image (CS sel 0xf000 /
    /// base 0xffff0000, CR0 0x60000010) + VmxRegsImage RIP 0xfff0 +
    /// SVM set_guest_init_state + ModelOnly reset.
    #[test]
    fn healed_vws6_init_image_authored() {
        let vm = read_anchor(VM_RS);
        let i = vm
            .find("fn init_vcpu_delivery")
            .expect("init_vcpu_delivery");
        let body = fn_body_at(&vm, i);
        for needle in [
            "vmcs.sregs.author_init_image()",
            "regs.author_init_image()",
            "set_guest_init_state()",
            "author_init_image()",
        ] {
            assert!(body.contains(needle), "init_vcpu_delivery missing {needle}");
        }
        // Two impls exist (VmxRegsImage :3986, VcpuSregImage :4188) --
        // the INIT_SEGS table lives in the LAST one (the sreg image).
        let i = vm
            .rfind("pub fn author_init_image(&mut self)")
            .expect("sreg init");
        let body = fn_body_at(&vm, i);
        for needle in [
            "0xf000, 0xffff_0000, 0xffff, SREG_AR_CODE",
            "0x6000_0010",
            "SREG_AR_TR_BUSY",
        ] {
            assert!(body.contains(needle), "sreg INIT image missing {needle}");
        }
        let svm = read_anchor(SVM_RS);
        let i = svm
            .find("fn set_guest_init_state")
            .expect("set_guest_init_state");
        let body = fn_body_at(&svm, i);
        for needle in [
            "set_guest_cr0(0x6000_0010)",
            "set_guest_efer(EFER_SVME)",
            "set_guest_rip(0xfff0)",
            "base: 0xffff_0000",
            "set_guest_rflags(0x2)",
        ] {
            assert!(
                body.contains(needle),
                "set_guest_init_state missing {needle}"
            );
        }
    }

    /// F-VWS-7: VPID is allocated per Vmcs (monotonic NEXT_VPID) and
    /// written into VMCS_VPID every entry via the execution-controls
    /// author.
    #[test]
    fn healed_vws7_vpid_per_guest() {
        let vmx = read_anchor(VMX_RS);
        for needle in ["static NEXT_VPID", "fn vpid_alloc(", "fn vpid(&self)"] {
            assert!(vmx.contains(needle), "vmx.rs missing {needle}");
        }
        let i = vmx
            .find("fn configure_vmcs_execution_controls")
            .expect("exec controls");
        let body = fn_body_at(&vmx, i);
        assert!(
            body.contains("VMCS_VPID") && body.contains("vpid"),
            "VMCS_VPID no longer written per entry"
        );
        // The hard-coded literal is gone from the write site.
        assert!(
            !body.contains("VMCS_VPID, 1"),
            "hard-coded VPID 1 survived in the write site"
        );
    }

    /// F-VWS-8: the status != 0 fold re-latches init_pending and
    /// pause_pending before returning ProbeFailed.
    #[test]
    fn healed_vws8_pendings_relatched() {
        let arm = read_anchor(VMXRUN_RS);
        let ip = arm.find("init_pending = true").expect("init relatch");
        let pp = arm.find("pause_pending = true").expect("pause relatch");
        let pf = arm
            .rfind("VmmError::ProbeFailed(\"vmx entry failed\")")
            .expect("ProbeFailed");
        assert!(
            ip < pf && pp < pf,
            "pendings must relatch before the ProbeFailed return"
        );
    }

    /// F-VWS-9: host SYSENTER_CS/ESP/EIP authored from live MSRs.
    #[test]
    fn healed_vws9_sysenter_live() {
        let vmx = read_anchor(VMX_RS);
        let i = vmx
            .find("fn configure_vmcs_host_state")
            .expect("host state");
        let body = fn_body_at(&vmx, i);
        for needle in [
            "VMCS_HOST_SYSENTER_CS",
            "VMCS_HOST_SYSENTER_ESP",
            "VMCS_HOST_SYSENTER_EIP",
            "IA32_SYSENTER_CS",
            "IA32_SYSENTER_ESP",
            "IA32_SYSENTER_EIP",
        ] {
            assert!(body.contains(needle), "host state missing {needle}");
        }
    }

    /// F-VWS-10: the per-exit serial print rides the
    /// VMX_EXIT_TRACE AtomicBool (default false); only the
    /// reason-33 entry-failure dump stays unconditional.
    #[test]
    fn healed_vws10_exit_print_gated() {
        let vmx = read_anchor(VMX_RS);
        assert!(
            vmx.contains("static VMX_EXIT_TRACE: AtomicBool = AtomicBool::new(false)"),
            "VMX_EXIT_TRACE gate missing"
        );
        let i = vmx.find("fn handle_vmexit").expect("handle_vmexit");
        let body = fn_body_at(&vmx, i);
        let gate = body.find("VMX_EXIT_TRACE.load").expect("gate consult");
        let trace = body.find("vmexit_trace(&ctx)").expect("trace call");
        assert!(
            gate < trace,
            "the trace call must be behind the VMX_EXIT_TRACE consult"
        );
        let i = vmx.find("fn vmexit_trace").expect("vmexit_trace");
        let body = fn_body_at(&vmx, i);
        assert!(
            body.contains("serial_println!"),
            "vmexit_trace lost its (now gated) print"
        );
    }

    /// Integrator honesty: every tip->merge kernel/src delta is
    /// integration-side PMM-CDT/corr content and every declared heal
    /// surface is byte-identical -- verified wholesale in
    /// merge_identity_and_window. Additionally the merge carries no
    /// committed conflict markers on the declared surfaces.
    #[test]
    fn integrator_heals_honest() {
        for f in [SVM_RS, VMX_RS, VMXRUN_RS, VM_RS] {
            let text = read_anchor(f);
            for marker in ["<<<<<<<", ">>>>>>>", "======="] {
                assert!(
                    !text.lines().any(|l| l.starts_with(marker)),
                    "conflict marker {marker} in {f}"
                );
            }
        }
    }

    /// The abi-freeze gate runs at the merged tip. OBSERVED STATE at
    /// 170961d5c is pinned the same way the sibling rev lanes pin it:
    /// a PASS must name amendment-backed/no-drift wording, a FAIL
    /// must be the stale-manifest class with a diff confined to
    /// blank/amendment-row/`[`/`sha256:` lines.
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

    /// Census cells recomputed live at this tip under this pin's own
    /// conventions: TRACK-U rows (with this row), `pub mod ` decls in
    /// lib.rs (with this decl), `fn defect_` text sites under
    /// kernel/tests/r01a-host/src (with this pin's own sites),
    /// kernel/src wc-metric loc.
    #[test]
    fn census_cells_live_at_merge() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 1_236, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_226 -> 1_227 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_224 -> 1_225 */
            /* Re-aim (merge-audit-space-doors): 1_223 -> 1_224 */
            "TRACK-U row census drifted -- Re-aim (corr-w25-fix-vmx-worldswitch-rev): +1 corr row"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls, 1_450, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 1_440 -> 1_441 */ /* Re-aim (merge-corr-w25-ipc-pairing): 1_438 -> 1_439 */
            /* Re-aim (merge-audit-space-doors): 1_437 -> 1_438 */
            "lib.rs decl census drifted -- Re-aim (corr-w25-fix-vmx-worldswitch-rev): +1 corr decl"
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
            "3 defect pins + 3 self-referential needles/comments in this file"
        );
        assert_eq!(
            sites,
            1_491 + mine /* Re-aim (merge-rev-corr-vcpu-pending-relatch): base 1_486 -> 1_491 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): base 1_481 -> 1_486 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): base 1_473 -> 1_481 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_444 -> 1_473 (live total 1_479 - mine 6; literal was ambient-stale before this merge) */, /* Re-aim (merge-audit-space-doors): base 1_436 -> 1_444 (+8 audit-space-doors sites) */
            "defect-site census drifted -- Re-aim (corr-w25-fix-vmx-worldswitch-rev): +3 corr pin sites + audit-ipc pin's 7 + fix-cap's 0"
        );
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(
            loc, 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, /* Re-aim (merge-corr-w25-lsr-doccell): 173_098 -> 173_804 *//* Re-aim (merge-corr-w25-ipc-pairing): 173_804 -> 173_897 */ /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
            "kernel/src loc census drifted -- Re-aim (corr-w25-fix-vmx-worldswitch-rev): corr heal text"
        );
    }

    /// This review's own bookkeeping: sorted MODS admit + pair-adjacent
    /// ROWS admit + END decl, review doc + sidecar present, .gitignore
    /// brace line + unbraced twins + sidecar negation, TRACK-U END row.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_fix_vmx_worldswitch;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-w25-fix-vmx-worldswitch |"),
            "ROWS admit missing"
        );
        let idx = |needle: &str| {
            lib.lines()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        assert_eq!(
            idx("\"| rev-w25-fix-vmx-worldswitch |\""),
            idx("\"| w25-vmx-worldswitch |\"") + 1,
            "rev ROWS row not pair-adjacent after the impl row"
        );
        assert!(
            lib.contains("pub mod r_rev_fix_vmx_worldswitch;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_fix_vmx_worldswitch;" || crate::successor_admits(last_decl),
            "rev decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| rev-w25-fix-vmx-worldswitch |"),
            "TRACK-U rev row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-fix-vmx-worldswitch/**/*.{log,txt}",
            "!kernel/logs/rev-w25-fix-vmx-worldswitch/**/*.log",
            "!kernel/logs/rev-w25-fix-vmx-worldswitch/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-fix-vmx-worldswitch.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for path in [REVIEW_DOC, SIDECAR, SELF_RS] {
            assert!(
                repo_root().join(path).exists(),
                "lane surface missing: {path}"
            );
        }
    }

    /// F-VWS-REV-1 (m): host CR3 snapshotted once per backend --
    /// SVM VMSA.CR3 at populate_hsave (the stub's dynamic writes
    /// cover only RIP/RSP; VMSAVE does not cover CR3), VMX
    /// VMCS_HOST_CR3 inside first_entry-only configure_vmcs_host_state.
    /// scheduler's per-thread `mov cr3, pending.new_vspace` makes
    /// caller CR3 vary; a divergent-vspace caller exits onto the
    /// captured tables. FIXED: host CR3 refreshed per entry on both
    /// backends (stub-side VMSA.CR3 write alongside RIP/RSP and a
    /// VMCS_HOST_CR3 write outside the first_entry gate), or a door
    /// gate that refuses divergent-CR3 callers.
    #[test]
    fn defect_m_vws_rev1_host_cr3_snapshot_once() {
        // Caller CR3 genuinely varies per thread (the scheduler's
        // vspace switch) -- the snapshot-once posture is the defect.
        assert!(
            read_anchor(SCHED_RS).contains("new_vspace"),
            "scheduler lost the per-thread vspace switch this pin rests on"
        );
        // FIXED shape on the VMX side: the host-state author is no
        // longer first_entry-gated, or VMCS_HOST_CR3 is written in
        // the per-entry controls author.
        let arm = read_anchor(VMXRUN_RS);
        let hs_call = arm.matches("configure_vmcs_host_state").count();
        let first_gate = arm.matches("first_entry").count();
        let vmx = read_anchor(VMX_RS);
        let exec = fn_body_at(
            &vmx,
            vmx.find("fn configure_vmcs_execution_controls")
                .expect("exec controls"),
        );
        let vmx_per_entry = exec.contains("VMCS_HOST_CR3");
        assert!(
            vmx_per_entry || (hs_call > 1 && first_gate < hs_call),
            "F-VWS-REV-1 unhealed (VMX leg): VMCS_HOST_CR3 is written \
             only inside the first_entry-gated configure_vmcs_host_state \
             -- a divergent-vspace caller exits onto the captured tables"
        );
        // FIXED shape on the SVM side: the stub writes VMSA.CR3
        // (0x550) alongside RIP/RSP every entry, or the arm refreshes
        // the field before each run.
        let svm = read_anchor(SVM_RS);
        let stub = fn_body_at(&svm, svm.find("fn svm_vmrun_stub").expect("stub"));
        assert!(
            stub.contains("0x550") || stub.contains("VMCB_SAVE_CR3"),
            "F-VWS-REV-1 unhealed (SVM leg): VMSA.CR3 is still the \
             enable-time snapshot -- the stub rewrites RIP/RSP only"
        );
    }

    /// F-VWS-REV-2 (m): live XCR0/PKRU still cross the switch -- the
    /// fxsave mirror covers the FXSAVE footprint only and no
    /// xsetbv/wrpkru intercept is armed, while host
    /// fpu_save/fpu_restore xsave64/xrstor64 under live XCR0
    /// (xsave_enabled_mask). FIXED: an xsetbv/wrpkru intercept or an
    /// XCR0/PKRU leg in the window mirror.
    #[test]
    fn defect_m_vws_rev2_xcr0_pkru_crosses() {
        let arm = read_anchor(VMXRUN_RS);
        let vm = read_anchor(VM_RS);
        let svm_arm = fn_body_at(&vm, vm.find("fn svm_vcpu_run").expect("svm_vcpu_run"));
        let handled = arm.contains("xcr0")
            || arm.contains("XCR0")
            || arm.contains("xgetbv")
            || arm.contains("xsetbv")
            || arm.contains("pkru")
            || arm.contains("PKRU")
            || arm.contains("wrpkru")
            || svm_arm.contains("xcr0")
            || svm_arm.contains("XCR0")
            || svm_arm.contains("xgetbv")
            || svm_arm.contains("pkru")
            || svm_arm.contains("PKRU");
        assert!(
            handled,
            "F-VWS-REV-2 unhealed: no XCR0/PKRU leg in either switch \
             window -- a guest xsetbv/wrpkru still rides live registers \
             into host xsave_enabled_mask() consumers"
        );
        // And on the intercept side: neither backend arms an
        // xsetbv/wrpkru exit (verified: proc mask has no MOV-DR/
        // XSETBV bit and SvmInterceptBitmaps carries none).
        let vmx = read_anchor(VMX_RS);
        let exec = fn_body_at(
            &vmx,
            vmx.find("fn configure_vmcs_execution_controls")
                .expect("exec controls"),
        );
        assert!(
            exec.contains("XSETBV") || handled,
            "F-VWS-REV-2 unhealed: no xsetbv intercept armed either"
        );
    }

    /// F-VWS-REV-3 (n): VMSA.RFLAGS is the enable-time snapshot --
    /// populate_hsave writes svm_read_rflags() once and nothing
    /// refreshes it; #VMEXIT restores host RFLAGS from it. GIF
    /// fences the stub itself (CLGI before, STGI at exit tail), but
    /// post-STGI the closure's fxsave/fxrstor/DR mirror +
    /// lapic_exit_vector run at the snapshot IF -- a capture with
    /// IF=1 runs that half interruptible. FIXED: the stub writes
    /// VMSA.RFLAGS (0x570) per entry from live flags, or populate
    /// clamps IF.
    #[test]
    fn defect_n_vws_rev3_vmsa_rflags_snapshot() {
        let svm = read_anchor(SVM_RS);
        let stub = fn_body_at(&svm, svm.find("fn svm_vmrun_stub").expect("stub"));
        let stub_writes = stub.contains("0x570") || stub.contains("VMCB_SAVE_RFLAGS");
        let pop = fn_body_at(&svm, svm.find("fn populate_hsave").expect("populate"));
        let clamped = pop.contains("VMCB_SAVE_RFLAGS")
            && (pop.contains("& !0x200")
                || pop.contains("&= !0x200")
                || pop.contains("& !RFLAGS_IF")
                || pop.contains("clear_interrupt_flag"));
        assert!(
            stub_writes || clamped,
            "F-VWS-REV-3 unhealed: VMSA.RFLAGS stays the enable-time \
             snapshot -- an IF=1 capture unmasks interrupts inside the \
             without_interrupts window on every #VMEXIT"
        );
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

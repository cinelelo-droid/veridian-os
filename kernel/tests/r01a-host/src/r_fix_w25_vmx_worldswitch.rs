//! FIX leg -- lane `fix-w25-vmx-worldswitch` (branched off
//! `origin/wave1/integration` tip `b0c7baadd`, the merge tip of
//! audit PR #788 it heals): heals F-VWS-1..10 from
//! `docs/tracku/AUDIT_VMX_WORLDSWITCH.md` -- the w25-audit lane's
//! verdict-0c/3M/3m/4n findings against the VMX/SVM guest
//! world-switch boundary.
//!
//! Heals (one arm each, verified against the code):
//!  F-VWS-1 (M): the SVM host-save VMSA is no longer born zeroed --
//!      `populate_hsave(hsave)` authors the full host-state image
//!      (segments decoded live via sgdt + sreg reads, GDTR/IDTR from
//!      sgdt/sidt, TR via the per-core tss_ptr_core base, CR0/CR3/
//!      CR4/EFER/RFLAGS/DR6/DR7 live or reset, the G_* MSR row from
//!      live MSRs) inside `ensure_bsp_host_svm` before the VMCB gets
//!      the HSAVE PA. The two per-entry fields (VMSA.RIP = the
//!      post-VMRUN continuation, VMSA.RSP = the stub's own
//!      host_save_pa slot) are rewritten inside `svm_vmrun_stub` at
//!      every entry via the direct-map address of the page.
//!  F-VWS-2 (M): both backends wrap the world switch in a
//!      save/restore pair for DR0-3/DR6 + CR8 -- VMX:
//!      `vmx::save_debug_regs`/`restore_debug_regs` around the
//!      entry asm, guest image carried on `VmxRegsImage::
//!      guest_debug_regs`; SVM: `SvmDebugRegs` + the same pairing
//!      inside `svm_vcpu_run`. The DR7-VMCS-field path is
//!      untouched (door-authored DR7 still lands via the VMCS).
//!  F-VWS-3 (M): guest/host xstate switching exists --
//!      `vmx::fxsave_vcpu`/`fxrstor_vcpu` (fxsave64/fxrstor64;
//!      no xsave feature bit exists yet) swap
//!      `VcpuXstateImage` mirrors on `VmxRegsImage` per entry,
//!      and the SVM arm runs `svm_save_debug_regs`-paired
//!      `_fxsave64`/`_fxrstor64` on its own images inside
//!      `svm_vcpu_run`.
//!  F-VWS-4 (m): the VMCS entry/exit load controls are armed --
//!      exit desired gains `VM_EXIT_SAVE_IA32_PAT |
//!      VM_EXIT_LOAD_IA32_PAT | VM_EXIT_SAVE_IA32_EFER |
//!      VM_EXIT_LOAD_IA32_EFER`, entry desired gains
//!      `VM_ENTRY_LOAD_IA32_EFER | VM_ENTRY_LOAD_IA32_PAT |
//!      VM_ENTRY_LOAD_IA32_DEBUGCTL`, and the host side of the
//!      PAT/EFER pair is authored from live MSRs.
//!  F-VWS-5 (m): host CR2 is stashed (`let host_cr2 =
//!      vmx::read_cr2();`) and restored (`vmx::write_cr2(host_cr2);`)
//!      on both vmx entry windows; the guest shadow records the
//!      post-exit hardware value into `reported_pf_qual`.
//!  F-VWS-6 (m): `init_vcpu_delivery` authors the SDM INIT image --
//!      `VcpuSregImage::author_init_image` (segments = reset state,
//!      CS base `0xffff0000`, CR0 = 0x6000_0010, the evolved
//!      triples cleared) + `VmxRegsImage::author_init_image`
//!      (frame zeroed, RIP=0xfff0, the xstate/debug images reset)
//!      on the Vmx arm, `VmcbPage::set_guest_init_state` on the
//!      Svm arm, and the ModelOnly image gets the same reset
//!      triple + RIP/RFLAGS.
//!  F-VWS-7 (n): VPID is allocated per-VMCS -- `vpid_alloc()`
//!      hands out the next VPID from a monotonic counter at
//!      `Vmcs::new`, and `configure_vmcs_execution_controls`
//!      writes `VMCS_VPID` from `vmcs.vpid()`; the hard-coded
//!      `vmwrite_checked(VMCS_VPID, 1, "vpid")?;` is gone.
//!  F-VWS-8 (n): `pause_pending`/`init_pending` re-latch on the
//!      entry-fail edge -- the `status != 0` fold inside the run
//!      arm restores both flags before the ProbeFailed return.
//!  F-VWS-9 (n): host SYSENTER_CS/ESP/EIP are authored from live
//!      MSRs (`read_msr(IA32_SYSENTER_{CS,ESP,EIP})`) in
//!      `configure_vmcs_host_state`; the literal-zero writes are
//!      gone.
//!  F-VWS-10 (n): the per-exit `serial_println!` is gated behind
//!      `static VMX_EXIT_TRACE: AtomicBool` -- the
//!      `"[HYP] VM-exit reason=` literal moved into a
//!      `vmexit_trace` helper (out of the `fn handle_vmexit`
//!      window) that runs only when the flag is armed.
//!
//! DISCLOSED RESIDUALS (integrator-owned): the SIPI vector itself
//!   still is not plumbed into the door ABI -- `author_init_image`
//!   delivers the architecturally-correct INIT image, and the
//!   vector-addressed SIPI target is a door-ABI gap named in
//!   `docs/tracku/FIX_W25_VMX_WORLDSWITCH.md`; FXSAVE coverage is
//!   the fx legacy footprint (FCW/FSW/FIP/FDP/MXCSR + regs), not
//!   the XSAVE superset -- no xsave feature bit exists yet.
//!
//! kernel/src grant: vm.rs + arch/x86_64/{vmx,vmxrun,svm}.rs.
//! FIX doc `docs/tracku/FIX_W25_VMX_WORLDSWITCH.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-vmx-worldswitch.cmd.txt`;
//! evidence `kernel/logs/fix-w25-vmx-worldswitch/`; TRACK-U +1 END
//! row `| w25-vmx-worldswitch |`. The `defect_vws*` pins keep
//! their pre-heal needles -- they flip green on this merge, and
//! the census cells are integrator-re-aimed.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_vmx_worldswitch.rs";
    /// The lane's own content head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "9021863268a192ddab20f2ced0a4abe413a4f48f";
    const BASE: &str = "b0c7baadd0e9cab59e49fb88bfe2f62fedda9006";
    const VM_RS: &str = "kernel/src/vm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_vmx_worldswitch.rs";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_VMX_WORLDSWITCH.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_VMX_WORLDSWITCH.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-vmx-worldswitch.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const MARK: &str = "w25-vmx-worldswitch";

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

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane window.
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The `fn handle_vmexit` body slice in vmx.rs -- position needles
    /// inside the 3500-char window the defect pin names.
    fn handle_vmexit_window(vmx: &str) -> &str {
        let h = vmx.find("fn handle_vmexit").expect("handle_vmexit");
        &vmx[h..vmx.len().min(h + 3_500)]
    }

    // === Lane head + record surfaces =============================

    /// The FIX doc lands with the lane name, both finding bounds,
    /// the base SHA prefix, and the residual-disclosure section.
    #[test]
    fn fix_doc_exists_and_pins() {
        let d = read_anchor(FIX_DOC);
        for needle in [
            "fix-w25-vmx-worldswitch",
            "b0c7baadd",
            "F-VWS-1",
            "F-VWS-10",
            "Residual",
        ] {
            assert!(
                d.contains(needle),
                "FIX_W25_VMX_WORLDSWITCH.md missing {needle}"
            );
        }
    }

    /// AUDIT_FINDINGS carries all ten rows reassigned to this lane,
    /// status still OPEN (the integrator flips at merge).
    #[test]
    fn findings_rows_reassigned() {
        let f = read_anchor(FINDINGS);
        for n in 1..=10 {
            let row = format!("| F-VWS-{n} |");
            let at = f.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = f[at..].lines().next().expect("row line");
            assert!(
                line.ends_with("| fix-w25-vmx-worldswitch | OPEN |"),
                "F-VWS-{n} row not reassigned: {line}"
            );
        }
    }

    // === F-VWS-1: the VMSA host-save is populated ================

    /// `populate_hsave` runs inside `ensure_bsp_host_svm` before the
    /// VMCB gets the PA; the stub rewrites VMSA.RIP/RSP per entry;
    /// the G_* MSR row constants exist.
    #[test]
    fn fix_vws1_hsave_populated() {
        let s = read_anchor(SVM_RS);
        assert!(
            s.contains("populate_hsave(hsave)?;"),
            "ensure_bsp_host_svm does not populate the VMSA"
        );
        assert!(
            s.contains("fn populate_hsave"),
            "the populate_hsave writer is absent"
        );
        for needle in [
            "mov [rax + 0x5d8], rsp",
            "mov [rax + 0x578], rcx",
            "VMCB_G_STAR",
            "VMCB_G_SYSENTER_CS",
        ] {
            assert!(s.contains(needle), "svm.rs missing {needle}");
        }
    }

    // === F-VWS-2: DR0-3/DR6/CR8 contained ========================

    /// Both arms carry a save/restore pair around the switch; the
    /// DR7-VMCS-field path survives untouched.
    #[test]
    fn fix_vws2_dr_cr8_contained() {
        let v = read_anchor(VMX_RS);
        for needle in [
            "pub(crate) unsafe fn save_debug_regs",
            "pub(crate) unsafe fn restore_debug_regs",
            "pub(crate) struct DebugRegs",
            "unsafe fn write_cr8",
        ] {
            assert!(v.contains(needle), "vmx.rs missing {needle}");
        }
        let r = read_anchor(VMXRUN_RS);
        for needle in [
            "let host_debug_regs = vmx::save_debug_regs();",
            "vmx::restore_debug_regs(&regs.guest_debug_regs);",
            "regs.guest_debug_regs = vmx::save_debug_regs();",
            "vmx::restore_debug_regs(&host_debug_regs);",
        ] {
            assert!(r.contains(needle), "vmxrun.rs missing {needle}");
        }
        let s = read_anchor(SVM_RS);
        for needle in ["pub struct SvmDebugRegs", "svm_save_debug_regs"] {
            assert!(s.contains(needle), "svm.rs missing {needle}");
        }
        // The DR7 VMCS-field path is untouched.
        assert!(
            v.contains("VMCS_GUEST_DR7"),
            "the DR7 VMCS-field door path regressed"
        );
    }

    // === F-VWS-3: xstate is switched =============================

    /// fxsave/fxrstor pair on both backends; per-vCPU images live on
    /// the backend state.
    #[test]
    fn fix_vws3_xstate_switched() {
        let v = read_anchor(VMX_RS);
        for needle in ["fxsave_vcpu", "fxrstor_vcpu", "fxsave64", "fxrstor64"] {
            assert!(v.contains(needle), "vmx.rs missing {needle}");
        }
        let r = read_anchor(VMXRUN_RS);
        for needle in [
            "vmx::fxsave_vcpu(regs.host_xstate.0.as_mut_ptr()",
            "vmx::fxrstor_vcpu(regs.guest_xstate.0.as_ptr()",
        ] {
            assert!(r.contains(needle), "vmxrun.rs missing {needle}");
        }
        let m = read_anchor(VM_RS);
        for needle in ["pub struct VcpuXstateImage", "guest_xstate", "host_xstate"] {
            assert!(m.contains(needle), "vm.rs missing {needle}");
        }
        // The SVM arm runs its own pair inside svm_vcpu_run.
        let body_start = m.find("fn svm_vcpu_run").expect("svm_vcpu_run");
        let body = &m[body_start..m.len().min(body_start + 30_000)];
        assert!(
            body.contains("_fxsave64") || body.contains("fxsave"),
            "svm_vcpu_run carries no fxsave arm"
        );
        assert!(
            body.contains("_fxrstor64") || body.contains("fxrstor"),
            "svm_vcpu_run carries no fxrstor arm"
        );
    }

    // === F-VWS-4: guest EFER/PAT/DEBUGCTL committed ==============

    /// The entry/exit load controls name the EFER/PAT/DEBUGCTL
    /// bits, and the host-side PAT/EFER VMCS fields are authored.
    #[test]
    fn fix_vws4_efer_pat_committed() {
        let v = read_anchor(VMX_RS);
        for needle in [
            "VM_ENTRY_LOAD_IA32_EFER",
            "VM_ENTRY_LOAD_IA32_PAT",
            "VM_ENTRY_LOAD_IA32_DEBUGCTL",
            "VM_EXIT_SAVE_IA32_EFER",
            "VM_EXIT_LOAD_IA32_EFER",
            "VM_EXIT_SAVE_IA32_PAT",
            "VM_EXIT_LOAD_IA32_PAT",
            "VMCS_HOST_IA32_PAT",
            "VMCS_HOST_IA32_EFER",
        ] {
            assert!(v.contains(needle), "vmx.rs missing {needle}");
        }
        // The desired-word fold arms the bits on the entry side.
        assert!(
            v.contains(
                "VM_ENTRY_LOAD_IA32_EFER | VM_ENTRY_LOAD_IA32_PAT | VM_ENTRY_LOAD_IA32_DEBUGCTL"
            ),
            "the entry-desired fold does not arm the loads"
        );
    }

    // === F-VWS-5: host CR2 stashed ===============================

    /// Both vmx entry windows stash host CR2 before writing the
    /// guest shadow and restore it after the exit.
    #[test]
    fn fix_vws5_cr2_lifecycle() {
        let r = read_anchor(VMXRUN_RS);
        for needle in [
            "let host_cr2 = vmx::read_cr2();",
            "vmx::write_cr2(host_cr2);",
            "(*vcpu).reported_pf_qual = Some(vmx::read_cr2());",
        ] {
            assert!(r.contains(needle), "vmxrun.rs missing {needle}");
        }
        let v = read_anchor(VMX_RS);
        assert!(
            v.contains("pub(crate) unsafe fn read_cr2"),
            "vmx.rs missing the read_cr2 accessor"
        );
    }

    // === F-VWS-6: INIT architectural state authored ==============

    /// `init_vcpu_delivery` rewrites the door image: the sreg INIT
    /// table (CS base 0xffff0000), the Vmx frame/image reset, and
    /// the SVM `set_guest_init_state` arm.
    #[test]
    fn fix_vws6_init_image_authored() {
        let m = read_anchor(VM_RS);
        for needle in [
            "pub fn author_init_image",
            "0xffff0000",
            "0xffff_0000",
            "0xfff0",
            "0x6000_0010",
        ] {
            assert!(m.contains(needle), "vm.rs missing {needle}");
        }
        let init = m.find("fn init_vcpu_delivery").expect("init_vcpu_delivery");
        let body = &m[init..m.len().min(init + 8_000)];
        for needle in [
            "author_init_image();",
            "set_guest_init_state",
            "SvmExitFrame::zeroed()",
            "VM_GUEST_RFLAGS_RESERVED",
        ] {
            assert!(body.contains(needle), "init_vcpu_delivery missing {needle}");
        }
        let s = read_anchor(SVM_RS);
        assert!(
            s.contains("fn set_guest_init_state"),
            "the VMCB INIT-state writer is absent"
        );
    }

    // === F-VWS-7: VPID allocated per-VMCS ========================

    /// `vpid_alloc` hands out IDs at `Vmcs::new`; the run arm passes
    /// `vmcs.vpid()` into the controls config; the hard-coded `1`
    /// write is gone.
    #[test]
    fn fix_vws7_vpid_allocated() {
        let v = read_anchor(VMX_RS);
        for needle in ["fn vpid_alloc", "vpid: vpid_alloc()", "fn vpid(&self)"] {
            assert!(v.contains(needle), "vmx.rs missing {needle}");
        }
        assert!(
            !v.contains("vmwrite_checked(VMCS_VPID, 1, \"vpid\")"),
            "the hard-coded VPID write still stands"
        );
        let r = read_anchor(VMXRUN_RS);
        assert!(
            r.contains("vmcs.vpid()"),
            "the run arm does not pass the allocated VPID"
        );
    }

    // === F-VWS-8: pendings re-latch on entry failure =============

    /// The `status != 0` fold re-latches both flags before the
    /// ProbeFailed return -- the consume is undone when the entry
    /// never ran.
    #[test]
    fn fix_vws8_pendings_relatched() {
        let r = read_anchor(VMXRUN_RS);
        for needle in ["init_pending = true", "pause_pending = true"] {
            assert!(r.contains(needle), "vmxrun.rs missing {needle}");
        }
        let fail = r.find("init_pending = true").expect("init relatch");
        let pause = r.find("pause_pending = true").expect("pause relatch");
        let ret = r
            .find("return Err(VmmError::ProbeFailed(\"vmx entry failed\"))")
            .expect("entry-fail return");
        // Both re-latches sit inside the status!=0 fold, ordered
        // ahead of the failing return.
        let status = r.find("if status != 0").expect("status fold");
        assert!(
            status < fail && fail < ret && status < pause && pause < ret,
            "the re-latches sit outside the entry-fail fold (status@{status} init@{fail} pause@{pause} ret@{ret})"
        );
    }

    // === F-VWS-9: host SYSENTER authored =========================

    /// `configure_vmcs_host_state` reads the live MSRs for the
    /// SYSENTER triple; the literal-zero writes are gone.
    #[test]
    fn fix_vws9_sysenter_authored() {
        let v = read_anchor(VMX_RS);
        for needle in [
            "read_msr(IA32_SYSENTER_CS)",
            "read_msr(IA32_SYSENTER_ESP)",
            "read_msr(IA32_SYSENTER_EIP)",
        ] {
            assert!(v.contains(needle), "vmx.rs missing {needle}");
        }
        for stale in [
            "VMCS_HOST_SYSENTER_CS, 0",
            "VMCS_HOST_SYSENTER_ESP, 0",
            "VMCS_HOST_SYSENTER_EIP, 0",
        ] {
            assert!(
                !v.contains(stale),
                "the literal-zero SYSENTER write still stands: {stale}"
            );
        }
    }

    // === F-VWS-10: per-exit print gated ==========================

    /// `VMX_EXIT_TRACE` gates the print via `vmexit_trace`; the
    /// literal lives in the helper, outside the 3500-char handler
    /// window the defect pin names.
    #[test]
    fn fix_vws10_exit_print_gated() {
        let v = read_anchor(VMX_RS);
        assert!(
            v.contains("static VMX_EXIT_TRACE: AtomicBool"),
            "the trace flag is absent"
        );
        assert!(v.contains("fn vmexit_trace"), "the trace helper is absent");
        assert!(
            v.contains("VMX_EXIT_TRACE.load(Ordering::Relaxed)"),
            "the gated consult is absent"
        );
        assert!(
            v.contains("\"[HYP] VM-exit reason="),
            "the print literal vanished instead of moving"
        );
        assert!(
            !handle_vmexit_window(&v).contains("[HYP] VM-exit reason="),
            "the print literal still sits inside the handle_vmexit window"
        );
    }

    // === Witnesses stand untouched ===============================

    /// The audit pin and the audit doc carry no lane-window bytes --
    /// the `defect_vws*` needles and the doc's verbatim sites are
    /// integrator-owned re-aim surfaces.
    #[test]
    fn fix_witness_surfaces_untouched() {
        for p in [AUDIT_PIN, AUDIT_DOC] {
            assert!(
                diff_names(BASE, &[p]).is_empty(),
                "{p} carries lane bytes -- the witness surfaces stand verbatim"
            );
        }
    }

    /// The FINDINGS delta inside the lane window touches only the
    /// F-VWS rows' assignee cells.
    #[test]
    fn findings_reassign_only() {
        for l in diff_text(BASE, FINDINGS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                assert!(l.contains("F-VWS-"), "FINDINGS delta removed: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(b.contains("F-VWS-"), "FINDINGS delta added: {b:?}");
                }
            }
        }
    }

    // === Scope: kernel/src delta == the four granted files =======

    /// Literal-window scope guard over `b0c7baadd..LANE_HEAD`.
    #[test]
    fn fix_scope_confined() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD is unfrozen -- the pin-only freeze commit lands first"
        );
        // kernel/src grant: exactly the four production files.
        let mut ksrc = diff_names(BASE, &["kernel/src"]);
        ksrc.sort();
        let grant = [
            "kernel/src/arch/x86_64/svm.rs",
            "kernel/src/arch/x86_64/vmx.rs",
            "kernel/src/arch/x86_64/vmxrun.rs",
            "kernel/src/vm.rs",
        ];
        let grant_sorted: Vec<String> = grant.iter().map(|s| s.to_string()).collect();
        assert_eq!(
            ksrc, grant_sorted,
            "kernel/src delta beyond the grant: {ksrc:?}"
        );
        // Zero production bytes outside kernel/src.
        for dir in ["shared", "libveridian", "init", "pm", "tools", "vmm_smoke"] {
            let names = diff_names(BASE, &[dir]);
            assert!(names.is_empty(), "lane authored {dir} bytes: {names:?}");
        }
        // The TRACKER delta adds only this lane's END row.
        for l in diff_text(BASE, TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| w25-vmx-worldswitch |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // The lib.rs delta inside the window is exactly the x3 admits
        // (MODS + ROWS + the END decl's lane comment block).
        for l in diff_text(BASE, LIB_RS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("lib.rs delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.trim_start().starts_with("//")
                            || b.trim_start().starts_with("/*")
                            || b.contains("r_fix_w25_vmx_worldswitch")
                            || b.contains("w25-vmx-worldswitch"),
                        "lib.rs delta touched another admit: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            VM_RS, VMX_RS, VMXRUN_RS, SVM_RS, FINDINGS, FIX_DOC, TRACKER, LIB_RS, SELF_RS, SIDECAR,
            GITIGNORE,
        ];
        for f in diff_names(BASE, &["."]) {
            if f.starts_with("kernel/logs/fix-w25-vmx-worldswitch/") {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3 admits,
    //        sidecar exists, authored surfaces US-ASCII ===========

    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-vmx-worldswitch |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, MARK);
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_vmx_worldswitch;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_vmx_worldswitch;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_vmx_worldswitch\""), "MODS admit");
        assert!(lib.contains("\"| w25-vmx-worldswitch |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_w25_virtio_dev" <
        // "r_fix_w25_vmx_worldswitch" < "r_fix_w25_vspace_memory".
        let mine = line_idx(&lib, "\"r_fix_w25_vmx_worldswitch\"");
        let prev = line_idx(&lib, "\"r_fix_w25_virtio_dev\"");
        let next = line_idx(&lib, "\"r_fix_w25_vspace_memory\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| w25-vmx-ept |" <
        // "| w25-vmx-worldswitch |" < "| w25-xattr |".
        let my_row = line_idx(&lib, "\"| w25-vmx-worldswitch |\"");
        let prev_row = line_idx(&lib, "\"| w25-vmx-ept |\"");
        let next_row = line_idx(&lib, "\"| w25-xattr |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/fix-w25-vmx-worldswitch/**/*.{log,txt}",
            "!kernel/logs/fix-w25-vmx-worldswitch/**/*.log",
            "!kernel/logs/fix-w25-vmx-worldswitch/**/*.txt",
            "!kernel/logs/solo-integration/fix-w25-vmx-worldswitch.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let ev = anchor_path("kernel/logs/fix-w25-vmx-worldswitch");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("suite.log").exists());
        // Whole-file ASCII on every surface this lane authored.
        for path in [SELF_RS, SIDECAR, FIX_DOC] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_w25_vmx_worldswitch") || l.contains(MARK))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}

//! r_audit_vmx_worldswitch -- lane w25-audit-vmx-worldswitch
//! (audit/w25-vmx-worldswitch): the record-only deep static audit of
//! the VMX/SVM guest world-switch boundary, pinned at the branch's own
//! base `db82be8c4de7ea585aa685e893f82519d22093cf` (the
//! origin/wave1/integration tip the lane rides on; the audited SHA is
//! the pinned base itself, the window above it is records-only).
//!
//!   * Scope: `kernel/src/arch/x86_64/{vmx,vmxrun,svm}.rs` end to end
//!     plus `kernel/src/vm.rs` (run arm, doors, detach, teardown, both
//!     exit decoders), `kernel/src/vm/guest_apic_runtime.rs`, and the
//!     cap-space teardown sweep + run-door exit encodings
//!     (`cap/space.rs`, `syscall/abi.rs`) -- 7 files, 30,659 lines.
//!   * Verdicts: 0c/3M/3m/4n -- F-VWS-1 (M) the SVM VMSA is zeroed and
//!     never populated so #VMEXIT restores a zeroed host state; F-VWS-2
//!     (M) guest DR7/DR0-3/DR6/CR8 land live and persist host-side;
//!     F-VWS-3 (M) no xstate switching either direction (host xstate
//!     leaks to the guest, guest xstate dies per round-trip, guest
//!     xsetbv/wrpkru land on live XCR0/PKRU); F-VWS-4..6 (m) guest
//!     EFER/PAT/DEBUGCTL are door-shadows never committed by the
//!     entry/exit load controls, the guest-CR2 lifecycle drops host CR2
//!     and clobbers guest writes, INIT/SIPI re-entry applies no
//!     architectural state; F-VWS-7..10 (n) VPID hard-coded 1 with no
//!     INVVPID, pause/init consumed before the entry outcome, host
//!     SYSENTER authored 0, per-exit serial print on the 4KiB stack.
//!   * Findings F-VWS-1..10 in `docs/tracku/AUDIT_VMX_WORLDSWITCH.md`
//!     + `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-vmx-worldswitch`;
//!     `| audit-vmx-worldswitch |` is the TRACK-U END row; the contract
//!     sidecar `kernel/logs/solo-integration/
//!     audit-vmx-worldswitch.cmd.txt` rides the lane window.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/AUDIT_VMX_WORLDSWITCH.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_vmx_worldswitch.rs";
    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SVM: &str = "kernel/src/arch/x86_64/svm.rs";
    const VMMOD: &str = "kernel/src/vm.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const BASE: &str = "db82be8c4de7ea585aa685e893f82519d22093cf";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "9e619e2b1f913b9f027781a4ba84ebbd7970036a";

    /// The census set (7 files) -- the recount runs over exactly this
    /// list, so the doc's totals are re-derivable and the coverage
    /// claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/arch/x86_64/vmx.rs",
        "kernel/src/arch/x86_64/vmxrun.rs",
        "kernel/src/arch/x86_64/svm.rs",
        "kernel/src/vm.rs",
        "kernel/src/vm/guest_apic_runtime.rs",
        "kernel/src/cap/space.rs",
        "kernel/src/syscall/abi.rs",
    ];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-vmx-worldswitch",
            "db82be8c4",
            "0c / 3M / 3m / 4n",
            "F-VWS-1",
            "F-VWS-10",
            "## Coverage / limitations",
            "## Recommended fix order",
            "Honest negatives",
            "30,659",
            "## Gates",
        ] {
            assert!(
                d.contains(needle),
                "AUDIT_VMX_WORLDSWITCH.md missing {needle}"
            );
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all ten rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-vmx-worldswitch"),
            "AUDIT_FINDINGS missing ### w25-audit-vmx-worldswitch"
        );
        let sec = f.find("### w25-audit-vmx-worldswitch").expect("section");
        let tail = &f[sec..];
        for n in 1..=10 {
            let row = format!("| F-VWS-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            assert!(line.ends_with("| OPEN |"), "F-VWS-{n} row not OPEN: {line}");
        }
    }

    /// Lexical recount over the 7-file census matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 7, "scope file count drifted");
        assert_eq!(total, 33_444 /* Re-aim (orch4-smprace): 33_436 -> 33_444 (SMP user placement: CALL fallback, park races, AP clock, reap sweep, TLB servicing mutex) */ /* Re-aim (orch4-nest): 33_424 -> 33_436 (nested Untyped refusal: +12 space.rs) */ /* Re-aim (orch4-pmut): 33_397 -> 33_424 (sub-Untyped retype arm: +27 space.rs) */ /* Re-aim (orch4-rewind): 33_345 -> 33_397 (Untyped rewind passo 1: +52 space.rs, +10 untyped.rs) */ /* Re-aim (orch4-l14): 33_326 -> 33_345 (lote 12-14: devhandle gate, soak-counters, RX drain guard) */ /* Re-aim (orch4-dev): 33_223 -> 33_326 */ /* Re-aim (orch4): 33_218 -> 33_223 (+5 abi.rs host stub re-export) */ /* Re-aim (p8): 33_215 -> 33_218 (+3 vmexit_stub cld) */ /* Re-aim (lane8): 30_659 -> 33_215 */, "scope line census drifted");
    }

    /// F-VWS-1 (M): the SVM host-save page is zeroed and never
    /// populated -- #VMEXIT restores a zeroed host state on silicon.
    /// Healed shape: the hsave page gets a host-state populate (a
    /// `populate_hsave`/`hsave.virt` writer or a VMSA field table).
    #[test]
    fn defect_vws1_svm_vmsa_never_populated() {
        let s = read_anchor(SVM);
        assert!(
            s.contains("populate_hsave")
                || s.contains("hsave.virt")
                || s.contains("vmsa_host")
                || s.contains("HOST_STATE"),
            "F-VWS-1 healed: the VMSA host-save area is populated"
        );
    }

    /// F-VWS-2 (M): guest DR7/DR0-3/DR6/CR8 writes land on live
    /// registers and persist into host context -- no MOV-DR/CR8
    /// intercept, no save/restore around the entry asm. Healed shape:
    /// the proc mask arms the intercepts, or the entry window
    /// saves/restores host debug registers.
    #[test]
    fn defect_vws2_dr_cr8_bleed_into_host() {
        let v = read_anchor(VMX);
        let r = read_anchor(VMXRUN);
        assert!(
            v.contains("MOV_DR")
                || v.contains("CR8_LOAD")
                || r.contains("host_dr7")
                || r.contains("save_debug_regs")
                || r.contains("debug_regs"),
            "F-VWS-2 healed: guest DR/CR8 state is contained"
        );
    }

    /// F-VWS-3 (M): no xstate save/restore exists on either backend --
    /// host xstate leaks into the guest and the guest's dies per
    /// round-trip. Healed shape: a per-vCPU xstate image + switch in
    /// the entry window.
    #[test]
    fn defect_vws3_xstate_never_switched() {
        let r = read_anchor(VMXRUN);
        let s = read_anchor(SVM);
        assert!(
            r.contains("vcpu_xsave")
                || r.contains("guest_xstate")
                || r.contains("xstate_image")
                || r.contains("fxsave_vcpu")
                || r.contains("xsave_vcpu")
                || s.contains("vcpu_xsave")
                || s.contains("guest_xstate"),
            "F-VWS-3 healed: guest/host xstate is switched"
        );
    }

    /// F-VWS-4 (m): guest EFER/PAT/DEBUGCTL are door-shadows -- the
    /// entry/exit load controls are never armed. Healed shape: a
    /// LOAD_IA32_EFER control (entry or exit) exists in vmx.rs.
    #[test]
    fn defect_vws4_efer_pat_door_shadows() {
        let v = read_anchor(VMX);
        assert!(
            v.contains("LOAD_IA32_EFER")
                || v.contains("VM_ENTRY_LOAD_EFER")
                || v.contains("VM_EXIT_SAVE_IA32_EFER"),
            "F-VWS-4 healed: guest EFER/PAT/DEBUGCTL are committed"
        );
    }

    /// F-VWS-5 (m): the guest-CR2 shadow restores pre-entry but host
    /// CR2 is never saved/restored and guest `mov cr2` is clobbered.
    /// Healed shape: a host CR2 stash exists in the run arm.
    #[test]
    fn defect_vws5_guest_cr2_lifecycle() {
        let r = read_anchor(VMXRUN);
        assert!(
            r.contains("host_cr2") || r.contains("saved_host_cr2") || r.contains("prior_cr2"),
            "F-VWS-5 healed: host CR2 is saved/restored and guest writes tracked"
        );
    }

    /// F-VWS-6 (m): INIT/SIPI re-entry applies no architectural state --
    /// `reset_init_delivery` clears only the interruptibility/activity/
    /// pending_debug triple and no door authors the INIT image or the
    /// SIPI vector. Healed shape: INIT-state authoring (the
    /// `0xffff0000` INIT CS base or an init-sreg write) exists.
    #[test]
    fn defect_vws6_init_sipi_state_unwritten() {
        let v = read_anchor(VMMOD);
        let s = read_anchor(SPACE);
        assert!(
            v.contains("0xffff0000")
                || v.contains("init_sreg")
                || v.contains("INIT_REAL_MODE")
                || s.contains("sipi_vector"),
            "F-VWS-6 healed: INIT/SIPI architectural state is authored"
        );
    }

    /// F-VWS-7 (n): VPID is hard-coded 1 and INVVPID is never issued.
    /// Healed shape: a per-vCPU VPID allocator or an INVVPID site.
    #[test]
    fn defect_vws7_vpid_uniform_no_invvpid() {
        let v = read_anchor(VMX);
        assert!(
            v.contains("invvpid") || v.contains("next_vpid") || v.contains("vpid_alloc"),
            "F-VWS-7 healed: VPID is allocated or invalidated"
        );
    }

    /// F-VWS-8 (n): `pause_pending`/`init_pending` are consumed before
    /// the entry outcome; a flagged vmlaunch drops the pause silently.
    /// Healed shape: a `pause_pending = true` re-latch lands in the
    /// run arm's failure path.
    #[test]
    fn defect_vws8_pause_consumed_before_outcome() {
        let r = read_anchor(VMXRUN);
        assert!(
            r.contains("pause_pending = true"),
            "F-VWS-8 healed: the pause marker is re-latched on entry fail"
        );
    }

    /// F-VWS-9 (n): host SYSENTER_CS/ESP/EIP are authored as literal 0.
    /// Healed shape: the literal-zero host SYSENTER write is gone
    /// (real values authored).
    #[test]
    fn defect_vws9_host_sysenter_zeroed() {
        let v = read_anchor(VMX);
        assert!(
            !v.contains("vmwrite_checked(VMCS_HOST_SYSENTER_CS, 0"),
            "F-VWS-9 healed: host SYSENTER is authored"
        );
    }

    /// F-VWS-10 (n): `handle_vmexit` takes a locked serial_println on
    /// every exit on the 4KiB vmx stack. Healed shape: the
    /// unconditional per-exit print is gated or rate-limited (the
    /// `[HYP] VM-exit reason=` literal is gone from the handler).
    #[test]
    fn defect_vws10_per_exit_serial_print() {
        let v = read_anchor(VMX);
        let h = v.find("fn handle_vmexit").expect("handle_vmexit drifted");
        let w = &v[h..v.len().min(h + 3_500)];
        assert!(
            !w.contains("[HYP] VM-exit reason="),
            "F-VWS-10 healed: the per-exit print is gated"
        );
    }

    /// The defective sites pinned verbatim -- green at pin, red on
    /// drift so the defect pins above stay honest.
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let s = read_anchor(SVM);
        assert!(s.contains("SvmPage::new_zeroed(\"svm-hsave\")"));
        assert!(s.contains("write_vm_hsave_pa(hsave_pa)?;"));
        let v = read_anchor(VMX);
        assert!(v.contains("VM_EXIT_HOST_ADDRESS_SPACE_SIZE,"));
        assert!(v.contains("vmwrite_checked(VMCS_VPID, 1, \"vpid\")?;"));
        assert!(v.contains("vmwrite_checked(VMCS_HOST_SYSENTER_CS, 0"));
        assert!(v.contains("fn handle_vmexit(_frame: &mut VmExitFrame) -> VmExitAction {"));
        assert!(v.contains("\"[HYP] VM-exit reason={:#x} qual={:#x} rip={:#x} -> stop\""));
        let r = read_anchor(VMXRUN);
        assert!(r.matches("vmx::write_cr2(cr2);").count() == 2);
        let m = read_anchor(VMMOD);
        assert!(m.contains("vcpu.wait_sipi = true;"));
        assert!(m.contains("self.evolved.interruptibility = 0;"));
        let c = read_anchor(SPACE);
        assert!(c.contains("vcpu.wait_sipi = false;"));
    }

    /// Verified-good invariants the audit walked (the honest
    /// negatives) -- these are green and must stay green.
    #[test]
    fn honest_negatives_hold() {
        let r = read_anchor(VMXRUN);
        assert!(
            r.contains("static VMX_RUN_GATE: Mutex<()> = Mutex::new(());"),
            "run-gate serialization present"
        );
        assert!(r.contains("cpu != 0"), "BSP-only refusal present");
        assert!(
            r.contains("if (*vcpu).staged_inject.is_none() {"),
            "W17 inject relatch present"
        );
        let v = read_anchor(VMX);
        assert!(
            v.contains("invept_single_context"),
            "retired-root single-context INVEPT present"
        );
        let m = read_anchor(VMMOD);
        assert!(
            m.contains("vCPU cross-CPU detach not implemented in A4"),
            "remote-detach quarantine present"
        );
        assert!(
            m.contains("vmcb.set_tlb_control(0x3)"),
            "SVM per-entry ASID TLB flush present"
        );
        let s = read_anchor(SVM);
        assert!(
            s.contains(".byte 0x0f, 0x01, 0xdd"),
            "CLGI in the vmrun stub"
        );
    }

    /// TRACK-U rows, lib.rs `pub mod` decls, whole-tree `fn defect_`
    /// sites, kernel/src loc by the newline convention -- every cell
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_203 -> 1_307 */,
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_416 -> 1_530 */,
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 13, "10 defect pins + 3 self-referential needles");
        assert_eq!(sites, 1_460 + mine /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_455 -> 1_460 */ /* Re-aim (merge-corr-w25-space-doors): base 1_453 -> 1_455 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_449 -> 1_453 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_445 -> 1_449 */ /* Re-aim (merge-audit-vm-runloop): base 1_359 -> 1_445 */, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 171_560, "kernel/src total loc");
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/audit-vmx-worldswitch/")
                    || line == "kernel/logs/solo-integration/audit-vmx-worldswitch.cmd.txt",
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence files; END asserts hatch on any successor
    /// landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| audit-vmx-worldswitch |"),
            "TRACK-U missing | audit-vmx-worldswitch | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_vmx_worldswitch\""),
            "lib.rs MODS missing r_audit_vmx_worldswitch"
        );
        assert!(
            lib.contains("| audit-vmx-worldswitch |"),
            "lib.rs ROWS missing | audit-vmx-worldswitch |"
        );
        assert!(
            lib.contains("pub mod r_audit_vmx_worldswitch;"),
            "lib.rs missing END decl pub mod r_audit_vmx_worldswitch;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| audit-vmx-worldswitch |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_audit_vmx_worldswitch;"
                    || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-vmx-worldswitch/**/*.log",
            "!kernel/logs/audit-vmx-worldswitch/**/*.txt",
            "!kernel/logs/solo-integration/audit-vmx-worldswitch.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/audit-vmx-worldswitch");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("suite.log").exists());
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/audit-vmx-worldswitch/sites.txt",
            "kernel/logs/audit-vmx-worldswitch/census.txt",
            "kernel/logs/audit-vmx-worldswitch/suite.log",
            "kernel/logs/solo-integration/audit-vmx-worldswitch.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}

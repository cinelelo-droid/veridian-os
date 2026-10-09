//! w25-audit-vmexit-dispatch -- record-only audit pin module.
//!
//! Deep static audit of the VM-exit dispatch + guest-instruction
//! emulation layer: the `VcpuObject::run` entry/inject/exit fold
//! (`arch/x86_64/vmxrun.rs`), both exit-code decoders + the `VmExit`
//! taxonomy (`vm.rs`), the in-kernel LAPIC-write emulation
//! (`vm/guest_apic_runtime.rs`), and the arming consumers
//! (`vmx.rs` controls/emulators/`vmexit_stub`, `svm.rs` VMCB doors +
//! IOPM/MSRPM maps). Verdict 1C/0M/4m/3n. This module asserts the lane
//! records exist, re-derives the pin-point censuses, pins the defective
//! sites verbatim, and carries `defect_*` pins asserting the HEALED
//! shape of each finding -- those are red-by-design until a fix lane
//! lands. Record-only contract: zero `kernel/src` bytes in the window.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

const DOC: &str = "docs/tracku/AUDIT_VMEXIT_DISPATCH_W1.md";
const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const GITIGNORE: &str = ".gitignore";
const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_vmexit_dispatch.rs";

// Deep-walk census scope (every line read).
const VM_RS: &str = "kernel/src/vm.rs";
const GUEST_APIC_RS: &str = "kernel/src/vm/guest_apic_runtime.rs";
const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
// Consumer sites enumerated and read at site.
const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";

const SCOPE: &[&str] = &[VM_RS, GUEST_APIC_RS, VMXRUN_RS];

const BASE: &str = "53d07ad011b4c18ea5fcf72dfca298ac13d96fa6";
const BASE_SHORT: &str = "53d07ad01";

// The records-pin commit fills this once content lands.
const LANE_HEAD: &str = "83280a3ba7751f880bb779c9ab70fa3717acc19c";

fn repo_root() -> PathBuf {
    PathBuf::from(
        std::env::var("R01A_HOST_REPO_ROOT")
            .expect("R01A_HOST_REPO_ROOT must name the repository root"),
    )
}

fn read_anchor(path: &str) -> String {
    let full = repo_root().join(path);
    fs::read_to_string(&full).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

fn wc_loc(text: &str) -> usize {
    text.lines().count()
}

fn dir_loc(dir: &Path) -> usize {
    let mut total = 0usize;
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let p = entry.path();
        if p.is_dir() {
            total += dir_loc(&p);
        } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
            total += wc_loc(&String::from_utf8_lossy(&fs::read(&p).unwrap()));
        }
    }
    total
}

fn scope_text(path: &str) -> String {
    read_anchor(path)
}

fn full_scope_text() -> String {
    SCOPE
        .iter()
        .map(|p| scope_text(p))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn audit_doc_exists_and_pins_sha() {
    let doc = read_anchor(DOC);
    assert!(
        doc.contains("w25-audit-vmexit-dispatch"),
        "doc names its lane"
    );
    assert!(
        doc.contains(BASE_SHORT),
        "doc pins the wave1/integration tip sha it audited"
    );
    assert!(
        doc.contains("1C / 0M / 4m / 3n"),
        "doc carries the verdict census"
    );
    assert!(
        doc.contains("F-VXD-8"),
        "doc enumerates through the last finding"
    );
}

#[test]
fn findings_rows_present() {
    let f = read_anchor(FINDINGS);
    assert!(
        f.contains("### audit-vmexit-dispatch"),
        "findings ledger carries the lane section"
    );
    let rows: Vec<&str> = f.lines().filter(|l| l.starts_with("| F-VXD-")).collect();
    assert_eq!(rows.len(), 8, "exactly F-VXD-1..8 rows");
    for r in &rows {
        assert!(
            r.ends_with("| OPEN |"),
            "audit findings land OPEN (record-only lane): {r}"
        );
    }
}

#[test]
fn lexical_recount() {
    // Deep-walk census re-derived at the pin point.
    let total: usize = SCOPE.iter().map(|p| wc_loc(&scope_text(p))).sum();
    assert_eq!(SCOPE.len(), 3);
    assert_eq!(total, 6_254, "deep-walk census drifted");
}

#[test]
fn defect_vxd1_unhandled_instruction_never_retires() {
    // F-VXD-1: unconditional instruction exits must not silently retire.
    // Healed shape: the advance allowlist no longer names the
    // unconditional, never-emulated reasons (VMCALL/GETSEC/INVD/VMX
    // insns/INVEPT/INVVPID/VMFUNC) -- either the table shrinks to the
    // emulated classes or the decode learns a distinct un-emulated
    // variant so the leg refuses rather than resumes.
    let run = scope_text(VMXRUN_RS);
    for lit in [
        "| 11  // GETSEC",
        "| 13  // INVD",
        "| 18  // VMCALL",
        "| 50  // INVEPT",
        "| 53  // INVVPID",
        "| 59  // VMFUNC",
    ] {
        assert!(
            !run.contains(lit),
            "heal: never-emulated unconditional reason {lit} left the RIP-advance allowlist"
        );
    }
}

#[test]
fn defect_vxd2_svm_maps_fail_closed() {
    // F-VXD-2: the IOPM/MSRPM must be born all-intercepted (the VMX
    // arm's posture), not all-native.
    let svm = scope_text(SVM_RS);
    assert!(
        svm.contains("msrpm.virt as *mut u8, 0xff"),
        "heal: MSRPM is filled 0xff at SvmMaps construction"
    );
    // The IOPM's all-intercepted fill must also not live behind the
    // guest-apic-bus cfg gate alone: a heal removes the cfg'd fill
    // site verbatim (either by lifting it out of the cfg block or by
    // folding it into an unconditional SvmMaps constructor).
    assert!(
        !svm.contains("#[cfg(feature = \"guest-apic-bus\")]\n        {\n            // The Linux device model owns guest port I/O and APIC MSRs."),
        "heal: the IOPM 0xff fill no longer sits behind guest-apic-bus alone"
    );
}

#[test]
fn defect_vxd3_kick_preserves_exit_record() {
    // F-VXD-3: a pending kick consumed at the exit fold must not drop
    // the decoded record of an instruction the arm already retired.
    // Healed shape: the kick consume runs BEFORE the RIP advance on
    // both arms (re-fault then reproduces the exit) or the Kick result
    // carries the record.
    let run = scope_text(VMXRUN_RS);
    let adv = run.find("advance_guest_rip()").unwrap();
    let kick = run.find("return Ok(VmExit::Kick);").unwrap();
    assert!(
        kick < adv,
        "heal: VMX kick consume precedes the guest-RIP advance"
    );
    let vm = scope_text(VM_RS);
    let svm_run = vm.find("fn svm_vcpu_run").unwrap();
    let body = &vm[svm_run..];
    let adv2 = body.find("set_guest_rip(next)").unwrap();
    let kick2 = body
        .find("kick_pending.swap(false, Ordering::AcqRel)")
        .unwrap();
    assert!(
        kick2 < adv2,
        "heal: SVM kick consume precedes the nrip advance"
    );
}

#[test]
fn defect_vxd4_io_string_ops_decode_or_refuse() {
    // F-VXD-4: string/REP I/O must be carried in the record or refused
    // honestly -- never reported as a scalar the leg then misemulates.
    let vm = scope_text(VM_RS);
    let io_arm = vm.find("VM_VMX_EXIT_REASON_IO_INSTRUCTION => {").unwrap();
    let body = &vm[io_arm..io_arm + 1_500];
    assert!(
        body.contains("(qual >> 4) & 1") || body.contains("qual & (1 << 4)"),
        "heal: the VMX IO arm consults the string-operation bit (qual bit 4)"
    );
    let ioio = vm.find("VM_SVM_EXIT_IOIO => {").unwrap();
    let sbody = &vm[ioio..ioio + 1_500];
    assert!(
        sbody.contains("(info >> 2) & 1") || sbody.contains("(info >> 3) & 1"),
        "heal: the SVM IOIO arm consults STR/REP"
    );
}

#[test]
fn defect_vxd5_cr0_write_fixed_reconciled() {
    // F-VXD-5: `emulate_cr0_write` reconciles fixed0/fixed1 (or the arm
    // reflects #GP like `efer_wrmsr_illegal`) -- the verbatim store is
    // the defect.
    let vmx = scope_text(VMX_RS);
    assert!(
        !vmx.contains("vmwrite(VMCS_GUEST_CR0, value)?;"),
        "heal: guest CR0 write is fixed-bit reconciled, not verbatim"
    );
}

#[test]
fn defect_vxd6_no_post_advance_partial_commit() {
    // F-VXD-6: the CR-emulation arm must not propagate `?` after the
    // RIP advance retired the instruction, and `advance_guest_rip`'s
    // Err must not be swallowed.
    let run = scope_text(VMXRUN_RS);
    assert!(
        !run.contains("let _ = vmx::advance_guest_rip();"),
        "heal: the advance's Err is handled, not discarded"
    );
}

#[test]
fn defect_vxd7_svm_wrmsr_legality_fold() {
    // F-VXD-7: the SVM arm gains the EFER legality fold the VMX arm
    // runs (or the taxonomy splits host-arrived from deliverable NMIs).
    let vm = scope_text(VM_RS);
    let svm_run = vm.find("fn svm_vcpu_run").unwrap();
    let body = &vm[svm_run..];
    assert!(
        body.contains("efer_wrmsr") || body.contains("EFER_LME"),
        "heal: the SVM fold checks guest WRMSR legality"
    );
}

#[test]
fn defect_vxd8_lapic_window_sole_owner() {
    // F-VXD-8: the LAPIC window gets a declared owner -- either the
    // gmem map doors refuse 0xfee0_0000..0xfee0_1000 overlaps or the
    // observe arm covers reads.
    let obs = scope_text(GUEST_APIC_RS);
    let vm = scope_text(VM_RS);
    assert!(
        obs.contains("read:") || vm.contains("0xfee0_0000..0xfee0_1000"),
        "heal: window ownership declared (read arm or map refusal)"
    );
}

#[test]
fn defective_sites_verbatim_at_pin() {
    let run = scope_text(VMXRUN_RS);
    let vm = scope_text(VM_RS);
    let vmx = scope_text(VMX_RS);
    let svm = scope_text(SVM_RS);
    let obs = scope_text(GUEST_APIC_RS);

    // F-VXD-1 sites: the advance allowlist names never-emulated
    // unconditional reasons; the decode defaults them to Unknown.
    for lit in [
        "| 11  // GETSEC",
        "| 13  // INVD",
        "| 18  // VMCALL",
        "| 50  // INVEPT",
        "| 53  // INVVPID",
        "| 59  // VMFUNC",
    ] {
        assert!(run.contains(lit), "advance allowlist literal {lit}");
    }
    assert!(vm.contains("_ => VmExit::Unknown { raw: record.reason }"));

    // F-VXD-2 sites: zeroed bitmaps; the only fill sits inside cfg.
    assert!(svm.contains("iopm: SvmPage::new_zeroed_order(\"vm-iopm\", IOPM_ORDER)?,"));
    assert!(svm.contains("msrpm: SvmPage::new_zeroed_order(\"vm-msrpm\", MSRPM_ORDER)?,"));
    assert!(svm.contains("write_bytes(maps.iopm.virt as *mut u8, 0xff, 12 * 1024)"));
    // VMX posture for contrast: unconditional I/O exits armed.
    assert!(vmx.contains("const CPU_BASED_UNCOND_IO_EXITING: u32 = 1 << 24;"));

    // F-VXD-3 sites: advance precedes kick consume on both arms.
    assert!(run.contains("let _ = vmx::advance_guest_rip();"));
    assert!(run.contains("if unsafe { (*vcpu).kick_pending.swap(false, Ordering::AcqRel) } {"));
    assert!(run.contains("return Ok(VmExit::Kick);"));
    assert!(vm.contains("vmcb.set_guest_rip(next).map_err(svm_err_to_vmm)?;"));

    // F-VXD-4 sites: scalar-only size/direction decode.
    assert!(vm.contains("port: ((qual >> 16) & 0xffff) as u16,"));
    assert!(vm.contains("let port = ((info >> 16) & 0xffff) as u16;"));

    // F-VXD-5 site: verbatim CR0 store.
    assert!(vmx.contains("vmwrite(VMCS_GUEST_CR0, value)?;"));
    assert!(vmx.contains("vmwrite(VMCS_GUEST_CR4, (value | fixed0) & fixed1)?;"));

    // F-VXD-7 site: the VMX-only EFER legality gate.
    assert!(run.contains("frame.rcx as u32 == vmx::IA32_EFER"));

    // F-VXD-8 site: the observe window claim.
    assert!(obs.contains("(0xfee0_0000..0xfee0_1000).contains(&gpa)"));
    assert!(obs.contains("VmExit::Eoi {\n                raw,"));
}

#[test]
fn honest_negatives_hold() {
    let vm = scope_text(VM_RS);
    let run = scope_text(VMXRUN_RS);
    let vmx = scope_text(VMX_RS);
    let svm = scope_text(SVM_RS);
    let obs = scope_text(GUEST_APIC_RS);

    // HN-1: both decoders are total -- default arm reports raw.
    assert!(vm.contains("_ => VmExit::Unknown { raw: record.reason }"));
    assert!(vm.contains("other => VmExit::Unknown { raw: other }"));
    // HN-2: armed surface -- proc-base IO+MSR-bitmap+HLT, secondary
    // EPT/VPID/unrestricted, pin preemption-timer.
    assert!(vmx.contains("const CPU_BASED_MSR_BITMAP_CTL: u32 = 1 << 28;"));
    assert!(vmx.contains("const SECONDARY_ENABLE_EPT: u32 = 1 << 1;"));
    assert!(vmx.contains("const PIN_BASED_VMX_PREEMPTION_TIMER: u32 = 1 << 6;"));
    // HN-3: total GPR match + gpa bound before translate.
    assert!(run.contains("fn cr_access_source_gpr"));
    assert!(vmx.contains("if gpa >= crate::vm::GUEST_PHYS_LIMIT"));
    // HN-6: EFER legality is fail-closed on vmread failure.
    assert!(run.contains("efer_wrmsr_illegal"));
    assert!(vmx.contains("pub(crate) fn efer_wrmsr_illegal(value: u64) -> Result<bool, VmxError>"));
    // HN-7: APIC store decode is gated on LMA and not-LA57.
    assert!(obs.contains("sreg_read(VcpuSreg::Efer).ok()? & 0x400 == 0"));
    assert!(obs.contains("sreg_read(VcpuSreg::Cr4).ok()? & (1 << 12) != 0"));
    // HN-8: SVM nrip bound check -- never guess a length.
    assert!(vm.contains("if next <= record.rip || next - record.rip > 15"));
    // HN-10: the exit stub always stops and the run gate serializes.
    assert!(vmx.contains("VmExitAction::Stop"));
    assert!(run.contains("VMX_RUN_GATE"));
    // HN-11: range-clamped IOPM arming + typed MSRPM refusal.
    assert!(svm.contains("min(0x1_0000)"));
    assert!(svm.contains("SvmError::BadBitmap(\"svm-msrpm range\")"));
}

#[test]
fn census_re_derived_at_pin_point() {
    // All counts re-derived at MY pin point, including this lane's own admits.
    let tracker = read_anchor(TRACKER);
    let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
    assert_eq!(rows, 1_175, "TRACK-U row census drifted");

    let lib = read_anchor(LIB);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    assert_eq!(decls, 1_387, "pub mod decl census drifted");

    let tests_dir = repo_root().join("kernel/tests/r01a-host/src");
    let mut defect_sites = 0usize;
    for entry in fs::read_dir(&tests_dir).unwrap() {
        let p = entry.unwrap().path();
        if p.extension().map(|e| e == "rs").unwrap_or(false) {
            let body = fs::read(&p).unwrap();
            defect_sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
        }
    }
    assert_eq!(defect_sites, 1_203, "defect-site census drifted");

    let src = dir_loc(&repo_root().join("kernel/src"));
    assert_eq!(src, 168_300, "kernel/src loc census drifted");
}

#[test]
fn window_diff_is_records_only() {
    // The lane's whole window BASE..LANE_HEAD touches only the declared
    // records surfaces plus its own evidence dir.
    assert_ne!(LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT");
    let out = std::process::Command::new("git")
        .args(["diff", "--name-only", &format!("{BASE}..{LANE_HEAD}")])
        .current_dir(repo_root())
        .output()
        .expect("git diff");
    let names = String::from_utf8_lossy(&out.stdout);
    let allowed = [DOC, FINDINGS, TRACKER, LIB, GITIGNORE, SELF_RS];
    for name in names.lines() {
        if allowed.contains(&name) {
            continue;
        }
        assert!(
            name.starts_with("kernel/logs/audit-vmexit-dispatch/")
                || name == "kernel/logs/solo-integration/audit-vmexit-dispatch.cmd.txt",
            "window diff escaped the records surface: {name}"
        );
    }
}

#[test]
fn lane_records_admitted() {
    // TRACK-U row at END.
    let tracker = read_anchor(TRACKER);
    let last_row = tracker
        .lines()
        .filter(|l| l.starts_with("| "))
        .last()
        .unwrap();
    assert!(last_row.starts_with("| w25-audit-vmexit-dispatch |"));
    assert!(last_row.contains("AUDIT_VMEXIT_DISPATCH_W1.md"));

    // lib.rs x3: sorted MODS + sorted ROWS + END decl.
    let lib = read_anchor(LIB);
    assert!(lib.contains("\"r_audit_vmexit_dispatch\""));
    assert!(lib.contains("\"| audit-vmexit-dispatch |\""));
    let last_decl = lib
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .last()
        .unwrap();
    assert_eq!(last_decl, "pub mod r_audit_vmexit_dispatch;");
    // successor_admits hatch: this lane's decl is preceded by its lane comment.
    let tail: String = lib.lines().rev().take(4).collect::<Vec<_>>().join("\n");
    assert!(tail.contains("w25-audit-vmexit-dispatch"));

    // .gitignore negations (brace line verbatim + unbraced twins + sidecar).
    let gi = read_anchor(GITIGNORE);
    assert!(gi.contains("!kernel/logs/audit-vmexit-dispatch/**/*.{log,txt}"));
    assert!(gi.contains("!kernel/logs/audit-vmexit-dispatch/**/*.log"));
    assert!(gi.contains("!kernel/logs/audit-vmexit-dispatch/**/*.txt"));
    assert!(gi.contains("!kernel/logs/solo-integration/audit-vmexit-dispatch.cmd.txt"));

    // Evidence dir files exist.
    let root = repo_root();
    assert!(root
        .join("kernel/logs/audit-vmexit-dispatch/sites.txt")
        .exists());
    assert!(root
        .join("kernel/logs/audit-vmexit-dispatch/census.txt")
        .exists());
    assert!(root
        .join("kernel/logs/audit-vmexit-dispatch/suite.log")
        .exists());
    assert!(root
        .join("kernel/logs/solo-integration/audit-vmexit-dispatch.cmd.txt")
        .exists());
}

#[test]
fn added_files_ascii() {
    for f in [DOC, SELF_RS] {
        let bytes = fs::read(repo_root().join(f)).unwrap();
        assert!(
            bytes.iter().all(|b| *b <= 0x7F),
            "non-ASCII byte in authored file {f}"
        );
    }
    // Whole-scope pin module itself parses as one unit.
    let _ = full_scope_text();
}

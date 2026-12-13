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
            // Re-aim integrator post-#766: fix lane merged (PR #765) --
            // the flipped terminal is the honest successor state.
            r.ends_with("| OPEN |") || r.ends_with("| MERGED (PR #765) |"),
            "audit findings land OPEN or flipped-to-merged: {r}"
        );
    }
}

#[test]
fn lexical_recount() {
    // Deep-walk census re-derived at the pin point.
    let total: usize = SCOPE.iter().map(|p| wc_loc(&scope_text(p))).sum();
    assert_eq!(SCOPE.len(), 3);
    assert_eq!(total, 6_307 /* Re-aim integrator post-#765: F-VXD heals grew the 3-file spine */, "deep-walk census drifted");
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

    // Integrator heal post-#765 (F-VXD-1..8 CLOSED): defected-shape
    // asserts replaced by healed literals verified verbatim at the
    // merged tip.

    // F-VXD-1: the advance table names ONLY the emulated classes --
    // unconditional instruction exits re-fault at the same RIP.
    assert!(run.contains("fn exit_advances_rip(basic_reason: u64) -> bool {\n    use crate::vm as v;\n    matches!(\n        basic_reason,\n        v::VM_VMX_EXIT_REASON_CPUID\n            | v::VM_VMX_EXIT_REASON_HLT\n            | v::VM_VMX_EXIT_REASON_IO_INSTRUCTION\n            | v::VM_VMX_EXIT_REASON_RDMSR\n            | v::VM_VMX_EXIT_REASON_WRMSR\n            | v::VM_VMX_EXIT_REASON_CR_ACCESS\n    )"));
    for lit in [
        "| 11  // GETSEC",
        "| 13  // INVD",
        "| 18  // VMCALL",
        "| 50  // INVEPT",
        "| 53  // INVVPID",
        "| 59  // VMFUNC",
    ] {
        assert!(!run.contains(lit), "stale advance allowlist literal {lit}");
    }
    assert!(vm.contains("_ => VmExit::Unknown { raw: record.reason }"));

    // F-VXD-2: IOPM/MSRPM born default-deny on EVERY build (fill moved
    // out of the guest-apic-bus cfg arm).
    assert!(svm.contains("iopm: SvmPage::new_zeroed_order(\"vm-iopm\", IOPM_ORDER)?,"));
    assert!(svm.contains("msrpm: SvmPage::new_zeroed_order(\"vm-msrpm\", MSRPM_ORDER)?,"));
    assert!(svm.contains("core::ptr::write_bytes(maps.iopm.virt as *mut u8, 0xff, 12 * 1024);\n            core::ptr::write_bytes(maps.msrpm.virt as *mut u8, 0xff, 8 * 1024);"));
    assert!(vmx.contains("const CPU_BASED_UNCOND_IO_EXITING: u32 = 1 << 24;"));

    // F-VXD-3: kick consume precedes the RIP fold on both arms.
    assert!(run.contains("if unsafe { (*vcpu).kick_pending.swap(false, Ordering::AcqRel) } {\n        // w25-inj-fixes (F-INJ-4)"));
    assert!(run.contains("return Ok(VmExit::Kick);"));
    assert!(vm.contains("vmcb.set_guest_rip(next).map_err(svm_err_to_vmm)?;"));

    // F-VXD-4: string/REP I/O refused as Unknown{raw} on both decoders.
    assert!(vm.contains("if (info >> 2) & 1 != 0 || (info >> 3) & 1 != 0 {\n                return VmExit::Unknown { raw: info };"));
    assert!(vm.contains("if (qual >> 4) & 1 != 0 || (qual >> 5) & 1 != 0 {\n                return VmExit::Unknown { raw: qual };"));
    assert!(vm.contains("port: ((qual >> 16) & 0xffff) as u16,"));
    assert!(vm.contains("let port = ((info >> 16) & 0xffff) as u16;"));

    // F-VXD-5: the CR0 store is reconciled through the fixed windows;
    // the shadow keeps the authored word.
    assert!(vmx.contains("let effective = (value | (fixed0 & !(CR0_PE | CR0_PG)) | CR0_NE) & fixed1;"));
    assert!(vmx.contains("vmwrite(VMCS_GUEST_CR0, effective)?;"));
    assert!(vmx.contains("vmwrite(VMCS_CTRL_CR0_READ_SHADOW, value)?;"));
    assert!(vmx.contains("vmwrite(VMCS_GUEST_CR4, (value | fixed0) & fixed1)?;"));

    // F-VXD-6: the retire is the LAST fallible step; its Err propagates.
    assert!(run.contains("if !entry_failed && !w21_efer_gp && exit_advances_rip(ctx.basic_reason) {\n        vmx::advance_guest_rip()\n            .map_err(|e| vmx_err_to_vmm(e, \"guest rip advance failed\"))?;\n    }"));
    assert!(!run.contains("let _ = vmx::advance_guest_rip();"));

    // F-VXD-7: the SVM arm carries the EFER-WRMSR legality fold; the
    // #GP arm skips the NRIP fold.
    assert!(vm.contains("let svm_efer_gp = raw_exitcode == VM_SVM_EXIT_MSR\n        && record.exitinfo1 & 0x1 != 0\n        && record.rcx as u32 == 0xc000_0080"));
    assert!(vm.contains("efer_wrmsr_illegal((record.rdx << 32) | (record.rax & 0xffff_ffff))"));
    assert!(vm.contains("if svm_exit_advances_rip(raw_exitcode) && !svm_efer_gp {"));
    assert!(vm.contains("if svm_efer_gp {"));

    // F-VXD-8: map_range_typed refuses LAPIC-window overlaps under
    // guest-apic-bus -- the emulation sole-owns the window.
    assert!(vm.contains("let lapic_window: core::ops::Range<u64> = 0xfee0_0000..0xfee0_1000;\n            if gpa_base < lapic_window.end && gpa_base + len_bytes > lapic_window.start {"));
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
    assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_196 -> 1_307 */ /* Re-aim integrator post-#771: corr-tlb pin landed (+1 row/decl, +0 defect) */, "TRACK-U row census drifted");

    let lib = read_anchor(LIB);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_409 -> 1_530 */ /* Re-aim integrator post-#771 */, "pub mod decl census drifted");

    let tests_dir = repo_root().join("kernel/tests/r01a-host/src");
    let mut defect_sites = 0usize;
    for entry in fs::read_dir(&tests_dir).unwrap() {
        let p = entry.unwrap().path();
        if p.extension().map(|e| e == "rs").unwrap_or(false) {
            let body = fs::read(&p).unwrap();
            defect_sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
        }
    }
    assert_eq!(defect_sites, 1_316 /* Re-aim integrator post-#776 */, "defect-site census drifted");

    let src = dir_loc(&repo_root().join("kernel/src"));
    assert_eq!(src, 170_971 /* Re-aim integrator post-#778 */, "kernel/src loc census drifted");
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
    // Re-aim integrator post-#764/#765: successor rows appended after
    // this lane's -- hatch admits a legal successor at END.
    assert!(last_row.starts_with("| w25-audit-vmexit-dispatch |") || crate::successor_admits(last_row));
    assert!(last_row.contains("AUDIT_VMEXIT_DISPATCH_W1.md") || crate::successor_admits(last_row));

    // lib.rs x3: sorted MODS + sorted ROWS + END decl.
    let lib = read_anchor(LIB);
    assert!(lib.contains("\"r_audit_vmexit_dispatch\""));
    assert!(lib.contains("\"| audit-vmexit-dispatch |\""));
    let last_decl = lib
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .last()
        .unwrap();
    // Re-aim integrator post-#765: successor decl (r_fix_w25_vmexit_dispatch)
    // appended -- hatch admits it at END.
    assert!(last_decl == "pub mod r_audit_vmexit_dispatch;" || crate::successor_admits(last_decl.trim()));
    // Re-aim integrator post-#775: assert the lane comment sits
    // immediately above this lane's decl (tail windows keep drifting).
    let lines: Vec<&str> = lib.lines().collect();
    let dpos = lines.iter().position(|l| *l == "pub mod r_audit_vmexit_dispatch;").expect("decl");
    assert!(lines[dpos - 1].contains("w25-audit-vmexit-dispatch"), "lane comment not above decl");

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

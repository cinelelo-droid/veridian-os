//! w25-audit-vm-runloop -- record-only audit pin module.
//!
//! Deep static audit of the VMM run-loop + instruction-emulation
//! interior and the `SYS_VM_*`/`SYS_VCPU_*` door arms: the
//! `VcpuObject::run` entry/inject/exit folds on all three backends
//! (`vm.rs` ModelOnly + SVM arm, `arch/x86_64/vmxrun.rs` VMX arm),
//! the in-kernel LAPIC emulation commit path
//! (`vm/guest_apic_runtime.rs` + `guest_apic.rs`), the VMCB/VMCS
//! guest-state writers (`svm.rs`/`vmx.rs`), and the door arms +
//! cap/space helpers (`syscall/mod.rs`, `cap/space.rs` create /
//! inject / reset / init / teardown). Verdict 0c/1M/2m/4n. This
//! module asserts the lane records exist, re-derives the pin-point
//! censuses, pins the defective sites verbatim, and carries
//! `defect_*` pins asserting the HEALED shape of each finding --
//! those are red-by-design until a fix lane lands. Record-only
//! contract: zero `kernel/src` bytes in the window.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

const DOC: &str = "docs/tracku/AUDIT_VM_RUNLOOP.md";
const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const GITIGNORE: &str = ".gitignore";
const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_vm_runloop.rs";

// Deep-walk census scope (every line read).
const GUEST_APIC_RUNTIME_RS: &str = "kernel/src/vm/guest_apic_runtime.rs";
const GUEST_APIC_RS: &str = "kernel/src/guest_apic.rs";
const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";

const SCOPE: &[&str] = &[GUEST_APIC_RUNTIME_RS, GUEST_APIC_RS, VMXRUN_RS];

// Enumerated consumer sites read at site.
const VM_RS: &str = "kernel/src/vm.rs";
const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
const SPACE_RS: &str = "kernel/src/cap/space.rs";
const MOD_RS: &str = "kernel/src/syscall/mod.rs";
const HELPERS_RS: &str = "kernel/src/syscall/helpers.rs";

const BASE: &str = "d298fd2956fd2bb12763ed02c943ca9441116636";
const BASE_SHORT: &str = "d298fd295";

// The records-pin commit fills this once content lands.
const LANE_HEAD: &str = "7929a46294c0066482e65bd1d0bf6f3563d5b4e8";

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

/// The body of a col-0 free function (e.g. `fn svm_vcpu_run`), sliced
/// to the next col-0 `fn` boundary.
fn free_fn_body<'a>(text: &'a str, marker: &str) -> &'a str {
    let start = text.find(marker).unwrap_or_else(|| panic!("find {marker}"));
    let rest = &text[start..];
    let end = rest[1..].find("\nfn ").map(|i| i + 1).unwrap_or(rest.len());
    &rest[..end]
}

/// The body of a col-4 impl method (e.g. `    fn free_vcpu`), sliced
/// to the next col-4 `fn` boundary.
fn method_body<'a>(text: &'a str, marker: &str) -> &'a str {
    let start = text.find(marker).unwrap_or_else(|| panic!("find {marker}"));
    let rest = &text[start..];
    let end = rest[1..]
        .find("\n    fn ")
        .map(|i| i + 1)
        .unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn audit_doc_exists_and_pins_sha() {
    let doc = read_anchor(DOC);
    assert!(doc.contains("w25-audit-vm-runloop"), "doc names its lane");
    assert!(
        doc.contains(BASE_SHORT),
        "doc pins the wave1/integration tip sha it audited"
    );
    assert!(
        doc.contains("0c / 1M / 2m / 4n"),
        "doc carries the verdict census"
    );
    assert!(
        doc.contains("F-VR-7"),
        "doc enumerates through the last finding"
    );
}

#[test]
fn findings_rows_present() {
    let f = read_anchor(FINDINGS);
    assert!(
        f.contains("### audit-vm-runloop"),
        "findings ledger carries the lane section"
    );
    // F-VR-* prefixes collide across lanes -- count only rows inside
    // this lane's section.
    let section = &f[f.find("### audit-vm-runloop").expect("lane section")..];
    let rows: Vec<&str> = section
        .lines()
        .filter(|l| l.starts_with("| F-VR-"))
        .collect();
    assert_eq!(rows.len(), 7, "exactly F-VR-1..7 rows");
    for r in &rows {
        let id = r.split('|').nth(1).unwrap().trim();
        // Re-aim (merge-corr-w25-vcpu-lifecycle-order): F-VR-5/6/7 flips landed
        let want = if ["F-VR-1", "F-VR-2", "F-VR-3", "F-VR-4", "F-VR-5", "F-VR-6", "F-VR-7"].contains(&id) {
            /* Re-aim (merge-corr-w25-vmx-rip-order): F-VR-1 flip landed */
            "| MERGED |" /* Re-aim (merge-corr-w25-vcpu-pending-relatch): corr flips landed */
        } else {
            "| OPEN |"
        };
        assert!(r.ends_with(want), "finding {id} not {want}: {r}");
    }
}

#[test]
fn lexical_recount() {
    // Deep-walk census re-derived at the pin point.
    let total: usize = SCOPE.iter().map(|p| wc_loc(&scope_text(p))).sum();
    assert_eq!(SCOPE.len(), 3);
    assert_eq!(total, 2_348, "deep-walk census drifted"); /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 2_322 -> 2_348 (lifecycle heals across scope) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 2_305 -> 2_322 (vmxrun +17 heal) */
}

#[test]
fn defect_vr1_parked_rip_is_post_advance() {
    // F-VR-1: the parked regs.rip must carry the post-advance RIP --
    // the next entry's apply writes it into VMCS_GUEST_RIP verbatim
    // and `VcpuReg::Nrip` reads answer it. Healed shape: the image's
    // rip is folded AFTER `advance_guest_rip` (the trio sync moves
    // behind the retire, or a post-advance rip write re-folds it),
    // while F-VXD-6's last-fallible-step ordering is preserved.
    let run = scope_text(VMXRUN_RS);
    let adv = run.find("vmx::advance_guest_rip()").expect("advance call");
    let sync = run
        .find("vmx::sync_regs_from_vmcs(regs, &frame)")
        .expect("trio sync");
    assert!(
        adv < sync || run[adv..].contains("regs.rip"),
        "heal: the parked regs image carries the post-advance RIP"
    );
}

#[test]
fn defect_vr2_svm_vintr_bookkeeping_checked() {
    // F-VR-2: the VINTR bookkeeping writes go through the same
    // svm_err_to_vmm refusal path as every neighboring VMCB write --
    // a swallowed Err leaves a delivered V_IRQ armed for re-inject.
    let vm = scope_text(VM_RS);
    assert!(
        !vm.contains("let _ = vmcb.set_int_vector(0);"),
        "heal: V_IRQ vector clear propagates errors"
    );
    assert!(
        !vm.contains("let _ = vmcb.set_int_control(0);"),
        "heal: V_IRQ control clear propagates errors"
    );
}

#[test]
fn defect_vr3_svm_relatches_entry_pendings() {
    // F-VR-3: the SVM arm relatches init_pending/pause_pending on a
    // refused entry -- the VMX arm's F-VWS-8 shape.
    let vm = scope_text(VM_RS);
    let body = free_fn_body(&vm, "fn svm_vcpu_run");
    assert!(
        body.contains("init_pending = true"),
        "heal: a refused SVM entry relatches init_pending"
    );
    assert!(
        body.contains("pause_pending = true"),
        "heal: a refused SVM entry relatches pause_pending"
    );
}

#[test]
fn defect_vr4_model_arm_accounts_consumed_inject() {
    // F-VR-4: a staged inject committed by the door is either
    // delivered, counted, or left parked -- never consumed and
    // discarded uncounted.
    let vm = scope_text(VM_RS);
    assert!(
        !vm.contains("let _ = (staged_inject, staged_msr, staged_io, pending_vector);"),
        "heal: the model arm counts or preserves consumed inject state"
    );
}

#[test]
fn defect_vr5_teardown_scrubs_inject_designation() {
    // F-VR-5: vcpu teardown scrubs the irq_injection designation
    // cells (or re-keys them on a per-vcpu identity) so a reused
    // table_slot cannot inherit a dead vcpu's vector and a dead slot
    // cannot wedge the shared pending latch.
    let space = scope_text(SPACE_RS);
    let body = method_body(&space, "fn free_vcpu(");
    assert!(
        body.contains("inject_dest")
            || body.contains("pending_dest")
            || body.contains("irq_injection"),
        "heal: teardown scrubs or re-keys the inject designation"
    );
}

#[test]
fn defect_vr6_observe_commits_after_last_fallible() {
    // F-VR-6: the observe arm's shadow side-effects (eoi ISR retire,
    // send IPI delivery, config shadow writes) commit only after the
    // last fallible step -- the RIP write runs inside the critical
    // section or the side-effects stage behind it.
    let obs = scope_text(GUEST_APIC_RUNTIME_RS);
    assert!(
        !obs.contains(
            "drop(bus);\n    if complete {\n        if let Some(next) = next {\n            v.reg_write(VcpuReg::Rip, next)?;"
        ),
        "heal: side-effects commit after (or atomically with) the RIP write"
    );
}

#[test]
fn defect_vr7_asid_commits_after_provision() {
    // F-VR-7: `next_asid` bumps only once the fallible VMCB alloc has
    // succeeded -- a refused create cannot drain the bounded pool.
    let vm = scope_text(VM_RS);
    let alloc = vm.find("VmcbPage::new_zeroed()").expect("vmcb alloc");
    let bump = vm.find("*next_asid += 1").expect("asid bump");
    assert!(
        alloc < bump,
        "heal: the ASID counter commits after the fallible alloc"
    );
}

#[test]
fn defective_sites_verbatim_at_pin() {
    let run = scope_text(VMXRUN_RS);
    let vm = scope_text(VM_RS);
    let vmx = scope_text(VMX_RS);
    let obs = scope_text(GUEST_APIC_RUNTIME_RS);
    let space = scope_text(SPACE_RS);

    // F-VR-1: the trio sync sits BEFORE the retire; the entry apply
    // rewrites GUEST_RIP unconditionally and the Nrip arm answers the
    // parked rip.
    let sync = run.find("vmx::sync_regs_from_vmcs(regs, &frame)").unwrap();
    let adv = run.find("vmx::advance_guest_rip()").unwrap();
    assert!(sync < adv, "pin: sync precedes the retire");
    assert!(run.contains("vmx::apply_regs_to_vmcs(regs)"));
    assert!(vmx.contains("vmwrite_checked(VMCS_GUEST_RIP, regs.rip, \"guest_rip_regs\")?;"));
    assert!(vmx.contains("run AFTER `advance_guest_rip` so"));
    assert!(vm.contains("VcpuReg::Nrip => self.rip,"));

    // F-VR-2: the VINTR bookkeeping swallows both clears verbatim.
    // Re-aim (merge-corr-w25-vcpu-pending-relatch): F-VR-2 healed -- clears now propagate
    // through `svm_err_to_vmm` verbatim (evidence updated, not edited).
    assert!(vm.contains("vmcb.set_int_vector(0).map_err(svm_err_to_vmm)?;"));
    assert!(vm.contains("vmcb.set_int_control(0).map_err(svm_err_to_vmm)?;"));

    // F-VR-3: the SVM arm consumes init_pending/pause_pending and has
    // no relatch write anywhere in the arm.
    let body = free_fn_body(&vm, "fn svm_vcpu_run");
    assert!(body.contains("(*vcpu).init_pending = false;"));
    assert!(body.contains("(*vcpu).pause_pending = false;"));
    // Re-aim (merge-corr-w25-vcpu-pending-relatch): F-VR-3 healed -- the SvmEntryRelatch
    // drop guard relatches both pendings on refused entries (healed
    // evidence, not defect verbatim).
    assert!(body.contains("SvmEntryRelatch"));
    assert!(body.contains("init_pending = true"));
    assert!(body.contains("pause_pending = true"));

    // F-VR-4: the model arm consumes the staged machinery then
    // discards it verbatim.
    // Re-aim (merge-corr-w25-vcpu-pending-relatch): F-VR-4 healed -- consumed slots are
    // drained into the W17_MODEL_DROP census + serial log, not
    // discarded verbatim.
    assert!(vm.contains("W17_MODEL_DROP.fetch_add"));

    // F-VR-5: teardown clears the table slot + bus bits and touches
    // no irq_injection cell.
    // Re-aim (merge-corr-w25-vcpu-lifecycle-order): F-VR-5 healed -- the
    // teardown now scrubs the dying slot's inject designation
    // (healed evidence, not defect verbatim).
    let fv = method_body(&space, "fn free_vcpu(");
    assert!(fv.contains("vm.vcpu_table[table_slot] = None;"));
    assert!(fv.contains("bus.populated &= !(1 << table_slot);"));
    assert!(fv.contains("bus.reset_target(table_slot);"));
    assert!(fv.contains("inject_dest.compare_exchange"));
    assert!(fv.contains("pending_dest == Some(table_slot)"));

    // F-VR-6: side-effects commit under the lock; the RIP write is
    // the propagating step after drop(bus).
    // Re-aim (merge-corr-w25-vcpu-lifecycle-order): F-VR-6 healed -- the
    // fallible reg_write runs before the shadow commits (healed
    // evidence, not defect verbatim).
    assert!(obs.contains("v.reg_write(VcpuReg::Rip, next)?;"));
    assert!(!obs.contains(
        "drop(bus);\n    if complete {\n        if let Some(next) = next {\n            v.reg_write(VcpuReg::Rip, next)?;"
    ));

    // F-VR-7: the ASID counter bumps before the fallible alloc.
    // Re-aim (merge-corr-w25-vcpu-lifecycle-order): F-VR-7 healed -- the
    // bump now lands after the fallible legs succeed.
    let alloc = vm.find("VmcbPage::new_zeroed()").unwrap();
    let bump = vm.find("*next_asid += 1").unwrap();
    assert!(alloc < bump, "pin: the alloc precedes the bump");
}

#[test]
fn honest_negatives_hold() {
    let run = scope_text(VMXRUN_RS);
    let vm = scope_text(VM_RS);
    let vmx = scope_text(VMX_RS);
    let svm = scope_text(SVM_RS);
    let obs = scope_text(GUEST_APIC_RUNTIME_RS);
    let space = scope_text(SPACE_RS);
    let doors = scope_text(MOD_RS);
    let helpers = scope_text(HELPERS_RS);

    // HN-1: the kick consume precedes the RIP fold on both arms
    // (F-VXD-3 stays closed).
    let adv = run.find("vmx::advance_guest_rip()").unwrap();
    let kick = run.find("return Ok(VmExit::Kick);").unwrap();
    assert!(kick < adv, "VMX kick consume precedes the retire");
    let svm_run = free_fn_body(&vm, "fn svm_vcpu_run");
    let kick2 = svm_run.find("kick_pending.swap(false").unwrap();
    let adv2 = svm_run.find("set_guest_rip(next)").unwrap();
    assert!(kick2 < adv2, "SVM kick consume precedes the NRIP fold");

    // HN-2: the advance allowlist names only emulated classes.
    assert!(run.contains("fn exit_advances_rip(basic_reason: u64) -> bool {\n    use crate::vm as v;\n    matches!(\n        basic_reason,\n        v::VM_VMX_EXIT_REASON_CPUID\n            | v::VM_VMX_EXIT_REASON_HLT\n            | v::VM_VMX_EXIT_REASON_IO_INSTRUCTION\n            | v::VM_VMX_EXIT_REASON_RDMSR\n            | v::VM_VMX_EXIT_REASON_WRMSR\n            | v::VM_VMX_EXIT_REASON_CR_ACCESS\n    )"));
    assert!(vm.contains("svm_exit_advances_rip"));

    // HN-3: the EFER-`wrmsr` legality folds exist and fail closed.
    assert!(run.contains("efer_wrmsr_illegal"));
    assert!(vm.contains("let svm_efer_gp = raw_exitcode == VM_SVM_EXIT_MSR"));
    assert!(svm_run.contains("efer_wrmsr_illegal") && svm_run.contains("unwrap_or(true)"));

    // HN-4: the VCPU_RUN door refuses a >u8 cpu index before the
    // cast and enters the run gate first.
    assert!(doors.contains("if cpu_index >= 64 {"));
    assert!(doors.contains("enter_vcpu_run"));

    // HN-5: the inject arm gates occupancy before any write and reads
    // the designation before commit.
    assert!(vm.contains("self.irq_injection.pending_vector.is_some()"));
    assert!(space.contains("fn vm_inject_interrupt"));

    // HN-6: reset_delivery_epoch scrubs every designation cell --
    // the epoch boundary the F-VR-5 wedge defers to.
    assert!(vm.contains("pub fn reset_delivery_epoch"));
    assert!(vm.contains("self.irq_injection.pending_dest = None;"));
    assert!(vm.contains("INJECT_DEST_NONE"));

    // HN-7: the vcpu_create rollback frees the registry slot on
    // insert refusal.
    assert!(space.contains(
        "self.vcpus[(vcpu_id - 1) as usize].object = None;\n            return Err(err);"
    ));

    // HN-8: the Claim lifecycle restores its event on every
    // early-Err path via Drop.
    assert!(obs.contains("impl Drop for Claim"));
    assert!(obs.contains("failed(event)"));

    // HN-9: kick never spins on the vCPU latch.
    assert!(vm.contains("latch.try_lock()"));

    // HN-10: the staged-or-reported partition exists on both arms.
    assert!(vm.contains("pending_own"));
    assert!(vm.contains("pending_dest"));

    // HN-11: helpers.rs carries no VM-specific helpers.
    assert!(!helpers.contains("VcpuObject") && !helpers.contains("vmcb"));
}

#[test]
fn census_re_derived_at_pin_point() {
    // All counts re-derived at MY pin point, including this lane's own admits.
    let tracker = read_anchor(TRACKER);
    let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
    assert_eq!(
        rows, 1_248, /* Re-aim (merge-corr-w25-ld2-bootinfo): 1_236 -> 1_248 (+12 newer rows) */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_235 -> 1_236 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_234 -> 1_235 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_233 -> 1_234 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_232 -> 1_233 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_231 -> 1_232 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_230 -> 1_231 */ /* Re-aim (merge-corr-w25-space-doors): 1_229 -> 1_230 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_228 -> 1_229 */
        /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_227 -> 1_228 */
        /* audit-vm-runloop: +1 END row over merged tip 1,224 */
        "TRACK-U row census drifted"
    );

    let lib = read_anchor(LIB);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    assert_eq!(
        decls, 1_462, /* Re-aim (merge-corr-w25-ld2-bootinfo): 1_450 -> 1_462 (+12 newer decls) */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_449 -> 1_450 */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_448 -> 1_449 */ /* Re-aim (merge-rev-corr-ipc-doors): 1_447 -> 1_448 */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_446 -> 1_447 */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_445 -> 1_446 */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_444 -> 1_445 */ /* Re-aim (merge-corr-w25-space-doors): 1_443 -> 1_444 */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_442 -> 1_443 */
        /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_441 -> 1_442 */
        /* audit-vm-runloop: +1 END decl over merged tip 1,438 */
        "pub mod decl census drifted"
    );

    let tests_dir = repo_root().join("kernel/tests/r01a-host/src");
    let mut defect_sites = 0usize;
    for entry in fs::read_dir(&tests_dir).unwrap() {
        let p = entry.unwrap().path();
        if p.extension().map(|e| e == "rs").unwrap_or(false) {
            let body = fs::read(&p).unwrap();
            defect_sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
        }
    }
    assert_eq!(
        defect_sites,
        1_569, /* Re-aim (merge-corr-w25-ld2-bootinfo): 1_497 -> 1_569 (+72 sibling pin occurrences since last re-aim) */ /* Re-aim (merge-rev-corr-vcpu-pending-relatch): 1_492 -> 1_497 (+5 r_rev_corr_vcpu_pending_relatch pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-doors): 1_487 -> 1_492 (+5 r_rev_corr_ipc_doors pin occurrences) */ /* Re-aim (merge-rev-corr-lsr-doccell): 1_479 -> 1_487 (+8 r_rev_corr_lsr_doccell pin occurrences) */ /* Re-aim (merge-rev-corr-ipc-pairing): 1_473 -> 1_479 (+6 r_rev_corr_ipc_pairing pin occurrences) */ /* Re-aim (merge-rev-corr-cap-lifecycle-rev): 1_466 -> 1_473 (+2 r_corr_w25_space_doors +5 r_rev_corr_cap_lifecycle_rev pin occurrences) */ /* Re-aim (merge-corr-w25-vmx-rip-order): 1_462 -> 1_466 (+4 r_corr_w25_vmx_rip_order pin occurrences) */
        /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 1_458 -> 1_462 (+4 r_corr_w25_vcpu_pending_relatch pin occurrences) */
        /* audit-vm-runloop: +7 defect_* fns + this module's own census literal over merged tip 1,450 */
        "defect-site census drifted"
    );

    let src = dir_loc(&repo_root().join("kernel/src"));
    assert_eq!(
        src,
        174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */ /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals vm.rs/space.rs/guest_apic_runtime.rs, .rs-only) */, /* Re-aim (merge-corr-w25-vmx-rip-order): 174_007 -> 174_035 (+28 vmx/vmxrun rip-order heals) */ /* Re-aim (merge-corr-w25-space-doors): 174_035 -> 174_754 (+719 cap/space.rs door-arm heals, .rs-only) */
        /* Re-aim (merge-audit-vm-runloop): 173_804 -> 173_897 (corr-w25-ipc-pairing landed +93) */
        /* Re-aim (merge-corr-w25-pmm-freedoc): 173_897 -> 173_903 (+6 pmm.rs free() doc heal) */ /* Re-aim (merge-corr-w25-vcpu-pending-relatch): 173_903 -> 174_007 (+104 vm.rs pending-relatch heals) */
        /* audit-vm-runloop: zero kernel/src bytes; corr-w25-ipc-doors landed +223 */
        "kernel/src loc census drifted"
    );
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
            name.starts_with("kernel/logs/audit-vm-runloop/")
                || name == "kernel/logs/solo-integration/audit-vm-runloop.cmd.txt",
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
    assert!(last_row.starts_with("| audit-vm-runloop |") || crate::successor_admits(last_row));
    assert!(last_row.contains("AUDIT_VM_RUNLOOP.md") || crate::successor_admits(last_row));

    // lib.rs x3: sorted MODS + sorted ROWS + END decl.
    let lib = read_anchor(LIB);
    assert!(lib.contains("\"r_audit_vm_runloop\""));
    assert!(lib.contains("\"| audit-vm-runloop |\""));
    let last_decl = lib
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .last()
        .unwrap();
    assert!(
        last_decl == "pub mod r_audit_vm_runloop;" || crate::successor_admits(last_decl.trim())
    );
    let lines: Vec<&str> = lib.lines().collect();
    let dpos = lines
        .iter()
        .position(|l| *l == "pub mod r_audit_vm_runloop;")
        .expect("decl");
    assert!(
        lines[dpos - 1].contains("w25-audit-vm-runloop"),
        "lane comment not above decl"
    );

    // .gitignore negations (brace line verbatim + unbraced twins + sidecar).
    let gi = read_anchor(GITIGNORE);
    assert!(gi.contains("!kernel/logs/audit-vm-runloop/**/*.{log,txt}"));
    assert!(gi.contains("!kernel/logs/audit-vm-runloop/**/*.log"));
    assert!(gi.contains("!kernel/logs/audit-vm-runloop/**/*.txt"));
    assert!(gi.contains("!kernel/logs/solo-integration/audit-vm-runloop.cmd.txt"));

    // Evidence dir files exist.
    let root = repo_root();
    assert!(root.join("kernel/logs/audit-vm-runloop/sites.txt").exists());
    assert!(root
        .join("kernel/logs/audit-vm-runloop/census.txt")
        .exists());
    assert!(root.join("kernel/logs/audit-vm-runloop/suite.log").exists());
    assert!(root
        .join("kernel/logs/solo-integration/audit-vm-runloop.cmd.txt")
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

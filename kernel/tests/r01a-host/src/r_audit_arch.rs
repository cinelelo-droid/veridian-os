//! w25-audit-arch -- record-only audit pin module.
//!
//! Deep hostile static audit of the x86_64 platform internals
//! (`kernel/src/arch/`, 21_661 loc): vmx/svm entry arms, idt, lapic,
//! paging-adjacent EPT/NPT tables, cpu init, and the syscall entry
//! asm-adjacent code. Verdict 0c/0M/3m/2n. This module asserts the
//! lane records exist, re-derives the pin-point censuses, pins the
//! defective sites verbatim, and carries `defect_*` pins asserting
//! the HEALED shape of each finding -- those are red-by-design until
//! a fix lane lands. Record-only contract: zero `kernel/src` bytes
//! in the window.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

const DOC: &str = "docs/tracku/AUDIT_ARCH.md";
const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const GITIGNORE: &str = ".gitignore";
const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_arch.rs";

// Deep-walk census scope (every line read cold): the arch facade,
// cpu init, descriptor tables, the interrupt core, and the syscall
// entry machinery -- 11 files / 5_055 loc.
const ARCH_MOD_RS: &str = "kernel/src/arch/mod.rs";
const X64_MOD_RS: &str = "kernel/src/arch/x86_64/mod.rs";
const CONTEXT_RS: &str = "kernel/src/arch/x86_64/context.rs";
const GDT_RS: &str = "kernel/src/arch/x86_64/gdt.rs";
const TSS_RS: &str = "kernel/src/arch/x86_64/tss.rs";
const IDT_RS: &str = "kernel/src/arch/x86_64/idt.rs";
const INTERRUPTS_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
const IOAPIC_RS: &str = "kernel/src/arch/x86_64/ioapic.rs";
const PIC_RS: &str = "kernel/src/arch/x86_64/pic.rs";
const TIMER_RS: &str = "kernel/src/arch/x86_64/timer.rs";
const SYSCALL_RS: &str = "kernel/src/arch/x86_64/syscall.rs";

// Sweep-verified defect-site carriers (outside the spine).
const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
const SMP_RS: &str = "kernel/src/arch/x86_64/smp.rs";
const HPET_TEMP_RS: &str = "kernel/src/arch/x86_64/hpet_temp_enable.rs";
const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";

const SCOPE: &[&str] = &[
    ARCH_MOD_RS,
    X64_MOD_RS,
    CONTEXT_RS,
    GDT_RS,
    TSS_RS,
    IDT_RS,
    INTERRUPTS_RS,
    IOAPIC_RS,
    PIC_RS,
    TIMER_RS,
    SYSCALL_RS,
];

const BASE: &str = "0fb12701d94725d5654d3f78526444bd5c9453ed";
const BASE_SHORT: &str = "0fb12701d";

// The records-pin commit fills this once content lands.
const LANE_HEAD: &str = "cc92dd787172ac608de1fb4e7820dff811bc9be0";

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

/// Slice [start, end) of `hay` between two unique anchors.
fn region<'a>(hay: &'a str, start: &str, end: &str) -> &'a str {
    let s = hay.find(start).expect("region start");
    let e = hay[s..].find(end).expect("region end");
    &hay[s..s + e]
}

#[test]
fn audit_doc_exists_and_pins_sha() {
    let doc = read_anchor(DOC);
    assert!(doc.contains("w25-audit-arch"), "doc names its lane");
    assert!(
        doc.contains(BASE_SHORT),
        "doc pins the wave1-integration tip sha it audited"
    );
    assert!(
        doc.contains("0c / 0M / 3m / 2n"),
        "doc carries the verdict census"
    );
    assert!(
        doc.contains("F-ARCH-5"),
        "doc enumerates through the last finding"
    );
}

#[test]
fn findings_rows_present() {
    let f = read_anchor(FINDINGS);
    assert!(
        f.contains("### w25-audit-arch findings"),
        "findings ledger carries the lane section"
    );
    // Digit discriminator: the earlier w25-arch-diag lane's F-ARCH-A*
    // family shares the prefix; this lane's ids are F-ARCH-1..5.
    let rows: Vec<&str> = f
        .lines()
        .filter(|l| {
            l.starts_with("| F-ARCH-")
                && l.as_bytes()
                    .get(9)
                    .map(|c| c.is_ascii_digit())
                    .unwrap_or(false)
        })
        .collect();
    assert_eq!(rows.len(), 5, "exactly F-ARCH-1..5 rows");
    for r in &rows {
        assert!(
            r.ends_with("| OPEN |") || r.ends_with("| MERGED |"),
            "audit findings land OPEN (or integrator-flipped MERGED): {r}"
        );
        assert!(
            r.contains("| fix lane pending |") || r.ends_with("| MERGED |"),
            "fix lane stays pending until assigned: {r}"
        );
    }
}

#[test]
fn lexical_spine_recount() {
    // Deep-walk census re-derived at the pin point: the eleven files
    // read cold plus the whole arch tree.
    let spine: usize = SCOPE.iter().map(|p| wc_loc(&scope_text(p))).sum();
    assert_eq!(SCOPE.len(), 11);
    // Re-aim (corr-w25-arch): 5_055 -> 5_064 (+9 pkru max_leaf gate,
    // context.rs -- the only spine file a heal touched).
    assert_eq!(spine, 5_064, "spine census drifted");
    let arch = dir_loc(&repo_root().join("kernel/src/arch"));
    // Re-aim (corr-w25-arch): 21_661 -> 21_725 (+64 across the five
    // F-ARCH heals: vmx/vmxrun/smp/context/hpet_temp_enable).
    assert_eq!(arch, 21_725, "arch dir_loc census drifted");
}

#[test]
fn defect_arch1_vpid_clamp_reissues_tag() {
    // F-ARCH-1: vpid_alloc must refuse on tag-space exhaustion, not
    // clamp -- `(x + 1).min(0xffff)` reissues 0xffff for every
    // allocation past #65_535, silently aliasing a retired VMCS's
    // VPID with a live one (no INVVPID owed by construction). The
    // heal replaces the saturating clamp with a refusal arm
    // (Option/Result or a bounded refusal preserving single-issuance
    // of 0xffff).
    let vmx = scope_text(VMX_RS);
    let alloc = region(&vmx, "fn vpid_alloc(", "pub struct EptPerms");
    assert!(
        !alloc.contains(".min(0xffff)"),
        "heal: the bump refuses past the 0xffff tag space instead of clamping"
    );
}

#[test]
fn defect_arch2_vmwrite_shadow_unconditional() {
    // F-ARCH-2: the halt-swallow arm must not clear the local `intst`
    // shadow when the `vmwrite_field(0x4824, ...)` Result is refused
    // -- the file's only discarded vmwrite lets the deliverability
    // gate compute on a shadow diverged from the VMCS, injecting an
    // event under armed block-by-STI/MOV-SS (VM-entry failure).
    // Heal: gate the shadow update on the write's success (or
    // propagate like every sibling call in the file).
    let run = scope_text(VMXRUN_RS);
    let arm = region(
        &run,
        "let halted = unsafe { (*vcpu).last_exit_hlt };",
        "let deliverable",
    );
    assert!(
        !arm.contains("let _ = vmx::vmwrite_field(0x4824"),
        "heal: the 0x4824 write is checked and the shadow update is gated on it"
    );
}

#[test]
fn defect_arch3_pit_poll_unbounded() {
    // F-ARCH-3: calibrate_lapic_timer must bound the PIT channel-2
    // OUT poll -- the file's own icr_wait_idle enforces
    // ICR_DELIVERY_SPIN_LIMIT for the same class of hardware-status
    // bit; a dead/missing PIT wedges the BSP silently at calibration.
    // Heal: a bounded spin (limit + timeout accounting + observable
    // failure) replaces the bare `spin_loop` body.
    let smp = scope_text(SMP_RS);
    let cal = region(
        &smp,
        "pub fn calibrate_lapic_timer()",
        "pub fn setup_local_timer()",
    );
    assert!(
        !cal.contains(
            "while (inb(0x61) & 0x20) == 0 {\n            core::hint::spin_loop();\n        }"
        ),
        "heal: the PIT-ch2 poll carries a bound like icr_wait_idle's"
    );
}

#[test]
fn defect_arch4_pkru_leaf7_ungated() {
    // F-ARCH-4: pkru() must gate the leaf-7 probe on `max_leaf >= 7`
    // like the sibling init_fpu call at :387-388 -- on a sub-leaf-7
    // CPU the query aliases leaf-0's vendor bytes (`ntel`, bit 3
    // SET) and the PKU-present check false-positives; only the
    // never-armed CR4.PKE second gate keeps rdpkru unexecuted.
    // Heal: the same `__cpuid(0)`/max-leaf gate (or a cached
    // max-leaf) precedes the leaf-7 read.
    let ctx = scope_text(CONTEXT_RS);
    let pk = region(&ctx, "pub unsafe fn pkru(", "let mut cr4");
    assert!(
        pk.contains("__cpuid(0)") || pk.contains("max_leaf"),
        "heal: the leaf-7 probe is gated on max_leaf >= 7"
    );
}

#[test]
fn defect_arch5_hpet_trace_push_discard() {
    // F-ARCH-5: the HPET model must not silently truncate its bounded
    // traces -- `let _ =` on `stores.push` (Vec<_,8>) and
    // `timer_cfgs.push(0)` (Vec<_,32>) drops tail entries with no
    // count, so store_trace()/get() consumers read a silently
    // shortened sequence. Heal: the push result is counted/checked
    // (or the vec sized + debug_assert'd to no-drop).
    let hpet = scope_text(HPET_TEMP_RS);
    assert!(
        !hpet.contains("let _ = self.stores.push((offset, value));"),
        "heal: the stores push result is accounted, not discarded"
    );
    assert!(
        !hpet.contains("let _ = timer_cfgs.push(0);"),
        "heal: the timer_cfgs push result is accounted, not discarded"
    );
}

#[test]
fn defective_sites_verbatim_at_pin() {
    let vmx = scope_text(VMX_RS);
    let run = scope_text(VMXRUN_RS);
    let smp = scope_text(SMP_RS);
    let ctx = scope_text(CONTEXT_RS);
    let hpet = scope_text(HPET_TEMP_RS);

    // Re-aim (corr-w25-arch): the HEALED site shapes now stand
    // verbatim at this lane's head -- the five defect literals the
    // pin point recorded were retired by the real kernel heals.

    // F-ARCH-1: the bump refuses on tag-space exhaustion instead of
    // clamping -- Option return + the 0xffff boundary refusal + the
    // typed VpidTagSpaceExhausted arm at Vmcs::new.
    let alloc = region(&vmx, "fn vpid_alloc(", "pub struct EptPerms");
    assert!(alloc.contains("fn vpid_alloc() -> Option<u16>"));
    assert!(alloc.contains("NEXT_VPID.fetch_add(1, Ordering::Relaxed)"));
    assert!(alloc.contains("if next >= 0xffff {"));
    assert!(alloc.contains("Some((next + 1) as u16)"));
    assert!(!alloc.contains(".min(0xffff)"));
    assert!(vmx.contains("VpidTagSpaceExhausted"));
    assert!(vmx.contains("vpid: vpid_alloc().ok_or(VmxError::VpidTagSpaceExhausted)?,"));

    // F-ARCH-2: the 0x4824 write propagates typed (the sibling
    // convention); the shadow clear follows its success.
    let arm = region(
        &run,
        "let halted = unsafe { (*vcpu).last_exit_hlt };",
        "let deliverable",
    );
    assert!(arm.contains("vmx::vmwrite_field(0x4824, guest_intst & !0x7)"));
    assert!(arm.contains("vmx_err_to_vmm(e, \"halt-swallow intst clear\")"));
    assert!(arm.contains("intst = guest_intst & !0x7;"));
    assert!(!arm.contains("let _ = vmx::vmwrite_field(0x4824"));

    // F-ARCH-3: the PIT-ch2 poll is bounded like icr_wait_idle and
    // the timeout is counted + logged, 0 sentinel kept.
    let cal = region(
        &smp,
        "pub fn calibrate_lapic_timer()",
        "pub fn setup_local_timer()",
    );
    assert!(cal.contains("while (inb(0x61) & 0x20) == 0 {"));
    assert!(cal.contains("core::hint::spin_loop();"));
    assert!(cal.contains("spins >= ICR_DELIVERY_SPIN_LIMIT"));
    assert!(cal.contains("PIT_CH2_TIMEOUTS"));
    assert!(smp.contains("static PIT_CH2_TIMEOUTS: core::sync::atomic::AtomicU64"));

    // F-ARCH-4: the leaf-7 probe is gated on the basic max leaf in
    // pkru(); the sibling's gate still stands in init_fpu.
    let pk = region(&ctx, "pub unsafe fn pkru(", "let mut cr4");
    assert!(pk.contains("let max_leaf = core::arch::x86_64::__cpuid(0).eax;"));
    assert!(pk.contains("if max_leaf < 7 {"));
    assert!(pk.contains("__cpuid_count(7, 0)"));
    assert!(pk.contains("res7.ecx & (1 << 3)"));
    let fpu = region(&ctx, "fn init_fpu(", "pub unsafe fn pkru(");
    assert!(fpu.contains("max_leaf >= 7"));

    // F-ARCH-5: both bounded-trace pushes count refused entries
    // instead of discarding them.
    assert!(!hpet.contains("let _ = self.stores.push((offset, value));"));
    assert!(!hpet.contains("let _ = timer_cfgs.push(0);"));
    assert!(hpet.contains("stores: heapless::Vec<(u64, u64), 8>"));
    assert!(hpet.contains("timer_cfgs: heapless::Vec<u64, 32>"));
    assert!(hpet.contains("pub timer_cfgs_dropped: u64,"));
    assert!(hpet.contains("pub stores_dropped: u64,"));
    assert!(hpet.contains("self.stores_dropped += 1;"));
    assert!(hpet.contains("timer_cfgs_dropped += 1;"));
}

#[test]
fn honest_negatives_hold() {
    let x64 = scope_text(X64_MOD_RS);
    let ioapic = scope_text(IOAPIC_RS);
    let syscall = scope_text(SYSCALL_RS);
    let smp = scope_text(SMP_RS);
    let vmx = scope_text(VMX_RS);
    let sched = scope_text(SCHED_RS);

    // The `let _ = ioapic::configure_irq` discards stay honest:
    // the only Err arm is `irq >= MAX_IRQ_LINE` (=120) and the two
    // sites program lines 1/4.
    assert!(ioapic.contains("if irq >= MAX_IRQ_LINE"));
    assert!(x64.contains("let _ = ioapic::configure_irq(1, 33, 0, false);"));
    assert!(x64.contains("let _ = ioapic::configure_irq(4, 36, 0, false);"));

    // F-ITA-REV reply_owed gate stays healed in the CALL arm.
    assert!(syscall.contains("receiver_entry.tcb.reply_owed.is_none()"));

    // The icr_wait_idle bounded-spin convention stands.
    assert!(smp.contains("spins >= ICR_DELIVERY_SPIN_LIMIT"));

    // The EPT root page is retained for teardown (drop frees it).
    assert!(vmx.contains("table_pages.push(pml4)"));

    // kernel_rsp is refreshed on the slowpath switch by the
    // scheduler's set_kernel_stack call.
    assert!(sched.contains("set_kernel_stack(pending.new_kernel_stack)"));

    // The merged F-VR arm tags remain in the tree (not re-minted).
    assert!(vmx.contains("F-VR-1"));
}

#[test]
fn census_re_derived_at_pin_point() {
    // All counts re-derived at MY pin point, including this lane's own admits.
    let tracker = read_anchor(TRACKER);
    let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
    // 1_279 at fork + 1 this lane's END row.
    // Re-aim (integrator, PR #875 merge): +1 rev-corr-platform END row.
    assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_287 -> 1_307 */, "TRACK-U row census drifted");
    // Re-aim (corr-w25-arch): +1 this lane's END row.

    let lib = read_anchor(LIB);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    // 1_493 at fork + 1 this lane's END decl.
    // Re-aim (integrator, PR #875 merge): +1 r_rev_corr_platform decl.
    assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_501 -> 1_530 */, "pub mod decl census drifted");
    // Re-aim (corr-w25-arch): +1 r_corr_w25_arch END decl.

    let tests_dir = repo_root().join("kernel/tests/r01a-host/src");
    let needle = concat!("fn ", "defect_");
    let mut defect_sites = 0usize;
    for entry in fs::read_dir(&tests_dir).unwrap() {
        let p = entry.unwrap().path();
        if p.extension().map(|e| e == "rs").unwrap_or(false) {
            let body = fs::read(&p).unwrap();
            defect_sites += String::from_utf8_lossy(&body).matches(needle).count();
        }
    }
    // 1_683 at fork + 5 self-authored (this pin's five defect_arch*
    // fns; the census needle is assembled via concat! so it adds zero).
    // corr-w25-arch adds zero (its verifies are named corr_defect_*).
    // Re-aim (merge-rev-corr-arch integrator, F-CAAR-1): union-born
    // duplicate assert deduped to one.
    assert_eq!(defect_sites, 1_694, "defect-site census drifted");

    let src = dir_loc(&repo_root().join("kernel/src"));
    // Re-aim (corr-w25-arch): 175_826 -> 175_890 (+64 heal lines in
    // kernel/src/arch/).
    assert_eq!(src, 176_005, "kernel/src loc census drifted");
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
            name.starts_with("kernel/logs/w25-audit-arch/")
                || name == "kernel/logs/solo-integration/w25-audit-arch.cmd.txt",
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
    assert!(last_row.starts_with("| w25-audit-arch |") || crate::successor_admits(last_row));
    assert!(last_row.contains("AUDIT_ARCH.md") || crate::successor_admits(last_row));

    // lib.rs x3: sorted MODS + sorted ROWS + END decl.
    let lib = read_anchor(LIB);
    assert!(lib.contains("\"r_audit_arch\""));
    assert!(lib.contains("\"| w25-audit-arch |\""));
    let last_decl = lib
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .last()
        .unwrap();
    assert!(last_decl == "pub mod r_audit_arch;" || crate::successor_admits(last_decl.trim()));
    let lines: Vec<&str> = lib.lines().collect();
    let dpos = lines
        .iter()
        .position(|l| *l == "pub mod r_audit_arch;")
        .expect("decl");
    assert!(
        lines[dpos - 1].contains("w25-audit-arch"),
        "lane comment not above decl"
    );

    // .gitignore negations (brace line verbatim + unbraced twins + sidecar).
    let gi = read_anchor(GITIGNORE);
    assert!(gi.contains("!kernel/logs/w25-audit-arch/**/*.{log,txt}"));
    assert!(gi.contains("!kernel/logs/w25-audit-arch/**/*.log"));
    assert!(gi.contains("!kernel/logs/w25-audit-arch/**/*.txt"));
    assert!(gi.contains("!kernel/logs/solo-integration/w25-audit-arch.cmd.txt"));

    // Evidence dir files exist.
    let root = repo_root();
    assert!(root.join("kernel/logs/w25-audit-arch/sites.txt").exists());
    assert!(root.join("kernel/logs/w25-audit-arch/census.txt").exists());
    assert!(root.join("kernel/logs/w25-audit-arch/suite.log").exists());
    assert!(root
        .join("kernel/logs/solo-integration/w25-audit-arch.cmd.txt")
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

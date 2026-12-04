//! w25-intx-latemask-records -- host pin for the RECORDS-ONLY mint of the
//! orchestrator-verified post-reap caller-side INTx mask candidate
//! (F-IRQ-11). The pin asserts the lane's records (doc / finding row /
//! tracker row / lib.rs admits / .gitignore negations / evidence files),
//! re-derives every census cell live at the pin point, re-counts the 9
//! literal mask surfaces at fork `df9d10963`, and arms RED pins against
//! the healed form of the 5 unscoped-racy sites. Helper/test fns are
//! named `armed_*`/`pin_*` -- never `defect_*` (the defect-site census
//! stays at union truth; this lane mints a finding, it does not claim
//! defect-pin sites).

use std::fs;
use std::path::{Path, PathBuf};

const DOC: &str = "docs/tracku/AUDIT_INTX_LATEMASK.md";
const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const GITIGNORE: &str = ".gitignore";
const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_intx_latemask_records.rs";

const ABI_RS: &str = "kernel/src/syscall/abi.rs";
const MOD_RS: &str = "kernel/src/syscall/mod.rs";
const IDT_RS: &str = "kernel/src/arch/x86_64/idt.rs";
const SPACE_RS: &str = "kernel/src/cap/space.rs";
const MAIN_RS: &str = "kernel/src/main.rs";
const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
const ARCH_MOD_RS: &str = "kernel/src/arch/x86_64/mod.rs";
const ARCH_SYSCALL_RS: &str = "kernel/src/arch/x86_64/syscall.rs";

/// The fork point this lane ran against (wave1-integration tip at clone
/// time). The window diff covers BASE..LANE_HEAD.
const BASE: &str = "df9d1096319cfc7ffc7aa3a05033d7133fa36784";
const BASE_SHORT: &str = "df9d10963";

/// This lane's records commit -- filled by the lane's own commit.
const LANE_HEAD: &str = "fce09d9c697c2958106fd8ba2e8ec8499e08e478";

fn repo_root() -> PathBuf {
    PathBuf::from(std::env::var("R01A_HOST_REPO_ROOT").expect("R01A_HOST_REPO_ROOT"))
}

fn read_anchor(path: &str) -> String {
    String::from_utf8(fs::read(repo_root().join(path)).unwrap()).unwrap()
}

fn wc_loc(text: &str) -> usize {
    text.lines().count()
}

fn dir_loc(dir: &Path) -> usize {
    let mut loc = 0usize;
    for entry in fs::read_dir(dir).unwrap() {
        let p = entry.unwrap().path();
        if p.is_dir() {
            loc += dir_loc(&p);
        } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
            loc += wc_loc(&String::from_utf8_lossy(&fs::read(&p).unwrap()));
        }
    }
    loc
}

fn scope_text(path: &str) -> String {
    read_anchor(path)
}

/// Capture the `for dead_irq in abi::reap_dead_bound_interrupts()` loop
/// that contains `anchor` (a door-unique serial_println needle). The
/// window is bounded to the loop body itself.
fn caller_leg_window<'a>(mod_text: &'a str, anchor: &str) -> &'a str {
    let apos = mod_text
        .find(anchor)
        .unwrap_or_else(|| panic!("door anchor: {anchor}"));
    let head = &mod_text[..apos];
    let fpos = head
        .rfind("for dead_irq in abi::reap_dead_bound_interrupts()")
        .unwrap_or_else(|| panic!("reap loop before {anchor}"));
    let end = (fpos + 1200).min(mod_text.len());
    // Trim to the loop's closing brace at column <= 12 (the loop sits at
    // door-body indentation; a wider bound would swallow sibling doors).
    let body = &mod_text[fpos..end];
    let close = body
        .find("\n            }")
        .map(|i| i + 14)
        .unwrap_or(body.len());
    &body[..close.min(body.len())]
}

/// Healed-shape verdict for one unscoped mask leg: EITHER the leg
/// re-consults `BOUND_INTERRUPTS` before masking (mask-if-still-unbound)
/// OR the caller-side `ioapic::mask` call vanished (mask moved inside the
/// evict hold). Anything else leaves the window open.
fn leg_healed(window: &str, mask_call: &str) -> bool {
    window.contains("BOUND_INTERRUPTS") || !window.contains(mask_call)
}

#[test]
fn pin_audit_doc_exists_and_pins_sha() {
    let doc = read_anchor(DOC);
    assert!(
        doc.contains("w25-intx-latemask-records"),
        "doc names its lane"
    );
    assert!(
        doc.contains(BASE_SHORT),
        "doc pins the wave1-integration tip sha it ran against"
    );
    assert!(doc.contains("F-IRQ-11"), "doc mints the finding id");
    assert!(doc.contains("df9d1096319cfc7ffc7aa3a05033d7133fa36784"));
}

#[test]
fn pin_findings_rows_present() {
    let f = read_anchor(FINDINGS);
    assert!(
        f.contains("### w25-intx-latemask-records findings"),
        "findings ledger carries the lane section"
    );
    let rows: Vec<&str> = f
        .lines()
        .filter(|l| l.starts_with("| F-IRQ-11 |"))
        .collect();
    assert_eq!(rows.len(), 1, "exactly one F-IRQ-11 row");
    let r = rows[0];
    // Re-aim (l7-sec, SEC-02 follow-up): the finding is HEALED, not
    // pending. All five named mask sites delegate to the single
    // interrupt-excluded registry commit (`syscall/abi.rs:1580` ->
    // `syscall/irq_mask.rs:3`, `without_interrupts` at `abi.rs:1592`),
    // pinned behaviourally by kernel/tests/irq11-host. The fix landed as
    // the record-class port named in ABI-FREEZE `QODER-IRQ11-2026-11-17`,
    // so the assignee cell names it rather than "pending". Still exact:
    // one row, one status, one assignee -- no OPEN-or-MERGED widening.
    assert!(r.ends_with("| MERGED |"), "finding is healed, not OPEN: {r}");
    assert!(
        r.contains("| qoder-irq11-2026-11-17 |"),
        "assignee names the healing port, not a pending lane: {r}"
    );
    // The ledger carried this section twice (an exact duplicate block);
    // the dedupe is what makes the `rows.len() == 1` intent above true
    // again, instead of re-aiming the pin to accept the duplication.
    assert_eq!(
        f.matches("### w25-intx-latemask-records findings").count(),
        1,
        "the lane section must appear exactly once"
    );
    // Next free ID in the F-IRQ family: F-IRQ-1..10 occupied, F-IRQ-11
    // minted here, no F-IRQ-12+ yet.
    assert!(!f.contains("| F-IRQ-11 | n |"), "severity is m not n");
    assert!(
        !f.contains("| F-IRQ-12 |") && !f.contains("| F-IRQ-13 |"),
        "no further F-IRQ rows minted by this lane"
    );
}

#[test]
fn pin_mask_surface_census_at_fork() {
    let abi = scope_text(ABI_RS);
    let m = scope_text(MOD_RS);
    let idt = scope_text(IDT_RS);
    let space = scope_text(SPACE_RS);

    // 7 `ioapic::mask(` call sites: 2 abi + 4 mod caller loops + 1 idt.
    assert_eq!(abi.matches("ioapic::mask(").count(), 2);
    assert_eq!(m.matches("ioapic::mask(").count(), 4);
    assert_eq!(idt.matches("ioapic::mask(").count(), 1);

    // +2 `configure_irq_shaped` masked-program legs inside CAP+BOUND
    // holds = 9 literal mask surfaces total.
    assert_eq!(
        space.matches("configure_irq_shaped(").count(),
        2,
        "space program+revert legs"
    );

    // The 4 unscoped door-caller legs each loop the reap's returned
    // lines and mask them outside any hold.
    assert_eq!(
        m.matches("for dead_irq in abi::reap_dead_bound_interrupts()")
            .count(),
        4,
        "the four door caller reap+mask loops"
    );

    // Drain leg: `if evicted` gate then mask, outside the sweep hold
    // (class2-r3 comment documents the provenance-only gate). The leg
    // window is the `if evicted` block: no BOUND re-consult inside it.
    let drain_leg = region_after(&abi, "if evicted {", "ioapic::mask(entry.irq)");
    assert!(
        !drain_leg.contains("BOUND_INTERRUPTS"),
        "drain mask leg still sits outside the BOUND re-consult"
    );

    // unbind leg: mask loop outside BOUND but inside the caller's CAP
    // hold -- CAP-serialized exclusion, not a defect site.
    let unbind = region_after(
        &abi,
        "pub fn unbind_irq_lines_for_claim(",
        "ioapic::mask(bound.irq)",
    );
    assert!(space.contains("crate::syscall::unbind_irq_lines_for_claim"));
    let kill = region_after(
        &space,
        "fn kill_claim_edges(",
        "unbind_irq_lines_for_claim(*device, claim_gen)",
    );
    assert!(
        kill.contains("unbind_irq_lines_for_claim(*device, claim_gen)"),
        "sole caller is kill_claim_edges inside the CAP-held sweep"
    );
    assert_eq!(unbind.matches("BOUND_INTERRUPTS.lock()").count(), 1);
    let _ = unbind;
}

/// Extract the region after `start` up to and including `end`.
fn region_after<'a>(hay: &'a str, start: &str, end: &str) -> &'a str {
    let a = hay
        .find(start)
        .unwrap_or_else(|| panic!("region start: {start}"));
    let b = hay[a + start.len()..]
        .find(end)
        .map(|i| a + start.len() + i + end.len())
        .unwrap_or_else(|| panic!("region end: {end}"));
    &hay[a..b]
}

#[test]
fn pin_lexical_census_of_sites_files() {
    // Re-derived live at the pin point.
    assert_eq!(wc_loc(&scope_text(ABI_RS)), 1_660, "abi.rs");
    assert_eq!(wc_loc(&scope_text(MOD_RS)), 9_872, "syscall/mod.rs");
    assert_eq!(wc_loc(&scope_text(IDT_RS)), 745, "idt.rs");
    assert_eq!(wc_loc(&scope_text(SPACE_RS)), 18_832, "cap/space.rs");
    assert_eq!(wc_loc(&scope_text(MAIN_RS)), 2_229, "main.rs");
    assert_eq!(wc_loc(&scope_text(SCHED_RS)), 6_921, "sched/scheduler.rs");
    assert_eq!(wc_loc(&scope_text(ARCH_MOD_RS)), 304, "arch/x86_64/mod.rs");
    assert_eq!(
        wc_loc(&scope_text(ARCH_SYSCALL_RS)),
        1_460,
        "arch/x86_64/syscall.rs"
    );
}

#[test]
fn armed_f_irq_11_door_caller_legs_reconsult_or_inhold() {
    // F-IRQ-11 arm A: the four door caller legs (SYS_CNODE_REVOKE,
    // SYS_INTERRUPT_BIND, SYS_INTERRUPT_MSI_BIND, SYS_IRQ_CONTROL) run
    // their post-reap `ioapic::mask(dead_irq)` loop outside CAP and
    // outside BOUND. Healed iff each loop re-consults BOUND_INTERRUPTS
    // before masking (mask-if-still-unbound) OR the mask leaves the
    // caller (moved inside the reap's own evict hold). EXPECTED RED at
    // pin: today neither shape holds at any of the four sites.
    let m = scope_text(MOD_RS);
    for anchor in [
        "SYS_CNODE_REVOKE: reaping dead binding on IRQ {}",
        "SYS_INTERRUPT_BIND: reaping dead binding on IRQ {}",
        "SYS_INTERRUPT_MSI_BIND: reaping dead binding on {}",
        "SYS_IRQ_CONTROL: reaping dead binding on {}",
    ] {
        let leg = caller_leg_window(&m, anchor);
        assert!(
            leg_healed(leg, "ioapic::mask(dead_irq)"),
            "heal: caller mask leg re-consults BOUND_INTERRUPTS or moved in-hold ({anchor})"
        );
    }
}

#[test]
fn armed_f_irq_11_drain_leg_reconsults_or_inhold() {
    // F-IRQ-11 arm B: the drain dead-notif leg masks `entry.irq` after
    // the `if evicted` test, outside the IRQ-atomic sweep hold and
    // outside CAP -- the preemptible IF=1 callers (reclaim thread,
    // BSP/AP idle) can be switched out between the test and the mask,
    // and the drain-in-door caller can be crossed by a second CPU's
    // BIND+ACK. Healed iff the mask leg re-consults BOUND_INTERRUPTS
    // (mask-if-still-unbound) or the mask moved inside the evict hold.
    // EXPECTED RED at pin.
    let abi = scope_text(ABI_RS);
    let leg = region_after(&abi, "if evicted {", "mask_unbound_irq_line(entry.irq)");
    assert!(
        leg_healed(leg, "ioapic::mask(entry.irq)"),
        "heal: drain mask leg re-consults BOUND_INTERRUPTS or moved in-hold"
    );
}

#[test]
fn pin_guard_scope_claims_hold_at_fork() {
    // The guard-scope claims this finding leans on, re-verified live.
    let m = scope_text(MOD_RS);
    let space = scope_text(SPACE_RS);
    let arch_syscall = scope_text(ARCH_SYSCALL_RS);
    let arch_mod = scope_text(ARCH_MOD_RS);
    let sched = scope_text(SCHED_RS);
    let main = scope_text(MAIN_RS);

    // Doors run IF=0: FMASK masks IF at syscall entry.
    assert!(arch_syscall.contains("let fmask = 0x47700;"));
    // AP boot is unconditional in init_interrupts.
    assert!(arch_mod.contains("smp::boot_aps();"));
    // IF=1 drain contexts: reclaim thread, BSP idle, AP idle.
    assert!(sched.contains("crate::syscall::drain_pending_irq_deliveries();"));
    assert!(main.contains("syscall::drain_pending_irq_deliveries();"));
    assert!(space.contains("crate::syscall::drain_pending_irq_deliveries();"));
    // The BIND door's re-mint programs masked inside CAP+BOUND; the ACK
    // door's unmask consult sits outside its consult hold.
    assert!(m.contains("configure_irq_shaped("));
    assert!(m.contains("ioapic::unmask(irq)"));
}

#[test]
fn pin_census_cells_live() {
    // All counts re-derived at MY pin point, including this lane's own
    // admits.
    let tracker = read_anchor(TRACKER);
    let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
    // 1_294 at fork + 1 this lane's END row.
    // Re-aim (w25-intx-latemask-records): +1 this lane's END row.
    /* Re-aim (merge 4c6f8e7aa..0185c8641: +3 foreign rows corr-w25-shared + w25-audit-boot-handoff2 + audit-w25-vm-lifecycle2): 1_295 -> 1_298 */
    assert_eq!(rows, 1_298, "TRACK-U row census drifted");

    let lib = read_anchor(LIB);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    // 1_508 at fork + 1 this lane's END decl.
    // Re-aim (w25-intx-latemask-records): +1 r_w25_intx_latemask_records.
    /* Re-aim (merge 4c6f8e7aa..0185c8641: +4 foreign decls r_corr_w25_shared + r_w25_audit_boot_handoff2 + r_f_vl2_2_inject_dest_gate + r_w25_audit_vm_lifecycle2): 1_509 -> 1_513 */
    assert_eq!(decls, 1_513, "pub mod decl census drifted");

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
    // 1_714 at fork + 0 self-authored: this pin's fns are armed_*/pin_*,
    // never defect_*; the census needle is assembled via concat! so this
    // file adds zero textual sites.
    // Re-aim (w25-intx-latemask-records): +0 (armed_*/pin_* naming).
    /* Re-aim (merge 4c6f8e7aa..0185c8641: +12 foreign defect_ sites): 1_714 -> 1_726 */
    assert_eq!(defect_sites, 1_726, "defect-site census drifted");

    let src = dir_loc(&repo_root().join("kernel/src"));
    // Record-only lane: kernel/src untouched.
    /* Re-aim (merge 4c6f8e7aa..0185c8641: +11 kernel/src loc from the #852 F-VL2-2 heal on vm.rs): 176_073 -> 176_084 */
    assert_eq!(src, 176_084, "kernel/src loc census drifted");
}

#[test]
fn pin_window_diff_is_records_only() {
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
            name.starts_with("kernel/logs/w25-intx-latemask-records/")
                || name == "kernel/logs/solo-integration/w25-intx-latemask-records.cmd.txt",
            "window diff escaped the records surface: {name}"
        );
    }
}

#[test]
fn pin_lane_records_admitted() {
    // TRACK-U row at END.
    let tracker = read_anchor(TRACKER);
    let last_row = tracker
        .lines()
        .filter(|l| l.starts_with("| "))
        .last()
        .unwrap();
    assert!(
        last_row.starts_with("| w25-intx-latemask-records |") || crate::successor_admits(last_row)
    );
    assert!(last_row.contains("AUDIT_INTX_LATEMASK.md") || crate::successor_admits(last_row));

    // lib.rs x3: sorted MODS + sorted ROWS + END decl.
    let lib = read_anchor(LIB);
    assert!(lib.contains("\"r_w25_intx_latemask_records\""));
    assert!(lib.contains("\"| w25-intx-latemask-records |\""));
    let last_decl = lib
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .last()
        .unwrap();
    assert!(
        last_decl == "pub mod r_w25_intx_latemask_records;"
            || crate::successor_admits(last_decl.trim())
    );
    let lines: Vec<&str> = lib.lines().collect();
    let dpos = lines
        .iter()
        .position(|l| *l == "pub mod r_w25_intx_latemask_records;")
        .expect("decl");
    assert!(
        lines[dpos - 1].contains("w25-intx-latemask-records"),
        "lane comment not above decl"
    );

    // .gitignore negations (brace line verbatim + unbraced twins + sidecar).
    let gi = read_anchor(GITIGNORE);
    assert!(gi.contains("!kernel/logs/w25-intx-latemask-records/**/*.{log,txt}"));
    assert!(gi.contains("!kernel/logs/w25-intx-latemask-records/**/*.log"));
    assert!(gi.contains("!kernel/logs/w25-intx-latemask-records/**/*.txt"));
    assert!(gi.contains("!kernel/logs/solo-integration/w25-intx-latemask-records.cmd.txt"));

    // Evidence dir files exist.
    let root = repo_root();
    assert!(root
        .join("kernel/logs/w25-intx-latemask-records/census.txt")
        .exists());
    assert!(root
        .join("kernel/logs/w25-intx-latemask-records/sites.txt")
        .exists());
    assert!(root
        .join("kernel/logs/w25-intx-latemask-records/suite.txt")
        .exists());
    assert!(root
        .join("kernel/logs/w25-intx-latemask-records/fmt.txt")
        .exists());
    assert!(root
        .join("kernel/logs/w25-intx-latemask-records/us-ascii.txt")
        .exists());
    assert!(root
        .join("kernel/logs/w25-intx-latemask-records/markers.txt")
        .exists());
    assert!(root
        .join("kernel/logs/w25-intx-latemask-records/model.log")
        .exists());
    assert!(root
        .join("kernel/logs/solo-integration/w25-intx-latemask-records.cmd.txt")
        .exists());
}

#[test]
fn pin_added_files_ascii() {
    for f in [DOC, SELF_RS] {
        let bytes = fs::read(repo_root().join(f)).unwrap();
        assert!(
            bytes.iter().all(|b| *b <= 0x7F),
            "non-ASCII byte in authored file {f}"
        );
    }
}

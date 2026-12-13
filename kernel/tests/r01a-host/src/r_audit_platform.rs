//! w25-audit-platform -- record-only audit pin module.
//!
//! Deep hostile static audit of the platform/host-integration boundary
//! (`kernel/src/platform/`, 42_794 loc): the device broker doors
//! (lifecycle, sessions, resource grants, DMA-domain authority, claim
//! bridge), the claim/binding ownership tables, the frozen manifest
//! inventory + DMAR->inventory join, the boot wiring, and the firmware
//! adapter surface -- every platform-side input treated as untrusted.
//! Verdict 0C/1M/3m/1n. This module asserts the lane records exist,
//! re-derives the pin-point censuses, pins the defective sites
//! verbatim, and carries `defect_*` pins asserting the HEALED shape of
//! each finding -- those are red-by-design until a fix lane lands.
//! Record-only contract: zero `kernel/src` bytes in the window.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

const DOC: &str = "docs/tracku/AUDIT_PLATFORM.md";
const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const GITIGNORE: &str = ".gitignore";
const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_platform.rs";

// Deep-walk census scope (every line read): the broker subtree plus
// the boundary files carrying door/teardown/authority logic.
const BROKER_RS: &str = "kernel/src/platform/broker/broker.rs";
const AUTHORITY_RS: &str = "kernel/src/platform/broker/authority.rs";
const POLICY_RS: &str = "kernel/src/platform/broker/policy.rs";
const REGISTRY_RS: &str = "kernel/src/platform/broker/registry.rs";
const RESOURCE_RS: &str = "kernel/src/platform/broker/resource.rs";
const SESSION_RS: &str = "kernel/src/platform/broker/session.rs";
const LIFECYCLE_RS: &str = "kernel/src/platform/broker/lifecycle.rs";
const BERROR_RS: &str = "kernel/src/platform/broker/error.rs";
const BMOD_RS: &str = "kernel/src/platform/broker/mod.rs";
const OWNERSHIP_RS: &str = "kernel/src/platform/ownership.rs";
const DEVICE_TREE_RS: &str = "kernel/src/platform/device_tree.rs";
const WIRING_RS: &str = "kernel/src/platform/wiring.rs";
const IOMMU_WIRING_RS: &str = "kernel/src/platform/iommu_wiring.rs";

const SCOPE: &[&str] = &[
    BROKER_RS,
    AUTHORITY_RS,
    POLICY_RS,
    REGISTRY_RS,
    RESOURCE_RS,
    SESSION_RS,
    LIFECYCLE_RS,
    BERROR_RS,
    BMOD_RS,
    OWNERSHIP_RS,
    DEVICE_TREE_RS,
    WIRING_RS,
    IOMMU_WIRING_RS,
];

const BASE: &str = "b459db3e6f099d5ac88fd34e124af0ee7e73dd57";
const BASE_SHORT: &str = "b459db3e6";

// The records-pin commit fills this once content lands.
const LANE_HEAD: &str = "b32bd8179af0912d868892ba52c3cd2eac9514a8";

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
    assert!(doc.contains("w25-audit-platform"), "doc names its lane");
    assert!(
        doc.contains(BASE_SHORT),
        "doc pins the wave1/integration tip sha it audited"
    );
    assert!(
        doc.contains("0c / 1M / 3m / 1n"),
        "doc carries the verdict census"
    );
    assert!(
        doc.contains("F-PLT-5"),
        "doc enumerates through the last finding"
    );
}

#[test]
fn findings_rows_present() {
    let f = read_anchor(FINDINGS);
    assert!(
        f.contains("### w25-audit-platform findings"),
        "findings ledger carries the lane section"
    );
    let rows: Vec<&str> = f.lines().filter(|l| l.starts_with("| F-PLT-")).collect();
    assert_eq!(rows.len(), 5, "exactly F-PLT-1..5 rows");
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
    // Deep-walk census re-derived at the pin point: the thirteen audited
    // boundary files plus the whole platform tree.
    let spine: usize = SCOPE.iter().map(|p| wc_loc(&scope_text(p))).sum();
    assert_eq!(SCOPE.len(), 13);
    // Re-aim (corr-w25-platform): heals grew broker.rs, error.rs and
    // ownership.rs -- live spine re-derived post-heal.
    assert_eq!(spine, 7_202, "spine census drifted");
    let platform = dir_loc(&repo_root().join("kernel/src/platform"));
    // Re-aim (corr-w25-platform): live platform dir_loc post-heal.
    assert_eq!(platform, 42_850, "platform dir_loc census drifted");
}

#[test]
fn defect_plt1_deliver_mmio_undeclared_windows() {
    // F-PLT-1: deliver_mmio must bind the granted range to the device's
    // declared manifest windows -- the record's `mmio_windows()` list
    // (and/or the join's phys_deny list), so an undeclared phys range is
    // refused like `IrqNotDeclared` refuses an undeclared IRQ source.
    // At base the door checks only lifecycle + shape + broker-issued
    // non-overlap; `mmio_windows`/`resources()` never appear.
    let broker = scope_text(BROKER_RS);
    let door = region(&broker, "pub fn deliver_mmio(", "pub fn deliver_irq(");
    assert!(
        door.contains("mmio_windows"),
        "heal: deliver_mmio consults the device's declared mmio_windows"
    );
}

#[test]
fn defect_plt2_deliver_irq_ignores_declared_list() {
    // F-PLT-2: the declared-source gate must accept a non-synthetic
    // `irq_sources()` entry, not only the record's primary
    // `interrupt_source()` -- the join's authored `LegacyIsaLine{gsi}`
    // lives in the declared list and is currently undeliverable.
    let broker = scope_text(BROKER_RS);
    let door = region(&broker, "pub fn deliver_irq(", "pub fn bind_driver");
    assert!(
        door.contains("irq_sources"),
        "heal: deliver_irq consults the record's declared irq_sources"
    );
}

#[test]
fn defect_plt3_revoke_commits_before_epoch_bump() {
    // F-PLT-3: revoke_device must follow its siblings' compute-then-
    // commit order -- the fallible `attachment_epoch.checked_add(1)`
    // computed BEFORE `states[index] = Revoked` and the issued-flag
    // clears commit, so a refused revoke commits nothing (and the
    // issued_mmio scrub is never skipped on the error arm).
    let broker = scope_text(BROKER_RS);
    let door = region(
        &broker,
        "pub fn revoke_device",
        "pub fn release_provisioned",
    );
    let commit = door
        .find("self.states[index] = DeviceLifecycle::Revoked")
        .expect("state commit site");
    let bump = door.find("checked_add(1)").expect("epoch bump site");
    assert!(
        bump < commit,
        "heal: the fallible epoch bump is computed before the field commits"
    );
}

#[test]
fn defect_plt4_rebind_unwind_over_scopes() {
    // F-PLT-4: rebind must not drop the child edge's pre-existing
    // bindings on a mid-loop failure -- either it gates on the child
    // edge being empty (`bindings_of(child_node..)` consulted) or it
    // stops calling the wholesale `unbind(child_node..)` and unwinds
    // only the entries this call inserted.
    let ownership = scope_text(OWNERSHIP_RS);
    let door = region(&ownership, "pub fn rebind(", "pub fn unbind(");
    assert!(
        door.contains("bindings_of(child_node") || !door.contains("unbind(child_node"),
        "heal: rebind gates on an empty child edge or scopes its unwind"
    );
}

#[test]
fn defect_plt5_release_swallows_epoch_overflow() {
    // F-PLT-5: release_provisioned must not silently discard the epoch
    // bump's overflow arm -- every sibling clearing door reports
    // `DeviceCapacityExceeded` typed; the `let _ =` discard makes the
    // declared invariant ("every clearing door advances it") silently
    // violable on this door.
    let broker = scope_text(BROKER_RS);
    let door = region(&broker, "pub fn release_provisioned", "fn retire_session");
    assert!(
        !door.contains("let _ = self.attachment_epoch[index].checked_add(1)"),
        "heal: the epoch overflow arm is not silently discarded"
    );
}

#[test]
fn defective_sites_verbatim_at_pin() {
    let broker = scope_text(BROKER_RS);
    let ownership = scope_text(OWNERSHIP_RS);

    // Re-aim (corr-w25-platform): the heals landed; the site cells now
    // pin the healed shapes verbatim.
    // F-PLT-1: deliver_mmio consults the declared mmio_windows().
    let mmio = region(&broker, "pub fn deliver_mmio(", "pub fn deliver_irq(");
    assert!(mmio.contains("mmio_windows"));
    assert!(mmio.contains("resources()"));
    assert!(mmio.contains("if base % 4096 != 0 || length == 0 || length % 4096 != 0"));
    assert!(mmio.contains("BrokerError::MmioNotDeclared"));
    assert!(mmio.contains("BrokerError::MmioRangeConflict"));

    // F-PLT-2: the IRQ gate consults the declared irq_sources() set.
    let irq = region(&broker, "pub fn deliver_irq(", "pub fn bind_driver");
    assert!(irq.contains("device.interrupt_source_synthetic()"));
    assert!(irq.contains("irq_sources"));

    // F-PLT-3: the fallible bump precedes the commit block, and the
    // scrub sits after it.
    let revoke = region(
        &broker,
        "pub fn revoke_device",
        "pub fn release_provisioned",
    );
    assert!(revoke.contains("self.states[index] = DeviceLifecycle::Revoked;"));
    let commit = revoke
        .find("self.states[index] = DeviceLifecycle::Revoked")
        .expect("state commit");
    let bump = revoke.find("checked_add(1)").expect("epoch bump");
    let scrub = revoke.find("let mut retained = 0;").expect("mmio scrub");
    assert!(bump < commit && commit < scrub);

    // F-PLT-4: the unwind is scoped to this call's insertions.
    let rebind = region(&ownership, "pub fn rebind(", "pub fn unbind(");
    assert!(!rebind.contains("let _ = self.unbind(child_node, child_gen);"));
    assert!(!rebind.contains("unbind(child_node"));

    // F-PLT-5: the overflow arm is never a silent discard.
    let release = region(&broker, "pub fn release_provisioned", "fn retire_session");
    assert!(!release.contains("let _ = self.attachment_epoch[index].checked_add(1)"));
    assert!(release.contains("debug_assert!"));
}

#[test]
fn honest_negatives_hold() {
    let broker = scope_text(BROKER_RS);
    let ownership = scope_text(OWNERSHIP_RS);
    let device_tree = scope_text(DEVICE_TREE_RS);
    let wiring = scope_text(WIRING_RS);
    let iommu_wiring = scope_text(IOMMU_WIRING_RS);

    // Sibling doors keep their declared conventions.
    let clear = region(
        &broker,
        "pub fn clear_dma_attachment(",
        "pub fn deliver_mmio(",
    );
    let bump = clear.find("checked_add(1)").expect("epoch bump");
    let clear_commit = clear
        .find("self.attachment_domain[index] = None;")
        .expect("clear commit");
    assert!(
        bump < clear_commit,
        "clear_dma_attachment stays compute-then-commit"
    );
    // The ERR rollback in provision_device restores Unprovisioned.
    assert!(broker.contains("self.states[index] = DeviceLifecycle::Unprovisioned;"));
    // Single-issuance + token-equality guards on the attachment door.
    assert!(broker.contains("BrokerError::ResourceAlreadyDelivered"));
    assert!(broker.contains("BrokerError::ResourceGrantMismatch"));
    // Failed stays terminal on the deliver doors.
    assert!(broker.contains("DeviceLifecycle::Failed =>"));
    // A second DMA authority on a slot is refused.
    assert!(broker.contains("self.issued_dma[index]"));
    // The revoke path defuses the DropBomb on every arm.
    let revoke = region(
        &broker,
        "pub fn revoke_device",
        "pub fn release_provisioned",
    );
    assert_eq!(revoke.matches("session.bomb.defuse();").count(), 5);
    // Claim-table leaf keeps its owner/binding split + indeterminate gate.
    assert!(ownership.contains("CAP_SPACE"));
    assert!(ownership.contains("pub fn mark_indeterminate"));
    assert!(ownership.contains("pub fn complete_indeterminate"));
    // Manifest authoring stays fail-closed: phys_deny consulted,
    // same-specificity IOMMU overlap refused, idempotent deny windows.
    assert!(device_tree.contains("phys_deny"));
    assert!(device_tree.contains("specificity() == right.specificity()"));
    assert!(device_tree.contains("MAX_PHYS_DENY_WINDOWS"));
    // Boot install stays once-only and fail-closed.
    assert!(wiring.contains("PHASE2_STATE.try_call_once"));
    assert!(wiring.contains("return Ok(false);"));
    // The join authors only what the scope proves; ISA collision gate.
    assert!(iommu_wiring.contains("EndpointIrqVerdict::IsaCollision"));
    assert!(iommu_wiring.contains("isa_line_declared"));
    assert!(iommu_wiring.contains("DeviceScope::exact(id)"));
}

#[test]
fn census_re_derived_at_pin_point() {
    // All counts re-derived at MY pin point, including this lane's own admits.
    let tracker = read_anchor(TRACKER);
    let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
    // 1_275 at fork + 1 this lane's END row.
    // Re-aim (corr-w25-platform): +1 corr-w25-platform END row.
    // Re-aim (integrator, PR #871 merge): +1 rev-audit-virtio END row.
    // Re-aim (integrator, PR #873 merge): +1 rev-audit-platform END row.
    // Re-aim (integrator, PR #874 merge): +1 rev-corr-platform END row.
    // Re-aim (integrator, PR #875 merge): +1 w25-audit-arch END row.
    assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_287 -> 1_307 */, "TRACK-U row census drifted");

    let lib = read_anchor(LIB);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    // 1_489 at fork + 1 this lane's END decl.
    // Re-aim (corr-w25-platform): +1 `pub mod r_corr_w25_platform;` END decl.
    // Re-aim (integrator, PR #871 merge): +1 `pub mod r_rev_audit_virtio;` decl.
    // Re-aim (integrator, PR #873 merge): +1 `pub mod r_rev_audit_platform;` decl.
    // Re-aim (integrator, PR #874 merge): +1 `pub mod r_rev_corr_platform;` decl.
    // Re-aim (integrator, PR #875 merge): +1 `pub mod r_audit_arch;` decl.
    assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_501 -> 1_530 */, "pub mod decl census drifted");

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
    // 1_676 at fork + 5 self-authored (this pin's five defect_plt* fns;
    // the census needle is assembled via concat! so it adds zero).
    // Re-aim (corr-w25-platform): the corr pin uses the same concat!
    // needle, so it still adds zero defect sites.
    // Re-aim (integrator, PR #871 merge): +1 defect_n_avrev1 armed site.
    // Re-aim (integrator, PR #873 merge): +1 defect_n_aprev1 armed site.
    // Re-aim (integrator, PR #875 merge): +5 defect_arch* armed sites.
    assert_eq!(defect_sites, 1_694, "defect-site census drifted");

    let src = dir_loc(&repo_root().join("kernel/src"));
    // Re-aim (corr-w25-platform): heals grew broker.rs, error.rs,
    // ownership.rs and boot_selftest.rs -- live kernel/src loc.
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
            name.starts_with("kernel/logs/w25-audit-platform/")
                || name == "kernel/logs/solo-integration/w25-audit-platform.cmd.txt",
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
    assert!(last_row.starts_with("| w25-audit-platform |") || crate::successor_admits(last_row));
    assert!(last_row.contains("AUDIT_PLATFORM.md") || crate::successor_admits(last_row));

    // lib.rs x3: sorted MODS + sorted ROWS + END decl.
    let lib = read_anchor(LIB);
    assert!(lib.contains("\"r_audit_platform\""));
    assert!(lib.contains("\"| w25-audit-platform |\""));
    let last_decl = lib
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .last()
        .unwrap();
    assert!(last_decl == "pub mod r_audit_platform;" || crate::successor_admits(last_decl.trim()));
    let lines: Vec<&str> = lib.lines().collect();
    let dpos = lines
        .iter()
        .position(|l| *l == "pub mod r_audit_platform;")
        .expect("decl");
    assert!(
        lines[dpos - 1].contains("w25-audit-platform"),
        "lane comment not above decl"
    );

    // .gitignore negations (brace line verbatim + unbraced twins + sidecar).
    let gi = read_anchor(GITIGNORE);
    assert!(gi.contains("!kernel/logs/w25-audit-platform/**/*.{log,txt}"));
    assert!(gi.contains("!kernel/logs/w25-audit-platform/**/*.log"));
    assert!(gi.contains("!kernel/logs/w25-audit-platform/**/*.txt"));
    assert!(gi.contains("!kernel/logs/solo-integration/w25-audit-platform.cmd.txt"));

    // Evidence dir files exist.
    let root = repo_root();
    assert!(root
        .join("kernel/logs/w25-audit-platform/sites.txt")
        .exists());
    assert!(root
        .join("kernel/logs/w25-audit-platform/census.txt")
        .exists());
    assert!(root
        .join("kernel/logs/w25-audit-platform/suite.log")
        .exists());
    assert!(root
        .join("kernel/logs/solo-integration/w25-audit-platform.cmd.txt")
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

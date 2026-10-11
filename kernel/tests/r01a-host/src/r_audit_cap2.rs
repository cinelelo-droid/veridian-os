//! w25-audit-cap2 -- record-only audit pin module.
//!
//! Second-pass hostile deep static audit of `kernel/src/cap/`'s
//! allocation / graph / transfer / retype record machinery
//! (spine 20_377 loc over six files; cap subtree 20_658 loc): registry
//! alloc + generation machinery, root profiles, claim/bind installs,
//! reclaim queues + drain triplet, dma retain/release + fault ledger,
//! narrowed-bound machinery + sharedframe_protect, IPC window doors,
//! notification bind/deliver legs, destroy fixpoint, bootstrap
//! rollback, sibling-exit gate. The first pass (audit-cap-lifecycle +
//! space-doors + capspace) owned the lifecycle interiors; this pass
//! reads the record layer cold. Verdict 0c/1M/0m/1n. This module
//! asserts the lane records exist, re-derives the pin-point censuses,
//! pins the defective sites verbatim, and carries `defect_*` pins
//! asserting the HEALED shape of each finding -- those are
//! red-by-design until a fix lane lands.
//! Record-only contract: zero `kernel/src` bytes in the window.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

const DOC: &str = "docs/tracku/AUDIT_CAP2.md";
const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const GITIGNORE: &str = ".gitignore";
const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_cap2.rs";

// Deep-walk census scope (every line read cold): the six dispatched
// files of the cap record machinery.
const CDT_RS: &str = "kernel/src/cap/cdt.rs";
const SPACE_RS: &str = "kernel/src/cap/space.rs";
const UT_RS: &str = "kernel/src/cap/untyped.rs";
const TP_RS: &str = "kernel/src/cap/transfer_policy.rs";
const CAP_RS: &str = "kernel/src/cap/capability.rs";
const MOD_RS: &str = "kernel/src/cap/mod.rs";

const SCOPE: &[&str] = &[CDT_RS, SPACE_RS, UT_RS, TP_RS, CAP_RS, MOD_RS];

const BASE: &str = "feb8f9ce8bfcc39df772abf5f4e8aeb8f960e984";
const BASE_SHORT: &str = "feb8f9ce8";

// The records-pin commit fills this once content lands.
const LANE_HEAD: &str = "4427d25a02846b1ce1d02f6c55220001cac740e8";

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
    assert!(doc.contains("w25-audit-cap2"), "doc names its lane");
    assert!(
        doc.contains(BASE_SHORT),
        "doc pins the wave1/integration tip sha it audited"
    );
    assert!(
        doc.contains("0c / 1M / 0m / 1n"),
        "doc carries the verdict census"
    );
    assert!(
        doc.contains("F-CAP2-2"),
        "doc enumerates through the last finding"
    );
}

#[test]
fn findings_rows_present() {
    let f = read_anchor(FINDINGS);
    assert!(
        f.contains("### w25-audit-cap2 findings"),
        "findings ledger carries the lane section"
    );
    let rows: Vec<&str> = f.lines().filter(|l| l.starts_with("| F-CAP2-")).collect();
    assert_eq!(rows.len(), 2, "exactly F-CAP2-1..2 rows");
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
    // Deep-walk census re-derived at the pin point: the six dispatched
    // cap files plus the whole cap subtree.
    let spine: usize = SCOPE.iter().map(|p| wc_loc(&scope_text(p))).sum();
    assert_eq!(SCOPE.len(), 6);
    // Re-aim (corr-w25-cap2): +115 heal lines inside space.rs.
    assert_eq!(spine, 20_492, "spine census drifted");
    let cap = dir_loc(&repo_root().join("kernel/src/cap"));
    // Re-aim (corr-w25-cap2): cap subtree tracks the same +115 heal.
    assert_eq!(cap, 20_773, "cap subtree dir_loc census drifted");
}

#[test]
fn defect_cap2_1_narrowed_bound_records_leaf_extent() {
    // F-CAP2-1: the bound sharedframe_protect persists must name the
    // demoted leaf's EXTENT, not just the named page -- today
    // SharedNarrowBound is {owner, gpa, flags} (one page) while the
    // demote covers the whole leaf (512 / 262_144 pages), so an
    // unmap+install inside the demoted extent at a different page
    // escapes the recorded bound. Healed shape, any of: a span field
    // on SharedNarrowBound consulted by sharedframe_effective_bound;
    // a page-count/extent parameter on narrow_bound_record; or the
    // single-page call site replaced by a per-covered-page record.
    let space = scope_text(SPACE_RS);
    let sb = region(
        &space,
        "pub(crate) struct SharedNarrowBound",
        "/// A-D1-1 `SharedFrame`",
    );
    let span_in_struct = [
        "leaf_pages",
        "end_gpa",
        "covered_pages",
        "extent",
        "pages",
        "span",
    ]
    .iter()
    .any(|f| sb.contains(f));
    let record_fn = region(
        &space,
        "fn narrow_bound_record",
        "/// A-D1-8: the effective",
    );
    let span_param = ["leaf_pages", "page_count", "pages", "end_gpa", "extent"]
        .iter()
        .any(|f| record_fn.contains(f));
    let protect = region(
        &space,
        "pub(crate) fn sharedframe_protect",
        "fn sharedframe_page_installs",
    );
    let single_page_call_gone =
        !protect.contains("narrow_bound_record(sf_cap.object_handle(), gpa_base, new_flags)");
    assert!(
        span_in_struct || span_param || single_page_call_gone,
        "heal: the persisted bound must name the demoted leaf's extent \
         (span field / per-page record / overlap consult)"
    );
}

#[test]
fn defect_cap2_2_cap_owns_phys_wrap_safe_range() {
    // F-CAP2-2: cap_owns_phys's untyped arm must use the wrap-safe
    // `p.wrapping_sub(base) < size` range predicate -- the same shape
    // frame_id_covering_phys already carries -- so an untyped whose
    // [base, base+size) crosses u64::MAX still reports its pages owned.
    let space = scope_text(SPACE_RS);
    let f = region(
        &space,
        "pub(crate) fn cap_owns_phys",
        "/// NEW-1: release the park-gate",
    );
    assert!(
        f.contains("wrapping_sub"),
        "heal: cap_owns_phys untyped arm uses the wrapping_sub range predicate"
    );
}

#[test]
fn defective_sites_verbatim_at_pin() {
    // The defect literals this lane's armed pins assert against --
    // re-derived verbatim at the pin point so a corrective lane's
    // re-aim has a stable cite.
    let space = scope_text(SPACE_RS);
    // F-CAP2-1: page-keyed record + single-page call site + leaf-cover
    // demote selection.
    let sb = region(
        &space,
        "pub(crate) struct SharedNarrowBound",
        "/// A-D1-1 `SharedFrame`",
    );
    assert!(sb.contains("pub owner: ObjectHandle"));
    assert!(sb.contains("pub gpa: u64"));
    // Re-aim (corr-w25-cap2): the bound names the demoted leaf's
    // extent -- this re-derivation now cites the healed literals.
    assert!(sb.contains("pub leaf_pages: u32"));
    assert!(sb.contains("pub flags: u64"));
    let protect = region(
        &space,
        "pub(crate) fn sharedframe_protect",
        "fn sharedframe_page_installs",
    );
    // Re-aim (corr-w25-cap2): one extent-keyed record per in-scope
    // leaf replaces the single-page call site.
    assert!(protect.contains("narrow_bound_record(owner, g, l, word)"));
    assert!(protect.contains("gpa_base - m.gpa < m.leaf_pages as u64 * 4096"));
    let consult = region(
        &space,
        "fn sharedframe_effective_bound",
        "/// A-D1-4 `SYS_SHAREDFRAME_PROTECT`",
    );
    // Re-aim (corr-w25-cap2): the consult is overlap in both
    // directions, wrap-safe.
    assert!(consult.contains("b.gpa.wrapping_sub(gpa) < leaf_pages * 4096"));
    assert!(consult.contains("gpa.wrapping_sub(b.gpa) < b.leaf_pages as u64 * 4096"));
    // F-CAP2-2: wrap-safe range predicate on the untyped arm.
    let f = region(
        &space,
        "pub(crate) fn cap_owns_phys",
        "/// NEW-1: release the park-gate",
    );
    // Re-aim (corr-w25-cap2): healed form.
    assert!(f.contains("p.wrapping_sub(base) < untyped.size()"));
}

#[test]
fn honest_negatives_hold() {
    // The verified-clean machinery this lane's audit doc enumerates --
    // the defended shapes must keep holding (a heal must not regress
    // them), asserted positively.
    let space = scope_text(SPACE_RS);
    // Generation-exact registry: retired slots skipped, checked_add only.
    assert!(space.contains("slot.generation == GEN_RETIRED"));
    assert!(space.contains("slot.generation.checked_add(1)"));
    // Reclaim: epoch-conditional clear + generation-replace enqueue +
    // claimed-set + zero-edge work queue.
    assert!(space.contains("ORPHAN_STATE"));
    assert!(space.contains("EnqueueOutcome::ReplacedStale"));
    assert!(space.contains("fn hand_claims_to_thread"));
    // Claim/complete: live_pre gate before any post-state commit.
    assert!(space.contains("domain.lifecycle == claim.pre_lifecycle"));
    // dma retain/release: symmetric dedup'd walks + rollback.
    assert!(space.contains("fn dma_retain_phys_range"));
    assert!(space.contains("fn dma_release_phys_range"));
    // IPC window doors: peek -> window consult -> op; bounded refusal
    // sweep.
    assert!(space.contains("fn ipc_recv_window_fits"));
    assert!(space.contains("fn ipc_skip_refused_senders"));
    // IPC send caps: GRANT gate per transferred cap.
    assert!(space.contains("capability missing GRANT right for IPC transfer"));
    // Claim decode fail-closed on non-contract bits.
    assert!(space.contains("claim target reserved bits 55:48 are non-zero"));
    // Narrowed ledger: demote-only intersect + honest full refusal.
    assert!(space.contains("b.flags &= flags"));
    assert!(space.contains("shared-frame narrowed-bound record capacity reached"));
    // Destroy/reclaim bookkeeping: every retention flags orphan work.
    assert!(space.contains("mark_orphan_work()"));
    // MMIO guard bound provably covers the parsers' bounded sources.
    assert!(space.contains("MAX_KERNEL_PROGRAMMED_MMIO"));
    // transfer policy door.
    assert!(scope_text(TP_RS).contains("destination_cnode_allows_insert"));
    // untyped checked arithmetic.
    assert!(scope_text(UT_RS).contains("checked_mul"));
    // cdt bounded worklists.
    assert!(scope_text(CDT_RS).contains("MAX_CDT_NODES"));
    // mint authored-record mask.
    assert!(scope_text(CAP_RS).contains("INTERRUPT_AUTHORED_MASK"));
}

#[test]
fn census_re_derived_at_pin_point() {
    // All counts re-derived at MY pin point, including this lane's own
    // admits.
    let tracker = read_anchor(TRACKER);
    let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
    // 1_280 at fork + 1 this lane's END row.
    // Re-aim (integrator, PR #876 merge): +1 rev-corr-platform END row
    // landed between this lane's fork and its merge.
    // Re-aim (corr-w25-cap2 union): +2 rows at fused head
    // (corr-w25-arch + rev-audit-arch) +1 this lane's END row.
    assert_eq!(rows, 1_285, "TRACK-U row census drifted");

    let lib = read_anchor(LIB);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    // 1_494 at fork + 1 this lane's END decl.
    // Re-aim (integrator, PR #876 merge): +1 r_rev_corr_platform decl.
    // Re-aim (corr-w25-cap2 union): +2 decls at fused head
    // (r_corr_w25_arch + r_rev_audit_arch) +1 r_corr_w25_cap2 decl.
    assert_eq!(decls, 1_499, "pub mod decl census drifted");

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
    // 1_683 at fork + 2 self-authored (this pin's two defect_cap2* fns;
    // the census needle is assembled via concat! so it adds zero).
    // Re-aim (integrator, PR #876 merge): +5 defect_arch* armed sites
    // landed by #875 between this lane's fork and its merge.
    assert_eq!(defect_sites, 1_691, "defect-site census drifted");

    let src = dir_loc(&repo_root().join("kernel/src"));
    // Re-aim (corr-w25-cap2 union): +64 arch heal legs fused
    // (corr-w25-arch) + +115 space.rs heal lines at fused head.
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
            name.starts_with("kernel/logs/w25-audit-cap2/")
                || name == "kernel/logs/solo-integration/w25-audit-cap2.cmd.txt",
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
    assert!(last_row.starts_with("| w25-audit-cap2 |") || crate::successor_admits(last_row));
    assert!(last_row.contains("AUDIT_CAP2.md") || crate::successor_admits(last_row));

    // lib.rs x3: sorted MODS + sorted ROWS + END decl.
    let lib = read_anchor(LIB);
    assert!(lib.contains("\"r_audit_cap2\""));
    assert!(lib.contains("\"| w25-audit-cap2 |\""));
    let last_decl = lib
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .last()
        .unwrap();
    assert!(last_decl == "pub mod r_audit_cap2;" || crate::successor_admits(last_decl.trim()));
    let lines: Vec<&str> = lib.lines().collect();
    let dpos = lines
        .iter()
        .position(|l| *l == "pub mod r_audit_cap2;")
        .expect("decl");
    assert!(
        lines[dpos - 1].contains("w25-audit-cap2"),
        "lane comment not above decl"
    );

    // .gitignore negations (brace line verbatim + unbraced twins +
    // sidecar).
    let gi = read_anchor(GITIGNORE);
    assert!(gi.contains("!kernel/logs/w25-audit-cap2/**/*.{log,txt}"));
    assert!(gi.contains("!kernel/logs/w25-audit-cap2/**/*.log"));
    assert!(gi.contains("!kernel/logs/w25-audit-cap2/**/*.txt"));
    assert!(gi.contains("!kernel/logs/solo-integration/w25-audit-cap2.cmd.txt"));

    // Evidence dir files exist.
    let root = repo_root();
    assert!(root.join("kernel/logs/w25-audit-cap2/sites.txt").exists());
    assert!(root.join("kernel/logs/w25-audit-cap2/census.txt").exists());
    assert!(root.join("kernel/logs/w25-audit-cap2/suite.log").exists());
    assert!(root
        .join("kernel/logs/solo-integration/w25-audit-cap2.cmd.txt")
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

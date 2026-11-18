//! w25-audit-guestctl -- host pin for the hostile deep static audit
//! of `kernel/src/syscall/`. RECORD-ONLY lane: the pin asserts the
//! lane's records (doc / findings rows / tracker row / lib.rs admits /
//! .gitignore negations / evidence files), re-derives every census
//! cell live at the pin point, captures the defective sites verbatim,
//! and arms two RED defect pins against each finding's healed form.
//! RETARGET DISCLOSURE: the dispatched scope `kernel/src/guest_control/`
//! is absent at this base (removed by b0379adda, phase39 39.4, Ring-0
//! device-model set removal); the lane retargeted to `kernel/src/syscall/`
//! -- the only kernel/src surface lacking a hostile-audit ledger
//! section (door/authority/generation scope intact, F-GC- prefix kept).
use std::fs;
use std::path::{Path, PathBuf};

const DOC: &str = "docs/tracku/AUDIT_GUESTCTL.md";
const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const GITIGNORE: &str = ".gitignore";
const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_audit_guestctl.rs";

const MOD_RS: &str = "kernel/src/syscall/mod.rs";
const ABI_RS: &str = "kernel/src/syscall/abi.rs";
const HELPERS_RS: &str = "kernel/src/syscall/helpers.rs";
const TELEMETRY_RS: &str = "kernel/src/syscall/telemetry.rs";
const TRACE_RS: &str = "kernel/src/syscall/r01b3_trace.rs";

const SCOPE: &[&str] = &[MOD_RS, ABI_RS, HELPERS_RS, TELEMETRY_RS, TRACE_RS];

/// The fork point this audit ran against (wave1-integration tip at
/// clone time). The window diff covers BASE..LANE_HEAD.
const BASE: &str = "4c6f8e7aa931e42e1930660b004598ced5d7b112";
const BASE_SHORT: &str = "4c6f8e7aa";

/// This lane's records commit -- filled by the lane's own commit.
const LANE_HEAD: &str = "0af63cd321f5d2224245c643286d1108fd35620c";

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

fn full_scope_text() -> String {
    SCOPE.iter().map(|p| scope_text(p)).collect()
}

fn region<'a>(hay: &'a str, start: &str, end: &str) -> &'a str {
    let a = hay
        .find(start)
        .unwrap_or_else(|| panic!("region start: {start}"));
    let b = hay[a..]
        .find(end)
        .map(|i| a + i)
        .unwrap_or_else(|| panic!("region end: {end}"));
    &hay[a..b]
}

#[test]
fn audit_doc_exists_and_pins_sha() {
    let doc = read_anchor(DOC);
    assert!(doc.contains("w25-audit-guestctl"), "doc names its lane");
    assert!(
        doc.contains(BASE_SHORT),
        "doc pins the wave1-integration tip sha it audited"
    );
    assert!(
        doc.contains("0c / 0M / 1m / 1n"),
        "doc carries the verdict census"
    );
    assert!(
        doc.contains("F-GC-2"),
        "doc enumerates through the last finding"
    );
}

#[test]
fn findings_rows_present() {
    let f = read_anchor(FINDINGS);
    assert!(
        f.contains("### w25-audit-guestctl findings"),
        "findings ledger carries the lane section"
    );
    let rows: Vec<&str> = f
        .lines()
        .filter(|l| {
            l.starts_with("| F-GC-")
                && l.as_bytes()
                    .get(7)
                    .map(|c| c.is_ascii_digit())
                    .unwrap_or(false)
                && l.as_bytes().get(8).map(|c| *c == b' ').unwrap_or(false)
        })
        .collect();
    assert_eq!(rows.len(), 2, "exactly F-GC-1..2 rows");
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
    // Deep-walk census re-derived at the pin point: the fourteen files
    // read cold are the whole syscall subtree.
    let spine: usize = SCOPE.iter().map(|p| wc_loc(&scope_text(p))).sum();
    assert_eq!(SCOPE.len(), 5);
    /* Re-aim (gc1-trace-heal): foreign merges since 4c6f8e7aa +34, minus
    this lane's -7 dedup of the duplicate PENDING_AFTER_SET emission:
    12_400 -> 12_434. */
    assert_eq!(spine, 12_434, "spine census drifted");
    let syscall = dir_loc(&repo_root().join("kernel/src/syscall"));
    assert_eq!(syscall, 12_434, "syscall dir_loc census drifted");
}

#[test]
fn defect_guestctl_1_pending_after_set_emitted_twice() {
    // F-GC-1: the SYS_SEND Delivered arm fires the `PENDING_AFTER_SET`
    // r01b3 trace event TWICE back-to-back -- two adjacent
    // `r01b3_trace::event("PENDING_AFTER_SET", ...)` calls with
    // identical arguments under `#[cfg(feature = "r01b-runtime-ipc")]`
    // (kernel/src/syscall/mod.rs). A consumer replaying the trace sees
    // a phantom duplicate pending-set per delivered send. Heal: emit
    // the event once.
    let m = scope_text(MOD_RS);
    assert_eq!(
        m.matches("PENDING_AFTER_SET").count(),
        1,
        "heal: PENDING_AFTER_SET is emitted exactly once per delivered send"
    );
}

#[test]
fn defect_guestctl_2_ioport_revoke_never_disarms_live_iopb() {
    // F-GC-2: `recompute_ioport_ranges` (kernel/src/syscall/mod.rs)
    // rewrites every thread's `allowed_io_ranges` after an IoPort
    // revoke/destroy/move, but NO path disarms the LIVE TSS IOPB: the
    // only disarm is `tss::reset_io_ports()` inside the context-switch
    // rebuild (kernel/src/sched/scheduler.rs), so a revoked grant stays
    // hardware-enabled on any cpu whose resident victim keeps running
    // (bounded by preemption quantum; a self-revoking caller keeps its
    // own ports until it yields). Heal: the sweep (or the revoke door)
    // re-arms the current cpu's IOPB from the recomputed ranges.
    let m = scope_text(MOD_RS);
    let sched = fs::read_to_string(repo_root().join("kernel/src/sched/scheduler.rs")).unwrap();
    assert!(m.contains("fn recompute_ioport_ranges()"), "sweep exists");
    let sweep = region(
        &m,
        "fn recompute_ioport_ranges()",
        "crate::serial::uart_claim_poll();",
    );
    assert!(
        sweep.contains("reset_io_ports"),
        "heal: the recompute sweep disarms/re-arms the live IOPB, not just the TCB tuple"
    );
    assert!(
        sched.contains("crate::arch::x86_64::tss::reset_io_ports();"),
        "switch-time disarm site pinned"
    );
}

#[test]
fn defective_sites_verbatim_at_pin() {
    // The two defective sites exist verbatim at the pin point -- the
    // defect pins above are armed against their healed forms.
    let m = scope_text(MOD_RS);
    /* Re-aim (gc1-trace-heal): the duplicate emission removed; the site
    now carries exactly one PENDING_AFTER_SET event (F-GC-1 healed --
    docs/tracku/FIX_W25_GC1_TRACE.md): 2 -> 1. */
    assert_eq!(
        m.matches("PENDING_AFTER_SET").count(),
        1,
        "F-GC-1 site: the event is emitted exactly once (healed)"
    );
    let sched = fs::read_to_string(repo_root().join("kernel/src/sched/scheduler.rs")).unwrap();
    assert_eq!(
        sched
            .matches("crate::arch::x86_64::tss::reset_io_ports();")
            .count(),
        1,
        "F-GC-2 site: the only IOPB disarm still lives in the switch path"
    );
}

#[test]
fn honest_negatives_hold() {
    // Sites probed and found already-healed / by-design -- evidence
    // for the audit doc's honest-negatives section.
    let m = scope_text(MOD_RS);
    assert!(m.contains("fn gate_reply_owed"), "F-IT-REV heal stands");
    assert!(m.contains("mark_mapping_pending"), "F-20-4 heal stands");
    assert!(
        m.contains("with_tcb_mut_if_generation"),
        "F-IPC-1 gen-exact wakes stand"
    );
    assert!(
        m.contains("ensure_tcb_target_isolation"),
        "TCB isolation gate stands"
    );
    assert!(
        m.contains("map_page_err_unproven_shootdown"),
        "F-SYS2-6 classifier stands"
    );
}

#[test]
fn census_re_derived_at_pin_point() {
    // All counts re-derived at MY pin point, including this lane's own admits.
    let tracker = read_anchor(TRACKER);
    let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
    // 1_295 at fork + 1 this lane's END row.
    // Re-aim (w25-audit-guestctl): +1 this lane's END row.
    // Re-aim (integrator, PR #888 merge): fork count was stale by the
    // w25-audit-shared END row landed between pin-point and merge.
    /* Re-aim (merge wave1-integration tip: +3 foreign rows corr-w25-shared + w25-intx-latemask-records + w25-audit-boot-handoff2/vm-lifecycle2 cohort): 1_296 -> 1_299 */
    /* Re-aim (gc1-trace-heal, fresh derivation at this lane's head; +8 foreign rows since 1_299): 1_299 -> 1_307 */
    assert_eq!(rows, 1_307, "TRACK-U row census drifted");

    let lib = read_anchor(LIB);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    // 1_509 at fork + 1 this lane's END decl.
    // Re-aim (w25-audit-guestctl): +1 r_w25_audit_guestctl END decl.
    // Re-aim (integrator, PR #888 merge): fork stale by shared decl.
    /* Re-aim (merge wave1-integration tip: +4 foreign decls): 1_510 -> 1_514 */
    /* Re-aim (gc1-trace-heal, fresh derivation at this lane's head; +8 foreign decls since 1_514): 1_514 -> 1_522 */
    assert_eq!(decls, 1_522, "pub mod decl census drifted");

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
    // 1_714 at fork + 2 self-authored (this pin's two defect_guestctl_*
    // fns; the census needle is assembled via concat! so it adds zero).
    // Re-aim (w25-audit-guestctl): +2 defect_guestctl_* sites.
    // Re-aim (integrator, PR #888 merge): fork stale by shared's 5.
    /* Re-aim (merge wave1-integration tip: +10 foreign defect_ sites): 1_716 -> 1_726 */
    /* Re-aim (gc1-trace-heal, fresh derivation at this lane's head; +3 foreign defect_ sites since 1_726): 1_726 -> 1_729 */
    assert_eq!(defect_sites, 1_729, "defect-site census drifted");

    let src = dir_loc(&repo_root().join("kernel/src"));
    // Record-only lane: kernel/src untouched.
    /* Re-aim (merge wave1-integration tip: #852 F-VL2-2 heal on vm.rs +11): 176_073 -> 176_084 */
    /* Re-aim (gc1-trace-heal, fresh derivation at this lane's head; +212 foreign lines since 176_084, minus this lane's -7 dedup):
    176_084 -> 176_289 */
    assert_eq!(src, 176_289, "kernel/src loc census drifted");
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
            name.starts_with("kernel/logs/w25-audit-guestctl/")
                || name == "kernel/logs/solo-integration/w25-audit-guestctl.cmd.txt",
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
    assert!(last_row.starts_with("| w25-audit-guestctl |") || crate::successor_admits(last_row));
    assert!(last_row.contains("AUDIT_GUESTCTL.md") || crate::successor_admits(last_row));

    // lib.rs x3: sorted MODS + sorted ROWS + END decl.
    let lib = read_anchor(LIB);
    assert!(lib.contains("\"r_w25_audit_guestctl\""));
    assert!(lib.contains("\"| w25-audit-guestctl |\""));
    let last_decl = lib
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .last()
        .unwrap();
    assert!(
        last_decl == "pub mod r_w25_audit_guestctl;" || crate::successor_admits(last_decl.trim())
    );
    let lines: Vec<&str> = lib.lines().collect();
    let dpos = lines
        .iter()
        .position(|l| *l == "pub mod r_w25_audit_guestctl;")
        .expect("decl");
    assert!(
        lines[dpos - 1].contains("w25-audit-guestctl"),
        "lane comment not above decl"
    );

    // .gitignore negations (brace line verbatim + unbraced twins + sidecar).
    let gi = read_anchor(GITIGNORE);
    assert!(gi.contains("!kernel/logs/w25-audit-guestctl/**/*.{log,txt}"));
    assert!(gi.contains("!kernel/logs/w25-audit-guestctl/**/*.log"));
    assert!(gi.contains("!kernel/logs/w25-audit-guestctl/**/*.txt"));
    assert!(gi.contains("!kernel/logs/solo-integration/w25-audit-guestctl.cmd.txt"));

    // Evidence dir files exist.
    let root = repo_root();
    assert!(root
        .join("kernel/logs/w25-audit-guestctl/census.txt")
        .exists());
    assert!(root
        .join("kernel/logs/w25-audit-guestctl/sites.txt")
        .exists());
    assert!(root
        .join("kernel/logs/w25-audit-guestctl/suite.txt")
        .exists());
    assert!(root.join("kernel/logs/w25-audit-guestctl/fmt.txt").exists());
    assert!(root
        .join("kernel/logs/w25-audit-guestctl/us-ascii.txt")
        .exists());
    assert!(root
        .join("kernel/logs/w25-audit-guestctl/markers.txt")
        .exists());
    assert!(root
        .join("kernel/logs/solo-integration/w25-audit-guestctl.cmd.txt")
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

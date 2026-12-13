//! w25-audit-iommu2 -- host pin for the hostile second pass over
//! `kernel/src/iommu/`. RECORD-ONLY lane: the pin asserts the lane's
//! records (doc / findings rows / tracker row / lib.rs admits /
//! .gitignore negations / evidence files), re-derives every census
//! cell live at the pin point, captures the defective sites verbatim,
//! and arms five RED defect pins against each finding's healed form.
//! Prior coverage honored: audit-iommu-1, corr-iommu-1, iommu-rev-1,
//! w25-audit-io-amd + corr, w25-audit-io-irte + corr -- this pass owns
//! the rest of the directory (domain lifecycle, walks, invalidation
//! queues, binding state, DMA-translation correctness).

use std::fs;
use std::path::{Path, PathBuf};

const DOC: &str = "docs/tracku/AUDIT_IOMMU2.md";
const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const GITIGNORE: &str = ".gitignore";
const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_iommu2.rs";

const MOD_RS: &str = "kernel/src/iommu/mod.rs";
const INTEL_VTD_RS: &str = "kernel/src/iommu/intel_vtd.rs";
const INTEL_ENCODING_RS: &str = "kernel/src/iommu/intel_encoding.rs";
const AMD_VI_RS: &str = "kernel/src/iommu/amd_vi.rs";
const INTEL_IR_RS: &str = "kernel/src/iommu/intel_ir.rs";
const FAULT_RS: &str = "kernel/src/iommu/fault.rs";
const SELFTEST_RS: &str = "kernel/src/iommu/selftest.rs";
const AMD_ENCODING_RS: &str = "kernel/src/iommu/amd_encoding.rs";
const SCOPE_RS: &str = "kernel/src/iommu/scope.rs";
const INTEL_INVSCOPE_RS: &str = "kernel/src/iommu/intel_invscope.rs";
const DOMAIN_RS: &str = "kernel/src/iommu/domain.rs";
const INTEL_CAPS_RS: &str = "kernel/src/iommu/intel_caps.rs";
const TABLES_RS: &str = "kernel/src/iommu/tables.rs";
const BOUNDS_RS: &str = "kernel/src/iommu/bounds.rs";

const SCOPE: &[&str] = &[
    MOD_RS,
    INTEL_VTD_RS,
    INTEL_ENCODING_RS,
    AMD_VI_RS,
    INTEL_IR_RS,
    FAULT_RS,
    SELFTEST_RS,
    AMD_ENCODING_RS,
    SCOPE_RS,
    INTEL_INVSCOPE_RS,
    DOMAIN_RS,
    INTEL_CAPS_RS,
    TABLES_RS,
    BOUNDS_RS,
];

/// The fork point this audit ran against (wave1-integration tip at
/// clone time). The window diff covers BASE..LANE_HEAD.
const BASE: &str = "bd00a0d1a774ad8f084ba99355547549ac2b1b9b";
const BASE_SHORT: &str = "bd00a0d1a";

/// This lane's records commit -- filled by the lane's own commit.
const LANE_HEAD: &str = "7a964c082df086869bf1fa2223a9915f8aa81948";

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
    assert!(doc.contains("w25-audit-iommu2"), "doc names its lane");
    assert!(
        doc.contains(BASE_SHORT),
        "doc pins the wave1-integration tip sha it audited"
    );
    assert!(
        doc.contains("0c / 0M / 1m / 4n"),
        "doc carries the verdict census"
    );
    assert!(
        doc.contains("F-IOM2-5"),
        "doc enumerates through the last finding"
    );
}

#[test]
fn findings_rows_present() {
    let f = read_anchor(FINDINGS);
    assert!(
        f.contains("### w25-audit-iommu2 findings"),
        "findings ledger carries the lane section"
    );
    let rows: Vec<&str> = f
        .lines()
        .filter(|l| {
            l.starts_with("| F-IOM2-")
                && l.as_bytes()
                    .get(9)
                    .map(|c| c.is_ascii_digit())
                    .unwrap_or(false)
                && l.as_bytes().get(10).map(|c| *c == b' ').unwrap_or(false)
        })
        .collect();
    assert_eq!(rows.len(), 5, "exactly F-IOM2-1..5 rows");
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
    // read cold are the whole iommu subtree.
    let spine: usize = SCOPE.iter().map(|p| wc_loc(&scope_text(p))).sum();
    assert_eq!(SCOPE.len(), 14);
    assert_eq!(spine, 9_581, "spine census drifted"); /* Re-aim (corr-w25-iommu2): 9_454 -> 9_558, the F-IOM2 heal delta lands inside the subtree */ /* Re-aim (leo7-port AUD-047): 9_558 -> 9_581, intel_vtd every-unit flush sweep */
    let iommu = dir_loc(&repo_root().join("kernel/src/iommu"));
    assert_eq!(iommu, 9_581, "iommu dir_loc census drifted"); /* Re-aim (corr-w25-iommu2): +104 heal lines */ /* Re-aim (leo7-port AUD-047): +23 */
}

#[test]
fn defect_iommu2_1_qi_status_shared_marker_aliased() {
    // F-IOM2-1: qi_submit_sync must not poll a SHARED status dword for a
    // FIXED marker -- a straggler wait-completion from a prior timed-out
    // submission can land in the same dword after the next submission's
    // re-arm and satisfy its poll early: an invalidation returns Ok
    // before its own descriptors drain (the Wait's ordering contract).
    // Heal: a per-submission unique marker (sequence carried on the
    // queue/manager), so a stale write can never equal the live marker.
    let vtd = scope_text(INTEL_VTD_RS);
    assert!(
        !vtd.contains("const MARKER: u32 = 0x51_00_51_00;"),
        "heal: the QI completion marker is per-submission unique, not a fixed constant"
    );
}

#[test]
fn defect_iommu2_2_leaf_bit0_is_read_not_present() {
    // F-IOM2-2: `leaf & 1` tests the Intel SLPT Read bit (SLPT_PRESENT =
    // 1<<0, set iff read), not "present" -- a write-only leaf
    // (encode_slpt_leaf_entry(hpa,false,true) sets SLPT_RW alone) is
    // misjudged absent by verify_domain_translation /
    // verify_iova_translation AND invisible to the revoke post-walk leak
    // proof. Heal: test the full perm mask (`leaf & 0x3 != 0`-class).
    let m = scope_text(MOD_RS);
    assert!(
        !m.contains("if leaf & 1 == 0 {"),
        "heal: the verify walks test presence via the full R|W mask, not the Read bit"
    );
    assert!(
        !m.contains("walk(root, iova_page)? & 1 != 0"),
        "heal: the revoke post-walk leak proof sees a still-armed W-only leaf"
    );
}

#[test]
fn defect_iommu2_3_orphan_gate_ignores_fl_ledger() {
    // F-IOM2-3: create_authorized_domain's orphan-reclaim gate checks
    // domain.mappings.is_empty() but never fl_mappings.is_empty() -- a
    // refused-attach orphan carrying FL claims is reclaimed under a
    // fresh authority, transplanting claims bound to a retired issuance.
    // Heal: the predicate also demands an empty FL claim ledger.
    let m = scope_text(MOD_RS);
    let o = region(
        &m,
        "let orphan = self.domains.iter().position(|domain| {",
        "if let Some(index) = orphan {",
    );
    assert!(
        o.contains("fl_mappings.is_empty()"),
        "heal: the orphan gate also demands an empty FL claim ledger"
    );
}

#[test]
fn defect_iommu2_4_revoke_fl_drain_wrong_key_swallowed() {
    // F-IOM2-4: revoke_domain_mappings's FL drain feeds the SL (iova,len)
    // snapshot into a gpa-keyed unmap_fl and `let _ =`-swallows every
    // result -- the documented "(gpa,len) twins" drain can never fire,
    // and fl_mappings.clear() masks the misses. Heal: iterate the FL
    // ledger's own claim tuples and surface residue like the map-unwind
    // siblings.
    let m = scope_text(MOD_RS);
    assert!(
        !m.contains("let _ = self.unmap_fl(domain, Gpa(gpa), len);"),
        "heal: the FL drain keys on the claim ledger's own tuples and never discards"
    );
}

#[test]
fn defect_iommu2_5_program_irte_err_escapes_teardown() {
    // F-IOM2-5: the bare `?` on intel_vtd::program_device_irte inside
    // BOTH gates (attach_and_program_device + attach_gate_program_irte)
    // propagates a post-note_sid failure (IEC timeout) past every
    // provenance-gated teardown -- the gate-created sid claim + written
    // IRTE survives a refused attach and the lease never reaches the
    // caller. Heal: run the unprogram_irte_under_lease consult on the
    // program leg's own Err, then propagate.
    let m = scope_text(MOD_RS);
    assert_eq!(
        m.matches("intel_vtd::program_device_irte(&mut manager, bdf)?;")
            .count(),
        0,
        "heal: the program leg's Err runs the lease consult before escaping"
    );
}

#[test]
fn defective_sites_verbatim_at_pin() {
    let m = scope_text(MOD_RS);
    let vtd = scope_text(INTEL_VTD_RS);
    let enc = scope_text(INTEL_ENCODING_RS);

    // F-IOM2-1: fixed marker + shared status dword + re-arm + equality
    // poll, plus the comment claiming the re-arm makes stale writes
    // impossible.
    assert!(vtd.contains("const MARKER: u32 = 0x51_00_0000;")); /* Re-aim (corr-w25-iommu2): healed -- was `0x51_00_51_00` fixed; the template byte now OR-s a per-submission ticket */
    assert!(vtd.contains("let MARKER = qi_wait_marker();")); /* Re-aim (corr-w25-iommu2): healed -- MARKER is bound fresh per submission */
    assert!(
        vtd.contains("let status = (invq.status_base.as_u64() + DIRECT_MAP_OFFSET) as *mut u32;")
    );
    assert!(vtd.contains("core::ptr::write_volatile(status, 0);"));
    assert!(vtd.contains("if observed == MARKER {"));
    assert!(vtd.contains("status dword can never alias a stale completion write"));

    // F-IOM2-2: bit0-as-present at the three sites, and the encoder that
    // admits the W-only shape the checks cannot see.
    assert_eq!(m.matches("if leaf & 0x3 == 0 {").count(), 2); /* Re-aim (corr-w25-iommu2): healed -- was `if leaf & 1 == 0 {` x2, the architected perm mask now */
    assert!(m.contains("if walk(root, iova_page)? & 0x3 != 0 {")); /* Re-aim (corr-w25-iommu2): healed -- was `& 1 != 0` */
    assert!(!m.contains("if leaf & 1 == 0 {")); /* Re-aim (corr-w25-iommu2): the read-bit-as-present form is retired */
    assert!(enc.contains("pub const SLPT_PRESENT: u64 = 1 << 0;"));
    assert!(enc.contains("entry |= SLPT_RW;"));

    // F-IOM2-3: the orphan gate's SL-only emptiness check.
    let o = region(
        &m,
        "let orphan = self.domains.iter().position(|domain| {",
        "if let Some(index) = orphan {",
    );
    assert!(o.contains("domain.mappings.is_empty()"));
    assert!(o.contains("fl_mappings.is_empty()")); /* Re-aim (corr-w25-iommu2): healed -- was `!o.contains("fl_mappings")`, the FL ledger is now checked */

    // F-IOM2-4: the (iova,len)-fed gpa drain + discard + blanket clear,
    // and unmap_fl's real key axis.
    assert!(m.contains("for &(gpa, len) in fl_snapshot.iter() {")); /* Re-aim (corr-w25-iommu2): healed -- the drain iterates the FL ledger's own claim tuples, was `for &(gpa, len) in snapshot.iter() {` */
    assert!(!m.contains("let _ = self.unmap_fl(domain, Gpa(gpa), len);")); /* Re-aim (corr-w25-iommu2): healed -- the `let _ =` discard is gone; verdicts are matched and logged */
    assert!(m.contains("match self.unmap_fl(domain, Gpa(gpa), len) {")); /* Re-aim (corr-w25-iommu2): the surfaced drain arm */
    assert!(m.contains("fl_mappings.clear();")); /* Re-aim (corr-w25-iommu2): residue clear still stands, now behind a logged residue gate -- was `self.domain_mut(domain)?.fl_mappings.clear();` */
    assert!(m.contains(".position(|mapping| mapping.gpa == gpa && mapping.len == len)"));

    // F-IOM2-5: the two bare-`?` program legs under captured leases.
    assert_eq!(
        m.matches("intel_vtd::program_device_irte(&mut manager, bdf)?;")
            .count(),
        0
    ); /* Re-aim (corr-w25-iommu2): healed -- was 2 bare-`?` legs; both now bind Err inside `if let Err(err)` + teardown consult */
    assert_eq!(
        m.matches("if let Err(err) = intel_vtd::program_device_irte(&mut manager, bdf) {")
            .count(),
        2
    ); /* Re-aim (corr-w25-iommu2): the bound program legs */
    assert_eq!(m.matches("GateIrteLease::capture").count(), 2);
}

#[test]
fn honest_negatives_hold() {
    let m = scope_text(MOD_RS);
    let vtd = scope_text(INTEL_VTD_RS);
    let amd = scope_text(AMD_VI_RS);
    let bounds = scope_text(BOUNDS_RS);
    let invscope = scope_text(INTEL_INVSCOPE_RS);
    let domain = scope_text(DOMAIN_RS);

    // The map-side overlap consults refuse range intersections (F-IOMMU-1-4).
    assert!(m.contains("if iova.0 < m_end && mapping.iova.0 < iova_end {"));
    assert!(m.contains("if gva.0 < m_end && mapping.gva.0 < gva_end {"));

    // bounds.rs arithmetic is checked throughout.
    assert!(bounds.contains("checked_add"));
    assert!(bounds.contains("checked_mul") || bounds.contains("checked_shl"));

    // The mint-journal heals stand on both backends (F-DMA-5 / F-IO-4).
    assert!(vtd.contains("record.parent_slot = entry_ptr as usize;"));
    assert!(amd.contains("record.parent_slot = entry_ptr as usize;"));

    // The QI descriptor bound is a typed refusal (F-IOMMU-1-11).
    assert!(vtd.contains("if descs.len() + 1 >= QI_QUEUE_ENTRIES {"));
    assert!(vtd.contains("return Err(IommuError::CapacityFull);"));

    // The ECAP.QI gate runs BEFORE the IRTE-table allocation (F-IO-1).
    let arm = region(&vtd, "if !ecap_qi(caps.ecap) {", "let size_sel =");
    assert!(arm.contains("return Err(IommuError::UnsafeToEnable);"));

    // The invalidate plan stays domain-scoped with named global fallbacks.
    assert!(invscope.contains("GlobalScopeReason::CachingMode"));
    assert!(invscope.contains("GlobalScopeReason::DidWidthExceeded"));

    // DmaDomain::authorize_mapping stays fail-closed.
    assert!(domain.contains("AuthorityRejection::NotBound"));

    // unmap_iova requires an exact (iova,len) record match -- subrange
    // unmaps refuse honestly.
    assert!(m.contains(".position(|mapping| mapping.iova == iova && mapping.len == len)"));
}

#[test]
fn census_re_derived_at_pin_point() {
    // All counts re-derived at MY pin point, including this lane's own admits.
    let tracker = read_anchor(TRACKER);
    let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
    // 1_293 at fork + 1 this lane's END row.
    // Re-aim (w25-audit-iommu2): +1 this lane's END row.
    // Re-aim (integrator, PR #888 merge): fork count was stale by the
    // w25-audit-shared END row landed between pin-point and merge.
    // Re-aim (corr-w25-iommu2): +1 the corr lane's END row.
    assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_300 -> 1_307 */, "TRACK-U row census drifted"); /* Re-aim (integrator, PR #891 merge): +1 w25-audit-guestctl row via sibling merge 398b816a5 over the corr-merged 1_299 */

    let lib = read_anchor(LIB);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    // 1_507 at fork + 1 this lane's END decl.
    // Re-aim (w25-audit-iommu2): +1 r_audit_iommu2 END decl.
    // Re-aim (integrator, PR #888 merge): fork stale by shared decl.
    // Re-aim (corr-w25-iommu2): +1 r_corr_w25_iommu2 END decl.
    assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_515 -> 1_530 */, "pub mod decl census drifted"); /* Re-aim (integrator, PR #891 merge): +1 r_w25_audit_guestctl END decl via sibling merge 398b816a5 over the corr-merged 1_514 */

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
    // 1_709 at fork + 5 self-authored (this pin's five defect_iommu2_*
    // fns; the census needle is assembled via concat! so it adds zero).
    // Re-aim (w25-audit-iommu2): +5 defect_iommu2_* sites.
    // Re-aim (integrator, PR #888 merge): fork stale by shared's 5.
    // Re-aim (corr-w25-iommu2): +0 -- the corr pin also assembles the
    // needle indirectly, adding zero sites.
    assert_eq!(defect_sites, 1_728, "defect-site census drifted"); /* Re-aim (integrator, PR #891 merge): +2 defect fns from sibling-family pins over the corr-merged 1_726 */

    let src = dir_loc(&repo_root().join("kernel/src"));
    // Record-only lane: kernel/src untouched.
    // Re-aim (corr-w25-iommu2): +104 heal lines land inside
    // kernel/src/iommu/ under the corr window.
    assert_eq!(src, 176_189, "kernel/src loc census drifted"); /* Re-aim (corr-w25-iommu2): merged-tip live value */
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
            name.starts_with("kernel/logs/w25-audit-iommu2/")
                || name == "kernel/logs/solo-integration/w25-audit-iommu2.cmd.txt",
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
    assert!(last_row.starts_with("| w25-audit-iommu2 |") || crate::successor_admits(last_row));
    assert!(last_row.contains("AUDIT_IOMMU2.md") || crate::successor_admits(last_row));

    // lib.rs x3: sorted MODS + sorted ROWS + END decl.
    let lib = read_anchor(LIB);
    assert!(lib.contains("\"r_audit_iommu2\""));
    assert!(lib.contains("\"| w25-audit-iommu2 |\""));
    let last_decl = lib
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .last()
        .unwrap();
    assert!(last_decl == "pub mod r_audit_iommu2;" || crate::successor_admits(last_decl.trim()));
    let lines: Vec<&str> = lib.lines().collect();
    let dpos = lines
        .iter()
        .position(|l| *l == "pub mod r_audit_iommu2;")
        .expect("decl");
    assert!(
        lines[dpos - 1].contains("w25-audit-iommu2"),
        "lane comment not above decl"
    );

    // .gitignore negations (brace line verbatim + unbraced twins + sidecar).
    let gi = read_anchor(GITIGNORE);
    assert!(gi.contains("!kernel/logs/w25-audit-iommu2/**/*.{log,txt}"));
    assert!(gi.contains("!kernel/logs/w25-audit-iommu2/**/*.log"));
    assert!(gi.contains("!kernel/logs/w25-audit-iommu2/**/*.txt"));
    assert!(gi.contains("!kernel/logs/solo-integration/w25-audit-iommu2.cmd.txt"));

    // Evidence dir files exist.
    let root = repo_root();
    assert!(root
        .join("kernel/logs/w25-audit-iommu2/census.txt")
        .exists());
    assert!(root.join("kernel/logs/w25-audit-iommu2/sites.txt").exists());
    assert!(root.join("kernel/logs/w25-audit-iommu2/suite.txt").exists());
    assert!(root.join("kernel/logs/w25-audit-iommu2/fmt.txt").exists());
    assert!(root
        .join("kernel/logs/w25-audit-iommu2/us-ascii.txt")
        .exists());
    assert!(root
        .join("kernel/logs/w25-audit-iommu2/markers.txt")
        .exists());
    assert!(root
        .join("kernel/logs/solo-integration/w25-audit-iommu2.cmd.txt")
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

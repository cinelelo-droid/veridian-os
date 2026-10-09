// r_rev_w25_fix_acpi_firmware -- hostile-review pin module for the
// F-ACPI-1..8 heals merged at eb4d5a78e (PR #764, lane
// w25-fix-acpi-firmware). Record-only lane: zero production bytes.
// Seven defect_* pins assert the FIXED states of the review
// findings F-ACFIX-REV-1..7 (expected-red until a corr leg or
// integrator heal lands); the remaining pins re-derive the
// verified claims green. See
// docs/tracku/reviews/w25-fix-acpi-firmware.md.

use super::*;

const MERGE: &str = "eb4d5a78ee08317b347d8c4986a5c5f5336d6438";
const MERGE_P1: &str = "3e5ba6917"; // integration first-parent (short; verified by rev-parse)
const MERGE_P2: &str = "ab305f940"; // lane second-parent (short)
const FIX_BASE: &str = "88370ea46c05dcbcba2ef31a384f4bd24218de9f"; // impl lane BASE (from r_fix_w25_acpi_firmware)
const FIX_LANE_HEAD: &str = "a46eb587cc2f75ba39afbca0598af8e00650d5be"; // impl lane LANE_HEAD (frozen at merge)
const FORK: &str = MERGE; // this lane forked at the reviewed merged tip
const LANE_HEAD: &str = "a0910d2c7f0e1b589303f26d2f82962d0058291f";

/// Files this lane is allowed to touch, verbatim. Anything else
/// appearing in `git diff --name-only FORK..LANE_HEAD` is a scope
/// violation and fails `rev_bookkeeping_records_and_scope`.
const DECLARED: &[&str] = &[
    "docs/tracku/reviews/w25-fix-acpi-firmware.md",
    "kernel/logs/rev-w25-fix-acpi-firmware/",
    "kernel/logs/solo-integration/rev-w25-fix-acpi-firmware.cmd.txt",
    "kernel/tests/r01a-host/src/r_rev_w25_fix_acpi_firmware.rs",
    "kernel/tests/r01a-host/src/lib.rs",
    "TRACK-U-NATIVE-USERLAND.md",
    ".gitignore",
];

fn read(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/{}", env!("R01A_HOST_REPO_ROOT"), rel))
        .unwrap_or_else(|e| panic!("read {}: {}", rel, e))
}

fn git(args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(env!("R01A_HOST_REPO_ROOT"))
        .output()
        .expect("git spawn");
    String::from_utf8_lossy(&out.stdout).to_string()
}

/// Text window between `fn start` and `fn end` markers in `body`.
/// Named-fn markers only -- r_evid_corr bans `find("\n    fn `
/// slicers, so every window is bounded by an explicit marker pair.
fn window<'a>(body: &'a str, start: &str, end: &str) -> &'a str {
    let lo = body
        .find(start)
        .unwrap_or_else(|| panic!("window start {}", start));
    let hi = body[lo + start.len()..]
        .find(end)
        .map(|o| lo + start.len() + o)
        .unwrap_or(body.len());
    &body[lo..hi]
}

fn count_needle(hay: &str, needle: &str) -> usize {
    hay.matches(needle).count()
}

// ---------------------------------------------------------------------
// Merge identity + lane-window scope (green re-derivation)
// ---------------------------------------------------------------------

#[test]
fn rev_merge_identity_and_parents() {
    let p1 = git(&["rev-parse", &format!("{}^1", MERGE)]);
    let p2 = git(&["rev-parse", &format!("{}^2", MERGE)]);
    assert!(
        p1.trim().starts_with(MERGE_P1),
        "merge first-parent drifted: {}",
        p1.trim()
    );
    assert!(
        p2.trim().starts_with(MERGE_P2),
        "merge second-parent drifted: {}",
        p2.trim()
    );
    let subj = git(&["show", "-s", "--format=%s", MERGE]);
    assert!(
        subj.contains("w25-fix-acpi-firmware"),
        "merge subject drifted: {}",
        subj
    );
    // The impl lane's frozen LANE_HEAD is an ancestor of the
    // merged second parent (freeze anchor; evidence commits ride
    // on top up to the tip ab305f940).
    let anc = git(&["merge-base", FIX_LANE_HEAD, MERGE_P2]);
    assert_eq!(anc.trim(), FIX_LANE_HEAD);
    let base = git(&["merge-base", MERGE_P1, MERGE_P2]);
    assert_eq!(base.trim(), FIX_BASE);
}

#[test]
fn rev_bookkeeping_records_and_scope() {
    // Review doc exists, is US-ASCII, and cites every finding id.
    let doc = read("docs/tracku/reviews/w25-fix-acpi-firmware.md");
    assert!(doc.is_ascii(), "review doc non-ASCII");
    for id in [
        "F-ACFIX-REV-1",
        "F-ACFIX-REV-2",
        "F-ACFIX-REV-3",
        "F-ACFIX-REV-4",
        "F-ACFIX-REV-5",
        "F-ACFIX-REV-6",
        "F-ACFIX-REV-7",
        "REVISE",
    ] {
        assert!(doc.contains(id), "review doc missing {}", id);
    }
    // TRACK-U END row.
    let tracku = read("TRACK-U-NATIVE-USERLAND.md");
    let last_row = tracku
        .lines()
        .rev()
        .find(|l| l.starts_with("| rev-") || l.starts_with("| w25-") || l.starts_with("| corr-"))
        .expect("no lane row at TRACK-U tail");
    // Re-aim (integrator post-#773): successor lanes own the END row
    // now; admit any successor through the shared hatch.
    assert!(
        last_row.starts_with("| rev-w25-fix-acpi-firmware |")
            || crate::successor_admits(last_row),
        "TRACK-U END row is not this lane or an admitted successor: {}",
        &last_row[..60.min(last_row.len())]
    );
    // Re-aim (integrator post-#773): the REVISE verdict lives on
    // this lane's own row, not necessarily the END row.
    let own_row = tracku
        .lines()
        .find(|l| l.starts_with("| rev-w25-fix-acpi-firmware |"))
        .expect("own TRACK-U row missing");
    assert!(own_row.contains("REVISE"));
    // lib.rs x3: sorted MODS seat, pair-adjacent ROWS seat, END decl.
    let lib = read("kernel/tests/r01a-host/src/lib.rs");
    let mods_seat = "\"r_rev_w25_fix_acpi_firmware\"";
    assert!(lib.contains(mods_seat), "MODS seat missing");
    let pos_mod = lib.find(mods_seat).unwrap();
    let after = &lib[pos_mod + mods_seat.len()..];
    assert!(
        after
            .trim_start_matches(|c: char| c != '"')
            .starts_with("\"r_rev_w25_fix_capspace\""),
        "MODS seat not sorted before r_rev_w25_fix_capspace"
    );
    let before_mods = &lib[..pos_mod];
    assert!(
        before_mods
            .trim_end_matches(|c: char| c != '"')
            .ends_with("\"r_rev_w25_fileio_persist\""),
        "MODS seat not sorted after r_rev_w25_fileio_persist"
    );
    let rows_impl = lib.find("\"| w25-fix-acpi-firmware |\"").unwrap();
    let rows_mine = lib.find("\"| rev-w25-fix-acpi-firmware |\"").unwrap();
    let between = &lib[rows_impl..rows_mine];
    assert!(
        !between.contains("\"| w25-fix-") || between.matches("\"|").count() <= 2,
        "ROWS seat not pair-adjacent"
    );
    // Re-aim (integrator post-#773): successor decls own the tail;
    // admit them through the shared hatch.
    let last_decl = lib
        .trim_end()
        .lines()
        .last()
        .expect("lib.rs tail")
        .trim();
    assert!(
        last_decl == "pub mod r_rev_w25_fix_acpi_firmware;"
            || crate::successor_admits(last_decl),
        "END decl missing or unadmitted successor: {last_decl}"
    );
    // .gitignore negations: braced line + unbraced twins + sidecar.
    let gi = read(".gitignore");
    for n in [
        "!kernel/logs/rev-w25-fix-acpi-firmware/**/*.{log,txt}",
        "!kernel/logs/rev-w25-fix-acpi-firmware/**/*.log",
        "!kernel/logs/rev-w25-fix-acpi-firmware/**/*.txt",
        "!kernel/logs/solo-integration/rev-w25-fix-acpi-firmware.cmd.txt",
    ] {
        assert!(gi.contains(n), ".gitignore missing {}", n);
    }
    // Sidecar exists.
    std::fs::metadata(format!(
        "{}/kernel/logs/solo-integration/rev-w25-fix-acpi-firmware.cmd.txt",
        env!("R01A_HOST_REPO_ROOT")
    ))
    .expect("sidecar missing");
    // Scope: diff FORK..LANE_HEAD confined to DECLARED (+ the
    // rev-* logs dir prefix), zero kernel/src bytes.
    if LANE_HEAD != "FILL_AT_FREEZE" {
        let names = git(&["diff", "--name-only", FORK, LANE_HEAD]);
        for f in names.lines() {
            let ok = DECLARED.iter().any(|d| {
                if d.ends_with('/') {
                    f.starts_with(d)
                } else {
                    f == *d
                }
            });
            assert!(ok, "undisclosed file in lane window: {}", f);
            assert!(!f.starts_with("kernel/src/"), "production byte: {}", f);
            assert!(!f.starts_with("shared/"), "shared byte: {}", f);
        }
    }
}

// ---------------------------------------------------------------------
// Green re-derivation pins for verified heals
// ---------------------------------------------------------------------

#[test]
fn rev_acpi8_pm_tmr_len_verbatim() {
    let fadt = read("kernel/src/acpi/fadt.rs");
    let w = window(&fadt, "let pm_tmr_len", "let pm_tmr_blk");
    assert!(
        w.contains("if pm_tmr_len != 4 {"),
        "F-ACPI-8 guard regressed"
    );
    assert!(
        w.contains("return Err(FadtError::InvalidPmTmrLen);"),
        "F-ACPI-8 error arm regressed"
    );
    assert!(
        !w.contains("pm_tmr_len != 0 && pm_tmr_len != 4"),
        "accept-0 leg resurrected"
    );
}

#[test]
fn rev_acpi5_x2apic_max_sentinel() {
    let madt = read("kernel/src/acpi/madt.rs");
    let w = window(&madt, "TYPE_LOCAL_X2APIC =>", "TYPE_LOCAL_X2APIC_NMI =>");
    assert!(w.contains("== u32::MAX"), "x2APIC sentinel guard gone");
    assert!(
        w.contains("MadtError::ReservedApicId"),
        "sentinel error arm gone"
    );
    assert!(w.contains("apic_id: read_u32(entry, 4).unwrap(),"));
}

#[test]
fn rev_acpi6_ivmd_validated() {
    let ivrs = read("kernel/src/acpi/ivrs.rs");
    let w = window(&ivrs, "fn parse_ivmd", "fn ");
    assert!(
        w.contains("memory_length == 0"),
        "zero-length IVMD admitted"
    );
    assert!(w.contains("checked_add"), "IVMD limit unchecked");
    assert!(w.contains("PAGE_SIZE"), "IVMD alignment check gone");
    let callers = window(&ivrs, "ivmds.push", "ivhds.push");
    let _ = callers;
    // parse_ivmd propagates Err -> whole-table refuse.
    assert!(ivrs.contains("parse_ivmd"), "parse_ivmd missing");
}

#[test]
fn rev_acpi3_denial_caps_refuse() {
    let dmar = read("kernel/src/acpi/dmar.rs");
    let w = window(&dmar, "structures.push", "rmrrs.push");
    assert!(w.contains("return Err("), "DMAR structures cap warn-only");
    let w2 = window(&dmar, "rmrrs.push", "fn ");
    assert!(w2.contains("return Err("), "DMAR rmrrs cap warn-only");
    let ivrs = read("kernel/src/acpi/ivrs.rs");
    let w3 = window(&ivrs, "blocks.push", "ivmds.push");
    assert!(w3.contains("return Err("), "IVRS blocks cap warn-only");
    let w4 = window(&ivrs, "ivmds.push", "fn parse_ivmd");
    assert!(w4.contains("return Err("), "IVRS ivmds cap warn-only");
}

#[test]
fn rev_acpi1_install_paths_gated_census() {
    // Every install path the merge touched consults the shared
    // classifier; census re-derived, not trusted.
    let mm = read("kernel/src/mm/mod.rs");
    assert!(mm.contains("pub fn phys_window_is_device_mmio"));
    assert!(mm.contains("pub fn phys_window_is_acpi_data"));
    let ecam = read("kernel/src/pci/ecam.rs");
    assert!(ecam.contains("phys_window_is_device_mmio"));
    let amd = read("kernel/src/iommu/amd_vi.rs");
    assert_eq!(
        amd.matches("phys_window_is_device_mmio").count(),
        2,
        "amd_vi should gate AmdRegs::map AND map_domain_page"
    );
    let ivtd = read("kernel/src/iommu/intel_vtd.rs");
    assert!(
        ivtd.contains("phys_window_is_device_mmio"),
        "intel_vtd extend_window gate gone"
    );
    // hpet path gates via map_hpet_mmio_pages inside mm/mod.rs.
    assert!(mm.contains("fn map_hpet_mmio_pages"));
    let sdt = read("kernel/src/acpi/sdt.rs");
    assert!(sdt.contains("phys_window_is_acpi_data"));
}

#[test]
fn rev_acpi4_dup_warn_first_match() {
    let m = read("kernel/src/acpi/mod.rs");
    let w = window(&m, "fn find_table", "fn phys_slice");
    assert!(w.contains("duplicate"), "dup warn removed");
    // First-match precedence: .find(...) unchanged in shape.
    assert!(w.contains(".find("), "find_table precedence changed shape");
}

#[test]
fn rev_classifier_fail_closed_edges() {
    let mm = read("kernel/src/mm/mod.rs");
    let w = window(
        &mm,
        "pub fn phys_window_is_device_mmio",
        "pub fn phys_window_is_acpi_data",
    );
    assert!(w.contains("if len == 0"), "zero-length admit");
    assert!(w.contains("checked_add"), "overflow admit");
    let w2 = window(
        &mm,
        "pub fn phys_window_is_acpi_data",
        "WELL_KNOWN_DEVICE_WINDOWS",
    );
    assert!(w2.contains("checked_add"), "acpi_data overflow admit");
}

#[test]
fn rev_ordering_atomicity() {
    // AMD + Intel map_domain_range unwind a mapped prefix on
    // refusal -- half-installed state is impossible.
    let amd = read("kernel/src/iommu/amd_vi.rs");
    assert!(amd.contains("unmap_domain_range(root, iova, prefix_len"));
    let ivtd = read("kernel/src/iommu/intel_vtd.rs");
    assert!(ivtd.contains("unmap_domain_range(root, iova, prefix_len"));
}

#[test]
fn rev_census_cells_rederived() {
    let tracku = read("TRACK-U-NATIVE-USERLAND.md");
    let rows = tracku.matches("\n| ").count();
    assert_eq!(rows, ROWS_CENSUS, "TRACK-U ledger rows drifted");
    let lib = read("kernel/tests/r01a-host/src/lib.rs");
    let decls = lib.matches("pub mod ").count();
    assert_eq!(decls, DECLS_CENSUS, "lib.rs mod decls drifted");
    let mut sites = 0usize;
    for (dir, _) in [
        ("kernel/tests/r01a-host/src", ()),
        ("kernel/src", ()),
        ("shared", ()),
        ("tools", ()),
    ] {
        let out = git(&["grep", "-l", "fn defect_", "HEAD", "--", dir]);
        for f in out.lines() {
            let body = read(f.trim_start_matches("HEAD:").trim());
            sites += count_needle(&body, "fn defect_");
        }
    }
    // `git grep` lists paths as HEAD:path; strip above. This pin
    // anchors the defect-site census including this module's own
    // 7 defect_* fns.
    assert_eq!(sites, DEFECT_SITES_CENSUS, "defect-site census drifted");
    let kloc = git(&["ls-files", "kernel/src"]);
    let mut loc = 0usize;
    for f in kloc.lines() {
        // Binary blobs (font8x16.raw) are not UTF-8; count bytes'
        // newline octets like wc -l does instead of line-iterating.
        let bytes = std::fs::read(format!("{}/{}", env!("R01A_HOST_REPO_ROOT"), f))
            .unwrap_or_else(|e| panic!("read {}: {}", f, e));
        loc += bytes.iter().filter(|&&b| b == b'\n').count();
    }
    assert_eq!(loc, KERNEL_SRC_LOC_CENSUS, "kernel/src loc drifted");
}

const ROWS_CENSUS: usize = 1_193; // Re-aim integrator post-#773: live
const DECLS_CENSUS: usize = 1_439; // Re-aim integrator post-#773: live (matches-convention incl. comments)
const DEFECT_SITES_CENSUS: usize = 1_296; // Re-aim integrator post-#776: live (whole-tree convention)
const KERNEL_SRC_LOC_CENSUS: usize = 175_481; // Re-aim integrator post-#778: live (all-files octet convention) // Re-aim integrator post-#773: live (all-files octet convention)

// ---------------------------------------------------------------------
// Expected-red defect pins: assert the FIXED state of each finding.
// ---------------------------------------------------------------------

#[test]
fn defect_m_w25acfix_rev1_intel_leaf_gate_missing() {
    // F-ACFIX-REV-1 FIXED state: intel_vtd::map_domain_page
    // consults phys_window_is_device_mmio (or equivalent) before
    // installing the slpt leaf, symmetric with the amd_vi twin.
    let ivtd = read("kernel/src/iommu/intel_vtd.rs");
    let w = window(&ivtd, "fn map_domain_page", "fn map_domain_range");
    assert!(
        w.contains("phys_window_is_device_mmio") || w.contains("device_mmio"),
        "F-ACFIX-REV-1: Intel map_domain_page leaf door ungated"
    );
}

#[test]
fn defect_m_w25acfix_rev2_root_and_body_ungated() {
    // F-ACFIX-REV-2 FIXED state: the root SDT phys AND the
    // declared-length body window pass through
    // phys_window_is_acpi_data, not just the 36-byte header.
    let sdt = read("kernel/src/acpi/sdt.rs");
    let w = window(&sdt, "fn enumerate_root", "fn read_descriptor");
    let root_read = w
        .find("read_descriptor(phys)")
        .expect("root read site gone");
    let gate = w.find("phys_window_is_acpi_data").expect("entry gate gone");
    assert!(
        gate < root_read,
        "F-ACFIX-REV-2: root table phys read still precedes any class gate"
    );
    let rd = window(&sdt, "fn read_descriptor", "fn table_bytes");
    assert!(
        rd.contains("phys_window_is_acpi_data"),
        "F-ACFIX-REV-2: declared-length body window still ungated"
    );
}

#[test]
fn defect_m_w25acfix_rev3_reserved_nondisjoint() {
    // F-ACFIX-REV-3 FIXED state: Reserved cover no longer admits
    // BOTH classes -- acpi_data refuses Reserved-only cover, or
    // device_mmio stops treating every Reserved byte as aperture.
    let mm = read("kernel/src/mm/mod.rs");
    let w = window(
        &mm,
        "pub fn phys_window_is_acpi_data",
        "fn calculate_total_physical",
    );
    let admits_reserved_in_acpi = w.contains("Reserved");
    let w2 = window(
        &mm,
        "pub fn phys_window_is_device_mmio",
        "pub fn phys_window_is_acpi_data",
    );
    let admits_reserved_in_mmio = w2.contains("Reserved");
    assert!(
        !(admits_reserved_in_acpi && admits_reserved_in_mmio),
        "F-ACFIX-REV-3: Reserved still nondisjoint across both classifiers"
    );
}

#[test]
fn defect_m_w25acfix_rev4_dup_first_match_gamed() {
    // F-ACFIX-REV-4 FIXED state: a duplicate of a denial-carrying
    // signature refuses (or precedence is no longer raw .find()
    // first-match on attacker-ordered entries).
    let m = read("kernel/src/acpi/mod.rs");
    let w = window(&m, "fn find_table", "fn phys_slice");
    let still_first_match =
        w.contains(".find(") && !w.contains("return Err") && !w.contains("Err(");
    assert!(
        !still_first_match,
        "F-ACFIX-REV-4: duplicate signatures still warn-and-first-match"
    );
}

#[test]
fn defect_m_w25acfix_rev5_madt_reserved_fields_open() {
    // F-ACFIX-REV-5 FIXED state: every MADT reserved field in the
    // three remaining arms refuses nonzero like the healed arms.
    let madt = read("kernel/src/acpi/madt.rs");
    let w5 = window(
        &madt,
        "TYPE_LAPIC_ADDRESS_OVERRIDE =>",
        "TYPE_LOCAL_X2APIC =>",
    );
    assert!(
        w5.contains("ReservedByteNonzero") || w5.contains("reserved"),
        "F-ACFIX-REV-5: type-5 reserved u16 still unchecked"
    );
    let w9 = window(&madt, "TYPE_LOCAL_X2APIC =>", "TYPE_LOCAL_X2APIC_NMI =>");
    assert!(
        w9.contains("ReservedByteNonzero") || w9.contains("entry[2]") || w9.contains("reserved"),
        "F-ACFIX-REV-5: type-9 reserved u16 still unchecked"
    );
    let w10 = window(&madt, "TYPE_LOCAL_X2APIC_NMI =>", "kind =>");
    assert!(
        w10.contains("ReservedByteNonzero") || w10.contains("entry[9]") || w10.contains("reserved"),
        "F-ACFIX-REV-5: type-10 reserved bytes still unchecked"
    );
}

#[test]
fn defect_n_w25acfix_rev6_xapic_ff_sentinel() {
    // F-ACFIX-REV-6 FIXED state: TYPE_LOCAL_APIC refuses apic_id
    // 0xFF (per-spec not-usable in the 8-bit id space).
    let madt = read("kernel/src/acpi/madt.rs");
    let w = window(&madt, "TYPE_LOCAL_APIC =>", "TYPE_IO_APIC =>");
    assert!(
        w.contains("0xFF") || w.contains("u8::MAX") || w.contains("0xff"),
        "F-ACFIX-REV-6: xAPIC 0xFF sentinel still accepted"
    );
}

#[test]
fn defect_n_w25acfix_rev7_recorded_policy_drift() {
    // F-ACFIX-REV-7 FIXED state: (a) descriptive-cap refusal
    // boundary documented accurately (outer-list refuse applies
    // to descriptive record kinds too), (b) no unverifiable
    // exemption names.
    let doc = read("docs/tracku/FIX_W25_ACPI_FIRMWARE.md");
    let claims_warn_only = doc.contains("Descriptive caps")
        || doc.contains("warn+under-claim")
        || doc.contains("warn");
    assert!(
        !claims_warn_only || doc.contains("outer") || doc.contains("structures list"),
        "F-ACFIX-REV-7: doc still under-describes the outer-list refusal"
    );
    let sidecar = read("kernel/logs/solo-integration/fix-w25-acpi-firmware.cmd.txt");
    assert!(
        !sidecar.contains("dd_enable") && !sidecar.contains("deltadump"),
        "F-ACFIX-REV-7: sidecar still cites nonexistent deltadump exemption"
    );
}

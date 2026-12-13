//! w25-audit-mm -- record-only audit pin module.
//!
//! Deep hostile static audit of kernel memory management
//! (`kernel/src/mm/`, 8_199 loc): the address/frame primitives,
//! the buddy allocator and its coverage detector, the VSpace /
//! page-table machinery (install, unmap, destroy, reclaim, the
//! vspace registry), the usercopy door, and the TLB shootdown
//! protocol. Verdict 0c/0M/3m/2n. This module asserts the lane
//! records exist, re-derives the pin-point censuses, pins the
//! defective sites verbatim, and carries `defect_*` pins asserting
//! the HEALED shape of each finding -- those are red-by-design
//! until a fix lane lands. Record-only contract: zero
//! `kernel/src` bytes in the window.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

const DOC: &str = "docs/tracku/AUDIT_MM.md";
const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const GITIGNORE: &str = ".gitignore";
const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_mm.rs";

// Deep-walk census scope (every line read cold): the whole mm
// subtree -- the address/frame primitives, the buddy allocator,
// the VSpace machinery, usercopy, and the TLB protocol -- 10
// files / 8_199 loc.
const MM_MOD_RS: &str = "kernel/src/mm/mod.rs";
const ADDRESS_RS: &str = "kernel/src/mm/address.rs";
const FRAME_RS: &str = "kernel/src/mm/frame.rs";
const PMM_RS: &str = "kernel/src/mm/pmm.rs";
const TLB_RS: &str = "kernel/src/mm/tlb.rs";
const TLB_PROTOCOL_RS: &str = "kernel/src/mm/tlb_protocol.rs";
const TLB_TARGETS_RS: &str = "kernel/src/mm/tlb_targets.rs";
const USER_RANGE_RS: &str = "kernel/src/mm/user_range.rs";
const USERCOPY_RS: &str = "kernel/src/mm/usercopy.rs";
const VMM_RS: &str = "kernel/src/mm/vmm.rs";

const SCOPE: &[&str] = &[
    MM_MOD_RS,
    ADDRESS_RS,
    FRAME_RS,
    PMM_RS,
    TLB_RS,
    TLB_PROTOCOL_RS,
    TLB_TARGETS_RS,
    USER_RANGE_RS,
    USERCOPY_RS,
    VMM_RS,
];

const BASE: &str = "c7c29dac9cce6f394798429ad782302931586b02";
const BASE_SHORT: &str = "c7c29dac9";

// The records-pin commit fills this once content lands.
const LANE_HEAD: &str = "d8df9410030735e9fe177aa511c2bb871965bbfa";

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
    assert!(doc.contains("w25-audit-mm"), "doc names its lane");
    assert!(
        doc.contains(BASE_SHORT),
        "doc pins the wave1-integration tip sha it audited"
    );
    assert!(
        doc.contains("0c / 0M / 3m / 2n"),
        "doc carries the verdict census"
    );
    assert!(
        doc.contains("F-MM-5"),
        "doc enumerates through the last finding"
    );
}

#[test]
fn findings_rows_present() {
    let f = read_anchor(FINDINGS);
    assert!(
        f.contains("### w25-audit-mm findings"),
        "findings ledger carries the lane section"
    );
    // Digit discriminator: the earlier audit era's F-MM-1-* family
    // shares the prefix; this lane's ids are F-MM-1..5 -- a digit
    // then a space, never the old family's `digit-dash` shape.
    let rows: Vec<&str> = f
        .lines()
        .filter(|l| {
            l.starts_with("| F-MM-")
                && l.as_bytes()
                    .get(7)
                    .map(|c| c.is_ascii_digit())
                    .unwrap_or(false)
                && l.as_bytes().get(8).map(|c| *c == b' ').unwrap_or(false)
        })
        .collect();
    assert_eq!(rows.len(), 5, "exactly F-MM-1..5 rows");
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
    // Deep-walk census re-derived at the pin point: the ten files
    // read cold are the whole mm subtree.
    let spine: usize = SCOPE.iter().map(|p| wc_loc(&scope_text(p))).sum();
    assert_eq!(SCOPE.len(), 10);
    // Re-aim (corr-w25-mm): +68 heal lines inside mm.
    assert_eq!(spine, 8_267, "spine census drifted");
    let mm = dir_loc(&repo_root().join("kernel/src/mm"));
    // Re-aim (corr-w25-mm): +68 heal lines inside mm.
    assert_eq!(mm, 8_267, "mm dir_loc census drifted");
}

#[test]
fn defect_mm1_frame_number_mul_wraps() {
    // F-MM-1: PhysFrame::from_number must refuse a frame number that
    // cannot name a page -- `n * PAGE_SIZE` wraps in release builds
    // for n > 2^52, and PhysAddr::new then truncates to 52 bits, so
    // a huge frame number silently aliases a LOW physical page
    // (double silent wrap). Heal: checked_mul (Option/expect)
    // before PhysAddr::new.
    let frame = scope_text(FRAME_RS);
    assert!(
        !frame.contains("n * PAGE_SIZE"),
        "heal: the frame-number multiply is checked, not a wrapping `n * PAGE_SIZE`"
    );
}

#[test]
fn defect_mm2_dm_convert_unchecked_arith() {
    // F-MM-2: the direct-map conversions must not add/subtract
    // DIRECT_MAP_OFFSET unchecked -- `VirtAddr::to_phys`'s
    // `self.0 - DIRECT_MAP_OFFSET` underflows for any VA below the
    // direct-map base, and `PhysAddr::to_virt`'s
    // `self.0 + DIRECT_MAP_OFFSET` overflows past u64::MAX; release
    // builds wrap, then PhysAddr::new's 52-bit mask turns the wrap
    // into a PLAUSIBLE low phys -- the documented "Panics" never
    // fires (const fns, no checked arithmetic). Heal: checked_add/
    // checked_sub (like checked_to_virt's precedent) or an
    // expect-gated conversion.
    let addr = scope_text(ADDRESS_RS);
    assert!(
        !addr.contains("self.0 - DIRECT_MAP_OFFSET"),
        "heal: VirtAddr::to_phys subtracts the direct-map base checked, not unchecked"
    );
    assert!(
        !addr.contains("self.0 + DIRECT_MAP_OFFSET"),
        "heal: PhysAddr::to_virt adds the direct-map base checked, not unchecked"
    );
}

#[test]
fn defect_mm3_ipi_send_drop_swallowed() {
    // F-MM-3: the default-build (non-topology)
    // send_tlb_shootdown_ipi_apic must propagate its
    // icr_wait_idle timeout instead of a bare `return;` -- the void
    // caller at the TLB_INDEX_TO_APIC site proceeds to
    // WaitingForAcks, so a HEALTHY remote that was never IPI'd burns
    // the ack deadline and is quarantined as if dead (wrong-CPU
    // eviction, repeatable per target; the file's own comment calls
    // it "fails honestly" while the typed-Result topology arm
    // reports the send failure). Heal: Result propagation like the
    // r02b-i1-logical-topology arm.
    let tlb = scope_text(TLB_RS);
    let arm = region(
        &tlb,
        "unsafe fn send_tlb_shootdown_ipi_apic",
        "lapic.add(0x310 / 4)",
    );
    assert!(
        !arm.contains("return;"),
        "heal: the icr_wait_idle drop propagates an error, not a bare return"
    );
}

#[test]
fn defect_mm4_unquarantine_neutralizes_eviction() {
    // F-MM-4: unquarantine_tlb_cpu must not clear the quarantine bit
    // unconditionally at its tail -- ONLINE is set (:432) BEFORE the
    // flush and the QUARANTINED clear (:442), so a concurrent
    // mark_tlb_cpu_offline (QUARANTINED|=bit then ONLINE&=!bit at
    // :405-406) landing inside that window has its quarantine record
    // erased: the CPU ends offline+unquarantined, the
    // F-FTLB-REV-1 "eviction is terminal for the boot" re-check in
    // register_online_cpu_index passes, and the boot re-add path
    // resurrects the CPU WITHOUT the flush only this door performs.
    // Heal: clear the quarantine bit only under a still-online
    // re-check (or a CAS/ordered single-mutation scheme).
    let tlb = scope_text(TLB_RS);
    let u = region(
        &tlb,
        "pub fn unquarantine_tlb_cpu",
        "pub fn maybe_reonboard_tlb_cpu",
    );
    assert!(
        !u.contains("QUARANTINED_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);\n    true"),
        "heal: the quarantine clear is gated on the CPU still being online"
    );
}

#[test]
fn defect_mm5_align_up_wraps_to_zero() {
    // F-MM-5: align_up/align_up_to on PhysAddr and align_up on
    // VirtAddr must not add `self.0 + PAGE_SIZE - 1` / `self.0 +
    // align - 1` unchecked -- a phys/virt near u64::MAX wraps the
    // round-up to 0 (or a low page), silently aliasing the aligned
    // bound to low memory; the same checked_add convention the
    // pmm.rs BootInfo arithmetic now carries applies here
    // (R-INIT-REV-1-1 class). Heal: checked_add (fail-closed or
    // expect-gated).
    let addr = scope_text(ADDRESS_RS);
    assert!(
        !addr.contains("self.0 + PAGE_SIZE - 1"),
        "heal: PhysAddr/VirtAddr align_up rounds up with a checked add"
    );
    assert!(
        !addr.contains("self.0 + align - 1"),
        "heal: align_up_to rounds up with a checked add"
    );
}

#[test]
fn defective_sites_verbatim_at_pin() {
    let frame = scope_text(FRAME_RS);
    let addr = scope_text(ADDRESS_RS);
    let tlb = scope_text(TLB_RS);

    // F-MM-1 (Re-aim, corr-w25-mm): the checked frame-number
    // multiply feeding the 52-bit-gated PhysAddr::new.
    assert!(frame.contains("n.checked_mul(PAGE_SIZE)"));
    assert!(frame.contains("Some(v) if v <= 0x000F_FFFF_FFFF_FFFF => v"));
    assert!(frame.contains("start: PhysAddr::new(start),"));

    // F-MM-2 (Re-aim, corr-w25-mm): both direct-map conversions
    // reuse the checked forms.
    assert!(addr.contains("match self.checked_to_virt() {"));
    assert!(addr.contains("match self.checked_to_phys() {"));

    // F-MM-3 (Re-aim, corr-w25-mm): the typed propagate inside the
    // default-build IPI send and the call literal that now faults
    // the request on a dropped send.
    let arm = region(
        &tlb,
        "unsafe fn send_tlb_shootdown_ipi_apic",
        "lapic.add(0x310 / 4)",
    );
    assert!(arm.contains("if !crate::arch::x86_64::smp::icr_wait_idle() {"));
    assert!(arm.contains("return Err(TlbShootdownError::UnsupportedCpu);"));
    assert!(tlb.contains("send_tlb_shootdown_ipi(TLB_INDEX_TO_APIC[cpu].load(Ordering::Acquire))"));

    // F-MM-4 (Re-aim, corr-w25-mm): the ONLINE-set..flush ordering
    // with the gated clear + post-clear re-check re-arm, and the
    // mark's two RMW legs the clear must never erase.
    let u = region(
        &tlb,
        "pub fn unquarantine_tlb_cpu",
        "pub fn maybe_reonboard_tlb_cpu",
    );
    assert!(u.contains("ONLINE_TLB_CPUS.fetch_or(bit, Ordering::AcqRel);"));
    assert_eq!(
        u.matches("if ONLINE_TLB_CPUS.load(Ordering::Acquire) & bit == 0 {")
            .count(),
        2
    );
    assert!(u.contains("QUARANTINED_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);"));
    assert!(u.contains("QUARANTINED_TLB_CPUS.fetch_or(bit, Ordering::AcqRel);"));
    let m = region(
        &tlb,
        "pub fn mark_tlb_cpu_offline",
        "pub fn unquarantine_tlb_cpu",
    );
    assert!(m.contains("QUARANTINED_TLB_CPUS.fetch_or(bit, Ordering::AcqRel);"));
    assert!(m.contains("ONLINE_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel);"));

    // F-MM-5 (Re-aim, corr-w25-mm): all three align-up adds checked.
    assert_eq!(addr.matches("self.0.checked_add(PAGE_SIZE - 1)").count(), 2);
    assert!(addr.contains("self.0.checked_add(align - 1)"));
    assert!(addr.contains("Some(v) => Self(v & !(PAGE_SIZE - 1)),"));
    assert!(addr.contains("Some(v) => Self(v & !(align - 1)),"));
    assert!(addr.contains("Some(v) => Self::new(v & !(PAGE_SIZE - 1)),"));
}

#[test]
fn honest_negatives_hold() {
    let user_range = scope_text(USER_RANGE_RS);
    let pmm = scope_text(PMM_RS);
    let vmm = scope_text(VMM_RS);
    let tlb = scope_text(TLB_RS);
    let tlb_targets = scope_text(TLB_TARGETS_RS);

    // user_range stays fail-closed on its window arithmetic.
    assert!(user_range.contains("checked_add"));

    // Every pmm.rs free-list walk is hop-bounded against a corrupt
    // cycle (F-VS-6 heal stands).
    assert!(pmm.contains("hops > self.free_frames + 1"));

    // The `let _ = kept.push(phys)` in retain_unproven_unminted is
    // capacity-safe: `kept` carries the same bound as `frames`
    // (Vec<PhysAddr, 3>), so it can never overflow -- nothing is
    // silently dropped.
    assert!(vmm.contains("frames: heapless::Vec<PhysAddr, 3>"));
    assert!(vmm.contains("let mut kept = heapless::Vec::<PhysAddr, 3>::new();"));

    // The topology-arm send propagates the send failure typed
    // (the contract F-MM-3 wants on the default arm).
    assert!(tlb.contains(") -> Result<(), TlbShootdownError>"));

    // tlb_targets bounds every produced mask by TRACKED_CPU_MASK.
    assert!(tlb_targets.contains("TRACKED_CPU_MASK"));
}

#[test]
fn census_re_derived_at_pin_point() {
    // All counts re-derived at MY pin point, including this lane's own admits.
    let tracker = read_anchor(TRACKER);
    let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
    // 1_287 at fork + 1 this lane's END row.
    // Re-aim (w25-audit-mm): +1 this lane's END row.
    // Re-aim (corr-w25-mm): +1 corr END row.
    // Re-aim (integrator, PR #884 merge): +1 rev-corr-cap2 successor row.
    assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_290 -> 1_307 */, "TRACK-U row census drifted");

    let lib = read_anchor(LIB);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    // 1_501 at fork + 1 this lane's END decl.
    // Re-aim (w25-audit-mm): +1 r_audit_mm END decl.
    // Re-aim (corr-w25-mm): +1 r_corr_w25_mm END decl.
    // Re-aim (integrator, PR #884 merge): +1 rev-corr-cap2 END decl.
    assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_504 -> 1_530 */, "pub mod decl census drifted");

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
    // 1_694 at fork + 5 self-authored (this pin's five defect_mm*
    // fns; the census needle is assembled via concat! so it adds zero).
    // Re-aim (w25-audit-mm): +5 defect_mm* sites.
    // Re-aim (integrator, PR #884 merge): +3 defect_n_c2rrev* sites (rev-corr-cap2 pin).
    assert_eq!(defect_sites, 1_702, "defect-site census drifted");

    let src = dir_loc(&repo_root().join("kernel/src"));
    // Record-only lane: kernel/src untouched.
    // Re-aim (corr-w25-mm): +68 heal lines inside kernel/src.
    assert_eq!(src, 176_073, "kernel/src loc census drifted");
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
            name.starts_with("kernel/logs/w25-audit-mm/")
                || name == "kernel/logs/solo-integration/w25-audit-mm.cmd.txt",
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
    assert!(last_row.starts_with("| w25-audit-mm |") || crate::successor_admits(last_row));
    assert!(last_row.contains("AUDIT_MM.md") || crate::successor_admits(last_row));

    // lib.rs x3: sorted MODS + sorted ROWS + END decl.
    let lib = read_anchor(LIB);
    assert!(lib.contains("\"r_audit_mm\""));
    assert!(lib.contains("\"| w25-audit-mm |\""));
    let last_decl = lib
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .last()
        .unwrap();
    assert!(last_decl == "pub mod r_audit_mm;" || crate::successor_admits(last_decl.trim()));
    let lines: Vec<&str> = lib.lines().collect();
    let dpos = lines
        .iter()
        .position(|l| *l == "pub mod r_audit_mm;")
        .expect("decl");
    assert!(
        lines[dpos - 1].contains("w25-audit-mm"),
        "lane comment not above decl"
    );

    // .gitignore negations (brace line verbatim + unbraced twins + sidecar).
    let gi = read_anchor(GITIGNORE);
    assert!(gi.contains("!kernel/logs/w25-audit-mm/**/*.{log,txt}"));
    assert!(gi.contains("!kernel/logs/w25-audit-mm/**/*.log"));
    assert!(gi.contains("!kernel/logs/w25-audit-mm/**/*.txt"));
    assert!(gi.contains("!kernel/logs/solo-integration/w25-audit-mm.cmd.txt"));

    // Evidence dir files exist.
    let root = repo_root();
    assert!(root.join("kernel/logs/w25-audit-mm/census.txt").exists());
    assert!(root.join("kernel/logs/w25-audit-mm/sites.txt").exists());
    assert!(root.join("kernel/logs/w25-audit-mm/suite.txt").exists());
    assert!(root.join("kernel/logs/w25-audit-mm/fmt.txt").exists());
    assert!(root.join("kernel/logs/w25-audit-mm/us-ascii.txt").exists());
    assert!(root.join("kernel/logs/w25-audit-mm/markers.txt").exists());
    assert!(root
        .join("kernel/logs/solo-integration/w25-audit-mm.cmd.txt")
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

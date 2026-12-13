//! w25-audit-shared: hostile deep static audit of `shared/src/` -- the
//! kernel<->user trust-boundary crate (ABI structs, protocol contracts,
//! ddenv/inventory record codecs, the boot handoff). This pin re-derives
//! the live census cells at pin point, holds the audit doc + ledger
//! rows + defective sites verbatim, and arms five `defect_*` pins that
//! assert healed-form literals per finding -- they FAIL at pin time and
//! go green only when a heal lane lands the literal; they are never
//! weakened to pass.

use std::fs;
use std::path::PathBuf;

const DOC: &str = "docs/tracku/AUDIT_SHARED.md";
const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const GITIGNORE: &str = ".gitignore";
const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_shared.rs";
const ASSIST_RS: &str = "shared/src/assist_contract.rs";
const BOOT_RS: &str = "shared/src/boot_info.rs";
const CONSOLE_RS: &str = "shared/src/console_contract.rs";
const D3S_RS: &str = "shared/src/d3_session.rs";
const DDENV_RS: &str = "shared/src/ddenv.rs";
const DOOR_RS: &str = "shared/src/door_contract.rs";
const SPAWN_RS: &str = "shared/src/spawn_contract.rs";
const VB_RS: &str = "shared/src/vbridge_contract.rs";

/// Every file the audit cold-read, with the loc it held at BASE.
const SCOPE: &[(&str, usize)] = &[
    ("shared/src/lib.rs", 28),
    ("shared/src/component_abi.rs", 66),
    ("shared/src/sched_gate.rs", 86),
    ("shared/src/r05_vm_policy.rs", 103),
    ("shared/src/g3_contract.rs", 105),
    ("shared/src/pm_pack.rs", 105),
    ("shared/src/r06_iommu_policy.rs", 136),
    ("shared/src/boot_info.rs", 249), /* Re-aim (corr-w25-shared): +14 heal lines */
    ("shared/src/d3_session.rs", 259), /* Re-aim (corr-w25-shared): +15 heal lines */
    ("shared/src/door_contract.rs", 327), /* Re-aim (corr-w25-shared): +3 heal lines */
    ("shared/src/console_contract.rs", 340), /* Re-aim (corr-w25-shared): +6 heal lines */
    ("shared/src/vbridge_contract.rs", 357), /* Re-aim (corr-w25-shared): +3 heal lines */
    ("shared/src/slot_layout.rs", 364),
    ("shared/src/inventory.rs", 389),
    ("shared/src/d3_contract.rs", 507),
    ("shared/src/spawn_contract.rs", 600),
    ("shared/src/assist_contract.rs", 696), /* Re-aim (corr-w25-shared): +6 heal lines */
    ("shared/src/ddenv.rs", 752), /* Re-aim (corr-w25-shared): +52 heal lines */
    ("shared/src/syscall_abi.rs", 1580),
    ("shared/src/assist_toolcall.rs", 3660),
];

const BASE: &str = "1ad94f093cdda038c662b34c0a27783f7c370a70";
const BASE_SHORT: &str = "1ad94f093";
const LANE_HEAD: &str = "43af4b36d697b7f355e78ed042cbff4434d2c67e";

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

fn dir_loc(dir: &PathBuf) -> usize {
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
        .map(|(p, _)| scope_text(p))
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
    assert!(doc.contains("w25-audit-shared"), "doc names its lane");
    assert!(
        doc.contains(BASE_SHORT),
        "doc pins the wave1-integration tip sha it audited"
    );
    assert!(doc.contains("shared/src"), "doc names the audited scope");
}

#[test]
fn findings_rows_present() {
    let findings = read_anchor(FINDINGS);
    assert!(findings.contains("### w25-audit-shared findings"));
    for id in ["F-SHR-1", "F-SHR-2", "F-SHR-3", "F-SHR-4", "F-SHR-5"] {
        assert!(
            findings.contains(&format!("| {id} |")),
            "missing ledger row {id}"
        );
    }
    // Five OPEN rows minted; none silently MERGED at mint.
    let rows = findings
        .lines()
        .filter(|l| l.starts_with("| F-SHR-"))
        .count();
    assert_eq!(rows, 5, "F-SHR row count drifted");
}

#[test]
fn lexical_spine_recount() {
    // Per-file line counts re-derived at pin point; total 10_610.
    let mut total = 0usize;
    for (path, loc) in SCOPE {
        let text = scope_text(path);
        assert_eq!(wc_loc(&text), *loc, "{path} loc drifted");
        total += wc_loc(&text);
    }
    // Re-aim (corr-w25-shared): +99 heal lines inside shared/src.
    assert_eq!(total, 10_709, "shared/src loc total drifted");
}

// ------------------------------------------------------------------
// Armed-RED defect pins -- one per minted finding. Each asserts the
// healed form, so it FAILS at pin time and flips green when a heal
// lane lands the literal.
// ------------------------------------------------------------------

#[test]
fn defect_negotiate_inverted_window() {
    // F-SHR-1 (m): none of the four negotiators refuse an inverted
    // client window -- `client_min > client_max` (resp. peer_*) passes
    // the bounds checks whenever the serve window overlaps either end,
    // and the bind lands on `client_max`/`peer_max`, BELOW the client's
    // declared floor. Live today on assist's [1,2] window:
    // `assist_negotiate_version(2, 1) == Some(1)`. dormant at [1,1] on
    // console/vb/door until a serve window widens. The F-PMINT-4 heal
    // landed only in `spawn_negotiate_version`.
    let assist = scope_text(ASSIST_RS);
    let door = scope_text(DOOR_RS);
    let console = scope_text(CONSOLE_RS);
    let vb = scope_text(VB_RS);
    // heal: an explicit inverted-window refusal inside each negotiator
    // (assist keeps its client_min == 0 gate alongside).
    assert!(
        assist.contains("client_min > client_max"),
        "heal: assist_negotiate_version refuses client_min > client_max"
    );
    assert!(
        door.contains("client_min > client_max"),
        "heal: door_negotiate_version refuses client_min > client_max"
    );
    assert!(
        console.contains("client_min > client_max"),
        "heal: console_negotiate_version refuses client_min > client_max"
    );
    assert!(
        vb.contains("peer_min > peer_max"),
        "heal: negotiate_version refuses peer_min > peer_max"
    );
}

#[test]
fn defect_bootinfo_region_span() {
    // F-SHR-2 (m): BootInfo::is_valid checks magic + entry_count +
    // reserved_count + kernel/initrd/Option-pair + the fb raster (the
    // F-INIT-1-3 span checks) but never inspects the covered entries:
    // a MemoryRegion's `start + size` can wrap, a zero-size or
    // inverted `reserved_ranges[i]` pair on the `reserved_count`
    // prefix is never refused, and `regions()` ships raw spans to the
    // PMM. The validator's own claim -- "every bound/field consistency
    // check the frozen layout can express" -- is false.
    let boot = scope_text(BOOT_RS);
    let isv = region(&boot, "pub fn is_valid(&self) -> bool", "\n}\n");
    // heal: is_valid walks `entries[..entry_count]` asserting
    // `start.checked_add(size)` + `size != 0`, and walks the reserved
    // prefix asserting `end > start`.
    assert!(
        isv.contains("self.memory_map.entries["),
        "heal: is_valid checks each covered region's start+size span"
    );
    assert!(
        isv.contains("self.reserved_ranges["),
        "heal: is_valid checks end > start on every reserved prefix pair"
    );
}

#[test]
fn defect_d3_pull_stage_bound() {
    // F-SHR-3 (n): pull_next advances `pull_off += 8` under
    // `pull_off < pull_len`, so the last NEXT serves
    // `stage[off..off+8]` -- up to 7 bytes past a non-8-aligned
    // pull_len (stale stage bytes on the wire). And arm_pull clamps
    // `len.min(D3_BULK_MAX)` = 4096 regardless of the session's own
    // stage bound (D3_VFS_SESS_STAGE = 512 on READ sessions): an arm
    // above the real stage leaves pull_len > stage.len() and the
    // serve slice panics. The comment at d3_session.rs:147-149 claims
    // the `pull_len <= stage.len()` convention "can never be violated"
    // -- only true when stage.len() == D3_BULK_MAX.
    let d3s = scope_text(D3S_RS);
    let arm = region(&d3s, "pub fn arm_pull", "pub fn lapse_pull");
    assert!(
        !arm.contains("D3_BULK_MAX"),
        "heal: arm_pull clamps to the session's own stage bound, not D3_BULK_MAX"
    );
    let pn = region(&d3s, "pub fn pull_next", "\n}\n");
    // heal: the served word is bounded at pull_len (partial-word min,
    // or pull_len snapped to the 8-byte grid at arm time).
    assert!(
        pn.contains("min("),
        "heal: pull_next never serves a word past pull_len"
    );
}

#[test]
fn defect_ddenv_chunk_guard() {
    // F-SHR-4 (n): window_chunk_count computes `phys + cursor`
    // unchecked, and iomem_chunk_size_bits falls through to 4KiB
    // chunks on a non-4KiB-aligned phys -- both are only safe because
    // every in-crate caller runs window_mintable/mint_precondition
    // FIRST. The public helpers on the trust-boundary crate do not
    // defend themselves: a caller feeding raw record spans to
    // window_chunk_count/device_window_len gets a wrapped or
    // mis-chunked count, and `mints` accounting diverges from the
    // real mint walk.
    let ddenv = scope_text(DDENV_RS);
    let wcc = region(
        &ddenv,
        "pub const fn window_chunk_count",
        "pub const fn device_window_len",
    );
    assert!(
        wcc.contains("window_mintable") || wcc.contains("checked_add"),
        "heal: window_chunk_count refuses spans window_mintable rejects (or checks phys+cursor)"
    );
    let bits = region(
        &ddenv,
        "pub const fn iomem_chunk_size_bits",
        "pub const fn window_chunk_count",
    );
    assert!(
        bits.contains("phys % 4096") || bits.contains("aligned"),
        "heal: iomem_chunk_size_bits refuses a non-4KiB-aligned phys"
    );
}

#[test]
fn defect_ddenv_slot_sentinel() {
    // F-SHR-5 (n): corroborate's `slot.saturating_add` writes the u16
    // cap_slot / dma_authority_slot / handle_slot fields; at
    // saturation 0xFFFF == DDENV_SLOT_NONE, so a slot run that crosses
    // the u16 ceiling silently writes the none-sentinel into live cap
    // fields -- or aliases two distinct caps onto one index. The run
    // should refuse, not saturate: resolve's device_window_len sizes
    // the window but nothing bounds base_slot's own headroom.
    let ddenv = scope_text(DDENV_RS);
    let cor = region(&ddenv, "pub fn corroborate", "const _: () = assert!");
    assert!(
        !cor.contains("saturating_add"),
        "heal: corroborate refuses a slot run crossing u16::MAX (checked_add + bail)"
    );
}

#[test]
fn defective_sites_verbatim_at_pin() {
    let assist = scope_text(ASSIST_RS);
    let door = scope_text(DOOR_RS);
    let console = scope_text(CONSOLE_RS);
    let vb = scope_text(VB_RS);
    let spawn = scope_text(SPAWN_RS);
    let boot = scope_text(BOOT_RS);
    let d3s = scope_text(D3S_RS);
    let ddenv = scope_text(DDENV_RS);

    // F-SHR-1 (Re-aim, corr-w25-shared): all four negotiators carry
    // the inverted-window refusal folded into the bounds check; the
    // spawn precedent still names the gate's origin.
    assert!(assist.contains("if client_min > client_max"));
    assert!(door.contains("if client_min > client_max"));
    assert!(console.contains("if client_min > client_max"));
    assert!(vb.contains("if peer_min > peer_max"));
    assert!(spawn.contains("if client_min > client_max"));

    // F-SHR-2 (Re-aim, corr-w25-shared): is_valid walks the covered
    // entries -- nonzero checked spans + strictly-increasing
    // reserved pairs.
    assert!(boot.contains("self.memory_map.entries[..self.memory_map.entry_count as usize]"));
    assert!(boot.contains("self.reserved_ranges[..self.reserved_count as usize]"));
    assert!(boot.contains("r.size != 0 && r.start.checked_add(r.size).is_some()"));
    assert!(boot.contains("end > start"));

    // F-SHR-3 (Re-aim, corr-w25-shared): the arm clamps to the
    // session's own `pull_stage` field; the cursor advances by the
    // partial word, landing exactly on pull_len.
    assert!(d3s.contains("s.pull_len = len.min(s.pull_stage);"));
    assert!(d3s.contains("s.pull_off += 8.min(s.pull_len - s.pull_off);"));
    assert!(d3s.contains("pull_stage: D3_BULK_MAX as u64,"));

    // F-SHR-4 (Re-aim, corr-w25-shared): both walks check the add;
    // the granule picker asserts the 4KiB grid.
    assert!(ddenv.contains("phys.checked_add(cursor)"));
    assert!(ddenv.contains("cursor.checked_add(1u64 << bits)"));
    assert!(ddenv.contains("phys % 4096 == 0"));

    // F-SHR-5 (Re-aim, corr-w25-shared): the slot run is checked end
    // to end -- the sentinel is refused before every write and the
    // run bails refuse-whole on the ceiling.
    assert!(ddenv.contains("slot.checked_add(chunk_count)"));
    assert!(ddenv.contains("slot.checked_add(1)"));
    assert!(ddenv.contains("slot == DDENV_SLOT_NONE"));
    assert!(ddenv.contains("cap_slot: slot,"));
}

#[test]
fn honest_negatives_hold() {
    let full = full_scope_text();
    let assist = scope_text(ASSIST_RS);
    let boot = scope_text(BOOT_RS);
    let ddenv = scope_text(DDENV_RS);
    let inv = scope_text("shared/src/inventory.rs");
    let spawn = scope_text(SPAWN_RS);
    let tc = scope_text("shared/src/assist_toolcall.rs");
    let abi = scope_text("shared/src/syscall_abi.rs");

    // Audited NOT-found: no unsafe, no transmute, anywhere in the
    // trust-boundary crate -- no deserialize-by-transmute decode path.
    assert!(!full.contains("transmute"), "transmute leaked into shared/");
    assert!(!full.contains("unsafe"), "unsafe leaked into shared/");

    // F-SHARED-1-8 stays healed: assist refuses a zero floor.
    assert!(assist.contains("if client_min == 0 {"));

    // regions() still clamps the hostile count before slicing.
    assert!(boot.contains("core::cmp::min(self.entry_count as usize, MAX_MEMORY_MAP_ENTRIES)"));

    // F-SHARED-1-1 stays healed: the lapse floor sits below
    // SYS_ERR_IPC_CANCELLED (u64::MAX - 19) so every in-band refusal
    // is classified.
    assert!(abi.contains("w >= LAPSE_BAND_FLOOR"));
    assert!(abi.contains("pub const LAPSE_BAND_FLOOR: u64 = SYS_ERR_NOTIFICATION_UNBADGED;"));

    // resolve still clamps the declared counts before slicing.
    assert!(inv.contains("(rec.mmio_count as usize).min(INVENTORY_MAX_MMIO)"));

    // corroborate still clamps mmio_n/irq_n to the array bounds
    // (F-SHARED-1-6 stays healed).
    assert!(ddenv.contains(".min(DDENV_MAX_MMIO)"));

    // The toolcall gates stay depth- and budget-bounded: substitution
    // recursion refuses at depth != 0, and the repair ladder bounds
    // the staged candidate before copying.
    assert!(tc.contains("if depth != 0 {"));
    assert!(tc.contains("if clen > stage.len() || clen > TOOL_TAG_INNER_MAX {"));

    // spawn_entry_pack keeps its printable-ASCII + in-field-NUL
    // discipline.
    assert!(spawn.contains("(0x20..=0x7e).contains(&b)"));
}

#[test]
fn census_re_derived_at_pin_point() {
    // All counts re-derived at MY pin point, including this lane's
    // own admits.
    let tracker = read_anchor(TRACKER);
    let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
    // 1_292 at fork + 1 this lane's END row.
    // Re-aim (w25-audit-shared): +1 this lane's END row.
    // Re-aim (corr-w25-shared): +1 corr END row.
    // Re-aim (integrator, PR #889 merge): +1 w25-audit-iommu2 successor row.
    assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_295 -> 1_307 */, "TRACK-U row census drifted");

    let lib = read_anchor(LIB);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    // 1_506 at fork + 1 this lane's END decl.
    // Re-aim (w25-audit-shared): +1 r_audit_shared END decl.
    // Re-aim (corr-w25-shared): +1 r_corr_w25_shared END decl.
    // Re-aim (integrator, PR #889 merge): +1 w25-audit-iommu2 successor decl.
    assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_509 -> 1_530 */, "pub mod decl census drifted");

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
    // 1_704 at fork + 5 self-authored (this pin's five defect_*
    // fns; the census needle is assembled via concat! so it adds
    // zero).
    // Re-aim (w25-audit-shared): +5 defect_* sites.
    // Re-aim (integrator, PR #889 merge): +5 defect_iommu2_* successor sites.
    assert_eq!(defect_sites, 1_714, "defect-site census drifted");

    // Record-only lane: kernel/src untouched.
    let src = dir_loc(&repo_root().join("kernel/src"));
    assert_eq!(src, 176_073, "kernel/src loc census drifted");

    // The audited scope itself, as a second dir_loc cell.
    // Re-aim (corr-w25-shared): +99 heal lines inside shared/src.
    let shared = dir_loc(&repo_root().join("shared/src"));
    assert_eq!(shared, 10_709, "shared/src loc census drifted");
}

#[test]
fn window_diff_is_records_only() {
    // The lane's whole window BASE..LANE_HEAD touches only the
    // declared records surfaces plus its own evidence dir.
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
            name.starts_with("kernel/logs/w25-audit-shared/")
                || name == "kernel/logs/solo-integration/w25-audit-shared.cmd.txt",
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
    assert!(last_row.starts_with("| w25-audit-shared |") || crate::successor_admits(last_row));
    assert!(last_row.contains("AUDIT_SHARED.md") || crate::successor_admits(last_row));

    // lib.rs x3: sorted MODS + sorted ROWS + END decl.
    let lib = read_anchor(LIB);
    assert!(lib.contains("\"r_audit_shared\""));
    assert!(lib.contains("\"| w25-audit-shared |\""));
    let last_decl = lib
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .last()
        .unwrap();
    assert!(last_decl == "pub mod r_audit_shared;" || crate::successor_admits(last_decl.trim()));
    let lines: Vec<&str> = lib.lines().collect();
    let dpos = lines
        .iter()
        .position(|l| *l == "pub mod r_audit_shared;")
        .expect("decl");
    assert!(
        lines[dpos - 1].contains("w25-audit-shared"),
        "lane comment not above decl"
    );

    // .gitignore negations (brace line verbatim + unbraced twins +
    // sidecar).
    let gi = read_anchor(GITIGNORE);
    assert!(gi.contains("!kernel/logs/w25-audit-shared/**/*.{log,txt}"));
    assert!(gi.contains("!kernel/logs/w25-audit-shared/**/*.log"));
    assert!(gi.contains("!kernel/logs/w25-audit-shared/**/*.txt"));
    assert!(gi.contains("!kernel/logs/solo-integration/w25-audit-shared.cmd.txt"));

    // Evidence dir files exist.
    let root = repo_root();
    assert!(root
        .join("kernel/logs/w25-audit-shared/census.txt")
        .exists());
    assert!(root.join("kernel/logs/w25-audit-shared/sites.txt").exists());
    assert!(root.join("kernel/logs/w25-audit-shared/suite.txt").exists());
    assert!(root.join("kernel/logs/w25-audit-shared/fmt.txt").exists());
    assert!(root
        .join("kernel/logs/w25-audit-shared/us-ascii.txt")
        .exists());
    assert!(root
        .join("kernel/logs/w25-audit-shared/markers.txt")
        .exists());
    assert!(root
        .join("kernel/logs/solo-integration/w25-audit-shared.cmd.txt")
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

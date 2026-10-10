// R01a fix pin -- `fix/w25-cap-lifecycle` vs the w25-audit-cap-lifecycle
// findings F-CL-1..6, pinned against the fork base at LANE_FORK.
// Fixes are asserted as source literals in
// kernel/src/cap/space.rs and kernel/src/syscall/mod.rs, plus
// records-surface bookkeeping (TRACK-U, FINDINGS ledger reassign,
// .gitignore negations, evidence+sidecar on disk). Audit-side
// expected-red re-aims (verbatim defect literals, lexical spine recount,
// census re-derivation) are the integrator's -- see
// docs/tracku/FIX_W25_CAP_LIFECYCLE.md and
// kernel/logs/solo-integration/fix-w25-cap-lifecycle.cmd.txt.
//
// Evidence: kernel/logs/fix-w25-cap-lifecycle/
// Sidecar:  kernel/logs/solo-integration/fix-w25-cap-lifecycle.cmd.txt
// Doc:      docs/tracku/FIX_W25_CAP_LIFECYCLE.md

use std::path::Path;
use std::process::Command;

const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_cap_lifecycle.rs";
const LANE_HEAD: &str = "eb38b88a8e051add0a4674000214e55a29872bf4"; // frozen in the freeze commit
const LANE_FORK: &str = "5a0163443";
const SPACE_RS: &str = "kernel/src/cap/space.rs";
const SYSMOD_RS: &str = "kernel/src/syscall/mod.rs";
const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const GITIGNORE: &str = ".gitignore";
const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
const AUDIT_DOC: &str = "docs/tracku/AUDIT_CAP_LIFECYCLE.md";
const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_cap_lifecycle.rs";
const FIX_DOC: &str = "docs/tracku/FIX_W25_CAP_LIFECYCLE.md";
const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-cap-lifecycle.cmd.txt";
const EVIDENCE_DIR: &str = "kernel/logs/fix-w25-cap-lifecycle";
const MARK: &str = "fix-cap-lifecycle";

fn repo_root() -> &'static Path {
    Path::new(env!("R01A_HOST_REPO_ROOT"))
}

fn read_rel(rel: &str) -> String {
    let path = repo_root().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

fn pos(hay: &str, needle: &str) -> usize {
    hay.find(needle)
        .unwrap_or_else(|| panic!("missing needle: {needle:?}"))
}

/// Windowed body slice: `n` chars starting at the first occurrence of
/// `needle` -- the needle is always the bare `fn name(` form so the
/// anchor lands on the declaration token even when the reader passes
/// the `pub`-prefixed shape.
fn body_window<'a>(hay: &'a str, needle: &str, n: usize) -> &'a str {
    let i = pos(hay, needle);
    &hay[i..(i + n).min(hay.len())]
}

fn git(args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo_root())
        .args(args)
        .output()
        .expect("git failed to run");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn merge_base_of(a: &str, b: &str) -> String {
    git(&["merge-base", a, b])
}

fn diff_names(range: &str) -> Vec<String> {
    let out = git(&["diff", "--name-only", range]);
    out.lines().map(|l| l.trim().to_string()).collect()
}

fn assert_ascii(rel: &str) {
    let s = read_rel(rel);
    assert!(s.is_ascii(), "{rel} must be US-ASCII");
}

fn wc_loc(rel: &str) -> usize {
    let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
    let t = String::from_utf8_lossy(&b);
    t.matches('\n').count() + usize::from(!t.is_empty() && !t.ends_with('\n'))
}

fn dir_loc(dir: &str) -> usize {
    let mut total = 0usize;
    let mut stack = vec![repo_root().join(dir)];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).expect("dir") {
            let p = e.expect("dirent").path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let rel = p
                    .strip_prefix(repo_root())
                    .expect("under root")
                    .to_string_lossy()
                    .to_string();
                total += wc_loc(&rel);
            }
        }
    }
    total
}

fn tracker_row<'a>(tracker: &'a str, mark: &str) -> &'a str {
    let needle = format!("| {mark} |");
    tracker
        .lines()
        .find(|l| l.contains(&needle))
        .unwrap_or_else(|| panic!("no TRACK-U row for {mark}"))
}

fn line_idx(hay: &str, needle: &str) -> usize {
    hay.lines()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no line containing {needle:?}"))
}

// ---------------------------------------------------------------------
// F-CL-1 (m): `ioport_ranges_for_root` counted every top-level IoPort cap
// with no liveness gate -- a dead-edge zombie kept granting
// `allowed_io_ranges` on every `recompute_ioport_ranges`. The heal runs
// the same liveness oracle the other enumeration paths use: live object
// AND a valid derivation edge, edge checked under one `CDT.lock()`.
// ---------------------------------------------------------------------
#[test]
fn fix_cl1_ioport_zombie_gate() {
    let s = read_rel(SPACE_RS);
    let w = body_window(&s, "fn ioport_ranges_for_root", 3_000);
    assert!(
        w.contains("cap_edge_valid"),
        "ioport_ranges_for_root must consult the derivation-edge oracle"
    );
    assert!(
        w.contains("cap_names_live_object(&cap)"),
        "ioport_ranges_for_root must gate on a live object"
    );
    assert!(
        w.contains("let cdt = CDT.lock();"),
        "edge validity must be taken under one CDT lock for the scan"
    );
    let lock = pos(w, "let cdt = CDT.lock();");
    let scan = pos(w, "for slot_idx in 0..cnode.num_slots()");
    assert!(lock < scan, "the CDT lock must precede the slot scan");
}

// ---------------------------------------------------------------------
// F-CL-2 (m): `insert_derived_cap` leaked the derived CDT node when
// `insert_cap_slot` refused the install. The heal carries the same
// rollback arm the retype/mint/copy/IPC-deposit sites already use.
// ---------------------------------------------------------------------
#[test]
fn fix_cl2_derived_edge_revoked_on_error() {
    let s = read_rel(SPACE_RS);
    assert!(
        !s.contains("self.insert_cap_slot(cnode_id, slot, cap.clone())?;"),
        "the old `?` tail that leaked the derived node is gone"
    );
    let w = body_window(&s, "fn insert_derived_cap", 1_500);
    assert!(
        w.contains("if let Err(err) = self.insert_cap_slot(cnode_id, slot, cap.clone())"),
        "insert_derived_cap must take an error arm on a refused install"
    );
    assert!(
        w.contains("CDT.lock().revoke(node);"),
        "the error arm must revoke the freshly-derived edge"
    );
}

// ---------------------------------------------------------------------
// F-CL-3 (n): the `insert_cap_slot` live-gen tripwire admitted
// `live_gen == None` (empty slot / dead object) with any `object_gen`
// -- a corpse-cap install. The heal refuses a registry-typed cap whose
// named slot holds a dead or absent object; the only admitted stamp is
// the live object's own generation (a mint carries that provenance).
// ---------------------------------------------------------------------
#[test]
fn fix_cl3_empty_slot_refused() {
    let s = read_rel(SPACE_RS);
    let w = body_window(&s, "fn insert_cap_slot", 3_500);
    assert!(
        !w.contains("if let Some(live_gen) = live_gen"),
        "the None-admitting tripwire arm is gone"
    );
    assert!(
        w.contains("live_gen != Some(cap.object_gen)"),
        "the gate now refuses unless the stamp names the live object"
    );
    assert!(
        w.contains("registry_table().is_some()"),
        "the gate is confined to registry-typed caps"
    );
}

// ---------------------------------------------------------------------
// F-CL-4 (n): MOVE/REVOKE decoded the cptr as a flat usize root-slot
// index while COPY/MINT/RETYPE resolve full cptr paths. Both verbs now
// resolve through the `lookup_slot_cap` walk (extended to return the
// containing slot coordinates), so caps parked in child CNodes are
// reachable. REVOKE resolves on the edge alone (`require_live_object =
// false`) -- revocation is the cleanup path for a dead-object cap.
// The door ABI is unchanged: the same regs carry the cptr verbatim.
// ---------------------------------------------------------------------
#[test]
fn fix_cl4_move_revoke_full_cptr() {
    let s = read_rel(SPACE_RS);
    let mv = body_window(&s, "fn move_cap_between_slots", 3_000);
    assert!(
        mv.contains("lookup_slot_cap"),
        "MOVE must resolve the source through the cptr walk"
    );
    let rv = body_window(&s, "fn revoke_cap_in_slot", 2_500);
    assert!(
        rv.contains("lookup_slot_cap"),
        "REVOKE must resolve the target through the cptr walk"
    );
    assert!(
        !s.contains("usize::try_from(source_cptr)"),
        "the flat source-slot decode is gone"
    );
    assert!(
        !s.contains("usize::try_from(target_cptr)"),
        "the flat target-slot decode is gone"
    );
    assert!(
        s.contains("fn lookup_slot_cap_coords("),
        "the coords-returning walk variant exists for MOVE/REVOKE"
    );
    // The flat-index behavior is preserved for top-level cptrs by
    // construction: guard=0 radix-12 decodes slot 0..4095 identically.
    assert!(
        rv.contains("require_live_object = false")
            || s.contains("require_live_object: false")
            || s.contains("target_cptr, false"),
        "REVOKE resolves on the edge alone so a dead-object cap is still revocable"
    );

    // Door arms pass the cptr verbatim -- the ABI (RDI cptr / RSI dest
    // CNode cptr / RDX dest slot) is unchanged.
    let sys = read_rel(SYSMOD_RS);
    assert!(sys.contains("SYS_CNODE_MOVE =>"));
    assert!(sys.contains("SYS_CNODE_REVOKE =>"));
    assert!(sys.contains("crate::cap::space::move_cap_between_slots("));
    assert!(sys.contains("crate::cap::space::revoke_cap_in_slot(&root, frame.rdi)"));
}

// ---------------------------------------------------------------------
// F-CL-5 (n): `caller_has_tcb_write_cap_for_vspace` scanned only
// top-level root slots. The heal walks the caller's reachable cnode
// tree with the `cspace_reaches_cnode` DFS discipline (visited bitmap +
// registered-root domain boundary), depth-bounded at
// `MAX_CSPACE_WALK_DEPTH` -- the same reach a nested cptr has through
// `resolve_dest_cnode`.
// ---------------------------------------------------------------------
#[test]
fn fix_cl5_nested_tcb_scan() {
    let s = read_rel(SPACE_RS);
    let w = body_window(&s, "fn caller_has_tcb_write_cap_for_vspace", 4_000);
    assert!(
        w.contains("cspace_reaches_cnode"),
        "the scan documents its `cspace_reaches_cnode` DFS discipline"
    );
    assert!(
        w.contains("MAX_CSPACE_WALK_DEPTH"),
        "the descent is bounded at the cptr-walk depth"
    );
    assert!(
        w.contains("is_live_registered_root"),
        "foreign roots remain a domain boundary, like the oracle"
    );
    assert!(
        w.contains("visited"),
        "cycles are broken by the visited bitmap"
    );
    assert!(
        w.contains("CapType::Tcb") && w.contains("CapRights::WRITE"),
        "the Tcb+WRITE predicate is unchanged per visited cap"
    );
}

// ---------------------------------------------------------------------
// F-CL-6 (n): `free_residual_object` dropped reclaim candidates
// silently at `drained`'s 512 bound (`let _ = drained.push`). The heal
// counts every dropped candidate in `drain_dropped`, folds them into
// `report.retained` (the same accounting the revoke sweep's `omitted`
// arm uses), flags `mark_orphan_work()` so the orphan sweep refinds
// them, and emits one diagnostic naming the count.
// ---------------------------------------------------------------------
#[test]
fn fix_cl6_drain_drops_counted() {
    let s = read_rel(SPACE_RS);
    assert!(
        !s.contains("let _ = drained.push"),
        "the silent drop is gone"
    );
    assert!(
        s.contains("let mut drain_dropped = 0usize;"),
        "the dropped-candidate counter exists"
    );
    let w = body_window(&s, "fn free_residual_object", 12_000);
    assert!(
        w.contains("drain_dropped += 1;"),
        "every failed push is counted"
    );
    assert!(
        w.contains("report.retained += drain_dropped;"),
        "dropped candidates are folded into the retained count"
    );
    assert!(
        w.contains("mark_orphan_work();"),
        "the orphan sweep is flagged so nothing is lost"
    );
    assert!(
        w.contains("drain_dropped}"),
        "the diagnostic names the dropped count"
    );
}

// ---------------------------------------------------------------------
// Witness surfaces: the audit pin and audit doc carry zero lane bytes.
// The FINDINGS ledger is the one sanctioned edit -- the six F-CL rows
// are reassigned to this lane and stay OPEN for the integrator to flip.
// ---------------------------------------------------------------------
#[test]
fn fix_witness_surfaces() {
    assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze commit must pin LANE_HEAD");
    let names = diff_names(&format!("{LANE_FORK}..{LANE_HEAD}"));
    assert!(
        !names.iter().any(|n| n == AUDIT_PIN),
        "the audit pin file is read-only for a fix lane"
    );
    assert!(
        !names.iter().any(|n| n == AUDIT_DOC),
        "the audit doc is read-only for a fix lane"
    );
    let ledger = read_rel(LEDGER);
    let rows: Vec<&str> = ledger
        .lines()
        .filter(|l| l.starts_with("| F-CL-"))
        .collect();
    assert_eq!(rows.len(), 6, "all six F-CL findings rows still exist");
    for row in rows {
        assert!(
            row.contains("| fix-w25-cap-lifecycle |"),
            "each F-CL row names this lane: {row}"
        );
        assert!(
            row.trim_end().ends_with("| OPEN |"),
            "each F-CL row stays OPEN for the integrator: {row}"
        );
    }
}

// ---------------------------------------------------------------------
// Fix doc discloses the heals and the expected-red audit-side pins.
// ---------------------------------------------------------------------
#[test]
fn fix_doc_discloses() {
    let d = read_rel(FIX_DOC);
    for needle in [
        "F-CL-1",
        "F-CL-2",
        "F-CL-3",
        "F-CL-4",
        "F-CL-5",
        "F-CL-6",
        "expected-red",
        "defective_sites_verbatim_at_pin",
        "census_re_derived_at_pin_point",
        "lexical_spine_recount",
        "integrator",
    ] {
        assert!(d.contains(needle), "fix doc missing {needle:?}");
    }
}

// ---------------------------------------------------------------------
// Window scope: kernel/src delta vs the fork is exactly the two granted
// files; the whole lane touches only declared records surfaces.
// ---------------------------------------------------------------------
#[test]
fn fix_window_scope() {
    assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze commit must pin LANE_HEAD");
    let mb = merge_base_of(LANE_FORK, LANE_HEAD);
    assert!(
        mb.starts_with(LANE_FORK),
        "lane head must merge back to the fork point (got {mb})"
    );
    let names = diff_names(&format!("{LANE_FORK}..{LANE_HEAD}"));
    let mut kernel_src: Vec<&String> = names
        .iter()
        .filter(|n| n.starts_with("kernel/src/"))
        .collect();
    kernel_src.sort();
    assert_eq!(
        kernel_src,
        vec![SPACE_RS, SYSMOD_RS],
        "kernel/src delta is exactly cap/space.rs + syscall/mod.rs"
    );
    for n in &names {
        let declared = *n == SPACE_RS
            || *n == SYSMOD_RS
            || *n == SELF_RS
            || *n == LIB_RS
            || *n == TRACKER
            || *n == GITIGNORE
            || *n == LEDGER
            || *n == FIX_DOC
            || *n == SIDECAR
            || n.starts_with(&format!("{EVIDENCE_DIR}/"));
        assert!(declared, "undeclared surface touched: {n}");
    }
}

// ---------------------------------------------------------------------
// Census re-derived at the LIVE tip -- the fix pin asserts the measured
// values (the audit pin's BASE-anchored cells go expected-red and are
// re-aimed by the integrator).
// ---------------------------------------------------------------------
#[test]
fn fix_census_re_derived() {
    let tracker = read_rel(TRACKER);
    assert_eq!(
        tracker.lines().filter(|l| l.starts_with("| ")).count(),
        1_213,
        "TRACK-U row census -- Re-aim (corr-w25-fix-vmx-worldswitch-rev): +1 post-union corr row"
    );
    let lib = read_rel(LIB_RS);
    assert_eq!(
        lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
        1_426,
        "pub mod declaration census -- Re-aim (corr-w25-fix-vmx-worldswitch-rev): +1 post-union decl"
    );
    // Defect-site census: defect-pin function occurrences across the
    // pin suite. The needle is assembled so this file contributes zero
    // sites -- every count stays attributable to authored defect pins.
    let needle = ["fn ", "defect_"].concat();
    let dir = repo_root().join("kernel/tests/r01a-host/src");
    let mut sites = 0usize;
    for ent in std::fs::read_dir(&dir).unwrap() {
        let path = ent.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            sites += std::fs::read_to_string(&path)
                .unwrap()
                .matches(&needle)
                .count();
        }
    }
    assert_eq!(sites, 1_407, "defect-site census -- Re-aim (corr-w25-fix-vmx-worldswitch-rev): +3 corr pin sites post-union");
    assert_eq!(dir_loc("kernel/src"), 173_098, "kernel/src line census -- Re-aim (corr-w25-fix-vmx-worldswitch-rev): post-union");
    assert_eq!(wc_loc(SPACE_RS), 17_873, "space.rs line census");
    assert_eq!(wc_loc(SYSMOD_RS), 9_678, "syscall/mod.rs line census");
}

// ---------------------------------------------------------------------
// Bookkeeping: TRACK-U row, MODS/ROWS admits, END decl with the
// successor_admits hatch, .gitignore negations, evidence + sidecar on
// disk, authored files US-ASCII.
// ---------------------------------------------------------------------
#[test]
fn fix_bookkeeping() {
    assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze commit must pin LANE_HEAD");

    // TRACK-U carries this lane's END row, pair-adjacent after the
    // audit row it heals.
    let tracker = read_rel(TRACKER);
    let row = tracker_row(&tracker, MARK);
    assert!(
        row.contains("`fix/w25-cap-lifecycle`"),
        "TRACK-U row names the lane branch"
    );
    let audit_i = line_idx(&tracker, "| audit-cap-lifecycle |");
    let fix_i = line_idx(&tracker, "| fix-cap-lifecycle |");
    assert_eq!(
        fix_i,
        audit_i + 1,
        "the fix row sits pair-adjacent after the audit row"
    );

    // lib.rs: the pin module is admitted in MODS (sorted), the ledger
    // row label in ROWS (sorted), and the `pub mod` lands at END with
    // the successor_admits hatch in reach.
    let lib = read_rel(LIB_RS);
    assert!(
        lib.contains("\"r_fix_w25_cap_lifecycle\""),
        "MODS admits this pin module"
    );
    let broker = line_idx(&lib, "\"r_fix_w25_broker_dropbomb\"");
    let mine_m = line_idx(&lib, "\"r_fix_w25_cap_lifecycle\"");
    let capspace = line_idx(&lib, "\"r_fix_w25_capspace\"");
    assert!(broker < mine_m && mine_m < capspace, "MODS seat is sorted");
    assert!(
        lib.contains("\"| fix-cap-lifecycle |\""),
        "ROWS admits this lane's ledger row"
    );
    let fabric = line_idx(&lib, "\"| fabric-hygiene |\"");
    let mine_r = line_idx(&lib, "\"| fix-cap-lifecycle |\"");
    let irqipi = line_idx(&lib, "\"| fix-irq-ipi |\"");
    assert!(fabric < mine_r && mine_r < irqipi, "ROWS seat is sorted");
    let decl = line_idx(&lib, "pub mod r_fix_w25_cap_lifecycle;");
    let admits = line_idx(&lib, "pub fn successor_admits");
    assert!(
        admits < decl,
        "the END decl lands after successor_admits (its hatch covers this label)"
    );
    let tail = &lib[lib.len().saturating_sub(4_000)..];
    assert!(
        tail.contains("pub mod r_fix_w25_cap_lifecycle;"),
        "the decl is at the END of lib.rs"
    );

    // Records surfaces exist and carry their evidence.
    for rel in [FIX_DOC, SIDECAR] {
        assert!(repo_root().join(rel).exists(), "{rel} exists");
    }
    for leaf in [
        "suite.txt",
        "cargo-check.txt",
        "cargo-check-pci.txt",
        "abi-freeze.txt",
        "fmt.txt",
    ] {
        let p = repo_root().join(EVIDENCE_DIR).join(leaf);
        assert!(p.exists(), "evidence file {} exists", p.display());
    }

    // .gitignore negations: the brace form plus both unbraced twins, and
    // the sidecar admit -- each on its own line.
    let gi = read_rel(GITIGNORE);
    for needle in [
        "!kernel/logs/fix-w25-cap-lifecycle/**/*.{log,txt}",
        "!kernel/logs/fix-w25-cap-lifecycle/**/*.log",
        "!kernel/logs/fix-w25-cap-lifecycle/**/*.txt",
        "!kernel/logs/solo-integration/fix-w25-cap-lifecycle.cmd.txt",
    ] {
        assert!(
            gi.lines().any(|l| l == needle),
            ".gitignore missing negation line {needle:?}"
        );
    }

    // Authored surfaces are US-ASCII.
    for rel in [
        SELF_RS,
        FIX_DOC,
        SIDECAR,
        "kernel/logs/fix-w25-cap-lifecycle/suite.txt",
    ] {
        assert_ascii(rel);
    }
}

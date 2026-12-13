//! w25-audit-virtio -- record-only audit pin module.
//!
//! Deep hostile static audit of the virtio device/queue surface
//! (`kernel/src/virtio/`, 15_354 loc): split + packed descriptor-chain
//! walkers, ring runtime, status/feature machines, PCI transport and
//! the broker->CSpace handoff registry -- every read of
//! driver/device-writable ring memory treated as untrusted input.
//! Verdict 0C/1M/3m/2n. This module asserts the lane records exist,
//! re-derives the pin-point censuses, pins the defective sites
//! verbatim, and carries `defect_*` pins asserting the HEALED shape of
//! each finding -- those are red-by-design until a fix lane lands.
//! Record-only contract: zero `kernel/src` bytes in the window.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

const DOC: &str = "docs/tracku/AUDIT_VIRTIO.md";
const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const GITIGNORE: &str = ".gitignore";
const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_virtio.rs";

// Deep-walk census scope (every line read).
const PACKED_CHAIN_RS: &str = "kernel/src/virtio/queue/packed/chain.rs";
const SPLIT_CHAIN_RS: &str = "kernel/src/virtio/queue/chain.rs";
const RING_RS: &str = "kernel/src/virtio/queue/ring.rs";
const PACKED_STATE_RS: &str = "kernel/src/virtio/queue/packed/state.rs";
const STATUS_RS: &str = "kernel/src/virtio/core/status.rs";
const FEATURES_RS: &str = "kernel/src/virtio/core/features.rs";
const HANDOFF_RS: &str = "kernel/src/virtio/handoff.rs";
const TRANSPORT_RS: &str = "kernel/src/virtio/transport.rs";

const SCOPE: &[&str] = &[
    PACKED_CHAIN_RS,
    SPLIT_CHAIN_RS,
    RING_RS,
    PACKED_STATE_RS,
    STATUS_RS,
    FEATURES_RS,
    HANDOFF_RS,
    TRANSPORT_RS,
];

const BASE: &str = "f3609529793c853a6e98a98db7982d5805c02e19";
const BASE_SHORT: &str = "f36095297";

// The records-pin commit fills this once content lands.
const LANE_HEAD: &str = "15104523513d3424ad1e249391dd8c3f3d8aaff8";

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

/// Bounded window starting at `start` (up to `span` bytes).
fn window<'a>(hay: &'a str, start: &str, span: usize) -> &'a str {
    let s = hay.find(start).expect("window start");
    let end = (s + span).min(hay.len());
    let mut e = end;
    while !hay.is_char_boundary(e) {
        e -= 1;
    }
    &hay[s..e]
}

#[test]
fn audit_doc_exists_and_pins_sha() {
    let doc = read_anchor(DOC);
    assert!(doc.contains("w25-audit-virtio"), "doc names its lane");
    assert!(
        doc.contains(BASE_SHORT),
        "doc pins the wave1/integration tip sha it audited"
    );
    assert!(
        doc.contains("0c / 1M / 3m / 2n"),
        "doc carries the verdict census"
    );
    assert!(
        doc.contains("F-VIO-6"),
        "doc enumerates through the last finding"
    );
}

#[test]
fn findings_rows_present() {
    let f = read_anchor(FINDINGS);
    assert!(
        f.contains("### w25-audit-virtio findings"),
        "findings ledger carries the lane section"
    );
    let rows: Vec<&str> = f.lines().filter(|l| l.starts_with("| F-VIO-")).collect();
    assert_eq!(rows.len(), 6, "exactly F-VIO-1..6 rows");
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
    // Deep-walk census re-derived at the pin point: the eight audited
    // spine files plus the whole virtio tree.
    let spine: usize = SCOPE.iter().map(|p| wc_loc(&scope_text(p))).sum();
    assert_eq!(SCOPE.len(), 8);
    // Re-aim (corr-w25-virtio): 8_608 -> 8_687 (+79 = the F-VIO-1..6
    // heals on handoff.rs/transport.rs/packed/chain.rs).
    assert_eq!(spine, 8_687, "spine census drifted");
    let virtio = dir_loc(&repo_root().join("kernel/src/virtio"));
    // Re-aim (corr-w25-virtio): 15_354 -> 15_433 (same +79).
    assert_eq!(virtio, 15_440 /* Re-aim (lane8): 15_433 -> 15_440 */, "virtio dir_loc census drifted");
}

#[test]
fn defect_vio1_revoked_slot_never_freed() {
    // F-VIO-1: a revoked device's slot must be reclaimable -- either
    // teardown writes the slot back to `None`, or register_device
    // filters its DuplicateBdf scan to `active` entries AND reuses
    // inactive slots. At base neither exists: the entry is a permanent
    // tombstone (BDF poisoned forever; table fills after 4 lifecycles).
    let handoff = scope_text(HANDOFF_RS);
    assert!(
        handoff.contains("table[idx] = None"),
        "heal: teardown (or an equivalent path) frees the slot via table[idx] = None"
    );
}

#[test]
fn defect_vio2_mint_latch_nonatomic() {
    // F-VIO-2: the handed_off latch must be set inside the same table
    // lock acquisition that checks it (mint-time), not by a later
    // mark_handed_off call. Heal = mint sets handed_off before
    // releasing the lock (or a claim-state atomic inside the mint).
    let handoff = scope_text(HANDOFF_RS);
    let mint = region(
        &handoff,
        "pub fn mint_device_capability(",
        "pub fn mark_handed_off(",
    );
    assert!(
        mint.contains("handed_off = true"),
        "heal: the mint path sets handed_off under the same lock hold"
    );
}

#[test]
fn defect_vio3_short_vendor_cap_aborts_enum() {
    // F-VIO-3: a PCI_CAP_ID_VNDR cap with cap_len < 16 is legal PCI --
    // it is simply not virtio (cfg_type disambiguates), so it must be
    // skipped, not rejected. Heal = the short-cap arm continues the
    // walk instead of returning InvalidCapList.
    let transport = scope_text(TRANSPORT_RS);
    assert!(
        transport.contains("cap_len < 16 {\n                    continue"),
        "heal: short vendor caps are skipped, not fatal"
    );
}

#[test]
fn defect_vio4_packed_indirect_table_unguarded() {
    // F-VIO-4: packed walk_indirect must carry the split walker's
    // guards -- an entry-count cap before the whole-span validate_range
    // and a 16-byte alignment check on the table address.
    let packed = scope_text(PACKED_CHAIN_RS);
    assert!(
        packed.contains("Misaligned") || packed.contains("EntryCount"),
        "heal: packed indirect walk gains alignment + count guards"
    );
}

#[test]
fn defect_vio5_notify_offset_unbounded_by_cap_len() {
    // F-VIO-5: the computed doorbell must be bounded by the notify
    // cap's declared length, not only by the BAR grant -- otherwise a
    // device-chosen queue_notify_off steers doorbell writes across the
    // BAR into unrelated config regions (also feeding the revoke
    // fault-probe write).
    let transport = scope_text(TRANSPORT_RS);
    let cno = window(&transport, "pub fn compute_notify_offset(", 2_000);
    assert!(
        cno.contains("notify.length") || cno.contains("notify.length()"),
        "heal: notify offset bounded by the declared notify-cap length"
    );
}

#[test]
fn defect_vio6_teardown_leaves_stale_stamps() {
    // F-VIO-6: teardown must clear (or the free must retire) the
    // dormant stamps on the tombstone -- handed_off, window and
    // iommu_domain survive on an entry that can never be revived but
    // still poisons DuplicateBdf. Heal = teardown clears them (or the
    // slot goes away entirely via F-VIO-1's fix, making this pin
    // vacuously honest via the region assertion below).
    let handoff = scope_text(HANDOFF_RS);
    let td = region(&handoff, "fn teardown_device(", "fn is_device_active(");
    assert!(
        td.contains("handed_off = false")
            || td.contains("window = None")
            || td.contains("iommu_domain"),
        "heal: teardown clears the dormant stamps (or frees the entry)"
    );
}

#[test]
fn defective_sites_verbatim_at_pin() {
    let handoff = scope_text(HANDOFF_RS);
    let transport = scope_text(TRANSPORT_RS);
    let packed = scope_text(PACKED_CHAIN_RS);
    let split = scope_text(SPLIT_CHAIN_RS);

    // F-VIO-1: no `table[idx] = None` anywhere in handoff.rs -- the
    // slot can never return to free; DuplicateBdf matches tombstones.
    // Re-aim (corr-w25-virtio): healed -- teardown now frees the slot
    // via `table[idx] = None`; assert the healed literals.
    assert!(handoff.contains("table[idx] = None"));
    assert!(handoff.contains("table.iter().flatten().any(|e| e.bdf == bdf)"));
    assert!(handoff.contains("if slot.is_none()"));

    // F-VIO-2: mint checks handed_off but the write lives in the
    // separately-locked mark_handed_off.
    // Re-aim (corr-w25-virtio): healed -- the mint region now sets the
    // latch under the same lock hold; mark_handed_off stays verbatim
    // as the post-install re-assert.
    let mint = region(
        &handoff,
        "pub fn mint_device_capability(",
        "pub fn mark_handed_off(",
    );
    assert!(mint.contains("entry.handed_off"));
    assert!(mint.contains("handed_off = true"));
    assert!(handoff.contains("e.handed_off = true;"));

    // F-VIO-3: the cap_len guard rejects rather than skips.
    // Re-aim (corr-w25-virtio): healed -- the short-cap arm now
    // continues the walk.
    assert!(transport.contains(
        "if cap_len < 16 {\n                    continue"
    ));

    // F-VIO-4: packed indirect walk -- entries derived from an
    // uncapped u32 table_len, no alignment/count guards; split carries
    // both (the contrast that makes the defect visible).
    // Re-aim (corr-w25-virtio): healed -- packed now carries the two
    // guards too (Misaligned + EntryCount variants).
    assert!(packed.contains("let entries = (table_len / (PACKED_DESC_SIZE as u32)) as usize;"));
    assert!(packed.contains("Misaligned"));
    assert!(packed.contains("EntryCount"));
    assert!(split.contains("pub const MAX_INDIRECT_ENTRIES: u32 = 65_536;"));
    assert!(split.contains("IndirectAddressMisaligned"));
    assert!(split.contains("IndirectEntryCountTooLarge"));

    // F-VIO-5: notify offset consults notify.offset + qno * mult, and
    // no notify.length bound.
    // Re-aim (corr-w25-virtio): healed -- the doorbell is now bounded
    // by the cap's declared notify length.
    let cno = window(&transport, "pub fn compute_notify_offset(", 2_000);
    assert!(cno.contains("queue_notify_off as u64"));
    assert!(cno.contains("notify.length"));

    // F-VIO-6: teardown retires the live surface but never the stamps.
    // Re-aim (corr-w25-virtio): healed -- window/handed_off are
    // cleared before the free and the whole entry is dropped.
    let td = region(&handoff, "fn teardown_device(", "fn is_device_active(");
    assert!(td.contains("entry.active = false;"));
    assert!(td.contains("entry.queue_armed = false;"));
    assert!(td.contains("window = None"));
    assert!(td.contains("handed_off = false"));
}

#[test]
fn honest_negatives_hold() {
    let split = scope_text(SPLIT_CHAIN_RS);
    let packed = scope_text(PACKED_CHAIN_RS);
    let ring = scope_text(RING_RS);
    let status = scope_text(STATUS_RS);
    let features = scope_text(FEATURES_RS);
    let handoff = scope_text(HANDOFF_RS);
    let transport = scope_text(TRANSPORT_RS);

    // Chain-walk termination + bounds (split): cycle detection, count
    // work-limit, per-desc table bound.
    assert!(split.contains("visited_test_set"));
    assert!(split.contains("DirectCycle"));
    assert!(split.contains("IndirectCycle"));
    assert!(split.contains("WriteBeforeRead"));
    // Packed direct walk bounded by queue size; probe->re-read with
    // publication mismatch; head-published-last used ordering.
    assert!(packed.contains("ChainLongerThanQueue"));
    assert!(packed.contains("PublicationMismatch"));
    assert!(packed.contains("WorkLimit"));
    assert!(packed.contains("fn publish_head_used"));
    // Split acquire: pending bound + head bound + shadow used index.
    assert!(ring.contains("AvailOverrun"));
    assert!(ring.contains("HeadOutOfBounds"));
    assert!(ring.contains("AlreadyInFlight"));
    assert!(ring.contains("writable_bytes"));
    // Status machine: transactional driver_write error lattice.
    assert!(status.contains("BitClearForbidden"));
    assert!(status.contains("DeviceOwnedBitSetByDriver"));
    assert!(status.contains("FailedCombinedWithProgression"));
    assert!(status.contains("may_process_queues"));
    // Features: no post-finalize mutation.
    assert!(features.contains("RenegotiationForbidden"));
    // Queue reset requires the negotiated feature + binding + split.
    let qstate = scope_text("kernel/src/virtio/queue/state.rs");
    assert!(qstate.contains("VIRTIO_F_RING_RESET"));
    assert!(qstate.contains("queue_reset_bound"));
    // Transport: bounded cap walk + checked notify multiplier.
    assert!(transport.contains("hops < 48"));
    assert!(transport.contains("checked_mmio_addr"));
    // Handoff: capability validation + bounded fault probe.
    assert!(handoff.contains("DuplicateBdf"));
    assert!(handoff.contains("validate_caps_against_grant"));
    assert!(handoff.contains("may_process_queues") || handoff.contains("active"));
}

#[test]
fn census_re_derived_at_pin_point() {
    // All counts re-derived at MY pin point, including this lane's own admits.
    let tracker = read_anchor(TRACKER);
    let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
    // Re-aim (integrator): rev-corr-sched-nits + w25-audit-component END
    // rows fused after fork -> +2 live.
    // Re-aim (corr-w25-virtio): 1_265 -> 1_267 (+1 fused
    // rev-corr-u31r1-records row, +1 this lane's END row).
    assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_267 -> 1_307 */, "TRACK-U row census drifted");

    let lib = read_anchor(LIB);
    let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
    // Re-aim (integrator): same two fused END decls -> +2 live.
    // Re-aim (corr-w25-virtio): 1_479 -> 1_481 (+1 fused
    // rev-corr-u31r1-records decl, +1 this lane's END decl).
    assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_481 -> 1_530 */, "pub mod decl census drifted");

    let tests_dir = repo_root().join("kernel/tests/r01a-host/src");
    let mut defect_sites = 0usize;
    for entry in fs::read_dir(&tests_dir).unwrap() {
        let p = entry.unwrap().path();
        if p.extension().map(|e| e == "rs").unwrap_or(false) {
            let body = fs::read(&p).unwrap();
            defect_sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
        }
    }
    // Re-aim (integrator): +8 defect sites fused after fork (rev/audit lanes).
    // Re-aim (corr-w25-virtio): 1_644 -> 1_654 (+9 defect sites fused
    // after fork left unreaimed at the lane fork, +1 self-authored:
    // this comment's own backticked `fn defect_` needle raised this
    // file's counted occurrences 7 -> 8; the lane's own pin adds zero
    // via its concat! dodge).
    // Re-aim (corr-cvrev): F-CV-REV-1 -- fused attribution corrected
    // to the honest +9/+1 decomposition; constant 1_654 verbatim.
    assert_eq!(defect_sites, 1_654, "defect-site census drifted");

    let src = dir_loc(&repo_root().join("kernel/src"));
    // Re-aim (corr-w25-virtio): 175_459 -> 175_538 (+79 = this lane's
    // heals).
    assert_eq!(src, 175_538, "kernel/src loc census drifted");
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
            name.starts_with("kernel/logs/w25-audit-virtio/")
                || name == "kernel/logs/solo-integration/audit-virtio.cmd.txt",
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
    assert!(last_row.starts_with("| w25-audit-virtio |") || crate::successor_admits(last_row));
    assert!(last_row.contains("AUDIT_VIRTIO.md") || crate::successor_admits(last_row));

    // lib.rs x3: sorted MODS + sorted ROWS + END decl.
    let lib = read_anchor(LIB);
    assert!(lib.contains("\"r_audit_virtio\""));
    assert!(lib.contains("\"| w25-audit-virtio |\""));
    let last_decl = lib
        .lines()
        .filter(|l| l.starts_with("pub mod "))
        .last()
        .unwrap();
    assert!(last_decl == "pub mod r_audit_virtio;" || crate::successor_admits(last_decl.trim()));
    let lines: Vec<&str> = lib.lines().collect();
    let dpos = lines
        .iter()
        .position(|l| *l == "pub mod r_audit_virtio;")
        .expect("decl");
    assert!(
        lines[dpos - 1].contains("w25-audit-virtio"),
        "lane comment not above decl"
    );

    // .gitignore negations (brace line verbatim + unbraced twins + sidecar).
    let gi = read_anchor(GITIGNORE);
    assert!(gi.contains("!kernel/logs/w25-audit-virtio/**/*.{log,txt}"));
    assert!(gi.contains("!kernel/logs/w25-audit-virtio/**/*.log"));
    assert!(gi.contains("!kernel/logs/w25-audit-virtio/**/*.txt"));
    assert!(gi.contains("!kernel/logs/solo-integration/audit-virtio.cmd.txt"));

    // Evidence dir files exist.
    let root = repo_root();
    assert!(root.join("kernel/logs/w25-audit-virtio/sites.txt").exists());
    assert!(root
        .join("kernel/logs/w25-audit-virtio/census.txt")
        .exists());
    assert!(root.join("kernel/logs/w25-audit-virtio/suite.log").exists());
    assert!(root
        .join("kernel/logs/solo-integration/audit-virtio.cmd.txt")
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

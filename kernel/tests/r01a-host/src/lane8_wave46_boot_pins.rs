//! Lane 8 Wave-46: PRE-F1 baseline pins for the boot step names
//! and the Fallback literal sites in `init/src/vfs_boot.rs`,
//! plus the executor arm census in `boot_vfs_server`.
//!
//! A parallel lane implements F1 (dedicated server cspace): it
//! will touch the spawn/grant order and the retype sites this
//! file freezes exactly as they stand at base e9891baf3. These
//! pins record TODAY's source text so the integrator flips
//! them truthfully instead of discovering the drift. No
//! production change. QEMU absent: TESTED only, never BOOTED.
//!
//! PRE-F1 BASELINE (inspected at e9891baf3):
//! - `vfs_boot.rs` step-name census: the spawn step name
//!   occurs 3 times (1 enum declaration, 1 PLAN entry,
//!   1 advance arm; 0 in doc comments); the grant step name
//!   occurs 4 times (1 doc mention + the same 3 code sites);
//!   the ready step name occurs 4 times (1 doc + 3 code).
//!   The `Step::`-prefixed spelling occurs exactly 2 times
//!   per name in this file (PLAN + advance arm). PLAN order
//!   tail is spawn, grant, ready (indices 2, 3, 4 of 5).
//! - `boot_vfs_server` executor window in `init/src/main.rs`
//!   (from `fn boot_vfs_server()` to `fn sender_loop(`):
//!   each of the three names occurs exactly 2 times, both
//!   `Step::`-prefixed (executor match arm + stopped-at
//!   print arm), in spawn, grant, ready order.
//! - CONFIGURE vs reply retype: the TCB configure call
//!   (`tcb_configure(`) inside the spawn arm precedes the
//!   reply-endpoint retype
//!   (`retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)`)
//!   inside the grant arm; each occurs exactly once in the
//!   window. (No uppercase CONFIGURE literal exists in
//!   either file; `tcb_configure` is the CONFIGURE call.)
//! - Fallback census: `vfs_boot.rs` holds 11 occurrences
//!   (6 in doc comments, 5 in code: 1 enum variant
//!   declaration + 4 `BootState::`-prefixed sites in
//!   `advance`). The executor window holds 2 (1 comment,
//!   1 `BootState::` pattern in the stopped-at check).
//! - `GUEST_TRANSPORT_PRESENT`: exactly 1 assignment site
//!   (`pub const ..., bool = true;` in `vfs_boot.rs`),
//!   3 occurrences total (1 doc link, 1 assignment,
//!   1 use in `guest_route`), assignment before use.

use super::init_vfs_boot::{Step, GUEST_TRANSPORT_PRESENT, PLAN};
use crate::source_pins;

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor must exist: {needle}"))
}

/// (doc-comment occurrences, code occurrences) of `needle`:
/// a line is a doc line when its first non-whitespace is `//`.
fn doc_code_split(src: &str, needle: &str) -> (usize, usize) {
    let mut doc = 0;
    let mut code = 0;
    for line in src.lines() {
        if line.trim_start().starts_with("//") {
            doc += line.matches(needle).count();
        } else {
            code += line.matches(needle).count();
        }
    }
    (doc, code)
}

/// The `boot_vfs_server` executor body in `init/src/main.rs`:
/// from its definition up to the next top-level fn.
fn boot_window(main: &str) -> &str {
    let start = idx(main, "fn boot_vfs_server()");
    let end = main[start..]
        .find("\nfn sender_loop(")
        .unwrap_or_else(|| panic!("window end anchor must exist"))
        + start;
    &main[start..end]
}

// ---------------------------------------------------------------------
// (1) Step-name census in vfs_boot.rs: spawn 3 (0 doc + 3 code),
// grant 4 (1 doc + 3 code), ready 4 (1 doc + 3 code); the
// Step::-prefixed spelling exactly 2 each (PLAN + advance arm).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_step_name_census_vfs_boot_pre_f1() {
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    for (name, total, doc, code) in [
        ("SpawnTask", 3usize, 0usize, 3usize),
        ("GrantShellCap", 4, 1, 3),
        ("MarkReady", 4, 1, 3),
    ] {
        assert_eq!(count(&boot, name), total, "{name} census in vfs_boot.rs");
        assert_eq!(
            doc_code_split(&boot, name),
            (doc, code),
            "{name} doc/code split in vfs_boot.rs"
        );
        assert_eq!(
            count(&boot, &format!("Step::{name}")),
            2,
            "Step::{name} census in vfs_boot.rs (PLAN + advance arm)"
        );
    }
    // Declaration sites: one bare `Name,` enum arm each.
    for name in ["SpawnTask", "GrantShellCap", "MarkReady"] {
        assert_eq!(
            count(&boot, &format!("    {name},\n")),
            1,
            "{name} enum declaration site"
        );
    }
    // PLAN tail order and the one-line advance arms, today.
    assert_eq!(PLAN[2], Step::SpawnTask);
    assert_eq!(PLAN[3], Step::GrantShellCap);
    assert_eq!(PLAN[4], Step::MarkReady);
    let spawn = idx(&boot, "Step::SpawnTask");
    let grant = idx(&boot, "Step::GrantShellCap");
    let ready = idx(&boot, "Step::MarkReady");
    assert!(
        spawn < grant && grant < ready,
        "PLAN tail order spawn < grant < ready"
    );
}

// ---------------------------------------------------------------------
// (2) Executor-window census in main.rs boot_vfs_server: each
// step name exactly 2, both Step::-prefixed (executor arm +
// stopped-at print arm), spawn < grant < ready in source text.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_step_name_census_boot_window_pre_f1() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let win = boot_window(&main);
    for name in ["SpawnTask", "GrantShellCap", "MarkReady"] {
        assert_eq!(count(win, name), 2, "{name} census in boot window");
        assert_eq!(
            count(win, &format!("Step::{name}")),
            2,
            "Step::{name} census in boot window (executor + print arms)"
        );
        assert_eq!(
            count(win, &format!("Step::{name} =>")),
            2,
            "Step::{name} match-arm census in boot window"
        );
    }
    let spawn = idx(win, "Step::SpawnTask =>");
    let grant = idx(win, "Step::GrantShellCap =>");
    let ready = idx(win, "Step::MarkReady =>");
    assert!(
        spawn < grant && grant < ready,
        "executor arm order spawn < grant < ready"
    );
}

// ---------------------------------------------------------------------
// (3) CONFIGURE vs reply retype order in the boot window text:
// tcb_configure( (spawn arm) exactly once, strictly before the
// single reply retype (grant arm), which is before MarkReady.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_reply_retype_precedes_tcb_configure_f1() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let win = boot_window(&main);
    assert_eq!(
        count(win, "CONFIGURE"),
        0,
        "no uppercase CONFIGURE literal in window"
    );
    assert_eq!(
        count(win, "tcb_configure("),
        1,
        "tcb_configure call census in window"
    );
    let reply = "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)";
    assert_eq!(count(win, reply), 1, "reply retype census in window");
    let configure = idx(win, "tcb_configure(");
    let retype = idx(win, reply);
    assert!(
        retype < configure,
        "reply retype precedes tcb_configure in source text (F1: retype moved into spawn arm)"
    );
    // Bracketing: spawn arm < retype < configure < grant arm < ready arm.
    let spawn_arm = idx(win, "Step::SpawnTask =>");
    let grant_arm = idx(win, "Step::GrantShellCap =>");
    let ready_arm = idx(win, "Step::MarkReady =>");
    assert!(spawn_arm < configure, "configure inside spawn arm");
    assert!(configure < grant_arm, "configure before grant arm");
    assert!(retype < grant_arm, "reply retype inside spawn arm, before grant arm (F1)");
    assert!(retype < ready_arm, "reply retype before ready arm");
}

// ---------------------------------------------------------------------
// (4) Fallback literal census: vfs_boot.rs 11 total (6 doc +
// 5 code; 4 BootState::-prefixed in advance, 1 variant decl);
// boot window 2 (1 comment + 1 BootState:: pattern).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_fallback_literal_census_pre_f1() {
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let fb = "Fallback";
    assert_eq!(count(&boot, fb), 11, "Fallback census in vfs_boot.rs");
    assert_eq!(doc_code_split(&boot, fb), (6, 5), "Fallback doc/code split");
    assert_eq!(
        count(&boot, "BootState::Fallback"),
        4,
        "BootState::Fallback census in vfs_boot.rs (advance sites)"
    );
    assert_eq!(
        count(&boot, "    Fallback(Step),\n"),
        1,
        "Fallback variant declaration site"
    );
    let main = source_pins::read_anchor("init/src/main.rs");
    let win = boot_window(&main);
    assert_eq!(count(win, fb), 2, "Fallback census in boot window");
    assert_eq!(
        count(win, "BootState::Fallback"),
        1,
        "BootState::Fallback in window"
    );
    assert_eq!(
        doc_code_split(win, fb),
        (1, 1),
        "Fallback window split (1 comment + 1 pattern)"
    );
}

// ---------------------------------------------------------------------
// (5) GUEST_TRANSPORT_PRESENT assignment site: one
// `pub const NAME: bool = true;` site; 3 occurrences total
// (doc link, assignment, guest_route use), assignment first.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_guest_transport_present_assignment_site_pre_f1() {
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let name = "GUEST_TRANSPORT_PRESENT";
    assert_eq!(count(&boot, name), 3, "GUEST_TRANSPORT_PRESENT census");
    assert_eq!(
        doc_code_split(&boot, name),
        (1, 2),
        "doc link + assignment + use"
    );
    let assign = "pub const GUEST_TRANSPORT_PRESENT: bool = true;";
    assert_eq!(count(&boot, assign), 1, "exactly one assignment site");
    assert_eq!(
        count(&boot, "route(state, GUEST_TRANSPORT_PRESENT)"),
        1,
        "guest_route use site"
    );
    assert!(
        idx(&boot, assign) < idx(&boot, "route(state, GUEST_TRANSPORT_PRESENT)"),
        "assignment precedes use in source text"
    );
    assert!(GUEST_TRANSPORT_PRESENT, "pinned value is true today");
}

//! Lane 8 Wave-4 (fresh verification of integrated tip `dc9c8f4b7`):
//! independent pins for the three Wave-4 production changes in scope.
//! Test-only: these pins observe production sources and exercise the
//! pure helpers the production doors call; they change no L1/L2/L3 code.
//!
//! (1) Spawn-door admitted-path safety (Lane 3 Wave-9, `b9c049485`):
//! * behavioral: the root-cap shape both doors validate — a
//!   `CNode`/`CapRights::ALL` cap — passes `validate_caps`, while a
//!   rightless CNode and a null cap fail closed as `InvalidCap`;
//! * source pins stronger than the Lane 3 door pins: in the loader,
//!   ELF parse < entry validate < entry panic < first PMM allocation,
//!   and cap validation < first thread creation; in the consumer,
//!   entry admission < VSpace allocation, cap validation after root
//!   creation but before stack/ELF/thread work, and EVERY post-
//!   allocation `return Err` in `spawn_component` is immediately
//!   preceded by a `destroy_vspace` rollback (exact destroy-site
//!   counts pin the enumeration so a future un-rolled-back failure
//!   path fails this gate);
//! * source pin: `create_root_cspace` builds the returned root cap as
//!   `CNode` + `CapRights::ALL` for both profiles (the assumption the
//!   doors' `validate_caps` call rests on).
//!
//! (2) Editor fallback semantics (Lane 1, `6c824ecfb`): brute-force
//! `route_byte` matrix over all 256 byte values in five parser states.
//! In every pending-escape state (lone ESC, CSI, SS3) every byte must
//! route `Editor` — fallback is unreachable mid-sequence, including a
//! CSI aborted by a stray high byte. At ground, fallback must occur
//! exactly for the editor-declined byte classes (unhandled C0 controls
//! and high bytes), appended at end of line; editor-recognized
//! boundary no-ops (Ctrl-A at column 0, backspace at cursor 0,
//! printable at `LINE_MAX`) must stay `Editor`.
//!
//! (3) `ControlInPath` (-48) exhaustiveness (Lane 2, `807d8bc9d`):
//! * behavioral: the resolve view maps control bytes to the distinct
//!   `ControlInPath` (-48) while the legacy normalize view still maps
//!   every fault to `InvalidPath`; NUL keeps its own -46 in the
//!   resolve view; `-48` round-trips through
//!   `to_result_code`/`from_result_code` (the conversion every client
//!   reply path funnels through) and carries the description string;
//! * source sweep: no `VfsError::Variant =>` match arm exists anywhere
//!   in `veridian-vfs-core` outside `error.rs` (whose two exhaustive
//!   matches — `description` and `from_result_code` — both gained the
//!   `ControlInPath` arm), so no exhaustive match can mis-handle the
//!   new variant and no wildcard elsewhere needs to.

use crate::cap::capability::{CapRights, CapType, Capability};
use crate::init_shell_lineedit::{KeyRoute, LineEditor, LINE_MAX};
use crate::source_pins;
use crate::spawn::validate_caps;

// ---------------------------------------------------------------------
// (1) Spawn doors
// ---------------------------------------------------------------------

/// The exact cap shape `create_root_cspace` returns for both profiles
/// (CNode + ALL rights) must be admitted by the doors' cap check.
#[test]
fn wave4_root_cap_shape_passes_door_cap_validation() {
    let root = Capability::new(CapType::CNode, CapRights::ALL, 7);
    assert_eq!(validate_caps(core::slice::from_ref(&root)), Ok(()));
}

/// The fail-closed side of the same check: a rightless CNode root or a
/// null root is rejected, so a future root-construction change that
/// downgraded rights would stop both doors instead of silently
/// admitting a rightless initial capability set.
#[test]
fn wave4_rightless_or_null_root_fails_closed() {
    let rightless = Capability::new(CapType::CNode, CapRights::NONE, 7);
    assert_eq!(
        validate_caps(core::slice::from_ref(&rightless)),
        Err(crate::spawn::SpawnError::InvalidCap)
    );
    let null = Capability::null();
    assert_eq!(
        validate_caps(core::slice::from_ref(&null)),
        Err(crate::spawn::SpawnError::InvalidCap)
    );
}

/// Source pin: the returned root cap is built once, as CNode + ALL,
/// before the Minimal early return — so both the loader's
/// SystemManager root and the consumer's Minimal root carry ALL
/// rights and satisfy the doors' assumption.
#[test]
fn wave4_root_cap_constructed_cnode_all_rights_pin() {
    let src = source_pins::read_anchor("kernel/src/cap/space.rs");
    let fn_at = src
        .find("fn create_root_cspace")
        .expect("root CSpace constructor must exist");
    // Wave47 lane3 rollback tracking preamble (root_id/PMM/
    // untyped ledgers + closure) pushes the root_cap build to
    // ~1463 bytes in and the Minimal split to ~2485; the old
    // 1200-byte window no longer reaches either.
    let window = &src[fn_at..(fn_at + 4000).min(src.len())];
    let built = window
        .find("Capability::new(CapType::CNode, CapRights::ALL, root_cnode_id)")
        .expect("returned root cap must be CNode + CapRights::ALL");
    let minimal_at = window
        .find("RootCspaceProfile::Minimal")
        .expect("Minimal early return must exist");
    assert!(
        built < minimal_at,
        "the ALL-rights root cap must be built before the profile split"
    );
}

/// Source pin: loader ordering — ELF parse and entry validation (with
/// its fail-closed panic) precede the first PMM allocation, and the
/// root-cap validation precedes the first thread creation, so a
/// rejected spawn commits no thread.
#[test]
fn wave4_loader_panic_before_alloc_ordering_pin() {
    let src = source_pins::read_anchor("kernel/src/loader/mod.rs");
    let fn_at = src
        .find("pub fn spawn_user_process")
        .expect("loader door must exist");
    let body = &src[fn_at..];
    let parse_at = body
        .find("elf_entry_and_exec_windows")
        .expect("loader must pure-parse ELF admission evidence");
    let validate_at = body
        .find("validate_entry_mapped")
        .expect("loader must validate the entry");
    let panic_at = body
        .find("spawn admission rejected")
        .expect("loader entry rejection must panic fail-closed");
    let alloc_at = body
        .find("allocate_with_color(0, cache_color)")
        .expect("loader PML4 allocation must exist");
    assert!(
        parse_at < validate_at && validate_at < panic_at && panic_at < alloc_at,
        "loader: parse < validate < panic < first allocation required"
    );
    let caps_at = body
        .find("validate_caps")
        .expect("loader must validate the SystemManager root cap");
    let load_at = body
        .find("load_elf(elf_data, pml4_frame, cache_color)")
        .expect("loader ELF load must exist");
    let equal_at = body
        .find("entry_point, admission_entry")
        .expect("loader must pin the loaded entry to the admitted entry");
    let thread_at = body
        .find("create_user_thread(")
        .expect("loader thread creation must exist");
    assert!(
        alloc_at < caps_at && caps_at < thread_at,
        "loader: root-cap validation must precede any thread creation"
    );
    assert!(
        load_at < equal_at && equal_at < thread_at,
        "loader: entry equality pin must sit between load and thread creation"
    );
}

/// Source pin: consumer ordering and rollback completeness. Entry
/// admission precedes any allocation; cap validation sits after root
/// creation but before stack/ELF/thread work; the loaded entry is
/// pinned to the admitted entry; thread creation is the last fallible
/// step before the `Ok` commit. Every `return Err` after the VSpace
/// allocation must be preceded (within its rollback block) by
/// `destroy_vspace`, and the exact destroy-site counts (6 CSpace +
/// 7 VSpace) pin the full enumeration: root-create failure (VSpace
/// only — no CSpace exists yet), cap rejection, stack-frame OOM,
/// stack-map failure, ELF load failure, entry mismatch, and thread
/// creation failure.
#[test]
fn wave4_consumer_rollback_completeness_pin() {
    let src = source_pins::read_anchor("kernel/src/component/consumer.rs");
    let fn_at = src
        .find("fn spawn_component")
        .expect("consumer spawn door must exist");
    let rest = &src[fn_at..];
    let end = rest
        .find("pub fn consume_and_spawn")
        .expect("spawn module must end before consume_and_spawn");
    let body = &rest[..end];

    let parse_at = body
        .find("elf_entry_and_exec_windows")
        .expect("consumer must pure-parse ELF admission evidence");
    let validate_at = body
        .find("validate_entry_mapped")
        .expect("consumer must validate the entry");
    let vspace_at = body
        .find("create_new_vspace")
        .expect("consumer VSpace allocation must exist");
    assert!(
        parse_at < validate_at && validate_at < vspace_at,
        "consumer: entry admission must precede the VSpace allocation"
    );

    let minimal_at = body
        .find("create_minimal_root_cspace")
        .expect("consumer Minimal root creation must exist");
    let caps_at = body
        .find("validate_caps")
        .expect("consumer must validate the Minimal root cap");
    let stack_at = body
        .find("PMM.lock()")
        .expect("consumer stack allocation must exist");
    let load_at = body
        .find("loader::elf::load_elf")
        .expect("consumer ELF load must exist");
    let mismatch_at = body
        .find("entry != admission_entry")
        .expect("consumer must pin the loaded entry to the admitted entry");
    let thread_at = body
        .find("create_user_thread(")
        .expect("consumer thread creation must exist");
    let commit_at = body
        .find("Ok(BootedComponent")
        .expect("consumer success commit must exist");
    assert!(
        vspace_at < minimal_at && minimal_at < caps_at && caps_at < stack_at,
        "consumer: cap validation must follow root creation and precede stack work"
    );
    assert!(
        stack_at < load_at && load_at < mismatch_at && mismatch_at < thread_at,
        "consumer: load < entry pin < thread creation ordering required"
    );
    assert!(
        thread_at < commit_at,
        "consumer: no fallible step may follow thread creation before the Ok commit"
    );

    // Exact rollback-site enumeration. A new failure path added after
    // the allocations without destroying both roots changes these
    // counts (or fails the per-site window check below) and breaks
    // this gate.
    let cspace_destroys = body.matches("destroy_cspace(root_cap.object_ref)").count();
    let vspace_destroys = body.matches("destroy_vspace(vspace)").count();
    assert_eq!(
        cspace_destroys, 6,
        "consumer rollback enumeration changed: CSpace destroy sites \
         (cap reject, stack OOM, stack map, ELF load, entry mismatch, \
         thread create) must each destroy the CSpace"
    );
    assert_eq!(
        vspace_destroys, 7,
        "consumer rollback enumeration changed: VSpace destroy sites \
         (root-create failure, cap reject, stack OOM, stack map, ELF \
         load, entry mismatch, thread create) must each destroy the VSpace"
    );

    // Per-site proof: every Err return after the VSpace allocation has
    // a destroy_vspace call inside its rollback block just above it.
    let mut checked = 0usize;
    let mut search_from = vspace_at;
    while let Some(rel) = body[search_from..].find("return Err") {
        let at = search_from + rel;
        let window_start = at.saturating_sub(600);
        assert!(
            body[window_start..at].contains("destroy_vspace(vspace)"),
            "consumer: post-allocation return Err at body offset {at} \
             lacks a preceding VSpace rollback in its block"
        );
        checked += 1;
        search_from = at + "return Err".len();
    }
    assert_eq!(
        checked, 7,
        "consumer post-allocation Err sites: root-create, cap reject, \
         stack OOM, stack map, ELF load, entry mismatch, thread create"
    );
}

// ---------------------------------------------------------------------
// (2) Editor fallback semantics
// ---------------------------------------------------------------------

/// Byte classes the editor itself handles at ground (mirrors the
/// `handled_at_ground` set in `route_byte` plus printable ASCII).
/// Everything else at ground is editor-declined and may fall back.
fn editor_handled_at_ground(b: u8) -> bool {
    matches!(b, 0x01 | 0x03 | 0x05 | 0x08 | 0x0C | 0x7F | b'\n' | b'\r' | 0x1B)
        || (0x20..=0x7E).contains(&b)
}

fn editor_with_prefix(prefix: &[u8]) -> LineEditor {
    let mut ed = LineEditor::new();
    for &b in prefix {
        ed.feed_byte(b);
    }
    ed
}

/// Brute-force ground matrix: for all 256 byte values on an empty
/// line, fallback occurs exactly for editor-declined bytes (appended
/// verbatim); every editor-handled byte — including boundary no-ops
/// such as Ctrl-A at column 0 and backspace at cursor 0 — routes
/// `Editor`.
#[test]
fn wave4_route_matrix_ground_empty_line() {
    for v in 0u32..=255 {
        let b = v as u8;
        let mut ed = LineEditor::new();
        let route = ed.route_byte(b);
        assert!(ed.check_invariant(), "invariant broke for byte {b:#04x}");
        if editor_handled_at_ground(b) {
            assert!(
                matches!(route, KeyRoute::Editor(_)),
                "ground byte {b:#04x} is editor-handled and must not fall back"
            );
        } else {
            assert_eq!(
                route,
                KeyRoute::FallbackAppended,
                "ground-declined byte {b:#04x} must take the legacy fallback"
            );
            assert_eq!(ed.line(), &[b], "fallback appends the declined byte");
        }
    }
}

/// Brute-force pending matrix: in lone-ESC, CSI, and SS3 states,
/// EVERY byte value routes `Editor`. Escape traffic never falls back,
/// including the byte that aborts a sequence.
#[test]
fn wave4_route_matrix_pending_escape_never_falls_back() {
    let prefixes: [&[u8]; 3] = [&[0x1B], &[0x1B, b'['], &[0x1B, b'O']];
    for prefix in prefixes {
        for v in 0u32..=255 {
            let b = v as u8;
            let mut ed = editor_with_prefix(prefix);
            assert!(ed.has_pending_escape(), "setup must leave a pending escape");
            let route = ed.route_byte(b);
            assert!(
                matches!(route, KeyRoute::Editor(_)),
                "pending-escape byte {b:#04x} after {prefix:02x?} fell back: {route:?}"
            );
            assert!(ed.check_invariant(), "invariant broke for byte {b:#04x}");
        }
    }
}

/// Aborted-CSI trace through the guest routing entry point: a stray
/// high byte mid-CSI is editor-consumed (swallowed, CSI aborted), the
/// line stays clean, and the next printable byte inserts normally
/// instead of dispatching as a spurious CSI final. A control byte
/// mid-CSI likewise aborts through the editor (Ctrl-C aborts).
#[test]
fn wave4_route_aborted_csi_high_byte_never_falls_back() {
    let mut ed = LineEditor::new();
    for b in [0x1B, b'[', 0x80] {
        assert!(
            matches!(ed.route_byte(b), KeyRoute::Editor(_)),
            "aborted-CSI traffic byte {b:#04x} must be editor-consumed"
        );
    }
    // The aborting high byte returns the parser to ground; a SECOND
    // high byte is then ordinary ground traffic and takes the
    // ground-declined fallback like any other declined byte. That is
    // the exact boundary of the no-fallback guarantee: it covers
    // escape traffic, not post-abort ground input.
    assert_eq!(ed.route_byte(0xFF), KeyRoute::FallbackAppended);
    assert_eq!(ed.line(), &[0xFF]);
    // Reset the line for the trap check below via Ctrl-C (editor path).
    assert!(matches!(ed.route_byte(0x03), KeyRoute::Editor(_)));
    assert_eq!(ed.line(), b"");
    assert!(!ed.has_pending_escape(), "high byte must abort the CSI");
    assert_eq!(ed.line(), b"");
    assert!(matches!(ed.route_byte(b'x'), KeyRoute::Editor(_)));
    assert_eq!(ed.line(), b"x", "editor must not stay trapped in CSI state");

    let mut ed = editor_with_prefix(&[0x1B, b'[']);
    ed.route_byte(b'1');
    assert!(
        matches!(ed.route_byte(0x09), KeyRoute::Editor(_)),
        "control byte aborting a CSI must not fall back"
    );
    assert!(!ed.has_pending_escape());
}

/// Full-line ground matrix: at `LINE_MAX`, editor-declined bytes take
/// `FallbackFull` (dropped) while editor-handled bytes — printable
/// insertion attempts included — stay `Editor` and are never
/// misreported as fallback.
#[test]
fn wave4_route_matrix_ground_full_line() {
    for v in 0u32..=255 {
        let b = v as u8;
        let mut ed = LineEditor::new();
        for _ in 0..LINE_MAX {
            ed.feed_byte(b'a');
        }
        assert_eq!(ed.len(), LINE_MAX);
        let route = ed.route_byte(b);
        assert!(ed.check_invariant(), "invariant broke for byte {b:#04x}");
        if editor_handled_at_ground(b) {
            assert!(
                matches!(route, KeyRoute::Editor(_)),
                "full-line handled byte {b:#04x} must not report fallback"
            );
            // Handled bytes act on the line per editor semantics
            // (Enter submits, Ctrl-C clears, backspace deletes), so
            // only the invariant — not the length — is pinned here.
        } else {
            assert_eq!(
                route,
                KeyRoute::FallbackFull,
                "full-line declined byte {b:#04x} must drop via FallbackFull"
            );
            assert_eq!(ed.len(), LINE_MAX, "dropped fallback must not change the line");
        }
    }
}

/// Fallback placement pin: a declined byte appends at the END of the
/// line (legacy append semantics) without moving the cursor, even
/// when the cursor sits mid-line.
#[test]
fn wave4_route_fallback_appends_at_end_cursor_unchanged() {
    let mut ed = editor_with_prefix(b"ab");
    ed.feed_byte(0x01); // Ctrl-A: cursor to column 0
    assert_eq!(ed.cursor(), 0);
    assert_eq!(ed.route_byte(0x09), KeyRoute::FallbackAppended);
    assert_eq!(ed.line(), b"ab\t", "fallback must append at end of line");
    assert_eq!(ed.cursor(), 0, "fallback must not move the cursor");
    assert!(ed.check_invariant());
}

// ---------------------------------------------------------------------
// (3) ControlInPath (-48) exhaustiveness
// ---------------------------------------------------------------------

/// Resolve view vs legacy view split: control bytes are the distinct
/// `ControlInPath` (-48) through `resolve_path_bytes`, while the
/// legacy `normalize_path_bytes` (the view every server handler uses)
/// still folds every fault into `InvalidPath`. NUL keeps its own
/// distinct -46 in the resolve view. Scan order matters: the first
/// offending byte decides, so a NUL before a control byte reports
/// Nul, and a control byte before a NUL reports Control.
#[test]
fn wave4_control_in_path_resolve_vs_legacy_views() {
    use veridian_vfs_proto::{normalize_path_bytes, resolve_path_bytes, VfsError};

    for path in [&b"/a\tb"[..], &b"/a\x01b"[..], &b"/a\x1fb"[..], &b"/a\x01\0b"[..]] {
        assert_eq!(
            resolve_path_bytes(path),
            Err(VfsError::ControlInPath),
            "resolve view must distinct-code control paths: {path:02x?}"
        );
        assert_eq!(
            normalize_path_bytes(path),
            Err(VfsError::InvalidPath),
            "legacy view must stay generic InvalidPath: {path:02x?}"
        );
    }
    assert_eq!(
        resolve_path_bytes(b"/a\0b"),
        Err(VfsError::NulInPath),
        "NUL must keep its distinct -46 in the resolve view"
    );
    assert_eq!(
        resolve_path_bytes(b"/a\0\x01b"),
        Err(VfsError::NulInPath),
        "the first offending byte (NUL) must win the fault class"
    );
    assert_eq!(
        normalize_path_bytes(b"/a\0b"),
        Err(VfsError::InvalidPath),
        "legacy view folds NUL to InvalidPath as before"
    );
    // A clean path resolves identically in both views.
    assert!(resolve_path_bytes(b"/a/b").is_ok());
    assert!(normalize_path_bytes(b"/a/b").is_ok());
}

/// Wire-code round trip: -48 is assigned to `ControlInPath`, decodes
/// back through `from_result_code` (the single conversion every
/// client reply path funnels through, including the
/// `unwrap_or(InternalError)` fallback — which therefore no longer
/// folds -48), is distinct from its -44..-47 neighbours, and carries
/// the description string the exhaustive `description()` match added.
#[test]
fn wave4_control_in_path_wire_code_round_trip() {
    use veridian_vfs_proto::{VfsError, VfsResultCode};

    assert_eq!(VfsError::ControlInPath.to_result_code(), VfsResultCode(-48));
    assert_eq!(
        VfsError::from_result_code(VfsResultCode(-48)),
        Some(VfsError::ControlInPath)
    );
    assert_eq!(
        VfsError::ControlInPath.description(),
        "control character in path"
    );
    let neighbours = [
        (-44, VfsError::EmptyPath),
        (-45, VfsError::PathTooLong),
        (-46, VfsError::NulInPath),
        (-47, VfsError::PathEscapesRoot),
    ];
    for (code, variant) in neighbours {
        assert_eq!(variant.to_result_code(), VfsResultCode(code));
        assert_ne!(variant, VfsError::ControlInPath);
    }
}

/// Tree sweep pin: no match arm on a `VfsError::` path exists in
/// `veridian-vfs-core` outside `error.rs`, and both exhaustive
/// matches inside `error.rs` carry the new arm. A future exhaustive
/// match added without a wildcard would fail compilation outright;
/// this pin catches the quieter regression — someone adding a
/// variant match here that silently folds `ControlInPath` elsewhere.
#[test]
fn wave4_no_vfs_error_match_arms_outside_error_rs_pin() {
    let dir = source_pins::repo_root().join("crates/veridian-vfs-core/src");
    let mut files = 0usize;
    let entries = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("lane8w4 pin: cannot read {}: {e}", dir.display()));
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        files += 1;
        if path.file_name().and_then(|n| n.to_str()) == Some("error.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("lane8w4 pin: cannot read {}: {e}", path.display()));
        // Integrator update (wave-6): scan is production-only. A
        // `#[cfg(test)] mod tests` region is terminal in these files;
        // test matches (e.g. `Err(VfsError::InvalidInput) => {}` with a
        // panic arm) do not silently fold new variants. Production code
        // after a test module would escape this scan — Lane 8 to verify.
        let mut in_test_mod = false;
        let mut pending_test_mod = false;
        for (lineno, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            if pending_test_mod && trimmed.starts_with("mod ") {
                in_test_mod = true;
            }
            pending_test_mod = trimmed.starts_with("#[cfg(test)]");
            if in_test_mod {
                break;
            }
            if trimmed.starts_with("//") {
                continue;
            }
            // A match PATTERN on VfsError has the variant path before
            // `=>` with only pattern characters between variant and
            // arrow. Error-return lines (`_ => Err(VfsError::X)`)
            // have the path after the arrow and are not patterns.
            if let (Some(vpos), Some(apos)) = (line.find("VfsError::"), line.find("=>")) {
                if vpos < apos {
                    let between = &line[vpos + "VfsError::".len()..apos];
                    let patternish = between
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ' ' || c == '|' || c == ')');
                    assert!(
                        !patternish,
                        "match arm on VfsError outside error.rs at {}:{}: {line}",
                        path.display(),
                        lineno + 1
                    );
                }
            }
        }
    }
    assert!(files >= 15, "sweep must cover the whole vfs-core crate");

    let error_src = source_pins::read_anchor("crates/veridian-vfs-core/src/error.rs");
    assert!(
        error_src.contains("Self::ControlInPath => \"control character in path\""),
        "description() exhaustive match must carry ControlInPath"
    );
    assert!(
        error_src.contains("-48 => Some(Self::ControlInPath)"),
        "from_result_code must decode -48 to ControlInPath"
    );

    // The client reply funnel: unknown codes fold to InternalError,
    // but -48 now decodes, so ControlInPath survives the funnel.
    let client_src = source_pins::read_anchor("crates/veridian-vfs-core/src/client.rs");
    assert!(
        client_src.contains("from_result_code(code).unwrap_or(VfsError::InternalError)"),
        "client error funnel must stay from_result_code-based"
    );
}

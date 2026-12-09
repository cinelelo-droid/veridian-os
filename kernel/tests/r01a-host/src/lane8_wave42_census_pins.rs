//! Lane 8 Wave-42 census pins (base 019465fad): measured
//! truth in init/src/main.rs. Each narrow census needle
//! stands once at base, matching the expected tuple
//! (1, 1, 1, 1): one definition each for
//! SHELL_VFS_TRAILER_BUF_BYTES, SHELL_VFS_TRAILER_MAX_FRAMES
//! and SHELL_VFS_DATA_BUF_BYTES; one grant-arm
//! cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT); one
//! decode_data call in shell_vfs_try_recv; one data_len,
//! shorthand field in the try_recv Decoded construction.
//! Broader naming counts differ and are pinned too so the
//! split is explicit: the three const names recur at use
//! sites (5, 2, 3 file-wide), CPTR_VFS_ENDPOINT is named
//! five times file-wide (two in the grant arm), and
//! data_len is named four times in the try_recv window
//! (init, comment, masked assignment, construction) and
//! nine times file-wide. Test-only: QEMU absent.

use crate::source_pins;

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = src[start..]
        .find(end_anchor)
        .unwrap_or_else(|| panic!("window end anchor"))
        + start;
    &src[start..end]
}

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor must exist"))
}

// ---------------------------------------------------------------------
// (1) Shell VFS staging const definitions. Each const
// stands once in main; the names recur at the static
// buffers and the trailer caps (5, 2, 3 namings), pinned
// so a new use site is a visible census change.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_census_shell_vfs_const_definition_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    assert_eq!(count(&main, "const SHELL_VFS_TRAILER_BUF_BYTES"), 1, "SHELL_VFS_TRAILER_BUF_BYTES definition census in main");
    assert_eq!(count(&main, "const SHELL_VFS_TRAILER_MAX_FRAMES"), 1, "SHELL_VFS_TRAILER_MAX_FRAMES definition census in main");
    assert_eq!(count(&main, "const SHELL_VFS_DATA_BUF_BYTES"), 1, "SHELL_VFS_DATA_BUF_BYTES definition census in main");
    assert_eq!(count(&main, "const SHELL_VFS_TRAILER_BUF_BYTES: usize ="), 1, "trailer bytes definition shape census");
    assert_eq!(count(&main, "const SHELL_VFS_TRAILER_MAX_FRAMES: usize = SHELL_VFS_TRAILER_BUF_BYTES"), 1, "trailer frames derives from trailer bytes census");
    assert_eq!(count(&main, "const SHELL_VFS_DATA_BUF_BYTES: usize = veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN;"), 1, "data buf derives from WIRE_DATA_MAX_LEN census");
    assert_eq!(count(&main, "SHELL_VFS_TRAILER_BUF_BYTES"), 5, "SHELL_VFS_TRAILER_BUF_BYTES naming census in main (definition plus uses)");
    assert_eq!(count(&main, "SHELL_VFS_TRAILER_MAX_FRAMES"), 2, "SHELL_VFS_TRAILER_MAX_FRAMES naming census in main (definition plus cap check)");
    assert_eq!(count(&main, "SHELL_VFS_DATA_BUF_BYTES"), 8, "SHELL_VFS_DATA_BUF_BYTES naming census in main (definition plus static buffer plus wave43 cat arm)");
}

// ---------------------------------------------------------------------
// (2) Grant-arm partial-cleanup revoke. The GrantShellCap
// arm mints the endpoint slot, then revokes it once when
// the reply mint fails after the endpoint grant landed.
// The qualified revoke stands once file-wide; the bare
// spelling never appears.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_census_cnode_revoke_vfs_endpoint_grant_arm_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let grant = window(&main, "Step::GrantShellCap => {", "Step::MarkReady");
    assert_eq!(count(&grant, "cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT)"), 1, "grant-arm VFS endpoint revoke census");
    assert_eq!(count(&grant, "cnode_revoke"), 1, "grant-arm revoke census");
    assert_eq!(count(&grant, "CPTR_VFS_ENDPOINT"), 2, "grant-arm endpoint naming census (mint plus revoke)");
    assert_eq!(count(&main, "cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT)"), 1, "qualified VFS endpoint revoke census file-wide in main");
    assert_eq!(count(&main, "cnode_revoke(CPTR_VFS_ENDPOINT)"), 0, "bare VFS endpoint revoke census file-wide in main");
    assert_eq!(count(&main, "CPTR_VFS_ENDPOINT"), 4, "CPTR_VFS_ENDPOINT naming census file-wide in main (wave46: request retype + spawn mint source + grant mint source + partial-cleanup revoke; serve recvs moved to the server-local slot)");
    assert!(idx(&grant, "CPTR_VFS_ENDPOINT") < idx(&grant, "cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT)"), "order: endpoint mint before partial-cleanup revoke");
}

// ---------------------------------------------------------------------
// (3) Read-trailer decode. Exactly one decode_data call
// stands in main, inside shell_vfs_try_recv, turning the
// drained trailer into the bounded data buffer. The masked
// assignment runs only after the data_len init.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_census_decode_data_try_recv_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let try_recv = window(&main, "fn shell_vfs_try_recv() -> ShellVfsRecvOutcome {", "fn shell_shmem_push(q_ptr");
    assert_eq!(count(&try_recv, "decode_data("), 1, "decode_data call census in try_recv window");
    assert_eq!(count(&try_recv, "veridian_vfs_proto::wire_transport::decode_data("), 1, "qualified decode_data call census in try_recv window");
    assert_eq!(count(&try_recv, "decode_data"), 1, "decode_data naming census in try_recv window");
    assert_eq!(count(&main, "decode_data("), 1, "decode_data call census file-wide in main");
    assert_eq!(count(&main, "decode_data"), 1, "decode_data naming census file-wide in main");
    assert!(idx(&try_recv, "let mut data_len") < idx(&try_recv, "decode_data("), "order: data_len init before trailer decode");
    assert!(idx(&try_recv, "decode_data(") < idx(&try_recv, "data_len,"), "order: trailer decode before Decoded construction");
}

// ---------------------------------------------------------------------
// (4) Decoded construction data_len. The try_recv tail
// builds the outcome once, carrying the shorthand data_len
// field once. File-wide the qualified construction shape
// stands twice (construction plus the dispatch pattern)
// and Decoded { stands three times (enum definition,
// construction, pattern); data_len is named four times
// in the window and nine times in main.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_census_data_len_decoded_construction_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let try_recv = window(&main, "fn shell_vfs_try_recv() -> ShellVfsRecvOutcome {", "fn shell_shmem_push(q_ptr");
    assert_eq!(count(&try_recv, "ShellVfsRecvOutcome::Decoded {"), 1, "Decoded construction census in try_recv window");
    assert_eq!(count(&try_recv, "Decoded {"), 1, "Decoded opening census in try_recv window");
    assert_eq!(count(&try_recv, "data_len,"), 1, "data_len construction field census in try_recv window");
    assert_eq!(count(&try_recv, "let mut data_len"), 1, "data_len init census in try_recv window");
    assert_eq!(count(&try_recv, "data_len"), 4, "data_len naming census in try_recv window (init, comment, assignment, construction)");
    assert_eq!(count(&main, "ShellVfsRecvOutcome::Decoded {"), 4, "qualified Decoded census file-wide in main (construction plus ls/cat-Open/cat-Read patterns, wave43)");
    assert_eq!(count(&main, "Decoded {"), 5, "Decoded opening census file-wide in main (definition, construction, ls/cat-Open/cat-Read patterns, wave43)");
    assert_eq!(count(&main, "data_len,"), 2, "data_len shorthand field census file-wide in main (construction plus cat Read pattern, wave43)");
    assert_eq!(count(&main, "data_len: usize"), 1, "data_len enum field census file-wide in main");
    assert_eq!(count(&main, "data_len"), 15, "data_len naming census file-wide in main (wave43 cat arm)");
    assert_eq!(count(&main, "ShellVfsRecvOutcome::Decoded {\n        result_code: dec.result,"), 1, "try_recv construction shape census file-wide in main");
}

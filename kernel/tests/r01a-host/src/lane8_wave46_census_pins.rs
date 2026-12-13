//! Lane 8 Wave-46 census pins (base e9891baf3): PRE-F1 baseline
//! truth in init/src/vfs_boot.rs and the init/src/main.rs serve
//! path. The VFS slot definitions stand x1 each in vfs_boot
//! (TCB 2100, endpoint 2101, reply endpoint 2102); slot 2103 and
//! the name CPTR_VFS_SERVER_CSPACE_ROOT are absent from both
//! files. In the vfs_server_serve_one window the server
//! receives twice on the request endpoint (first frame plus
//! continuation frames) and sends twice on the reply endpoint
//! (reply frames plus the Read trailer). In the
//! boot_vfs_server window there is no retype_cnode_into call
//! site today. These baselines flip when F1 lands (see the
//! per-test notes). Test-only: QEMU absent, TESTED only.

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

const TCB_DEF: &str = "pub const CPTR_VFS_TCB: u64 = 2100;";
const ENDPOINT_DEF: &str = "pub const CPTR_VFS_ENDPOINT: u64 = 2101;";
const REPLY_DEF: &str = "pub const CPTR_VFS_REPLY_ENDPOINT: u64 = 2102;";
const SERVER_CSPACE_ROOT: &str = "CPTR_VFS_SERVER_CSPACE_ROOT";
const SERVE_ONE: &str = "fn vfs_server_serve_one()";
const THREAD_ENTRY: &str = "extern \"C\" fn vfs_server_thread_entry";
const BOOT_VFS: &str = "fn boot_vfs_server()";
const SENDER_LOOP: &str = "fn sender_loop(endpoint_cptr: u64) -> !";
const RECV_FIRST: &str =
    "if recv_word(vfs_boot::VFS_SERVER_RECV_SLOT, &mut out) == u64::MAX || out.length != 8 {";
const RECV_NEXT: &str =
    "if recv_word(vfs_boot::VFS_SERVER_RECV_SLOT, &mut next) == u64::MAX || next.length != 8 {";
const SEND_REPLY: &str =
    "if send_words(vfs_boot::VFS_SERVER_SEND_SLOT, dec.request_id, &words) == u64::MAX {";
const SEND_TRAILER: &str = concat!(
    "if send_words(vfs_boot::VFS_SERVER_SEND_SLOT, dec.request_id, &words)\n",
    "                    == u64::MAX"
);

// ---------------------------------------------------------------------
// (1) VFS slot definitions in vfs_boot.rs, x1 each at
// 2100/2101/2102; 2103 and CPTR_VFS_SERVER_CSPACE_ROOT absent
// from both vfs_boot.rs and main.rs. FLIP on F1: every x0
// line for 2103 / CPTR_VFS_SERVER_CSPACE_ROOT in both files
// (a new server-cspace root definition at 2103 makes them 1+),
// and the x0 definition lines in main.rs if F1 defines any
// of these slots there instead.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_census_vfs_slot_definitions_pin() {
    let vfs_boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let main = source_pins::read_anchor("init/src/main.rs");
    assert_eq!(count(&vfs_boot, TCB_DEF), 1, "CPTR_VFS_TCB 2100 definition census in vfs_boot");
    assert_eq!(count(&vfs_boot, ENDPOINT_DEF), 1, "CPTR_VFS_ENDPOINT 2101 definition census in vfs_boot");
    assert_eq!(count(&vfs_boot, REPLY_DEF), 1, "CPTR_VFS_REPLY_ENDPOINT 2102 definition census in vfs_boot");
    assert_eq!(count(&main, TCB_DEF), 0, "CPTR_VFS_TCB 2100 definition census in main");
    assert_eq!(count(&main, ENDPOINT_DEF), 0, "CPTR_VFS_ENDPOINT 2101 definition census in main");
    assert_eq!(count(&main, REPLY_DEF), 0, "CPTR_VFS_REPLY_ENDPOINT 2102 definition census in main");
    assert_eq!(count(&vfs_boot, "2103"), 1, "slot 2103 definition census in vfs_boot (F1)");
    assert_eq!(count(&main, "2103"), 0, "slot 2103 census in main");
    assert_eq!(count(&vfs_boot, SERVER_CSPACE_ROOT), 3, "CPTR_VFS_SERVER_CSPACE_ROOT census in vfs_boot (F1 def + docs)");
    assert_eq!(count(&main, SERVER_CSPACE_ROOT), 4, "CPTR_VFS_SERVER_CSPACE_ROOT census in main (F1 root retype, 2 mints, configure)");
}

// ---------------------------------------------------------------------
// (2) Serve-path census in the vfs_server_serve_one window:
// recv_word on the request endpoint x2 (first frame plus
// continuation), send_words on the reply endpoint x2 (reply
// frames plus Read trailer); no other recv_word/send_words
// in the window, and the window holds the file-wide total.
// FLIP on F1: the qualified recv/send counts and the exact
// RECV_FIRST/RECV_NEXT/SEND_REPLY/SEND_TRAILER shapes if F1
// rewires the serve loop onto a server cspace (new target
// slot/name, or cspace-root-mediated calls).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_census_serve_one_recv_send_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let serve = window(&main, SERVE_ONE, THREAD_ENTRY);
    assert_eq!(count(&serve, SERVE_ONE), 1, "vfs_server_serve_one definition census in serve window");
    assert_eq!(count(&main, SERVE_ONE), 1, "vfs_server_serve_one definition census file-wide in main");
    assert_eq!(count(&serve, "recv_word(vfs_boot::VFS_SERVER_RECV_SLOT"), 2, "serve recv_word on VFS_SERVER_RECV_SLOT census (F1)");
    assert_eq!(count(&serve, "recv_word("), 2, "serve recv_word call census (both on the request endpoint)");
    assert_eq!(count(&serve, RECV_FIRST), 1, "serve first-frame recv census");
    assert_eq!(count(&serve, RECV_NEXT), 1, "serve continuation-frame recv census");
    assert_eq!(count(&serve, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT"), 2, "serve send_words on VFS_SERVER_SEND_SLOT census (F1)");
    assert_eq!(count(&serve, "send_words("), 2, "serve send_words call census (both on the reply endpoint)");
    assert_eq!(count(&serve, SEND_REPLY), 1, "serve reply-frames send census");
    assert_eq!(count(&serve, SEND_TRAILER), 1, "serve Read-trailer send census");
    assert_eq!(count(&main, "recv_word(vfs_boot::VFS_SERVER_RECV_SLOT"), 2, "recv on VFS_SERVER_RECV_SLOT census file-wide in main (F1)");
    assert_eq!(count(&main, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT"), 2, "send on VFS_SERVER_SEND_SLOT census file-wide in main (F1)");
    assert!(idx(&serve, RECV_FIRST) < idx(&serve, RECV_NEXT), "order: first-frame recv before continuation recv");
    assert!(idx(&serve, RECV_NEXT) < idx(&serve, SEND_REPLY), "order: continuation recv before reply send");
    assert!(idx(&serve, SEND_REPLY) < idx(&serve, SEND_TRAILER), "order: reply send before Read-trailer send");
}

// ---------------------------------------------------------------------
// (3) boot_vfs_server window: no retype_cnode_into call site
// (the boot plan retypes endpoint/TCB and mints shell caps,
// it does not retype a cnode into a server cspace). The
// file-wide main census of 6 keeps the zero honest: the
// needle is live elsewhere in the file. FLIP on F1: the
// boot-window x0 lines (and the file-wide 6) when F1 adds
// the server-cspace retype inside boot_vfs_server.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave46_census_boot_retype_cnode_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let boot = window(&main, BOOT_VFS, SENDER_LOOP);
    assert_eq!(count(&boot, BOOT_VFS), 1, "boot_vfs_server definition census in boot window");
    assert_eq!(count(&main, BOOT_VFS), 1, "boot_vfs_server definition census file-wide in main");
    assert_eq!(count(&boot, "retype_cnode_into"), 1, "boot-window retype_cnode_into naming census (F1 server root)");
    assert_eq!(count(&boot, "retype_cnode_into("), 1, "boot-window retype_cnode_into call-site census (F1 server root)");
    // 10 sites: init-image, test-registry, echo x2, F1 server
    // root, AI root + KB root (wave47 lane7 dedicated roots),
    // shmem, console, shell.
    assert_eq!(count(&main, "retype_cnode_into"), 10, "retype_cnode_into naming census file-wide in main (F1 + wave47 init-image/AI/KB roots)");
    assert_eq!(count(&main, "retype_cnode_into("), 10, "retype_cnode_into call-site census file-wide in main (F1 + wave47 init-image/AI/KB roots)");
}

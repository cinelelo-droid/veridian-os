//! Lane 8 Wave-47 F1-hold pins (base b7e0cbf0c, wave46 F1
//! landed): PRE-write-door baseline for the serve path. The
//! F1 shape stands today and must not move when the parallel
//! Write-data leg lands at `vfs_server_serve_one`'s
//! `serve_wire_request` call: dedicated server cspace root at
//! init slot 2103, retyped at radix 6; the two attenuated
//! server locals minted into it (request parent READ-only at
//! local 1, reply parent WRITE-only at local 2, badge 0)
//! before the server task is configured with that root as its
//! cspace; serve receives/sends on the bare locals 1/2 only.
//! The write-data baseline: serve_one passes `None` for
//! `write_data` (frame-only shape; a data-carrying Write is
//! refused by `serve_wire_request` before dispatch), with
//! zero-length non-Read staging. FLIP on the Write leg: test
//! (4)'s `None` call shape, the `&dec,Some(` zero, the
//! `no_data` zero-length staging line, and the doc wording —
//! the leg supplies `Some(..)` write data there instead.
//! Tests (1)-(3) pin F1 and flip only if F1 itself moves.
//! Test-only: QEMU absent, TESTED only, never BOOTED.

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

fn idx_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor must exist after offset"))
        + from
}

fn flat(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

const ROOT_DEF: &str = "pub const CPTR_VFS_SERVER_CSPACE_ROOT: u64 = 2103;";
const RECV_DEF: &str = "pub const VFS_SERVER_RECV_SLOT: u64 = 1;";
const SEND_DEF: &str = "pub const VFS_SERVER_SEND_SLOT: u64 = 2;";
const ROOT_NAME: &str = "CPTR_VFS_SERVER_CSPACE_ROOT";
const SERVE_ONE: &str = "fn vfs_server_serve_one() {";
const THREAD_ENTRY: &str = "extern \"C\" fn vfs_server_thread_entry";
const SPAWN_ARM: &str = "Step::SpawnTask =>";
const GRANT_ARM: &str = "Step::GrantShellCap =>";

const RETYPE_ROOT_FLAT: &str =
    "retype_cnode_into(vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,6,)!=u64::MAX";
const MINT_RECV_FLAT: &str = "cnode_mint(vfs_boot::CPTR_VFS_ENDPOINT,vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,vfs_boot::VFS_SERVER_RECV_SLOT,CAP_RIGHT_READ,0,)!=u64::MAX";
const MINT_SEND_FLAT: &str = "cnode_mint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT,vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,vfs_boot::VFS_SERVER_SEND_SLOT,CAP_RIGHT_WRITE,0,)!=u64::MAX";
const CONFIGURE_FLAT: &str = "tcb_configure(vfs_boot::CPTR_VFS_TCB,vfs_server_thread_entryas*const()asu64,0,0,vfs_boot::CPTR_VFS_SERVER_CSPACE_ROOT,)!=u64::MAX";
const SERVE_NONE_FLAT: &str = "serve_wire_request(srv,&dec,None,data_out,reply_buf,)";

// ---------------------------------------------------------------------
// (1) Dedicated server root: init slot 2103 in vfs_boot (x1;
// name x3 there, x4 in main, literal 2103 x0 in main), retyped
// as a CNode at radix 6 by the spawn step (flat call x1 in the
// SpawnTask arm and file-wide). FLIP only if F1's root slot,
// name census, or radix moves.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave47_f1_hold_server_root_2103_radix6_pin() {
    let vfs_boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let main = source_pins::read_anchor("init/src/main.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");

    assert_eq!(count(&vfs_boot, ROOT_DEF), 1, "CPTR_VFS_SERVER_CSPACE_ROOT 2103 definition census in vfs_boot (F1 hold)");
    assert_eq!(count(&main, ROOT_DEF), 0, "server root definition census in main (F1 hold)");
    assert_eq!(count(&vfs_boot, "2103"), 1, "literal 2103 census in vfs_boot (F1 hold)");
    assert_eq!(count(&main, "2103"), 0, "literal 2103 census in main (F1 hold)");
    assert_eq!(count(&vfs_boot, ROOT_NAME), 3, "CPTR_VFS_SERVER_CSPACE_ROOT census in vfs_boot (F1 hold)");
    assert_eq!(count(&main, ROOT_NAME), 4, "CPTR_VFS_SERVER_CSPACE_ROOT census in main (F1 hold: root retype, 2 mints, configure)");
    assert!(
        vfs_boot.contains("Retyped as a CNode by the spawn step")
            && vfs_boot.contains("at radix 6 (64 slots")
            && vfs_boot.contains("kernel-bounded [4..12] range"),
        "server root doc: spawn-step retype at radix 6, kernel-bounded [4..12] (F1 hold)"
    );

    // Retype door: second arg is radix_bits; spawn passes literal 6.
    assert_eq!(
        count(&runtime, "pub(crate) fn retype_cnode_into(dest_cptr: u64, radix_bits: u64) -> u64 {"),
        1,
        "retype_cnode_into(dest, radix_bits) helper census in runtime (F1 hold)"
    );
    let spawn = window(&main, SPAWN_ARM, GRANT_ARM);
    let flat_spawn = flat(&spawn);
    let flat_main = flat(&main);
    assert_eq!(count(&flat_spawn, RETYPE_ROOT_FLAT), 1, "spawn-arm server-root retype at radix 6 census (F1 hold)");
    assert_eq!(count(&flat_main, RETYPE_ROOT_FLAT), 1, "server-root retype at radix 6 census file-wide in main (F1 hold)");
    assert_eq!(count(&spawn, ROOT_NAME), 4, "server root name census in SpawnTask arm (F1 hold)");

    // Derivation: radix 6 = 64 slots; 2103 past the 2100..=2102
    // block inside the radix-12 init root (4096 slots).
    assert_eq!(1u64 << 6, 64, "radix 6 server root holds 64 slots (F1 hold)");
    assert!(2103 > 2102 && 2103 < (1u64 << 12), "2103 next-free after block, inside radix-12 init root (F1 hold)");
}

// ---------------------------------------------------------------------
// (2) Mints before configure: in the SpawnTask arm the reply
// parent retype and the server-root retype precede the two
// attenuated mints (2101 READ-only -> local 1, 2102 WRITE-only
// -> local 2, badge 0), which precede tcb_configure with the
// server root as cspace_root (vspace arg stays 0) and tcb_start.
// FLIP only if the spawn order or mint tuples move.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave47_f1_hold_mints_before_configure_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");
    let spawn = window(&main, SPAWN_ARM, GRANT_ARM);
    let flat_spawn = flat(&spawn);
    let flat_main = flat(&main);

    assert_eq!(count(&spawn, SPAWN_ARM), 1, "SpawnTask arm census in spawn window (F1 hold)");
    assert_eq!(count(&spawn, "retype_cnode_into("), 1, "spawn-arm retype_cnode_into call census (F1 hold)");
    assert_eq!(count(&spawn, "cnode_mint("), 2, "spawn-arm cnode_mint call census: exactly the two server locals (F1 hold)");
    assert_eq!(count(&spawn, "tcb_configure("), 1, "spawn-arm tcb_configure call census (F1 hold)");
    assert_eq!(count(&spawn, "tcb_start("), 1, "spawn-arm tcb_start call census (F1 hold)");
    assert_eq!(count(&spawn, "CAP_RIGHT_READ"), 1, "spawn-arm CAP_RIGHT_READ census: recv-local mint only (F1 hold)");
    assert_eq!(count(&spawn, "CAP_RIGHT_WRITE"), 1, "spawn-arm CAP_RIGHT_WRITE census: send-local mint only (F1 hold)");

    for (needle, label) in [
        (RETYPE_ROOT_FLAT, "root retype at radix 6"),
        (MINT_RECV_FLAT, "recv-local mint READ-only badge 0"),
        (MINT_SEND_FLAT, "send-local mint WRITE-only badge 0"),
        (CONFIGURE_FLAT, "tcb_configure entry,0,0,server-root"),
    ] {
        assert_eq!(count(&flat_spawn, needle), 1, "spawn-arm flat census: {label} (F1 hold)");
        assert_eq!(count(&flat_main, needle), 1, "flat census file-wide in main: {label} (F1 hold)");
    }

    // Load-bearing order: retypes, then mints, then configure, then start.
    let reply_retype = idx(&spawn, "retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)");
    let root_retype = idx(&spawn, "retype_cnode_into(");
    let mint_recv = idx(&spawn, "cnode_mint(");
    let mint_send = idx_after(&spawn, mint_recv + 1, "cnode_mint(");
    let configure = idx(&spawn, "tcb_configure(");
    let start = idx(&spawn, "tcb_start(");
    assert!(reply_retype < root_retype, "order: reply parent retype before server-root retype (F1 hold)");
    assert!(root_retype < mint_recv, "order: server-root retype before first mint (F1 hold)");
    assert!(mint_recv < mint_send, "order: recv-local mint before send-local mint (F1 hold)");
    assert!(mint_send < configure, "order: both mints before tcb_configure (F1 hold)");
    assert!(configure < start, "order: tcb_configure before tcb_start (F1 hold)");

    // Configure semantics: 5th arg is cspace_root_cptr, 4th is
    // vspace_root (kept 0 in the flat tuple above).
    let configure_fn = window(&runtime, "pub(crate) fn tcb_configure(", "pub(crate) fn tcb_configure_with_args(");
    assert_eq!(count(&configure_fn, "vspace_root: u64,"), 1, "tcb_configure vspace_root param census in runtime (F1 hold)");
    assert_eq!(count(&configure_fn, "cspace_root_cptr: u64,"), 1, "tcb_configure cspace_root_cptr param census in runtime (F1 hold)");
    assert!(
        idx(&configure_fn, "vspace_root: u64,") < idx(&configure_fn, "cspace_root_cptr: u64,"),
        "tcb_configure arg order: vspace_root before cspace_root_cptr (F1 hold)"
    );
}

// ---------------------------------------------------------------------
// (3) Serve locals 1/2: VFS_SERVER_RECV_SLOT=1 and
// VFS_SERVER_SEND_SLOT=2 defined once in vfs_boot; the
// serve_one window receives x2 and sends x2 on the bare
// locals only (no parent slots, no root name, no 210x
// literal), holding the file-wide qualified totals. FLIP only
// if the local numbering or serve targets move.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave47_f1_hold_serve_locals_1_2_pin() {
    let vfs_boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let main = source_pins::read_anchor("init/src/main.rs");
    let serve = window(&main, SERVE_ONE, THREAD_ENTRY);

    assert_eq!(count(&vfs_boot, RECV_DEF), 1, "VFS_SERVER_RECV_SLOT=1 definition census in vfs_boot (F1 hold)");
    assert_eq!(count(&vfs_boot, SEND_DEF), 1, "VFS_SERVER_SEND_SLOT=2 definition census in vfs_boot (F1 hold)");
    assert_eq!(count(&main, RECV_DEF), 0, "VFS_SERVER_RECV_SLOT=1 definition census in main (F1 hold)");
    assert_eq!(count(&main, SEND_DEF), 0, "VFS_SERVER_SEND_SLOT=2 definition census in main (F1 hold)");

    assert_eq!(count(&serve, SERVE_ONE), 1, "vfs_server_serve_one definition census in serve window (F1 hold)");
    assert_eq!(count(&serve, "recv_word(vfs_boot::VFS_SERVER_RECV_SLOT"), 2, "serve recv on local 1 census (F1 hold)");
    assert_eq!(count(&serve, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT"), 2, "serve send on local 2 census (F1 hold)");
    assert_eq!(count(&serve, "recv_word("), 2, "serve recv_word call census: both on local 1 (F1 hold)");
    assert_eq!(count(&serve, "send_words("), 2, "serve send_words call census: both on local 2 (F1 hold)");
    assert_eq!(count(&main, "recv_word(vfs_boot::VFS_SERVER_RECV_SLOT"), 2, "recv on local 1 census file-wide in main (F1 hold)");
    assert_eq!(count(&main, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT"), 2, "send on local 2 census file-wide in main (F1 hold)");

    // Parents and root are unreachable names from serve.
    assert_eq!(count(&serve, ROOT_NAME), 0, "server root name census in serve window (F1 hold)");
    assert_eq!(count(&serve, "CPTR_VFS_ENDPOINT"), 0, "request parent name census in serve window (F1 hold)");
    assert_eq!(count(&serve, "CPTR_VFS_REPLY_ENDPOINT"), 0, "reply parent name census in serve window (F1 hold)");
    assert_eq!(count(&serve, "2101"), 0, "literal 2101 census in serve window (F1 hold)");
    assert_eq!(count(&serve, "2102"), 0, "literal 2102 census in serve window (F1 hold)");

    assert!(
        idx(&serve, "recv_word(vfs_boot::VFS_SERVER_RECV_SLOT")
            < idx(&serve, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT"),
        "serve order: first recv on local 1 before first send on local 2 (F1 hold)"
    );

    // Derivation: locals 1/2 distinct, nonzero, inside radix 6.
    assert!(1u64 < 2u64 && 1u64 != 0 && 2u64 != 0, "locals 1/2 distinct nonzero, recv first (F1 hold)");
    assert!(2u64 < (1u64 << 6), "largest local 2 inside radix-6 server root (F1 hold)");
}

// ---------------------------------------------------------------------
// (4) PRE-WRITE-DOOR baseline: serve_one's single
// serve_wire_request call passes write_data=None (3rd arg),
// so a data-carrying Write is refused before dispatch;
// non-Read staging is zero-length (no_data). Line-window
// census: call x1 and None shape x1 in the serve window,
// holding the file-wide x1 in main. FLIP on the Write leg:
// SERVE_NONE_FLAT, the &dec,Some( zero, the no_data line,
// the VfsOpcode::Read-only staging selection, and the
// "no write data is supplied" doc — the leg passes Some(..).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave47_f1_hold_serve_wire_write_data_none_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let wire = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let serve = window(&main, SERVE_ONE, THREAD_ENTRY);
    let flat_serve = flat(&serve);
    let flat_main = flat(&main);

    // Door signature: write_data is the 3rd parameter, Option<&[u8]>.
    let sig = window(&wire, "pub fn serve_wire_request(", "pub fn serve_wire_request_bytes(");
    assert_eq!(count(&sig, "dec: &DecodedWireRequest<'_>,"), 1, "serve_wire_request dec param census (write-door baseline)");
    assert_eq!(count(&sig, "write_data: Option<&[u8]>,"), 1, "serve_wire_request write_data Option<&[u8]> param census (write-door baseline)");
    assert_eq!(count(&sig, "data_out: &mut [u8],"), 1, "serve_wire_request data_out param census (write-door baseline)");
    assert_eq!(count(&sig, "reply_out: &mut [u8],"), 1, "serve_wire_request reply_out param census (write-door baseline)");
    assert!(
        idx(&sig, "dec: &DecodedWireRequest<'_>,") < idx(&sig, "write_data: Option<&[u8]>,"),
        "serve_wire_request arg order: dec before write_data (write-door baseline)"
    );
    assert!(
        idx(&sig, "write_data: Option<&[u8]>,") < idx(&sig, "data_out: &mut [u8],"),
        "serve_wire_request arg order: write_data before data_out, so None sits in slot 3 (write-door baseline)"
    );

    // The single call site in main, inside the serve_one window.
    assert_eq!(count(&serve, "serve_wire_request("), 1, "serve-window serve_wire_request call census (write-door baseline)");
    assert_eq!(count(&main, "serve_wire_request("), 1, "serve_wire_request call census file-wide in main (write-door baseline)");
    assert_eq!(count(&flat_serve, SERVE_NONE_FLAT), 1, "serve-window call shape srv,&dec,None,data_out,reply_buf census (write-door baseline)");
    assert_eq!(count(&flat_main, SERVE_NONE_FLAT), 1, "call shape census file-wide in main (write-door baseline)");
    assert_eq!(count(&flat_serve, "&dec,Some("), 0, "serve-window Some write-data census: no Write leg yet (write-door baseline)");
    assert_eq!(count(&serve, "write_data"), 0, "write_data identifier census in serve window (write-door baseline)");

    // Staging half of the baseline: Read-only staging selection,
    // zero-length buffer for every other opcode.
    assert_eq!(count(&serve, "VfsOpcode::Read"), 1, "serve-window VfsOpcode::Read staging census (write-door baseline)");
    assert_eq!(count(&serve, "VfsOpcode::Write"), 0, "serve-window VfsOpcode::Write census: no Write staging yet (write-door baseline)");
    assert_eq!(count(&serve, "let mut no_data: [u8; 0] = [];"), 1, "serve-window zero-length no_data staging census (write-door baseline)");
    assert!(
        serve.contains("no write data is supplied"),
        "serve_one doc: frame-only shape, no write data supplied (write-door baseline)"
    );
}

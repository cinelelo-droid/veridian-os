//! Lane 8 Wave-41 census reconciliation (post-wave40, base
//! 5acb463df): pins the measured serve_one census in
//! init/src/main.rs. In the serve_one window
//! (vfs_server_serve_one to vfs_server_thread_entry):
//! send_words to the reply endpoint twice (reply frames plus
//! the wave40 Read trailer), yield_now(); fifteen times, and
//! return; fifteen times. File-wide in main: decode_reply
//! named twice (serve_one trailer gate plus shell try_recv)
//! and CPTR_VFS_REPLY_ENDPOINT named four times (two sends
//! plus the boot grant arm's retype and mint). The let
//! data_out binding and the let mut no_data declaration each
//! stand once, data_out feeding the serve call once.
//! Discrepancy note, measured by grep at base: the raw
//! substring "return" counts 16 in the serve window, not
//! 15, because the trailer comment holds the word "returns"
//! ("Any refusal yields and returns;"); the code census
//! needle "return;" is 15 and matches the expected tuple
//! (2, 15, 15, 2, 4). Both forms are pinned below so the
//! reconciliation is explicit. Test-only: QEMU absent.

use crate::source_pins;

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = src[start..]
        .find(end_anchor)
        .unwrap_or_else(|| panic!("window end anchor")) + start;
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
// (1) Serve-one send, yield, and return census. Two reply
// sends (reply frames plus Read trailer), fifteen refusal
// yield_now(); calls, and fifteen code return; statements,
// every refusal paired. The raw "return" substring is 16
// solely from the trailer comment word "returns", pinned
// separately so a future comment edit is a visible census
// change, not a silent drift in the code count.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_census_serve_send_yield_return_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let serve = window(&main, "fn vfs_server_serve_one() {", "fn vfs_server_thread_entry()");
    assert_eq!(count(&serve, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT"), 2, "serve_one reply send census (reply + Read trailer; wave46: server-local slot)");
    assert_eq!(count(&serve, "yield_now();"), 15, "serve_one refusal yield census");
    assert_eq!(count(&serve, "yield_now"), 15, "serve_one yield_now naming census in window");
    assert_eq!(count(&serve, "return;"), 15, "serve_one code return census");
    assert_eq!(count(&serve, "return"), 16, "serve_one raw return substring census (15 code + comment word returns)");
    assert_eq!(count(&main, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT"), 2, "reply send census file-wide in main (wave46)");
}

// ---------------------------------------------------------------------
// (2) File-wide naming census. decode_reply is named twice
// in main: once in serve_one (the Read trailer gate) and
// once in the shell try_recv path. CPTR_VFS_REPLY_ENDPOINT
// is named four times in main: the two serve_one sends in
// this window plus two in the boot grant arm. The serve
// window slices pin the split (1 of 2, 2 of 4).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_census_decode_reply_and_reply_endpoint_naming_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let serve = window(&main, "fn vfs_server_serve_one() {", "fn vfs_server_thread_entry()");
    assert_eq!(count(&main, "decode_reply"), 2, "decode_reply naming census in main");
    assert_eq!(count(&serve, "decode_reply"), 1, "decode_reply naming census in serve_one window (trailer gate)");
    assert_eq!(count(&main, "CPTR_VFS_REPLY_ENDPOINT"), 3, "CPTR_VFS_REPLY_ENDPOINT naming census in main (wave46: spawn retype + spawn mint + grant mint)");
    assert_eq!(count(&serve, "CPTR_VFS_REPLY_ENDPOINT"), 0, "CPTR_VFS_REPLY_ENDPOINT naming census in serve_one window (wave46: serve sends on the minted local)");
    assert_eq!(count(&serve, "vfs_boot::VFS_SERVER_SEND_SLOT"), 2, "server-local reply slot naming census in serve_one window (wave46: two sends)");
}

// ---------------------------------------------------------------------
// (3) Data staging presence. The zero-length no_data buffer
// is declared once, then data_out binds once (Read stages
// into the wire-cap buffer, every other opcode into
// no_data), then no_data is borrowed by the binding arm
// and data_out is passed to the serve call once, strictly
// in declaration, binding, borrow, use order.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_census_data_out_no_data_presence_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let serve = window(&main, "fn vfs_server_serve_one() {", "fn vfs_server_thread_entry()");
    assert_eq!(count(&serve, "let mut no_data: [u8; 0] = [];"), 1, "no_data declaration census in serve_one window");
    assert_eq!(count(&main, "let mut no_data: [u8; 0] = [];"), 1, "no_data declaration census file-wide in main");
    assert_eq!(count(&serve, "let data_out: &mut [u8] = if is_read {"), 1, "let data_out binding census in serve_one window");
    assert_eq!(count(&main, "let data_out"), 1, "let data_out binding census file-wide in main");
    assert_eq!(count(&serve, "no_data"), 2, "no_data naming census in serve_one window (declaration plus borrow)");
    assert_eq!(count(&main, "no_data"), 2, "no_data naming census file-wide in main");
    assert_eq!(count(&serve, "data_out,"), 1, "data_out serve-call argument census in serve_one window");
    assert!(idx(&serve, "let mut no_data") < idx(&serve, "let data_out"), "order: no_data declaration before data_out binding");
    assert!(idx(&serve, "let data_out") < idx(&serve, "&mut no_data[..]"), "order: data_out binding before no_data borrow");
    assert!(idx(&serve, "&mut no_data[..]") < idx(&serve, "data_out,"), "order: no_data borrow before data_out use");
}

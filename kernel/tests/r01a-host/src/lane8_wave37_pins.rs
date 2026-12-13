//! Lane 8 Wave-37 (fresh verification of base 6931e434b):
//! adversarial pins for five items. (1) Entry-loop census
//! recount: two request recvs, one dispatch, one reply send,
//! and ten refusal yields in the serve_one window; the entry
//! holds one delegation, one loop, one yield, zero returns.
//! (2) Frame-only contract: the serve call passes None for
//! data over a zero-length buffer, the Grant and MarkReady
//! SeamBlocked arm still censuses once in main, and the
//! guest transport present const stands false once and true
//! zero times. (3) Reply endpoint const census: one
//! definition at 2102 in vfs_boot, four namings in that file
//! (definition plus three doc links), one use in main.
//! (4) Serial suite recount: the python marker suite holds
//! 42 test definitions; the live run is recorded in the
//! verify doc. (5) Grant-path recount: the three wave37
//! grantpath37 test names each census once in lib.rs.
//! Test-only: no production code changed. QEMU absent:
//! TESTED only.

use crate::source_pins;

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor must exist after offset"))
        + from
}

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = find_after(src, start, end_anchor);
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
// (1) Entry-loop census recount. The serve window runs from
// vfs_server_serve_one to vfs_server_thread_entry: two
// request-endpoint recvs (first frame plus batch frames),
// one serve_wire_request dispatch, one reply-endpoint send,
// and ten refusal yields. The entry window runs from
// vfs_server_thread_entry to the Boot-section doc comment
// (wave47: setup_vfs_server_stack now sits between entry and
// boot_vfs_server; its two `return false` legs and doc
// "returns" are not entry returns): one loop, one serve_one
// delegation, one yield, zero returns, in that order.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave37_entry_loop_census_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let serve = window(&main, "fn vfs_server_serve_one()", "fn vfs_server_thread_entry()");
    assert_eq!(count(&serve, "recv_word(vfs_boot::VFS_SERVER_RECV_SLOT"), 2, "serve_one request recv census (wave46: server-local slot)");
    assert_eq!(count(&serve, "serve_wire_request("), 1, "serve_one dispatch census");
    assert_eq!(count(&serve, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT"), 2, "serve_one reply send census (wave40: + trailer send; wave46: server-local slot)");
    assert_eq!(count(&serve, "yield_now();"), 15, "serve_one refusal yield census (wave40: +5 trailer-leg)");
    assert_eq!(count(&serve, "addr_of_mut!(VFS_SERVER_RETAINED)"), 1, "serve_one retained read census");

    let entry = window(&main, "fn vfs_server_thread_entry()", "/// Boot-section VFS wiring");
    assert_eq!(count(&entry, "loop {"), 1, "entry loop census");
    assert_eq!(count(&entry, "vfs_server_serve_one()"), 1, "entry delegation census");
    assert_eq!(count(&entry, "yield_now();"), 1, "entry yield census");
    assert_eq!(count(&entry, "return"), 0, "entry never returns");
    assert!(idx(&entry, "loop {") < idx(&entry, "vfs_server_serve_one()"), "entry loop before delegation");
    assert!(idx(&entry, "vfs_server_serve_one()") < idx(&entry, "yield_now();"), "entry delegation before yield");
}

// ---------------------------------------------------------------------
// (2) Frame-only contract. Inside the serve call window the
// data argument is the literal None and the buffer argument
// is the zero-length no_data slice, declared once as an
// empty array. The seam arm covering GrantShellCap and
// MarkReady still censuses once in main with no second
// StepOutcome SeamBlocked form. The guest transport const
// is declared false once and true zero times in vfs_boot.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave37_frame_only_contract_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let serve = window(&main, "fn vfs_server_serve_one()", "fn vfs_server_thread_entry()");
    assert_eq!(count(&serve, "let mut no_data: [u8; 0] = [];"), 1, "zero-length data buffer declaration census");
    let call = window(&serve, "serve_wire_request(", "reply_buf,");
    assert_eq!(count(&call, "None,"), 1, "None data argument census in serve call");
    assert_eq!(count(&call, "data_out,"), 1, "data_out staging census in serve call (wave40: Read staged, others zero-length)");
    assert!(idx(&call, "None,") < idx(&call, "data_out,"), "None data before staging argument");
    let call_start = idx(&serve, "serve_wire_request(");
    let reply_arg = find_after(&serve, call_start, "reply_buf,");
    assert!(call_start + idx(&call, "data_out,") < reply_arg, "staging argument before reply buffer argument");

    assert_eq!(count(&main, "Step::GrantShellCap | Step::MarkReady => StepOutcome::SeamBlocked"), 0, "seam arm census in main (wave39: grant landed)");
    assert_eq!(count(&main, "StepOutcome::SeamBlocked"), 1, "SeamBlocked outcome census in main");

    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    assert_eq!(count(&boot, "pub const GUEST_TRANSPORT_PRESENT: bool = false;"), 0, "guest transport false declaration census (wave39: flipped)");
    assert_eq!(count(&boot, "pub const GUEST_TRANSPORT_PRESENT: bool = true;"), 1, "guest transport true declaration census (wave39: grant landed)");
    assert_eq!(count(&boot, "GUEST_TRANSPORT_PRESENT"), 3, "guest transport naming census (doc, declaration, route use)");
}

// ---------------------------------------------------------------------
// (3) Reply endpoint const census. The const is defined
// once at literal 2102 in vfs_boot.rs and named four times
// in that file (three doc links plus the definition). Main
// names it once, in the serve_one reply send, and the serve
// window holds that single use.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave37_reply_endpoint_const_pin() {
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    assert_eq!(count(&boot, "pub const CPTR_VFS_REPLY_ENDPOINT: u64 = 2102;"), 1, "reply endpoint definition census");
    assert_eq!(count(&boot, "CPTR_VFS_REPLY_ENDPOINT"), 4, "reply endpoint vfs_boot naming census");

    let main = source_pins::read_anchor("init/src/main.rs");
    assert_eq!(count(&main, "CPTR_VFS_REPLY_ENDPOINT"), 3, "reply endpoint main naming census (wave46: spawn retype + spawn mint source + grant mint source; serve sends moved to the server-local slot)");
    let serve = window(&main, "fn vfs_server_serve_one()", "fn vfs_server_thread_entry()");
    assert_eq!(count(&serve, "vfs_boot::CPTR_VFS_REPLY_ENDPOINT"), 0, "reply endpoint serve use census (wave46: serve uses the minted local)");
    assert_eq!(count(&serve, "vfs_boot::VFS_SERVER_SEND_SLOT"), 2, "server-local reply slot serve census (wave46: reply + trailer sends)");
}

// ---------------------------------------------------------------------
// (4) Serial suite recount. The python suite in
// tools/test_serial_log_markers.py holds 42 test definitions
// by independent matches(), including the wave37 VFS and
// shell literals test once. The live unittest run is
// recorded in the verify doc (Ran 42 tests, OK).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave37_serial_suite_recount_pin() {
    let suite = source_pins::read_anchor("tools/test_serial_log_markers.py");
    assert_eq!(count(&suite, "def test_"), 76, "serial suite test definition census (wave45: +3 write-error notices, wave47: +3 pre-write-door +4 LF-only splitting)");
    assert_eq!(count(&suite, "def test_wave37_vfs_shell_literals_exist_in_init_source"), 1, "wave37 serial literals test census");
}

// ---------------------------------------------------------------------
// (5) Grant-path recount. The three wave37 grantpath37 test
// names from the lane3 proc pins each census once as a fn
// definition in lib.rs, and the prefix itself censuses
// exactly three times (no twin, alias, or re-export twin).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave37_grantpath37_recount_pin() {
    let lib = source_pins::read_anchor("kernel/tests/r01a-host/src/lib.rs");
    assert_eq!(count(&lib, "fn grantpath37_foreign_cspace_dest_validation_and_badges"), 1, "foreign cspace dest test census");
    assert_eq!(count(&lib, "fn grantpath37_boot_rights_intersection_shapes"), 1, "boot rights intersection test census");
    assert_eq!(count(&lib, "fn grantpath37_reply_grant_holder_semantics"), 1, "reply grant holder test census");
    assert_eq!(count(&lib, "grantpath37_"), 3, "grantpath37 prefix census");
}

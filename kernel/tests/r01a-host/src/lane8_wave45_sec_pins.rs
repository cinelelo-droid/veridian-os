//! Lane 8 Wave-45 (sec43): shell door reachability census
//! post-Wave-43 at base 40a59427e. Every `shell_vfs_try_send`
//! call site in init/src/main.rs, and proof that no
//! Write/Unlink/Rename/Create door exists in the shell task:
//! (1) Send-door opcode census -- CONFIRMED read-only: exactly
//! four send call sites exist, one each for ReadDir (ls arm),
//! Open (cat arm, RDONLY), Read (cat loop) and Close (cat arm);
//! the send-prefix total over the whole file is 4. No site
//! passes Write, Unlink, Rename, Create, Mkdir, Rmdir, Seek,
//! Stat or any handle-move opcode, and those opcode literals
//! do not appear anywhere in init/src/main.rs at all.
//! (2) Write framing gap -- CONFIRMED: the server Write arm
//! requires a decoded data payload (Some(d) with d.len() equal
//! to aux0), but shell_vfs_try_send only encode_request-frames
//! the header and sends request frames via shell_vfs_send_frame;
//! it never encode_data-frames a payload, so even a hypothetical
//! Write call site could not complete a write exchange. The
//! shell receive gates likewise parse only Read data trailers
//! and Open handles; there is no Write reply surface.
//! (3) Server side is not the barrier -- CONFIRMED: the
//! VfsOpcode enum defines Write/Create/Unlink/Rename (and the
//! rest of the 18-opcode set) and serve_wire_request carries a
//! live arm for each mutating opcode; the ops are served if
//! framed, the shell simply never frames them. Test-only;
//! TESTED only, no QEMU, no production change.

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

const SEND_PREFIX: &str = "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::";

// ---------------------------------------------------------------------
// (1) Send-door opcode census: exactly ReadDir/Open/Read/Close,
// one site each; total send sites whole-file is 4.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_sec_shell_send_census_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    assert_eq!(count(&main, SEND_PREFIX), 4, "shell send-door total census (wave45 counted)");
    for op in ["ReadDir,", "Open,", "Read,", "Close,"] {
        let lit = format!("{SEND_PREFIX}{op}");
        assert_eq!(count(&main, &lit), 1, "shell send census {lit}");
    }
    // All four sites sit inside the execute_command dispatch
    // (ls arm ReadDir; cat arm Open/Read/Close).
    let exec = window(&main, "fn execute_command", "fn shell_main");
    assert_eq!(count(&exec, SEND_PREFIX), 4, "execute_command send census");
}

// ---------------------------------------------------------------------
// (1b) No Write/Unlink/Rename/Create (or any other mutating /
// handle-move) door: zero send sites and zero opcode literals
// anywhere in the shell task file.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_sec_no_mutating_door_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    for op in [
        "Write",
        "Create",
        "Unlink",
        "Rename",
        "Mkdir",
        "Rmdir",
        "Seek",
        "Stat",
        "OfferHandle",
        "ClaimHandle",
        "CancelHandle",
        "ObserveHandleMove",
        "AcknowledgeHandleMove",
        "AcknowledgeHandleClaim",
    ] {
        let send_lit = format!("{SEND_PREFIX}{op}");
        assert_eq!(count(&main, &send_lit), 0, "no shell send door {send_lit}");
        let any_lit = format!("VfsOpcode::{op}");
        assert_eq!(count(&main, &any_lit), 0, "opcode literal absent whole-file {any_lit}");
    }
}

// ---------------------------------------------------------------------
// (2) Write framing gap: try_send frames request headers only;
// the server Write arm demands a data payload the shell never
// sends. Receive gates parse Read/Open replies only.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_sec_write_data_door_absent_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let try_send = window(
        &main,
        "fn shell_vfs_try_send(",
        "/// Receive-output mirror for the shell reply door",
    );
    assert_eq!(count(&try_send, "encode_request(&mut buf, &req)"), 1, "try_send encode_request census");
    assert_eq!(count(&try_send, "encode_data"), 0, "try_send never frames data census");
    assert_eq!(count(&try_send, "shell_vfs_send_frame(words,"), 1, "try_send request-frame send census");

    let try_recv = window(&main, "fn shell_vfs_try_recv()", "fn shell_shmem_push");
    assert_eq!(count(&try_recv, "dec.opcode == veridian_vfs_proto::ipc::VfsOpcode::Read && dec.result.is_ok()"), 1, "Read trailer gate census");
    assert_eq!(count(&try_recv, "dec.opcode == veridian_vfs_proto::ipc::VfsOpcode::Open && dec.result.is_ok()"), 1, "Open handle gate census");
}

// ---------------------------------------------------------------------
// (3) Server side serves the mutating ops: enum defines them
// and serve_wire_request carries each arm; Write additionally
// requires the decoded data payload the shell cannot frame.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_sec_server_serves_mutating_ops_pin() {
    let ipc = source_pins::read_anchor("crates/veridian-vfs-core/src/ipc.rs");
    let enum_win = window(&ipc, "pub enum VfsOpcode {", "impl VfsOpcode {");
    for lit in ["Write = 4,", "Create = 8,", "Unlink = 10,", "Rename = 11,"] {
        assert_eq!(count(&enum_win, lit), 1, "proto opcode literal census {lit}");
    }

    let wire = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let serve = window(
        &wire,
        "pub fn serve_wire_request(",
        "pub fn serve_wire_request_bytes(",
    );
    for op in ["Write", "Create", "Mkdir", "Unlink", "Rmdir", "Rename"] {
        let lit = format!("VfsOpcode::{op} => {{");
        assert_eq!(count(&serve, &lit), 1, "serve arm census {lit}");
    }
    assert_eq!(count(&serve, "Some(d) if d.len() == want"), 1, "serve Write data-payload requirement census");
}

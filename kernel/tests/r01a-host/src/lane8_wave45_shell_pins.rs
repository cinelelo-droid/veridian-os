//! Lane 1 Wave-45 (shell43): shell command-surface audit pins
//! against `execute_command` in init/src/main.rs plus
//! init/src/shell_filecmds.rs (base 40a59427e). TESTED only,
//! never BOOTED; QEMU absent. No production change.
//!
//! ARM INVENTORY (dispatch order in execute_command, body-derived):
//!   1. `help`  exact            static text incl. HELP_LS/HELP_CAT
//!   2. `echo ` prefix           display bytes, verbatim after prefix
//!   3. `echo`  exact            bare CRLF
//!   4. `mem`   exact            direct reads at telemetry 0x7FFF_FF00_0000
//!   5. `ps`    exact            static thread table
//!   6. `cap`   exact            static slots 0/10/11 text
//!   7. `ls`/`ls `               parse_ls; Ok -> ONE ReadDir send
//!   8. `cat`/`cat `             parse_cat; Ok -> Open, Read*, Close
//!   9. else                     Unknown command (display-sanitized)
//! No `clear` verb (clear_screen is the line editor, not a command),
//! no `write`/`mkdir`/`rm`/`touch`/`mv`/`cp` verb on either surface.
//!
//! VFS DOOR OPS REACHABLE TODAY (shell_vfs_try_send census = 4):
//!   ls:  ReadDir x1 (handle 0, aux0 0), then at most one try_recv;
//!        Decoded ok + entry_name_len 1..=64 prints ONE sanitized
//!        name + CRLF; every other outcome -> write_conditional(ls).
//!        No Open/Close in the guest ls arm (run_ls is host-only,
//!        see below). Parse Err -> write_error(ls, shown, e).
//!   cat: Open x1 (path, handle 0, aux0 = OpenFlags::RDONLY);
//!        only on Sent + Decoded ok + valid handle: Read loop
//!        (empty path, Open handle, aux0 = SHELL_VFS_DATA_BUF_BYTES)
//!        printing verbatim via shell_write_char until a short/zero
//!        or failed read, then Close x1 (+ drain iff Sent).
//!        `if !printed` -> write_conditional(cat); Err -> write_error.
//!   help/echo/mem/ps/cap/unknown: ZERO door sends and ZERO recvs.
//!        mem/ps/cap print fixed local data only; echo/help are
//!        display-only. Their honesty is structural, not conditional.
//!   shell_filecmds run_ls/run_cat + LsBackend/CatBackend are the
//!   host-reserved orchestration layer: guest main.rs calls neither
//!   (census 0 calls), so they send nothing in the guest today.
//!
//! NEXT-DOOR SPEC (write-capable door, derived from bodies):
//!   NOTHING to add server-side in serve_wire_request: its Write arm
//!   already refuses aux0 > WIRE_DATA_MAX_LEN (FileTooLarge), requires
//!   write_data Some(d) with d.len() == aux0 (else InvalidMessageSize,
//!   with None accepted only when aux0 == 0), reconstructs the typed
//!   WriteRequest, dispatches handle_write, and replies frame-only
//!   (u64 bytes payload, data_len 0). A future write verb needs:
//!   (a) parse layer in shell_filecmds (parse_write + usage/help +
//!       host WriteBackend/run_write mirror, by analogy to ls/cat);
//!   (b) a shell arm: Open(path, handle 0, aux0 = WRONLY|CREATE or
//!       WRONLY alone -- product choice, OpenFlags has both bits),
//!       gate Sent+Decoded-ok+valid handle exactly as cat, then
//!       Write(handle, empty path, aux0 = data_len) per chunk;
//!   (c) SEND-DOOR DATA LEG (the missing client half):
//!       shell_vfs_try_send today frames a WireRequest only
//!       (aux1 = 0, path bytes only, zero encode_data calls). Write
//!       must append one encode_data trailer (same endpoint slot,
//!       request-id label) after the request frames, bounded by
//!       WIRE_DATA_MAX_LEN, mirroring the server Read trailer wave40
//!       and the queue-pump decode_data-before-serve pattern;
//!   (d) SERVER RECEIVE LEG in vfs_server_serve_one: today it passes
//!       write_data = None unconditionally and stages only Read into
//!       data_buf (non-Read gets zero-length no_data), so a Write
//!       with aux0 > 0 is refused InvalidMessageSize before dispatch
//!       and aux0 == 0 writes nothing. It must receive the trailer
//!       frames, decode_data into a bounded buffer (cap checked
//!       before receiving, as the shell Read-trailer drain does),
//!       pass Some(bytes) to serve_wire_request, and only then
//!       honour the existing length-equality refusal;
//!   (e) reply door unchanged: Write replies are frame-only
//!       (serve_finish data_len 0), so shell_vfs_try_recv needs no
//!       trailer drain for Write; success = Decoded ok with
//!       bytes payload == aux0 sent, then Close + drain as cat;
//!   (f) honest fallback: any failure before a Decoded-ok Write
//!       reply keeps a write_conditional-style notice byte-shape;
//!       partial writes already reported by the server must not
//!       claim bytes written (compare bytes payload, not just ok).
//!   Until (c)+(d) land together, a guest write verb would strand
//!   its data leg and be refused pre-dispatch: do not ship the arm
//!   before both legs. This file pins (a)-(f) absence/presence so
//!   the integrator flips them in one place.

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

fn pos(src: &str, needle: &str) -> usize {
    src.find(needle).expect("anchor must exist")
}

fn execute_window(main: &str) -> &str {
    window(main, "fn execute_command(", "fn shell_main()")
}

fn ls_window(ec: &str) -> &str {
    window(ec, "match shell_filecmds::parse_ls(line)", "Err(e) => shell_filecmds::write_error(&mut emit, b\"ls\"")
}

fn cat_window(ec: &str) -> &str {
    window(ec, "match shell_filecmds::parse_cat(line)", "Err(e) => shell_filecmds::write_error(&mut emit, b\"cat\"")
}

// ---------------------------------------------------------------------
// (1) Dispatch inventory: nine arms in order, no clear/write family.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_shell_arm_dispatch_order_and_no_write_family_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let ec = execute_window(&main);
    let order = [
        "b\"help\"",
        "b\"echo \"",
        "b\"echo\"",
        "b\"mem\"",
        "b\"ps\"",
        "b\"cap\"",
        "b\"ls\"",
        "b\"cat\"",
    ];
    let mut prev = 0usize;
    for lit in order {
        let p = pos(ec, lit);
        assert!(p > prev, "dispatch order must increase at {lit}");
        prev = p;
    }
    // Unknown-command fallback is the final else.
    assert_eq!(count(ec, "Unknown command: '"), 1, "unknown fallback census");
    // No clear/write/mkdir/rm/touch/mv/cp verb dispatch anywhere in
    // execute_command; clear_screen belongs to the line editor.
    for absent in [
        "b\"clear\"",
        "b\"write\"",
        "b\"mkdir\"",
        "b\"rm\"",
        "b\"touch\"",
        "b\"mv\"",
        "b\"cp\"",
        "b\"create\"",
        "clear_screen",
    ] {
        assert_eq!(count(ec, absent), 0, "absent verb literal {absent}");
    }
    // help arm surfaces the conditional ls/cat help lines.
    let help = window(ec, "b\"help\"", "b\"echo \"");
    assert_eq!(count(help, "HELP_LS"), 2, "help HELP_LS ptr+len census");
    assert_eq!(count(help, "HELP_CAT"), 2, "help HELP_CAT ptr+len census");
}

// ---------------------------------------------------------------------
// (2) Non-file arms send nothing; door census is exactly four sends.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_shell_nonfile_arms_send_no_door_ops_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let ec = execute_window(&main);
    let pre_ls = &ec[..pos(ec, "b\"ls\"")];
    assert_eq!(count(pre_ls, "shell_vfs_try_send("), 0, "pre-ls send census");
    assert_eq!(count(pre_ls, "shell_vfs_try_recv()"), 0, "pre-ls recv census");
    assert_eq!(count(pre_ls, "VfsOpcode::"), 0, "pre-ls opcode census");
    // echo arms are display-only: prefix echo re-emits typed bytes.
    let echo_seg = window(ec, "b\"echo \"", "b\"mem\"");
    assert_eq!(count(echo_seg, "shell_write_display_byte"), 1, "echo display census");
    assert_eq!(count(echo_seg, "shell_vfs_try_send("), 0, "echo send census");
    // Whole execute_command: ReadDir/Open/Read/Close once each as
    // sends (Read counted with its trailing comma so ReadDir does
    // not inflate it); Write/Create/Mkdir/Unlink never sent.
    assert_eq!(count(ec, "shell_vfs_try_send("), 4, "total send census");
    assert_eq!(count(ec, "shell_vfs_try_recv()"), 4, "total recv census");
    assert_eq!(count(ec, "VfsOpcode::ReadDir"), 1, "ReadDir send census");
    assert_eq!(count(ec, "VfsOpcode::Open,"), 1, "Open send census");
    assert_eq!(count(ec, "VfsOpcode::Read,"), 1, "Read send census");
    assert_eq!(count(ec, "VfsOpcode::Close,"), 1, "Close send census");
    for op in ["VfsOpcode::Write", "VfsOpcode::Create", "VfsOpcode::Mkdir", "VfsOpcode::Unlink", "VfsOpcode::Seek", "VfsOpcode::Stat"] {
        assert_eq!(count(ec, op), 0, "unsent opcode {op}");
    }
}

// ---------------------------------------------------------------------
// (3) ls arm: one ReadDir, one entry max, conditional otherwise.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_shell_ls_arm_door_and_conditional_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let ec = execute_window(&main);
    let ls = ls_window(ec);
    assert_eq!(count(ls, "shell_vfs_try_send("), 1, "ls send census");
    assert_eq!(count(ls, "VfsOpcode::ReadDir"), 1, "ls ReadDir census");
    assert_eq!(count(ls, "VfsOpcode::Open"), 0, "ls never Opens in guest");
    assert_eq!(count(ls, "VfsOpcode::Close"), 0, "ls never Closes in guest");
    assert_eq!(count(ls, "shell_vfs_try_recv()"), 1, "ls recv census");
    assert_eq!(count(ls, "entry_name_len <= 64"), 1, "ls name bound census");
    assert_eq!(count(ls, "write_conditional(&mut emit, b\"ls\")"), 1, "ls conditional census");
    assert_eq!(count(ec, "write_error(&mut emit, b\"ls\""), 1, "ls error census");
    assert_eq!(count(ec, "write_error(&mut emit, b\"cat\""), 1, "cat error census");
    assert_eq!(count(ec, "write_conditional(&mut emit, b\"cat\")"), 1, "cat conditional census");
}

// ---------------------------------------------------------------------
// (4) cat arm: Open(RDONLY) -> Read* -> Close, conditional on !printed.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_shell_cat_arm_door_sequence_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let ec = execute_window(&main);
    let cat = cat_window(ec);
    assert_eq!(count(cat, "shell_vfs_try_send("), 3, "cat send census");
    assert_eq!(count(cat, "VfsOpcode::Open,"), 1, "cat Open census");
    assert_eq!(count(cat, "OpenFlags::RDONLY"), 1, "cat RDONLY census");
    assert_eq!(count(cat, "VfsOpcode::Read,"), 1, "cat Read census");
    assert_eq!(count(cat, "VfsOpcode::Close,"), 1, "cat Close census");
    assert_eq!(count(cat, "VfsOpcode::ReadDir"), 0, "cat never ReadDirs");
    assert_eq!(count(cat, "VfsOpcode::Write"), 0, "cat never Writes");
    assert_eq!(count(cat, "open_handle.is_valid()"), 1, "cat handle gate census");
    assert_eq!(count(cat, "shell_write_char(shell_shmem, data_buf[i])"), 1, "cat verbatim print census");
    assert_eq!(count(cat, "shell_vfs_try_recv()"), 3, "cat recv census");
    let open_p = pos(cat, "VfsOpcode::Open,");
    let read_p = pos(cat, "VfsOpcode::Read,");
    let close_p = pos(cat, "VfsOpcode::Close,");
    assert!(open_p < read_p && read_p < close_p, "cat door order Open<Read<Close");
}

// ---------------------------------------------------------------------
// (5) shell_filecmds surface: ls/cat only; run_* host-reserved (guest
//     calls neither), conditional + usage literals byte-exact.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_shell_filecmds_surface_and_host_reserved_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let fc = source_pins::read_anchor("init/src/shell_filecmds.rs");
    for present in ["pub fn parse_ls", "pub fn parse_cat", "pub fn run_ls", "pub fn run_cat", "pub fn write_conditional", "pub fn write_error", "trait LsBackend", "trait CatBackend", "pub fn usage_ls", "pub fn usage_cat"] {
        assert_eq!(count(&fc, present), 1, "filecmds present {present}");
    }
    for absent in ["parse_write", "run_write", "WriteBackend", "HELP_WRITE", "b\"clear\"", "b\"write\"", "b\"mkdir\""] {
        assert_eq!(count(&fc, absent), 0, "filecmds absent {absent}");
    }
    assert_eq!(count(&fc, "(VFS conditional)"), 2, "help conditional markers census");
    let fc_prod = &fc[..fc.find("#[cfg(test)]").expect("fc test module")];
    assert_eq!(count(fc_prod, ": VFS unavailable in this build (guest end-to-end is conditional)."), 1, "conditional suffix census");
    assert_eq!(count(&fc, "b\"Usage: ls [path]\\r\\n\""), 1, "usage_ls literal census");
    assert_eq!(count(&fc, "b\"Usage: cat <path>\\r\\n\""), 1, "usage_cat literal census");
    // Honest reservation: guest execute_command never calls the
    // host orchestration layer; it wires the door directly.
    let ec = execute_window(&main);
    assert_eq!(count(ec, "run_ls("), 0, "guest never calls run_ls census");
    assert_eq!(count(ec, "run_cat("), 0, "guest never calls run_cat census");
    assert_eq!(count(&main, "run_ls("), 0, "main never calls run_ls census");
    assert_eq!(count(&main, "run_cat("), 0, "main never calls run_cat census");
}

// ---------------------------------------------------------------------
// (6) Next-door readiness: server Write arm exists and is unfed;
//     send door has no data leg; serve_one passes None always.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_shell_nextdoor_server_write_ready_but_unfed_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    // serve_wire_request Write arm (pre-flip readiness facts).
    let serve = window(&wt, "pub fn serve_wire_request(", "pub fn serve_wire_request_bytes(");
    let w = window(serve, "VfsOpcode::Write =>", "VfsOpcode::Seek =>");
    assert_eq!(count(w, "WIRE_DATA_MAX_LEN"), 1, "serve Write cap census");
    assert_eq!(count(w, "FileTooLarge"), 1, "serve Write too-large census");
    assert_eq!(count(w, "d.len() == want"), 1, "serve Write length-equality census");
    assert_eq!(count(w, "want == 0"), 1, "serve Write zero-only-None census");
    assert_eq!(count(w, "InvalidMessageSize"), 1, "serve Write mismatch census");
    assert_eq!(count(w, "handle_write"), 1, "serve Write dispatch census");
    assert_eq!(count(w, "data_len_placeholder_never"), 0, "serve Write has no trailer census");
    // Codec data leg exists in the crate for a future door to reuse.
    assert_eq!(count(&wt, "pub fn encode_data("), 1, "encode_data definition census");
    assert_eq!(count(&wt, "pub fn decode_data("), 1, "decode_data definition census");
    // Guest server loop feeds it nothing: None, Read-only staging.
    let serve_one = window(&main, "fn vfs_server_serve_one()", "serve_wire_request(");
    assert_eq!(count(serve_one, "None,"), 0, "serve_one pre-call None census");
    let serve_call = &main[pos(&main, "fn vfs_server_serve_one()")..];
    let call_win = &serve_call[..pos(serve_call, "reply_buf,")];
    assert_eq!(count(call_win, "None,"), 1, "serve_one write_data None census");
    assert!(pos(call_win, "is_read") < pos(call_win, "serve_wire_request("), "Read-only staging gate precedes serve");
    assert_eq!(count(call_win, "decode_data"), 0, "serve_one never decodes a data trailer census");
    assert_eq!(count(call_win, "VfsOpcode::Write"), 0, "serve_one never special-cases Write census");
}

// ---------------------------------------------------------------------
// (7) Send door today: WireRequest framing only, no data leg.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_shell_send_door_has_no_data_leg_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let start = pos(&main, "fn shell_vfs_try_send(");
    let end = pos(&main[start..], "frames_sent: sent }") + start;
    let door = &main[start..end];
    assert!(door.contains("opcode: veridian_vfs_proto::ipc::VfsOpcode"), "door takes opcode");
    assert!(door.contains("path: &[u8]"), "door takes path only");
    assert_eq!(count(door, "aux1: 0"), 1, "door aux1 zero census");
    assert_eq!(count(door, "encode_data"), 0, "door encode_data census");
    assert_eq!(count(door, "decode_data"), 0, "door decode_data census");
    // execute_command itself never frames a data trailer.
    let ec = execute_window(&main);
    assert_eq!(count(ec, "encode_data"), 0, "execute_command encode_data census");
    assert_eq!(count(ec, "decode_data"), 0, "execute_command decode_data census");
}

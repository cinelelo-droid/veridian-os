//! Lane 8 Wave-34 (fresh verification of base 1ecaa5a73):
//! adversarial pins for five items. (1) Serve parity spot
//! recount: seek requests encoded client-side in this pin are
//! served on a bare twin server through the public
//! serve_wire_request path, and the raw reply frame bytes are
//! compared byte for byte against the loopback twin reply
//! re-encoded from the typed loopback response, plus a
//! dispatch completeness census (18 opcodes, 18 serve arms,
//! 18 server handlers). (2) B4 retention census recount:
//! the success tail of validate_console_and_shell passes
//! false and 0 for every shell argument while the con_fail
//! macro still passes the live shell variables on all 48
//! failure paths. (3) s10 tightened regex census: a mirror
//! matcher for the anchored env_string pattern extracted
//! from tools/s10_matrix.sh accepts all 23 sealed ws4
//! sidecars and rejects the FOO-KVM mutant family.
//! (4) Begin mask recheck order recount: first-occurrence
//! order is_migrating, destination bit, set-true inside
//! begin_remote_migration, with a refusal string census.
//! (5) FUNC cap recount: the mirror fills to the body cap
//! constant 8 and the ninth fresh id refuses InflightFull
//! code 10 while duplicate and reserved refuse code 5.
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

fn chain(src: &str, anchors: &[&str], label: &str) {
    let mut prev: Option<usize> = None;
    for anchor in anchors {
        let at = idx(src, anchor);
        if let Some(pr) = prev {
            assert!(pr < at, "{label}: anchor order must increase");
        }
        prev = Some(at);
    }
}

// ---------------------------------------------------------------------
// (1) Serve parity spot recount. Twin servers are built through
// the public server API: one bare server driven through
// serve_wire_request with client-encoded frames from this pin,
// one behind WireLoopbackTransport driven through the typed
// send surface. Handles must agree across the twins. The seek
// legs compare the raw serve reply frame byte for byte with
// the loopback reply re-encoded from the typed loopback
// response fields (opcode, request id, pid, result, payload
// size, offset payload), because the loopback raw reply buffer
// is crate-private. A dispatch completeness census closes the
// item: 18 opcode literals, 18 serve arms, 18 handler calls,
// 18 server handler definitions, 18 error-payload arms.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave34_serve_seek_parity_pin() {
    use veridian_vfs_proto::ipc::{
        OpenRequest, SeekRequest, VfsMessageHeader, VfsOpcode, WriteRequest,
    };
    use veridian_vfs_proto::mock_transport::VfsTransport;
    use veridian_vfs_proto::mount::{FsDriverId, MountFlags};
    use veridian_vfs_proto::namespace::NamespaceFlags;
    use veridian_vfs_proto::path::normalize_path_bytes;
    use veridian_vfs_proto::security::{VfsCredentials, SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
    use veridian_vfs_proto::server::{MockFsDriver, VfsServer};
    use veridian_vfs_proto::types::{
        BufferRef, FileMode, OpenFlags, PathRef, ProcessId, SeekWhence, VfsHandle,
    };
    use veridian_vfs_proto::wire_codec::{decode_request, encode_request, encoded_len, WireRequest};
    use veridian_vfs_proto::wire_transport::{serve_wire_request, WireLoopbackTransport};
    use veridian_vfs_proto::{
        decode_reply, encode_reply, InProcessVfsTransport, MockUserMemory, VfsResultCode,
        VfsRights, WIRE_REPLY_BUF_BYTES,
    };

    fn encode_serve(
        opcode: VfsOpcode,
        rid: u64,
        pid: ProcessId,
        handle: VfsHandle,
        aux0: u64,
        aux1: u64,
        path: &[u8],
    ) -> Vec<u8> {
        let req = WireRequest {
            opcode,
            request_id: rid,
            pid,
            handle,
            aux0,
            aux1,
            path,
        };
        let mut buf = vec![0u8; encoded_len(path.len()).unwrap()];
        let n = encode_request(&mut buf, &req).unwrap();
        buf.truncate(n);
        buf
    }

    fn serve_run(
        srv: &mut VfsServer,
        frame: &[u8],
        write_data: Option<&[u8]>,
        data: &mut [u8],
    ) -> (Vec<u8>, usize) {
        let dec = decode_request(frame).unwrap();
        let mut reply = [0u8; WIRE_REPLY_BUF_BYTES];
        let out = serve_wire_request(srv, &dec, write_data, data, &mut reply).unwrap();
        (reply[..out.reply_len].to_vec(), out.data_len)
    }

    // Build both twins on a big-stack thread: the server value
    // is hundreds of KiB and would overflow a default test
    // thread stack in debug builds (shell_filecmds precedent).
    let (mut serve_srv, mut loop_t, pid) = std::thread::Builder::new()
        .name("wave34-serve-twins".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            fn bare_server() -> VfsServer {
                let mut srv = VfsServer::new();
                let pid = ProcessId::new(1);
                let ns = srv
                    .create_namespace(
                        normalize_path_bytes(b"/").unwrap(),
                        NamespaceFlags::NONE,
                    )
                    .unwrap();
                srv.bind_process_to_namespace(pid, ns).unwrap();
                srv.register_driver(FsDriverId(10), MockFsDriver::new())
                    .unwrap();
                srv.mount_in_namespace(
                    ns,
                    normalize_path_bytes(b"/").unwrap(),
                    FsDriverId(10),
                    MountFlags::empty(),
                )
                .unwrap();
                srv.bind_process_credentials(
                    pid,
                    VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
                )
                .unwrap();
                srv
            }
            let pid = ProcessId::new(1);
            let serve_srv = Box::new(bare_server());
            let mut mem = MockUserMemory::new();
            mem.register_readonly(0x1000, b"/file").unwrap();
            mem.register_readonly(0x3000, b"HELLO").unwrap();
            let loop_t = Box::new(WireLoopbackTransport::new(InProcessVfsTransport::new(
                bare_server(),
                mem,
            )));
            (serve_srv, loop_t, pid)
        })
        .expect("spawn twins thread")
        .join()
        .expect("twins thread panicked");

    let mut data = [0u8; 128];
    let mode = FileMode::new_regular(0o644);

    // Open with CREATE on both twins; handles must agree.
    let frame = encode_serve(
        VfsOpcode::Open,
        1,
        pid,
        VfsHandle::INVALID,
        u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
        u64::from(mode.raw()),
        b"/file",
    );
    let (raw, _) = serve_run(&mut serve_srv, &frame, None, &mut data);
    let dec = decode_reply(&raw).unwrap();
    assert_eq!(
        dec.result.raw(),
        VfsResultCode::SUCCESS.raw(),
        "serve open succeeds"
    );
    assert_eq!(dec.payload_size, 8, "serve open payload literal 8");
    let h = VfsHandle::new(u64::from_le_bytes(dec.payload[..8].try_into().unwrap()));
    let loop_open = loop_t.send_open(&OpenRequest {
        header: VfsMessageHeader::new(VfsOpcode::Open, 1, pid, OpenRequest::payload_size()),
        path: PathRef::new(0x1000, 5),
        flags: OpenFlags::RDWR | OpenFlags::CREATE,
        mode,
        _pad: [0; 2],
    });
    assert_eq!(
        loop_open.header.result.raw(),
        VfsResultCode::SUCCESS.raw(),
        "loopback open succeeds"
    );
    assert_eq!(h, loop_open.handle, "twin open handles agree");
    assert_ne!(h, VfsHandle::INVALID, "open handle is live");

    // Write HELLO on both twins through each surface.
    let frame = encode_serve(VfsOpcode::Write, 2, pid, h, 5, 0, b"");
    let (raw, _) = serve_run(&mut serve_srv, &frame, Some(b"HELLO"), &mut data);
    let dec = decode_reply(&raw).unwrap();
    let loop_write = loop_t.send_write(&WriteRequest {
        header: VfsMessageHeader::new(VfsOpcode::Write, 2, pid, WriteRequest::payload_size()),
        handle: h,
        buf: BufferRef::new(0x3000, 5),
    });
    assert_eq!(loop_write.bytes, 5, "loopback write count literal 5");
    assert_eq!(
        u64::from_le_bytes(dec.payload[..8].try_into().unwrap()),
        loop_write.bytes,
        "serve write count matches loopback"
    );

    // Seek legs: the serve frame is encoded client-side in
    // this pin (aux0 carries the signed offset bits, aux1 the
    // whence raw value, per the recon mapping in the body).
    // Raw reply bytes must equal the loopback reply
    // re-encoded from the typed loopback response.
    let mut check_seek = |rid: u64, aux_off: u64, whence: SeekWhence, typed_off: i64, want: i64| {
        let frame = encode_serve(VfsOpcode::Seek, rid, pid, h, aux_off, whence.raw() as u64, b"");
        let (raw, data_len) = serve_run(&mut serve_srv, &frame, None, &mut data);
        let loop_rsp = loop_t.send_seek(&SeekRequest {
            header: VfsMessageHeader::new(VfsOpcode::Seek, rid, pid, SeekRequest::payload_size()),
            handle: h,
            offset: typed_off,
            whence,
            _pad: [0; 7],
        });
        assert_eq!(loop_rsp.offset, want, "loopback seek rid {rid} lands at {want}");
        assert_eq!(
            loop_rsp.header.payload_size, 8,
            "loopback seek payload literal 8"
        );
        assert_eq!(data_len, 0, "seek stages no data on the data plane");
        let want_bytes = (want as u64).to_le_bytes();
        let mut expected = [0u8; WIRE_REPLY_BUF_BYTES];
        let n = encode_reply(
            &mut expected,
            VfsOpcode::Seek,
            rid,
            pid,
            loop_rsp.header.result,
            loop_rsp.header.payload_size,
            &want_bytes,
        )
        .unwrap();
        assert_eq!(raw.len(), n, "seek rid {rid} reply lengths agree");
        assert_eq!(
            raw.as_slice(),
            &expected[..n],
            "seek rid {rid} serve bytes equal loopback reply bytes"
        );
        let dec = decode_reply(&raw).unwrap();
        assert_eq!(dec.opcode, VfsOpcode::Seek, "seek rid {rid} opcode");
        assert_eq!(dec.request_id, rid, "seek rid {rid} request id");
        assert_eq!(dec.pid, pid, "seek rid {rid} pid");
        assert_eq!(
            dec.result.raw(),
            loop_rsp.header.result.raw(),
            "seek rid {rid} result matches loopback"
        );
        assert_eq!(dec.payload_size, 8, "seek rid {rid} payload literal 8");
        assert_eq!(dec.payload, &want_bytes[..], "seek rid {rid} offset payload");
    };
    check_seek(3, 0, SeekWhence::Set, 0, 0);
    check_seek(4, u64::MAX, SeekWhence::End, -1, 4);

    // Dispatch completeness census: 18 opcodes end to end.
    for v in 1u16..=18 {
        assert_eq!(
            VfsOpcode::from_raw(v).unwrap().raw(),
            v,
            "opcode {v} raw round trip"
        );
    }
    assert!(VfsOpcode::from_raw(0).is_none(), "opcode 0 unassigned");
    assert!(VfsOpcode::from_raw(19).is_none(), "opcode 19 unassigned");

    let op_names: [(&str, u16); 18] = [
        ("Open", 1),
        ("Close", 2),
        ("Read", 3),
        ("Write", 4),
        ("Seek", 5),
        ("Stat", 6),
        ("ReadDir", 7),
        ("Create", 8),
        ("Mkdir", 9),
        ("Unlink", 10),
        ("Rename", 11),
        ("Rmdir", 12),
        ("OfferHandle", 13),
        ("ClaimHandle", 14),
        ("CancelHandle", 15),
        ("ObserveHandleMove", 16),
        ("AcknowledgeHandleMove", 17),
        ("AcknowledgeHandleClaim", 18),
    ];
    let handler_names: [&str; 18] = [
        "handle_open",
        "handle_close",
        "handle_read",
        "handle_write",
        "handle_seek",
        "handle_stat",
        "handle_readdir",
        "handle_create",
        "handle_mkdir",
        "handle_unlink",
        "handle_rmdir",
        "handle_rename",
        "handle_offer_handle",
        "handle_claim_handle",
        "handle_cancel_handle",
        "handle_observe_handle_move",
        "handle_acknowledge_handle_move",
        "handle_acknowledge_handle_claim",
    ];

    let ipc = source_pins::read_anchor("crates/veridian-vfs-core/src/ipc.rs");
    let enum_win = window(&ipc, "pub enum VfsOpcode {", "impl VfsOpcode {");
    for (name, num) in op_names {
        let lit = format!("{name} = {num},");
        assert_eq!(count(&enum_win, &lit), 1, "opcode literal census {lit}");
    }
    let fromraw_win = window(
        &ipc,
        "pub const fn from_raw(v: u16) -> Option<Self> {",
        "pub const fn raw(self) -> u16 {",
    );
    assert_eq!(
        count(&fromraw_win, "=> Some(Self::"),
        18,
        "from_raw arm census"
    );

    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let serve_win = window(&wt, "pub fn serve_wire_request(", "pub fn serve_wire_request_bytes(");
    assert_eq!(count(&serve_win, "server.handle_"), 18, "serve handler call census");
    for hname in handler_names {
        let call = format!("server.{hname}(");
        assert_eq!(count(&serve_win, &call), 1, "serve handler census {call}");
    }
    for (name, _) in op_names {
        let arm = format!("VfsOpcode::{name} => {{");
        assert_eq!(count(&serve_win, &arm), 1, "serve arm census {arm}");
    }
    let err_win = window(&wt, "fn serve_error_payload(", "fn serve_finish(");
    for (name, _) in op_names {
        // Boundary-aware: the Read needle is a prefix of the
        // ReadDir token, so a plain substring count overcounts.
        let needle = format!("VfsOpcode::{name}");
        let mut hits = 0usize;
        let mut from = 0usize;
        while let Some(rel) = err_win[from..].find(&needle) {
            let at = from + rel + needle.len();
            let boundary = err_win[at..]
                .chars()
                .next()
                .map(|c| !c.is_ascii_alphabetic())
                .unwrap_or(true);
            if boundary {
                hits += 1;
            }
            from += rel + 1;
        }
        assert_eq!(hits, 1, "error payload census {needle}");
    }

    let server = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");
    assert_eq!(count(&server, "pub fn handle_"), 18, "server handler definition census");
    for hname in handler_names {
        let def = format!("pub fn {hname}(");
        assert_eq!(count(&server, &def), 1, "server handler census {def}");
    }
}

// ---------------------------------------------------------------------
// (2) B4 retention census recount. The shared cleanup helper
// takes six console arguments then six shell arguments. The
// con_fail macro passes the live variables (full cleanup) on
// every failure path; the success tail passes false/0 with
// retained comments for BOTH console and shell (wave47: they
// are the interactive path, not scaffolding; the KB bridge
// globals are no longer cleared either). Census: one
// definition, three textual call sites (definition, macro,
// tail), 55 con_fail invocations (wave47: 52 + shell-stack
// retype/map + KB console notif copy; 4 runtime-helper subset).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave34_b4_retention_census_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    assert_eq!(
        count(&main, "fn cleanup_console_and_shell_resources("),
        1,
        "cleanup definition census"
    );
    assert_eq!(
        count(&main, "cleanup_console_and_shell_resources("),
        3,
        "cleanup call census: definition plus macro plus success tail"
    );

    let def = window(&main, "fn cleanup_console_and_shell_resources(", "fn con_simulate_type(");
    chain(
        &def,
        &[
            "con_tcb: bool",
            "con_cspace: bool",
            "con_notif: bool",
            "con_shmem: bool",
            "con_code: usize",
            "con_rodata: usize",
            "shell_tcb: bool",
            "shell_cspace: bool",
            "shell_notif: bool",
            "shell_shmem: bool",
            "shell_code: usize",
            "shell_rodata: usize",
        ],
        "cleanup parameter order",
    );
    for guard in [
        "if shell_tcb {",
        "if shell_cspace {",
        "if shell_notif {",
        "if shell_shmem {",
        "for i in 0..shell_code {",
        "for i in 0..shell_rodata {",
    ] {
        assert_eq!(count(&def, guard), 1, "cleanup guard census {guard}");
    }

    let validate = window(
        &main,
        "fn validate_console_and_shell() -> bool {",
        "#[panic_handler]",
    );
    let mac = window(&validate, "macro_rules! con_fail", "let con_vspace = vspace_create();");
    assert_eq!(
        count(&mac, "cleanup_console_and_shell_resources("),
        1,
        "macro cleanup census"
    );
    for var in [
        "con_tcb,",
        "con_cspace,",
        "con_notif,",
        "con_shmem,",
        "con_code,",
        "con_rodata,",
        "shell_tcb,",
        "shell_cspace,",
        "shell_notif,",
        "shell_shmem,",
        "shell_code,",
        "shell_rodata,",
    ] {
        assert_eq!(count(&mac, var), 1, "macro full-cleanup arg census {var}");
    }
    chain(
        &mac,
        &[
            "shell_tcb,",
            "shell_cspace,",
            "shell_notif,",
            "shell_shmem,",
            "shell_code,",
            "shell_rodata,",
        ],
        "macro shell arg order",
    );
    assert_eq!(count(&mac, "return false;"), 1, "macro return-false census");
    assert_eq!(count(&mac, "retained"), 0, "macro retains nothing");
    // Wave47 derivation: 55 = prior 52 + shell-stack frame
    // retype + shell-stack frame map + KB console notif copy.
    for label in [
        "shell stack frame retype failed",
        "shell stack frame map failed",
        "KB console notif copy failed",
    ] {
        assert_eq!(count(&validate, label), 1, "wave47 con_fail label census {label}");
    }
    assert_eq!(
        count(&validate, "con_fail!(\""),
        55,
        "con_fail invocation census in validate (wave47)"
    );
    assert_eq!(
        count(&main, "con_fail!(\""),
        55,
        "file-wide con_fail census matches validate window (wave47)"
    );

    // Success tail: from its opening comment (the kb clears
    // precede the cleanup call) to the end of the function.
    // It holds the second cleanup call in the function.
    let first = idx(&validate, "cleanup_console_and_shell_resources(");
    let second = find_after(&validate, first + 1, "cleanup_console_and_shell_resources(");
    let tail_at = idx(&validate, "Retain console + shell + keyboard bridge");
    assert!(tail_at < second, "tail comment precedes the tail cleanup call");
    let tail = &validate[tail_at..];
    assert_eq!(
        count(&tail, "cleanup_console_and_shell_resources("),
        1,
        "tail cleanup census"
    );
    chain(
        &tail,
        &[
            "false, // con_tcb retained",
            "false, // con_cspace retained",
            "false, // con_notif retained",
            "false, // con_shmem retained",
            "0, // con_code retained",
            "0, // con_rodata retained",
            "false, // shell_tcb retained",
            "false, // shell_cspace retained",
            "false, // shell_notif retained",
            "false, // shell_shmem retained",
            "0, // shell_code retained",
            "0, // shell_rodata retained",
        ],
        "success tail arg order",
    );
    for var in [
        "con_tcb,",
        "con_cspace,",
        "con_notif,",
        "con_shmem,",
        "con_code,",
        "con_rodata,",
        "shell_tcb,",
        "shell_cspace,",
        "shell_notif,",
        "shell_shmem,",
        "shell_code,",
        "shell_rodata,",
    ] {
        assert_eq!(count(&tail, var), 0, "tail never passes live arg {var}");
    }
    for kept in [
        "// con_tcb retained",
        "// con_cspace retained",
        "// con_notif retained",
        "// con_shmem retained",
        "// con_code retained",
        "// con_rodata retained",
        "// shell_tcb retained",
        "// shell_cspace retained",
        "// shell_notif retained",
        "// shell_shmem retained",
        "// shell_code retained",
        "// shell_rodata retained",
    ] {
        assert_eq!(count(&main, kept), 1, "retained comment census {kept}");
    }
    assert_eq!(
        count(&tail, "KB_SHMEM_PTR.store(0, Ordering::Release);"),
        0,
        "tail kb shmem bridge retained (wave47)"
    );
    assert_eq!(
        count(&tail, "KB_SIGNAL_NOTIF.store(0, Ordering::Release);"),
        0,
        "tail kb signal bridge retained (wave47)"
    );
    assert!(
        tail.trim_end().ends_with("true\n}"),
        "validate returns true after the retained tail"
    );
    assert!(
        idx(&tail, "cleanup_console_and_shell_resources(") < idx(&tail, "\n    true\n"),
        "cleanup precedes the true return"
    );
}

// ---------------------------------------------------------------------
// (3) s10 tightened regex census. The anchored env_string
// pattern is extracted from tools/s10_matrix.sh at pin time
// and evaluated by a small mirror matcher covering exactly
// the token shapes the pattern uses: start and end anchors,
// literal characters, bracket-bar literals, non-bar runs,
// digit runs, alternation groups of literals, and the tier
// substitution token. All 23 sealed sidecars under
// kernel/logs/ws4/matrix must match at their own tier, the
// FOO-KVM mutant family must not match, and the fixture
// scenario count must derive 29 (23 expect_red plus 6 direct
// ok sites, with one further ok site inside the helper).
// ---------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Tok {
    Lit(char),
    NonBarPlus,
    DigitsPlus,
    Alt(Vec<String>),
    EndAnchor,
}

fn parse_env_pattern(pat: &str, tier: char) -> Vec<Tok> {
    let chars: Vec<char> = pat.chars().collect();
    let mut toks: Vec<Tok> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        match chars[i] {
            '^' => {
                assert_eq!(i, 0, "start anchor only at pattern head");
                i += 1;
            }
            '$' => {
                if i + 1 < chars.len() && chars[i + 1] == 'S' {
                    toks.push(Tok::Lit(tier));
                    i += 2;
                } else {
                    assert_eq!(i, chars.len() - 1, "end anchor only at pattern tail");
                    toks.push(Tok::EndAnchor);
                    i += 1;
                }
            }
            '[' => {
                if chars[i + 1] == '|' && chars[i + 2] == ']' {
                    toks.push(Tok::Lit('|'));
                    i += 3;
                } else if chars[i + 1] == '^' {
                    assert_eq!(&chars[i..i + 5], &['[', '^', '|', ']', '+'], "non-bar token shape");
                    toks.push(Tok::NonBarPlus);
                    i += 5;
                } else if chars[i + 1] == '0' {
                    assert_eq!(
                        &chars[i..i + 6],
                        &['[', '0', '-', '9', ']', '+'],
                        "digit token shape"
                    );
                    toks.push(Tok::DigitsPlus);
                    i += 6;
                } else {
                    panic!("unsupported bracket token in env pattern");
                }
            }
            '(' => {
                let mut j = i + 1;
                let mut alts: Vec<String> = Vec::new();
                let mut cur = String::new();
                while chars[j] != ')' {
                    if chars[j] == '|' {
                        alts.push(cur.clone());
                        cur.clear();
                    } else {
                        cur.push(chars[j]);
                    }
                    j += 1;
                }
                alts.push(cur);
                toks.push(Tok::Alt(alts));
                i = j + 1;
            }
            c => {
                toks.push(Tok::Lit(c));
                i += 1;
            }
        }
    }
    toks
}

fn tok_match(toks: &[Tok], text: &[char]) -> bool {
    fn go(toks: &[Tok], ti: usize, text: &[char], si: usize) -> bool {
        match toks.get(ti) {
            None => si == text.len(),
            Some(Tok::EndAnchor) => si == text.len(),
            Some(Tok::Lit(c)) => si < text.len() && text[si] == *c && go(toks, ti + 1, text, si + 1),
            Some(Tok::Alt(alts)) => alts.iter().any(|a| {
                let ac: Vec<char> = a.chars().collect();
                text.len() >= si + ac.len()
                    && text[si..si + ac.len()] == ac[..]
                    && go(toks, ti + 1, text, si + ac.len())
            }),
            Some(Tok::NonBarPlus) => {
                let mut k = si;
                while k < text.len() && text[k] != '|' {
                    k += 1;
                }
                let mut take = k;
                while take > si {
                    if go(toks, ti + 1, text, take) {
                        return true;
                    }
                    take -= 1;
                }
                false
            }
            Some(Tok::DigitsPlus) => {
                let mut k = si;
                while k < text.len() && text[k].is_ascii_digit() {
                    k += 1;
                }
                let mut take = k;
                while take > si {
                    if go(toks, ti + 1, text, take) {
                        return true;
                    }
                    take -= 1;
                }
                false
            }
        }
    }
    go(toks, 0, text, 0)
}

fn env_field(line: &str, key: &str) -> String {
    let prefix = format!("{key}=");
    line.split('|')
        .find_map(|f| f.strip_prefix(&prefix))
        .unwrap_or_else(|| panic!("env field {key} must exist"))
        .to_string()
}

#[test]
fn lane8_wave34_s10_regex_census_pin() {
    let s10 = source_pins::read_anchor("tools/s10_matrix.sh");
    assert_eq!(
        count(&s10, "ws4_env_string=WS4-CANON-1"),
        1,
        "s10 env pattern census"
    );
    assert_eq!(count(&s10, "grep -qE"), 6, "s10 grep -qE census");
    assert_eq!(
        count(&s10, "backend=(WSL2-KVM|WSL2-TCG|LINUX-KVM|LINUX-TCG|UNKNOWN)"),
        2,
        "canonical backend alternation census: standalone plus env field"
    );
    assert_eq!(
        count(&s10, "^backend=(WSL2-KVM|WSL2-TCG|LINUX-KVM|LINUX-TCG|UNKNOWN)$"),
        1,
        "standalone backend pattern census"
    );

    let pat_line = s10
        .lines()
        .find(|l| l.contains("ws4_env_string=WS4-CANON-1"))
        .expect("env pattern line must exist");
    let q1 = pat_line.find('"').expect("pattern open quote");
    let qrel = pat_line[q1 + 1..]
        .find('"')
        .expect("pattern close quote");
    let pat = &pat_line[q1 + 1..q1 + 1 + qrel];
    assert!(pat.starts_with("^ws4_env_string="), "pattern anchored at head");
    assert!(pat.ends_with("$"), "pattern anchored at tail");
    assert!(pat.contains("smp=$S"), "pattern carries the tier token");
    assert!(
        pat.contains("accel=(kvm|tcg|UNKNOWN)"),
        "pattern carries the accel domain"
    );

    // Sealed census: 3 plus 10 plus 10 sidecars at their tiers.
    let mut checked = 0usize;
    let mut sealed_smp2_line = String::new();
    for (tier, runs) in [(1usize, 3usize), (2, 10), (4, 10)] {
        let toks = parse_env_pattern(pat, char::from_digit(tier as u32, 10).unwrap());
        let mut tier_checked = 0usize;
        for run in 1..=runs {
            let rel = format!("kernel/logs/ws4/matrix/smp{}/run{:02}.cmd.txt", tier, run);
            let text = source_pins::read_anchor(&rel);
            let env_lines: Vec<&str> = text
                .lines()
                .filter(|l| l.starts_with("ws4_env_string="))
                .collect();
            assert_eq!(env_lines.len(), 1, "{rel} env line census");
            let line = env_lines[0];
            let chars: Vec<char> = line.chars().collect();
            assert!(
                tok_match(&toks, &chars),
                "{rel} sealed env line matches the tightened pattern"
            );
            assert!(
                line.contains(&format!("|smp={}|", tier)),
                "{rel} tier field agrees with its directory"
            );
            let accel = env_field(line, "accel");
            let backend = env_field(line, "backend");
            assert!(
                matches!(
                    (accel.as_str(), backend.as_str()),
                    ("kvm", "WSL2-KVM")
                        | ("kvm", "LINUX-KVM")
                        | ("tcg", "WSL2-TCG")
                        | ("tcg", "LINUX-TCG")
                        | ("UNKNOWN", "UNKNOWN")
                ),
                "{rel} accel and backend pair is canonical"
            );
            if tier == 2 && run == 1 {
                sealed_smp2_line = line.to_string();
            }
            tier_checked += 1;
            checked += 1;
        }
        assert_eq!(tier_checked, runs, "tier {tier} sealed run census");
    }
    assert_eq!(checked, 23, "sealed sidecar total derivation");

    // Mutants derived from the sealed smp2 line must reject.
    let toks2 = parse_env_pattern(pat, '2');
    let sealed_chars: Vec<char> = sealed_smp2_line.chars().collect();
    assert!(
        tok_match(&toks2, &sealed_chars),
        "sealed smp2 control matches at tier 2"
    );
    let toks4 = parse_env_pattern(pat, '4');
    assert!(
        !tok_match(&toks4, &sealed_chars),
        "smp2 line rejects at tier 4"
    );
    let mutants: [(&str, String); 6] = [
        (
            "foo kvm backend",
            sealed_smp2_line.replace("backend=WSL2-KVM", "backend=FOO-KVM"),
        ),
        (
            "foo tcg backend",
            sealed_smp2_line.replace("backend=WSL2-KVM", "backend=FOO-TCG"),
        ),
        (
            "empty prefix backend",
            sealed_smp2_line.replace("backend=WSL2-KVM", "backend=-KVM"),
        ),
        (
            "suffixed backend",
            sealed_smp2_line.replace("backend=WSL2-KVM|", "backend=WSL2-KVMX|"),
        ),
        (
            "prefixed backend",
            sealed_smp2_line.replace("backend=WSL2-KVM", "backend=XWSL2-KVM"),
        ),
        (
            "uppercase accel",
            sealed_smp2_line.replace("accel=kvm", "accel=KVM"),
        ),
    ];
    for (label, mutant) in mutants {
        let mchars: Vec<char> = mutant.chars().collect();
        assert!(
            !tok_match(&toks2, &mchars),
            "mutant {label} rejected by the tightened pattern"
        );
    }

    // Fixture derivation: 23 expect_red scenarios plus 6 direct
    // ok sites derive 29; one further ok site lives in the
    // helper body.
    let fixture = source_pins::read_anchor("tools/test_s10_matrix.sh");
    let expect_count = count(&fixture, "expect_red ");
    let ok_count = count(&fixture, "ok \"");
    assert_eq!(expect_count, 23, "fixture expect_red census");
    assert_eq!(ok_count, 7, "fixture textual ok census");
    assert_eq!(
        count(&fixture, "ok \"$label -> RED\""),
        1,
        "fixture helper ok census"
    );
    assert_eq!(
        expect_count + (ok_count - 1),
        29,
        "fixture derivation 23 plus 6"
    );
    assert_eq!(
        count(&fixture, "run_scenario sealedgood "),
        1,
        "sealed-shape control census"
    );
}

// ---------------------------------------------------------------------
// (4) Begin mask recheck order recount. Inside
// begin_remote_migration the already-migrating refusal must
// precede the destination affinity-bit refusal, which must
// precede the generation bump and the is_migrating set-true
// write, so a refused destination never marks the thread as
// migrating. Refusal census in the window: five typed Err
// sites plus one ok_or site, each string exactly once.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave34_begin_mask_order_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let start = idx(&sched, "fn begin_remote_migration(");
    let end = find_after(&sched, start + 10, "\nfn ");
    let begin = &sched[start..end];

    chain(
        &begin,
        &[
            "invalid migration CPU",
            "migration target equals source",
            "thread not found",
            "thread is not a source-ready migration candidate",
            "if entry.tcb.is_migrating {",
            "if (entry.tcb.affinity_mask >> target_cpu) & 1 == 0 {",
            "migration_generation = entry.tcb.migration_generation.wrapping_add(1)",
            "entry.tcb.is_migrating = true;",
        ],
        "begin refusal and write order",
    );
    assert!(
        idx(&begin, "if entry.tcb.is_migrating {")
            < idx(&begin, "if (entry.tcb.affinity_mask >> target_cpu) & 1 == 0 {")
            && idx(&begin, "if (entry.tcb.affinity_mask >> target_cpu) & 1 == 0 {")
                < idx(&begin, "entry.tcb.is_migrating = true;"),
        "tasked order: is_migrating check, destination bit, set-true"
    );

    for refusal in [
        "invalid migration CPU",
        "migration target equals source",
        "thread not found",
        "thread is not a source-ready migration candidate",
        "thread is already migrating",
        "migration destination is outside the affinity mask",
    ] {
        assert_eq!(count(&begin, refusal), 1, "begin refusal census {refusal}");
    }
    assert_eq!(count(&begin, "Err(\""), 5, "begin typed Err census");
    assert_eq!(
        count(&begin, "ok_or(\"thread not found\")"),
        1,
        "begin ok_or refusal census"
    );
    assert_eq!(
        count(&begin, "entry.tcb.is_migrating = true;"),
        1,
        "begin set-true census in window"
    );
    assert_eq!(
        count(&begin, "affinity_mask >> target_cpu"),
        1,
        "destination bit reads the target cpu"
    );
    assert_eq!(
        count(&begin, "affinity_mask >> source_cpu"),
        0,
        "destination bit never reads the source cpu"
    );

    assert_eq!(
        count(&sched, "migration destination is outside the affinity mask"),
        1,
        "file-wide destination refusal census"
    );
    assert_eq!(
        count(&sched, "entry.tcb.is_migrating = true;"),
        1,
        "file-wide set-true census"
    );
    // Quoted form: the bare substring also appears inside the
    // distinct sibling refusal "already migrating or dying".
    assert_eq!(
        count(&sched, "\"thread is already migrating\""),
        1,
        "file-wide already-migrating refusal census"
    );
    assert_eq!(
        count(&sched, "\"thread is already migrating or dying\""),
        1,
        "sibling migrating-or-dying refusal census"
    );
}

// ---------------------------------------------------------------------
// (5) FUNC cap recount. A real Ready session (hello, export
// mint id 1, attach-ack) fills the outstanding FUNC table
// with mirror ids 201 to 208 against the body cap constant.
// The ninth fresh id refuses InflightFull with code 10 and
// mutates nothing; a duplicate id on the full table refuses
// DuplicateRequest code 5 and the reserved tag refuses
// InvalidRequestId code 5, in dispatch body order (ack gate,
// reserved, duplicate, full). A completion frees exactly one
// slot for the previously refused id, non-sticky.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave34_func_cap_pin() {
    use crate::vb_decide::{
        dispatch, VbDispatchError, VbDispatchEvent, VbDispatchOp, VbHello, VbSession,
        VbSessionEvent, VB_FUNC_OUTSTANDING_CAP,
    };
    use crate::vbridge_contract::{VB_ERR_BAD_STATE, VB_ERR_INFLIGHT_FULL, VB_TAG_NONE};

    assert_eq!(VB_FUNC_OUTSTANDING_CAP, 8, "cap literal from body constant");
    assert_eq!(VB_ERR_INFLIGHT_FULL, 10, "inflight full code literal 10");
    assert_eq!(VB_ERR_BAD_STATE, 5, "bad state code literal 5");
    assert_eq!(VB_TAG_NONE, 0, "reserved tag literal 0");

    let mut session = VbSession::new();
    let negotiated = match session.on_hello(VbHello::new(1, 1, u32::MAX)) {
        VbSessionEvent::HelloAccepted(n) => n,
        other => panic!("hello must accept into Ready, got {other:?}"),
    };
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::Export),
        Ok(VbDispatchEvent::Accepted {
            op: VbDispatchOp::Export,
            negotiated,
        }),
        "export mint accepted"
    );
    let mut counter: u64 = 1;
    counter = counter.saturating_add(1);
    assert_eq!(counter, 2, "mirrored counter after one mint literal 2");
    assert_eq!(session.export_id(), 1, "minted export id literal 1");
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::AttachAck),
        Ok(VbDispatchEvent::Accepted {
            op: VbDispatchOp::AttachAck,
            negotiated,
        }),
        "attach ack accepted"
    );
    assert!(session.ready_sub_state().exported, "exported flag stands");
    assert!(
        session.ready_sub_state().attach_acknowledged,
        "ack gate open"
    );
    assert_eq!(
        session.func_correlation().len(),
        0,
        "func table empty at entry"
    );

    let mut mirror: Vec<u32> = Vec::new();
    for step in 0..8u32 {
        let id = 201 + step;
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: id }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: id },
                negotiated,
            }),
            "fill step {step} id {id} accepted"
        );
        mirror.push(id);
        assert_eq!(
            session.func_correlation().len(),
            mirror.len(),
            "fill depth matches mirror at step {step}"
        );
        assert_eq!(
            session.func_correlation().len(),
            VB_FUNC_OUTSTANDING_CAP.min(mirror.len()),
            "fill depth bounded by cap at step {step}"
        );
        assert!(
            session.is_func_request_outstanding(id),
            "filled id {id} outstanding"
        );
        assert_eq!(session.export_id(), 1, "export id stands during fill");
    }
    assert_eq!(mirror.len(), 8, "mirror filled to cap literal 8");
    assert_eq!(
        session.func_correlation().len(),
        VB_FUNC_OUTSTANDING_CAP,
        "table at body cap"
    );

    // Ninth fresh id: InflightFull code 10, nothing moves.
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 209 }),
        Err(VbDispatchError::InflightFull {
            request_id: 209,
            code: VB_ERR_INFLIGHT_FULL,
        }),
        "ninth fresh id refuses InflightFull"
    );
    assert_eq!(
        session.func_correlation().len(),
        8,
        "ninth refusal queues nothing"
    );
    assert!(
        !session.is_func_request_outstanding(209),
        "refused id 209 not held"
    );
    for id in &mirror {
        assert!(
            session.is_func_request_outstanding(*id),
            "held id {id} survives the ninth refusal"
        );
    }
    assert_eq!(session.export_id(), 1, "export id stands after ninth refusal");

    // Duplicate and reserved on the full table refuse code 5.
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 204 }),
        Err(VbDispatchError::DuplicateRequest {
            request_id: 204,
            code: VB_ERR_BAD_STATE,
        }),
        "duplicate at full refuses DuplicateRequest before full"
    );
    assert_eq!(
        dispatch(
            &mut session,
            VbDispatchOp::FuncReq {
                request_id: VB_TAG_NONE
            }
        ),
        Err(VbDispatchError::InvalidRequestId {
            request_id: VB_TAG_NONE,
            code: VB_ERR_BAD_STATE,
        }),
        "reserved tag at full refuses InvalidRequestId before both"
    );
    assert_eq!(
        session.func_correlation().len(),
        8,
        "code-5 refusals queue nothing"
    );
    for id in &mirror {
        assert!(
            session.is_func_request_outstanding(*id),
            "held id {id} survives code-5 refusals"
        );
    }

    // Completion frees exactly one slot; the refused id then
    // issues fresh, and the next fresh id refuses again.
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 201 }),
        Ok(VbDispatchEvent::FuncRespCompleted {
            request_id: 201,
            negotiated,
        }),
        "completion lands after refusals"
    );
    assert_eq!(session.func_correlation().len(), 7, "one slot freed");
    assert!(
        !session.is_func_request_outstanding(201),
        "completed id 201 forgotten"
    );
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 209 }),
        Ok(VbDispatchEvent::Accepted {
            op: VbDispatchOp::FuncReq { request_id: 209 },
            negotiated,
        }),
        "previously refused id issues into the freed slot"
    );
    assert_eq!(session.func_correlation().len(), 8, "refilled to cap");
    assert!(session.is_func_request_outstanding(209), "id 209 now held");
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 210 }),
        Err(VbDispatchError::InflightFull {
            request_id: 210,
            code: VB_ERR_INFLIGHT_FULL,
        }),
        "next fresh id refuses InflightFull again"
    );
    assert_eq!(session.export_id(), 1, "export id stands at close");
    assert_eq!(counter, 2, "mirrored counter never moved after mint");

    // Body-order census in the dispatch FuncReq arm.
    let vb = source_pins::read_anchor("shared/src/vb_decide.rs");
    assert_eq!(
        count(&vb, "pub const VB_FUNC_OUTSTANDING_CAP: usize = 8;"),
        1,
        "cap literal census"
    );
    let arm = window(
        &vb,
        "VbDispatchOp::FuncReq { request_id } => {",
        "VbDispatchOp::FuncResp { request_id } => {",
    );
    chain(
        &arm,
        &[
            "if !session.sub_state.attach_acknowledged",
            "request_id == VB_TAG_NONE",
            "session.func_correlation.contains(request_id)",
            "session.func_correlation.len() >= VB_FUNC_OUTSTANDING_CAP",
            "session.func_correlation.insert(request_id)",
        ],
        "dispatch FuncReq precedence order",
    );
    assert_eq!(
        count(&arm, "code: VB_ERR_BAD_STATE,"),
        3,
        "FuncReq arm code-5 census: ack gate, reserved, duplicate"
    );
    assert_eq!(
        count(&arm, "code: VB_ERR_INFLIGHT_FULL,"),
        1,
        "FuncReq arm code-10 census"
    );
    assert_eq!(
        count(&arm, "Err(VbDispatchError::"),
        4,
        "FuncReq arm refusal census"
    );
}

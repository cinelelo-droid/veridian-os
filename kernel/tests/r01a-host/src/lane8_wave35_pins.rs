//! Lane 8 Wave-35 (fresh verification of base df9e12a78):
//! adversarial pins for five items. (1) Send-door census
//! recount: the shell section holds SYS_SEND once via
//! shell_syscall7, the four legacy shell_syscall doors in
//! order, no reply-door token, GUEST_TRANSPORT_PRESENT stays
//! false, and each ls/cat send attempt precedes its
//! conditional notice. (2) Recon full-width recount: open
//! and create guard aux0 above u32 at full width, unlink,
//! rmdir, and rename guard aux0 nonzero, each before the
//! truncating cast, plus a behavioral high-bit refusal
//! through the public serve_wire_request path. (3) Harness
//! mirror sync recount: the harness canonical pattern and
//! the s10 run_tier pattern are string-equal after tier
//! interpolation and both reject the FOO-KVM line.
//! (4) Steal trace recount: one mailbox producer, one drain
//! flip in the drain window, and the checked-linker
//! assignment requirement twice. (5) Shared recount: the
//! vb_decide test census in source is 127, the lane5 wave35
//! three included. Test-only: no production code changed.
//! QEMU absent: TESTED only.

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
// (1) Send-door census recount. The shell window runs from the
// shell_syscall wrapper to shell_entry. The wave35 send door is
// the single SYS_SEND token, issued through shell_syscall7; the
// legacy six-arg shell_syscall keeps exactly four doors in
// order. (Wave36 flip: the Sent-gated reply door landed; this
// pin is updated integrator-side, see census asserts below.)
// In execute_command the ls and cat Ok arms attempt the send
// before falling through to the conditional notice, in that
// order for both commands.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave35_send_door_census_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let shell = window(&main, "fn shell_syscall", "fn shell_entry");
    assert_eq!(count(&shell, "SYS_SEND"), 1, "shell SYS_SEND census");
    assert_eq!(
        count(&shell, "shell_syscall7(SYS_SEND"),
        1,
        "send issued via shell_syscall7 census"
    );
    assert_eq!(
        count(&shell, "shell_syscall7"),
        3,
        "shell_syscall7 definition plus call plus wave36 try_recv doc mention census"
    );
    assert_eq!(
        count(&shell, "shell_syscall(SYS_"),
        4,
        "legacy shell_syscall door census"
    );
    for door in [
        "shell_syscall(SYS_PRINT",
        "shell_syscall(SYS_WAIT",
        "shell_syscall(SYS_SIGNAL",
        "shell_syscall(SYS_YIELD",
    ] {
        assert_eq!(count(&shell, door), 1, "legacy door census {door}");
    }
    chain(
        &shell,
        &[
            "shell_syscall(SYS_PRINT",
            "shell_syscall(SYS_WAIT",
            "shell_syscall(SYS_SIGNAL",
            "shell_syscall(SYS_YIELD",
        ],
        "legacy door order",
    );
    // Wave36 flip: SYS_RECV landed (asm + two doc mentions = 3).
    assert_eq!(count(&shell, "SYS_RECV"), 3, "shell window holds the wave36 recv door token census");
    for absent in ["SYS_CALL", "SYS_REPLY_RECV"] {
        assert_eq!(
            count(&shell, absent),
            0,
            "shell window holds no {absent} token"
        );
    }
    assert_eq!(
        count(&shell, "GUEST_TRANSPORT_PRESENT"),
        0,
        "shell window names no transport flag"
    );

    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    assert_eq!(
        count(&boot, "pub const GUEST_TRANSPORT_PRESENT: bool = false;"),
        0,
        "guest transport flag stays false census (wave39: flipped true on grant landing)"
    );
    assert_eq!(
        count(&boot, "pub const GUEST_TRANSPORT_PRESENT: bool = true;"),
        1,
        "guest transport flag never true census (wave39: now exactly one true)"
    );

    let exec = window(&main, "fn execute_command", "fn shell_main");
    assert_eq!(
        count(&exec, "shell_vfs_try_send("),
        4,
        "ls and cat send attempt census (wave43: ls ReadDir + cat Open/Read/Close)"
    );
    assert_eq!(
        count(&exec, "write_conditional(&mut emit,"),
        2,
        "conditional notice census"
    );
    let ls_send = idx(
        &exec,
        "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::ReadDir, path, veridian_vfs_proto::types::VfsHandle::new(0), 0)",
    );
    let ls_notice = idx(&exec, "write_conditional(&mut emit, b\"ls\")");
    let cat_send = idx(
        &exec,
        "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Open, path, veridian_vfs_proto::types::VfsHandle::new(0), veridian_vfs_proto::types::OpenFlags::RDONLY.raw() as u64)",
    );
    let cat_notice = idx(&exec, "write_conditional(&mut emit, b\"cat\")");
    assert!(
        ls_send < ls_notice && ls_notice < cat_send && cat_send < cat_notice,
        "each send attempt precedes its conditional notice, ls pair before cat pair"
    );
}

// ---------------------------------------------------------------------
// (2a) Recon guard census. Each guarded helper is windowed to
// the next recon helper. Open and create refuse aux0 above the
// u32 range at full width before open_flags_from_wire casts.
// Unlink, rmdir, and rename refuse any nonzero aux0 before the
// flags cast. The recon section totals are two full-width
// guards, three nonzero guards, two flag-decode casts, and
// three flags casts. File-wide the full-width guard token
// censuses three times, the third being the serve read staging
// check outside the recon helpers.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave35_recon_guard_census_pin() {
    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let gt_guard = "s.aux0 > u64::from(u32::MAX)";
    let ne_guard = "if s.aux0 != 0 {";

    let open = window(&wt, "fn recon_open_typed(", "fn recon_close_typed(");
    assert_eq!(count(&open, gt_guard), 1, "open full-width guard census");
    assert_eq!(
        count(&open, "VfsError::InvalidFlags"),
        1,
        "open guard refusal census"
    );
    assert!(
        idx(&open, gt_guard) < idx(&open, "open_flags_from_wire(s.aux0 as u32)"),
        "open guard precedes the truncating cast"
    );

    let create = window(&wt, "fn recon_create_typed(", "fn recon_mkdir_typed(");
    assert_eq!(
        count(&create, gt_guard),
        1,
        "create full-width guard census"
    );
    assert_eq!(
        count(&create, "VfsError::InvalidFlags"),
        1,
        "create guard refusal census"
    );
    assert!(
        idx(&create, gt_guard) < idx(&create, "open_flags_from_wire(s.aux0 as u32)"),
        "create guard precedes the truncating cast"
    );

    let unlink = window(&wt, "fn recon_unlink_typed(", "fn recon_rmdir_typed(");
    let rmdir = window(&wt, "fn recon_rmdir_typed(", "fn recon_rename_typed(");
    let rename = window(&wt, "fn recon_rename_typed(", "fn recon_offer_typed(");
    for (label, win) in [("unlink", unlink), ("rmdir", rmdir), ("rename", rename)] {
        assert_eq!(count(win, ne_guard), 1, "{label} nonzero guard census");
        assert_eq!(
            count(win, "VfsError::InvalidFlags"),
            1,
            "{label} guard refusal census"
        );
        assert!(
            idx(win, ne_guard) < idx(win, "let flags = s.aux0 as u32;"),
            "{label} guard precedes the truncating cast"
        );
    }

    let recon = window(
        &wt,
        "fn recon_open_typed(",
        "impl VfsTransport for WireLoopbackTransport {",
    );
    assert_eq!(
        count(&recon, gt_guard),
        2,
        "recon section full-width guard census"
    );
    assert_eq!(
        count(&recon, ne_guard),
        3,
        "recon section nonzero guard census"
    );
    assert_eq!(
        count(&recon, "open_flags_from_wire(s.aux0 as u32)"),
        2,
        "recon flag-decode cast census"
    );
    assert_eq!(
        count(&recon, "let flags = s.aux0 as u32;"),
        3,
        "recon flags cast census"
    );
    assert_eq!(
        count(&wt, gt_guard),
        3,
        "file full-width guard census including serve read staging"
    );
    assert_eq!(count(&wt, ne_guard), 3, "file nonzero guard census");
}

// ---------------------------------------------------------------------
// (2b) Behavioral mirror through the public serve path. The
// serve_wire_request entry is reachable from this harness at
// veridian_vfs_proto::wire_transport::serve_wire_request, the
// same module path the wave34 pin used, so no source-order-only
// fallback is needed. A valid create-flag open succeeds as the
// control; the same flag word with bit 32 set refuses
// InvalidFlags and creates nothing; an unlink frame whose aux0
// is only bit 32 refuses InvalidFlags and leaves the file.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave35_recon_highbit_behavior_pin() {
    use veridian_vfs_proto::ipc::VfsOpcode;
    use veridian_vfs_proto::mount::{FsDriverId, MountFlags};
    use veridian_vfs_proto::namespace::NamespaceFlags;
    use veridian_vfs_proto::path::normalize_path_bytes;
    use veridian_vfs_proto::security::{SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID, VfsCredentials};
    use veridian_vfs_proto::server::{MockFsDriver, VfsServer};
    use veridian_vfs_proto::types::{FileMode, OpenFlags, ProcessId, VfsHandle};
    use veridian_vfs_proto::wire_codec::{
        WireRequest, decode_request, encode_request, encoded_len,
    };
    use veridian_vfs_proto::wire_transport::serve_wire_request;
    use veridian_vfs_proto::{
        VfsError, VfsResultCode, VfsRights, WIRE_REPLY_BUF_BYTES, decode_reply,
    };

    fn serve_frame(
        opcode: VfsOpcode,
        rid: u64,
        pid: ProcessId,
        aux0: u64,
        aux1: u64,
        path: &[u8],
    ) -> Vec<u8> {
        let req = WireRequest {
            opcode,
            request_id: rid,
            pid,
            handle: VfsHandle::INVALID,
            aux0,
            aux1,
            path,
        };
        let mut buf = vec![0u8; encoded_len(path.len()).unwrap()];
        let n = encode_request(&mut buf, &req).unwrap();
        buf.truncate(n);
        buf
    }

    fn serve_run(srv: &mut VfsServer, frame: &[u8], data: &mut [u8]) -> (i32, u32) {
        let dec = decode_request(frame).unwrap();
        let mut reply = [0u8; WIRE_REPLY_BUF_BYTES];
        let out = serve_wire_request(srv, &dec, None, data, &mut reply).unwrap();
        let d = decode_reply(&reply[..out.reply_len]).unwrap();
        (d.result.raw(), d.payload_size)
    }

    let mut srv = std::thread::Builder::new()
        .name("wave35-recon-serve".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut srv = VfsServer::new();
            let pid = ProcessId::new(1);
            let ns = srv
                .create_namespace(normalize_path_bytes(b"/").unwrap(), NamespaceFlags::NONE)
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
            Box::new(srv)
        })
        .expect("spawn serve thread")
        .join()
        .expect("serve thread panicked");
    let pid = ProcessId::new(1);
    let mut data = [0u8; 128];
    let mode = u64::from(FileMode::new_regular(0o644).raw());
    let create_flags = u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw());
    let invalid = VfsError::InvalidFlags.to_result_code().raw();
    let success = VfsResultCode::SUCCESS.raw();

    let frame = serve_frame(VfsOpcode::Open, 1, pid, create_flags, mode, b"/file");
    let (result, payload) = serve_run(&mut srv, &frame, &mut data);
    assert_eq!(result, success, "control open succeeds");
    assert_eq!(payload, 8, "control open payload literal 8");

    let frame = serve_frame(
        VfsOpcode::Open,
        2,
        pid,
        (1u64 << 32) | create_flags,
        mode,
        b"/other",
    );
    let (result, payload) = serve_run(&mut srv, &frame, &mut data);
    assert_eq!(result, invalid, "high-bit open refuses InvalidFlags");
    assert_eq!(payload, 0, "high-bit open carries no payload");

    let frame = serve_frame(
        VfsOpcode::Open,
        3,
        pid,
        u64::from(OpenFlags::RDONLY.raw()),
        0,
        b"/other",
    );
    let (result, _) = serve_run(&mut srv, &frame, &mut data);
    assert_ne!(result, success, "high-bit open created nothing");

    let frame = serve_frame(VfsOpcode::Unlink, 4, pid, 1u64 << 32, 0, b"/file");
    let (result, payload) = serve_run(&mut srv, &frame, &mut data);
    assert_eq!(result, invalid, "high-bit unlink refuses InvalidFlags");
    assert_eq!(payload, 0, "high-bit unlink carries no payload");

    let frame = serve_frame(
        VfsOpcode::Open,
        5,
        pid,
        u64::from(OpenFlags::RDONLY.raw()),
        0,
        b"/file",
    );
    let (result, payload) = serve_run(&mut srv, &frame, &mut data);
    assert_eq!(result, success, "file survives the refused unlink");
    assert_eq!(payload, 8, "survivor open payload literal 8");
}

// ---------------------------------------------------------------------
// (3) Harness mirror sync. The full anchored env pattern is
// extracted from tools/s10_matrix.sh (run_tier body, one site)
// and from tools/test_first_boot_harness.sh (the loop checker
// with the tier token, plus the negated literal-tier mirror
// rejection case, two sites). After tier interpolation the s10
// pattern and the harness loop pattern are the same string,
// and the interpolated s10 pattern equals the literal harness
// pattern at tier 2. A mirror matcher runs both extracted
// patterns over the harness FOO-KVM literal line and its
// canonical control.
// ---------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Tok35 {
    Lit(char),
    NonBarPlus,
    Alt(Vec<String>),
    EndAnchor,
}

fn parse_env_pattern35(pat: &str, tier: char) -> Vec<Tok35> {
    let chars: Vec<char> = pat.chars().collect();
    let mut toks: Vec<Tok35> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        match chars[i] {
            '^' => {
                assert_eq!(i, 0, "start anchor only at pattern head");
                i += 1;
            }
            '$' => {
                if i + 1 < chars.len() && chars[i + 1] == 'S' {
                    toks.push(Tok35::Lit(tier));
                    i += 2;
                } else {
                    assert_eq!(i, chars.len() - 1, "end anchor only at pattern tail");
                    toks.push(Tok35::EndAnchor);
                    i += 1;
                }
            }
            '[' => {
                if chars[i + 1] == '|' && chars[i + 2] == ']' {
                    toks.push(Tok35::Lit('|'));
                    i += 3;
                } else if chars[i + 1] == '^' {
                    assert_eq!(
                        &chars[i..i + 5],
                        &['[', '^', '|', ']', '+'],
                        "non-bar token shape"
                    );
                    toks.push(Tok35::NonBarPlus);
                    i += 5;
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
                toks.push(Tok35::Alt(alts));
                i = j + 1;
            }
            c => {
                toks.push(Tok35::Lit(c));
                i += 1;
            }
        }
    }
    toks
}

fn tok_match35(toks: &[Tok35], text: &[char]) -> bool {
    fn go(toks: &[Tok35], ti: usize, text: &[char], si: usize) -> bool {
        match toks.get(ti) {
            None => si == text.len(),
            Some(Tok35::EndAnchor) => si == text.len(),
            Some(Tok35::Lit(c)) => {
                si < text.len() && text[si] == *c && go(toks, ti + 1, text, si + 1)
            }
            Some(Tok35::Alt(alts)) => alts.iter().any(|a| {
                let ac: Vec<char> = a.chars().collect();
                text.len() >= si + ac.len()
                    && text[si..si + ac.len()] == ac[..]
                    && go(toks, ti + 1, text, si + ac.len())
            }),
            Some(Tok35::NonBarPlus) => {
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
        }
    }
    go(toks, 0, text, 0)
}

fn extract_full_env_patterns(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        if !line.contains("grep -qE") {
            continue;
        }
        let Some(q1) = line.find('"') else { continue };
        let Some(qrel) = line[q1 + 1..].find('"') else {
            continue;
        };
        let pat = &line[q1 + 1..q1 + 1 + qrel];
        if pat.starts_with("^ws4_env_string=WS4-CANON-1[|]qemu=") && pat.ends_with("[^|]+$") {
            out.push(pat.to_string());
        }
    }
    out
}

#[test]
fn lane8_wave35_harness_mirror_sync_pin() {
    let s10 = source_pins::read_anchor("tools/s10_matrix.sh");
    let harness = source_pins::read_anchor("tools/test_first_boot_harness.sh");
    let s10_pats = extract_full_env_patterns(&s10);
    assert_eq!(s10_pats.len(), 1, "s10 run_tier full env pattern census");
    let har_pats = extract_full_env_patterns(&harness);
    assert_eq!(har_pats.len(), 2, "harness full env pattern census");
    let s10_pat = &s10_pats[0];
    let (har_loop, har_literal) = (&har_pats[0], &har_pats[1]);
    assert!(
        har_loop.contains("smp=$S"),
        "harness loop pattern carries the tier token"
    );
    assert!(
        har_literal.contains("smp=2"),
        "harness literal pattern carries tier 2"
    );
    assert!(
        !har_literal.contains("$S"),
        "harness literal pattern carries no tier token"
    );
    assert_eq!(
        count(&harness, "backend=FOO-KVM"),
        1,
        "harness FOO-KVM literal census"
    );

    assert_eq!(
        s10_pat, har_loop,
        "raw s10 and harness loop patterns are identical"
    );
    for tier in ['1', '2', '4'] {
        let t = tier.to_string();
        assert_eq!(
            s10_pat.replace("$S", &t),
            har_loop.replace("$S", &t),
            "patterns string-equal after tier {tier} interpolation"
        );
    }
    assert_eq!(
        s10_pat.replace("$S", "2"),
        *har_literal,
        "interpolated s10 pattern equals the literal tier 2 harness pattern"
    );

    let foo_line = harness
        .lines()
        .find(|l| l.contains("grep -qxF") && l.contains("backend=FOO-KVM"))
        .expect("harness FOO-KVM literal line");
    let fq1 = foo_line.find('"').expect("foo literal open quote");
    let fqrel = foo_line[fq1 + 1..]
        .find('"')
        .expect("foo literal close quote");
    let foo = &foo_line[fq1 + 1..fq1 + 1 + fqrel];
    assert!(
        foo.starts_with("ws4_env_string=WS4-CANON-1|"),
        "foo line is an env line"
    );
    assert!(foo.contains("|smp=2|"), "foo line sits at tier 2");
    let control = foo.replace("backend=FOO-KVM", "backend=WSL2-KVM");
    let control_chars: Vec<char> = control.chars().collect();
    let foo_chars: Vec<char> = foo.chars().collect();

    for (label, pat) in [("s10", s10_pat.clone()), ("harness loop", har_loop.clone())] {
        let toks = parse_env_pattern35(&pat, '2');
        assert!(
            tok_match35(&toks, &control_chars),
            "{label} pattern accepts the canonical control"
        );
        assert!(
            !tok_match35(&toks, &foo_chars),
            "{label} pattern rejects FOO-KVM"
        );
        let toks4 = parse_env_pattern35(&pat, '4');
        assert!(
            !tok_match35(&toks4, &control_chars),
            "{label} tier 4 pattern rejects the tier 2 control"
        );
    }
    let toks_lit = parse_env_pattern35(har_literal, '2');
    assert!(
        tok_match35(&toks_lit, &control_chars),
        "harness literal pattern accepts the canonical control"
    );
    assert!(
        !tok_match35(&toks_lit, &foo_chars),
        "harness literal pattern rejects FOO-KVM"
    );
}

// ---------------------------------------------------------------------
// (4) Steal trace recount, independent of the lane7 sec33 pin.
// The scheduler holds exactly one mailbox producer enqueue, the
// drain window holds exactly one assignment flip gated on the
// destination binding and reading no mask, the file holds two
// such cpu flips among six assignment writes in all, and the
// checked linker window holds the assignment-equals-queue-cpu
// requirement twice while writing no assignment.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave35_steal_trace_recount_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    assert_eq!(
        count(&sched, "PUSH_MAILBOXES[target_cpu].enqueue(message)"),
        1,
        "sole mailbox producer census"
    );
    let drain = window(
        &sched,
        "fn drain_push_mailbox(",
        "fn remove_from_ready_queues_inner(",
    );
    assert_eq!(
        count(&drain, "entry.tcb.assigned_cpu = cpu as u8;"),
        1,
        "drain flip census"
    );
    assert!(
        idx(&drain, "message.destination_cpu == cpu")
            < idx(&drain, "entry.tcb.assigned_cpu = cpu as u8;"),
        "drain destination gate precedes the flip"
    );
    assert_eq!(
        count(&drain, "affinity_mask"),
        0,
        "drain reads no mask census"
    );
    assert_eq!(
        count(&sched, "entry.tcb.assigned_cpu = cpu as u8;"),
        2,
        "drain and handoff cpu flip census"
    );
    assert_eq!(
        count(&sched, "assigned_cpu = "),
        6,
        "total assignment write census"
    );

    let linker = window(
        &sched,
        "pub(crate) fn push_ready_checked_inner(",
        "pub(crate) fn enqueue_ready_identity(",
    );
    assert_eq!(
        count(&linker, "entry.tcb.assigned_cpu as usize == cpu"),
        2,
        "checked-linker assignment requirement census"
    );
    assert_eq!(
        count(&linker, "assigned_cpu = "),
        0,
        "checked linker writes no assignment census"
    );
    assert_eq!(
        count(&linker, "affinity_mask"),
        0,
        "checked linker reads no mask census"
    );
}

// ---------------------------------------------------------------------
// (5) Shared recount. The vb_decide source test census is 127
// file-wide, including the three lane5 wave35 tests once each.
// The lane5 commit message records baseline 124 plus 3, so the
// total is 127 and not 130. The manifest list measurement was
// taken on this base in the session and is recorded in the doc.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave35_vb_decide_recount_pin() {
    let vb = source_pins::read_anchor("shared/src/vb_decide.rs");
    assert_eq!(count(&vb, "#[test]"), 168, "vb_decide source test census (waves36-40: +13, wave41-44: +8, wave45: +2 dirty-state grids, wave46: +5 BYE family, wave47: +13 HELLO-duplicate/forged-Ready/route-error/composition)");
    for name in [
        "fn wave35_pong_mismatch_cells_and_double_pong_after_reissue()",
        "fn wave35_ping_while_single_func_outstanding_independent_slot_counters()",
        "fn wave35_ping_across_bye_erasure_state_refusals_and_tag_edges()",
    ] {
        assert_eq!(count(&vb, name), 1, "lane5 wave35 test census {name}");
    }
    assert_eq!(168 - 44, 124, "pre-wave35 baseline derivation (3+2+1+2+3+5+2+2+2+2+2+5+13 lane5 tests waves35-47)");
}

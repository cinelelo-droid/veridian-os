//! Lane 8 Wave-32 (fresh verification of base 90f415121):
//! adversarial pins for five items. (1) Retained-task shape:
//! one VFS_SERVER_RETAINED store moving the constructed server
//! into the static, SpawnTask arm order retype, create,
//! configure, start, an entry recv loop with zero send sites,
//! one Grant/MarkReady SeamBlocked arm, and the shell section
//! still holding exactly four syscall doors with no SYS_SEND
//! path. (2) Wire ceiling recount: frame counts for the maximal
//! two-path request, the maximal 4096-byte data payload, and
//! the maximal reply, recomputed from codec constants and
//! compared with the production pin literals 130, 129, 5.
//! (3) Overflow order recount: first-occurrence indices placing
//! the TCB preflight, mapped refusal, range preflight, and
//! Phase-2 clearing in that order inside destroy_cspace.
//! (4) Attach counter spot recount: the mint counter mirrored
//! through attach and detach cycles 0, 1, 2 against body-rule
//! census and per-step literals. (5) Harness derivation
//! recount: 21 textual ok sites deriving 50 executions (19
//! singles plus a 7-run rc loop plus 24 grid cases), matching
//! the independent bash run recorded in the verify doc.
//! Test-only: no production code changed. QEMU absent:
//! TESTED only.

use crate::source_pins;

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist after offset {from}"))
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
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist"))
}

// ---------------------------------------------------------------------
// (1) Retained-task shape. Boot window is boot_vfs_server up to
// sender_loop. Entry window is vfs_server_thread_entry up to
// boot_vfs_server. Spawn window is the SpawnTask arm up to the
// seam arm. Shell window is shell_syscall up to shell_entry.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave32_retained_shape_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let boot = window(&main, "fn boot_vfs_server()", "fn sender_loop");
    // Wave47: setup_vfs_server_stack (with its own returns) now
    // sits between entry and boot_vfs_server; entry window ends
    // at that helper's doc so "entry never returns" stays exact.
    assert_eq!(count(&main, "fn setup_vfs_server_stack() -> bool {"), 1, "vfs stack setup helper census (wave47)");
    let entry = window(
        &main,
        "fn vfs_server_thread_entry()",
        "/// Boot-section VFS wiring",
    );
    let spawn = window(
        &boot,
        "Step::SpawnTask => match retained_server.take() {",
        "Step::GrantShellCap => {",
    );

    // Retained static census: one declaration, one entry read,
    // one store into the static, three name occurrences total.
    assert_eq!(
        count(&main, "static mut VFS_SERVER_RETAINED: Option<veridian_vfs_proto::server::VfsServer> = None;"),
        1,
        "retained static declaration census"
    );
    assert_eq!(count(&main, "VFS_SERVER_RETAINED"), 3, "retained name census: declaration, entry read, store");
    assert_eq!(
        count(&main, "*core::ptr::addr_of_mut!(VFS_SERVER_RETAINED) = Some(server);"),
        1,
        "retained store census in main"
    );
    assert_eq!(
        count(&boot, "*core::ptr::addr_of_mut!(VFS_SERVER_RETAINED) = Some(server);"),
        1,
        "retained store census in boot window"
    );
    assert_eq!(
        count(&entry, "addr_of_mut!(VFS_SERVER_RETAINED)"),
        0,
        "entry retained-read census (wave37: entry delegates to vfs_server_serve_one)"
    );
    assert_eq!(
        count(&boot, "let mut retained_server: Option<VfsServer> = None;"),
        1,
        "local retained slot declaration census"
    );
    assert_eq!(count(&boot, "retained_server = Some(server);"), 1, "construction hands the server to the local slot once");
    assert_eq!(count(&boot, "retained_server.take()"), 1, "spawn step takes the local slot once");
    assert!(idx(&boot, "init_heap_once();") < idx(&boot, "VfsServer::new()"), "heap initializes before construction");
    assert_eq!(count(&boot, "let mut server = VfsServer::new();"), 1, "single server construction in boot");
    assert!(idx(&spawn, "retained_server.take()") < idx(&spawn, "*core::ptr::addr_of_mut!(VFS_SERVER_RETAINED) = Some(server);"), "spawn takes the local slot before storing the static");

    // SpawnTask arm order: retype, create, configure (entry
    // pointer inside), start; the vfs TCB slot is named four
    // times, once per step, and the arm holds no seam token.
    assert_eq!(count(&spawn, "retype_tcb(vfs_boot::CPTR_VFS_TCB)"), 1, "spawn retype census");
    assert_eq!(count(&spawn, "tcb_create(vfs_boot::CPTR_VFS_TCB, 7)"), 1, "spawn create census");
    assert_eq!(count(&spawn, "tcb_configure("), 1, "spawn configure census");
    assert_eq!(count(&spawn, "vfs_server_thread_entry as *const () as u64"), 1, "spawn entry pointer census");
    assert_eq!(count(&spawn, "tcb_start(vfs_boot::CPTR_VFS_TCB)"), 1, "spawn start census");
    assert_eq!(count(&spawn, "CPTR_VFS_TCB"), 4, "spawn arm names the vfs TCB slot once per step");
    assert!(idx(&spawn, "retype_tcb(vfs_boot::CPTR_VFS_TCB)") < idx(&spawn, "tcb_create(vfs_boot::CPTR_VFS_TCB, 7)"), "order: retype before create");
    assert!(idx(&spawn, "tcb_create(vfs_boot::CPTR_VFS_TCB, 7)") < idx(&spawn, "tcb_configure("), "order: create before configure");
    assert!(idx(&spawn, "tcb_configure(") < idx(&spawn, "vfs_server_thread_entry as *const () as u64"), "order: entry pointer inside configure");
    assert!(idx(&spawn, "vfs_server_thread_entry as *const () as u64") < idx(&spawn, "tcb_start(vfs_boot::CPTR_VFS_TCB)"), "order: configure before start");
    assert_eq!(count(&spawn, "SeamBlocked"), 1, "spawn window holds only the grant-arm doc mention (wave39)");

    // Entry loop shape (wave37 flip): entry is a thin never-return
    // loop delegating to vfs_server_serve_one, which owns the
    // retained read, request-endpoint recvs, serve dispatch and
    // reply-endpoint sends. Every serve_one refusal yields+returns.
    assert_eq!(count(&main, "extern \"C\" fn vfs_server_thread_entry() -> !"), 1, "entry definition census");
    assert_eq!(count(&entry, "loop {"), 1, "entry recv loop census");
    assert_eq!(count(&entry, "vfs_server_serve_one()"), 1, "entry delegation census (wave37)");
    assert_eq!(count(&entry, "yield_now();"), 1, "entry yield census");
    assert_eq!(count(&entry, "return"), 0, "entry never returns");
    assert_eq!(count(&entry, "shell_syscall"), 0, "entry holds no shell syscall door");
    let serve = window(&main, "fn vfs_server_serve_one()", "fn vfs_server_thread_entry()");
    assert_eq!(count(&serve, "addr_of_mut!(VFS_SERVER_RETAINED)"), 1, "serve_one retained-read census (wave37)");
    assert_eq!(count(&serve, "recv_word(vfs_boot::VFS_SERVER_RECV_SLOT"), 2, "serve_one request recv census (wave37: first + batch frames; wave46: server-local slot)");
    assert_eq!(count(&serve, "serve_wire_request("), 1, "serve_one dispatch census (wave37)");
    assert_eq!(count(&serve, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT"), 2, "serve_one reply send census (wave40: reply + Read trailer; wave46: server-local slot)");
    assert_eq!(count(&serve, "yield_now();"), 15, "serve_one refusal yield census (wave40: +5 trailer-leg)");
    assert!(idx(&entry, "loop {") < idx(&entry, "vfs_server_serve_one()") && idx(&entry, "vfs_server_serve_one()") < idx(&entry, "yield_now();"), "entry loop order: serve then yield");

    // Grant landed wave39: combined seam arm gone; the single
    // SeamBlocked outcome is now the grant-refusal fallback.
    assert_eq!(count(&main, "StepOutcome::SeamBlocked"), 1, "executor SeamBlocked census (grant fallback, wave39)");
    assert_eq!(
        count(&main, "Step::GrantShellCap | Step::MarkReady => StepOutcome::SeamBlocked"),
        0,
        "grant/ready seam arm census in main (wave39: landed)"
    );
    assert_eq!(
        count(&boot, "Step::GrantShellCap | Step::MarkReady => StepOutcome::SeamBlocked"),
        0,
        "grant/ready seam arm census in boot window (wave39: landed)"
    );

    // HANDOFF recount: the shell section holds exactly four
    // legacy doors in order (wave35 flip: plus the send-only
    // SYS_SEND door via shell_syscall7; still no reply door).
    let shell = window(&main, "fn shell_syscall", "fn shell_entry");
    assert_eq!(count(&shell, "shell_syscall(SYS_"), 4, "shell syscall door census");
    for door in ["shell_syscall(SYS_PRINT", "shell_syscall(SYS_WAIT", "shell_syscall(SYS_SIGNAL", "shell_syscall(SYS_YIELD"] {
        assert_eq!(count(&shell, door), 1, "shell door census");
    }
    assert!(idx(&shell, "shell_syscall(SYS_PRINT") < idx(&shell, "shell_syscall(SYS_WAIT"), "shell door order print before wait");
    assert!(idx(&shell, "shell_syscall(SYS_WAIT") < idx(&shell, "shell_syscall(SYS_SIGNAL"), "shell door order wait before signal");
    assert!(idx(&shell, "shell_syscall(SYS_SIGNAL") < idx(&shell, "shell_syscall(SYS_YIELD"), "shell door order signal before yield");
    assert_eq!(count(&shell, "SYS_SEND"), 1, "shell section holds the wave35 send door only");
    // Wave36 flip: the reply door landed too (Sent-gated SYS_RECV
    // attempt; token census 3 = one asm use + two doc mentions).
    assert_eq!(count(&shell, "SYS_RECV"), 3, "shell section holds the wave36 recv door (asm + doc mentions)");
    for absent in ["SYS_CALL", "SYS_REPLY_RECV"] {
        assert_eq!(count(&shell, absent), 0, "shell section holds no call/reply-recv IPC door");
    }
}

// ---------------------------------------------------------------------
// (2) Wire ceiling recount. Frame counts recomputed from the
// exported codec constants with plain padding arithmetic (no
// production length functions), then tied to the buffer caps
// and to the production pin literals in wire_transport.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave32_wire_ceiling_pin() {
    use veridian_vfs_proto::{
        WIRE_DATA_BUF_BYTES, WIRE_DATA_CHUNK_PAYLOAD_MAX, WIRE_DATA_MAX_LEN, WIRE_FRAME_BYTES,
        WIRE_FRAME_WORDS, WIRE_MAX_PATH_LEN, WIRE_REPLY_BUF_BYTES, WIRE_REPLY_MAX_PAYLOAD,
        WIRE_REQUEST_BUF_BYTES,
    };

    assert_eq!(WIRE_FRAME_WORDS, 8, "guest ceiling is eight words per send");
    assert_eq!(WIRE_FRAME_BYTES, 64, "frame bytes literal");
    assert_eq!(WIRE_FRAME_BYTES, WIRE_FRAME_WORDS * 8, "frame bytes are eight little-endian words");
    assert_eq!(WIRE_MAX_PATH_LEN, 4096, "path cap literal");
    assert_eq!(WIRE_DATA_MAX_LEN, 4096, "data cap literal");
    assert_eq!(WIRE_DATA_CHUNK_PAYLOAD_MAX, 64, "one payload frame per chunk");
    assert_eq!(WIRE_REPLY_MAX_PAYLOAD, 256, "reply payload cap literal");

    fn padded(n: usize, fb: usize) -> usize {
        (n + fb - 1) / fb * fb
    }

    // Maximal two-path request: header frame plus padded path,
    // twice (both paths at the cap).
    let fb = WIRE_FRAME_BYTES;
    let single = fb + padded(WIRE_MAX_PATH_LEN, fb);
    assert_eq!(single, 4160, "single-path maximal encoded bytes");
    assert_eq!(single / fb, 65, "single-path maximal frames");
    let two_path = single + single;
    assert_eq!(two_path, 8320, "two-path maximal encoded bytes");
    assert_eq!(two_path / fb, 130, "two-path maximal frame count");
    assert_eq!(WIRE_REQUEST_BUF_BYTES, 8320, "request buffer cap literal");
    assert_eq!(WIRE_REQUEST_BUF_BYTES, two_path, "request buffer holds the maximal two-path message exactly");
    assert_eq!((two_path / fb) * WIRE_FRAME_WORDS, 1040, "two-path maximal word-send count");

    // Maximal data payload: one trailer frame plus a header
    // frame and a payload frame per 64-byte chunk.
    assert_eq!(WIRE_DATA_MAX_LEN % WIRE_DATA_CHUNK_PAYLOAD_MAX, 0, "data cap is a whole number of chunks");
    let chunks = WIRE_DATA_MAX_LEN / WIRE_DATA_CHUNK_PAYLOAD_MAX;
    assert_eq!(chunks, 64, "maximal data chunk count");
    let data_frames = 1 + 2 * chunks;
    assert_eq!(data_frames, 129, "maximal data frame count");
    assert_eq!(data_frames * fb, 8256, "maximal data encoded bytes");
    assert_eq!(WIRE_DATA_BUF_BYTES, 8256, "data buffer cap literal");
    assert_eq!(WIRE_DATA_BUF_BYTES, data_frames * fb, "data buffer holds the maximal data message exactly");
    assert_eq!(data_frames * WIRE_FRAME_WORDS, 1032, "maximal data word-send count");

    // Maximal reply: header frame plus the padded payload cap.
    let reply_bytes = fb + padded(WIRE_REPLY_MAX_PAYLOAD, fb);
    assert_eq!(reply_bytes, 320, "maximal reply encoded bytes");
    assert_eq!(reply_bytes / fb, 5, "maximal reply frame count");
    assert_eq!(WIRE_REPLY_BUF_BYTES, 320, "reply buffer cap literal");
    assert_eq!(WIRE_REPLY_BUF_BYTES, reply_bytes, "reply buffer holds the maximal reply exactly");
    assert_eq!((reply_bytes / fb) * WIRE_FRAME_WORDS, 40, "maximal reply word-send count");

    // Production pin literals in wire_transport must agree with
    // the recomputed counts, one each for request, data, reply.
    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    assert_eq!(count(&wt, "fn wire_frames_respect_guest_eight_word_send_ceiling"), 1, "production ceiling pin census");
    assert_eq!(count(&wt, "assert_eq!(req_frames, 130"), 1, "production pin literal: request frames 130");
    assert_eq!(count(&wt, "assert_eq!(data_frames, 129"), 1, "production pin literal: data frames 129");
    assert_eq!(count(&wt, "assert_eq!(reply_frames, 5"), 1, "production pin literal: reply frames 5");
    assert_eq!(count(&wt, "pub const WIRE_REQUEST_BUF_BYTES: usize = 8320;"), 1, "request buffer literal census");
    assert_eq!(count(&wt, "pub const WIRE_DATA_BUF_BYTES: usize = 8256;"), 1, "data buffer literal census");
    assert_eq!(count(&wt, "pub const WIRE_REPLY_BUF_BYTES: usize = 320;"), 1, "reply buffer literal census");
    assert_eq!(count(&wt, "pub const WIRE_REPLY_MAX_PAYLOAD: usize = 256;"), 1, "reply payload cap literal census");
    let wc = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_codec.rs");
    assert_eq!(count(&wc, "pub const WIRE_FRAME_WORDS: usize = 8;"), 1, "frame words literal census");
}

// ---------------------------------------------------------------------
// (3) Overflow order recount. First-occurrence indices inside
// destroy_cspace, searched independently here: TCB preflight
// first, then candidate collection overflow, mapped refusal,
// range preflight, Phase-2 clearing last. The TCB refusal
// string occurs twice; its second occurrence is the post-clear
// recheck after slot clearing.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave32_overflow_order_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = window(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");

    let tcb = "cspace still owns a TCB object (A3 ordering)";
    let overflow = "cspace object overflow";
    let mapped = "frame still mapped (unmap before cspace destroy)";
    let range = "untyped range overflow";

    assert_eq!(count(&destroy, tcb), 2, "TCB refusal census: preflight plus post-clear recheck");
    assert_eq!(count(&destroy, overflow), 1, "candidate overflow refusal census");
    assert_eq!(count(&destroy, mapped), 1, "mapped refusal census");
    assert_eq!(count(&destroy, range), 2, "range refusal census: preflight plus Phase-3 defense");
    assert_eq!(count(&destroy, "let mut candidates:"), 1, "candidate collection census");
    assert_eq!(count(&destroy, "// Phase 2:"), 1, "Phase-2 clearing census");
    assert_eq!(count(&destroy, ".remove(i)"), 1, "slot clearing census");

    let tcb_at = idx(&destroy, tcb);
    let cands_at = idx(&destroy, "let mut candidates:");
    let overflow_at = idx(&destroy, overflow);
    let mapped_at = idx(&destroy, mapped);
    let range_at = idx(&destroy, range);
    let phase2_at = idx(&destroy, "// Phase 2:");
    let clearing_at = idx(&destroy, ".remove(i)");
    assert!(tcb_at < cands_at && cands_at < overflow_at, "order: TCB preflight, collection, overflow inside collection");
    assert!(overflow_at < mapped_at, "order: candidate overflow before mapped refusal");
    assert!(mapped_at < range_at, "order: mapped refusal before range preflight");
    assert!(range_at < phase2_at && phase2_at < clearing_at, "order: range preflight before Phase-2 clearing");
    assert!(tcb_at < mapped_at && mapped_at < range_at && range_at < clearing_at, "tasked chain: TCB, mapped, range, clearing");
    let tcb_second = find_after(&destroy, clearing_at, tcb);
    assert!(tcb_second > clearing_at, "second TCB occurrence is the post-clear recheck");
}

// ---------------------------------------------------------------------
// (4) Attach counter spot recount. Real vb_decide sessions. The
// mint counter has no public accessor, so it is mirrored from
// the dispatch body rules: Ready entry arms it at 1, only the
// Export arm on an unexported session mints (id takes the
// counter, counter saturating-adds one), and the Attach,
// AttachAck, and Detach arms never write it (census below).
// Observable literals per step: held export_id and the full
// sub-state; mirrored counter asserted at every step.
// Cycles: 0 mints then acks then detaches; 1 re-attaches,
// re-acks, tags via FuncReq, re-exports without reminting;
// 2 detach-acks then acks first on the standing export.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave32_attach_counter_pin() {
    use crate::vb_decide::{
        dispatch, VbDispatchError, VbDispatchEvent, VbDispatchOp, VbHello, VbHelloNegotiated,
        VbReadySubState, VbSession, VbSessionEvent,
    };

    fn ready_session() -> (VbSession, VbHelloNegotiated) {
        let mut s = VbSession::new();
        match s.on_hello(VbHello::new(1, 1, u32::MAX)) {
            VbSessionEvent::HelloAccepted(n) => {
                assert!(s.is_ready(), "hello accepted into Ready");
                (s, n)
            }
            other => panic!("unexpected hello event {other:?}"),
        }
    }

    fn accepted(
        s: &mut VbSession,
        op: VbDispatchOp,
        negotiated: VbHelloNegotiated,
        label: &str,
    ) {
        assert_eq!(
            dispatch(s, op),
            Ok(VbDispatchEvent::Accepted { op, negotiated }),
            "{label}: accepted with held negotiation"
        );
    }

    let (mut s, negotiated) = ready_session();
    // Cycle 0 entry: Ready armed the counter at 1; nothing held.
    let mut counter: u64 = 1;
    assert_eq!(counter, 1, "cycle 0 entry counter literal 1 (Ready re-arm)");
    assert_eq!(s.export_id(), 0, "cycle 0 entry holds no minted id");
    assert_eq!(s.ready_sub_state(), VbReadySubState::EMPTY, "cycle 0 entry sub-state EMPTY");

    // Pre-export gate spot: Attach refuses bad-state and moves
    // nothing, counter included.
    match dispatch(&mut s, VbDispatchOp::Attach) {
        Err(VbDispatchError::BadState { .. }) => {}
        other => panic!("pre-export Attach must refuse BadState, got {other:?}"),
    }
    assert_eq!(counter, 1, "refused Attach moves no counter");
    assert_eq!(s.ready_sub_state(), VbReadySubState::EMPTY, "refused Attach sets nothing");

    // Cycle 0 mint: Export takes id 1 off the counter and
    // advances it to 2; AttachAck then stands attached+acked;
    // Detach clears both attach flags, leaving the export.
    accepted(&mut s, VbDispatchOp::Export, negotiated, "cycle 0 Export");
    counter = counter.saturating_add(1);
    assert_eq!(counter, 2, "cycle 0 counter after mint literal 2");
    assert_eq!(s.export_id(), 1, "cycle 0 minted id literal 1");
    assert_eq!(
        s.ready_sub_state(),
        VbReadySubState { attached: false, attach_acknowledged: false, exported: true, tagged: false, export_id: 1 },
        "cycle 0 post-mint sub-state"
    );
    accepted(&mut s, VbDispatchOp::AttachAck, negotiated, "cycle 0 AttachAck");
    assert_eq!(counter, 2, "cycle 0 AttachAck mints nothing");
    assert_eq!(
        s.ready_sub_state(),
        VbReadySubState { attached: true, attach_acknowledged: true, exported: true, tagged: false, export_id: 1 },
        "cycle 0 acked sub-state"
    );
    accepted(&mut s, VbDispatchOp::Detach, negotiated, "cycle 0 Detach");
    assert_eq!(counter, 2, "cycle 0 Detach moves no counter");
    assert_eq!(s.export_id(), 1, "cycle 0 Detach keeps id 1 standing");
    assert_eq!(
        s.ready_sub_state(),
        VbReadySubState { attached: false, attach_acknowledged: false, exported: true, tagged: false, export_id: 1 },
        "cycle 0 detached sub-state: exported and id stand"
    );

    // Cycle 1: Attach (send only), AttachAck, FuncReq tags;
    // a re-Export on the standing export mints nothing.
    accepted(&mut s, VbDispatchOp::Attach, negotiated, "cycle 1 Attach");
    assert_eq!(counter, 2, "cycle 1 Attach mints nothing");
    assert_eq!(
        s.ready_sub_state(),
        VbReadySubState { attached: true, attach_acknowledged: false, exported: true, tagged: false, export_id: 1 },
        "cycle 1 Attach sets attached alone"
    );
    accepted(&mut s, VbDispatchOp::AttachAck, negotiated, "cycle 1 AttachAck");
    assert_eq!(counter, 2, "cycle 1 AttachAck mints nothing");
    accepted(&mut s, VbDispatchOp::FuncReq { request_id: 7 }, negotiated, "cycle 1 FuncReq");
    assert_eq!(counter, 2, "cycle 1 FuncReq moves no counter");
    assert!(s.is_func_request_outstanding(7), "cycle 1 func 7 outstanding");
    assert_eq!(
        s.ready_sub_state(),
        VbReadySubState { attached: true, attach_acknowledged: true, exported: true, tagged: true, export_id: 1 },
        "cycle 1 tagged sub-state"
    );
    accepted(&mut s, VbDispatchOp::Export, negotiated, "cycle 1 re-Export");
    assert_eq!(counter, 2, "cycle 1 re-export does not remint");
    assert_eq!(s.export_id(), 1, "cycle 1 re-export keeps id 1");
    assert_eq!(
        s.ready_sub_state(),
        VbReadySubState { attached: true, attach_acknowledged: true, exported: true, tagged: true, export_id: 1 },
        "cycle 1 re-export leaves sub-state standing"
    );

    // Cycle 2: DetachAck forgets func 7 and clears the attach
    // flags (exported, tagged, id stand); AttachAck first,
    // with no prior send, re-acks on the same standing export.
    accepted(&mut s, VbDispatchOp::DetachAck, negotiated, "cycle 2 DetachAck");
    assert_eq!(counter, 2, "cycle 2 DetachAck moves no counter");
    assert!(!s.is_func_request_outstanding(7), "cycle 2 DetachAck forgets func 7");
    assert_eq!(
        s.ready_sub_state(),
        VbReadySubState { attached: false, attach_acknowledged: false, exported: true, tagged: true, export_id: 1 },
        "cycle 2 detached sub-state: exported and tagged stand"
    );
    accepted(&mut s, VbDispatchOp::AttachAck, negotiated, "cycle 2 AttachAck");
    assert_eq!(counter, 2, "cycle 2 counter literal stays 2");
    assert_eq!(s.export_id(), 1, "cycle 2 id literal stays 1");
    assert_eq!(
        s.ready_sub_state(),
        VbReadySubState { attached: true, attach_acknowledged: true, exported: true, tagged: true, export_id: 1 },
        "cycle 2 re-acked sub-state"
    );
    assert_eq!(counter, 2, "final mirrored counter literal 2 after cycles 0, 1, 2");

    // Body-rule census in the production region of vb_decide:
    // six counter-name occurrences total (field, init, re-arm,
    // and three in the mint arm); the mint arm is the sole
    // writer; attach-family arms write no counter, no id, and
    // no exported flag.
    let vb = source_pins::read_anchor("shared/src/vb_decide.rs");
    let prod_end = vb.find("#[cfg(test)]").expect("test region marker");
    let prod = &vb[..prod_end];
    assert_eq!(count(&prod, "next_export_id"), 6, "counter name census: field, init, re-arm, mint arm three");
    assert_eq!(count(&prod, "next_export_id: 1,"), 1, "counter init census in new");
    assert_eq!(count(&prod, "self.next_export_id = 1;"), 1, "counter re-arm census on Ready entry");
    let mint = "session.next_export_id = session.next_export_id.saturating_add(1);";
    assert_eq!(count(&prod, mint), 1, "sole mint advance census");

    let export = window(&prod, "VbDispatchOp::Export | VbDispatchOp::ExportAck => {", "VbDispatchOp::Attach => {");
    assert_eq!(count(&export, "next_export_id"), 3, "mint arm counter census");
    assert_eq!(count(&export, "if !session.sub_state.exported {"), 1, "mint guard census");
    assert_eq!(count(&export, "session.sub_state.export_id = session.next_export_id;"), 1, "mint id assignment census");
    assert_eq!(count(&export, mint), 1, "mint advance census in export arm");
    assert!(idx(&export, "if !session.sub_state.exported {") < idx(&export, "session.sub_state.export_id = session.next_export_id;"), "mint order: guard before id assignment");
    assert!(idx(&export, "session.sub_state.export_id = session.next_export_id;") < idx(&export, mint), "mint order: id assignment before advance");

    let attach = window(&prod, "VbDispatchOp::Attach => {", "VbDispatchOp::AttachAck => {");
    assert_eq!(count(&attach, "next_export_id"), 0, "Attach arm never names the counter");
    assert_eq!(count(&attach, "sub_state.export_id ="), 0, "Attach arm never writes the id");
    assert_eq!(count(&attach, "sub_state.exported ="), 0, "Attach arm never writes exported");
    assert_eq!(count(&attach, "session.sub_state.attached = true;"), 1, "Attach arm sets attached once");
    assert_eq!(count(&attach, "sub_state.attach_acknowledged = true"), 0, "Attach arm never sets the ack");

    let ack = window(&prod, "VbDispatchOp::AttachAck => {", "VbDispatchOp::Detach |");
    assert_eq!(count(&ack, "next_export_id"), 0, "AttachAck arm never names the counter");
    assert_eq!(count(&ack, "sub_state.export_id ="), 0, "AttachAck arm never writes the id");
    assert_eq!(count(&ack, "sub_state.exported ="), 0, "AttachAck arm never writes exported");
    assert_eq!(count(&ack, "session.sub_state.attached = true;"), 1, "AttachAck arm sets attached once");
    assert_eq!(count(&ack, "session.sub_state.attach_acknowledged = true;"), 1, "AttachAck arm sets the ack once");

    let detach = window(&prod, "VbDispatchOp::Detach | VbDispatchOp::DetachAck => {", "VbDispatchOp::FuncReq");
    assert_eq!(count(&detach, "next_export_id"), 0, "Detach arm never names the counter");
    assert_eq!(count(&detach, "sub_state.export_id ="), 0, "Detach arm never writes the id");
    assert_eq!(count(&detach, "sub_state.exported ="), 0, "Detach arm never writes exported");
    assert_eq!(count(&detach, "session.sub_state.attached = false;"), 1, "Detach arm clears attached once");
    assert_eq!(count(&detach, "session.sub_state.attach_acknowledged = false;"), 1, "Detach arm clears the ack once");
    assert_eq!(count(&detach, "session.func_correlation.clear()"), 1, "Detach arm forgets func table once");
    assert_eq!(count(&detach, "session.ping_outstanding = None"), 1, "Detach arm forgets ping once");
    assert!(idx(&detach, "session.sub_state.attached = false;") < idx(&detach, "session.sub_state.attach_acknowledged = false;"), "Detach order: attached before ack");
    assert!(idx(&detach, "session.sub_state.attach_acknowledged = false;") < idx(&detach, "session.func_correlation.clear()"), "Detach order: ack before func forget");
    assert!(idx(&detach, "session.func_correlation.clear()") < idx(&detach, "session.ping_outstanding = None"), "Detach order: func before ping forget");
}

// ---------------------------------------------------------------------
// (5) Harness derivation recount. Textual ok sites in
// tools/test_first_boot_harness.sh: 21 sites, of which the rc
// loop site runs 7 times and the grid site inside
// check_backend runs once per call site (24). The remaining
// 19 run once. Derivation: 19 + 7 + 24 = 50. The independent
// bash run is recorded in the verify doc.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave32_harness_derivation_pin() {
    let harness = source_pins::read_anchor("tools/test_first_boot_harness.sh");
    let mut ok_sites = 0usize;
    let mut rc_site = 0usize;
    let mut grid_site = 0usize;
    let mut grid_calls = 0usize;
    let mut sidecar_site = 0usize;
    for line in harness.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("ok \"") {
            ok_sites += 1;
        }
        if trimmed.starts_with("ok \"runner rc $want_rc") {
            rc_site += 1;
        }
        if trimmed.starts_with("ok \"$label (backend=$got)\"") {
            grid_site += 1;
        }
        if trimmed.starts_with("ok \"$label\"") {
            sidecar_site += 1;
        }
        if line.starts_with("check_backend \"") {
            grid_calls += 1;
        }
    }
    // Wave47 lane9: +4 accel singles: 25 -> 29 ok sites.
    assert_eq!(ok_sites, 29, "textual ok site census (wave47: +4 accel singles)");
    assert_eq!(count(&harness, "check_sidecar_case \"append_sidecar:"), 9, "sidecar writer case census (wave35: FOO-KVM case inlined)");
    assert_eq!(sidecar_site, 1, "sidecar loop ok site census (wave33)");
    assert_eq!(rc_site, 1, "rc loop ok site census");
    assert_eq!(grid_site, 1, "grid ok site census inside check_backend");
    assert_eq!(grid_calls, 24, "derivation grid call census");
    assert_eq!(count(&harness, "ok() {"), 1, "ok helper definition census");
    assert_eq!(count(&harness, "bad() {"), 1, "bad helper definition census");
    assert_eq!(count(&harness, "check_backend() {"), 1, "check_backend definition census");
    assert_eq!(count(&harness, "first-boot harness self-tests: $pass passed, $fail failed"), 1, "summary line census");

    let loop_line = "for want_rc in 0 1 77 124 126 127 2; do";
    assert_eq!(count(&harness, loop_line), 1, "rc propagation loop census");
    let list_start = idx(&harness, "for want_rc in ") + "for want_rc in ".len();
    let list_end = find_after(&harness, list_start, "; do");
    let vals: Vec<&str> = harness[list_start..list_end].split_whitespace().collect();
    assert_eq!(vals, vec!["0", "1", "77", "124", "126", "127", "2"], "runner rc list literal");
    assert_eq!(vals.len(), 7, "rc loop iteration census");
    assert_eq!(count(&harness, "STUB_RUNNER_RC=\"$want_rc\""), 1, "stub rc wiring census");
    assert_eq!(count(&harness, "runner rc $want_rc -> harness rc $want_rc via exec (no collapse)"), 1, "loop ok label census");
    assert_eq!(count(&harness, "runner not executable"), 1, "missing-runner guard census");

    let singles = ok_sites - rc_site - grid_site - sidecar_site;
    assert_eq!(singles, 26, "single-run ok site census (wave47: 22 + 4 accel singles)");
    assert_eq!(singles + vals.len() + grid_calls + 9, 66, "derived harness execution census: 26 singles + 7 rc-loop + 24 grid + 9 sidecar-function cases (wave47)");
}

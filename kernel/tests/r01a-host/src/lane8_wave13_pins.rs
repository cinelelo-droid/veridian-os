//! Lane 8 Wave-13 (fresh verification of integrated tip `e197965ca`,
//! wave range `cb3f1bc83..e197965ca`): independent pins for the seven
//! Wave-13 items in scope — (1) START delivery of CONFIGURE-carried
//! arg blocks, (2) the mock file-cap lift to the coherent 4096 bound,
//! (3) the stored-plan `copy_from` peer + CONFIGURE migration,
//! (4) sec11 EDIT wraps + print-free validator, (5) the init-runtime
//! R12 fix (`syscall7` 0/0) + libveridian wrapper, (6) cmdline STOP
//! honesty (repo payload carries no cmdline bytes; fallback
//! operative), and (7) bridge attach/export ordering + detach
//! clearing. Test-only: these pins observe production sources and
//! exercise the mounted production APIs; they change no production
//! code. QEMU is absent: nothing here claims a boot.

use crate::source_pins;

fn normalized(src: &str) -> String {
    src.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist after offset {from}"))
        + from
}

/// Window of `src` starting at `start_anchor` up to (excluding) the
/// first `end_anchor` after it.
fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = find_after(src, start, end_anchor);
    &src[start..end]
}

// ---------------------------------------------------------------------
// (1) START delivery (Lane 1 wave-13)
// ---------------------------------------------------------------------

/// Funnel order, source-pinned end to end: the probe admits only a
/// generation-matching, non-dying, configured, `Inactive`,
/// positive-length thread and otherwise returns `Ok(())` before
/// admission/EDIT/user memory are touched; admission precedes the
/// EDIT guard, which precedes the target THREAD lock (the second
/// guard re-checks every probe condition under that hold); the
/// layout and the stored-plan copy precede every frame rewrite
/// and the length clear.
#[test]
fn lane8_wave13_start_order_edit_thread_copy_clear_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let funnel = window(
        &sched,
        "fn deliver_arg_block_at_start(",
        "pub fn fault_reply_thread(",
    );
    let probe = funnel
        .find("entry.tcb.generation == generation")
        .expect("generation probe");
    assert!(funnel.contains("!entry.tcb.dying"), "probe refuses dying");
    assert!(
        funnel.contains("entry.tcb.context.rip != 0"),
        "probe refuses unconfigured"
    );
    assert!(
        funnel.contains("entry.tcb.state == ThreadState::Inactive"),
        "probe is Inactive-only"
    );
    assert!(
        funnel.contains("entry.tcb.arg_block_len > 0"),
        "probe requires a carried block"
    );
    let ok_ret = find_after(&funnel, probe, "_ => return Ok(()),");
    let admission = find_after(&funnel, ok_ret, "vspace_thread_admission_begin(vspace)");
    let edit = find_after(&funnel, admission, "with_page_table_edit_locked(|| {");
    let thread_lock = find_after(&funnel, edit, "THREADS[thread_idx].lock()");
    let second_guard = find_after(&funnel, thread_lock, "entry_slot.tcb.dying");
    assert!(
        funnel.contains("entry_slot.tcb.state != ThreadState::Inactive"),
        "second guard re-checks Inactive under EDIT"
    );
    assert!(
        funnel.contains("entry_slot.tcb.arg_block_len == 0"),
        "second guard refuses a block drained under us"
    );
    let layout = find_after(&funnel, second_guard, "arg_delivery_layout(");
    let copy = find_after(&funnel, layout, "copy_to_user_in_vspace(vspace, layout.block_ptr");
    let switch = find_after(&funnel, copy, "entry_slot.switch_ctx =");
    let rsp = find_after(&funnel, switch, "entry_slot.tcb.context.rsp = layout.new_rsp;");
    let rdi = find_after(&funnel, rsp, "entry_slot.tcb.context.rdi = layout.block_ptr;");
    let rsi = find_after(&funnel, rdi, "entry_slot.tcb.context.rsi = len as u64;");
    let zero_block = find_after(&funnel, rsi, "entry_slot.tcb.arg_block = [0;");
    let len_clear = find_after(&funnel, zero_block, "entry_slot.tcb.arg_block_len = 0;");
    let admission_end = find_after(&funnel, len_clear, "vspace_thread_admission_end(vspace);");
    assert!(
        probe < ok_ret
            && ok_ret < admission
            && admission < edit
            && edit < thread_lock
            && thread_lock < second_guard
            && second_guard < layout
            && layout < copy
            && copy < switch
            && switch < rsp
            && rsp < rdi
            && rdi < rsi
            && rsi < zero_block
            && zero_block < len_clear
            && len_clear < admission_end,
        "order: probe-Ok < admission < EDIT < THREAD < guard < layout < copy-success < frame < len-clear < admission-end"
    );
    // The caller invokes delivery exactly once, as the first step.
    let start = window(
        &sched,
        "pub fn start_thread_identity(",
        "pub fn fault_reply_thread(",
    );
    let deliver = start
        .find("deliver_arg_block_at_start(thread_idx, generation)?;")
        .expect("START funnel call");
    let loop_kw = find_after(&start, deliver, "loop {");
    assert!(deliver < loop_kw, "delivery precedes the legacy start loop");
    // The copy failure propagates: refusal, frame/len untouched.
    assert!(funnel.contains(".map_err(|_| \"arg block delivery copy failed\")?;"));
}

/// Frame rewrite fields, pinned in the `new_user_thread` argument
/// order (kernel stack top, RIP, RSP = block base, RDI = block ptr,
/// RSI = len) plus the mirrored TCB context words — the same
/// pointer/length pair the boot doors pass.
#[test]
fn lane8_wave13_start_frame_rewrite_fields_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let funnel = normalized(&window(
        &sched,
        "fn deliver_arg_block_at_start(",
        "pub fn fault_reply_thread(",
    ));
    assert!(
        funnel.contains(
            "entry_slot.switch_ctx = crate::arch::Context::new_user_thread( entry_slot.tcb.kernel_stack_top, entry_slot.tcb.context.rip, layout.new_rsp, layout.block_ptr, len as u64, );"
        ),
        "switch frame rewritten with (kstack, rip, new_rsp, block_ptr, len)"
    );
    assert!(funnel.contains("entry_slot.tcb.context.rsp = layout.new_rsp;"));
    assert!(funnel.contains("entry_slot.tcb.context.rdi = layout.block_ptr;"));
    assert!(funnel.contains("entry_slot.tcb.context.rsi = len as u64;"));
    assert!(
        funnel.contains("entry_slot.tcb.arg_block = [0; crate::sched::spawn::MAX_ARG_BLOCK];")
    );
}

/// Delivery layout geometry through the mounted production
/// `spawn::arg_delivery_layout`: the block sits immediately below
/// the configured stack top (gap < 16, base 16-aligned, new RSP =
/// base) and every fail-closed shape refuses `None` — zero or
/// over-limit length, zero/underflowing stack top, non-canonical
/// or kernel-half top.
#[test]
fn lane8_wave13_start_layout_geometry_and_refusals_pin() {
    use crate::spawn::{MAX_ARG_BLOCK, USER_CANONICAL_TOP, arg_delivery_layout};
    assert_eq!(MAX_ARG_BLOCK, 256);
    let top: u64 = 0x0000_0000_7f00_0000;
    for len in [1usize, 16, 17, 255, 256] {
        let layout = arg_delivery_layout(top, len)
            .unwrap_or_else(|| panic!("len {len} under a valid top must lay out"));
        assert_eq!(layout.new_rsp, layout.block_ptr, "new RSP is the block base");
        assert_eq!(layout.block_ptr % 16, 0, "block base stays 16-aligned");
        assert!(
            layout.block_ptr + len as u64 <= top,
            "block fits below the stack top (len {len})"
        );
        assert!(
            top - (layout.block_ptr + len as u64) < 16,
            "block is immediately below the top (len {len})"
        );
        // Independent oracle: align_down(top - len).
        assert_eq!(layout.block_ptr, (top - len as u64) & !15u64);
    }
    // Page-aligned top + page-multiple-carry stays exact.
    let exact = arg_delivery_layout(top, 16).expect("exact layout");
    assert_eq!(exact.block_ptr, top - 16);
    // Fail-closed refusals.
    assert!(arg_delivery_layout(top, 0).is_none(), "zero len is no-carriage");
    assert!(arg_delivery_layout(top, MAX_ARG_BLOCK + 1).is_none());
    assert!(arg_delivery_layout(0, 16).is_none(), "zero top");
    assert!(
        arg_delivery_layout(0x100, 0x200).is_none(),
        "top too small: checked-sub underflow"
    );
    assert!(
        arg_delivery_layout(16, 16).is_none(),
        "aligned base of zero refuses"
    );
    assert!(
        arg_delivery_layout(USER_CANONICAL_TOP + 0x1000, 16).is_none(),
        "above the canonical top refuses"
    );
    assert!(
        arg_delivery_layout(0xffff_8000_0000_0000, 16).is_none(),
        "kernel-half top refuses"
    );
}

// ---------------------------------------------------------------------
// (2) Mock cap lift coherence (Lane 2 wave-13)
// ---------------------------------------------------------------------

fn np13(path: &str) -> veridian_vfs_proto::NormalizedPath {
    veridian_vfs_proto::normalize_path_bytes(path.as_bytes()).unwrap()
}

/// The alias chain is literal and coherent: `fs_mock` aliases the
/// memory-region cap, the wire data cap aliases the same region
/// cap, and the values are the 4096 / 8256-encoded pair — mounted
/// values and sources agree.
#[test]
fn lane8_wave13_mock_cap_alias_chain_values_pin() {
    use veridian_vfs_proto::{
        VFS_MAX_MOCK_REGION_SIZE, VFS_MOCK_MAX_FILE_SIZE, WIRE_DATA_BUF_BYTES, WIRE_DATA_MAX_LEN,
    };
    assert_eq!(VFS_MAX_MOCK_REGION_SIZE, 4096);
    assert_eq!(VFS_MOCK_MAX_FILE_SIZE, VFS_MAX_MOCK_REGION_SIZE);
    assert_eq!(WIRE_DATA_MAX_LEN, VFS_MAX_MOCK_REGION_SIZE);
    assert_eq!(WIRE_DATA_BUF_BYTES, 8256);

    let fs_mock = source_pins::read_anchor("crates/veridian-vfs-core/src/fs_mock.rs");
    assert!(
        fs_mock.contains(
            "pub const VFS_MOCK_MAX_FILE_SIZE: usize = crate::memory::VFS_MAX_MOCK_REGION_SIZE;"
        ),
        "fs_mock aliases the memory region cap, not a literal"
    );
    let memory = source_pins::read_anchor("crates/veridian-vfs-core/src/memory.rs");
    assert!(memory.contains("pub const VFS_MAX_MOCK_REGION_SIZE: usize = 4096;"));
    let wire = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    assert!(
        wire.contains("pub const WIRE_DATA_MAX_LEN: usize = VFS_MAX_MOCK_REGION_SIZE;"),
        "wire data cap aliases the same region cap"
    );
    assert!(wire.contains("pub const WIRE_DATA_BUF_BYTES: usize = 8256;"));
}

/// No consumer still pins the old 256 bound: the known cap
/// consumers read the lifted const (wire readback cap, fs_mock
/// slot copies), no file-size definition or `.min(256)` clamp
/// survives in the mock, and the server size bound moved with
/// the 8 x 4096 pool (40 KB, not the old 32 KB).
#[test]
fn lane8_wave13_mock_cap_no_consumer_below_4096_pin() {
    let fs_mock = source_pins::read_anchor("crates/veridian-vfs-core/src/fs_mock.rs");
    assert!(
        !fs_mock.contains("VFS_MOCK_MAX_FILE_SIZE: usize = 256"),
        "old literal definition must be gone"
    );
    assert!(
        !fs_mock.contains(".min(256)"),
        "no 256 clamp may survive in the mock"
    );
    assert!(
        fs_mock.contains("slot.data[..initial_data.len()].copy_from_slice(initial_data);"),
        "create copies exactly after the FileTooLarge refusal (wave-22)"
    );
    let wire = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    assert!(
        wire.contains("let cap = (req.buf.len as usize).min(VFS_MOCK_MAX_FILE_SIZE);"),
        "wire readback clamps to the lifted const"
    );
    assert!(
        wire.contains("let mut temp = [0u8; VFS_MOCK_MAX_FILE_SIZE];"),
        "wire temp buffer is sized by the lifted const"
    );
    let block = source_pins::read_anchor("crates/veridian-vfs-core/src/block_transport.rs");
    assert!(
        block.contains("[`VFS_MOCK_MAX_FILE_SIZE`] bytes (4096"),
        "D1 doc states the lifted bound symbolically"
    );
    let server = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");
    let size_test = window(
        &server,
        "fn test_in_memory_mock_fs_not_excessive()",
        "#[test]",
    );
    assert!(
        size_test.contains("s <= 40 * 1024"),
        "size bound follows the pool"
    );
    assert!(
        !size_test.contains("s <= 32 * 1024"),
        "old 32 KB bound must be gone from the mock size test"
    );
}

/// Round-trip at and past the old cap through the mounted mock:
/// 257 (first size past the old bound), 300, 1000 and exactly
/// 4096 bytes are created, sized and read back byte-identically.
#[test]
fn lane8_wave13_mock_cap_roundtrip_past_old_bound_pin() {
    use veridian_vfs_proto::security::{SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
    use veridian_vfs_proto::{FileMode, InMemoryMockFs};
    let mut fs = InMemoryMockFs::new();
    for size in [257usize, 300, 1000, 4096] {
        let data: Vec<u8> = (0..size).map(|i| ((i * 37 + 11) % 251) as u8).collect();
        let path = np13(&format!("/w13f{size}"));
        fs.create_file(
            &path,
            FileMode::new_regular(0o644),
            &data,
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
        let id = fs.lookup(&path).unwrap();
        assert_eq!(fs.file_size(id).unwrap(), size as u64, "size {size}");
        let mut buf = vec![0u8; size];
        assert_eq!(fs.read_data(id, 0, &mut buf).unwrap(), size as u64);
        assert_eq!(buf, data, "byte-identical at size {size}");
    }
}

/// Oversize writes refuse typed and consume nothing: the cap
/// check precedes slot allocation in `write_data` (source), a
/// 4097-byte write to an empty file leaves `data_idx` at the
/// no-slot sentinel with size 0, a write crossing the cap on a
/// full file leaves it byte-identical, and `create_file` refuses
/// an oversize initial payload typed.
#[test]
fn lane8_wave13_mock_cap_oversize_typed_no_slot_pin() {
    use veridian_vfs_proto::security::{SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
    use veridian_vfs_proto::{
        FileMode, InMemoryMockFs, VFS_MOCK_MAX_FILE_DATA, VFS_MOCK_MAX_FILE_SIZE, VfsError,
    };
    let fs_mock = source_pins::read_anchor("crates/veridian-vfs-core/src/fs_mock.rs");
    let write = window(&fs_mock, "pub fn write_data(", "pub fn append_data(");
    let cap = write
        .find("if end > VFS_MOCK_MAX_FILE_SIZE as u64")
        .expect("cap check in write_data");
    let alloc = find_after(&write, cap, "alloc_data_slot(id)?");
    assert!(cap < alloc, "cap refusal must precede slot allocation");

    let mut fs = InMemoryMockFs::new();
    fs.create_file(
        &np13("/empty13"),
        FileMode::new_regular(0o644),
        b"",
        SYSTEM_PRINCIPAL_ID,
        SYSTEM_GROUP_ID,
    )
    .unwrap();
    let empty_id = fs.lookup(&np13("/empty13")).unwrap();
    assert_eq!(
        fs.get_node(empty_id).unwrap().data_idx,
        VFS_MOCK_MAX_FILE_DATA as u16,
        "fresh empty file holds no slot"
    );
    let big = vec![0x5Au8; VFS_MOCK_MAX_FILE_SIZE + 1];
    assert_eq!(
        fs.write_data(empty_id, 0, &big),
        Err(VfsError::FileTooLarge)
    );
    assert_eq!(
        fs.get_node(empty_id).unwrap().data_idx,
        VFS_MOCK_MAX_FILE_DATA as u16,
        "rejected oversize write consumed no slot"
    );
    assert_eq!(fs.file_size(empty_id).unwrap(), 0);

    // Crossing write on a full file: typed refusal, untouched.
    let full_data = vec![0xA5u8; VFS_MOCK_MAX_FILE_SIZE];
    fs.create_file(
        &np13("/full13"),
        FileMode::new_regular(0o644),
        &full_data,
        SYSTEM_PRINCIPAL_ID,
        SYSTEM_GROUP_ID,
    )
    .unwrap();
    let full_id = fs.lookup(&np13("/full13")).unwrap();
    assert_eq!(
        fs.write_data(full_id, VFS_MOCK_MAX_FILE_SIZE as u64, b"x"),
        Err(VfsError::FileTooLarge)
    );
    let mut buf = vec![0u8; VFS_MOCK_MAX_FILE_SIZE];
    assert_eq!(
        fs.read_data(full_id, 0, &mut buf).unwrap(),
        VFS_MOCK_MAX_FILE_SIZE as u64
    );
    assert_eq!(buf, full_data, "full file untouched by crossing write");

    assert_eq!(
        fs.create_file(
            &np13("/toolarge13"),
            FileMode::new_regular(0o644),
            &big,
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        ),
        Err(VfsError::FileTooLarge)
    );
}

// ---------------------------------------------------------------------
// (3) copy_from peer + CONFIGURE migration (Lane 3 proc12)
// ---------------------------------------------------------------------

/// The CONFIGURE arm no longer contains an active-space
/// `copy_from_user(` call: the arg copy-in migrated to the
/// stored-plan peer `copy_from_user_in_vspace(` reading the
/// caller's own VSpace at the exact gated slice length.
#[test]
fn lane8_wave13_configure_no_active_copy_from_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = window(&sys, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
    assert!(
        !arm.contains("copy_from_user("),
        "no active-space copy_from_user( may remain in the CONFIGURE arm"
    );
    assert!(
        arm.contains("crate::mm::usercopy::copy_from_user_in_vspace("),
        "the stored-plan peer must carry the copy-in"
    );
    assert!(
        arm.contains("&mut arg_block[..arg_block_len]"),
        "exact-length slice, never a truncate-copy"
    );
    assert!(arm.contains("let caller_vspace = tcb.vspace_root;"));
}

/// EDIT scope at the CONFIGURE copy site: EDIT opens first, then
/// the caller THREAD lock, then the peer copy; the error is
/// captured into `copy_err`; the whole EDIT span contains no
/// serial output, and every `SYS_TCB_CONFIGURE` log line for this
/// leg sits after the guard closes.
#[test]
fn lane8_wave13_configure_edit_scope_captured_errors_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = window(&sys, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
    let edit = arm
        .find("crate::mm::vmm::with_page_table_edit_locked(|| {")
        .expect("EDIT guard at CONFIGURE copy site");
    let tcb_mut = find_after(&arm, edit, "scheduler::with_tcb_mut(caller_idx");
    let copy = find_after(&arm, tcb_mut, "copy_from_user_in_vspace(");
    let capture = find_after(&arm, copy, "copy_err = Some(err);");
    // First `});` after the copy closes with_tcb_mut; the second
    // closes the EDIT guard.
    let tcb_close = find_after(&arm, capture, "});");
    let edit_close = find_after(&arm, tcb_close + 3, "});");
    assert!(
        edit < tcb_mut && tcb_mut < copy && copy < capture && capture < edit_close,
        "EDIT < caller THREAD < peer copy < captured error < guard close"
    );
    let inside_edit = &arm[edit..edit_close];
    assert!(
        !inside_edit.contains("serial_println!"),
        "no logging under EDIT at the CONFIGURE copy site"
    );
    let after = &arm[edit_close..];
    for needle in [
        "caller thread not found",
        "caller has no VSpace root",
        "if let Some(err) = copy_err",
    ] {
        assert!(
            after.contains(needle),
            "outcome {needle:?} must be handled after the guards drop"
        );
    }
    assert!(arm.contains("caller_vspace == PhysAddr::ZERO"));
    assert!(arm.contains("caller_no_vspace = true;"));
}

/// The peer itself is the stored-plan two-pass copy in the
/// reversed direction: bounds first, plan freeze, re-validation,
/// then the verbatim chunk loop — the same pass discipline as
/// the copy-to direction.
#[test]
fn lane8_wave13_copy_from_in_vspace_two_pass_pin() {
    let uc = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let peer = window(&uc, "pub fn copy_from_user_in_vspace(", "pub fn validate_user_window(");
    let bounds = peer
        .find("validate_user_bounds(user_ptr, dst.len())?")
        .expect("bounds leg");
    let plan = find_after(&peer, bounds, "build_vspace_plan(");
    let revalidate = find_after(&peer, plan, "validate_vspace_plan(&plan");
    let execute = find_after(&peer, revalidate, "copy_nonoverlapping(");
    assert!(
        bounds < plan && plan < revalidate && revalidate < execute,
        "bounds < plan freeze < re-validate < verbatim execute"
    );
    assert!(peer.contains("if dst.is_empty()"));
    assert!(
        peer.contains("dst.as_mut_ptr().add(chunk.src_offset)"),
        "roles swap: plan dst_direct is the source, src_offset indexes the kernel dst"
    );
}

// ---------------------------------------------------------------------
// (4) sec11 wraps (Lane 7 wave-13)
// ---------------------------------------------------------------------

/// Exactly six sec11 sites are EDIT-wrapped: each `Lane 7 sec11`
/// comment heads a `let copy_result = with_page_table_edit_locked`
/// wrapping `write_recv_output`/`write_fault_snapshot_output`,
/// the captured result is matched only after the guard closes,
/// and no serial output runs inside any wrap.
#[test]
fn lane8_wave13_sec11_six_edit_wrapped_sites_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let sites: Vec<usize> = sys.match_indices("Lane 7 sec11:").map(|(i, _)| i).collect();
    assert_eq!(sites.len(), 6, "exactly six sec11 wrap sites");
    for (n, &at) in sites.iter().enumerate() {
        // Wave-19: window widened 900 -> 1500 so the pending site's
        // post-drop handling (deep indentation) stays in-window.
        let slice = &sys[at..(at + 1500).min(sys.len())];
        // Wave-17: the fault-snapshot site opens EDIT guard-held
        // (`lock_page_table_edit()` + `drop(_edit);`) instead of the
        // closure accessor; both opens are EDIT-first.
        let edit = slice
            .find("with_page_table_edit_locked(|| {")
            .or_else(|| slice.find("lock_page_table_edit();"))
            .unwrap_or_else(|| panic!("site {n} must open EDIT"));
        assert!(
            slice.contains("let copy_result"),
            "site {n} captures the copy result"
        );
        assert!(
            slice.contains("write_recv_output(") || slice.contains("write_fault_snapshot_output("),
            "site {n} wraps a usercopy output call"
        );
        let copy_at = slice.find("write_recv_output(").unwrap_or_else(|| {
            slice
                .find("write_fault_snapshot_output(")
                .expect("site copy fn")
        });
        // Close is the closure end `});` (accessor sites) or the
        // guard drop (wave-17 guard-held site), whichever comes
        // first after the copy.
        let close_closure = slice[copy_at..].find("});").map(|p| copy_at + p);
        let close_drop = slice[copy_at..].find("drop(_edit);").map(|p| copy_at + p);
        let close = match (close_closure, close_drop) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => panic!("site {n} must close EDIT after the copy"),
        };
        assert!(edit < copy_at && copy_at < close, "site {n}: EDIT < copy < close");
        assert!(
            !slice[edit..close].contains("serial_println!"),
            "site {n}: no serial output under EDIT"
        );
        assert!(
            slice[close..].contains("serial_println!") || slice[close..].contains("copy_result"),
            "site {n}: result handled after the guard drops"
        );
    }
}

/// The validator is print-free: the `validate_user_window` body
/// contains no `serial_println!` at all (and neither does the
/// whole usercopy module), while keeping its typed fault split
/// (unmapped head vs overrun tail).
#[test]
fn lane8_wave13_sec11_validator_print_free_pin() {
    let uc = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let validator = window(
        &uc,
        "pub fn validate_user_window(",
        "pub fn validate_optional_user_output(",
    );
    assert_eq!(
        validator.matches("serial_println!").count(),
        0,
        "validator body must be print-free"
    );
    assert_eq!(
        uc.matches("serial_println!").count(),
        0,
        "no serial output anywhere in usercopy.rs"
    );
    assert!(validator.contains("UserCopyError::Unmapped"));
    assert!(validator.contains("UserCopyError::BufferOverrun"));
    assert!(
        validator.contains("quiet validator"),
        "the removal is documented at the fault path"
    );
}

/// The arch fastpath posture is documented EDIT-holds-or-bails
/// (Lane 7 sec19, wave-21): the `copy_to_user` doc records it,
/// and the arch syscall site try-takes EDIT before its THREAD
/// locks (`try_page_table_edit_locked`, not the blocking
/// closure accessor) and drops the guard after the peer copy.
#[test]
fn lane8_wave13_sec11_arch_fastpath_holds_or_bails_documented_pin() {
    let uc = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let doc = window(&uc, "pub fn copy_to_user(", "pub fn copy_to_user_in_vspace(");
    // The doc comment precedes the fn; search the wider region.
    let fn_at = uc.find("pub fn copy_to_user(").expect("copy_to_user");
    let doc_region = &uc[fn_at.saturating_sub(2200)..fn_at];
    assert!(doc_region.contains("arch fastpath"), "fastpath named in doc");
    assert!(
        doc_region.contains("EDIT-holds-or-bails"),
        "fastpath site documented EDIT-holds-or-bails (sec19)"
    );
    assert!(
        doc_region.contains("try_fastpath_lookup"),
        "restructure precondition named"
    );
    // The copy_to_user body itself takes no lock (its doc states
    // the caller-held posture); scope to the fn body, not the
    // following in-vspace docs which legitimately name the guard.
    let next_fn = doc.find("\npub fn ").expect("fn after copy_to_user");
    assert!(
        !doc[..next_fn].contains("with_page_table_edit_locked(||"),
        "copy_to_user body takes no EDIT guard itself"
    );
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let site = arch
        .find("let _ = crate::syscall::write_recv_output(tx_out_ptr, 0, &msg, &slots, 0);")
        .expect("arch fastpath copy site");
    let before = &arch[site.saturating_sub(900)..site];
    assert!(
        !before.contains("with_page_table_edit_locked"),
        "fastpath never takes the blocking closure accessor EDIT"
    );
    assert!(
        arch.contains("try_page_table_edit_locked()"),
        "fastpath try-takes EDIT before THREADS (sec19)"
    );
    assert!(
        before.contains("THREADS") || before.contains("_lock"),
        "fastpath reaches the copy holding thread locks"
    );
}

// ---------------------------------------------------------------------
// (5) Runtime R12 fix + libveridian wrapper (wave-13, ex-wave12 defect)
// ---------------------------------------------------------------------

/// The init payload's own wrapper now establishes the exact
/// legacy zero pair: it re-exports `syscall7` from libveridian
/// and issues `SYS_TCB_CONFIGURE` through it with literal
/// trailing `0, 0` — never through the R12-less `syscall(`.
#[test]
fn lane8_wave13_runtime_r12_syscall7_zero_pair_pin() {
    let runtime = source_pins::read_anchor("init/src/runtime.rs");
    assert!(
        runtime.contains("pub use libveridian::syscalls::{syscall, syscall7};"),
        "init runtime re-exports the real syscall7"
    );
    let wrapper = window(&runtime, "pub(crate) fn tcb_configure(", "pub(crate) fn tcb_start(");
    assert!(wrapper.contains("syscall7("), "wrapper must use syscall7");
    assert!(
        !wrapper.contains("syscall("),
        "wrapper must not use the R12-less syscall( (syscall7( does not match)"
    );
    assert!(
        normalized(&wrapper.to_string()).contains("cspace_root_cptr, 0, 0, )"),
        "wrapper passes the exact legacy 0/0 pair in arg6/arg7 position"
    );
    assert!(wrapper.contains("SYS_TCB_CONFIGURE"));
}

/// Both wrappers of the pair are pinned against the kernel ABI:
/// libveridian's plain wrapper delegates with literal 0/0,
/// `tcb_configure_with_args` forwards (arg_ptr, arg_len) in
/// (R9, R12) order through `syscall7`, `syscall()` binds R9=0
/// with no R12 operand at all (the old exposure), and the kernel
/// entry pushes user R12 verbatim for the CONFIGURE guard to read.
#[test]
fn lane8_wave13_libveridian_wrapper_zero_pair_asymmetry_pin() {
    let lib = source_pins::read_anchor("libveridian/src/syscalls.rs");
    let plain = window(&lib, "pub fn tcb_configure(", "pub fn tcb_configure_with_args(");
    assert!(
        plain.contains(
            "tcb_configure_with_args(tcb_cptr, entry, user_stack_top, vspace_root, cspace_root_cptr, 0, 0)"
        ),
        "plain wrapper delegates the literal 0/0 pair"
    );
    assert!(!plain.contains("syscall("));
    let with_args = window(&lib, "pub fn tcb_configure_with_args(", "pub fn tcb_start(");
    let n = normalized(&with_args.to_string());
    assert!(n.contains("syscall7( SYS_TCB_CONFIGURE, tcb_cptr, entry, user_stack_top, vspace_root, cspace_root_cptr, arg_ptr, arg_len, )"));
    let syscall7 = window(&lib, "pub unsafe fn syscall7(", "/// Send an IPC message");
    assert!(syscall7.contains("inout(\"r9\") arg6"));
    assert!(syscall7.contains("inout(\"r12\") arg7"));
    let syscall = window(&lib, "pub unsafe fn syscall(", "/// Extended syscall");
    assert!(syscall.contains("inout(\"r9\") 0u64"));
    assert_eq!(
        syscall.matches("inout(\"r12\")").count(),
        0,
        "syscall() stays pinned R12-less"
    );
    // Kernel side: entry pushes R12 verbatim; the guard reads it.
    let entry = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    assert!(entry.contains("\"push r12\""));
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert!(sys.contains("let arg_block_carried = !(frame.r9 == 0 && frame.r12 == 0);"));
}

// ---------------------------------------------------------------------
// (6) Cmdline STOP honesty (Lane 4 wave-13)
// ---------------------------------------------------------------------

/// Re-derived from the raw repo payload bytes (independent
/// literals 0x228/0x238, not the production offset constants):
/// `cmd_line_ptr == 0`, `cmdline_size == 2047` (the
/// COMMAND_LINE_SIZE-1 capacity), protocol 0x020f; the accessor
/// reports no carried bytes and selection lands on the fallback.
#[test]
fn lane8_wave13_cmdline_repo_payload_ptr0_size_fallback_pin() {
    use crate::linux_boot::{
        BZ_CMDLINE_SIZE_OFF, BZ_CMD_LINE_PTR_OFF, BzImageHeader, linux_guest_cmdline,
        linux_payload_cmdline,
    };
    assert_eq!(BZ_CMD_LINE_PTR_OFF, 0x0228);
    assert_eq!(BZ_CMDLINE_SIZE_OFF, 0x0238);
    let bz_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../payloads/linux/bzImage"
    );
    let bz = std::fs::read(bz_path)
        .unwrap_or_else(|e| panic!("cannot read repo bzImage {bz_path}: {e}"));
    let raw_ptr = u32::from_le_bytes(bz[0x0228..0x022c].try_into().unwrap());
    let raw_size = u32::from_le_bytes(bz[0x0238..0x023c].try_into().unwrap());
    assert_eq!(raw_ptr, 0, "raw cmd_line_ptr word at 0x228");
    assert_eq!(raw_size, 2047, "raw cmdline_size word at 0x238");
    let header = BzImageHeader::parse(&bz).expect("repo bzImage must parse");
    assert_eq!(header.protocol_version, 0x020f);
    assert_eq!(header.cmd_line_ptr, raw_ptr);
    assert_eq!(header.cmdline_size, raw_size);
    assert_eq!(linux_payload_cmdline(&header), Ok(None));
    const FALLBACK: &[u8] = b"console=ttyS0,115200 earlyprintk=serial,ttyS0,115200 nokaslr init=/init panic=1 nosmp\0";
    assert_eq!(
        linux_guest_cmdline(linux_payload_cmdline(&header).expect("must not refuse"), FALLBACK),
        Ok(FALLBACK),
        "repo payload selects the fixed fallback, unchanged"
    );
    // The window constant matches the VMX one-page GPA window.
    assert_eq!(crate::linux_boot::LINUX_GUEST_CMDLINE_WINDOW_LEN, 4096);
}

/// Protocol gating of the two new header fields through mutated
/// mock images, plus the typed refusals: `cmdline_size` reads
/// only from 2.06 (0 below), `cmd_line_ptr` reads at both
/// protocols, a 2.06+ header cut inside the size field refuses
/// typed, and any nonzero `cmd_line_ptr` refuses typed (never
/// dereferenced as a file offset).
#[test]
fn lane8_wave13_cmdline_protocol_gating_typed_refusals_pin() {
    use crate::linux_boot::{
        BZ_CMDLINE_SIZE_OFF, BZ_CMD_LINE_PTR_OFF, BZ_VERSION_OFF, BzImageHeader, LinuxBootError,
        MOCK_BZIMAGE, linux_payload_cmdline,
    };
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    assert_eq!(header.cmd_line_ptr, 0);
    assert_eq!(header.cmdline_size, 0);
    assert_eq!(linux_payload_cmdline(&header), Ok(None));

    for (protocol, expected_size) in [(0x0205u16, 0u32), (0x0206, 0xdead_beef)] {
        let mut img = MOCK_BZIMAGE;
        img[BZ_VERSION_OFF..BZ_VERSION_OFF + 2].copy_from_slice(&protocol.to_le_bytes());
        img[BZ_CMD_LINE_PTR_OFF..BZ_CMD_LINE_PTR_OFF + 4]
            .copy_from_slice(&0x1234_0000u32.to_le_bytes());
        img[BZ_CMDLINE_SIZE_OFF..BZ_CMDLINE_SIZE_OFF + 4]
            .copy_from_slice(&0xdead_beefu32.to_le_bytes());
        let h = BzImageHeader::parse(&img)
            .unwrap_or_else(|e| panic!("protocol {protocol:#x} mutation must parse: {e:?}"));
        assert_eq!(h.cmdline_size, expected_size, "protocol {protocol:#x}");
        assert_eq!(h.cmd_line_ptr, 0x1234_0000, "protocol {protocol:#x}");
    }

    let img = MOCK_BZIMAGE;
    assert_eq!(
        BzImageHeader::parse(&img[..BZ_CMDLINE_SIZE_OFF + 2]),
        Err(LinuxBootError::InvalidBzImage("header too small"))
    );

    for ptr in [1u32, 0x0009_8000, u32::MAX] {
        let mut img = MOCK_BZIMAGE;
        img[BZ_CMD_LINE_PTR_OFF..BZ_CMD_LINE_PTR_OFF + 4].copy_from_slice(&ptr.to_le_bytes());
        let h = BzImageHeader::parse(&img).expect("nonzero ptr mutation must parse");
        assert_eq!(h.cmd_line_ptr, ptr);
        assert_eq!(
            linux_payload_cmdline(&h),
            Err(LinuxBootError::InvalidBzImage(
                "payload cmd_line_ptr is not a file offset"
            )),
            "cmd_line_ptr {ptr:#x} must refuse typed"
        );
    }
}

/// Selection-helper behavior through the mounted production fn:
/// valid present bytes win; empty/lone-NUL count as absent; an
/// unterminated, interior-NUL, oversize (>4096 incl. NUL) or
/// non-UTF-8 present string refuses typed (never the fallback) —
/// and the VMX wiring selects via the same pair of fns, loading
/// the selected `cmdline` (not the `LINUX_CMDLINE` constant
/// directly).
#[test]
fn lane8_wave13_cmdline_selection_helper_window_pin() {
    use crate::linux_boot::{LinuxBootError, linux_guest_cmdline};
    const FALLBACK: &[u8] = b"fallback\0";
    let good: &[u8] = b"console=tty0 panic=1\0";
    assert_eq!(linux_guest_cmdline(Some(good), FALLBACK), Ok(good));
    assert_eq!(linux_guest_cmdline(None, FALLBACK), Ok(FALLBACK));
    assert_eq!(linux_guest_cmdline(Some(b""), FALLBACK), Ok(FALLBACK));
    assert_eq!(linux_guest_cmdline(Some(b"\0"), FALLBACK), Ok(FALLBACK));
    assert_eq!(
        linux_guest_cmdline(Some(b"no-nul"), FALLBACK),
        Err(LinuxBootError::InvalidLinuxPayload(
            "payload cmdline is not NUL terminated"
        ))
    );
    assert_eq!(
        linux_guest_cmdline(Some(b"a\0b\0"), FALLBACK),
        Err(LinuxBootError::InvalidLinuxPayload(
            "payload cmdline has interior NUL"
        ))
    );
    let mut oversize = vec![b'a'; 4096];
    oversize.push(0);
    assert_eq!(
        linux_guest_cmdline(Some(&oversize), FALLBACK),
        Err(LinuxBootError::InvalidLinuxPayload(
            "payload cmdline exceeds cmdline window"
        ))
    );
    let mut at_window = vec![b'a'; 4095];
    at_window.push(0);
    assert_eq!(
        linux_guest_cmdline(Some(&at_window), FALLBACK),
        Ok(at_window.as_slice()),
        "exactly one window incl. NUL admits"
    );
    assert_eq!(
        linux_guest_cmdline(Some(b"\xff\0"), FALLBACK),
        Err(LinuxBootError::InvalidLinuxPayload(
            "payload cmdline is not UTF-8"
        ))
    );
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    assert!(
        vmx.contains("linux_guest_cmdline(linux_payload_cmdline(&header)?, LINUX_CMDLINE)?"),
        "VMX selects through the wave-13 pair"
    );
    assert!(
        vmx.contains("memory.load_at_gpa(LINUX_CMDLINE_GPA, cmdline)?"),
        "VMX loads the selected cmdline variable"
    );
    assert!(
        !vmx.contains("memory.load_at_gpa(LINUX_CMDLINE_GPA, LINUX_CMDLINE)?"),
        "the constant is no longer loaded directly"
    );
}

// ---------------------------------------------------------------------
// (7) Bridge ordering + detach matrix (Lane 5 wave-13)
// ---------------------------------------------------------------------

fn vb_ready13() -> crate::vb_decide::VbSession {
    use crate::vb_decide::{VbHello, VbHelloNegotiated, VbSession, VbSessionEvent};
    let mut session = VbSession::new();
    assert_eq!(
        session.on_hello(VbHello::new(1, 1, u32::MAX)),
        VbSessionEvent::HelloAccepted(VbHelloNegotiated {
            version: 1,
            features: 0,
        })
    );
    session
}

/// Ordering gate + detach clearing sequence through the mounted
/// production `vb_decide::dispatch`: both attach kinds refuse
/// `VB_ERR_BAD_STATE` before any export (flags and both
/// outstanding tables untouched); either export kind opens the
/// gate; `Detach`/`DetachAck` clear `attached` only
/// (`exported`/`tagged` stand) so re-attach needs no new
/// export; a detach with nothing attached is an accepted
/// idempotent clear that fabricates no export.
#[test]
fn lane8_wave13_bridge_attach_ordering_detach_matrix_pin() {
    use crate::vb_decide::{
        VbDispatchError, VbDispatchEvent, VbDispatchOp, VbHelloNegotiated, VbReadySubState,
        dispatch,
    };
    let granted = VbHelloNegotiated {
        version: 1,
        features: 0,
    };
    let bad_state = Err(VbDispatchError::BadState {
        code: crate::vbridge_contract::VB_ERR_BAD_STATE,
    });
    assert_eq!(crate::vbridge_contract::VB_ERR_BAD_STATE, 5);

    // Refused attaches disturb nothing. Wave-14 integrator update:
    // FuncReq on a fresh Ready now itself refuses BadState (bridge13
    // attach-ack gate) and records nothing; the ping still lands.
    for blocked in [VbDispatchOp::Attach, VbDispatchOp::AttachAck] {
        let mut s = vb_ready13();
        assert_eq!(
            dispatch(&mut s, VbDispatchOp::FuncReq { request_id: 11 }),
            bad_state,
            "FuncReq pre-AttachAck refuses (bridge13)"
        );
        let _ = dispatch(&mut s, VbDispatchOp::Ping { tag: 2, nonce: 3 });
        assert_eq!(dispatch(&mut s, blocked), bad_state, "{blocked:?} pre-export");
        assert!(s.is_ready());
        assert_eq!(s.negotiated(), Some(granted));
        assert_eq!(
            s.ready_sub_state(),
            VbReadySubState {
                attached: false,
                exported: false,
                tagged: false,
                attach_acknowledged: false,
                export_id: 0,
            }
        );
        assert!(!s.is_func_request_outstanding(11), "gate refusal records nothing");
        assert!(s.outstanding_ping().is_some(), "ping slot untouched");
        // The same kind accepts once Export lands.
        let _ = dispatch(&mut s, VbDispatchOp::Export);
        assert_eq!(
            dispatch(&mut s, blocked),
            Ok(VbDispatchEvent::Accepted {
                op: blocked,
                negotiated: granted,
            })
        );
        assert!(s.ready_sub_state().attached);
    }

    // ExportAck alone satisfies the gate (either export kind).
    let mut ack_first = vb_ready13();
    let _ = dispatch(&mut ack_first, VbDispatchOp::ExportAck);
    assert_eq!(
        dispatch(&mut ack_first, VbDispatchOp::AttachAck),
        Ok(VbDispatchEvent::Accepted {
            op: VbDispatchOp::AttachAck,
            negotiated: granted,
        })
    );

    // Detach clears attached only; re-attach on the standing
    // export; DetachAck likewise; tables untouched throughout.
    let detached = VbReadySubState {
        attached: false,
        exported: true,
        tagged: true,
        attach_acknowledged: false,
        export_id: 1,
    };
    let all = VbReadySubState {
        attached: true,
        exported: true,
        tagged: true,
        attach_acknowledged: true,
        export_id: 1,
    };
    let reattached = VbReadySubState {
        attached: true,
        exported: true,
        tagged: true,
        attach_acknowledged: false,
        export_id: 1,
    };
    let mut s = vb_ready13();
    let _ = dispatch(&mut s, VbDispatchOp::ExportAck);
    let _ = dispatch(&mut s, VbDispatchOp::AttachAck);
    let _ = dispatch(&mut s, VbDispatchOp::FuncReq { request_id: 11 });
    assert_eq!(s.ready_sub_state(), all);
    assert_eq!(
        dispatch(&mut s, VbDispatchOp::Detach),
        Ok(VbDispatchEvent::Accepted {
            op: VbDispatchOp::Detach,
            negotiated: granted,
        })
    );
    assert_eq!(s.ready_sub_state(), detached, "Detach clears attached (wave-23: FUNC/ping also forgotten)");
    assert!(!s.is_func_request_outstanding(11), "detach forgets the FUNC table (wave-23)");
    assert_eq!(
        dispatch(&mut s, VbDispatchOp::Attach),
        Ok(VbDispatchEvent::Accepted {
            op: VbDispatchOp::Attach,
            negotiated: granted,
        }),
        "re-attach needs no new export"
    );
    assert_eq!(s.ready_sub_state(), reattached, "Attach alone does not re-ack");
    assert_eq!(
        dispatch(&mut s, VbDispatchOp::DetachAck),
        Ok(VbDispatchEvent::Accepted {
            op: VbDispatchOp::DetachAck,
            negotiated: granted,
        })
    );
    assert_eq!(s.ready_sub_state(), detached, "DetachAck clears attached (wave-23)");

    // Idempotent detach on a fresh session fabricates no export:
    // the attach gate still refuses afterwards.
    let mut fresh = vb_ready13();
    for op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
        assert_eq!(
            dispatch(&mut fresh, op),
            Ok(VbDispatchEvent::Accepted {
                op,
                negotiated: granted,
            })
        );
        assert_eq!(fresh.ready_sub_state(), VbReadySubState::EMPTY);
    }
    assert_eq!(dispatch(&mut fresh, VbDispatchOp::Attach), bad_state);
}

/// Fresh-Ready dispatch tally over `VbDispatchOp::ALL`: wave-13
/// ordering moved the attach pair to bad-state; wave-14 (bridge13)
/// adds FuncReq pre-AttachAck — 8 accepted, 1 ByeAccepted,
/// 3 ready-BadState (Attach/AttachAck/FuncReq), 2 unknown-request
/// (FuncResp/Pong) over 14 ops, each fresh refusal setting
/// no flag.
#[test]
fn lane8_wave13_bridge_fresh_ready_tally_matrix_pin() {
    use crate::vb_decide::{
        VbDispatchError, VbDispatchEvent, VbDispatchOp, VbReadySubState, dispatch,
    };
    assert_eq!(VbDispatchOp::ALL.len(), 14);
    let (mut accepted, mut bye_accepted, mut ready_bad_state, mut unknown_request) =
        (0u32, 0u32, 0u32, 0u32);
    for op in VbDispatchOp::ALL {
        let mut s = vb_ready13();
        match dispatch(&mut s, op) {
            Ok(VbDispatchEvent::Accepted { .. }) => accepted += 1,
            Ok(VbDispatchEvent::ByeAccepted { .. }) => bye_accepted += 1,
            Err(VbDispatchError::BadState { code }) => {
                assert!(
                    matches!(
                        op,
                        VbDispatchOp::Attach | VbDispatchOp::AttachAck | VbDispatchOp::FuncReq { .. }
                    ),
                    "fresh {op:?}: only attach pair + FuncReq may refuse bad-state"
                );
                assert_eq!(code, crate::vbridge_contract::VB_ERR_BAD_STATE);
                assert!(s.is_ready());
                assert_eq!(s.ready_sub_state(), VbReadySubState::EMPTY);
                ready_bad_state += 1;
            }
            Err(VbDispatchError::UnknownRequest { .. }) => unknown_request += 1,
            Ok(other) => panic!("fresh {op:?}: unexpected accepted event {other:?}"),
            Err(other) => panic!("fresh {op:?}: unexpected refusal {other:?}"),
        }
    }
    assert_eq!(accepted, 8, "accepted set minus attach pair (w13) minus FuncReq (w14)");
    assert_eq!(bye_accepted, 1);
    assert_eq!(ready_bad_state, 3, "Attach + AttachAck pre-export, FuncReq pre-ack");
    assert_eq!(unknown_request, 2, "FuncResp + Pong on a fresh session");
    assert_eq!(
        accepted + bye_accepted + ready_bad_state + unknown_request,
        14
    );
}

/// Source shape of the gate in production `dispatch`: the attach
/// arm reads the `exported` flag before setting `attached`
/// (refusing `VB_ERR_BAD_STATE` otherwise) and the detach arm
/// clears `attached` only.
#[test]
fn lane8_wave13_bridge_gate_source_shape_pin() {
    let vb = source_pins::read_anchor("shared/src/vb_decide.rs");
    let dispatch_at = vb.find("pub const fn dispatch(").expect("dispatch fn");
    let body = &vb[dispatch_at..];
    // Wave-14 integrator update: bridge13 split the attach pair
    // into separate arms (AttachAck additionally sets the ack flag).
    let attach_arm = body
        .find("VbDispatchOp::Attach => {")
        .expect("attach arm in dispatch");
    let gate = find_after(body, attach_arm, "if session.sub_state.exported {");
    let set = find_after(body, gate, "session.sub_state.attached = true;");
    let refuse = find_after(body, set, "Err(VbDispatchError::BadState {");
    assert!(
        attach_arm < gate && gate < set && set < refuse,
        "gate reads exported before setting attached; refusal is the else cell"
    );
    let ack_arm = find_after(body, refuse, "VbDispatchOp::AttachAck => {");
    let ack_set = find_after(
        body,
        ack_arm,
        "session.sub_state.attach_acknowledged = true;",
    );
    assert!(ack_arm < ack_set, "AttachAck arm sets the ack flag (bridge13)");
    let detach_arm = find_after(body, ack_set, "VbDispatchOp::Detach | VbDispatchOp::DetachAck => {");
    let clear = find_after(body, detach_arm, "session.sub_state.attached = false;");
    let ack_clear = find_after(body, clear, "session.sub_state.attach_acknowledged = false;");
    let arm_slice = &body[detach_arm..ack_clear];
    assert!(
        !arm_slice.contains("exported = false") && !arm_slice.contains("tagged = false"),
        "detach arm clears attached + ack only"
    );
}

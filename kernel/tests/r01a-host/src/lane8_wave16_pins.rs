//! Lane 8 Wave-16 (fresh verification of integrated tip `3565bb746`,
//! wave range `760849380..3565bb746`): independent pins for the seven
//! Wave-16 items in scope — (1) the virtio-blk argv consumer
//! (validation order, zero-pair untouched, never-deref invalid,
//! exactly-one NUL strip, non-UTF-8 fallback), (2) the inprocess
//! truncation fix (guard order validate < cap < staging; the
//! pre-fix silent-truncation shape is absent), (3) delivery
//! admission-balance and store/frame atomicity pin truthfulness
//! against the `scheduler.rs` / `syscall/mod.rs` bodies, (4) FADT
//! STOP honesty (real `parse_fadt_pm_timer` demand; VMX/SVM PM
//! divergence re-read from both backends), (5) `export_id`
//! mint-once semantics (guard, counter rearm, detach stands,
//! exits clear, skeleton-local doc), (6) the markers regex
//! against the current `vmx.rs` layout literal, and (7) the
//! `PageTableEditGuard` API (same lock, private field, no
//! Copy/Clone derive, accessor delegation, zero new takes, try
//! ctor `dead_code` allow). Test-only: these pins observe
//! production sources and exercise mounted production APIs; they
//! change no production code. QEMU is absent: nothing here
//! claims a boot.

use crate::source_pins;
use crate::vb_decide::{
    dispatch, VbDispatchError, VbDispatchOp, VbHello, VbHelloNegotiated, VbReadySubState,
    VbSession, VbSessionEvent, VbVersionError,
};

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

/// Count of non-overlapping occurrences of `needle`.
fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

/// Whitespace-normalised copy (the guard-API sources use CRLF and
/// aligned spacing; order needles must not depend on either).
fn normalized(src: &str) -> String {
    src.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------------
// (1) virtio-blk argv consumer (Lane 1 shell14, wave-16)
// ---------------------------------------------------------------------

/// Order pin: the legacy zero-pair check comes first (bare
/// untouched return), then the non-null / length-bound validation
/// with only its invalid marker logged, and only then the single
/// byte-slice dereference, the exactly-one trailing-NUL strip,
/// and the UTF-8 log with its non-UTF-8 fallback. An invalid
/// pair is therefore never dereferenced.
#[test]
fn lane8_wave16_virtio_argv_order_and_single_nul_strip_pin() {
    // Wave-17 flip: the validation+log body moved into the shared
    // libveridian helper (shell15); the driver delegates through a
    // tag-binding wrapper and dereferences nothing itself. The
    // order legs now pin the helper window.
    let drv = source_pins::read_anchor("crates/virtio-blk-driver/src/main.rs");
    assert!(
        drv.contains("libveridian::syscalls::log_delivered_argv(\"[virtio-blk]\", arg_ptr, arg_len);"),
        "driver must delegate to the shared helper with its tag (wave-17)"
    );
    assert!(
        !drv.contains("from_raw_parts"),
        "driver must not dereference the pair itself (wave-17)"
    );
    let lib = source_pins::read_anchor("libveridian/src/syscalls.rs");
    let w = window(&lib, "pub fn log_delivered_argv(", "pub fn virtio_setup_queue(");
    let zero_at = w.find("if arg_ptr == 0 && arg_len == 0 {").expect("zero-pair check");
    let invalid_at = w
        .find("if arg_ptr == 0 || arg_len == 0 || arg_len > MAX_ARG_BLOCK as u64 {")
        .expect("ptr/length validation");
    let invalid_log_at = w
        .find("\" invalid argv pair\\n\"")
        .expect("invalid marker log");
    let deref_at = w
        .find("core::slice::from_raw_parts(arg_ptr as *const u8, len)")
        .expect("validated slice");
    let strip_at = w
        .find("let name_len = if bytes[len - 1] == 0 { len - 1 } else { len };")
        .expect("exactly-one trailing NUL strip");
    let utf8_at = w.find("core::str::from_utf8(&bytes[..name_len])").expect("utf8 check");
    assert!(
        zero_at < invalid_at && invalid_at < invalid_log_at && invalid_log_at < deref_at,
        "validation must precede any dereference"
    );
    assert!(deref_at < strip_at && strip_at < utf8_at, "strip then utf8 after deref");
    assert_eq!(count(w, "from_raw_parts"), 1, "exactly one dereference site");
    assert!(
        w.contains(" argv=<non-utf8>\\n"),
        "non-UTF-8 argv must log the fallback marker"
    );
    assert!(w.contains("print(name);"), "delivered name must be logged");
    // The strip is a single conditional: no loop may strip more.
    let strip_slice = &w[deref_at..utf8_at];
    assert!(
        !strip_slice.contains("while") && !strip_slice.contains("trim"),
        "NUL strip must remove exactly one trailing NUL: {strip_slice:?}"
    );
}

/// Zero-pair + wiring pin: between the zero-pair check and the
/// validation leg there is only the bare return (no print, no
/// dereference); `_start` names the pair, routes it to the
/// consumer after the existing probe/active prints, and both
/// sides mirror the kernel 256-byte delivered-block bound.
#[test]
fn lane8_wave16_virtio_zero_pair_untouched_and_start_wiring_pin() {
    let drv = source_pins::read_anchor("crates/virtio-blk-driver/src/main.rs");
    // Wave-17 flip: zero-pair legs pin the shared helper window
    // (the driver wrapper only forwards the pair).
    let lib = source_pins::read_anchor("libveridian/src/syscalls.rs");
    let w = window(&lib, "pub fn log_delivered_argv(", "pub fn virtio_setup_queue(");
    let zero_at = w.find("if arg_ptr == 0 && arg_len == 0 {").expect("zero-pair check");
    let invalid_at = w
        .find("if arg_ptr == 0 || arg_len == 0 || arg_len > MAX_ARG_BLOCK as u64 {")
        .expect("validation leg");
    let zero_slice = &w[zero_at..invalid_at];
    assert!(zero_slice.contains("return;"), "zero pair must return immediately");
    assert!(
        !zero_slice.contains("print(") && !zero_slice.contains("from_raw_parts"),
        "zero pair must not log or dereference: {zero_slice:?}"
    );
    assert!(
        drv.contains("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {"),
        "_start must name the delivered pair"
    );
    assert!(
        !drv.contains("_start(_arg0: u64, _arg1: u64)"),
        "_start must not underscore-ignore the pair"
    );
    let start_at = drv.find("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64)").expect("_start");
    let start = &drv[start_at..];
    let active_at = start.find("ring-3 driver active").expect("active print kept");
    let call_at = start.find("log_delivered_argv(arg_ptr, arg_len);").expect("consumer call");
    assert!(active_at < call_at, "consumption follows the probe/active prints");
    assert!(
        !drv.contains("const MAX_ARG_BLOCK"),
        "driver must not redeclare the bound; the helper owns the single mirror (wave-17)"
    );
    assert!(
        lib.contains("pub const MAX_ARG_BLOCK: usize = 256;"),
        "libveridian bound mirror the helper validates against (wave-17)"
    );
    let spawn = source_pins::read_anchor("kernel/src/sched/spawn.rs");
    assert!(
        spawn.contains("pub const MAX_ARG_BLOCK: usize = 256;"),
        "kernel bound the driver mirrors"
    );
}

// ---------------------------------------------------------------------
// (2) inprocess truncation fix (Lane 2 vfs14, wave-16)
// ---------------------------------------------------------------------

/// Guard-order pin: in `send_write`, region validation comes
/// first, then the single `FileTooLarge` cap check, and only
/// then the cap-sized staging copy. Before the fix the copy
/// (capped with `min`) ran immediately after validation, so a
/// contained 4097-byte write staged only 4096 bytes and the
/// driver write reported a silent short success; that order is
/// now structurally absent — the `min` copy sits after the cap.
#[test]
fn lane8_wave16_inprocess_guard_order_validate_cap_staging_pin() {
    let src = source_pins::read_anchor("crates/veridian-vfs-core/src/inprocess_transport.rs");
    let w = window(&src, "fn send_write(&mut self", "fn send_seek(");
    let validate_at = w
        .find("validate_buffer_access(req.buf, false)")
        .expect("region validation first");
    let cap_at = w
        .find("if req.buf.len as usize > VFS_MOCK_MAX_FILE_SIZE {")
        .expect("oversize cap check");
    let min_at = w
        .find("core::cmp::min(req.buf.len as usize, VFS_MOCK_MAX_FILE_SIZE)")
        .expect("cap-sized staging length");
    let stage_at = w
        .find("read_bytes(req.buf.ptr, req.buf.len, &mut temp[..max_len])")
        .expect("staging copy");
    assert!(
        validate_at < cap_at && cap_at < min_at && min_at < stage_at,
        "order must be validate < cap < staging"
    );
    assert_eq!(
        count(w, "req.buf.len as usize > VFS_MOCK_MAX_FILE_SIZE"),
        1,
        "exactly one oversize cap check in send_write"
    );
    let cap_slice = &w[cap_at..stage_at];
    assert!(
        cap_slice.contains("VfsError::FileTooLarge"),
        "oversize staging refusal must be FileTooLarge: {cap_slice:?}"
    );
    // The cap-sized driver write stays after staging (now only
    // reachable with len <= cap, so no truncation can occur).
    let write_at = w.find(".write(entry.driver_handle, &temp[..max_len]").expect("driver write");
    assert!(stage_at < write_at, "driver write must follow staging");
}

// ---------------------------------------------------------------------
// (3) admission balance + store/frame atomicity (Lane 3 proc15)
// ---------------------------------------------------------------------

fn deliver_window(src: &str) -> &str {
    window(src, "fn deliver_arg_block_at_start(", "/// Resume thread from faulted state.")
}

/// Admission-balance pin: the probe slice before `begin` carries
/// neither admission call and exactly one untouched `Ok`
/// fallback; once begun, the sole pre-result return is the
/// begin-failure guard, the closure refusals flow into the
/// captured `result`, and the single `end` is followed by that
/// captured tail — every held exit passes `end` exactly once.
#[test]
fn lane8_wave16_delivery_admission_balance_once_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let w = deliver_window(&sched);
    let begin_at = w.find("vspace_thread_admission_begin(vspace)").expect("admission begin");
    let probe = &w[..begin_at];
    assert!(
        !probe.contains("vspace_thread_admission_begin") && !probe.contains("vspace_thread_admission_end"),
        "probe path must never begin or end admission"
    );
    assert_eq!(count(probe, "return Ok(())"), 1, "one probe Ok fallback");
    assert!(probe.contains("_ => return Ok(()),") && !probe.contains("return Err("), "probe yields Ok untouched");
    assert_eq!(count(w, "vspace_thread_admission_begin(vspace)"), 1, "one begin site");
    assert_eq!(count(w, "vspace_thread_admission_end(vspace)"), 1, "one end site");
    let result_at = w.find("let result: Result<(), &'static str> =").expect("captured result");
    let edit_at = w.find("with_page_table_edit_locked").expect("EDIT span");
    let end_at = w.find("vspace_thread_admission_end(vspace)").expect("admission end");
    let clear_at = w.find("entry_slot.tcb.arg_block_len = 0;").expect("length clear");
    let close_at = find_after(w, clear_at, "});");
    assert!(begin_at < result_at && result_at < edit_at && edit_at < close_at && close_at < end_at, "begin/result/EDIT/close/end order");
    let begin_slice = &w[begin_at..result_at];
    assert_eq!(count(begin_slice, "return Err("), 1, "only the begin-failure guard returns early");
    assert!(begin_slice.contains("return Err(\"VSpace is being destroyed\");"), "begin-failure refusal");
    let held = &w[result_at..end_at];
    assert_eq!(count(held, "return Err("), 3, "three closure refusals into result");
    assert_eq!(count(w, "return Err("), 4, "begin-failure plus closure legs only");
    assert!(!w[close_at..end_at].contains("return"), "no return between close and end");
    let tail = w[end_at + "vspace_thread_admission_end(vspace)".len()..].trim_start();
    assert!(tail.starts_with(';') && tail[1..].trim_start().starts_with("result"), "end followed by captured result");
}

/// CONFIGURE store atomicity pin: on the commit `Ok` branch the
/// block and length stores are adjacent statements inside the
/// single `with_tcb_mut` closure (generation guard first, no
/// drop/lock/alloc/copy between the stores), and `with_tcb_mut`
/// itself takes the THREAD lock exactly once across the call.
#[test]
fn lane8_wave16_configure_store_adjacent_same_hold_pin() {
    let arm_src = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = window(&arm_src, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
    let commit_at = arm.find("configure_user_thread_identity_checked(").expect("identity commit");
    let ok_at = find_after(arm, commit_at, "Ok(()) => {");
    let err_at = find_after(arm, ok_at, "Err(err) => {");
    let ok_branch = &arm[ok_at..err_at];
    assert_eq!(count(ok_branch, "scheduler::with_tcb_mut(target_idx, |tcb| {"), 1, "one store hold");
    let with_at = find_after(arm, ok_at, "scheduler::with_tcb_mut(target_idx, |tcb| {");
    let store_at = arm.find("tcb.arg_block = arg_block;").expect("block store");
    let len_at = arm.find("tcb.arg_block_len = arg_block_len;").expect("length store");
    let len_end = len_at + "tcb.arg_block_len = arg_block_len;".len();
    assert_eq!(count(arm, "tcb.arg_block = arg_block;"), 1, "one block store site");
    assert!(commit_at < ok_at && ok_at < with_at && with_at < store_at && store_at < len_at && len_end < err_at, "commit/Ok/hold/stores order");
    assert_eq!(arm[store_at..len_at].trim_end(), "tcb.arg_block = arg_block;", "stores adjacent");
    let hold = &arm[with_at..len_end];
    assert!(hold.contains("tcb.generation != target_identity.generation"), "generation guard in same hold");
    for bad in ["drop(", ".lock()", "Vec<", "vec!", "Box::", "copy_from_slice"] {
        assert!(!hold.contains(bad), "hold must not drop/relock/alloc/copy: {bad}");
    }
    assert!(!hold.contains("});"), "closure still open at length store");
    let close_at = find_after(arm, len_end, "});");
    assert!(len_end < close_at && close_at < err_at, "hold spans both stores inside Ok branch");
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    // Wave47 lane3 identity: the bare-index TID lookup is gone;
    // the next item resolves a TID to (index, generation).
    assert!(!sched.contains("/// Retrieve thread index by TID."), "bare-index TID lookup removed (wave47)");
    assert!(sched.contains("pub fn thread_identity_by_tid(tid: u64) -> Option<TcbIdentity>"), "identity TID lookup (wave47)");
    let helper = window(&sched, "pub fn with_tcb_mut", "/// Resolve a TID to the stable identity");
    assert_eq!(count(helper, ".lock()"), 1, "with_tcb_mut locks exactly once");
    let lock_at = helper.find("let mut thread = THREADS.get(idx)?.lock();").expect("slot lock");
    let call_at = helper.find("Some(f(&mut entry.tcb))").expect("closure call under lock");
    assert!(lock_at < call_at && !helper.contains("drop("), "closure runs under the single lock");
}

/// Frame-rewrite atomicity pin: after the stored-plan copy
/// succeeds (`?` first), the switch rebuild, rsp/rdi/rsi
/// writes, block zero, and length clear share the single
/// EDIT+THREAD hold — no drop, relock, admission, or return
/// inside the rewrite, and admission ends only after close.
#[test]
fn lane8_wave16_delivery_frame_rewrite_same_hold_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let w = deliver_window(&sched);
    let edit_at = w.find("with_page_table_edit_locked").expect("EDIT take");
    let thread_at = find_after(w, edit_at, "let mut thread = THREADS[thread_idx].lock();");
    let copy_at = w.find("copy_to_user_in_vspace(vspace, layout.block_ptr, &block[..len])").expect("copy");
    let switch_at = w.find("entry_slot.switch_ctx = crate::arch::Context::new_user_thread(").expect("switch rebuild");
    let rsp_at = w.find("entry_slot.tcb.context.rsp = layout.new_rsp;").expect("rsp");
    let rdi_at = w.find("entry_slot.tcb.context.rdi = layout.block_ptr;").expect("rdi");
    let rsi_at = w.find("entry_slot.tcb.context.rsi = len as u64;").expect("rsi");
    let zero_at = w.find("entry_slot.tcb.arg_block = [0; crate::sched::spawn::MAX_ARG_BLOCK];").expect("block zero");
    let clear_at = w.find("entry_slot.tcb.arg_block_len = 0;").expect("length clear");
    let clear_end = clear_at + "entry_slot.tcb.arg_block_len = 0;".len();
    let close_at = find_after(w, clear_at, "});");
    let end_at = w.find("vspace_thread_admission_end(vspace)").expect("admission end");
    assert!(edit_at < thread_at && thread_at < copy_at && copy_at < switch_at, "EDIT/thread/copy order");
    assert!(switch_at < rsp_at && rsp_at < rdi_at && rdi_at < rsi_at && rsi_at < zero_at && zero_at < clear_at, "rewrite order");
    assert!(clear_end < close_at && close_at < end_at, "clear/close/end order");
    assert!(w[copy_at..switch_at].contains(".map_err(|_| \"arg block delivery copy failed\")?;"), "copy ? precedes rewrite");
    for needle in [
        "entry_slot.switch_ctx = crate::arch::Context::new_user_thread(",
        "entry_slot.tcb.context.rsp = layout.new_rsp;",
        "entry_slot.tcb.context.rdi = layout.block_ptr;",
        "entry_slot.tcb.context.rsi = len as u64;",
        "entry_slot.tcb.arg_block = [0; crate::sched::spawn::MAX_ARG_BLOCK];",
        "entry_slot.tcb.arg_block_len = 0;",
    ] {
        assert_eq!(count(w, needle), 1, "one site: {needle}");
    }
    let rewrite = &w[switch_at..clear_end];
    for bad in ["drop(", ".lock()", "vspace_thread_admission", "with_page_table_edit_locked", "return", "copy_to_user_in_vspace"] {
        assert!(!rewrite.contains(bad), "no release inside rewrite: {bad}");
    }
    let closure = &w[edit_at..close_at];
    assert_eq!(count(closure, "THREADS[thread_idx].lock()"), 1, "one THREAD lock in closure");
    assert!(!closure.contains("drop(") && !closure.contains("vspace_thread_admission"), "no drop/admission inside hold");
}

// ---------------------------------------------------------------------
// (4) FADT STOP honesty (Lane 4 linuxboot15, wave-16)
// ---------------------------------------------------------------------

fn fadt_candidate(len: usize, revision: u8, legacy_pm_port: u32, pm_tmr_len: u8) -> Vec<u8> {
    let mut bytes = vec![0u8; len];
    bytes[0..4].copy_from_slice(b"FACP");
    bytes[4..8].copy_from_slice(&(len as u32).to_le_bytes());
    bytes[8] = revision;
    if len >= 80 {
        bytes[76..80].copy_from_slice(&legacy_pm_port.to_le_bytes());
    }
    if len > 91 {
        bytes[91] = pm_tmr_len;
    }
    let sum: u8 = bytes.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
    bytes[9] = 0u8.wrapping_sub(sum);
    bytes
}

/// Behavioural demand pin against the real parser: the honest
/// zero candidate (valid signature/length/checksum, nonzero
/// revision, zero `PM_TMR_BLK`, no X_PM GAS) is refused
/// `NoPmTimerBlock` at both minimum lengths; a nonzero block
/// parses (control, incl. the SVM stub port), proving the demand
/// is exactly the block; revision/length floors stay typed.
#[test]
fn lane8_wave16_fadt_zero_candidate_refused_by_real_parser_pin() {
    use crate::fadt::{
        FADT_MIN_LEN_FLAGS, FADT_MIN_LEN_LEGACY_PM, FadtError, PmTimerAddressSpace,
        PmTimerSourceKind, PmTimerWidth, parse_fadt_pm_timer,
    };
    let zero = fadt_candidate(FADT_MIN_LEN_FLAGS, 1, 0, 0);
    assert_eq!(&zero[0..4], b"FACP");
    assert_eq!(u32::from_le_bytes(zero[4..8].try_into().unwrap()), FADT_MIN_LEN_FLAGS as u32);
    assert_eq!(zero.iter().fold(0u8, |a, &b| a.wrapping_add(b)), 0, "checksum valid");
    assert_eq!(zero[8], 1, "revision nonzero");
    assert_eq!(u32::from_le_bytes(zero[76..80].try_into().unwrap()), 0, "PM_TMR_BLK zero");
    assert_eq!(parse_fadt_pm_timer(&zero), Err(FadtError::NoPmTimerBlock));
    let zero80 = fadt_candidate(FADT_MIN_LEN_LEGACY_PM, 1, 0, 0);
    assert_eq!(parse_fadt_pm_timer(&zero80), Err(FadtError::NoPmTimerBlock));
    let invented = fadt_candidate(FADT_MIN_LEN_FLAGS, 3, 0x408, 4);
    let d = parse_fadt_pm_timer(&invented).expect("nonzero legacy block parses (control)");
    assert_eq!(d.address_space, PmTimerAddressSpace::SystemIo);
    assert_eq!(d.address, 0x408);
    assert_eq!(d.width, PmTimerWidth::Bits24);
    assert_eq!(d.source, PmTimerSourceKind::LegacyBlock);
    let svm_port = fadt_candidate(FADT_MIN_LEN_FLAGS, 3, 0xc108, 4);
    assert_eq!(parse_fadt_pm_timer(&svm_port).expect("SVM port parses (control)").address, 0xc108);
    let rev0 = fadt_candidate(FADT_MIN_LEN_FLAGS, 0, 0x408, 4);
    assert_eq!(parse_fadt_pm_timer(&rev0), Err(FadtError::UnsupportedRevision));
    let short = fadt_candidate(79, 1, 0x408, 4);
    assert_eq!(parse_fadt_pm_timer(&short), Err(FadtError::Truncated));
}

/// Divergence pin: no FADT builder/GPA/load exists in the shared
/// preparation; the VMX PIO whitelist has no ACPI PM port (an
/// unknown port falls through to `Stop`), while the SVM PM stub
/// is backend-local (default base `0xc100`, increment-per-read).
/// Stamping either port into a FADT would fabricate hardware.
#[test]
fn lane8_wave16_fadt_stop_no_shared_pm_device_pin() {
    let fadt = source_pins::read_anchor("kernel/src/acpi/fadt.rs");
    for needle in [
        "pub const FADT_MIN_LEN_LEGACY_PM: usize = 80;",
        "pub const FADT_MIN_LEN_FLAGS: usize = 116;",
        "pub const FADT_MIN_LEN_X_PM: usize = 220;",
        "const OFFSET_PM_TMR_BLK: usize = 76;",
        "const OFFSET_PM_TMR_LEN: usize = 91;",
        "const OFFSET_X_PM_TMR_BLK: usize = 208;",
        "(None, None) => Err(FadtError::NoPmTimerBlock),",
    ] {
        assert!(fadt.contains(needle), "fadt.rs demand must stay: {needle}");
    }
    // Wave-17 flip: the STOP resolved — linuxboot16 builds and
    // loads a real FADT stamping the shared PM timer register,
    // and VMX services that register in its PIO whitelist.
    let linux_boot = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    for present in ["pub fn build_linux_guest_fadt(", "LINUX_GUEST_FADT_GPA", "LINUX_GUEST_FADT_LEN"] {
        assert!(linux_boot.contains(present), "linux_boot.rs must build the guest FADT: {present}");
    }
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    for present in ["LINUX_GUEST_FADT_GPA", "build_linux_guest_fadt", "acpi_fadt"] {
        assert!(vmx.contains(present), "vmx.rs must load the guest FADT: {present}");
    }
    assert!(
        vmx.contains("LINUX_GUEST_ACPI_PM_TIMER_PORT..=LINUX_GUEST_ACPI_PM_TIMER_PORT_LAST"),
        "vmx PIO whitelist must service the shared PM timer register (wave-17)"
    );
    assert!(
        vmx.contains("acpi_pm_timer.wrapping_add(1) & 0x00ffffff"),
        "vmx PM timer must mirror the SVM increment-per-read 24-bit semantics (wave-17)"
    );
    assert!(vmx.contains("fn emulate_linux_pio(io: &PortIoExit, frame: &mut VmExitFrame) -> bool {"), "VMX PIO whitelist fn");
    // Wave47 lane4 PIC/PIT: combined PIC command arm split so
    // PIC1 tracks ICW1/ICW2; data ports and PIT_CMD are explicit
    // size-1 whitelist arms, unknown ports still fall to Stop.
    assert!(!vmx.contains("PIC1_CMD | PIC2_CMD if io.size == 1 => {"), "combined PIC stub arm gone (wave47)");
    for arm in [
        "PIC1_CMD if io.size == 1 => {",
        "PIC2_CMD if io.size == 1 => {",
        "PIC1_DATA if io.size == 1 => {",
        "PIC2_DATA if io.size == 1 => {",
        "PIT_CH0..=PIT_CH2 if io.size == 1 => {",
        "PIT_CMD if io.size == 1 => {",
    ] {
        assert!(vmx.contains(arm), "PIC/PIT whitelist arm: {arm}");
    }
    assert!(vmx.contains("_ => false,"), "unknown PIO port refused by whitelist");
    assert!(vmx.contains("return VmExitAction::Stop;"), "unknown IO stops the run");
    assert!(vmx.contains("memory.load_at_gpa(LINUX_GUEST_RSDT_GPA, &build_linux_guest_rsdt())?;"), "RSDT loaded (wave-17: carrying the FADT entry)");
    assert!(vmx.contains("memory.load_at_gpa(LINUX_GUEST_FADT_GPA, &build_linux_guest_fadt())?;"), "FADT loaded beside the RSDT (wave-17)");
    let svm = source_pins::read_anchor("kernel/src/arch/x86_64/svm.rs");
    for needle in [
        "const ACPI_PM_BASE: u16 = 0xc000;",
        "acpi_pm_base: super::linux_boot::LINUX_GUEST_ACPI_PM_TIMER_BLOCK_BASE_PORT,",
        "fn is_acpi_pm_port(&self, port: u16) -> Option<(u16, u16)> {",
        "self.acpi_pm_timer = self.acpi_pm_timer.wrapping_add(1) & 0x00ffffff;",
    ] {
        assert!(svm.contains(needle), "SVM-local PM stub must stay: {needle}");
    }
}

// ---------------------------------------------------------------------
// (5) export_id mint semantics (Lane 5 bridge15, wave-16)
// ---------------------------------------------------------------------

fn ready_session() -> VbSession {
    let granted = VbHelloNegotiated { version: 1, features: 0 };
    let mut s = VbSession::new();
    assert_eq!(s.on_hello(VbHello::new(1, 1, u32::MAX)), VbSessionEvent::HelloAccepted(granted));
    s
}

/// Behavioural mint pin over the mounted `vb_decide` machine:
/// held id starts at `0`; the first accepted export dispatch
/// (either kind) mints `1` and re-export never remints; the
/// detach pair leaves the id standing with `exported`; BYE, the
/// BYE_ACK confirm, `close()`, and a version refusal all leave
/// `EMPTY` (`0`); pre-HELLO/refused dispatches mint nothing.
#[test]
fn lane8_wave16_export_id_mints_once_machine_pin() {
    assert_eq!(VbReadySubState::EMPTY.export_id, 0);
    assert!(VbReadySubState::EMPTY.is_clear());
    let mut s = ready_session();
    assert_eq!(s.ready_sub_state().export_id, 0, "Ready entry mints nothing");
    dispatch(&mut s, VbDispatchOp::Export).expect("first Export accepted");
    assert_eq!(s.ready_sub_state().export_id, 1, "first Export mints 1");
    assert!(s.ready_sub_state().exported);
    for op in [VbDispatchOp::ExportAck, VbDispatchOp::Export, VbDispatchOp::ExportAck] {
        dispatch(&mut s, op).expect("re-export accepted");
        assert_eq!(s.ready_sub_state().export_id, 1, "{op:?} must not remint");
    }
    dispatch(&mut s, VbDispatchOp::AttachAck).expect("attach ack accepted");
    for op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
        dispatch(&mut s, op).expect("detach accepted");
        assert_eq!(s.ready_sub_state().export_id, 1, "{op:?} leaves the id standing");
        assert!(s.ready_sub_state().exported && !s.ready_sub_state().attached);
    }
    assert_eq!(s.on_non_hello(), VbSessionEvent::NonHelloAccepted);
    assert_eq!(s.ready_sub_state().export_id, 1, "non-exit preserves the id");
    dispatch(&mut s, VbDispatchOp::Bye).expect("BYE accepted");
    assert_eq!(s.ready_sub_state(), VbReadySubState::EMPTY, "BYE clears the id");
    dispatch(&mut s, VbDispatchOp::ByeAck).expect("BYE_ACK accepted");
    assert!(s.is_closed() && s.ready_sub_state().export_id == 0, "confirm keeps 0");
    // ExportAck-first also mints 1; close() clears.
    let mut ack_first = ready_session();
    dispatch(&mut ack_first, VbDispatchOp::ExportAck).expect("first ExportAck accepted");
    assert_eq!(ack_first.ready_sub_state().export_id, 1);
    ack_first.close();
    assert_eq!(ack_first.ready_sub_state(), VbReadySubState::EMPTY, "close clears the id");
    // Pre-HELLO and refused dispatches mint nothing.
    let mut pre = VbSession::new();
    for op in [VbDispatchOp::Export, VbDispatchOp::ExportAck] {
        assert_eq!(dispatch(&mut pre, op), Err(VbDispatchError::BadState { code: crate::vbridge_contract::VB_ERR_BAD_STATE }), "pre-HELLO {op:?}");
        assert_eq!(pre.ready_sub_state().export_id, 0);
    }
    // Version-refused entry holds no id.
    let mut refused = VbSession::new();
    let ev = refused.on_hello(VbHello::new(2, 2, 0));
    assert!(matches!(ev, VbSessionEvent::HelloRefused { error: VbVersionError::PeerAboveMax, .. }));
    assert_eq!(refused.ready_sub_state(), VbReadySubState::EMPTY);
}

/// Source pin for the mint guard, counter rearm, and the
/// skeleton-local documentation: minting sits behind
/// `if !exported` with a saturating advance, entering `Ready`
/// re-arms the counter at `1`, and the field doc states the
/// value is NOT a wire value carried by no payload.
#[test]
fn lane8_wave16_export_id_guard_rearm_skeleton_doc_pin() {
    let src = source_pins::read_anchor("shared/src/vb_decide.rs");
    let w = window(&src, "pub const fn dispatch(", "/// Function-family code carried alongside");
    assert!(w.contains("if !session.sub_state.exported {"), "mint-once guard");
    assert!(w.contains("session.sub_state.export_id = session.next_export_id;"), "mint issues counter");
    assert!(w.contains("saturating_add(1)"), "counter advances saturating");
    assert_eq!(count(&src, "self.next_export_id = 1;"), 1, "Ready entry re-arms once");
    assert!(src.contains("Skeleton-local semantics"), "skeleton-local doc present");
    assert!(src.contains("NOT a wire value yet"), "no-wire-value doc present");
    assert!(src.contains("pub export_id: u64,"), "held value is the u64 field");
    // Detach arms clear attach flags + FUNC/ping (wave-23);
    // exported/id stand.
    let detach_at = w.find("VbDispatchOp::Detach | VbDispatchOp::DetachAck").expect("detach arm");
    let detach = &w[detach_at..detach_at + 1100];
    assert!(detach.contains("session.sub_state.attached = false;"), "detach clears attached");
    assert!(detach.contains("session.func_correlation.clear();"), "detach forgets FUNC table (wave-23)");
    assert!(!detach.contains("exported = false") && !detach.contains("export_id ="), "detach leaves export standing");
}

// ---------------------------------------------------------------------
// (6) markers regex (Lane 6 boot15, wave-16)
// ---------------------------------------------------------------------

/// Source leg: the current `vmx.rs` layout format carries both
/// suffixes contiguously, and the markers pattern requires the
/// `acpi_rsdp` field before the anchored `acpi_rsdt` end — so
/// neither the pre-wave-14 nor the wave-14-only line matches.
/// (Behavioural leg: the report's Python probe — current line
/// matches in both `None` and `Some(..)` arms, stale lines and
/// unanchored mentions do not; the Rust suite cannot run it.)
#[test]
fn lane8_wave16_markers_pattern_requires_both_suffixes_pin() {
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    assert!(
        vmx.contains("[HYP-LINUX] layout boot_params={:#x} cmdline={:#x}+{} kernel={:#x}+{} initramfs={:?}+{} acpi_rsdp={:#x} acpi_rsdt={:#x} acpi_fadt={:#x} acpi_madt={:#x} acpi_xsdt={:#x} acpi_dsdt={:#x} acpi_facs={:#x}"),
        "vmx layout literal must carry the full acpi chain incl facs (wave-24)"
    );
    let markers = source_pins::read_anchor("tools/serial_log_markers.py");
    let pats = window(&markers, "BOOT_STEP_PATTERNS = {", "\nWX_HEADER");
    assert!(pats.contains("\"boot_vmx_linux_layout_acpi_rsdp\": re.compile("), "pattern keeps wave-14 key");
    let rsdp_at = pats.find("acpi_rsdp=0x[0-9a-fA-F]+ ").expect("rsdp field required");
    // Wave-24 flip: anchor requires the full acpi chain incl facs.
    let rsdt_at = pats.find("acpi_facs=0x[0-9a-fA-F]+[ \\t]*$").expect("anchored full-chain end");
    assert!(rsdp_at < rsdt_at, "rsdp must precede anchored rsdt");
}

// ---------------------------------------------------------------------
// (7) guard API (Lane 7 sec14, wave-16)
// ---------------------------------------------------------------------

/// Guard-API pin: the edit lock stays the private `vmm` static;
/// `PageTableEditGuard` is crate-private holding the `'static`
/// spin guard in a private field with no `Copy`/`Clone` derive;
/// the closure accessor delegates to the blocking ctor (same
/// lock, guard live across `f()`); the try ctor is the sole
/// try-take behind `#[allow(dead_code)]`; and no caller gained
/// a new take (syscall nine, scheduler two, guard unnamed).
#[test]
fn lane8_wave16_edit_guard_api_same_lock_no_new_takes_pin() {
    let vmm = source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let n = normalized(&vmm);
    assert!(n.contains("static PAGE_TABLE_EDIT_LOCK: Mutex<()> = Mutex::new(());"), "edit lock static");
    assert!(!n.contains("pub(crate) static PAGE_TABLE_EDIT_LOCK"), "edit lock stays private");
    assert!(n.contains("pub(crate) struct PageTableEditGuard { _guard: spin::MutexGuard<'static, ()>, }"), "guard holds static spin guard privately");
    assert!(!n.contains("pub _guard") && !n.contains("pub(crate) _guard"), "guard field is private");
    let struct_at = n.find("pub(crate) struct PageTableEditGuard {").expect("guard struct");
    let pre = &n[struct_at.saturating_sub(120)..struct_at];
    assert!(!pre.contains("#[derive"), "guard carries no Copy/Clone derive: ...{pre:?}");
    let lock_at = n.find("pub(crate) fn lock_page_table_edit() -> PageTableEditGuard {").expect("blocking ctor");
    let try_at = n.find("pub(crate) fn try_page_table_edit_locked() -> Option<PageTableEditGuard> {").expect("try ctor");
    assert!(lock_at < try_at, "blocking ctor precedes try ctor");
    assert!(n[..try_at].trim_end().ends_with("#[allow(dead_code)]"), "try ctor dead_code allow precedes it");
    let lock_window = &n[lock_at..try_at];
    assert_eq!(count(lock_window, "PAGE_TABLE_EDIT_LOCK.lock()"), 1, "blocking ctor takes once");
    assert!(!lock_window.contains("try_lock"), "blocking ctor never try-locks");
    let acc_at = n.find("pub(crate) fn with_page_table_edit_locked<R>(f: impl FnOnce() -> R) -> R {").expect("accessor");
    let try_window = &n[try_at..acc_at];
    assert_eq!(count(try_window, "PAGE_TABLE_EDIT_LOCK.try_lock()"), 1, "try ctor try-takes once");
    assert!(try_window.contains(".map(|guard| PageTableEditGuard { _guard: guard })"), "try wraps in guard");
    let acc_end = find_after(&n, acc_at, "/// Manages the kernel's page tables.");
    let acc_body = &n[acc_at..acc_end];
    assert!(!acc_body.contains("PAGE_TABLE_EDIT_LOCK"), "accessor delegates, no direct take");
    let delegate_at = acc_body.find("let _page_table_edit = lock_page_table_edit();").expect("delegating take");
    let call_at = acc_body.find("f()").expect("closure call");
    assert!(delegate_at < call_at, "guard take precedes closure call");
    assert_eq!(count(&n, "PAGE_TABLE_EDIT_LOCK.lock()"), 3, "blocking: guard ctor + map + unmap");
    assert_eq!(count(&n, "PAGE_TABLE_EDIT_LOCK.try_lock()"), 1, "try: try ctor only");
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    // Wave-17 flip: the fault-snapshot site migrated to the guard
    // (sec15 first use): 8 accessor takes + exactly 1 blocking
    // guard take in syscall/mod.rs; scheduler stays guard-free.
    assert_eq!(count(&sys, "with_page_table_edit_locked"), 7, "syscall accessor takes (fault + chained + pending + received + wave36 REPLY_RECV completion sites, wave-17..20+36)");
    assert_eq!(count(&sys, "lock_page_table_edit()"), 4, "syscall guard takes: fault-snapshot + chained + pending + received REPLY_RECV sites (wave-20)");
    assert!(!sys.contains("try_page_table_edit_locked"), "syscall must not use the try guard ctor");
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    assert_eq!(count(&sched, "with_page_table_edit_locked"), 2, "scheduler takes unchanged");
    assert!(
        !sched.contains("PageTableEditGuard") && !sched.contains("lock_page_table_edit") && !sched.contains("try_page_table_edit_locked"),
        "scheduler.rs must not use the guard yet"
    );
}

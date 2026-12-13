//! Lane 8 Wave-21 (fresh verification of integrated tip `320fff5a0`,
//! wave range `3d7840357..320fff5a0`): adversarial pins for the four
//! assigned falsification items — (1) sec19 fastpath try-EDIT scope
//! (`try_fastpath_lookup` in `kernel/src/arch/x86_64/syscall.rs`):
//! push_ready/EDIT-taker ordering on the chained arm, the asm
//! return-then-complete order on the direct arms, the early-return
//! reply-target restore census, and the `ep.push_recv` callee
//! exception (blocking THREADS locks in `ipc/endpoint.rs` reached
//! from the SYS_CALL begin-switch Err arm while EDIT is held —
//! pinned truthfully as the narrow REQUEST-CHANGES finding, see the
//! verify doc); (2) the ESP pin registry payload digest, checked
//! against the independently rebuilt artifact hash recorded in the
//! verify doc (clean `cargo clean -p registry` rebuild from the main
//! checkout path); (3) the fs_mock >64-byte name refusal recounted
//! over every `MockFsNode` construction site and the rename path;
//! (4) the `[HYP-LINUX] layout` acpi chain end-to-end (vmx literal at
//! line 1730 (wave47), GPA constant arithmetic, markers pattern pieces).
//! Test-only: these pins observe production sources; they change no
//! production code. QEMU is absent: nothing here claims a boot.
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

// ---------------------------------------------------------------------
// (1) Sec19 fastpath try-EDIT scope: ordering, asm order, restores
// ---------------------------------------------------------------------

/// Chained-arm scope (falsification item b): exactly one
/// `push_ready_checked_inner` call in `try_fastpath_lookup`, strictly
/// after the single `drop(_edit_guard)`, which itself sits strictly
/// after the peer copy and before the REPLY_RECV `CAP_SPACE` try-lock.
/// The try-take sits between `current_thread_idx()` and the sole
/// blocking `THREADS[current_idx].lock()` with no lock held across
/// the try. Direct-arm order (item d): in the asm block the
/// `try_fastpath_lookup` call precedes `cmp rax, 1`, which precedes
/// the `complete_fastpath_switch` call — so the RAII guard drop at
/// the SYS_CALL `return 1` completes before the asm-run completion
/// hook (and its THREADS-blocking switch-out record) executes.
#[test]
fn lane8_wave21_fastpath_edit_scope_and_asm_order_pin() {
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let body_at = arch.find("fn try_fastpath_lookup").expect("fastpath def");
    let body = &arch[body_at..];

    assert_eq!(count(body, "try_page_table_edit_locked()"), 1, "one EDIT try-take");
    assert_eq!(count(body, "drop(_edit_guard)"), 1, "one explicit guard drop");
    assert_eq!(count(body, ".lock()"), 1, "sole blocking .lock() in body (:339)");
    assert_eq!(
        count(body, "push_ready_checked_inner("),
        1,
        "exactly one push_ready call in the fastpath body"
    );
    assert_eq!(count(body, "return 1;"), 3, "three success returns (:506/:705/:831)");

    let idx_at = body.find("current_thread_idx()").expect("idx lookup");
    let take_at = body.find("try_page_table_edit_locked()").expect("try-take");
    let lock_at = body.find("THREADS[current_idx].lock()").expect("blocking lock");
    assert!(idx_at < take_at && take_at < lock_at, "try between lookup and lock");
    let pre_try = &body[idx_at..take_at];
    assert!(
        !pre_try.contains(".lock()") && !pre_try.contains("THREADS["),
        "nothing held across the EDIT try"
    );

    let copy_at = body
        .find("write_recv_output(tx_out_ptr, 0, &msg, &slots, 0)")
        .expect("peer copy");
    let drop_at = body[copy_at..].find("drop(_edit_guard);").expect("guard drop") + copy_at;
    let cap_at = body[drop_at..].find("CAP_SPACE.try_lock()").expect("cap try") + drop_at;
    let push_at = body[drop_at..]
        .find("push_ready_checked_inner(")
        .expect("push_ready call")
        + drop_at;
    assert!(take_at < copy_at && copy_at < drop_at, "guard spans the copy only");
    assert!(drop_at < cap_at, "drop before REPLY_RECV CAP_SPACE try-lock");
    assert!(drop_at < push_at, "drop before push_ready blocking re-locks");

    // Asm order: lookup call, cmp rax,1, then completion call.
    let call_at = arch.find("call {try_fastpath_lookup}").expect("asm lookup call");
    let cmp_at = arch[call_at..].find("cmp rax, 1").expect("asm cmp") + call_at;
    let done_at = arch[cmp_at..]
        .find("call {complete_fastpath_switch}")
        .expect("asm completion call")
        + cmp_at;
    assert!(call_at < cmp_at && cmp_at < done_at, "asm: lookup, cmp, completion");
}

/// The narrow (1a) finding, fixed in sec21: `ep.push_recv` occurs
/// three times in the fastpath body and `push_recv` in
/// `ipc/endpoint.rs` blocking-locks THREADS slots (4 `.lock()` sites
/// in its window, first lock on the pushed thread's own slot) — so
/// the SYS_CALL `begin_switch_out_locked` Err arm (first push site)
/// must drop the receiver THREADS guard before the requeue,
/// mirroring the other two sites. This pin asserts that
/// drop-before-push ordering inside the Err arm so a regression to
/// the latent self-deadlock shape fails here.
#[test]
fn lane8_wave21_fastpath_push_recv_blocking_exception_pin() {
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let body_at = arch.find("fn try_fastpath_lookup").expect("fastpath def");
    let body = &arch[body_at..];
    assert_eq!(count(body, "ep.push_recv("), 3, "push_recv sites (:454/:652/:699)");
    assert_eq!(
        count(body, "begin_switch_out_locked("),
        2,
        "begin-switch sites (SYS_CALL + no-next arms)"
    );
    let first_push = body.find("ep.push_recv(").expect("first push_recv");
    // The Err arm is the begin_switch_out_locked Err arm: the first
    // push_recv follows the first begin_switch_out_locked call, and
    // sec21 drops the receiver + current THREADS guards inside that
    // arm before the blocking requeue (push_recv locks the pushed
    // receiver's own slot first; the current guard is not locked by
    // this call and stays held, as the sec10/sec12 pins require).
    let begin_at = body.find("begin_switch_out_locked(").expect("first begin-switch");
    assert!(begin_at < first_push, "first push_recv is in the begin-switch Err arm");
    let arm = &body[begin_at..first_push];
    for guard in ["drop(receiver_lock);"] {
        let drop_at = arm
            .find(guard)
            .unwrap_or_else(|| panic!("{guard} must appear in the Err arm before push_recv"));
        assert!(
            begin_at + drop_at < first_push,
            "Err-arm {guard} precedes the blocking push_recv (sec21)"
        );
    }

    let ep = source_pins::read_anchor("kernel/src/ipc/endpoint.rs");
    let push = window(&ep, "pub fn push_recv(", "pub fn pop_recv(");
    assert_eq!(count(&push, ".lock()"), 4, "push_recv blocking THREADS locks");
    assert!(
        push.contains("THREADS[thread_idx].lock()"),
        "push_recv first locks the pushed thread's own slot"
    );
}

/// Early-return census (item c): the REPLY_RECV branch consumes the
/// reply target exactly once (`take_reply_target_any`) and every
/// bail except the post-drop no-next begin-switch Err arm restores
/// it by the identical `set_reply_target(reply_identity...)` shape —
/// 19 restores in the body. Total `return 0` census is 43. The two
/// queue pops (`pop_recv_already_locked` SYS_CALL,
/// `pop_send_already_locked` chained) occur once each; their
/// identity-mismatch returns are unreachable by construction (peer
/// rebuilt from the same idx/entry under the held slot lock), as
/// analysed in the verify doc.
#[test]
fn lane8_wave21_fastpath_early_return_restore_census_pin() {
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let body_at = arch.find("fn try_fastpath_lookup").expect("fastpath def");
    let body = &arch[body_at..];
    assert_eq!(count(body, "take_reply_target_any"), 1, "one reply-target take");
    assert_eq!(
        count(
            body,
            "set_reply_target(reply_identity.index, reply_identity.generation)"
        ),
        19,
        "reply-target restores (all bails except no-next Err arm)"
    );
    assert_eq!(count(body, "return 0"), 43, "total bail-to-slowpath census");
    assert_eq!(count(body, "pop_recv_already_locked"), 1, "one recv pop (SYS_CALL)");
    assert_eq!(count(body, "pop_send_already_locked"), 1, "one send pop (chained)");
}

// ---------------------------------------------------------------------
// (2) ESP pin: registry payload digest (rebuild evidence in doc)
// ---------------------------------------------------------------------

/// The pin file literals for wave-21: archive digest/bytes moved
/// with the rebuilt payloads, `payload.registry.elf` is the digest
/// the verify doc independently rebuilt from the main checkout
/// (`cargo clean -p registry --target x86_64-unknown-none`, then the
/// §2 recipe; rebuilt SHA-256 identical, 4,491,552 bytes), and the
/// dummy payload digest is unchanged from the wave-20 pin.
#[test]
fn lane8_wave21_esp_registry_pin_pin() {
    let pin = source_pins::read_anchor("tools/esp-sha256.pin");
    assert!(
        pin.contains("sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8"),
        "wave-21 archive digest literal"
    );
    assert!(pin.contains("bytes=15677440"), "wave-21 archive bytes literal");
    assert!(
        pin.contains(
            "payload.registry.elf=4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca"
        ),
        "registry payload digest = independently rebuilt digest"
    );
    assert!(
        pin.contains(
            "payload.dummy.safetensors=155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526"
        ),
        "dummy payload digest unchanged"
    );
    assert!(pin.contains("source_date_epoch=0"), "pinned epoch literal");
}

// ---------------------------------------------------------------------
// (3) fs_mock >64-byte name refusal: construction + rename recount
// ---------------------------------------------------------------------

/// Every `MockFsNode` construction route recount: `make_root` once
/// (constant `/` name), `make_dir`/`make_file` call sites only in
/// `create_dir`/`create_file` plus the wave-21 unit tests, two
/// `nodes[...] = Some(node)` stores. Both constructors refuse
/// `> VFS_MOCK_MAX_NAME_LEN` with `PathTooLong` before an exact
/// (never `.min`-truncated) copy; no `.min(VFS_MOCK_MAX_NAME_LEN)`
/// remains anywhere in the file. Rename refuses the >64 target in
/// `find_parent_and_name` before any child-list or name mutation,
/// then copies exactly. The remaining `copy_len`/`.min` sites are
/// the file-data cap and the dirent copy (bound is the same 64).
#[test]
fn lane8_wave21_fs_mock_name_refusal_recount_pin() {
    let fm = source_pins::read_anchor("crates/veridian-vfs-core/src/fs_mock.rs");
    assert_eq!(count(&fm, ".min(VFS_MOCK_MAX_NAME_LEN)"), 0, "no name truncation left");
    assert_eq!(count(&fm, "MockFsNode::make_root()"), 1, "root construction once");
    assert_eq!(count(&fm, "MockFsNode::make_dir("), 2, "make_dir: create_dir + 1 test");
    assert_eq!(count(&fm, "MockFsNode::make_file("), 3, "make_file: create_file + 2 tests");
    assert_eq!(
        count(&fm, "self.nodes[id.0 as usize] = Some(node);"),
        2,
        "node stores: create_dir + create_file only"
    );
    for ctor in ["fn make_dir(", "fn make_file("] {
        let w = window(&fm, ctor, "fn name_as_bytes");
        assert!(
            w.contains("if name.len() > VFS_MOCK_MAX_NAME_LEN"),
            "{ctor} refuses over-long names"
        );
        assert!(
            w.contains("return Err(VfsError::PathTooLong);"),
            "{ctor} refusal is typed PathTooLong"
        );
        assert!(
            w.contains("node.name[..name.len()].copy_from_slice(name);"),
            "{ctor} copies exactly, never truncated"
        );
    }
    let parent = window(&fm, "fn find_parent_and_name", "fn check_dir_has_room");
    assert!(
        parent.contains("if name.len() > VFS_MOCK_MAX_NAME_LEN")
            && parent.contains("return Err(VfsError::PathTooLong);"),
        "find_parent_and_name refuses >64 final component typed"
    );
    let rename = window(&fm, "pub fn rename(", "pub fn open_node(");
    let find_at = rename.find("find_parent_and_name(new_path)?").expect("rename parent find");
    let remove_at = rename.find("Self::remove_child").expect("rename child removal");
    let copy_at = rename
        .find("node.name[..new_name.len()].copy_from_slice(new_name);")
        .expect("rename exact copy");
    assert!(
        find_at < remove_at && remove_at < copy_at,
        "rename refusal precedes every mutation; copy is exact"
    );
    let dirent = window(&fm, "pub fn read_dir_entry(", "pub fn read_data(");
    assert!(
        dirent.contains("if name_len > crate::ipc::VFS_DIRENT_NAME_MAX")
            && dirent.contains("name[..name_len].copy_from_slice(&child.name[..name_len]);"),
        "dirent copy refuses oversized stored name_len typed, then copies exactly (wave-22)"
    );
    let ipc = source_pins::read_anchor("crates/veridian-vfs-core/src/ipc.rs");
    assert!(
        ipc.contains("pub const VFS_DIRENT_NAME_MAX: usize = 64;"),
        "wire dirent name bound equals the mock name bound (64)"
    );
}

// ---------------------------------------------------------------------
// (4) Layout chain: vmx literal, GPA arithmetic, markers pieces
// ---------------------------------------------------------------------

/// The `[HYP-LINUX] layout` literal end-to-end: the format string
/// sits at `vmx.rs:1730` (index 1729, wave47 +2) carrying the full ordered
/// suffix chain `rsdp, rsdt, fadt, madt, xsdt, dsdt` ending the
/// format; the GPA constants chain 0xE0000 +48 +48 +224 +64 +64 to
/// the fixture literals the python probe exercised (0xe01c0 DSDT);
/// the markers file still cites 1728 (tools lag, wave47) and carries each new suffix exactly
/// once in its pattern text. The pattern-vs-literal behaviour
/// (exact-shape match, pre-wave21 rejects) is probed in Python —
/// see the verify doc.
#[test]
fn lane8_wave21_layout_chain_literal_and_gpa_pin() {
    use crate::linux_boot::{
        LINUX_GUEST_DSDT_GPA, LINUX_GUEST_FADT_GPA, LINUX_GUEST_MADT_GPA, LINUX_GUEST_RSDP_GPA,
        LINUX_GUEST_RSDT_GPA, LINUX_GUEST_XSDT_GPA,
    };
    assert_eq!(LINUX_GUEST_RSDP_GPA, 0x000E_0000, "RSDP = BIOS window start");
    assert_eq!(LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDP_GPA + 48, "RSDT +48");
    assert_eq!(LINUX_GUEST_FADT_GPA, LINUX_GUEST_RSDT_GPA + 48, "FADT +48");
    assert_eq!(LINUX_GUEST_MADT_GPA, LINUX_GUEST_FADT_GPA + 224, "MADT +224");
    assert_eq!(LINUX_GUEST_XSDT_GPA, LINUX_GUEST_MADT_GPA + 64, "XSDT +64");
    assert_eq!(LINUX_GUEST_DSDT_GPA, LINUX_GUEST_XSDT_GPA + 64, "DSDT +64");
    assert_eq!(LINUX_GUEST_DSDT_GPA, 0x000E_01C0, "DSDT fixture literal");

    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let lines: Vec<&str> = vmx.lines().collect();
    let lit = lines[1729]; // wave47: layout literal 1728 -> 1730
    assert!(
        lit.contains("[HYP-LINUX] layout boot_params={:#x}"),
        "layout format at vmx.rs:1730 (wave47)"
    );
    assert!(
        lit.contains(
            "acpi_rsdp={:#x} acpi_rsdt={:#x} acpi_fadt={:#x} acpi_madt={:#x} acpi_xsdt={:#x} acpi_dsdt={:#x} acpi_facs={:#x}"
        ),
        "full ordered acpi suffix chain incl facs ends the format (wave-24)"
    );

    let mk = source_pins::read_anchor("tools/serial_log_markers.py");
    assert_eq!(count(&mk, "vmx.rs:1728"), 1, "markers cite still 1728, lagging vmx 1730 (wave47)");
    for piece in ["acpi_madt=0x", "acpi_xsdt=0x", "acpi_dsdt=0x", "acpi_facs=0x"] {
        assert_eq!(count(&mk, piece), 1, "one pattern piece for {piece}");
    }
    assert!(
        mk.contains("acpi_facs=0x[0-9a-fA-F]+[ \\t]*$"),
        "pattern anchored end-of-line after facs (wave-24)"
    );
}


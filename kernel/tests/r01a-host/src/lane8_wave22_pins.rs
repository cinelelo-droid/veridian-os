//! Lane 8 Wave-22 (fresh verification of integrated tip `468cfdbdf`,
//! wave range `320fff5a0..468cfdbdf`): adversarial pins for the five
//! falsification items — (1) vmx `validate_linux_cmdline` interior-NUL
//! ordering (can empty/1-byte panic before the refusal at
//! `cmdline[..len-1]`? source-order pin; the vmx validator is
//! kernel-private, so the malformed grid is exercised behaviorally
//! against its mounted sibling `linux_boot::linux_guest_cmdline`,
//! whose guard order is pinned beside it); (2) fs_mock wave-22
//! refusal bypass hunt (behavioral: `read_dir_entry` refuses a
//! corrupt stored `name_len` typed, `stat_node` never slices the
//! name, `lookup` via `find_child`/`name_as_bytes` still panics —
//! the Lane 2 wave-23 fix site, pinned truthfully as
//! `#[should_panic]`; mutators create/rename refuse >64 typed);
//! (3) arg-block store/clear anchors recounted whole-file,
//! independently of the Lane 3 proc21 pins; (4) ESP pin/doc/runner
//! consistency (staged-payload hash evidence in the verify doc);
//! (5) Lane 7 sec20 STOP falsification (S1/S2 windows are already
//! lookup-complete single-copy captured spans — the post-drop
//! returns sit outside the take..drop span the bar names; S3/S4/S5
//! keep a peer/caller THREADS lock, conditional copy and publish
//! inside the span). Test-only: no production code changed.
//! QEMU absent: TESTED only.

use crate::source_pins;

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist after offset {from}"))
        + from
}

fn nth(src: &str, needle: &str, n: usize) -> usize {
    let mut at = src.find(needle).expect("anchor must exist");
    for _ in 1..n {
        at = find_after(src, at + needle.len(), needle);
    }
    at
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
// (1) Vmx interior-NUL ordering: empty guard precedes every len-1
// ---------------------------------------------------------------------

/// Falsification target: `validate_linux_cmdline` (`vmx.rs:1356`)
/// checks `is_empty` FIRST (:1357), before the terminal-NUL index
/// (:1360), the wave-22 interior slice (:1365) and the UTF-8 slice
/// (:1373) — all three `len() - 1` uses sit after the guard, so an
/// empty slice returns typed and a 1-byte slice reaches the
/// interior check only as the empty prefix `&cmdline[..0]`, never
/// panicking. Order pinned: empty < terminal < interior < page <
/// UTF-8 (so an oversized slice with an interior NUL reports the
/// interior NUL, typed either way; nothing loads before
/// `validate_linux_layout` returns Ok).
#[test]
fn lane8_wave22_vmx_cmdline_validator_ordering_pin() {
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let v = window(&vmx, "fn validate_linux_cmdline(", "fn validate_guest_range(");
    let empty_at = v.find("if cmdline.is_empty()").expect("empty guard first");
    let term_at = v.find("cmdline[cmdline.len() - 1] != 0").expect("terminal check");
    let interior_at = v
        .find("if cmdline[..cmdline.len() - 1].contains(&0)")
        .expect("wave-22 interior-NUL refusal");
    let page_at = v
        .find("if cmdline.len() > PAGE_SIZE as usize")
        .expect("page bound");
    let utf8_at = v
        .find("core::str::from_utf8(&cmdline[..cmdline.len() - 1]).is_err()")
        .expect("utf8 check");
    assert!(
        empty_at < term_at && term_at < interior_at && interior_at < page_at && page_at < utf8_at,
        "guard order empty < terminal < interior < page < utf8"
    );
    assert_eq!(
        count(v, "cmdline.len() - 1"),
        3,
        "exactly three len-1 uses, all after the empty guard (:1360/:1365/:1373)"
    );
    for needle in [
        "\"cmdline is empty\"",
        "\"cmdline is not NUL terminated\"",
        "\"cmdline has interior NUL\"",
        "\"cmdline exceeds one page\"",
        "\"cmdline is not UTF-8\"",
    ] {
        assert!(v.contains(needle), "typed refusal kept: {needle}");
    }
    // Selector mirror (`linux_boot.rs:727`): empty/lone-NUL fall
    // back before any len-1 use; window bound precedes the slices.
    let lb = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    let sel = window(&lb, "pub fn linux_guest_cmdline<'a>(", "pub const LINUX_GUEST_BIOS_WINDOW_START");
    let fb_at = sel
        .find("if bytes.is_empty() || bytes == b\"\\0\"")
        .expect("selector empty/lone-NUL fallback guard");
    let first_len1 = sel.find("bytes.len() - 1").expect("selector len-1 use");
    assert!(fb_at < first_len1, "selector guard precedes every len-1 use");
}

/// Malformed grid over the mounted selector (behavioral): the same
/// shapes the vmx validator must refuse typed. Empty and lone-NUL
/// select the fallback (counted absent, never a panic); a 1-byte
/// non-NUL refuses not-terminated; interior NUL, invalid UTF-8 and
/// over-window refuse typed with their own messages; a well-formed
/// slice passes through byte-identical.
#[test]
fn lane8_wave22_cmdline_selector_malformed_grid_pin() {
    use crate::linux_boot::{linux_guest_cmdline, LinuxBootError};
    let fb: &[u8] = b"fb\0";
    let err = |msg: &'static str| Err(LinuxBootError::InvalidLinuxPayload(msg));
    assert_eq!(linux_guest_cmdline(Some(b""), fb), Ok(fb), "empty -> fallback");
    assert_eq!(linux_guest_cmdline(Some(b"\0"), fb), Ok(fb), "lone NUL -> fallback");
    assert_eq!(
        linux_guest_cmdline(Some(b"a"), fb),
        err("payload cmdline is not NUL terminated"),
        "1-byte non-NUL refuses typed, no panic"
    );
    assert_eq!(
        linux_guest_cmdline(Some(b"a\0b\0"), fb),
        err("payload cmdline has interior NUL"),
        "interior NUL refuses typed"
    );
    assert_eq!(
        linux_guest_cmdline(Some(b"\xff\0"), fb),
        err("payload cmdline is not UTF-8"),
        "invalid UTF-8 refuses typed"
    );
    assert_eq!(
        linux_guest_cmdline(Some(b"a\0"), fb),
        Ok(&b"a\0"[..]),
        "well-formed passes through"
    );
    let mut over = vec![b'a'; 4096];
    over.push(0);
    assert_eq!(
        linux_guest_cmdline(Some(&over), fb),
        err("payload cmdline exceeds cmdline window"),
        "4097-byte slice refuses typed on the window bound"
    );
}

// ---------------------------------------------------------------------
// (2) fs_mock wave-22 refusal bypass hunt (behavioral + recount)
// ---------------------------------------------------------------------

fn np22(path: &str) -> veridian_vfs_proto::NormalizedPath {
    veridian_vfs_proto::normalize_path_bytes(path.as_bytes()).unwrap()
}

fn fs22_with_child() -> (veridian_vfs_proto::InMemoryMockFs, veridian_vfs_proto::MockNodeId) {
    use veridian_vfs_proto::security::{SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
    use veridian_vfs_proto::{FileMode, InMemoryMockFs};
    let mut fs = InMemoryMockFs::new();
    let id = fs
        .create_file(
            &np22("/child"),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
    (fs, id)
}

/// Wave-22 read path: a stored `name_len` corrupted to 65 through
/// the public `get_node_mut` refuses typed `InvalidInput` at
/// `read_dir_entry` (never a truncated copy carrying the lying
/// count), while a name-free read (`stat_node`) is unaffected —
/// the mixed read surface, honestly split.
#[test]
fn lane8_wave22_fs_mock_corrupt_name_len_read_surface_pin() {
    use veridian_vfs_proto::{MockNodeId, VfsError};
    let (mut fs, id) = fs22_with_child();
    fs.get_node_mut(id).unwrap().name_len = 65;
    assert_eq!(
        fs.read_dir_entry(MockNodeId::new(1), 0),
        Err(VfsError::InvalidInput),
        "read_dir_entry refuses oversized stored name_len typed (wave-22)"
    );
    assert!(
        fs.stat_node(id).is_ok(),
        "stat_node never slices the stored name; corruption does not reach it"
    );
}

/// Wave-23 flip (Lane 2 fix landed): `lookup` walks
/// `find_child`, which compares `child.name_as_bytes()` — now
/// `Option<&[u8]>` via `self.name.get(..name_len)`, so a stored
/// `name_len` of 65 is a no-match (`NotFound`), never a panic
/// and never a truncate-compare alias.
#[test]
fn lane8_wave22_fs_mock_corrupt_lookup_no_match_pin() {
    use veridian_vfs_proto::VfsError;
    let (mut fs, id) = fs22_with_child();
    fs.get_node_mut(id).unwrap().name_len = 65;
    assert_eq!(
        fs.lookup(&np22("/child")),
        Err(VfsError::NotFound),
        "corrupt oversized name_len is a typed no-match, never a panic (wave-23)"
    );
}

/// Mutators cannot store >64 through their own paths: create
/// refuses a 65-byte final component `PathTooLong` and stores no
/// node; rename to a 65-byte target refuses `PathTooLong` before
/// mutation (original name still resolves); exactly-64 creates.
#[test]
fn lane8_wave22_fs_mock_mutator_refusals_pin() {
    use veridian_vfs_proto::security::{SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
    use veridian_vfs_proto::{FileMode, VfsError};
    let (mut fs, _id) = fs22_with_child();
    let long65 = format!("a{}", "a".repeat(64));
    assert_eq!(
        fs.create_file(
            &np22(&format!("/{long65}")),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        ),
        Err(VfsError::PathTooLong),
        "create refuses 65-byte name typed"
    );
    assert!(fs.lookup(&np22(&format!("/{long65}"))).is_err(), "no 64-byte alias stored");
    assert_eq!(
        fs.rename(&np22("/child"), &np22(&format!("/{long65}"))),
        Err(VfsError::PathTooLong),
        "rename refuses 65-byte target typed"
    );
    assert!(fs.lookup(&np22("/child")).is_ok(), "refused rename mutates nothing");
    let exact64 = "b".repeat(64);
    assert!(
        fs.create_file(
            &np22(&format!("/{exact64}")),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .is_ok(),
        "exactly-64 name creates whole"
    );
}

/// Store recount (falsification of any other mutator): exactly four
/// `node.name_len =` assignments in production (`make_root` const 1,
/// `make_dir`, `make_file`, `rename` — the fifth whole-file hit is
/// the wave-22 unit test corrupting via `get_node_mut`); two
/// `nodes[…]=Some(node)` create stores plus the root store. The
/// guarded slices are the constructors (guard precedes copy) and
/// rename (refusal in `find_parent_and_name` precedes removal and
/// the exact copy); `read_dir_entry`'s refusal precedes its slice;
/// `name_as_bytes` was the one unguarded stored-length slice (guarded wave-23).
#[test]
fn lane8_wave22_fs_mock_name_store_recount_pin() {
    let fm = source_pins::read_anchor("crates/veridian-vfs-core/src/fs_mock.rs");
    assert_eq!(count(&fm, "node.name_len = "), 4, "four production name_len stores");
    assert_eq!(
        count(&fm, "self.nodes[id.0 as usize] = Some(node);"),
        2,
        "create_dir + create_file stores only"
    );
    assert_eq!(
        count(&fm, "fs.nodes[1] = Some(MockFsNode::make_root());"),
        1,
        "root store once (new())"
    );
    for ctor in ["fn make_dir(", "fn make_file("] {
        let w = window(&fm, ctor, "fn name_as_bytes");
        let guard_at = w.find("if name.len() > VFS_MOCK_MAX_NAME_LEN").expect("ctor guard");
        let copy_at = w.find("node.name[..name.len()].copy_from_slice(name);").expect("ctor copy");
        assert!(guard_at < copy_at, "{ctor} guard precedes exact copy");
    }
    let rename_at = fm.find("pub fn rename(").expect("rename def");
    let find_at = find_after(&fm, rename_at, "find_parent_and_name(new_path)?");
    let remove_at = find_after(&fm, rename_at, "Self::remove_child");
    let copy_at = find_after(&fm, rename_at, "node.name[..new_name.len()].copy_from_slice(new_name);");
    assert!(
        find_at < remove_at && remove_at < copy_at,
        "rename refusal precedes removal and exact copy"
    );
    let dirent = window(&fm, "pub fn read_dir_entry(", "pub fn read_data(");
    let refuse_at = dirent
        .find("if name_len > crate::ipc::VFS_DIRENT_NAME_MAX")
        .expect("wave-22 refusal");
    let slice_at = dirent
        .find("name[..name_len].copy_from_slice(&child.name[..name_len]);")
        .expect("dirent slice");
    assert!(refuse_at < slice_at, "dirent refusal precedes the slice");
    assert!(
        fm.contains("fn name_as_bytes(&self) -> Option<&[u8]>")
            && fm.contains("self.name.get(..self.name_len as usize)"),
        "name_as_bytes is the guarded Option slice (Lane 2 wave-23 fix)"
    );
    assert!(
        fm.contains("if child.name_as_bytes() == Some(name)"),
        "find_child compares Option: oversized stored name_len is no-match"
    );
}

// ---------------------------------------------------------------------
// (3) Arg-block pins truthfulness: independent whole-file recount
// ---------------------------------------------------------------------

/// Recounted from scratch (not via the proc21 pins' windows):
/// whole-`kernel/src` grep shows exactly two `.arg_block =` stores
/// — the CONFIGURE pair in `syscall/mod.rs` (:2207-2208, adjacent,
/// the only `tcb.arg_block = arg_block;` in the tree) and the
/// delivery zero in `scheduler.rs` (:3472-3473 with its length
/// clear) — born as the adjacent zero pair in `tcb.rs` (:371-372).
/// Delivery order re-derived: snapshot len/block < copy `?` <
/// frame seed < block zero < length clear.
#[test]
fn lane8_wave22_arg_block_store_clear_recount_pin() {
    let md = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert_eq!(count(&md, "tcb.arg_block = arg_block;"), 1, "one CONFIGURE block store");
    assert_eq!(
        count(&md, "tcb.arg_block_len = arg_block_len;"),
        1,
        "one CONFIGURE length store"
    );
    let store_at = md.find("tcb.arg_block = arg_block;").expect("store pair");
    let len_store_at = md.find("tcb.arg_block_len = arg_block_len;").expect("length store");
    assert!(
        len_store_at - store_at < 60,
        "store pair adjacent (block then length, :2207-2208)"
    );
    assert_eq!(count(&md, ".arg_block = "), 1, "no other .arg_block store in the syscall file");
    assert_eq!(count(&md, ".arg_block_len = "), 1, "no other .arg_block_len store in the syscall file");

    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    assert_eq!(count(&sched, ".arg_block = "), 1, "one delivery zero in scheduler.rs");
    assert_eq!(
        count(&sched, "entry_slot.tcb.arg_block_len = 0;"),
        1,
        "one delivery length clear (the only .arg_block_len = store in scheduler.rs)"
    );
    assert_eq!(count(&sched, ".arg_block_len = "), 1, "no other length store in scheduler.rs");
    let delivery = window(&sched, "fn deliver_arg_block_at_start(", "pub fn fault_reply_thread(");
    let len_at = delivery.find("let len = entry_slot.tcb.arg_block_len;").expect("len snapshot");
    let block_at = delivery.find("let block = entry_slot.tcb.arg_block;").expect("block snapshot");
    let copy_at = delivery
        .find("copy_to_user_in_vspace(vspace, layout.block_ptr, &block[..len])")
        .expect("delivery copy");
    let seed_at = delivery
        .find("entry_slot.switch_ctx = crate::arch::Context::new_user_thread(")
        .expect("frame seed");
    let zero_at = delivery
        .find("entry_slot.tcb.arg_block = [0; crate::sched::spawn::MAX_ARG_BLOCK];")
        .expect("block zero");
    let clear_at = delivery.find("entry_slot.tcb.arg_block_len = 0;").expect("length clear");
    assert!(
        len_at < block_at && block_at < copy_at && copy_at < seed_at && seed_at < zero_at && zero_at < clear_at,
        "delivery order snapshot < copy < seed < zero < clear"
    );

    let tcb = source_pins::read_anchor("kernel/src/sched/tcb.rs");
    assert_eq!(count(&tcb, "arg_block: [0; super::spawn::MAX_ARG_BLOCK],"), 1, "one zero construction");
    assert_eq!(count(&tcb, "arg_block_len: 0,"), 1, "one zero length construction");
    let init_at = tcb.find("arg_block: [0; super::spawn::MAX_ARG_BLOCK],").expect("zero pair");
    let len_init_at = find_after(&tcb, init_at, "arg_block_len: 0,");
    assert!(len_init_at - init_at < 80, "construction defaults are the adjacent zero pair");
}

// ---------------------------------------------------------------------
// (4) ESP pin/doc/runner consistency (hash sample in verify doc)
// ---------------------------------------------------------------------

/// The wave-22 pin literals, the doc §3 table, and the runner's
/// §2 recipe agree: archive + payload digests and byte counts in
/// the pin appear in the doc; `run-phase4-virtio.sh` still carries
/// the default-debug line, the three `cargo build` payload lines
/// and the dummy generation the doc §2 expands; `build-esp.sh`
/// carries the `--check-pin` surface the doc §4 names. (Staged
/// shared-target payload hashes were rehashed independently —
/// see the verify doc; this pin keeps the texts from drifting.)
#[test]
fn lane8_wave22_esp_pin_doc_runner_consistency_pin() {
    let pin = source_pins::read_anchor("tools/esp-sha256.pin");
    for needle in [
        "sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8",
        "bytes=15677440",
        "payload.registry.elf=4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca",
        "payload.llm_agent.elf=78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771",
        "payload.vision_agent.elf=d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec",
        "payload.dummy.safetensors=155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526",
    ] {
        assert!(pin.contains(needle), "pin literal kept: {needle}");
    }
    let doc = source_pins::read_anchor("docs/validation/reproducible-esp-lane9w10.md");
    for needle in [
        "fbf0f048",
        "15677440",
        "4b0e95e1",
        "4491552",
        "78e4d060",
        "5903608",
        "d09cfc81",
        "5270408",
        "155b2f7b",
    ] {
        assert!(doc.contains(needle), "doc table carries {needle}");
    }
    let runner = source_pins::read_anchor("tools/run-phase4-virtio.sh");
    for needle in [
        "build_mode=\"debug\"",
        "cargo build -p registry --target x86_64-unknown-none",
        "cargo build --bin llm_agent --manifest-path llm_agent/Cargo.toml --target x86_64-unknown-none",
        "cargo build --bin vision_agent --manifest-path vision_agent/Cargo.toml --target x86_64-unknown-none",
        "python3 tools/generate_dummy.py",
        "tools/build-esp.sh \"$stage/initramfs.tar\" \"$stage\" \"${tar_entries[@]}\"",
    ] {
        assert!(runner.contains(needle), "runner recipe kept: {needle}");
    }
    let builder = source_pins::read_anchor("tools/build-esp.sh");
    assert!(builder.contains("--check-pin"), "builder still carries --check-pin");
}

// ---------------------------------------------------------------------
// (5) Sec20 STOP falsification: S1/S2 windows vs S3/S4/S5 spans
// ---------------------------------------------------------------------

const ACCESSOR: &str = "crate::mm::vmm::with_page_table_edit_locked(|| {";
const GUARD: &str = "crate::mm::vmm::lock_page_table_edit()";

/// Census unchanged at base: 5 accessor closures + 4 guard takes
/// in `syscall/mod.rs`. S1/S2 shape (the falsifying half): each
/// lookup (`thread_tid` :~515, `sender_tid` :~652) completes
/// before its take, the closure holds exactly one self-copy and
/// no `with_tcb_mut`, and the `return SYS_ERR_IPC_COPYOUT;` arm
/// (exactly 2 in the file) sits AFTER the closure ends — S2's
/// `COPYOUT_BEGIN` before the take and `COPYOUT_END` after the
/// error return, both outside the span. Under the bar as stated
/// ("no early return in the span") S1/S2 already qualify; the
/// disqualifier is post-drop, which a guard swap preserves
/// byte-for-byte. Pinned so a migration (or a doc correction)
/// must update this deliberately.
#[test]
fn lane8_wave22_sec20_s1_s2_window_shape_pin() {
    let md = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert_eq!(count(&md, ACCESSOR), 7, "seven accessor sites (S1-S5 + wave36 REPLY_RECV completions)");
    assert_eq!(count(&md, GUARD), 4, "four guard sites (sec15/17/18/19 shapes)");
    assert_eq!(
        count(&md, "return SYS_ERR_IPC_COPYOUT;"),
        2,
        "exactly the S1+S2 post-drop error arms"
    );

    let take1 = nth(&md, ACCESSOR, 1);
    let tid_at = md.find("thread_tid(sender_idx)").expect("S1 lookup");
    assert!(tid_at < take1 && take1 - tid_at < 1500, "S1 lookup completes before the take");
    let w1_end = find_after(&md, take1, "if let Err(err) = copy_result");
    let w1 = &md[take1..w1_end];
    assert_eq!(count(w1, "write_recv_output("), 1, "S1 span is a single self-copy");
    assert!(!w1.contains("with_tcb_mut"), "S1 span holds no THREADS lookup");
    assert!(
        md[w1_end..].starts_with("if let Err(err) = copy_result"),
        "S1 error return is post-drop (after the closure)"
    );

    let take2 = nth(&md, ACCESSOR, 2);
    let begin_at = md[..take2].rfind("COPYOUT_BEGIN").expect("S2 trace begin before take");
    assert!(begin_at < take2, "COPYOUT_BEGIN precedes the S2 take");
    let w2_end = find_after(&md, take2, "if let Err(err) = copy_result");
    let w2 = &md[take2..w2_end];
    assert_eq!(count(w2, "write_recv_output("), 1, "S2 span is a single self-copy");
    assert!(!w2.contains("with_tcb_mut"), "S2 span holds no THREADS lookup");
    let ret2 = find_after(&md, w2_end, "return SYS_ERR_IPC_COPYOUT;");
    let end2 = find_after(&md, w2_end, "COPYOUT_END");
    assert!(ret2 < end2, "S2 early return precedes COPYOUT_END, both post-drop");
}

/// S3/S4/S5 shape (the STOP-holding half): a THREADS lock opens
/// INSIDE each EDIT span — caller root read + conditional copy
/// (S3), peer generation checks + conditional copy + frame
/// writes + Ready publish (S4/S5) — so no pre-take snapshot
/// reproduces the same span. Pinned at the lock-inside and
/// publish-inside anchors.
#[test]
fn lane8_wave22_sec20_s3_s4_s5_lock_inside_span_pin() {
    let md = source_pins::read_anchor("kernel/src/syscall/mod.rs");

    let take3 = nth(&md, ACCESSOR, 3);
    let w3_end = find_after(&md, take3, "if !caller_thread_found");
    let w3 = &md[take3..w3_end];
    let lock_at = w3.find("scheduler::with_tcb_mut(caller_idx").expect("S3 caller lock inside span");
    let root_at = w3.find("let caller_vspace = tcb.vspace_root;").expect("S3 root read inside span");
    let copy_at = w3.find("copy_from_user_in_vspace(").expect("S3 conditional copy");
    assert!(lock_at < root_at && root_at < copy_at, "S3 root is read under the in-span lock");

    let take4 = nth(&md, ACCESSOR, 4);
    let w4_end = find_after(&md, take4, "if let Some(err) = copy_err");
    let w4 = &md[take4..w4_end];
    assert!(w4.contains("scheduler::with_tcb_mut(rx_idx"), "S4 peer lock inside span");
    assert!(w4.contains("if rx_out_ptr != 0"), "S4 copy conditional inside span");
    assert!(w4.contains("tcb.state = ThreadState::Ready;"), "S4 Ready publish inside span");

    let take5 = nth(&md, ACCESSOR, 5);
    let w5_end = find_after(&md, take5, "if let Some(err) = copy_err");
    let w5 = &md[take5..w5_end];
    assert!(w5.contains("scheduler::with_tcb_mut(tx_idx"), "S5 peer lock inside span");
    assert!(w5.contains("tx_frame.rax != SYS_CALL"), "S5 copy conditional on locked frame field");
    assert!(w5.contains("tcb.state = ThreadState::Ready;"), "S5 Ready publish inside span");
}


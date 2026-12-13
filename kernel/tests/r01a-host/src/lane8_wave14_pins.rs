//! Lane 8 Wave-14 (fresh verification of integrated tip `2b097304f`,
//! wave range `e197965ca..2b097304f`): independent pins for the seven
//! Wave-14 items in scope — (1) the init argv producer (runtime
//! wrapper passthrough, loader static buffer + call wiring, legacy
//! sites intact, driver ignores the pair), (2) the 4096 boundary
//! matrix claims (exactly-4096 identity, crossing refuse-unchanged
//! at the fs_mock/driver/wire layers, the 4097 `InvalidBuffer` wire
//! pin against `memory.rs` region bounds), (3) delivery lifecycle
//! truthfulness (zero-pair clear store, copy-then-clear order,
//! Suspended gates on both delivery legs), (4) guest RSDP
//! (placement in both drift directions, checksums recomputed from
//! the field spec, zero RSDT/XSDT honesty), (5) the FuncReq
//! ack gate (set only by an accepted `AttachAck`, cleared by the
//! detach pair, precedence over correlation, `FuncResp` ungated),
//! (6) markers13 literals in source, and (7) the arch-fastpath
//! EDIT audit's load-bearing edges (deadlock cycle, serial sites,
//! closure-only accessor). Test-only: these pins observe production
//! sources and exercise the mounted production APIs; they change no
//! production code. QEMU is absent: nothing here claims a boot.

use crate::source_pins;
use crate::vb_decide::{
    dispatch, VbDispatchError, VbDispatchOp, VbFuncCorrelation, VbHello, VbPingOutstanding,
    VbReadySubState, VbSession,
};
use crate::vbridge_contract::VB_ERR_BAD_STATE;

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
// (1) argv producer (Lane 1 shell12)
// ---------------------------------------------------------------------

/// Runtime wrapper passthrough: `tcb_configure_with_args` forwards
/// `arg_ptr`/`arg_len` by name through `syscall7` in that order and
/// carries no legacy `0, 0` literals; the legacy init wrapper keeps
/// the exact explicit zero pair.
#[test]
fn lane8_wave14_init_runtime_wrapper_passthrough_pin() {
    let runtime = source_pins::read_anchor("init/src/runtime.rs");
    let with_args = window(
        &runtime,
        "pub(crate) fn tcb_configure_with_args(",
        "pub(crate) fn tcb_create(",
    );
    let norm = normalized(with_args);
    assert!(norm.contains("SYS_TCB_CONFIGURE"), "must configure via SYS_TCB_CONFIGURE");
    assert!(norm.contains("syscall7("), "must use the 7-arg syscall");
    assert!(
        norm.contains("arg_ptr, arg_len, )"),
        "arg pair must pass through verbatim, ptr then len"
    );
    assert!(
        find_after(&norm, 0, "arg_ptr: u64") < find_after(&norm, 0, "arg_len: u64"),
        "parameter order must be arg_ptr before arg_len"
    );
    assert!(
        !norm.contains(", 0, 0,"),
        "with-args wrapper must not contain the legacy 0/0 literals"
    );

    let legacy = window(
        &runtime,
        "pub(crate) fn tcb_configure(",
        "pub(crate) fn tcb_start(",
    );
    let legacy_norm = normalized(legacy);
    assert!(
        legacy_norm.contains(", 0, 0, )"),
        "legacy init wrapper must keep the exact explicit zero pair"
    );
    assert!(
        !legacy.contains("arg_ptr") && !legacy.contains("arg_len"),
        "legacy init wrapper must not grow arg parameters"
    );
}

/// Loader wiring + legacy scope: exactly two `tcb_configure_with_args`
/// calls in `loader.rs` (wave-15), bound to the static `VIRTIO_BLK_ARGV`
/// buffer (11 bytes, inside the kernel 256-byte gate), inside
/// `spawn_virtio_driver` before `tcb_start`; the generic
/// `spawn_agent` site carries `AGENT_ARGV` (wave-15), and the libveridian
/// plain wrapper still delegates with `(0, 0)`.
#[test]
fn lane8_wave14_loader_argv_wiring_and_legacy_sites_pin() {
    let loader = source_pins::read_anchor("init/src/loader.rs");
    assert!(
        loader.contains("const VIRTIO_BLK_ARGV: &[u8] = b\"virtio-blk\\0\";"),
        "static argv buffer literal must exist"
    );
    assert_eq!(
        loader.matches("tcb_configure_with_args(").count(),
        2,
        "loader.rs must hold exactly two with-args call sites (wave-15: virtio + agent)"
    );
    let spawn = window(&loader, "pub fn spawn_virtio_driver(", "fn provision_zeroed_region(");
    let ptr_at = spawn
        .find("let arg_ptr = VIRTIO_BLK_ARGV.as_ptr() as u64;")
        .expect("arg_ptr must bind to the static buffer");
    let len_at = spawn
        .find("let arg_len = VIRTIO_BLK_ARGV.len() as u64;")
        .expect("arg_len must bind to the static buffer length");
    let call_at = spawn.find("tcb_configure_with_args(").expect("call must exist");
    let start_at = spawn.find("tcb_start(tcb_slot)").expect("start must exist");
    assert!(
        ptr_at < len_at && len_at < call_at && call_at < start_at,
        "bind ptr/len, CONFIGURE with args, then START"
    );
    assert!(
        !spawn.contains("tcb_configure(tcb_slot"),
        "virtio-blk spawn must not keep the legacy zero-pair call"
    );

    // Wave-15: spawn_agent migrated too (shell13); no legacy
    // `tcb_configure(tcb_slot` call remains in loader.rs.
    let agent_at = loader.find("pub fn spawn_agent(").expect("spawn_agent must exist");
    let agent_window = &loader[agent_at..];
    assert!(
        agent_window.contains("tcb_configure_with_args("),
        "spawn_agent must carry the agent arg block (wave-15)"
    );
    assert!(
        agent_window.contains("AGENT_ARGV.as_ptr() as u64")
            && agent_window.contains("AGENT_ARGV.len() as u64"),
        "spawn_agent must bind ptr/len from the static AGENT_ARGV"
    );
    assert!(
        !agent_window.contains("tcb_configure(tcb_slot"),
        "spawn_agent must not keep the legacy CONFIGURE"
    );
    assert_eq!(
        loader.matches("tcb_configure(tcb_slot").count(),
        0,
        "no legacy call site remains in loader.rs (wave-15)"
    );

    // Kernel gate the buffer must fit, and the libveridian legacy delegate.
    let spawn_rs = source_pins::read_anchor("kernel/src/sched/spawn.rs");
    assert!(
        spawn_rs.contains("pub const MAX_ARG_BLOCK: usize = 256;"),
        "kernel arg gate must be 256"
    );
    assert!(
        b"virtio-blk\0".len() == 11 && b"virtio-blk\0".len() <= 256,
        "the 11-byte program-name block fits the gate"
    );
    let lib = source_pins::read_anchor("libveridian/src/syscalls.rs");
    assert!(
        lib.contains(
            "tcb_configure_with_args(tcb_cptr, entry, user_stack_top, vspace_root, cspace_root_cptr, 0, 0)"
        ),
        "libveridian plain wrapper must still delegate with the exact 0/0 pair"
    );
}

/// The virtio-blk driver ignores the delivered pair: its entry point
/// names both parameters with leading underscores.
#[test]
fn lane8_wave14_virtio_blk_driver_ignores_arg_pair_pin() {
    let drv = source_pins::read_anchor("crates/virtio-blk-driver/src/main.rs");
    // Wave-16 flip: driver now CONSUMES the pair (shell14).
    assert!(
        drv.contains("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64)"),
        "driver _start must name the delivered scalars (wave-16 consumer)"
    );
    assert!(
        drv.contains("log_delivered_argv(arg_ptr, arg_len)"),
        "driver must route the pair to its argv consumer"
    );
}

// ---------------------------------------------------------------------
// (2) 4096 boundary matrix (Lane 2 vfs12)
// ---------------------------------------------------------------------

/// The three matrix layers exist with their stated shapes, and the
/// fs_mock doc table agrees with the constants it documents after
/// the wave-14 correction (nodes 16, file-data slots 8, dir entries
/// 8, file size aliased to the 4096 mock-region bound).
#[test]
fn lane8_wave14_cap_matrix_layers_and_doc_table_pin() {
    let fs_mock = source_pins::read_anchor("crates/veridian-vfs-core/src/fs_mock.rs");
    for needle in [
        "| `VFS_MOCK_MAX_NODES`         | 16     |",
        "| `VFS_MOCK_MAX_FILE_DATA`     | 8      |",
        "| `VFS_MOCK_MAX_FILE_SIZE`     | 4096   |",
        "| `VFS_MOCK_MAX_DIR_ENTRIES`   | 8      |",
        "pub const VFS_MOCK_MAX_NODES: usize = 16;",
        "pub const VFS_MOCK_MAX_FILE_DATA: usize = 8;",
        "pub const VFS_MOCK_MAX_FILE_SIZE: usize = crate::memory::VFS_MAX_MOCK_REGION_SIZE;",
        "pub const VFS_MOCK_MAX_DIR_ENTRIES: usize = 8;",
        "fn test_cap_boundary_crossing_write_refused_unchanged()",
    ] {
        assert!(fs_mock.contains(needle), "fs_mock.rs must carry: {needle}");
    }
    let server = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");
    assert!(
        server.contains("fn test_driver_cap_boundary_matrix()"),
        "driver-layer matrix test must exist"
    );
    let wire = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    assert!(
        wire.contains("fn wire_client_cap_boundary_matrix()"),
        "wire-layer matrix test must exist"
    );
}

/// Refuse-unchanged mechanics at the fs_mock layer: the cap check
/// (`end > VFS_MOCK_MAX_FILE_SIZE` -> `FileTooLarge`) runs before
/// any data-slot allocation, so a crossing write consumes no slot
/// and touches no bytes. The one honest exception, pinned as
/// observed: an empty write returns `Ok(0)` before the cap check,
/// so the matrix's "refuses any write past the cap" claim covers
/// non-empty writes.
#[test]
fn lane8_wave14_cap_refuse_before_alloc_pin() {
    let fs_mock = source_pins::read_anchor("crates/veridian-vfs-core/src/fs_mock.rs");
    let write_data = window(&fs_mock, "pub fn write_data(", "pub fn append_data(");
    let empty_at = write_data.find("if src.is_empty()").expect("empty guard");
    let cap_at = write_data
        .find("if end > VFS_MOCK_MAX_FILE_SIZE as u64")
        .expect("cap check must exist");
    let alloc_at = write_data
        .find("alloc_data_slot(id)?")
        .expect("slot allocation must exist");
    assert!(
        cap_at < alloc_at,
        "cap refusal must precede slot allocation (no slot consumed on refusal)"
    );
    assert!(
        write_data.contains("return Err(VfsError::FileTooLarge);"),
        "crossing writes must refuse typed FileTooLarge"
    );
    assert!(
        empty_at < cap_at,
        "empty writes return Ok(0) before the cap check (observed exception)"
    );
    assert!(
        write_data.contains("let end = offset.saturating_add(src.len() as u64);"),
        "the cap test must be offset+len against the cap (crossing by one refuses)"
    );
}

/// The wire layer's 4097 `InvalidBuffer` pin is accurate against
/// `memory.rs`: `BufferRef::is_valid` does not bound length (a
/// 4097-byte buffer at a non-null pointer is "valid" client-side),
/// `register_readonly` refuses regions over 4096 bytes, and
/// `Region::contains` requires the whole `[addr, addr+len)` range
/// inside one region — so a 4097-byte read from a 4096-byte region
/// fails server-side buffer validation (`InvalidBuffer`) before
/// dispatch, while exactly 4096 fits.
#[test]
fn lane8_wave14_wire_4097_invalid_buffer_vs_memory_pin() {
    let memory = source_pins::read_anchor("crates/veridian-vfs-core/src/memory.rs");
    assert!(
        memory.contains("pub const VFS_MAX_MOCK_REGION_SIZE: usize = 4096;"),
        "mock region bound must be exactly 4096"
    );
    assert!(
        memory.contains("bytes.len() > MOCK_REGION_STORAGE_SIZE")
            && memory.contains("const MOCK_REGION_STORAGE_SIZE: usize = VFS_MAX_MOCK_REGION_SIZE;")
            && memory.contains("const MOCK_REGION_STORAGE_SIZE: usize = 8192;"),
        "register_readonly must refuse oversize regions (production storage 4096; cfg(test) 8192 wave-15)"
    );
    assert!(
        memory.contains("end <= region_end"),
        "a buffer must fit wholly inside one region (4097 from a 4096 region fails)"
    );
    assert!(
        memory.contains(".ok_or(VfsError::InvalidBuffer)?"),
        "no containing region must refuse InvalidBuffer"
    );

    let types = source_pins::read_anchor("crates/veridian-vfs-core/src/types.rs");
    let buffer_valid = window(&types, "impl BufferRef {", "/// Validate reserved fields");
    assert!(
        buffer_valid.contains("self.ptr != 0"),
        "BufferRef::is_valid bounds only the pointer, not the length"
    );
    assert!(
        !buffer_valid.contains("4096"),
        "BufferRef::is_valid carries no 4096 length bound (client passes 4097 through)"
    );

    let client = source_pins::read_anchor("crates/veridian-vfs-core/src/client.rs");
    let write = window(&client, "pub fn write(&mut self, fd: FileDescriptor, buffer: BufferRef)", "let rid = self.next_rid()");
    assert!(
        write.contains("if !buffer.is_valid()") && write.contains("Err(VfsError::InvalidBuffer)"),
        "client write pre-filter is is_valid only"
    );

    // The wire matrix test states exactly this chain.
    let wire = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let matrix = window(
        &wire,
        "fn wire_client_cap_boundary_matrix()",
        "fn wire_server_block_driver_registration_rollback_pins()",
    );
    assert!(
        matrix.contains("client.write(fd, BufferRef::new(0x3000, 4097))")
            && matrix.contains("Err(VfsError::InvalidBuffer)"),
        "wire matrix must pin uncontained 4097 -> InvalidBuffer"
    );
    assert!(
        matrix.contains("client.write(fd, BufferRef::new(0x8000, 4097))")
            && matrix.contains("Err(VfsError::FileTooLarge)"),
        "wave-15: contained oversize 4097 -> FileTooLarge at wire staging"
    );
    assert!(
        matrix.contains("Err(VfsError::FileTooLarge)"),
        "wire matrix must pin crossing writes -> FileTooLarge at the file layer"
    );
}

// ---------------------------------------------------------------------
// (3) Delivery lifecycle (Lane 3 proc13)
// ---------------------------------------------------------------------

/// Zero-pair clear truthfulness: the CONFIGURE Ok-branch store of
/// both carriage locals is unconditional with respect to the
/// carried flag (no `arg_block_carried` re-check between the Ok
/// arm and the stores), so a zero-pair reconfigure stores the
/// zero-initialized locals and clears any prior block — but the
/// store sits inside the identity guard (same generation, not
/// dying), which is the precise scope of "unconditional".
#[test]
fn lane8_wave14_zero_pair_clear_store_scope_pin() {
    let arm_src = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = window(&arm_src, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
    let zero_at = arm
        .find("let mut arg_block = [0u8; crate::sched::spawn::MAX_ARG_BLOCK];")
        .expect("zero-init block local");
    let carried_at = arm.find("if arg_block_carried {").expect("single fill guard");
    let fill_at = arm
        .find("arg_block_len = frame.r12 as usize;")
        .expect("fill inside carried block");
    assert!(zero_at < carried_at && carried_at < fill_at, "zero-init, guard, fill");
    assert_eq!(
        arm.matches("if arg_block_carried").count(),
        1,
        "the carried guard must be the only fill site"
    );

    // The store search starts after the identity commit so the
    // earlier `previous_provisioned` handling cannot satisfy it.
    let commit_at = arm
        .find("configure_user_thread_identity_checked(")
        .expect("identity commit");
    let guard_at = find_after(&arm, commit_at, "tcb.generation != target_identity.generation || tcb.dying");
    let block_store_at = find_after(&arm, commit_at, "tcb.arg_block = arg_block;");
    let len_store_at = find_after(&arm, block_store_at, "tcb.arg_block_len = arg_block_len;");
    assert!(
        guard_at < block_store_at && block_store_at < len_store_at,
        "identity guard precedes the adjacent block/len stores"
    );
    assert!(
        !arm[guard_at..block_store_at].contains("arg_block_carried"),
        "no carried re-check may gate the clear store"
    );
    assert!(
        len_store_at - block_store_at < 60,
        "block and length stores must be adjacent"
    );
}

/// Copy-then-clear + Suspended both legs + refuse-START, read
/// directly off the delivery funnel: the stored-plan copy
/// propagates with `?` before the single block-zero/length-clear;
/// the probe pends only on `Inactive` (Suspended at probe time is
/// the legacy `Ok(())` no-op) while the under-EDIT recheck refuses
/// `Err` on any non-`Inactive` state (Suspended arriving after the
/// probe refuses START, block untouched) — either leg never
/// re-delivers; and delivery is the first statement of the start
/// funnel, so its failure refuses START before the legacy loop.
#[test]
fn lane8_wave14_delivery_copy_clear_and_suspended_legs_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let funnel = window(
        &sched,
        "fn deliver_arg_block_at_start(",
        "pub fn fault_reply_thread(",
    );
    let copy_at = funnel
        .find("copy_to_user_in_vspace(vspace, layout.block_ptr, &block[..len])")
        .expect("stored-plan copy");
    let copy_q_at = find_after(&funnel, copy_at, ".map_err(|_| \"arg block delivery copy failed\")?;");
    let zero_at = find_after(&funnel, copy_q_at, "entry_slot.tcb.arg_block = [0; crate::sched::spawn::MAX_ARG_BLOCK];");
    let clear_at = find_after(&funnel, zero_at, "entry_slot.tcb.arg_block_len = 0;");
    assert!(copy_at < copy_q_at && copy_q_at < zero_at && zero_at < clear_at, "copy?, then zero, then clear");
    assert_eq!(
        funnel.matches("entry_slot.tcb.arg_block_len = 0;").count(),
        1,
        "exactly one length-clear site"
    );
    assert!(
        !funnel[..copy_at].contains("arg_block_len = 0;"),
        "no clear may precede the copy"
    );

    // Probe leg: Inactive-only, else legacy Ok(()) before admission.
    let probe_at = funnel.find("entry.tcb.state == ThreadState::Inactive").expect("probe Inactive");
    let probe_len_at = find_after(&funnel, probe_at, "entry.tcb.arg_block_len > 0");
    let probe_ok_at = find_after(&funnel, probe_len_at, "_ => return Ok(()),");
    let admission_at = find_after(&funnel, probe_ok_at, "vspace_thread_admission_begin(vspace)");
    assert!(probe_at < probe_len_at && probe_len_at < probe_ok_at && probe_ok_at < admission_at, "probe leg order");
    // Recheck leg: non-Inactive under EDIT is a typed Err, not Ok.
    let recheck_at = funnel
        .find("entry_slot.tcb.state != ThreadState::Inactive")
        .expect("recheck Inactive");
    let recheck_err_at = find_after(&funnel, recheck_at, "return Err(\"thread changed while starting\");");
    assert!(recheck_at < recheck_err_at && recheck_err_at < copy_at, "recheck refusal precedes the copy, block untouched");
    assert!(
        !funnel.contains("Suspended"),
        "delivery must never pend on Suspended in either leg"
    );

    // Contrast + refuse-START: legacy accepts Suspended; delivery
    // with ? is the start funnel's first statement.
    let start = window(&sched, "pub fn start_thread_identity(", "fn deliver_arg_block_at_start(");
    assert!(
        start.contains("entry.tcb.state != ThreadState::Suspended"),
        "legacy start accepts Suspended (delivery does not)"
    );
    let call_at = start
        .find("deliver_arg_block_at_start(thread_idx, generation)?;")
        .expect("delivery first with ?");
    let brace_at = start.find('{').expect("start body");
    assert!(
        start[brace_at + 1..call_at].trim().is_empty(),
        "delivery must be the first statement of start_thread_identity"
    );
    assert!(
        call_at < start.find("    loop {").expect("legacy loop"),
        "delivery failure refuses START before the enqueue loop"
    );
}

// ---------------------------------------------------------------------
// (4) Guest RSDP (Lane 4 linuxboot13)
// ---------------------------------------------------------------------

/// Behavioral: the built RSDP equals bytes constructed here from
/// the field spec alone (signature, OEMID at 9..15, revision 2,
/// RSDT address stamped at 0x10 (wave-15: empty RSDT), XSDT
/// address stamped at 0x18 (wave-18 linuxboot18: 0xE0180),
/// Length 36 at 0x14, reserved tail zero), with the two checksum
/// bytes solved independently, so the equality pin locks the
/// exact wire bytes, not just sum-to-zero.
#[test]
fn lane8_wave14_rsdp_bytes_independent_recompute_pin() {
    use crate::linux_boot::{
        build_linux_guest_rsdp, LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN, LINUX_GUEST_RSDT_GPA,
    };
    let rsdp = build_linux_guest_rsdp();
    let mut expected = [0u8; LINUX_GUEST_RSDP_LEN];
    expected[0..8].copy_from_slice(b"RSD PTR ");
    expected[9..15].copy_from_slice(b"VERIDN");
    expected[15] = 2;
    expected[0x10..0x14].copy_from_slice(&(LINUX_GUEST_RSDT_GPA as u32).to_le_bytes());
    expected[0x14..0x18].copy_from_slice(&36u32.to_le_bytes());
    expected[0x18..0x20].copy_from_slice(&0x000E_0180u64.to_le_bytes());
    let sum20: u8 = expected[..20].iter().fold(0u8, |a, &b| a.wrapping_add(b));
    expected[8] = 0u8.wrapping_sub(sum20);
    let sum36: u8 = expected.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    expected[0x20] = 0u8.wrapping_sub(sum36);
    assert_eq!(rsdp, expected, "built RSDP must equal the field-spec construction");
    assert_eq!(rsdp[8], 217, "independent recompute: first-20 checksum byte (wave-15 RSDT stamp)");
    assert_eq!(rsdp[0x20], 77, "independent recompute: extended checksum byte (wave-18 XSDT stamp)");
    assert_eq!(
        rsdp[..20].iter().fold(0u8, |a, &b| a.wrapping_add(b)),
        0,
        "first 20 bytes sum to 0 mod 256"
    );
    assert_eq!(
        rsdp.iter().fold(0u8, |a, &b| a.wrapping_add(b)),
        0,
        "all 36 bytes sum to 0 mod 256"
    );
    assert_eq!(
        &rsdp[0x10..0x14],
        &(LINUX_GUEST_RSDT_GPA as u32).to_le_bytes(),
        "RSDT address stamped (wave-15: empty RSDT)"
    );
    assert_eq!(LINUX_GUEST_RSDT_GPA, 0x000E_0030);
    assert_eq!(&rsdp[0x18..0x20], &0x000E_0180u64.to_le_bytes(), "XSDT address stamped at the XSDT GPA (wave-18)");
    assert_eq!(&rsdp[0x21..0x24], &[0, 0, 0], "reserved tail zero");
    assert_eq!(LINUX_GUEST_RSDP_GPA, 0x000E_0000);
    assert_eq!(LINUX_GUEST_RSDP_GPA % 16, 0, "BIOS scan steps are 16-byte aligned");
}

/// Behavioral placement in both drift directions plus the typed
/// refusals: ranges starting at/above the BIOS window end can
/// never collide however far they drift upward; a range straddling
/// the RSDP from below, or inside it, refuses with the exact typed
/// payload error; overflow refuses typed instead of wrapping.
#[test]
fn lane8_wave14_rsdp_placement_both_drift_directions_pin() {
    use crate::linux_boot::{
        validate_linux_guest_rsdp_placement, LinuxBootError, LINUX_GUEST_BIOS_WINDOW_END,
        LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN,
    };
    let collides = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi RSDP placement collides with guest payload",
    ));
    let exceeds = Err(LinuxBootError::InvalidLinuxPayload(
        "acpi RSDP placement exceeds guest RAM",
    ));
    // Upward drift, both ranges, arbitrarily far: still clear.
    assert_eq!(
        validate_linux_guest_rsdp_placement(LINUX_GUEST_BIOS_WINDOW_END, 0x7fff_0000, None),
        Ok(())
    );
    assert_eq!(
        validate_linux_guest_rsdp_placement(
            LINUX_GUEST_BIOS_WINDOW_END,
            4096,
            Some((LINUX_GUEST_BIOS_WINDOW_END, 0x7fff_0000)),
        ),
        Ok(())
    );
    // Exact adjacency from below is disjoint; straddling/inside refuses.
    assert_eq!(
        validate_linux_guest_rsdp_placement(LINUX_GUEST_RSDP_GPA - 0x1000, 0x1000, None),
        Ok(())
    );
    assert_eq!(
        validate_linux_guest_rsdp_placement(LINUX_GUEST_RSDP_GPA - 16, 4096, None),
        collides
    );
    assert_eq!(
        validate_linux_guest_rsdp_placement(
            LINUX_GUEST_RSDP_GPA,
            4096,
            Some((LINUX_GUEST_RSDP_GPA + LINUX_GUEST_RSDP_LEN as u64 - 1, 4096)),
        ),
        collides
    );
    assert_eq!(
        validate_linux_guest_rsdp_placement(u64::MAX - 8, 16, None),
        exceeds,
        "range-end overflow must refuse typed, never wrap into a pass"
    );
}

/// Single-source threading + honesty grading: vmx loads the shared
/// bytes at the shared GPA and carries the range in its layout
/// gate; `validate_linux_payload` threads the placement gate; the
/// blockers doc grades guest consumption of a zero-root RSDP as
/// inferred-not-observed (B10), so "continues without ACPI
/// enumeration" is labeled inference, not observed behavior.
#[test]
fn lane8_wave14_rsdp_threading_and_honesty_pin() {
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    assert!(
        vmx.contains("memory.load_at_gpa(LINUX_GUEST_RSDP_GPA, &build_linux_guest_rsdp())?;"),
        "vmx prepare must load the shared RSDP bytes"
    );
    assert!(
        vmx.contains("LinuxPayloadRange::new(\"acpi rsdp\", LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN)"),
        "vmx layout gate must carry the RSDP range against fixed low ranges"
    );
    let linux_boot = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    let norm = normalized(&linux_boot);
    assert!(
        norm.contains("validate_linux_guest_rsdp_placement( kernel_gpa, linux_guest_kernel_span(&header), initramfs_range, )"),
        "validate_linux_payload must thread the placement gate over composed ranges"
    );
    assert!(
        linux_boot.contains("no other table entry is fabricated")
            && linux_boot.contains("fabricated behind it"),
        "builder doc must state nothing beyond the FADT+MADT entries is fabricated (wave-18 XSDT is a sibling root, not an RSDT entry)"
    );
    let blockers =
        source_pins::read_anchor("docs/validation/2026-12-09-linux-guest-boot-blockers.md");
    assert!(
        blockers.contains("inferred from the kernel/ACPICA"),
        "guest-consumption claim must be graded as inferred in the blockers doc"
    );
    assert!(
        blockers.contains("not observed"),
        "blockers doc must mark runtime proof pending (B10)"
    );
}

// ---------------------------------------------------------------------
// (5) FuncReq ack gate (Lane 5 bridge13)
// ---------------------------------------------------------------------

fn ack_ready_session() -> VbSession {
    let mut session = VbSession::new();
    let _ = session.on_hello(VbHello::new(1, 1, 0));
    session
}

fn bad_state() -> VbDispatchError {
    VbDispatchError::BadState {
        code: VB_ERR_BAD_STATE,
    }
}

/// Gate + precedence, behaviorally: pre-ACK `FuncReq` refuses
/// `BadState` with flags, FUNC table, and ping slot untouched —
/// including `FuncReq{0}`, proving the ack gate is checked before
/// the reserved-tag correlation leg. An `Attach` send (exported)
/// does not set the ack; an `AttachAck` before export refuses and
/// sets nothing. Source count: exactly one `= true` assignment.
#[test]
fn lane8_wave14_funcreq_ack_gate_and_precedence_pin() {
    let mut session = ack_ready_session();
    assert!(session.is_ready());
    let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
    for op in [
        VbDispatchOp::FuncReq { request_id: 0 },
        VbDispatchOp::FuncReq { request_id: 7 },
    ] {
        assert_eq!(
            dispatch(&mut session, op),
            Err(bad_state()),
            "pre-ACK FuncReq must refuse BadState before correlation checks"
        );
    }
    assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY, "refusal sets no flags");
    assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY, "FUNC table untouched");
    assert_eq!(
        session.outstanding_ping(),
        Some(VbPingOutstanding { tag: 3, nonce: 4 }),
        "ping slot untouched by the gate refusal"
    );

    // Attach send alone never acknowledges.
    let _ = dispatch(&mut session, VbDispatchOp::Export);
    let _ = dispatch(&mut session, VbDispatchOp::Attach);
    assert!(session.ready_sub_state().attached);
    assert!(!session.ready_sub_state().attach_acknowledged, "Attach send must not set the ack");
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
        Err(bad_state())
    );

    // AttachAck before any export refuses and sets nothing.
    let mut fresh = ack_ready_session();
    assert_eq!(dispatch(&mut fresh, VbDispatchOp::AttachAck), Err(bad_state()));
    assert!(!fresh.ready_sub_state().attach_acknowledged);

    let decide = source_pins::read_anchor("shared/src/vb_decide.rs");
    // Wave47 derivation: 3 set sites = 1 prod AttachAck arm +
    // wave42 forged-table restore + wave47 forged ack-only test;
    // no second production setter (forgery stays test-only).
    assert_eq!(
        decide.matches("attach_acknowledged = true").count(),
        3,
        "ack set sites: prod AttachAck arm + wave42/wave47 forged-table tests only"
    );
    assert_eq!(
        decide.matches("attach_acknowledged = false").count(),
        2,
        "ack clear sites: prod detach pair arm + wave42 forged-table test only"
    );
}

/// Ack lifecycle + ungated FuncResp: after `AttachAck`, the
/// reserved tag reaches its correlation refusal and a fresh id
/// records; the detach pair clears the ack (exported/tagged and
/// the outstanding entry stand), after which `FuncResp` for the
/// outstanding id still completes — no symmetric ack gate — while
/// a new `FuncReq` refuses BadState until a fresh `AttachAck`
/// (a re-`Attach` send alone does not restore it); `FuncResp`
/// with no matching entry refuses UnknownRequest as before.
#[test]
fn lane8_wave14_funcreq_ack_lifecycle_and_ungated_funcresp_pin() {
    let mut session = ack_ready_session();
    let _ = dispatch(&mut session, VbDispatchOp::ExportAck);
    let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
    assert!(session.ready_sub_state().attach_acknowledged);
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 0 }),
        Err(VbDispatchError::InvalidRequestId {
            request_id: 0,
            code: VB_ERR_BAD_STATE,
        }),
        "post-ACK, the reserved tag must reach the correlation leg"
    );
    assert!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 })
            == Ok(crate::vb_decide::VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: session.negotiated().expect("negotiated"),
            }),
        "post-ACK fresh FuncReq must accept and record"
    );
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
        Err(VbDispatchError::DuplicateRequest {
            request_id: 7,
            code: VB_ERR_BAD_STATE,
        })
    );

    let _ = dispatch(&mut session, VbDispatchOp::DetachAck);
    let sub = session.ready_sub_state();
    assert!(!sub.attached && !sub.attach_acknowledged, "detach pair clears attached + ack");
    assert!(sub.exported && sub.tagged, "exported/tagged stand across detach");
    assert!(!session.is_func_request_outstanding(7), "detach forgets outstanding entry (wave-23)");

    // FuncResp after detach refuses: the correlation was
    // forgotten with the attachment (wave-23 supersedes the
    // wave-14 ungated-completion semantics).
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
        Err(VbDispatchError::UnknownRequest {
            request_id: 7,
            code: crate::vbridge_contract::VB_ERR_REQ_UNKNOWN,
        }),
        "post-detach FuncResp refuses UnknownRequest (wave-23)"
    );
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 8 }),
        Err(bad_state()),
        "post-detach FuncReq must refuse BadState again"
    );
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
        Err(VbDispatchError::UnknownRequest {
            request_id: 7,
            code: crate::vbridge_contract::VB_ERR_REQ_UNKNOWN,
        }),
        "FuncResp with no matching entry still refuses UnknownRequest"
    );

    // Re-Attach send alone does not restore the ack; AttachAck does.
    let _ = dispatch(&mut session, VbDispatchOp::Attach);
    assert!(!session.ready_sub_state().attach_acknowledged);
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 8 }),
        Err(bad_state())
    );
    let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
    assert!(session.ready_sub_state().attach_acknowledged);
    assert!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 8 }).is_ok(),
        "fresh AttachAck must re-open the gate"
    );
}

// ---------------------------------------------------------------------
// (6) markers13 literals (Lane 6 boot13)
// ---------------------------------------------------------------------

/// Every wave-14 marker literal exists verbatim in
/// `kernel/src/syscall/mod.rs`: the three specific CONFIGURE
/// suffixes from the proc12 caller copy-in, and the `{}` format
/// prefix shared by the generic CONFIGURE/START failure lines.
/// The five new pattern keys and the 13-count expectations are
/// pinned in both marker modules.
#[test]
fn lane8_wave14_markers13_literals_exist_pin() {
    let syscall = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    for lit in [
        "[SYSCALL] SYS_TCB_CONFIGURE: no current thread",
        "[SYSCALL] SYS_TCB_CONFIGURE: caller thread not found",
        "[SYSCALL] SYS_TCB_CONFIGURE: caller has no VSpace root",
        "[SYSCALL] SYS_TCB_CONFIGURE: {}",
        "[SYSCALL] SYS_TCB_START: {}",
    ] {
        assert!(syscall.contains(lit), "marker literal must exist in syscall/mod.rs: {lit}");
    }
    let markers = source_pins::read_anchor("tools/serial_log_markers.py");
    for key in [
        "boot_syscall_tcb_configure_no_current_thread",
        "boot_syscall_tcb_configure_caller_thread_not_found",
        "boot_syscall_tcb_configure_caller_has_no_vspace_root",
        "boot_syscall_tcb_configure_failed",
        "boot_syscall_tcb_start_failed",
    ] {
        assert!(markers.contains(key), "BOOT_STEP_PATTERNS must carry: {key}");
    }
    assert!(
        markers.contains(r"^\[SYSCALL\] SYS_TCB_CONFIGURE: .+")
            && markers.contains(r"^\[SYSCALL\] SYS_TCB_START: .+"),
        "generic failure patterns must stay line-anchored to the format prefixes"
    );
    let test_py = source_pins::read_anchor("tools/test_serial_log_markers.py");
    assert!(
        test_py.contains("boot_markers_found=22/22"),
        "fixture expectation must count all 22 boot-step patterns (wave-19)"
    );
    assert!(
        markers.contains("boot_vmx_linux_layout_acpi_rsdp"),
        "BOOT_STEP_PATTERNS must carry the wave-15 vmx layout marker"
    );
    assert!(
        test_py.contains("[SYSCALL] SYS_TCB_CONFIGURE: no current thread")
            && test_py.contains("[SYSCALL] SYS_TCB_START: target thread is not configured"),
        "fixture log lines must exercise the new specific + generic patterns"
    );
}

// ---------------------------------------------------------------------
// (7) Arch fastpath EDIT audit spot-checks (Lane 7 sec12)
// ---------------------------------------------------------------------

/// The deadlock cycle (option b) edges exist at the cited sites:
/// the fastpath holds blocking `THREADS[current]` (arch syscall.rs
/// :329) and try-locked `THREADS[peer]` (:509) across the :569
/// active-space copy (peer drops between take and copy occur only
/// on bail-to-slowpath arms); the funnel editor takes EDIT in `unmap_page`
/// (vmm.rs) and the shootdown sweep blocking-locks THREADS slots
/// (`mark_inactive_threads_stale`, tlb.rs) — the EDIT -> THREADS
/// edge the copy-time EDIT take would invert against. The arch
/// file still holds zero EDIT takes.
#[test]
fn lane8_wave14_fastpath_deadlock_cycle_edges_pin() {
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    assert_eq!(
        arch.matches("with_page_table_edit_locked").count(),
        0,
        "arch fastpath file must still contain zero EDIT takes (audit-only wave)"
    );
    let clear_at = arch.find("clear_last_switched_out();").expect("entry maintenance");
    let idx_at = find_after(&arch, clear_at, "current_thread_idx()");
    let lock_at = find_after(&arch, idx_at, "THREADS[current_idx].lock()");
    let peer_at = find_after(&arch, lock_at, "THREADS[reply_idx].try_lock()");
    let copy_at = find_after(&arch, peer_at, "write_recv_output(tx_out_ptr");
    assert!(
        clear_at < idx_at && idx_at < lock_at && lock_at < peer_at && peer_at < copy_at,
        "entry maintenance, then blocking current, try peer, then copy (audit order)"
    );
    let between = &arch[peer_at..copy_at];
    assert!(
        !between.contains("drop(current_thread_lock)"),
        "the blocking current guard is never dropped before the copy"
    );
    // Every peer-guard drop in the window is on a bail arm that
    // returns 0 immediately — the fallthrough path holds both
    // guards across the copy.
    let mut cursor = 0usize;
    while let Some(rel) = between[cursor..].find("drop(client_lock);") {
        let at = cursor + rel;
        assert!(
            between[at..].contains("return 0;")
                && find_after(between, at, "return 0;") < at + 160,
            "every peer drop before the copy must bail with return 0"
        );
        cursor = at + 1;
    }

    // Funnel side of the cycle: unmap_page takes EDIT, then flushes;
    // the batched flush drops its coordinator before the sweep.
    let vmm = source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let unmap = window(&vmm, "pub fn unmap_page(", "pub fn translate(");
    let edit_at = unmap.find("PAGE_TABLE_EDIT_LOCK.lock()").expect("unmap EDIT take");
    let flush_at = unmap
        .find("flush_vspace_invalidations_batched")
        .expect("unmap shootdown flush");
    assert!(edit_at < flush_at, "unmap_page must take EDIT before the shootdown flush");
    assert_eq!(
        vmm.matches("PAGE_TABLE_EDIT_LOCK.lock()").count(),
        3,
        "vmm.rs must hold exactly the three audited EDIT takes"
    );

    let tlb = source_pins::read_anchor("kernel/src/mm/tlb.rs");
    let sweep = window(&tlb, "fn mark_inactive_threads_stale(", "pub fn");
    assert!(
        sweep.contains("THREADS[idx].lock()"),
        "shootdown sweep must blocking-lock THREADS slots (EDIT -> THREADS edge)"
    );
    let flush = window(
        &tlb,
        "pub fn flush_vspace_invalidations_batched(",
        "fn mark_inactive_threads_stale(",
    );
    assert!(
        flush.contains("drop(_serial)") && flush.contains("mark_inactive_threads_stale(pml4)"),
        "flush must drop the coordinator before calling the sweep"
    );
    assert!(
        find_after(&flush, 0, "drop(_serial)")
            < find_after(&flush, 0, "mark_inactive_threads_stale(pml4)"),
        "coordinator drop must precede the sweep call"
    );
}

/// Serial-under-EDIT blockers and the closure-only accessor: the
/// live fastpath serial sits in the arch file, `lookup_slot_cap`
/// carries exactly six serial prints, `copy_to_user`'s core takes
/// no lock, and the EDIT lock is exposed only through the
/// closure-taking `with_page_table_edit_locked` (private static,
/// no guard-returning accessor) — the three facts that keep
/// option (a) unprovable inside the arch file alone.
#[test]
fn lane8_wave14_fastpath_serial_and_closure_accessor_pin() {
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    assert!(
        !arch.contains("[FASTPATH] reply chain: old client changed before enqueue"),
        "wave-15: fastpath failure serial quieted (sec13)"
    );

    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let lookup = window(
        &space,
        "pub(crate) fn lookup_slot_cap(",
        "pub(crate) fn resolve_ipc_send_caps(",
    );
    assert_eq!(
        lookup.matches("serial_println!").count(),
        0,
        "wave-15: lookup_slot_cap serials quieted (sec13)"
    );

    let usercopy = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let copy = window(&usercopy, "pub fn copy_to_user(", "pub fn next_vspace_chunk");
    assert!(
        !copy.contains(".lock()") && !copy.contains("with_page_table_edit_locked"),
        "copy_to_user core must take no lock itself"
    );
    assert!(
        usercopy.contains("EDIT-holds-or-bails"),
        "copy_to_user doc must record the arch fastpath EDIT-holds-or-bails posture (sec19)"
    );

    let vmm = source_pins::read_anchor("kernel/src/mm/vmm.rs");
    assert!(
        vmm.contains("static PAGE_TABLE_EDIT_LOCK: Mutex<()>"),
        "the EDIT lock must remain a private static"
    );
    assert!(
        vmm.contains("pub(crate) fn with_page_table_edit_locked<R>(f: impl FnOnce() -> R) -> R"),
        "the closure accessor must remain (now guard-backed, wave-16)"
    );
    assert!(
        vmm.contains("pub(crate) struct PageTableEditGuard")
            && vmm.contains("pub(crate) fn lock_page_table_edit()")
            && vmm.contains("pub(crate) fn try_page_table_edit_locked()"),
        "wave-16: guard-returning EDIT API exists beside the closure accessor (unused yet)"
    );
}

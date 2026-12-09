//! Lane 8 Wave-15 (fresh verification of integrated tip `760849380`,
//! wave range `2b097304f..760849380`): independent pins for the seven
//! Wave-15 items in scope — (1) the second argv producer
//! (`spawn_agent` + static `AGENT_ARGV`, `_start` pair-ignorance,
//! legacy wrapper intact), (2) 4097 layering (production 4096 consts
//! everywhere, `cfg(test)`-only storage split in `memory.rs` as
//! mounted by r01a, wire-staging `FileTooLarge` exact site,
//! uncontained `InvalidBuffer` retained, never truncate), (3)
//! delivery race-contract pin truthfulness against the
//! `scheduler.rs` body (probe legs + recheck chain order), (4) the
//! empty RSDT (bytes independently recomputed, in-tree parser
//! justification, RSDP linkage at `0xE0030`, typed placement),
//! (5) substate clearing completeness (every Ready exit/entry
//! erased; forged-dirty cells honest at arm level), (6) markers14
//! (vmx layout literal's current shape vs the anchored pattern —
//! drift documented, see the report verdict), and (7) serial
//! quieting (7 sites: zero prints in the windows, returns/callers
//! unchanged, no EDIT taken, no restructure). Test-only: these
//! pins observe production sources and exercise mounted production
//! APIs; they change no production code. QEMU is absent: nothing
//! here claims a boot.

use crate::source_pins;
use crate::vb_decide::{
    dispatch, VbDispatchError, VbDispatchOp, VbFuncCorrelation, VbHello, VbPingOutstanding,
    VbReadySubState, VbSession,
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

// ---------------------------------------------------------------------
// (1) spawn_agent argv producer (Lane 1 shell13, wave-15)
// ---------------------------------------------------------------------

/// Wiring: `AGENT_ARGV` is the static `b"agent\0"` block; the
/// `spawn_agent` window binds ptr/len variables from it and passes
/// them, in order, to `tcb_configure_with_args`, with no legacy
/// `tcb_configure(tcb_slot` call left in the window or the file.
/// Loader-wide there are exactly two with-args sites (virtio-blk +
/// agent) and zero legacy sites (integrator updates in the wave-12
/// and wave-14 pin files state the same and are quoted here).
#[test]
fn lane8_wave15_spawn_agent_argv_producer_wiring_pin() {
    let loader = source_pins::read_anchor("init/src/loader.rs");
    assert!(
        loader.contains("const AGENT_ARGV: &[u8] = b\"agent\\0\";"),
        "AGENT_ARGV must be the static agent program-name block"
    );
    assert_eq!(
        count(&loader, "tcb_configure_with_args("),
        2,
        "loader.rs must hold exactly two with-args sites (virtio + agent)"
    );
    assert_eq!(
        count(&loader, "tcb_configure(tcb_slot"),
        0,
        "no legacy zero-pair call may remain in loader.rs (wave-15)"
    );

    // spawn_agent is the last function in loader.rs; its window
    // runs to end-of-file.
    let agent_at = loader.find("pub fn spawn_agent(").expect("spawn_agent exists");
    let agent = &loader[agent_at..];
    let ptr_at = agent
        .find("let arg_ptr = AGENT_ARGV.as_ptr() as u64;")
        .expect("spawn_agent must bind arg_ptr from AGENT_ARGV");
    let len_at = agent
        .find("let arg_len = AGENT_ARGV.len() as u64;")
        .expect("spawn_agent must bind arg_len from AGENT_ARGV");
    let call_at = agent
        .find("tcb_configure_with_args(")
        .expect("spawn_agent must configure through the with-args wrapper");
    assert!(
        ptr_at < len_at && len_at < call_at,
        "ptr/len binds must precede the with-args call in spawn_agent"
    );
    let call = window(
        agent,
        "tcb_configure_with_args(",
        "== u64::MAX",
    );
    let fields: Vec<&str> = call
        .split(',')
        .map(|f| f.trim())
        .filter(|f| !f.is_empty())
        .collect();
    // Split parts: [call-head + tcb_slot, entry, stack, vspace,
    // cnode, arg_ptr, arg_len, ")"].
    assert_eq!(fields.len(), 8, "with-args call must carry 7 args + close: {call}");
    assert_eq!(fields[5], "arg_ptr", "arg 6 must be the arg_ptr variable");
    assert_eq!(fields[6], "arg_len", "arg 7 must be the arg_len variable");
    assert_eq!(fields[7], ")", "call must close after arg_len");
    assert!(
        !agent.contains("tcb_configure(tcb_slot"),
        "spawn_agent must not fall back to the legacy zero-pair call"
    );
    // Length gate fit: 6 bytes inside the kernel 1..=256 gate.
    assert_eq!(b"agent\0".len(), 6);
    assert!(
        b"agent\0".len() >= 1 && b"agent\0".len() <= crate::spawn::MAX_ARG_BLOCK,
        "agent argv block must fit the kernel length gate"
    );
    // Integrator pin updates (7a13982e5) quote the same end state.
    let wave12 = source_pins::read_anchor("kernel/tests/r01a-host/src/lane8_wave12_pins.rs");
    assert!(
        wave12.contains("assert_eq!(loader.matches(\"tcb_configure(\").count(), 0);"),
        "wave-12 pin must have been updated to zero legacy loader sites"
    );
    let wave14 = source_pins::read_anchor("kernel/tests/r01a-host/src/lane8_wave14_pins.rs");
    assert!(
        wave14.contains("\"loader.rs must hold exactly two with-args call sites (wave-15: virtio + agent)\""),
        "wave-14 pin must have been updated to two with-args sites"
    );
}

/// Entry ignorance + legacy wrapper: the three `spawn_agent`
/// targets declare `_start()` with no parameters (the delivered
/// RDI/RSI pair lands in registers the callees never read), the
/// virtio-blk driver declares the pair underscore-bound, and the
/// libveridian legacy wrapper still delegates with the exact
/// `(0, 0)` pair while the with-args wrapper forwards
/// `arg_ptr`/`arg_len` by name in order.
#[test]
fn lane8_wave15_agent_starts_ignore_pair_and_legacy_wrapper_pin() {
    // Wave-18 flip: llm_agent and vision_agent are now CONSUMERS
    // too (shell16) — every delivered agent consumes the pair.
    for (path, tag) in [
        ("llm_agent/src/main.rs", "[llm_agent]"),
        ("vision_agent/src/main.rs", "[vision_agent]"),
    ] {
        let src = source_pins::read_anchor(path);
        assert!(
            src.contains("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {"),
            "{path} _start must name the delivered pair (wave-18 consumer)"
        );
        assert!(
            src.contains(&format!("log_delivered_argv(\"{tag}\", arg_ptr, arg_len)")),
            "{path} must consume via the shared helper under its tag (wave-18)"
        );
    }
    // Wave-17 flip: registry is now the second CONSUMER (shell15)
    // via the shared libveridian helper; llm/vision stay no-arg.
    let registry = source_pins::read_anchor("registry/src/main.rs");
    assert!(
        registry.contains("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {"),
        "registry _start must name the delivered pair (wave-17 consumer)"
    );
    assert!(
        registry.contains("log_delivered_argv"),
        "registry must consume the pair via the shared helper (wave-17)"
    );
    let virtio = source_pins::read_anchor("crates/virtio-blk-driver/src/main.rs");
    // Wave-16 flip: virtio-blk is now the first CONSUMER (shell14);
    // agents still take no arguments.
    assert!(
        virtio.contains("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {"),
        "virtio-blk _start must name the delivered pair (wave-16 consumer)"
    );

    let lib = source_pins::read_anchor("libveridian/src/syscalls.rs");
    let legacy = window(&lib, "pub fn tcb_configure(", "pub fn tcb_configure_with_args(");
    assert!(
        legacy.contains(
            "tcb_configure_with_args(tcb_cptr, entry, user_stack_top, vspace_root, cspace_root_cptr, 0, 0)"
        ),
        "legacy wrapper must still delegate with the exact (0, 0) pair"
    );
    let with_args = window(&lib, "pub fn tcb_configure_with_args(", "pub fn tcb_start(");
    let ptr_at = with_args.find("arg_ptr,").expect("with-args must forward arg_ptr");
    let len_at = with_args.find("arg_len,").expect("with-args must forward arg_len");
    assert!(ptr_at < len_at, "with-args must forward arg_ptr before arg_len");
    assert!(
        !with_args.contains(", 0, 0)"),
        "with-args wrapper must carry no legacy zero literals at its tail"
    );
}

// ---------------------------------------------------------------------
// (2) 4097 layering (Lane 2 vfs13, wave-15)
// ---------------------------------------------------------------------

/// Source layering: all three production caps are 4096 (the region
/// const, the file-cap alias, the wire data-plane alias); the
/// storage split is `cfg(test)`-only (8192) over `cfg(not(test))`
/// (== the 4096 const), registration refuses past the *storage*
/// size, and the wire staging site validates first (preserving
/// `InvalidBuffer`), then refuses `len > WIRE_DATA_MAX_LEN` with
/// `FileTooLarge` before the snapshot read. Codec framing
/// (`encode_data`) keeps `InvalidMessageSize`.
#[test]
fn lane8_wave15_4096_layering_source_pin() {
    let memory = source_pins::read_anchor("crates/veridian-vfs-core/src/memory.rs");
    assert!(
        memory.contains("pub const VFS_MAX_MOCK_REGION_SIZE: usize = 4096;"),
        "production region cap must stay exactly 4096"
    );
    assert!(
        memory.contains("#[cfg(test)]\nconst MOCK_REGION_STORAGE_SIZE: usize = 8192;"),
        "cfg(test) storage must be the enlarged 8192"
    );
    assert!(
        memory.contains(
            "#[cfg(not(test))]\nconst MOCK_REGION_STORAGE_SIZE: usize = VFS_MAX_MOCK_REGION_SIZE;"
        ),
        "production storage must alias the 4096 const"
    );
    assert!(
        memory.contains("data: [u8; MOCK_REGION_STORAGE_SIZE]"),
        "region backing storage must be sized by the split const"
    );
    assert_eq!(
        count(&memory, "bytes.len() > MOCK_REGION_STORAGE_SIZE"),
        1,
        "register_readonly must refuse past storage size exactly once"
    );
    assert_eq!(
        count(&memory, "size as usize > MOCK_REGION_STORAGE_SIZE"),
        1,
        "register_writable must refuse past storage size exactly once"
    );
    assert!(
        !memory.contains("bytes.len() > VFS_MAX_MOCK_REGION_SIZE"),
        "production registration must not reference the cap directly (storage alias)"
    );

    let fs = source_pins::read_anchor("crates/veridian-vfs-core/src/fs_mock.rs");
    assert!(
        fs.contains(
            "pub const VFS_MOCK_MAX_FILE_SIZE: usize = crate::memory::VFS_MAX_MOCK_REGION_SIZE;"
        ),
        "file cap must alias the 4096 region const"
    );
    // fs refusal precedes allocation/copy (never truncate): the
    // end>cap FileTooLarge return sits before slot allocation.
    let cap_at = fs
        .find("if end > VFS_MOCK_MAX_FILE_SIZE as u64 {")
        .expect("fs cap refusal must exist");
    let alloc_at = find_after(&fs, cap_at, "alloc_data_slot");
    let refuse = &fs[cap_at..alloc_at];
    assert!(
        refuse.contains("return Err(VfsError::FileTooLarge);"),
        "fs cap refusal must return FileTooLarge before allocation"
    );

    let wire = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    assert!(
        wire.contains("pub const WIRE_DATA_MAX_LEN: usize = VFS_MAX_MOCK_REGION_SIZE;"),
        "wire data-plane cap must alias the 4096 region const"
    );
    let staging = window(
        &wire,
        "let len = req.buf.len as usize;",
        "let wire = WireRequest {",
    );
    let validate_at = staging
        .find("validate_buffer_access(req.buf, false)")
        .expect("staging must validate the buffer first");
    let refuse_at = staging
        .find("return err_write(req, VfsError::FileTooLarge);")
        .expect("staging must refuse oversize with FileTooLarge");
    let read_at = staging
        .find("read_bytes(req.buf.ptr, req.buf.len, &mut snap[..len])")
        .expect("staging must snapshot-read after the refusal");
    assert!(
        staging.contains("if len > WIRE_DATA_MAX_LEN {"),
        "staging refusal must gate on WIRE_DATA_MAX_LEN"
    );
    assert!(
        validate_at < refuse_at && refuse_at < read_at,
        "staging order must be validate (InvalidBuffer) -> FileTooLarge -> snapshot read"
    );
    assert_eq!(
        count(&staging, "FileTooLarge"),
        1,
        "staging slice must carry exactly the one FileTooLarge refusal"
    );

    let encode = window(&wire, "pub fn encode_data(", "pub fn decode_data(");
    assert!(
        encode.contains("return Err(VfsError::InvalidMessageSize);"),
        "codec framing must keep InvalidMessageSize (only staging is FileTooLarge)"
    );
    assert!(
        !encode.contains("FileTooLarge"),
        "codec framing must not adopt the staging refusal"
    );
}

/// Behavioral split semantics in the r01a mount: r01a-host depends
/// on `veridian-vfs-core` as a library, so for this build
/// `cfg(test)` is false in the dependency and storage is the
/// production 4096. Registration of 4097 bytes refuses
/// `InvalidInput` in both directions, exactly-4096 registers, and
/// a 4097 buffer against a 4096 region still refuses
/// `InvalidBuffer` (uncontained retained). The enlarged 8192
/// staging exists only in the vfs-core unit-test build (pinned
/// at source above and exercised by its own matrix test there).
#[test]
fn lane8_wave15_r01a_mount_production_storage_refuses_4097_pin() {
    use veridian_vfs_proto::memory::MockUserMemory;
    use veridian_vfs_proto::types::BufferRef;
    use veridian_vfs_proto::{VFS_MOCK_MAX_FILE_SIZE, VFS_MAX_MOCK_REGION_SIZE, VfsError};
    use veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN;

    assert_eq!(VFS_MAX_MOCK_REGION_SIZE, 4096, "region cap must be 4096");
    assert_eq!(VFS_MOCK_MAX_FILE_SIZE, 4096, "file cap must alias 4096");
    assert_eq!(WIRE_DATA_MAX_LEN, 4096, "wire cap must alias 4096");

    let mut mem = MockUserMemory::new();
    let big = [b'x'; 4097];
    assert_eq!(
        mem.register_readonly(0x8000, &big),
        Err(VfsError::InvalidInput),
        "r01a mount: 4097 readonly registration must refuse (production storage)"
    );
    assert_eq!(
        mem.register_writable(0x9000, 4097),
        Err(VfsError::InvalidInput),
        "r01a mount: 4097 writable registration must refuse (production storage)"
    );

    let exact = [b'y'; 4096];
    mem.register_readonly(0x3000, &exact)
        .expect("exactly-4096 registration must succeed");
    assert!(
        mem.validate_buffer_access(BufferRef::new(0x3000, 4096), false)
            .is_ok(),
        "contained 4096 buffer must validate"
    );
    assert_eq!(
        mem.validate_buffer_access(BufferRef::new(0x3000, 4097), false),
        Err(VfsError::InvalidBuffer),
        "uncontained 4097 buffer must still refuse InvalidBuffer"
    );
    // Integrator wave-14 pin update quotes the same staging split.
    let wave14 = source_pins::read_anchor("kernel/tests/r01a-host/src/lane8_wave14_pins.rs");
    assert!(
        wave14.contains("wave-15: contained oversize 4097 -> FileTooLarge at wire staging"),
        "wave-14 pin must carry the wave-15 staging expectation"
    );
}

// ---------------------------------------------------------------------
// (3) delivery race-contract truthfulness (Lane 3 proc14, wave-15)
// ---------------------------------------------------------------------

/// Independent re-derivation of the probe/recheck contract against
/// the `scheduler.rs` body (not Lane 3's pin helpers): probe
/// conjuncts in order generation/dying/rip/state/len under one
/// match guard with the sole `Ok(())` fallback and the probed
/// VSpace captured; under EDIT, the generation guard+refusal,
/// then the combined dying/rip/state/vspace/len disjuncts and
/// their refusal, then layout, copy, frame rewrite, block zero,
/// length clear — strictly ordered, exactly two
/// `thread changed while starting` sites, and a write-free
/// pre-layout slice.
#[test]
fn lane8_wave15_race_contract_chain_truthful_pin() {
    let src = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let start = src.find("fn deliver_arg_block_at_start(").expect("delivery fn exists");
    let rest = &src[start..];
    let end = rest
        .find("/// Resume thread from faulted state.")
        .expect("delivery fn precedes fault-reply docs");
    let w = &rest[..end];

    // Probe slice: before the admission guard.
    let begin_at = w.find("vspace_thread_admission_begin(vspace)").expect("admission guard");
    let probe = &w[..begin_at];
    let chain = [
        "entry.tcb.generation == generation",
        "!entry.tcb.dying",
        "entry.tcb.context.rip != 0",
        "entry.tcb.state == ThreadState::Inactive",
        "entry.tcb.arg_block_len > 0",
    ];
    let mut prev = probe.find("let vspace = {").expect("probe binds vspace local");
    for leg in chain {
        let at = probe.find(leg).expect("probe leg must exist");
        assert!(prev < at, "probe leg {leg:?} must follow the previous leg");
        prev = at;
    }
    let capture_at = probe.find("entry.tcb.vspace_root").expect("probe captures vspace_root");
    let ok_at = probe.find("_ => return Ok(()),").expect("probe Ok fallback");
    assert!(prev < capture_at && capture_at < ok_at, "capture must sit between len leg and Ok fallback");
    assert_eq!(count(probe, "return Ok(())"), 1, "probe must carry exactly one Ok fallback");
    assert!(
        !probe.contains("return Err(")
            && !probe.contains("arg_delivery_layout(")
            && !probe.contains("copy_to_user_in_vspace(")
            && !probe.contains("arg_block_len = 0;"),
        "probe slice must refuse nothing and touch nothing"
    );

    // Recheck chain under EDIT, strictly ordered.
    let edit_at = w.find("with_page_table_edit_locked").expect("EDIT lock");
    let after = |needle: &str| find_after(w, edit_at, needle);
    let order = [
        "Some(entry) if entry.tcb.generation == generation => entry,",
        "_ => return Err(\"thread changed while starting\"),",
        "entry_slot.tcb.dying",
        "entry_slot.tcb.context.rip == 0",
        "entry_slot.tcb.state != ThreadState::Inactive",
        "entry_slot.tcb.vspace_root != vspace",
        "entry_slot.tcb.arg_block_len == 0",
        "return Err(\"thread changed while starting\");",
    ];
    let mut prev = edit_at;
    for leg in order {
        let at = after(leg);
        assert!(prev < at, "recheck leg {leg:?} out of order");
        let _ = prev;
        prev = at;
    }
    assert!(begin_at < edit_at, "admission must precede EDIT");
    let layout_at = w.find("spawn::arg_delivery_layout(").expect("layout");
    let copy_at = w
        .find("copy_to_user_in_vspace(vspace, layout.block_ptr, &block[..len])")
        .expect("copy");
    let frame_at = w
        .find("entry_slot.switch_ctx = crate::arch::Context::new_user_thread(")
        .expect("frame rewrite");
    let zero_at = w
        .find("entry_slot.tcb.arg_block = [0; crate::sched::spawn::MAX_ARG_BLOCK];")
        .expect("block zero");
    let clear_at = w.find("entry_slot.tcb.arg_block_len = 0;").expect("len clear");
    assert!(
        prev < layout_at && layout_at < copy_at && copy_at < frame_at && frame_at < zero_at && zero_at < clear_at,
        "refusal must precede layout < copy < frame < zero < clear"
    );
    assert_eq!(
        count(w, "Err(\"thread changed while starting\")"),
        2,
        "changed-target refusal must exist at exactly two sites"
    );
    let pre_layout = &w[edit_at..layout_at];
    assert!(
        !pre_layout.contains("arg_block_len = 0;")
            && !pre_layout.contains("arg_block = [0;")
            && !pre_layout.contains("switch_ctx =")
            && !pre_layout.contains(".context.rsp =")
            && !pre_layout.contains(".context.rdi =")
            && !pre_layout.contains(".context.rsi ="),
        "pre-layout slice under EDIT must write no frame/context/block/length"
    );
    // VSpace recheck compares against the probed local, never the
    // entry's own (possibly switched) root.
    assert!(
        w.contains("entry_slot.tcb.vspace_root != vspace"),
        "vspace recheck must compare against the probed local"
    );
    assert!(
        !w.contains("entry_slot.tcb.vspace_root != entry_slot.tcb.vspace_root"),
        "vspace recheck must not be vacuous"
    );
}

// ---------------------------------------------------------------------
// (4) RSDT (Lane 4 linuxboot14, wave-15; FADT entry[0] wave-17;
// MADT entry[1] wave-17 linuxboot17)
// ---------------------------------------------------------------------

/// Independent byte recompute: the expected RSDT is rebuilt here
/// from the ACPI header field spec with literal values only
/// (signature, length 44, revision 1, OEMID `VERIDN`, OEM table id
/// `VERIDN  `, OEM revision 1, creator `VERD`, creator revision 1,
/// entry[0] = FADT GPA 0xE0060, entry[1] = MADT GPA 0xE0140,
/// checksum byte solved at offset 9 = 214), and must equal the
/// built table exactly. (Wave-17 linuxboot17 flipped this pin from
/// the one-entry 40-byte shape: length 44, second entry, checksum
/// byte independently recomputed.) The RSDP linkage is likewise
/// recomputed:
/// RSDT address field bytes are `0xE0030` little-endian, first-20
/// checksum byte 217, extended checksum byte 77, XSDT address
/// `0xE0180` (wave-18 linuxboot18 flipped from zero/220).
/// (Values verified by an independent Python recomputation during
/// this verification; see the report.)
#[test]
fn lane8_wave15_rsdt_bytes_independent_recompute_pin() {
    use crate::linux_boot::{
        build_linux_guest_rsdp, build_linux_guest_rsdt, LINUX_GUEST_RSDP_GPA,
        LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN,
    };

    assert_eq!(LINUX_GUEST_RSDT_GPA, 0x000E_0030, "RSDT GPA must be 0xE0030");
    assert_eq!(LINUX_GUEST_RSDP_GPA, 0x000E_0000, "RSDP GPA must be 0xE0000");
    assert_eq!(LINUX_GUEST_RSDT_GPA % 16, 0, "RSDT GPA must be 16-byte aligned");
    assert!(
        LINUX_GUEST_RSDP_GPA + 36 <= LINUX_GUEST_RSDT_GPA,
        "RSDT must sit after the 36-byte RSDP"
    );
    assert_eq!(LINUX_GUEST_RSDT_LEN, 44, "RSDT must be header plus two entries (44 bytes)");

    let mut expected = [0u8; 44];
    expected[0..4].copy_from_slice(b"RSDT");
    expected[4..8].copy_from_slice(&44u32.to_le_bytes());
    expected[8] = 1;
    expected[10..16].copy_from_slice(b"VERIDN");
    expected[16..24].copy_from_slice(b"VERIDN  ");
    expected[24..28].copy_from_slice(&1u32.to_le_bytes());
    expected[28..32].copy_from_slice(b"VERD");
    expected[32..36].copy_from_slice(&1u32.to_le_bytes());
    expected[36..40].copy_from_slice(&0x000E_0060u32.to_le_bytes());
    expected[40..44].copy_from_slice(&0x000E_0140u32.to_le_bytes());
    let sum: u8 = expected.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    expected[9] = 0u8.wrapping_sub(sum);

    let rsdt = build_linux_guest_rsdt();
    assert_eq!(rsdt, expected, "built RSDT must equal the field-spec construction");
    assert_eq!(rsdt[9], 214, "independent recompute: RSDT checksum byte");
    assert_eq!(
        rsdt.iter().fold(0u8, |a, &b| a.wrapping_add(b)),
        0,
        "all 44 RSDT bytes must sum to 0 mod 256"
    );
    // Root shape the parser consumes: payload 8 (two entries), % 4 == 0.
    let len_field = u32::from_le_bytes(rsdt[4..8].try_into().unwrap()) as usize;
    assert_eq!(len_field, 44);
    assert_eq!((len_field - 36) % 4, 0, "payload must be entry-aligned (4-byte RSDT entries)");
    assert_eq!(len_field - 36, 8, "payload must hold exactly two entries (FADT, MADT)");

    // RSDP linkage, independently recomputed.
    let rsdp = build_linux_guest_rsdp();
    assert_eq!(
        &rsdp[0x10..0x14],
        &0x000E_0030u32.to_le_bytes(),
        "RSDP RSDT-address field must point at 0xE0030"
    );
    assert_eq!(rsdp[8], 217, "independent recompute: RSDP first-20 checksum byte");
    assert_eq!(rsdp[0x20], 77, "independent recompute: RSDP extended checksum byte (wave-18 XSDT stamp)");
    assert_eq!(&rsdp[0x18..0x20], &0x000E_0180u64.to_le_bytes(), "XSDT address must point at the XSDT GPA (wave-18)");
    assert_eq!(
        rsdp[..20].iter().fold(0u8, |a, &b| a.wrapping_add(b)),
        0,
        "first 20 RSDP bytes must sum to 0 mod 256"
    );
    assert_eq!(
        rsdp.iter().fold(0u8, |a, &b| a.wrapping_add(b)),
        0,
        "all 36 RSDP bytes must sum to 0 mod 256"
    );
}

/// Parser justification + typed placement: the in-tree parser
/// (`sdt.rs`/`rsdp.rs`) accepts exactly this shape — header-len
/// gate 36, whole-table checksum, payload `% entry_size`, RSDT
/// enumeration only when the RSDP address is non-zero, XSDT zero
/// mapping to `None` — and placement is typed: the RSDT placement
/// gate refuses overlaps with `InvalidLinuxPayload`, is threaded
/// through `validate_linux_payload`, and the vmx layout gate
/// carries the `acpi rsdt` fixed range. Behaviorally, the
/// placement gate accepts disjoint payload ranges and refuses
/// kernel/initramfs overlaps typed.
#[test]
fn lane8_wave15_rsdt_parser_and_typed_placement_pin() {
    use crate::linux_boot::{
        validate_linux_guest_rsdt_placement, LinuxBootError,
    };

    let sdt = source_pins::read_anchor("kernel/src/acpi/sdt.rs");
    assert!(sdt.contains("pub const SDT_HEADER_LEN: usize = 36;"), "SDT header must be 36");
    assert!(
        sdt.contains("(length as usize) < SDT_HEADER_LEN"),
        "SDT parser must refuse length below the header"
    );
    assert!(
        sdt.contains("if !checksum_ok(full) {"),
        "SDT parser must verify the whole-table checksum"
    );
    assert!(
        sdt.contains("if payload_len % entry_size != 0 {"),
        "SDT parser must gate payload/entry alignment"
    );
    assert!(
        sdt.contains("return enumerate_root(rsdp.rsdt_address as u64, Signature::RSDT);"),
        "discovery must enumerate RSDT when its address is non-zero"
    );

    let rsdp_parser = source_pins::read_anchor("kernel/src/acpi/rsdp.rs");
    assert!(
        rsdp_parser.contains("read_u32(base, 16)"),
        "RSDP parser must read the RSDT address at offset 16"
    );
    assert!(
        rsdp_parser.contains("if xsdt == 0 { None } else { Some(xsdt) }"),
        "RSDP parser must map zero XSDT to None"
    );

    let boot = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    let placement = window(
        &boot,
        "pub fn validate_linux_guest_rsdt_placement(",
        "/// Full payload validation",
    );
    assert!(
        placement.contains("\"acpi RSDT placement exceeds guest RAM\"")
            && placement.contains("\"acpi RSDT placement collides with guest payload\""),
        "RSDT placement refusals must be typed payloads"
    );
    assert!(
        placement.contains("LinuxBootError::InvalidLinuxPayload"),
        "RSDT placement gate must refuse typed InvalidLinuxPayload"
    );
    let payload_fn = window(
        &boot,
        "pub fn validate_linux_payload(",
        "/// Gzip magic:",
    );
    let rsdp_gate_at = payload_fn
        .find("validate_linux_guest_rsdp_placement(")
        .expect("payload validation must thread the RSDP gate");
    let rsdt_gate_at = find_after(&payload_fn, rsdp_gate_at, "validate_linux_guest_rsdt_placement(");
    assert!(rsdp_gate_at < rsdt_gate_at, "payload validation must thread both gates");

    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    assert!(
        vmx.contains("LinuxPayloadRange::new(\"acpi rsdt\", LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN)"),
        "vmx layout gate must carry the RSDT fixed range"
    );
    assert!(
        vmx.contains("memory.load_at_gpa(LINUX_GUEST_RSDT_GPA, &build_linux_guest_rsdt())?;"),
        "vmx preparation must load the RSDT at the shared GPA"
    );

    // Behavioral placement: disjoint Ok, both overlap directions typed.
    assert!(
        validate_linux_guest_rsdt_placement(0x1000000, 0x100000, Some((0x2000000, 0x1000))).is_ok(),
        "disjoint kernel/initramfs ranges must pass the RSDT gate"
    );
    assert_eq!(
        validate_linux_guest_rsdt_placement(0xE0000, 0x100000, None),
        Err(LinuxBootError::InvalidLinuxPayload(
            "acpi RSDT placement collides with guest payload"
        )),
        "kernel overlapping the RSDT slot must refuse typed"
    );
    assert_eq!(
        validate_linux_guest_rsdt_placement(0x1000000, 0x100000, Some((0xE0030, 36))),
        Err(LinuxBootError::InvalidLinuxPayload(
            "acpi RSDT placement collides with guest payload"
        )),
        "initramfs overlapping the RSDT slot must refuse typed"
    );
}

// ---------------------------------------------------------------------
// (5) substate clearing completeness (Lane 5 bridge14, wave-15)
// ---------------------------------------------------------------------

/// Dirty-Ready fixture built only through the public API: HELLO,
/// Export, AttachAck (all four flags), two FuncReq ids, one Ping.
/// This mirrors Lane 5's white-box fixture without forging fields.
fn dirty_ready() -> VbSession {
    let mut s = VbSession::new();
    let _ = s.on_hello(VbHello::new(1, 1, u32::MAX));
    assert!(s.is_ready());
    let _ = dispatch(&mut s, VbDispatchOp::Export);
    let _ = dispatch(&mut s, VbDispatchOp::AttachAck);
    let _ = dispatch(&mut s, VbDispatchOp::FuncReq { request_id: 7 });
    let _ = dispatch(&mut s, VbDispatchOp::FuncReq { request_id: 8 });
    let _ = dispatch(&mut s, VbDispatchOp::Ping { tag: 3, nonce: 4 });
    assert_dirty(&s);
    s
}

fn assert_dirty(s: &VbSession) {
    assert_eq!(
        s.ready_sub_state(),
        VbReadySubState {
            attached: true,
            attach_acknowledged: true,
            exported: true,
            tagged: true,
            export_id: 1,
        },
        "fixture must carry all four presence flags + export_id 1 (wave-16)"
    );
    assert!(s.is_func_request_outstanding(7) && s.is_func_request_outstanding(8));
    assert_eq!(s.func_correlation().len(), 2, "fixture must hold two FUNC ids");
    assert_eq!(
        s.outstanding_ping(),
        Some(VbPingOutstanding { tag: 3, nonce: 4 }),
        "fixture must hold the outstanding ping"
    );
}

fn assert_erased(s: &VbSession) {
    assert_eq!(s.ready_sub_state(), VbReadySubState::EMPTY, "flags must be erased");
    assert_eq!(s.func_correlation(), VbFuncCorrelation::EMPTY, "FUNC table must be erased");
    assert_eq!(s.outstanding_ping(), None, "ping slot must be erased");
}

/// Exit-side cells through the public API: BYE erases into
/// AwaitingByeAck; the ByeAck confirm erases into Closed;
/// close() erases from Ready and from AwaitingByeAck; after
/// Closed, HELLO/non-HELLO/dispatch/close never re-enter Ready
/// and nothing revives.
#[test]
fn lane8_wave15_substate_ready_exits_erase_pin() {
    // BYE -> AwaitingByeAck (erased, grant held) -> ByeAck -> Closed.
    let mut s = dirty_ready();
    let ev = dispatch(&mut s, VbDispatchOp::Bye).expect("BYE must accept from dirty Ready");
    let _ = ev;
    assert!(!s.is_ready() && !s.is_closed(), "BYE must land in AwaitingByeAck");
    assert!(s.negotiated().is_some(), "grant must be held awaiting BYE_ACK");
    assert_erased(&s);
    // Refused arrivals while awaiting preserve the erasure.
    assert_eq!(
        s.on_hello(VbHello::new(1, 1, 0)),
        crate::vb_decide::VbSessionEvent::RefusedBadState {
            code: crate::vbridge_contract::VB_ERR_BAD_STATE
        }
    );
    assert_erased(&s);
    let _ = dispatch(&mut s, VbDispatchOp::ByeAck).expect("BYE_ACK confirm must accept");
    assert!(s.is_closed());
    assert_eq!(s.negotiated(), None, "grant must drop on Closed");
    assert_erased(&s);
    // Closed never re-enters Ready.
    assert_eq!(s.on_hello(VbHello::new(1, 1, 0)), crate::vb_decide::VbSessionEvent::Closed);
    assert_eq!(s.on_non_hello(), crate::vb_decide::VbSessionEvent::Closed);
    for op in [VbDispatchOp::Bye, VbDispatchOp::ByeAck, VbDispatchOp::Ping { tag: 1, nonce: 1 }] {
        assert!(
            matches!(dispatch(&mut s, op), Err(VbDispatchError::TerminalClosed { .. })),
            "Closed dispatch must refuse terminally: {op:?}"
        );
        assert!(!s.is_ready());
        assert_erased(&s);
    }
    assert_eq!(s.close(), crate::vb_decide::VbSessionEvent::Closed);
    assert_erased(&s);

    // close() directly from dirty Ready.
    let mut c = dirty_ready();
    assert_eq!(c.close(), crate::vb_decide::VbSessionEvent::Closed);
    assert!(c.is_closed());
    assert_eq!(c.negotiated(), None);
    assert_erased(&c);
    assert_eq!(c.on_hello(VbHello::new(1, 1, 0)), crate::vb_decide::VbSessionEvent::Closed);
    assert_erased(&c);

    // close() from AwaitingByeAck: erasure stands, late confirm refuses.
    let mut a = dirty_ready();
    let _ = dispatch(&mut a, VbDispatchOp::Bye);
    assert_erased(&a);
    assert_eq!(a.close(), crate::vb_decide::VbSessionEvent::Closed);
    assert!(a.is_closed());
    assert_erased(&a);
    assert!(
        matches!(
            dispatch(&mut a, VbDispatchOp::ByeAck),
            Err(VbDispatchError::TerminalClosed { .. })
        ),
        "late BYE_ACK after close must refuse terminally, never accept"
    );
    assert_erased(&a);
}

/// Entry-side + non-exit cells, public API: the first accepted
/// HELLO enters Ready erased; a version-refused HELLO lands
/// Closed erased and cannot reopen; in dirty Ready a refused
/// second HELLO (both windows), non-HELLO traffic, and stray
/// BYE_ACK/ERR/HELLO_ACK preserve the dirty beside-states
/// exactly.
#[test]
fn lane8_wave15_substate_entries_and_nonexits_pin() {
    // Fresh entry erased (pre-HELLO refusals dirty nothing).
    let mut s = VbSession::new();
    assert_erased(&s);
    assert!(
        matches!(
            dispatch(&mut s, VbDispatchOp::Bye),
            Err(VbDispatchError::BadState { .. })
        ),
        "pre-HELLO dispatch must refuse bad-state"
    );
    assert_erased(&s);
    let _ = s.on_hello(VbHello::new(1, 1, u32::MAX));
    assert!(s.is_ready());
    assert_erased(&s);

    // Version-refused entry: Closed erased, perfect HELLO cannot reopen.
    let mut r = VbSession::new();
    let ev = r.on_hello(VbHello::new(2, 2, 0));
    assert!(
        matches!(ev, crate::vb_decide::VbSessionEvent::HelloRefused { .. }),
        "above-max HELLO must refuse by version"
    );
    assert!(r.is_closed());
    assert_erased(&r);
    assert_eq!(r.on_hello(VbHello::new(1, 1, 0)), crate::vb_decide::VbSessionEvent::Closed);
    assert_erased(&r);

    // Non-exits preserve a dirty Ready exactly.
    let mut d = dirty_ready();
    for hello in [VbHello::new(1, 1, u32::MAX), VbHello::new(0, 0, 0)] {
        assert!(
            matches!(
                d.on_hello(hello),
                crate::vb_decide::VbSessionEvent::RefusedBadState { .. }
            ),
            "second HELLO must refuse bad-state (state checked first)"
        );
        assert!(d.is_ready() && d.negotiated().is_some());
        assert_dirty(&d);
    }
    assert_eq!(
        d.on_non_hello(),
        crate::vb_decide::VbSessionEvent::NonHelloAccepted
    );
    assert_dirty(&d);
    for op in [VbDispatchOp::ByeAck, VbDispatchOp::Err, VbDispatchOp::HelloAck] {
        assert!(
            dispatch(&mut d, op).is_ok(),
            "stray {op:?} in Ready must accept as no-exit"
        );
        assert!(d.is_ready());
        assert_dirty(&d);
    }
}

/// Forged-dirty honesty (source level): the white-box cells Lane 5
/// forged inside the shared crate (dirty `AwaitingHello`, dirty
/// `AwaitingByeAck`) are unreachable through the public API, so
/// their honesty rests on the arm-level resets. Each arm checked
/// here carries its own three-field reset in the production body
/// of `shared/src/vb_decide.rs`: both `on_hello` AwaitingHello
/// arms, `close()`, the `Bye` row, and the confirming `ByeAck`
/// row. Lane 5's in-crate forged tests exercise exactly those arms.
#[test]
fn lane8_wave15_substate_forged_dirty_arms_honest_pin() {
    let src = source_pins::read_anchor("shared/src/vb_decide.rs");
    let resets = [
        "self.sub_state = VbReadySubState::EMPTY;",
        "self.func_correlation = VbFuncCorrelation::EMPTY;",
        "self.ping_outstanding = None;",
    ];

    let hello = window(&src, "pub const fn on_hello(", "pub const fn on_non_hello(");
    // Ok arm and Err arm each reset all three (2 occurrences each).
    for r in resets {
        assert_eq!(count(&hello, r), 2, "on_hello arms must each reset: {r}");
    }
    let ok_at = hello.find("self.state = VbSessionState::Ready").expect("Ok arm state");
    let err_at = hello.find("self.state = VbSessionState::Closed").expect("Err arm state");
    assert!(ok_at < err_at, "on_hello Ok arm must precede Err arm");

    let close = window(&src, "pub const fn close(", "impl Default for VbSession");
    for r in resets {
        assert_eq!(count(&close, r), 1, "close() must reset: {r}");
    }

    let disp = window(&src, "pub const fn dispatch(", "// ── Class routing");
    let bye_at = disp.find("VbDispatchOp::Bye => {").expect("BYE row");
    let ack_at = disp.find("VbDispatchOp::ByeAck => {").expect("BYE_ACK confirm row");
    let bye = &disp[bye_at..ack_at];
    assert!(bye.contains("session.sub_state = VbReadySubState::EMPTY;"), "BYE row must erase flags");
    assert!(bye.contains("session.func_correlation.clear();"), "BYE row must clear FUNC table");
    assert!(bye.contains("session.ping_outstanding = None;"), "BYE row must clear ping");
    let ack = &disp[ack_at..];
    assert!(ack.contains("session.sub_state = VbReadySubState::EMPTY;"), "BYE_ACK row must erase flags");
    assert!(ack.contains("session.func_correlation.clear();"), "BYE_ACK row must clear FUNC table");
    assert!(ack.contains("session.ping_outstanding = None;"), "BYE_ACK row must clear ping");
    assert!(bye_at < ack_at, "BYE row must precede ByeAck confirm row in dispatch");
}

// ---------------------------------------------------------------------
// (6) markers14 (Lane 6 boot14, wave-15) — DRIFT DOCUMENTED
// ---------------------------------------------------------------------

/// Current literal shape vs the anchored pattern. Wave-14's marker
/// requires the `[HYP-LINUX] layout` line to END after
/// `acpi_rsdp=0x...`. Wave-15's RSDT lane extended the vmx literal
/// with a trailing ` acpi_rsdt={:#x}`, so a real formatted line no
/// longer matches the anchored pattern (verified independently in
/// Python during this verification; the python fixture still
/// passes because its synthetic line lacks the rsdt suffix and its
/// source check is substring-based). This pin asserts the drift
/// truthfully — pattern anchored at the rsdp field, vmx literal
/// continuing past it — so fixing the pattern (wave-16) turns it
/// red and forces the update. See the report: REQUEST-CHANGES.
#[test]
fn lane8_wave15_markers14_layout_literal_drift_pin() {
    let markers = source_pins::read_anchor("tools/serial_log_markers.py");
    assert!(
        markers.contains("\"boot_vmx_linux_layout_acpi_rsdp\": re.compile("),
        "markers14 pattern must exist under its wave-14 name"
    );
    // Wave-16 flip: pattern extended to the acpi_rsdt suffix (boot15).
    // Wave-17 flip: the vmx layout line gained an optional
    // ` acpi_fadt=0x...` suffix (linuxboot16 FADT), so the anchor
    // admits it as an optional trailing group.
    assert!(
        markers.contains("acpi_rsdt=0x[0-9a-fA-F]+ acpi_fadt=0x[0-9a-fA-F]+ ") && markers.contains("acpi_madt=0x[0-9a-fA-F]+ acpi_xsdt=0x[0-9a-fA-F]+ ") && markers.contains("acpi_dsdt=0x[0-9a-fA-F]+ ") && markers.contains("acpi_facs=0x[0-9a-fA-F]+[ \\t]*$"),
        "markers14 pattern must anchor end-of-line after the full acpi chain incl facs (wave-24)"
    );
    assert!(
        markers.contains("acpi_rsdp=0x[0-9a-fA-F]+ "),
        "markers14 pattern must require the rsdp field before rsdt (wave-16)"
    );
    let boot_pats = window(&markers, "BOOT_STEP_PATTERNS = {", "\n}\n");
    assert_eq!(
        count(&boot_pats, ": re.compile("),
        22,
        "BOOT_STEP_PATTERNS must carry exactly 22 patterns (markers14 name retained; +2 virtio, +2 registry, +4 llm/vision argv)"
    );

    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let literal = "\"[HYP-LINUX] layout boot_params={:#x} cmdline={:#x}+{} \
kernel={:#x}+{} initramfs={:?}+{} acpi_rsdp={:#x} acpi_rsdt={:#x} acpi_fadt={:#x} acpi_madt={:#x} acpi_xsdt={:#x} acpi_dsdt={:#x} acpi_facs={:#x}\"";
    assert!(
        vmx.contains(literal),
        "vmx layout literal must carry the full wave-24 acpi chain incl facs"
    );
    // The literal continues past the pattern's anchor point: the
    // rsdt field follows the rsdp field in the same format string.
    let rsdp_at = vmx.find("acpi_rsdp={:#x}").expect("rsdp placeholder");
    let rsdt_at = find_after(&vmx, rsdp_at, "acpi_rsdt={:#x}");
    let fadt_at = find_after(&vmx, rsdt_at, "acpi_fadt={:#x}");
    let madt_at = find_after(&vmx, fadt_at, "acpi_madt={:#x}");
    let xsdt_at = find_after(&vmx, madt_at, "acpi_xsdt={:#x}");
    let dsdt_at = find_after(&vmx, xsdt_at, "acpi_dsdt={:#x}");
    let facs_at = find_after(&vmx, dsdt_at, "acpi_facs={:#x}");
    assert!(
        rsdp_at < rsdt_at && rsdt_at < fadt_at && fadt_at < madt_at && madt_at < xsdt_at && xsdt_at < dsdt_at && dsdt_at < facs_at,
        "full acpi chain incl facs must follow acpi_rsdp in order in the literal (wave-24)"
    );

    let test_py = source_pins::read_anchor("tools/test_serial_log_markers.py");
    assert!(
        test_py.contains("boot_markers_found=22/22"),
        "python fixture must still count 22/22 (wave-19)"
    );
}

/// Excluded literals are genuinely non-serial: the RSDP/RSDT
/// placement strings live inside `InvalidLinuxPayload` error
/// payloads, `acpi rsdt` is a `LinuxPayloadRange` label flowing
/// into a typed error, and the RSDT/RSDP byte fields are binary
/// constants copied into guest memory — none sits in a
/// `serial_println!` window.
#[test]
fn lane8_wave15_markers14_excluded_literals_nonserial_pin() {
    let boot = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    let placement = window(
        &boot,
        "pub fn validate_linux_guest_rsdt_placement(",
        "/// Full payload validation",
    );
    assert!(
        !placement.contains("serial_println!"),
        "RSDT placement gate must print nothing (typed refusals only)"
    );
    assert!(
        placement.contains("LinuxBootError::InvalidLinuxPayload(\n            \"acpi RSDT placement"),
        "placement strings must be InvalidLinuxPayload payloads"
    );
    let rsdp_placement = window(
        &boot,
        "pub fn validate_linux_guest_rsdp_placement(",
        "/// Refuse an RSDT placement",
    );
    assert!(
        !rsdp_placement.contains("serial_println!"),
        "RSDP placement gate must print nothing"
    );
    for lit in ["b\"RSDT\"", "b\"VERIDN  \"", "b\"VERD\""] {
        assert!(boot.contains(lit), "binary RSDT field {lit} must exist as a byte constant");
    }
    // The byte constants feed the guest-memory table builder, not
    // any serial macro: the builder window carries no serial print.
    let builder = window(&boot, "pub fn build_linux_guest_rsdt()", "fn guest_range_overlaps(");
    assert!(
        !builder.contains("serial_println!"),
        "RSDT builder must print nothing"
    );

    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let range_at = vmx.find("LinuxPayloadRange::new(\"acpi rsdt\"").expect("rsdt range label");
    let range_line_start = vmx[..range_at].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let range_line_end = vmx[range_at..].find('\n').map(|i| range_at + i).unwrap_or(range_at);
    let range_line = &vmx[range_line_start..range_line_end];
    assert!(
        !range_line.contains("serial_println!"),
        "acpi rsdt label must be a range label, not a serial line"
    );
}

// ---------------------------------------------------------------------
// (7) serial quieting (Lane 7 sec13, wave-15): 7 sites
// ---------------------------------------------------------------------

/// Zero prints in both windows, returns/callers unchanged, no
/// EDIT taken, no restructure: `lookup_slot_cap` carries no
/// `serial_println!` and none of the six former `[DEBUG]` literals
/// survives anywhere in `space.rs`; its six explicit
/// `return None;` sites plus the trailing depth `None` stand. The
/// fastpath reply-chain site discards the
/// `push_ready_checked_inner` result via `let _ =` with the former
/// `[FASTPATH]` literal gone file-wide. Neither window names the
/// EDIT lock function.
#[test]
fn lane8_wave15_serial_quieting_seven_sites_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    for lit in [
        "[DEBUG] lookup_slot_cap: cnode_id={} does not exist",
        "[DEBUG] lookup_slot_cap: cptr_extract for guard failed",
        "[DEBUG] lookup_slot_cap: guard mismatch",
        "[DEBUG] lookup_slot_cap: cptr_extract for slot failed",
        "[DEBUG] lookup_slot_cap: slot value {} is not valid usize",
        "[DEBUG] lookup_slot_cap: MAX_CSPACE_WALK_DEPTH exceeded",
    ] {
        assert!(!space.contains(lit), "former quieted literal must be gone: {lit}");
    }
    let lookup = window(
        &space,
        "pub(crate) fn lookup_slot_cap(",
        "pub(crate) fn resolve_ipc_send_caps(",
    );
    assert_eq!(
        count(&lookup, "serial_println!"),
        0,
        "lookup_slot_cap window must carry zero serial prints (6 quieted)"
    );
    assert_eq!(
        count(&lookup, "return None;"),
        6,
        "lookup_slot_cap must keep its six explicit return-None sites"
    );
    assert!(
        lookup.contains("\n        None\n    }\n"),
        "lookup_slot_cap must keep its trailing depth-exceeded None"
    );
    assert!(
        !lookup.contains("with_page_table_edit_locked"),
        "lookup_slot_cap must take no EDIT lock (quieting only)"
    );

    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    assert!(
        !arch.contains("[FASTPATH] reply chain: old client changed before enqueue"),
        "former fastpath reply-chain literal must be gone file-wide (1 quieted)"
    );
    let chain = window(
        &arch,
        "let _ = crate::sched::scheduler::push_ready_checked_inner(",
        "// Next client becomes BlockedOnReceive",
    );
    assert!(
        chain.contains("push_ready_checked_inner("),
        "reply-chain window must still call the enqueue"
    );
    assert!(
        !chain.contains("serial_println!"),
        "reply-chain window must carry zero serial prints"
    );
    assert!(
        !chain.contains("with_page_table_edit_locked"),
        "reply-chain site must take no EDIT lock (quieting only)"
    );
    // Caller shape unchanged around the site: client transitioned
    // to Ready and lock dropped before the enqueue attempt.
    let pre = window(
        &arch,
        "pub extern \"C\" fn try_fastpath_lookup(",
        "let _ = crate::sched::scheduler::push_ready_checked_inner(",
    );
    let ready_at = pre.find("client_entry.tcb.state = ThreadState::Ready;").expect("Ready transition");
    let drop_at = find_after(&pre, ready_at, "drop(client_lock);");
    assert!(ready_at < drop_at, "Ready transition + lock drop must precede the enqueue call");
}






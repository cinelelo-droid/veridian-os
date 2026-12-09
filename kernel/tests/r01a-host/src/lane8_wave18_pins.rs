//! Lane 8 Wave-18 (fresh verification of integrated tip `5cfb4d1f3`,
//! wave range `4654a6f7f..5cfb4d1f3`): independent pins for the
//! seven Wave-18 items — (1) the guest MADT builder against the
//! real `madt.rs` parser (52B `APIC`, LAPIC address/flags, the
//! single type-0 entry, checksum) plus the single-vCPU CPUID
//! leaf-1 precondition on both backends, read from source;
//! (2) the second guard-held EDIT site at the chained
//! SYS_REPLY_RECV copy (take < copy < drop < log, no lock/serial
//! in the span, `next_tid` already a parameter); (3) the
//! llm_agent/vision_agent argv consumers (helper before heap
//! init, and `print` needing no heap); (4) block-transport cap
//! honesty re-derived from the production bodies (ReadOnly
//! precedence, the seed `FileTooLarge` seam, short-read counts);
//! (5) bound-constant census completeness; (6) the `export_id`
//! transition-grid cell arithmetic and spot independence;
//! (7) registry serial-marker patterns against the real emitted
//! line shapes. Test-only: these pins observe production
//! sources and exercise mounted production APIs; they change
//! no production code. QEMU is absent: nothing here claims a
//! boot. TESTED only.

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
// (1) Guest MADT builder vs real madt.rs parser + single-vCPU shape
// ---------------------------------------------------------------------

/// Builder/parser agreement on the mounted production code: the
/// 52-byte `APIC` table parses through the real `madt.rs`
/// `parse`/`normalize` to exactly one Enabled xAPIC LAPIC
/// (UID/APIC 0, BSP-selected), with LAPIC address `0xFEE0_0000`
/// and PCAT_COMPAT flags at the parser's offsets, a whole-table
/// checksum of 0 (checksum byte independently recomputed to
/// 195), and the
/// RSDT at 44 bytes carrying the MADT GPA as entry[1]. The
/// checksum expectation is recomputed here from the built bytes
/// with byte 9 zeroed, not copied from the builder.
#[test]
fn lane8_wave18_madt_builder_parser_agreement_pin() {
    use crate::linux_boot::{
        build_linux_guest_madt, build_linux_guest_rsdt, LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN,
        LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN, LINUX_GUEST_RSDT_LEN,
    };
    use crate::madt::{parse, normalize, ApicInterface, CpuAvailability};

    assert_eq!(LINUX_GUEST_MADT_LEN, 52, "MADT length constant");
    assert_eq!(LINUX_GUEST_RSDT_LEN, 44, "RSDT carries two entries (wave-18)");
    assert_eq!(LINUX_GUEST_MADT_GPA, 0x000E_0140, "MADT GPA literal");
    assert_eq!(
        LINUX_GUEST_MADT_GPA,
        LINUX_GUEST_FADT_GPA + 224,
        "MADT GPA is the first 16-byte slot after the 220B FADT"
    );
    assert_eq!(LINUX_GUEST_MADT_GPA % 16, 0, "MADT GPA 16-byte aligned");
    assert!(
        LINUX_GUEST_FADT_GPA + LINUX_GUEST_FADT_LEN as u64 <= LINUX_GUEST_MADT_GPA,
        "MADT slot clear of the FADT extent"
    );

    let madt = build_linux_guest_madt();
    assert_eq!(madt.len(), 52);
    assert_eq!(&madt[0..4], b"APIC", "signature at parser offset 0");
    assert_eq!(
        u32::from_le_bytes(madt[4..8].try_into().unwrap()),
        52,
        "declared length equals slice length (parser demand)"
    );
    assert_eq!(madt[8], 1, "header revision 1 at offset 8");
    assert_eq!(&madt[10..16], b"VERIDN", "OEMID field");
    assert_eq!(&madt[16..24], b"VERIDN  ", "OEM table ID field");
    assert_eq!(
        u32::from_le_bytes(madt[36..40].try_into().unwrap()),
        0xFEE0_0000,
        "LAPIC address at parser offset 36"
    );
    assert_eq!(
        u32::from_le_bytes(madt[40..44].try_into().unwrap()),
        1,
        "MADT flags at parser offset 40: PCAT_COMPAT"
    );
    assert_eq!(
        (madt[44], madt[45], madt[46], madt[47]),
        (0, 8, 0, 0),
        "sole entry: type 0 (local APIC), length 8, UID 0, APIC ID 0"
    );
    assert_eq!(
        u32::from_le_bytes(madt[48..52].try_into().unwrap()),
        1,
        "sole entry flags: Enabled"
    );
    // Independent checksum recompute: zero byte 9, sum, negate.
    let mut zeroed = madt;
    zeroed[9] = 0;
    let sum: u8 = zeroed.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b));
    let want_checksum = 0u8.wrapping_sub(sum);
    assert_eq!(want_checksum, 195, "recomputed MADT checksum byte");
    assert_eq!(madt[9], want_checksum, "builder stamps the recomputed checksum");
    let whole: u8 = madt.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b));
    assert_eq!(whole, 0, "whole-table checksum sums to zero");

    // The real in-tree parser consumes the built bytes.
    let parsed = parse(&madt).expect("built MADT must parse through madt.rs");
    assert_eq!(parsed.local_apic_address, 0xFEE0_0000);
    assert_eq!(parsed.flags, 1);
    assert_eq!(parsed.cpus.len(), 1, "exactly one CPU entry");
    assert_eq!(parsed.cpus[0].firmware_uid, 0);
    assert_eq!(parsed.cpus[0].apic_id, 0);
    assert_eq!(parsed.cpus[0].interface, ApicInterface::XApic);
    assert_eq!(parsed.cpus[0].availability, CpuAvailability::Enabled);
    assert!(parsed.io_apics.is_empty(), "no fabricated I/O APIC");
    assert!(parsed.interrupt_overrides.is_empty());
    assert!(parsed.nmis.is_empty());
    assert!(parsed.lapic_address_overrides.is_empty());
    assert_eq!(parsed.unknown_entry_count, 0, "no unknown entries");

    let topo = normalize(&parsed, 0).expect("BSP 0 must normalize");
    assert_eq!(topo.local_apic_address, 0xFEE0_0000);
    assert_eq!(topo.discovered_cpu_count, 1);
    assert_eq!(topo.boot_candidate_count, 1);
    assert_eq!(topo.selected_cpu_count, 1);
    assert_eq!(topo.cpus.len(), 1);
    assert_eq!(topo.cpus[0].apic_id, 0);
    assert_eq!(topo.cpus[0].firmware_uid, 0);
    assert_eq!(topo.cpus[0].interface, ApicInterface::XApic);
    assert_eq!(topo.cpus[0].availability, CpuAvailability::Enabled);
    assert!(topo.cpus[0].is_bsp && topo.cpus[0].selected, "sole CPU is the selected BSP");

    // RSDT shape with the MADT as entry[1].
    let rsdt = build_linux_guest_rsdt();
    assert_eq!(rsdt.len(), 44);
    assert_eq!(&rsdt[0..4], b"RSDT");
    assert_eq!(u32::from_le_bytes(rsdt[4..8].try_into().unwrap()), 44);
    assert_eq!(
        u32::from_le_bytes(rsdt[36..40].try_into().unwrap()),
        0x000E_0060,
        "RSDT entry[0] is the FADT GPA"
    );
    assert_eq!(
        u32::from_le_bytes(rsdt[40..44].try_into().unwrap()),
        0x000E_0140,
        "RSDT entry[1] is the MADT GPA"
    );
    let rsum: u8 = rsdt.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b));
    assert_eq!(rsum, 0, "RSDT whole-table checksum");
}

/// Single-vCPU precondition by source read. VMX leaf 1 reports
/// `ebx: 0` (APIC-ID and logical-processor bytes zero). SVM
/// leaf 1 reports `host.ebx & 0x0000_FF00`: that mask zeroes the
/// CLFLUSH byte (bits 7:0), the initial-APIC-ID byte (23:16) and
/// the max-addressable-IDs byte (31:24), but PRESERVES bits
/// 15:8 — the logical-processors-per-package byte — from the
/// host. The wave-18 test/doc claim that this mask zeroes the
/// logical-ID field (and keeps only the CLFLUSH byte) is
/// therefore inaccurate as written; this pin freezes the actual
/// source bytes honestly and the verify doc records the
/// discrepancy as REQUEST-CHANGES on that claim. The launch
/// shape itself is single-vCPU on both backends (one VMX
/// `vmlaunch`, one shared SVM preparation).
#[test]
fn lane8_wave18_single_vcpu_cpuid_leaf1_source_pin() {
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let leaf = window(&vmx, "fn emulate_linux_cpuid(", "fn cpuid_brand_chunk(");
    let leaf1 = window(&leaf, "0x0000_0001 => {", "0x0000_0007 =>");
    assert!(
        leaf1.contains("                ebx: 0,"),
        "VMX CPUID leaf 1 must report EBX 0"
    );
    assert_eq!(
        count(&vmx, "let launch_failed = unsafe { vmlaunch_linux_entry(layout.boot_params_gpa) };"),
        1,
        "VMX Linux launch performs exactly one vmlaunch"
    );

    let svm = source_pins::read_anchor("kernel/src/arch/x86_64/svm.rs");
    let sleaf = window(&svm, "fn svm_emulate_linux_cpuid(", "fn svm_cpuid_brand_chunk(");
    let sleaf1 = window(&sleaf, "0x0000_0001 => {", "0x0000_0007 =>");
    // Wave-19 integrator fix (lane8-verify18 item1 REQUEST-CHANGES):
    // the host-preserving 0xFF00 mask leaked the host logical-
    // processor byte into the guest; SVM now reports EBX 0 like VMX.
    assert!(
        sleaf1.contains("ebx: 0,"),
        "SVM CPUID leaf 1 must report EBX 0 (single-vCPU, matches VMX)"
    );
    assert!(
        !sleaf1.contains("0x0000_FF00"),
        "SVM CPUID leaf 1 must not preserve any host EBX byte"
    );
    assert!(
        svm.contains("prepare_real_linux_guest_for_backend()"),
        "SVM guest reuses the shared single-vCPU preparation"
    );
    assert!(
        svm.contains("fn prepare_vmcb_linux_guest("),
        "SVM Linux guest stays the single prepared VMCB path"
    );
}

// ---------------------------------------------------------------------
// (2) Guard site-2 span equivalence at chained SYS_REPLY_RECV
// ---------------------------------------------------------------------

/// Chained site: take < copy < explicit drop < log, with no
/// serial, no second lock acquisition (`with_tcb_mut`, `.lock()`
/// — the `lock_page_table_edit` take itself is the span opener)
/// and no closure wrap inside the span. The `next_tid` claim:
/// it is destructured from `next_data` before the take and
/// passed as the `sender_tid` parameter of `write_recv_output`
/// (helpers.rs), so nothing is looked up between take and drop.
/// Census: syscall 7 accessor + 2 guard takes; scheduler 2
/// accessor + 0 guard takes.
#[test]
fn lane8_wave18_guard_chained_reply_recv_span_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let takes: Vec<usize> = sys
        .match_indices("let _edit = crate::mm::vmm::lock_page_table_edit();")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(takes.len(), 4, "exactly four guard-held take statements (sec15 + sec16 + sec17 + sec18)");
    let take_at = takes[1];
    let span_src = &sys[take_at..];
    let copy_at = find_after(&sys, take_at, "let copy_result = write_recv_output(");
    let args_at = find_after(&sys, copy_at, "rx_out_ptr, next_tid, &msg, &cap_slots, cap_count,");
    let drop_at = find_after(&sys, args_at, "drop(_edit);");
    let log_at = find_after(&sys, drop_at, "[SYSCALL] SYS_REPLY_RECV chained copy_to_user failed:");
    assert!(
        take_at < copy_at && copy_at < args_at && args_at < drop_at && drop_at < log_at,
        "chained span order take < copy < drop < log"
    );
    let span = &sys[take_at..drop_at];
    assert!(!span.contains("serial_println"), "no serial under the guard in the span");
    assert!(!span.contains("with_page_table_edit_locked"), "former closure wrap gone from the span");
    assert!(!span.contains("with_tcb_mut"), "no TCB lock lookup in the span");
    assert!(!span.contains(".lock()"), "no second lock acquisition in the span");
    assert!(span.contains("next_tid"), "copy passes next_tid inside the span");
    // next_tid origin predates the take: destructured from next_data.
    let bind_at = sys.find("Some((next_tid, msg, is_syscall)) => {").expect("next_tid destructure");
    assert!(bind_at < take_at, "next_tid is bound before the take (already a value, not a lookup)");
    let rx_at = sys[bind_at..take_at].find("let rx_out_ptr = frame.r14;").expect("rx_out_ptr read before take");
    assert!(bind_at < bind_at + rx_at && bind_at + rx_at < take_at, "rx_out_ptr read before the take");

    // write_recv_output takes sender_tid as a parameter and its
    // body performs one copy_to_user with no lock/serial of its own.
    let helpers = source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    let w = window(&helpers, "pub(crate) fn write_recv_output(", "pub(crate) fn write_recv_output_to_vspace(");
    assert!(w.contains("    sender_tid: u64,"), "sender_tid is a parameter");
    assert_eq!(count(&w, "copy_to_user("), 1, "single copy_to_user in write_recv_output");
    assert!(!w.contains("serial_println") && !w.contains(".lock()") && !w.contains("with_tcb_mut"),
        "write_recv_output body takes no lock and prints nothing");

    assert_eq!(count(&sys, "with_page_table_edit_locked"), 7, "syscall accessor takes at seven (wave-36: two REPLY_RECV completion writes)");
    assert_eq!(count(&sys, "crate::mm::vmm::lock_page_table_edit()"), 4, "exactly four guard takes (wave-20)");
    assert!(!sys.contains("PageTableEditGuard"), "syscall must not name the guard type");
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    assert_eq!(count(&sched, "with_page_table_edit_locked"), 2, "scheduler accessor takes unchanged");
    assert_eq!(count(&sched, "lock_page_table_edit()"), 0, "scheduler names no guard take");
}

// ---------------------------------------------------------------------
// (3) llm/vision argv consumption placement vs heap init
// ---------------------------------------------------------------------

/// Both agents consume the delivered pair via the shared helper
/// before `init_heap` and before the first IPC call/receive of
/// `_start`, under tags equal to their pre-existing print
/// prefixes. Heap safety is by the print body itself:
/// `libveridian::syscalls::print` is a bare `SYS_PRINT` syscall
/// of ptr/len (no alloc/format), and both agents already printed
/// before heap init pre-wave (`[..] Booting...` precedes
/// `init_heap`). The helper window likewise allocates nothing.
#[test]
fn lane8_wave18_llm_vision_consumption_before_heap_pin() {
    for (path, tag) in [
        ("llm_agent/src/main.rs", "[llm_agent]"),
        ("vision_agent/src/main.rs", "[vision_agent]"),
    ] {
        let src = source_pins::read_anchor(path);
        assert!(
            src.contains("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {"),
            "{path} _start must name the delivered pair"
        );
        assert!(!src.contains("pub extern \"C\" fn _start() -> ! {"), "{path} no-arg _start gone");
        let start_at = src.find("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {").expect("agent _start");
        let call_at = find_after(&src, start_at, &format!("libveridian::syscalls::log_delivered_argv(\"{tag}\", arg_ptr, arg_len);"));
        let heap_at = find_after(&src, start_at, "libveridian::allocator::init_heap(");
        assert!(call_at < heap_at, "{path} argv consumption must precede heap init");
        let after = &src[start_at..];
        let first_ipc = ["ipc_receive(", "ipc_call(", "ipc_reply_recv("]
            .iter()
            .filter_map(|n| after.find(n))
            .min()
            .expect("agent flow keeps an IPC call/receive");
        assert!(call_at - start_at < first_ipc, "{path} consumption precedes first IPC in _start");
        // Tag equals the pre-existing print prefix used throughout the file.
        assert!(
            src.matches(&format!("print(\"{tag} ")).count() >= 3,
            "{path} print prefix {tag} must already be the file's own tag"
        );
        assert!(!src.contains("const MAX_ARG_BLOCK"), "{path} must not redeclare the bound");
    }

    // print impl needs no heap: bare SYS_PRINT of the slice.
    let lib = source_pins::read_anchor("libveridian/src/syscalls.rs");
    let p = window(&lib, "/// Print a string to the kernel serial output.", "/// Kernel delivered-block bound");
    assert!(
        p.contains("syscall(SYS_PRINT, s.as_ptr() as u64, s.len() as u64, 0, 0, 0);"),
        "print must be a bare SYS_PRINT syscall"
    );
    for banned in ["alloc::", "Vec", "format!", "String"] {
        assert!(!p.contains(banned), "print body must stay allocation-free (no {banned})");
    }
    let h = window(&lib, "pub fn log_delivered_argv(", "/// Setup VirtIO queue parameters");
    for banned in ["alloc::", "Vec::", "format!", "init_heap"] {
        assert!(!h.contains(banned), "helper must allocate nothing (no {banned})");
    }
    assert_eq!(count(&h, "print("), 8, "helper print legs: 2 invalid + 4 ok + 2 non-utf8");
}

// ---------------------------------------------------------------------
// (4) Block pins honesty re-derived from production bodies
// ---------------------------------------------------------------------

/// ReadOnly precedence: `send_write` is unconditional (readonly
/// header, zero bytes, no copy, no cap check at all — so no
/// oversize write can truncate or refuse FileTooLarge here).
/// Seed seam: the `byte_len > VFS_MOCK_MAX_FILE_SIZE` refuse
/// precedes any byte copy for that entry. Short reads:
/// `count = min(available, buf.len)`, destination sized by that
/// count, cursor advanced by the copied count, count returned;
/// the `count == 0` EOF leg returns an OK zero-byte reply.
#[test]
fn lane8_wave18_block_pins_honesty_pin() {
    let block = source_pins::read_anchor("crates/veridian-vfs-core/src/block_transport.rs");

    let wr = window(&block, "fn send_write(&mut self, req: &WriteRequest)", "fn send_seek(&mut self, req: &SeekRequest)");
    assert!(wr.contains("Self::readonly_header("), "block send_write refuses ReadOnly");
    assert!(wr.contains("bytes: 0,"), "block send_write writes zero bytes");
    assert!(!wr.contains("copy_from_slice") && !wr.contains("FileTooLarge") && !wr.contains("VFS_MOCK_MAX_FILE_SIZE"),
        "block send_write has no staging copy and no cap leg (ReadOnly is unconditional)");

    let seed = window(&block, "pub fn seed(&self, fs: &mut InMemoryMockFs)", "pub fn flush(&mut self");
    let refuse_at = seed.find("if entry.byte_len > VFS_MOCK_MAX_FILE_SIZE as u64 {").expect("seed cap refuse");
    let too_large_at = find_after(&seed, refuse_at, "return Err(VfsError::FileTooLarge);");
    let copy_at = seed.find("data.extend_from_slice(&sector[..wanted]);").expect("seed sector copy");
    let create_at = seed.find("fs.create_file(").expect("seed file creation");
    assert!(
        refuse_at < too_large_at && too_large_at < copy_at && copy_at < create_at,
        "seed: FileTooLarge refuse precedes the entry copy and creation"
    );
    assert!(seed.contains("let wanted = core::cmp::min("), "seed chunking is min(512, remaining) exact after the refuse");

    let rd = window(&block, "fn send_read(&mut self, req: &ReadRequest)", "fn send_write(&mut self, req: &WriteRequest)");
    assert!(
        rd.contains("let available = entry.byte_len.saturating_sub(open.offset);"),
        "read counts the file remainder from the cursor"
    );
    let count_at = rd.find("let count = core::cmp::min(available, u64::from(req.buf.len)) as usize;").expect("read count = min(available, len)");
    let eof_at = find_after(&rd, count_at, "if count == 0 {");
    assert!(count_at < eof_at, "EOF zero leg follows the count computation");
    assert!(rd[eof_at..].contains("bytes: 0,"), "EOF leg returns zero bytes (OK reply, not a refusal)");
    let dest_at = rd.find("core::slice::from_raw_parts_mut(req.buf.ptr as *mut u8, count)").expect("destination sized by count only");
    assert!(eof_at < dest_at, "destination slice is built from the clamped count");
    let adv_at = rd.find(".offset += copied as u64;").expect("cursor advances by copied");
    let ret_at = rd.find("bytes: copied as u64,").expect("copied count returned");
    assert!(adv_at < ret_at, "cursor advances by exactly the returned count");
    assert!(!rd.contains("VFS_MOCK_MAX_FILE_SIZE"), "block read has no blind 4096 clamp (remainder-governed)");
}

// ---------------------------------------------------------------------
// (5) Bound census completeness
// ---------------------------------------------------------------------

/// Independent census: exactly four `USER_CANONICAL_TOP`
/// declarations (spawn, mm user_range, syscall abi, syscall
/// sysarg), exactly two `DIRECT_MAP_OFFSET` declarations
/// (spawn, mm address), and exactly two `MAX_ARG_BLOCK`
/// declarations (spawn, libveridian) exist in production
/// sources — every other hex occurrence of the direct-map
/// spelling in kernel/src is a comment or the distinct
/// `0xFFFF_FFFF_8000_0000` kernel-base value (verified by the
/// grep recorded in the verify doc; this pin freezes the
/// declaration set file by file). Compiled constants agree
/// with the hand literals here.
#[test]
fn lane8_wave18_bound_census_completeness_pin() {
    assert_eq!(crate::spawn::USER_CANONICAL_TOP, 0x0000_7FFF_FFFF_FFFF);
    assert_eq!(crate::spawn::DIRECT_MAP_OFFSET, 0xFFFF_8000_0000_0000);
    assert_eq!(crate::spawn::MAX_ARG_BLOCK, 256);
    assert_eq!(crate::user_range::USER_CANONICAL_TOP, 0x0000_7FFF_FFFF_FFFF);
    assert_eq!(crate::address::DIRECT_MAP_OFFSET, 0xFFFF_8000_0000_0000);
    assert_eq!(crate::sysarg::USER_CANONICAL_TOP, 0x0000_7FFF_FFFF_FFFF);
    assert!(crate::spawn::USER_CANONICAL_TOP < crate::spawn::DIRECT_MAP_OFFSET);

    let top_decl = ": u64 = 0x0000_7FFF_FFFF_FFFF;";
    for path in [
        "kernel/src/sched/spawn.rs",
        "kernel/src/mm/user_range.rs",
        "kernel/src/syscall/abi.rs",
        "kernel/src/syscall/sysarg.rs",
    ] {
        let src = source_pins::read_anchor(path);
        assert_eq!(count(&src, top_decl), 1, "{path} declares USER_CANONICAL_TOP exactly once");
        assert!(src.contains("USER_CANONICAL_TOP"), "{path} top name present");
    }
    let dm_decl = ": u64 = 0xFFFF_8000_0000_0000;";
    for path in ["kernel/src/sched/spawn.rs", "kernel/src/mm/address.rs"] {
        let src = source_pins::read_anchor(path);
        assert_eq!(count(&src, dm_decl), 1, "{path} declares DIRECT_MAP_OFFSET exactly once");
    }
    let spawn = source_pins::read_anchor("kernel/src/sched/spawn.rs");
    assert_eq!(count(&spawn, "pub const MAX_ARG_BLOCK: usize = 256;"), 1, "spawn declares MAX_ARG_BLOCK once");
    let lib = source_pins::read_anchor("libveridian/src/syscalls.rs");
    assert_eq!(count(&lib, "pub const MAX_ARG_BLOCK: usize = 256;"), 1, "libveridian declares the single userspace mirror");

    // Files that must declare none of the three.
    for path in [
        "kernel/src/arch/x86_64/syscall.rs",
        "crates/virtio-blk-driver/src/main.rs",
        "llm_agent/src/main.rs",
        "vision_agent/src/main.rs",
        "registry/src/main.rs",
    ] {
        let src = source_pins::read_anchor(path);
        for needle in ["USER_CANONICAL_TOP", "DIRECT_MAP_OFFSET", "const MAX_ARG_BLOCK", "0x0000_7FFF", "0xFFFF_8000"] {
            assert!(!src.contains(needle), "{path} must not spell a spawn bound ({needle})");
        }
    }
    // Compile-time ties that do exist in dispatch.
    let dispatch = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert!(dispatch.contains("sysarg::USER_CANONICAL_TOP == abi::USER_CANONICAL_TOP"));
    assert!(dispatch.contains("sysarg::USER_CANONICAL_TOP == crate::mm::user_range::USER_CANONICAL_TOP"));
}

// ---------------------------------------------------------------------
// (6) export_id grid cell arithmetic + spot independence
// ---------------------------------------------------------------------

/// Cell arithmetic re-derived: 6 states x (4 transitions + 14
/// dispatch ops + 5 sequences) = 138, companion 5 x (4 + 14) =
/// 90. The grid invariant itself (Ready: accessor == held
/// sub-state; non-Ready: accessor 0 and sub-state EMPTY) is an
/// accessor-vs-sub-state agreement check — a fabrication moving
/// both readings together would pass it — so absolute values
/// rest on the spot pins: pre-op literals per builder and the
/// exact mint-to-1 / stability / exit-to-0 spots re-asserted
/// here against hand values.
#[test]
fn lane8_wave18_export_id_grid_spots_independence_pin() {
    use crate::vb_decide::{
        dispatch, VbDispatchOp, VbHello, VbHelloNegotiated, VbSession, VbSessionEvent,
    };
    assert_eq!(VbDispatchOp::ALL.len(), 14, "dispatch op kind count");
    assert_eq!(6 * (4 + 14 + 5), 138, "main grid cell arithmetic");
    assert_eq!(5 * (4 + 14), 90, "companion grid cell arithmetic");

    let vb = source_pins::read_anchor("shared/src/vb_decide.rs");
    assert!(vb.contains("assert_eq!(cells, 6 * (4 + 14 + 5));"), "main grid asserts its own cell total");
    assert!(vb.contains("assert_eq!(cells, 5 * (4 + 14));"), "companion grid asserts its own cell total");
    let acc = window(&vb, "pub fn export_id(&self) -> u64 {", "/// The outstanding FUNC request table.");
    assert!(acc.contains("VbSessionState::Ready { .. } => self.sub_state.export_id"), "Ready arm reads held value");
    assert!(acc.contains("_ => 0,"), "non-Ready arm reports 0");
    // Spot-value literals live in the grid test itself (1 = minted, 0 = none).
    let grid = window(&vb, "fn export_id_accessor_transition_grid_agrees_with_substate()", "fn export_id_grid_covers_every_non_ready_entry_origin()");
    for needle in [
        "(\"AwaitingHello\", grid_awaiting_hello, 0)",
        "(\"ReadyEmpty\", grid_ready_empty, 0)",
        "(\"ReadyExported\", grid_ready_exported, 1)",
        "(\"ReadyAcked\", grid_ready_acked, 1)",
        "(\"AwaitingByeAck\", grid_awaiting_bye_ack, 0)",
        "(\"Closed\", grid_closed, 0)",
        "\"ReadyEmpty + Export mints exactly 1\"",
        "\"re-export mints nothing new\"",
        "\"entering Ready starts at 0\"",
        "\"BYE exit drops the accessor to 0\"",
    ] {
        assert!(grid.contains(needle), "grid spot literal must stay: {needle}");
    }

    // Behavioural spots with hand values (no invariant reuse).
    let granted = VbHelloNegotiated { version: 1, features: 0 };
    let mut s = VbSession::new();
    assert_eq!(s.export_id(), 0, "AwaitingHello reports 0");
    assert!(dispatch(&mut s, VbDispatchOp::Export).is_err(), "pre-HELLO Export refused");
    assert_eq!(s.export_id(), 0, "refused Export mints nothing");
    assert_eq!(s.on_hello(VbHello::new(1, 1, u32::MAX)), VbSessionEvent::HelloAccepted(granted));
    assert_eq!(s.export_id(), 0, "Ready pre-export reports 0");
    let _ = dispatch(&mut s, VbDispatchOp::Export);
    assert_eq!(s.export_id(), 1, "first Export mints exactly 1");
    let _ = dispatch(&mut s, VbDispatchOp::ExportAck);
    assert_eq!(s.export_id(), 1, "re-export does not remint");
    for _ in 0..2 {
        let _ = dispatch(&mut s, VbDispatchOp::Detach);
        assert_eq!(s.export_id(), 1, "Detach leaves the minted id");
        let _ = dispatch(&mut s, VbDispatchOp::Attach);
        assert_eq!(s.export_id(), 1, "Attach leaves the minted id");
    }
    let _ = dispatch(&mut s, VbDispatchOp::Bye);
    assert_eq!(s.export_id(), 0, "AwaitingByeAck reports 0 after a mint");
    let _ = dispatch(&mut s, VbDispatchOp::ByeAck);
    assert_eq!(s.export_id(), 0, "Closed reports 0");
}

// ---------------------------------------------------------------------
// (7) Registry marker patterns vs real emitted shapes
// ---------------------------------------------------------------------

/// The two registry patterns mirror the virtio pair under the
/// `[registry]` tag and match exactly the byte shapes the
/// shared helper composes for that tag: `print(tag)` +
/// `" argv="` + name + `"\n"` (name `agent` for the delivered
/// `b"agent\0"` block), the `<non-utf8>` variant, and
/// `print(tag)` + `" invalid argv pair\n"`. Count is 18
/// boot-step patterns. Anchoring (rejecting unanchored
/// mentions) is exercised by the python gate, not here.
#[test]
fn lane8_wave18_registry_markers_shape_pin() {
    let markers = source_pins::read_anchor("tools/serial_log_markers.py");
    let pats = window(&markers, "BOOT_STEP_PATTERNS = {", "\nWX_HEADER");
    assert_eq!(count(&pats, ": re.compile("), 22, "exactly 22 boot-step patterns (wave-19)");
    assert!(pats.contains(r"^\[registry\] argv=.*[ \t]*$"), "registry argv pattern shape");
    assert!(pats.contains(r"^\[registry\] invalid argv pair[ \t]*$"), "registry invalid-pair pattern shape");
    assert!(pats.contains(r"^\[virtio-blk\] argv=.*[ \t]*$"), "virtio argv pattern retained");
    assert!(pats.contains(r"^\[virtio-blk\] invalid argv pair[ \t]*$"), "virtio invalid-pair retained");

    // Real emitted shapes: helper legs + registry delegation.
    let lib = source_pins::read_anchor("libveridian/src/syscalls.rs");
    let h = window(&lib, "pub fn log_delivered_argv(", "/// Setup VirtIO queue parameters");
    for needle in [
        "print(tag);",
        "print(\" invalid argv pair\\n\");",
        "print(\" argv=\");",
        "print(name);",
        "print(\"\\n\");",
        "print(\" argv=<non-utf8>\\n\");",
    ] {
        assert!(h.contains(needle), "helper leg behind registry patterns: {needle}");
    }
    let reg = source_pins::read_anchor("registry/src/main.rs");
    assert!(
        reg.contains("log_delivered_argv(\"[registry]\", arg_ptr, arg_len);"),
        "registry delegates under the [registry] tag the patterns name"
    );
    let start = reg.find("pub extern \"C\" fn _start(").expect("registry _start");
    let call_at = find_after(&reg, start, "log_delivered_argv(\"[registry]\", arg_ptr, arg_len);");
    let recv_at = find_after(&reg, start, "ipc_receive(endpoint, &mut out);");
    assert!(call_at < recv_at, "registry consumption precedes the initial receive");
}

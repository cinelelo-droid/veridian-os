//! Lane 8 Wave-12 (fresh verification of integrated tip `cb3f1bc83`,
//! wave range `4315da3a5..cb3f1bc83`): independent pins for the four
//! Wave-12 production changes in scope — (1) argv carriage via the
//! `SYS_TCB_CONFIGURE` R9/R12 extension (Lane 3 proc11), (2) the
//! literal `VfsServer`-over-`D1BlockDriver` composition (Lane 1
//! shell10), (3) `CREATE|EXCL` `AlreadyExists` semantics (Lane 2
//! vfs10), and (4) build-cap alignment to the relocated RAM-fit
//! bound (Lane 4 linuxboot11). Test-only: these pins observe
//! production sources and exercise the mounted production APIs;
//! they change no production code. QEMU is absent: nothing here
//! claims a boot.
//!
//! Fresh-verification result: items (2)–(4) APPROVE. Item (1) is
//! REQUEST-CHANGES: the libveridian wrapper was fixed to a true
//! `syscall7` 0/0, but the init payload's own CONFIGURE wrapper
//! (`init/src/runtime.rs::tcb_configure`, used via `runtime::*` by
//! every init/loader call site) still goes through `syscall()`,
//! which leaves R12 unspecified — the exact garbage-R12 class the
//! extension must not reinterpret as an argument length. The pin
//! for that exposure characterizes the current defective shape and
//! must be flipped by the fix.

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
// (1) Argv carriage (Lane 3 proc11)
// ---------------------------------------------------------------------

/// CONFIGURE-arm ordering, source-pinned end to end: zero-pair
/// guard < length gate < null-ptr refusal < copy-in < full
/// door-form < stack allocation (`provision_stack_frame`, wave47) < identity
/// commit < TCB store. The store sits on the commit `Ok` branch
/// only, outside the carried block, so a zero-pair reconfigure
/// stores the zeroed locals and thereby clears any prior block.
#[test]
fn lane8_wave12_argv_ordering_guard_len_copy_door_alloc_store_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = window(&sys, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
    let guard = arm
        .find("let arg_block_carried = !(frame.r9 == 0 && frame.r12 == 0);")
        .expect("zero-pair guard");
    let zeroed = arm.find("let mut arg_block_len = 0usize;").expect("zeroed len");
    let carried_if = find_after(&arm, zeroed, "if arg_block_carried {");
    let len_gate = find_after(&arm, carried_if, "spawn::validate_arg_block_len(frame.r12 as usize)");
    let null_check = find_after(&arm, len_gate, "if frame.r9 == 0 {");
    let copy = find_after(&arm, null_check, "usercopy::copy_from_user_in_vspace(");
    let door = find_after(&arm, copy, "spawn::validate_entry_args_and_caps(");
    let alloc = find_after(&arm, door, "provision_stack_frame(vspace_root, stack_va)");
    let commit = find_after(&arm, alloc, "configure_user_thread_identity_checked(");
    let ok_arm = find_after(&arm, commit, "Ok(()) => {");
    let err_arm = find_after(&arm, ok_arm, "Err(err) => {");
    let store = find_after(&arm, ok_arm, "tcb.arg_block = arg_block;");
    assert!(
        guard < zeroed
            && zeroed < carried_if
            && carried_if < len_gate
            && len_gate < null_check
            && null_check < copy
            && copy < door
            && door < alloc
            && alloc < commit
            && commit < ok_arm
            && ok_arm < store
            && store < err_arm,
        "order must be guard < len < null < copy < door < alloc < commit < Ok-store < Err"
    );
    // Exact-length copy into the gated slice, never a truncate-copy.
    assert!(arm.contains("&mut arg_block[..arg_block_len]"));
    assert!(arm.contains("tcb.arg_block_len = arg_block_len;"));
    // The store is not inside the carried block: it follows the
    // door-form (and the whole carried `if`) unconditionally on Ok.
    assert!(store > door);
}

/// Length-gate boundaries through the mounted production spawn
/// door-form: empty refuses `EmptyArgBlock`, over-cap refuses
/// `ArgBlockTooLarge`, exactly-at-cap admits — at the pure length
/// leg and through full entry/args/caps admission.
#[test]
fn lane8_wave12_argv_len_gate_boundaries_pin() {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::spawn::{
        ExecWindow, SpawnError, MAX_ARG_BLOCK, validate_arg_block_len, validate_args,
        validate_entry_args_and_caps,
    };
    assert_eq!(MAX_ARG_BLOCK, 256);
    assert_eq!(validate_arg_block_len(0), Err(SpawnError::EmptyArgBlock));
    assert_eq!(validate_arg_block_len(1), Ok(()));
    assert_eq!(validate_arg_block_len(MAX_ARG_BLOCK), Ok(()));
    assert_eq!(
        validate_arg_block_len(MAX_ARG_BLOCK + 1),
        Err(SpawnError::ArgBlockTooLarge)
    );
    assert_eq!(validate_args(&[]), Err(SpawnError::EmptyArgBlock));
    let at_cap = [0xA5u8; MAX_ARG_BLOCK];
    assert_eq!(validate_args(&at_cap), Ok(()));
    let over_cap = vec![0xA5u8; MAX_ARG_BLOCK + 1];
    assert_eq!(validate_args(&over_cap), Err(SpawnError::ArgBlockTooLarge));

    let windows = [ExecWindow {
        base: 0x400_000,
        len: 0x1000,
    }];
    let caps = [Capability::new(CapType::Endpoint, CapRights::READ, 0x42)];
    assert_eq!(
        validate_entry_args_and_caps(0x400_000, &over_cap, &caps, &windows),
        Err(SpawnError::ArgBlockTooLarge)
    );
    assert_eq!(
        validate_entry_args_and_caps(0x400_000, &[], &caps, &windows),
        Err(SpawnError::EmptyArgBlock)
    );
    assert_eq!(
        validate_entry_args_and_caps(0x400_000, &at_cap, &caps, &windows),
        Ok(())
    );
}

/// The libveridian wrapper establishes a true zero pair: the plain
/// `tcb_configure` delegates with literal `0, 0` through
/// `syscall7`, whose asm binds R9/R12. The older `syscall` helper
/// binds R9=0 but has no R12 operand at all — the asymmetry that
/// made the pre-proc11 wrapper a garbage-R12 exposure.
#[test]
fn lane8_wave12_argv_libveridian_zero_pair_and_r12_asymmetry_pin() {
    let lib = source_pins::read_anchor("libveridian/src/syscalls.rs");
    let plain = window(&lib, "pub fn tcb_configure(", "pub fn tcb_configure_with_args(");
    assert!(
        plain.contains("tcb_configure_with_args(tcb_cptr, entry, user_stack_top, vspace_root, cspace_root_cptr, 0, 0)"),
        "plain libveridian wrapper must pass a literal 0/0 pair"
    );
    assert!(!plain.contains("syscall("), "plain wrapper must not use the R12-less syscall()");
    let with_args = window(&lib, "pub fn tcb_configure_with_args(", "pub fn tcb_start(");
    assert!(with_args.contains("syscall7(") && with_args.contains("SYS_TCB_CONFIGURE"));
    assert!(with_args.contains("arg_ptr") && with_args.contains("arg_len"));
    let syscall7 = window(&lib, "pub unsafe fn syscall7(", "/// Send an IPC message");
    assert!(syscall7.contains("inout(\"r9\") arg6"));
    assert!(syscall7.contains("inout(\"r12\") arg7"));
    let syscall = window(&lib, "pub unsafe fn syscall(", "/// Extended syscall");
    assert!(syscall.contains("inout(\"r9\") 0u64"));
    assert_eq!(
        syscall.matches("inout(\"r12\")").count(),
        0,
        "syscall() must be pinned as R12-less (the proc11 bug class)"
    );
}

/// REQUEST-CHANGES exposure (characterizes the current defect; the
/// Lane 3 fix must flip this pin): the init payload's own
/// `tcb_configure` in `init/src/runtime.rs` still issues
/// `SYS_TCB_CONFIGURE` through the R12-less `syscall()`, and every
/// init/loader call site resolves to that wrapper via
/// `use runtime::*`. The kernel therefore reads whatever live
/// value R12 happens to hold as an argument length: a nonzero
/// garbage R12 turns a legacy no-args CONFIGURE into a carried
/// block and refuses it (oversized gate when >256, null-ptr when
/// 1..=256 with R9=0). Zero-pair legacy is exact only for the
/// libveridian wrapper above, not for the init payload.
#[test]
fn lane8_wave12_argv_init_runtime_r12_exposure_pin() {
    let runtime = source_pins::read_anchor("init/src/runtime.rs");
    let wrapper = window(&runtime, "pub(crate) fn tcb_configure(", "pub(crate) fn tcb_start(");
    assert!(wrapper.contains("SYS_TCB_CONFIGURE"));
    assert!(
        wrapper.contains("syscall7(") && !wrapper.contains("syscall("),
        "init runtime wrapper must use syscall7 with an explicit arg pair (wave-13 fix)"
    );
    assert!(
        normalized(&wrapper.to_string()).contains(", 0, 0, )"),
        "init runtime wrapper passes the exact legacy 0/0 arg pair (wave-13 fix)"
    );
    // The exposed call sites are the init payload's: main and
    // loader both glob-import the runtime module whose wrapper
    // shadows the fixed libveridian one.
    let main_rs = source_pins::read_anchor("init/src/main.rs");
    assert!(main_rs.contains("use runtime::*;"));
    assert!(main_rs.matches("tcb_configure(").count() >= 10);
    let loader = source_pins::read_anchor("init/src/loader.rs");
    assert!(loader.contains("use crate::runtime::*;"));
    // Wave-15: both loader sites migrated to
    // tcb_configure_with_args (shell12/shell13); no legacy
    // tcb_configure( call remains in loader.rs.
    assert_eq!(loader.matches("tcb_configure(").count(), 0);
    // Kernel side of the exposure: entry pushes user R12 verbatim
    // into the frame the guard reads.
    let entry = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    assert!(entry.contains("\"push r12\""));
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert!(sys.contains("let arg_block_carried = !(frame.r9 == 0 && frame.r12 == 0);"));
}

/// START consumption landed (Lane 1 wave-13): the spawn module
/// doc says consumption at START landed, the scheduler funnel
/// (`deliver_arg_block_at_start`) delivers via the stored-plan
/// copy, and the `SYS_TCB_START` arm itself still never touches
/// `arg_block` (delivery lives in the start funnel it calls).
#[test]
fn lane8_wave12_argv_start_consumption_gap_honest_pin() {
    let spawn = source_pins::read_anchor("kernel/src/sched/spawn.rs");
    // Strip doc-comment markers so phrases split across lines match.
    let stripped: String = spawn
        .lines()
        .map(|line| {
            let t = line.trim();
            t.strip_prefix("//!").or_else(|| t.strip_prefix("///")).unwrap_or(line)
        })
        .collect::<Vec<_>>()
        .join("\n");
    let doc = normalized(&stripped);
    assert!(doc.contains("Consumption at START landed (Lane 1 wave-13)"));
    assert!(!doc.contains("is not yet wired"));
    assert!(!doc.contains("not yet delivered to user memory"));
    assert!(doc.contains("carriage LANDED (Lane 3 proc11)"));
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    assert!(sched.contains("fn deliver_arg_block_at_start("));
    assert!(sched.contains("deliver_arg_block_at_start(thread_idx, generation)?;"));
    assert!(sched.contains("copy_to_user_in_vspace(vspace, layout.block_ptr"));
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let start_arm = window(&sys, "SYS_TCB_START =>", "SYS_THREAD_ID =>");
    assert!(
        !start_arm.contains("arg_block"),
        "START arm must not claim to consume the retained block yet"
    );
    let configure_arm = window(&sys, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
    assert!(configure_arm.contains("tcb.arg_block = arg_block;"));
    let tcb = source_pins::read_anchor("kernel/src/sched/tcb.rs");
    assert!(tcb.contains("pub arg_block: [u8; super::spawn::MAX_ARG_BLOCK]"));
    assert!(tcb.contains("pub arg_block_len: usize"));
    assert!(tcb.contains("arg_block: [0; super::spawn::MAX_ARG_BLOCK]"));
    assert!(tcb.contains("arg_block_len: 0"));
}

/// ABI twins consistent after the extension, re-parsed here
/// independently of `abi_gates`: both files declare the identical
/// 53-name `SYS_*` set with identical values, numbering dense
/// 0..=50, `SYS_TCB_CONFIGURE = 17` in both, and both document
/// the R9/R12 extension with the `(0, 0)` legacy pair. (The
/// `tools/check-abi-freeze.sh` gate is run as a command gate in
/// the report.)
#[test]
fn lane8_wave12_abi_twins_freeze_shape_pin() {
    use std::collections::BTreeMap;
    fn parse_abi(rel: &str) -> (BTreeMap<String, String>, String) {
        let src = source_pins::read_anchor(rel);
        let mut map = BTreeMap::new();
        for line in src.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("pub const SYS_") {
                if let Some(eq) = rest.find('=') {
                    let stem: String = rest[..eq]
                        .chars()
                        .take_while(|c| *c == '_' || c.is_ascii_alphanumeric())
                        .collect();
                    let name = format!("SYS_{stem}");
                    let value = rest[eq + 1..].split(';').next().unwrap_or("").trim().to_owned();
                    map.insert(name, value);
                }
            }
        }
        (map, src)
    }
    let (kernel, kernel_src) = parse_abi("kernel/src/syscall/abi.rs");
    let (shared, shared_src) = parse_abi("shared/src/syscall_abi.rs");
    assert_eq!(kernel.len(), 53, "kernel twin must declare 53 SYS_* rows");
    assert_eq!(shared.len(), 53, "shared twin must declare 53 SYS_* rows");
    assert_eq!(kernel, shared, "ABI twins must not drift in name or value");
    assert_eq!(kernel["SYS_TCB_CONFIGURE"], "17");
    let mut numbered: Vec<u64> = kernel
        .values()
        .filter_map(|v| v.parse::<u64>().ok())
        .collect();
    numbered.sort();
    numbered.dedup();
    assert_eq!(numbered, (0..=50u64).collect::<Vec<_>>(), "numbering dense 0..=50");
    for (label, src) in [("kernel", &kernel_src), ("shared", &shared_src)] {
        let n = normalized(src);
        assert!(n.contains("R9 = user arg-block ptr") || n.contains("`arg_ptr` (R9) / `arg_len` (R12)"), "{label} twin must document R9/R12 carriage");
        assert!(n.contains("`(0, 0)` = no args") || n.contains("(0, 0)` = no args"), "{label} twin must document the zero pair");
    }
    assert!(kernel_src.contains("Lane 3 proc11 carriage extension"));
    assert!(shared_src.contains("argv carriage (Lane 3 proc11"));
}

// ---------------------------------------------------------------------
// (2) D1BlockDriver (Lane 1 shell10)
// ---------------------------------------------------------------------

const D1_SECTOR: usize = 512;
const D1_ENTRIES_OFF: usize = 16;
const D1_ENTRY_SZ: usize = 80;

/// Test-side D1 image builder (inspection/fixtures only; mirrors
/// the layout `parse_d1_superblock` validates: magic, u32 count,
/// 80-byte entries at offset 16 with name[64]/lba/len).
fn d1_image(files: &[(&[u8], u64, &[u8])]) -> Vec<[u8; D1_SECTOR]> {
    let max_sector = files
        .iter()
        .map(|(_, lba, data)| *lba as usize + data.len().div_ceil(D1_SECTOR))
        .max()
        .unwrap_or(0);
    let mut sectors = vec![[0u8; D1_SECTOR]; core::cmp::max(1, max_sector)];
    sectors[0][0..8].copy_from_slice(b"VRD1FS\0\0");
    sectors[0][8..12].copy_from_slice(&(files.len() as u32).to_le_bytes());
    for (index, (name, lba, data)) in files.iter().enumerate() {
        let base = D1_ENTRIES_OFF + index * D1_ENTRY_SZ;
        sectors[0][base..base + name.len()].copy_from_slice(name);
        sectors[0][base + 64..base + 72].copy_from_slice(&lba.to_le_bytes());
        sectors[0][base + 72..base + 80].copy_from_slice(&(data.len() as u64).to_le_bytes());
        for (offset, byte) in data.iter().copied().enumerate() {
            sectors[*lba as usize + offset / D1_SECTOR][offset % D1_SECTOR] = byte;
        }
    }
    sectors
}

fn np12(path: &str) -> veridian_vfs_proto::NormalizedPath {
    veridian_vfs_proto::normalize_path_bytes(path.as_bytes()).unwrap()
}

fn fs_read12(fs: &veridian_vfs_proto::InMemoryMockFs, path: &str) -> Vec<u8> {
    let id = fs.lookup(&np12(path)).unwrap();
    let mut buf = vec![0u8; fs.file_size(id).unwrap() as usize];
    let got = fs.read_data(id, 0, &mut buf).unwrap();
    buf.truncate(got as usize);
    buf
}

/// Flush is collect-then-write: every typed refusal (subdir,
/// seventh file) fires during the collect loop, before the sector
/// vector is resized or any data/superblock sector is written;
/// the superblock sector is assigned last. Behaviorally, refused
/// flushes leave the driver's sectors byte-identical, and a later
/// valid flush revalidates under a fresh seed.
#[test]
fn lane8_wave12_d1_flush_collect_then_write_atomic_pin() {
    use veridian_vfs_proto::security::{SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
    use veridian_vfs_proto::{D1BlockDriver, D1_MAX_ENTRIES, FileMode, InMemoryMockFs, VfsError};

    let bt = source_pins::read_anchor("crates/veridian-vfs-core/src/block_transport.rs");
    let flush = window(&bt, "pub fn flush(&mut self, fs: &InMemoryMockFs)", "#[cfg(test)]");
    let touch = flush.find("let sectors = &mut self.sectors;").expect("sector touch point");
    let refusals: Vec<usize> = flush
        .match_indices("return Err(VfsError::Unsupported)")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(refusals.len(), 4, "subdir, empty/overlong name, bad name bytes, seventh file");
    assert!(
        refusals.iter().all(|&i| i < touch),
        "every flush refusal must precede any sector mutation"
    );
    let resize = find_after(&flush, touch, "sectors.resize(needed");
    let data_write = find_after(&flush, resize, "sector[..chunk.len()].copy_from_slice(chunk);");
    let sb_write = find_after(&flush, data_write, "sectors[0] = sector0;");
    assert!(touch < resize && resize < data_write && data_write < sb_write,
        "collect -> resize -> data sectors -> superblock last");

    let mut driver = D1BlockDriver::new(d1_image(&[(b"hello", 1, b"hi")])).unwrap();
    let before = driver.sectors().clone();
    // Subdirectory: unrepresentable, sectors untouched.
    let mut fs = InMemoryMockFs::new();
    driver.seed(&mut fs).unwrap();
    fs.create_dir(
        &np12("/sub"),
        FileMode::new_directory(0o755),
        SYSTEM_PRINCIPAL_ID,
        SYSTEM_GROUP_ID,
    )
    .unwrap();
    assert_eq!(driver.flush(&fs).err(), Some(VfsError::Unsupported));
    assert_eq!(driver.sectors().as_slice(), before.as_slice());
    // Seventh file: exceeds the 6-entry superblock, untouched.
    let mut fs7 = InMemoryMockFs::new();
    for index in 0..D1_MAX_ENTRIES + 1 {
        let path = np12(&format!("/f{index}"));
        fs7.create_file(
            &path,
            FileMode::new_regular(0o644),
            b"x",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
    }
    assert_eq!(driver.flush(&fs7).err(), Some(VfsError::Unsupported));
    assert_eq!(driver.sectors().as_slice(), before.as_slice());
    // Valid state flushes and reseeds byte-exactly (incl. the
    // seeded hello and a newly created file).
    let mut fs_ok = InMemoryMockFs::new();
    driver.seed(&mut fs_ok).unwrap();
    fs_ok
        .create_file(
            &np12("/created"),
            FileMode::new_regular(0o644),
            b"created-bytes",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
    driver.flush(&fs_ok).unwrap();
    let mut reopened = InMemoryMockFs::new();
    driver.seed(&mut reopened).unwrap();
    assert_eq!(fs_read12(&reopened, "/hello"), b"hi");
    assert_eq!(fs_read12(&reopened, "/created"), b"created-bytes");
}

/// `Send` is satisfied by ownership: the sector image is a plain
/// owned `Vec` (no `Rc` anywhere in production `block_transport`),
/// so `D1BlockDriver` and the `VfsServer` holding it through the
/// mock driver can cross threads; `Clone` deep-copies sectors.
#[test]
fn lane8_wave12_d1_send_and_no_rc_pin() {
    use veridian_vfs_proto::{D1BlockDriver, D1SectorImage, VfsServer};
    fn assert_send<T: Send>() {}
    assert_send::<D1BlockDriver>();
    assert_send::<D1SectorImage>();
    assert_send::<VfsServer>();
    let bt = source_pins::read_anchor("crates/veridian-vfs-core/src/block_transport.rs");
    let production = bt.split("#[cfg(test)]").next().expect("production region");
    assert!(
        !production.contains("Rc<") && !production.contains("alloc::rc"),
        "production D1 code must hold no Rc-shared state"
    );
    assert!(production.contains("pub type D1SectorImage = Vec<[u8; D1_SECTOR_SIZE]>;"));
    assert!(production.contains("sectors: D1SectorImage"));
    // Clone is a deep copy: flushing the clone must not move the
    // original's sectors.
    let mut original = D1BlockDriver::new(d1_image(&[(b"hello", 1, b"hi")])).unwrap();
    let before = original.sectors().clone();
    let mut cloned = original.clone();
    let mut fs = veridian_vfs_proto::InMemoryMockFs::new();
    cloned.seed(&mut fs).unwrap();
    use veridian_vfs_proto::security::{SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
    fs.create_file(
        &np12("/extra"),
        veridian_vfs_proto::FileMode::new_regular(0o644),
        b"extra",
        SYSTEM_PRINCIPAL_ID,
        SYSTEM_GROUP_ID,
    )
    .unwrap();
    cloned.flush(&fs).unwrap();
    assert_eq!(original.sectors().as_slice(), before.as_slice());
    assert_ne!(cloned.sectors().as_slice(), before.as_slice());
    let _ = &mut original;
}

/// Seeding limits are typed at the seam: entry count over 6
/// refuses `InvalidInput` at construction (shared superblock
/// parse), a file over 256 bytes refuses `FileTooLarge` at seed
/// (exactly 256 admits), an extent outside the image refuses
/// `IoError` at seed, and bad-magic/empty images refuse
/// `InvalidInput` without constructing a driver.
#[test]
fn lane8_wave12_d1_seed_limits_typed_pin() {
    use veridian_vfs_proto::{D1BlockDriver, D1_MAX_ENTRIES, InMemoryMockFs, VfsError};
    assert_eq!(D1_MAX_ENTRIES, 6);
    // Exactly at both limits admits.
    let six: Vec<(&[u8], u64, &[u8])> = (0..6).map(|i| {
        let name: &[u8] = match i {
            0 => b"f0",
            1 => b"f1",
            2 => b"f2",
            3 => b"f3",
            4 => b"f4",
            _ => b"f5",
        };
        (name, (i + 1) as u64, &b"x"[..])
    }).collect();
    let driver = D1BlockDriver::new(d1_image(&six)).unwrap();
    let mut fs = InMemoryMockFs::new();
    driver.seed(&mut fs).unwrap();
    assert_eq!(fs_read12(&fs, "/f5"), b"x");
    let at_cap = vec![b'y'; 256];
    let driver = D1BlockDriver::new(d1_image(&[(b"big", 1, &at_cap)])).unwrap();
    let mut fs = InMemoryMockFs::new();
    driver.seed(&mut fs).unwrap();
    assert_eq!(fs_read12(&fs, "/big").len(), 256);
    // Seven entries declared: construction refuses typed on the
    // count alone, before any entry is read (a seventh 80-byte
    // entry would not even fit the 512-byte sector).
    let mut seven = vec![[0u8; D1_SECTOR]; 1];
    seven[0][0..8].copy_from_slice(b"VRD1FS\0\0");
    seven[0][8..12].copy_from_slice(&7u32.to_le_bytes());
    assert_eq!(D1BlockDriver::new(seven).err(), Some(VfsError::InvalidInput));
    // 4097 bytes (wave-13 cap lift 256 -> 4096): construction
    // admits (valid D1), seeding refuses FileTooLarge.
    let over = vec![b'x'; 4097];
    let driver = D1BlockDriver::new(d1_image(&[(b"big", 1, &over)])).unwrap();
    let mut fs = InMemoryMockFs::new();
    assert_eq!(driver.seed(&mut fs).err(), Some(VfsError::FileTooLarge));
    // Extent outside the image: seed refuses IoError.
    let mut truncated = d1_image(&[(b"a", 1, b"data")]);
    truncated.truncate(1);
    let driver = D1BlockDriver::new(truncated).unwrap();
    let mut fs = InMemoryMockFs::new();
    assert_eq!(driver.seed(&mut fs).err(), Some(VfsError::IoError));
    // Bad magic / empty image.
    let mut bad = d1_image(&[(b"a", 1, b"x")]);
    bad[0][0] = b'X';
    assert_eq!(D1BlockDriver::new(bad).err(), Some(VfsError::InvalidInput));
    assert_eq!(D1BlockDriver::new(vec![]).err(), Some(VfsError::InvalidInput));
}

/// Seed rollback reuses the slot: an oversize seed refuses
/// `FileTooLarge`, leaves no block image registered, and the same
/// driver id then registers cleanly with exact seeded content
/// (no leaked id, no half-seeded pool filesystem). Bad-magic
/// registration likewise consumes nothing, and a duplicate
/// registration refuses `AlreadyExists` without disturbing the
/// live backing.
#[test]
fn lane8_wave12_d1_seed_rollback_reuses_slot_pin() {
    use veridian_vfs_proto::{D1BlockDriver, FsDriverId, InMemoryMockFs, VfsError, VfsServer};
    let good = || d1_image(&[(b"hello", 1, b"hello-bytes")]);
    // Source order: construct -> register -> seed -> on seed error
    // unregister + clear flag; attach only after a clean seed.
    let server_src = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");
    let reg = window(
        &server_src,
        "pub fn register_block_driver(",
        "pub fn unregister_block_driver(",
    );
    let construct = reg.find("D1BlockDriver::new(image)?").expect("construct first");
    let register = find_after(&reg, construct, "register_driver(driver_id, MockFsDriver::new())");
    let seed = find_after(&reg, register, "backing.seed(fs)");
    let rollback = find_after(&reg, seed, "unregister_driver(driver_id, &mut self.fs_pool)");
    let attach = find_after(&reg, rollback, "set_block_backing(Some(backing))");
    assert!(construct < register && register < seed && seed < rollback && rollback < attach);

    let over = vec![b'x'; 4097];
    let mut srv = VfsServer::new();
    assert_eq!(
        srv.register_block_driver(FsDriverId(10), d1_image(&[(b"big", 1, &over)]))
            .err(),
        Some(VfsError::FileTooLarge)
    );
    assert!(srv.block_driver_image(FsDriverId(10)).is_none());
    srv.register_block_driver(FsDriverId(10), good()).unwrap();
    let img = srv.block_driver_image(FsDriverId(10)).unwrap().clone();
    let driver = D1BlockDriver::new(img).unwrap();
    let mut fs = InMemoryMockFs::new();
    driver.seed(&mut fs).unwrap();
    assert_eq!(fs_read12(&fs, "/hello"), b"hello-bytes");
    // Duplicate registration refuses and leaves the backing live.
    assert_eq!(
        srv.register_block_driver(FsDriverId(10), good()).err(),
        Some(VfsError::AlreadyExists)
    );
    assert!(srv.block_driver_image(FsDriverId(10)).is_some());
    // Bad magic on a fresh server consumes neither id nor slot.
    let mut bad = good();
    bad[0][0] = b'X';
    let mut srv2 = VfsServer::new();
    assert_eq!(
        srv2.register_block_driver(FsDriverId(10), bad).err(),
        Some(VfsError::InvalidInput)
    );
    srv2.register_block_driver(FsDriverId(10), good()).unwrap();
    assert!(srv2.block_driver_image(FsDriverId(10)).is_some());
}

/// The standalone read-only `BlockVfsTransport` is unchanged in
/// behavior: its constructor delegates to the same shared
/// superblock parse the writable driver uses, `send_open`
/// refuses every mutating flag (`can_write`/`CREATE`/`TRUNC`/
/// `APPEND`) with `ReadOnly` before any path lookup, plain reads
/// serve exact bytes, and refused opens allocate no handle. The
/// `CREATE|EXCL`/`EXCL`-alone D1 legs are pinned in the EXCL
/// client/D1 test below.
#[test]
fn lane8_wave12_d1_standalone_transport_unchanged_pin() {
    use std::cell::RefCell;
    use std::rc::Rc;
    use veridian_vfs_proto::ipc::{OpenRequest, VfsMessageHeader, VfsOpcode};
    use veridian_vfs_proto::{
        BlockVfsTransport, FileMode, OpenFlags, PathRef, ProcessId, VfsError, VfsTransport,
    };
    let bt = source_pins::read_anchor("crates/veridian-vfs-core/src/block_transport.rs");
    let ctor = window(&bt, "pub fn new(mut read_sector: F)", "fn handle_index(");
    assert!(ctor.contains("let (entries, entry_count) = parse_d1_superblock(&sector)?;"));
    let open = window(&bt, "fn send_open(&mut self, req: &OpenRequest)", "fn send_close(");
    let readonly = open.find("req.flags.is_create()").expect("ReadOnly guard");
    let lookup = open.find("entry.name[..name.len()]").expect("entry lookup");
    assert!(readonly < lookup, "ReadOnly refusal must precede existence lookup");
    assert!(open.contains("return fail(VfsError::ReadOnly);"));

    let pid = ProcessId::new(7);
    let sectors = Rc::new(RefCell::new(d1_image(&[(b"hello", 1, b"D1 filesystem")])));
    let snapshot = sectors.borrow().clone();
    let shared = Rc::clone(&sectors);
    let mut transport = BlockVfsTransport::new(move |lba, output| {
        let src = shared.borrow();
        let sector = src.get(lba as usize).ok_or(VfsError::IoError)?;
        output.copy_from_slice(sector);
        Ok(())
    })
    .unwrap();
    let mut open = |flags: OpenFlags, path: &[u8]| {
        let r = transport.send_open(&OpenRequest {
            header: VfsMessageHeader::new(VfsOpcode::Open, 1, pid, OpenRequest::payload_size()),
            path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
            flags,
            mode: FileMode::empty(),
            _pad: [0; 2],
        });
        (r.header.result, r.handle)
    };
    assert_eq!(
        open(OpenFlags::RDWR, b"/hello").0,
        VfsError::ReadOnly.to_result_code()
    );
    assert_eq!(
        open(OpenFlags::RDONLY | OpenFlags::TRUNC, b"/hello").0,
        VfsError::ReadOnly.to_result_code()
    );
    let (code, handle) = open(OpenFlags::RDONLY, b"hello");
    assert!(code.is_ok() && handle.is_valid());
    assert_eq!(
        open(OpenFlags::RDONLY, b"missing").0,
        VfsError::NotFound.to_result_code()
    );
    assert_eq!(*sectors.borrow(), snapshot, "read-only transport never mutates sectors");
}

// ---------------------------------------------------------------------
// (3) EXCL (Lane 2 vfs10)
// ---------------------------------------------------------------------

fn excl_seeded() -> (veridian_vfs_proto::MockFsDriver, veridian_vfs_proto::InMemoryMockFs) {
    use veridian_vfs_proto::security::{SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
    let mut fs = veridian_vfs_proto::InMemoryMockFs::new();
    fs.create_file(
        &np12("/victim"),
        veridian_vfs_proto::FileMode::new_regular(0o644),
        b"precious",
        SYSTEM_PRINCIPAL_ID,
        SYSTEM_GROUP_ID,
    )
    .unwrap();
    fs.create_dir(
        &np12("/dir"),
        veridian_vfs_proto::FileMode::new_directory(0o755),
        SYSTEM_PRINCIPAL_ID,
        SYSTEM_GROUP_ID,
    )
    .unwrap();
    (veridian_vfs_proto::MockFsDriver::new(), fs)
}

fn drv_open(
    drv: &mut veridian_vfs_proto::MockFsDriver,
    fs: &mut veridian_vfs_proto::InMemoryMockFs,
    path: &str,
    flags: veridian_vfs_proto::OpenFlags,
) -> veridian_vfs_proto::VfsResult<veridian_vfs_proto::DriverHandle> {
    use veridian_vfs_proto::security::{
        SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID, VfsRights,
    };
    drv.open(
        &np12(path),
        flags,
        veridian_vfs_proto::FileMode::new_regular(0o644),
        fs,
        SYSTEM_PRINCIPAL_ID,
        SYSTEM_GROUP_ID,
        VfsRights::ALL,
    )
}

/// Driver-layer EXCL precedence, behavioral: `CREATE|EXCL` on any
/// existing path refuses `AlreadyExists` before the directory/
/// type checks (existing dir would be `IsDirectory`, existing
/// file with `DIRECTORY` would be `NotDirectory`) and before
/// truncation (bytes intact, no handle allocated). Plain `CREATE`
/// still opens, `EXCL` alone is ignored both ways, and
/// `CREATE|EXCL` on a missing path creates it.
#[test]
fn lane8_wave12_excl_driver_precedence_pin() {
    use veridian_vfs_proto::{OpenFlags, VfsError};
    let (mut drv, mut fs) = excl_seeded();
    // Before truncate: data and handle table untouched.
    assert_eq!(
        drv_open(&mut drv, &mut fs, "/victim", OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL | OpenFlags::TRUNC),
        Err(VfsError::AlreadyExists)
    );
    assert_eq!(fs_read12(&fs, "/victim"), b"precious");
    assert_eq!(drv.open_count(), 0);
    // Before type checks, both directions.
    assert_eq!(
        drv_open(&mut drv, &mut fs, "/dir", OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL),
        Err(VfsError::AlreadyExists),
        "existing dir + CREATE|EXCL must not surface IsDirectory"
    );
    assert_eq!(
        drv_open(&mut drv, &mut fs, "/victim", OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL | OpenFlags::DIRECTORY),
        Err(VfsError::AlreadyExists),
        "existing file + DIRECTORY + CREATE|EXCL must not surface NotDirectory"
    );
    assert_eq!(drv.open_count(), 0);
    // Plain CREATE on existing still opens (unchanged).
    let h = drv_open(&mut drv, &mut fs, "/victim", OpenFlags::RDWR | OpenFlags::CREATE).unwrap();
    drv.close(h, &mut fs).unwrap();
    // EXCL alone ignored: existing opens, missing stays NotFound.
    let h = drv_open(&mut drv, &mut fs, "/victim", OpenFlags::RDONLY | OpenFlags::EXCL).unwrap();
    drv.close(h, &mut fs).unwrap();
    assert_eq!(
        drv_open(&mut drv, &mut fs, "/missing", OpenFlags::RDONLY | OpenFlags::EXCL),
        Err(VfsError::NotFound)
    );
    // CREATE|EXCL on missing creates; repeat refuses.
    let h = drv_open(&mut drv, &mut fs, "/fresh", OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL).unwrap();
    assert!(fs.exists(&np12("/fresh")));
    drv.close(h, &mut fs).unwrap();
    assert_eq!(
        drv_open(&mut drv, &mut fs, "/fresh", OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL),
        Err(VfsError::AlreadyExists)
    );
    assert_eq!(drv.open_count(), 0);
}

/// Admission still wins over `AlreadyExists`: with the driver
/// handle table full, `CREATE|EXCL` on an existing path refuses
/// `TooManyOpenFilesGlobal`. Source order in `MockFsDriver::open`
/// is admission -> exists-branch EXCL -> lookup/type -> truncate.
#[test]
fn lane8_wave12_excl_admission_before_exists_pin() {
    use veridian_vfs_proto::{OpenFlags, VFS_MAX_DRIVER_HANDLES, VfsError};
    let server_src = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");
    let open = window(&server_src, "pub fn open(\n        &mut self,", "/// Close a handle.");
    let admission = open.find("TooManyOpenFilesGlobal").expect("admission refusal");
    let excl = open.find("flags.contains(OpenFlags::EXCL)").expect("EXCL check");
    let lookup = find_after(&open, excl, "fs.lookup(path)?");
    let trunc = find_after(&open, lookup, "fs.truncate(id)?");
    assert!(admission < excl && excl < lookup && lookup < trunc,
        "admission -> EXCL -> type checks -> truncate");
    assert!(open[excl..lookup].contains("return Err(VfsError::AlreadyExists);"));

    let (mut drv, mut fs) = excl_seeded();
    assert_eq!(VFS_MAX_DRIVER_HANDLES, 128);
    let mut handles = Vec::new();
    for _ in 0..VFS_MAX_DRIVER_HANDLES {
        handles.push(drv_open(&mut drv, &mut fs, "/victim", OpenFlags::RDONLY).unwrap());
    }
    assert_eq!(drv.open_count(), VFS_MAX_DRIVER_HANDLES);
    assert_eq!(
        drv_open(&mut drv, &mut fs, "/victim", OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL),
        Err(VfsError::TooManyOpenFilesGlobal),
        "full table must win over AlreadyExists (admission precedes exists)"
    );
    for h in handles {
        drv.close(h, &mut fs).unwrap();
    }
    assert_eq!(drv.open_count(), 0);
    assert_eq!(fs_read12(&fs, "/victim"), b"precious");
}

/// EXCL at the client/server layer (in-process transport +
/// `VfsClient`, the production handler path) and at the D1 layer:
/// `CREATE|EXCL` refuses `AlreadyExists` typed at the client with
/// no FD allocated and creates when missing; `EXCL` alone is
/// ignored at both layers. On D1, `ReadOnly` precedes every
/// existence answer — existing and missing both refuse
/// `ReadOnly` under `CREATE|EXCL`, sectors untouched.
#[test]
fn lane8_wave12_excl_client_and_d1_layers_pin() {
    use std::cell::RefCell;
    use std::rc::Rc;
    use veridian_vfs_proto::ipc::{CloseRequest, OpenRequest, VfsMessageHeader, VfsOpcode};
    use veridian_vfs_proto::security::{
        SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID, VfsCredentials, VfsRights,
    };
    use veridian_vfs_proto::{
        BlockVfsTransport, FileMode, FsDriverId, InProcessVfsTransport, MockFsDriver,
        MockUserMemory, MountFlags, NamespaceFlags, OpenFlags, PathRef, ProcessId, VfsClient,
        VfsError, VfsHandle, VfsServer, VfsTransport,
    };
    // --- client/server layer ---
    let mut srv = VfsServer::new();
    let pid = ProcessId::new(1);
    let ns_id = srv.create_namespace(np12("/"), NamespaceFlags::NONE).unwrap();
    srv.bind_process_to_namespace(pid, ns_id).unwrap();
    srv.register_driver(FsDriverId(10), MockFsDriver::new()).unwrap();
    srv.mount_in_namespace(ns_id, np12("/"), FsDriverId(10), MountFlags::empty())
        .unwrap();
    srv.bind_process_credentials(
        pid,
        VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
    )
    .unwrap();
    let mut mem = MockUserMemory::new();
    mem.register_readonly(0x1000, b"/file").unwrap();
    mem.register_readonly(0x1100, b"/newfile").unwrap();
    mem.register_readonly(0x1200, b"/missing").unwrap();
    mem.register_writable(0x2000, 128).unwrap();
    let mut client = VfsClient::new(pid, InProcessVfsTransport::new(srv, mem));
    let fd = client
        .open(PathRef::new(0x1000, 5), OpenFlags::RDWR | OpenFlags::CREATE, FileMode::new_regular(0o644))
        .unwrap();
    client.close(fd).unwrap();
    assert_eq!(
        client.open(PathRef::new(0x1000, 5), OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL | OpenFlags::TRUNC, FileMode::new_regular(0o644)),
        Err(VfsError::AlreadyExists)
    );
    assert_eq!(client.open_fd_count(), 0);
    let fd = client
        .open(PathRef::new(0x1000, 5), OpenFlags::RDONLY | OpenFlags::EXCL, FileMode::empty())
        .unwrap();
    client.close(fd).unwrap();
    assert_eq!(
        client.open(PathRef::new(0x1200, 8), OpenFlags::RDONLY | OpenFlags::EXCL, FileMode::empty()),
        Err(VfsError::NotFound)
    );
    let fd = client
        .open(PathRef::new(0x1100, 8), OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL, FileMode::new_regular(0o644))
        .unwrap();
    client.close(fd).unwrap();
    assert_eq!(
        client.open(PathRef::new(0x1100, 8), OpenFlags::RDWR | OpenFlags::CREATE | OpenFlags::EXCL, FileMode::new_regular(0o644)),
        Err(VfsError::AlreadyExists)
    );
    assert_eq!(client.open_fd_count(), 0);

    // --- D1 layer: ReadOnly before exists ---
    let pid7 = ProcessId::new(7);
    let sectors = Rc::new(RefCell::new(d1_image(&[(b"file", 1, b"data")])));
    let snapshot = sectors.borrow().clone();
    let shared = Rc::clone(&sectors);
    let mut transport = BlockVfsTransport::new(move |lba, output| {
        let src = shared.borrow();
        let sector = src.get(lba as usize).ok_or(VfsError::IoError)?;
        output.copy_from_slice(sector);
        Ok(())
    })
    .unwrap();
    fn d1_open<F>(
        t: &mut BlockVfsTransport<F>,
        pid: ProcessId,
        flags: OpenFlags,
        path: &[u8],
    ) -> (veridian_vfs_proto::VfsResultCode, VfsHandle)
    where
        F: FnMut(u64, &mut [u8; 512]) -> veridian_vfs_proto::VfsResult<()>,
    {
        let r = t.send_open(&OpenRequest {
            header: VfsMessageHeader::new(VfsOpcode::Open, 1, pid, OpenRequest::payload_size()),
            path: PathRef::new(path.as_ptr() as u64, path.len() as u32),
            flags,
            mode: FileMode::empty(),
            _pad: [0; 2],
        });
        (r.header.result, r.handle)
    }
    for name in [&b"file"[..], &b"newfile"[..]] {
        let (code, handle) = d1_open(&mut transport, pid7, OpenFlags::READ | OpenFlags::CREATE | OpenFlags::EXCL, name);
        assert_eq!(code, VfsError::ReadOnly.to_result_code(), "CREATE|EXCL on D1 must refuse ReadOnly before any exists answer");
        assert_eq!(handle, VfsHandle::INVALID);
    }
    let (code, handle) = d1_open(&mut transport, pid7, OpenFlags::READ | OpenFlags::EXCL, b"file");
    assert!(code.is_ok() && handle.is_valid());
    let close = transport.send_close(&CloseRequest {
        header: VfsMessageHeader::new(VfsOpcode::Close, 43, pid7, CloseRequest::payload_size()),
        handle,
    });
    assert!(close.header.result.is_ok());
    let (code, handle) = d1_open(&mut transport, pid7, OpenFlags::READ | OpenFlags::EXCL, b"newfile");
    assert_eq!(code, VfsError::NotFound.to_result_code());
    assert_eq!(handle, VfsHandle::INVALID);
    assert_eq!(*sectors.borrow(), snapshot);
}

// ---------------------------------------------------------------------
// (4) Caps alignment (Lane 4 linuxboot11)
// ---------------------------------------------------------------------

fn fit_header12(alignment: u32, protected: u64, init_size: u32) -> crate::linux_boot::BzImageHeader {
    let mut header = crate::linux_boot::BzImageHeader::parse(&crate::linux_boot::MOCK_BZIMAGE)
        .expect("mock bzImage must parse");
    header.kernel_alignment = alignment;
    header.protected_mode_size = protected as usize;
    header.init_size = init_size;
    header
}

/// One shared composed bound, both legs: `linux_guest_payload_
/// load_gpas` is defined once (kernel GPA leg then initramfs GPA
/// leg), `validate_linux_payload` (preparation) and
/// `validate_linux_payload_sizes` (build caps) both compose it,
/// and `build.rs` forwards the header its single shared parse
/// produced — no re-parse, no protected-offset arithmetic, and
/// neither file keeps the deleted fixed-window cap constants.
#[test]
fn lane8_wave12_caps_single_shared_bound_pin() {
    let boot = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    assert_eq!(
        boot.matches("pub fn linux_guest_payload_load_gpas(").count(),
        1,
        "exactly one composed bound definition"
    );
    let composed = window(&boot, "pub fn linux_guest_payload_load_gpas(", "/// How the embedded payload");
    let kernel_leg = composed.find("linux_guest_kernel_load_gpa(header)?").expect("kernel leg");
    let init_leg = composed
        .find("linux_guest_initramfs_load_gpa(header, kernel_gpa, initramfs_bytes)?")
        .expect("initramfs leg");
    assert!(kernel_leg < init_leg, "kernel leg must compose before initramfs leg");
    let prep = window(&boot, "pub fn validate_linux_payload(", "pub fn validate_linux_initramfs(");
    assert!(prep.contains("linux_guest_payload_load_gpas(&header, initramfs.len() as u64)?"));
    let caps = window(&boot, "pub fn validate_linux_payload_sizes(", "fn slice_contains(");
    assert!(caps.contains("match linux_guest_payload_load_gpas(header, initramfs_bytes)"));
    for stale in ["LINUX_PAYLOAD_MAX_PROTECTED_BYTES", "LINUX_PAYLOAD_MAX_INITRAMFS_BYTES"] {
        assert!(!boot.contains(stale), "linux_boot.rs must not keep {stale}");
    }
    let build = source_pins::read_anchor("kernel/build.rs");
    assert!(build.contains("#[path = \"src/arch/x86_64/linux_boot.rs\"]"));
    assert!(build.contains("fn validate_bzimage(path: &Path) -> (u64, BzImageHeader)"));
    assert_eq!(
        build.matches("BzImageHeader::parse(").count(),
        1,
        "build.rs must parse the header exactly once and forward it"
    );
    assert!(build.contains("(bytes.len() as u64, header)"));
    assert!(build.contains("validate_linux_payload_sizes(&header, initramfs_size)"));
    assert!(!build.contains("protected_offset"));
    assert!(!build.contains("bz_size -"));
    for stale in ["LINUX_PAYLOAD_MAX_PROTECTED_BYTES", "LINUX_PAYLOAD_MAX_INITRAMFS_BYTES"] {
        assert!(!build.contains(stale), "build.rs must not resurrect {stale}");
    }
}

/// Equivalence sweep with expectations re-derived from the layout
/// arithmetic in this test (not from either production function):
/// kernel GPA = align_up(0x0100_0000, alignment) (base when 0),
/// span = max(protected, init_size), kernel stage fits iff the
/// span ends at or before 128 MiB; initramfs GPA =
/// max(align_up(kernel_end, 1 MiB), 0x0400_0000), fits iff its end
/// is at or before RAM end (empty refuses separately). Both legs
/// must agree with that expectation — covering both former drift
/// directions: relocated kernels shrinking the initramfs window
/// (old caps accepted, prep refused) and >48 MiB protected
/// payloads fitting after their span (old caps refused, prep
/// accepted). Boundary rows sit exactly at and one byte past RAM
/// end, plus the kernel-stage and empty-initramfs refusals.
#[test]
fn lane8_wave12_caps_equivalence_both_directions_pin() {
    use crate::linux_boot::{
        LinuxBootError, LinuxPayloadSelectionError, linux_guest_payload_load_gpas,
        validate_linux_payload_sizes,
    };
    const MIB: u64 = 1024 * 1024;
    const RAM_END: u64 = 128 * MIB;
    // (alignment, protected, init_size, initramfs_bytes)
    let rows: &[(u32, u64, u32, u64)] = &[
        (0x1000, 0x1000, 0x1000, 64 * MIB),          // base window exact fit
        (0x1000, 0x1000, 0x1000, 64 * MIB + 1),      // one past
        (0x0400_0000, 0x1000, 0x0100_0000, 48 * MIB), // relocated exact (127? no: 64+16+48=128)
        (0x0400_0000, 0x1000, 0x0100_0000, 64 * MIB), // OLD-CAPS-ACCEPTED dir: must refuse
        (0x0400_0000, 0x1000, 0x0100_0000, 48 * MIB + 1),
        (0x1000, 60 * MIB, 0, 52 * MIB),             // OLD-CAPS-REFUSED dir: must accept
        (0x1000, 60 * MIB, 0, 52 * MIB + 1),
        (0x0400_0000, 60 * MIB, 0, 4 * MIB),         // relocated 60 MiB span exact window
        (0x0400_0000, 60 * MIB, 0, 4 * MIB + 1),
        (0x0400_0000, 0x1000, 0, 63 * MIB),          // 1 MiB align rounding window
        (0x0400_0000, 0x1000, 0, 63 * MIB + 1),
        (0x1000, 0x1000, 0x0300_1000, 63 * MIB),     // init_size-dominated span
        (0x1000, 112 * MIB, 0, 1),                   // span ends exactly at RAM end; init stage refuses
        (0x1000, 112 * MIB + 1, 0, 1),               // kernel stage refuses one past
        (0x0400_0000, 0x1000, 0x0400_0001, 1),       // kernel stage: span one past RAM end
        (0x0400_0000, 0x1000, 0x0400_0000, 1),       // kernel exact, zero initramfs window
        (0x8000_0000, 0x1000, 0x1000, 1),            // GPA itself past RAM end
        (0, 0x1000, 0x1000, 64 * MIB),               // absent alignment = base GPA
        (0x1000, 0x1000, 0x1000, 0),                 // empty initramfs refuses
        (0x1001, 0x1000, 0x1000, 1),                 // non-power-of-two alignment refuses
    ];
    for &(alignment, protected, init_size, initramfs_bytes) in rows {
        // Independent expectation from layout arithmetic.
        let ctx = format!("align={alignment:#x} prot={protected} init_size={init_size:#x} initramfs={initramfs_bytes}");
        let expected: Result<(), &'static str> = if alignment != 0 && !alignment.is_power_of_two() {
            Err("kernel")
        } else {
            let kernel_gpa = if alignment == 0 {
                0x0100_0000u64
            } else {
                let mask = alignment as u64 - 1;
                (0x0100_0000u64 + mask) & !mask
            };
            let span = core::cmp::max(protected, init_size as u64);
            if kernel_gpa + span > RAM_END {
                Err("kernel")
            } else if initramfs_bytes == 0 {
                Err("empty")
            } else {
                let after = (kernel_gpa + span + (MIB - 1)) & !(MIB - 1);
                let gpa = core::cmp::max(after, 0x0400_0000u64);
                if gpa + initramfs_bytes > RAM_END {
                    Err("initramfs")
                } else {
                    Ok(())
                }
            }
        };
        let header = fit_header12(alignment, protected, init_size);
        let prep = linux_guest_payload_load_gpas(&header, initramfs_bytes);
        let caps = validate_linux_payload_sizes(&header, initramfs_bytes);
        assert_eq!(prep.is_ok(), expected.is_ok(), "prep expectation: {ctx}");
        assert_eq!(caps.is_ok(), expected.is_ok(), "caps expectation: {ctx}");
        assert_eq!(prep.is_ok(), caps.is_ok(), "legs must agree: {ctx}");
        match expected {
            Ok(()) => {}
            Err("kernel") => {
                assert!(matches!(caps, Err(LinuxPayloadSelectionError::OversizeBzImage { .. })), "caps kernel-stage vocabulary: {ctx}");
                let prep_err = prep.unwrap_err();
                assert!(matches!(prep_err, LinuxBootError::InvalidBzImage(_)), "prep kernel-stage vocabulary: {ctx}: {prep_err:?}");
            }
            Err("initramfs") => {
                assert!(matches!(caps, Err(LinuxPayloadSelectionError::OversizeInitramfs { .. })), "caps initramfs-stage vocabulary: {ctx}");
                assert_eq!(
                    prep,
                    Err(LinuxBootError::InvalidLinuxPayload("initramfs load address exceeds guest RAM")),
                    "prep initramfs-stage vocabulary: {ctx}"
                );
            }
            Err("empty") => {
                assert!(matches!(caps, Err(LinuxPayloadSelectionError::OversizeInitramfs { .. })), "caps empty vocabulary: {ctx}");
                assert_eq!(
                    prep,
                    Err(LinuxBootError::InvalidLinuxPayload("initramfs is empty")),
                    "prep empty vocabulary: {ctx}"
                );
            }
            Err(other) => panic!("bad expectation {other}: {ctx}"),
        }
    }
}

/// Exit-101 spot-check re-derived from code (Lane 4 Wave-12
/// disposition): alignment `0x0400_0000` + `init_size`
/// `0x03F0_0000` (63 MiB) places the kernel at 64 MiB, span end
/// 127 MiB, initramfs GPA 127 MiB, leaving exactly a 1 MiB window
/// in the 128 MiB RAM. The caps therefore accept 1 MiB and refuse
/// 1 MiB+1 as `OversizeInitramfs { 1048577, 1048576 }`, which
/// `build.rs` formats into the exact disposition message and
/// surfaces via `fail()` = `cargo:error` + `panic!` (the cargo
/// build-script failure exit). Asserted here at the shared-bound
/// and message-format level; the build itself is not re-run.
#[test]
fn lane8_wave12_caps_exit101_spot_rederive_pin() {
    use crate::linux_boot::{
        LINUX_GUEST_RAM_END, LinuxBootError, LinuxPayloadSelectionError,
        linux_guest_payload_load_gpas, validate_linux_payload_sizes,
    };
    assert_eq!(LINUX_GUEST_RAM_END, 134_217_728);
    let header = fit_header12(0x0400_0000, 0x1000, 0x03F0_0000);
    assert_eq!(
        linux_guest_payload_load_gpas(&header, 1024 * 1024),
        Ok((0x0400_0000, 0x07F0_0000)),
        "127 MiB initramfs GPA leaves exactly 1 MiB"
    );
    validate_linux_payload_sizes(&header, 1024 * 1024).unwrap();
    assert_eq!(
        validate_linux_payload_sizes(&header, 1024 * 1024 + 1),
        Err(LinuxPayloadSelectionError::OversizeInitramfs {
            initramfs_bytes: 1_048_577,
            max_initramfs_bytes: 1_048_576,
        })
    );
    assert_eq!(
        linux_guest_payload_load_gpas(&header, 1024 * 1024 + 1),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs load address exceeds guest RAM"))
    );
    let build = source_pins::read_anchor("kernel/build.rs");
    let msg = window(&build, "LinuxPayloadSelectionError::OversizeInitramfs {", "fn validate_nonempty_file(");
    assert!(msg.contains("exceeding the {}-byte maximum that fits"));
    assert!(msg.contains("initramfs_bytes, max_initramfs_bytes, LINUX_GUEST_RAM_END"));
    let fail = window(&build, "fn fail(message: &str) -> !", "\n}");
    assert!(fail.contains("\"cargo:error={}\""));
    assert!(fail.contains("panic!(\"{}\", message)"));
}

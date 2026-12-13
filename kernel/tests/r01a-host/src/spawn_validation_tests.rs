//! Spawn-time admission validation matrix (Lane 3, Wave 7).
//!
//! Every test pins one DISTINCT [`SpawnError`] per fault class on the
//! production admission path (`crate::spawn`, i.e.
//! `kernel/src/sched/spawn.rs`):
//!
//! | # | fault class | expected error |
//! |---|-------------|----------------|
//! | 1 | zero / non-canonical / kernel-half entry | `InvalidEntryPoint` |
//! | 2 | well-formed but unmapped entry | `EntryPointUnmapped` |
//! | 3 | empty argument block | `EmptyArgBlock` |
//! | 4 | oversized argument block (`MAX_ARG_BLOCK + 1`) | `ArgBlockTooLarge` |
//! | 5 | empty initial capability set | `EmptyCapSet` |
//! | 6 | null-typed or rightless initial capability | `InvalidCap` |
//! | 7 | spawn into a full process table | `TableFull` |
//!
//! Boundary rule: an argument block (or cap set) of exactly the limit is
//! admitted; limit + 1 is rejected. Every rejection test also asserts the
//! table ledger is unchanged afterwards (no leaked slots, no half-built
//! process).

use crate::cap::capability::{CapRights, CapType, Capability};
use crate::spawn::{
    arg_delivery_layout, elf_entry_and_exec_windows, exec_window_for_pte_walk,
    validate_arg_block_len, validate_args,
    validate_caps, validate_entry_and_caps, validate_entry_args_and_caps, validate_entry_mapped,
    walk_levels_unchanged, ExecWindow, SpawnError, SpawnRequest, SpawnTable, ENTRY_PAGE_SIZE,
    MAX_ARG_BLOCK, MAX_EXEC_WINDOWS, MAX_INIT_CAPS, PTE_NO_EXECUTE, PTE_PRESENT, PTE_USER,
};

const TEXT_BASE: u64 = 0x400_000;
const TEXT_LEN: u64 = 0x1000;

fn windows() -> [ExecWindow; 1] {
    [ExecWindow {
        base: TEXT_BASE,
        len: TEXT_LEN,
    }]
}

fn good_cap() -> Capability {
    Capability::new(CapType::Endpoint, CapRights::READ, 0x42)
}

fn request<'a>(
    entry: u64,
    args: &'a [u8],
    caps: &'a [Capability],
    windows: &'a [ExecWindow],
) -> SpawnRequest<'a> {
    SpawnRequest {
        entry,
        args,
        caps,
        exec_windows: windows,
    }
}

fn valid_parts() -> ([u8; 64], [Capability; 1], [ExecWindow; 1]) {
    ([0xA5; 64], [good_cap()], windows())
}

fn counts<const N: usize>(table: &SpawnTable<N>) -> (usize, usize) {
    (table.used(), table.free())
}

/// 1a: zero entry point is malformed, not merely unmapped.
#[test]
fn zero_entry_rejected_as_invalid_entry() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let (args, caps, wins) = valid_parts();
    let err = table
        .spawn(&request(0, &args, &caps, &wins))
        .expect_err("zero entry must be rejected");
    assert_eq!(err, SpawnError::InvalidEntryPoint);
    assert_eq!(counts(&table), before, "rejected spawn leaked table state");
}

/// 1b: kernel-half entry is malformed.
#[test]
fn kernel_half_entry_rejected_as_invalid_entry() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let (args, caps, wins) = valid_parts();
    let err = table
        .spawn(&request(0xFFFF_8000_0000_1000, &args, &caps, &wins))
        .expect_err("kernel-half entry must be rejected");
    assert_eq!(err, SpawnError::InvalidEntryPoint);
    assert_eq!(counts(&table), before, "rejected spawn leaked table state");
}

/// 1c: non-canonical entry (above the user top, below the direct map).
#[test]
fn noncanonical_entry_rejected_as_invalid_entry() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let (args, caps, wins) = valid_parts();
    let err = table
        .spawn(&request(0x0000_C000_0000_0000, &args, &caps, &wins))
        .expect_err("non-canonical entry must be rejected");
    assert_eq!(err, SpawnError::InvalidEntryPoint);
    assert_eq!(counts(&table), before, "rejected spawn leaked table state");
}

/// 2a: well-formed but uncovered entry gets its OWN error, not the
/// malformed-entry error.
#[test]
fn wellformed_but_unmapped_entry_rejected() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let (args, caps, wins) = valid_parts();
    let err = table
        .spawn(&request(0x500_000, &args, &caps, &wins))
        .expect_err("unmapped entry must be rejected");
    assert_eq!(err, SpawnError::EntryPointUnmapped);
    assert_ne!(
        err,
        SpawnError::InvalidEntryPoint,
        "unmapped must stay distinct from malformed"
    );
    assert_eq!(counts(&table), before, "rejected spawn leaked table state");
}

/// 2b: executable windows are half-open — the first byte past the end is
/// already unmapped.
#[test]
fn entry_at_window_end_is_unmapped() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let (args, caps, wins) = valid_parts();
    let err = table
        .spawn(&request(TEXT_BASE + TEXT_LEN, &args, &caps, &wins))
        .expect_err("window-end entry must be rejected");
    assert_eq!(err, SpawnError::EntryPointUnmapped);
    assert_eq!(counts(&table), before, "rejected spawn leaked table state");
    // The last covered byte still admits the spawn.
    let slot = table
        .spawn(&request(TEXT_BASE + TEXT_LEN - 1, &args, &caps, &wins))
        .expect("window-last byte must be mapped");
    assert_eq!(slot, 0);
    assert_eq!(table.used(), 1);
}

/// 3: empty argument block.
#[test]
fn empty_arg_block_rejected() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let (_, caps, wins) = valid_parts();
    let empty: [u8; 0] = [];
    let err = table
        .spawn(&request(TEXT_BASE + 0x10, &empty, &caps, &wins))
        .expect_err("empty argument block must be rejected");
    assert_eq!(err, SpawnError::EmptyArgBlock);
    assert_eq!(counts(&table), before, "rejected spawn leaked table state");
}

/// 4a (boundary): exactly-at-limit argument block is admitted.
#[test]
fn args_exactly_at_limit_admitted() {
    let mut table = SpawnTable::<4>::new();
    let args = vec![0xA5u8; MAX_ARG_BLOCK];
    let (_, caps, wins) = valid_parts();
    let slot = table
        .spawn(&request(TEXT_BASE + 0x10, &args, &caps, &wins))
        .expect("exactly-at-limit args must be admitted");
    assert_eq!(slot, 0);
    assert_eq!((table.used(), table.free()), (1, 3));
}

/// 4b (boundary): limit + 1 is rejected with its own error.
#[test]
fn args_one_over_limit_rejected() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let args = vec![0xA5u8; MAX_ARG_BLOCK + 1];
    let (_, caps, wins) = valid_parts();
    let err = table
        .spawn(&request(TEXT_BASE + 0x10, &args, &caps, &wins))
        .expect_err("oversized argument block must be rejected");
    assert_eq!(err, SpawnError::ArgBlockTooLarge);
    assert_ne!(err, SpawnError::EmptyArgBlock);
    assert_eq!(counts(&table), before, "rejected spawn leaked table state");
}

/// 5: empty initial capability set.
#[test]
fn empty_cap_set_rejected() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let (args, _, wins) = valid_parts();
    let none: [Capability; 0] = [];
    let err = table
        .spawn(&request(TEXT_BASE + 0x10, &args, &none, &wins))
        .expect_err("empty capability set must be rejected");
    assert_eq!(err, SpawnError::EmptyCapSet);
    assert_eq!(counts(&table), before, "rejected spawn leaked table state");
}

/// 6a: null-typed capability in the initial set.
#[test]
fn null_typed_cap_rejected() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let (args, _, wins) = valid_parts();
    let caps = [Capability::null()];
    let err = table
        .spawn(&request(TEXT_BASE + 0x10, &args, &caps, &wins))
        .expect_err("null-typed cap must be rejected");
    assert_eq!(err, SpawnError::InvalidCap);
    assert_eq!(counts(&table), before, "rejected spawn leaked table state");
}

/// 6b: rightless capability in the initial set (a grant that grants
/// nothing is not a valid initial capability).
#[test]
fn rightless_cap_rejected() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let (args, _, wins) = valid_parts();
    let caps = [Capability::new(CapType::Endpoint, CapRights::NONE, 0x42)];
    let err = table
        .spawn(&request(TEXT_BASE + 0x10, &args, &caps, &wins))
        .expect_err("rightless cap must be rejected");
    assert_eq!(err, SpawnError::InvalidCap);
    assert_eq!(counts(&table), before, "rejected spawn leaked table state");
}

/// 6c (boundary): exactly-at-limit cap set is admitted.
#[test]
fn caps_exactly_at_limit_admitted() {
    let mut table = SpawnTable::<4>::new();
    let many = vec![good_cap(); MAX_INIT_CAPS];
    let (args, _, wins) = valid_parts();
    let slot = table
        .spawn(&request(TEXT_BASE + 0x10, &args, &many, &wins))
        .expect("exactly-at-limit cap set must be admitted");
    assert_eq!(slot, 0);
    assert_eq!(table.used(), 1);
}

/// 6d: one capability over the limit is rejected before per-cap checks.
#[test]
fn too_many_caps_rejected() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let many = vec![good_cap(); MAX_INIT_CAPS + 1];
    let (args, _, wins) = valid_parts();
    let err = table
        .spawn(&request(TEXT_BASE + 0x10, &args, &many, &wins))
        .expect_err("oversized capability set must be rejected");
    assert_eq!(err, SpawnError::TooManyCaps);
    assert_ne!(err, SpawnError::EmptyCapSet);
    assert_eq!(counts(&table), before, "rejected spawn leaked table state");
}

/// 7: an otherwise-valid spawn into a full table fails WITHOUT touching
/// the ledger.
#[test]
fn spawn_into_full_table_rejected() {
    let mut table = SpawnTable::<4>::new();
    let (args, caps, wins) = valid_parts();
    for expect_slot in 0..4 {
        let slot = table
            .spawn(&request(TEXT_BASE + 0x10, &args, &caps, &wins))
            .expect("fill spawn must succeed");
        assert_eq!(slot, expect_slot, "slots must be claimed lowest-first");
    }
    assert!(table.is_full());
    assert_eq!((table.used(), table.free()), (4, 0));
    let err = table
        .spawn(&request(TEXT_BASE + 0x20, &args, &caps, &wins))
        .expect_err("spawn into a full table must be rejected");
    assert_eq!(err, SpawnError::TableFull);
    assert_eq!(
        (table.used(), table.free()),
        (4, 0),
        "full-table rejection mutated the ledger"
    );
}

/// Sweep: every fault class on a half-filled table leaves (used, free)
/// bit-identical — no leaked slots, no half-built process.
#[test]
fn every_rejection_leaves_table_unchanged() {
    let mut table = SpawnTable::<4>::new();
    let (args, caps, wins) = valid_parts();
    table
        .spawn(&request(TEXT_BASE + 0x10, &args, &caps, &wins))
        .expect("setup spawn must succeed");
    let before = counts(&table);
    assert_eq!(before, (1, 3));

    let big_args = vec![0xA5u8; MAX_ARG_BLOCK + 1];
    let many_caps = vec![good_cap(); MAX_INIT_CAPS + 1];
    let null_caps = [Capability::null()];
    let empty_args: [u8; 0] = [];
    let empty_caps: [Capability; 0] = [];
    let faults: [(&str, u64, &[u8], &[Capability]); 7] = [
        ("zero-entry", 0, &args, &caps),
        ("unmapped-entry", 0x600_000, &args, &caps),
        ("empty-args", TEXT_BASE + 0x10, &empty_args, &caps),
        ("huge-args", TEXT_BASE + 0x10, &big_args, &caps),
        ("empty-caps", TEXT_BASE + 0x10, &args, &empty_caps),
        ("null-cap", TEXT_BASE + 0x10, &args, &null_caps),
        ("many-caps", TEXT_BASE + 0x10, &args, &many_caps),
    ];
    let mut seen = [false; 7];
    for (i, (name, entry, fargs, fcaps)) in faults.iter().enumerate() {
        let err = table
            .spawn(&request(*entry, fargs, fcaps, &wins))
            .unwrap_err();
        let _ = name;
        seen[i] = !matches!(err, SpawnError::TableFull);
        assert_eq!(
            counts(&table),
            before,
            "fault {name} mutated the table ledger"
        );
    }
    assert!(
        seen.iter().all(|s| *s),
        "every fault must fail validation before capacity is consulted"
    );
}

/// Validation precedes capacity: a malformed request against a FULL table
/// reports the validation error, never `TableFull`.
#[test]
fn validation_precedes_capacity() {
    let mut table = SpawnTable::<2>::new();
    let (args, caps, wins) = valid_parts();
    for _ in 0..2 {
        table
            .spawn(&request(TEXT_BASE + 0x10, &args, &caps, &wins))
            .expect("fill spawn must succeed");
    }
    assert!(table.is_full());
    let err = table
        .spawn(&request(0, &args, &caps, &wins))
        .expect_err("malformed request on a full table must still be validated");
    assert_eq!(err, SpawnError::InvalidEntryPoint);
    assert_ne!(err, SpawnError::TableFull);
    assert_eq!((table.used(), table.free()), (2, 0));
}

/// Slot lifecycle: release returns exactly one slot, double-release and
/// out-of-range release are refused without ledger drift.
#[test]
fn release_frees_slot_for_reuse() {
    let mut table = SpawnTable::<2>::new();
    let (args, caps, wins) = valid_parts();
    table
        .spawn(&request(TEXT_BASE + 0x10, &args, &caps, &wins))
        .expect("fill 0");
    table
        .spawn(&request(TEXT_BASE + 0x20, &args, &caps, &wins))
        .expect("fill 1");
    assert!(table.is_full());
    assert!(table.release(0), "release of a live slot must succeed");
    assert_eq!((table.used(), table.free()), (1, 1));
    assert!(!table.release(0), "double release must be refused");
    assert!(!table.release(9), "out-of-range release must be refused");
    assert_eq!((table.used(), table.free()), (1, 1));
    let slot = table
        .spawn(&request(TEXT_BASE + 0x30, &args, &caps, &wins))
        .expect("spawn after release must succeed");
    assert_eq!(slot, 0, "the freed slot must be reused lowest-first");
    assert_eq!((table.used(), table.free()), (2, 0));
}

/// Contract pins: all eight `reason()` strings are pairwise distinct and
/// share the additive-only `spn-` namespace (no reuse of an existing ABI
/// code, no renumbering surface).
#[test]
fn reason_strings_are_distinct_and_namespaced() {
    let reasons = [
        SpawnError::InvalidEntryPoint.reason(),
        SpawnError::EntryPointUnmapped.reason(),
        SpawnError::EmptyArgBlock.reason(),
        SpawnError::ArgBlockTooLarge.reason(),
        SpawnError::EmptyCapSet.reason(),
        SpawnError::TooManyCaps.reason(),
        SpawnError::InvalidCap.reason(),
        SpawnError::TableFull.reason(),
    ];
    for r in reasons {
        assert!(
            r.starts_with("spn-"),
            "reason {r} must live in the spn- namespace"
        );
    }
    for i in 0..reasons.len() {
        for j in (i + 1)..reasons.len() {
            assert_ne!(
                reasons[i], reasons[j],
                "reason strings must be pairwise distinct"
            );
        }
    }
}

// ---------------------------------------------------------------------
// Lane 3 Wave-9: production-door wiring. The doors
// (`loader::spawn_user_process`, `consumer::spawn_component`) cannot run
// on the host, so these tests exercise the exact pure helpers they call
// (`elf_entry_and_exec_windows`, `validate_entry_mapped`,
// `validate_caps`) in door order over a `SpawnTable` ledger, plus
// source pins proving the calls precede allocation in production code.
// ---------------------------------------------------------------------

const PT_LOAD: u32 = 1;
const PF_X: u32 = 1;
const PF_R: u32 = 4;

/// Build a minimal ELF64 image: 64-byte header + `segs` program headers
/// `(p_type, p_flags, p_vaddr, p_memsz)`, zero-filled payload.
fn make_elf(entry: u64, segs: &[(u32, u32, u64, u64)]) -> Vec<u8> {
    let mut elf = vec![0u8; 64 + 56 * segs.len()];
    elf[0] = 0x7F;
    elf[1] = b'E';
    elf[2] = b'L';
    elf[3] = b'F';
    elf[18..20].copy_from_slice(&0x3Eu16.to_le_bytes());
    elf[24..32].copy_from_slice(&entry.to_le_bytes());
    elf[32..40].copy_from_slice(&64u64.to_le_bytes());
    elf[54..56].copy_from_slice(&56u16.to_le_bytes());
    elf[56..58].copy_from_slice(&(segs.len() as u16).to_le_bytes());
    for (i, (p_type, p_flags, p_vaddr, p_memsz)) in segs.iter().enumerate() {
        let base = 64 + 56 * i;
        elf[base..base + 4].copy_from_slice(&p_type.to_le_bytes());
        elf[base + 4..base + 8].copy_from_slice(&p_flags.to_le_bytes());
        elf[base + 16..base + 24].copy_from_slice(&p_vaddr.to_le_bytes());
        elf[base + 40..base + 48].copy_from_slice(&p_memsz.to_le_bytes());
    }
    elf
}

fn good_elf() -> Vec<u8> {
    make_elf(
        TEXT_BASE + 0x10,
        &[
            (PT_LOAD, PF_X | PF_R, TEXT_BASE, TEXT_LEN),
            (PT_LOAD, 2, TEXT_BASE + 0x2_0000, 0x1000),
        ],
    )
}

/// Door sequence mirror: parse ELF evidence, validate entry, validate
/// caps, then claim a ledger slot. The one-byte args sentinel exists
/// only so the test harness can claim through `SpawnTable::spawn`
/// (which re-runs the full `validate_request`); production doors claim
/// scheduler slots, not `SpawnTable` slots, and pass no arg block.
fn door_spawn<const N: usize>(
    table: &mut SpawnTable<N>,
    elf: &[u8],
    caps: &[Capability],
) -> Result<usize, SpawnError> {
    let (entry, wins, n) = elf_entry_and_exec_windows(elf).ok_or(SpawnError::InvalidEntryPoint)?;
    validate_entry_mapped(entry, &wins[..n])?;
    validate_caps(caps)?;
    table.spawn(&SpawnRequest {
        entry,
        args: &[1u8],
        caps,
        exec_windows: &wins[..n],
    })
}

#[test]
fn elf_parse_yields_entry_and_exec_windows_only() {
    let elf = good_elf();
    let (entry, wins, n) = elf_entry_and_exec_windows(&elf).expect("well-formed ELF must parse");
    assert_eq!(entry, TEXT_BASE + 0x10);
    assert_eq!(n, 1, "only the executable PT_LOAD yields a window");
    assert_eq!(wins[0].base, TEXT_BASE);
    assert_eq!(wins[0].len, TEXT_LEN);
    assert_eq!(validate_entry_mapped(entry, &wins[..n]), Ok(()));
}

#[test]
fn elf_entry_in_nonexec_segment_is_unmapped() {
    let elf = make_elf(
        TEXT_BASE + 0x2_0010,
        &[
            (PT_LOAD, PF_X | PF_R, TEXT_BASE, TEXT_LEN),
            (PT_LOAD, 2, TEXT_BASE + 0x2_0000, 0x1000),
        ],
    );
    let (entry, wins, n) = elf_entry_and_exec_windows(&elf).expect("must parse");
    assert_eq!(
        validate_entry_mapped(entry, &wins[..n]),
        Err(SpawnError::EntryPointUnmapped),
        "entry in a data segment must not be admitted by an exec window elsewhere"
    );
}

#[test]
fn elf_kernel_entry_rejected_as_invalid() {
    let elf = make_elf(
        0xFFFF_8000_0000_1000,
        &[(PT_LOAD, PF_X, 0xFFFF_8000_0000_1000, 0x1000)],
    );
    let (entry, wins, n) = elf_entry_and_exec_windows(&elf).expect("must parse");
    assert_eq!(
        validate_entry_mapped(entry, &wins[..n]),
        Err(SpawnError::InvalidEntryPoint),
        "kernel-half entry is malformed even when a segment covers it"
    );
}

#[test]
fn malformed_elf_fails_closed() {
    assert_eq!(elf_entry_and_exec_windows(&[0u8; 10]), None, "short header");
    let mut bad_magic = good_elf();
    bad_magic[1] = b'X';
    assert_eq!(elf_entry_and_exec_windows(&bad_magic), None, "bad magic");
    let mut truncated = good_elf();
    truncated.truncate(64 + 20);
    assert_eq!(
        elf_entry_and_exec_windows(&truncated),
        None,
        "program-header table out of bounds"
    );
    let mut small_phdr = good_elf();
    small_phdr[54..56].copy_from_slice(&40u16.to_le_bytes());
    assert_eq!(
        elf_entry_and_exec_windows(&small_phdr),
        None,
        "phentsize below one Elf64Phdr"
    );
}

#[test]
fn covering_window_first_when_entry_beyond_window_cap() {
    let mut segs: Vec<(u32, u32, u64, u64)> = Vec::new();
    for i in 0..6u64 {
        segs.push((PT_LOAD, PF_X, 0x400_000 + i * 0x1_0000, 0x1000));
    }
    // Entry lives in the sixth executable segment, past the 4-window cap.
    let elf = make_elf(0x400_000 + 5 * 0x1_0000 + 0x10, &segs);
    let (entry, wins, n) = elf_entry_and_exec_windows(&elf).expect("must parse");
    assert_eq!(n, MAX_EXEC_WINDOWS);
    assert!(
        wins[0].covers(entry),
        "covering window must be consulted first"
    );
    assert_eq!(validate_entry_mapped(entry, &wins[..n]), Ok(()));
    // An entry no segment covers still rejects against the capped set.
    assert_eq!(
        validate_entry_mapped(0x900_000, &wins[..n]),
        Err(SpawnError::EntryPointUnmapped)
    );
}

#[test]
fn validate_entry_and_caps_precedence() {
    let caps = [good_cap()];
    let null_caps = [Capability::null()];
    // Entry faults beat cap faults (checks 1-2 before 4).
    assert_eq!(
        validate_entry_and_caps(0, &null_caps, &windows()),
        Err(SpawnError::InvalidEntryPoint)
    );
    assert_eq!(
        validate_entry_and_caps(0x500_000, &null_caps, &windows()),
        Err(SpawnError::EntryPointUnmapped)
    );
    // Valid entry: cap faults report with their own errors.
    assert_eq!(
        validate_entry_and_caps(TEXT_BASE + 0x10, &null_caps, &windows()),
        Err(SpawnError::InvalidCap)
    );
    let none: [Capability; 0] = [];
    assert_eq!(
        validate_entry_and_caps(TEXT_BASE + 0x10, &none, &windows()),
        Err(SpawnError::EmptyCapSet)
    );
    assert_eq!(
        validate_entry_and_caps(TEXT_BASE + 0x10, &caps, &windows()),
        Ok(())
    );
}

/// Wave-9 door proof, admitted path: a well-formed ELF + valid root cap
/// spawns exactly as before (slot claimed, ledger advances by one).
#[test]
fn door_admitted_path_claims_one_slot() {
    let mut table = SpawnTable::<4>::new();
    let caps = [Capability::new(CapType::CNode, CapRights::ALL, 0x42)];
    let slot = door_spawn(&mut table, &good_elf(), &caps).expect("good ELF must be admitted");
    assert_eq!(slot, 0);
    assert_eq!((table.used(), table.free()), (1, 3));
}

/// Wave-9 door proof, refused entry: validation runs before the ledger
/// claim, so a rejected ELF allocates nothing (ledger bit-identical).
#[test]
fn door_refused_entry_allocates_nothing() {
    let mut table = SpawnTable::<4>::new();
    let caps = [good_cap()];
    let before = counts(&table);
    let kernel_elf = make_elf(
        0xFFFF_8000_0000_1000,
        &[(PT_LOAD, PF_X, 0xFFFF_8000_0000_1000, 0x1000)],
    );
    assert_eq!(
        door_spawn(&mut table, &kernel_elf, &caps),
        Err(SpawnError::InvalidEntryPoint)
    );
    assert_eq!(counts(&table), before);
    // Malformed ELF is refused at parse, likewise allocating nothing.
    assert_eq!(
        door_spawn(&mut table, &[0u8; 8], &caps),
        Err(SpawnError::InvalidEntryPoint)
    );
    assert_eq!(counts(&table), before);
}

/// Wave-9 door proof, refused cap: a null root cap rejects after the
/// entry check but still before any slot claim.
#[test]
fn door_refused_cap_allocates_nothing() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let caps = [Capability::null()];
    assert_eq!(
        door_spawn(&mut table, &good_elf(), &caps),
        Err(SpawnError::InvalidCap)
    );
    assert_eq!(counts(&table), before, "refused cap must leak no slot");
}

/// Source pin: the loader door validates the ELF entry before its first
/// (PML4) allocation, and validates the root cap before thread creation.
#[test]
fn loader_door_validates_before_allocation_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/loader/mod.rs");
    let fn_at = src
        .find("pub fn spawn_user_process")
        .expect("loader door must exist");
    let body = &src[fn_at..];
    let val_at = body
        .find("validate_entry_mapped")
        .expect("loader door must call spawn admission");
    let alloc_at = body
        .find("allocate_with_color(0, cache_color)")
        .expect("loader PML4 allocation must exist");
    assert!(
        val_at < alloc_at,
        "loader admission must precede the PML4 allocation"
    );
    assert!(
        body.contains("validate_caps"),
        "loader door must validate the root cap"
    );
}

/// Source pin: the consumer door validates the ELF entry before its
/// first (VSpace) allocation, and validates the root cap afterwards.
#[test]
fn consumer_door_validates_before_allocation_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/component/consumer.rs");
    let fn_at = src
        .find("fn spawn_component")
        .expect("consumer spawn door must exist");
    let body = &src[fn_at..];
    let val_at = body
        .find("validate_entry_mapped")
        .expect("consumer door must call spawn admission");
    let alloc_at = body
        .find("create_new_vspace")
        .expect("consumer VSpace allocation must exist");
    assert!(
        val_at < alloc_at,
        "consumer admission must precede the VSpace allocation"
    );
    assert!(
        body.contains("validate_caps"),
        "consumer door must validate the root cap"
    );
}

// ---------------------------------------------------------------------
// Lane 3 orch2 Wave-5: SYS_TCB_CREATE cap-only admission. The door
// (`kernel/src/syscall/mod.rs`, SYS_TCB_CREATE arm) cannot run on the
// host, so these tests mirror its exact admission step —
// `validate_caps` over the two capabilities the door actually carries,
// before `create_managed_user_thread` claims a slot — over a
// `SpawnTable` ledger, plus a source pin proving the call precedes
// creation in production code. Door evidence, as found in the arm:
// `tcb_cap` is `lookup_typed_cptr(..., Tcb, WRITE)` (authority over the
// unbound TCB object) and `cspace_root` is `current_cspace_root()`
// (CNode type checked there, rights NOT checked there; the root that
// `create_managed_user_thread` installs on the child). Entry admission
// cannot apply at CREATE (managed threads are created Inactive with no
// entry point; RSI is the user arg0).
// ---------------------------------------------------------------------

/// Mirror of the production root cap: `create_root_cspace` mints
/// `Capability::new(CapType::CNode, CapRights::ALL, root_cnode_id)`.
fn door_root_cap() -> Capability {
    Capability::new(CapType::CNode, CapRights::ALL, 0x42)
}

/// Mirror of the door's TCB authority cap after the WRITE rights leg of
/// `lookup_typed_cptr`.
fn door_tcb_cap() -> Capability {
    Capability::new(CapType::Tcb, CapRights::WRITE, 0x1001)
}

/// TCB_CREATE door sequence mirror: validate the door-carried caps,
/// then claim a ledger slot. The sentinel entry/args exist only so the
/// host ledger can claim through `SpawnTable::spawn` (which re-runs the
/// full `validate_request`); production claims a scheduler slot and
/// has no entry or arg block at this door.
fn tcb_create_door_spawn<const N: usize>(
    table: &mut SpawnTable<N>,
    door_caps: &[Capability],
) -> Result<usize, SpawnError> {
    validate_caps(door_caps)?;
    table.spawn(&SpawnRequest {
        entry: TEXT_BASE + 0x10,
        args: &[1u8],
        caps: door_caps,
        exec_windows: &windows(),
    })
}

/// Admitted path: WRITE TCB authority + ALL-rights CNode root (the only
/// shapes the production lookups and `create_root_cspace` produce)
/// passes cap-only admission and claims exactly one slot.
#[test]
fn tcb_create_door_admitted_path_claims_one_slot() {
    let mut table = SpawnTable::<4>::new();
    let door_caps = [door_tcb_cap(), door_root_cap()];
    let slot =
        tcb_create_door_spawn(&mut table, &door_caps).expect("door-shaped caps must be admitted");
    assert_eq!(slot, 0);
    assert_eq!((table.used(), table.free()), (1, 3));
}

/// Refused root (the new guard): `current_cspace_root` checks only the
/// CNode type, so a rightless CNode root reached the door unchecked
/// before this wiring. The seam refuses it before any slot is claimed.
#[test]
fn tcb_create_door_rightless_root_allocates_nothing() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let rightless_root = Capability::new(CapType::CNode, CapRights::NONE, 0x42);
    let door_caps = [door_tcb_cap(), rightless_root];
    assert_eq!(
        tcb_create_door_spawn(&mut table, &door_caps),
        Err(SpawnError::InvalidCap),
        "rightless CSpace root must be refused at the TCB_CREATE seam"
    );
    assert_eq!(counts(&table), before, "refused root must leak no slot");
}

/// Refused root: a null root cap is refused by the same seam leg
/// (defense in depth behind the CNode type check).
#[test]
fn tcb_create_door_null_root_allocates_nothing() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let door_caps = [door_tcb_cap(), Capability::null()];
    assert_eq!(
        tcb_create_door_spawn(&mut table, &door_caps),
        Err(SpawnError::InvalidCap)
    );
    assert_eq!(counts(&table), before, "null root must leak no slot");
}

/// Refused authority: re-checked at the seam even though
/// `lookup_typed_cptr` already requires WRITE, so the door does not
/// depend on lookup internals for its admission leg.
#[test]
fn tcb_create_door_rightless_tcb_authority_allocates_nothing() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let rightless_tcb = Capability::new(CapType::Tcb, CapRights::NONE, 0x1001);
    let door_caps = [rightless_tcb, door_root_cap()];
    assert_eq!(
        tcb_create_door_spawn(&mut table, &door_caps),
        Err(SpawnError::InvalidCap)
    );
    assert_eq!(
        counts(&table),
        before,
        "refused authority must leak no slot"
    );
}

/// Source pin: the SYS_TCB_CREATE arm validates caps (fail-closed,
/// `u64::MAX` return) before `create_managed_user_thread` allocates
/// the thread slot.
#[test]
fn tcb_create_door_validates_caps_before_creation_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm_at = src
        .find("SYS_TCB_CREATE =>")
        .expect("SYS_TCB_CREATE arm must exist");
    let rest = &src[arm_at..];
    let arm_end = rest
        .find("SYS_PROCESS_EXIT =>")
        .expect("next arm after SYS_TCB_CREATE must remain SYS_PROCESS_EXIT");
    let arm = &rest[..arm_end];
    let val_at = arm
        .find("spawn::validate_caps(")
        .expect("TCB_CREATE door must call spawn cap admission");
    let create_at = arm
        .find("create_managed_user_thread(")
        .expect("TCB_CREATE door must create the managed thread");
    assert!(
        val_at < create_at,
        "cap admission must precede managed-thread creation (allocation)"
    );
    let fail_at = arm[val_at..]
        .find("return u64::MAX")
        .expect("cap refusal must fail closed with u64::MAX");
    assert!(
        arm[..val_at + fail_at].contains("err.reason()"),
        "cap refusal must report the spn- reason"
    );
}

// ---------------------------------------------------------------------
// Lane 3 proc5 + proc6: SYS_TCB_CONFIGURE entry-window admission
// and TOCTOU re-walk. The door (`kernel/src/syscall/mod.rs`,
// SYS_TCB_CONFIGURE arm) cannot run on the host, so these tests
// mirror its exact admission steps — derive the entry page's exec
// window from the walked PTE levels, validate it fail-closed, and
// (proc6) immediately before committing, re-walk and diverge-check
// a second time — over a `SpawnTable` ledger, plus a source pin
// proving the calls precede stack allocation and
// `configure_user_thread_identity` in production code, and that the
// re-walk sits between the allocation and the commit. Door
// evidence, as found in the arm: the target VSpace root is resolved
// before this step (target's own root, or a caller-owned explicit
// root), and `inspect_page` walks it allocation-free under
// `vspace_thread_admission_begin`.
// ---------------------------------------------------------------------

/// Present + user + executable level (the shape every level of a
/// legitimately ELF-mapped entry page carries).
const LVL_USER_EXEC: u64 = PTE_PRESENT | PTE_USER;
/// Present + user + NX level (a data mapping).
const LVL_USER_NX: u64 = PTE_PRESENT | PTE_USER | PTE_NO_EXECUTE;
/// Present + supervisor + executable level (a kernel mapping).
const LVL_SUP_EXEC: u64 = PTE_PRESENT;
/// Absent level.
const LVL_ABSENT: u64 = 0;

/// Accessed/dirty bits the CPU may set with no owner edit; the
/// proc6 divergence check masks them out (every other bit is
/// mapping identity), mirroring the production `AD_MASK`.
const LVL_AD_MASK: u64 = (1 << 5) | (1 << 6);

/// Door sequence mirror (proc6): first walk derives the window and
/// validates exactly as production; then, immediately before the
/// commit-equivalent claim, a fresh re-walk must match the first
/// (accessed/dirty masked) and re-validate. Any divergence refuses
/// with nothing claimed, as production refuses with no identity
/// change. The sentinel args/caps exist only so the host ledger
/// can claim through `SpawnTable::spawn`; production commits thread
/// identity, not a ledger slot.
fn tcb_configure_door_spawn_rewalk<const N: usize>(
    table: &mut SpawnTable<N>,
    entry: u64,
    first_levels: &[u64],
    second_levels: &[u64],
) -> Result<usize, SpawnError> {
    let first_window = exec_window_for_pte_walk(entry, first_levels);
    let mut first_windows = [ExecWindow { base: 0, len: 0 }; 1];
    let first_n = match first_window {
        Some(w) => {
            first_windows[0] = w;
            1
        }
        None => 0,
    };
    validate_entry_mapped(entry, &first_windows[..first_n])?;
    let second_window = exec_window_for_pte_walk(entry, second_levels);
    let unchanged =
        second_window == first_window && walk_levels_unchanged(first_levels, second_levels);
    if !unchanged {
        return Err(SpawnError::EntryPointUnmapped);
    }
    let mut second_windows = [ExecWindow { base: 0, len: 0 }; 1];
    let second_n = match second_window {
        Some(w) => {
            second_windows[0] = w;
            1
        }
        None => 0,
    };
    validate_entry_mapped(entry, &second_windows[..second_n])?;
    table.spawn(&SpawnRequest {
        entry,
        args: &[1u8],
        caps: &[good_cap()],
        exec_windows: &second_windows[..second_n],
    })
}

/// Single-walk door mirror for the pre-proc6 cases: both walks see
/// the same levels (no concurrent owner edit in between).
fn tcb_configure_door_spawn<const N: usize>(
    table: &mut SpawnTable<N>,
    entry: u64,
    levels: &[u64],
) -> Result<usize, SpawnError> {
    tcb_configure_door_spawn_rewalk(table, entry, levels, levels)
}

/// Admitted path: a four-level user+executable walk derives exactly
/// the entry page window and claims exactly one slot.
#[test]
fn tcb_configure_door_admitted_walk_claims_one_slot() {
    let entry = TEXT_BASE + 0x10;
    let levels = [LVL_USER_EXEC; 4];
    let window = exec_window_for_pte_walk(entry, &levels).expect("user+exec walk must admit");
    assert_eq!(window.base, TEXT_BASE);
    assert_eq!(window.len, ENTRY_PAGE_SIZE);
    let mut table = SpawnTable::<4>::new();
    let slot = tcb_configure_door_spawn(&mut table, entry, &levels)
        .expect("door-shaped admitted walk must claim a slot");
    assert_eq!(slot, 0);
    assert_eq!((table.used(), table.free()), (1, 3));
}

/// Admitted path: a huge-page leaf (two walked levels, leaf at PDPTE)
/// still admits via its entry-page sub-window.
#[test]
fn tcb_configure_door_huge_leaf_walk_admitted() {
    let entry = TEXT_BASE + 0x10;
    let levels = [LVL_USER_EXEC; 2];
    let window = exec_window_for_pte_walk(entry, &levels).expect("huge leaf must admit");
    assert!(
        window.covers(entry),
        "entry-page window must cover the entry"
    );
    let mut table = SpawnTable::<4>::new();
    assert_eq!(tcb_configure_door_spawn(&mut table, entry, &levels), Ok(0));
}

/// Refused: an NX leaf is a data page, not an entry window — refused
/// before any slot is claimed.
#[test]
fn tcb_configure_door_nx_leaf_allocates_nothing() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let levels = [LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_NX];
    assert_eq!(
        tcb_configure_door_spawn(&mut table, TEXT_BASE + 0x10, &levels),
        Err(SpawnError::EntryPointUnmapped)
    );
    assert_eq!(counts(&table), before);
}

/// Refused: an absent leaf (entry page not mapped in the target
/// VSpace) — including the truncated-walk shape where only the
/// present parents were collected.
#[test]
fn tcb_configure_door_absent_leaf_allocates_nothing() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let absent_leaf = [LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_EXEC, LVL_ABSENT];
    assert_eq!(
        tcb_configure_door_spawn(&mut table, TEXT_BASE + 0x10, &absent_leaf),
        Err(SpawnError::EntryPointUnmapped),
        "absent leaf must refuse, not admit on its parents"
    );
    let parents_only = [LVL_USER_EXEC, LVL_ABSENT];
    assert_eq!(
        tcb_configure_door_spawn(&mut table, TEXT_BASE + 0x10, &parents_only),
        Err(SpawnError::EntryPointUnmapped)
    );
    let no_walk: [u64; 0] = [];
    assert_eq!(
        tcb_configure_door_spawn(&mut table, TEXT_BASE + 0x10, &no_walk),
        Err(SpawnError::EntryPointUnmapped)
    );
    assert_eq!(counts(&table), before);
}

/// Refused: effective permissions are per-level — a supervisor or NX
/// intermediate level refuses exactly like a supervisor/NX leaf.
#[test]
fn tcb_configure_door_supervisor_or_nx_intermediate_allocates_nothing() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    for levels in [
        [LVL_SUP_EXEC, LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_EXEC],
        [LVL_USER_EXEC, LVL_SUP_EXEC, LVL_USER_EXEC, LVL_USER_EXEC],
        [LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_NX, LVL_USER_EXEC],
        [LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_EXEC, LVL_SUP_EXEC],
    ] {
        assert_eq!(
            tcb_configure_door_spawn(&mut table, TEXT_BASE + 0x10, &levels),
            Err(SpawnError::EntryPointUnmapped),
            "non-user or NX level {levels:?} must refuse"
        );
    }
    assert_eq!(counts(&table), before);
}

/// Refused: a malformed entry keeps its distinct error even over a
/// good walk (shape is checked before coverage, as at every door).
#[test]
fn tcb_configure_door_malformed_entry_allocates_nothing() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let levels = [LVL_USER_EXEC; 4];
    for entry in [0, 0xFFFF_8000_0000_1000, 0x0000_C000_0000_0000] {
        assert_eq!(
            tcb_configure_door_spawn(&mut table, entry, &levels),
            Err(SpawnError::InvalidEntryPoint),
            "malformed entry {entry:#x} must report InvalidEntryPoint"
        );
    }
    assert_eq!(counts(&table), before);
}

/// Refused (proc6 mutation): the first walk admitted, but the
/// re-walk's leaf went NX between provisioning and commit —
/// refuse with nothing claimed, as production refuses with zero
/// identity change.
#[test]
fn tcb_configure_door_rewalk_nx_mutation_allocates_nothing() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let first = [LVL_USER_EXEC; 4];
    let second = [LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_NX];
    assert_eq!(
        tcb_configure_door_spawn_rewalk(&mut table, TEXT_BASE + 0x10, &first, &second),
        Err(SpawnError::EntryPointUnmapped)
    );
    assert_eq!(counts(&table), before);
}

/// Refused (proc6 mutation): the entry page was unmapped between
/// the first walk and the re-walk.
#[test]
fn tcb_configure_door_rewalk_unmapped_mutation_allocates_nothing() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let first = [LVL_USER_EXEC; 4];
    let second = [LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_EXEC, LVL_ABSENT];
    assert_eq!(
        tcb_configure_door_spawn_rewalk(&mut table, TEXT_BASE + 0x10, &first, &second),
        Err(SpawnError::EntryPointUnmapped)
    );
    assert_eq!(counts(&table), before);
}

/// Refused (proc6 mutation): the entry page was remapped to a
/// different frame with identical flags. Re-validation alone would
/// pass (the premise assert proves it), so only the divergence
/// check refuses — with nothing claimed.
#[test]
fn tcb_configure_door_rewalk_remap_mutation_allocates_nothing() {
    let entry = TEXT_BASE + 0x10;
    let first = [LVL_USER_EXEC; 4];
    let second = [
        LVL_USER_EXEC,
        LVL_USER_EXEC,
        LVL_USER_EXEC,
        LVL_USER_EXEC | 0x0020_0000,
    ];
    assert_eq!(
        exec_window_for_pte_walk(entry, &second),
        exec_window_for_pte_walk(entry, &first),
        "premise: remapped walk re-validates cleanly on its own"
    );
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    assert_eq!(
        tcb_configure_door_spawn_rewalk(&mut table, entry, &first, &second),
        Err(SpawnError::EntryPointUnmapped)
    );
    assert_eq!(counts(&table), before);
}

/// Admitted (proc6 precision): accessed/dirty bits set by the CPU
/// between the walks are not an owner edit — the masked divergence
/// check still admits and claims exactly one slot.
#[test]
fn tcb_configure_door_rewalk_ad_bits_only_admitted() {
    let mut table = SpawnTable::<4>::new();
    let first = [LVL_USER_EXEC; 4];
    let second = [LVL_USER_EXEC | LVL_AD_MASK; 4];
    assert_eq!(
        tcb_configure_door_spawn_rewalk(&mut table, TEXT_BASE + 0x10, &first, &second),
        Ok(0)
    );
    assert_eq!((table.used(), table.free()), (1, 3));
}

/// Source pin: the SYS_TCB_CONFIGURE arm walks the resolved target
/// VSpace under the teardown admission guard and validates the entry
/// window (fail-closed, `u64::MAX`) before the auto-provisioned-stack
/// allocation and before `configure_user_thread_identity` commits.
/// Proc6 shape: after that allocation, immediately before the
/// commit, the arm re-walks under a fresh admission guard and
/// re-validates; a re-walk refusal releases any provisioned stack
/// before returning `u64::MAX`, so no identity commits on divergence.
#[test]
fn tcb_configure_door_validates_entry_before_alloc_and_commit_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm_at = src
        .find("SYS_TCB_CONFIGURE =>")
        .expect("SYS_TCB_CONFIGURE arm must exist");
    let rest = &src[arm_at..];
    let arm_end = rest
        .find("SYS_TCB_START =>")
        .expect("next arm after SYS_TCB_CONFIGURE must remain SYS_TCB_START");
    let arm = &rest[..arm_end];
    let begins: Vec<usize> = arm
        .match_indices("vspace_thread_admission_begin(vspace_root)")
        .map(|(i, _)| i)
        .collect();
    let walks: Vec<usize> = arm
        .match_indices("inspect_page(VirtAddr::new(entry_point))")
        .map(|(i, _)| i)
        .collect();
    let ends: Vec<usize> = arm
        .match_indices("vspace_thread_admission_end(vspace_root)")
        .map(|(i, _)| i)
        .collect();
    assert!(
        begins.len() >= 2 && walks.len() >= 2 && ends.len() >= 2,
        "CONFIGURE door must walk twice, each time under a fresh admission guard (proc6 re-walk)"
    );
    assert!(
        begins[0] < walks[0] && walks[0] < ends[0],
        "the first walk must sit inside its admission guard"
    );
    let vals: Vec<usize> = arm
        .match_indices("spawn::validate_entry_mapped(")
        .map(|(i, _)| i)
        .collect();
    assert!(
        vals.len() >= 2,
        "CONFIGURE door must validate the first walk and re-validate the re-walk"
    );
    let alloc_at = arm
        .find("provision_stack_frame(vspace_root, stack_va)")
        .expect("CONFIGURE auto-provisioned stack allocation must exist");
    let commit_at = arm
        .find("configure_user_thread_identity_checked(")
        .expect("CONFIGURE identity commit must exist");
    assert!(
        vals[0] < alloc_at,
        "entry admission must precede any stack allocation (allocation-free refusal)"
    );
    assert!(
        vals[0] < commit_at,
        "entry admission must precede the identity commit"
    );
    assert!(
        alloc_at < begins[1]
            && begins[1] < walks[1]
            && walks[1] < ends[1]
            && ends[1] < vals[1]
            && vals[1] < commit_at,
        "proc6 re-walk must sit after the allocation and immediately before the identity commit"
    );
    let fail_at = arm[vals[0]..]
        .find("return u64::MAX")
        .expect("entry refusal must fail closed with u64::MAX");
    assert!(
        arm[..vals[0] + fail_at].contains("err.reason()"),
        "entry refusal must report the spn- reason"
    );
    let seg = &arm[vals[1]..commit_at];
    let rel_at = seg
        .find("release_provisioned_user_stack(vspace_root, phys, va)")
        .expect("re-walk refusal must release any provisioned stack");
    let ret_at = seg
        .find("return u64::MAX")
        .expect("re-walk refusal must fail closed with u64::MAX");
    assert!(
        rel_at < ret_at,
        "provisioned stack must be released before the re-walk refusal returns"
    );
    assert!(
        seg[..ret_at].contains("err.reason()"),
        "re-walk refusal must report the spn- reason"
    );
}

// ---------------------------------------------------------------------
// Lane 3 proc7: funnel-level re-walk inside
// `configure_user_thread_identity_inner` (kernel/src/sched/
// scheduler.rs). The funnel re-walks under its own admission guard
// and the target THREAD lock, immediately before the first commit
// assignment: the fresh window must re-pass spawn admission and,
// for the checked door entry, the fresh levels must match the
// door's first-walk baseline (accessed/dirty masked). The plain
// entry validates the fresh walk standalone. Production mirrors
// below call the real `walk_levels_unchanged` /
// `exec_window_for_pte_walk` / `validate_entry_mapped` helpers and
// claim a ledger slot only when the funnel would commit, so a
// refusal asserts zero state change exactly as production refuses
// with zero identity change.
// ---------------------------------------------------------------------

/// Funnel mirror (proc7): `baseline = Some(first-walk levels)` is
/// the checked door entry; `None` is the plain identity entry,
/// which still requires the fresh walk to validate standalone.
fn tcb_configure_funnel_spawn<const N: usize>(
    table: &mut SpawnTable<N>,
    entry: u64,
    baseline: Option<&[u64]>,
    fresh_levels: &[u64],
) -> Result<usize, SpawnError> {
    let fresh_window = exec_window_for_pte_walk(entry, fresh_levels);
    let mut fresh_windows = [ExecWindow { base: 0, len: 0 }; 1];
    let fresh_n = match fresh_window {
        Some(w) => {
            fresh_windows[0] = w;
            1
        }
        None => 0,
    };
    let validation = validate_entry_mapped(entry, &fresh_windows[..fresh_n]);
    let unchanged = match baseline {
        None => true,
        Some(expected) => walk_levels_unchanged(expected, fresh_levels),
    };
    if validation.is_err() || !unchanged {
        return Err(match validation {
            Err(err) => err,
            Ok(()) => SpawnError::EntryPointUnmapped,
        });
    }
    table.spawn(&SpawnRequest {
        entry,
        args: &[1u8],
        caps: &[good_cap()],
        exec_windows: &fresh_windows[..fresh_n],
    })
}

/// Refused (proc7 mutation): the entry page was remapped to a
/// different frame after the door's re-walk passed — only the
/// funnel divergence check refuses. The premise assert proves
/// re-validation alone would pass, so the refusal comes from the
/// baseline comparison, with nothing claimed.
#[test]
fn tcb_configure_funnel_rewalk_remap_mutation_allocates_nothing() {
    let entry = TEXT_BASE + 0x10;
    let baseline = [LVL_USER_EXEC; 4];
    let fresh = [
        LVL_USER_EXEC,
        LVL_USER_EXEC,
        LVL_USER_EXEC,
        LVL_USER_EXEC | 0x0020_0000,
    ];
    assert_eq!(
        exec_window_for_pte_walk(entry, &fresh),
        exec_window_for_pte_walk(entry, &baseline),
        "premise: remapped walk re-validates cleanly on its own"
    );
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    assert_eq!(
        tcb_configure_funnel_spawn(&mut table, entry, Some(&baseline), &fresh),
        Err(SpawnError::EntryPointUnmapped)
    );
    assert_eq!(counts(&table), before);
}

/// Refused (proc7 mutation): the entry page was unmapped (or went
/// NX) after the door's re-walk passed. Both classes refuse at the
/// funnel with nothing claimed; unmapped keeps the
/// EntryPointUnmapped class.
#[test]
fn tcb_configure_funnel_rewalk_unmapped_or_nx_mutation_allocates_nothing() {
    let entry = TEXT_BASE + 0x10;
    let baseline = [LVL_USER_EXEC; 4];
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let cases: &[&[u64]] = &[
        &[LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_EXEC, LVL_ABSENT],
        &[LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_NX],
        &[LVL_ABSENT],
    ];
    for fresh in cases.iter().copied() {
        assert_eq!(
            tcb_configure_funnel_spawn(&mut table, entry, Some(&baseline), &fresh),
            Err(SpawnError::EntryPointUnmapped),
            "diverged fresh walk {fresh:?} must refuse at the funnel"
        );
    }
    assert_eq!(counts(&table), before);
}

/// Admitted (proc7 precision): accessed/dirty bits set by the CPU
/// between the door walks and the funnel walk are not an owner
/// edit — the masked divergence check admits and claims one slot.
#[test]
fn tcb_configure_funnel_rewalk_ad_bits_only_admitted() {
    let entry = TEXT_BASE + 0x10;
    let baseline = [LVL_USER_EXEC; 4];
    let fresh = [LVL_USER_EXEC | LVL_AD_MASK; 4];
    assert!(walk_levels_unchanged(&baseline, &fresh));
    let mut table = SpawnTable::<4>::new();
    assert_eq!(
        tcb_configure_funnel_spawn(&mut table, entry, Some(&baseline), &fresh),
        Ok(0)
    );
    assert_eq!((table.used(), table.free()), (1, 3));
}

/// Standalone funnel (plain identity entry, no baseline): a fresh
/// user+executable walk admits; an NX or absent walk refuses with
/// its validation class and nothing claimed — direct funnel
/// callers are admission-checked at commit time.
#[test]
fn tcb_configure_funnel_standalone_validates_fresh_walk() {
    let entry = TEXT_BASE + 0x10;
    let good = [LVL_USER_EXEC; 4];
    let mut table = SpawnTable::<4>::new();
    assert_eq!(
        tcb_configure_funnel_spawn(&mut table, entry, None, &good),
        Ok(0)
    );
    let before = counts(&table);
    for fresh in [
        [LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_NX],
        [LVL_USER_EXEC, LVL_USER_EXEC, LVL_USER_EXEC, LVL_ABSENT],
    ] {
        assert_eq!(
            tcb_configure_funnel_spawn(&mut table, entry, None, &fresh),
            Err(SpawnError::EntryPointUnmapped)
        );
    }
    assert_eq!(counts(&table), before);
    // Malformed entry keeps its distinct class at the funnel.
    assert_eq!(
        tcb_configure_funnel_spawn(&mut table, 0, None, &good),
        Err(SpawnError::InvalidEntryPoint)
    );
    assert_eq!(counts(&table), before);
}

/// Source pin (proc7 + proc9): the funnel inner re-walks the
/// entry under its own admission guard, the edit lock (taken
/// before the THREAD lock), and the THREAD lock, immediately
/// before the first commit assignment; the refusal segment
/// returns the SpawnError reason class touching no identity
/// field, and the single admission end runs after the edit
/// closure (all paths balanced). The CONFIGURE arm passes its
/// first-walk levels as the checked baseline.
#[test]
fn tcb_configure_funnel_rewalk_before_commit_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let inner_at = src
        .find("fn configure_user_thread_identity_inner(")
        .expect("funnel inner must exist");
    let rest = &src[inner_at..];
    let inner_end = rest
        .find("/// Start thread execution.")
        .expect("funnel inner must precede start_thread docs");
    let inner = &rest[..inner_end];
    let begin_at = inner
        .find("vspace_thread_admission_begin(vspace)")
        .expect("funnel admission begin must exist");
    let inspect_at = inner
        .find("inspect_page(VirtAddr::new(entry))")
        .expect("funnel re-walk inspect_page must exist");
    assert!(
        begin_at < inspect_at,
        "funnel re-walk must sit under the funnel's own admission guard"
    );
    let edit_at = inner
        .find("with_page_table_edit_locked")
        .expect("funnel must take the edit lock (proc9)");
    let thread_lock_at = inner
        .find("THREADS[thread_idx].lock()")
        .expect("funnel THREAD lock must exist");
    assert!(
        begin_at < edit_at && edit_at < thread_lock_at && thread_lock_at < inspect_at,
        "funnel order must be admission, then edit, then THREAD, then inspect (proc9)"
    );
    let mutations = [
        "entry_slot.switch_ctx =",
        "entry_slot.tcb.context =",
        "entry_slot.tcb.vspace_root =",
        "entry_slot.tcb.state = ThreadState::Inactive;",
    ];
    let first_mutation = mutations
        .iter()
        .map(|m| {
            inner
                .find(m)
                .unwrap_or_else(|| panic!("funnel commit assignment {m} must exist"))
        })
        .min()
        .expect("at least one commit assignment");
    assert!(
        inspect_at < first_mutation,
        "funnel re-walk must precede every identity commit assignment"
    );
    let refusal = &inner[inspect_at..first_mutation];
    assert!(
        refusal.contains("walk_levels_unchanged"),
        "funnel divergence check must compare against the baseline"
    );
    assert!(
        refusal.contains("SpawnError::EntryPointUnmapped.reason()"),
        "funnel divergence must refuse EntryPointUnmapped-class"
    );
    assert!(
        refusal.contains("err.reason()"),
        "funnel validation refusal must report the SpawnError reason"
    );
    assert!(
        refusal.contains("return Err(reason)"),
        "funnel refusal must return the SpawnError reason from the edit closure"
    );
    assert!(
        !refusal.contains("vspace_thread_admission_end(vspace)"),
        "admission end must run after the edit guard drops, never inside the closure"
    );
    let end_at = inner
        .find("vspace_thread_admission_end(vspace)")
        .expect("funnel admission end must exist");
    assert_eq!(
        inner.matches("vspace_thread_admission_end(vspace)").count(),
        1,
        "every funnel path must balance admission at the single post-closure end"
    );
    assert!(
        edit_at < end_at,
        "admission end must follow the edit-lock section (no edit-to-admission nesting)"
    );
    let trace_at = inner
        .find("r01e_trace_tcb")
        .expect("funnel success trace must exist");
    assert!(
        end_at < trace_at,
        "success tracing must run after admission end, outside the edit lock"
    );
    assert!(
        !refusal.contains("entry_slot.switch_ctx")
            && !refusal.contains("entry_slot.tcb.context")
            && !refusal.contains("entry_slot.tcb.vspace_root")
            && !refusal.contains("entry_slot.tcb.state ="),
        "funnel refusal segment must touch no identity field"
    );

    let arm_src = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm_at = arm_src
        .find("SYS_TCB_CONFIGURE =>")
        .expect("SYS_TCB_CONFIGURE arm must exist");
    let arm_rest = &arm_src[arm_at..];
    let arm_end = arm_rest
        .find("SYS_TCB_START =>")
        .expect("next arm after SYS_TCB_CONFIGURE must remain SYS_TCB_START");
    let arm = &arm_rest[..arm_end];
    let call_at = arm
        .find("scheduler::configure_user_thread_identity_checked(")
        .expect("CONFIGURE arm must call the checked funnel entry");
    let call_window = &arm[call_at..(call_at + 400).min(arm.len())];
    assert!(
        call_window.contains("&walk_levels[..walk_level_count]"),
        "CONFIGURE arm must pass the first walk's levels as the funnel baseline"
    );
}

// ---------------------------------------------------------------------
// Lane 3 proc9: edit-before-THREAD closure (sec7 fix (a)). The
// funnel takes the edit lock BEFORE the target THREAD lock and
// holds it across inspect+commit (order: admission, edit,
// THREAD), so no funnel edit can land between the re-walk and
// the first commit assignment. The accessor lives in mm::vmm
// (pub(crate) closure); map/unmap keep their direct takes
// unchanged. See the proc9 note in kernel/src/sched/spawn.rs.
// ---------------------------------------------------------------------

/// Source pin (proc9): the accessor exists, the funnels keep
/// their two direct takes, the sweep edge the order matches is
/// intact, and the funnel orders admission -> edit -> THREAD ->
/// inspect -> commit with admission end after the edit section.
#[test]
fn tcb_configure_edit_before_thread_closes_funnel_window_pin() {
    let spawn = crate::source_pins::read_anchor("kernel/src/sched/spawn.rs");
    let spawn_norm: String = spawn.split_whitespace().collect::<Vec<_>>().join(" ");
    for needle in [
        "closes the funnel inspect-to-commit window by holding the",
        "BEFORE the target THREAD lock (order: admission, then",
        "edit, then THREAD; sec7 fix (a))",
        "closed for the funnel-editor class",
        "refuses fail-closed with zero",
        "identity change, so no bad commit can result",
    ] {
        assert!(spawn_norm.contains(needle), "proc9 doc must state: {needle}");
    }

    let vmm = crate::source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let vmm_norm: String = vmm.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        vmm_norm.contains("static PAGE_TABLE_EDIT_LOCK: Mutex<()> = Mutex::new(());"),
        "the page-table edit lock must remain the private vmm static"
    );
    assert!(
        vmm_norm.contains("pub(crate) fn with_page_table_edit_locked"),
        "proc9 must land the pub(crate) edit-lock accessor"
    );
    assert_eq!(
        vmm_norm.matches("PAGE_TABLE_EDIT_LOCK.lock()").count(),
        3,
        "exactly three edit-lock takes may exist (accessor, map_page, unmap_page)"
    );
    let accessor_at = vmm_norm
        .find("pub(crate) fn with_page_table_edit_locked")
        .expect("accessor definition");
    let map_sig = vmm_norm
        .find("pub fn map_page(&mut self")
        .expect("map_page funnel signature");
    let unmap_sig = vmm_norm
        .find("pub fn unmap_page(&mut self")
        .expect("unmap_page funnel signature");
    let locks: Vec<usize> = vmm_norm
        .match_indices("PAGE_TABLE_EDIT_LOCK.lock()")
        .map(|(i, _)| i)
        .collect();
    let flushes: Vec<usize> = vmm_norm
        .match_indices("flush_vspace_invalidations_batched(")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(flushes.len(), 2, "exactly two production shootdown call sites");
    assert!(
        accessor_at < map_sig && locks[0] < map_sig,
        "the accessor take must sit beside the static, before both funnels"
    );
    assert!(
        map_sig < locks[1] && locks[1] < flushes[0] && flushes[0] < unmap_sig,
        "map_page must still take the edit lock before its shootdown"
    );
    assert!(
        unmap_sig < locks[2] && locks[2] < flushes[1],
        "unmap_page must still take the edit lock before its shootdown"
    );

    let tlb = crate::source_pins::read_anchor("kernel/src/mm/tlb.rs");
    let drop_at = tlb
        .find("drop(_serial);")
        .expect("flush success path must drop the TLB coordinator before the sweep");
    let sweep_at = tlb
        .find("mark_inactive_threads_stale(pml4);")
        .expect("flush success path must call the stale sweep");
    assert!(
        drop_at < sweep_at,
        "coordinator must drop before the THREADS stale sweep (edit-to-THREADS edge)"
    );
    assert!(
        tlb.contains("THREADS[idx].lock()"),
        "the stale sweep must lock THREADS under the caller-held edit lock"
    );

    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let inner_at = src
        .find("fn configure_user_thread_identity_inner(")
        .expect("funnel inner must exist");
    let rest = &src[inner_at..];
    let inner_end = rest
        .find("/// Start thread execution.")
        .expect("funnel inner must precede start_thread docs");
    let inner = &rest[..inner_end];
    let begin_at = inner
        .find("vspace_thread_admission_begin(vspace)")
        .expect("funnel admission begin must exist");
    let edit_at = inner
        .find("with_page_table_edit_locked")
        .expect("funnel must take the edit lock via the accessor (proc9)");
    let thread_lock_at = inner
        .find("THREADS[thread_idx].lock()")
        .expect("funnel THREAD lock must exist");
    let inspect_at = inner
        .find("inspect_page(VirtAddr::new(entry))")
        .expect("funnel re-walk inspect_page must exist");
    assert!(
        begin_at < edit_at && edit_at < thread_lock_at && thread_lock_at < inspect_at,
        "funnel order must be admission, then edit, then THREAD, then inspect"
    );
    assert!(
        !inner.contains("PAGE_TABLE_EDIT_LOCK"),
        "the funnel must go through the accessor, never the private static"
    );
    assert_eq!(
        inner.matches("vspace_thread_admission_end(vspace)").count(),
        1,
        "admission must balance once, after the edit closure, on every path"
    );
}

// ---------------------------------------------------------------------
// Lane 3 proc10: spawn arg-block door-form plumbing. Check 3 was
// validate_request-only (no door carried argv bytes). The door-form
// legs (`validate_arg_block_len` — the pre-copy length gate a
// pointer/length door runs first — `validate_args`, and
// `validate_entry_args_and_caps` — checks 1,2,3,4 in precedence,
// now also backing `validate_request`) land here with the full
// admission matrix: empty refused fail-closed, oversized refused
// typed, exactly-at-cap accepted, precedence entry > args > caps,
// and zero ledger change on refusal. Lane 3 proc11 lands real
// carriage as a SYS_TCB_CONFIGURE extension (R9/R12; zero pair =
// no args, exact pre-extension behavior): the final pin flips to
// carriage-present — the CONFIGURE arm runs len gate -> copy-in ->
// full door-form before allocation/commit and stores the block in
// the TCB, while the boot doors and SYS_TCB_CREATE still fabricate
// no block.
// ---------------------------------------------------------------------

/// Length leg boundaries: 0 refuses EmptyArgBlock, 1 and exactly
/// MAX_ARG_BLOCK admit, MAX_ARG_BLOCK + 1 refuses ArgBlockTooLarge —
/// each class distinct, as the slice leg.
#[test]
fn door_form_arg_len_leg_boundaries() {
    assert_eq!(validate_arg_block_len(0), Err(SpawnError::EmptyArgBlock));
    assert_eq!(validate_arg_block_len(1), Ok(()));
    assert_eq!(validate_arg_block_len(MAX_ARG_BLOCK), Ok(()));
    let err =
        validate_arg_block_len(MAX_ARG_BLOCK + 1).expect_err("over-limit length must refuse");
    assert_eq!(err, SpawnError::ArgBlockTooLarge);
    assert_ne!(err, SpawnError::EmptyArgBlock);
}

/// Slice leg boundaries mirror the length leg exactly (the slice leg
/// is the length leg over `args.len()`).
#[test]
fn door_form_args_leg_boundaries() {
    let empty: [u8; 0] = [];
    assert_eq!(validate_args(&empty), Err(SpawnError::EmptyArgBlock));
    assert_eq!(validate_args(&[0xA5]), Ok(()));
    assert_eq!(validate_args(&vec![0xA5u8; MAX_ARG_BLOCK]), Ok(()));
    assert_eq!(
        validate_args(&vec![0xA5u8; MAX_ARG_BLOCK + 1]),
        Err(SpawnError::ArgBlockTooLarge)
    );
}

/// Full door-form precedence: entry faults beat arg faults, arg
/// faults beat cap faults, and the all-valid request admits.
#[test]
fn door_form_full_admission_precedence() {
    let caps = [good_cap()];
    let null_caps = [Capability::null()];
    let empty: [u8; 0] = [];
    let good_args = [0xA5u8; 8];
    let big_args = vec![0xA5u8; MAX_ARG_BLOCK + 1];
    // Entry faults beat arg faults (checks 1-2 before 3).
    assert_eq!(
        validate_entry_args_and_caps(0, &empty, &null_caps, &windows()),
        Err(SpawnError::InvalidEntryPoint)
    );
    assert_eq!(
        validate_entry_args_and_caps(0x500_000, &empty, &null_caps, &windows()),
        Err(SpawnError::EntryPointUnmapped)
    );
    // Arg faults beat cap faults (check 3 before 4), each typed.
    assert_eq!(
        validate_entry_args_and_caps(TEXT_BASE + 0x10, &empty, &null_caps, &windows()),
        Err(SpawnError::EmptyArgBlock)
    );
    assert_eq!(
        validate_entry_args_and_caps(TEXT_BASE + 0x10, &big_args, &null_caps, &windows()),
        Err(SpawnError::ArgBlockTooLarge)
    );
    // Valid entry + args: cap faults report with their own errors.
    assert_eq!(
        validate_entry_args_and_caps(TEXT_BASE + 0x10, &good_args, &null_caps, &windows()),
        Err(SpawnError::InvalidCap)
    );
    assert_eq!(
        validate_entry_args_and_caps(TEXT_BASE + 0x10, &good_args, &caps, &windows()),
        Ok(())
    );
}

/// Door mirror carrying REAL arg bytes: full door-form validation
/// (with the caller's actual block, no sentinel) runs before the
/// ledger claim, mirroring the production discipline a future
/// ABI door must follow. Refusals allocate nothing; exactly-at-cap
/// admits and claims exactly one slot.
fn door_args_spawn<const N: usize>(
    table: &mut SpawnTable<N>,
    entry: u64,
    args: &[u8],
    caps: &[Capability],
    wins: &[ExecWindow],
) -> Result<usize, SpawnError> {
    validate_entry_args_and_caps(entry, args, caps, wins)?;
    table.spawn(&SpawnRequest {
        entry,
        args,
        caps,
        exec_windows: wins,
    })
}

#[test]
fn door_form_empty_args_allocates_nothing() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let caps = [good_cap()];
    let empty: [u8; 0] = [];
    assert_eq!(
        door_args_spawn(&mut table, TEXT_BASE + 0x10, &empty, &caps, &windows()),
        Err(SpawnError::EmptyArgBlock),
        "empty block must refuse at the door, before any claim"
    );
    assert_eq!(
        counts(&table),
        before,
        "refused empty block must leak no slot"
    );
}

#[test]
fn door_form_oversized_args_allocates_nothing() {
    let mut table = SpawnTable::<4>::new();
    let before = counts(&table);
    let caps = [good_cap()];
    let big = vec![0xA5u8; MAX_ARG_BLOCK + 1];
    assert_eq!(
        door_args_spawn(&mut table, TEXT_BASE + 0x10, &big, &caps, &windows()),
        Err(SpawnError::ArgBlockTooLarge),
        "oversized block must refuse typed, before any claim"
    );
    assert_eq!(
        counts(&table),
        before,
        "refused oversized block must leak no slot"
    );
}

#[test]
fn door_form_exactly_at_cap_args_claims_one_slot() {
    let mut table = SpawnTable::<4>::new();
    let caps = [good_cap()];
    let exact = vec![0xA5u8; MAX_ARG_BLOCK];
    let slot = door_args_spawn(&mut table, TEXT_BASE + 0x10, &exact, &caps, &windows())
        .expect("exactly-at-cap block must be admitted at the door");
    assert_eq!(slot, 0);
    assert_eq!((table.used(), table.free()), (1, 3));
}

/// Source pin: the door-form legs exist in production spawn code,
/// run in entry -> args -> caps order, and `validate_request`
/// delegates to the full door-form (one precedence definition).
#[test]
fn arg_block_door_form_plumbing_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/spawn.rs");
    let len_fn_at = src
        .find("pub const fn validate_arg_block_len(")
        .expect("length-form arg leg must exist");
    let args_fn_at = src
        .find("pub fn validate_args(")
        .expect("slice arg leg must exist");
    assert!(
        len_fn_at < args_fn_at,
        "the slice leg must build on the length leg (pre-copy gate)"
    );
    let door_at = src
        .find("pub fn validate_entry_args_and_caps(")
        .expect("full door-form admission must exist");
    let door_body = &src[door_at..];
    let entry_at = door_body.find("validate_entry_mapped(").expect("entry leg");
    let args_at = door_body.find("validate_args(").expect("args leg");
    let caps_at = door_body.find("validate_caps(").expect("caps leg");
    assert!(
        entry_at < args_at && args_at < caps_at,
        "door-form precedence must be entry, then args, then caps"
    );
    let req_at = src
        .find("pub fn validate_request(")
        .expect("validate_request must exist");
    let req_body = &src[req_at..(req_at + 400).min(src.len())];
    assert!(
        req_body.contains("validate_entry_args_and_caps("),
        "validate_request must delegate to the full door-form admission"
    );
}

/// Carriage pin (proc11, flipped from the proc10 residual pin): the
/// loader, consumer and SYS_TCB_CREATE doors still fabricate no arg
/// block (scalars only), while the SYS_TCB_CONFIGURE arm carries one
/// via its R9/R12 extension — zero pair = no args, otherwise the
/// length gate runs BEFORE the copy-in, the full door-form runs
/// before allocation/commit, and the admitted block is stored in
/// the target TCB on the commit Ok branch (see the spawn.rs
/// residual-gap note). Proc12 migrates the copy-in to the stored-plan
/// in-vspace helper from the caller's space: EDIT is taken before the
/// caller (source-owner) THREADS lock, spans the copy, and its
/// outcome is captured inside the span and handled only after the
/// guards drop (no logging under EDIT); the active-space copy is gone
/// from this arm.
#[test]
fn arg_block_carriage_via_tcb_configure_pin() {
    let loader = crate::source_pins::read_anchor("kernel/src/loader/mod.rs");
    let loader_at = loader
        .find("pub fn spawn_user_process")
        .expect("loader door must exist");
    let loader_body = &loader[loader_at..];
    assert!(
        !loader_body.contains("validate_args(")
            && !loader_body.contains("validate_entry_args_and_caps("),
        "loader door carries no arg block yet (initramfs scalars only)"
    );
    let consumer = crate::source_pins::read_anchor("kernel/src/component/consumer.rs");
    let consumer_at = consumer
        .find("fn spawn_component")
        .expect("consumer door must exist");
    let consumer_body = &consumer[consumer_at..];
    assert!(
        !consumer_body.contains("validate_args(")
            && !consumer_body.contains("validate_entry_args_and_caps("),
        "consumer door carries no arg block yet (rdi/rsi = 0/0)"
    );
    let syscall = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    // SYS_TCB_CREATE still carries no block (cap-only admission).
    {
        let arm_at = syscall
            .find("SYS_TCB_CREATE =>")
            .expect("SYS_TCB_CREATE arm must exist");
        let rest = &syscall[arm_at..];
        let arm_end = rest
            .find("SYS_PROCESS_EXIT =>")
            .expect("next arm after SYS_TCB_CREATE must exist");
        let arm = &rest[..arm_end];
        assert!(
            !arm.contains("validate_args(")
                && !arm.contains("validate_entry_args_and_caps(")
                && !arm.contains("validate_arg_block_len("),
            "SYS_TCB_CREATE still carries no arg block (cap-only door)"
        );
    }
    // SYS_TCB_CONFIGURE carries via R9/R12 (proc11): zero-pair guard
    // first, then len gate BEFORE copy-in, full door-form BEFORE
    // the stack allocation and the identity commit, and the TCB
    // store on the commit Ok branch only.
    {
        let arm_at = syscall
            .find("SYS_TCB_CONFIGURE =>")
            .expect("SYS_TCB_CONFIGURE arm must exist");
        let rest = &syscall[arm_at..];
        let arm_end = rest
            .find("SYS_TCB_START =>")
            .expect("next arm after SYS_TCB_CONFIGURE must remain SYS_TCB_START");
        let arm = &rest[..arm_end];
        let guard_at = arm
            .find("frame.r9 == 0 && frame.r12 == 0")
            .expect("CONFIGURE arm must treat the zero pair as no-args");
        let len_at = arm
            .find("spawn::validate_arg_block_len(")
            .expect("CONFIGURE arm must run the pre-copy length gate");
        let copy_at = arm
            .find("usercopy::copy_from_user_in_vspace(")
            .expect("CONFIGURE arm must copy the block in via the stored-plan in-vspace helper");
        assert!(
            !arm.contains("usercopy::copy_from_user("),
            "CONFIGURE copy-in must not fall back to the active-space copy (proc12)"
        );
        // Proc12 wrapper shape: EDIT before the caller (source-owner)
        // THREADS lock, copy inside both guards, error captured
        // inside the span, no logging under EDIT.
        let edit_at = arm
            .find("with_page_table_edit_locked")
            .expect("CONFIGURE copy-in must take the page-table edit lock");
        let threads_at = arm[edit_at..]
            .find("with_tcb_mut(caller_idx")
            .expect("caller THREADS lock must sit inside the EDIT span")
            + edit_at;
        let capture_at = arm[copy_at..]
            .find("copy_err = Some(err)")
            .expect("copy error must be captured inside the EDIT span")
            + copy_at;
        assert!(
            len_at < edit_at && edit_at < threads_at && threads_at < copy_at && copy_at < capture_at,
            "proc12 order must be len gate, then EDIT -> caller THREADS -> stored-plan copy -> capture"
        );
        assert!(
            !arm[edit_at..copy_at].contains("serial_println"),
            "no logging may run under EDIT before the CONFIGURE copy"
        );
        let door_at = arm
            .find("spawn::validate_entry_args_and_caps(")
            .expect("CONFIGURE arm must run the full door-form admission");
        let alloc_at = arm
            .find("provision_stack_frame(vspace_root, stack_va)")
            .expect("CONFIGURE auto-provisioned stack allocation must exist");
        let commit_at = arm
            .find("configure_user_thread_identity_checked(")
            .expect("CONFIGURE identity commit must exist");
        let store_at = arm
            .find("tcb.arg_block = arg_block;")
            .expect("CONFIGURE arm must store the admitted block in the TCB");
        assert!(
            guard_at < len_at && len_at < copy_at && copy_at < door_at,
            "carriage sequence must be zero-pair guard, len gate before copy-in, then full door-form"
        );
        assert!(
            door_at < alloc_at && door_at < commit_at,
            "full door-form admission must precede allocation and commit (nothing allocated on refusal)"
        );
        assert!(
            commit_at < store_at,
            "the TCB store must land on the commit Ok branch, after the identity commit"
        );
    }
}

// ---------------------------------------------------------------------
// Lane 1 wave-13: START consumption of the stored arg block.
// The start path (`scheduler::start_thread_identity`) formerly
// only flipped Inactive -> Ready; the CONFIGURE-stored block
// was retained, never delivered. Delivery now lands exactly
// once on the first START of an Inactive thread, through the
// start path's existing initial-state mechanism (the frozen
// switch frame's RDI/RSI seed words + user stack top): the
// block is copied immediately below the stack top, RDI =
// block ptr, RSI = block len, RSP = block base, stored len
// cleared — under the admission guard and the page-table edit
// lock (stored-plan validate+execute, wave-11 sec9). Zero-len
// is the exact legacy path. The pure layout leg is exercised
// here directly; the production wiring is source-pinned.
// ---------------------------------------------------------------------

/// Zero means "no carriage": layout refuses it so the start
/// path takes the exact legacy behavior. Over-limit refuses
/// too (defense in depth behind the CONFIGURE length gate).
#[test]
fn arg_delivery_layout_zero_and_over_limit_are_none() {
    let top = 0x7FFE_FFFF_0000u64;
    assert!(arg_delivery_layout(top, 0).is_none(), "zero len must not deliver");
    assert!(
        arg_delivery_layout(top, MAX_ARG_BLOCK + 1).is_none(),
        "over-limit len must refuse"
    );
    assert!(arg_delivery_layout(top, 1).is_some());
    assert!(arg_delivery_layout(top, MAX_ARG_BLOCK).is_some());
}

/// Geometry for every admitted length: the block sits
/// immediately below the configured top, the new stack top is
/// the 16-byte-aligned block base, and RSP identity holds
/// (`new_rsp == block_ptr`).
#[test]
fn arg_delivery_layout_geometry_and_alignment() {
    let top = 0x7FFE_FFFF_0000u64; // 16-byte (page) aligned, canonical user
    for len in 1..=MAX_ARG_BLOCK {
        let layout = arg_delivery_layout(top, len).expect("admitted len must lay out");
        assert_eq!(layout.block_ptr & 15, 0, "block base must be 16-aligned");
        assert_eq!(layout.new_rsp, layout.block_ptr, "new RSP must be the block base");
        assert_eq!(
            layout.block_ptr,
            (top - len as u64) & !15u64,
            "block base must be align_down(top - len)"
        );
        assert!(
            layout.block_ptr + len as u64 <= top,
            "block must fit below the stack top"
        );
        assert!(
            layout.block_ptr + len as u64 > top - 16,
            "block must hug the stack top (padding under 16 bytes)"
        );
    }
    // A non-page-aligned 16-byte top behaves identically.
    let top = 0x7FFF_0000_0010u64;
    let layout = arg_delivery_layout(top, 8).expect("small block must lay out");
    assert_eq!(layout.block_ptr, top - 16);
    assert_eq!(layout.new_rsp, top - 16);
}

/// Fail-closed tops: zero, kernel-half, non-canonical, and
/// tops too small to hold the block (underflow, or an aligned
/// base of zero) all refuse.
#[test]
fn arg_delivery_layout_refuses_bad_stack_tops() {
    for top in [0u64, 0xFFFF_8000_0000_1000, 0x0000_C000_0000_0000] {
        assert!(
            arg_delivery_layout(top, 8).is_none(),
            "stack top {top:#x} must refuse"
        );
    }
    assert!(
        arg_delivery_layout(0x80, MAX_ARG_BLOCK).is_none(),
        "underflowing top must refuse"
    );
    assert!(
        arg_delivery_layout(0x100, 255).is_none(),
        "aligned base of zero must refuse"
    );
    assert!(
        arg_delivery_layout(0x100, 256).is_none(),
        "block ending exactly at zero must refuse"
    );
}

/// Source pin (wave-13 delivery): the spawn residual doc
/// records consumption as landed (no retained gap), and the
/// scheduler start funnel delivers before the legacy enqueue
/// loop — probe gate (`arg_block_len > 0`, Inactive only, so
/// zero-len stays the exact legacy no-op), then admission ->
/// EDIT -> stored-plan copy -> frame rewrite -> len clear,
/// with admission balanced exactly once.
#[test]
fn arg_block_start_delivery_pin() {
    let spawn = crate::source_pins::read_anchor("kernel/src/sched/spawn.rs");
    let spawn_norm: String = spawn
        .replace("//!", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for needle in [
        "Consumption at START landed (Lane 1 wave-13)",
        "copy_to_user_in_vspace",
        "exact pre-extension behavior, including the start path's error",
    ] {
        assert!(
            spawn_norm.contains(needle),
            "spawn START-delivery doc must state: {needle}"
        );
    }
    assert!(
        !spawn_norm.contains("not yet wired"),
        "the START residual gap must be closed, not retained"
    );
    assert!(
        spawn.contains("pub const fn arg_delivery_layout("),
        "the pure delivery-layout helper must exist"
    );

    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let start_at = src
        .find("pub fn start_thread_identity(")
        .expect("start funnel must exist");
    let rest = &src[start_at..];
    let seg_end = rest
        .find("/// Resume thread from faulted state.")
        .expect("start segment must precede fault-reply docs");
    let seg = &rest[..seg_end];
    let call_at = seg
        .find("deliver_arg_block_at_start(thread_idx, generation)?")
        .expect("start funnel must run arg delivery first");
    let loop_at = seg.find("    loop {").expect("legacy enqueue loop must exist");
    assert!(
        call_at < loop_at,
        "delivery must run before the legacy enqueue loop"
    );
    let gate_at = seg
        .find("entry.tcb.arg_block_len > 0")
        .expect("delivery probe must gate on a pending stored block");
    assert!(
        seg.contains("entry.tcb.state == ThreadState::Inactive"),
        "delivery must pend only on the first START (Inactive)"
    );
    let begin_at = seg
        .find("vspace_thread_admission_begin(vspace)")
        .expect("delivery must take the admission guard");
    let edit_at = seg
        .find("with_page_table_edit_locked")
        .expect("delivery must hold the edit lock (sec9)");
    let layout_at = seg
        .find("spawn::arg_delivery_layout(")
        .expect("delivery geometry must come from the pure spawn helper");
    let copy_at = seg
        .find("copy_to_user_in_vspace(")
        .expect("delivery must use the stored-plan in-VSpace copy");
    let frame_at = seg
        .find("entry_slot.switch_ctx = crate::arch::Context::new_user_thread(")
        .expect("delivery must rewrite the frozen switch frame");
    let clear_at = seg
        .find("entry_slot.tcb.arg_block_len = 0;")
        .expect("delivery must clear the stored length after the copy");
    assert!(
        gate_at < begin_at && begin_at < edit_at && edit_at < layout_at && layout_at < copy_at,
        "delivery order must be probe, admission, EDIT, layout, stored-plan copy"
    );
    assert!(
        copy_at < frame_at && frame_at < clear_at,
        "frame rewrite and length clear must land only after the copy succeeds"
    );
    assert_eq!(
        seg.matches("vspace_thread_admission_end(vspace)").count(),
        1,
        "admission must balance exactly once on every delivery path"
    );
}

// ---------------------------------------------------------------------
// Lane 3 proc13: delivery lifecycle edges, pinned at source level.
// (1) A zero-pair reconfigure clears any previously stored block:
//     the CONFIGURE locals are zero-initialized, filled only on
//     the carried path, and stored unconditionally on the commit
//     Ok branch. (2) Delivery clears the stored block/length only
//     after the stored-plan copy succeeds; every failure return
//     precedes any clear. (3) Delivery pends only on Inactive
//     threads (probe and recheck), so a Suspended thread never
//     re-delivers. (4) Delivery runs first in the start funnel
//     with `?` propagation, so a delivery failure refuses START
//     before the legacy enqueue loop can run.
// ---------------------------------------------------------------------

/// The `deliver_arg_block_at_start` body window (signature to the
/// next rustdoc block), so pins cannot drift onto doc text above
/// the function.
fn deliver_fn_window(src: &str) -> &str {
    let start = src
        .find("fn deliver_arg_block_at_start(")
        .expect("delivery funnel must exist");
    let rest = &src[start..];
    let end = rest
        .find("/// Resume thread from faulted state.")
        .expect("delivery funnel must precede fault-reply docs");
    &rest[..end]
}

/// The `start_thread_identity` body window (signature to the
/// delivery funnel's rustdoc block).
fn start_fn_window(src: &str) -> &str {
    let start = src
        .find("pub fn start_thread_identity(")
        .expect("start funnel must exist");
    let rest = &src[start..];
    let end = rest
        .find("/// Lane 1 wave-13: START delivery")
        .expect("start funnel must precede delivery docs");
    &rest[..end]
}

/// Pin (1): zero-pair reconfigure clears the stored block. The
/// CONFIGURE arm zero-initializes its locals, assigns them only
/// inside the single carried block (behind the pre-copy length
/// gate), and on the commit Ok branch stores both locals into
/// the target TCB unconditionally — so a zero-pair reconfigure
/// stores `[0; MAX_ARG_BLOCK]` / `0`, clearing any prior block.
#[test]
fn arg_block_zero_pair_reconfigure_clears_stored_block_pin() {
    let arm_src = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm_at = arm_src
        .find("SYS_TCB_CONFIGURE =>")
        .expect("SYS_TCB_CONFIGURE arm must exist");
    let rest = &arm_src[arm_at..];
    let arm_end = rest
        .find("SYS_TCB_START =>")
        .expect("next arm after SYS_TCB_CONFIGURE must remain SYS_TCB_START");
    let arm = &rest[..arm_end];

    let zero_block_at = arm
        .find("let mut arg_block = [0u8; crate::sched::spawn::MAX_ARG_BLOCK];")
        .expect("carriage locals must start zero-initialized (block)");
    let zero_len_at = arm
        .find("let mut arg_block_len = 0usize;")
        .expect("carriage locals must start zero-initialized (len)");
    let carried_at = arm
        .find("if arg_block_carried {")
        .expect("carried path must be the only fill path");
    let gate_at = arm[carried_at..]
        .find("spawn::validate_arg_block_len(frame.r12 as usize)")
        .expect("length gate must run inside the carried block")
        + carried_at;
    let fill_at = arm
        .find("arg_block_len = frame.r12 as usize;")
        .expect("carried path must fill the local length");
    assert!(
        zero_block_at < zero_len_at
            && zero_len_at < carried_at
            && carried_at < gate_at
            && gate_at < fill_at,
        "order must be zero-init locals, carried guard, pre-copy length gate, fill"
    );
    assert_eq!(
        arm.matches("if arg_block_carried").count(),
        1,
        "the carried guard must be the single place locals are filled"
    );

    // Commit Ok branch: identity commit first, then the guarded
    // TCB store of both locals with no carried re-check — the
    // store runs for zero-pair reconfigures too, clearing the
    // previously stored block.
    let commit_at = arm
        .find("configure_user_thread_identity_checked(")
        .expect("CONFIGURE identity commit must exist");
    let ok_at = arm[commit_at..]
        .find("Ok(()) => {")
        .expect("commit Ok branch must exist")
        + commit_at;
    let store_at = arm
        .find("tcb.arg_block = arg_block;")
        .expect("Ok branch must store the block local in the TCB");
    let len_store_at = arm
        .find("tcb.arg_block_len = arg_block_len;")
        .expect("Ok branch must store the length local in the TCB");
    assert!(
        commit_at < ok_at && ok_at < store_at && store_at < len_store_at,
        "the TCB store must land on the commit Ok branch, block then length"
    );
    assert!(
        !arm[ok_at..store_at].contains("arg_block_carried"),
        "the Ok-branch store must be unconditional (no carried re-check), \
         so a zero-pair reconfigure stores the zeroed locals and clears"
    );
    assert!(
        len_store_at - store_at < 80,
        "block and length stores must be adjacent on the Ok branch"
    );

    // Field shapes the store targets (`tcb.rs`): a bounded block
    // plus a valid-byte count where 0 means no carriage.
    let tcb = crate::source_pins::read_anchor("kernel/src/sched/tcb.rs");
    assert!(
        tcb.contains("pub arg_block: [u8; super::spawn::MAX_ARG_BLOCK],")
            && tcb.contains("pub arg_block_len: usize,"),
        "TCB must carry the bounded arg_block / arg_block_len pair"
    );
}

/// Pin (2): delivery clears the stored len ONLY after a
/// successful copy. In the delivery body the stored-plan copy
/// propagates failure with `?`, the block zeroing and the length
/// clear are its strict successors (exactly one each, never
/// before the copy), and every `return Err(` in the body —
/// admission refusal, changed-target recheck, layout refusal —
/// precedes any clear, so a failed delivery leaves the stored
/// block untouched for a later retry.
#[test]
fn arg_block_delivery_clears_len_only_after_copy_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);

    let copy_at = window
        .find("copy_to_user_in_vspace(vspace, layout.block_ptr, &block[..len])")
        .expect("delivery must copy via the stored-plan in-VSpace helper");
    let copy_q_at = window
        .find(".map_err(|_| \"arg block delivery copy failed\")?;")
        .expect("copy failure must propagate with ? before any clear");
    let zero_block_at = window
        .find("entry_slot.tcb.arg_block = [0; crate::sched::spawn::MAX_ARG_BLOCK];")
        .expect("delivery must zero the stored block after the copy");
    let clear_at = window
        .find("entry_slot.tcb.arg_block_len = 0;")
        .expect("delivery must clear the stored length after the copy");
    assert!(
        copy_at < copy_q_at && copy_q_at < zero_block_at && zero_block_at < clear_at,
        "order must be copy-with-?, then block zero, then length clear"
    );
    assert_eq!(
        window.matches("entry_slot.tcb.arg_block_len = 0;").count(),
        1,
        "the stored length must be cleared at exactly one site"
    );
    assert_eq!(
        window
            .matches("entry_slot.tcb.arg_block = [0; crate::sched::spawn::MAX_ARG_BLOCK];")
            .count(),
        1,
        "the stored block must be zeroed at exactly one site"
    );
    let pre_copy = &window[..copy_at];
    assert!(
        !pre_copy.contains("arg_block_len = 0;")
            && !pre_copy.contains("arg_block = [0;"),
        "no clear may precede the copy in the delivery body"
    );
    // Every failure return in the body precedes the clear: the
    // copy-not-fit, admission, and changed-target refusals all
    // bail before the stored state is touched.
    let failure_returns: Vec<usize> = window
        .match_indices("return Err(")
        .map(|(at, _)| at)
        .collect();
    assert!(
        !failure_returns.is_empty(),
        "delivery body must carry explicit failure returns"
    );
    assert!(
        failure_returns.iter().all(|&at| at < clear_at),
        "every delivery failure return must precede the length clear"
    );
    for needle in [
        "return Err(\"VSpace is being destroyed\");",
        "return Err(\"thread changed while starting\");",
        "return Err(\"arg block does not fit user stack\")",
    ] {
        assert!(
            window.contains(needle),
            "delivery failure path must exist: {needle}"
        );
    }

    // The spawn residual doc states the same edge (proc13
    // tightening): clearing is sequenced only after the copy.
    let spawn = crate::source_pins::read_anchor("kernel/src/sched/spawn.rs");
    let spawn_norm: String = spawn
        .replace("//!", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        spawn_norm.contains("only after that copy succeeds"),
        "spawn doc must state the clear happens only after the copy succeeds"
    );
}

/// Pin (3): a Suspended thread never re-delivers. The delivery
/// probe pends only on `Inactive` with a pending block, and the
/// under-EDIT recheck demands `Inactive` again — so a thread
/// that has started (and since suspended) falls through the
/// probe as the legacy no-op even though the legacy start path
/// itself accepts Suspended.
#[test]
fn arg_block_suspended_never_redelivers_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);

    let probe_state_at = window
        .find("entry.tcb.state == ThreadState::Inactive")
        .expect("delivery probe must pend only on Inactive");
    let probe_len_at = window
        .find("entry.tcb.arg_block_len > 0")
        .expect("delivery probe must pend only on a stored block");
    assert!(
        probe_state_at < probe_len_at,
        "probe must gate on Inactive and a pending block together"
    );
    let begin_at = window
        .find("vspace_thread_admission_begin(vspace)")
        .expect("delivery must take the admission guard after the probe");
    let recheck_at = window
        .find("entry_slot.tcb.state != ThreadState::Inactive")
        .expect("delivery recheck must demand Inactive again under EDIT");
    let recheck_len_at = window
        .find("entry_slot.tcb.arg_block_len == 0")
        .expect("delivery recheck must demand a still-pending block");
    assert!(
        probe_state_at < begin_at && begin_at < recheck_at && recheck_at < recheck_len_at,
        "Inactive gating must appear in both probe and recheck, probe first"
    );
    assert!(
        !window.contains("Suspended"),
        "delivery body must never pend on Suspended (no re-delivery)"
    );

    // Contrast: the legacy enqueue path DOES accept Suspended,
    // which is exactly why the Inactive-only probe above is the
    // no-re-delivery edge.
    let start = start_fn_window(&src);
    assert!(
        start.contains("entry.tcb.state != ThreadState::Suspended"),
        "legacy start must accept Suspended (delivery must not)"
    );
}

/// Pin (4): a delivery failure refuses START. The start funnel
/// calls delivery as its very first statement with `?`
/// propagation, before the legacy enqueue loop, the Ready flip,
/// and the ready-queue push — so any `Err` from delivery
/// returns from START having enqueued nothing.
#[test]
fn arg_block_delivery_failure_refuses_start_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let start = start_fn_window(&src);

    let call_at = start
        .find("deliver_arg_block_at_start(thread_idx, generation)?;")
        .expect("start funnel must deliver first with ? propagation");
    assert_eq!(
        start
            .matches("deliver_arg_block_at_start(thread_idx, generation)?;")
            .count(),
        1,
        "start funnel must call delivery exactly once, with ?"
    );
    // First statement: nothing but whitespace between the
    // funnel's opening brace and the delivery call.
    let brace_at = start.find('{').expect("start funnel body must exist");
    assert!(
        start[brace_at + 1..call_at].trim().is_empty(),
        "delivery must be the first statement of start_thread_identity"
    );
    let loop_at = start.find("    loop {").expect("legacy enqueue loop must exist");
    let ready_at = start
        .find("entry.tcb.state = ThreadState::Ready;")
        .expect("legacy Ready flip must exist");
    let push_at = start
        .find("push_ready_checked_inner")
        .expect("legacy ready-queue push must exist");
    assert!(
        call_at < loop_at && loop_at < ready_at && ready_at < push_at,
        "delivery with ? must precede the enqueue loop, Ready flip, and push"
    );
}

// Lane 1 Wave-14 (shell12): init-side argv PRODUCER. The wave-13
// START delivery (`deliver_arg_block_at_start`) previously had no
// init-side caller carrying a block: `init/src/runtime.rs` only
// offered the legacy zero-pair `tcb_configure` (wave-13 integrator
// fix: syscall7 with explicit 0/0). These pins prove the new
// `tcb_configure_with_args` wrapper passes `arg_ptr`/`arg_len`
// through syscall7 (no 0/0 literals), the legacy wrapper still
// passes the exact 0/0 pair, and the loader's virtio-blk driver
// spawn is the one real caller: a static `b"virtio-blk\0"` buffer
// in init memory, passed as non-null ptr variable + len variable.
// Wave-15 (shell13) adds the second producer: the generic
// `spawn_agent` site now carries a static `b"agent\0"` block the
// same way, flipping the wave-14 stays-legacy scope pin. The
// legacy zero-pair wrapper itself is unchanged (pinned below).
// ---------------------------------------------------------------------

fn window_from<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
    let s = src.find(start).expect("window start anchor must exist");
    let rest = &src[s..];
    let e = rest.find(end).expect("window end anchor must exist");
    &rest[..e]
}

fn normalized_ws(src: &str) -> String {
    src.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Wrapper pin: `tcb_configure_with_args` issues SYS_TCB_CONFIGURE
/// through syscall7 with the arg pair passed through by name —
/// never the legacy 0/0 literals.
#[test]
fn init_tcb_configure_with_args_passes_arg_pair_pin() {
    let runtime = crate::source_pins::read_anchor("init/src/runtime.rs");
    let wrapper = window_from(
        &runtime,
        "pub(crate) fn tcb_configure_with_args(",
        "pub(crate) fn tcb_create(",
    );
    assert!(
        wrapper.contains("SYS_TCB_CONFIGURE"),
        "with-args wrapper must configure the target TCB"
    );
    assert!(
        wrapper.contains("syscall7("),
        "with-args wrapper must use the seven-argument syscall (R9/R12)"
    );
    let norm = normalized_ws(wrapper);
    assert!(
        norm.contains("arg_ptr, arg_len, )"),
        "with-args wrapper must pass arg_ptr/arg_len through verbatim"
    );
    assert!(
        !norm.contains(", 0, 0,"),
        "with-args wrapper must not carry the legacy 0/0 literals"
    );
}

/// Legacy pin: `tcb_configure` still passes the exact explicit
/// zero pair through syscall7 (the wave-13 integrator contract),
/// unchanged by the with-args addition.
#[test]
fn init_legacy_tcb_configure_still_zero_pair_pin() {
    let runtime = crate::source_pins::read_anchor("init/src/runtime.rs");
    let wrapper = window_from(
        &runtime,
        "pub(crate) fn tcb_configure(",
        "pub(crate) fn tcb_start(",
    );
    assert!(
        wrapper.contains("syscall7("),
        "legacy wrapper must keep the explicit syscall7 pair"
    );
    let norm = normalized_ws(wrapper);
    assert!(
        norm.contains(", 0, 0, )"),
        "legacy wrapper must pass the exact 0/0 arg pair"
    );
    assert!(
        !norm.contains("arg_ptr") && !norm.contains("arg_len"),
        "legacy wrapper must not grow arg parameters"
    );
}

/// Caller pin: the loader virtio-blk spawn passes a non-null ptr
/// variable and a len variable bound to the static argv buffer,
/// and no longer calls the legacy wrapper. The block fits the
/// kernel MAX_ARG_BLOCK gate (10 bytes of program name + NUL).
#[test]
fn loader_virtio_blk_spawn_produces_argv_pin() {
    let loader = crate::source_pins::read_anchor("init/src/loader.rs");
    let spawn = window_from(
        &loader,
        "pub fn spawn_virtio_driver(",
        "fn provision_zeroed_region(",
    );
    assert!(
        loader.contains("const VIRTIO_BLK_ARGV: &[u8] = b\"virtio-blk\\0\";"),
        "argv buffer must be the static virtio-blk program-name block"
    );
    assert!(
        spawn.contains("let arg_ptr = VIRTIO_BLK_ARGV.as_ptr() as u64;"),
        "arg pointer must come from the static buffer address"
    );
    assert!(
        spawn.contains("let arg_len = VIRTIO_BLK_ARGV.len() as u64;"),
        "arg length must come from the static buffer length"
    );
    assert!(
        spawn.contains("tcb_configure_with_args("),
        "virtio-blk spawn must configure through the with-args wrapper"
    );
    let call = window_from(spawn, "tcb_configure_with_args(", "== u64::MAX");
    assert!(
        call.contains("arg_ptr") && call.contains("arg_len"),
        "virtio-blk CONFIGURE must pass the ptr/len variables"
    );
    assert!(
        !spawn.contains("tcb_configure(tcb_slot"),
        "virtio-blk spawn must not fall back to the legacy zero-pair call"
    );
    assert!(
        b"virtio-blk\0".len() <= MAX_ARG_BLOCK,
        "argv block must fit the kernel length gate"
    );
}

/// Caller pin (wave-15, flipped from the wave-14 stays-legacy
/// scope pin): the generic `spawn_agent` site is now the second
/// argv producer. It passes a non-null ptr variable and a len
/// variable bound to the static `b"agent\0"` buffer through
/// `tcb_configure_with_args`, and no longer calls the legacy
/// zero-pair wrapper. Rationale: `AGENT_ARGV` is static init
/// memory and the kernel copies the block synchronously during
/// CONFIGURE (the wave-14 safety proof for the virtio-blk site),
/// so the buffer need not outlive the call; `spawn_agent` is
/// generic over registry/llm_agent/vision_agent, hence the
/// generic program name, and every agent
/// `_start(arg_ptr, arg_len)` consumes the delivered RDI/RSI pair
/// via the shared `log_delivered_argv` helper. The block fits the kernel
/// MAX_ARG_BLOCK gate (6 bytes incl. NUL).
#[test]
fn loader_spawn_agent_produces_argv_pin() {
    let loader = crate::source_pins::read_anchor("init/src/loader.rs");
    let agent_at = loader
        .find("pub fn spawn_agent(")
        .expect("spawn_agent must exist");
    let agent = &loader[agent_at..];
    assert!(
        loader.contains("const AGENT_ARGV: &[u8] = b\"agent\\0\";"),
        "argv buffer must be the static agent program-name block"
    );
    assert!(
        agent.contains("let arg_ptr = AGENT_ARGV.as_ptr() as u64;"),
        "arg pointer must come from the static buffer address"
    );
    assert!(
        agent.contains("let arg_len = AGENT_ARGV.len() as u64;"),
        "arg length must come from the static buffer length"
    );
    assert!(
        agent.contains("tcb_configure_with_args("),
        "spawn_agent must configure through the with-args wrapper"
    );
    let call = window_from(agent, "tcb_configure_with_args(", "== u64::MAX");
    assert!(
        call.contains("arg_ptr") && call.contains("arg_len"),
        "spawn_agent CONFIGURE must pass the ptr/len variables"
    );
    assert!(
        !agent.contains("tcb_configure(tcb_slot"),
        "spawn_agent must not fall back to the legacy zero-pair call"
    );
    assert!(
        b"agent\0".len() <= MAX_ARG_BLOCK && !b"agent\0".is_empty(),
        "argv block must fit the kernel length gate (1..=MAX_ARG_BLOCK)"
    );
}

/// Truth pin (comment-only pass): the `loader.rs` doc blocks for
/// `VIRTIO_BLK_ARGV` / `AGENT_ARGV` must not revive the stale
/// pair-ignorance claims removed by this pass — exact phrases:
/// "currently ignores the pair", "`_start(_arg0, _arg1)`",
/// "take no arguments and ignore the", and "ignores the pair".
/// Current truth: all four consumers (virtio-blk driver wave-16,
/// registry wave-17, llm_agent / vision_agent wave-18) consume the
/// delivered pair via the shared libveridian logging helper, and
/// the legacy zero pair returns untouched inside that helper.
#[test]
fn loader_docs_no_stale_ignore_pair_claim_pin() {
    let loader = crate::source_pins::read_anchor("init/src/loader.rs");
    for stale in [
        "currently ignores the pair",
        "_start(_arg0, _arg1)",
        "take no arguments and ignore the",
        "ignores the pair",
    ] {
        assert!(
            !loader.contains(stale),
            "loader.rs must not carry the stale ignore-pair claim {stale:?}"
        );
    }
    assert!(
        loader.contains("log_delivered_argv"),
        "loader docs must name the shared consumer helper"
    );
    assert!(
        loader.contains("legacy zero pair returns untouched"),
        "loader docs must state the zero pair is untouched in the helper"
    );
}

// ---------------------------------------------------------------------
// Lane 3 wave-15: delivery race contract between probe and EDIT
// recheck. `deliver_arg_block_at_start` probes the target under
// its THREAD lock, then revalidates under the page-table EDIT
// lock. The production scheduler is not host-mountable here:
// r01a mounts a stub `sched::scheduler` (`TestTcb` in lib.rs,
// no arg block, no context) and the real funnel needs the arch
// switch frame, the VSpace admission registry, the EDIT lock,
// and the stored-plan in-VSpace copy walk. A behavioral race
// (flipping a field between probe and recheck) therefore
// cannot run without inventing harness machinery, so each leg
// is pinned at source level in the delivery-fn window: probe
// legs fall through to the untouched `Ok(())`; every recheck
// leg returns the retryable `thread changed while starting`
// refusal before layout, copy, frame rewrite, or any clear.
// ---------------------------------------------------------------------

/// Absolute position of `needle` at or after the EDIT lock, so
/// recheck legs cannot drift onto the identically-worded probe
/// guards above the admission guard.
fn after_edit(window: &str, needle: &str) -> usize {
    let edit_at = window
        .find("with_page_table_edit_locked")
        .expect("delivery must take the page-table EDIT lock");
    window[edit_at..]
        .find(needle)
        .unwrap_or_else(|| panic!("delivery recheck leg must exist under EDIT: {needle}"))
        + edit_at
}

/// Positions of layout, stored-plan copy, and length clear —
/// the three effects every changed-target refusal must precede.
fn layout_copy_clear(window: &str) -> (usize, usize, usize) {
    let layout_at = window
        .find("spawn::arg_delivery_layout(")
        .expect("delivery geometry must come from the pure spawn helper");
    let copy_at = window
        .find("copy_to_user_in_vspace(vspace, layout.block_ptr, &block[..len])")
        .expect("delivery must copy via the stored-plan in-VSpace helper");
    let clear_at = window
        .find("entry_slot.tcb.arg_block_len = 0;")
        .expect("delivery must clear the stored length after the copy");
    (layout_at, copy_at, clear_at)
}

/// Probe symmetry: every probe guard (generation, dying, rip,
/// state, pending length) is a conjunct of the single match
/// guard, in that order, and any failing leg takes the sole
/// `_ => return Ok(())` fallback with the probed VSpace
/// captured on success. The probe slice (before the admission
/// guard) carries no `Err`, layout, copy, or clear, so a
/// non-pending target reaches the legacy checks untouched.
#[test]
fn arg_block_probe_legs_ok_untouched_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);
    let begin_at = window
        .find("vspace_thread_admission_begin(vspace)")
        .expect("delivery must take the admission guard after the probe");
    let probe = &window[..begin_at];

    let vspace_at = probe
        .find("let vspace = {")
        .expect("probe must bind the probed VSpace local");
    let gen_at = probe
        .find("entry.tcb.generation == generation")
        .expect("probe must gate on the start generation");
    let dying_at = probe
        .find("!entry.tcb.dying")
        .expect("probe must gate on not-dying");
    let rip_at = probe
        .find("entry.tcb.context.rip != 0")
        .expect("probe must gate on a configured entry (rip != 0)");
    let state_at = probe
        .find("entry.tcb.state == ThreadState::Inactive")
        .expect("probe must gate on Inactive");
    let len_at = probe
        .find("entry.tcb.arg_block_len > 0")
        .expect("probe must gate on a pending stored block");
    assert!(
        vspace_at < gen_at
            && gen_at < dying_at
            && dying_at < rip_at
            && rip_at < state_at
            && state_at < len_at,
        "probe guards must conjunct in order: generation, dying, rip, state, len"
    );
    assert_eq!(
        probe.matches("entry.tcb.generation == generation").count(),
        1,
        "probe slice must carry the generation guard exactly once"
    );

    let capture_at = probe
        .find("entry.tcb.vspace_root")
        .expect("probe success arm must capture the probed VSpace");
    let ok_at = probe
        .find("_ => return Ok(()),")
        .expect("probe fallback must yield Ok untouched");
    assert!(
        len_at < capture_at && capture_at < ok_at,
        "probe must capture the VSpace on match and fall through Ok otherwise"
    );
    assert_eq!(
        probe.matches("return Ok(())").count(),
        1,
        "probe must carry exactly one Ok fallback"
    );
    assert!(
        !probe.contains("return Err(")
            && !probe.contains("arg_delivery_layout(")
            && !probe.contains("copy_to_user_in_vspace(")
            && !probe.contains("arg_block_len = 0;")
            && !probe.contains("arg_block = [0;"),
        "probe legs must refuse nothing and touch nothing before admission"
    );
}

/// Recheck leg (generation): a generation bump between probe
/// and recheck (slot reused or reconfigured under a new
/// identity) hits the match-arm refusal under EDIT, before
/// layout, copy, or any clear — START refuses untouched.
#[test]
fn arg_block_recheck_generation_mismatch_refuses_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);
    let edit_at = window
        .find("with_page_table_edit_locked")
        .expect("delivery must take the page-table EDIT lock");
    let guard_at = after_edit(
        window,
        "Some(entry) if entry.tcb.generation == generation => entry,",
    );
    let refusal_at = after_edit(
        window,
        "_ => return Err(\"thread changed while starting\"),",
    );
    let (layout_at, copy_at, clear_at) = layout_copy_clear(window);
    assert!(
        edit_at < guard_at
            && guard_at < refusal_at
            && refusal_at < layout_at
            && layout_at < copy_at
            && copy_at < clear_at,
        "generation recheck must refuse START before layout, copy, and clear"
    );
}

/// Recheck leg (dying): a dying flip between probe and recheck
/// is one disjunct of the combined under-EDIT recheck, whose
/// single refusal precedes layout, copy, and clear.
#[test]
fn arg_block_recheck_dying_flip_refuses_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);
    let edit_at = window
        .find("with_page_table_edit_locked")
        .expect("delivery must take the page-table EDIT lock");
    let leg_at = after_edit(window, "entry_slot.tcb.dying");
    let refusal_at = after_edit(window, "return Err(\"thread changed while starting\");");
    let (layout_at, copy_at, clear_at) = layout_copy_clear(window);
    assert!(
        edit_at < leg_at
            && leg_at < refusal_at
            && refusal_at < layout_at
            && layout_at < copy_at
            && copy_at < clear_at,
        "dying recheck must refuse START before layout, copy, and clear"
    );
}

/// Recheck leg (rip): the entry being cleared to rip 0 between
/// probe and recheck (unconfigured) refuses START under EDIT
/// before layout, copy, and clear.
#[test]
fn arg_block_recheck_zero_rip_refuses_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);
    let edit_at = window
        .find("with_page_table_edit_locked")
        .expect("delivery must take the page-table EDIT lock");
    let leg_at = after_edit(window, "entry_slot.tcb.context.rip == 0");
    let refusal_at = after_edit(window, "return Err(\"thread changed while starting\");");
    let (layout_at, copy_at, clear_at) = layout_copy_clear(window);
    assert!(
        edit_at < leg_at
            && leg_at < refusal_at
            && refusal_at < layout_at
            && layout_at < copy_at
            && copy_at < clear_at,
        "zero-rip recheck must refuse START before layout, copy, and clear"
    );
}

/// Recheck leg (state): any state change away from Inactive
/// between probe and recheck (a concurrent starter or
/// suspender won the target) refuses START under EDIT before
/// layout, copy, and clear, so delivery cannot run twice.
#[test]
fn arg_block_recheck_non_inactive_state_refuses_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);
    let edit_at = window
        .find("with_page_table_edit_locked")
        .expect("delivery must take the page-table EDIT lock");
    let leg_at = after_edit(window, "entry_slot.tcb.state != ThreadState::Inactive");
    let refusal_at = after_edit(window, "return Err(\"thread changed while starting\");");
    let (layout_at, copy_at, clear_at) = layout_copy_clear(window);
    assert!(
        edit_at < leg_at
            && leg_at < refusal_at
            && refusal_at < layout_at
            && layout_at < copy_at
            && copy_at < clear_at,
        "non-Inactive recheck must refuse START before layout, copy, and clear"
    );
}

/// Recheck leg (vspace): a VSpace switch between probe and
/// recheck compares against the probed `vspace` local (never
/// the entry's own new root) and refuses START under EDIT
/// before layout, copy, and clear — the block cannot land in
/// the wrong address space.
#[test]
fn arg_block_recheck_vspace_switch_refuses_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);
    let edit_at = window
        .find("with_page_table_edit_locked")
        .expect("delivery must take the page-table EDIT lock");
    let leg_at = after_edit(window, "entry_slot.tcb.vspace_root != vspace");
    let refusal_at = after_edit(window, "return Err(\"thread changed while starting\");");
    let (layout_at, copy_at, clear_at) = layout_copy_clear(window);
    assert!(
        edit_at < leg_at
            && leg_at < refusal_at
            && refusal_at < layout_at
            && layout_at < copy_at
            && copy_at < clear_at,
        "VSpace-switch recheck must refuse START before layout, copy, and clear"
    );
}

/// Recheck leg (len): the stored length being cleared to 0
/// between probe and recheck (a concurrent zero-pair
/// reconfigure, or a concurrent delivery that already
/// consumed the block) refuses START under EDIT before
/// layout, copy, and clear — the refusal itself clears
/// nothing, so the winner's state stands.
#[test]
fn arg_block_recheck_len_cleared_refuses_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);
    let edit_at = window
        .find("with_page_table_edit_locked")
        .expect("delivery must take the page-table EDIT lock");
    let leg_at = after_edit(window, "entry_slot.tcb.arg_block_len == 0");
    let refusal_at = after_edit(window, "return Err(\"thread changed while starting\");");
    let (layout_at, copy_at, clear_at) = layout_copy_clear(window);
    assert!(
        edit_at < leg_at
            && leg_at < refusal_at
            && refusal_at < layout_at
            && layout_at < copy_at
            && copy_at < clear_at,
        "len-cleared recheck must refuse START before layout, copy, and clear"
    );
}

/// Full recheck chain: admission, EDIT, generation guard and
/// refusal, then the combined dying/rip/state/vspace/len
/// disjuncts and their refusal, then layout, copy, frame
/// rewrite, block zero, and length clear — strictly ordered.
/// The changed-target refusal appears at exactly the two
/// recheck sites, and the under-EDIT slice before layout
/// writes no frame, context, block byte, or length, so every
/// refusal leaves the stored target untouched for a retry.
#[test]
fn arg_block_recheck_chain_before_layout_copy_clear_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);

    let begin_at = window
        .find("vspace_thread_admission_begin(vspace)")
        .expect("delivery must take the admission guard before EDIT");
    let edit_at = window
        .find("with_page_table_edit_locked")
        .expect("delivery must take the page-table EDIT lock");
    let gen_guard_at = after_edit(
        window,
        "Some(entry) if entry.tcb.generation == generation => entry,",
    );
    let gen_refusal_at = after_edit(
        window,
        "_ => return Err(\"thread changed while starting\"),",
    );
    let dying_at = after_edit(window, "entry_slot.tcb.dying");
    let rip_at = after_edit(window, "entry_slot.tcb.context.rip == 0");
    let state_at = after_edit(window, "entry_slot.tcb.state != ThreadState::Inactive");
    let vspace_at = after_edit(window, "entry_slot.tcb.vspace_root != vspace");
    let len_at = after_edit(window, "entry_slot.tcb.arg_block_len == 0");
    let refusal_at = after_edit(window, "return Err(\"thread changed while starting\");");
    let layout_at = window
        .find("spawn::arg_delivery_layout(")
        .expect("delivery geometry must come from the pure spawn helper");
    let copy_at = window
        .find("copy_to_user_in_vspace(vspace, layout.block_ptr, &block[..len])")
        .expect("delivery must copy via the stored-plan in-VSpace helper");
    let frame_at = window
        .find("entry_slot.switch_ctx = crate::arch::Context::new_user_thread(")
        .expect("delivery must rewrite the frozen switch frame after the copy");
    let zero_at = window
        .find("entry_slot.tcb.arg_block = [0; crate::sched::spawn::MAX_ARG_BLOCK];")
        .expect("delivery must zero the stored block after the copy");
    let clear_at = window
        .find("entry_slot.tcb.arg_block_len = 0;")
        .expect("delivery must clear the stored length after the copy");
    assert!(
        begin_at < edit_at
            && edit_at < gen_guard_at
            && gen_guard_at < gen_refusal_at
            && gen_refusal_at < dying_at
            && dying_at < rip_at
            && rip_at < state_at
            && state_at < vspace_at
            && vspace_at < len_at
            && len_at < refusal_at
            && refusal_at < layout_at
            && layout_at < copy_at
            && copy_at < frame_at
            && frame_at < zero_at
            && zero_at < clear_at,
        "recheck chain must run admission, EDIT, generation, combined legs, \
         refusal, then layout, copy, frame, zero, clear"
    );
    assert_eq!(
        window
            .matches("Err(\"thread changed while starting\")")
            .count(),
        2,
        "changed-target refusal must exist at exactly the two recheck sites"
    );
    let pre_layout = &window[edit_at..layout_at];
    assert!(
        !pre_layout.contains("arg_block_len = 0;")
            && !pre_layout.contains("arg_block = [0;")
            && !pre_layout.contains("switch_ctx =")
            && !pre_layout.contains(".context.rsp =")
            && !pre_layout.contains(".context.rdi =")
            && !pre_layout.contains(".context.rsi ="),
        "no recheck refusal may touch frame, context, block, or length"
    );
}

// ---------------------------------------------------------------------
// Lane 3 wave-16 (proc15): delivery admission balance and store
// atomicity. Source-order pins in the delivery-fn window and the
// CONFIGURE commit Ok branch: the probe-early-Ok path never begins
// admission; once begun, every exit passes the single post-EDIT
// admission end exactly once via the captured result; the
// CONFIGURE block/length stores are adjacent under one THREAD lock
// hold; the delivery frame rewrite (switch_ctx rebuild, context
// rsp/rdi/rsi, block zero, length clear) sits inside the single
// EDIT+THREAD hold with no lock drop inside the window.
// ---------------------------------------------------------------------

/// Admission balance (probe leg): the probe slice before the
/// admission guard carries neither `begin` nor `end` and no
/// refusal — a non-pending target takes the sole
/// `_ => return Ok(())` fallback untouched, so the legacy start
/// path runs with the admission counter never moved.
#[test]
fn arg_block_delivery_probe_never_begins_admission_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);
    let begin_at = window
        .find("vspace_thread_admission_begin(vspace)")
        .expect("delivery must take the admission guard after the probe");
    let probe = &window[..begin_at];
    assert!(
        !probe.contains("vspace_thread_admission_begin")
            && !probe.contains("vspace_thread_admission_end"),
        "probe-early-Ok path must never call admission begin or end"
    );
    assert_eq!(
        probe.matches("return Ok(())").count(),
        1,
        "probe must carry exactly one Ok fallback before admission"
    );
    assert!(
        probe.contains("_ => return Ok(()),") && !probe.contains("return Err("),
        "probe fallback must yield Ok untouched and refuse nothing"
    );
    assert_eq!(
        window
            .matches("vspace_thread_admission_begin(vspace)")
            .count(),
        1,
        "delivery must begin admission at exactly one site"
    );
    assert_eq!(
        window
            .matches("vspace_thread_admission_end(vspace)")
            .count(),
        1,
        "delivery must end admission at exactly one site"
    );
}

/// Admission balance (held leg): once `begin` succeeds, every exit
/// passes `end` exactly once. The sole pre-result return is the
/// begin-failure guard itself (begin refused, so nothing is held
/// to end); the EDIT closure's three refusals and the copy `?`
/// return only into the captured `result`, the closure close
/// precedes the single `end`, and the tail expression is that
/// captured `result` — no direct return between the held begin
/// and `end` can skip the balance.
#[test]
fn arg_block_delivery_admission_end_once_every_exit_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);
    let begin_at = window
        .find("vspace_thread_admission_begin(vspace)")
        .expect("delivery must take the admission guard after the probe");
    let result_at = window
        .find("let result: Result<(), &'static str> =")
        .expect("delivery must capture the EDIT closure outcome as result");
    let edit_at = window
        .find("with_page_table_edit_locked")
        .expect("delivery must take the page-table EDIT lock");
    let end_at = window
        .find("vspace_thread_admission_end(vspace)")
        .expect("delivery must end admission after the EDIT span");
    let (_, _, clear_at) = layout_copy_clear(window);
    let close_at = window[clear_at..]
        .find("});")
        .expect("EDIT closure must close before admission end")
        + clear_at;

    assert!(
        window.contains(
            "let result: Result<(), &'static str> =\n        crate::mm::vmm::with_page_table_edit_locked(|| {"
        ),
        "delivery outcome must be captured from the EDIT closure"
    );
    assert!(
        begin_at < result_at && result_at < edit_at && edit_at < close_at && close_at < end_at,
        "order must be begin, captured result, EDIT span, closure close, end"
    );
    let begin_slice = &window[begin_at..result_at];
    assert_eq!(
        begin_slice.matches("return Err(").count(),
        1,
        "the only pre-result return must be the begin-failure guard"
    );
    assert!(
        begin_slice.contains("return Err(\"VSpace is being destroyed\");")
            && !begin_slice.contains("vspace_thread_admission_end")
            && !begin_slice.contains("with_page_table_edit_locked"),
        "begin-failure must refuse before admission is held or EDIT taken"
    );
    let held = &window[result_at..end_at];
    assert_eq!(
        held.matches("return Err(").count(),
        3,
        "held slice must carry only the three closure refusals into result"
    );
    for needle in [
        "_ => return Err(\"thread changed while starting\"),",
        "return Err(\"thread changed while starting\");",
        "None => return Err(\"arg block does not fit user stack\"),",
        ".map_err(|_| \"arg block delivery copy failed\")?;",
    ] {
        assert!(
            held.contains(needle),
            "every held refusal leg must flow through result: {needle}"
        );
    }
    assert_eq!(
        window.matches("return Err(").count(),
        4,
        "delivery refusals must be begin-failure plus the three closure legs"
    );
    assert!(
        !window[close_at..end_at].contains("return"),
        "no return may sit between the closure close and admission end"
    );
    let tail = window[end_at + "vspace_thread_admission_end(vspace)".len()..].trim_start();
    assert!(
        tail.starts_with(';') && tail[1..].trim_start().starts_with("result"),
        "admission end must be followed by the captured result tail"
    );
    assert!(
        !window[edit_at..close_at].contains("vspace_thread_admission_end")
            && !window[edit_at..close_at].contains("vspace_thread_admission_begin"),
        "admission end must sit after the EDIT span, never inside the closure"
    );
}

/// CONFIGURE store atomicity: on the commit Ok branch the block
/// and length stores are adjacent lines inside the single
/// `with_tcb_mut` closure — no lock drop, allocation, or copy
/// between them — and `with_tcb_mut` itself takes the THREAD lock
/// exactly once across the closure call, so no observer under
/// that lock can see the new block with the old length (or the
/// reverse). The generation guard precedes the stores inside the
/// same hold and stores nothing when it fires.
#[test]
fn configure_arg_block_store_atomic_same_lock_hold_pin() {
    let arm_src = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = window_from(&arm_src, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
    let commit_at = arm
        .find("configure_user_thread_identity_checked(")
        .expect("CONFIGURE identity commit must exist");
    let ok_at = arm[commit_at..]
        .find("Ok(()) => {")
        .expect("commit Ok branch must exist")
        + commit_at;
    let err_at = arm[ok_at..]
        .find("Err(err) => {")
        .expect("commit Err branch must exist")
        + ok_at;
    let ok_branch = &arm[ok_at..err_at];
    assert_eq!(
        ok_branch
            .matches("scheduler::with_tcb_mut(target_idx, |tcb| {")
            .count(),
        1,
        "Ok branch must store through exactly one with_tcb_mut hold"
    );
    let with_at = ok_at
        + ok_branch
            .find("scheduler::with_tcb_mut(target_idx, |tcb| {")
            .expect("Ok-branch store must sit under with_tcb_mut");
    let store_at = arm
        .find("tcb.arg_block = arg_block;")
        .expect("Ok branch must store the block local in the TCB");
    let len_store_at = arm
        .find("tcb.arg_block_len = arg_block_len;")
        .expect("Ok branch must store the length local in the TCB");
    let len_end = len_store_at + "tcb.arg_block_len = arg_block_len;".len();
    assert_eq!(
        arm.matches("tcb.arg_block = arg_block;").count(),
        1,
        "the CONFIGURE block store must exist at exactly one site"
    );
    assert!(
        commit_at < ok_at
            && ok_at < with_at
            && with_at < store_at
            && store_at < len_store_at
            && len_end < err_at,
        "order must be commit, Ok branch, one lock hold, block store, length store"
    );
    let between_stores = &arm[store_at..len_store_at];
    assert_eq!(
        between_stores.trim_end(),
        "tcb.arg_block = arg_block;",
        "block and length stores must be adjacent statements"
    );
    for forbidden in [
        "drop(",
        ".lock()",
        "Vec",
        "vec!",
        "Box::",
        "copy_from_slice",
        "copy_to_user",
        "return",
        "});",
    ] {
        assert!(
            !between_stores.contains(forbidden),
            "no lock drop, allocation, copy, or close may sit between the stores: {forbidden}"
        );
    }
    let hold = &arm[with_at..len_end];
    assert!(
        hold.contains("tcb.generation != target_identity.generation"),
        "the same hold must re-check generation before storing"
    );
    for forbidden in [
        "drop(",
        ".lock()",
        "Vec<",
        "vec!",
        "Box::",
        "copy_from_slice",
    ] {
        assert!(
            !hold.contains(forbidden),
            "the lock hold must not drop, relock, allocate, or copy: {forbidden}"
        );
    }
    assert!(
        !hold.contains("});"),
        "the with_tcb_mut closure must still be open at the length store"
    );
    let close_at = arm[len_end..]
        .find("});")
        .expect("with_tcb_mut closure must close after the length store")
        + len_end;
    assert!(
        len_end < close_at && close_at < err_at,
        "the single lock hold must span both stores and close inside the Ok branch"
    );

    let sched = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let helper = window_from(
        &sched,
        "pub fn with_tcb_mut",
        // Wave47 lane3 TID-ABA fix renamed the next helper's doc;
        // the with_tcb_mut body above it is unchanged.
        "/// Resolve a TID to the stable identity of its current occupant.",
    );
    assert_eq!(
        helper.matches(".lock()").count(),
        1,
        "with_tcb_mut must take the THREAD lock exactly once"
    );
    let lock_at = helper
        .find("let mut thread = THREADS.get(idx)?.lock();")
        .expect("with_tcb_mut must lock the target THREAD slot");
    let call_at = helper
        .find("Some(f(&mut entry.tcb))")
        .expect("with_tcb_mut must run the closure under that lock");
    assert!(
        lock_at < call_at && !helper.contains("drop("),
        "the closure must run under the single lock with no explicit drop"
    );
}

/// Delivery frame-rewrite atomicity: after the stored-plan copy
/// succeeds, the switch_ctx rebuild, the context rsp/rdi/rsi
/// writes, the block zero, and the length clear all land inside
/// the same EDIT closure under the single under-EDIT THREAD lock
/// — no drop, relock, admission, or EDIT release inside the
/// rewrite window, and admission end runs only after the closure
/// (and therefore both locks) has closed.
#[test]
fn arg_block_delivery_frame_rewrite_atomic_same_hold_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);
    let edit_at = window
        .find("with_page_table_edit_locked")
        .expect("delivery must take the page-table EDIT lock");
    let thread_at = after_edit(window, "let mut thread = THREADS[thread_idx].lock();");
    let copy_at = window
        .find("copy_to_user_in_vspace(vspace, layout.block_ptr, &block[..len])")
        .expect("delivery must copy via the stored-plan in-VSpace helper");
    let switch_at = window
        .find("entry_slot.switch_ctx = crate::arch::Context::new_user_thread(")
        .expect("delivery must rebuild the frozen switch frame after the copy");
    let rsp_at = window
        .find("entry_slot.tcb.context.rsp = layout.new_rsp;")
        .expect("delivery must rewrite context rsp to the block base");
    let rdi_at = window
        .find("entry_slot.tcb.context.rdi = layout.block_ptr;")
        .expect("delivery must rewrite context rdi to the block pointer");
    let rsi_at = window
        .find("entry_slot.tcb.context.rsi = len as u64;")
        .expect("delivery must rewrite context rsi to the block length");
    let zero_at = window
        .find("entry_slot.tcb.arg_block = [0; crate::sched::spawn::MAX_ARG_BLOCK];")
        .expect("delivery must zero the stored block after the rewrite");
    let clear_at = window
        .find("entry_slot.tcb.arg_block_len = 0;")
        .expect("delivery must clear the stored length after the rewrite");
    let clear_end = clear_at + "entry_slot.tcb.arg_block_len = 0;".len();
    let close_at = window[clear_at..]
        .find("});")
        .expect("EDIT closure must close after the length clear")
        + clear_at;
    let end_at = window
        .find("vspace_thread_admission_end(vspace)")
        .expect("delivery must end admission after the EDIT span");

    assert!(
        edit_at < thread_at
            && thread_at < copy_at
            && copy_at < switch_at
            && switch_at < rsp_at
            && rsp_at < rdi_at
            && rdi_at < rsi_at
            && rsi_at < zero_at
            && zero_at < clear_at
            && clear_end < close_at
            && close_at < end_at,
        "copy, frame rebuild, rsp/rdi/rsi, zero, and clear must share one EDIT+THREAD hold"
    );
    assert!(
        window[copy_at..switch_at].contains(".map_err(|_| \"arg block delivery copy failed\")?;"),
        "the copy must succeed with ? before any frame rewrite"
    );
    for (needle, label) in [
        (
            "entry_slot.switch_ctx = crate::arch::Context::new_user_thread(",
            "switch_ctx rebuild",
        ),
        (
            "entry_slot.tcb.context.rsp = layout.new_rsp;",
            "context rsp",
        ),
        (
            "entry_slot.tcb.context.rdi = layout.block_ptr;",
            "context rdi",
        ),
        ("entry_slot.tcb.context.rsi = len as u64;", "context rsi"),
        (
            "entry_slot.tcb.arg_block = [0; crate::sched::spawn::MAX_ARG_BLOCK];",
            "block zero",
        ),
        ("entry_slot.tcb.arg_block_len = 0;", "length clear"),
    ] {
        assert_eq!(
            window.matches(needle).count(),
            1,
            "{label} must be written at exactly one site"
        );
    }
    let switch_norm = normalized_ws(&window[switch_at..rsp_at]);
    assert!(
        switch_norm.contains("layout.new_rsp, layout.block_ptr, len as u64,"),
        "switch rebuild must seed RSP/RDI/RSI from the delivery layout"
    );
    let rewrite = &window[switch_at..clear_end];
    for forbidden in [
        "drop(",
        ".lock()",
        "vspace_thread_admission",
        "with_page_table_edit_locked",
        "return",
        "copy_to_user_in_vspace",
    ] {
        assert!(
            !rewrite.contains(forbidden),
            "no lock drop or release may sit inside the frame rewrite: {forbidden}"
        );
    }
    let closure = &window[edit_at..close_at];
    assert_eq!(
        closure.matches("THREADS[thread_idx].lock()").count(),
        1,
        "the EDIT closure must take the target THREAD lock exactly once"
    );
    assert!(
        !closure.contains("drop(")
            && !closure.contains("vspace_thread_admission_end")
            && !closure.contains("vspace_thread_admission_begin"),
        "no drop or admission release may sit inside the EDIT+THREAD hold"
    );
}

// Lane 1 Wave-16 (shell14): first argv CONSUMER. The wave-14/15
// producers carry a program-name block (init loader `b"virtio-blk\0"`
// for this driver) delivered at START as RDI=ptr / RSI=len, but the
// virtio-blk driver's `_start` previously underscore-ignored both
// scalars. These pins prove the entry now reads the pair, validates
// it (legacy zero pair returns untouched; any other pair must be
// non-null with length within the kernel MAX_ARG_BLOCK bound)
// before any dereference, and logs the delivered bytes through the
// driver's existing libveridian serial print path. Host execution
// of the driver is structurally blocked, so consumption is pinned
// at source level; the build gate is the driver cargo check.
// ---------------------------------------------------------------------

/// Wave-17 (shell15): the validation+log body moved into the
/// shared libveridian helper; the driver keeps only a tag-binding
/// wrapper. The window therefore anchors on the helper in
/// `libveridian/src/syscalls.rs` (beside `print`), ending at the
/// next wrapper.
fn shared_argv_window() -> String {
    let lib = crate::source_pins::read_anchor("libveridian/src/syscalls.rs");
    window_from(&lib, "pub fn log_delivered_argv(", "pub fn virtio_setup_queue(").to_owned()
}

/// Consumer pin: `_start` names both delivered scalars (no leading
/// underscores) and passes them to the argv logger; the bound it
/// validates against is the kernel MAX_ARG_BLOCK value, 256.
#[test]
fn virtio_blk_driver_start_reads_arg_pair_pin() {
    let drv = crate::source_pins::read_anchor("crates/virtio-blk-driver/src/main.rs");
    assert!(
        drv.contains("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64)"),
        "driver _start must name the delivered RDI/RSI pair"
    );
    assert!(
        !drv.contains("pub extern \"C\" fn _start(_arg0: u64, _arg1: u64)"),
        "driver _start must not underscore-ignore the delivered pair"
    );
    assert!(
        drv.contains("log_delivered_argv(arg_ptr, arg_len);"),
        "_start must pass the pair to the argv consumer"
    );
    assert_eq!(MAX_ARG_BLOCK, 256, "kernel delivered-block bound");
    // Wave-17 (shell15): the bound now comes from the single
    // libveridian mirror; the driver wrapper delegates under its
    // tag and declares no local copy.
    let lib = crate::source_pins::read_anchor("libveridian/src/syscalls.rs");
    assert!(
        lib.contains("pub const MAX_ARG_BLOCK: usize = 256;"),
        "libveridian must carry the single userspace MAX_ARG_BLOCK mirror"
    );
    assert!(
        !drv.contains("const MAX_ARG_BLOCK: usize = 256;"),
        "driver must not redeclare its own MAX_ARG_BLOCK mirror"
    );
    assert!(
        drv.contains("libveridian::syscalls::log_delivered_argv(\"[virtio-blk]\", arg_ptr, arg_len);"),
        "driver wrapper must delegate to the shared helper under its tag"
    );
}

/// Validation-before-deref pin: legacy zero-pair check first, then
/// the non-null/length-bound check (with only its invalid marker
/// logged), and only then the byte slice and the program-name log.
/// Wave-17: this order now lives in the shared libveridian helper
/// the driver delegates to.
#[test]
fn virtio_blk_driver_argv_validates_before_deref_pin() {
    let window = shared_argv_window();
    let zero_at = window
        .find("if arg_ptr == 0 && arg_len == 0 {")
        .expect("legacy zero-pair check must exist");
    let invalid_at = window
        .find("if arg_ptr == 0 || arg_len == 0 || arg_len > MAX_ARG_BLOCK as u64 {")
        .expect("ptr/length validation must exist");
    let invalid_log_at = window
        .find("print(\" invalid argv pair\\n\");")
        .expect("invalid pair must log only the invalid marker");
    let deref_at = window
        .find("core::slice::from_raw_parts(arg_ptr as *const u8, len)")
        .expect("validated bytes must be read as a slice");
    let name_log_at = window
        .find("print(name);")
        .expect("delivered program name must be logged");
    assert!(
        zero_at < invalid_at
            && invalid_at < invalid_log_at
            && invalid_log_at < deref_at
            && deref_at < name_log_at,
        "validation must precede any dereference and the name log"
    );
}

/// Zero-pair pin: between the zero-pair check and the validation
/// leg there is a bare return — no print, no dereference — so the
/// legacy (0, 0) entry behaves exactly as before. Consumption in
/// `_start` also sits after the provisioned-device probe prints,
/// leaving the silent non-provisioned shape untouched.
#[test]
fn virtio_blk_driver_zero_pair_untouched_pin() {
    let window = shared_argv_window();
    let zero_at = window
        .find("if arg_ptr == 0 && arg_len == 0 {")
        .expect("legacy zero-pair check must exist");
    let invalid_at = window
        .find("if arg_ptr == 0 || arg_len == 0 || arg_len > MAX_ARG_BLOCK as u64 {")
        .expect("ptr/length validation must exist");
    let zero_slice = &window[zero_at..invalid_at];
    assert!(
        zero_slice.contains("return;"),
        "zero pair must return immediately"
    );
    assert!(
        !zero_slice.contains("print(") && !zero_slice.contains("from_raw_parts"),
        "zero pair must not log or dereference"
    );

    let drv = crate::source_pins::read_anchor("crates/virtio-blk-driver/src/main.rs");
    let start_at = drv
        .find("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64)")
        .expect("_start must name the delivered pair");
    let start = &drv[start_at..];
    let active_at = start
        .find("ring-3 driver active")
        .expect("_start must keep its existing active print");
    let call_at = start
        .find("log_delivered_argv(arg_ptr, arg_len);")
        .expect("_start must consume the delivered pair");
    assert!(
        active_at < call_at,
        "argv consumption must follow the existing probe/active prints"
    );
}

/// Log pin: the delivered name goes out through the libveridian
/// serial print surface, with a non-UTF-8 fallback that still
/// logs without touching the bytes again. Wave-17: the tag and
/// fragments now live in the shared helper; the driver keeps its
/// existing `print` import for its other lines.
#[test]
fn virtio_blk_driver_argv_log_call_present_pin() {
    let drv = crate::source_pins::read_anchor("crates/virtio-blk-driver/src/main.rs");
    assert!(
        drv.contains("print, virtio_dma_map"),
        "driver must use its existing libveridian print import"
    );
    let window = shared_argv_window();
    assert!(
        window.contains("print(tag);"),
        "argv log must carry the caller tag"
    );
    assert!(
        window.contains("print(\" argv=\");"),
        "argv log must carry the argv prefix"
    );
    assert!(
        window.contains("print(name);"),
        "argv log must print the delivered program-name bytes"
    );
    assert!(
        window.contains("print(\" argv=<non-utf8>\\n\");"),
        "non-UTF-8 argv must log the fallback marker"
    );
}

// ---------------------------------------------------------------------
// Lane 3 proc16 (wave-17): exhaustive `arg_delivery_layout`
// oracle grid. The wave-13 geometry tests above pin admitted
// lengths at one aligned top and refuse a handful of bad tops;
// this grid pins EVERY cell of len x stack_top against an
// independent oracle computed here from the documented rule in
// `spawn::arg_delivery_layout` (block immediately below the
// stack top, 16-byte-aligned base, `new_rsp == block_ptr`,
// fail-closed `None` classes). The oracle uses its own literals
// and its own check order (kernel-half before generic
// non-canonical, underflow as `len > top` rather than
// `checked_sub`), so agreement is evidence, not transcription;
// a pin below ties the oracle literals to the production
// constants so a typo on either side fails loudly. Production
// checks `> USER_TOP` before `>= DIRECT_MAP_OFFSET`, so the
// kernel-half arm is subsumed there; the oracle checks
// kernel-half first purely so the documented refusal classes
// stay distinguishable — the union, hence the `Option`, is
// identical for every input. Length is checked before stack
// fit, so over-limit lengths classify as LenOverLimit even
// under a too-small top.
// ---------------------------------------------------------------------

/// Oracle literals, restated from the documented constants in
/// `kernel/src/sched/spawn.rs` (pinned equal to production by
/// the grid test, so they cannot silently drift apart).
const ORACLE_MAX_ARG_BLOCK: usize = 256;
const ORACLE_USER_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;
const ORACLE_DIRECT_MAP: u64 = 0xFFFF_8000_0000_0000;

/// Documented refusal/delivery classes of the layout rule, in
/// oracle check order. Every class must be exercised by the
/// grid at least once (asserted in the test).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OracleClass {
    LenZero,
    LenOverLimit,
    TopZero,
    KernelHalf,
    NonCanonical,
    Underflow,
    AlignedZero,
    Deliver,
}

impl OracleClass {
    fn name(self) -> &'static str {
        match self {
            OracleClass::LenZero => "len-zero",
            OracleClass::LenOverLimit => "len-over-limit",
            OracleClass::TopZero => "top-zero",
            OracleClass::KernelHalf => "kernel-half",
            OracleClass::NonCanonical => "non-canonical",
            OracleClass::Underflow => "underflow",
            OracleClass::AlignedZero => "aligned-zero",
            OracleClass::Deliver => "deliver",
        }
    }

    fn slot(self) -> usize {
        match self {
            OracleClass::LenZero => 0,
            OracleClass::LenOverLimit => 1,
            OracleClass::TopZero => 2,
            OracleClass::KernelHalf => 3,
            OracleClass::NonCanonical => 4,
            OracleClass::Underflow => 5,
            OracleClass::AlignedZero => 6,
            OracleClass::Deliver => 7,
        }
    }
}

/// Independent oracle: returns the documented class plus the
/// expected `(block_ptr, new_rsp)` pair on delivery.
fn oracle_arg_delivery(stack_top: u64, len: usize) -> (OracleClass, Option<(u64, u64)>) {
    if len == 0 {
        return (OracleClass::LenZero, None);
    }
    if len > ORACLE_MAX_ARG_BLOCK {
        return (OracleClass::LenOverLimit, None);
    }
    if stack_top == 0 {
        return (OracleClass::TopZero, None);
    }
    if stack_top >= ORACLE_DIRECT_MAP {
        return (OracleClass::KernelHalf, None);
    }
    if stack_top > ORACLE_USER_TOP {
        return (OracleClass::NonCanonical, None);
    }
    if len as u64 > stack_top {
        return (OracleClass::Underflow, None);
    }
    let base = (stack_top - len as u64) & !15u64;
    if base == 0 {
        return (OracleClass::AlignedZero, None);
    }
    (OracleClass::Deliver, Some((base, base)))
}

/// Exhaustive grid: lens {0,1,2,15,16,17,255,256,257,4096} x
/// tops {page-aligned top and top-1/-8/-16, kernel-half, 0,
/// canonical-max and canonical-max+1, plus two small tops
/// derived from the fit arms — 0x10 underflows for len >= 17
/// and aligns to zero below that, 0x100 aligns to zero at
/// len 255/256}. 100 cells; hand-derived delivery count is
/// 7 admitted lens x 4 page tops (28) + 7 at canonical-max
/// (7) + 5 at 0x100 (lens 1,2,15,16,17) = 40 `Some`, 60 `None`.
#[test]
fn arg_block_delivery_layout_oracle_grid() {
    // Oracle literals must be the production constants.
    assert_eq!(ORACLE_MAX_ARG_BLOCK, MAX_ARG_BLOCK, "oracle MAX drifted");
    assert_eq!(
        ORACLE_USER_TOP,
        crate::spawn::USER_CANONICAL_TOP,
        "oracle user-top drifted"
    );
    assert_eq!(
        ORACLE_DIRECT_MAP,
        crate::spawn::DIRECT_MAP_OFFSET,
        "oracle direct-map drifted"
    );

    // Hand-computed spot pins, independent of the oracle fn.
    let spot = arg_delivery_layout(0x1000, 1).expect("page top len 1 delivers");
    assert_eq!((spot.block_ptr, spot.new_rsp), (0xFF0, 0xFF0));
    let spot = arg_delivery_layout(0x1000, 16).expect("page top len 16 delivers");
    assert_eq!((spot.block_ptr, spot.new_rsp), (0xFF0, 0xFF0));
    let spot = arg_delivery_layout(ORACLE_USER_TOP, 1).expect("canonical-max delivers");
    assert_eq!(
        (spot.block_ptr, spot.new_rsp),
        (0x0000_7FFF_FFFF_FFF0, 0x0000_7FFF_FFFF_FFF0)
    );
    assert!(
        arg_delivery_layout(ORACLE_USER_TOP + 1, 1).is_none(),
        "canonical-max + 1 must refuse"
    );
    let spot = arg_delivery_layout(0x100, 16).expect("small top len 16 delivers");
    assert_eq!((spot.block_ptr, spot.new_rsp), (0xF0, 0xF0));
    assert!(
        arg_delivery_layout(0x100, 255).is_none(),
        "aligned base of zero must refuse"
    );

    let lens: [usize; 10] = [0, 1, 2, 15, 16, 17, 255, 256, 257, 4096];
    let tops: [(&str, u64); 10] = [
        ("page-top", 0x1000),
        ("page-top-1", 0xFFF),
        ("page-top-8", 0xFF8),
        ("page-top-16", 0xFF0),
        ("kernel-half", 0xFFFF_8000_0000_1000),
        ("zero", 0),
        ("canonical-max", ORACLE_USER_TOP),
        ("canonical-max+1", ORACLE_USER_TOP + 1),
        ("small-underflow-top", 0x10),
        ("small-align-zero-top", 0x100),
    ];

    let mut seen = [false; 8];
    let mut cells = 0usize;
    let mut deliveries = 0usize;
    for len in lens {
        for (top_name, top) in tops {
            cells += 1;
            let (class, expected) = oracle_arg_delivery(top, len);
            seen[class.slot()] = true;
            let actual = arg_delivery_layout(top, len);
            match expected {
                None => assert!(
                    actual.is_none(),
                    "len={len} top={top_name} ({top:#x}): oracle class {} must refuse, got Some",
                    class.name()
                ),
                Some((want_ptr, want_rsp)) => {
                    deliveries += 1;
                    let layout = actual.unwrap_or_else(|| {
                        panic!(
                            "len={len} top={top_name} ({top:#x}): oracle class {} must deliver",
                            class.name()
                        )
                    });
                    assert_eq!(
                        (layout.block_ptr, layout.new_rsp),
                        (want_ptr, want_rsp),
                        "len={len} top={top_name} ({top:#x}): layout must equal oracle"
                    );
                    assert_eq!(layout.block_ptr & 15, 0, "base must be 16-aligned");
                    assert_eq!(layout.new_rsp, layout.block_ptr, "RSP must be block base");
                    assert!(layout.block_ptr > 0, "base must be nonzero");
                    assert!(
                        layout.block_ptr + len as u64 <= top,
                        "block must fit below the top"
                    );
                    assert!(
                        top - (layout.block_ptr + len as u64) < 16,
                        "padding below the top must stay under 16 bytes"
                    );
                }
            }
        }
    }
    assert_eq!(cells, 100, "grid must cover 10 lens x 10 tops");
    assert_eq!(deliveries, 40, "hand-derived delivery count must hold (see doc)");
    for (slot, hit) in seen.iter().enumerate() {
        let class = match slot {
            0 => OracleClass::LenZero,
            1 => OracleClass::LenOverLimit,
            2 => OracleClass::TopZero,
            3 => OracleClass::KernelHalf,
            4 => OracleClass::NonCanonical,
            5 => OracleClass::Underflow,
            6 => OracleClass::AlignedZero,
            _ => OracleClass::Deliver,
        };
        assert!(
            hit,
            "grid must exercise oracle arm {} at least once",
            class.name()
        );
    }
}

// ---------------------------------------------------------------------
// Lane 1 Wave-17 (shell15): shared argv-consume helper + second
// consumer. The wave-16 driver-local validation+log body is now
// the shared `libveridian::syscalls::log_delivered_argv` helper
// (tag, arg_ptr, arg_len), validating against the single
// libveridian `MAX_ARG_BLOCK` mirror of the kernel 256 bound.
// The virtio-blk driver delegates through a tag-binding wrapper
// (byte-identical output); the registry `_start` is the second
// consumer, logging the `b"agent\0"` block `spawn_agent` delivers.
// Wave-18 (shell16): llm_agent / vision_agent become the third
// and fourth consumers, each under its own existing print tag.
// Host execution of the guests is structurally blocked, so
// consumption is pinned at source level; build gates are the
// libveridian / registry / driver / agent cargo checks.
// ---------------------------------------------------------------------

/// Helper-shape pin: the shared helper exists in
/// `libveridian/src/syscalls.rs` with the tag-first signature, is
/// the only place the userspace mirror bound is declared, and its
/// validation legs run in zero-pair / invalid-pair / log / deref
/// order (the invalid pair is logged, never dereferenced).
#[test]
fn shared_argv_helper_exists_single_const_validation_order_pin() {
    let lib = crate::source_pins::read_anchor("libveridian/src/syscalls.rs");
    assert!(
        lib.contains("pub fn log_delivered_argv(tag: &str, arg_ptr: u64, arg_len: u64) {"),
        "shared helper must take (tag, arg_ptr, arg_len)"
    );
    assert_eq!(
        lib.matches("pub const MAX_ARG_BLOCK: usize = 256;").count(),
        1,
        "libveridian must declare the single userspace MAX_ARG_BLOCK mirror"
    );
    let window = shared_argv_window();
    let zero_at = window
        .find("if arg_ptr == 0 && arg_len == 0 {")
        .expect("legacy zero-pair check must exist in the helper");
    let invalid_at = window
        .find("if arg_ptr == 0 || arg_len == 0 || arg_len > MAX_ARG_BLOCK as u64 {")
        .expect("helper must validate against the libveridian bound");
    let invalid_log_at = window
        .find("print(\" invalid argv pair\\n\");")
        .expect("invalid pair must log only the invalid marker");
    let deref_at = window
        .find("core::slice::from_raw_parts(arg_ptr as *const u8, len)")
        .expect("validated bytes must be read as a slice");
    let name_log_at = window
        .find("print(name);")
        .expect("delivered program name must be logged");
    assert!(
        zero_at < invalid_at
            && invalid_at < invalid_log_at
            && invalid_log_at < deref_at
            && deref_at < name_log_at,
        "helper validation must precede any dereference and the name log"
    );
    assert!(
        window.contains("print(tag);"),
        "helper must log under the caller-supplied tag"
    );
}

/// Registry consumer pin: `_start` names the delivered pair and
/// routes it to the shared helper under the `[registry]` tag
/// before the initial blocking receive; no local bound mirror.
#[test]
fn registry_start_consumes_delivered_argv_pin() {
    let reg = crate::source_pins::read_anchor("registry/src/main.rs");
    assert!(
        reg.contains("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {"),
        "registry _start must name the delivered RDI/RSI pair"
    );
    assert!(
        !reg.contains("pub extern \"C\" fn _start() -> ! {"),
        "registry _start must no longer ignore the delivered pair"
    );
    let call_at = reg
        .find("log_delivered_argv(\"[registry]\", arg_ptr, arg_len);")
        .expect("registry must consume the pair via the shared helper");
    let recv_at = reg
        .find("ipc_receive(endpoint, &mut out);")
        .expect("registry must keep its initial receive");
    assert!(
        call_at < recv_at,
        "argv consumption must precede the blocking initial receive"
    );
    assert!(
        !reg.contains("const MAX_ARG_BLOCK"),
        "registry must use the libveridian bound, not a local mirror"
    );
    assert!(
        !reg.contains("from_raw_parts"),
        "registry must not dereference the pair itself; the helper validates"
    );
}

/// Driver delegation pin (truthful wave-17 shape): the driver
/// keeps only its tag-binding wrapper — validation and the byte
/// slice live in the shared helper, and no local bound remains.
#[test]
fn virtio_blk_driver_delegates_shared_argv_helper_pin() {
    let drv = crate::source_pins::read_anchor("crates/virtio-blk-driver/src/main.rs");
    assert!(
        drv.contains("fn log_delivered_argv(arg_ptr: u64, arg_len: u64) {"),
        "driver must keep its tag-binding wrapper name"
    );
    assert!(
        drv.contains("libveridian::syscalls::log_delivered_argv(\"[virtio-blk]\", arg_ptr, arg_len);"),
        "driver wrapper must delegate to the shared helper"
    );
    assert!(
        !drv.contains("const MAX_ARG_BLOCK"),
        "driver must not redeclare the bound; the libveridian mirror is single"
    );
    assert!(
        !drv.contains("from_raw_parts(arg_ptr"),
        "driver must not dereference the pair itself; the helper validates"
    );
}

/// Consumers pin (wave-18 flip of the wave-17 stays-no-arg pin):
/// llm_agent and vision_agent now name the delivered pair and
/// consume it via the shared helper under their own existing
/// print tags (`[llm_agent]` / `[vision_agent]`, the prefixes
/// every `print` in each `_start` already used), placed before
/// the first IPC call/receive of the main flow — mirroring the
/// registry placement before its initial receive. The driver
/// and registry delegations must still hold.
#[test]
fn llm_vision_starts_consume_delivered_argv_pin() {
    for (path, tag) in [
        ("llm_agent/src/main.rs", "[llm_agent]"),
        ("vision_agent/src/main.rs", "[vision_agent]"),
    ] {
        let src = crate::source_pins::read_anchor(path);
        assert!(
            src.contains("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {"),
            "{path} _start must name the delivered RDI/RSI pair"
        );
        assert!(
            !src.contains("pub extern \"C\" fn _start() -> ! {"),
            "{path} _start must no longer ignore the delivered pair"
        );
        let call_at = src
            .find(&format!(
                "libveridian::syscalls::log_delivered_argv(\"{tag}\", arg_ptr, arg_len);"
            ))
            .expect("agent must consume the pair via the shared helper under its print tag");
        let start_at = src
            .find("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {")
            .expect("agent _start with the delivered pair must exist");
        assert!(
            call_at > start_at,
            "{path} argv consumption must be inside _start"
        );
        let after_start = &src[start_at..];
        let first_ipc_at = ["ipc_receive(", "ipc_call("]
            .iter()
            .filter_map(|needle| after_start.find(needle))
            .min()
            .expect("agent main flow must keep an IPC call/receive");
        assert!(
            call_at - start_at < first_ipc_at,
            "{path} argv consumption must precede the first IPC call/receive"
        );
        assert!(
            !src.contains("const MAX_ARG_BLOCK"),
            "{path} must use the libveridian bound, not a local mirror"
        );
    }
    let reg = crate::source_pins::read_anchor("registry/src/main.rs");
    assert!(
        reg.contains("log_delivered_argv(\"[registry]\", arg_ptr, arg_len);"),
        "registry must still delegate to the shared helper"
    );
    let drv = crate::source_pins::read_anchor("crates/virtio-blk-driver/src/main.rs");
    assert!(
        drv.contains("libveridian::syscalls::log_delivered_argv(\"[virtio-blk]\", arg_ptr, arg_len);"),
        "driver must still delegate to the shared helper"
    );
}

// ---------------------------------------------------------------------
// Lane 3 proc17: cross-module bound-constant agreement pins. The
// spawn admission bounds are declared once in
// `kernel/src/sched/spawn.rs` (`USER_CANONICAL_TOP`,
// `DIRECT_MAP_OFFSET`, `MAX_ARG_BLOCK`) and mirrored by spelling in
// the mm canonical sources, the syscall abi/sysarg mirrors, and the
// single libveridian userspace mirror. These pins assert every
// production spelling agrees with the spawn definitions, that the
// arch syscall entry and the virtio-blk driver declare none of them,
// and that no second independent 256/top literal disputes the bound
// in the START path (CONFIGURE carriage, START arm, scheduler
// delivery, TCB storage). Unrelated 256s (PML4 half indices in
// `mm/vmm.rs`, the SYS_PRINT chunk buffer) are outside those windows
// and stay unpinned here.
// ---------------------------------------------------------------------

/// Every production spelling of the three spawn bounds agrees with
/// the `spawn.rs` definitions, at both the compiled-constant level
/// and the source-spelling level (one declaration per site).
#[test]
fn bound_constants_agree_with_spawn_definitions_pin() {
    assert_eq!(
        crate::spawn::USER_CANONICAL_TOP,
        0x0000_7FFF_FFFF_FFFF,
        "spawn USER_CANONICAL_TOP value"
    );
    assert_eq!(
        crate::spawn::DIRECT_MAP_OFFSET,
        0xFFFF_8000_0000_0000,
        "spawn DIRECT_MAP_OFFSET value"
    );
    assert_eq!(crate::spawn::MAX_ARG_BLOCK, 256, "spawn MAX_ARG_BLOCK value");
    assert!(
        crate::spawn::USER_CANONICAL_TOP < crate::spawn::DIRECT_MAP_OFFSET,
        "user top must stay below the direct map"
    );

    let spawn = crate::source_pins::read_anchor("kernel/src/sched/spawn.rs");
    assert_eq!(
        spawn
            .matches("pub const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;")
            .count(),
        1,
        "spawn.rs must declare USER_CANONICAL_TOP exactly once"
    );
    assert_eq!(
        spawn
            .matches("pub const DIRECT_MAP_OFFSET: u64 = 0xFFFF_8000_0000_0000;")
            .count(),
        1,
        "spawn.rs must declare DIRECT_MAP_OFFSET exactly once"
    );
    assert_eq!(
        spawn.matches("pub const MAX_ARG_BLOCK: usize = 256;").count(),
        1,
        "spawn.rs must declare MAX_ARG_BLOCK exactly once"
    );
    assert!(
        spawn.contains("entry <= USER_CANONICAL_TOP && entry < DIRECT_MAP_OFFSET"),
        "spawn entry shape must gate on its own two bound names"
    );

    let user_range = crate::source_pins::read_anchor("kernel/src/mm/user_range.rs");
    assert_eq!(
        user_range
            .matches("pub const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;")
            .count(),
        1,
        "mm user_range must mirror the spawn top exactly once"
    );
    let address = crate::source_pins::read_anchor("kernel/src/mm/address.rs");
    assert_eq!(
        address
            .matches("pub const DIRECT_MAP_OFFSET: u64 = 0xFFFF_8000_0000_0000;")
            .count(),
        1,
        "mm address must mirror the spawn direct-map offset exactly once"
    );
    let vmm = crate::source_pins::read_anchor("kernel/src/mm/vmm.rs");
    assert!(
        vmm.contains("use super::address::{DIRECT_MAP_OFFSET"),
        "vmm must consume the mm address DIRECT_MAP_OFFSET, not a local spelling"
    );

    let abi = crate::source_pins::read_anchor("kernel/src/syscall/abi.rs");
    assert_eq!(
        abi.matches("const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;")
            .count(),
        1,
        "syscall abi must mirror the spawn top exactly once"
    );
    let sysarg = crate::source_pins::read_anchor("kernel/src/syscall/sysarg.rs");
    assert_eq!(
        sysarg
            .matches("pub const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;")
            .count(),
        1,
        "syscall sysarg must mirror the spawn top exactly once"
    );
    let dispatch = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert!(
        dispatch.contains("sysarg::USER_CANONICAL_TOP == abi::USER_CANONICAL_TOP"),
        "dispatch const asserts must keep the sysarg/abi tops equal"
    );
    assert!(
        dispatch.contains("sysarg::USER_CANONICAL_TOP == crate::mm::user_range::USER_CANONICAL_TOP"),
        "dispatch const asserts must keep sysarg tied to the mm top"
    );

    let lib = crate::source_pins::read_anchor("libveridian/src/syscalls.rs");
    assert_eq!(
        lib.matches("pub const MAX_ARG_BLOCK: usize = 256;").count(),
        1,
        "libveridian must declare the single userspace MAX_ARG_BLOCK mirror"
    );
}

/// The arch syscall entry declares none of the three bounds (it is a
/// trampoline/dispatcher tail with no bound literal), and the
/// virtio-blk driver declares no local bound mirror — it delegates
/// to the single libveridian mirror through the shared helper.
#[test]
fn arch_entry_and_virtio_declare_no_bound_spelling_pin() {
    let entry = crate::source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    for needle in [
        "USER_CANONICAL_TOP",
        "DIRECT_MAP_OFFSET",
        "MAX_ARG_BLOCK",
        "0x0000_7FFF",
        "0xFFFF_8000",
    ] {
        assert!(
            !entry.contains(needle),
            "arch syscall entry must not spell the spawn bound {needle:?}"
        );
    }

    let drv = crate::source_pins::read_anchor("crates/virtio-blk-driver/src/main.rs");
    for needle in [
        "const MAX_ARG_BLOCK",
        "USER_CANONICAL_TOP",
        "DIRECT_MAP_OFFSET",
        "0x0000_7FFF",
        "0xFFFF_8000",
    ] {
        assert!(
            !drv.contains(needle),
            "virtio-blk driver must not declare the spawn bound {needle:?}"
        );
    }
    assert!(
        drv.contains("libveridian::syscalls::log_delivered_argv(\"[virtio-blk]\", arg_ptr, arg_len);"),
        "driver must delegate argv validation to the libveridian mirror"
    );
}

/// No second independent bound literal in the START path: the
/// CONFIGURE carriage arm sizes and gates through
/// `spawn::MAX_ARG_BLOCK` / `validate_arg_block_len`, the START arm
/// only funnels into `start_thread_identity`, scheduler delivery
/// lays out and clears through the spawn helpers, and TCB storage
/// is sized by `super::spawn::MAX_ARG_BLOCK`. None of those windows
/// may spell `256` or either bound hex literal.
#[test]
fn start_path_delegates_to_spawn_bound_no_second_literal_pin() {
    let dispatch = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let cfg_at = dispatch
        .find("SYS_TCB_CONFIGURE =>")
        .expect("SYS_TCB_CONFIGURE arm must exist");
    let cfg_rest = &dispatch[cfg_at..];
    let cfg_end = cfg_rest
        .find("SYS_TCB_START =>")
        .expect("SYS_TCB_START arm must follow SYS_TCB_CONFIGURE");
    let cfg_arm = &cfg_rest[..cfg_end];
    assert!(
        cfg_arm.contains("crate::sched::spawn::MAX_ARG_BLOCK"),
        "CONFIGURE carriage must size its block from the spawn bound"
    );
    assert!(
        cfg_arm.contains("crate::sched::spawn::validate_arg_block_len("),
        "CONFIGURE carriage must gate length through the spawn helper"
    );
    for needle in ["256", "0x0000_7FFF", "0xFFFF_8000"] {
        assert!(
            !cfg_arm.contains(needle),
            "CONFIGURE arm must not spell a second bound literal {needle:?}"
        );
    }

    let start_at = dispatch
        .find("SYS_TCB_START =>")
        .expect("SYS_TCB_START arm must exist");
    let start_rest = &dispatch[start_at..];
    let start_end = start_rest
        .find("SYS_THREAD_ID =>")
        .expect("SYS_THREAD_ID arm must follow SYS_TCB_START");
    let start_arm = &start_rest[..start_end];
    assert!(
        start_arm.contains("scheduler::start_thread_identity("),
        "START arm must funnel into the scheduler start identity path"
    );
    for needle in ["256", "0x0000_7FFF", "0xFFFF_8000"] {
        assert!(
            !start_arm.contains(needle),
            "START arm must not spell a second bound literal {needle:?}"
        );
    }

    let sched = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let delivery = deliver_fn_window(&sched);
    assert!(
        delivery.contains("crate::sched::spawn::arg_delivery_layout("),
        "delivery must lay out through the spawn helper"
    );
    assert!(
        delivery.contains("crate::sched::spawn::MAX_ARG_BLOCK"),
        "delivery clear must size from the spawn bound"
    );
    for needle in ["256", "0x0000_7FFF", "0xFFFF_8000"] {
        assert!(
            !delivery.contains(needle),
            "delivery window must not spell a second bound literal {needle:?}"
        );
    }

    let tcb = crate::source_pins::read_anchor("kernel/src/sched/tcb.rs");
    assert!(
        tcb.contains("[u8; super::spawn::MAX_ARG_BLOCK]"),
        "TCB arg storage must size from the spawn bound"
    );
    assert!(
        !tcb.contains("256"),
        "TCB storage must not spell a second 256 literal"
    );
}

// ---------------------------------------------------------------------
// Lane 3 proc18: exhaustive arg-block length sweep + CONFIGURE argv
// funnel branch enumeration. `validate_arg_block_len` is the pre-copy
// gate the CONFIGURE arm runs on `frame.r12` before any byte moves;
// its only prior coverage was four boundary points (0, 1, cap,
// cap + 1). This section pins the compiled bound first, derives an
// independent oracle from the production body (empty refuses
// `EmptyArgBlock`, over-limit refuses `ArgBlockTooLarge`, otherwise
// admits), then sweeps every length in `0..=300` plus the named
// boundaries and the `usize` extremes against that oracle. The
// pointer half of the arm's pair predicate (`r9 == 0` refuses when
// carried) has no length-function surface, so it is pinned at the
// source level in the funnel enumeration below, together with every
// refusal exit between the length gate and the TCB store.
// ---------------------------------------------------------------------

/// Independent oracle for the length leg, derived from the
/// `validate_arg_block_len` body (empty-check first, then the
/// `MAX_ARG_BLOCK` comparison). The limit here is the literal the
/// sweep pins the compiled constant against, so a silent bound
/// change breaks the constant pin before the sweep can agree with
/// itself.
const ORACLE_ARG_LIMIT: usize = 256;

fn oracle_arg_block_len(len: usize) -> Result<(), SpawnError> {
    if len == 0 {
        Err(SpawnError::EmptyArgBlock)
    } else if len > ORACLE_ARG_LIMIT {
        Err(SpawnError::ArgBlockTooLarge)
    } else {
        Ok(())
    }
}

/// Pair oracle mirroring the CONFIGURE arm's carriage predicate and
/// check order: the zero pair carries nothing (no length gate runs);
/// a carried empty block refuses at the length leg; an over-limit
/// length refuses before the null-pointer check is reached; a null
/// pointer with an admissible length refuses last. The null refusal
/// has no `SpawnError` (the arm returns `u64::MAX` directly), so it
/// is modeled with the `InvalidCap` sentinel: any `Err` outcome, and
/// specifically never `Ok`.
fn oracle_arg_pair(ptr: u64, len: usize) -> Option<Result<(), SpawnError>> {
    if ptr == 0 && len == 0 {
        return None;
    }
    if let Err(err) = oracle_arg_block_len(len) {
        return Some(Err(err));
    }
    if ptr == 0 {
        return Some(Err(SpawnError::InvalidCap));
    }
    Some(Ok(()))
}

#[test]
fn arg_block_len_exhaustive_sweep_matches_oracle_pin() {
    // Pin the compiled constant first: the oracle literal and the
    // production bound must agree before any sweep result means
    // anything.
    assert_eq!(
        MAX_ARG_BLOCK, ORACLE_ARG_LIMIT,
        "compiled MAX_ARG_BLOCK must equal the oracle limit 256"
    );
    assert_eq!(crate::spawn::MAX_ARG_BLOCK, 256, "spawn MAX_ARG_BLOCK value");
    // Pin the body shape the oracle was derived from: empty check,
    // then over-limit check, in that order, before `Ok`.
    let spawn_src = crate::source_pins::read_anchor("kernel/src/sched/spawn.rs");
    let body = window_from(
        &spawn_src,
        "pub const fn validate_arg_block_len(",
        "pub fn validate_args(",
    );
    let empty_at = body.find("if len == 0").expect("empty leg must exist");
    let empty_err_at = body.find("SpawnError::EmptyArgBlock").expect("empty error");
    let large_at = body
        .find("if len > MAX_ARG_BLOCK")
        .expect("over-limit leg must exist");
    let large_err_at = body
        .find("SpawnError::ArgBlockTooLarge")
        .expect("over-limit error");
    assert!(
        empty_at < empty_err_at && empty_err_at < large_at && large_at < large_err_at,
        "length-leg order must be empty refusal, then over-limit refusal"
    );
    // The slice leg delegates to the length leg over `args.len()`,
    // so the behavioral slice checks below exercise the same gate.
    let args_body = window_from(
        &spawn_src,
        "pub fn validate_args(",
        "/// START-delivery layout",
    );
    assert!(
        args_body.contains("validate_arg_block_len(args.len())"),
        "slice leg must delegate to the length leg"
    );

    // Exhaustive core sweep plus named boundaries and extremes.
    let mut checked = 0usize;
    let mut sweep = |len: usize| {
        assert_eq!(
            validate_arg_block_len(len),
            oracle_arg_block_len(len),
            "length leg must match the oracle at len {len}"
        );
        checked += 1;
    };
    for len in 0..=300usize {
        sweep(len);
    }
    for len in [
        255usize,
        256,
        257,
        511,
        512,
        4096,
        4097,
        usize::MAX - 1,
        usize::MAX,
    ] {
        sweep(len);
    }
    assert_eq!(checked, 301 + 9, "sweep must cover the full stated set");

    // Error identity at the representatives: each fault class keeps
    // its own variant and its own `spn-` reason.
    assert_eq!(
        validate_arg_block_len(0),
        Err(SpawnError::EmptyArgBlock),
        "zero length refuses empty"
    );
    assert_eq!(
        SpawnError::EmptyArgBlock.reason(),
        "spn-empty-args",
        "empty reason spelling"
    );
    for len in [257usize, 511, 4097, usize::MAX] {
        assert_eq!(
            validate_arg_block_len(len),
            Err(SpawnError::ArgBlockTooLarge),
            "over-limit length {len} refuses typed"
        );
    }
    assert_eq!(
        SpawnError::ArgBlockTooLarge.reason(),
        "spn-args-too-large",
        "over-limit reason spelling"
    );
    assert_ne!(
        SpawnError::EmptyArgBlock, SpawnError::ArgBlockTooLarge,
        "empty and over-limit faults must stay distinct"
    );

    // Slice leg agrees with the oracle wherever a real slice of that
    // length is allocatable; the extremes stay on the length leg,
    // which is the form the pointer/length door gates on.
    for len in [0usize, 1, 255, 256, 257, 300, 511, 512, 4096, 4097] {
        let args = vec![0xA5u8; len];
        assert_eq!(
            validate_args(&args),
            oracle_arg_block_len(len),
            "slice leg must match the oracle at len {len}"
        );
    }

    // Pair table: the arm's ptr/len predicate in production order.
    // The zero pair carries nothing; carried-empty and over-limit
    // refuse at the length leg (over-limit before the null check);
    // null-with-admissible-length is the arm-only refusal.
    assert_eq!(oracle_arg_pair(0, 0), None, "zero pair = no carriage");
    assert_eq!(
        oracle_arg_pair(0x401_000, 0),
        Some(Err(SpawnError::EmptyArgBlock)),
        "carried empty refuses at the length leg"
    );
    assert_eq!(
        oracle_arg_pair(0, 257),
        Some(Err(SpawnError::ArgBlockTooLarge)),
        "over-limit refuses before the null-pointer check"
    );
    assert_ne!(
        oracle_arg_pair(0, 5),
        Some(Ok(())),
        "null pointer with admissible length must refuse"
    );
    assert_eq!(
        oracle_arg_pair(0x401_000, 5),
        Some(Ok(())),
        "non-null pointer with admissible length admits"
    );
    assert_eq!(
        oracle_arg_pair(0x401_000, 256),
        Some(Ok(())),
        "exactly-at-limit carried block admits"
    );
}

/// Funnel branch enumeration (proc18): every refusal exit inside the
/// CONFIGURE argv window — from the `arg_block_carried` guard through
/// the full door-form re-validation, i.e. length gate, null-pointer
/// check, caller resolution, the EDIT-held stored-plan copy-in, its
/// three post-copy outcome checks, and the door-form admission —
/// must return `u64::MAX` before any later stage runs, and no exit
/// in the window may store into the target TCB. The TCB store itself
/// must exist exactly once, inside the identity-commit `Ok` branch,
/// after the window closes; the commit `Err` branch must store
/// nothing. Named exits, in production order:
///
/// - E1 length gate (`validate_arg_block_len`) refuses;
/// - E2 null arg-block pointer with admissible length refuses;
/// - E3 no current caller thread refuses (before EDIT is taken);
/// - E4 caller thread not found under EDIT refuses;
/// - E5 caller has no VSpace root refuses;
/// - E6 stored-plan copy-in error refuses;
/// - E7 full door-form admission (`validate_entry_args_and_caps`)
///   refuses.
#[test]
fn arg_block_configure_funnel_refusal_exits_pin() {
    let syscall = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = window_from(&syscall, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
    let carried_at = arm
        .find("let arg_block_carried = !(frame.r9 == 0 && frame.r12 == 0);")
        .expect("argv funnel must open with the zero-pair carriage guard");
    let cspace_at = arm
        .find("let cspace_root_override")
        .expect("argv funnel must close before the cspace override");
    assert!(
        carried_at < cspace_at,
        "argv funnel window must be well-formed"
    );
    let funnel = &arm[carried_at..cspace_at];

    // Named refusal anchors in strict production order. Each search
    // resumes after the previous anchor, so a reordered, dropped, or
    // duplicated stage breaks the chain.
    let mut cursor = 0usize;
    let mut next = |needle: &str, what: &str| {
        let at = funnel[cursor..]
            .find(needle)
            .unwrap_or_else(|| panic!("argv funnel must contain {what}"));
        cursor += at + needle.len();
        cursor - needle.len()
    };
    let e1_at = next(
        "spawn::validate_arg_block_len(frame.r12 as usize)",
        "E1 length gate",
    );
    let e2_gate_at = next("if frame.r9 == 0 {", "E2 null-pointer check");
    let e2_msg_at = next(
        "arg-block ptr is null with non-zero length",
        "E2 null-pointer refusal message",
    );
    let len_assign_at = next(
        "arg_block_len = frame.r12 as usize;",
        "local length assignment after E1/E2",
    );
    let e3_at = next("scheduler::current_thread_idx()", "E3 caller resolution");
    let e3_msg_at = next("no current thread", "E3 refusal message");
    let edit_at = next("with_page_table_edit_locked", "EDIT span for copy-in");
    let threads_at = next("with_tcb_mut(caller_idx", "caller THREADS hold");
    let copy_at = next(
        "usercopy::copy_from_user_in_vspace(",
        "stored-plan copy-in under EDIT",
    );
    let capture_at = next("copy_err = Some(err)", "copy error capture under EDIT");
    let e4_at = next("if !caller_thread_found {", "E4 caller-found check");
    let e5_at = next("if caller_no_vspace {", "E5 caller-vspace check");
    let e6_at = next("if let Some(err) = copy_err {", "E6 copy-error check");
    let e7_at = next(
        "spawn::validate_entry_args_and_caps(",
        "E7 full door-form admission",
    );
    assert!(
        e1_at < e2_gate_at
            && e2_gate_at < e2_msg_at
            && e2_msg_at < len_assign_at
            && len_assign_at < e3_at
            && e3_at < e3_msg_at
            && e3_msg_at < edit_at
            && edit_at < threads_at
            && threads_at < copy_at
            && copy_at < capture_at
            && capture_at < e4_at
            && e4_at < e5_at
            && e5_at < e6_at
            && e6_at < e7_at,
        "funnel order must be E1 len gate, E2 null ptr, length assign, E3 caller, \
         EDIT-held copy with capture, then E4/E5/E6 post-copy checks, then E7 door-form"
    );

    // Exactly seven refusal returns in the window (E1-E7), one per
    // named exit; no other early return hides in the funnel.
    assert_eq!(
        funnel.matches("return u64::MAX;").count(),
        7,
        "argv funnel must hold exactly the seven named refusal exits E1-E7"
    );
    // Each refusal slice (anchor to next stage) must contain its
    // return, so no refusal can fall through into a later stage.
    let slices: [(&str, &str); 7] = [
        ("E1 length gate", &funnel[e1_at..e2_gate_at]),
        ("E2 null pointer", &funnel[e2_gate_at..len_assign_at]),
        ("E3 no current thread", &funnel[e3_at..edit_at]),
        ("E4 caller not found", &funnel[e4_at..e5_at]),
        ("E5 caller no vspace", &funnel[e5_at..e6_at]),
        ("E6 copy error", &funnel[e6_at..e7_at]),
        ("E7 door-form admission", &funnel[e7_at..]),
    ];
    for (name, slice) in slices {
        assert_eq!(
            slice.matches("return u64::MAX;").count(),
            1,
            "{name} slice must contain exactly its own refusal return"
        );
    }
    // No TCB store anywhere in the funnel window: refusal (and even
    // full funnel admission) stores nothing; the store waits for
    // the identity commit below.
    assert!(
        !funnel.contains("tcb.arg_block"),
        "no refusal exit in the argv funnel may store into the target TCB"
    );
    // Whole-arm store discipline: exactly one block store and one
    // length store, adjacent, inside the commit Ok branch only.
    let commit_at = arm
        .find("configure_user_thread_identity_checked(")
        .expect("identity commit must exist");
    let ok_at = arm[commit_at..]
        .find("Ok(()) => {")
        .expect("commit Ok branch must exist")
        + commit_at;
    let err_at = arm[ok_at..]
        .find("Err(err) => {")
        .expect("commit Err branch must exist")
        + ok_at;
    assert!(
        cspace_at < commit_at,
        "argv funnel must close before the identity commit"
    );
    assert_eq!(
        arm.matches("tcb.arg_block = arg_block;").count(),
        1,
        "TCB block store must exist at exactly one site"
    );
    assert_eq!(
        arm.matches("tcb.arg_block_len = arg_block_len;").count(),
        1,
        "TCB length store must exist at exactly one site"
    );
    let block_at = arm
        .find("tcb.arg_block = arg_block;")
        .expect("block store must exist");
    let tlen_at = arm
        .find("tcb.arg_block_len = arg_block_len;")
        .expect("length store must exist");
    assert!(
        ok_at < block_at && block_at < tlen_at && tlen_at < err_at,
        "both stores must sit inside the commit Ok branch, block before length"
    );
    let ok_branch = &arm[ok_at..err_at];
    let err_branch = &arm[err_at..];
    assert!(
        ok_branch.contains("tcb.arg_block = arg_block;")
            && ok_branch.contains("tcb.arg_block_len = arg_block_len;"),
        "Ok branch must hold both stores"
    );
    assert!(
        !err_branch.contains("tcb.arg_block"),
        "commit Err branch must store no arg block (refusal stores no plan)"
    );
}

// ---------------------------------------------------------------------
// Lane 3 proc19: spawn admission accounting over `SpawnTable`.
// The ledger is host-mountable (`crate::spawn` in the harness lib is
// the production `kernel/src/sched/spawn.rs`), so the accounting is
// pinned behaviorally, with the oracle derived from the body:
// `new` starts `used == 0`; `spawn` runs `validate_request` first,
// then claims the lowest free slot (`occupied = true`, `used += 1`)
// or returns `TableFull` mutating nothing; `release` refuses
// out-of-range or already-free slots mutating nothing, otherwise
// clears the slot and decrements `used` by exactly one. These legs
// extend the wave-7 ledger checks (full-table and one release) with
// the N=1 and N=0 boundaries, repeated at-cap refusal, empty-table
// release, lowest-free reuse among several holes, and a 128-step
// interleaved admit/release run against an independent slot model.

/// Admit-to-cap at the smallest non-zero capacity: the first spawn
/// fills the sole slot and the next valid spawn is refused.
#[test]
fn admission_accounting_admit_to_cap_exact_slot_n1() {
    let mut table = SpawnTable::<1>::new();
    assert_eq!(counts(&table), (0, 1));
    assert!(!table.is_full());
    let (args, caps, wins) = valid_parts();
    let slot = table
        .spawn(&request(TEXT_BASE + 0x10, &args, &caps, &wins))
        .expect("first spawn into N=1 must be admitted");
    assert_eq!(slot, 0);
    assert_eq!(counts(&table), (1, 0));
    assert!(table.is_full());
    let err = table
        .spawn(&request(TEXT_BASE + 0x20, &args, &caps, &wins))
        .expect_err("second spawn into N=1 must be refused");
    assert_eq!(err, SpawnError::TableFull);
    assert_eq!(err.reason(), "spn-table-full");
    assert_eq!(counts(&table), (1, 0), "at-cap refusal mutated the ledger");
}

/// Repeated valid spawns at capacity each return the typed
/// `TableFull` refusal, the count never moves, and a later release
/// still frees exactly the released slot (the refusals claimed no
/// phantom slot and consumed no real one).
#[test]
fn admission_accounting_admit_at_cap_repeated_refusal_unchanged() {
    let mut table = SpawnTable::<3>::new();
    let (args, caps, wins) = valid_parts();
    for expect_slot in 0..3 {
        let slot = table
            .spawn(&request(TEXT_BASE + 0x10, &args, &caps, &wins))
            .expect("fill spawn must succeed");
        assert_eq!(slot, expect_slot);
    }
    assert_eq!(counts(&table), (3, 0));
    for attempt in 0..3 {
        let err = table
            .spawn(&request(TEXT_BASE + 0x20 + attempt, &args, &caps, &wins))
            .expect_err("spawn at capacity must be refused");
        assert_eq!(err, SpawnError::TableFull, "attempt {attempt}");
        assert_eq!(
            counts(&table),
            (3, 0),
            "attempt {attempt} mutated the ledger"
        );
        assert!(table.is_full());
    }
    assert!(table.release(1), "release of a live slot must succeed");
    assert_eq!(counts(&table), (2, 1));
    let slot = table
        .spawn(&request(TEXT_BASE + 0x30, &args, &caps, &wins))
        .expect("spawn after one release must succeed");
    assert_eq!(slot, 1, "the single freed slot must be re-claimed");
    assert_eq!(counts(&table), (3, 0));
}

/// Release-after-admit frees exactly one slot: a middle release
/// (plus its double-release and the `slot == N` boundary) leaves
/// the other three slots claimed, and reuse is lowest-free among
/// several holes — never a still-occupied slot.
#[test]
fn admission_accounting_release_middle_frees_exactly_one_lowest_reuse() {
    let mut table = SpawnTable::<4>::new();
    let (args, caps, wins) = valid_parts();
    for expect_slot in 0..4 {
        let slot = table
            .spawn(&request(TEXT_BASE + 0x10, &args, &caps, &wins))
            .expect("fill spawn must succeed");
        assert_eq!(slot, expect_slot);
    }
    assert!(table.release(2), "release of a live middle slot must succeed");
    assert_eq!(counts(&table), (3, 1), "one release must free exactly one");
    assert!(!table.is_full());
    assert!(!table.release(2), "double release must be refused");
    assert!(!table.release(4), "slot == N must be refused");
    assert_eq!(counts(&table), (3, 1), "refused releases drifted the ledger");
    let slot = table
        .spawn(&request(TEXT_BASE + 0x20, &args, &caps, &wins))
        .expect("spawn into the single hole must succeed");
    assert_eq!(slot, 2, "the only free slot must be re-claimed");
    assert_eq!(counts(&table), (4, 0));
    assert!(table.release(3));
    assert!(table.release(1));
    assert_eq!(counts(&table), (2, 2));
    let slot = table
        .spawn(&request(TEXT_BASE + 0x30, &args, &caps, &wins))
        .expect("spawn into two holes must succeed");
    assert_eq!(slot, 1, "lowest free slot must win among holes {{1, 3}}");
    let slot = table
        .spawn(&request(TEXT_BASE + 0x40, &args, &caps, &wins))
        .expect("spawn into the last hole must succeed");
    assert_eq!(slot, 3);
    assert_eq!(counts(&table), (4, 0));
    assert!(table.is_full());
}

/// Release on a never-admitted table refuses for every slot choice
/// (in-range free, `slot == N`, and `usize::MAX`) and never
/// underflows: `used` stays 0 rather than wrapping or panicking on
/// the guarded decrement, and the first real spawn still lands in
/// slot 0.
#[test]
fn admission_accounting_release_on_empty_never_underflows() {
    let mut table = SpawnTable::<3>::new();
    for slot in [0usize, 1, 2, 3, usize::MAX] {
        assert!(!table.release(slot), "empty-table release({slot}) must refuse");
        assert_eq!(counts(&table), (0, 3), "release({slot}) drifted the ledger");
        assert!(!table.is_full());
    }
    let (args, caps, wins) = valid_parts();
    let slot = table
        .spawn(&request(TEXT_BASE + 0x10, &args, &caps, &wins))
        .expect("spawn after refused empty releases must succeed");
    assert_eq!(slot, 0);
    assert_eq!(counts(&table), (1, 2));
    assert!(!table.release(1), "release of a never-admitted neighbor must refuse");
    assert_eq!(counts(&table), (1, 2));
    assert!(table.release(0), "release of the admitted slot must succeed");
    assert_eq!(counts(&table), (0, 3));
    assert!(!table.release(0), "double release must refuse");
    assert_eq!(counts(&table), (0, 3), "ledger must rest at empty, not underflowed");
}

/// Zero-capacity boundary derived from the body: `new` is already
/// full (`used >= N` is `0 >= 0`), a valid spawn falls through the
/// empty scan to `TableFull`, validation still precedes capacity,
/// and every release refuses — all with the count pinned at 0.
#[test]
fn admission_accounting_zero_capacity_refuses_without_drift() {
    let mut table = SpawnTable::<0>::new();
    assert_eq!(counts(&table), (0, 0));
    assert!(table.is_full(), "N=0 must report full from construction");
    let (args, caps, wins) = valid_parts();
    let err = table
        .spawn(&request(TEXT_BASE + 0x10, &args, &caps, &wins))
        .expect_err("valid spawn into N=0 must be refused");
    assert_eq!(err, SpawnError::TableFull);
    assert_eq!(counts(&table), (0, 0));
    let err = table
        .spawn(&request(0, &args, &caps, &wins))
        .expect_err("invalid spawn into N=0 must fail validation first");
    assert_eq!(err, SpawnError::InvalidEntryPoint);
    assert_eq!(counts(&table), (0, 0), "N=0 refusal mutated the ledger");
    assert!(!table.release(0), "release into N=0 must refuse");
    assert!(!table.release(usize::MAX), "release(usize::MAX) into N=0 must refuse");
    assert_eq!(counts(&table), (0, 0));
    assert!(table.is_full());
}

/// Interleaved admit/release accounting against an independent
/// slot model over 128 deterministic steps: every spawn must land
/// in the model's lowest free slot (or be `TableFull` when the
/// model is full), every release must match the model's
/// occupied-and-in-range oracle (double and out-of-range releases
/// included), and after each step `used`/`free`/`is_full` must
/// equal the model — so no admit or release can leak, double-count,
/// or lose a slot at any point in the sequence.
#[test]
fn admission_accounting_interleaved_cycles_match_model_oracle() {
    let mut table = SpawnTable::<4>::new();
    let (args, caps, wins) = valid_parts();
    let mut model = [false; 4];
    let mut state: u64 = 0x853c_49e6_748f_ea9b;
    for step in 0..128usize {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let pick = ((state >> 32) as usize) % 6;
        if pick <= 2 {
            let expect_free = model.iter().position(|occupied| !*occupied);
            let result = table.spawn(&request(TEXT_BASE + 0x10, &args, &caps, &wins));
            match expect_free {
                Some(slot) => {
                    assert_eq!(result, Ok(slot), "step {step}: spawn slot");
                    model[slot] = true;
                }
                None => {
                    assert_eq!(result, Err(SpawnError::TableFull), "step {step}: spawn at cap");
                }
            }
        } else {
            let slot = ((state >> 16) as usize) % 6;
            let expect = slot < 4 && model[slot];
            assert_eq!(table.release(slot), expect, "step {step}: release({slot})");
            if expect {
                model[slot] = false;
            }
        }
        let used_model = model.iter().filter(|occupied| **occupied).count();
        assert_eq!(table.used(), used_model, "step {step}: used");
        assert_eq!(table.free(), 4 - used_model, "step {step}: free");
        assert_eq!(counts(&table), (used_model, 4 - used_model), "step {step}: counts");
        assert_eq!(table.is_full(), used_model == 4, "step {step}: is_full");
    }
}

/// Source pin enumerating every ledger mutation site in `spawn.rs`:
/// exactly one reset (`used: 0` in `new`), one increment
/// (`used += 1` in `spawn`, strictly after the `validate_request?`
/// refusal exit and the free-slot test, with `TableFull` after it),
/// and one decrement (`used -= 1` in `release`, strictly after the
/// range/occupied refusal guard). No other `self.used` mutation
/// exists in the ledger window.
#[test]
fn admission_accounting_mutation_sites_after_refusal_exits_pin() {
    let spawn = crate::source_pins::read_anchor("kernel/src/sched/spawn.rs");
    let ledger_at = spawn
        .find("pub struct SpawnTable<const N: usize>")
        .expect("SpawnTable ledger must exist in spawn.rs");
    let ledger = &spawn[ledger_at..];
    assert_eq!(
        ledger.matches("used: 0,").count(),
        1,
        "ledger must hold exactly one reset (used: 0 in new)"
    );
    assert_eq!(
        ledger.matches("self.used += 1;").count(),
        1,
        "ledger must hold exactly one increment site"
    );
    assert_eq!(
        ledger.matches("self.used -= 1;").count(),
        1,
        "ledger must hold exactly one decrement site"
    );
    assert_eq!(
        ledger.matches("self.used =").count(),
        0,
        "no ledger assignment may reset self.used outside new"
    );
    assert_eq!(
        ledger.matches("self.occupied[slot] = true;").count(),
        1,
        "ledger must hold exactly one claim store"
    );
    assert_eq!(
        ledger.matches("self.occupied[slot] = false;").count(),
        1,
        "ledger must hold exactly one free store"
    );
    let validate_at = ledger
        .find("validate_request(req)?;")
        .expect("spawn must validate before claiming");
    let claim_at = ledger
        .find("self.occupied[slot] = true;")
        .expect("spawn claim store must exist");
    let incr_at = ledger
        .find("self.used += 1;")
        .expect("spawn increment must exist");
    let full_at = ledger
        .find("Err(SpawnError::TableFull)")
        .expect("spawn full-table refusal must exist");
    assert!(
        validate_at < claim_at && claim_at < incr_at && incr_at < full_at,
        "increment must sit after validation and the claim store, before TableFull"
    );
    let guard_at = ledger
        .find("if slot >= N || !self.occupied[slot]")
        .expect("release guard must exist");
    let free_store_at = ledger
        .find("self.occupied[slot] = false;")
        .expect("release free store must exist");
    let decr_at = ledger
        .find("self.used -= 1;")
        .expect("release decrement must exist");
    assert!(
        guard_at < free_store_at && free_store_at < decr_at,
        "decrement must sit strictly after the release refusal guard"
    );
    assert_eq!(
        ledger.matches("N - self.used").count(),
        1,
        "free() must derive from the single used counter exactly once"
    );
    assert_eq!(
        ledger.matches("self.used >= N").count(),
        1,
        "is_full() must compare the single used counter exactly once"
    );
}

// ---------------------------------------------------------------------
// Lane 1 shell18 (wave-20): userland entry-contract CENSUS. The
// per-consumer pins above (waves 16-18) each prove one `_start`
// reads its delivered pair; these pins prove the COMPLETE census
// against every spawn door, so a new entry or a new door cannot
// silently change class:
//
// * Pair-taking `_start` (5): `init` (boot-door initramfs scalars
//   in RDI/RSI, consumed as the tar archive) plus the four
//   CONFIGURE arg-block consumers (virtio-blk driver via
//   `spawn_virtio_driver`, registry/llm_agent/vision_agent via
//   generic `spawn_agent`), each consuming through the shared
//   `log_delivered_argv` helper under its own print tag.
// * No-arg `_start` (4): the manifest components (roottask,
//   provider_svc, roottask_exit, ipc_timeout), whose only door is
//   the kernel manifest spawn passing rdi=rsi=0.
// * Init-internal thread entries (shell/echo/console/shmem, plus
//   ai_daemon/keyboard in the same shape): no-arg `extern "C"`
//   entries inside the init binary, all entered through the
//   legacy `tcb_configure` wrapper's exact (0, 0) pair. The init
//   binary never calls `tcb_configure_with_args`; the loader's
//   exactly two bytes doors are the only producers in userland.
// * `dummy` is weights DATA (`dummy.safetensors`, mapped by
//   `spawn_agent`'s safetensors channel), never an entry.
// ---------------------------------------------------------------------

/// Pair-taking census: the five pair signatures, each tied to
/// its delivery door spelling. `init` is the boot-door exception:
/// kernel scalars, not a CONFIGURE block — and its body genuinely
/// consumes the pair as the initramfs tar.
#[test]
fn census_pair_taking_start_list_pin() {
    let init = crate::source_pins::read_anchor("init/src/main.rs");
    assert!(
        init.contains(
            "pub extern \"C\" fn _start(initramfs_ptr: *const u8, initramfs_size: usize) -> ! {"
        ),
        "init _start must name the initramfs pair"
    );
    assert!(
        !init.contains("pub extern \"C\" fn _start() -> ! {"),
        "init _start must not be no-arg"
    );
    assert!(
        init.contains("tar::TarArchive::new(initramfs_ptr, initramfs_size)"),
        "init must consume the pair as the initramfs archive"
    );
    let kloader = crate::source_pins::read_anchor("kernel/src/loader/mod.rs");
    let boot_door = window_from(
        &kloader,
        "pub fn spawn_user_process(",
        "Process spawned and scheduled",
    );
    assert!(
        boot_door.contains("initramfs_user_va, // RDI") && boot_door.contains("initramfs_size,"),
        "kernel boot door must deliver initramfs scalars in RDI/RSI"
    );

    for (path, tag) in [
        ("crates/virtio-blk-driver/src/main.rs", "[virtio-blk]"),
        ("registry/src/main.rs", "[registry]"),
        ("llm_agent/src/main.rs", "[llm_agent]"),
        ("vision_agent/src/main.rs", "[vision_agent]"),
    ] {
        let src = crate::source_pins::read_anchor(path);
        assert!(
            src.contains("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {"),
            "{path} _start must name the delivered pair"
        );
        assert!(
            !src.contains("pub extern \"C\" fn _start() -> ! {"),
            "{path} _start must not be no-arg"
        );
        assert!(
            src.contains(&format!("\"{tag}\", arg_ptr, arg_len")),
            "{path} must consume the pair under its {tag} tag"
        );
    }
}

/// No-arg census: exactly the four manifest components, each
/// tied to the kernel manifest door's rdi=rsi=0 spelling. None
/// may grow a pair signature without breaking this pin.
#[test]
fn census_no_arg_start_list_pin() {
    for path in [
        "provider_svc/src/main.rs",
        "roottask/src/main.rs",
        "roottask_exit/src/main.rs",
        "ipc_timeout/src/main.rs",
    ] {
        let src = crate::source_pins::read_anchor(path);
        assert!(
            src.contains("pub extern \"C\" fn _start() -> ! {"),
            "{path} _start must stay no-arg (legacy zero-pair class)"
        );
        assert!(
            !src.contains("fn _start(arg_ptr"),
            "{path} must not name a delivered pair it never receives"
        );
    }
    let consumer = crate::source_pins::read_anchor("kernel/src/component/consumer.rs");
    for name in [
        "\"roottask\",",
        "\"provider_svc\",",
        "\"roottask_exit\",",
        "\"ipc_timeout\",",
    ] {
        assert!(
            consumer.contains(name),
            "manifest pin table must list {name} (the complete no-arg set)"
        );
    }
    let door = window_from(
        &consumer,
        "pub(crate) fn spawn_component(",
        "pub fn consume_and_spawn(",
    );
    assert!(
        door.contains("Arg-block evidence does not exist at this door (rdi/rsi = 0/0);"),
        "manifest door must document its zero-pair delivery"
    );
    assert!(
        door.contains("crate::sched::scheduler::create_user_thread("),
        "manifest door must spawn through create_user_thread with 0/0"
    );
    let sched = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    assert!(
        sched.contains("    rdi: u64,\n    rsi: u64,\n    user_arg0: u64,"),
        "create_user_thread must seed RDI/RSI before user_arg0 (door passes 0, 0, 0)"
    );
}

/// Bytes-door census: delivery actually carries bytes to the
/// four consumers, through exactly two producer sites in the
/// whole userland (driver + generic agent). A third producer —
/// or init itself growing one for its internal threads — breaks
/// this pin instead of silently dropping a pair.
#[test]
fn census_loader_delivery_carries_bytes_pin() {
    let loader = crate::source_pins::read_anchor("init/src/loader.rs");
    assert!(
        loader.contains("const VIRTIO_BLK_ARGV: &[u8] = b\"virtio-blk\\0\";"),
        "driver argv block must stay the named virtio-blk program name"
    );
    assert!(
        loader.contains("const AGENT_ARGV: &[u8] = b\"agent\\0\";"),
        "agent argv block must stay the named generic agent program name"
    );
    assert_eq!(
        loader.matches("tcb_configure_with_args(").count(),
        2,
        "exactly two bytes-carrying configure sites may exist in the loader"
    );
    let virtio = window_from(
        &loader,
        "pub fn spawn_virtio_driver(",
        "pub fn spawn_agent(",
    );
    assert!(
        virtio.contains("tcb_configure_with_args(") && virtio.contains("VIRTIO_BLK_ARGV.as_ptr()"),
        "driver spawn must deliver VIRTIO_BLK_ARGV through the with-args door"
    );
    let agent_at = loader
        .find("pub fn spawn_agent(")
        .expect("spawn_agent must exist");
    let agent = &loader[agent_at..];
    assert!(
        agent.contains("tcb_configure_with_args(") && agent.contains("AGENT_ARGV.as_ptr()"),
        "agent spawn must deliver AGENT_ARGV through the with-args door"
    );
    assert!(
        agent.contains("safetensors_data: Option<&[u8]>,"),
        "spawn_agent's second channel is safetensors weights data, never the argv pair"
    );

    let init = crate::source_pins::read_anchor("init/src/main.rs");
    for call in [
        "spawn_agent(registry_data, None, 0, true)",
        "spawn_agent(agent_data, safetensors_data, 1, false)",
        "spawn_agent(agent_data, None, 2, false)",
        "spawn_virtio_driver(driver_data)",
    ] {
        assert!(
            init.contains(call),
            "init spawn call site must keep its exact door spelling: {call}"
        );
    }
}

/// Init-internal census: shell/echo/console/shmem (and the
/// same-shape ai_daemon/keyboard) are no-arg thread entries
/// entered ONLY through the legacy zero-pair wrapper. Init must
/// never deliver bytes to them (no silent drop), and the legacy
/// wrapper must keep its pair-free signature.
#[test]
fn census_init_internal_entries_legacy_door_pin() {
    let init = crate::source_pins::read_anchor("init/src/main.rs");
    for sig in [
        "extern \"C\" fn shell_entry() -> ! {",
        "extern \"C\" fn echo_server_entry() -> ! {",
        "extern \"C\" fn console_server_entry() -> ! {",
        "extern \"C\" fn shmem_server_entry() -> ! {",
        "extern \"C\" fn ai_daemon_entry() -> ! {",
        "extern \"C\" fn keyboard_driver_thread_entry() -> ! {",
    ] {
        assert_eq!(
            init.matches(sig).count(),
            1,
            "internal entry must exist exactly once: {sig}"
        );
    }
    assert!(
        init.contains("tcb_configure(\n        CPTR_SHELL_TCB,\n        shell_entry_addr(),"),
        "shell must enter through the legacy zero-pair door"
    );
    assert!(
        init.contains(
            "tcb_configure(\n        CPTR_CON_TCB,\n        console_server_entry_addr(),"
        ),
        "console must enter through the legacy zero-pair door"
    );
    assert_eq!(
        init.matches("tcb_configure(\n        CPTR_ECHO_TCB,\n        echo_server_entry_addr(),")
            .count(),
        1,
        "first echo spawn site must use the legacy zero-pair door"
    );
    assert_eq!(
        init.matches(
            "tcb_configure(\n            CPTR_ECHO_TCB,\n            echo_server_entry_addr(),"
        )
        .count(),
        1,
        "second echo spawn site must use the legacy zero-pair door"
    );
    assert!(
        init.contains("let entry_addr = shmem_server_entry_addr();")
            && init.contains("tcb_configure(\n        CPTR_SHMEM_TCB,\n        entry_addr,"),
        "shmem must enter through the legacy zero-pair door"
    );
    assert!(
        init.contains("tcb_configure(\n        CPTR_AI_TCB,\n        ai_daemon_entry as *const () as u64,"),
        "ai_daemon must enter through the legacy zero-pair door"
    );
    assert!(
        init.contains(
            "tcb_configure(\n        CPTR_KB_TCB,\n        keyboard_driver_thread_entry as *const () as u64,"
        ),
        "keyboard thread must enter through the legacy zero-pair door"
    );
    assert_eq!(
        init.matches("tcb_configure_with_args(").count(),
        0,
        "init internal threads must never receive a delivered pair"
    );

    let runtime = crate::source_pins::read_anchor("init/src/runtime.rs");
    let legacy = window_from(
        &runtime,
        "pub(crate) fn tcb_configure(",
        "pub(crate) fn tcb_start(",
    );
    assert!(
        legacy.contains("SYS_TCB_CONFIGURE") && !legacy.contains("arg_ptr"),
        "legacy wrapper must stay pair-free (exact 0/0 inside)"
    );
}

/// Dummy census: `dummy` names weights data on the safetensors
/// channel, never a program entry. The generator emits the blob;
/// no dummy `_start` exists in any class above.
#[test]
fn census_dummy_is_weights_data_pin() {
    let init = crate::source_pins::read_anchor("init/src/main.rs");
    assert!(
        init.contains("find_file(\"dummy.safetensors\")"),
        "dummy must be resolved as initramfs weights data"
    );
    let gen_src = crate::source_pins::read_anchor("tools/generate_dummy.py");
    assert!(
        gen_src.contains("dummy.safetensors") && !gen_src.contains("fn _start"),
        "dummy generator must emit data only, never an entry contract"
    );
    let loader = crate::source_pins::read_anchor("init/src/loader.rs");
    assert!(
        loader.contains("let st_base = 0x6000_0000_0000u64;"),
        "safetensors channel must keep its fixed weights mapping base"
    );
}

// ---------------------------------------------------------------------
// Lane 3 proc20: exhaustive `validate_request` oracle. Prior waves
// pin one fault class at a time (wave-7 matrix), door-form legs
// (proc10), the delivery-layout grid (proc16), the length leg
// (proc18) and ledger accounting (proc19). This section pins the
// WHOLE request validator against an independent oracle derived
// from the `spawn.rs` bodies: shape (1) before coverage (2)
// before args (3) before caps (4) before capacity (5, `spawn`).
//
// Field mapping, stated plainly because the request carries no
// other numeric inputs: `entry: u64`, each window `(base, len)`
// plus the window count, `args.len()`, `caps.len()`, and per-cap
// `(cap_type, rights)`. There is no alignment field, no stack-top
// field and no root-handle field in `SpawnRequest`: alignment
// independence is pinned directly (odd entries admit when
// covered), stack-top edges supplement the proc16
// `arg_delivery_layout` grid, and the cap predicate is pinned as
// type-category plus rights with badge/object/CDT shown
// irrelevant. The oracle uses its own formulations (canonical
// check as `entry >> 47 == 0`, coverage in `u128` plus the
// documented overflow-never-hits rule) so agreement is evidence,
// not transcription. Oracle literals are pinned to the compiled
// production constants before any grid result is trusted.
// ---------------------------------------------------------------------

const P20_MAX_CAPS: usize = 8;
const P20_MAX_WINDOWS: usize = 4;

/// Independent shape oracle: nonzero, low canonical half
/// (`entry >> 47 == 0` is `entry <= 2^47 - 1`, restated without
/// the production `USER_CANONICAL_TOP` comparison), and below
/// the kernel direct map.
fn oracle20_entry_shape(entry: u64) -> bool {
    entry != 0 && (entry >> 47) == 0 && entry < ORACLE_DIRECT_MAP
}

/// Independent coverage oracle: half-open `[base, base + len)`
/// in `u128`, with the documented rule that an overflowing end
/// can never report a hit and a zero-length window covers
/// nothing.
fn oracle20_covers(base: u64, len: u64, entry: u64) -> bool {
    if len == 0 {
        return false;
    }
    let end = base as u128 + len as u128;
    if end > u64::MAX as u128 {
        return false;
    }
    (entry as u128) >= (base as u128) && (entry as u128) < end
}

/// Independent whole-request oracle in production precedence:
/// shape, coverage over at most the first four windows, arg
/// length, then cap count and per-cap validity. `cap_valids`
/// are the oracle-side validity of each constructed cap.
fn oracle20_validate(
    entry: u64,
    args_len: usize,
    cap_valids: &[bool],
    wins: &[(u64, u64)],
) -> Result<(), SpawnError> {
    if !oracle20_entry_shape(entry) {
        return Err(SpawnError::InvalidEntryPoint);
    }
    let mut mapped = false;
    let mut i = 0usize;
    while i < wins.len() && i < P20_MAX_WINDOWS {
        if oracle20_covers(wins[i].0, wins[i].1, entry) {
            mapped = true;
            break;
        }
        i += 1;
    }
    if !mapped {
        return Err(SpawnError::EntryPointUnmapped);
    }
    if args_len == 0 {
        return Err(SpawnError::EmptyArgBlock);
    }
    if args_len > ORACLE_MAX_ARG_BLOCK {
        return Err(SpawnError::ArgBlockTooLarge);
    }
    if cap_valids.is_empty() {
        return Err(SpawnError::EmptyCapSet);
    }
    if cap_valids.len() > P20_MAX_CAPS {
        return Err(SpawnError::TooManyCaps);
    }
    for valid in cap_valids {
        if !*valid {
            return Err(SpawnError::InvalidCap);
        }
    }
    Ok(())
}

fn p20_good_caps(n: usize) -> Vec<Capability> {
    vec![good_cap(); n]
}

/// Entry grid: 18 boundary entries (0, 1, 2, align-1/align/align+1
/// at 15/16/17, text-base trio, canonical top-1/top/top+1, the
/// half, direct-map-1/map/map+1, MAX-1/MAX) against a wide window
/// covering every shape-valid entry, against no window, plus 9
/// hand-pinned text-window cells. Hand counts per arm: wide =
/// 10 Ok + 8 InvalidEntryPoint (shape-valid entries are exactly
/// 1, 2, 15, 16, 17, TEXT_BASE-1, TEXT_BASE, TEXT_BASE+1,
/// TOP-1, TOP); no-window = 10 EntryPointUnmapped + same 8
/// Invalid (shape is decided before coverage, even with zero
/// windows).
#[test]
fn validate_request_oracle_entry_shape_and_coverage_grid() {
    assert_eq!(P20_MAX_CAPS, MAX_INIT_CAPS, "oracle cap limit drifted");
    assert_eq!(
        P20_MAX_WINDOWS, MAX_EXEC_WINDOWS,
        "oracle window limit drifted"
    );
    assert_eq!(ORACLE_MAX_ARG_BLOCK, MAX_ARG_BLOCK, "oracle arg limit drifted");
    assert_eq!(
        ORACLE_USER_TOP,
        crate::spawn::USER_CANONICAL_TOP,
        "oracle user top drifted"
    );
    assert_eq!(
        ORACLE_DIRECT_MAP,
        crate::spawn::DIRECT_MAP_OFFSET,
        "oracle direct map drifted"
    );
    assert_eq!(
        crate::spawn::USER_CANONICAL_TOP,
        0x0000_7FFF_FFFF_FFFF,
        "spawn user top value"
    );
    assert_eq!(
        crate::spawn::DIRECT_MAP_OFFSET,
        0xFFFF_8000_0000_0000,
        "spawn direct map value"
    );

    let top = ORACLE_USER_TOP;
    let direct = ORACLE_DIRECT_MAP;
    let entries: [(&str, u64); 18] = [
        ("zero", 0),
        ("one", 1),
        ("two", 2),
        ("align-1", 15),
        ("align", 16),
        ("align+1", 17),
        ("text-base-1", TEXT_BASE - 1),
        ("text-base", TEXT_BASE),
        ("text-base+1", TEXT_BASE + 1),
        ("top-1", top - 1),
        ("top", top),
        ("top+1", top + 1),
        ("half", 0x0000_8000_0000_0000),
        ("direct-1", direct - 1),
        ("direct", direct),
        ("direct+1", direct + 1),
        ("max-1", u64::MAX - 1),
        ("max", u64::MAX),
    ];
    let args = [0xA5u8; 8];
    let caps = [good_cap()];
    let cap_valids = [true];

    // Wide-window arm: [1, 1 + TOP) covers every shape-valid entry.
    let wide = ExecWindow { base: 1, len: top };
    let wide_t = [(1u64, top)];
    let (mut ok, mut invalid, mut unmapped) = (0usize, 0usize, 0usize);
    for (name, entry) in entries {
        assert_eq!(
            crate::spawn::entry_shape_valid(entry),
            oracle20_entry_shape(entry),
            "shape oracle mismatch at {name}"
        );
        let expected = oracle20_validate(entry, args.len(), &cap_valids, &wide_t);
        let actual = crate::spawn::validate_request(&request(entry, &args, &caps, &[wide]));
        assert_eq!(actual, expected, "wide-window cell {name} ({entry:#x})");
        match actual {
            Ok(()) => ok += 1,
            Err(SpawnError::InvalidEntryPoint) => invalid += 1,
            Err(SpawnError::EntryPointUnmapped) => unmapped += 1,
            Err(e) => panic!("unexpected {e:?} at {name}"),
        }
    }
    assert_eq!((ok, invalid, unmapped), (10, 8, 0), "wide-arm hand counts");
    // No alignment gate exists: odd and unaligned covered entries admit.
    assert_eq!(
        crate::spawn::validate_request(&request(1, &args, &caps, &[wide])),
        Ok(()),
        "entry 1 must admit when covered"
    );
    assert_eq!(
        crate::spawn::validate_request(&request(17, &args, &caps, &[wide])),
        Ok(()),
        "entry 17 must admit when covered"
    );
    assert_eq!(
        crate::spawn::validate_request(&request(TEXT_BASE + 1, &args, &caps, &windows())),
        Ok(()),
        "text-base + 1 must admit when covered"
    );

    // No-window arm: with good args/caps the whole-request outcome
    // is exactly the checks 1-2 outcome.
    let (mut ok_n, mut inv_n, mut unm_n) = (0usize, 0usize, 0usize);
    for (name, entry) in entries {
        let expected = oracle20_validate(entry, args.len(), &cap_valids, &[]);
        assert_eq!(
            crate::spawn::validate_request(&request(entry, &args, &caps, &[])),
            expected,
            "no-window request cell {name} ({entry:#x})"
        );
        assert_eq!(
            validate_entry_mapped(entry, &[]),
            expected,
            "no-window mapped-leg cell {name} ({entry:#x})"
        );
        match expected {
            Ok(()) => ok_n += 1,
            Err(SpawnError::InvalidEntryPoint) => inv_n += 1,
            Err(SpawnError::EntryPointUnmapped) => unm_n += 1,
            Err(e) => panic!("unexpected {e:?} at {name}"),
        }
    }
    assert_eq!((ok_n, inv_n, unm_n), (0, 8, 10), "no-window hand counts");

    // Text-window hand pins: half-open edges decide coverage.
    let wins = windows();
    let text_cases: [(u64, Result<(), SpawnError>); 9] = [
        (1, Err(SpawnError::EntryPointUnmapped)),
        (TEXT_BASE - 1, Err(SpawnError::EntryPointUnmapped)),
        (TEXT_BASE, Ok(())),
        (TEXT_BASE + 1, Ok(())),
        (TEXT_BASE + TEXT_LEN - 1, Ok(())),
        (TEXT_BASE + TEXT_LEN, Err(SpawnError::EntryPointUnmapped)),
        (top, Err(SpawnError::EntryPointUnmapped)),
        (0, Err(SpawnError::InvalidEntryPoint)),
        (top + 1, Err(SpawnError::InvalidEntryPoint)),
    ];
    for (entry, expected) in text_cases {
        assert_eq!(
            validate_entry_mapped(entry, &wins),
            expected,
            "text-window cell ({entry:#x})"
        );
        assert_eq!(
            oracle20_validate(entry, args.len(), &cap_valids, &[(TEXT_BASE, TEXT_LEN)]),
            expected,
            "text-window oracle cell ({entry:#x})"
        );
    }
}

/// Coverage grid: 7 windows x 16 probes = 112 `covers` cells.
/// Windows: text, zero-length at text, overflowing end
/// (`MAX-0xFFF + 0x2000`), end exactly at MAX
/// (`MAX-0xFFF + 0xFFF`), `[0, MAX)`, overflow from one
/// (`1 + MAX`), zero at zero. Hand-derived hits: text 3
/// (base, base+1, end-1), zero-len 0, overflow-end 0,
/// end-at-max 2 (MAX-2, MAX-1; MAX itself excluded),
/// from-zero 15 (every probe but MAX), overflow-from-one 0,
/// zero-at-zero 0 — total 20.
#[test]
fn validate_request_oracle_exec_window_covers_grid() {
    let top = ORACLE_USER_TOP;
    let max = u64::MAX;
    let wins: [(&str, u64, u64); 7] = [
        ("text", TEXT_BASE, TEXT_LEN),
        ("zero-len-at-text", TEXT_BASE, 0),
        ("overflow-end", max - 0xFFF, 0x2000),
        ("end-at-max", max - 0xFFF, 0xFFF),
        ("from-zero", 0, max),
        ("overflow-from-one", 1, max),
        ("zero-at-zero", 0, 0),
    ];
    let probes: [u64; 16] = [
        0,
        1,
        2,
        TEXT_BASE - 1,
        TEXT_BASE,
        TEXT_BASE + 1,
        TEXT_BASE + TEXT_LEN - 1,
        TEXT_BASE + TEXT_LEN,
        TEXT_BASE + TEXT_LEN + 1,
        top,
        top + 1,
        ORACLE_DIRECT_MAP - 1,
        ORACLE_DIRECT_MAP,
        max - 2,
        max - 1,
        max,
    ];
    let (mut cells, mut hits) = (0usize, 0usize);
    for (name, base, len) in wins {
        let w = ExecWindow { base, len };
        for entry in probes {
            cells += 1;
            let expected = oracle20_covers(base, len, entry);
            if expected {
                hits += 1;
            }
            assert_eq!(
                w.covers(entry),
                expected,
                "window {name} [{base:#x}, +{len:#x}) entry {entry:#x}"
            );
        }
    }
    assert_eq!(cells, 112, "grid must cover 7 windows x 16 probes");
    assert_eq!(hits, 20, "hand-derived coverage hits must hold");
    // Hand spot pins, including the overflow-never-hits rule.
    assert!(ExecWindow {
        base: TEXT_BASE,
        len: TEXT_LEN
    }
    .covers(TEXT_BASE));
    assert!(!ExecWindow {
        base: TEXT_BASE,
        len: TEXT_LEN
    }
    .covers(TEXT_BASE + TEXT_LEN));
    assert!(!ExecWindow {
        base: TEXT_BASE,
        len: 0
    }
    .covers(TEXT_BASE));
    assert!(
        !ExecWindow {
            base: max - 0xFFF,
            len: 0x2000
        }
        .covers(max - 1),
        "overflowing end must never hit"
    );
    assert!(ExecWindow {
        base: max - 0xFFF,
        len: 0xFFF
    }
    .covers(max - 1));
    assert!(
        !ExecWindow {
            base: max - 0xFFF,
            len: 0xFFF
        }
        .covers(max),
        "end is exclusive even at MAX"
    );
    assert!(ExecWindow { base: 0, len: max }.covers(0));
    assert!(!ExecWindow { base: 0, len: max }.covers(max));
    assert!(
        !ExecWindow { base: 1, len: max }.covers(1),
        "1 + MAX overflows: no hit"
    );
    assert!(!ExecWindow { base: 0, len: 0 }.covers(0));
    // Shape beats coverage at the validator: covered but
    // non-canonical still refuses as malformed, never admits.
    assert_eq!(
        validate_entry_mapped(
            max - 1,
            &[ExecWindow {
                base: max - 0xFFF,
                len: 0xFFF
            }]
        ),
        Err(SpawnError::InvalidEntryPoint),
        "shape must beat a covering window"
    );
}

/// Window-count cap: at most the first `MAX_EXEC_WINDOWS`
/// (4) windows are consulted, so a covering window at index
/// 0..=3 admits and one at index 4+ is ignored entirely.
/// Hand counts: positions 0..8 give 4 Ok + 4 Unmapped;
/// all-filler counts 0..=8 (9 cells) never map.
#[test]
fn validate_request_oracle_window_count_cap_grid() {
    let args = [0xA5u8; 8];
    let caps = [good_cap()];
    let entry = TEXT_BASE + 0x10;
    let cover = ExecWindow {
        base: TEXT_BASE,
        len: TEXT_LEN,
    };
    let filler = ExecWindow {
        base: 0x800_000,
        len: 0x1000,
    };
    let (mut ok, mut unmapped) = (0usize, 0usize);
    for pos in 0..8usize {
        let mut wins = vec![filler; pos];
        wins.push(cover);
        let tuples: Vec<(u64, u64)> = wins.iter().map(|w| (w.base, w.len)).collect();
        let expected = oracle20_validate(entry, args.len(), &[true], &tuples);
        assert_eq!(
            expected,
            if pos < P20_MAX_WINDOWS {
                Ok(())
            } else {
                Err(SpawnError::EntryPointUnmapped)
            },
            "index {pos} consultation hand rule"
        );
        assert_eq!(
            validate_entry_mapped(entry, &wins),
            expected,
            "covering window at index {pos}"
        );
        assert_eq!(
            crate::spawn::validate_request(&request(entry, &args, &caps, &wins)),
            expected,
            "covering window at index {pos} (whole request)"
        );
        match expected {
            Ok(()) => ok += 1,
            Err(SpawnError::EntryPointUnmapped) => unmapped += 1,
            Err(e) => panic!("unexpected {e:?} at index {pos}"),
        }
    }
    assert_eq!((ok, unmapped), (4, 4), "position hand counts");
    for n in 0..=8usize {
        let wins = vec![filler; n];
        assert_eq!(
            validate_entry_mapped(entry, &wins),
            Err(SpawnError::EntryPointUnmapped),
            "{n} filler windows must never map"
        );
    }
    // Shape beats the cap in both directions.
    assert_eq!(
        validate_entry_mapped(0, &[cover]),
        Err(SpawnError::InvalidEntryPoint)
    );
    let five = [filler, filler, filler, filler, cover];
    assert_eq!(
        validate_entry_mapped(0, &five),
        Err(SpawnError::InvalidEntryPoint),
        "zero entry stays malformed with the cover fifth"
    );
    assert_eq!(
        validate_entry_mapped(entry, &five),
        Err(SpawnError::EntryPointUnmapped),
        "fifth window must be ignored"
    );
}

/// Length grids through the whole request (not only the length
/// leg): allocatable arg lengths {0,1,2,15,16,17,255,256,257,
/// 258,511,512,4096} and all-good cap counts {0,1,2,7,8,9,10,16},
/// each cell also driven through a fresh one-slot ledger.
/// Hand counts: args = 7 Ok (1,2,15,16,17,255,256) + 1 Empty +
/// 5 TooLarge; caps = 4 Ok (1,2,7,8) + 1 Empty + 3 TooMany.
/// The `usize` extremes stay on the length leg (proc18): no
/// slice of that length is allocatable here.
#[test]
fn validate_request_oracle_args_and_caps_length_grids() {
    let entry = TEXT_BASE + 0x10;
    let wins = windows();
    let wins_t = [(TEXT_BASE, TEXT_LEN)];
    let arg_lens = [0usize, 1, 2, 15, 16, 17, 255, 256, 257, 258, 511, 512, 4096];
    let (mut ok, mut empty, mut large) = (0usize, 0usize, 0usize);
    for len in arg_lens {
        let args = vec![0xA5u8; len];
        let caps = [good_cap()];
        let expected = oracle20_validate(entry, len, &[true], &wins_t);
        assert_eq!(
            crate::spawn::validate_request(&request(entry, &args, &caps, &wins)),
            expected,
            "args len {len}"
        );
        let mut table = SpawnTable::<1>::new();
        assert_eq!(
            table.spawn(&request(entry, &args, &caps, &wins)),
            expected.map(|()| 0),
            "ledger spawn at args len {len}"
        );
        assert_eq!(
            table.used(),
            usize::from(expected.is_ok()),
            "ledger drift at args len {len}"
        );
        match expected {
            Ok(()) => ok += 1,
            Err(SpawnError::EmptyArgBlock) => empty += 1,
            Err(SpawnError::ArgBlockTooLarge) => large += 1,
            Err(e) => panic!("unexpected {e:?} at args len {len}"),
        }
    }
    assert_eq!((ok, empty, large), (7, 1, 5), "args hand counts");

    let args = [0xA5u8; 8];
    let cap_lens = [0usize, 1, 2, 7, 8, 9, 10, 16];
    let (mut ok, mut empty, mut many) = (0usize, 0usize, 0usize);
    for n in cap_lens {
        let caps = p20_good_caps(n);
        let valids = vec![true; n];
        let expected = oracle20_validate(entry, args.len(), &valids, &wins_t);
        assert_eq!(
            crate::spawn::validate_request(&request(entry, &args, &caps, &wins)),
            expected,
            "caps len {n}"
        );
        let mut table = SpawnTable::<1>::new();
        assert_eq!(
            table.spawn(&request(entry, &args, &caps, &wins)),
            expected.map(|()| 0),
            "ledger spawn at caps len {n}"
        );
        assert_eq!(
            table.used(),
            usize::from(expected.is_ok()),
            "ledger drift at caps len {n}"
        );
        match expected {
            Ok(()) => ok += 1,
            Err(SpawnError::EmptyCapSet) => empty += 1,
            Err(SpawnError::TooManyCaps) => many += 1,
            Err(e) => panic!("unexpected {e:?} at caps len {n}"),
        }
    }
    assert_eq!((ok, empty, many), (4, 1, 3), "caps hand counts");
    // Count beats per-cap validity: an invalid tail still reports
    // TooManyCaps at nine entries, InvalidCap at eight.
    let mut nine = p20_good_caps(9);
    nine[8] = Capability::null();
    assert_eq!(
        crate::spawn::validate_request(&request(entry, &args, &nine, &wins)),
        Err(SpawnError::TooManyCaps),
        "over-count must beat the invalid tail"
    );
    let mut eight = p20_good_caps(8);
    eight[7] = Capability::null();
    assert_eq!(
        crate::spawn::validate_request(&request(entry, &args, &eight, &wins)),
        Err(SpawnError::InvalidCap),
        "at-count invalid tail must report InvalidCap"
    );
}

/// Cap predicate grid: type-category x rights. The predicate
/// reads exactly those two fields (`init_cap_valid`): every
/// non-Null type with any right admits, Null with any rights
/// refuses, rightless refuses for every type, and
/// badge/object/CDT fields never decide. Hand counts: rights
/// sweep `0..32` = 31 valid + 1 invalid (0); type sweep with
/// READ over all 14 variants = 13 valid + 1 invalid (Null);
/// with NONE all 14 refuse.
#[test]
fn validate_request_oracle_cap_predicate_grid() {
    let entry = TEXT_BASE + 0x10;
    let wins = windows();
    let args = [0xA5u8; 8];
    // Rights sweep over every reachable subset of ALL (0..32).
    let (mut valid, mut invalid) = (0usize, 0usize);
    for bits in 0..32u32 {
        let cap = Capability::new(CapType::Endpoint, CapRights::from_bits(bits), 0x42);
        let expected = bits != 0;
        assert_eq!(
            crate::spawn::init_cap_valid(&cap),
            expected,
            "rights bits {bits:#07b}"
        );
        assert_eq!(
            validate_caps(&[cap]),
            if expected {
                Ok(())
            } else {
                Err(SpawnError::InvalidCap)
            },
            "validate_caps at rights bits {bits:#07b}"
        );
        if expected { valid += 1 } else { invalid += 1 }
    }
    assert_eq!((valid, invalid), (31, 1), "rights sweep hand counts");
    for rights in [
        CapRights::READ,
        CapRights::WRITE,
        CapRights::EXECUTE,
        CapRights::GRANT,
        CapRights::REVOKE,
        CapRights::ALL,
        CapRights::RW,
    ] {
        assert!(
            crate::spawn::init_cap_valid(&Capability::new(
                CapType::Endpoint,
                rights,
                0x42
            )),
            "named rights {rights:?} must admit"
        );
    }
    assert!(!crate::spawn::init_cap_valid(&Capability::new(
        CapType::Endpoint,
        CapRights::NONE,
        0x42
    )));
    // Bits outside ALL mask away: 0x20 is rightless, 0xFF is ALL.
    assert_eq!(CapRights::from_bits(0x20), CapRights::NONE);
    assert_eq!(CapRights::from_bits(0xFF), CapRights::ALL);
    assert!(!crate::spawn::init_cap_valid(&Capability::new(
        CapType::Endpoint,
        CapRights::from_bits(0x20),
        0x42
    )));
    assert!(crate::spawn::init_cap_valid(&Capability::new(
        CapType::Endpoint,
        CapRights::from_bits(0xFF),
        0x42
    )));

    // Type sweep: all 14 variants with READ, then with NONE.
    let types = [
        CapType::Null,
        CapType::Untyped,
        CapType::Tcb,
        CapType::CNode,
        CapType::Endpoint,
        CapType::Notification,
        CapType::VSpace,
        CapType::Frame,
        CapType::IoPort,
        CapType::Interrupt,
        CapType::Policy,
        CapType::IoMem,
        CapType::SharedFrame,
        CapType::VirtioDevice,
    ];
    let (mut valid, mut invalid) = (0usize, 0usize);
    for t in types {
        let cap = Capability::new(t, CapRights::READ, 0x42);
        let expected = t != CapType::Null;
        assert_eq!(
            crate::spawn::init_cap_valid(&cap),
            expected,
            "type {t:?} with READ"
        );
        assert_eq!(
            crate::spawn::validate_request(&request(entry, &args, &[cap], &wins)),
            if expected {
                Ok(())
            } else {
                Err(SpawnError::InvalidCap)
            },
            "whole-request type {t:?}"
        );
        if expected { valid += 1 } else { invalid += 1 }
        assert!(
            !crate::spawn::init_cap_valid(&Capability::new(t, CapRights::NONE, 0x42)),
            "type {t:?} with NONE must refuse"
        );
    }
    assert_eq!((valid, invalid), (13, 1), "type sweep hand counts");
    // The type leg is independent of rights.
    assert!(!crate::spawn::init_cap_valid(&Capability::new(
        CapType::Null,
        CapRights::ALL,
        7
    )));
    assert!(!crate::spawn::init_cap_valid(&Capability::null()));

    // Handle fields never decide: badge, object_ref and
    // cdt_node are unread by the predicate.
    for (badge, obj, cdt) in [(0u64, 0u64, 0u32), (u64::MAX, u64::MAX, u32::MAX), (1, 0xDEAD, 42)] {
        let mut cap = good_cap();
        cap.badge = badge;
        cap.object_ref = obj;
        cap.cdt_node = cdt;
        assert!(
            crate::spawn::init_cap_valid(&cap),
            "good cap badge={badge} obj={obj:#x} cdt={cdt} must stay valid"
        );
        let mut bare = Capability::new(CapType::Endpoint, CapRights::NONE, 0);
        bare.badge = badge;
        bare.object_ref = obj;
        bare.cdt_node = cdt;
        assert!(
            !crate::spawn::init_cap_valid(&bare),
            "rightless cap stays invalid regardless of handle fields"
        );
    }
    // Position: an invalid entry refuses at head, middle, tail.
    for pos in 0..3 {
        let mut caps = p20_good_caps(3);
        caps[pos] = Capability::null();
        assert_eq!(
            validate_caps(&caps),
            Err(SpawnError::InvalidCap),
            "invalid cap at index {pos}"
        );
    }
    assert_eq!(validate_caps(&p20_good_caps(3)), Ok(()));
}

/// Precedence matrix: entry {covered, invalid, unmapped} x
/// args {good, empty, over} x caps {good, empty, over,
/// invalid} = 36 cells; the earliest fault in body order
/// (shape, coverage, args, caps-empty, caps-count, caps-valid)
/// must win, sub-validators must agree per cell, and a full
/// table must still report the validation fault (only the
/// all-valid cell reports TableFull). Hand counts: Invalid
/// 1*3*4=12, Unmapped 12, EmptyArg 1*1*4=4, TooLarge 4,
/// EmptyCap 1, TooMany 1, InvalidCap 1, Ok 1.
#[test]
fn validate_request_oracle_precedence_matrix() {
    let wins = windows();
    let wins_t = [(TEXT_BASE, TEXT_LEN)];
    let entries = [TEXT_BASE + 0x10, 0, 0x500_000];
    let good_args = vec![0xA5u8; 8];
    let empty_args: Vec<u8> = vec![];
    let big_args = vec![0xA5u8; 257];
    let arg_sets: [&Vec<u8>; 3] = [&good_args, &empty_args, &big_args];
    let good_caps = p20_good_caps(1);
    let empty_caps: Vec<Capability> = vec![];
    let over_caps = p20_good_caps(9);
    let invalid_caps = vec![Capability::null()];
    let cap_sets: [&Vec<Capability>; 4] = [&good_caps, &empty_caps, &over_caps, &invalid_caps];
    let valid_sets: [&[bool]; 4] = [&[true], &[], &[true, true, true, true, true, true, true, true, true], &[false]];
    let (mut c_invalid, mut c_unmapped, mut c_empty_args, mut c_large) = (0, 0, 0, 0);
    let (mut c_empty_caps, mut c_many, mut c_inv_cap, mut c_ok) = (0, 0, 0, 0);
    let mut cells: Vec<(usize, usize, usize)> = vec![];
    for ei in 0..3 {
        for ai in 0..3 {
            for ci in 0..4 {
                cells.push((ei, ai, ci));
                let entry = entries[ei];
                let args = arg_sets[ai];
                let caps = cap_sets[ci];
                let expected = oracle20_validate(entry, args.len(), valid_sets[ci], &wins_t);
                let label = format!("entry-state {ei} args-state {ai} caps-state {ci}");
                assert_eq!(
                    crate::spawn::validate_request(&request(entry, args, caps, &wins)),
                    expected,
                    "{label}"
                );
                assert_eq!(
                    validate_entry_args_and_caps(entry, args, caps, &wins),
                    expected,
                    "{label} (door-form twin)"
                );
                assert_eq!(
                    validate_entry_and_caps(entry, caps, &wins),
                    oracle20_validate(entry, 8, valid_sets[ci], &wins_t),
                    "{label} (no-args twin)"
                );
                match expected {
                    Ok(()) => c_ok += 1,
                    Err(SpawnError::InvalidEntryPoint) => c_invalid += 1,
                    Err(SpawnError::EntryPointUnmapped) => c_unmapped += 1,
                    Err(SpawnError::EmptyArgBlock) => c_empty_args += 1,
                    Err(SpawnError::ArgBlockTooLarge) => c_large += 1,
                    Err(SpawnError::EmptyCapSet) => c_empty_caps += 1,
                    Err(SpawnError::TooManyCaps) => c_many += 1,
                    Err(SpawnError::InvalidCap) => c_inv_cap += 1,
                    Err(SpawnError::TableFull) => panic!("validate_request must never report TableFull"),
                }
            }
        }
    }
    assert_eq!(cells.len(), 36, "matrix must cover 3 x 3 x 4 cells");
    assert_eq!(
        (c_invalid, c_unmapped, c_empty_args, c_large, c_empty_caps, c_many, c_inv_cap, c_ok),
        (12, 12, 4, 4, 1, 1, 1, 1),
        "precedence hand counts"
    );
    // Full table: validation still wins; only all-valid reports TableFull.
    let mut table = SpawnTable::<1>::new();
    table
        .spawn(&request(TEXT_BASE + 0x10, &good_args, &good_caps, &wins))
        .expect("setup spawn must succeed");
    let (mut c_full, mut c_fault) = (0usize, 0usize);
    for &(ei, ai, ci) in &cells {
        let entry = entries[ei];
        let args = arg_sets[ai];
        let caps = cap_sets[ci];
        let expected = oracle20_validate(entry, args.len(), valid_sets[ci], &wins_t);
        let expected_spawn: Result<usize, SpawnError> = match expected {
            Ok(()) => Err(SpawnError::TableFull),
            Err(e) => Err(e),
        };
        if expected_spawn == Err(SpawnError::TableFull) { c_full += 1 } else { c_fault += 1 }
        assert_eq!(
            table.spawn(&request(entry, args, caps, &wins)),
            expected_spawn,
            "full-table cell entry-state {ei} args-state {ai} caps-state {ci}"
        );
        assert_eq!((table.used(), table.free()), (1, 0), "full ledger must not drift");
    }
    assert_eq!((c_full, c_fault), (1, 35), "full-table hand counts");
    // Pairwise hand pins, independent of the oracle function.
    let good_entry = TEXT_BASE + 0x10;
    assert_eq!(
        crate::spawn::validate_request(&request(0, &empty_args, &invalid_caps, &wins)),
        Err(SpawnError::InvalidEntryPoint)
    );
    assert_eq!(
        crate::spawn::validate_request(&request(0x500_000, &big_args, &empty_caps, &wins)),
        Err(SpawnError::EntryPointUnmapped)
    );
    assert_eq!(
        crate::spawn::validate_request(&request(good_entry, &empty_args, &over_caps, &wins)),
        Err(SpawnError::EmptyArgBlock)
    );
    assert_eq!(
        crate::spawn::validate_request(&request(good_entry, &big_args, &invalid_caps, &wins)),
        Err(SpawnError::ArgBlockTooLarge)
    );
    let mut nine_bad_first = p20_good_caps(9);
    nine_bad_first[0] = Capability::null();
    assert_eq!(
        crate::spawn::validate_request(&request(good_entry, &good_args, &nine_bad_first, &wins)),
        Err(SpawnError::TooManyCaps),
        "count beats per-cap validity even at the head"
    );
    assert_eq!(
        crate::spawn::validate_request(&request(good_entry, &good_args, &empty_caps, &wins)),
        Err(SpawnError::EmptyCapSet)
    );
}

/// Stack-top supplement: `SpawnRequest` carries no stack top —
/// the stack-top gate in this module is `arg_delivery_layout`,
/// whose 100-cell grid is proc16. This supplement pins the
/// canonical-edge and tiny-top cells that grid does not reach
/// (`DIRECT_MAP - 1`, `MAX-1`, `MAX`, tops 1/15/16/17/31/32/33)
/// against the same proc16 oracle. 14 tops x 7 lens = 98 cells;
/// hand-derived deliveries: top 17 -> 1 (len 1 at base 16),
/// 31 -> 1, 32 -> 2, 33 -> 3, canonical-max -> 5 (lens
/// 1/16/17/255/256); every other top delivers none; lens 0 and
/// 257 refuse everywhere. Total 12 Some, 86 None.
#[test]
fn validate_request_oracle_stack_top_supplement() {
    let top_max = ORACLE_USER_TOP;
    let direct = ORACLE_DIRECT_MAP;
    let max = u64::MAX;
    // Hand spots, independent of the oracle function.
    let spot = arg_delivery_layout(17, 1).expect("top 17 len 1 delivers at 16");
    assert_eq!((spot.block_ptr, spot.new_rsp), (16, 16));
    assert!(
        arg_delivery_layout(16, 1).is_none(),
        "raw base 15 aligns down to zero"
    );
    assert!(
        arg_delivery_layout(1, 1).is_none(),
        "raw base 0 aligns down to zero"
    );
    let spot = arg_delivery_layout(33, 17).expect("top 33 len 17 delivers at 16");
    assert_eq!((spot.block_ptr, spot.new_rsp), (16, 16));
    let spot = arg_delivery_layout(top_max, 1).expect("canonical max delivers");
    assert_eq!(spot.block_ptr, 0x0000_7FFF_FFFF_FFF0);
    assert!(
        arg_delivery_layout(direct - 1, 1).is_none(),
        "direct-1 is above the user top: non-canonical"
    );
    assert!(
        arg_delivery_layout(max, 1).is_none(),
        "MAX is in the kernel half"
    );

    let tops: [(&str, u64); 14] = [
        ("zero", 0),
        ("one", 1),
        ("top-15", 15),
        ("top-16", 16),
        ("top-17", 17),
        ("top-31", 31),
        ("top-32", 32),
        ("top-33", 33),
        ("canonical-max", top_max),
        ("canonical-max+1", top_max + 1),
        ("direct-1", direct - 1),
        ("direct", direct),
        ("max-1", max - 1),
        ("max", max),
    ];
    let lens = [0usize, 1, 16, 17, 255, 256, 257];
    let (mut cells, mut deliveries) = (0usize, 0usize);
    let (mut saw_noncanon, mut saw_kernel) = (false, false);
    let (mut saw_underflow, mut saw_alignzero) = (false, false);
    for (top_name, top) in tops {
        for len in lens {
            cells += 1;
            let (class, expected) = oracle_arg_delivery(top, len);
            match class {
                OracleClass::NonCanonical => saw_noncanon = true,
                OracleClass::KernelHalf => saw_kernel = true,
                OracleClass::Underflow => saw_underflow = true,
                OracleClass::AlignedZero => saw_alignzero = true,
                _ => {}
            }
            let actual = arg_delivery_layout(top, len);
            match expected {
                None => assert!(
                    actual.is_none(),
                    "top {top_name} ({top:#x}) len {len} must refuse"
                ),
                Some((want_ptr, want_rsp)) => {
                    deliveries += 1;
                    let layout = actual.unwrap_or_else(|| {
                        panic!("top {top_name} ({top:#x}) len {len} must deliver")
                    });
                    assert_eq!(
                        (layout.block_ptr, layout.new_rsp),
                        (want_ptr, want_rsp),
                        "top {top_name} len {len} layout"
                    );
                }
            }
        }
    }
    assert_eq!(cells, 98, "grid must cover 14 tops x 7 lens");
    assert_eq!(deliveries, 12, "hand-derived delivery count must hold");
    assert!(
        saw_noncanon && saw_kernel && saw_underflow && saw_alignzero,
        "supplement edge classes must all occur"
    );
}

/// Source pin: the body order the oracle was derived from, so a
/// production reorder breaks here even where outcomes coincide
/// today — shape spelling in `entry_shape_valid`, zero-length
/// then overflow legs in `covers`, shape before the window cap
/// in `validate_entry_mapped`, empty/count/per-cap order in
/// `validate_caps`, entry/args/caps order in the door-form,
/// one-definition delegation in `validate_request`, and
/// validate-before-claim in `SpawnTable::spawn`.
#[test]
fn validate_request_oracle_body_order_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/spawn.rs");
    let shape = window_from(
        &src,
        "pub const fn entry_shape_valid(",
        "pub const fn init_cap_valid(",
    );
    assert!(
        shape.contains("entry != 0 && entry <= USER_CANONICAL_TOP && entry < DIRECT_MAP_OFFSET"),
        "shape body must keep its exact three-leg spelling: {shape}"
    );
    let covers = window_from(&src, "pub const fn covers(", "/// Spawn-time inputs");
    let zero_at = covers.find("self.len == 0").expect("zero-length leg must exist");
    let add_at = covers.find("checked_add").expect("overflow leg must exist");
    let none_at = covers.find("None => false").expect("overflow refusal must exist");
    assert!(
        zero_at < add_at && add_at < none_at,
        "covers order must be zero-length, then overflow refusal"
    );
    let mapped = window_from(
        &src,
        "pub fn validate_entry_mapped(",
        "pub fn validate_caps(",
    );
    let shape_at = mapped.find("entry_shape_valid").expect("shape leg must exist");
    let cap_at = mapped.find("MAX_EXEC_WINDOWS").expect("window cap must exist");
    let unmapped_at = mapped
        .find("SpawnError::EntryPointUnmapped")
        .expect("unmapped refusal must exist");
    assert!(
        shape_at < cap_at && cap_at < unmapped_at,
        "mapped order must be shape, then capped coverage scan"
    );
    let caps = window_from(
        &src,
        "pub fn validate_caps(",
        "pub const fn validate_arg_block_len(",
    );
    let empty_at = caps.find("caps.is_empty()").expect("empty leg must exist");
    let count_at = caps
        .find("caps.len() > MAX_INIT_CAPS")
        .expect("count leg must exist");
    let valid_at = caps.find("init_cap_valid(cap)").expect("per-cap leg must exist");
    assert!(
        empty_at < count_at && count_at < valid_at,
        "caps order must be empty, then count, then per-cap validity"
    );
    let door = window_from(
        &src,
        "pub fn validate_entry_args_and_caps(",
        "pub fn validate_request(",
    );
    let entry_at = door
        .find("validate_entry_mapped(entry, exec_windows)?;")
        .expect("entry leg must exist");
    let args_at = door.find("validate_args(args)?;").expect("args leg must exist");
    let caps_at = door.find("validate_caps(caps)").expect("caps leg must exist");
    assert!(
        entry_at < args_at && args_at < caps_at,
        "door-form order must be entry, then args, then caps"
    );
    let req = window_from(
        &src,
        "pub fn validate_request(",
        "// ELF64 admission evidence",
    );
    assert!(
        req.contains("validate_entry_args_and_caps(req.entry, req.args, req.caps, req.exec_windows)"),
        "validate_request must delegate to the one door-form definition: {req}"
    );
    let spawn = window_from(&src, "pub fn spawn(&mut self", "/// Return a slot");
    let validate_at = spawn
        .find("validate_request(req)?;")
        .expect("spawn must validate first");
    let claim_at = spawn
        .find("self.occupied[slot] = true")
        .expect("slot claim must exist");
    let full_at = spawn.find("SpawnError::TableFull").expect("full refusal must exist");
    assert!(
        validate_at < claim_at && claim_at < full_at,
        "spawn order must be validate, then claim, then TableFull"
    );
}

// ---------------------------------------------------------------------
// Lane 3 proc21: TCB arg-block lifecycle at field level (scheduler
// not host-mountable, so source pins). Complements the proc11/12
// carriage pins, the proc13 delivery-lifecycle pins, and the
// proc18 funnel pin: (1) the CONFIGURE store pair lands exactly
// once in the whole syscall file, inside the commit Ok arm (and
// never in the Err arm), targeting the TCB fields whose
// construction defaults are the zero pair; (2) delivery snapshots
// len/block, copies with `?`, seeds the frame (switch_ctx RDI/RSI
// args plus context rsp/rdi/rsi) from the layout/stored len, and
// only then zeroes the block and clears the length; (3) both
// Inactive guards precede the copy; (4) the legacy zero-len path
// stores/clears nothing: delivery early-returns before admission,
// and the CONFIGURE carriage window holds no TCB store at all.
// ---------------------------------------------------------------------

/// Pin (1): exactly one CONFIGURE store pair in the syscall file,
/// inside the commit Ok arm; the Err arm stores nothing. The TCB
/// fields are born as the adjacent zero pair at construction.
#[test]
fn arg_block_configure_store_pair_exactly_once_in_ok_arm_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert_eq!(
        src.matches("tcb.arg_block = arg_block;").count(),
        1,
        "the stored block must be written at exactly one CONFIGURE site"
    );
    assert_eq!(
        src.matches("tcb.arg_block_len = arg_block_len;").count(),
        1,
        "the stored length must be written at exactly one CONFIGURE site"
    );
    let arm = window_from(&src, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
    let commit_at = arm
        .find("configure_user_thread_identity_checked(")
        .expect("CONFIGURE identity commit must exist");
    let ok_at = arm[commit_at..]
        .find("Ok(()) => {")
        .expect("commit Ok arm must exist")
        + commit_at;
    let store_at = arm
        .find("tcb.arg_block = arg_block;")
        .expect("Ok arm must store the block local");
    let len_store_at = arm
        .find("tcb.arg_block_len = arg_block_len;")
        .expect("Ok arm must store the length local");
    let err_at = arm[ok_at..]
        .find("Err(err) => {")
        .expect("commit Err arm must exist")
        + ok_at;
    assert!(
        commit_at < ok_at && ok_at < store_at && store_at < len_store_at && len_store_at < err_at,
        "the single store pair must sit inside the Ok arm, block then length"
    );
    assert!(
        !arm[err_at..].contains("tcb.arg_block = arg_block;")
            && !arm[err_at..].contains("tcb.arg_block_len = arg_block_len;"),
        "a refused CONFIGURE must store nothing in the target TCB"
    );

    let tcb = crate::source_pins::read_anchor("kernel/src/sched/tcb.rs");
    assert_eq!(
        tcb.matches("arg_block: [0; super::spawn::MAX_ARG_BLOCK],").count(),
        1,
        "the block field must be zero-initialized at exactly one construction site"
    );
    assert_eq!(
        tcb.matches("arg_block_len: 0,").count(),
        1,
        "the length field must start at zero at exactly one construction site"
    );
    let block_init_at = tcb
        .find("arg_block: [0; super::spawn::MAX_ARG_BLOCK],")
        .expect("construction block zero must exist");
    let len_init_at = tcb[block_init_at..]
        .find("arg_block_len: 0,")
        .expect("construction length zero must follow the block zero")
        + block_init_at;
    assert!(
        len_init_at - block_init_at < 80,
        "construction defaults must be the adjacent zero pair (0 = no carriage)"
    );
}

/// Pin (2): delivery order snapshot -> copy with `?` -> frame seed
/// (switch_ctx RDI/RSI args, then context rsp/rdi/rsi) -> block
/// zero -> length clear. The seed words come from the layout block
/// pointer and the snapshotted stored length, before any clear.
#[test]
fn arg_block_delivery_frame_seed_written_before_clear_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);

    let len_snap_at = window
        .find("let len = entry_slot.tcb.arg_block_len;")
        .expect("delivery must snapshot the stored length");
    let block_snap_at = window
        .find("let block = entry_slot.tcb.arg_block;")
        .expect("delivery must snapshot the stored block");
    let copy_at = window
        .find("copy_to_user_in_vspace(vspace, layout.block_ptr, &block[..len])")
        .expect("delivery must copy the snapshot to the layout pointer");
    let copy_q_at = window
        .find(".map_err(|_| \"arg block delivery copy failed\")?;")
        .expect("copy failure must propagate with ?");
    assert!(
        len_snap_at < block_snap_at && block_snap_at < copy_at && copy_at < copy_q_at,
        "order must be snapshot len/block, then the stored-plan copy with ?"
    );

    let frame_at = window
        .find("entry_slot.switch_ctx = crate::arch::Context::new_user_thread(")
        .expect("delivery must rewrite the frozen switch frame");
    let seed = &window[frame_at..];
    let seed_ptr_at = seed
        .find("layout.block_ptr,")
        .expect("switch_ctx seed must pass the layout block pointer as RDI");
    let seed_len_at = seed
        .find("len as u64,")
        .expect("switch_ctx seed must pass the stored length as RSI");
    assert!(
        copy_q_at < frame_at && seed_ptr_at < seed_len_at,
        "the frame rewrite must follow the successful copy, RDI arg before RSI arg"
    );

    let rsp_at = window
        .find("entry_slot.tcb.context.rsp = layout.new_rsp;")
        .expect("delivery must seed context rsp from the layout");
    let rdi_at = window
        .find("entry_slot.tcb.context.rdi = layout.block_ptr;")
        .expect("delivery must seed context rdi from the layout block pointer");
    let rsi_at = window
        .find("entry_slot.tcb.context.rsi = len as u64;")
        .expect("delivery must seed context rsi from the stored length");
    let zero_at = window
        .find("entry_slot.tcb.arg_block = [0; crate::sched::spawn::MAX_ARG_BLOCK];")
        .expect("delivery must zero the stored block after seeding");
    let clear_at = window
        .find("entry_slot.tcb.arg_block_len = 0;")
        .expect("delivery must clear the stored length last");
    assert!(
        frame_at < rsp_at && rsp_at < rdi_at && rdi_at < rsi_at && rsi_at < zero_at && zero_at < clear_at,
        "order must be frame seed, then context rsp/rdi/rsi, then block zero, then length clear"
    );
    for needle in [
        "entry_slot.tcb.context.rsp = layout.new_rsp;",
        "entry_slot.tcb.context.rdi = layout.block_ptr;",
        "entry_slot.tcb.context.rsi = len as u64;",
    ] {
        assert_eq!(
            window.matches(needle).count(),
            1,
            "frame seed site must be unique: {needle}"
        );
    }
}

/// Pin (3): Inactive-only delivery — the probe guard (Inactive and
/// a pending block) precedes admission, and the under-EDIT recheck
/// (Inactive and still pending) precedes layout and copy.
#[test]
fn arg_block_delivery_inactive_guard_precedes_copy_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);

    let probe_state_at = window
        .find("entry.tcb.state == ThreadState::Inactive")
        .expect("probe must pend only on Inactive");
    let probe_len_at = window
        .find("entry.tcb.arg_block_len > 0")
        .expect("probe must pend only on a stored block");
    let begin_at = window
        .find("vspace_thread_admission_begin(vspace)")
        .expect("admission must follow the probe");
    let recheck_state_at = window
        .find("entry_slot.tcb.state != ThreadState::Inactive")
        .expect("recheck must demand Inactive under EDIT");
    let recheck_len_at = window
        .find("entry_slot.tcb.arg_block_len == 0")
        .expect("recheck must demand a still-pending block");
    let layout_at = window
        .find("spawn::arg_delivery_layout(")
        .expect("layout must follow the recheck");
    let copy_at = window
        .find("copy_to_user_in_vspace(vspace, layout.block_ptr")
        .expect("copy must follow layout");
    assert!(
        probe_state_at < probe_len_at && probe_len_at < begin_at,
        "probe guard (Inactive, pending block) must precede admission"
    );
    assert!(
        begin_at < recheck_state_at
            && recheck_state_at < recheck_len_at
            && recheck_len_at < layout_at
            && layout_at < copy_at,
        "recheck guard (Inactive, still pending) must precede layout and copy"
    );
}

/// Pin (4): the legacy zero-len path stores and clears nothing.
/// Delivery: the probe's fallthrough returns Ok before admission,
/// so no copy, zero, or clear runs for a zero stored length.
/// CONFIGURE: the carriage window (zero-init locals through the
/// carried fill/gate/copy) holds no TCB store — the sole store
/// pair is the post-commit Ok-arm pair pinned above.
#[test]
fn arg_block_zero_len_legacy_path_stores_and_clears_nothing_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);
    let early_at = window
        .find("_ => return Ok(()),")
        .expect("zero-len probe fallthrough must return Ok untouched");
    let begin_at = window
        .find("vspace_thread_admission_begin(vspace)")
        .expect("admission must exist after the probe");
    assert!(
        early_at < begin_at,
        "the zero-len fallthrough must precede admission (legacy no-op)"
    );
    let pre_admission = &window[..begin_at];
    assert!(
        !pre_admission.contains("copy_to_user_in_vspace")
            && !pre_admission.contains("arg_block = [0;")
            && !pre_admission.contains("arg_block_len = 0;"),
        "the legacy zero-len path must not copy, zero, or clear"
    );

    let arm_src = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let carriage = window_from(
        &arm_src,
        "let arg_block_carried",
        "let cspace_root_override",
    );
    assert!(
        carriage.contains("let mut arg_block = [0u8; crate::sched::spawn::MAX_ARG_BLOCK];")
            && carriage.contains("let mut arg_block_len = 0usize;"),
        "carriage locals must start at the zero pair (zero-pair = no fill)"
    );
    assert!(
        !carriage.contains("tcb.arg_block"),
        "the carriage window must hold no TCB store (store stays post-commit)"
    );
}

// ---------------------------------------------------------------------
// Lane 3 proc22: destroy/reuse window audit for
// `deliver_arg_block_at_start` (wave-22 Lane 7 noted `destroy_vspace`
// takes no EDIT lock, which blocked peer-site hoisting). Question:
// while delivery holds `THREADS[peer]` and copies the arg block into
// the peer frame, can `destroy_vspace` (or a cspace-free path) free
// or re-mint the destination between the Inactive recheck and the
// copy?
//
// Verdict (TESTED only, source level): no race demonstrated. The
// exclusion chain has three independent legs, none of them EDIT
// against destroy (destroy takes no EDIT at all — pin 2):
// (1) the CREATED_VSPACES admission interlock: delivery's
// `thread_admissions` increment and destroy's claim check-and-set
// serialise on the same registry lock, so either delivery is refused
// (`destroying`) before any copy, or destroy is refused
// (`thread_admissions != 0`) for the whole bracketed copy;
// (2) `THREADS[peer]` held across recheck+copy blocks the delete
// phase-1 publish and the slot erase, and blocks the destroy scan
// on that slot — the scan then observes the peer and refuses unless
// the peer is the dying quiescent owner, a shape the recheck's
// `dying` leg refuses;
// (3) the under-EDIT recheck (generation, dying, vspace_root) closes
// the probe-to-admission gap, including the unregistered-root
// admission arm: a freed-then-reminted PML4 can only be reached by a
// new generation, which the recheck refuses. Slot reuse always
// mints a fresh monotonic generation (pin 4).
//
// Cspace legs: `destroy_cspace`, `revoke_cap_in_slot`, and
// `unbind_tcb_objects_for` take CAP_SPACE (+ CDT/PMM) only — delivery's
// locks do not exclude them. They cannot erase the peer TCB
// (TCB-bearing cspaces are refused before any free; unbind runs only
// after the slot erase) and cannot destroy the VSpace (no such call);
// revoke frees no PMM frame at all. Their PMM frees (untyped ranges,
// directly-owned frames) are cap-reference guarded.
//
// Residual, precisely: a destination frame backed by a Frame/untyped
// cap whose last cap reference disappears via `destroy_cspace` while
// its mapping persists, in a cspace holding no TCB cap, would be
// PMM-freed without EDIT/THREADS/admission exclusion — delivery's
// locks do not cover CAP_SPACE holders. No in-tree path constructs
// that shape for this destination: the auto-provisioned stack is a
// PMM-direct frame with no Frame cap (pin 5), released only through
// the EDIT-taking unmap funnel (pin 6); the peer cspace is
// TCB-refused; any other cspace's free is reference-guarded. A fix
// for that theoretical shape would live in `cap/space.rs` (not
// scheduler-owned), so per the lane rule this lands pins + this
// comment only — no production change, no lock-order change.
// ---------------------------------------------------------------------

/// Pin (1): delivery brackets EDIT+THREADS+copy inside one admission:
/// probe lock, admission begin, EDIT wrapper, peer THREADS lock,
/// vspace_root recheck, copy, admission end — in that order.
#[test]
fn arg_block_delivery_admission_brackets_edit_thread_copy_pin() {
    let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let window = deliver_fn_window(&src);
    let probe_at = window
        .find("let thread = THREADS[thread_idx].lock();")
        .expect("probe must take the peer THREADS lock first");
    let begin_at = window
        .find("crate::mm::vmm::vspace_thread_admission_begin(vspace)")
        .expect("admission must begin after the probe");
    let edit_at = window
        .find("crate::mm::vmm::with_page_table_edit_locked(|| {")
        .expect("the copy section must run under the EDIT wrapper");
    let inner_at = window
        .find("let mut thread = THREADS[thread_idx].lock();")
        .expect("the copy section must re-take the peer THREADS lock");
    let root_at = window
        .find("entry_slot.tcb.vspace_root != vspace")
        .expect("the recheck must pin the probed vspace root");
    let copy_at = window
        .find("copy_to_user_in_vspace(vspace, layout.block_ptr")
        .expect("the copy must follow the recheck under the same hold");
    let end_at = window
        .find("crate::mm::vmm::vspace_thread_admission_end(vspace);")
        .expect("admission must end after the EDIT section");
    assert!(
        probe_at < begin_at
            && begin_at < edit_at
            && edit_at < inner_at
            && inner_at < root_at
            && root_at < copy_at
            && copy_at < end_at,
        "admission must bracket EDIT + THREADS + recheck + copy (probe < begin < EDIT < THREADS < root recheck < copy < end)"
    );
}

/// Pin (2): the CREATED_VSPACES interlock is atomic on one registry
/// lock in both directions — admission increments only under
/// `!destroying` (unregistered roots admitted), destroy's claim
/// refuses on a live admission and sets `destroying` before any
/// scan/free — and destroy takes no EDIT lock at all, so EDIT is
/// never the destroy exclusion.
#[test]
fn vspace_destroy_claim_admission_interlock_pin() {
    let vmm = crate::source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let begin = window_from(
        &vmm,
        "pub fn vspace_thread_admission_begin(",
        "pub fn vspace_thread_admission_end(",
    );
    let destroying_at = begin
        .find("Some(entry) if !entry.destroying => {")
        .expect("admission must refuse a destroying-claimed root");
    let incr_at = begin
        .find("entry.thread_admissions = entry.thread_admissions.saturating_add(1);")
        .expect("admission must increment under the registry lock");
    assert!(
        destroying_at < incr_at && begin.contains("None => true,"),
        "admission must increment only when !destroying; unregistered (kernel) roots pass"
    );

    let inner = window_from(
        &vmm,
        "fn destroy_vspace_inner(",
        "/// A1 bringup evidence",
    );
    let registry_at = inner
        .find("CREATED_VSPACES.lock()")
        .expect("destroy must claim under the registry lock first");
    let admissions_at = inner
        .find("entry.thread_admissions != 0")
        .expect("the claim must refuse a live admission");
    let refusal_at = inner
        .find("VSpace has a thread admission in progress")
        .expect("the claim refusal must name the live admission");
    let set_at = inner
        .find("entry.destroying = true;")
        .expect("the claim must set destroying before scanning");
    let scan_at = inner
        .find("vspace_has_no_cpu_or_thread_users(root, owner)?;")
        .expect("the claim must precede the thread-user scan");
    let free_at = inner
        .find("pmm.free(root, 0);")
        .expect("the PML4 must be freed only after the scan");
    let clear_at = inner[free_at..]
        .find("*slot = None;")
        .expect("the registry record must be released after the free")
        + free_at;
    assert!(
        registry_at < admissions_at
            && admissions_at < refusal_at
            && refusal_at < set_at
            && set_at < scan_at
            && scan_at < free_at
            && free_at < clear_at,
        "claim order must be registry lock, admission refusal, destroying set, scan, free, record release"
    );
    assert!(
        !inner.contains("lock_page_table_edit")
            && !inner.contains("with_page_table_edit_locked")
            && !inner.contains("PAGE_TABLE_EDIT_LOCK"),
        "destroy_vspace_inner must take no EDIT lock (admission + scan are its exclusion, not EDIT)"
    );
}

/// Pin (3): the destroy scan takes every THREADS slot in turn; any
/// entry still naming the root refuses unless it is the recorded
/// owner in the exact quiescent shape (identity, Inactive, dying,
/// no CPU, no switch-out). Plain destroy (owner `None`) refuses on
/// any root user whatsoever.
#[test]
fn vspace_destroy_scan_locks_every_thread_pin() {
    let vmm = crate::source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let scan = window_from(
        &vmm,
        "fn vspace_has_no_cpu_or_thread_users(",
        "fn validate_user_half(",
    );
    let active_at = scan
        .find("cannot destroy the active VSpace")
        .expect("the active-vspace leg must exist");
    let loop_at = scan
        .find("for idx in 0..crate::sched::scheduler::MAX_THREADS {")
        .expect("the scan must sweep every thread slot");
    let lock_at = scan
        .find("crate::sched::scheduler::THREADS[idx].lock()")
        .expect("the scan must lock each slot in turn");
    let root_at = scan
        .find("if entry.tcb.vspace_root != root {")
        .expect("the scan must match on the vspace root");
    let identity_at = scan
        .find("identity.matches(idx, entry.tcb.generation)")
        .expect("owner quiescence must pin the full identity");
    let inactive_at = scan
        .find("entry.tcb.state == crate::sched::lifetime::ThreadState::Inactive")
        .expect("owner quiescence must demand Inactive");
    let dying_at = scan
        .find("entry.tcb.dying")
        .expect("owner quiescence must demand dying");
    let cpu_at = scan
        .find("entry.tcb.active_on_cpu.is_none()")
        .expect("owner quiescence must demand no CPU");
    let switch_at = scan
        .find("entry.tcb.switch_out.is_none()")
        .expect("owner quiescence must demand no switch-out");
    let refusal_at = scan
        .find("return Err(\"VSpace has live thread users\");")
        .expect("a live root user must refuse the destroy");
    assert!(
        active_at < loop_at
            && loop_at < lock_at
            && lock_at < root_at
            && identity_at < inactive_at
            && inactive_at < dying_at
            && dying_at < cpu_at
            && cpu_at < switch_at
            && switch_at < refusal_at,
        "scan order must be active leg, per-slot lock, root match, quiescence legs, refusal"
    );
    assert!(
        scan.contains(".unwrap_or(false)"),
        "plain destroy (no owner) must refuse on any root user (quiescence defaults false)"
    );
}

/// Pin (4): the reaper destroys only a proven-quiescent owner, the
/// delete erase (`*thread = None`) sits between the phase-1 dying
/// publish and the cspace unbind, and slot reuse always mints a
/// fresh monotonic generation — so a re-minted destination is
/// unreachable for a stale delivery identity.
#[test]
fn reaper_quiescence_before_destroy_and_erase_before_unbind_pin() {
    let sched = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let quiescent = window_from(
        &sched,
        "fn pending_exit_is_quiescent(",
        "fn retryable_destroy_error(",
    );
    let lock_at = quiescent
        .find("let thread = THREADS[identity.index].lock();")
        .expect("quiescence must take the owner THREADS lock");
    let gen_at = quiescent
        .find("entry.tcb.generation == identity.generation")
        .expect("quiescence must pin the generation");
    let dying_at = quiescent
        .find("entry.tcb.dying")
        .expect("quiescence must demand dying");
    let inactive_at = quiescent
        .find("entry.tcb.state == ThreadState::Inactive")
        .expect("quiescence must demand Inactive");
    let cpu_at = quiescent
        .find("entry.tcb.active_on_cpu.is_none()")
        .expect("quiescence must demand no CPU");
    let switch_at = quiescent
        .find("entry.tcb.switch_out.is_none()")
        .expect("quiescence must demand no switch-out");
    assert!(
        lock_at < gen_at
            && gen_at < dying_at
            && dying_at < inactive_at
            && inactive_at < cpu_at
            && cpu_at < switch_at,
        "quiescence order must be lock, generation, dying, Inactive, no CPU, no switch-out"
    );

    let reap = window_from(&sched, "fn reap_exited_thread(", "#[unsafe(no_mangle)]");
    let quiet_at = reap
        .find("pending_exit_is_quiescent(identity)")
        .expect("the reaper must prove quiescence first");
    let destroy_at = reap
        .find("destroy_vspace_for_owner(record.vspace, identity)")
        .expect("the reaper must destroy for the proven owner");
    let erase_call_at = reap
        .find("delete_thread_identified_after_vspace_destroy(identity)")
        .expect("the reaper must erase the TCB only after the destroy");
    assert!(
        quiet_at < destroy_at && destroy_at < erase_call_at,
        "reaper order must be quiescence, owner destroy, TCB erase"
    );

    let delete = window_from(
        &sched,
        "fn delete_thread_identified_inner(",
        "/// Fastpath context switch",
    );
    let publish_at = delete
        .find("entry.tcb.dying = true;")
        .expect("phase 1 must publish dying under the TCB lock");
    let erase_at = delete[publish_at..]
        .find("*thread = None;")
        .expect("phase 3 must erase the slot under the same lock")
        + publish_at;
    let unbind_at = delete
        .find("crate::cap::space::unbind_tcb_objects_for(identity);")
        .expect("cspace unbind must follow the slot erase");
    assert!(
        publish_at < erase_at && erase_at < unbind_at,
        "delete order must be dying publish, slot erase, cspace unbind"
    );

    let tcb = crate::source_pins::read_anchor("kernel/src/sched/tcb.rs");
    assert_eq!(
        tcb.matches("NEXT_GENERATION.fetch_add(1, core::sync::atomic::Ordering::Relaxed)")
            .count(),
        1,
        "the sole generation mint must be the monotonic fetch_add in Tcb::new"
    );
}

/// Pin (5): `destroy_cspace` frees no TCB and touches no VSpace or
/// THREADS — TCB-bearing cspaces are refused (twice: preflight and
/// post-clear) before any object free, every free is cap-reference
/// guarded, and the SYS_PROCESS_EXIT site deletes siblings before
/// destroying the cspace. The auto-provisioned destination frame is
/// PMM-direct (no Frame cap, no retype), funnel-mapped at CONFIGURE.
#[test]
fn cspace_destroy_refuses_tcb_and_never_touches_vspace_or_threads_pin() {
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let win = window_from(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    assert!(
        win.contains("let mut space = CAP_SPACE.lock();"),
        "destroy_cspace must run under the CAP_SPACE lock"
    );
    let refusal = "return Err(\"cspace still owns a TCB object (A3 ordering)\");";
    assert_eq!(
        win.matches(refusal).count(),
        2,
        "both TCB preflights (pre-mutation and post-clear) must refuse"
    );
    let refusal_at = win.find(refusal).expect("the preflight refusal must exist");
    let phase3_at = win
        .find("Phase 3: free unreferenced objects")
        .expect("object frees must be Phase 3");
    assert!(
        refusal_at < phase3_at,
        "the TCB refusal must precede every object free"
    );
    assert_eq!(
        win.matches("space.object_referenced(cap_type, obj_id)").count(),
        2,
        "untyped and main-loop frees must both be cap-reference guarded"
    );
    assert!(
        win.contains("Unreachable: the preflight above refuses TCB-bearing"),
        "the Tcb free arm must stay unreachable-continue behind the preflight"
    );
    assert!(
        !win.contains("destroy_vspace")
            && !win.contains("CREATED_VSPACES")
            && !win.contains("THREADS[")
            && !win.contains("lock_page_table_edit")
            && !win.contains("with_page_table_edit_locked"),
        "destroy_cspace must never destroy a VSpace, erase a thread, or take EDIT/registry locks"
    );

    let arm = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let exit = window_from(&arm, "SYS_PROCESS_EXIT =>", "Mark dying + block permanently");
    let sibling_at = exit
        .find("scheduler::delete_thread_identified(*identity)")
        .expect("the exit door must delete siblings first");
    let cspace_at = exit
        .find("crate::cap::space::destroy_cspace(own_cspace)")
        .expect("the exit door must destroy the cspace after sibling deletes");
    assert!(
        sibling_at < cspace_at,
        "SYS_PROCESS_EXIT order must be sibling TCB deletes, then cspace destroy"
    );

    // Wave47 lane3: provisioning moved to the shared helper so
    // the reuse/refusal legs share one path; the PMM-direct
    // alloc + funnel-map shape is pinned in the helper body,
    // and the arm must call it with no Frame cap or retype.
    let prov = window_from(
        &arm,
        "Auto-provision user stack when stack_top == 0",
        "Lane 3 proc6: TOCTOU narrowing",
    );
    assert!(
        prov.contains("provision_stack_frame(vspace_root, stack_va)")
            && !prov.contains("CapType::Frame")
            && !prov.contains("retype"),
        "auto-provision must call the PMM-direct helper, with no Frame cap or retype"
    );
    let helpers = crate::source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    let helper = window_from(
        &helpers,
        "pub(super) fn provision_stack_frame(",
        "pub(super) fn release_provisioned_user_stack(",
    );
    let alloc_at = helper
        .find("match pmm.allocate(0) {")
        .expect("the auto-provisioned stack must be a PMM-direct frame");
    let map_at = helper
        .find(".map_page(")
        .expect("the auto-provisioned stack must be funnel-mapped");
    assert!(
        alloc_at < map_at
            && !helper.contains("CapType::Frame")
            && !helper.contains("retype"),
        "auto-provision must allocate PMM-direct and funnel-map, with no Frame cap or retype"
    );
}

/// Pin (6): the provisioned-stack release path is EDIT-excluded
/// during a delivery copy — the unmap funnel takes the page-table
/// edit lock before touching the PTE, and the releaser frees the
/// frame only after that funnel unmap returns.
#[test]
fn provisioned_stack_release_is_edit_funnel_pin() {
    let vmm = crate::source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let unmap = window_from(&vmm, "pub fn unmap_page(&mut self", "pub fn translate");
    let edit_at = unmap
        .find("let _page_table_edit = PAGE_TABLE_EDIT_LOCK.lock();")
        .expect("the unmap funnel must take the EDIT lock");
    let pte_at = unmap
        .find("self.unmap_page_no_flush(virt)")
        .expect("the funnel must clear the PTE only under EDIT");
    assert!(
        edit_at < pte_at,
        "unmap funnel order must be EDIT take before PTE clear"
    );

    let helpers = crate::source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    let release = window_from(
        &helpers,
        "pub(super) fn release_provisioned_user_stack(",
        "pub(super) fn bound_tcb_identity(",
    );
    let unmap_at = release
        .find("vmm.unmap_page(VirtAddr::new(stack_va))")
        .expect("release must unmap through the funnel");
    let free_at = release
        .find("crate::mm::pmm::PMM.lock().free(stack_phys, 0);")
        .expect("release must free the frame after the funnel unmap");
    assert!(
        unmap_at < free_at,
        "release order must be funnel unmap before PMM free"
    );
}

/// Wave-24 Lane 3 (proc23): close-out of the wave-23 theoretical
/// cspace residual. Claim under test: during arg-block delivery a
/// destination page Frame/untyped-capped in a TCB-less cspace could
/// be PMM-freed via `destroy_cspace` (CAP_SPACE only, no EDIT) while
/// delivery copies into it. For the AUTO-PROVISIONED destination
/// (`user_stack_top == 0` at CONFIGURE, the only shape delivery is
/// claimed against here) the census below shows no reachable mint:
/// exactly one `CapType::Frame` capability construction exists in
/// production code (the retype arm), every other Frame-cap path
/// clones/mints a pre-existing cap, and the syscall/loader/consumer
/// doors mint none. Pins (1)-(3) are append-only; no production fix
/// (no reachable shape demonstrated for this destination).
#[test]
fn arg_block_provisioned_dest_frame_mint_census_pin() {
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    assert_eq!(
        space.matches("Capability::new(CapType::Frame").count(),
        1,
        "exactly one Frame capability construction may exist (the retype arm)"
    );
    assert_eq!(
        space.matches("self.alloc_frame(FrameObject {").count(),
        2,
        "FrameObject allocation must stay the retype Frame+IoMem pair"
    );
    let mint = window_from(
        &space,
        "let frame_id = self.alloc_frame(FrameObject {",
        // Wave47 lane3 retype refusal cleanup: the insert is now
        // an if-let whose Err leg frees the retyped object; the
        // Frame+IoMem mint window above it is unchanged.
        "if let Err(err) = self.insert_cap_slot(root_cnode_id, dest_slot, new_cap.clone()) {",
    );
    assert!(
        mint.contains("phys_base: retyped.phys_base,")
            && mint.contains("owner_cspace_root: root_cnode_id,")
            && mint.contains("Capability::new(CapType::Frame, CapRights::ALL, frame_id)")
            && mint.contains("Capability::new(CapType::IoMem, CapRights::ALL, frame_id)"),
        "the sole Frame mint must take the retyped untyped phys under the retyping root"
    );

    for rel in [
        "kernel/src/syscall/mod.rs",
        "kernel/src/loader/mod.rs",
        "kernel/src/component/consumer.rs",
    ] {
        let src = crate::source_pins::read_anchor(rel);
        assert_eq!(
            src.matches("Capability::new(CapType::Frame").count(),
            0,
            "{rel} must never construct a Frame capability"
        );
    }
    let dead = crate::source_pins::read_anchor("kernel/src/object/kernel_object.rs");
    assert!(
        dead.contains("#[allow(dead_code)]\n#[derive(Debug)]\npub struct FrameObject {"),
        "the duplicate kernel_object FrameObject must stay dead code, never a mint site"
    );

    let capability = crate::source_pins::read_anchor("kernel/src/cap/capability.rs");
    let mint_fn = window_from(
        &capability,
        "pub fn mint(&self, new_rights: CapRights, badge: u64)",
        "pub fn has_right",
    );
    assert!(
        mint_fn.contains("cap_type: self.cap_type,"),
        "Capability::mint must preserve the source type (clone path presupposes a minted cap)"
    );
    let copy = window_from(
        &space,
        "fn copy_cap_to_cnode_slot(",
        "fn mint_cap_to_cnode_slot(",
    );
    assert!(
        copy.contains(".mint(source_cap.rights, source_cap.badge)"),
        "copy must derive from an existing source cap, never allocate a FrameObject"
    );
    let ipc = window_from(
        &space,
        "pub(crate) fn deposit_ipc_caps_transactional(",
        "pub(crate) fn test_create_cnode",
    );
    assert!(
        !ipc.contains("alloc_frame"),
        "IPC deposit must only clone pre-minted caps, never allocate a FrameObject"
    );
}

/// Pin (2): a retyped Frame phys always lies inside its source
/// untyped, and every production untyped is either a PMM block
/// (buddy-disjoint from the live provisioned stack page) or a static
/// non-Usable/FB base that the usable-RAM gate refuses for Frame
/// retype — so no Frame cap can ever name the provisioned page.
#[test]
fn arg_block_provisioned_dest_retype_containment_pin() {
    let untyped = crate::source_pins::read_anchor("kernel/src/cap/untyped.rs");
    let retype = window_from(&untyped, "pub fn retype(", "pub fn reset(");
    let bounds_at = retype
        .find("end > self.size()")
        .expect("retype must bounds-check against the untyped size");
    let phys_at = retype
        .find("PhysAddr::new(self.base.as_u64() + aligned_watermark)")
        .expect("retype phys must derive from the untyped base plus watermark");
    assert!(
        bounds_at < phys_at,
        "the size bounds check must precede the phys derivation"
    );

    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let into_slot = window_from(&space, "fn retype_into_slot(", "fn resolve_dest_cnode(");
    let gate_at = into_slot
        .find("is_address_in_usable_ram(target_phys, total_size)")
        .expect("retype must gate on usable RAM before carving");
    let carve_at = into_slot
        .find("untyped.retype(object_type, object_size_bits, count)")
        .expect("retype must carve through the untyped watermark");
    assert!(
        gate_at < carve_at
            && into_slot.contains("retype_classification_refusal(source_is_device, object_type, in_usable)")
            && space.contains("IoMem can only be retyped from non-RAM memory"),
        "Frame retype must refuse non-RAM phys and IoMem must refuse usable RAM"
    );

    let root = window_from(&space, "fn create_root_cspace(", "fn retype_into_slot(");
    assert!(
        root.contains("allocate(BOOTSTRAP_UNTYPED_ORDER)")
            && root.contains("allocate(FRAME_UNTYPED_ORDER)")
            && root.contains("slot20_region_eligible(region.kind)")
            && root.contains("fb_info.address"),
        "untypeds must come only from PMM blocks or static non-Usable/FB bases"
    );

    let pmm = crate::source_pins::read_anchor("kernel/src/mm/pmm.rs");
    let alloc = window_from(&pmm, "pub fn allocate_with_color(", "pub fn free(&mut self");
    assert!(
        alloc.contains("pop_free_from_color"),
        "PMM allocate must pop a disjoint buddy free-list block"
    );

    let tcb = crate::source_pins::read_anchor("kernel/src/sched/tcb.rs");
    assert!(
        tcb.contains("pub provisioned_user_stack: Option<PhysAddr>,"),
        "the provisioned stack must stay a bare PMM phys on the TCB, not a capability"
    );
    let arm = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert!(
        arm.contains("tcb.provisioned_user_stack = Some(phys);"),
        "CONFIGURE must store the provisioned phys bare, with no cap mint"
    );
}

/// Pin (3): `destroy_cspace` frees PMM only for objects harvested
/// from cleared cap slots (a Frame-capped phys with no mapping
/// consult), and neither map door can place a Frame page over the
/// already-mapped provisioned VA — so the delivery destination can
/// never become a destroy candidate. Residual (stated, not pinned
/// away): the MANUAL stack path (`user_stack_top != 0`) takes a
/// configurator-chosen VA that may be Frame-mapped; this census
/// covers only the auto-provisioned destination.
#[test]
fn arg_block_provisioned_dest_destroy_candidate_exclusion_pin() {
    let arm = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let frame_map = window_from(&arm, "SYS_FRAME_MAP => {", "SYS_FRAME_UNMAP => {");
    assert!(
        frame_map.contains("current_vspace_root()")
            && frame_map.contains("vmm.translate(user_vaddr).is_some()")
            && frame_map.contains("\"virtual address already mapped\""),
        "SYS_FRAME_MAP must refuse an already-mapped VA in the caller's own VSpace"
    );
    let vspace_map = window_from(
        &arm,
        "SYS_VSPACE_MAP_FRAME => {",
        "SYS_IOPORT_ENABLE => {",
    );
    assert!(
        vspace_map.contains("vmm.translate(VirtAddr::new(user_vaddr)).is_some()")
            && vspace_map.contains("\"virtual address already mapped\""),
        "SYS_VSPACE_MAP_FRAME must refuse an already-mapped VA in the target VSpace"
    );

    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = window_from(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    assert!(
        destroy.contains("(cap.cap_type, cap.object_ref)")
            && destroy.contains("frame.phys_base()")
            && !destroy.contains(".mappings()"),
        "destroy must harvest PMM frees only from cleared cap slots, never from mappings"
    );

    let sched = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let deliver = window_from(
        &sched,
        "fn deliver_arg_block_at_start(",
        "pub fn fault_reply_thread(",
    );
    assert!(
        deliver.contains("entry_slot.tcb.context.rsp")
            && deliver.contains("copy_to_user_in_vspace(vspace, layout.block_ptr"),
        "delivery must target the configured rsp page (the provisioned page on this shape)"
    );
}

// ---------------------------------------------------------------------
// Wave-25 Lane 3 (proc24): the MANUAL stack path residual left by
// proc23. When CONFIGURE carries `user_stack_top != 0`, the
// configurator-chosen VA may be Frame-mapped (outside the
// provisioned-dest Frame-mint census). Reachable shape pinned
// below, link by link, all sequential (no race needed):
// (1) CONFIGURE accepts any canonical 16-byte-aligned stack top
//     with no mapped/ownership check (`validate_user_stack_top`);
//     the manual arm stores it bare (`provisioned = None`, and
//     wave47's reuse flag false — no previous provisioned stack
//     is claimed or released on this arm; the auto arm alone
//     calls `provision_stack_frame`).
// (2) Either map door may place a Frame page at that VA in the
//     peer VSpace: owner-or-REVOKE authority, foreign-VSpace decode
//     via registration-owner or WRITE-TCB-cap legs, already-mapped
//     refusal only for an occupied VA; `add_mapping` records the
//     live (vspace, VA) on the FrameObject.
// (3) Delivery holds EDIT+THREADS+admission only — never CAP_SPACE
//     — and copies through live PTEs (`copy_to_user_in_vspace`
//     revalidates translation, which a freed-but-mapped phys
//     still passes).
// (4) `destroy_cspace` holds CAP_SPACE only, refuses TCB-bearing
//     cspaces (the peer TCB cap need not live in the Frame's
//     cspace), frees sole-reference Frames/untyped ranges to the
//     PMM by cap-reference count alone (`object_referenced` scans
//     caps, never mappings), and never unmaps. Sole copy in a
//     TCB-less cspace + SYS_PROCESS_EXIT on that cspace (sibling
//     scan is same-VSpace only, so the peer in another VSpace is
//     untouched) therefore frees the destination phys while its
//     PTE persists; the next peer START copies into freed phys.
// (5) `revoke_cap_in_slot` alone cannot do this: it removes caps
//     and frees no PMM/unmaps nothing (pinned as the refuted leg).
// The fix pin (`arg_block_cspace_destroy_refuses_mapped_frame_pin`)
// requires destroy to refuse, before any free, when a candidate
// Frame — or any frame inside a candidate untyped — still has
// live mappings. Fail-closed mirrors the post-clear TCB refusal.
// ---------------------------------------------------------------------

/// Shape links (1)-(5) above, each with its exact production anchor.
#[test]
fn arg_block_manual_dest_frame_free_while_mapped_shape_pin() {
    let helpers = crate::source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    let validate = window_from(
        &helpers,
        "pub(super) fn validate_user_stack_top(",
        "pub(super) fn validate_user_rflags(",
    );
    assert!(
        validate.contains("USER_CANONICAL_TOP")
            && validate.contains("user stack top must be 16-byte aligned")
            && !validate.contains("translate"),
        "manual stack top must be canonical+aligned only, with no mapped check"
    );
    let decode = window_from(
        &helpers,
        "pub(super) fn decode_vspace_root_for_caller(",
        "pub(super) fn thread_cspace_root_id(",
    );
    assert!(
        decode.contains("caller_has_tcb_write_cap_for_vspace(caller_cspace_root, root)"),
        "foreign-VSpace decode must admit the WRITE-TCB-cap leg"
    );

    let arm = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert!(
        arm.contains("(user_stack_top, None, false)"),
        "the manual CONFIGURE arm must store the stack top bare, with no provisioned phys and no reuse claim (wave47 provision_stack_frame shape)"
    );
    assert_eq!(
        arm.matches("provision_stack_frame(vspace_root, stack_va)").count(),
        2,
        "provision_stack_frame is called only by the two auto-provision legs, never the manual arm (wave47)"
    );
    let frame_map = window_from(&arm, "SYS_FRAME_MAP => {", "SYS_FRAME_UNMAP => {");
    assert!(
        frame_map.contains("frame_obj.owner_cspace_root() != caller_root")
            && frame_map.contains("CapRights::REVOKE")
            && frame_map.contains("add_mapping(vspace_root, user_vaddr.as_u64(), frame.rdx, caller_root)"),
        "SYS_FRAME_MAP must admit owner-or-REVOKE and record the live mapping"
    );
    let vspace_map = window_from(
        &arm,
        "SYS_VSPACE_MAP_FRAME => {",
        "SYS_IOPORT_ENABLE => {",
    );
    assert!(
        vspace_map.contains("decode_vspace_root_for_caller(frame.rsi, caller_root)")
            && vspace_map.contains("frame_obj.owner_cspace_root() != caller_root")
            && vspace_map.contains("add_mapping(target_vspace, user_vaddr, map_flags, caller_root)"),
        "SYS_VSPACE_MAP_FRAME must admit foreign VSpaces and record the live mapping"
    );
    let exit = window_from(&arm, "SYS_PROCESS_EXIT =>", "Mark dying + block permanently");
    let has_tcb_at = exit
        .find("cspace_has_tcb_caps(own_cspace)")
        .expect("PROCESS_EXIT must preflight TCB caps in the own cspace");
    let sibling_at = exit
        .find("tcb.vspace_root == own_vspace")
        .expect("PROCESS_EXIT siblings must be same-VSpace only");
    let destroy_at = exit
        .find("crate::cap::space::destroy_cspace(own_cspace)")
        .expect("PROCESS_EXIT must destroy the own cspace");
    assert!(
        has_tcb_at < sibling_at && sibling_at < destroy_at,
        "exit order must be TCB-cap preflight, same-VSpace sibling scan, own-cspace destroy"
    );

    let sched = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let deliver = deliver_fn_window(&sched);
    assert!(
        deliver.contains("with_page_table_edit_locked")
            && deliver.contains("vspace_thread_admission_begin(vspace)")
            && !deliver.contains("CAP_SPACE"),
        "delivery must hold EDIT+THREADS+admission and never CAP_SPACE"
    );
    let usercopy = crate::source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let u_start = usercopy
        .find("pub fn copy_to_user_in_vspace(")
        .expect("usercopy funnel must exist");
    let u_rest = &usercopy[u_start..];
    let u_win = &u_rest[..2000.min(u_rest.len())];
    assert!(
        u_win.contains("vmm.translate(VirtAddr::new(vaddr))")
            && u_win.contains("validate_vspace_plan(&plan"),
        "delivery copy must validate by live translation (freed-but-mapped phys passes)"
    );

    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = window_from(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    assert!(
        destroy.contains("let mut space = CAP_SPACE.lock();")
            && destroy.contains(".free(phys, order)")
            && destroy.contains(".free(base, (size_bits - 12) as usize)")
            && !destroy.contains(".mappings()")
            && !destroy.contains("unmap_page")
            && !destroy.contains("with_page_table_edit_locked")
            && !destroy.contains("vspace_thread_admission"),
        "destroy_cspace must free sole-reference phys under CAP_SPACE only, never consulting mappings or unmapping"
    );
    let referenced = window_from(
        &space,
        "fn object_referenced(",
        "/// A2 bringup evidence",
    );
    assert!(
        referenced.contains("cap.cap_type == cap_type && cap.object_ref == obj_id")
            && !referenced.contains("mappings"),
        "the zero-remaining-refs guard must count caps only, never mappings"
    );
    let has_tcb = window_from(
        &space,
        "pub fn cspace_has_tcb_caps(",
        "/// Destroy a CSpace by root CNode id",
    );
    assert!(
        has_tcb.contains("cap.cap_type == CapType::Tcb") && !has_tcb.contains("CapType::Frame"),
        "the destroy TCB refusal must scan TCB caps only (a Frame-only cspace passes)"
    );
    let revoke = window_from(
        &space,
        "fn revoke_cap_in_slot(",
        "/// Atomically derive and deposit",
    );
    assert!(
        !revoke.contains("unmap_page") && !revoke.contains("PMM") && !revoke.contains(".free("),
        "revoke must free no PMM and unmap nothing (revoke alone cannot free the destination)"
    );
}

/// Fix pin: `destroy_cspace` must refuse before any free when a
/// candidate Frame, or any frame inside a candidate untyped range,
/// still has live mappings — the mapped-destination phys must never
/// return to the PMM under a live PTE.
#[test]
fn arg_block_cspace_destroy_refuses_mapped_frame_pin() {
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = window_from(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    let refusal = "return Err(\"frame still mapped (unmap before cspace destroy)\");";
    assert_eq!(
        destroy.matches(refusal).count(),
        1,
        "destroy must carry exactly one mapped-frame refusal"
    );
    assert!(
        destroy.contains("space.frame_has_live_mappings(")
            && destroy.contains("space.untyped_has_mapped_frame("),
        "the refusal must consult candidate Frames and frames inside candidate untypeds"
    );
    let refusal_at = destroy.find(refusal).expect("the mapped-frame refusal must exist");
    let phase3_at = destroy
        .find("Phase 3: free unreferenced objects")
        .expect("object frees must be Phase 3");
    assert!(
        refusal_at < phase3_at,
        "the mapped-frame refusal must precede every object free"
    );
    let frame_helper = window_from(
        &space,
        "fn frame_has_live_mappings(&self, frame_id: u64) -> bool",
        "fn object_referenced(",
    );
    assert!(
        frame_helper.contains(".mappings()") && frame_helper.contains("any(|slot| slot.is_some())"),
        "the Frame helper must consult live mapping slots"
    );
    let untyped_helper = window_from(
        &space,
        "fn untyped_has_mapped_frame(&self, untyped_id: u64) -> bool",
        "fn frame_has_live_mappings(&self, frame_id: u64) -> bool",
    );
    assert!(
        untyped_helper.contains(".mappings()") && untyped_helper.contains("any(|slot| slot.is_some())"),
        "the untyped helper must consult mappings of frames inside the range"
    );
}

// ---------------------------------------------------------------------
// Wave-26 Lane 3 (proc25): exit-door recovery after the wave-25
// mapped-frame refusal. Link by link:
// (1) SYS_PROCESS_EXIT records the pending exit, deletes same-VSpace
//     siblings, then destroys the own CSpace. Nothing unmaps the own
//     frames in between: sibling delete unmaps only the sibling
//     provisioned stack page, and VSpace teardown runs later in the
//     post-switch reaper (destroy_vspace_for_owner, then delete the
//     exited thread), never before destroy_cspace.
// (2) Pre-fix, destroy_cspace cleared every slot and revoked CDT
//     nodes (Phase 2) before the mapped-frame refusal fired, so a
//     refused exit left the process alive but capless: SYS_FRAME_UNMAP
//     could no longer resolve the frame cap, and a second
//     SYS_PROCESS_EXIT found an empty candidate set, passed the
//     mapped check vacuously, freed only the root CNode, and relied
//     on the reaper leaf walk for phys. Non-root CNodes, untypeds
//     (plus their unmapped range pages), Frame registry entries
//     (plus unmapped frame phys), endpoints and notifications leaked.
// (3) Worse, the same Frame can be mapped in two VSpaces (both map
//     doors refuse only a duplicate in the same VSpace at the same
//     VA; FrameObject holds up to MAX_MAPPINGS slots). On the
//     vacuous retry the reaper frees the leaf phys under the still
//     live peer PTE: success frees wrong phys, the wave-25 hazard
//     reintroduced through the retry. That is the demonstrated wedge.
// (4) Fix pin: the mapped-frame refusal (and candidate overflow)
//     must precede Phase 2 slot clearing, mirroring the TCB slot
//     preflight, so a refused exit leaves slots intact: the owner
//     unmaps every mapping (SYS_FRAME_UNMAP owner arm) and retries
//     cleanly; a retry without unmapping refuses again intact.
// ---------------------------------------------------------------------

/// Shape links (1) and (2): exit order with no unmap before destroy,
/// cancel-on-refusal, sibling stack-only unmap, reaper order, and
/// the guarded reaper leaf free.
#[test]
fn process_exit_no_unmap_before_destroy_shape_pin() {
    let arm = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let exit = window_from(&arm, "SYS_PROCESS_EXIT =>", "SYS_EXIT_WAIT =>");
    let record_at = exit
        .find("record_pending_exit(self_identity, own_vspace)")
        .expect("the exit door must record the pending exit first");
    let sibling_at = exit
        .find("scheduler::delete_thread_identified(*identity)")
        .expect("the exit door must delete siblings before the cspace destroy");
    let destroy_at = exit
        .find("crate::cap::space::destroy_cspace(own_cspace)")
        .expect("the exit door must destroy the own cspace after sibling deletes");
    assert!(
        record_at < sibling_at && sibling_at < destroy_at,
        "exit order must be record intent, sibling deletes, own-cspace destroy"
    );
    let pre_destroy = &exit[..destroy_at];
    assert!(
        !pre_destroy.contains("destroy_vspace") && !pre_destroy.contains("unmap_page"),
        "nothing may unmap or destroy the own VSpace before destroy_cspace"
    );
    assert!(
        exit[destroy_at..].contains("scheduler::cancel_pending_exit(self_identity);"),
        "a refused cspace destroy must cancel the pending exit so the caller may retry"
    );

    let sched = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let delete = window_from(
        &sched,
        "fn delete_thread_identified_inner(",
        "/// Fastpath context switch bypassing ready queues",
    );
    assert!(
        delete.contains("provisioned_stack")
            && delete.contains("unmap_page(VirtAddr::new(stack_va))")
            && !delete.contains("destroy_vspace_for_owner"),
        "sibling delete must unmap only the provisioned stack page, never the whole VSpace"
    );
    let reap = window_from(
        &sched,
        "fn reap_exited_thread(",
        "#[unsafe(no_mangle)]",
    );
    let vspace_at = reap
        .find("destroy_vspace_for_owner(record.vspace, identity)")
        .expect("the reaper must destroy the exited VSpace");
    let self_delete_at = reap
        .find("delete_thread_identified_after_vspace_destroy(identity)")
        .expect("the reaper must delete the exited thread after VSpace destroy");
    assert!(
        vspace_at < self_delete_at,
        "VSpace teardown must run in the reaper, after the exit-door cspace destroy"
    );

    let vmm = crate::source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let inner = window_from(
        &vmm,
        "fn destroy_vspace_inner(",
        "/// A1 bringup evidence",
    );
    let guard_at = inner
        .find("if !pmm.is_free_frame(leaf_phys)")
        .expect("the reaper leaf free must be PMM-free guarded");
    let free_at = inner
        .find("pmm.free(leaf_phys, 0);")
        .expect("the reaper must free leaf phys");
    assert!(
        guard_at < free_at,
        "a leaf already returned by the cspace destroy must be skipped, never double-freed"
    );
}

/// Shape link (3): one Frame may hold mappings in two VSpaces, Phase 2
/// clearing precedes Phase 3 frees, and the root CNode frees last.
#[test]
fn process_exit_dual_map_retry_shape_pin() {
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    assert!(
        space.contains("const MAX_MAPPINGS: usize = 4;"),
        "FrameObject must hold a small multi-mapping slot array"
    );
    let add = window_from(
        &space,
        "pub(crate) fn add_mapping(",
        "pub(crate) fn remove_mapping_exact(",
    );
    assert!(
        add.contains("if slot.is_none()"),
        "add_mapping must fill any empty mapping slot without dedup across VSpaces"
    );

    let arm = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let frame_map = window_from(&arm, "SYS_FRAME_MAP => {", "SYS_FRAME_UNMAP => {");
    assert!(
        frame_map.contains("m.vspace_root == vspace_root && m.user_vaddr == user_vaddr.as_u64()"),
        "SYS_FRAME_MAP must refuse only a duplicate in the same VSpace at the same VA"
    );
    let vspace_map = window_from(
        &arm,
        "SYS_VSPACE_MAP_FRAME => {",
        "SYS_IOPORT_ENABLE => {",
    );
    assert!(
        vspace_map.contains("m.vspace_root == target_vspace && m.user_vaddr == user_vaddr")
            && vspace_map.contains("add_mapping(target_vspace, user_vaddr, map_flags, caller_root)"),
        "SYS_VSPACE_MAP_FRAME must refuse only a duplicate in the target VSpace at the same VA"
    );
    let unmap_at = arm.find("SYS_FRAME_UNMAP => {").expect("the unmap door must exist");
    let unmap_win = &arm[unmap_at..(unmap_at + 4000).min(arm.len())];
    assert!(
        unmap_win.contains("caller_root == owner_root")
            && unmap_win.contains("for opt_m in frame_obj.mappings().iter().copied()"),
        "the owner arm of SYS_FRAME_UNMAP must select every mapping across VSpaces"
    );

    let destroy = window_from(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    let remove_at = destroy
        .find(".remove(i)")
        .expect("Phase 2 must clear slots via cnode.remove");
    let phase3_at = destroy
        .find("Phase 3: free unreferenced objects")
        .expect("object frees must be Phase 3");
    let phase4_at = destroy
        .find("Phase 4: free the root CNode")
        .expect("the root CNode must free last");
    assert!(
        remove_at < phase3_at && phase3_at < phase4_at,
        "slot clearing must precede object frees, with the root CNode freed last"
    );
}

/// Fix pin (link 4): the mapped-frame refusal and the candidate
/// overflow must precede any slot clearing, so a refused exit leaves
/// the CSpace intact for unmap-then-retry instead of the vacuous
/// second-attempt pass that leaks objects and frees leaf phys under
/// a live peer mapping.
#[test]
fn process_exit_mapped_refusal_preflight_pin() {
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = window_from(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    let refusal = "return Err(\"frame still mapped (unmap before cspace destroy)\");";
    assert_eq!(
        destroy.matches(refusal).count(),
        1,
        "destroy must carry exactly one mapped-frame refusal"
    );
    let refusal_at = destroy.find(refusal).expect("the mapped-frame refusal must exist");
    let remove_at = destroy
        .find(".remove(i)")
        .expect("Phase 2 must clear slots via cnode.remove");
    assert!(
        refusal_at < remove_at,
        "the mapped-frame refusal must precede Phase 2 slot clearing (slots stay intact on refusal)"
    );
    let overflow_at = destroy
        .find("cspace object overflow")
        .expect("candidate overflow must refuse");
    assert!(
        overflow_at < remove_at,
        "candidate collection overflow must refuse before any slot clearing"
    );
    let phase3_at = destroy
        .find("Phase 3: free unreferenced objects")
        .expect("object frees must be Phase 3");
    assert!(
        refusal_at < phase3_at,
        "the mapped-frame refusal must precede every object free"
    );
}

// ---------------------------------------------------------------------
// Wave-27 Lane 3 (proc26): partial-overlap hardening of
// untyped_has_mapped_frame (Lane 8 wave-25 LOW). The old predicate
// required strict containment (phys >= base and phys + flen <=
// base + len), so a mapped frame straddling either edge of a
// candidate untyped range missed the destroy refusal and its phys
// could return to the PMM under a live PTE. Reachability was
// re-falsified harder, links pinned below: (1) the only FrameObject
// mints in the registry are the Frame and IoMem arms of
// retype_into_slot, both fed by UntypedMemory::retype, which refuses
// any child extent past the parent end and places the child at
// parent base plus the aligned watermark, so every frame is fully
// contained in its parent untyped; (2) Frame and IoMem retype force
// count 1 at size_bits 12, so no frame is larger than one page and
// no engulfing mint exists; (3) phys_base and size_bits have no
// post-mint setters (field census: no assignments outside the two
// mint sites), and with_frame_mut closures only add or remove
// mappings; (4) untypeds are minted only by create_root_cspace (no
// nested untyped retype: validate_retype_request rejects Untyped),
// six construction sites, the PMM-backed ones buddy-disjoint by
// pop-from-free-list allocation, the reserved one a 4 KiB subset of
// the first non-usable boot region, the framebuffer one rounded up
// to a power of two (the one mint whose range can extend past its
// source region, still MMIO side). So no reachable frame partially
// overlaps a candidate untyped today. The hardening to overlap form
// (phys < base + len and base < phys + flen) is defense in depth: it
// catches head, tail, and engulfing straddles at predicate level
// while preserving every contained and disjoint verdict, proven by
// the mirror grid below (containment implies overlap; disjoint
// implies no overlap; adjacency on either side stays clear).
// ---------------------------------------------------------------------

/// Mirror demonstration plus production source pin for the overlap
/// hardening of untyped_has_mapped_frame.
#[test]
fn arg_block_cspace_destroy_untyped_overlap_hardening_pin() {
    // Old containment mirror: straddles miss, contained hits.
    let old_hit = |phys: u64, flen: u64, base: u64, len: u64, mapped: bool| {
        phys >= base && phys + flen <= base + len && mapped
    };
    // New overlap mirror: any shared byte hits, adjacency clears.
    let new_hit = |phys: u64, flen: u64, base: u64, len: u64, mapped: bool| {
        phys < base + len && base < phys + flen && mapped
    };
    let (base, len) = (0x10_0000u64, 0x10_0000u64); // [1 MiB, 2 MiB)
    // Defect at predicate level, pre-fix shape: both straddles and
    // the engulfing frame miss containment.
    assert!(!old_hit(0x1F_F800, 0x1000, base, len, true), "old form misses tail straddle");
    assert!(!old_hit(0x0F_F800, 0x1000, base, len, true), "old form misses head straddle");
    assert!(!old_hit(0x0F_F800, 0x20_0000, base, len, true), "old form misses engulfing frame");
    // Hardened form: straddles and engulfing now detected.
    assert!(new_hit(0x1F_F800, 0x1000, base, len, true), "overlap form catches tail straddle");
    assert!(new_hit(0x0F_F800, 0x1000, base, len, true), "overlap form catches head straddle");
    assert!(new_hit(0x0F_F800, 0x20_0000, base, len, true), "overlap form catches engulfing frame");
    // Semantics preserved on contained and disjoint shapes.
    assert!(new_hit(0x18_0000, 0x1000, base, len, true), "contained mapped frame still detected");
    assert!(new_hit(base, len, base, len, true), "exact-fit frame still detected");
    assert!(!new_hit(0x20_0000, 0x1000, base, len, true), "adjacent-after frame still clear");
    assert!(!new_hit(0x0F_F000, 0x1000, base, len, true), "adjacent-before frame still clear");
    assert!(!new_hit(0x30_0000, 0x1000, base, len, true), "far disjoint frame still clear");
    assert!(!new_hit(0x18_0000, 0x1000, base, len, false), "unmapped contained frame still ignored");
    assert!(!new_hit(0x1F_F800, 0x1000, base, len, false), "unmapped straddle still ignored");
    // Grid proof of the preservation directions: containment always
    // implies overlap (nothing previously caught is missed), and
    // disjointness always implies no overlap (nothing newly caught
    // was disjoint).
    for &glen in &[0x1000u64, 0x1_0000, 0x10_0000] {
        for &gflen in &[0x1000u64, 0x8000, 0x20_0000] {
            let mut off: i128 = -(0x20_0000) - 0x1000;
            while off <= 0x20_0000 + 0x1000 {
                let phys = base as i128 + off;
                let (b128, l128, f128) = (base as i128, glen as i128, gflen as i128);
                let old = phys >= b128 && phys + f128 <= b128 + l128;
                let new = phys < b128 + l128 && b128 < phys + f128;
                let disjoint = phys + f128 <= b128 || b128 + l128 <= phys;
                assert!(!old || new, "containment must imply overlap (phys {phys:#x} flen {gflen:#x} len {glen:#x})");
                assert!(!disjoint || !new, "disjoint must imply no overlap (phys {phys:#x} flen {gflen:#x} len {glen:#x})");
                off += 0x800;
            }
        }
    }

    // Production binding: helper carries the overlap form, the
    // containment form is gone from it, and the live-mapping
    // conjunct survives.
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let helper = window_from(
        &space,
        "fn untyped_has_mapped_frame(&self, untyped_id: u64) -> bool",
        "fn frame_has_live_mappings(&self, frame_id: u64) -> bool",
    );
    assert!(
        helper.contains("phys < base.saturating_add(len)") && helper.contains("base < phys.saturating_add(flen)"),
        "production predicate must use overlap form"
    );
    assert!(
        !helper.contains("phys >= base") && !helper.contains("phys + flen <= base + len"),
        "strict containment form must be gone from the helper"
    );
    assert!(
        helper.contains(".mappings()") && helper.contains("any(|slot| slot.is_some())"),
        "helper must still require a live mapping slot"
    );

    // Reachability links (1)-(4) from the header, source-pinned.
    assert_eq!(
        space.matches("alloc_frame(FrameObject {").count(),
        2,
        "the registry FrameObject is minted only by the Frame and IoMem retype arms"
    );
    assert_eq!(
        space.matches("phys_base: retyped.phys_base,").count(),
        3,
        "Frame, IoMem, and Tcb mints take phys from UntypedMemory::retype output (the Tcb arm stores it as _phys_base)"
    );
    let validate = window_from(
        &space,
        "fn validate_retype_request(",
        "fn create_root_cspace(",
    );
    assert_eq!(
        validate.matches("if count != 1 {").count(),
        6,
        "every supported retype kind forces count 1 (no multi-object frame mint)"
    );
    assert!(
        validate.contains("Frame retype expects size_bits=12")
            && validate.contains("IoMem retype expects size_bits=12")
            && validate.contains("object type not supported by SYS_RETYPE"),
        "Frame and IoMem mints are single 4 KiB pages; Untyped retype is rejected (no nested untypeds)"
    );
    let untyped = crate::source_pins::read_anchor("kernel/src/cap/untyped.rs");
    let retype = window_from(&untyped, "pub fn retype(", "pub fn reset(");
    assert!(
        retype.contains("end > self.size()")
            && retype.contains("self.base.as_u64() + aligned_watermark"),
        "retype confines every child extent inside its parent untyped"
    );
    // Wave47 provenance split: the six create_root_cspace sites
    // divide into three PMM-backed `new` mints (bootstrap, frame,
    // agent-memory loop) and three device `new_device` mints
    // (reserved-region page, its fallback, framebuffer range).
    // Total stays six; neither constructor may appear elsewhere.
    assert_eq!(
        space.matches("UntypedMemory::new(").count(),
        3,
        "PMM-backed untypeds are minted only at the three create_root_cspace new sites (bootstrap, frame, agent-memory)"
    );
    assert_eq!(
        space.matches("UntypedMemory::new_device(").count(),
        3,
        "device untypeds are minted only at the three create_root_cspace new_device sites (reserved page, fallback, framebuffer)"
    );
    assert_eq!(
        space.matches("UntypedMemory::new(").count()
            + space.matches("UntypedMemory::new_device(").count(),
        6,
        "untypeds are minted only at the six create_root_cspace sites (buddy-disjoint PMM blocks, one reserved-region page, one framebuffer range)"
    );
    let root = window_from(
        &space,
        "fn create_root_cspace(",
        "fn retype_into_slot(",
    );
    assert!(
        root.contains(".allocate(BOOTSTRAP_UNTYPED_ORDER)")
            && root.contains(".allocate(FRAME_UNTYPED_ORDER)"),
        "PMM-backed untypeds come from buddy allocation, disjoint by pop-from-free-list"
    );
    assert!(
        !space.contains("frame.phys_base =") && !space.contains("frame.size_bits ="),
        "no post-mint writes to frame phys_base or size_bits exist"
    );
}

// ---------------------------------------------------------------------
// Wave-28 Lane 3 (proc27): sibling covered-check hardening in
// destroy_cspace Phase 3 (Frame free arm). The preflight predicate
// untyped_has_mapped_frame went overlap-form in proc26, but the
// covered-check that decides whether a freed frame's phys returns
// to the PMM separately (its pages already returned wholesale with
// a freed untyped range) still required strict containment
// (phys >= base and phys + len <= base + ulen). A frame straddling
// a freed untyped edge therefore read as uncovered and took a
// second PMM free over pages the wholesale range free already
// returned: predicate-level double reclaim. Reachability matches
// proc26: retype confinement plus single-page mints make straddles
// unreachable today, so this is defense in depth with the same
// predicate shape as the preflight (phys < base + ulen and
// base < phys + len). Contained and disjoint verdicts are
// preserved (grid below); only straddle and engulfing verdicts
// flip, from separate-free to covered-skip, which is the safe
// direction (a suppressed second free leaks at worst, never
// double-frees).
//
// Framebuffer-range characterization: the slot 21 framebuffer
// untyped is sized by next_power_of_two, so its range can extend
// past the true GOP region (proc26 header: the extension stays on
// the MMIO side). Overlap form widens covered to any frame sharing
// a byte with a freed range, extension tail included. That cannot
// wedge a legitimate destroy of the framebuffer cspace itself:
// the covered-check never errors, it only gates the separate PMM
// free, so over-coverage suppresses a free and destroy proceeds.
// Who destroys that cspace: every component minimal root mints its
// own slot 21 untyped, and consumer failure paths plus
// rollback_booted destroy those roots, as does SYS_PROCESS_EXIT
// for the exiting thread cspace. The cspace own framebuffer frames
// are retype-confined inside the range, hence contained and
// covered under either form (mapped ones refuse in the unchanged
// proc26 preflight until unmapped, then retry succeeds because
// proc25 refuses before any slot clear; unmapped ones clear under
// either form). A foreign frame overlapping only the extension
// tail: containment double-freed the shared pages, overlap skips
// the second free. No new refusal exists in this arm, so no new
// wedge class; the preflight over-detection on tail straddlers is
// proc26 behavior, transient and retryable by unmap, with rollback
// callers ignoring the error either way.
// ---------------------------------------------------------------------

/// Mirror demonstration plus production source pin for the overlap
/// hardening of the destroy_cspace covered-check.
#[test]
fn arg_block_cspace_destroy_covered_overlap_hardening_pin() {
    // Old containment mirror: straddles read uncovered, contained reads covered.
    let old_covered = |phys: u64, len: u64, base: u64, ulen: u64| {
        phys >= base && phys + len <= base + ulen
    };
    // New overlap mirror: any shared byte reads covered, adjacency clears.
    let new_covered = |phys: u64, len: u64, base: u64, ulen: u64| {
        phys < base + ulen && base < phys + len
    };
    let (base, ulen) = (0x10_0000u64, 0x10_0000u64); // [1 MiB, 2 MiB)
    // Defect at predicate level, pre-fix shape: straddles and the
    // engulfing frame missed containment and would free twice.
    assert!(!old_covered(0x1F_F800, 0x1000, base, ulen), "old form misses tail straddle");
    assert!(!old_covered(0x0F_F800, 0x1000, base, ulen), "old form misses head straddle");
    assert!(!old_covered(0x0F_F800, 0x20_0000, base, ulen), "old form misses engulfing frame");
    // Hardened form: straddles and engulfing now read covered (skip second free).
    assert!(new_covered(0x1F_F800, 0x1000, base, ulen), "overlap form covers tail straddle");
    assert!(new_covered(0x0F_F800, 0x1000, base, ulen), "overlap form covers head straddle");
    assert!(new_covered(0x0F_F800, 0x20_0000, base, ulen), "overlap form covers engulfing frame");
    // Semantics preserved on contained and disjoint shapes.
    assert!(new_covered(0x18_0000, 0x1000, base, ulen), "contained frame still covered");
    assert!(new_covered(base, ulen, base, ulen), "exact-fit frame still covered");
    assert!(!new_covered(0x20_0000, 0x1000, base, ulen), "adjacent-after frame still uncovered");
    assert!(!new_covered(0x0F_F000, 0x1000, base, ulen), "adjacent-before frame still uncovered");
    assert!(!new_covered(0x30_0000, 0x1000, base, ulen), "far disjoint frame still uncovered");
    // Grid proof of the preservation directions: containment always
    // implies overlap (nothing previously covered is freed twice),
    // and disjointness always implies no overlap (nothing newly
    // covered was disjoint).
    for &glen in &[0x1000u64, 0x1_0000, 0x10_0000] {
        for &gflen in &[0x1000u64, 0x8000, 0x20_0000] {
            let mut off: i128 = -(0x20_0000) - 0x1000;
            while off <= 0x20_0000 + 0x1000 {
                let phys = base as i128 + off;
                let (b128, l128, f128) = (base as i128, glen as i128, gflen as i128);
                let old = phys >= b128 && phys + f128 <= b128 + l128;
                let new = phys < b128 + l128 && b128 < phys + f128;
                let disjoint = phys + f128 <= b128 || b128 + l128 <= phys;
                assert!(!old || new, "containment must imply overlap (phys {phys:#x} flen {gflen:#x} len {glen:#x})");
                assert!(!disjoint || !new, "disjoint must imply no overlap (phys {phys:#x} flen {gflen:#x} len {glen:#x})");
                off += 0x800;
            }
        }
    }

    // Production binding: the covered-check carries the overlap
    // form, the containment form is gone from the arm, and covered
    // still gates the separate PMM free.
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let covered_window = window_from(
        &space,
        "let covered = untyped_ranges",
        "Phase 4: free the root CNode",
    );
    assert!(
        covered_window.contains("phys.as_u64() < base.saturating_add(ulen)")
            && covered_window.contains("base < phys.as_u64().saturating_add(len)"),
        "covered-check must use overlap form"
    );
    assert!(
        !covered_window.contains("phys.as_u64() >= base")
            && !covered_window.contains("phys.as_u64() + len <= base + ulen"),
        "strict containment form must be gone from the covered-check"
    );
    assert!(
        covered_window.contains("if !covered {")
            && covered_window.contains("PMM.lock().free(phys, order)"),
        "covered verdict must still gate the separate PMM free"
    );

    // Framebuffer links: slot 21 mint rounds size to a power of two
    // (range can extend past the GOP region), and component roots
    // carrying it are destroyed by rollback and process exit.
    assert!(
        space.contains("size.next_power_of_two()"),
        "framebuffer untyped size is power-of-two rounded"
    );
    let consumer = crate::source_pins::read_anchor("kernel/src/component/consumer.rs");
    assert!(
        consumer.contains("destroy_cspace(booted.cspace_root)"),
        "rollback destroys the component cspace carrying the framebuffer untyped"
    );
    assert!(
        space.contains("create_minimal_root_cspace()")
            && space.contains("RootCspaceProfile::Minimal"),
        "each minimal root mints its own framebuffer untyped"
    );
}

// ---------------------------------------------------------------------
// Wave-29 Lane 3 (proc28): overflow-safe overlap arithmetic at
// both destroy predicates (wave-28 Lane 8 graded latent LOW,
// unreachable: plain end adds wrap near u64::MAX and invert the
// overlap verdict). untyped_has_mapped_frame compared phys
// against a plain base-end sum and base against a plain phys-end
// sum; the Phase-3 covered-check did the same with ulen. Near
// MAX a wrapped end is a small number, so a contained or
// straddling frame reads as disjoint: the preflight misses a
// mapped frame (its phys returns under a live PTE) and the
// covered-check frees covered pages a second time. Both sites
// now saturate the end at MAX. Why saturation preserves every
// reachable verdict: reachable bases are PMM, boot-region or
// framebuffer extents and lens are small powers of two, so no
// reachable end exceeds MAX; saturating_add agrees with plain
// addition whenever plain addition does not overflow; and the
// preservation grid below proves saturating, plain-wrap and
// exact math agree on every reachable shape, zero lens
// included. Why it fixes the near-MAX inversion for any start
// below MAX: a wrapped end collapses below the other start and
// flips its conjunct false, while the saturated end stays at
// MAX, above every start below MAX, so each conjunct keeps its
// exact-math sign (near-MAX grid below against u128 math, both
// starts below MAX). The sole divergence from exact math is a
// start exactly at MAX against an end past MAX, where
// saturation reads the range as empty at the top byte; no
// reachable phys or base sits at MAX (not a page base, no
// allocation there), and the scope here is any start below
// MAX. Debug builds gain too: plain overflow panics there,
// saturation does not. Plain mirror uses wrapping_add because
// host debug plain addition would panic instead of wrapping.
// ---------------------------------------------------------------------

/// Mirror demonstration plus production source pin for saturating
/// overlap ends at both destroy sites. Both sites share the one
/// predicate shape (a start against the other end); the helper
/// names it phys/flen/base/len and the covered-check
/// phys/len/base/ulen.
#[test]
fn arg_block_cspace_destroy_overlap_saturating_hardening_pin() {
    let plain_hit = |phys: u64, flen: u64, base: u64, len: u64| {
        phys < base.wrapping_add(len) && base < phys.wrapping_add(flen)
    };
    let sat_hit = |phys: u64, flen: u64, base: u64, len: u64| {
        phys < base.saturating_add(len) && base < phys.saturating_add(flen)
    };
    let math_hit = |phys: u64, flen: u64, base: u64, len: u64| {
        (phys as u128) < (base as u128) + (len as u128)
            && (base as u128) < (phys as u128) + (flen as u128)
    };
    let max = u64::MAX;
    // Named near-MAX rows: a base-end crossing with the frame at
    // the base, a phys-end crossing (4 KiB frame at MAX-0x800)
    // against a range ending exactly at MAX, and a row where
    // both ends cross.
    let rows: [(u64, u64, u64, u64); 3] = [
        (max - 0xF_FFFF, 0x1000, max - 0xF_FFFF, 0x20_0000),
        (max - 0x800, 0x1000, max - 0x10_0000, 0x10_0000),
        (max - 0x800, 0x10_0000, max - 0x20_0000, 0x40_0000),
    ];
    for (phys, flen, base, len) in rows {
        assert!(math_hit(phys, flen, base, len), "near-MAX row must overlap in exact math");
        assert!(!plain_hit(phys, flen, base, len), "plain wrapping end must invert the near-MAX row");
        assert!(sat_hit(phys, flen, base, len), "saturating end must keep the near-MAX hit");
    }
    // Near-MAX grid: saturating equals exact math whenever both
    // starts sit below MAX, and plain wrapping disagrees at
    // least once (the inversion this hardening removes).
    let mut plain_misses = 0u32;
    for &base in &[max - 0x20_0000, max - 0x10_0000, max - 0x1_0000, max - 0x1000] {
        for &len in &[0u64, 0x1000, 0x1_0000, 0x10_0000, 0x20_0000, 0x40_0000] {
            for &phys in &[max - 0x20_0000, max - 0x10_0000, max - 0x8000, max - 0x1000, max - 0x800] {
                for &flen in &[0u64, 0x1000, 0x8000, 0x20_0000] {
                    let math = math_hit(phys, flen, base, len);
                    assert_eq!(
                        sat_hit(phys, flen, base, len),
                        math,
                        "saturating must equal exact math below MAX (phys {phys:#x} flen {flen:#x} base {base:#x} len {len:#x})"
                    );
                    if plain_hit(phys, flen, base, len) != math {
                        plain_misses += 1;
                    }
                }
            }
        }
    }
    assert!(plain_misses > 0, "near-MAX grid must contain a plain-wrap inversion");

    // Preservation on reachable ranges: contained, disjoint,
    // adjacent and zero-len verdicts match the pre-fix plain
    // mirror exactly (saturating, plain and math all agree).
    let (base, len) = (0x10_0000u64, 0x10_0000u64);
    assert!(sat_hit(0x18_0000, 0x1000, base, len), "contained frame still hits");
    assert!(sat_hit(base, len, base, len), "exact-fit frame still hits");
    assert!(!sat_hit(0x20_0000, 0x1000, base, len), "adjacent-after frame still clears");
    assert!(!sat_hit(0x0F_F000, 0x1000, base, len), "adjacent-before frame still clears");
    assert!(!sat_hit(0x30_0000, 0x1000, base, len), "far disjoint frame still clears");
    assert!(!sat_hit(base, 0x1000, base, 0), "zero-len range clears a frame at base");
    assert!(!sat_hit(base, 0, base, 0), "zero-len range and frame clear");
    assert!(sat_hit(base - 0x800, 0x1000, base, 0), "zero-len straddler keeps its pre-fix verdict");
    for &glen in &[0u64, 0x1000, 0x1_0000, 0x10_0000] {
        for &gflen in &[0u64, 0x1000, 0x8000, 0x20_0000] {
            let mut off: i128 = -(0x20_0000) - 0x1000;
            while off <= 0x20_0000 + 0x1000 {
                let phys128 = base as i128 + off;
                off += 0x800;
                if phys128 < 0 {
                    continue;
                }
                let phys = phys128 as u64;
                assert_eq!(
                    sat_hit(phys, gflen, base, glen),
                    plain_hit(phys, gflen, base, glen),
                    "reachable verdict must match pre-fix plain (phys {phys:#x} flen {gflen:#x} len {glen:#x})"
                );
                assert_eq!(
                    sat_hit(phys, gflen, base, glen),
                    math_hit(phys, gflen, base, glen),
                    "reachable verdict must match exact math (phys {phys:#x} flen {gflen:#x} len {glen:#x})"
                );
            }
        }
    }

    // Production binding: both sites saturate both ends, and
    // neither site still carries a plain-add overlap end.
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let helper = window_from(
        &space,
        "fn untyped_has_mapped_frame(&self, untyped_id: u64) -> bool",
        "fn frame_has_live_mappings(&self, frame_id: u64) -> bool",
    );
    assert!(
        helper.contains("phys < base.saturating_add(len)")
            && helper.contains("base < phys.saturating_add(flen)"),
        "helper must saturate both overlap ends"
    );
    assert!(
        !helper.contains("phys < base + len") && !helper.contains("base < phys + flen"),
        "helper must carry no plain-add overlap end"
    );
    let covered = window_from(
        &space,
        "let covered = untyped_ranges",
        "Phase 4: free the root CNode",
    );
    assert!(
        covered.contains("phys.as_u64() < base.saturating_add(ulen)")
            && covered.contains("base < phys.as_u64().saturating_add(len)"),
        "covered-check must saturate both overlap ends"
    );
    assert!(
        !covered.contains("phys.as_u64() < base + ulen")
            && !covered.contains("base < phys.as_u64() + len"),
        "covered-check must carry no plain-add overlap end"
    );
}

// ---------------------------------------------------------------------
// Wave-30 Lane 3 (proc29): destroy Phase-3 untyped-range collection
// cap trace. The collector is a heapless Vec of capacity 64 and the
// Phase-3 untyped loop pushes each freed range with a mapping to
// the string "untyped range overflow". Pre-fix order: Phase 2
// clears every slot first, then Phase 3 frees each untyped range
// wholesale as it pushes. The 65th distinct releasable untyped
// therefore fails the push AFTER the slots are gone and after up
// to 64 wholesale range frees already returned phys to the PMM.
// Trace: no second PMM free happens (the frame loop sits behind
// the failing push and is never reached, and ranges past the cap
// are never wholesale-freed), but the destroy aborts mid-free:
// the first 64 untypeds are freed and registry-cleared, every
// later object (untypeds past the cap, all frames, endpoints,
// notifications, non-root cnodes) is stranded with its caps
// already cleared, and a retry finds an empty candidate set,
// passes vacuously, and frees only the root. So the overflow
// asymmetry is partial-free plus leak, not double-free.
// Reachability census (links pinned below): distinct untypeds are
// minted only in create_root_cspace (six UntypedMemory::new sites;
// Minimal mints 1, SystemManager at most 9), retype cannot mint an
// Untyped (validate_retype_request has no Untyped arm), and
// copy/mint only duplicate an existing cap. But duplication plus
// IPC extra-cap deposit (at most 3 per message, type rules cover
// Null, SharedFrame and cross-owner Frame only, Untyped passes)
// can accumulate distinct untypeds from many Minimal roots into
// one tree with no per-tree bound in the body below the 256
// candidate cap and the 256-entry untyped registry. The 64 cap is
// therefore reachable by construction-absence, so the fix is a
// fail-closed preflight: count distinct untypeds Phase 3 would
// free (registry extent present, no reference outside the tree),
// refuse with the existing overflow string before any slot is
// cleared when the count exceeds collector capacity, and keep the
// Phase-3 push refusal as unreachable defense. Recovery: drop
// excess untyped caps from the tree (revoke the slots) or tear
// down holder cspaces first, then retry with slots intact.
// ---------------------------------------------------------------------

/// Mirror demonstration plus production source pin for the
/// Phase-3 range-cap preflight in destroy_cspace.
#[test]
fn arg_block_cspace_destroy_untyped_range_cap_preflight_pin() {
    const CAP: usize = 64;
    // Pre-fix mirror: Phase 2 clears slots first, then Phase 3
    // pushes and wholesale-frees in order. The 65th distinct
    // releasable untyped errors after 64 frees, slots already gone.
    let old_run = |distinct: usize| -> (usize, bool, bool) {
        let mut pushed = 0usize;
        let mut freed = 0usize;
        let slots_cleared = true; // Phase 2 precedes every push
        for _ in 0..distinct {
            if pushed == CAP {
                return (freed, true, slots_cleared);
            }
            pushed += 1;
            freed += 1;
        }
        (freed, false, slots_cleared)
    };
    let (freed65, err65, cleared65) = old_run(65);
    assert!(err65 && freed65 == CAP && cleared65, "mirror: 65 ranges abort post-clear after 64 wholesale frees");
    let (freed64, err64, _) = old_run(64);
    assert!(!err64 && freed64 == 64, "mirror: 64 ranges still pass pre-fix");

    // Post-fix mirror: preflight counts distinct releasable ranges
    // (duplicates collapse, references outside the tree excluded).
    // Refusal fires before any clear or free; 64 passes, 65 refuses.
    let new_verdict = |slots: &[(u64, bool)]| -> bool {
        // (object id, referenced outside tree)
        let mut seen: Vec<u64> = Vec::new();
        let mut count = 0usize;
        for &(id, outside) in slots {
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            if !outside {
                count += 1;
            }
        }
        count <= CAP
    };
    let distinct = |n: u64, outside_from: u64| -> Vec<(u64, bool)> {
        (1..=n).map(|id| (id, id >= outside_from)).collect()
    };
    assert!(new_verdict(&distinct(64, u64::MAX)), "mirror: 64 releasable ranges pass preflight");
    assert!(!new_verdict(&distinct(65, u64::MAX)), "mirror: 65 releasable ranges refuse preflight");
    assert!(new_verdict(&distinct(66, 65)), "mirror: 64 releasable plus 2 shared pass (66 slots)");
    assert!(!new_verdict(&distinct(66, 66)), "mirror: 65 releasable plus 1 shared refuse (66 slots)");
    let dup65: Vec<(u64, bool)> = (1..=40u64).flat_map(|id| [(id, false), (id, false)]).take(65).collect();
    assert!(dup65.len() == 65 && new_verdict(&dup65), "mirror: 65 slots over 33 distinct ranges pass (dedup)");

    // Production binding: one named capacity shared by the
    // collector and the preflight, the overflow string carried
    // exactly twice (preflight refusal plus Phase-3 defense), the
    // preflight refusal ahead of Phase-2 slot clearing, and the
    // releasable count consulting outside-tree references.
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    assert!(
        space.contains("const MAX_DESTROY_UNTYPED_RANGES: usize = 64;"),
        "collector capacity must be one named constant"
    );
    let destroy = window_from(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    assert!(
        destroy.contains("heapless::Vec<(u64, u64), MAX_DESTROY_UNTYPED_RANGES>"),
        "range collector must use the named capacity"
    );
    assert_eq!(
        destroy.matches("untyped range overflow").count(),
        2,
        "destroy must carry the preflight refusal plus the Phase-3 defense"
    );
    let refusal_at = destroy
        .find("untyped range overflow")
        .expect("the range-cap preflight refusal must exist");
    let remove_at = destroy.find(".remove(i)").expect("Phase 2 must clear slots via cnode.remove");
    let phase3_at = destroy
        .find("Phase 3: free unreferenced objects")
        .expect("object frees must be Phase 3");
    assert!(
        refusal_at < remove_at && remove_at < phase3_at,
        "range-cap refusal must precede slot clearing and every free"
    );
    assert!(
        destroy.contains("referenced_outside_tree("),
        "preflight must count only ranges with no reference outside the tree"
    );
    assert!(
        space.contains("fn referenced_outside_tree(&self, tree: &[u64], cap_type: CapType, obj_id: u64) -> bool"),
        "the outside-tree reference scan must exist beside object_referenced"
    );

    // Census links: the cap is reachable, so this is a fix pin and
    // not a pins-only proof. Mint sites, registry and candidate
    // bounds, no Untyped retype, copy duplicates only, IPC deposit
    // passes Untyped caps three at a time with no type refusal.
    // Wave47 provenance split (see the overlap-hardening pin):
    // three PMM-backed `new` sites plus three device
    // `new_device` sites, six create_root_cspace mints total.
    assert_eq!(
        space.matches("UntypedMemory::new(").count(),
        3,
        "distinct PMM-backed untypeds are minted only at the three create_root_cspace new sites"
    );
    assert_eq!(
        space.matches("UntypedMemory::new_device(").count(),
        3,
        "distinct device untypeds are minted only at the three create_root_cspace new_device sites"
    );
    assert_eq!(
        space.matches("UntypedMemory::new(").count()
            + space.matches("UntypedMemory::new_device(").count(),
        6,
        "distinct untypeds are minted only at the six create_root_cspace sites"
    );
    assert!(
        space.contains("const MAX_REGISTRY_UNTYPEDS: usize = 256;"),
        "the untyped registry bound sits far above the 64 range cap"
    );
    assert!(
        destroy.contains("heapless::Vec<(CapType, u64), 256>"),
        "the candidate cap admits up to 256 caps per tree, above the 64 range cap"
    );
    let validate = window_from(&space, "fn validate_retype_request(", "fn create_root_cspace(");
    assert!(
        !validate.contains("CapType::Untyped =>") && validate.contains("object type not supported by SYS_RETYPE"),
        "retype cannot mint a nested Untyped"
    );
    let copy = window_from(&space, "fn copy_cap_to_cnode_slot(", "fn mint_cap_to_cnode_slot(");
    assert!(
        copy.contains(".mint(source_cap.rights") && !copy.contains("alloc_untyped"),
        "copy duplicates the source cap object and mints no new untyped"
    );
    let deposit = window_from(
        &space,
        "pub(crate) fn deposit_ipc_caps_transactional(",
        "pub(crate) fn test_create_cnode(",
    );
    assert!(
        deposit.contains("cap.cap_type == CapType::SharedFrame") && !deposit.contains("Untyped"),
        "IPC deposit type rules pass Untyped caps, so distinct untypeds can accumulate past 64"
    );
}

// ---------------------------------------------------------------------
// Wave-31 Lane 3 (proc30): duplicate-candidate report accuracy in
// destroy_cspace (documented LOW residual). Pre-collection pushed
// one candidate per occupied slot with no dedupe, so a minted alias
// (same type and object id in several slots of the tree) entered
// candidates multiple times. Phase 3 then freed each distinct
// object once, but the report counters disagreed per type: the
// Untyped arm copies the extent out of the registry slot before
// counting, and the Frame arm does the same, so a second visit
// finds the extent gone and skips the count (exact). The Endpoint,
// Notification, and non-root CNode arms set the registry slot to
// None and increment unconditionally, so a duplicate candidate
// inflated report.endpoints, report.notifications, and
// report.cnodes per alias while the object was freed once
// (report fields verified in DestroyCspaceReport: cnodes,
// untypeds, endpoints, notifications, tcbs, frames,
// phys_bytes_freed; phys stayed exact because both phys arms are
// extent-gated). Fix: dedupe candidates at pre-collection on the
// distinct (type, id) pair, order-preserving (first occurrence
// wins). Slot clearing in Phase 2 still walks every tree slot, so
// every alias CDT node is revoked; the mapped-frame refusal and
// the wave-30 range-cap preflight read the candidate set through
// any/count queries whose verdicts are unchanged by dedupe (the
// range-cap count was already distinct). Aliases are reachable:
// copy and mint insert a derived cap preserving cap_type and
// object_ref for every type except the IoPort and Interrupt
// badge-subrange mint, so two slots of one tree can name the same
// endpoint, notification, cnode, frame, or untyped.
// ---------------------------------------------------------------------

/// Mirror demonstration plus production source pin for the
/// duplicate-candidate dedupe in destroy_cspace pre-collection.
#[test]
fn arg_block_cspace_destroy_duplicate_candidate_report_pin() {
    // Type tags for the mirror: 0 untyped, 1 endpoint,
    // 2 notification, 3 frame, 4 non-root cnode.
    type Cand = (u8, u64);
    // Old Phase-3 mirror over the raw per-slot candidate list:
    // untyped and frame counts gate on the registry extent still
    // being present (first visit frees and clears it), endpoint,
    // notification, and cnode counts increment per candidate.
    // Frames are uncovered here, so frame phys is returned once.
    let old_run = |cands: &[Cand]| -> (usize, usize, usize, usize, usize, u64) {
        let mut ut_present: Vec<u64> = Vec::new();
        let mut fr_present: Vec<u64> = Vec::new();
        for &(t, id) in cands {
            if t == 0 && !ut_present.contains(&id) {
                ut_present.push(id);
            }
            if t == 3 && !fr_present.contains(&id) {
                fr_present.push(id);
            }
        }
        let (mut cnodes, mut untypeds, mut endpoints, mut notifs, mut frames, mut phys) =
            (0usize, 0usize, 0usize, 0usize, 0usize, 0u64);
        for &(t, id) in cands {
            if t != 0 {
                continue;
            }
            if let Some(at) = ut_present.iter().position(|&x| x == id) {
                ut_present.remove(at);
                untypeds += 1;
                phys += 4096;
            }
        }
        for &(t, id) in cands {
            match t {
                4 => cnodes += 1,
                1 => endpoints += 1,
                2 => notifs += 1,
                3 => {
                    if let Some(at) = fr_present.iter().position(|&x| x == id) {
                        fr_present.remove(at);
                        frames += 1;
                        phys += 4096;
                    }
                }
                _ => {}
            }
        }
        (cnodes, untypeds, endpoints, notifs, frames, phys)
    };
    let dedupe = |cands: &[Cand]| -> Vec<Cand> {
        let mut out: Vec<Cand> = Vec::new();
        for &c in cands {
            if !out.contains(&c) {
                out.push(c);
            }
        }
        out
    };
    let new_run = |cands: &[Cand]| old_run(&dedupe(cands));

    // Grid cell: minted aliases in several slots, interleaved so
    // first-occurrence order differs from sorted order. Endpoint 7
    // in three slots, notification 9 in two, non-root cnode 4 in
    // two, frame 5 in two, untyped 3 in two, endpoint 8 once.
    let slots: Vec<Cand> = vec![
        (2, 9),
        (1, 7),
        (0, 3),
        (1, 7),
        (3, 5),
        (2, 9),
        (4, 4),
        (1, 8),
        (0, 3),
        (3, 5),
        (1, 7),
        (4, 4),
    ];
    let (o_cn, o_ut, o_ep, o_nt, o_fr, o_phys) = old_run(&slots);
    assert_eq!(
        (o_cn, o_ut, o_ep, o_nt, o_fr, o_phys),
        (2, 1, 4, 2, 1, 8192),
        "mirror: pre-fix report inflates endpoints, notifications, and cnodes per alias while untypeds, frames, and phys stay exact"
    );
    let (n_cn, n_ut, n_ep, n_nt, n_fr, n_phys) = new_run(&slots);
    assert_eq!(
        (n_cn, n_ut, n_ep, n_nt, n_fr, n_phys),
        (1, 1, 2, 1, 1, 8192),
        "mirror: post-fix report counts each distinct object once, phys unchanged"
    );
    assert_eq!(
        dedupe(&slots),
        vec![(2, 9), (1, 7), (0, 3), (3, 5), (4, 4), (1, 8)],
        "mirror: dedupe is order-preserving, first occurrence wins"
    );

    // Grid cell: no duplicates, single-alias trees are unchanged.
    let single: Vec<Cand> = vec![(1, 7), (2, 9), (0, 3), (3, 5)];
    assert_eq!(
        old_run(&single),
        new_run(&single),
        "mirror: distinct candidates report identically pre- and post-fix"
    );
    assert_eq!(
        old_run(&[]),
        new_run(&[]),
        "mirror: empty candidate set reports zero both ways"
    );

    // Grid cell: the dedupe key is the (type, id) pair, so the same
    // id under different types stays distinct and counts per type.
    let cross: Vec<Cand> = vec![(1, 7), (2, 7), (1, 7), (3, 7)];
    assert_eq!(
        new_run(&cross),
        (0, 0, 1, 1, 1, 4096),
        "mirror: same id under different types is not collapsed"
    );
    assert_eq!(
        old_run(&cross),
        (0, 0, 2, 1, 1, 4096),
        "mirror: pre-fix cross-type cell inflates only the duplicated endpoint"
    );

    // Grid cell: mapped-refusal verdict (any-match over candidates)
    // is unchanged by dedupe, mapped or unmapped, duplicated or not.
    let mapped_verdict = |cands: &[Cand]| cands.iter().any(|&(t, id)| t == 3 && id == 5);
    let dup_mapped: Vec<Cand> = vec![(3, 5), (1, 7), (3, 5)];
    assert!(
        mapped_verdict(&dup_mapped) && mapped_verdict(&dedupe(&dup_mapped)),
        "mirror: duplicated mapped frame refuses both ways"
    );
    let dup_clear: Vec<Cand> = vec![(3, 6), (3, 6), (1, 7)];
    assert!(
        !mapped_verdict(&dup_clear) && !mapped_verdict(&dedupe(&dup_clear)),
        "mirror: duplicated unmapped frame passes both ways"
    );

    // Production binding: the dedupe guard sits in pre-collection,
    // ahead of the mapped refusal and Phase-2 slot clearing, and
    // the candidate overflow refusal is unchanged.
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = window_from(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    let guard = "!candidates.contains(&(cap.cap_type, cap.object_ref))";
    assert!(
        destroy.contains(guard),
        "pre-collection must skip already-seen (type, id) candidates"
    );
    let precollect = window_from(&destroy, "let mut candidates:", "let mapped_frame =");
    assert!(
        precollect.contains(guard),
        "the dedupe guard must live in pre-collection"
    );
    assert_eq!(
        precollect
            .matches(".push((cap.cap_type, cap.object_ref))")
            .count(),
        1,
        "exactly one candidate push, guarded by the dedupe check"
    );
    let guard_at = destroy.find(guard).expect("dedupe guard must exist");
    let refusal_at = destroy
        .find("frame still mapped (unmap before cspace destroy)")
        .expect("mapped refusal must exist");
    let remove_at = destroy
        .find(".remove(i)")
        .expect("Phase 2 must clear slots via cnode.remove");
    assert!(
        guard_at < refusal_at && refusal_at < remove_at,
        "dedupe at pre-collection precedes the mapped refusal and slot clearing"
    );
    assert!(
        destroy.contains("heapless::Vec<(CapType, u64), 256>"),
        "the candidate cap stays 256 distinct pairs"
    );
    assert_eq!(
        destroy.matches("cspace object overflow").count(),
        1,
        "the candidate overflow refusal stays single"
    );

    // Counter census: each report counter has exactly one increment
    // site in the object-free loops (cnodes has a second, the
    // Phase-4 root free), and the extent-gated untyped and frame
    // arms still copy the extent out before clearing the slot.
    assert_eq!(
        destroy.matches("report.untypeds += 1").count(),
        1,
        "one untyped counter site"
    );
    assert_eq!(
        destroy.matches("report.endpoints += 1").count(),
        1,
        "one endpoint counter site"
    );
    assert_eq!(
        destroy.matches("report.notifications += 1").count(),
        1,
        "one notification counter site"
    );
    assert_eq!(
        destroy.matches("report.frames += 1").count(),
        1,
        "one frame counter site"
    );
    assert_eq!(
        destroy.matches("report.cnodes += 1").count(),
        2,
        "cnode counter sites: non-root free plus Phase-4 root free"
    );
    assert!(
        destroy.contains("space.untypeds[(obj_id - 1) as usize] = None;"),
        "the untyped free clears its registry slot"
    );
    assert!(
        destroy.contains("space.frames[(obj_id - 1) as usize] = None;"),
        "the frame free clears its registry slot"
    );

    // Census links: aliases within one tree are reachable because
    // copy mints a derived cap into a same-root destination slot,
    // and mint preserves cap_type and object_ref (the IoPort and
    // Interrupt badge-subrange case aside).
    let copy = window_from(
        &space,
        "fn copy_cap_to_cnode_slot(",
        "fn mint_cap_to_cnode_slot(",
    );
    assert!(
        copy.contains(".mint(source_cap.rights")
            && copy.contains("insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, child)"),
        "copy inserts a minted alias naming the same object into another slot"
    );
    let cap_src = crate::source_pins::read_anchor("kernel/src/cap/capability.rs");
    let mint = window_from(&cap_src, "pub fn mint(", "pub fn has_right");
    assert!(
        mint.contains("cap_type: self.cap_type,") && mint.contains("object_ref,"),
        "mint preserves cap_type and object_ref for alias-forming copies"
    );
}

// ---------------------------------------------------------------------
// Wave-32 Lane 3 (proc31): destroy candidate-cap (256 distinct)
// overflow ordering pins. Verified whole-body order in destroy_cspace
// post wave-31 dedupe: TCB preflight scan, then dedupe pre-collection
// under the 256 distinct-pair cap, then the mapped-frame refusal,
// then the wave-30 range-cap preflight, then Phase-2 slot clearing.
// Pins: (a) the 257th distinct pair refuses inside pre-collection,
// before any slot is cleared, so slots stay intact and the destroy
// is retryable after caps are dropped from the tree; (b) the mapped
// refusal sits after collection, so candidate overflow fires first
// even when a mapped frame is present; (c) the range-cap preflight
// sits after collection too, so candidate overflow fires first when
// both caps are exceeded, while exactly 256 distinct candidates
// with 65 releasable ranges reach the range refusal; (d) dedupe
// means the cap counts distinct pairs only, so alias-heavy trees
// pass or refuse by distinct count, not slot count. No defect: the
// overflow refusal demonstrably precedes clearing, so this is
// pins-only with no space.rs change.
// ---------------------------------------------------------------------

/// Mirror demonstration plus production source pin for the
/// candidate-cap overflow ordering in destroy_cspace.
#[test]
fn arg_block_cspace_destroy_candidate_overflow_ordering_pin() {
    const CAND_CAP: usize = 256;
    const RANGE_CAP: usize = 64;
    // Type tags for the mirror: 0 untyped, 1 endpoint, 3 frame.
    type Cand = (u8, u64);
    let none: &[(u8, u64)] = &[];
    let no_ranges: &[u64] = &[];

    // Body-order mirror: dedupe pre-collection under the candidate
    // cap, then the mapped any-check, then the releasable-range
    // count, then slot clearing. Returns the verdict and whether
    // any slot was cleared.
    let verdict =
        |slots: &[Cand], mapped: &[(u8, u64)], releasable: &[u64]| -> (&'static str, bool) {
            let mut cands: Vec<Cand> = Vec::new();
            for &s in slots {
                if !cands.contains(&s) {
                    if cands.len() == CAND_CAP {
                        return ("overflow", false);
                    }
                    cands.push(s);
                }
            }
            if cands.iter().any(|c| mapped.contains(c)) {
                return ("mapped", false);
            }
            let mut counted: Vec<u64> = Vec::new();
            for &(t, id) in cands.iter() {
                if t == 0 && releasable.contains(&id) && !counted.contains(&id) {
                    counted.push(id);
                }
            }
            if counted.len() > RANGE_CAP {
                return ("range", false);
            }
            ("ok", true)
        };
    let endpoints = |n: u64| -> Vec<Cand> { (1..=n).map(|id| (1u8, id)).collect() };
    let untypeds = |n: u64| -> Vec<Cand> { (1..=n).map(|id| (0u8, id)).collect() };

    // (a) 257th distinct pair: overflow with no slot cleared, and
    // retryable once the tree drops back to 256 distinct pairs.
    assert_eq!(
        verdict(&endpoints(257), none, no_ranges),
        ("overflow", false),
        "mirror: 257 distinct pairs overflow before any slot clearing"
    );
    assert_eq!(
        verdict(&endpoints(256), none, no_ranges),
        ("ok", true),
        "mirror: 256 distinct pairs pass and clear"
    );

    // (b) Mapped frame in the very first slot: overflow still wins
    // at 257 distinct pairs because collection precedes the mapped
    // check; at 256 distinct pairs the mapped refusal fires.
    let mut mapped_first = vec![(3u8, 5u64)];
    mapped_first.extend(endpoints(256));
    assert_eq!(
        verdict(&mapped_first, &[(3u8, 5u64)], no_ranges),
        ("overflow", false),
        "mirror: candidate overflow precedes the mapped refusal even with the mapped frame first"
    );
    let mut mapped_clear = vec![(3u8, 5u64)];
    mapped_clear.extend(endpoints(255));
    assert_eq!(
        verdict(&mapped_clear, &[(3u8, 5u64)], no_ranges),
        ("mapped", false),
        "mirror: 256 distinct pairs reach the mapped refusal with slots intact"
    );

    // (c) Both caps exceeded (257 distinct pairs including 65
    // releasable untypeds): candidate overflow fires first. At
    // exactly 256 distinct pairs the range refusal fires instead,
    // and 257 pairs with only 64 releasable ranges still overflow.
    let rel65: Vec<u64> = (1..=65).collect();
    let rel64: Vec<u64> = (1..=64).collect();
    let mut both = untypeds(65);
    both.extend(endpoints(192));
    assert_eq!(
        verdict(&both, none, &rel65),
        ("overflow", false),
        "mirror: candidate overflow precedes the range refusal when both caps are exceeded"
    );
    let mut range_only = untypeds(65);
    range_only.extend(endpoints(191));
    assert_eq!(
        verdict(&range_only, none, &rel65),
        ("range", false),
        "mirror: exactly 256 distinct pairs reach the range refusal with slots intact"
    );
    let mut overflow_only = untypeds(64);
    overflow_only.extend(endpoints(193));
    assert_eq!(
        verdict(&overflow_only, none, &rel64),
        ("overflow", false),
        "mirror: 257 distinct pairs overflow even when the range count fits"
    );

    // (d) Alias-heavy trees count distinct pairs only: 600 slots
    // over 100 distinct endpoints pass, 512 slots over 256 distinct
    // pairs pass, 514 slots over 257 distinct pairs overflow, and
    // 325 slots over 65 distinct releasable untypeds reach the
    // range refusal rather than the candidate cap.
    let mut aliases: Vec<Cand> = Vec::new();
    for _ in 0..6 {
        aliases.extend(endpoints(100));
    }
    assert_eq!(aliases.len(), 600, "mirror: alias tree holds 600 slots");
    assert_eq!(
        verdict(&aliases, none, no_ranges),
        ("ok", true),
        "mirror: 600 slots over 100 distinct pairs pass the candidate cap"
    );
    let mut aliases256: Vec<Cand> = Vec::new();
    for _ in 0..2 {
        aliases256.extend(endpoints(256));
    }
    assert_eq!(
        verdict(&aliases256, none, no_ranges),
        ("ok", true),
        "mirror: 512 slots over 256 distinct pairs pass the candidate cap"
    );
    let mut aliases257: Vec<Cand> = Vec::new();
    for _ in 0..2 {
        aliases257.extend(endpoints(257));
    }
    assert_eq!(
        verdict(&aliases257, none, no_ranges),
        ("overflow", false),
        "mirror: 514 slots over 257 distinct pairs overflow on distinct count"
    );
    let mut alias_ranges: Vec<Cand> = Vec::new();
    for _ in 0..5 {
        alias_ranges.extend(untypeds(65));
    }
    assert_eq!(
        verdict(&alias_ranges, none, &rel65),
        ("range", false),
        "mirror: 325 slots over 65 distinct releasable untypeds reach the range refusal"
    );

    // Production binding: the single candidate-overflow refusal
    // sits inside pre-collection, ahead of the mapped refusal, the
    // range preflight, and Phase-2 slot clearing; the TCB preflight
    // scan sits ahead of collection itself.
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = window_from(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    assert_eq!(
        destroy.matches("cspace object overflow").count(),
        1,
        "exactly one candidate-overflow refusal"
    );
    let precollect = window_from(&destroy, "let mut candidates:", "let mapped_frame =");
    assert!(
        precollect.contains("heapless::Vec<(CapType, u64), 256>")
            && precollect.contains("cspace object overflow"),
        "candidate cap and overflow refusal live inside pre-collection"
    );
    let overflow_at = destroy
        .find("cspace object overflow")
        .expect("candidate overflow refusal must exist");
    let mapped_at = destroy
        .find("frame still mapped (unmap before cspace destroy)")
        .expect("mapped refusal must exist");
    let range_at = destroy
        .find("untyped range overflow")
        .expect("range preflight refusal must exist");
    let remove_at = destroy
        .find(".remove(i)")
        .expect("Phase 2 must clear slots via cnode.remove");
    assert!(
        overflow_at < mapped_at && mapped_at < range_at && range_at < remove_at,
        "order must be candidate overflow, mapped refusal, range refusal, slot clearing"
    );
    assert_eq!(
        destroy.matches("untyped range overflow").count(),
        2,
        "range string stays preflight refusal plus Phase-3 defense"
    );
    let tcb_at = destroy
        .find("cspace still owns a TCB object (A3 ordering)")
        .expect("TCB preflight must exist");
    let cands_at = destroy
        .find("let mut candidates:")
        .expect("candidate pre-collection must exist");
    assert!(
        tcb_at < cands_at,
        "TCB preflight scan must precede candidate pre-collection"
    );
}

// ---------------------------------------------------------------------
// Wave-33 Lane 3 (proc32): destroy_cspace TCB-preflight precedence
// and report tcbs accounting. Body order in destroy_cspace:
// (1) bare slot scan over the tree refusing on any cap whose type
// is Tcb, with no object_ref condition and no scheduler-install
// consult (the doc lines say installed in the scheduler; the body
// refuses on mere presence, the stricter fail-closed reading);
// (2) deduped candidate pre-collection under the 256 cap, skipping
// zero refs; (3) mapped-frame refusal; (4) releasable-range
// preflight over the 64 cap; (5) Phase-2 slot clearing; (6) a
// second TCB refusal over the candidate set, unreachable after
// (1) because a candidate Tcb implies a tree-slot Tcb; (7) Phase-3
// frees whose Tcb arm continues without freeing or counting.
// Predicates nest strictly: preflight covers every tree-slot Tcb
// cap, candidates cover only nonzero-ref Tcb caps, freeable Tcb
// objects are empty. No TCB shape escapes (1) into a Phase-3 free,
// so no production defect is demonstrated; pins only.
// ---------------------------------------------------------------------

/// Mirror grids pinning TCB preflight precedence over candidate
/// overflow, the mapped refusal, and the range refusal, plus the
/// present-vs-installed distinction: presence alone refuses.
#[test]
fn arg_block_cspace_destroy_tcb_preflight_precedence_pin() {
    const CAND_CAP: usize = 256;
    const RANGE_CAP: usize = 64;
    // Type tags: 0 untyped, 1 endpoint, 3 frame, 9 tcb.
    type Cand = (u8, u64);
    let none: &[(u8, u64)] = &[];
    let no_ranges: &[u64] = &[];

    // Body-order mirror. The installed set is accepted only to
    // show the body never consults it: verdicts are identical
    // with the TCB id installed or absent everywhere.
    let verdict =
        |slots: &[Cand], installed: &[u64], mapped: &[Cand], releasable: &[u64]| -> &'static str {
            let _ = installed;
            if slots.iter().any(|&(t, _)| t == 9) {
                return "tcb";
            }
            let mut cands: Vec<Cand> = Vec::new();
            for &s in slots {
                if s.1 != 0 && !cands.contains(&s) {
                    if cands.len() == CAND_CAP {
                        return "overflow";
                    }
                    cands.push(s);
                }
            }
            if cands.iter().any(|c| mapped.contains(c)) {
                return "mapped";
            }
            let mut counted: Vec<u64> = Vec::new();
            for &(t, id) in cands.iter() {
                if t == 0 && releasable.contains(&id) && !counted.contains(&id) {
                    counted.push(id);
                }
            }
            if counted.len() > RANGE_CAP {
                return "range";
            }
            "ok"
        };
    let endpoints = |n: u64| -> Vec<Cand> { (1..=n).map(|id| (1u8, id)).collect() };
    let untypeds = |n: u64| -> Vec<Cand> { (1..=n).map(|id| (0u8, id)).collect() };
    let rel65: Vec<u64> = (1..=65).collect();
    let installed900: [u64; 1] = [900];

    // Controls without any TCB slot keep their wave-32 verdicts.
    assert_eq!(verdict(&endpoints(257), &[], none, no_ranges), "overflow", "mirror control: overflow without TCB");
    let mut mapped_clear = vec![(3u8, 5u64)];
    mapped_clear.extend(endpoints(255));
    assert_eq!(verdict(&mapped_clear, &[], &[(3u8, 5u64)], no_ranges), "mapped", "mirror control: mapped without TCB");
    let mut range_only = untypeds(65);
    range_only.extend(endpoints(191));
    assert_eq!(verdict(&range_only, &[], none, &rel65), "range", "mirror control: range without TCB");
    assert_eq!(verdict(&endpoints(256), &[], none, no_ranges), "ok", "mirror control: 256 distinct pass without TCB");

    // TCB plus overflow: the preflight wins at any position, even
    // when the TCB pair would be the 257th distinct candidate.
    let mut tcb_first_257 = vec![(9u8, 900u64)];
    tcb_first_257.extend(endpoints(257));
    assert_eq!(verdict(&tcb_first_257, &installed900, none, no_ranges), "tcb", "mirror: TCB present plus 257 distinct refuses as TCB");
    let mut tcb_last_257 = endpoints(256);
    tcb_last_257.push((9, 900));
    assert_eq!(verdict(&tcb_last_257, &[], none, no_ranges), "tcb", "mirror: TCB as 257th distinct still refuses as TCB, not overflow");

    // TCB plus mapped: the TCB refusal wins inside the caps and
    // at exactly 256 distinct pairs including mapped and TCB.
    assert_eq!(verdict(&[(9, 900), (3, 5)], &[], &[(3, 5)], no_ranges), "tcb", "mirror: TCB plus mapped refuses as TCB");
    let mut tcb_mapped_256 = vec![(3u8, 5u64), (9, 900)];
    tcb_mapped_256.extend(endpoints(254));
    assert_eq!(verdict(&tcb_mapped_256, &[], &[(3, 5)], no_ranges), "tcb", "mirror: TCB plus mapped at 256 distinct refuses as TCB");

    // TCB plus range, and the triple shape: every later refusal
    // loses to the preflight scan.
    let mut tcb_range = untypeds(65);
    tcb_range.push((9, 900));
    assert_eq!(verdict(&tcb_range, &[], none, &rel65), "tcb", "mirror: TCB plus 65 releasable ranges refuses as TCB");
    let mut triple = vec![(9u8, 900u64), (3, 5)];
    triple.extend(endpoints(256));
    assert_eq!(verdict(&triple, &installed900, &[(3, 5)], no_ranges), "tcb", "mirror: TCB plus overflow plus mapped refuses as TCB");

    // Zero-ref and duplicate TCB slots: the bare type predicate
    // fires even though collection would skip or dedupe them.
    let mut zero_ref = endpoints(256);
    zero_ref.push((9, 0));
    assert_eq!(verdict(&zero_ref, &[], none, no_ranges), "tcb", "mirror: zero-ref TCB slot refuses as TCB at 256 distinct");
    assert_eq!(verdict(&[(9, 900), (9, 900), (1, 7)], &[], none, no_ranges), "tcb", "mirror: duplicate TCB aliases refuse as TCB");

    // Present vs installed: a present TCB cap refuses whether or
    // not its object is installed, and an installed TCB with no
    // cap in this tree does not block on the TCB dimension.
    assert_eq!(verdict(&[(9, 900), (1, 7)], &installed900, none, no_ranges), "tcb", "mirror: present and installed TCB refuses");
    assert_eq!(verdict(&[(9, 900), (1, 7)], &[], none, no_ranges), "tcb", "mirror: present but uninstalled TCB still refuses");
    assert_eq!(verdict(&[(1, 7)], &installed900, none, no_ranges), "ok", "mirror: installed elsewhere with no TCB cap here passes");

    // Production binding: refusal order in the body, the bare
    // preflight predicate, and the narrower candidate guard.
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = window_from(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    let refusal = "return Err(\"cspace still owns a TCB object (A3 ordering)\");";
    assert_eq!(destroy.matches(refusal).count(), 2, "TCB refusal stays preflight plus post-clear defense");
    let tcb_at = destroy.find(refusal).expect("TCB preflight refusal must exist");
    let overflow_at = destroy.find("cspace object overflow").expect("candidate overflow refusal must exist");
    let mapped_at = destroy.find("frame still mapped (unmap before cspace destroy)").expect("mapped refusal must exist");
    let range_at = destroy.find("untyped range overflow").expect("range preflight refusal must exist");
    let remove_at = destroy.find(".remove(i)").expect("Phase 2 must clear slots via cnode.remove");
    assert!(tcb_at < overflow_at && overflow_at < mapped_at && mapped_at < range_at && range_at < remove_at, "order must be TCB preflight, overflow, mapped, range, slot clearing");
    let preflight = window_from(&destroy, "Preflight BEFORE any mutation: a CSpace that still owns a TCB object", "Pre-collect object candidates");
    assert_eq!(preflight.matches("if cap.cap_type == CapType::Tcb {").count(), 1, "preflight predicate is the bare TCB type test");
    assert!(!preflight.contains("object_ref") && !preflight.contains("installed") && !preflight.contains("scheduler"), "preflight must not condition on ref, install state, or the scheduler");
    assert!(!destroy.contains("THREADS"), "destroy must never consult scheduler thread installation");
    let guard = "if cap.object_ref != 0 && !candidates.contains(&(cap.cap_type, cap.object_ref)) {";
    assert!(destroy.contains(guard), "candidate guard must skip zero refs and dedupe");
    assert!(tcb_at < destroy.find(guard).expect("candidate guard must exist"), "TCB preflight must precede the narrower candidate guard");
}

/// Report accounting: report.tcbs is initialized to 0 and never
/// incremented or used to clear a registry slot, so every Ok
/// return carries tcbs 0. The Phase-3 Tcb arm continues even in
/// the bypass mirror, giving a second line behind the preflight.
#[test]
fn arg_block_cspace_destroy_report_tcbs_accounting_pin() {
    // Type tags: 0 untyped, 1 endpoint, 2 notification, 3 frame,
    // 4 cnode, 9 tcb. Returns verdict, tcbs counted, tcbs freed,
    // and other objects freed. Bypass models a hypothetical
    // preflight miss reaching Phase 3.
    type Cand = (u8, u64);
    let phase3 = |slots: &[Cand], bypass_preflight: bool| -> (&'static str, usize, usize, usize) {
        if !bypass_preflight && slots.iter().any(|&(t, _)| t == 9) {
            return ("tcb", 0, 0, 0);
        }
        let mut cands: Vec<Cand> = Vec::new();
        for &s in slots {
            if s.1 != 0 && !cands.contains(&s) {
                cands.push(s);
            }
        }
        let mut tcbs_counted = 0usize;
        let mut tcbs_freed = 0usize;
        let mut others_freed = 0usize;
        for &(t, _) in cands.iter() {
            if t == 9 {
                continue;
            }
            others_freed += 1;
        }
        let _ = (&mut tcbs_counted, &mut tcbs_freed);
        ("ok", 0, 0, others_freed)
    };
    let mixed: [Cand; 6] = [(0, 11), (1, 12), (2, 13), (3, 14), (4, 15), (1, 12)];
    assert_eq!(phase3(&mixed, false), ("ok", 0, 0, 5), "mirror: mixed Ok grid counts tcbs 0 with aliases deduped");
    assert_eq!(phase3(&[(9, 900), (1, 7), (3, 5)], false), ("tcb", 0, 0, 0), "mirror: real path refuses TCB grids before accounting");
    assert_eq!(phase3(&[(9, 900), (1, 7), (3, 5)], true), ("ok", 0, 0, 2), "mirror: bypassed TCB candidate still frees and counts no TCB");
    assert_eq!(phase3(&[(9, 900), (9, 900), (9, 0)], true), ("ok", 0, 0, 0), "mirror: duplicate and zero-ref TCB shapes count no TCB");
    assert_eq!(phase3(&[], false), ("ok", 0, 0, 0), "mirror: empty tree returns tcbs 0");

    // Production census. The report variable is destroy-local,
    // so the file-wide census covers every increment site; the
    // RegistryCounts tcbs line is a snapshot count, never copied
    // into the report.
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = window_from(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    assert_eq!(space.matches("report.tcbs").count(), 0, "no report.tcbs increment or read exists in space.rs");
    assert_eq!(destroy.matches("tcbs: 0,").count(), 1, "report tcbs initializes to 0 exactly once");
    assert_eq!(destroy.matches("space.tcbs").count(), 0, "destroy never clears a TCB registry slot");
    assert!(space.contains("tcbs: space.tcbs.iter().flatten().count(),"), "the only other tcbs count is the RegistryCounts snapshot");
    let report_decl = window_from(&space, "pub struct DestroyCspaceReport {", "pub fn cspace_has_tcb_caps");
    assert_eq!(report_decl.matches("pub tcbs: usize,").count(), 1, "DestroyCspaceReport carries exactly one tcbs field");
    let init = window_from(&destroy, "let mut report = DestroyCspaceReport {", "let mut untyped_ranges");
    assert!(init.contains("tcbs: 0,") && !init.contains("report.tcbs"), "report init seeds tcbs at 0 with no later touch in the init window");
    let arm = window_from(&destroy, "CapType::Tcb => {", "CapType::Frame => {");
    assert!(arm.contains("Unreachable: the preflight above refuses TCB-bearing") && arm.contains("continue;"), "Phase-3 Tcb arm must stay unreachable-continue");
    assert!(!arm.contains("report.") && !arm.contains("space.tcbs") && !arm.contains("= None"), "Phase-3 Tcb arm must neither count nor clear any TCB");
    let refusal = "return Err(\"cspace still owns a TCB object (A3 ordering)\");";
    let mut refusals = destroy.match_indices(refusal).map(|(at, _)| at);
    let first_at = refusals.next().expect("first TCB refusal must exist");
    let second_at = refusals.next().expect("second TCB refusal must exist");
    let init_at = destroy.find("tcbs: 0,").expect("tcbs init must exist");
    let phase3_at = destroy.find("Phase 3: free unreferenced objects").expect("Phase 3 must exist");
    let ok_at = destroy.find("Ok(report)").expect("Ok return must exist");
    assert!(first_at < second_at && second_at < init_at && init_at < phase3_at && phase3_at < ok_at, "both TCB refusals precede tcbs init, Phase-3 frees, and the Ok return");
}

// ---------------------------------------------------------------------
// Wave-34 Lane 3 (proc33): destroy root-cnode accounting trace.
// Body read whole in destroy_cspace: Phase-1 tree collection seeds
// the root once and pushes a CNode cap target only when it is
// nonzero, differs from the scanning cnode, and is not already in
// the tree, so the root self-cap (target equals the scanning root)
// and a root alias inside a child (target already seeded) never
// duplicate the tree entry. Candidate pre-collection then walks
// every tree slot and dedupes on the distinct (type, id) pair,
// skipping zero refs, so the root appears at most once among
// candidates however many slots name it. Phase 3 frees each
// distinct non-root CNode candidate once and explicitly continues
// past the root candidate (comment: root freed below). Phase 4
// alone frees the root registry slot and increments report.cnodes
// for it, exactly once, and only when no surviving reference
// outside the cleared tree names it; otherwise Phase 4 refuses
// after the Phase-3 frees. So report.cnodes is k plus 1 for a
// root with k distinct nested cnodes: k counted in Phase 3, the
// root counted in Phase 4 only, never via candidates and never
// both. No double-count and no double-free shape is reachable:
// the Phase-3 root skip precedes its cnode free, dedupe collapses
// root aliases to one skipped candidate, and Phase 4 is a single
// guarded free whose slot assignment cannot run twice in one
// call. A second destroy finds no root cnode and refuses at
// entry. Pins only, no space.rs change.
// ---------------------------------------------------------------------

/// Mirror grids plus production source pins for root-cnode
/// accounting in destroy_cspace: Phase-3 skip, Phase-4 single
/// count, tree and candidate dedupe of root aliases.
#[test]
fn arg_block_cspace_destroy_root_cnode_accounting_pin() {
    // Type tags: 1 endpoint, 4 cnode. Root id 10, children 11-13.
    type Cand = (u8, u64);
    const ROOT: u64 = 10;
    // Body-order mirror over slots in tree-scan order. outside
    // names candidates still referenced after Phase-2 clearing
    // (references outside the tree). Returns verdict, reported
    // cnodes (0 unless Ok), endpoints reported, freed cnode ids.
    let run = |slots: &[Cand], outside: &[Cand], root_present: bool| -> (&'static str, usize, usize, Vec<u64>) {
        if !root_present {
            return ("unknown-root", 0, 0, Vec::new());
        }
        let mut cands: Vec<Cand> = Vec::new();
        for &s in slots {
            if s.1 != 0 && !cands.contains(&s) {
                cands.push(s);
            }
        }
        let mut cnodes = 0usize;
        let mut endpoints = 0usize;
        let mut freed: Vec<u64> = Vec::new();
        for &(t, id) in cands.iter() {
            if outside.contains(&(t, id)) {
                continue;
            }
            match t {
                4 => {
                    if id == ROOT {
                        continue;
                    }
                    freed.push(id);
                    cnodes += 1;
                }
                1 => endpoints += 1,
                _ => {}
            }
        }
        if outside.contains(&(4, ROOT)) {
            return ("err-root-ref", 0, endpoints, freed);
        }
        freed.push(ROOT);
        cnodes += 1;
        ("ok", cnodes, endpoints, freed)
    };
    let none: &[Cand] = &[];

    // Root-only tree, k nested flat children for k = 0..3: the
    // root self slot is a candidate each time, Phase 3 counts
    // only the children, Phase 4 counts the root, total k + 1.
    for k in 0..3u64 {
        let mut slots: Vec<Cand> = vec![(4, ROOT)];
        for i in 0..k {
            slots.push((4, ROOT + 1 + i));
        }
        let mut want: Vec<u64> = (0..k).map(|i| ROOT + 1 + i).collect();
        want.push(ROOT);
        assert_eq!(run(&slots, none, true), ("ok", (k + 1) as usize, 0, want), "mirror: root plus k nested cnodes reports k plus 1");
    }

    // Root slot object_ref patterns. Self-cap absent and only a
    // zero-ref cnode slot present: no root candidate at all, yet
    // Phase 4 still counts the root once. k = 0 and k = 2 cells.
    assert_eq!(run(&[(4, 0)], none, true), ("ok", 1, 0, vec![ROOT]), "mirror: zero-ref root slot pattern still counts root once via Phase 4");
    assert_eq!(run(&[(4, 11), (4, 12)], none, true), ("ok", 3, 0, vec![11, 12, ROOT]), "mirror: absent self-cap with two nested cnodes reports 3");
    // Self-cap present beside a zero-ref cnode slot changes nothing.
    assert_eq!(run(&[(4, ROOT), (4, 0), (4, 11)], none, true), ("ok", 2, 0, vec![11, ROOT]), "mirror: zero-ref slot beside self-cap is skipped by candidates");

    // Chain root to child to grandchild: BFS order slots give
    // candidates root, child, grandchild; report is 3.
    assert_eq!(
        run(&[(4, ROOT), (4, 11), (4, 12)], none, true),
        ("ok", 3, 0, vec![11, 12, ROOT]),
        "mirror: nested chain reports root plus two nested cnodes"
    );

    // Root aliased in a child slot via mint, plus repeated root
    // aliases in root and child slots: dedupe leaves one root
    // candidate, Phase 3 skips it, Phase 4 counts it once.
    assert_eq!(
        run(&[(4, ROOT), (4, 11), (4, ROOT)], none, true),
        ("ok", 2, 0, vec![11, ROOT]),
        "mirror: root alias in child slot does not double-count or double-free the root"
    );
    assert_eq!(
        run(&[(4, ROOT), (4, ROOT), (4, 11), (4, ROOT), (4, 11)], none, true),
        ("ok", 2, 0, vec![11, ROOT]),
        "mirror: repeated root and child aliases still report 2 with each cnode freed once"
    );
    // Self-cap absent but the child alias present: the single
    // root candidate still comes from the alias and is skipped.
    assert_eq!(
        run(&[(4, 11), (4, ROOT)], none, true),
        ("ok", 2, 0, vec![11, ROOT]),
        "mirror: child-only root alias pattern reports 2"
    );
    // Child self-cap plus alias of the child in the root: the
    // child is one deduped candidate, freed and counted once.
    assert_eq!(
        run(&[(4, ROOT), (4, 11), (4, 11)], none, true),
        ("ok", 2, 0, vec![11, ROOT]),
        "mirror: aliased child cnode freed and counted once beside the root"
    );

    // Outside-referenced root: Phase 3 frees the nested cnode
    // once, Phase 4 refuses, no report is returned, and the root
    // slot is not freed (freed list holds only the child).
    assert_eq!(
        run(&[(4, ROOT), (4, 11), (4, ROOT)], &[(4, ROOT)], true),
        ("err-root-ref", 0, 0, vec![11]),
        "mirror: outside-referenced root refuses in Phase 4 with root unfreed"
    );
    // Outside-referenced nested cnode: Phase 3 skips it, Phase 4
    // still frees and counts only the root.
    assert_eq!(
        run(&[(4, ROOT), (4, 11)], &[(4, 11)], true),
        ("ok", 1, 0, vec![ROOT]),
        "mirror: outside-referenced child retained while root counts once"
    );
    // Cross-type numeric collision: endpoint id 10 lives in a
    // different registry table; it counts as an endpoint and
    // never touches the root cnode count.
    assert_eq!(
        run(&[(4, ROOT), (1, ROOT)], none, true),
        ("ok", 1, 1, vec![ROOT]),
        "mirror: same numeric id under endpoint type counts separately from the root cnode"
    );
    // Second destroy after a successful one: the root cnode is
    // gone, entry refuses, and nothing is freed or counted again.
    assert_eq!(
        run(&[(4, ROOT)], none, false),
        ("unknown-root", 0, 0, Vec::new()),
        "mirror: repeat destroy refuses at entry with no recount"
    );

    // Production binding: tree seeding and push guards, the
    // candidate dedupe guard, the Phase-3 root skip ahead of the
    // non-root free, and the single Phase-4 root free and count.
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = window_from(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    let phase1 = window_from(&destroy, "// Phase 1: collect the CNode tree", "// Preflight BEFORE any mutation");
    assert!(phase1.contains("tree.push(root_cnode_id)"), "Phase 1 must seed the root exactly once");
    assert_eq!(phase1.matches("tree.push(cap.object_ref)").count(), 1, "Phase 1 has exactly one tree push for discovered cnodes");
    assert!(phase1.contains("cap.object_ref != id") && phase1.contains("!tree.contains(&cap.object_ref)"), "Phase 1 must skip the scanning cnode itself and already-seen targets, so self-caps and root aliases never re-push");
    let guard = "if cap.object_ref != 0 && !candidates.contains(&(cap.cap_type, cap.object_ref)) {";
    assert!(destroy.contains(guard), "candidate pre-collection must skip zero refs and dedupe (type, id) pairs, collapsing every root alias to one candidate");
    let arm = window_from(&destroy, "CapType::CNode => {", "CapType::Untyped => {}");
    assert!(arm.contains("if obj_id == root_cnode_id {"), "Phase-3 CNode arm must special-case the root candidate");
    let skip_at = arm.find("if obj_id == root_cnode_id {").expect("root skip must exist");
    let free_at = arm.find("space.cnodes[(obj_id - 1) as usize] = None;").expect("non-root cnode free must exist");
    let incr_at = arm.find("report.cnodes += 1;").expect("non-root cnode count must exist");
    assert!(skip_at < free_at && free_at < incr_at, "root skip must precede the non-root cnode free and count");
    assert!(arm.contains("Root freed below"), "Phase-3 root skip must defer the root free to Phase 4");
    assert!(!arm.contains("root_cnode_id - 1"), "Phase-3 arm must never clear the root registry slot");
    let phase4 = window_from(&destroy, "// Phase 4: free the root CNode", "Ok(report)");
    assert_eq!(phase4.matches("space.cnodes[(root_cnode_id - 1) as usize] = None;").count(), 1, "Phase 4 clears the root registry slot exactly once");
    assert_eq!(phase4.matches("report.cnodes += 1;").count(), 1, "Phase 4 increments the cnode report exactly once, for the root");
    assert!(phase4.contains("root CNode still referenced after teardown"), "Phase 4 must refuse when a surviving reference still names the root");
    assert_eq!(destroy.matches("report.cnodes += 1;").count(), 2, "cnode counter sites stay non-root Phase-3 plus Phase-4 root only");
    let phase3_at = destroy.find("Phase 3: free unreferenced objects").expect("Phase 3 must exist");
    let phase4_at = destroy.find("// Phase 4: free the root CNode").expect("Phase 4 must exist");
    let ok_at = destroy.find("Ok(report)").expect("Ok return must exist");
    let clear_at = destroy.find(".remove(i)").expect("Phase 2 must clear slots via cnode.remove");
    assert!(clear_at < phase3_at && phase3_at < phase4_at && phase4_at < ok_at, "order must be slot clearing, Phase-3 frees, Phase-4 root free, Ok return");

    // Root creation census: every created root carries its
    // self-cap at slot 0 naming itself, in both profiles, since
    // Minimal returns from the same create_root_cspace body.
    assert!(space.contains("const ROOT_SELF_SLOT: usize = 0;"), "root self-cap slot constant must stay 0");
    let create = window_from(&space, "fn create_root_cspace(", "fn retype_into_slot(");
    assert!(create.contains("let root_cap = Capability::new(CapType::CNode, CapRights::ALL, root_cnode_id);"), "created root cap must name the new root cnode id");
    assert!(create.contains("self.insert_cap_slot(root_cnode_id, ROOT_SELF_SLOT, root_cap.clone())?;"), "created root must install its self-cap at the self slot");

    // Alias reachability: mint into a child cnode slot preserves
    // CapType::CNode and the root object_ref, so a child slot
    // naming the root is reachable through the public mint path.
    let mint_slot = window_from(&space, "fn mint_cap_to_cnode_slot(", "/// Broker-mediated VirtIO capability delivery");
    assert!(mint_slot.contains(".mint(new_rights, badge)") && mint_slot.contains("insert_cap_slot(dest_cnode_cap.object_ref, dest_slot, child)"), "mint must insert the derived cap into the destination cnode slot");
    let cap_src = crate::source_pins::read_anchor("kernel/src/cap/capability.rs");
    let mint = window_from(&cap_src, "pub fn mint(", "pub fn has_right");
    assert!(mint.contains("cap_type: self.cap_type,") && mint.contains("object_ref,"), "mint must preserve cap_type and object_ref for CNode aliases");

    // Bringup evidence census: the A2 root-only destroy expects
    // exactly one reported cnode, matching the k = 0 grid cell.
    let a2_at = space.find("pub fn a2_cspace_destroy_self_test()").expect("A2 self-test must exist");
    let a2 = &space[a2_at..];
    assert!(a2.contains("report.cnodes == 1"), "A2 self-test must expect exactly one reported cnode for a root-only tree");
}



/// Wave47 lane6 pin: bootstrap retype from PMM-owned reclaimed RAM.
/// PMM imports BootloaderReclaimable frames at reclaim, so a bootstrap
/// untyped can sit outside BootInfo Usable; the retype gate must accept
/// normal objects from PMM-backed (non-device) untypeds there, while
/// device untypeds (slot20 MMIO/reserved, framebuffer) yield only IoMem
/// and reserved/MMIO/NVS address ranges stay refused for normal objects.
#[test]
fn wave47_retype_provenance_reclaimed_ram_pin() {
    let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
    let into_slot = window_from(&space, "fn retype_into_slot(", "fn resolve_dest_cnode(");
    assert!(
        into_slot.contains("source_is_device")
            && into_slot
                .contains("retype_classification_refusal(source_is_device, object_type, in_usable)")
            && space.contains("device Untyped can only be retyped to IoMem")
            && space.contains("RAM Untyped cannot be retyped to IoMem"),
        "retype must gate on untyped provenance before carving"
    );
    let gate = window_from(&space, "pub fn ram_range_is_pmm_owned(", "// ─── CSpace teardown");
    assert!(
        gate.contains("Kind::Usable")
            && gate.contains("Kind::BootloaderReclaimable")
            && gate.contains("checked_add"),
        "RAM gate must include PMM-reclaimed bootloader RAM, overflow-safe"
    );
    let predicate = window_from(&space, "pub fn ram_range_is_pmm_owned(", "pub fn is_address_in_usable_ram(");
    for refused in ["Reserved", "AcpiNvs", "Mmio", "Framebuffer", "AcpiReclaimable"] {
        assert!(
            !predicate.contains(&format!("Kind::{refused}")),
            "RAM gate must not admit {refused} regions"
        );
    }
    let root = window_from(&space, "fn create_root_cspace(", "fn retype_into_slot(");
    assert_eq!(
        root.matches("UntypedMemory::new_device(").count(),
        3,
        "slot20, fallback MMIO and framebuffer untypeds must be device-provenance"
    );
    let untyped = crate::source_pins::read_anchor("kernel/src/cap/untyped.rs");
    assert!(
        untyped.contains("pub fn new_device(") && untyped.contains("pub fn is_device("),
        "untyped provenance flag must exist"
    );
}

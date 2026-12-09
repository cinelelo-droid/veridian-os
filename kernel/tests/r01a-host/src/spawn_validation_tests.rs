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
    ExecWindow, SpawnError, SpawnRequest, SpawnTable, MAX_ARG_BLOCK, MAX_INIT_CAPS,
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

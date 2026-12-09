//! # Spawn-time admission validation (Lane 3, Wave 7).
//!
//! Hardware-free, allocation-free admission gate for process creation.
//! It validates the three spawn-time inputs — entry point, argument block,
//! and initial capability set — plus process-table capacity, BEFORE any
//! slot is claimed, so every rejection leaves zero partial state.
//!
//! This module is deliberately dependency-light so its boundary checks can
//! be exercised by the host invariant harness (same pattern as
//! [`super::placement`]): it only uses `core` plus the production
//! [`Capability`] type. The runtime scheduler remains the authority for
//! actual TCB and run-queue mutation.
//!
//! ## Validation order (deterministic precedence)
//!
//! 1. Entry-point shape (non-zero, canonical user range).
//! 2. Entry-point mapping (covered by a supplied executable window).
//! 3. Argument block (non-empty, within [`MAX_ARG_BLOCK`]).
//! 4. Initial capability set (non-empty, within [`MAX_INIT_CAPS`],
//!    every entry a non-null, right-bearing capability).
//! 5. Table capacity (a free process slot exists).
//!
//! A request carrying several faults reports the earliest check in this
//! order, so each fault class keeps its distinct [`SpawnError`].
//!
//! ## Error contract
//!
//! [`SpawnError`] is a NEW additive-only error type: it extends no existing
//! ABI enum and renumbers nothing. Each variant carries a `reason()` string
//! in the `spn-…` namespace (mirroring the `ManifestError::reason()` and
//! `HpetPrereqError::reason()` pattern).

#![forbid(unsafe_code)]
#![allow(dead_code)] // Full model is consumed by the isolated host harness.

use crate::cap::capability::{CapType, Capability};

/// Highest canonical user virtual address (mirrors
/// `crate::mm::user_range::USER_CANONICAL_TOP`; redeclared so this module
/// stays host-compilable without the `mm` subtree).
pub const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;

/// Start of the kernel direct map (mirrors
/// `crate::mm::address::DIRECT_MAP_OFFSET`; see above).
pub const DIRECT_MAP_OFFSET: u64 = 0xFFFF_8000_0000_0000;

/// Maximum argument-block length in bytes. A block of exactly this size is
/// admitted; one byte more is rejected.
pub const MAX_ARG_BLOCK: usize = 256;

/// Maximum number of capabilities in the initial capability set. A set of
/// exactly this size is admitted; one entry more is rejected.
pub const MAX_INIT_CAPS: usize = 8;

/// Maximum executable windows a single spawn request may describe.
pub const MAX_EXEC_WINDOWS: usize = 4;

/// Typed spawn-admission failure. Every fault class maps to exactly one
/// variant; no variant is shared between classes and none is generic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnError {
    /// Entry point is zero, non-canonical, or in the kernel half.
    InvalidEntryPoint,
    /// Entry point is well-formed but lies outside every supplied
    /// executable window.
    EntryPointUnmapped,
    /// Argument block is empty.
    EmptyArgBlock,
    /// Argument block exceeds [`MAX_ARG_BLOCK`] bytes.
    ArgBlockTooLarge,
    /// Initial capability set is empty.
    EmptyCapSet,
    /// Initial capability set exceeds [`MAX_INIT_CAPS`] entries.
    TooManyCaps,
    /// Initial capability set holds a null-typed or rightless capability.
    InvalidCap,
    /// Process table has no free slot.
    TableFull,
}

impl SpawnError {
    /// Short dash-separated diagnostic string in the `spn-…` namespace.
    pub const fn reason(self) -> &'static str {
        match self {
            Self::InvalidEntryPoint => "spn-invalid-entry",
            Self::EntryPointUnmapped => "spn-entry-unmapped",
            Self::EmptyArgBlock => "spn-empty-args",
            Self::ArgBlockTooLarge => "spn-args-too-large",
            Self::EmptyCapSet => "spn-empty-capset",
            Self::TooManyCaps => "spn-too-many-caps",
            Self::InvalidCap => "spn-invalid-cap",
            Self::TableFull => "spn-table-full",
        }
    }
}

/// One executable mapping of the about-to-spawn address space, described as
/// a half-open `[base, base + len)` window. Windows are supplied by the
/// caller (the loader records the executable segments it just mapped); this
/// module never touches page tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExecWindow {
    pub base: u64,
    pub len: u64,
}

impl ExecWindow {
    /// True when `entry` falls inside this window. Zero-length windows
    /// cover nothing; arithmetic overflow can never report a hit.
    pub const fn covers(self, entry: u64) -> bool {
        if self.len == 0 || entry < self.base {
            return false;
        }
        match self.base.checked_add(self.len) {
            Some(end) => entry < end,
            None => false,
        }
    }
}

/// Spawn-time inputs for one process-creation request.
pub struct SpawnRequest<'a> {
    /// Requested instruction pointer for the new process.
    pub entry: u64,
    /// Initial argument block bytes (must be non-empty).
    pub args: &'a [u8],
    /// Initial capability set (must be non-empty).
    pub caps: &'a [Capability],
    /// Executable windows of the new address space. At most
    /// [`MAX_EXEC_WINDOWS`] are consulted; extra windows are ignored so a
    /// caller can never widen admission by supplying more.
    pub exec_windows: &'a [ExecWindow],
}

/// Validate entry-point shape: non-zero and inside the canonical user half.
pub const fn entry_shape_valid(entry: u64) -> bool {
    entry != 0 && entry <= USER_CANONICAL_TOP && entry < DIRECT_MAP_OFFSET
}

/// Validate one initial capability: non-null type and non-empty rights.
pub const fn init_cap_valid(cap: &Capability) -> bool {
    cap.cap_type as u8 != CapType::Null as u8 && !cap.rights.is_empty()
}

/// Pure validation: checks every spawn-time input without mutating any
/// table state. Safe to call on a full table — capacity is checked by
/// [`SpawnTable::spawn`], never here.
pub fn validate_request(req: &SpawnRequest<'_>) -> Result<(), SpawnError> {
    if !entry_shape_valid(req.entry) {
        return Err(SpawnError::InvalidEntryPoint);
    }
    let mut mapped = false;
    let mut seen = 0usize;
    while seen < req.exec_windows.len() && seen < MAX_EXEC_WINDOWS {
        if req.exec_windows[seen].covers(req.entry) {
            mapped = true;
            break;
        }
        seen += 1;
    }
    if !mapped {
        return Err(SpawnError::EntryPointUnmapped);
    }
    if req.args.is_empty() {
        return Err(SpawnError::EmptyArgBlock);
    }
    if req.args.len() > MAX_ARG_BLOCK {
        return Err(SpawnError::ArgBlockTooLarge);
    }
    if req.caps.is_empty() {
        return Err(SpawnError::EmptyCapSet);
    }
    if req.caps.len() > MAX_INIT_CAPS {
        return Err(SpawnError::TooManyCaps);
    }
    for cap in req.caps {
        if !init_cap_valid(cap) {
            return Err(SpawnError::InvalidCap);
        }
    }
    Ok(())
}

/// Fixed-capacity process-slot ledger. `spawn` validates the whole request
/// first and only then claims a slot, so a rejected spawn can never leak a
/// slot or leave a half-built process: on `Err` the ledger is bit-identical
/// to before the call.
pub struct SpawnTable<const N: usize> {
    occupied: [bool; N],
    used: usize,
}

impl<const N: usize> SpawnTable<N> {
    /// Empty table with all `N` slots free.
    pub const fn new() -> Self {
        Self {
            occupied: [false; N],
            used: 0,
        }
    }

    /// Number of claimed slots.
    pub const fn used(&self) -> usize {
        self.used
    }

    /// Number of free slots.
    pub const fn free(&self) -> usize {
        N - self.used
    }

    /// True when no slot is free.
    pub const fn is_full(&self) -> bool {
        self.used >= N
    }

    /// Admit one process: validate the full request, then claim the lowest
    /// free slot and return its index. Validation errors take precedence
    /// over [`SpawnError::TableFull`]; a full table only reports `TableFull`
    /// for an otherwise-valid request.
    pub fn spawn(&mut self, req: &SpawnRequest<'_>) -> Result<usize, SpawnError> {
        validate_request(req)?;
        let mut slot = 0usize;
        while slot < N {
            if !self.occupied[slot] {
                self.occupied[slot] = true;
                self.used += 1;
                return Ok(slot);
            }
            slot += 1;
        }
        Err(SpawnError::TableFull)
    }

    /// Return a slot to the free pool. Returns `false` when `slot` is out
    /// of range or already free; never underflows the ledger.
    pub fn release(&mut self, slot: usize) -> bool {
        if slot >= N || !self.occupied[slot] {
            return false;
        }
        self.occupied[slot] = false;
        self.used -= 1;
        true
    }
}

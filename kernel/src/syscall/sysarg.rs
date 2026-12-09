//! Syscall argument-validation matrix (Lane 7 Wave-8 sec-fix).
//!
//! Pure, host-testable choke point for the three things every syscall entry
//! must validate before touching state: the user buffer window (`ptr` +
//! `len` against the caller's mapped windows), the zero-length contract,
//! and the capability slot (present, live, sufficiently rights-held).
//!
//! The kernel's page-table walk ([`crate::mm::usercopy::validate_user_window`])
//! and CSpace lookup ([`crate::cap::space::CapabilitySpace`]) remain the
//! production oracles; the validators here encode the exact same contract
//! over caller-supplied windows/slots so host tests can pin every fault
//! class without paging or scheduler state. Each fault class maps to one
//! distinct [`SysArgError`] variant; rejected calls must leave all state
//! untouched (fail closed — no partial copy, no rights granted, no
//! allocation retained).
//!
//! Dispatch keeps returning the generic `u64::MAX` for validation failures
//! (ABI freeze: no new `SYS_*` codes); distinctness lives at this enum
//! level and in the kernel log strings.

use crate::cap::capability::{CapRights, CapType, Capability};

/// Highest canonical user address (48-bit lower half).
/// Mirrors `crate::mm::user_range::USER_CANONICAL_TOP` and
/// `super::abi::USER_CANONICAL_TOP`; equality is pinned by const asserts
/// in `super` and by the host matrix tests.
pub const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;

/// One distinct error per syscall-argument fault class. Additive only:
/// existing variants are never renumbered or repurposed (this enum has no
/// ABI encoding; dispatch still reports generic `u64::MAX`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysArgError {
    /// `ptr + len` overflows `u64` (integer overflow in the range end).
    RangeOverflow,
    /// Non-empty range reaches outside canonical lower-half user space.
    NotUserRange,
    /// `ptr` itself is not covered by any mapped window (unmapped buffer).
    Unmapped,
    /// `ptr` is mapped but `[ptr, ptr + len)` extends past the mapped
    /// windows (length overflows the buffer mapping).
    BufferOverrun,
    /// Unknown slot index, empty slot, explicitly `Null` slot, or a slot
    /// whose capability was revoked/removed (dead slot).
    InvalidSlot,
    /// Slot holds a live capability that lacks a right the operation needs.
    InsufficientRights,
}

impl SysArgError {
    /// Canonical kernel log string for each variant. `InsufficientRights`
    /// keeps the historical `"capability rights check failed"` text so the
    /// `lookup_typed_cptr` path is byte-for-byte behavior-preserving.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RangeOverflow => "syscall argument range overflows address space",
            Self::NotUserRange => "syscall argument outside canonical user range",
            Self::Unmapped => "syscall argument buffer is not mapped",
            Self::BufferOverrun => "syscall argument length extends past the mapped window",
            Self::InvalidSlot => "invalid capability slot",
            Self::InsufficientRights => "capability rights check failed",
        }
    }
}

impl core::fmt::Display for SysArgError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One caller-mapped window: the `len` bytes `[base, base + len)`.
/// Zero-length windows never cover anything and are skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MappedWindow {
    pub base: u64,
    pub len: u64,
}

impl MappedWindow {
    pub const fn new(base: u64, len: u64) -> Self {
        Self { base, len }
    }
}

/// Validate `[ptr, ptr + len)` against `windows`.
///
/// Contract (mirrors `validate_user_bounds` + the page-table walk):
/// * `len == 0` always passes for any `ptr` (null included): a zero-length
///   transfer touches no memory, so there is nothing to map.
/// * otherwise `ptr + len - 1` must not overflow (`RangeOverflow`) and the
///   whole range must stay in canonical user space (`NotUserRange`);
/// * the range must be fully covered by the union of `windows`: uncovered
///   `ptr` is `Unmapped`, a covered `ptr` with an uncovered tail is
///   `BufferOverrun`. The exact-end boundary passes (`end == window end`
///   is covered); `end + 1` past the window fails.
pub fn validate_buffer(ptr: u64, len: usize, windows: &[MappedWindow]) -> Result<(), SysArgError> {
    if len == 0 {
        return Ok(());
    }
    let end = ptr
        .checked_add(len as u64 - 1)
        .ok_or(SysArgError::RangeOverflow)?;
    if ptr > USER_CANONICAL_TOP || end > USER_CANONICAL_TOP {
        return Err(SysArgError::NotUserRange);
    }

    // Walk the range window-by-window (byte-precise, union-aware): each step
    // jumps past the furthest window end covering the cursor, so the loop
    // runs at most `windows.len() + 1` iterations regardless of length.
    let mut cursor = ptr;
    loop {
        let mut advance_to: Option<u64> = None;
        for window in windows {
            if window.len == 0 {
                continue;
            }
            let Some(window_end) = window.base.checked_add(window.len - 1) else {
                continue;
            };
            if cursor >= window.base && cursor <= window_end {
                if end <= window_end {
                    return Ok(());
                }
                // `window_end < end <= u64::MAX`, so `window_end + 1` cannot
                // overflow here; the checked add is a structural guard.
                let next = window_end
                    .checked_add(1)
                    .ok_or(SysArgError::RangeOverflow)?;
                advance_to = Some(match advance_to {
                    Some(furthest) => furthest.max(next),
                    None => next,
                });
            }
        }
        match advance_to {
            // No window covers the cursor: the head of the range is unmapped
            // on the first step, otherwise the tail overran the mapping.
            None => {
                return Err(if cursor == ptr {
                    SysArgError::Unmapped
                } else {
                    SysArgError::BufferOverrun
                });
            }
            Some(next) => {
                cursor = next;
            }
        }
    }
}

/// Validate one capability slot for an operation needing `required` rights.
/// `None` (unknown/empty/revoked slot) and `Null`-typed capabilities are
/// both [`SysArgError::InvalidSlot`]; a live capability without `required`
/// is [`SysArgError::InsufficientRights`]. Pure: never mutates anything.
pub fn validate_cap_slot(
    slot: Option<&Capability>,
    required: CapRights,
) -> Result<(), SysArgError> {
    let cap = slot.ok_or(SysArgError::InvalidSlot)?;
    if cap.cap_type == CapType::Null {
        return Err(SysArgError::InvalidSlot);
    }
    if !cap.has_right(required) {
        return Err(SysArgError::InsufficientRights);
    }
    Ok(())
}

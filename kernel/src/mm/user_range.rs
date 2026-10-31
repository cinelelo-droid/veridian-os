//! Pure user-address range validation shared by usercopy entry points.

/// Highest canonical user virtual address in 48-bit x86_64 VA mode.
pub const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserRangeError {
    RangeOverflow,
    NotUserRange,
}

/// Validate a non-empty user range without touching page tables.
pub const fn validate_user_bounds(user_ptr: u64, len: usize) -> Result<(), UserRangeError> {
    if len == 0 {
        return Ok(());
    }
    let Some(end) = user_ptr.checked_add(len as u64 - 1) else {
        return Err(UserRangeError::RangeOverflow);
    };
    if user_ptr > USER_CANONICAL_TOP || end > USER_CANONICAL_TOP {
        return Err(UserRangeError::NotUserRange);
    }
    Ok(())
}

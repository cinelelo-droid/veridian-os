//! AMD-Vi multi-unit flush dispatch.
//!
//! The MMIO/completion protocol lives in `amd_vi`; this module owns the
//! multi-unit control flow so the host harness can prove that every required
//! AMD unit is visited. It is production code: `amd_vi::flush_domain` calls it.

use super::error::IommuError;

pub trait AmdFlushOps {
    /// Emit and await completion on one unit. Returning `Ok(())` means the
    /// backend observed its completion store, not merely that it wrote a tail.
    fn flush_unit(&mut self, unit_index: usize) -> Result<(), IommuError>;
}

/// Flush every supplied AMD unit.
///
/// A failure on one unit is recorded and the remaining units are still
/// visited; the first error is returned only after the full inventory has
/// been attempted. A returned `Ok` therefore means every unit observed its
/// own completion, never merely that the first unit did.
pub fn flush_amd_units<O: AmdFlushOps>(
    unit_indices: &[usize],
    ops: &mut O,
) -> Result<(), IommuError> {
    let mut first_error = None;
    for &unit_index in unit_indices {
        if let Err(error) = ops.flush_unit(unit_index) {
            if first_error.is_none() {
                first_error = Some(error);
            }
        }
    }
    match first_error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

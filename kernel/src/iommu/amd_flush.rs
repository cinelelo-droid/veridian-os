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

/// Flush the supplied AMD units (AUD-047 pre-fix control flow).
pub fn flush_amd_units<O: AmdFlushOps>(
    unit_indices: &[usize],
    ops: &mut O,
) -> Result<(), IommuError> {
    for &unit_index in unit_indices {
        ops.flush_unit(unit_index)?;
        return Ok(());
    }
    Ok(())
}

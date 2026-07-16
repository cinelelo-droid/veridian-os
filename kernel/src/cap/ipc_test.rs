//! R0.1B.3 IPC transaction fault injection.
//!
//! This module is absent from normal kernel builds.  A Ring 3 test arms one
//! one-shot point through a feature-gated control message; the next matching
//! transaction consumes it.  No production IPC state is retained here.

use core::sync::atomic::{AtomicU8, Ordering};

pub const ARM_LABEL: u64 = 0x5230_3142_335F_4152;

pub const BEFORE_VALIDATE: u8 = 1;
pub const AFTER_VALIDATE_FIRST: u8 = 2;
pub const AFTER_VALIDATE_SECOND: u8 = 3;
pub const AFTER_VALIDATE_THIRD: u8 = 4;
pub const BEFORE_CDT_PREPARE: u8 = 5;
pub const DURING_CDT_PREPARE: u8 = 6;
pub const BEFORE_COMMIT: u8 = 7;

static ARMED_POINT: AtomicU8 = AtomicU8::new(0);

pub fn arm(point: u8) -> Result<(), &'static str> {
    if !(BEFORE_VALIDATE..=BEFORE_COMMIT).contains(&point) {
        return Err("invalid R0.1B.3 IPC fault point");
    }
    ARMED_POINT.store(point, Ordering::Release);
    Ok(())
}

pub fn take(point: u8) -> bool {
    ARMED_POINT
        .compare_exchange(point, 0, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
}

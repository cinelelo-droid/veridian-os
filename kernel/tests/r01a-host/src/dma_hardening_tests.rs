//! AUD-047 reproduction: one successful AMD unit must not terminate the
//! flush before the rest of the required inventory has been visited.

use crate::iommu_contract::amd_flush::{flush_amd_units, AmdFlushOps};
use crate::iommu_contract::error::IommuError;

#[derive(Default)]
struct FakeAmd {
    calls: Vec<usize>,
    fail_at: Option<usize>,
}

impl AmdFlushOps for FakeAmd {
    fn flush_unit(&mut self, unit_index: usize) -> Result<(), IommuError> {
        self.calls.push(unit_index);
        if self.fail_at == Some(unit_index) {
            Err(IommuError::HardwareTimeout)
        } else {
            Ok(())
        }
    }
}

#[test]
fn aud047_flush_visits_every_amd_unit() {
    for unit_count in 1..=4usize {
        let units: Vec<usize> = (0..unit_count).collect();
        let mut ops = FakeAmd::default();
        let result = flush_amd_units(&units, &mut ops);
        assert_eq!(result, Ok(()), "all units succeed for count={unit_count}");
        assert_eq!(
            ops.calls, units,
            "every required AMD unit must be visited, count={unit_count}"
        );
    }
}

#[test]
fn aud047_partial_failure_is_never_reported_as_global_success() {
    let units = [0usize, 1, 2, 3];
    for fail_at in units {
        let mut ops = FakeAmd {
            calls: Vec::new(),
            fail_at: Some(fail_at),
        };
        let result = flush_amd_units(&units, &mut ops);
        assert_eq!(
            result,
            Err(IommuError::HardwareTimeout),
            "failure on unit {fail_at} must be visible"
        );
        assert_eq!(
            ops.calls, units,
            "a failure must not stop the remaining required units"
        );
    }
}

#[test]
fn aud047_duplicate_completion_is_not_treated_as_two_units() {
    // The dispatch layer must call each inventory entry once; delayed
    // completion is handled inside the backend's sequence check.
    let units = [0usize, 1, 1, 2];
    let mut ops = FakeAmd::default();
    let _ = flush_amd_units(&units, &mut ops);
    assert_eq!(ops.calls, units);
}

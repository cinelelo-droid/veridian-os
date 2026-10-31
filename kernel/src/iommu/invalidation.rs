//! Explicit multi-unit invalidation inventory and per-unit completion tracking.
//!
//! A flush is a set of *required targets*, not a loop that may stop early. The
//! caller builds the inventory for the domain/device, [`run_invalidation`]
//! visits every target, and the resulting [`FlushReport`] distinguishes a
//! command that was emitted from a completion that was observed. Aggregate
//! success requires every target to be `Confirmed`.
//!
//! Intel VT-d and AMD-Vi are deliberately separate: each backend adapts its
//! own completion protocol to `Confirmed`/`Timeout`/`ProtocolError`; this
//! module never assumes the protocols are equivalent.

use heapless::Vec;

use super::error::{IommuBackendKind, IommuError};

pub const MAX_INVALIDATION_TARGETS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidationTarget {
    /// Index into the manager's unit array (stable for the manager lifetime).
    pub unit_index: usize,
    pub backend: IommuBackendKind,
    pub segment: u16,
    pub register_base: u64,
}

/// One entry of the hardware discovery inventory, copied out before the
/// manager is mutably borrowed for MMIO.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitInventoryEntry {
    pub unit_index: usize,
    pub backend: IommuBackendKind,
    pub segment: u16,
    pub register_base: u64,
    pub translation_enabled: bool,
}

/// Build the exact set of units whose caches can hold translations for the
/// domain. A domain root belongs to exactly one backend (Intel or AMD), so all
/// enabled units of that backend are required; a global flush (`None`) covers
/// every enabled unit of both backends. Units with translation disabled cannot
/// cache a translation and are not targets.
pub fn build_inventory(
    units: &[UnitInventoryEntry],
    backend: Option<IommuBackendKind>,
) -> Result<Vec<InvalidationTarget, MAX_INVALIDATION_TARGETS>, IommuError> {
    let mut targets = Vec::new();
    for unit in units {
        if !unit.translation_enabled {
            continue;
        }
        if let Some(required) = backend {
            if unit.backend != required {
                continue;
            }
        }
        let target = InvalidationTarget {
            unit_index: unit.unit_index,
            backend: unit.backend,
            segment: unit.segment,
            register_base: unit.register_base,
        };
        if targets.contains(&target) {
            continue;
        }
        targets.push(target).map_err(|_| IommuError::CapacityFull)?;
    }
    Ok(targets)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlushUnitOutcome {
    /// The backend observed its own completion condition for this unit.
    Confirmed,
    /// The command may have been emitted, but completion was not observed.
    Timeout,
    /// The backend rejected/returned an invalid completion or protocol state.
    ProtocolError,
    /// The unit/register window is unavailable.
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitFlushResult {
    pub target: InvalidationTarget,
    pub outcome: FlushUnitOutcome,
    pub error: Option<IommuError>,
}

#[derive(Debug)]
pub struct FlushReport {
    results: [Option<UnitFlushResult>; MAX_INVALIDATION_TARGETS],
    target_count: usize,
    confirmed: usize,
    timeouts: usize,
    protocol_errors: usize,
    unavailable: usize,
}

impl FlushReport {
    pub const fn empty() -> Self {
        Self {
            results: [None; MAX_INVALIDATION_TARGETS],
            target_count: 0,
            confirmed: 0,
            timeouts: 0,
            protocol_errors: 0,
            unavailable: 0,
        }
    }

    pub fn targets(&self) -> usize {
        self.target_count
    }

    pub fn confirmed_units(&self) -> usize {
        self.confirmed
    }

    pub fn failed_units(&self) -> usize {
        self.target_count - self.confirmed
    }

    pub fn timeouts(&self) -> usize {
        self.timeouts
    }

    pub fn protocol_errors(&self) -> usize {
        self.protocol_errors
    }

    pub fn unavailable_units(&self) -> usize {
        self.unavailable
    }

    pub fn is_complete(&self) -> bool {
        self.target_count > 0 && self.confirmed == self.target_count
    }

    pub fn result(&self, index: usize) -> Option<UnitFlushResult> {
        self.results.get(index).copied().flatten()
    }

    /// Aggregate failure category. A partial flush is never `Ok`.
    pub fn error(&self) -> Option<IommuError> {
        if self.target_count == 0 {
            return Some(IommuError::InvalidationTargetMissing);
        }
        if self.confirmed == self.target_count {
            return None;
        }
        if self.protocol_errors > 0 {
            return Some(IommuError::InvalidationProtocolError);
        }
        if self.unavailable > 0 {
            return Some(IommuError::DeviceUnavailable);
        }
        if self.timeouts == self.target_count {
            // Every required unit failed to complete: this is a timeout, not
            // a partial success.
            return Some(IommuError::InvalidationTimeout);
        }
        Some(IommuError::InvalidationIncomplete)
    }

    fn record(&mut self, result: UnitFlushResult) {
        let slot = self.target_count;
        if slot < MAX_INVALIDATION_TARGETS {
            self.results[slot] = Some(result);
            self.target_count += 1;
            match result.outcome {
                FlushUnitOutcome::Confirmed => self.confirmed += 1,
                FlushUnitOutcome::Timeout => self.timeouts += 1,
                FlushUnitOutcome::ProtocolError => self.protocol_errors += 1,
                FlushUnitOutcome::Unavailable => self.unavailable += 1,
            }
        }
    }
}

fn classify(error: IommuError) -> FlushUnitOutcome {
    match error {
        IommuError::HardwareTimeout => FlushUnitOutcome::Timeout,
        IommuError::DeviceUnavailable | IommuError::UnsupportedIommu => {
            FlushUnitOutcome::Unavailable
        }
        _ => FlushUnitOutcome::ProtocolError,
    }
}

/// Visit every target, even after a failure. The closure is the hardware
/// boundary: it emits the protocol-specific invalidation and returns only
/// after observing that protocol's completion.
pub fn run_invalidation<F>(targets: &[InvalidationTarget], mut flush: F) -> FlushReport
where
    F: FnMut(&InvalidationTarget) -> Result<(), IommuError>,
{
    let mut report = FlushReport::empty();
    for target in targets {
        let result = match flush(target) {
            Ok(()) => UnitFlushResult {
                target: *target,
                outcome: FlushUnitOutcome::Confirmed,
                error: None,
            },
            Err(error) => UnitFlushResult {
                target: *target,
                outcome: classify(error),
                error: Some(error),
            },
        };
        report.record(result);
    }
    report
}

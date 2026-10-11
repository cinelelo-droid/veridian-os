//! Broker error type (sandbox lib.rs:15-22, verbatim).

#[derive(Debug, PartialEq, Eq)]
pub enum BrokerError {
    UnknownDevice,
    DeviceAlreadyProvisioned,
    NoIommuScope,
    InvalidStateTransition,
    DriverActivationFailed,
    DriverInstantiationFailed,
    MemoryDomainExhausted,
    DeviceCapacityExceeded,
    /// S6 (INV-SYM): malformed MMIO range — unaligned base, zero or
    /// non-page-multiple length, overflow, or beyond the physical space.
    InvalidMmioRange,
    /// S6 (INV-SYM): MMIO range overlaps a grant already issued to another
    /// brokered device — two devices must never hold overlapping MMIO.
    MmioRangeConflict,
    /// S6 (INV-SYM) / F-PLT-1: the requested MMIO range is not covered by
    /// any `mmio_windows()` window the manifest declares for the device --
    /// the MMIO counterpart of `IrqNotDeclared`.
    MmioNotDeclared,
    /// S6 (INV-SYM): requested IRQ source does not match the device's
    /// declared interrupt source in the platform manifest.
    IrqNotDeclared,
    /// S6 (INV-SYM): the session already carries this resource kind.
    ResourceAlreadyDelivered,
    ResourceGrantMismatch,
}

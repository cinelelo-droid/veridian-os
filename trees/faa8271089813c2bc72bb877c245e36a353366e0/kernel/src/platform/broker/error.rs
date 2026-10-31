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
    /// S6 (INV-SYM): MMIO range overlaps a grant already issued to a
    /// brokered device — two grants must never hold overlapping MMIO,
    /// including two grants owned by the SAME device (lane-08 multi-BAR).
    MmioRangeConflict,
    /// S6 (INV-SYM): requested IRQ source does not match the device's
    /// declared interrupt source in the platform manifest.
    IrqNotDeclared,
    /// S6 (INV-SYM): the session already carries this resource kind — or,
    /// for MMIO, the per-device grant bound
    /// (`resource::MAX_MMIO_GRANTS_PER_DEVICE`) is reached.
    ResourceAlreadyDelivered,
    ResourceGrantMismatch,
}

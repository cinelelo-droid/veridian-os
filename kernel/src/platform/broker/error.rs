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
}

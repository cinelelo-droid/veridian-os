//! Device lifecycle states and typestate markers
//! (sandbox lib.rs:25-33 and 103-114, verbatim).

#[derive(Debug, PartialEq, Eq, Clone, Copy, Default)]
pub enum DeviceLifecycle {
    #[default]
    Unprovisioned,
    Provisioned,
    Bound,
    Active,
    Failed,
    Revoked,
}

// Typestates
#[derive(Debug)]
pub struct UnprovisionedState;
#[derive(Debug)]
pub struct ProvisionedState;
#[derive(Debug)]
pub struct BoundState;
#[derive(Debug)]
pub struct ActiveState;
#[derive(Debug)]
pub struct FailedState;
#[derive(Debug)]
pub struct RevokedState;

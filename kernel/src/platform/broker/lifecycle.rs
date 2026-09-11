//! Device lifecycle states and typestate markers
//! (sandbox lib.rs:25-33 and 103-114, verbatim).
//!
//! Ratified transition set (F-11, Phase 19.17):
//! ```text
//!   Unprovisioned → Provisioned → Bound → Active → Revoked | Failed
//!   Revoked    → Provisioned   (deliberate re-provisioning of a revoked
//!                               device — the session generation bumps,
//!                               so every token minted under the old
//!                               cycle is stale)
//!   Provisioned → Unprovisioned (bind/instantiate abort path —
//!                               `release_provisioned`, not `revoke_device`)
//!   Failed     → (none — terminal; `revoke_device` refuses it, and no
//!                 other path exits it. A `Failed` device requires
//!                 hardware-level reset before it may re-enter
//!                 `Unprovisioned`, which no current caller performs)
//! ```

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

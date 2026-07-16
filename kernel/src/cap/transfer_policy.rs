//! Pure capability-transfer admission checks shared with CSpace operations.

use super::capability::{CapRights, CapType, Capability};

/// Whether a capability authorizes insertion into its referenced CNode.
#[inline]
pub fn destination_cnode_allows_insert(cap: &Capability) -> bool {
    cap.cap_type == CapType::CNode && cap.has_right(CapRights::WRITE)
}

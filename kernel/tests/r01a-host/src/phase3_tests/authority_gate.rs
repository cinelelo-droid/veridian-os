//! Phase 3 — authority-enforced IOMMU boundary (Objective 5).
//!
//! The production `DmaDomain` (kernel/src/iommu/domain.rs, included by
//! #[path]) carries an optional broker-issued `DmaDomainAuthority`. Mapping is
//! gated on that authority: without a bound authority, or on a range/permission
//! the authority rejects, the boundary fails closed — deterministically, before
//! any hardware side effect.

use crate::iommu_domain::{
    AuthorityRejection, DmaDomain, DmaDomainId, DmaDomainState, MAX_AUTHORITY_RANGES,
};
use crate::platform::broker::{
    DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
    DmaBufferKind, DmaDomainAuthority, DmaDomainGeneration, DmaDomainId as BrokerDomainId,
    DmaDomainToken, DmaPermissions, MemoryDomainId,
};

const READ: DmaPermissions = DmaPermissions::DEVICE_READ;
const WRITE: DmaPermissions = DmaPermissions::DEVICE_WRITE;

fn token_pair() -> (DmaDomainToken, DeviceAttachmentToken) {
    let id = BrokerDomainId::new(1).expect("nonzero domain id");
    let generation = DmaDomainGeneration::initial();
    let domain = DmaDomainToken::new(id, generation);
    let attachment = DeviceAttachmentToken::new(
        DeviceAttachmentId::new(7).expect("nonzero attach id"),
        DeviceAttachmentGeneration::initial(),
        DeviceAttachmentGeneration::initial(),
        domain,
        DeviceIdentity::new(1, 2).expect("nonzero device identity"),
    );
    (domain, attachment)
}

/// Build a `GuestCandidate` domain bound to an authority with one range.
fn bound_domain(
    iova: u64,
    len: u64,
    permissions: DmaPermissions,
    kind: DmaBufferKind,
) -> DmaDomain {
    let (domain_token, attachment) = token_pair();
    let mut authority = DmaDomainAuthority::<MAX_AUTHORITY_RANGES>::new_for_test(
        MemoryDomainId::allocate().expect("memory domain id"),
        domain_token,
        attachment,
    )
    .expect("matching domain/attachment binds");
    authority.add_range(iova, len, permissions, kind).expect("range");
    let mut domain = DmaDomain::new(DmaDomainId(1), DmaDomainState::GuestCandidate, None);
    domain.bind_authority(authority);
    domain
}

#[test]
fn authorize_mapping_not_bound_rejected() {
    let domain = DmaDomain::new(DmaDomainId(1), DmaDomainState::GuestCandidate, None);
    assert_eq!(
        domain.authorize_mapping(0x1000, 0x1000, READ),
        Err(AuthorityRejection::NotBound)
    );
}

#[test]
fn authorize_mapping_bound_and_authorized() {
    let domain = bound_domain(0x1000, 0x2000, READ, DmaBufferKind::Pinned);
    assert_eq!(domain.authorize_mapping(0x1000, 0x1000, READ), Ok(DmaBufferKind::Pinned));
}

#[test]
fn authorize_mapping_range_not_authorized() {
    let domain = bound_domain(0x1000, 0x1000, READ, DmaBufferKind::Pinned);
    assert_eq!(
        domain.authorize_mapping(0x3000, 0x1000, READ),
        Err(AuthorityRejection::Rejected(crate::platform::broker::IntegrationError::RangeNotAuthorized))
    );
}

#[test]
fn authorize_mapping_permission_denied() {
    let domain = bound_domain(0x1000, 0x2000, READ, DmaBufferKind::Pinned);
    assert_eq!(
        domain.authorize_mapping(0x1000, 0x1000, WRITE),
        Err(AuthorityRejection::Rejected(crate::platform::broker::IntegrationError::PermissionDenied))
    );
}

#[test]
fn authorize_mapping_overflow_rejected() {
    let domain = bound_domain(0x1000, 0x2000, READ, DmaBufferKind::Pinned);
    assert_eq!(
        domain.authorize_mapping(u64::MAX - 0xFFF, 0x2000, READ),
        Err(AuthorityRejection::Rejected(crate::platform::broker::IntegrationError::RangeOverflow))
    );
}

#[test]
fn authorize_mapping_empty_rejected() {
    let domain = bound_domain(0x1000, 0x2000, READ, DmaBufferKind::Pinned);
    assert_eq!(
        domain.authorize_mapping(0x1000, 0, READ),
        Err(AuthorityRejection::Rejected(crate::platform::broker::IntegrationError::EmptyDescriptor))
    );
}

#[test]
fn gate_is_deterministic() {
    let a = bound_domain(0x1000, 0x2000, READ, DmaBufferKind::Pinned);
    let b = bound_domain(0x1000, 0x2000, READ, DmaBufferKind::Pinned);
    for (iova, len, perms) in [
        (0x1000u64, 0x1000u64, READ),
        (0x2000, 0x1000, READ),
        (0x3000, 0x1000, READ),
        (0x1000, 0x1000, WRITE),
    ] {
        assert_eq!(a.authorize_mapping(iova, len, perms), b.authorize_mapping(iova, len, perms));
    }
}

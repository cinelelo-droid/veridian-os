//! Phase 3 — DMA-domain authority semantics (ported from the sealed
//! `veridian-virtio-dma-integration` `DmaDomainAuthority`).
//!
//! These run the PRODUCTION `platform/broker/authority.rs` (included by
//! #[path]); every rejection is a typed `IntegrationError`, never a panic.

use crate::platform::broker::{
    DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
    DmaBufferKind, DmaDomainAuthority, DmaDomainGeneration, DmaDomainId, DmaDomainToken,
    DmaPermissions, IntegrationError, MemoryDomainId,
};

const READ: DmaPermissions = DmaPermissions::DEVICE_READ;
const WRITE: DmaPermissions = DmaPermissions::DEVICE_WRITE;
const READ_WRITE: DmaPermissions = DmaPermissions {
    read: true,
    write: true,
};

fn token_pair(domain_id: u64, attachment_domain_id: u64) -> (DmaDomainToken, DeviceAttachmentToken) {
    let id = DmaDomainId::new(domain_id).expect("nonzero domain id");
    let generation = DmaDomainGeneration::initial();
    let domain = DmaDomainToken::new(id, generation);
    let attach_id = DeviceAttachmentId::new(7).expect("nonzero attach id");
    let attach_gen = DeviceAttachmentGeneration::initial();
    let device = DeviceIdentity::new(1, 2).expect("nonzero device identity");
    let attach_domain =
        DmaDomainToken::new(DmaDomainId::new(attachment_domain_id).expect("nonzero"), generation);
    let attachment = DeviceAttachmentToken::new(attach_id, attach_gen, attach_domain, device);
    (domain, attachment)
}

fn authority<const N: usize>() -> DmaDomainAuthority<N> {
    let (domain, attachment) = token_pair(1, 1);
    DmaDomainAuthority::new_for_test(
        MemoryDomainId::allocate().expect("memory domain id"),
        domain,
        attachment,
    )
    .expect("matching domain/attachment binds")
}

// ---------------------------------------------------------------------------
// Binding
// ---------------------------------------------------------------------------

#[test]
fn binding_domain_mismatch_rejected() {
    let (domain, attachment) = token_pair(1, 2);
    let result = DmaDomainAuthority::<4>::new_for_test(
        MemoryDomainId::allocate().expect("memory domain id"),
        domain,
        attachment,
    );
    assert_eq!(result, Err(IntegrationError::AuthorityDomainMismatch));
}

#[test]
fn binding_matching_domain_accepted() {
    let (domain, attachment) = token_pair(1, 1);
    let result = DmaDomainAuthority::<4>::new_for_test(
        MemoryDomainId::allocate().expect("memory domain id"),
        domain,
        attachment,
    );
    assert!(result.is_ok());
}

// ---------------------------------------------------------------------------
// add_range
// ---------------------------------------------------------------------------

#[test]
fn add_range_empty_rejected() {
    let mut auth = authority::<4>();
    assert_eq!(
        auth.add_range(0x1000, 0, READ, DmaBufferKind::Pinned),
        Err(IntegrationError::EmptyDescriptor)
    );
}

#[test]
fn add_range_prohibited_rejected() {
    let mut auth = authority::<4>();
    assert_eq!(
        auth.add_range(0x1000, 0x1000, DmaPermissions::PROHIBITED, DmaBufferKind::Pinned),
        Err(IntegrationError::PermissionDenied)
    );
}

#[test]
fn add_range_overflow_rejected() {
    let mut auth = authority::<4>();
    assert_eq!(
        auth.add_range(u64::MAX - 0xFFF, 0x2000, READ, DmaBufferKind::Pinned),
        Err(IntegrationError::RangeOverflow)
    );
}

#[test]
fn add_range_overlap_rejected() {
    let mut auth = authority::<4>();
    auth.add_range(0x1000, 0x2000, READ, DmaBufferKind::Pinned)
        .expect("first range");
    assert_eq!(
        auth.add_range(0x2000, 0x1000, READ, DmaBufferKind::Pinned),
        Err(IntegrationError::AuthorityRangeOverlap)
    );
}

#[test]
fn add_range_adjacent_is_not_overlap() {
    let mut auth = authority::<4>();
    auth.add_range(0x1000, 0x1000, READ, DmaBufferKind::Pinned)
        .expect("first range");
    // [0x2000, 0x3000) is adjacent to [0x1000, 0x2000): allowed.
    assert!(auth
        .add_range(0x2000, 0x1000, READ, DmaBufferKind::Bounce)
        .is_ok());
}

#[test]
fn add_range_capacity_exhausted() {
    let mut auth = authority::<4>();
    for i in 0..4u64 {
        auth.add_range(i * 0x1000, 0x1000, READ, DmaBufferKind::Pinned)
            .expect("fill range table");
    }
    assert_eq!(
        auth.add_range(0x4000, 0x1000, READ, DmaBufferKind::Pinned),
        Err(IntegrationError::RangeCapacityExhausted)
    );
}

// ---------------------------------------------------------------------------
// authorize
// ---------------------------------------------------------------------------

#[test]
fn authorize_pinned_returns_kind() {
    let mut auth = authority::<4>();
    auth.add_range(0x1000, 0x2000, READ_WRITE, DmaBufferKind::Pinned)
        .expect("range");
    assert_eq!(auth.authorize(0x1000, 0x1000, READ), Ok(DmaBufferKind::Pinned));
    assert_eq!(
        auth.authorize(0x2000, 0x1000, WRITE),
        Ok(DmaBufferKind::Pinned)
    );
}

#[test]
fn authorize_bounce_returns_kind() {
    let mut auth = authority::<4>();
    auth.add_range(0x1000, 0x2000, READ, DmaBufferKind::Bounce)
        .expect("range");
    assert_eq!(auth.authorize(0x1000, 0x1000, READ), Ok(DmaBufferKind::Bounce));
}

#[test]
fn authorize_range_not_authorized() {
    let mut auth = authority::<4>();
    auth.add_range(0x1000, 0x1000, READ, DmaBufferKind::Pinned)
        .expect("range");
    assert_eq!(
        auth.authorize(0x3000, 0x1000, READ),
        Err(IntegrationError::RangeNotAuthorized)
    );
}

#[test]
fn authorize_permission_denied() {
    let mut auth = authority::<4>();
    auth.add_range(0x1000, 0x2000, READ, DmaBufferKind::Pinned)
        .expect("range");
    // Contained but the range is read-only: a write request is denied.
    assert_eq!(
        auth.authorize(0x1000, 0x1000, WRITE),
        Err(IntegrationError::PermissionDenied)
    );
}

/// AUD-050 reproduction: a request carrying no access bits is not a request
/// for "whatever the range allows". It must be rejected before any caller can
/// treat the returned backing kind as authority to program a translation.
#[test]
fn authorize_prohibited_permissions_rejected() {
    let mut auth = authority::<4>();
    auth.add_range(0x1000, 0x2000, READ_WRITE, DmaBufferKind::Pinned)
        .expect("range");
    assert_eq!(
        auth.authorize(0x1000, 0x1000, DmaPermissions::PROHIBITED),
        Err(IntegrationError::PermissionDenied)
    );
}

#[test]
fn authorize_empty_rejected() {
    let mut auth = authority::<4>();
    auth.add_range(0x1000, 0x2000, READ, DmaBufferKind::Pinned)
        .expect("range");
    assert_eq!(
        auth.authorize(0x1000, 0, READ),
        Err(IntegrationError::EmptyDescriptor)
    );
}

#[test]
fn authorize_overflow_rejected() {
    let mut auth = authority::<4>();
    auth.add_range(0x1000, 0x2000, READ, DmaBufferKind::Pinned)
        .expect("range");
    assert_eq!(
        auth.authorize(u64::MAX - 0xFFF, 0x2000, READ),
        Err(IntegrationError::RangeOverflow)
    );
}

// ---------------------------------------------------------------------------
// DmaPermissions
// ---------------------------------------------------------------------------

#[test]
fn permissions_contains_matrix() {
    assert!(READ_WRITE.contains(READ));
    assert!(READ_WRITE.contains(WRITE));
    assert!(READ.contains(READ));
    assert!(!READ.contains(WRITE));
    assert!(!DmaPermissions::PROHIBITED.contains(READ));
    assert!(READ.contains(DmaPermissions::PROHIBITED));
    assert!(DmaPermissions::PROHIBITED.is_empty());
    assert!(!READ.is_empty());
    assert!(!WRITE.is_empty());
}

#[test]
fn authorize_zero_permission_never_returns_a_mapping_kind() {
    let mut auth = authority::<4>();
    auth.add_range(0x1000, 0x1000, READ, DmaBufferKind::Pinned)
        .expect("range");
    assert_eq!(
        auth.authorize(0x1000, 0x1000, DmaPermissions::PROHIBITED),
        Err(IntegrationError::PermissionDenied)
    );
    // The immutable gate must not have mutated the approved range table.
    assert_eq!(auth.range_count(), 1);
    assert_eq!(auth.authorize(0x1000, 0x1000, READ), Ok(DmaBufferKind::Pinned));
}

#[test]
fn authority_exposes_exact_provisioning_identity() {
    let (domain, attachment) = token_pair(1, 1);
    let memory = MemoryDomainId::allocate().expect("memory domain id");
    let mut auth = DmaDomainAuthority::<4>::new_for_test(memory, domain, attachment)
        .expect("matching domain/attachment binds");
    assert_eq!(auth.memory_domain(), memory);
    assert_eq!(auth.domain_token(), domain);
    assert_eq!(auth.attachment_token(), attachment);
    assert_eq!(auth.device_location(), None);
    assert_eq!(auth.range_count(), 0);

    let location = crate::platform::broker::authority::DmaDeviceLocation::new(0, 0, 4, 0);
    auth.bind_device_location(location)
        .expect("first device binding");
    assert_eq!(auth.device_location(), Some(location));
    assert_eq!(
        auth.bind_device_location(location),
        Err(IntegrationError::AuthorityDomainMismatch),
        "a provisioned authority cannot be re-pointed at another device"
    );
}

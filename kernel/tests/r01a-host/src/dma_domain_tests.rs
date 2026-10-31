//! Domain lifecycle, ownership and generation tests over the production
//! `iommu::domain` module.

use crate::iommu_contract::domain::{
    AuthorityRejection, DmaDomain, DmaDomainId, DmaDomainState, DmaMapping, DmaPerms,
    DomainIdAllocator, DomainLifecycle, Hpa, Iova, MAX_AUTHORITY_RANGES,
};
use crate::iommu_contract::error::IommuError;
use crate::platform::broker::authority::{
    DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
    DmaBufferKind, DmaDeviceLocation, DmaDomainAuthority, DmaDomainGeneration, DmaDomainToken,
    DmaPermissions, MemoryDomainId,
};

const PAGE: u64 = 0x1000;
const IOVA: u64 = 0x1000_0000;
const HPA: u64 = 0x4000_0000;
const RW: DmaPerms = DmaPerms {
    read: true,
    write: true,
};

fn token_pair() -> (DmaDomainToken, DeviceAttachmentToken) {
    let id = crate::platform::broker::authority::DmaDomainId::new(1).expect("domain id");
    let generation = DmaDomainGeneration::initial();
    let domain = DmaDomainToken::new(id, generation);
    let attachment = DeviceAttachmentToken::new(
        DeviceAttachmentId::new(7).expect("attachment id"),
        DeviceAttachmentGeneration::initial(),
        domain,
        DeviceIdentity::new(1, 2).expect("device identity"),
    );
    (domain, attachment)
}

fn authority_with_range(
    location: Option<DmaDeviceLocation>,
) -> DmaDomainAuthority<MAX_AUTHORITY_RANGES> {
    let (domain, attachment) = token_pair();
    let mut authority = DmaDomainAuthority::<MAX_AUTHORITY_RANGES>::new_for_test(
        MemoryDomainId::allocate().expect("memory domain"),
        domain,
        attachment,
    )
    .expect("bind");
    if let Some(location) = location {
        authority.bind_device_location(location).expect("location");
    }
    authority
        .add_range(
            IOVA,
            0x10_0000,
            DmaPermissions {
                read: true,
                write: true,
            },
            DmaBufferKind::Pinned,
        )
        .expect("range");
    authority
}

fn configured_domain(location: Option<DmaDeviceLocation>) -> DmaDomain {
    let mut domain = DmaDomain::new(DmaDomainId(1), DmaDomainState::GuestCandidate, None);
    domain
        .bind_authority(authority_with_range(location))
        .expect("bind authority");
    domain
}

#[test]
fn authority_binds_once_and_revoke_is_the_map_linearization_point() {
    let mut domain = configured_domain(None);
    assert_eq!(domain.lifecycle, DomainLifecycle::Configured);
    assert_eq!(
        domain.bind_authority(authority_with_range(None)),
        Err(IommuError::PermissionDenied),
        "a second grant must not replace the first"
    );
    let perms = DmaPermissions {
        read: true,
        write: true,
    };
    assert_eq!(
        domain.authorize_mapping(IOVA, PAGE, perms),
        Ok(DmaBufferKind::Pinned)
    );
    assert!(domain.begin_revoke().expect("revoke"));
    assert_eq!(domain.lifecycle, DomainLifecycle::Revoked);
    assert_eq!(
        domain.authorize_mapping(IOVA, PAGE, perms),
        Err(AuthorityRejection::Lifecycle(DomainLifecycle::Revoked))
    );
    assert_eq!(
        domain.preflight_mapping(DmaMapping {
            iova: Iova(IOVA),
            hpa: Hpa(HPA),
            len: PAGE,
            perms: RW,
        }),
        Err(IommuError::DomainRevoked)
    );
}

#[test]
fn mapping_preflight_rejects_overlap_alias_and_capacity_without_mutation() {
    let mut domain = configured_domain(None);
    domain
        .record_mapping(DmaMapping {
            iova: Iova(IOVA),
            hpa: Hpa(HPA),
            len: PAGE,
            perms: RW,
        })
        .expect("first mapping");
    assert_eq!(domain.lifecycle, DomainLifecycle::Active);
    let before = domain.mappings.len();

    assert_eq!(
        domain.preflight_mapping(DmaMapping {
            iova: Iova(IOVA + 0x800),
            hpa: Hpa(HPA + 0x10_0000),
            len: PAGE,
            perms: RW,
        }),
        Err(IommuError::MappingOverlap)
    );
    assert_eq!(
        domain.preflight_mapping(DmaMapping {
            iova: Iova(IOVA + 0x20_0000),
            hpa: Hpa(HPA + 0x800),
            len: PAGE,
            perms: RW,
        }),
        Err(IommuError::HpaAlias)
    );

    for i in 1..4u64 {
        domain
            .record_mapping(DmaMapping {
                iova: Iova(IOVA + i * 0x10_0000),
                hpa: Hpa(HPA + i * 0x10_0000),
                len: PAGE,
                perms: RW,
            })
            .expect("mapping slot");
    }
    assert_eq!(domain.mappings.len(), 4);
    assert_eq!(
        domain.preflight_mapping(DmaMapping {
            iova: Iova(0x9000_0000),
            hpa: Hpa(0x9000_0000),
            len: PAGE,
            perms: RW,
        }),
        Err(IommuError::CapacityFull)
    );
    assert_eq!(domain.mappings.len(), before + 3);
}

#[test]
fn attachment_requires_the_broker_bound_device_location() {
    let location = DmaDeviceLocation::new(0, 0, 4, 0);
    let other = crate::pci::device::Bdf {
        segment: 0,
        bus: 0,
        device: 5,
        function: 0,
    };
    let right = crate::pci::device::Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    };

    let mut unbound = configured_domain(None);
    assert_eq!(
        unbound.attach_device(right),
        Err(IommuError::DeviceNotAttached)
    );

    let mut domain = configured_domain(Some(location));
    assert_eq!(
        domain.attach_device(other),
        Err(IommuError::DeviceOwnershipMismatch)
    );
    domain.attach_device(right).expect("matching device");
    assert_eq!(domain.attached_device, Some(right));
    domain.attach_device(right).expect("idempotent attach");
    assert_eq!(
        domain.attach_device(other),
        Err(IommuError::DeviceOwnershipMismatch)
    );
}

#[test]
fn domain_handle_generation_rejects_stale_references_after_reuse() {
    let mut allocator = DomainIdAllocator::new();
    let first = allocator.allocate(None).expect("first");
    let second = allocator.allocate(None).expect("second");
    let reused = allocator.allocate(Some(first.id())).expect("reuse");
    assert_eq!(reused.id(), first.id());
    assert_ne!(first.generation(), reused.generation());
    assert_ne!(second.id(), first.id());

    let first_domain = DmaDomain::new(first.id(), DmaDomainState::GuestCandidate, None);
    let reused_domain = DmaDomain::with_generation(
        reused.id(),
        reused.generation(),
        DmaDomainState::GuestCandidate,
        None,
        None,
    );
    assert!(first.matches(&first_domain));
    assert!(!first.matches(&reused_domain));
    assert!(reused.matches(&reused_domain));
    assert!(!second.matches(&reused_domain));
}

#[test]
fn lifecycle_supports_pending_invalidation_and_quarantine_transitions() {
    let mut domain = configured_domain(None);
    domain
        .record_mapping(DmaMapping {
            iova: Iova(IOVA),
            hpa: Hpa(HPA),
            len: PAGE,
            perms: RW,
        })
        .expect("map");
    assert!(!domain.can_destroy(), "live mapping blocks destruction");
    assert!(domain.begin_revoke().expect("begin"));
    domain.mark_invalidation_pending();
    assert_eq!(domain.lifecycle, DomainLifecycle::InvalidationPending);
    domain.mark_quarantined();
    assert_eq!(domain.lifecycle, DomainLifecycle::Quarantined);
    assert!(
        domain.begin_revoke().is_err(),
        "quarantine is terminal for normal revoke"
    );

    let mut other = configured_domain(None);
    other.begin_revoke().expect("begin");
    other.mark_invalidation_pending();
    other.mark_destroyed();
    assert_eq!(other.lifecycle, DomainLifecycle::Destroyed);
    assert!(other.can_destroy());
}

#[test]
fn zero_permissions_are_rejected_by_the_domain_gate() {
    let domain = configured_domain(None);
    assert_eq!(
        domain.authorize_mapping(
            IOVA,
            PAGE,
            DmaPermissions {
                read: false,
                write: false,
            }
        ),
        Err(AuthorityRejection::InvalidPermissions)
    );
}

#[test]
fn concurrent_revoke_and_mapping_preflight_share_one_lifecycle_state() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Barrier, Mutex};

    let domain = Arc::new(Mutex::new(configured_domain(None)));
    let revoked = Arc::new(AtomicBool::new(false));
    let violations = Arc::new(AtomicUsize::new(0));
    let barrier = Arc::new(Barrier::new(5));
    let mut workers = Vec::new();
    for _ in 0..4 {
        let domain = Arc::clone(&domain);
        let revoked = Arc::clone(&revoked);
        let violations = Arc::clone(&violations);
        let barrier = Arc::clone(&barrier);
        workers.push(std::thread::spawn(move || {
            barrier.wait();
            for i in 0..100u64 {
                let guard = domain.lock().expect("domain");
                let accepted = guard
                    .preflight_mapping(DmaMapping {
                        iova: Iova(IOVA + i * 0x10_0000),
                        hpa: Hpa(HPA + i * 0x10_0000),
                        len: PAGE,
                        perms: RW,
                    })
                    .is_ok();
                if accepted && revoked.load(Ordering::Acquire) {
                    violations.fetch_add(1, Ordering::Relaxed);
                }
            }
        }));
    }
    barrier.wait();
    {
        let mut guard = domain.lock().expect("domain");
        guard.begin_revoke().expect("revoke");
        revoked.store(true, Ordering::Release);
    }
    for worker in workers {
        worker.join().expect("worker");
    }
    assert_eq!(
        violations.load(Ordering::Relaxed),
        0,
        "no mapping may be accepted after the revocation linearization point"
    );
    assert_eq!(
        domain.lock().expect("domain").lifecycle,
        DomainLifecycle::Revoked
    );
}

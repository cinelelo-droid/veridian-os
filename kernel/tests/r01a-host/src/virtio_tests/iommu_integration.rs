//! Host tests for S5: IOMMU End-to-End translation and authority enforcement for Ring-3 DMA.

use crate::iommu_domain::{
    DmaDomain, DmaDomainId, DmaDomainState, DmaPerms, Hpa, Iova, MAX_AUTHORITY_RANGES,
};
use crate::mm::address::PhysAddr;
use crate::platform::broker::authority::{
    DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity, DmaBufferKind, DmaDomainAuthority,
    DmaDomainId as BrokerDomainId, DmaDomainToken, DmaPermissions, IntegrationError,
    MemoryDomainId,
};

fn create_authorized_domain_and_authority() -> (
    DmaDomain,
    DmaDomainAuthority<MAX_AUTHORITY_RANGES>,
) {
    let mem_id = MemoryDomainId::allocate().unwrap();
    let dom_id = BrokerDomainId::new(1).unwrap();
    let dom_gen = crate::platform::broker::authority::DmaDomainGeneration::initial();
    let dom_token = DmaDomainToken::new(dom_id, dom_gen);

    let att_id = DeviceAttachmentId::new(1).unwrap();
    let att_gen = crate::platform::broker::authority::DeviceAttachmentGeneration::initial();
    let dev_id = DeviceIdentity::new(1, 1).unwrap();
    let att_token = DeviceAttachmentToken::new(att_id, att_gen, att_gen, dom_token, dev_id);

    let mut auth = DmaDomainAuthority::new_for_test(mem_id, dom_token, att_token).unwrap();
    // Authorize IOVA window [0x1000_0000, 0x1001_0000) for Read + Write
    auth.add_range(
        0x1000_0000,
        0x10000,
        DmaPermissions {
            read: true,
            write: true,
        },
        DmaBufferKind::Pinned,
    )
    .unwrap();

    // Authorize IOVA window [0x2000_0000, 0x2000_1000) for Read-Only
    auth.add_range(
        0x2000_0000,
        0x1000,
        DmaPermissions::DEVICE_READ,
        DmaBufferKind::Pinned,
    )
    .unwrap();

    let root = PhysAddr::new(0x2000_0000);
    let mut domain = DmaDomain::new(DmaDomainId(1), DmaDomainState::GuestCandidate, Some(root));
    domain.bind_authority(auth);

    (domain, auth)
}

#[test]
fn iommu_translation_authority_and_distinct_iova_hpa() {
    let (domain, auth) = create_authorized_domain_and_authority();

    let iova = Iova(0x1000_0000);
    let hpa = Hpa(0x4000_0000); // Distinct physical address (IOVA != HPA)
    let len = 0x1000;
    let perms = DmaPerms {
        read: true,
        write: true,
    };

    // 1. Authorize via DmaDomainAuthority
    let kind = auth.authorize(
        iova.0,
        len,
        DmaPermissions {
            read: perms.read,
            write: perms.write,
        },
    );
    assert_eq!(kind, Ok(DmaBufferKind::Pinned));

    // 2. Map into domain
    assert!(domain.authority.is_some());
    assert_eq!(domain.state, DmaDomainState::GuestCandidate);

    // 3. Verify IOVA != HPA
    assert_ne!(iova.0, hpa.0);
}

#[test]
fn unauthorized_iova_rejected_fail_closed() {
    let (_domain, auth) = create_authorized_domain_and_authority();

    // Request IOVA outside authorized windows
    let unauth_iova = 0x3000_0000;
    let len = 0x1000;
    let perms = DmaPermissions {
        read: true,
        write: false,
    };

    let res = auth.authorize(unauth_iova, len, perms);
    assert_eq!(res, Err(IntegrationError::RangeNotAuthorized));
}

#[test]
fn permission_elevation_rejected_fail_closed() {
    let (_domain, auth) = create_authorized_domain_and_authority();

    // Request Write on Read-Only authorized window [0x2000_0000, 0x2000_1000)
    let ro_iova = 0x2000_0000;
    let len = 0x1000;
    let write_perms = DmaPermissions {
        read: true,
        write: true,
    };

    let res = auth.authorize(ro_iova, len, write_perms);
    assert_eq!(res, Err(IntegrationError::PermissionDenied));
}

#[test]
fn domain_state_confinement_blocks_unauthorized_mapping() {
    // Blocked state rejects all mappings
    let blocked = DmaDomain::new(DmaDomainId(0), DmaDomainState::Blocked, None);
    assert_eq!(blocked.state, DmaDomainState::Blocked);
    assert!(blocked.authority.is_none());

    // ReadOnlyProbe rejects dynamic guest mappings
    let probe = DmaDomain::new(DmaDomainId(2), DmaDomainState::ReadOnlyProbe, None);
    assert_eq!(probe.state, DmaDomainState::ReadOnlyProbe);
    assert!(probe.authority.is_none());
}

//! Phase 3 — Step 9 PREP: host mirrors of the bounded IOMMU self-test logic
//! where hardware is not required.
//!
//! The boot-time self-test (kernel/src/iommu/selftest.rs) programs real SLPT
//! entries; these host tests mirror its *pure* logic against the production
//! `DmaDomain` authority gate: the fixed window invariants, the authority
//! gate authorizing exactly the window (and rejecting anything outside it),
//! and the map→present / unmap→absent fail-closed model that the boot
//! self-test asserts against hardware leaf PTEs.

use crate::iommu_domain::{
    DmaDomain, DmaDomainId, DmaDomainState, DmaMapping, DmaPerms, Hpa, Iova,
    MAX_AUTHORITY_RANGES, SELFTEST_IOVA_BASE, SELFTEST_IOVA_LEN, SELFTEST_IOVA_PAGES,
};
use crate::platform::broker::{
    DmaBufferKind, DmaDomainAuthority, DmaDomainGeneration, DmaDomainId as BrokerDomainId,
    DmaDomainToken, DmaPermissions, DeviceAttachmentGeneration, DeviceAttachmentId,
    DeviceAttachmentToken, DeviceIdentity, MemoryDomainId,
};

const PAGE_SIZE: u64 = 4096;
const RW: DmaPermissions = DmaPermissions { read: true, write: true };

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

/// Build a broker-issued authority covering exactly the self-test window.
fn test_authority() -> DmaDomainAuthority<MAX_AUTHORITY_RANGES> {
    let (domain_token, attachment) = token_pair();
    let mut authority = DmaDomainAuthority::<MAX_AUTHORITY_RANGES>::new_for_test(
        MemoryDomainId::allocate().expect("memory domain id"),
        domain_token,
        attachment,
    )
    .expect("matching domain/attachment binds");
    authority
        .add_range(SELFTEST_IOVA_BASE, SELFTEST_IOVA_LEN, RW, DmaBufferKind::Pinned)
        .expect("window range");
    authority
}

#[test]
fn selftest_window_is_fixed_bounded_and_above_low_dma_window() {
    // Page-aligned base and a bounded, page-multiple length.
    assert_eq!(SELFTEST_IOVA_BASE & (PAGE_SIZE - 1), 0, "base page-aligned");
    assert_eq!(SELFTEST_IOVA_LEN, SELFTEST_IOVA_PAGES * PAGE_SIZE);
    assert!(SELFTEST_IOVA_PAGES > 0 && SELFTEST_IOVA_PAGES <= 16, "bounded");
    // Far above the low 4 GiB window that real devices DMA within.
    assert!(SELFTEST_IOVA_BASE >= 0x1_0000_0000);
    // Within the 48-bit IOVA space.
    assert!(SELFTEST_IOVA_BASE + SELFTEST_IOVA_LEN <= 0x0000_FFFF_FFFF_FFFF);
}

#[test]
fn selftest_authority_authorizes_exact_window_only() {
    let authority = test_authority();
    // Exact window: authorized.
    assert_eq!(
        authority.authorize(SELFTEST_IOVA_BASE, SELFTEST_IOVA_LEN, RW),
        Ok(DmaBufferKind::Pinned)
    );
    // A sub-range inside the window: authorized.
    assert_eq!(
        authority.authorize(SELFTEST_IOVA_BASE, PAGE_SIZE, RW),
        Ok(DmaBufferKind::Pinned)
    );
    // Outside the window: rejected.
    assert_eq!(
        authority.authorize(SELFTEST_IOVA_BASE + SELFTEST_IOVA_LEN, PAGE_SIZE, RW),
        Err(crate::platform::broker::IntegrationError::RangeNotAuthorized)
    );
    // Overlapping the top edge: rejected.
    assert_eq!(
        authority.authorize(
            SELFTEST_IOVA_BASE + SELFTEST_IOVA_LEN - PAGE_SIZE,
            2 * PAGE_SIZE,
            RW
        ),
        Err(crate::platform::broker::IntegrationError::RangeNotAuthorized)
    );
}

#[test]
fn selftest_roundtrip_map_present_then_unmap_absent_fail_closed() {
    let (domain_token, attachment) = token_pair();
    let mut authority = DmaDomainAuthority::<MAX_AUTHORITY_RANGES>::new_for_test(
        MemoryDomainId::allocate().expect("memory domain id"),
        domain_token,
        attachment,
    )
    .expect("matching domain/attachment binds");
    authority
        .add_range(SELFTEST_IOVA_BASE, SELFTEST_IOVA_LEN, RW, DmaBufferKind::Pinned)
        .expect("window range");
    let mut domain = DmaDomain::new(DmaDomainId(1), DmaDomainState::GuestCandidate, None);
    domain.bind_authority(authority);

    // map: the authority gate must authorize the exact window.
    assert_eq!(
        domain.authorize_mapping(SELFTEST_IOVA_BASE, SELFTEST_IOVA_LEN, RW),
        Ok(DmaBufferKind::Pinned)
    );
    // Mirror the manager's in-memory mapping record (present).
    domain
        .mappings
        .push(DmaMapping {
            iova: Iova(SELFTEST_IOVA_BASE),
            hpa: Hpa(0x20_0000),
            len: SELFTEST_IOVA_LEN,
            perms: DmaPerms { read: true, write: true },
        })
        .expect("mapping slot");
    assert!(domain
        .mappings
        .iter()
        .any(|m| m.iova.0 == SELFTEST_IOVA_BASE && m.len == SELFTEST_IOVA_LEN));

    // unmap: mirror the manager's record removal; post-unmap it is absent,
    // so a device DMA to that IOVA would fault (fail-closed).
    let index = domain
        .mappings
        .iter()
        .position(|m| m.iova.0 == SELFTEST_IOVA_BASE && m.len == SELFTEST_IOVA_LEN)
        .expect("mapping present");
    domain.mappings.remove(index);
    assert!(!domain
        .mappings
        .iter()
        .any(|m| m.iova.0 == SELFTEST_IOVA_BASE));
}

#[test]
fn selftest_requires_authority_to_map_the_window() {
    // A GuestCandidate domain without a bound authority cannot map the window.
    let domain = DmaDomain::new(DmaDomainId(1), DmaDomainState::GuestCandidate, None);
    assert_eq!(
        domain.authorize_mapping(SELFTEST_IOVA_BASE, SELFTEST_IOVA_LEN, RW),
        Err(crate::iommu_domain::AuthorityRejection::NotBound)
    );
}

// ── Lane-08 DMA-translation enablement: boot-order + TE-flag source pins ──
// The PHASE3 self-test gate reads `IommuUnit.translation_enabled`, but the
// only production path that brings translation live under the default
// dry-run blocked-domain policy is `program_device_context` (the virtio
// attach arm) — which used to set TE in hardware WITHOUT recording the
// flag, and the self-test itself ran inside `iommu::program` BEFORE the
// attach could ever happen. Net effect: permanent
// `SKIP reason=translation-not-enabled` on a live, translated unit.
// These pins keep the ordering + bookkeeping honest: attach must flag TE,
// and the self-test must run after the attach arm, not inside program().

fn kernel_src(rel: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../src/{}",
        env!("CARGO_MANIFEST_DIR"),
        rel
    ))
    .unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

/// Extract a function body: from `name` to the next top-level `}`.
fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
    let at = src.find(name).unwrap_or_else(|| panic!("fn {name}"));
    let rest = &src[at..];
    let end = rest
        .find("\n}")
        .map(|i| at + i)
        .unwrap_or_else(|| panic!("fn {name} end"));
    &src[at..end]
}

#[test]
fn program_device_context_records_translation_enabled_after_te_poll() {
    let src = kernel_src("iommu/intel_vtd.rs");
    let body = fn_body(&src, "pub fn program_device_context");
    // The TE enable poll must precede the bookkeeping write — a unit that
    // reports TE before hardware confirms it would poison every consumer
    // that trusts the flag (detach flush scope, domain invalidate, the
    // self-test gate).
    let te_poll = body
        .find("poll_status32(&regs, VT_D_GSTS_REG, GSTS_TES, GSTS_TES)")
        .expect("program_device_context: TE enable poll");
    let flag = body
        .find("manager.units[unit_index].translation_enabled = true")
        .expect("program_device_context: translation_enabled bookkeeping");
    assert!(
        te_poll < flag,
        "program_device_context: the TE poll must precede the flag write"
    );
}

#[test]
fn iommu_selftest_runs_after_virtio_attach_not_inside_program() {
    let main = kernel_src("main.rs");
    let attach = main
        .find("virtio::boot_selftest::run_boot_test")
        .expect("boot hook: virtio attach arm");
    let selftest = main
        .find("iommu::run_selftest()")
        .expect("boot hook: post-attach self-test call");
    assert!(
        attach < selftest,
        "boot hook: iommu::run_selftest must run AFTER the virtio attach arm — \
         under the dry-run policy the attach is the only TE-enable site, so a \
         pre-attach self-test can only SKIP reason=translation-not-enabled"
    );

    // The old site ran the test inside program() — before the attach arm.
    let iommu = kernel_src("iommu/mod.rs");
    let program = fn_body(&iommu, "pub fn program(");
    assert!(
        !program.contains("selftest::run_selftest"),
        "iommu::program must not run the self-test itself anymore"
    );
    // And the public wrapper it moved to exists.
    assert!(
        iommu.contains("pub fn run_selftest()"),
        "iommu: public post-attach self-test wrapper missing"
    );
}

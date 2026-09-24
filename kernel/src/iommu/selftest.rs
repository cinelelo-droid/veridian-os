//! Boot-time bounded IOMMU self-test (Step 9 PREP).
//!
//! Runs after broker ownership (`broker_init` precedes `iommu::program` in
//! the boot hook) and before user-space. Gated behind `iommu-program` AND
//! IOMMU-detected (at least one unit has translation enabled).
//!
//! Proves, on real (QEMU-emulated) hardware:
//!   1. `map_iova` programs a leaf PTE over a fixed, bounded IOVA test window
//!      that no real device DMA can use (the test domain is never attached to
//!      a device; the window sits far above the low 4 GiB device window).
//!   2. Translation read-back: the leaf PTE is present and points at the
//!      expected backing HPA.
//!   3. `unmap_iova` + `flush_iotlb` remove the mapping; post-unmap the leaf
//!      PTE is not-present, so a device DMA to that IOVA would fault
//!      (fail-closed).
//!   4. Fault-path: unit-level fault-register read + log across every unit,
//!      and the post-unmap fail-closed assertion above. The deterministic
//!      hardware fault (a test-device DMA to an unmapped IOVA recorded in the
//!      fault registers) is proven in the Step 9 G2 QEMU boot test; this
//!      boot-time self-test documents that substitution explicitly — no
//!      silent substitution (see the `[PHASE3] iommu fault-path method=`
//!      marker).
//!
//! Safety: the test domain is separate from broker-owned units; all test
//! mappings are removed and flushed before returning; no heap allocation
//! (PMM page + fixed-size authority only); no interference with Phase 1/2
//! paths. Markers are machine-parseable and consumed by validate_phase3.

use super::domain::{
    MAX_AUTHORITY_RANGES, SELFTEST_IOVA_BASE, SELFTEST_IOVA_LEN, SELFTEST_IOVA_PAGES,
};
use super::{DmaPerms, Hpa, IommuBackendKind, IommuError, IommuManager, Iova};
use crate::mm::address::{PAGE_SIZE, PhysAddr};
use crate::mm::pmm::PMM;
use crate::platform::broker::authority::{
    DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
    DmaBufferKind, DmaDomainAuthority, DmaDomainGeneration, DmaDomainId as BrokerDomainId,
    DmaDomainToken, DmaPermissions, MemoryDomainId,
};

/// Physical-address field shared by both backends' leaf PTEs (bits [51:12]).
const LEAF_ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;

/// Run the bounded self-test against the programmed manager. Emits
/// `[PHASE3] iommu roundtrip PASS` and `[PHASE3] iommu fault-path PASS`
/// (or `SKIP reason=...` when no translation is enabled).
pub fn run_selftest(manager: &mut IommuManager) {
    crate::serial_println!("[PHASE3] iommu self-test start");
    let te_enabled = manager.units.iter().any(|unit| unit.translation_enabled);
    if !te_enabled {
        crate::serial_println!("[PHASE3] iommu roundtrip SKIP reason=translation-not-enabled");
        crate::serial_println!("[PHASE3] iommu fault-path SKIP reason=translation-not-enabled");
        crate::serial_println!("[PHASE3] iommu self-test complete");
        return;
    }

    match run_roundtrip(manager) {
        Ok(()) => crate::serial_println!("[PHASE3] iommu roundtrip PASS"),
        Err(err) => crate::serial_println!("[PHASE3] iommu roundtrip FAIL reason={:?}", err),
    }

    match run_fault_path(manager) {
        Ok(method) => {
            crate::serial_println!("[PHASE3] iommu fault-path method={}", method);
            crate::serial_println!("[PHASE3] iommu fault-path PASS");
        }
        Err(err) => crate::serial_println!("[PHASE3] iommu fault-path FAIL reason={:?}", err),
    }
    crate::serial_println!("[PHASE3] iommu self-test complete");
}

/// map -> verify read-back -> unmap -> flush -> verify post-unmap fail-closed.
fn run_roundtrip(manager: &mut IommuManager) -> Result<(), IommuError> {
    // One PMM page backs the test mapping (no heap).
    let hpa = PMM.lock().allocate(0).ok_or(IommuError::OutOfMemory)?;
    let result = run_roundtrip_body(manager, hpa);
    // A-IOMMU-1-5: the fixture page frees on EVERY exit — the early-Err
    // legs used to strand it. A refused free is logged, never fatal to
    // the roundtrip verdict (the m-34-2 orphan-reclaim rides the domain
    // record either way).
    if let Err(err) = PMM.lock().free(hpa, 0) {
        crate::serial_println!("[PHASE3] iommu fixture free refused: {:?}", err);
    }
    result
}

/// Roundtrip body: `hpa` is owned by `run_roundtrip`, which frees it
/// unconditionally after this returns.
fn run_roundtrip_body(manager: &mut IommuManager, hpa: PhysAddr) -> Result<(), IommuError> {
    crate::serial_println!(
        "[PHASE3] iommu roundtrip window iova={:#x} len={:#x} pages={} hpa={:#x}",
        SELFTEST_IOVA_BASE,
        SELFTEST_IOVA_LEN,
        SELFTEST_IOVA_PAGES,
        hpa.as_u64()
    );

    let authority = build_test_authority()?;
    let domain = manager.create_authorized_domain(authority)?;

    let perms = DmaPerms {
        read: true,
        write: true,
    };
    manager.map_iova(
        domain,
        Iova(SELFTEST_IOVA_BASE),
        Hpa(hpa.as_u64()),
        SELFTEST_IOVA_LEN,
        perms,
    )?;
    crate::serial_println!("[PHASE3] iommu roundtrip map ok domain={}", domain.0);

    // Translation read-back: every leaf PTE present and pointing at hpa+page.
    let root = manager
        .domain(domain)?
        .second_level_root
        .ok_or(IommuError::DomainNotFound)?;
    for page in 0..SELFTEST_IOVA_PAGES {
        let iova = SELFTEST_IOVA_BASE + page * PAGE_SIZE;
        let leaf = read_leaf_pte(manager, domain, root, iova)?;
        if leaf & 1 == 0 {
            return Err(IommuError::ProgramGuardFailed);
        }
        // Physical-address field is bits [51:12] for BOTH backends; the
        // present/RW/Next-Level flags live outside it (Intel: bits 0-1; AMD:
        // bit 0 + perms at bits 61-62), so compare against the shared mask.
        if leaf & LEAF_ADDR_MASK != hpa.as_u64() + page * PAGE_SIZE {
            return Err(IommuError::ProgramGuardFailed);
        }
    }
    crate::serial_println!("[PHASE3] iommu roundtrip readback ok");

    manager.unmap_iova(domain, Iova(SELFTEST_IOVA_BASE), SELFTEST_IOVA_LEN)?;
    manager.flush_iotlb_domain(domain)?;
    crate::serial_println!("[PHASE3] iommu roundtrip unmap+flush ok");

    // Post-unmap: leaf PTE must be not-present (translation fails).
    for page in 0..SELFTEST_IOVA_PAGES {
        let iova = SELFTEST_IOVA_BASE + page * PAGE_SIZE;
        let leaf = read_leaf_pte(manager, domain, root, iova)?;
        if leaf & 1 != 0 {
            return Err(IommuError::ProgramGuardFailed);
        }
    }
    crate::serial_println!("[PHASE3] iommu roundtrip post-unmap fail-closed ok");
    Ok(())
}

/// Unit-level fault-path execution: read + log the fault registers on every
/// unit. If a fault was recorded (non-zero), it is hardware-recorded
/// evidence; otherwise the substitution (deterministic hardware fault
/// deferred to the G2 QEMU boot test) is documented in the method marker.
fn run_fault_path(manager: &IommuManager) -> Result<&'static str, IommuError> {
    let mut hardware_fault = false;
    for (index, unit) in manager.units.iter().enumerate() {
        match unit.backend {
            IommuBackendKind::IntelVtd => {
                let caps = unit.intel_caps.as_ref().ok_or(IommuError::ProgramGuardFailed)?;
                let (fsts, frcd_low, frcd_high) =
                    super::intel_vtd::read_fault_regs(unit.register_base, caps)?;
                super::fault::log_intel_fault_status(index, fsts, frcd_low, frcd_high);
                if fsts != 0 {
                    hardware_fault = true;
                }
            }
            IommuBackendKind::AmdVi => {
                let status = super::amd_vi::read_event_status(unit.register_base)?;
                super::fault::log_amd_event_status(index, status);
                if status != 0 {
                    hardware_fault = true;
                }
            }
        }
    }
    if hardware_fault {
        Ok("hardware-recorded")
    } else {
        crate::serial_println!(
            "[PHASE3] iommu fault-path substitution=unit-level (deterministic hardware fault deferred to G2 QEMU boot test)"
        );
        Ok("unit-level")
    }
}

/// A broker-issued authority covering exactly the self-test window.
fn build_test_authority() -> Result<DmaDomainAuthority<MAX_AUTHORITY_RANGES>, IommuError> {
    let id = BrokerDomainId::new(1).map_err(|_| IommuError::ProgramGuardFailed)?;
    let generation = DmaDomainGeneration::initial();
    let domain_token = DmaDomainToken::new(id, generation);
    let attachment = DeviceAttachmentToken::new(
        DeviceAttachmentId::new(7).map_err(|_| IommuError::ProgramGuardFailed)?,
        DeviceAttachmentGeneration::initial(),
        DeviceAttachmentGeneration::initial(),
        domain_token,
        DeviceIdentity::new(1, 2).map_err(|_| IommuError::ProgramGuardFailed)?,
    );
    let mut authority = DmaDomainAuthority::<MAX_AUTHORITY_RANGES>::new(
        MemoryDomainId::allocate().map_err(|_| IommuError::ProgramGuardFailed)?,
        domain_token,
        attachment,
    )
    .map_err(|_| IommuError::ProgramGuardFailed)?;
    authority
        .add_range(
            SELFTEST_IOVA_BASE,
            SELFTEST_IOVA_LEN,
            DmaPermissions {
                read: true,
                write: true,
            },
            DmaBufferKind::Pinned,
        )
        .map_err(|_| IommuError::ProgramGuardFailed)?;
    Ok(authority)
}

/// Dispatch the read-only leaf walk to the backend the root was allocated
/// for (GAP-25-7): the recorded table-page kind decides, not "Intel-if-any".
/// Intel walks run at the domain's resolved SLPT depth (`intel_caps.aw`).
fn read_leaf_pte(
    manager: &IommuManager,
    domain: super::DmaDomainId,
    root: PhysAddr,
    iova: u64,
) -> Result<u64, IommuError> {
    match manager
        .table_pages
        .iter()
        .find(|page| page.phys == root)
        .map(|page| page.kind)
    {
        Some(super::IommuTableKind::IntelSecondLevelRoot) => {
            let aw = manager.domain_intel_aw(manager.domain(domain)?)?;
            super::intel_vtd::read_leaf_pte(root, iova, aw)
        }
        Some(super::IommuTableKind::AmdPageTableRoot) => super::amd_vi::read_leaf_pte(root, iova),
        _ => Err(IommuError::ProgramGuardFailed),
    }
}

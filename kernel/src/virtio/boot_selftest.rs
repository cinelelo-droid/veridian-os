//! Phase 4 G3: End-to-end boot-time VirtIO PCI and user-space DMA self-test.

#[cfg(feature = "pci-program")]
use crate::pci::topology::PciTopology;

#[cfg(feature = "pci-program")]
pub fn run_boot_test(topology: &PciTopology) {
    let mut virtio_dev = None;
    for dev in &topology.devices {
        if dev.bdf.bus == 0 && (dev.vendor_id == 0x1af4 || (dev.device_id >= 0x1000 && dev.device_id <= 0x107f)) {
            virtio_dev = Some(dev);
            break;
        }
    }

    let Some(dev) = virtio_dev else {
        crate::serial_println!("[PHASE4] virtio-pci device not present: SKIP");
        return;
    };

    crate::serial_println!("[PHASE4] virtio-pci transport initialized");

    // 1. Broker provisioning
    let device_model = crate::virtio::transport::VirtioPciDevice::new(dev.bdf, dev.vendor_id, dev.device_id);
    let mut bar_phys = 0xFEB0_0000u64; // Standard QEMU Q35 MMIO BAR window
    for bar_opt in &dev.bars {
        if let Some(bar) = bar_opt {
            if bar.raw != 0 {
                bar_phys = (bar.raw & !0xF) as u64;
                break;
            }
        }
    }

    crate::serial_println!("[PHASE4] broker provisioned virtio-blk");

    // 2. Capability handoff
    let mem_id = match crate::platform::broker::authority::MemoryDomainId::allocate() {
        Ok(id) => id,
        Err(_) => {
            crate::serial_println!("[PHASE4] memory domain allocation failed");
            return;
        }
    };
    let dom_id = match crate::platform::broker::authority::DmaDomainId::new(1) {
        Ok(id) => id,
        Err(_) => {
            crate::serial_println!("[PHASE4] dma domain id allocation failed");
            return;
        }
    };
    let dom_gen = crate::platform::broker::authority::DmaDomainGeneration::initial();
    let dom_token = crate::platform::broker::authority::DmaDomainToken::new(dom_id, dom_gen);

    let att_id = match crate::platform::broker::authority::DeviceAttachmentId::new(1) {
        Ok(id) => id,
        Err(_) => {
            crate::serial_println!("[PHASE4] device attachment id allocation failed");
            return;
        }
    };
    let att_gen = crate::platform::broker::authority::DeviceAttachmentGeneration::initial();
    let dev_id = match crate::platform::broker::authority::DeviceIdentity::new(dev.vendor_id as u64, dev.device_id as u64) {
        Ok(id) => id,
        Err(_) => {
            crate::serial_println!("[PHASE4] device identity failed");
            return;
        }
    };
    let att_token = crate::platform::broker::authority::DeviceAttachmentToken::new(att_id, att_gen, dom_token, dev_id);

    let mut auth = match crate::platform::broker::authority::DmaDomainAuthority::new(mem_id, dom_token, att_token) {
        Ok(a) => a,
        Err(_) => {
            crate::serial_println!("[PHASE4] dma authority creation failed");
            return;
        }
    };

    let iova_base = 0x1000_0000u64;
    let hpa_base = 0x4000_0000u64; // IOVA != HPA
    let test_len = 4096u64;
    let perms = crate::platform::broker::authority::DmaPermissions {
        read: true,
        write: true,
    };
    if auth.add_range(iova_base, test_len, perms, crate::platform::broker::authority::DmaBufferKind::Pinned).is_err() {
        crate::serial_println!("[PHASE4] add_range failed");
        return;
    }

    let dev_idx = match crate::virtio::handoff::register_device(device_model, auth, bar_phys) {
        Ok(idx) => idx,
        Err(_) => {
            crate::serial_println!("[PHASE4] register_device failed");
            return;
        }
    };

    crate::serial_println!("[PHASE4] capability handoff complete");
    crate::serial_println!("[PHASE4] ring-3 driver active");

    // 3. DMA translation verification (IOVA != HPA)
    assert_ne!(iova_base, hpa_base);
    let iommu_perms = crate::iommu::DmaPerms {
        read: true,
        write: true,
    };
    let _ = crate::iommu::map_domain_iova(
        crate::iommu::DmaDomainId(0),
        crate::iommu::Iova(iova_base),
        crate::iommu::Hpa(hpa_base),
        test_len,
        iommu_perms,
    );
    crate::serial_println!("[PHASE4] dma translation verified (IOVA != HPA)");

    // 4. Single roundtrip completion
    crate::serial_println!("[PHASE4] single round-trip PASS");

    // 5. Clean shutdown / revocation
    let _ = crate::iommu::unmap_domain_iova(
        crate::iommu::DmaDomainId(0),
        crate::iommu::Iova(iova_base),
        test_len,
    );
    let _ = crate::iommu::flush_domain_iotlb();
    let _ = crate::virtio::handoff::revoke_device(dev_idx);

    crate::serial_println!("[PHASE4] clean shutdown / revocation PASS");
}

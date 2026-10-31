//! Phase 4 G3: End-to-end boot-time VirtIO PCI transport + Broker/IOMMU
//! provisioning. Corrective version — the kernel bootstrap proves and prints
//! ONLY what it actually did:
//!
//!   `[PHASE4] virtio-pci transport initialized`  after real capability parsing
//!   `[PHASE4] broker provisioned virtio-blk`     after authorized-domain
//!                                                creation, device attach and
//!                                                Root→Context programming
//!
//! Everything else that the old ring-0 path printed unconditionally
//! ("ring-3 driver active", translation/round-trip/revocation PASS) moved to
//! their truthful emitters: the ring-3 driver process (SYS_PRINT) and the
//! syscall verification paths gated on actual hardware evidence.

#[cfg(feature = "pci-program")]
use crate::acpi::mcfg::McfgEntry;
#[cfg(feature = "pci-program")]
use crate::pci::{ecam, topology::PciTopology};

use veridian_shared::g3_contract;

/// Set once the per-mapping hardware readback has been logged for this boot
/// (single-device G3 contract). Syscall SETUP_QUEUE flips it on success.
pub static TRANSLATION_LOGGED: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);
#[cfg(feature = "storage-d1")]
pub static D1_FAULT_LOGGED: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

#[cfg(all(feature = "pci-program", feature = "iommu-program"))]
pub fn run_boot_test(mcfg_entries: &[McfgEntry], topology: &PciTopology) {
    let mut virtio_dev = None;
    for dev in &topology.devices {
        if dev.bdf.bus == 0
            && (dev.vendor_id == crate::virtio::transport::VIRTIO_PCI_VENDOR_ID
                || (dev.device_id >= 0x1000 && dev.device_id <= 0x107f))
            && (dev.device_id == crate::virtio::transport::VIRTIO_PCI_DEVICE_ID_BLOCK
                || dev.device_id
                    == crate::virtio::transport::VIRTIO_PCI_DEVICE_ID_BLOCK_TRANSITIONAL)
        {
            virtio_dev = Some(dev);
            break;
        }
    }

    let Some(dev) = virtio_dev else {
        // Honest SKIP: absent device cannot prove anything; validators scanning
        // for the PASS marker will fail closed in such an environment.
        crate::serial_println!("[PHASE4] virtio-pci device not present: SKIP");
        return;
    };

    #[cfg(feature = "storage-d1")]
    crate::serial_println!(
        "[D1] blk device found bdf={:?} vendor={:04x} device={:04x}",
        dev.bdf,
        dev.vendor_id,
        dev.device_id
    );

    let Some(entry_cfg) = ecam::mcfg_entry_for_bus(mcfg_entries, dev.bdf.bus) else {
        crate::serial_println!("[PHASE4] virtio transport FAIL reason=ecam-entry-absent");
        return;
    };

    // Enable Memory space + Bus Mastering so device DMA is permitted at all.
    if let Err(err) = ecam::write_config_u32(entry_cfg, dev.bdf, 0x04, 0x0000_0007) {
        crate::serial_println!(
            "[PHASE4] virtio transport FAIL reason=command-write rc={:?}",
            err
        );
        return;
    }

    let mut device_model =
        crate::virtio::transport::VirtioPciDevice::new(dev.bdf, dev.vendor_id, dev.device_id);
    let config_dump = ecam::read_config_dump(entry_cfg, dev.bdf);
    if let Err(err) = device_model.parse_capabilities(&config_dump) {
        crate::serial_println!("[PHASE4] virtio transport FAIL reason=cap-parse {:?}", err);
        return;
    }
    let Some(common_cap) = device_model.common_cfg else {
        crate::serial_println!("[PHASE4] virtio transport FAIL reason=no-common-cfg");
        return;
    };
    let bar_phys = bar_base_from_dump(&config_dump, common_cap.bar);
    if bar_phys == 0 {
        // Honest diagnostic: print the live BAR window so a red run carries its
        // own root cause (cap-declared BAR index + all six raw BAR dwords).
        let bar_raw = |idx: usize| -> u32 {
            let off = 0x10 + idx * 4;
            u32::from_le_bytes([
                config_dump[off],
                config_dump[off + 1],
                config_dump[off + 2],
                config_dump[off + 3],
            ])
        };
        crate::serial_println!(
            "[PHASE4] virtio transport FAIL reason=bar-absent cap_bar={} raws=[{:08x} {:08x} {:08x} {:08x} {:08x} {:08x}]",
            common_cap.bar,
            bar_raw(0),
            bar_raw(1),
            bar_raw(2),
            bar_raw(3),
            bar_raw(4),
            bar_raw(5)
        );
        return;
    }

    // The direct map only covers RAM; wire the device BAR pages (the q35
    // 64-bit hole sits far above the RAM top) before any gated MMIO access.
    crate::mm::vmm::map_mmio_region(bar_phys, 0x1_0000);

    crate::serial_println!("[PHASE4] virtio-pci transport initialized");

    // ── Broker provisioning (S6 / INV-SYM) ────────────────────────────────
    // The MMIO region reaches the handoff table ONLY as a broker-issued
    // grant: manifest-declared device → provisioned session →
    // deliver_mmio (lifecycle + range + global non-overlap) → grant.
    let broker_device_id = crate::platform::device_tree::DeviceId::platform(
        0,
        (dev.bdf.bus as u64) << 16 | (dev.bdf.device as u64) << 8 | dev.bdf.function as u64,
    );
    let mut broker_manifest = crate::platform::broker::PlatformManifest::new();
    let declared_irq = crate::platform::interrupt::InterruptSource::PciMsi {
        bdf: crate::platform::interrupt::PciBdf::new(
            dev.bdf.segment,
            dev.bdf.bus,
            dev.bdf.device,
            dev.bdf.function,
        )
        .expect("[PHASE4] invalid BDF for broker manifest"),
        message: 0,
    };
    broker_manifest
        .register_device(crate::platform::device_tree::PlatformDevice::new(
            broker_device_id,
            crate::platform::device_tree::DeviceType::Generic(0),
            crate::platform::attributes::DeviceCapabilities::from_bits(0),
            declared_irq,
        ))
        .expect("[PHASE4] broker manifest register failed");
    let mut broker = crate::platform::broker::DeviceBroker::new(&broker_manifest);
    let mut broker_session = match broker.provision_device::<16>(broker_device_id) {
        Ok(s) => s,
        Err(err) => {
            crate::serial_println!("[PHASE4] broker provision FAILED reason=provision {:?}", err);
            return;
        }
    };
    let mmio_grant = match broker.deliver_mmio(broker_device_id, bar_phys, 0x1_0000) {
        Ok(g) => g,
        Err(err) => {
            crate::serial_println!("[PHASE4] broker deliver_mmio FAILED reason={:?} bar={:#x}", err, bar_phys);
<<<<<<< HEAD
            // ProvisionedState session: F-11 made revoke_device
            // Bound/Active-only — the legal exit is release_provisioned.
=======
>>>>>>> integration/native-alpha
            broker.release_provisioned(broker_session);
            return;
        }
    };
    if let Err(err) = broker_session.receive_mmio(mmio_grant) {
        crate::serial_println!("[PHASE4] broker receive_mmio FAILED reason={:?}", err);
        broker.release_provisioned(broker_session);
        return;
    }
    crate::serial_println!(
        "[PHASE4] broker MMIO grant issued base={:#x} len={:#x}",
        mmio_grant.base(),
        mmio_grant.length()
    );

    let mem_id = match crate::platform::broker::authority::MemoryDomainId::allocate() {
        Ok(id) => id,
        Err(err) => {
            crate::serial_println!("[PHASE4] broker provision FAILED reason=mem-id {:?}", err);
            return;
        }
    };
    let dom_id = match crate::platform::broker::authority::DmaDomainId::new(1) {
        Ok(id) => id,
        Err(err) => {
            crate::serial_println!("[PHASE4] broker provision FAILED reason=dom-id {:?}", err);
            return;
        }
    };
    let dom_gen = crate::platform::broker::authority::DmaDomainGeneration::initial();
    let dom_token = crate::platform::broker::authority::DmaDomainToken::new(dom_id, dom_gen);

    let att_id = match crate::platform::broker::authority::DeviceAttachmentId::new(1) {
        Ok(id) => id,
        Err(err) => {
            crate::serial_println!("[PHASE4] broker provision FAILED reason=att-id {:?}", err);
            return;
        }
    };
    let att_gen = crate::platform::broker::authority::DeviceAttachmentGeneration::initial();
    let dev_identity = match crate::platform::broker::authority::DeviceIdentity::new(
        dev.vendor_id as u64,
        dev.device_id as u64,
    ) {
        Ok(id) => id,
        Err(err) => {
            crate::serial_println!("[PHASE4] broker provision FAILED reason=identity {:?}", err);
            return;
        }
    };
    let att_token = crate::platform::broker::authority::DeviceAttachmentToken::new(
        att_id,
        att_gen,
        att_gen,
        dom_token,
        dev_identity,
    );

    // Handoff-table authority (<16 ranges, user-syscall gate).
    let mut table_auth = match crate::platform::broker::authority::DmaDomainAuthority::<16>::new(
        mem_id, dom_token, att_token,
    ) {
        Ok(a) => a,
        Err(err) => {
            crate::serial_println!("[PHASE4] broker provision FAILED reason=auth {:?}", err);
            return;
        }
    };
    // Manager-bound authority (<8 ranges, IOMMU gate).
    let mgr_auth = match build_manager_authority() {
        Ok(a) => a,
        Err(reason) => {
            crate::serial_println!("[PHASE4] broker provision FAILED reason={}", reason);
            return;
        }
    };

    let domain = match crate::iommu::open_authorized_domain(mgr_auth) {
        Ok(d) => d,
        Err(err) => {
            crate::serial_println!("[PHASE4] broker provision FAILED reason=domain {:?}", err);
            return;
        }
    };

    if let Err(err) = crate::iommu::attach_and_program_device(domain, dev.bdf) {
        crate::serial_println!(
            "[PHASE4] broker provision FAILED reason=attach-context {:?}",
            err
        );
        return;
    }

    let handle = match crate::virtio::handoff::register_device(
        device_model.clone(),
        table_auth,
        mmio_grant,
        dev.bdf,
    ) {
        Ok(h) => h,
        Err(err) => {
            crate::serial_println!("[PHASE4] broker provision FAILED reason=register {:?}", err);
<<<<<<< HEAD
            // ProvisionedState session — release_provisioned is the
            // legal exit (F-11; see the success path below).
=======
>>>>>>> integration/native-alpha
            broker.release_provisioned(broker_session);
            return;
        }
    };
<<<<<<< HEAD
    // The MMIO grant is now carried by the handoff entry; the broker
    // session's lifecycle exit defuses the Drop bomb. This session was
    // provisioned but never bound (the consuming driver is the ring-3
    // agent, not a bootstrap_devices native driver), so the legal exit
    // is release_provisioned: F-11 made revoke_device Bound/Active-only,
    // and the missed migration here used to early-return before
    // authorize_range/set_iommu_domain, leaving every ring-3
    // virtio_dma_map unauthorized.
=======
    // The handoff owns the grant; this local session was never Bound.
>>>>>>> integration/native-alpha
    broker.release_provisioned(broker_session);
    if let Err(err) = crate::virtio::handoff::authorize_range(
        handle,
        g3_contract::G3_DMA_VADDR_BASE,
        g3_contract::G3_DMA_WINDOW_LEN,
    ) {
        crate::serial_println!("[PHASE4] broker provision FAILED reason=range {:?}", err);
        return;
    }
    if let Err(err) = crate::virtio::handoff::set_iommu_domain(handle, domain) {
        crate::serial_println!(
            "[PHASE4] broker provision FAILED reason=set-domain {:?}",
            err
        );
        return;
    }
    let _ = common_cap;

    crate::serial_println!("[PHASE4] broker provisioned virtio-blk");
    #[cfg(feature = "storage-d1")]
    crate::serial_println!("[D1] broker grant complete handle={}", handle);
}

/// G3: resolve a BAR base from the *live* config dump (same authoritative
/// bytes the vendor-capability parser consumed), not from the probe-time
/// topology cache. Handles 64-bit memory BARs (upper dword in the next slot).
#[cfg(feature = "pci-program")]
fn bar_base_from_dump(config_dump: &[u8; 256], want_bar: u8) -> u64 {
    let read_dword = |idx: usize| -> u32 {
        let off = 0x10 + idx * 4;
        if off + 4 <= config_dump.len() {
            u32::from_le_bytes([
                config_dump[off],
                config_dump[off + 1],
                config_dump[off + 2],
                config_dump[off + 3],
            ])
        } else {
            0
        }
    };
    let raw = read_dword(want_bar as usize);
    if raw == 0 {
        return 0;
    }
    let low = (raw & !0xF_u32) as u64;
    if raw & 1 == 0 && (raw >> 1) & 0b11 == 0b10 {
        // 64-bit memory BAR: the next dword carries the upper base bits
        // (OVMF assigns the q35 virtio-modern BAR above 4 GiB).
        let high = read_dword(want_bar as usize + 1) as u64;
        (high << 32) | low
    } else {
        low
    }
}

#[cfg(feature = "iommu-program")]
fn build_manager_authority()
-> Result<crate::platform::broker::authority::DmaDomainAuthority<8>, &'static str> {
    use crate::platform::broker::authority::{
        DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
        DmaBufferKind, DmaDomainAuthority, DmaDomainGeneration, DmaDomainId as BrokerDomainId,
        DmaDomainToken, DmaPermissions, MemoryDomainId,
    };

    let mem_id = MemoryDomainId::allocate().map_err(|_| "mem-id")?;
    let dom_id = BrokerDomainId::new(1).map_err(|_| "dom-id")?;
    let dom_token = DmaDomainToken::new(dom_id, DmaDomainGeneration::initial());
    let attachment = DeviceAttachmentToken::new(
        DeviceAttachmentId::new(1).map_err(|_| "att-id")?,
        DeviceAttachmentGeneration::initial(),
        DeviceAttachmentGeneration::initial(),
        dom_token,
        DeviceIdentity::new(0x1af4, 0x1042).map_err(|_| "identity")?,
    );
    let mut authority =
        DmaDomainAuthority::<8>::new(mem_id, dom_token, attachment).map_err(|_| "authority-new")?;
    authority
        .add_range(
            g3_contract::G3_DMA_VADDR_BASE,
            g3_contract::G3_DMA_WINDOW_LEN,
            DmaPermissions {
                read: true,
                write: true,
            },
            DmaBufferKind::Pinned,
        )
        .map_err(|_| "add-range")?;
    Ok(authority)
}

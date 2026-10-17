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
            // ProvisionedState session: F-11 made revoke_device
            // Bound/Active-only — the legal exit is release_provisioned.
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
            // ProvisionedState session — release_provisioned is the
            // legal exit (F-11; see the success path below).
            broker.release_provisioned(broker_session);
            return;
        }
    };
    // The MMIO grant is now carried by the handoff entry; the broker
    // session's lifecycle exit defuses the Drop bomb. This session was
    // provisioned but never bound (the consuming driver is the ring-3
    // agent, not a bootstrap_devices native driver), so the legal exit
    // is release_provisioned: F-11 made revoke_device Bound/Active-only,
    // and the missed migration here used to early-return before
    // authorize_range/set_iommu_domain, leaving every ring-3
    // virtio_dma_map unauthorized.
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

    // ── Lane-08 IRQ stage-1: MSI-X program ─────────────────────────────
    // Best-effort, fail-open: any refusal logs a SKIP and leaves the
    // ring-3 driver on its bounded polling path. A successful program
    // claims IRQ token 11 (vector 43) so the driver's later
    // SYS_INTERRUPT_BIND records a message-signalled binding, and stamps
    // `msix_queue_vector` on the handoff entry so SYS_VIRTIO_SETUP_QUEUE
    // routes queue interrupts through table entry 0.
    match program_msix_queue0(
        &device_model,
        entry_cfg,
        dev.bdf,
        bar_phys,
        mmio_grant.length(),
        handle,
    ) {
        Ok(()) => crate::serial_println!(
            "[PHASE4] virtio msix armed entry=0 vector={} irq_token={}",
            crate::virtio::msix::VIRTIO_BLK_VECTOR,
            veridian_shared::slot_layout::VIRTIO_BLK_IRQ_TOKEN
        ),
        Err(err) => {
            if let Some(c) = device_model.msix {
                crate::serial_println!(
                    "[PHASE4] virtio msix SKIP reason={:?} table_bir={} table_off={:#x} pba_bir={} pba_off={:#x} grant_bar={:?}",
                    err, c.table_bir, c.table_offset, c.pba_bir, c.pba_offset,
                    device_model.mmio_bar()
                )
            } else {
                crate::serial_println!("[PHASE4] virtio msix SKIP reason={:?} cap=none", err)
            }
        }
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

/// Lane-08 IRQ stage-1: program the virtio-blk MSI-X capability so queue
/// completions arrive as a message-signalled delivery on
/// [`crate::virtio::msix::VIRTIO_BLK_VECTOR`], recovered by dispatch as
/// IRQ token [`veridian_shared::slot_layout::VIRTIO_BLK_IRQ_TOKEN`].
///
/// Sequence (VirtIO §4.1.4.5 + PCI §6.8.2), each step fail-open:
///
///   1. `claim_msix_token` — reserve the bookkeeping token BEFORE any
///      device state changes, so a refused claim never leaves a
///      programmed device pointing at an unclaimed token.
///   2. Table entry 0 in the granted BAR = `encode_entry(bsp_apic_id,
///      vector)` — address `0xFEE0_0000 | (apic << 12)`, unmasked.
///   3. `msix_config` (common +0x10) = 0 — config-change interrupts share
///      entry 0; a coalesced config wake is a spurious-wake the driver's
///      drain check absorbs.
///   4. Message Control RMW via ECAM — enable bit set, function mask
///      cleared. Delivery is inert until this lands; it is LAST.
///
/// `queue_msix_vector` is deliberately NOT written here: per VirtIO the
/// field belongs to the queue being programmed, and `setup_queue` writes
/// it before `queue_enable` on the syscall path — this function only
/// records the entry index via `set_msix_queue_vector`.
///
/// The MSI target address is NOT routed through the guest IOMMU: the
/// storage gate runs `intel-iommu,dma-translation=on` with no interrupt
/// remapping, so `0xFEExxxxx` writes reach the LAPIC untranslated.
#[cfg(all(feature = "pci-program", feature = "iommu-program"))]
fn program_msix_queue0(
    device: &crate::virtio::transport::VirtioPciDevice,
    entry_cfg: &McfgEntry,
    bdf: crate::pci::device::Bdf,
    bar_phys: u64,
    grant_len: u64,
    handle: u64,
) -> Result<(), crate::virtio::msix::MsixError> {
    use crate::virtio::msix;

    // Compile-time-vs-contract assert: the vector must be exactly
    // IRQ_BASE + token so `interrupt_dispatch` recovers the token.
    if msix::VIRTIO_BLK_VECTOR
        != crate::arch::x86_64::pic::IRQ_BASE
            + veridian_shared::slot_layout::VIRTIO_BLK_IRQ_TOKEN as u8
    {
        return Err(msix::MsixError::ConfigWriteFailed);
    }

    let cap = device.msix.ok_or(msix::MsixError::NoCapability)?;
    let grant_bar = device
        .mmio_bar()
        .map_err(|_| msix::MsixError::TableBarNotGranted)?;
    let entry_off = msix::table_entry_in_grant(&cap, grant_bar, grant_len, 0)?;

    // Step 1 — claim before touching hardware.
    if !crate::syscall::abi::claim_msix_token(
        veridian_shared::slot_layout::VIRTIO_BLK_IRQ_TOKEN as u8,
    ) {
        return Err(msix::MsixError::ConfigWriteFailed);
    }

    // Step 2 — table entry 0. The BSP LAPIC id is read live (bits 31:24
    // of the ID register at 0xFEE0_0020); on the single-CPU storage
    // profile this is 0, but the live read keeps the encode honest on
    // any enumeration where it isn't.
    let bsp_apic_id = unsafe {
        let lapic = (0xFEE0_0020u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *const u32;
        (core::ptr::read_volatile(lapic) >> 24) as u8
    };
    let msg = msix::encode_entry(bsp_apic_id, msix::VIRTIO_BLK_VECTOR);
    for (i, dword) in msg.iter().enumerate() {
        crate::virtio::transport::mmio::write_bar32(
            bar_phys,
            (entry_off as u32) + (i as u32) * 4,
            *dword,
        )
        .map_err(|_| msix::MsixError::WindowUnmappable)?;
    }

    // Step 3 — config-change vector shares entry 0 (msix_config).
    let common = device
        .common_cfg
        .ok_or(msix::MsixError::NoCapability)?;
    crate::virtio::transport::mmio::write_bar16(bar_phys, common.offset + 0x10, 0)
        .map_err(|_| msix::MsixError::WindowUnmappable)?;

    // Step 4 — enable MSI-X: RMW the Message Control u16 inside the cap
    // dword (id + next-pointer live in the low half and are preserved).
    // A fresh dump is the read side — `read_config_u32` is ecam-private.
    let fresh = ecam::read_config_dump(entry_cfg, bdf);
    let cap_off = cap.cap_offset as usize;
    let cur = u32::from_le_bytes([
        fresh[cap_off],
        fresh[cap_off + 1],
        fresh[cap_off + 2],
        fresh[cap_off + 3],
    ]);
    let new_mc = msix::enable_message_control(((cur >> 16) & 0xFFFF) as u16);
    let new_dword = (cur & 0xFFFF) | ((new_mc as u32) << 16);
    ecam::write_config_u32(entry_cfg, bdf, cap.cap_offset as u16, new_dword)
        .map_err(|_| msix::MsixError::ConfigWriteFailed)?;

    // Record the routing for SYS_VIRTIO_SETUP_QUEUE. A refusal here is a
    // dead handoff entry — leave the token claimed (harmless without a
    // bind) but do not stamp the queue vector.
    crate::virtio::handoff::set_msix_queue_vector(handle, 0)
        .map_err(|_| msix::MsixError::ConfigWriteFailed)?;

    Ok(())
}

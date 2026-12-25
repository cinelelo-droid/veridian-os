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

/// Set once a recorded IOMMU fault for the blk device has been printed this
/// boot (single-shot observability latch). The READ_ISR door flips it.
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
    // R-MM-RRC-1-3 (a-mm-rrc-corr): a transient ECAM refusal is a
    // refusal — logged and the transport stays unprovisioned — never a
    // zero-filled dump parsed as "no caps".
    let Ok(config_dump) = ecam::read_config_dump(entry_cfg, dev.bdf) else {
        crate::serial_println!("[PHASE4] virtio transport FAIL reason=ecam-dump-refused");
        return;
    };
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
    // A refused map (TLB shootdown timeout) is a refusal, not a panic —
    // the transport stays unprovisioned.
    if crate::mm::vmm::map_mmio_region(bar_phys, 0x1_0000).is_err() {
        crate::serial_println!("[PHASE4] virtio-pci BAR window refused — transport not provisioned");
        return;
    }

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
        .register_device(
            crate::platform::device_tree::PlatformDevice::new(
                broker_device_id,
                crate::platform::device_tree::DeviceType::Generic(0),
                crate::platform::attributes::DeviceCapabilities::from_bits(0),
                declared_irq,
            )
            // plat-wire / F-PLAT-REV-1-1: the selftest manifest's
            // `PciMsi{_,0}` primary is a fabrication — no config-space
            // capability evidence stands behind it, so it carries the
            // synthetic witness like the DMAR join's placeholder.
            .with_synthetic_interrupt_source()
            // F-PLT-1: `deliver_mmio` binds the grant to a declared
            // `mmio_windows()` entry -- the cfg-dump BAR the selftest
            // probed IS this device's declared MMIO window.
            .try_with_mmio_window(bar_phys, 0x1_0000)
            .expect("[PHASE4] broker manifest mmio window invalid"),
        )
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
            broker.release_provisioned(broker_session);
            return;
        }
    };
    let dom_id = match crate::platform::broker::authority::DmaDomainId::new(1) {
        Ok(id) => id,
        Err(err) => {
            crate::serial_println!("[PHASE4] broker provision FAILED reason=dom-id {:?}", err);
            broker.release_provisioned(broker_session);
            return;
        }
    };
    let dom_gen = crate::platform::broker::authority::DmaDomainGeneration::initial();
    let dom_token = crate::platform::broker::authority::DmaDomainToken::new(dom_id, dom_gen);

    let att_id = match crate::platform::broker::authority::DeviceAttachmentId::new(1) {
        Ok(id) => id,
        Err(err) => {
            crate::serial_println!("[PHASE4] broker provision FAILED reason=att-id {:?}", err);
            broker.release_provisioned(broker_session);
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
            broker.release_provisioned(broker_session);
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
            broker.release_provisioned(broker_session);
            return;
        }
    };
    // Manager-bound authority (<8 ranges, IOMMU gate).
    let mgr_auth = match build_manager_authority() {
        Ok(a) => a,
        Err(reason) => {
            crate::serial_println!("[PHASE4] broker provision FAILED reason={}", reason);
            broker.release_provisioned(broker_session);
            return;
        }
    };

    let domain = match crate::iommu::open_authorized_domain(mgr_auth) {
        Ok(d) => d,
        Err(err) => {
            crate::serial_println!("[PHASE4] broker provision FAILED reason=domain {:?}", err);
            broker.release_provisioned(broker_session);
            return;
        }
    };

    if let Err(err) = crate::iommu::attach_and_program_device(domain, dev.bdf) {
        crate::serial_println!(
            "[PHASE4] broker provision FAILED reason=attach-context {:?}",
            err
        );
        // 26.10b (F-11): every early return past `provision_device` ends
        // the session through release_provisioned — a dropped
        // ProvisionedState DriverSession panics on drop (the observed
        // intremap=on cascade), so failure here fails soft, never halts.
        broker.release_provisioned(broker_session);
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
            broker.release_provisioned(broker_session);
            return;
        }
    };
    // The MMIO grant is now carried by the handoff entry; the broker
    // session exits via release_provisioned — the F-11 legal exit for a
    // ProvisionedState session that is never bound (revoke_device covers
    // Bound/Active only).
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

/// 38.2b (P38-R4 flag-1 disposition): claim-facing handoff registration
/// for the virtio endpoints the inventory names but the selftest's own
/// vblk path never registered. `entry_index_for_bdf` (P26-R4) is the
/// claim plan's only handle oracle — a PCI-BDF target with no ACTIVE
/// entry mints the tagged-inert handle, and every attach/detach door
/// then refuses `VirtioDevice entry not found` before any gate runs
/// (the 38.2 ptgpu posture: virtio-gpu/keyboard/tablet @ 00:04/05/06.0
/// all resolved the typed refusal verbatim). This pass extends the
/// SAME registration mechanism — real ECAM capability parse, a
/// broker-issued MMIO grant bounded by the inventory's authored BAR
/// window, a broker-issued DMA authority — to every OTHER virtio
/// endpoint carrying a `DeviceId::Pci` record. No IOMMU attach, no G3
/// window authority, no queue arm here: the claim-side
/// `SYS_DMA_ATTACH_DEVICE` runs the §5.1 IRTE gate, the §6.5 policy
/// verdict and the context program itself (its `set_iommu_domain_for_bdf`
/// stamps the entry's DID on success), and detach rides the same doors.
/// Silent by design — one kernel image serves every init profile and an
/// unclaimed entry is inert; a device that fails any leg is skipped, so
/// its attach keeps the honest entry-not-found refusal rather than a
/// half-registered entry.
#[cfg(all(feature = "pci-program", feature = "iommu-program"))]
pub fn register_claim_facing_virtio(mcfg_entries: &[McfgEntry], topology: &PciTopology) {
    let Some(tree) = crate::platform::wiring::PHASE2_STATE
        .get()
        .map(|state| &state.device_tree)
    else {
        return;
    };
    for dev in &topology.devices {
        // The vblk scan's vendor/class predicate minus the block class
        // `run_boot_test` itself registers — every other virtio kind.
        let is_virtio = dev.bdf.bus == 0
            && (dev.vendor_id == crate::virtio::transport::VIRTIO_PCI_VENDOR_ID
                || (dev.device_id >= 0x1000 && dev.device_id <= 0x107f));
        if !is_virtio {
            continue;
        }
        let is_block = dev.device_id
            == crate::virtio::transport::VIRTIO_PCI_DEVICE_ID_BLOCK
            || dev.device_id
                == crate::virtio::transport::VIRTIO_PCI_DEVICE_ID_BLOCK_TRANSITIONAL;
        if is_block {
            continue;
        }
        // Claim-addressable only: the claim names its target through a
        // `DeviceId::Pci` record in the frozen inventory — a virtio
        // endpoint the inventory cannot name is unclaimable and stays
        // out of the table (entry-not-found stays its honest posture).
        let Some(pci_bdf) = crate::platform::interrupt::PciBdf::new(
            dev.bdf.segment,
            dev.bdf.bus,
            dev.bdf.device,
            dev.bdf.function,
        )
        .ok() else {
            continue;
        };
        let Some(record) =
            tree.device(&crate::platform::device_tree::DeviceId::Pci(pci_bdf))
        else {
            continue;
        };
        // Registration is per-BDF idempotent — skip a live entry rather
        // than mint a second row for the same device.
        if crate::virtio::handoff::entry_index_for_bdf(dev.bdf).is_some() {
            continue;
        }
        let Some(entry_cfg) = ecam::mcfg_entry_for_bus(mcfg_entries, dev.bdf.bus) else {
            continue;
        };
        // Memory space + Bus Mastering — the same command posture the
        // vblk path sets; a device the claim datapath may drive cannot
        // sit with decode/mastering masked.
        if ecam::write_config_u32(entry_cfg, dev.bdf, 0x04, 0x0000_0007).is_err() {
            continue;
        }
        let mut device_model = crate::virtio::transport::VirtioPciDevice::new(
            dev.bdf,
            dev.vendor_id,
            dev.device_id,
        );
        // R-MM-RRC-1-3 (a-mm-rrc-corr): a transient ECAM refusal skips
        // the entry (it stays unprovisioned) — never parsed as absent.
        let Ok(config_dump) = ecam::read_config_dump(entry_cfg, dev.bdf) else {
            continue;
        };
        if device_model.parse_capabilities(&config_dump).is_err() {
            continue;
        }
        let Some(common_cap) = device_model.common_cfg else {
            continue;
        };
        let bar_phys = bar_base_from_dump(&config_dump, common_cap.bar);
        if bar_phys == 0 {
            continue;
        }
        // The grant's honest extent: the bytes of the authored MMIO
        // window AT or ABOVE the cfg BAR — F-VIRT-REV-1-7: a window
        // starting below `bar_phys` must claim only `end - bar_phys`,
        // never the full span (the excess mapped bytes below the BAR
        // would silently extend the grant the caller asked for).
        let Some(bar_len) = record
            .resources()
            .mmio_windows()
            .find(|w| w.phys() <= bar_phys && bar_phys < w.end())
            .map(|w| w.end() - bar_phys)
        else {
            continue;
        };
        // Wire the BAR pages before any entry-recorded MMIO is live —
        // the vblk path's direct-map argument verbatim. A refused map
        // (TLB shootdown timeout) skips the entry rather than panicking.
        if crate::mm::vmm::map_mmio_region(bar_phys, bar_len).is_err() {
            continue;
        }

        // The S6 recipe verbatim, minus the selftest's own attach legs:
        // manifest-declared device → provisioned session →
        // deliver_mmio (lifecycle + range + global non-overlap) → grant
        // → entry — with the session's own broker-issued DMA authority
        // carried by the record (the claim's domain mints run through
        // `SYS_DMA_ATTACH_DEVICE`, not this authority).
        let broker_device_id = crate::platform::device_tree::DeviceId::platform(
            0,
            (dev.bdf.bus as u64) << 16
                | (dev.bdf.device as u64) << 8
                | dev.bdf.function as u64,
        );
        let mut broker_manifest = crate::platform::broker::PlatformManifest::new();
        let declared_irq = crate::platform::interrupt::InterruptSource::PciMsi {
            bdf: pci_bdf,
            message: 0,
        };
        // F-PLT-1: `deliver_mmio` binds the grant to a declared window
        // -- the tree record's authored MMIO window above the cfg BAR
        // is the extent this manifest declares for the device.
        let Ok(broker_device) = crate::platform::device_tree::PlatformDevice::new(
            broker_device_id,
            crate::platform::device_tree::DeviceType::Generic(0),
            crate::platform::attributes::DeviceCapabilities::from_bits(0),
            declared_irq,
        )
        // plat-wire / F-PLAT-REV-1-1: same fabricated `PciMsi{_,0}`
        // primary -- the synthetic witness marks it as no capability
        // evidence stands behind it.
        .with_synthetic_interrupt_source()
        .try_with_mmio_window(bar_phys, bar_len) else {
            continue;
        };
        if broker_manifest.register_device(broker_device).is_err() {
            continue;
        }
        let mut broker = crate::platform::broker::DeviceBroker::new(&broker_manifest);
        let mut session = match broker.provision_device::<16>(broker_device_id) {
            Ok(s) => s,
            Err(_) => continue,
        };
        let mmio_grant = match broker.deliver_mmio(broker_device_id, bar_phys, bar_len) {
            Ok(g) => g,
            Err(_) => {
                broker.release_provisioned(session);
                continue;
            }
        };
        if session.receive_mmio(mmio_grant).is_err() {
            broker.release_provisioned(session);
            continue;
        }
        let authority = *session.bundle().dma_authority();
        // TableFull or any table error: skip — the entry's absence keeps
        // the typed refusal (never a half-row).
        if crate::virtio::handoff::register_device(device_model, authority, mmio_grant, dev.bdf)
            .is_err()
        {
            broker.release_provisioned(session);
            continue;
        }
        broker.release_provisioned(session);
    }
}

/// G3: resolve a BAR base from the *live* config dump (same authoritative
/// bytes the vendor-capability parser consumed), not from the probe-time
/// topology cache. Handles 64-bit memory BARs (upper dword in the next slot).
#[cfg(feature = "pci-program")]
pub(super) fn bar_base_from_dump(config_dump: &[u8; 256], want_bar: u8) -> u64 {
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
        // (OVMF assigns the q35 virtio-modern BAR above 4 GiB). Only
        // BAR0..=BAR4 can carry a high dword — at index 5 the "next
        // slot" is CardBus/ROM, so the 64-bit leg is unresolvable
        // (A-VIRT-1-7).
        if want_bar > 4 {
            return 0;
        }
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

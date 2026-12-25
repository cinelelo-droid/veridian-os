//! Boot-time provisioning of the virtio-net function netd claims.
//!
//! The NIC gets what `boot_selftest::run_boot_test` gives virtio-blk: an
//! IOMMU domain of its own whose authority covers exactly one DMA window
//! (`shared::netd_contract`), a broker-issued MMIO grant and a handoff
//! entry. Nothing is driven here. Ring 3 reaches the device only through
//! the caps `SYS_DEVICE_CLAIM` delivers, and until netd maps its window
//! every DMA of the device faults in the empty domain.
//!
//! Without the device this is a silent no-op, so a boot without a NIC is
//! unchanged. Runs before `register_claim_facing_virtio`, which skips a BDF
//! that already has an entry.

use crate::acpi::mcfg::McfgEntry;
use crate::pci::{ecam, topology::PciTopology};
use crate::platform::broker::authority as auth;
use crate::platform::device_tree::{DeviceId, DeviceType, PlatformDevice};
use crate::virtio::{handoff, transport};
use veridian_shared::netd_contract as nc;

pub fn provision_virtio_net(mcfg_entries: &[McfgEntry], topology: &PciTopology) {
    let Some(dev) = topology.devices.iter().find(|d| {
        let record = (d.bdf.bus as u64) << 16 | (d.bdf.device as u64) << 11 | (d.bdf.function as u64) << 8;
        d.bdf.segment == 0
            && record == nc::NETD_PCI_RECORD_ID
            && d.vendor_id == nc::NETD_PCI_VENDOR
            && d.device_id == nc::NETD_PCI_DEVICE
    }) else {
        return;
    };
    match provision(mcfg_entries, dev.bdf) {
        Ok(handle) => crate::serial_println!("[NET] virtio-net provisioned handle={}", handle),
        Err(reason) => crate::serial_println!("[NET] virtio-net not provisioned reason={}", reason),
    }
}

fn provision(mcfg_entries: &[McfgEntry], bdf: crate::pci::device::Bdf) -> Result<u64, &'static str> {
    let pci_bdf = crate::platform::interrupt::PciBdf::new(bdf.segment, bdf.bus, bdf.device, bdf.function)
        .map_err(|_| "bdf")?;
    let tree = crate::platform::wiring::PHASE2_STATE
        .get()
        .map(|state| &state.device_tree)
        .ok_or("no-inventory")?;
    let record = tree.device(&DeviceId::Pci(pci_bdf)).ok_or("no-record")?;
    let entry_cfg = ecam::mcfg_entry_for_bus(mcfg_entries, bdf.bus).ok_or("ecam-entry-absent")?;
    // Memory space + bus mastering, INTx off (netd polls). DMA stays
    // confined by the IOMMU domain attached below.
    ecam::write_config_u32(entry_cfg, bdf, 0x04, 0x0000_0406).map_err(|_| "command-write")?;
    let config = ecam::read_config_dump(entry_cfg, bdf).map_err(|_| "ecam-dump")?;
    let mut model = transport::VirtioPciDevice::new(bdf, nc::NETD_PCI_VENDOR, nc::NETD_PCI_DEVICE);
    model.parse_capabilities(&config).map_err(|_| "cap-parse")?;
    let common = model.common_cfg.ok_or("no-common-cfg")?;
    let bar_phys = super::boot_selftest::bar_base_from_dump(&config, common.bar);
    if bar_phys == 0 {
        return Err("bar-absent");
    }
    // The grant is the declared window from the cfg BAR up, never more.
    let bar_len = record
        .resources()
        .mmio_windows()
        .find(|w| w.phys() <= bar_phys && bar_phys < w.end())
        .map(|w| w.end() - bar_phys)
        .ok_or("bar-undeclared")?;
    crate::mm::vmm::map_mmio_region(bar_phys, bar_len).map_err(|_| "bar-map")?;

    let broker_id = DeviceId::platform(
        0,
        (bdf.bus as u64) << 16 | (bdf.device as u64) << 8 | bdf.function as u64,
    );
    let declared = PlatformDevice::new(
        broker_id,
        DeviceType::Generic(0),
        crate::platform::attributes::DeviceCapabilities::from_bits(0),
        crate::platform::interrupt::InterruptSource::PciMsi { bdf: pci_bdf, message: 0 },
    )
    // Same fabricated interrupt primary as the virtio-blk recipe: no
    // capability evidence stands behind it, so it says so.
    .with_synthetic_interrupt_source()
    .try_with_mmio_window(bar_phys, bar_len)
    .map_err(|_| "manifest-window")?;
    let mut manifest = crate::platform::broker::PlatformManifest::new();
    manifest.register_device(declared).map_err(|_| "manifest")?;
    let mut broker = crate::platform::broker::DeviceBroker::new(&manifest);
    let mut session = broker.provision_device::<16>(broker_id).map_err(|_| "provision")?;
    let result = grant_and_register(&mut broker, &mut session, broker_id, model, bdf, bar_phys, bar_len);
    // A dropped provisioned session panics; release it on every path.
    broker.release_provisioned(session);
    result
}

fn grant_and_register(
    broker: &mut crate::platform::broker::DeviceBroker<'_>,
    session: &mut crate::platform::broker::DriverSession<16, crate::platform::broker::ProvisionedState>,
    broker_id: DeviceId,
    model: transport::VirtioPciDevice,
    bdf: crate::pci::device::Bdf,
    bar_phys: u64,
    bar_len: u64,
) -> Result<u64, &'static str> {
    let grant = broker
        .deliver_mmio(broker_id, bar_phys, bar_len)
        .map_err(|_| "deliver-mmio")?;
    session.receive_mmio(grant).map_err(|_| "receive-mmio")?;

    // The user-syscall gate and the IOMMU gate each hold an authority; both
    // name the same single window.
    let table_auth = window_authority::<16>()?;
    let domain = crate::iommu::open_authorized_domain(window_authority::<8>()?).map_err(|_| "domain")?;
    crate::iommu::attach_and_program_device(domain, bdf).map_err(|_| "attach")?;
    let handle = handoff::register_device(model, table_auth, grant, bdf).map_err(|_| "register")?;
    handoff::set_iommu_domain(handle, domain).map_err(|_| "set-domain")?;
    Ok(handle)
}

/// A DMA authority over exactly netd's window, for a domain/attachment
/// distinct from virtio-blk's (id 1).
fn window_authority<const N: usize>() -> Result<auth::DmaDomainAuthority<N>, &'static str> {
    let mem = auth::MemoryDomainId::allocate().map_err(|_| "mem-id")?;
    let token = auth::DmaDomainToken::new(
        auth::DmaDomainId::new(2).map_err(|_| "dom-id")?,
        auth::DmaDomainGeneration::initial(),
    );
    let generation = auth::DeviceAttachmentGeneration::initial();
    let attachment = auth::DeviceAttachmentToken::new(
        auth::DeviceAttachmentId::new(2).map_err(|_| "att-id")?,
        generation,
        generation,
        token,
        auth::DeviceIdentity::new(nc::NETD_PCI_VENDOR as u64, nc::NETD_PCI_DEVICE as u64)
            .map_err(|_| "identity")?,
    );
    let mut authority = auth::DmaDomainAuthority::<N>::new(mem, token, attachment).map_err(|_| "authority")?;
    authority
        .add_range(
            nc::NETD_DMA_IOVA_BASE,
            nc::NETD_DMA_WINDOW_LEN,
            auth::DmaPermissions { read: true, write: true },
            auth::DmaBufferKind::Pinned,
        )
        .map_err(|_| "range")?;
    Ok(authority)
}

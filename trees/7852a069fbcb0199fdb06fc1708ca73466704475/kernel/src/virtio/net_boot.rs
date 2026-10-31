//! # VirtIO-Net boot bring-up (lane-08 MVP)
//!
//! Kernel-side virtio-net driver executed once during boot, mirroring the
//! `boot_selftest` virtio-blk path end-to-end through the same machinery:
//!
//!   PCI topology probe → ECAM command enable → vendor-cap parse →
//!   broker manifest/provision/`deliver_mmio` grant over the register BAR
//!   → `open_authorized_domain` + `attach_and_program_device` (VT-d
//!   context for the *second* BDF — same entry point as blk) → PMM-backed
//!   DMA window mapped IOVA→HPA via `map_domain_iova` → device reset /
//!   status / feature negotiation (VERSION_1 + IOMMU_PLATFORM + MAC +
//!   STATUS only — checksum offloads never requested) → split-ring
//!   rx0/tx1 programming → MAC readout → posted rx buffers → ARP-request
//!   tx → bounded used-ring polls.
//!
//! Marker contract (serial):
//!   `[NET] virtio-net device not present: SKIP`   — absent device, clean
//!   `[NET] virtio-net found mac=xx:xx:…`          — negotiated MAC
//!   `[NET] tx ok`                                 — ARP request completed
//!   `[NET] rx n=<count> proto=0x<ethtype>`        — ≥1 frame received
//!   `[NET] FAIL reason=<tag>`                     — fail-closed exit
//!
//! Deliberate scope cuts (see `virtio::net`): no offload bits, no
//! MSI-X for net queues (polling path only — honest limitation), no
//! handoff-table registration (no ring-3 net consumer exists yet; the
//! device never enters `VIRTIO_DEVICES`, so no syscall can reach it).

#[cfg(all(feature = "pci-program", feature = "iommu-program"))]
mod imp {
    use crate::acpi::mcfg::McfgEntry;
    use crate::pci::{ecam, topology::PciTopology};
    use crate::virtio::{net, transport};
    use crate::virtio::transport::{mmio, VirtioPciDevice};

    /// Bounded used-ring poll iterations (tx). TCG makes a fixed cycle
    /// count the honest bound — the same order of magnitude the blk
    /// driver uses per request.
    const TX_POLL_ITERS: u32 = 50_000_000;
    /// Bounded used-ring poll iterations (rx): SLIRP answers the ARP
    /// request promptly, but under TCG both guest and emulation share a
    /// host thread — give the reply a generous window.
    const RX_POLL_ITERS: u32 = 400_000_000;
    /// Rx doorbell re-kick cadence inside the poll loop. QEMU delivers a
    /// queued rx packet into the posted ring only when the rx queue is
    /// kicked (`virtio_net_flush_queued_packets` runs on queue notify);
    /// a packet that arrived between kicks waits for the next one. Under
    /// TCG each doorbell MMIO write is also a vmexit that yields the vCPU
    /// thread to QEMU's iothread — the only scheduling the reply path
    /// gets — so a sparse cadence stretches the proof by whole seconds
    /// per miss (observed: 10M → ~4 min). 200k keeps delivery latency
    /// near zero while the extra doorbells stay far below 1% of the poll
    /// bound (2000 writes of 2 bytes each).
    const RX_REKICK_INTERVAL: u32 = 200_000;
    /// Poll iterations granted after the last observed completion so the
    /// co-arriving replies (ARP reply + DHCPOFFER land within µs of each
    /// other at the device) can still count toward `rx n=` before the
    /// proof exits.
    const RX_DRAIN_ITERS: u32 = 2_000_000;

    /// Descriptor flag: buffer is device-writable (VirtIO §2.8.1).
    /// (`DESC_F_NEXT` is not needed — every posted rx buffer and the tx
    /// chain each occupy a single descriptor.)
    const DESC_F_WRITE: u16 = 2;

    /// Volatile write helpers into the kernel-mapped DMA window
    /// (`DIRECT_MAP_OFFSET`-translated PMM frames). The device reads/writes
    /// these same bytes through the IOVA mapping — plain volatile
    /// load/store, matching the ring-3 blk driver's window writes.
    unsafe fn w8(base: u64, off: u64, v: u8) {
        unsafe { core::ptr::write_volatile((base + off) as *mut u8, v) };
    }
    unsafe fn w16(base: u64, off: u64, v: u16) {
        unsafe { core::ptr::write_volatile((base + off) as *mut u16, v.to_le()) };
    }
    unsafe fn w32(base: u64, off: u64, v: u32) {
        unsafe { core::ptr::write_volatile((base + off) as *mut u32, v.to_le()) };
    }
    unsafe fn w64(base: u64, off: u64, v: u64) {
        unsafe { core::ptr::write_volatile((base + off) as *mut u64, v.to_le()) };
    }
    unsafe fn r16(base: u64, off: u64) -> u16 {
        u16::from_le(unsafe { core::ptr::read_volatile((base + off) as *const u16) })
    }
    unsafe fn r8(base: u64, off: u64) -> u8 {
        unsafe { core::ptr::read_volatile((base + off) as *const u8) }
    }
    unsafe fn r32(base: u64, off: u64) -> u32 {
        u32::from_le(unsafe { core::ptr::read_volatile((base + off) as *const u32) })
    }

    /// Resolve a BAR base from the live config dump (64-bit BARs carry
    /// their upper dword in the next slot) — mirrors the blk helper.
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
            let high = read_dword(want_bar as usize + 1) as u64;
            (high << 32) | low
        } else {
            low
        }
    }

    /// Broker-issued DMA-domain authority covering exactly the net window
    /// — the same `build_manager_authority` shape the blk path uses, with
    /// the net device's identity/ids (domain 2 / attachment 2; blk used
    /// 1/1) and the `NET_DMA_IOVA_BASE..+LEN` range as the only
    /// authorized IOVA span.
    fn build_net_authority() -> Result<
        crate::platform::broker::authority::DmaDomainAuthority<8>,
        &'static str,
    > {
        use crate::platform::broker::authority::{
            DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken,
            DeviceIdentity, DmaBufferKind, DmaDomainAuthority, DmaDomainGeneration,
            DmaDomainId as BrokerDomainId, DmaDomainToken, DmaPermissions, MemoryDomainId,
        };

        let mem_id = MemoryDomainId::allocate().map_err(|_| "mem-id")?;
        let dom_id = BrokerDomainId::new(2).map_err(|_| "dom-id")?;
        let dom_token = DmaDomainToken::new(dom_id, DmaDomainGeneration::initial());
        let attachment = DeviceAttachmentToken::new(
            DeviceAttachmentId::new(2).map_err(|_| "att-id")?,
            DeviceAttachmentGeneration::initial(),
            DeviceAttachmentGeneration::initial(),
            dom_token,
            DeviceIdentity::new(0x1af4, net::VIRTIO_PCI_DEVICE_ID_NET as u64)
                .map_err(|_| "identity")?,
        );
        let mut authority =
            DmaDomainAuthority::<8>::new(mem_id, dom_token, attachment)
                .map_err(|_| "authority-new")?;
        authority
            .add_range(
                net::NET_DMA_IOVA_BASE,
                net::NET_DMA_WINDOW_LEN,
                DmaPermissions {
                    read: true,
                    write: true,
                },
                DmaBufferKind::Pinned,
            )
            .map_err(|_| "add-range")?;
        Ok(authority)
    }

    /// Program one split queue (index, size, ring IOVAs, no MSI-X vector).
    fn program_queue(
        bar_phys: u64,
        common_off: u32,
        index: u16,
        size: u16,
        desc: u64,
        avail: u64,
        used: u64,
    ) -> Result<u16, transport::TransportError> {
        mmio::setup_queue(
            bar_phys,
            common_off,
            index,
            size,
            crate::virtio::msix::queue_msix_word(None),
            desc,
            avail,
            used,
        )
    }

    /// Doorbell write through the notify capability. `notify_bar_phys`
    /// is the granted BAR's base (all QEMU virtio caps share the BAR,
    /// proven by `mmio_bar()`); `off` is the cap offset + queue_notify_off
    /// × multiplier computed by `compute_notify_offset`.
    fn notify(notify_bar_phys: u64, off: u64, queue_idx: u16) -> Result<(), transport::TransportError> {
        mmio::notify_queue(notify_bar_phys, off, queue_idx)
    }

    /// The whole kernel-side bring-up. Every failure path prints
    /// `[NET] FAIL reason=<tag>` and returns — the boot continues
    /// regardless; nothing here may panic or wedge.
    pub fn run(mcfg_entries: &[McfgEntry], topology: &PciTopology) {
        // ── 1. Probe: first virtio-net function anywhere in the topology.
        let net_dev = topology.devices.iter().find(|dev| {
            dev.vendor_id == transport::VIRTIO_PCI_VENDOR_ID
                && (dev.device_id == net::VIRTIO_PCI_DEVICE_ID_NET
                    || dev.device_id == net::VIRTIO_PCI_DEVICE_ID_NET_TRANSITIONAL)
        });
        let Some(dev) = net_dev else {
            crate::serial_println!("[NET] virtio-net device not present: SKIP");
            return;
        };
        crate::serial_println!(
            "[NET] device found bdf={:?} vendor={:04x} device={:04x}",
            dev.bdf,
            dev.vendor_id,
            dev.device_id
        );

        let Some(entry_cfg) = ecam::mcfg_entry_for_bus(mcfg_entries, dev.bdf.bus) else {
            crate::serial_println!("[NET] FAIL reason=ecam-entry-absent");
            return;
        };
        if ecam::write_config_u32(entry_cfg, dev.bdf, 0x04, 0x0000_0007).is_err() {
            crate::serial_println!("[NET] FAIL reason=command-write");
            return;
        }

        let mut device_model = VirtioPciDevice::new(dev.bdf, dev.vendor_id, dev.device_id);
        let config_dump = ecam::read_config_dump(entry_cfg, dev.bdf);
        if let Err(err) = device_model.parse_capabilities(&config_dump) {
            crate::serial_println!("[NET] FAIL reason=cap-parse {:?}", err);
            return;
        }
        let Some(common_cap) = device_model.common_cfg else {
            crate::serial_println!("[NET] FAIL reason=no-common-cfg");
            return;
        };
        // Every runtime-dereferenced cap must name the same BAR (single
        // register-grant model — the blk contract).
        if device_model.mmio_bar().is_err() {
            crate::serial_println!("[NET] FAIL reason=divergent-cap-bars");
            return;
        }
        let Some(device_cfg_cap) = device_model.device_cfg else {
            crate::serial_println!("[NET] FAIL reason=no-device-cfg");
            return;
        };
        let Some(notify_cap) = device_model.notify_cfg else {
            crate::serial_println!("[NET] FAIL reason=no-notify-cfg");
            return;
        };
        let bar_phys = bar_base_from_dump(&config_dump, common_cap.bar);
        if bar_phys == 0 {
            crate::serial_println!("[NET] FAIL reason=bar-absent");
            return;
        }
        crate::mm::vmm::map_mmio_region(bar_phys, 0x1_0000);
        crate::serial_println!("[NET] virtio-pci transport initialized");

        // ── 2. Broker grant over the register BAR (same flow as blk).
        let broker_device_id = crate::platform::device_tree::DeviceId::platform(
            0,
            (dev.bdf.bus as u64) << 16
                | (dev.bdf.device as u64) << 8
                | dev.bdf.function as u64,
        );
        let mut broker_manifest = crate::platform::broker::PlatformManifest::new();
        let declared_irq = crate::platform::interrupt::InterruptSource::PciMsi {
            bdf: match crate::platform::interrupt::PciBdf::new(
                dev.bdf.segment,
                dev.bdf.bus,
                dev.bdf.device,
                dev.bdf.function,
            ) {
                Ok(b) => b,
                Err(_) => {
                    crate::serial_println!("[NET] FAIL reason=bad-bdf");
                    return;
                }
            },
            message: 0,
        };
        if broker_manifest
            .register_device(crate::platform::device_tree::PlatformDevice::new(
                broker_device_id,
                crate::platform::device_tree::DeviceType::Generic(0),
                crate::platform::attributes::DeviceCapabilities::from_bits(0),
                declared_irq,
            ))
            .is_err()
        {
            crate::serial_println!("[NET] FAIL reason=manifest-register");
            return;
        }
        let mut broker = crate::platform::broker::DeviceBroker::new(&broker_manifest);
        let mut broker_session = match broker.provision_device::<16>(broker_device_id) {
            Ok(s) => s,
            Err(err) => {
                crate::serial_println!("[NET] FAIL reason=provision {:?}", err);
                return;
            }
        };
        let mmio_grant = match broker.deliver_mmio(broker_device_id, bar_phys, 0x1_0000) {
            Ok(g) => g,
            Err(err) => {
                crate::serial_println!("[NET] FAIL reason=deliver-mmio {:?}", err);
                broker.release_provisioned(broker_session);
                return;
            }
        };
        if broker_session.receive_mmio(mmio_grant).is_err() {
            crate::serial_println!("[NET] FAIL reason=receive-mmio");
            broker.release_provisioned(broker_session);
            return;
        }
        broker.release_provisioned(broker_session);
        crate::serial_println!(
            "[NET] broker MMIO grant issued base={:#x} len={:#x}",
            mmio_grant.base(),
            mmio_grant.length()
        );
        let bar_phys = mmio_grant.base();

        // ── 3. VT-d: authorized domain + context for the net BDF.
        // Identical entry points as the blk attach — `attach_and_program_device`
        // routes any BDF through the domain's second-level tables.
        let mgr_auth = match build_net_authority() {
            Ok(a) => a,
            Err(reason) => {
                crate::serial_println!("[NET] FAIL reason=authority-{}", reason);
                return;
            }
        };
        let domain = match crate::iommu::open_authorized_domain(mgr_auth) {
            Ok(d) => d,
            Err(err) => {
                crate::serial_println!("[NET] FAIL reason=domain {:?}", err);
                return;
            }
        };
        if let Err(err) = crate::iommu::attach_and_program_device(domain, dev.bdf) {
            crate::serial_println!("[NET] FAIL reason=attach-context {:?}", err);
            return;
        }

        // ── 4. DMA window: one PMM block, mapped IOVA→HPA in the domain.
        let Some(hpa) = crate::mm::pmm::PMM
            .lock()
            .allocate(net::NET_DMA_ORDER)
        else {
            crate::serial_println!("[NET] FAIL reason=pmm-alloc");
            return;
        };
        if let Err(err) = crate::iommu::map_domain_iova(
            domain,
            crate::iommu::Iova(net::NET_DMA_IOVA_BASE),
            crate::iommu::Hpa(hpa.as_u64()),
            net::NET_DMA_WINDOW_LEN,
            crate::iommu::DmaPerms {
                read: true,
                write: true,
            },
        ) {
            crate::serial_println!("[NET] FAIL reason=iova-map {:?}", err);
            return;
        }
        let win_virt = hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET;
        // Zero the entire window before the device can observe it.
        unsafe {
            core::ptr::write_bytes(win_virt as *mut u8, 0, net::NET_DMA_WINDOW_LEN as usize);
        }
        crate::serial_println!(
            "[NET] dma window hpa={:#x} iova={:#x} len={:#x}",
            hpa.as_u64(),
            net::NET_DMA_IOVA_BASE,
            net::NET_DMA_WINDOW_LEN
        );

        // ── 5. Device init: reset → ACK → DRIVER → features → FEATURES_OK.
        let common_off = common_cap.offset;
        if mmio::reset_device(bar_phys, common_off).is_err()
            || mmio::set_device_status(bar_phys, common_off, 0x01).is_err()
            || mmio::set_device_status(bar_phys, common_off, 0x03).is_err()
        {
            crate::serial_println!("[NET] FAIL reason=status-init");
            return;
        }
        let offered = match mmio::read_device_features(bar_phys, common_off) {
            Ok(f) => f,
            Err(_) => {
                crate::serial_println!("[NET] FAIL reason=feat-read");
                return;
            }
        };
        let accepted = match net::negotiate_net_features(offered) {
            Ok(a) => a,
            Err(err) => {
                crate::serial_println!("[NET] FAIL reason=negotiate {:?}", err);
                return;
            }
        };
        if mmio::write_driver_features(bar_phys, common_off, accepted).is_err()
            || mmio::set_device_status(bar_phys, common_off, 0x0B).is_err()
        {
            crate::serial_println!("[NET] FAIL reason=feat-write");
            return;
        }
        // FEATURES_OK must stick — a device that refuses negotiation
        // clears it on readback (VirtIO §3.1.1).
        match mmio::get_device_status(bar_phys, common_off) {
            Ok(s) if s & 0x08 != 0 => {}
            _ => {
                crate::serial_println!("[NET] FAIL reason=features-ok-rejected offered={:#x}", offered);
                return;
            }
        }
        let num_queues = match mmio::read_num_queues(bar_phys, common_off) {
            Ok(n) => n,
            Err(_) => {
                crate::serial_println!("[NET] FAIL reason=num-queues");
                return;
            }
        };
        if num_queues < 2 {
            crate::serial_println!("[NET] FAIL reason=queues-missing num={}", num_queues);
            return;
        }

        // ── 6. MAC readout (VIRTIO_NET_F_MAC negotiated): device_cfg+0..6.
        let mut mac = [0u8; 6];
        for (i, b) in mac.iter_mut().enumerate() {
            match mmio::read_bar8(bar_phys, device_cfg_cap.offset + i as u32) {
                Ok(v) => *b = v,
                Err(_) => {
                    crate::serial_println!("[NET] FAIL reason=mac-read");
                    return;
                }
            }
        }
        crate::serial_println!(
            "[NET] virtio-net found mac={:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
        );

        // ── 7. Queue programming (split rings, polling — msix word 0xFFFF).
        let rx_desc = net::NET_DMA_IOVA_BASE + net::RX_DESC_OFF;
        let rx_avail = net::NET_DMA_IOVA_BASE + net::RX_AVAIL_OFF;
        let rx_used = net::NET_DMA_IOVA_BASE + net::RX_USED_OFF;
        let tx_desc = net::NET_DMA_IOVA_BASE + net::TX_DESC_OFF;
        let tx_avail = net::NET_DMA_IOVA_BASE + net::TX_AVAIL_OFF;
        let tx_used = net::NET_DMA_IOVA_BASE + net::TX_USED_OFF;

        let rx_max = match mmio::select_queue(bar_phys, common_off, net::NET_RX_QUEUE) {
            Ok(m) => m,
            Err(_) => {
                crate::serial_println!("[NET] FAIL reason=rxq-select");
                return;
            }
        };
        let tx_max = match mmio::select_queue(bar_phys, common_off, net::NET_TX_QUEUE) {
            Ok(m) => m,
            Err(_) => {
                crate::serial_println!("[NET] FAIL reason=txq-select");
                return;
            }
        };
        if rx_max < net::NET_QUEUE_SIZE || tx_max < net::NET_QUEUE_SIZE {
            crate::serial_println!(
                "[NET] FAIL reason=queue-size rx_max={} tx_max={}",
                rx_max,
                tx_max
            );
            return;
        }

        let rx_notify_off = match program_queue(
            bar_phys, common_off, net::NET_RX_QUEUE, net::NET_QUEUE_SIZE,
            rx_desc, rx_avail, rx_used,
        ) {
            Ok(off) => off,
            Err(err) => {
                crate::serial_println!("[NET] FAIL reason=rxq-setup {:?}", err);
                return;
            }
        };
        let tx_notify_off = match program_queue(
            bar_phys, common_off, net::NET_TX_QUEUE, net::NET_QUEUE_SIZE,
            tx_desc, tx_avail, tx_used,
        ) {
            Ok(off) => off,
            Err(err) => {
                crate::serial_println!("[NET] FAIL reason=txq-setup {:?}", err);
                return;
            }
        };
        if mmio::set_device_status(bar_phys, common_off, 0x0F).is_err() {
            crate::serial_println!("[NET] FAIL reason=driver-ok");
            return;
        }
        crate::serial_println!("[NET] device status DRIVER_OK queues=2 size={}", net::NET_QUEUE_SIZE);
        // VIRTIO_NET_F_STATUS negotiated → cfg word 6..8 is link status
        // (1 = link up). Evidence for the honest-limitation report: a
        // link-down device would explain a permanently empty rx ring.
        if let Ok(link) = mmio::read_bar16(bar_phys, device_cfg_cap.offset + 6) {
            crate::serial_println!("[NET] link status={}", link);
        }

        let rx_doorbell = match device_model.compute_notify_offset(rx_notify_off) {
            Ok((bar, off)) if bar == notify_cap.bar => off,
            _ => {
                crate::serial_println!("[NET] FAIL reason=rx-notify-offset");
                return;
            }
        };
        let tx_doorbell = match device_model.compute_notify_offset(tx_notify_off) {
            Ok((bar, off)) if bar == notify_cap.bar => off,
            _ => {
                crate::serial_println!("[NET] FAIL reason=tx-notify-offset");
                return;
            }
        };

        // ── 8. Post rx buffers (desc[i] → buffer i, device-writable).
        unsafe {
            for i in 0..net::RX_POSTED {
                let d = win_virt + net::RX_DESC_OFF + (i as u64) * 16;
                w64(d, 0, net::rx_buf_iova(i));
                w32(d, 8, net::RX_BUF_LEN as u32);
                w16(d, 12, DESC_F_WRITE);
                w16(d, 14, 0);
            }
            // avail: flags=0, idx=RX_POSTED, ring[i]=i
            w16(win_virt, net::RX_AVAIL_OFF, 0);
            for i in 0..net::RX_POSTED {
                w16(win_virt, net::RX_AVAIL_OFF + 4 + (i as u64) * 2, i);
            }
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            w16(win_virt, net::RX_AVAIL_OFF + 2, net::RX_POSTED);
        }
        if notify(bar_phys, rx_doorbell, net::NET_RX_QUEUE).is_err() {
            crate::serial_println!("[NET] FAIL reason=rx-notify");
            return;
        }
        crate::serial_println!("[NET] rx buffers posted n={}", net::RX_POSTED);

        // ── 9. tx: two frames — an ARP "who-has 10.0.2.2" (canonical
        // spa=10.0.2.15 request SLIRP answers) and a broadcast DHCP
        // DISCOVER (SLIRP's built-in BOOTP server always answers with an
        // OFFER). Two descriptors, one avail publication — the rx proof
        // then has two independent reply paths.
        let arp = net::build_arp_request(&mac, net::SLIRP_GUEST_IP, net::SLIRP_GATEWAY_IP);
        let dhcp = net::build_dhcp_discover(&mac, 0x3903_F326);
        // Layout inside the tx region: [hdr0|arp] at +0, [hdr1|dhcp] at
        // +0x200 — each a self-contained single-descriptor payload.
        let tx1_off = net::TX_FRAME_OFF + 0x200;
        unsafe {
            for i in 0..net::VIRTIO_NET_HDR_LEN {
                w8(win_virt, net::TX_FRAME_OFF + i, 0);
                w8(win_virt, tx1_off + i, 0);
            }
            for (i, b) in arp.iter().enumerate() {
                w8(win_virt, net::TX_FRAME_OFF + net::VIRTIO_NET_HDR_LEN + i as u64, *b);
            }
            for (i, b) in dhcp.iter().enumerate() {
                w8(win_virt, tx1_off + net::VIRTIO_NET_HDR_LEN + i as u64, *b);
            }
            // desc0: ARP (hdr+frame, device-read).
            let d0 = win_virt + net::TX_DESC_OFF;
            w64(d0, 0, net::NET_DMA_IOVA_BASE + net::TX_FRAME_OFF);
            w32(d0, 8, (net::VIRTIO_NET_HDR_LEN + arp.len() as u64) as u32);
            w16(d0, 12, 0);
            w16(d0, 14, 0);
            // desc1: DHCP discover.
            let d1 = win_virt + net::TX_DESC_OFF + 16;
            w64(d1, 0, net::NET_DMA_IOVA_BASE + tx1_off);
            w32(d1, 8, (net::VIRTIO_NET_HDR_LEN + dhcp.len() as u64) as u32);
            w16(d1, 12, 0);
            w16(d1, 14, 0);
            w16(win_virt, net::TX_AVAIL_OFF, 0);
            w16(win_virt, net::TX_AVAIL_OFF + 4, 0); // ring[0] = desc 0
            w16(win_virt, net::TX_AVAIL_OFF + 6, 1); // ring[1] = desc 1
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            w16(win_virt, net::TX_AVAIL_OFF + 2, 2); // idx = 2
        }
        if notify(bar_phys, tx_doorbell, net::NET_TX_QUEUE).is_err() {
            crate::serial_println!("[NET] FAIL reason=tx-notify");
            return;
        }

        // ── 10. tx completion poll (both descriptors must complete).
        let mut tx_done = 0u16;
        for _ in 0..TX_POLL_ITERS {
            tx_done = unsafe { r16(win_virt, net::TX_USED_OFF + 2) };
            if tx_done >= 2 {
                break;
            }
            core::hint::spin_loop();
        }
        if tx_done == 0 {
            crate::serial_println!("[NET] tx TIMEOUT (no used entry)");
            // Continue to the rx poll anyway — a reply could still
            // arrive and a partial result is better evidence than none.
        } else {
            crate::serial_println!("[NET] tx ok used={}", tx_done);
        }

        // ── 11. rx completion poll: any frame back is the proof.
        // QEMU virtio-net drops an incoming frame when no rx buffers are
        // latched and re-delivers on the next queue kick — under TCG the
        // SLIRP reply can race the first kick, so re-kick periodically
        // while polling (doorbell writes are cheap and idempotent).
        // Kick once immediately — the SLIRP reply may already be queued
        // behind the tx completions we just observed.
        let _ = notify(bar_phys, rx_doorbell, net::NET_RX_QUEUE);
        let mut rx_seen = 0u32;
        let mut first_len = 0u32;
        // The proof is the FIRST frame — a full-ring drain is not the
        // contract (SLIRP answers ARP+DHCP = 2-3 completions, never all
        // RX_POSTED=4, so waiting for the full ring burned the whole
        // bound: observed ~4 min before this fix). After each new
        // completion a short drain window lets the co-arriving replies
        // still count toward `rx n=` before the break.
        let mut drain = 0u32;
        for i in 0..RX_POLL_ITERS {
            let idx = unsafe { r16(win_virt, net::RX_USED_OFF + 2) };
            if idx as u32 > rx_seen {
                rx_seen = idx as u32;
                if first_len == 0 {
                    // ring slot of the first completion → elem id+len.
                    first_len = unsafe { r32(win_virt, net::RX_USED_OFF + 4 + 4) };
                }
                drain = RX_DRAIN_ITERS;
            }
            if rx_seen > 0 {
                if drain == 0 {
                    break;
                }
                drain -= 1;
            }
            if i % RX_REKICK_INTERVAL == RX_REKICK_INTERVAL - 1 {
                let _ = notify(bar_phys, rx_doorbell, net::NET_RX_QUEUE);
            }
            core::hint::spin_loop();
        }
        if rx_seen == 0 {
            // Honest empty poll: this line deliberately does NOT carry
            // 'rx n=' so the marker profile can never false-pass on it.
            // Dump the ring state for diagnosis — a QEMU frame that
            // never reached the used ring leaves avail idx at RX_POSTED
            // and used idx at 0.
            let used_idx = unsafe { r16(win_virt, net::RX_USED_OFF + 2) };
            let used_id = unsafe { r32(win_virt, net::RX_USED_OFF + 4) };
            let used_len = unsafe { r32(win_virt, net::RX_USED_OFF + 8) };
            let avail_idx = unsafe { r16(win_virt, net::RX_AVAIL_OFF + 2) };
            let rb0 = unsafe { r8(win_virt, net::RX_BUF_BASE) };
            let rb1 = unsafe { r8(win_virt, net::RX_BUF_BASE + 1) };
            crate::serial_println!(
                "[NET] rx TIMEOUT: no frame observed used_idx={} used_id={} used_len={} avail_idx={} buf0={:02x}{:02x}",
                used_idx, used_id, used_len, avail_idx, rb0, rb1
            );
            return;
        }
        // Decode the ethertype of the first received frame for evidence
        // depth: the used elem's id names the buffer index, and the two
        // head bytes confirm the device landed the frame at buf[0].
        let first_id = unsafe { r32(win_virt, net::RX_USED_OFF + 4) };
        let mut proto = 0u16;
        let mut b0 = 0u8;
        let mut b1 = 0u8;
        if (first_id as u16) < net::RX_POSTED && first_len as u64 >= net::VIRTIO_NET_HDR_LEN + 14 {
            let buf_off = net::RX_BUF_BASE + (first_id as u64) * net::RX_BUF_LEN;
            unsafe {
                b0 = r8(win_virt, buf_off);
                b1 = r8(win_virt, buf_off + 1);
                proto = ((r8(win_virt, buf_off + net::VIRTIO_NET_HDR_LEN + 12) as u16) << 8)
                    | r8(win_virt, buf_off + net::VIRTIO_NET_HDR_LEN + 13) as u16;
            }
        }
        crate::serial_println!(
            "[NET] rx n={} proto=0x{:04x} id={} len={} b0={:02x}{:02x}",
            rx_seen, proto, first_id, first_len, b0, b1
        );
    }
}

#[cfg(all(feature = "pci-program", feature = "iommu-program"))]
pub use imp::run as run_net_boot_test;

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
//!   + DHCP-DISCOVER tx → bounded used-ring exchange (round-3): parse
//!   the DHCPOFFER (yiaddr/gw), tx a checksummed ICMP echo-request to the
//!   gateway, parse the echo-reply, answer ARP requests aimed at us —
//!   then round-4's real UDP service loop: a DNS query to SLIRP's relay
//!   at 10.0.2.3:53 (real UDP checksum) and a structurally-validated
//!   response parse (txid echo, QR=1, rcode/ancount, first A record).
//!
//! Marker contract (serial):
//!   `[NET] virtio-net device not present: SKIP`   — absent device, clean
//!   `[NET] virtio-net found mac=xx:xx:…`          — negotiated MAC
//!   `[NET] virtio msix armed entry=0 vector=…`    — MSI-X live (round-2)
//!   `[NET] tx ok`                                 — ARP request completed
//!   `[NET] irq wake path live vector=… count=…`   — ≥1 MSI-X delivery
//!                                                   vectored through the
//!                                                   IDT into
//!                                                   `trigger_hardware_interrupt`
//!   `[NET] dhcp offer ip=<yiaddr> gw=<gw>`        — SLIRP DHCPOFFER parsed
//!                                                   (round-3): BOOTREPLY op=2,
//!                                                   xid match, nonzero yiaddr,
//!                                                   gw = router option / siaddr
//!                                                   / packet src
//!   `[NET] icmp echo-reply from=<ip> seq=<n> ttl=<n>`
//!                                                 — real ping round-trip:
//!                                                   echo-request to the offered
//!                                                   gw answered with type=0,
//!                                                   our id, checksum-verified,
//!                                                   src == gw
//!   `[NET] dns response rcode=<n> ancount=<n>`    — round-4 UDP service
//!                                                   proof: parsed DNS
//!                                                   response (txid echo,
//!                                                   QR=1, UDP+IPv4
//!                                                   checksum-verified,
//!                                                   src 10.0.2.3:53 → our
//!                                                   sport, dst == yiaddr)
//!   `[NET] dns answer name=<name> ip=<ip>`        — first A/IN record
//!                                                   decoded when ancount
//!                                                   carries one (CNAMEs
//!                                                   skipped; NXDOMAIN/
//!                                                   empty-answer responses
//!                                                   still print the
//!                                                   response line)
//!   `[NET] rx n=<count> proto=0x<ethtype>`        — ≥1 frame received (final
//!                                                   summary, prints last)
//!   `[NET] dhcp|icmp|dns SKIP reason=<tag>`       — missing offer/reply/
//!                                                   response: fail-closed
//!                                                   non-match for the gated
//!                                                   markers, boot continues
//!   `[NET] FAIL reason=<tag>`                     — fail-closed exit
//!
//! Round-2 (MSI-X): the net device mirrors the blk arm — a bounded second
//! broker grant over the table BAR, claimed IRQ token 12 → vector 44, one
//! table entry shared by config/rx/tx. The honest evidence difference is
//! consumption: there is no ring-3 net consumer to park on a notification,
//! so dispatch lands in `trigger_hardware_interrupt` with no binding and
//! is recorded by the per-token dispatch counter — the interrupt
//! observation is a counter+marker, never a fabricated wait path. The
//! used-ring poll remains the rx proof floor.
//!
//! Remaining scope cuts (see `virtio::net`): no offload bits, no
//! handoff-table registration (the device never enters `VIRTIO_DEVICES`,
//! so no syscall can reach it), no IRQ ack/unmask contract (MSI-X needs
//! none — the edge write is consumed by the LAPIC EOI in dispatch).

#[cfg(all(feature = "pci-program", feature = "iommu-program"))]
mod imp {
    use crate::acpi::mcfg::McfgEntry;
    use crate::pci::{ecam, topology::PciTopology};
    use crate::virtio::{msix, net, transport};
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
    /// Wider drain while a DNS answer is outstanding (round-4): the
    /// query leaves SLIRP for the *host* resolver, so the reply can take
    /// wall-clock time the SLIRP-local ARP/DHCP/ICMP replies never
    /// needed. Still strictly bounded — ~20× the normal window, each
    /// rx re-kick inside it is another iothread yield — and every new
    /// completion re-arms it while `dns` stays unanswered.
    const RX_DRAIN_DNS_ITERS: u32 = 40_000_000;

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

    /// Program one split queue (index, size, ring IOVAs). `msix_entry` is
    /// `Some(0)` when the MSI-X arm succeeded — `setup_queue` writes it to
    /// `queue_msix_vector` before `queue_enable` — or `None`, which maps
    /// to the 0xFFFF no-vector sentinel (polling semantics, round-1).
    fn program_queue(
        bar_phys: u64,
        common_off: u32,
        index: u16,
        size: u16,
        desc: u64,
        avail: u64,
        used: u64,
        msix_entry: Option<u8>,
    ) -> Result<u16, transport::TransportError> {
        mmio::setup_queue(
            bar_phys,
            common_off,
            index,
            size,
            crate::virtio::msix::queue_msix_word(msix_entry),
            desc,
            avail,
            used,
        )
    }

    /// Lane-08 IRQ stage-2: program the virtio-net MSI-X capability so
    /// queue/config completions arrive as a message-signalled delivery on
    /// [`msix::VIRTIO_NET_VECTOR`], recovered by dispatch as IRQ token
    /// `VIRTIO_NET_IRQ_TOKEN`. Mirrors `boot_selftest::program_msix_queue0`
    /// step-for-step (claim → entry → msix_config → enable); the table
    /// write is authorized only through the broker grant over the BAR the
    /// capability's own BIR names.
    fn program_net_msix(
        device: &VirtioPciDevice,
        entry_cfg: &McfgEntry,
        bdf: crate::pci::device::Bdf,
        common_bar_phys: u64,
        table_bar: u8,
        table_grant: crate::platform::broker::resource::MMIOGrant,
    ) -> Result<(), msix::MsixError> {
        // Compile-time-vs-contract assert: vector must be exactly
        // IRQ_BASE + token so `interrupt_dispatch` recovers the token.
        if msix::VIRTIO_NET_VECTOR
            != crate::arch::x86_64::pic::IRQ_BASE
                + veridian_shared::slot_layout::VIRTIO_NET_IRQ_TOKEN as u8
        {
            return Err(msix::MsixError::ConfigWriteFailed);
        }

        let cap = device.msix.ok_or(msix::MsixError::NoCapability)?;
        // Entry 0 must sit inside the grant over the BAR the capability
        // declares — never "some BAR we happened to map".
        let entry_off =
            msix::table_entry_in_grant(&cap, table_bar, table_grant.length(), 0)?;

        // Claim BEFORE touching hardware: a refused claim leaves the
        // device untouched rather than programmed toward an unclaimed
        // token.
        if !crate::syscall::abi::claim_msix_token(
            veridian_shared::slot_layout::VIRTIO_NET_IRQ_TOKEN as u8,
        ) {
            return Err(msix::MsixError::ConfigWriteFailed);
        }

        // Table entry 0 → BSP LAPIC, fixed delivery, unmasked (the driver
        // never masks a vector: a pended PBA bit has no replay path).
        let bsp_apic_id = unsafe {
            let lapic = (0xFEE0_0020u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *const u32;
            (core::ptr::read_volatile(lapic) >> 24) as u8
        };
        let msg = msix::encode_entry(bsp_apic_id, msix::VIRTIO_NET_VECTOR);
        for (i, dword) in msg.iter().enumerate() {
            mmio::write_bar32(
                table_grant.base(),
                (entry_off as u32) + (i as u32) * 4,
                *dword,
            )
            .map_err(|_| msix::MsixError::WindowUnmappable)?;
        }

        // Config-change interrupts share entry 0 — a coalesced config
        // wake is a spurious wake the poll/counter evidence absorbs.
        let common = device.common_cfg.ok_or(msix::MsixError::NoCapability)?;
        mmio::write_bar16(common_bar_phys, common.offset + 0x10, 0)
            .map_err(|_| msix::MsixError::WindowUnmappable)?;

        // Enable LAST: RMW the Message Control u16 inside the cap dword.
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
        Ok(())
    }

    /// Doorbell write through the notify capability. `notify_bar_phys`
    /// is the granted BAR's base (all QEMU virtio caps share the BAR,
    /// proven by `mmio_bar()`); `off` is the cap offset + queue_notify_off
    /// × multiplier computed by `compute_notify_offset`.
    fn notify(notify_bar_phys: u64, off: u64, queue_idx: u16) -> Result<(), transport::TransportError> {
        mmio::notify_queue(notify_bar_phys, off, queue_idx)
    }

    /// Publish one tx frame as a single-descriptor payload: zeroed
    /// virtio-net header + `frame` at `region_off` (a TX_SLOT_* offset
    /// inside the tx region), descriptor `desc_id` in the tx desc table,
    /// avail-ring slot `avail_idx % NET_QUEUE_SIZE`. The caller bumps
    /// `avail_idx` and kicks the tx doorbell.
    unsafe fn tx_submit(win_virt: u64, region_off: u64, frame: &[u8], desc_id: u16, avail_idx: u16) {
        unsafe {
            for i in 0..net::VIRTIO_NET_HDR_LEN {
                w8(win_virt, region_off + i, 0);
            }
            for (i, b) in frame.iter().enumerate() {
                w8(win_virt, region_off + net::VIRTIO_NET_HDR_LEN + i as u64, *b);
            }
            let d = win_virt + net::TX_DESC_OFF + (desc_id as u64) * 16;
            w64(d, 0, net::NET_DMA_IOVA_BASE + region_off);
            w32(d, 8, (net::VIRTIO_NET_HDR_LEN + frame.len() as u64) as u32);
            w16(d, 12, 0);
            w16(d, 14, 0);
            let slot = (avail_idx % net::NET_QUEUE_SIZE) as u64;
            w16(win_virt, net::TX_AVAIL_OFF + 4 + slot * 2, desc_id);
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            w16(win_virt, net::TX_AVAIL_OFF + 2, avail_idx + 1);
        }
    }

    /// Return consumed rx buffer `buf_id` to the avail ring so the device
    /// can land late traffic (ARP probes, the echo reply) even after the
    /// first burst — the same descriptor is reposted at slot
    /// `avail_idx % NET_QUEUE_SIZE`.
    unsafe fn rx_repost(win_virt: u64, buf_id: u16, avail_idx: u16) {
        unsafe {
            let slot = (avail_idx % net::NET_QUEUE_SIZE) as u64;
            w16(win_virt, net::RX_AVAIL_OFF + 4 + slot * 2, buf_id);
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            w16(win_virt, net::RX_AVAIL_OFF + 2, avail_idx + 1);
        }
    }

    /// The whole kernel-side bring-up. Every failure path prints
    /// `[NET] FAIL reason=<tag>` and returns — the boot continues
    /// regardless; nothing here may panic or wedge.
    ///
    /// Lane-19: under `virtio-net-handoff` the device is NOT driven here.
    /// The handoff arm below performs only the provision/register/attach
    /// ceremony and returns; `netd` (ring 3) owns the queues. The in-kernel
    /// driver remains the default build-time fallback.
    pub fn run(mcfg_entries: &[McfgEntry], topology: &PciTopology) {
        #[cfg(feature = "virtio-net-handoff")]
        {
            run_handoff(mcfg_entries, topology);
            return;
        }
        #[cfg(not(feature = "virtio-net-handoff"))]
        run_in_kernel(mcfg_entries, topology)
    }

    fn run_in_kernel(mcfg_entries: &[McfgEntry], topology: &PciTopology) {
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
        crate::serial_println!(
            "[NET] broker MMIO grant issued base={:#x} len={:#x}",
            mmio_grant.base(),
            mmio_grant.length()
        );

        // ── 2b. MSI-X stage-2: bounded second-BAR grant (blk mirror) ──
        // The MSI-X table may live in a different BAR than the register
        // file (QEMU virtio-pci: regs in BAR4, table+PBA in BAR1), so the
        // write authorization needs its own grant — claimed HERE while
        // the session is still Provisioned (deliver_mmio's lifecycle
        // gate); the arm path below needs only the issued grant values.
        // Fail-open: every refusal logs a SKIP and the queues stay on
        // polling (queue_msix_vector = 0xFFFF).
        let mut msix_table: Option<(u8, crate::platform::broker::resource::MMIOGrant)> = None;
        if let Some(cap) = device_model.msix {
            if cap.table_bir == common_cap.bar {
                // Table inside the register BAR — the first grant covers it.
                msix_table = Some((common_cap.bar, mmio_grant));
            } else if cap.table_bir > transport::MAX_PCI_BAR_INDEX {
                crate::serial_println!(
                    "[NET] virtio msix SKIP reason=table-bir-invalid table_bir={}",
                    cap.table_bir
                );
            } else {
                let msix_bar_phys = bar_base_from_dump(&config_dump, cap.table_bir);
                if msix_bar_phys == 0 {
                    crate::serial_println!(
                        "[NET] virtio msix SKIP reason=table-bar-absent table_bir={}",
                        cap.table_bir
                    );
                } else {
                    let bar_size = crate::virtio::boot_selftest::bar_size_from_ecam(
                        entry_cfg,
                        dev.bdf,
                        cap.table_bir,
                    );
                    match msix::table_grant_len(&cap, bar_size) {
                        None => crate::serial_println!(
                            "[NET] virtio msix SKIP reason=table-window-ungrantable table_bir={} bar_base={:#x} bar_size={:#x}",
                            cap.table_bir,
                            msix_bar_phys,
                            bar_size
                        ),
                        Some(grant_len) => {
                            match broker.deliver_mmio(broker_device_id, msix_bar_phys, grant_len) {
                                Ok(table_grant) => {
                                    if let Err(err) = broker_session.receive_mmio(table_grant) {
                                        crate::serial_println!(
                                            "[NET] virtio msix SKIP reason=receive-refused err={:?}",
                                            err
                                        );
                                    } else {
                                        // Wire the table BAR's pages before
                                        // the arm path derives direct-map
                                        // aliases (same contract as BAR4).
                                        crate::mm::vmm::map_mmio_region(msix_bar_phys, grant_len);
                                        crate::serial_println!(
                                            "[NET] broker MMIO grant issued (msix) bar={} base={:#x} len={:#x}",
                                            cap.table_bir,
                                            table_grant.base(),
                                            table_grant.length()
                                        );
                                        msix_table = Some((cap.table_bir, table_grant));
                                    }
                                }
                                Err(err) => crate::serial_println!(
                                    "[NET] virtio msix SKIP reason=grant-refused table_bir={} base={:#x} len={:#x} err={:?}",
                                    cap.table_bir,
                                    msix_bar_phys,
                                    grant_len,
                                    err
                                ),
                            }
                        }
                    }
                }
            }
        }
        broker.release_provisioned(broker_session);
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

        // ── 6b. MSI-X arm (lane-08 round-2): claim token 12 → write
        // table entry 0 (vector 44) → msix_config → enable. Post-reset
        // and pre-queue so `queue_msix_vector` lands on live device
        // state via `setup_queue`'s before-`queue_enable` write. Any
        // refusal is fail-open: queues keep the 0xFFFF sentinel and the
        // boot continues on the round-1 polling contract.
        let msix_armed = match (device_model.msix, msix_table) {
            (None, _) => {
                crate::serial_println!("[NET] virtio msix SKIP reason=NoCapability");
                false
            }
            // Grant acquisition already logged its own SKIP line.
            (Some(_), None) => false,
            (Some(cap), Some((table_bar, table_grant))) => {
                match program_net_msix(
                    &device_model,
                    entry_cfg,
                    dev.bdf,
                    bar_phys,
                    table_bar,
                    table_grant,
                ) {
                    Ok(()) => {
                        crate::serial_println!(
                            "[NET] virtio msix armed entry=0 vector={} irq_token={} table_bar={}",
                            msix::VIRTIO_NET_VECTOR,
                            veridian_shared::slot_layout::VIRTIO_NET_IRQ_TOKEN,
                            table_bar,
                        );
                        true
                    }
                    Err(err) => {
                        crate::serial_println!(
                            "[NET] virtio msix SKIP reason={:?} table_bir={} table_off={:#x} pba_bir={} pba_off={:#x} grant_bar={}",
                            err,
                            cap.table_bir,
                            cap.table_offset,
                            cap.pba_bir,
                            cap.pba_offset,
                            table_bar
                        );
                        false
                    }
                }
            }
        };
        // Both queues route through armed table entry 0 (blk's shared-
        // entry model: rx + tx + config-change signal via vector 44);
        // the polling path keeps the 0xFFFF sentinel when unarmed.
        let queue_msix_entry = if msix_armed { Some(0u8) } else { None };

        // ── 7. Queue programming (split rings).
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
            rx_desc, rx_avail, rx_used, queue_msix_entry,
        ) {
            Ok(off) => off,
            Err(err) => {
                crate::serial_println!("[NET] FAIL reason=rxq-setup {:?}", err);
                return;
            }
        };
        let tx_notify_off = match program_queue(
            bar_phys, common_off, net::NET_TX_QUEUE, net::NET_QUEUE_SIZE,
            tx_desc, tx_avail, tx_used, queue_msix_entry,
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
        let dhcp = net::build_dhcp_discover(&mac, net::DHCP_XID);
        // Layout inside the tx region: [hdr|arp] at TX_SLOT_ARP_REQ,
        // [hdr|dhcp] at TX_SLOT_DHCP — each a self-contained
        // single-descriptor payload. The ARP-reply/ICMP slots stay
        // reserved for the round-3 exchange below.
        let tx_arp_off = net::TX_FRAME_OFF + net::TX_SLOT_ARP_REQ;
        let tx_dhcp_off = net::TX_FRAME_OFF + net::TX_SLOT_DHCP;
        unsafe {
            for i in 0..net::VIRTIO_NET_HDR_LEN {
                w8(win_virt, tx_arp_off + i, 0);
                w8(win_virt, tx_dhcp_off + i, 0);
            }
            for (i, b) in arp.iter().enumerate() {
                w8(win_virt, tx_arp_off + net::VIRTIO_NET_HDR_LEN + i as u64, *b);
            }
            for (i, b) in dhcp.iter().enumerate() {
                w8(win_virt, tx_dhcp_off + net::VIRTIO_NET_HDR_LEN + i as u64, *b);
            }
            // desc0: ARP (hdr+frame, device-read).
            let d0 = win_virt + net::TX_DESC_OFF;
            w64(d0, 0, net::NET_DMA_IOVA_BASE + tx_arp_off);
            w32(d0, 8, (net::VIRTIO_NET_HDR_LEN + arp.len() as u64) as u32);
            w16(d0, 12, 0);
            w16(d0, 14, 0);
            // desc1: DHCP discover.
            let d1 = win_virt + net::TX_DESC_OFF + 16;
            w64(d1, 0, net::NET_DMA_IOVA_BASE + tx_dhcp_off);
            w32(d1, 8, (net::VIRTIO_NET_HDR_LEN + dhcp.len() as u64) as u32);
            w16(d1, 12, 0);
            w16(d1, 14, 0);
            w16(win_virt, net::TX_AVAIL_OFF, 0);
            w16(win_virt, net::TX_AVAIL_OFF + 4, 0); // ring[0] = desc 0
            w16(win_virt, net::TX_AVAIL_OFF + 6, 1); // ring[1] = desc 1
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            w16(win_virt, net::TX_AVAIL_OFF + 2, 2); // idx = 2
        }
        // ── 9b. IRQ window (round-2): with MSI-X armed, open IF across
        // the tx/rx polls so each device MSI-X write vectors live through
        // the IDT into `trigger_hardware_interrupt` — the same wake path
        // a bound notification would take, observed via the per-token
        // dispatch counter. The LAPIC must be software-enabled for the
        // write to latch; SeaBIOS leaves SVR bit8 set, and the RMW is
        // idempotent insurance (the AP-entry path writes the same word).
        // Pre-`init_interrupts` inventory makes the window safe after two
        // local guards: no LAPIC timer armed (calibration+setup run at
        // Phase 10), no IOAPIC redirections configured — and the legacy
        // PIC is masked HERE (`pic::disable` is idempotent; Phase 10
        // repeats it) so a PIT/UART line can't vector into the exception
        // range. Remaining deliverable sources are the two armed virtio
        // MSI-X vectors (blk 43 quiescent, net 44) plus LAPIC spurious
        // 0xFF, which `unhandled_interrupt` logs benignly. `cli` restores
        // IF=0 before every exit — `init_interrupts` still owns the
        // canonical STI marker later.
        if msix_armed {
            crate::arch::x86_64::pic::disable();
            unsafe {
                let svr = (0xFEE0_00F0u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
                let cur = core::ptr::read_volatile(svr);
                core::ptr::write_volatile(svr, cur | (1 << 8) | 0xFF);
                core::arch::asm!("sti", options(nomem, nostack));
            }
        }
        let mut irq_marker_logged = false;

        if notify(bar_phys, tx_doorbell, net::NET_TX_QUEUE).is_err() {
            if msix_armed {
                unsafe { core::arch::asm!("cli", options(nomem, nostack)) };
            }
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
        // First IRQ observation point: a tx (or config) completion during
        // the window already vectored through dispatch — one-shot marker.
        if msix_armed {
            let n = crate::syscall::abi::msix_dispatch_count(
                veridian_shared::slot_layout::VIRTIO_NET_IRQ_TOKEN as u8,
            );
            if n > 0 {
                irq_marker_logged = true;
                crate::serial_println!(
                    "[NET] irq wake path live vector={} irq_token={} count={}",
                    msix::VIRTIO_NET_VECTOR,
                    veridian_shared::slot_layout::VIRTIO_NET_IRQ_TOKEN,
                    n
                );
            }
        }

        // ── 11. rx/tx exchange (round-3/4): parse every completed frame,
        // repost its buffer, and drive the IP/UDP-layer proofs —
        //
        //   ARP reply  → pin the gateway MAC (observed beats the
        //                SLIRP_GATEWAY_MAC fallback constant);
        //   DHCP OFFER → yiaddr + gateway extracted → '[NET] dhcp offer
        //                ip= gw=' → tx a real ICMP echo-request
        //                (IPv4+ICMP checksums) to the gateway AND a real
        //                DNS query (IPv4+UDP checksums) to SLIRP's DNS
        //                relay 10.0.2.3:53;
        //   ICMP reply → validate type=0 + our id + checksum + src ==
        //                offered gw → '[NET] icmp echo-reply
        //                from= seq= ttl=';
        //   DNS reply  → validate src 10.0.2.3:53 → our sport, dst ==
        //                yiaddr, txid echo, QR=1, UDP checksum → the
        //                '[NET] dns response rcode= ancount=' marker
        //                (+'[NET] dns answer name= ip=' when an A
        //                record decodes) prints post-loop for a
        //                deterministic position in the marker chain;
        //   ARP request aimed at our address → answer it (a real ARP
        //                reply tx) so SLIRP can resolve us even when its
        //                cache missed our probe.
        //
        // QEMU virtio-net drops an incoming frame when no rx buffers are
        // latched and re-delivers on the next queue kick — under TCG the
        // SLIRP replies race the kicks, so the loop re-kicks
        // periodically AND reposts every consumed buffer (the echo reply
        // must have somewhere to land after ARP+DHCP ate the first
        // posts). The drain-window discipline is unchanged: each new
        // completion OR new tx re-arms RX_DRAIN_ITERS; the loop exits
        // when the ring has been quiet for a full window, never on a
        // full-ring wait.
        let _ = notify(bar_phys, rx_doorbell, net::NET_RX_QUEUE);
        let mut rx_done = 0u32; // used elems consumed (reposted or dropped)
        let mut first_id = 0u32;
        let mut first_len = 0u32;
        let mut first_proto = 0u16;
        let mut first_b0 = 0u8;
        let mut first_b1 = 0u8;
        let mut offer: Option<net::DhcpOffer> = None;
        let mut echo: Option<net::IcmpEchoReply> = None;
        let mut dns: Option<net::DnsResponse> = None;
        let mut gw_mac = net::SLIRP_GATEWAY_MAC;
        let mut gw_mac_src = "fallback-const";
        let mut icmp_txed = false;
        let mut dns_txed = false;
        let mut dns_build_failed = false;
        let mut arp_replied = false;
        let mut arp_pending: Option<([u8; 6], [u8; 4])> = None;
        let mut tx_avail: u16 = 2; // descs 0 (arp) + 1 (dhcp) published above
        let mut rx_avail: u16 = net::RX_POSTED;
        let mut drain = 0u32;
        let mut frame = [0u8; 1024];
        for i in 0..RX_POLL_ITERS {
            let idx = unsafe { r16(win_virt, net::RX_USED_OFF + 2) } as u32;
            while rx_done < idx {
                let slot = (rx_done % net::NET_QUEUE_SIZE as u32) as u64;
                let id = unsafe { r32(win_virt, net::RX_USED_OFF + 4 + slot * 8) };
                let len = unsafe { r32(win_virt, net::RX_USED_OFF + 4 + slot * 8 + 4) };
                rx_done += 1;
                // Every completion re-arms the drain; while a DNS answer
                // is outstanding the window widens for the host-resolver
                // round-trip (bounded — see RX_DRAIN_DNS_ITERS).
                drain = if dns_txed && dns.is_none() {
                    RX_DRAIN_DNS_ITERS
                } else {
                    RX_DRAIN_ITERS
                };
                let buf_off = net::RX_BUF_BASE + (id as u64) * net::RX_BUF_LEN;
                let flen = (len as usize)
                    .saturating_sub(net::VIRTIO_NET_HDR_LEN as usize)
                    .min(frame.len());
                if (id as u16) < net::RX_POSTED && flen >= 14 {
                    unsafe {
                        if rx_done == 1 {
                            first_id = id;
                            first_len = len;
                            first_b0 = r8(win_virt, buf_off);
                            first_b1 = r8(win_virt, buf_off + 1);
                        }
                        for (k, b) in frame[..flen].iter_mut().enumerate() {
                            *b = r8(win_virt, buf_off + net::VIRTIO_NET_HDR_LEN + k as u64);
                        }
                    }
                    let fr = &frame[..flen];
                    if rx_done == 1 {
                        first_proto = net::frame_ethertype(fr).unwrap_or(0);
                    }
                    match net::frame_ethertype(fr) {
                        Some(net::ETHERTYPE_ARP) => {
                            if let Some(a) = net::parse_arp(fr) {
                                if a.oper == 2 && a.spa == net::SLIRP_GATEWAY_IP {
                                    gw_mac = a.sha;
                                    gw_mac_src = "arp-reply";
                                    crate::serial_println!(
                                        "[NET] arp reply rx gw-mac={:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
                                        a.sha[0], a.sha[1], a.sha[2], a.sha[3], a.sha[4], a.sha[5]
                                    );
                                } else if a.oper == 1 && !arp_replied {
                                    // SLIRP resolving us — answer when the
                                    // probe targets our address (offered
                                    // yiaddr when known, else the SLIRP
                                    // guest constant it always probes).
                                    let our_ip = offer
                                        .as_ref()
                                        .map(|o| o.yiaddr)
                                        .unwrap_or(net::SLIRP_GUEST_IP);
                                    if a.tpa == our_ip {
                                        arp_pending = Some((a.sha, a.spa));
                                    }
                                }
                            }
                        }
                        Some(net::ETHERTYPE_IPV4) => {
                            if offer.is_none() {
                                if let Some(o) =
                                    net::parse_dhcp_offer(fr, net::DHCP_XID)
                                {
                                    crate::serial_println!(
                                        "[NET] dhcp offer ip={}.{}.{}.{} gw={}.{}.{}.{}",
                                        o.yiaddr[0], o.yiaddr[1], o.yiaddr[2], o.yiaddr[3],
                                        o.gateway[0], o.gateway[1], o.gateway[2], o.gateway[3]
                                    );
                                    offer = Some(o);
                                }
                            }
                            if let Some(o) = offer.as_ref() {
                                if echo.is_none() {
                                    if let Some(r) =
                                        net::parse_icmp_echo_reply(fr, net::ICMP_ECHO_ID)
                                    {
                                        // Honest gate: the reply must come
                                        // from the gateway the offer named.
                                        if r.src_ip == o.gateway {
                                            crate::serial_println!(
                                                "[NET] icmp echo-reply from={}.{}.{}.{} seq={} ttl={}",
                                                r.src_ip[0], r.src_ip[1], r.src_ip[2], r.src_ip[3],
                                                r.seq, r.ttl
                                            );
                                            echo = Some(r);
                                        }
                                    }
                                }
                                // Round-4 DNS: only a response to a query
                                // we actually sent binds — and it must be
                                // addressed to the offered yiaddr.
                                if dns.is_none() && dns_txed {
                                    if let Some(d) = net::parse_dns_response(
                                        fr,
                                        net::DNS_TXID,
                                        net::DNS_SRC_PORT,
                                    ) {
                                        if d.dst_ip == o.yiaddr {
                                            dns = Some(d);
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                    // Buffer back into the pool for late traffic.
                    unsafe { rx_repost(win_virt, id as u16, rx_avail) };
                    rx_avail += 1;
                }
            }
            // ── outbound actions: ICMP once the offer named the
            // endpoints; an ARP reply whenever a probe targeted us.
            if !icmp_txed {
                if let Some(o) = offer.as_ref() {
                    let req = net::build_icmp_echo_request(
                        &gw_mac, &mac, o.yiaddr, o.gateway, 1,
                    );
                    unsafe {
                        tx_submit(
                            win_virt,
                            net::TX_FRAME_OFF + net::TX_SLOT_ICMP,
                            &req,
                            2,
                            tx_avail,
                        );
                    }
                    tx_avail += 1;
                    let _ = notify(bar_phys, tx_doorbell, net::NET_TX_QUEUE);
                    icmp_txed = true;
                    drain = RX_DRAIN_ITERS; // fresh window for the reply
                    crate::serial_println!(
                        "[NET] icmp echo-request tx ip={}.{}.{}.{}->{}.{}.{}.{} seq=1 dst-mac-src={}",
                        o.yiaddr[0], o.yiaddr[1], o.yiaddr[2], o.yiaddr[3],
                        o.gateway[0], o.gateway[1], o.gateway[2], o.gateway[3],
                        gw_mac_src
                    );
                }
            }
            // Round-4 DNS query: same endpoints discipline as ICMP —
            // src = offered yiaddr, dst MAC = the (observed-preferred)
            // gateway MAC SLIRP owns; dst ip = SLIRP's DNS relay
            // 10.0.2.3, dport 53. A query that fails to build cannot be
            // answered — flagged so the verdict says 'query-build'.
            if !dns_txed && !dns_build_failed {
                if let Some(o) = offer.as_ref() {
                    let mut qbuf = [0u8; net::DNS_FRAME_MAX];
                    match net::build_dns_query(
                        &gw_mac,
                        &mac,
                        o.yiaddr,
                        net::DNS_TXID,
                        net::DNS_QUERY_NAME,
                        &mut qbuf,
                    ) {
                        Some(qlen) => {
                            unsafe {
                                tx_submit(
                                    win_virt,
                                    net::TX_FRAME_OFF + net::TX_SLOT_DNS,
                                    &qbuf[..qlen],
                                    4,
                                    tx_avail,
                                );
                            }
                            tx_avail += 1;
                            let _ = notify(bar_phys, tx_doorbell, net::NET_TX_QUEUE);
                            dns_txed = true;
                            // The reply transits the host resolver — widen
                            // the drain window (still bounded).
                            drain = RX_DRAIN_DNS_ITERS;
                            crate::serial_println!(
                                "[NET] dns query tx name={} dst={}.{}.{}.{}:{} sport={} txid={:#06x}",
                                net::DNS_QUERY_NAME,
                                net::SLIRP_DNS_IP[0], net::SLIRP_DNS_IP[1],
                                net::SLIRP_DNS_IP[2], net::SLIRP_DNS_IP[3],
                                net::DNS_SERVER_PORT,
                                net::DNS_SRC_PORT,
                                net::DNS_TXID
                            );
                        }
                        None => {
                            dns_build_failed = true;
                        }
                    }
                }
            }
            if !arp_replied {
                if let Some((req_mac, req_ip)) = arp_pending.take() {
                    let our_ip = offer
                        .as_ref()
                        .map(|o| o.yiaddr)
                        .unwrap_or(net::SLIRP_GUEST_IP);
                    let rep = net::build_arp_reply(&mac, our_ip, &req_mac, req_ip);
                    unsafe {
                        tx_submit(
                            win_virt,
                            net::TX_FRAME_OFF + net::TX_SLOT_ARP_REPLY,
                            &rep,
                            3,
                            tx_avail,
                        );
                    }
                    tx_avail += 1;
                    let _ = notify(bar_phys, tx_doorbell, net::NET_TX_QUEUE);
                    arp_replied = true;
                    drain = RX_DRAIN_ITERS;
                    crate::serial_println!(
                        "[NET] arp reply tx spa={}.{}.{}.{} tpa={}.{}.{}.{}",
                        our_ip[0], our_ip[1], our_ip[2], our_ip[3],
                        req_ip[0], req_ip[1], req_ip[2], req_ip[3]
                    );
                }
            }
            if rx_done > 0 {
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
        // Close the IRQ window before the verdict paths: IF=0 is the
        // pre-window boot state and the canonical STI stays with
        // `init_interrupts`. The final counter read covers deliveries
        // that arrived during the rx drain tail.
        if msix_armed {
            unsafe { core::arch::asm!("cli", options(nomem, nostack)) };
            let n = crate::syscall::abi::msix_dispatch_count(
                veridian_shared::slot_layout::VIRTIO_NET_IRQ_TOKEN as u8,
            );
            if !irq_marker_logged {
                if n > 0 {
                    irq_marker_logged = true;
                    crate::serial_println!(
                        "[NET] irq wake path live vector={} irq_token={} count={}",
                        msix::VIRTIO_NET_VECTOR,
                        veridian_shared::slot_layout::VIRTIO_NET_IRQ_TOKEN,
                        n
                    );
                }
            }
            if !irq_marker_logged {
                // Honest negative evidence (fail-open): the armed device
                // never vectored through dispatch inside the window — the
                // poll proof stands on its own and the marker profile
                // gates on the armed/irq markers' presence.
                crate::serial_println!(
                    "[NET] irq none observed vector={} irq_token={} count=0",
                    msix::VIRTIO_NET_VECTOR,
                    veridian_shared::slot_layout::VIRTIO_NET_IRQ_TOKEN
                );
            }
        }
        if rx_done == 0 {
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
        // Fail-closed verdicts: SKIP lines deliberately avoid the
        // gated substrings ('dhcp offer', 'icmp echo-reply', 'dns
        // response rcode=') so the profile can never false-pass on a
        // missing proof.
        if offer.is_none() {
            crate::serial_println!("[NET] dhcp SKIP reason=no-offer rx={}", rx_done);
        }
        if offer.is_some() && echo.is_none() {
            crate::serial_println!(
                "[NET] icmp SKIP reason=no-echo-reply rx={} icmp_txed={}",
                rx_done,
                icmp_txed
            );
        }
        // Round-4 DNS verdict — printed post-loop so the marker's serial
        // position is deterministic regardless of arrival order (a slow
        // host-resolver reply can land after the ICMP line; the gate
        // expects response → rx n=). 'dns response rcode='/'dns answer'
        // are gated; the SKIP strings never contain them.
        match &dns {
            Some(d) => {
                crate::serial_println!(
                    "[NET] dns response rcode={} ancount={} qd={} txid={:#06x} from={}.{}.{}.{}",
                    d.rcode,
                    d.ancount,
                    d.qdcount,
                    d.txid,
                    d.src_ip[0], d.src_ip[1], d.src_ip[2], d.src_ip[3]
                );
                if let Some(a) = &d.answer {
                    let name = core::str::from_utf8(&a.name[..a.name_len])
                        .unwrap_or("?");
                    crate::serial_println!(
                        "[NET] dns answer name={} ip={}.{}.{}.{}",
                        name, a.ip[0], a.ip[1], a.ip[2], a.ip[3]
                    );
                }
            }
            None if dns_build_failed => {
                crate::serial_println!("[NET] dns SKIP reason=query-build");
            }
            None => {
                crate::serial_println!(
                    "[NET] dns SKIP reason=no-response rx={} dns_txed={}",
                    rx_done,
                    dns_txed
                );
            }
        }
        // Final summary: total completions + first-frame identity.
        crate::serial_println!(
            "[NET] rx n={} proto=0x{:04x} id={} len={} b0={:02x}{:02x}",
            rx_done, first_proto, first_id, first_len, first_b0, first_b1
        );
    }

    /// Lane-19 ring-3 handoff: provision the net BDF through the SAME
    /// broker/DMA-authority/VT-d machinery as blk, register it in
    /// `VIRTIO_DEVICES` at the fixed net slot, record the driver window
    /// range + IOMMU domain, arm MSI-X, and return WITHOUT touching queues
    /// or device status. `netd` then performs the standard status chain,
    /// queue setup and notification binding through SYS_VIRTIO_*.
    ///
    /// Fail-closed: any failed step logs `[NET] handoff FAIL reason=...`
    /// and returns; the device stays undriven and netd exits cleanly on
    /// its refused capability probe. There is no fallback to the in-kernel
    /// driver in this build — the fallback is a build-time choice
    /// (`virtio-net` without `virtio-net-handoff`), so two drivers can
    /// never race one device.
    #[cfg(feature = "virtio-net-handoff")]
    fn run_handoff(mcfg_entries: &[McfgEntry], topology: &PciTopology) {
        use veridian_shared::netd_contract as nc;

        // The shared ring-3 contract and the kernel's proven net layout
        // must name the same window; drift here would authorize a range
        // the driver never maps.
        const _: () = assert!(nc::NETD_DMA_IOVA_BASE == net::NET_DMA_IOVA_BASE);
        const _: () = assert!(nc::NETD_DMA_WINDOW_LEN == net::NET_DMA_WINDOW_LEN);

        // ── 1. Probe (same predicate as the in-kernel arm).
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
            "[NET] handoff device bdf={:?} vendor={:04x} device={:04x}",
            dev.bdf,
            dev.vendor_id,
            dev.device_id
        );

        let Some(entry_cfg) = ecam::mcfg_entry_for_bus(mcfg_entries, dev.bdf.bus) else {
            crate::serial_println!("[NET] handoff FAIL reason=ecam-entry-absent");
            return;
        };
        if ecam::write_config_u32(entry_cfg, dev.bdf, 0x04, 0x0000_0007).is_err() {
            crate::serial_println!("[NET] handoff FAIL reason=command-write");
            return;
        }

        let mut device_model = VirtioPciDevice::new(dev.bdf, dev.vendor_id, dev.device_id);
        let config_dump = ecam::read_config_dump(entry_cfg, dev.bdf);
        if let Err(err) = device_model.parse_capabilities(&config_dump) {
            crate::serial_println!("[NET] handoff FAIL reason=cap-parse {:?}", err);
            return;
        }
        let Some(common_cap) = device_model.common_cfg else {
            crate::serial_println!("[NET] handoff FAIL reason=no-common-cfg");
            return;
        };
        if device_model.mmio_bar().is_err() {
            crate::serial_println!("[NET] handoff FAIL reason=divergent-cap-bars");
            return;
        }
        let bar_phys = bar_base_from_dump(&config_dump, common_cap.bar);
        if bar_phys == 0 {
            crate::serial_println!("[NET] handoff FAIL reason=bar-absent");
            return;
        }
        crate::mm::vmm::map_mmio_region(bar_phys, 0x1_0000);

        // ── 2. Broker grant over the register BAR (blk mirror).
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
                    crate::serial_println!("[NET] handoff FAIL reason=bad-bdf");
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
            crate::serial_println!("[NET] handoff FAIL reason=manifest-register");
            return;
        }
        let mut broker = crate::platform::broker::DeviceBroker::new(&broker_manifest);
        let mut broker_session = match broker.provision_device::<16>(broker_device_id) {
            Ok(s) => s,
            Err(err) => {
                crate::serial_println!("[NET] handoff FAIL reason=provision {:?}", err);
                return;
            }
        };
        let mmio_grant = match broker.deliver_mmio(broker_device_id, bar_phys, 0x1_0000) {
            Ok(g) => g,
            Err(err) => {
                crate::serial_println!("[NET] handoff FAIL reason=deliver-mmio {:?}", err);
                broker.release_provisioned(broker_session);
                return;
            }
        };
        if broker_session.receive_mmio(mmio_grant).is_err() {
            crate::serial_println!("[NET] handoff FAIL reason=receive-mmio");
            broker.release_provisioned(broker_session);
            return;
        }
        crate::serial_println!(
            "[NET] broker MMIO grant issued base={:#x} len={:#x}",
            mmio_grant.base(),
            mmio_grant.length()
        );

        // ── 2b. MSI-X table BAR grant while the session is Provisioned.
        let mut msix_table: Option<(u8, crate::platform::broker::resource::MMIOGrant)> = None;
        if let Some(cap) = device_model.msix {
            if cap.table_bir == common_cap.bar {
                msix_table = Some((common_cap.bar, mmio_grant));
            } else if cap.table_bir <= transport::MAX_PCI_BAR_INDEX {
                let msix_bar_phys = bar_base_from_dump(&config_dump, cap.table_bir);
                if msix_bar_phys != 0 {
                    let bar_size = crate::virtio::boot_selftest::bar_size_from_ecam(
                        entry_cfg,
                        dev.bdf,
                        cap.table_bir,
                    );
                    if let Some(grant_len) = msix::table_grant_len(&cap, bar_size) {
                        match broker.deliver_mmio(broker_device_id, msix_bar_phys, grant_len) {
                            Ok(table_grant) => {
                                if broker_session.receive_mmio(table_grant).is_ok() {
                                    crate::mm::vmm::map_mmio_region(
                                        msix_bar_phys,
                                        grant_len,
                                    );
                                    crate::serial_println!(
                                        "[NET] broker MMIO grant issued (msix) bar={} base={:#x} len={:#x}",
                                        cap.table_bir,
                                        table_grant.base(),
                                        table_grant.length()
                                    );
                                    msix_table = Some((cap.table_bir, table_grant));
                                }
                            }
                            Err(err) => crate::serial_println!(
                                "[NET] virtio msix SKIP reason=grant-refused table_bir={} err={:?}",
                                cap.table_bir,
                                err
                            ),
                        }
                    }
                }
            }
        }
        broker.release_provisioned(broker_session);
        let bar_phys = mmio_grant.base();

        // ── 3. VT-d: authorized domain + context for the second BDF.
        let mgr_auth = match build_net_authority() {
            Ok(a) => a,
            Err(reason) => {
                crate::serial_println!("[NET] handoff FAIL reason=authority-{}", reason);
                return;
            }
        };
        let domain = match crate::iommu::open_authorized_domain(mgr_auth) {
            Ok(d) => d,
            Err(err) => {
                crate::serial_println!("[NET] handoff FAIL reason=domain {:?}", err);
                return;
            }
        };
        if let Err(err) = crate::iommu::attach_and_program_device(domain, dev.bdf) {
            crate::serial_println!("[NET] handoff FAIL reason=attach-context {:?}", err);
            return;
        }

        // ── 4. Register at the fixed net slot (the loader's bind handle).
        // The handoff authority carries the driver's window range; the
        // IOMMU domain binding is recorded for DMA_MAP/revoke.
        use crate::platform::broker::authority::{
            DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
            DmaDomainAuthority, DmaDomainGeneration, DmaDomainId as BrokerDomainId, DmaDomainToken,
            MemoryDomainId,
        };
        let mem_id = match MemoryDomainId::allocate() {
            Ok(id) => id,
            Err(err) => {
                crate::serial_println!("[NET] handoff FAIL reason=mem-id {:?}", err);
                return;
            }
        };
        let dom_id = match BrokerDomainId::new(2) {
            Ok(id) => id,
            Err(err) => {
                crate::serial_println!("[NET] handoff FAIL reason=dom-id {:?}", err);
                return;
            }
        };
        let dom_token = DmaDomainToken::new(dom_id, DmaDomainGeneration::initial());
        let att_token = DeviceAttachmentToken::new(
            match DeviceAttachmentId::new(2) {
                Ok(id) => id,
                Err(err) => {
                    crate::serial_println!("[NET] handoff FAIL reason=att-id {:?}", err);
                    return;
                }
            },
            DeviceAttachmentGeneration::initial(),
            DeviceAttachmentGeneration::initial(),
            dom_token,
            match DeviceIdentity::new(0x1af4, dev.device_id as u64) {
                Ok(id) => id,
                Err(err) => {
                    crate::serial_println!("[NET] handoff FAIL reason=identity {:?}", err);
                    return;
                }
            },
        );
        let table_auth = match DmaDomainAuthority::<16>::new(mem_id, dom_token, att_token) {
            Ok(a) => a,
            Err(err) => {
                crate::serial_println!("[NET] handoff FAIL reason=auth {:?}", err);
                return;
            }
        };
        let handle = match crate::virtio::handoff::register_device_at(
            nc::NETD_HANDOFF_SLOT,
            device_model.clone(),
            table_auth,
            mmio_grant,
            dev.bdf,
        ) {
            Ok(h) => h,
            Err(err) => {
                crate::serial_println!("[NET] handoff FAIL reason=register {:?}", err);
                return;
            }
        };
        if let Err(err) = crate::virtio::handoff::authorize_range(
            handle,
            nc::NETD_DMA_IOVA_BASE,
            nc::NETD_DMA_WINDOW_LEN,
        ) {
            crate::serial_println!("[NET] handoff FAIL reason=range {:?}", err);
            return;
        }
        if let Err(err) = crate::virtio::handoff::set_iommu_domain(handle, domain) {
            crate::serial_println!("[NET] handoff FAIL reason=set-domain {:?}", err);
            return;
        }

        // ── 5. MSI-X arm (fail-open: netd falls back to bounded polling).
        let mut msix_armed = false;
        match (device_model.msix, msix_table) {
            (None, _) => crate::serial_println!("[NET] virtio msix SKIP reason=NoCapability"),
            (Some(_), None) => {}
            (Some(cap), Some((table_bar, table_grant))) => {
                match program_net_msix(
                    &device_model,
                    entry_cfg,
                    dev.bdf,
                    bar_phys,
                    table_bar,
                    table_grant,
                ) {
                    Ok(()) => {
                        msix_armed = true;
                        // Record the entry so SYS_VIRTIO_SETUP_QUEUE writes
                        // the vector before queue_enable (blk's contract).
                        if let Err(err) =
                            crate::virtio::handoff::set_msix_queue_vector(handle, 0)
                        {
                            crate::serial_println!(
                                "[NET] handoff FAIL reason=msix-record {:?}",
                                err
                            );
                            return;
                        }
                        crate::serial_println!(
                            "[NET] virtio msix armed entry=0 vector={} irq_token={} table_bar={}",
                            msix::VIRTIO_NET_VECTOR,
                            veridian_shared::slot_layout::VIRTIO_NET_IRQ_TOKEN,
                            table_bar,
                        );
                    }
                    Err(err) => crate::serial_println!(
                        "[NET] virtio msix SKIP reason={:?} table_bir={} table_off={:#x} pba_bir={} pba_off={:#x} grant_bar={}",
                        err,
                        cap.table_bir,
                        cap.table_offset,
                        cap.pba_bir,
                        cap.pba_offset,
                        table_bar
                    ),
                }
            }
        }

        // ── 6. Handoff verdict. The device is deliberately left at status
        // 0 (firmware reset): netd owns ACK/DRIVER/FEATURES_OK/DRIVER_OK.
        crate::serial_println!(
            "[NET] handoff ready handle={} bdf={:?} iova={:#x} len={:#x} msix={}",
            handle,
            dev.bdf,
            nc::NETD_DMA_IOVA_BASE,
            nc::NETD_DMA_WINDOW_LEN,
            if msix_armed { 1 } else { 0 }
        );
    }
}

#[cfg(all(feature = "pci-program", feature = "iommu-program"))]
pub use imp::run as run_net_boot_test;

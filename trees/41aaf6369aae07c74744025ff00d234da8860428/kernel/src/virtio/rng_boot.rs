//! # VirtIO-RNG boot bring-up (lane-08 round-5)
//!
//! Kernel-side virtio-rng driver executed once during boot, mirroring
//! the `net_boot`/`boot_selftest` paths end-to-end through the same
//! machinery:
//!
//!   PCI topology probe → ECAM command enable → vendor-cap parse →
//!   broker manifest/provision/`deliver_mmio` grant over the register
//!   BAR → `open_authorized_domain` + `attach_and_program_device` (VT-d
//!   context for the *third* BDF — domain 3 / attachment 3; blk used
//!   1/1, net 2/2) → PMM-backed DMA window mapped IOVA→HPA via
//!   `map_domain_iova` → device reset / status / feature negotiation
//!   (VERSION_1 + IOMMU_PLATFORM only — the entropy device defines no
//!   feature bits) → single split requestq → one device-writable
//!   descriptor posted → bounded used-ring poll → bytes copied into
//!   `crate::entropy::ENTROPY_POOL` after the constant-byte liveness
//!   pin.
//!
//! Marker contract (serial):
//!   `[RNG] virtio-rng device not present: SKIP`    — absent device, clean
//!   `[RNG] device found bdf=… vendor= device=`     — probe hit
//!   `[RNG] virtio-pci transport initialized`       — caps parsed, BAR
//!                                                    mapped, single-BAR
//!                                                    contract holds
//!   `[RNG] broker MMIO grant issued base= len=`    — register-BAR grant
//!   `[RNG] dma window hpa= iova= len=`             — VT-d mapping live
//!   `[RNG] virtio-rng negotiated features=…`       — FEATURES_OK stuck
//!   `[RNG] device status DRIVER_OK queues=1 size=` — requestq armed
//!   `[RNG] n=<len> h=<hex>`                        — real entropy proof:
//!                                                    used-len bytes
//!                                                    device-DMA'd, first
//!                                                    ≤32 rendered hex
//!   `[RNG] pool filled bytes=<n>`                  — reservoir accepted
//!   `[RNG] FAIL reason=<tag>`                      — fail-closed exit
//!                                                    (incl.
//!                                                    `constant-entropy`
//!                                                    when every byte is
//!                                                    identical — the
//!                                                    trivially-broken-
//!                                                    backend refusal)
//!
//! Deliberate scope cuts (see `virtio::rng`): single requestq, no
//! device feature bits, no MSI-X (the used-ring poll is the completion
//! contract — QEMU fills the descriptor synchronously on its default
//! /dev/urandom backend), no handoff-table registration. The queue
//! state is retained in `RNG_QUEUE` so `SYS_GET_RANDOM` can post
//! another descriptor when the pool drains — real refills, never
//! fabricated bytes.

#[cfg(all(feature = "pci-program", feature = "iommu-program"))]
mod imp {
    use crate::acpi::mcfg::McfgEntry;
    use crate::pci::{ecam, topology::PciTopology};
    use crate::virtio::{rng, transport};
    use crate::virtio::transport::{mmio, VirtioPciDevice};

    /// Bounded used-ring poll iterations. TCG makes a fixed cycle count
    /// the honest bound — the same order of magnitude the blk/net
    /// drivers use per request; QEMU's urandom backend completes the
    /// descriptor synchronously on the doorbell kick.
    const RNG_POLL_ITERS: u32 = 50_000_000;

    /// Descriptor flag: buffer is device-writable (VirtIO §2.8.1).
    const DESC_F_WRITE: u16 = 2;

    /// Volatile write helpers into the kernel-mapped DMA window
    /// (`DIRECT_MAP_OFFSET`-translated PMM frames) — same contract as
    /// the net driver's window writes.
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

    /// Resolve a BAR base from the live config dump (64-bit BARs carry
    /// their upper dword in the next slot) — mirrors the blk/net helper.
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

    /// Broker-issued DMA-domain authority covering exactly the rng
    /// window — the same `build_*_authority` shape the blk/net paths
    /// use, with the rng device's identity/ids (domain 3 / attachment
    /// 3; blk used 1/1, net 2/2) and `RNG_DMA_IOVA_BASE..+LEN` as the
    /// only authorized IOVA span.
    fn build_rng_authority() -> Result<
        crate::platform::broker::authority::DmaDomainAuthority<8>,
        &'static str,
    > {
        use crate::platform::broker::authority::{
            DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken,
            DeviceIdentity, DmaBufferKind, DmaDomainAuthority, DmaDomainGeneration,
            DmaDomainId as BrokerDomainId, DmaDomainToken, DmaPermissions, MemoryDomainId,
        };

        let mem_id = MemoryDomainId::allocate().map_err(|_| "mem-id")?;
        let dom_id = BrokerDomainId::new(3).map_err(|_| "dom-id")?;
        let dom_token = DmaDomainToken::new(dom_id, DmaDomainGeneration::initial());
        let attachment = DeviceAttachmentToken::new(
            DeviceAttachmentId::new(3).map_err(|_| "att-id")?,
            DeviceAttachmentGeneration::initial(),
            DeviceAttachmentGeneration::initial(),
            dom_token,
            DeviceIdentity::new(0x1af4, rng::VIRTIO_PCI_DEVICE_ID_RNG as u64)
                .map_err(|_| "identity")?,
        );
        let mut authority =
            DmaDomainAuthority::<8>::new(mem_id, dom_token, attachment)
                .map_err(|_| "authority-new")?;
        authority
            .add_range(
                rng::RNG_DMA_IOVA_BASE,
                rng::RNG_DMA_WINDOW_LEN,
                DmaPermissions {
                    read: true,
                    write: true,
                },
                DmaBufferKind::Pinned,
            )
            .map_err(|_| "add-range")?;
        Ok(authority)
    }

    /// Live requestq state retained after the boot fill so
    /// `SYS_GET_RANDOM` can refill the drained pool with a fresh
    /// device-request — the same descriptor is reposted each time.
    struct RngQueueState {
        /// Register-BAR base (QEMU virtio caps share the BAR, proven by
        /// `mmio_bar()` at bring-up).
        bar_phys: u64,
        /// Notify capability offset + queue_notify_off × multiplier.
        doorbell_off: u64,
        /// Kernel VA of the translated DMA window.
        win_virt: u64,
        /// Avail-ring index (monotonic — next slot to publish).
        avail_idx: u16,
        /// Used-ring completions consumed so far.
        used_seen: u16,
    }

    /// `Some` once the boot path armed the queue; `None` when the device
    /// is absent or the bring-up failed before DRIVER_OK — `refill_pool`
    /// is a no-op in every unarmed state.
    static RNG_QUEUE: crate::irqmutex::IrqMutex<Option<RngQueueState>> =
        crate::irqmutex::IrqMutex::new(None);

    /// Post descriptor 0 (device-writable, `RNG_BUF_LEN` bytes at
    /// `RNG_BUF_OFF`), kick the doorbell, and bound-poll the used ring
    /// for exactly one completion. On success returns the device-written
    /// length and advances `used_seen`; on timeout returns `None`. Runs
    /// under the `RNG_QUEUE` lock so boot fill and syscall refills
    /// serialize.
    fn request_entropy(st: &mut RngQueueState) -> Option<u32> {
        unsafe {
            let d = st.win_virt + rng::RNG_DESC_OFF;
            w64(d, 0, rng::RNG_DMA_IOVA_BASE + rng::RNG_BUF_OFF);
            w32(d, 8, rng::RNG_BUF_LEN as u32);
            w16(d, 12, DESC_F_WRITE);
            w16(d, 14, 0);
            let slot = (st.avail_idx % rng::RNG_QUEUE_SIZE) as u64;
            w16(st.win_virt, rng::RNG_AVAIL_OFF + 4 + slot * 2, 0);
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            w16(st.win_virt, rng::RNG_AVAIL_OFF + 2, st.avail_idx + 1);
        }
        st.avail_idx = st.avail_idx.wrapping_add(1);
        if mmio::notify_queue(st.bar_phys, st.doorbell_off, rng::RNG_REQUEST_QUEUE).is_err() {
            return None;
        }
        let want = st.used_seen.wrapping_add(1);
        for _ in 0..RNG_POLL_ITERS {
            let idx = unsafe { r16(st.win_virt, rng::RNG_USED_OFF + 2) };
            if idx == want {
                let len = unsafe {
                    u32::from_le(core::ptr::read_volatile(
                        (st.win_virt + rng::RNG_USED_OFF + 8) as *const u32
                    ))
                };
                st.used_seen = want;
                return Some(len);
            }
            core::hint::spin_loop();
        }
        None
    }

    /// `SYS_GET_RANDOM` refill hook: post a fresh entropy request on the
    /// retained queue and append what arrives to the kernel pool after
    /// the same constant-byte liveness pin the boot fill applies.
    /// Returns bytes accepted into the pool (0 when unarmed, timed out,
    /// or refused). Bounded — at most `RNG_POLL_ITERS` of polling and
    /// `RNG_BUF_LEN` of copy, callable from syscall context.
    pub fn refill_pool() -> usize {
        let mut guard = RNG_QUEUE.lock();
        let Some(st) = guard.as_mut() else {
            return 0;
        };
        let Some(len) = request_entropy(st) else {
            return 0;
        };
        let n = (len as usize).min(rng::RNG_BUF_LEN as usize);
        if n == 0 {
            return 0;
        }
        let mut tmp = [0u8; crate::entropy::ENTROPY_POOL_SIZE];
        unsafe {
            for (i, b) in tmp[..n].iter_mut().enumerate() {
                *b = r8(st.win_virt, rng::RNG_BUF_OFF + i as u64);
            }
        }
        // A constant page is a stuck/dead backend signature — refuse it
        // here too; the syscall then honestly reports 0 bytes.
        if crate::entropy::constant_byte(&tmp[..n]).is_some() {
            return 0;
        }
        crate::entropy::ENTROPY_POOL.fill(&tmp[..n])
    }

    /// The whole kernel-side bring-up. Every failure path prints
    /// `[RNG] FAIL reason=<tag>` and returns — the boot continues
    /// regardless; nothing here may panic or wedge.
    pub fn run(mcfg_entries: &[McfgEntry], topology: &PciTopology) {
        // ── 1. Probe: first virtio-rng function anywhere in the topology.
        let rng_dev = topology.devices.iter().find(|dev| {
            dev.vendor_id == transport::VIRTIO_PCI_VENDOR_ID
                && (dev.device_id == rng::VIRTIO_PCI_DEVICE_ID_RNG
                    || dev.device_id == rng::VIRTIO_PCI_DEVICE_ID_RNG_TRANSITIONAL)
        });
        let Some(dev) = rng_dev else {
            crate::serial_println!("[RNG] virtio-rng device not present: SKIP");
            return;
        };
        crate::serial_println!(
            "[RNG] device found bdf={:?} vendor={:04x} device={:04x}",
            dev.bdf,
            dev.vendor_id,
            dev.device_id
        );

        let Some(entry_cfg) = ecam::mcfg_entry_for_bus(mcfg_entries, dev.bdf.bus) else {
            crate::serial_println!("[RNG] FAIL reason=ecam-entry-absent");
            return;
        };
        if ecam::write_config_u32(entry_cfg, dev.bdf, 0x04, 0x0000_0007).is_err() {
            crate::serial_println!("[RNG] FAIL reason=command-write");
            return;
        }

        let mut device_model = VirtioPciDevice::new(dev.bdf, dev.vendor_id, dev.device_id);
        let config_dump = ecam::read_config_dump(entry_cfg, dev.bdf);
        if let Err(err) = device_model.parse_capabilities(&config_dump) {
            crate::serial_println!("[RNG] FAIL reason=cap-parse {:?}", err);
            return;
        }
        let Some(common_cap) = device_model.common_cfg else {
            crate::serial_println!("[RNG] FAIL reason=no-common-cfg");
            return;
        };
        // Every runtime-dereferenced cap must name the same BAR (single
        // register-grant model — the blk/net contract).
        if device_model.mmio_bar().is_err() {
            crate::serial_println!("[RNG] FAIL reason=divergent-cap-bars");
            return;
        }
        let Some(notify_cap) = device_model.notify_cfg else {
            crate::serial_println!("[RNG] FAIL reason=no-notify-cfg");
            return;
        };
        let bar_phys = bar_base_from_dump(&config_dump, common_cap.bar);
        if bar_phys == 0 {
            crate::serial_println!("[RNG] FAIL reason=bar-absent");
            return;
        }
        crate::mm::vmm::map_mmio_region(bar_phys, 0x1_0000);
        crate::serial_println!("[RNG] virtio-pci transport initialized");

        // ── 2. Broker grant over the register BAR (same flow as blk/net).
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
                    crate::serial_println!("[RNG] FAIL reason=bad-bdf");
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
            crate::serial_println!("[RNG] FAIL reason=manifest-register");
            return;
        }
        let mut broker = crate::platform::broker::DeviceBroker::new(&broker_manifest);
        let mut broker_session = match broker.provision_device::<16>(broker_device_id) {
            Ok(s) => s,
            Err(err) => {
                crate::serial_println!("[RNG] FAIL reason=provision {:?}", err);
                return;
            }
        };
        let mmio_grant = match broker.deliver_mmio(broker_device_id, bar_phys, 0x1_0000) {
            Ok(g) => g,
            Err(err) => {
                crate::serial_println!("[RNG] FAIL reason=deliver-mmio {:?}", err);
                broker.release_provisioned(broker_session);
                return;
            }
        };
        if broker_session.receive_mmio(mmio_grant).is_err() {
            crate::serial_println!("[RNG] FAIL reason=receive-mmio");
            broker.release_provisioned(broker_session);
            return;
        }
        broker.release_provisioned(broker_session);
        crate::serial_println!(
            "[RNG] broker MMIO grant issued base={:#x} len={:#x}",
            mmio_grant.base(),
            mmio_grant.length()
        );
        let bar_phys = mmio_grant.base();

        // ── 3. VT-d: authorized domain + context for the rng BDF
        // (domain 3 — blk owns 1, net 2). Identical entry points as the
        // earlier attaches.
        let mgr_auth = match build_rng_authority() {
            Ok(a) => a,
            Err(reason) => {
                crate::serial_println!("[RNG] FAIL reason=authority-{}", reason);
                return;
            }
        };
        let domain = match crate::iommu::open_authorized_domain(mgr_auth) {
            Ok(d) => d,
            Err(err) => {
                crate::serial_println!("[RNG] FAIL reason=domain {:?}", err);
                return;
            }
        };
        if let Err(err) = crate::iommu::attach_and_program_device(domain, dev.bdf) {
            crate::serial_println!("[RNG] FAIL reason=attach-context {:?}", err);
            return;
        }

        // ── 4. DMA window: one PMM page, mapped IOVA→HPA in the domain.
        let Some(hpa) = crate::mm::pmm::PMM
            .lock()
            .allocate(rng::RNG_DMA_ORDER)
        else {
            crate::serial_println!("[RNG] FAIL reason=pmm-alloc");
            return;
        };
        if let Err(err) = crate::iommu::map_domain_iova(
            domain,
            crate::iommu::Iova(rng::RNG_DMA_IOVA_BASE),
            crate::iommu::Hpa(hpa.as_u64()),
            rng::RNG_DMA_WINDOW_LEN,
            crate::iommu::DmaPerms {
                read: true,
                write: true,
            },
        ) {
            crate::serial_println!("[RNG] FAIL reason=iova-map {:?}", err);
            return;
        }
        let win_virt = hpa.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET;
        // Zero the whole window before the device can observe it.
        unsafe {
            core::ptr::write_bytes(win_virt as *mut u8, 0, rng::RNG_DMA_WINDOW_LEN as usize);
        }
        crate::serial_println!(
            "[RNG] dma window hpa={:#x} iova={:#x} len={:#x}",
            hpa.as_u64(),
            rng::RNG_DMA_IOVA_BASE,
            rng::RNG_DMA_WINDOW_LEN
        );

        // ── 5. Device init: reset → ACK → DRIVER → features → FEATURES_OK.
        let common_off = common_cap.offset;
        if mmio::reset_device(bar_phys, common_off).is_err()
            || mmio::set_device_status(bar_phys, common_off, 0x01).is_err()
            || mmio::set_device_status(bar_phys, common_off, 0x03).is_err()
        {
            crate::serial_println!("[RNG] FAIL reason=status-init");
            return;
        }
        let offered = match mmio::read_device_features(bar_phys, common_off) {
            Ok(f) => f,
            Err(_) => {
                crate::serial_println!("[RNG] FAIL reason=feat-read");
                return;
            }
        };
        let accepted = match rng::negotiate_rng_features(offered) {
            Ok(a) => a,
            Err(err) => {
                crate::serial_println!("[RNG] FAIL reason=negotiate {:?}", err);
                return;
            }
        };
        if mmio::write_driver_features(bar_phys, common_off, accepted).is_err()
            || mmio::set_device_status(bar_phys, common_off, 0x0B).is_err()
        {
            crate::serial_println!("[RNG] FAIL reason=feat-write");
            return;
        }
        // FEATURES_OK must stick — a device that refuses negotiation
        // clears it on readback (VirtIO §3.1.1).
        match mmio::get_device_status(bar_phys, common_off) {
            Ok(s) if s & 0x08 != 0 => {}
            _ => {
                crate::serial_println!(
                    "[RNG] FAIL reason=features-ok-rejected offered={:#x}",
                    offered
                );
                return;
            }
        }
        crate::serial_println!("[RNG] virtio-rng negotiated features={:#x}", accepted);
        let num_queues = match mmio::read_num_queues(bar_phys, common_off) {
            Ok(n) => n,
            Err(_) => {
                crate::serial_println!("[RNG] FAIL reason=num-queues");
                return;
            }
        };
        if num_queues < 1 {
            crate::serial_println!("[RNG] FAIL reason=queues-missing num={}", num_queues);
            return;
        }

        // ── 6. Queue programming (split ring, polling contract — the
        // MSI-X arm is a documented scope cut: completions are observed
        // on the used ring, so `queue_msix_vector` gets the 0xFFFF
        // no-vector sentinel via `queue_msix_word(None)`).
        let max = match mmio::select_queue(bar_phys, common_off, rng::RNG_REQUEST_QUEUE) {
            Ok(m) => m,
            Err(_) => {
                crate::serial_println!("[RNG] FAIL reason=q-select");
                return;
            }
        };
        if max < rng::RNG_QUEUE_SIZE {
            crate::serial_println!("[RNG] FAIL reason=queue-size max={}", max);
            return;
        }
        let notify_off = match mmio::setup_queue(
            bar_phys,
            common_off,
            rng::RNG_REQUEST_QUEUE,
            rng::RNG_QUEUE_SIZE,
            crate::virtio::msix::queue_msix_word(None),
            rng::RNG_DMA_IOVA_BASE + rng::RNG_DESC_OFF,
            rng::RNG_DMA_IOVA_BASE + rng::RNG_AVAIL_OFF,
            rng::RNG_DMA_IOVA_BASE + rng::RNG_USED_OFF,
        ) {
            Ok(off) => off,
            Err(err) => {
                crate::serial_println!("[RNG] FAIL reason=q-setup {:?}", err);
                return;
            }
        };
        if mmio::set_device_status(bar_phys, common_off, 0x0F).is_err() {
            crate::serial_println!("[RNG] FAIL reason=driver-ok");
            return;
        }
        crate::serial_println!(
            "[RNG] device status DRIVER_OK queues=1 size={}",
            rng::RNG_QUEUE_SIZE
        );
        let doorbell_off = match device_model.compute_notify_offset(notify_off) {
            Ok((bar, off)) if bar == notify_cap.bar => off,
            _ => {
                crate::serial_println!("[RNG] FAIL reason=notify-offset");
                return;
            }
        };

        // ── 7. Entropy request: descriptor 0 → RNG_BUF_LEN writable
        // bytes at RNG_BUF_OFF, kick, bounded poll for the used entry.
        let mut state = RngQueueState {
            bar_phys,
            doorbell_off,
            win_virt,
            avail_idx: 0,
            used_seen: 0,
        };
        let Some(len) = request_entropy(&mut state) else {
            crate::serial_println!("[RNG] FAIL reason=entropy-timeout");
            return;
        };
        let n = (len as usize).min(rng::RNG_BUF_LEN as usize);
        if n == 0 {
            crate::serial_println!("[RNG] FAIL reason=empty-fill used_len={}", len);
            return;
        }
        let mut sample = [0u8; crate::entropy::ENTROPY_POOL_SIZE];
        unsafe {
            for (i, b) in sample[..n].iter_mut().enumerate() {
                *b = r8(win_virt, rng::RNG_BUF_OFF + i as u64);
            }
        }
        // Liveness pin: a trivially-broken backend hands back a constant
        // page (all-zero being the canonical stuck case). Refuse it —
        // fail-closed, nothing enters the pool.
        if let Some(b) = crate::entropy::constant_byte(&sample[..n]) {
            crate::serial_println!("[RNG] FAIL reason=constant-entropy byte={:#04x} n={}", b, n);
            return;
        }
        // Evidence line: count + first ≤32 bytes hex (bounded render).
        let show = core::cmp::min(n, 32);
        let mut hex = [0u8; 64];
        for (i, b) in sample[..show].iter().enumerate() {
            hex[2 * i] = b"0123456789abcdef"[(b >> 4) as usize];
            hex[2 * i + 1] = b"0123456789abcdef"[(b & 0xF) as usize];
        }
        crate::serial_println!(
            "[RNG] n={} h={}",
            n,
            core::str::from_utf8(&hex[..2 * show]).unwrap_or("?")
        );
        let accepted = crate::entropy::ENTROPY_POOL.fill(&sample[..n]);
        crate::serial_println!("[RNG] pool filled bytes={}", accepted);

        // Retain the armed queue for SYS_GET_RANDOM refills (the device
        // stays DRIVER_OK; nothing else can reach it — no handoff-table
        // registration).
        *RNG_QUEUE.lock() = Some(state);
    }
}

#[cfg(all(feature = "pci-program", feature = "iommu-program"))]
pub use imp::{refill_pool, run as run_rng_boot_test};

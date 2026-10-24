//! Lane-08 virtio-rng (round-5): host tests for the pure policy module
//! (`kernel/src/virtio/rng.rs`) mounted as `crate::virtio::rng`, plus the
//! production `EntropyPool` (`kernel/src/entropy.rs` mounted verbatim as
//! `crate::entropy`) that `SYS_GET_RANDOM` drains.
//!
//! Coverage contract:
//!   - device-id classification (modern 0x1044 / transitional 0x1005 /
//!     blk+net+foreign IDs rejected)
//!   - feature negotiation: only VERSION_1|IOMMU_PLATFORM may be
//!     accepted (the entropy device defines no device feature bits);
//!     every other offered bit is dropped; missing VERSION_1 refuses
//!     fail-closed
//!   - DMA-window layout: ring + buffer regions inside the 4 KiB window,
//!     spec alignments, request buffer == pool capacity
//!   - entropy pool: fill/read drain semantics, no-overwrite bound,
//!     refill-after-drain, refused accounting
//!   - constant-byte liveness pin (the trivially-broken-backend refusal)
//!   - SYS_GET_RANDOM argument bounds: len clamp + flags discipline
#[cfg(test)]
mod tests {
    use crate::entropy::{
        constant_byte, get_random_flags_ok, get_random_len, EntropyPool,
        ENTROPY_POOL_SIZE, GET_RANDOM_MAX_LEN,
    };
    use crate::pci::device::Bdf;
    use crate::virtio::rng;
    use crate::virtio::transport::{
        VirtioPciDevice, VIRTIO_PCI_DEVICE_ID_BLOCK, VIRTIO_PCI_VENDOR_ID,
    };

    fn mock_bdf() -> Bdf {
        Bdf {
            segment: 0,
            bus: 0,
            device: 6,
            function: 0,
        }
    }

    // ── Device-id classification ────────────────────────────────────────────

    #[test]
    fn modern_rng_id_accepted() {
        let dev = VirtioPciDevice::new(mock_bdf(), VIRTIO_PCI_VENDOR_ID, 0x1044);
        assert!(rng::is_virtio_rng(&dev));
    }

    #[test]
    fn transitional_rng_id_accepted() {
        let dev = VirtioPciDevice::new(mock_bdf(), VIRTIO_PCI_VENDOR_ID, 0x1005);
        assert!(rng::is_virtio_rng(&dev));
    }

    #[test]
    fn blk_id_not_rng() {
        let dev = VirtioPciDevice::new(mock_bdf(), VIRTIO_PCI_VENDOR_ID, VIRTIO_PCI_DEVICE_ID_BLOCK);
        assert!(!rng::is_virtio_rng(&dev));
    }

    #[test]
    fn net_id_not_rng() {
        // 0x1041 (net) must never classify as an entropy device — the
        // probe would attach a rng domain to the wrong function.
        let dev = VirtioPciDevice::new(mock_bdf(), VIRTIO_PCI_VENDOR_ID, 0x1041);
        assert!(!rng::is_virtio_rng(&dev));
    }

    #[test]
    fn foreign_vendor_not_rng() {
        let dev = VirtioPciDevice::new(mock_bdf(), 0x8086, 0x1044);
        assert!(!rng::is_virtio_rng(&dev));
    }

    // ── Feature negotiation ────────────────────────────────────────────────

    #[test]
    fn negotiate_typical_qemu_offer() {
        // QEMU virtio-rng-pci (iommu_platform=on, disable-legacy=on)
        // offers the transport bits plus reserved bits the driver mask
        // must drop — the entropy device defines no device feature bits.
        let offered = rng::VIRTIO_F_VERSION_1
            | rng::VIRTIO_F_IOMMU_PLATFORM
            | (1 << 28)   // RING_PACKED-era reserved low bit
            | (1 << 29)   // RING_EVENT_IDX
            | (1 << 34)   // RING_PACKED
            | (1 << 35);  // IN_ORDER
        let accepted = rng::negotiate_rng_features(offered).unwrap();
        assert_eq!(accepted, rng::RNG_DRIVER_FEATURE_MASK);
    }

    #[test]
    fn negotiate_drops_unknown_device_bits() {
        // Hypothetical future device bits (0..32) must never leak into
        // the accepted mask even when offered.
        let offered = rng::VIRTIO_F_VERSION_1 | 0x00FF_FFFF;
        let accepted = rng::negotiate_rng_features(offered).unwrap();
        assert_eq!(accepted, rng::VIRTIO_F_VERSION_1);
    }

    #[test]
    fn negotiate_refuses_nonmodern() {
        // Legacy-only offer (no VERSION_1): fail-closed refusal.
        let offered = rng::VIRTIO_F_IOMMU_PLATFORM | 1;
        assert_eq!(
            rng::negotiate_rng_features(offered),
            Err(rng::RngFeatureError::NotModern)
        );
    }

    // ── DMA-window layout ──────────────────────────────────────────────────

    #[test]
    fn layout_is_const_valid() {
        assert!(rng::layout_valid());
    }

    #[test]
    fn buffer_is_pool_sized_and_inside_window() {
        assert_eq!(rng::RNG_BUF_LEN, ENTROPY_POOL_SIZE as u64);
        assert!(rng::RNG_BUF_OFF + rng::RNG_BUF_LEN <= rng::RNG_DMA_WINDOW_LEN);
        assert!(rng::RNG_BUF_OFF >= rng::RNG_USED_OFF + 4 + rng::RNG_QUEUE_SIZE as u64 * 8);
    }

    #[test]
    fn iova_window_is_domain_unique() {
        // The rng IOVA window must never alias the net window — two
        // domains mapping the same IOVA span would make the VT-d
        // authority ranges overlap-in-effect across BDFs.
        assert_ne!(rng::RNG_DMA_IOVA_BASE, crate::virtio::net::NET_DMA_IOVA_BASE);
        assert!(
            rng::RNG_DMA_IOVA_BASE + rng::RNG_DMA_WINDOW_LEN
                <= crate::virtio::net::NET_DMA_IOVA_BASE
                || crate::virtio::net::NET_DMA_IOVA_BASE
                    + crate::virtio::net::NET_DMA_WINDOW_LEN
                    <= rng::RNG_DMA_IOVA_BASE
        );
    }

    // ── Constant-byte liveness pin ─────────────────────────────────────────

    #[test]
    fn constant_byte_flags_all_zero() {
        // The canonical trivially-broken backend.
        let page = [0u8; 64];
        assert_eq!(constant_byte(&page), Some(0));
    }

    #[test]
    fn constant_byte_flags_stuck_byte() {
        let page = [0xA5u8; 37];
        assert_eq!(constant_byte(&page), Some(0xA5));
    }

    #[test]
    fn constant_byte_passes_real_data() {
        let mut page = [0u8; 16];
        page[7] = 1;
        assert_eq!(constant_byte(&page), None);
    }

    #[test]
    fn constant_byte_empty_is_none() {
        assert_eq!(constant_byte(&[]), None);
    }

    // ── Entropy pool ───────────────────────────────────────────────────────

    #[test]
    fn pool_fill_then_read_drains() {
        let pool = EntropyPool::new();
        let src: [u8; 64] = core::array::from_fn(|i| i as u8);
        assert_eq!(pool.fill(&src), 64);
        assert_eq!(pool.available(), 64);
        let mut dst = [0u8; 64];
        assert_eq!(pool.read(&mut dst), 64);
        assert_eq!(dst, src);
        // Drain semantics: a second read sees nothing.
        assert_eq!(pool.read(&mut dst), 0);
        assert_eq!(pool.available(), 0);
    }

    #[test]
    fn pool_fill_never_overwrites() {
        let pool = EntropyPool::new();
        let src = [0xAAu8; ENTROPY_POOL_SIZE];
        assert_eq!(pool.fill(&src), ENTROPY_POOL_SIZE);
        // Full: every further byte is refused, not overwritten.
        assert_eq!(pool.fill(&[0xBB; 16]), 0);
        assert_eq!(pool.refused_total(), 16);
        let mut dst = [0u8; ENTROPY_POOL_SIZE];
        assert_eq!(pool.read(&mut dst), ENTROPY_POOL_SIZE);
        assert!(dst.iter().all(|&b| b == 0xAA));
    }

    #[test]
    fn pool_partial_fill_to_capacity() {
        let pool = EntropyPool::new();
        let src = [0x11u8; ENTROPY_POOL_SIZE + 40];
        assert_eq!(pool.fill(&src), ENTROPY_POOL_SIZE);
        assert_eq!(pool.refused_total(), 40);
    }

    #[test]
    fn pool_refill_after_drain_succeeds() {
        let pool = EntropyPool::new();
        let a = [0x01u8; ENTROPY_POOL_SIZE];
        assert_eq!(pool.fill(&a), ENTROPY_POOL_SIZE);
        let mut dst = [0u8; ENTROPY_POOL_SIZE];
        assert_eq!(pool.read(&mut dst), ENTROPY_POOL_SIZE);
        // Drained: a refill lands completely (the ring wrapped).
        let b: [u8; 32] = core::array::from_fn(|i| 0x80 + i as u8);
        assert_eq!(pool.fill(&b), 32);
        let mut out = [0u8; 32];
        assert_eq!(pool.read(&mut out), 32);
        assert_eq!(out, b);
    }

    #[test]
    fn pool_read_wraps_mid_content() {
        // Consume part, top up across the physical end, and prove the
        // wrapped bytes come back in order — the ring case the syscall
        // chunked copyout must mirror.
        let pool = EntropyPool::new();
        let a = [0x55u8; ENTROPY_POOL_SIZE];
        pool.fill(&a);
        let mut drop = [0u8; 100];
        assert_eq!(pool.read(&mut drop), 100);
        let b: [u8; 64] = core::array::from_fn(|i| i as u8);
        assert_eq!(pool.fill(&b), 64);
        let mut out = [0u8; ENTROPY_POOL_SIZE - 100 + 64];
        assert_eq!(pool.read(&mut out), out.len());
        assert!(out[..ENTROPY_POOL_SIZE - 100].iter().all(|&b| b == 0x55));
        assert_eq!(&out[ENTROPY_POOL_SIZE - 100..], &b[..]);
    }

    // ── SYS_GET_RANDOM argument bounds ─────────────────────────────────────

    #[test]
    fn getrandom_len_clamps_to_per_call_cap() {
        // Hark F-6: one call may take at most a quarter of the pool.
        assert_eq!(GET_RANDOM_MAX_LEN, 64);
        assert_eq!(GET_RANDOM_MAX_LEN as usize * 4, ENTROPY_POOL_SIZE);
        assert_eq!(get_random_len(0), 0);
        assert_eq!(get_random_len(32), 32, "init's `rand` (32 B) is unaffected");
        assert_eq!(get_random_len(GET_RANDOM_MAX_LEN), 64);
        assert_eq!(get_random_len(GET_RANDOM_MAX_LEN + 1), 64);
        assert_eq!(get_random_len(ENTROPY_POOL_SIZE as u64), 64);
        assert_eq!(get_random_len(u64::MAX), 64);
    }

    #[test]
    fn f6_one_max_call_leaves_pool_for_others() {
        // Re-enact a full pool + one maximal SYS_GET_RANDOM draw: three
        // quarters of the pool must remain for other components.
        let pool = EntropyPool::new();
        let seed: [u8; ENTROPY_POOL_SIZE] = core::array::from_fn(|i| i as u8 ^ 0xA5);
        assert_eq!(pool.fill(&seed), ENTROPY_POOL_SIZE);
        let mut kbuf = [0u8; GET_RANDOM_MAX_LEN as usize];
        let want = get_random_len(u64::MAX);
        assert_eq!(pool.read(&mut kbuf[..want]), 64);
        assert_eq!(pool.available(), ENTROPY_POOL_SIZE - 64);
    }

    #[test]
    fn f6_dispatch_uses_per_call_cap() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/syscall/mod.rs"
        ))
        .unwrap();
        let at = src.find("crate::syscall::abi::SYS_GET_RANDOM =>").unwrap();
        let arm = &src[at..at + 3500];
        assert!(arm.contains("crate::entropy::get_random_len(frame.rsi)"));
        assert!(arm.contains("[0u8; crate::entropy::GET_RANDOM_MAX_LEN as usize]"));
    }

    #[test]
    fn getrandom_flags_discipline() {
        // No flag bits are defined: 0 passes, anything else refuses.
        assert!(get_random_flags_ok(0));
        assert!(!get_random_flags_ok(1));
        assert!(!get_random_flags_ok(u64::MAX));
    }
}

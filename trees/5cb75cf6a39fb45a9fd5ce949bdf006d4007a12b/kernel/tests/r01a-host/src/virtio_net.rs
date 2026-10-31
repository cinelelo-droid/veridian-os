//! Lane-08 virtio-net MVP: host tests for the pure policy module
//! (`kernel/src/virtio/net.rs`) mounted as `crate::virtio::net`.
//!
//! Coverage contract:
//!   - device-id classification (modern 0x1041 / transitional 0x1000 /
//!     blk and foreign IDs rejected)
//!   - feature negotiation: only MAC|STATUS|VERSION_1|IOMMU_PLATFORM may
//!     be accepted; checksum/offload bits offered by the device are
//!     dropped; missing VERSION_1 or MAC refuse fail-closed
//!   - DMA-window layout: every ring/payload region inside the 16 KiB
//!     window, spec alignments, posted-buffer bound
//!   - ARP probe frame: exact wire bytes (broadcast dst, src MAC, IPv4
//!     ARP request to the SLIRP gateway)
//!   - rx parser: ethertype extraction + malformed/short refusal
#[cfg(test)]
mod tests {
    use crate::pci::device::Bdf;
    use crate::virtio::net;
    use crate::virtio::transport::{
        VirtioPciDevice, VIRTIO_PCI_DEVICE_ID_BLOCK, VIRTIO_PCI_VENDOR_ID,
    };

    fn mock_bdf() -> Bdf {
        Bdf {
            segment: 0,
            bus: 0,
            device: 5,
            function: 0,
        }
    }

    // ── Device-id classification ────────────────────────────────────────────

    #[test]
    fn modern_net_id_accepted() {
        let dev = VirtioPciDevice::new(mock_bdf(), VIRTIO_PCI_VENDOR_ID, 0x1041);
        assert!(net::is_virtio_net(&dev));
    }

    #[test]
    fn transitional_net_id_accepted() {
        let dev = VirtioPciDevice::new(mock_bdf(), VIRTIO_PCI_VENDOR_ID, 0x1000);
        assert!(net::is_virtio_net(&dev));
    }

    #[test]
    fn blk_id_not_net() {
        let dev = VirtioPciDevice::new(mock_bdf(), VIRTIO_PCI_VENDOR_ID, VIRTIO_PCI_DEVICE_ID_BLOCK);
        assert!(!net::is_virtio_net(&dev));
    }

    #[test]
    fn foreign_vendor_not_net() {
        let dev = VirtioPciDevice::new(mock_bdf(), 0x8086, 0x1041);
        assert!(!net::is_virtio_net(&dev));
    }

    // ── Feature negotiation ────────────────────────────────────────────────

    #[test]
    fn negotiate_typical_qemu_offer() {
        // QEMU virtio-net-pci (iommu_platform=on, disable-legacy=on)
        // offers a broad mask; the driver must accept only its own bits.
        let offered = net::VIRTIO_F_VERSION_1
            | net::VIRTIO_F_IOMMU_PLATFORM
            | net::VIRTIO_NET_F_MAC
            | net::VIRTIO_NET_F_STATUS
            | 1            // CSUM
            | (1 << 1)     // GUEST_CSUM
            | (1 << 7)     // GSO
            | (1 << 11)    // HOST_TSO4-ish family
            | (1 << 15)    // MRG_RXBUF
            | (1 << 17)    // CTRL_VQ
            | (1 << 22)    // MQ
            | (1 << 29)    // RING_EVENT_IDX
            | (1 << 34); // RING_PACKED
        let accepted = net::negotiate_net_features(offered).unwrap();
        assert_eq!(
            accepted,
            net::NET_DRIVER_FEATURE_MASK,
            "only MAC|STATUS|VERSION_1|IOMMU_PLATFORM may be accepted"
        );
        // No offload bit leaks through, even when offered.
        assert_eq!(accepted & 1, 0);
        assert_eq!(accepted & (1 << 15), 0);
        assert_eq!(accepted & (1 << 34), 0);
    }

    #[test]
    fn negotiate_refuses_no_version1() {
        // Transitional device without VERSION_1 -> NotModern.
        let offered = net::VIRTIO_NET_F_MAC | net::VIRTIO_NET_F_STATUS;
        assert_eq!(
            net::negotiate_net_features(offered),
            Err(net::NetFeatureError::NotModern)
        );
    }

    #[test]
    fn negotiate_refuses_no_mac() {
        let offered = net::VIRTIO_F_VERSION_1 | net::VIRTIO_F_IOMMU_PLATFORM;
        assert_eq!(
            net::negotiate_net_features(offered),
            Err(net::NetFeatureError::NoMac)
        );
    }

    #[test]
    fn negotiate_empty_offer_refuses() {
        assert_eq!(
            net::negotiate_net_features(0),
            Err(net::NetFeatureError::NotModern)
        );
    }

    // ── DMA-window layout ───────────────────────────────────────────────────

    #[test]
    fn layout_is_valid_and_inside_window() {
        assert!(net::layout_valid());
        assert_eq!(net::NET_DMA_ORDER, 2);
        assert_eq!(net::NET_DMA_WINDOW_LEN, 4 * 4096);
        // Every posted rx buffer inside the window.
        for i in 0..net::RX_POSTED {
            let base = net::rx_buf_iova(i);
            assert!(base >= net::NET_DMA_IOVA_BASE + net::RX_BUF_BASE);
            assert!(base + net::RX_BUF_LEN <= net::NET_DMA_IOVA_BASE + net::NET_DMA_WINDOW_LEN);
        }
        // Ring offsets satisfy the split-ring alignments (16/2/4).
        assert_eq!(net::RX_DESC_OFF % 16, 0);
        assert_eq!(net::TX_DESC_OFF % 16, 0);
        assert_eq!(net::RX_USED_OFF % 4, 0);
        assert_eq!(net::TX_USED_OFF % 4, 0);
        // tx payload region doesn't collide with rx buffers.
        assert!(net::TX_FRAME_OFF + net::TX_FRAME_CAP <= net::RX_BUF_BASE);
        // Net window never aliases the blk G3 window's IOVA range.
        assert!(net::NET_DMA_IOVA_BASE != 0x4002_0000);
    }

    #[test]
    fn window_geometry_matches_queue_gate_extents() {
        // queue_gate::ring_extents(size) is the geometry the setup gate
        // enforces; our layout must cover those extents at the offsets.
        let (desc, avail, used) =
            crate::virtio::queue_gate::ring_extents(net::NET_QUEUE_SIZE).unwrap();
        assert!(net::RX_DESC_OFF + desc <= net::RX_AVAIL_OFF);
        assert!(net::RX_AVAIL_OFF + avail <= net::RX_USED_OFF);
        assert!(net::RX_USED_OFF + used <= net::TX_DESC_OFF);
        assert!(net::TX_DESC_OFF + desc <= net::TX_AVAIL_OFF);
        assert!(net::TX_AVAIL_OFF + avail <= net::TX_USED_OFF);
        assert!(net::TX_USED_OFF + used <= net::TX_FRAME_OFF);
    }

    // ── ARP probe frame ─────────────────────────────────────────────────────

    #[test]
    fn arp_request_wire_bytes() {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        let f = net::build_arp_request(&mac, net::SLIRP_GUEST_IP, net::SLIRP_GATEWAY_IP);
        assert_eq!(f.len(), 42);
        // Ethernet: broadcast dst, our src, ARP ethertype.
        assert_eq!(&f[0..6], &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
        assert_eq!(&f[6..12], &mac);
        assert_eq!(&f[12..14], &[0x08, 0x06]);
        // ARP: htype=1, ptype=0x0800, hlen=6, plen=4, oper=1.
        assert_eq!(&f[14..16], &[0x00, 0x01]);
        assert_eq!(&f[16..18], &[0x08, 0x00]);
        assert_eq!(f[18], 6);
        assert_eq!(f[19], 4);
        assert_eq!(&f[20..22], &[0x00, 0x01]);
        // sha = our MAC, spa = 0.0.0.0, tha = zero, tpa = 10.0.2.2.
        assert_eq!(&f[22..28], &mac);
        assert_eq!(&f[28..32], &[10, 0, 2, 15]);
        assert_eq!(&f[32..38], &[0; 6]);
        assert_eq!(&f[38..42], &[10, 0, 2, 2]);
    }

    #[test]
    fn arp_frame_fits_tx_region_with_header() {
        let total = net::VIRTIO_NET_HDR_LEN + net::ARP_FRAME_LEN as u64;
        assert!(total <= net::TX_FRAME_CAP);
    }

    // ── rx parser ──────────────────────────────────────────────────────────

    #[test]
    fn rx_ethertype_extracted_past_net_header() {
        // hdr(12, VERSION_1) + eth hdr(14): ethertype at bytes 24..26 of
        // the posted buffer.
        let mut buf = [0u8; 64];
        buf[24] = 0x08;
        buf[25] = 0x06;
        assert_eq!(net::rx_frame_ethertype(&buf, 26), Some(0x0806));
        buf[24] = 0x08;
        buf[25] = 0x00;
        assert_eq!(net::rx_frame_ethertype(&buf, 60), Some(0x0800));
    }

    #[test]
    fn rx_parser_refuses_short_and_undersized() {
        let buf = [0u8; 64];
        // len covers hdr+eth-hdr at minimum or it is not a frame.
        assert_eq!(net::rx_frame_ethertype(&buf, 25), None);
        assert_eq!(net::rx_frame_ethertype(&buf[..24], 60), None);
        assert_eq!(net::rx_frame_ethertype(&buf, 0), None);
    }

    // ── DHCP discover probe ────────────────────────────────────────────────

    #[test]
    fn dhcp_discover_wire_bytes() {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        let f = net::build_dhcp_discover(&mac, 0x3903_F326);
        assert_eq!(f.len(), 292);
        assert_eq!(&f[0..6], &[0xFF; 6]);
        assert_eq!(&f[6..12], &mac);
        assert_eq!(&f[12..14], &[0x08, 0x00]); // IPv4
        assert_eq!(f[14], 0x45); // ihl 5, ver 4
        assert_eq!(f[23], 17); // UDP
        assert_eq!(&f[26..30], &[0, 0, 0, 0]); // src 0.0.0.0
        assert_eq!(&f[30..34], &[255, 255, 255, 255]);
        // The IP checksum is real: recompute over the emitted header.
        assert_eq!(net::ip_checksum(&f[14..34]), 0);
        assert_eq!(&f[34..38], &[0, 68, 0, 67]); // UDP 68 -> 67
        assert_eq!(f[42], 1); // BOOTREQUEST
        assert_eq!(f[43], 1); // htype ethernet
        assert_eq!(f[44], 6); // hlen
        assert_eq!(&f[46..50], &0x3903_F326u32.to_be_bytes()); // xid
        assert_eq!(&f[42 + 28..42 + 34], &mac); // chaddr
        assert_eq!(&f[278..282], &[99, 130, 83, 99]); // magic cookie
        assert_eq!(&f[282..285], &[53, 1, 1]); // DHCPDISCOVER
        assert_eq!(f[291], 255); // end
    }

    #[test]
    fn ip_checksum_known_vector() {
        // RFC 1071 / canonical zero-checksum-fixed-point check: the
        // checksum of a header containing its own checksum is 0.
        let mut hdr = [0u8; 20];
        hdr[0] = 0x45;
        hdr[9] = 17;
        hdr[16] = 255;
        hdr[17] = 255;
        hdr[18] = 255;
        hdr[19] = 255;
        let c = net::ip_checksum(&hdr);
        hdr[10] = (c >> 8) as u8;
        hdr[11] = (c & 0xFF) as u8;
        assert_eq!(net::ip_checksum(&hdr), 0);
        assert_ne!(c, 0);
    }
}

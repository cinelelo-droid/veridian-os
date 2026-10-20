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

    // ── Round-3: DHCP OFFER parse ──────────────────────────────────────────

    /// Build a SLIRP-shaped DHCPOFFER frame for parser coverage:
    /// eth + IPv4(csum) + UDP 67->68 (csum 0) + BOOTP op=2 with
    /// `yiaddr`/`siaddr` + optional magic-cookie options (as given).
    fn synth_dhcp_offer(
        our_mac: &[u8; 6],
        xid: u32,
        yiaddr: [u8; 4],
        siaddr: [u8; 4],
        src_ip: [u8; 4],
        options: &[u8],
        with_cookie: bool,
    ) -> [u8; 640] {
        let mut f = [0u8; 640];
        f[0..6].copy_from_slice(our_mac);
        f[6..12].copy_from_slice(&net::SLIRP_GATEWAY_MAC);
        f[12..14].copy_from_slice(&[0x08, 0x00]);
        let opt_bytes = if with_cookie { 4 + options.len() } else { 0 };
        let udp_len = 8 + 236 + opt_bytes;
        let ip_total = 20 + udp_len;
        let ip = 14;
        f[ip] = 0x45;
        f[ip + 2..ip + 4].copy_from_slice(&(ip_total as u16).to_be_bytes());
        f[ip + 8] = 255; // SLIRP emits ttl 255 on synthetic packets
        f[ip + 9] = 17;
        f[ip + 12..ip + 16].copy_from_slice(&src_ip);
        f[ip + 16..ip + 20].copy_from_slice(&[255, 255, 255, 255]);
        let c = net::ip_checksum(&f[ip..ip + 20]);
        f[ip + 10..ip + 12].copy_from_slice(&c.to_be_bytes());
        let udp = ip + 20;
        f[udp..udp + 2].copy_from_slice(&67u16.to_be_bytes());
        f[udp + 2..udp + 4].copy_from_slice(&68u16.to_be_bytes());
        f[udp + 4..udp + 6].copy_from_slice(&(udp_len as u16).to_be_bytes());
        let b = udp + 8;
        f[b] = 2; // BOOTREPLY
        f[b + 1] = 1;
        f[b + 2] = 6;
        f[b + 4..b + 8].copy_from_slice(&xid.to_be_bytes());
        f[b + 16..b + 20].copy_from_slice(&yiaddr);
        f[b + 20..b + 24].copy_from_slice(&siaddr);
        f[b + 28..b + 34].copy_from_slice(our_mac); // chaddr
        if with_cookie {
            let o = b + 236;
            f[o..o + 4].copy_from_slice(&[99, 130, 83, 99]);
            f[o + 4..o + 4 + options.len()].copy_from_slice(options);
        }
        f
    }

    #[test]
    fn dhcp_offer_parses_yiaddr_and_router_option() {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        // 53 offer, 54 server-id, 3 router, 51 lease, 1 mask, end.
        let opts = [
            53, 1, 2, // msg type OFFER
            54, 4, 10, 0, 2, 2, // server id
            3, 4, 10, 0, 2, 2, // router
            51, 4, 0, 0, 21, 0, // lease
            1, 4, 255, 255, 255, 0, // mask
            255,
        ];
        let f = synth_dhcp_offer(
            &mac,
            net::DHCP_XID,
            [10, 0, 2, 15],
            [10, 0, 2, 2],
            [10, 0, 2, 2],
            &opts,
            true,
        );
        let offer = net::parse_dhcp_offer(&f, net::DHCP_XID).expect("offer must parse");
        assert_eq!(offer.yiaddr, [10, 0, 2, 15]);
        assert_eq!(offer.gateway, [10, 0, 2, 2]);
    }

    #[test]
    fn dhcp_offer_gateway_fallbacks_siaddr_then_src() {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        // No router option; siaddr set -> siaddr wins.
        let opts = [53, 1, 2, 255];
        let f = synth_dhcp_offer(
            &mac,
            net::DHCP_XID,
            [10, 0, 2, 15],
            [10, 0, 2, 2],
            [10, 0, 2, 9],
            &opts,
            true,
        );
        let offer = net::parse_dhcp_offer(&f, net::DHCP_XID).unwrap();
        assert_eq!(offer.gateway, [10, 0, 2, 2]);
        // Bare BOOTP reply, no cookie, siaddr zero -> gw = ip source.
        let f2 = synth_dhcp_offer(
            &mac,
            net::DHCP_XID,
            [10, 0, 2, 15],
            [0, 0, 0, 0],
            [10, 0, 2, 2],
            &[],
            false,
        );
        let offer2 = net::parse_dhcp_offer(&f2, net::DHCP_XID).unwrap();
        assert_eq!(offer2.gateway, [10, 0, 2, 2]);
        assert_eq!(offer2.yiaddr, [10, 0, 2, 15]);
    }

    #[test]
    fn dhcp_offer_rejects_wrong_xid_nak_and_bad_checksum() {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        let opts = [53, 1, 2, 3, 4, 10, 0, 2, 2, 255];
        let f = synth_dhcp_offer(
            &mac,
            net::DHCP_XID,
            [10, 0, 2, 15],
            [10, 0, 2, 2],
            [10, 0, 2, 2],
            &opts,
            true,
        );
        // xid mismatch -> not our offer.
        assert!(net::parse_dhcp_offer(&f, 0xDEAD_BEEF).is_none());
        // NAK (msg type 6) instead of OFFER -> refuse.
        let nak_opts = [53, 1, 6, 3, 4, 10, 0, 2, 2, 255];
        let nak = synth_dhcp_offer(
            &mac,
            net::DHCP_XID,
            [10, 0, 2, 15],
            [10, 0, 2, 2],
            [10, 0, 2, 2],
            &nak_opts,
            true,
        );
        assert!(net::parse_dhcp_offer(&nak, net::DHCP_XID).is_none());
        // Corrupted IPv4 header checksum -> refuse.
        let mut bad = f;
        bad[24] ^= 0xFF;
        assert!(net::parse_dhcp_offer(&bad, net::DHCP_XID).is_none());
        // yiaddr zero -> refuse.
        let nolease = synth_dhcp_offer(
            &mac,
            net::DHCP_XID,
            [0, 0, 0, 0],
            [10, 0, 2, 2],
            [10, 0, 2, 2],
            &opts,
            true,
        );
        assert!(net::parse_dhcp_offer(&nolease, net::DHCP_XID).is_none());
        // Non-UDP, non-IPv4, truncated -> refuse.
        let mut tcp = f;
        tcp[23] = 6;
        // fix the checksum so the header is *valid* TCP — proto gate must refuse.
        tcp[24] = 0;
        tcp[25] = 0;
        let c = net::ip_checksum(&tcp[14..34]);
        tcp[24] = (c >> 8) as u8;
        tcp[25] = (c & 0xFF) as u8;
        assert!(net::parse_dhcp_offer(&tcp, net::DHCP_XID).is_none());
        assert!(net::parse_dhcp_offer(&f[..40], net::DHCP_XID).is_none());
        let mut arp = f;
        arp[12] = 0x08;
        arp[13] = 0x06;
        assert!(net::parse_dhcp_offer(&arp, net::DHCP_XID).is_none());
    }

    // ── Round-3: ICMP echo request/reply ───────────────────────────────────

    #[test]
    fn icmp_echo_request_wire_bytes() {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        let f = net::build_icmp_echo_request(
            &net::SLIRP_GATEWAY_MAC,
            &mac,
            [10, 0, 2, 15],
            [10, 0, 2, 2],
            1,
        );
        assert_eq!(f.len(), 74);
        assert_eq!(&f[0..6], &net::SLIRP_GATEWAY_MAC);
        assert_eq!(&f[6..12], &mac);
        assert_eq!(&f[12..14], &[0x08, 0x00]);
        assert_eq!(f[14], 0x45);
        assert_eq!(&f[16..18], &60u16.to_be_bytes()); // ip total 20+8+32
        assert_eq!(f[22], 64); // ttl
        assert_eq!(f[23], 1); // proto ICMP
        assert_eq!(&f[26..30], &[10, 0, 2, 15]);
        assert_eq!(&f[30..34], &[10, 0, 2, 2]);
        assert_eq!(net::ip_checksum(&f[14..34]), 0);
        // ICMP: type 8, code 0, id, seq 1, checksum verifies.
        assert_eq!(f[34], 8);
        assert_eq!(f[35], 0);
        assert_eq!(&f[38..40], &net::ICMP_ECHO_ID.to_be_bytes());
        assert_eq!(&f[40..42], &1u16.to_be_bytes());
        assert_eq!(net::ip_checksum(&f[34..74]), 0);
    }

    /// Turn a request into SLIRP's reply shape: swap mac/ip directions,
    /// set type 0, keep id/seq/payload, recompute the icmp checksum.
    /// (Real SLIRP returns the whole ICMP message mutated in place.)
    fn synth_icmp_reply(req: &[u8; net::ICMP_FRAME_LEN], ttl: u8) -> [u8; net::ICMP_FRAME_LEN] {
        let mut f = *req;
        let src_mac: [u8; 6] = f[6..12].try_into().unwrap();
        let dst_mac: [u8; 6] = f[0..6].try_into().unwrap();
        f[0..6].copy_from_slice(&src_mac);
        f[6..12].copy_from_slice(&dst_mac);
        let src_ip: [u8; 4] = f[26..30].try_into().unwrap();
        let dst_ip: [u8; 4] = f[30..34].try_into().unwrap();
        f[26..30].copy_from_slice(&dst_ip);
        f[30..34].copy_from_slice(&src_ip);
        f[22] = ttl;
        f[24] = 0;
        f[25] = 0;
        let c = net::ip_checksum(&f[14..34]);
        f[24] = (c >> 8) as u8;
        f[25] = (c & 0xFF) as u8;
        f[34] = 0; // echo reply
        f[36] = 0;
        f[37] = 0;
        let c = net::ip_checksum(&f[34..]);
        f[36] = (c >> 8) as u8;
        f[37] = (c & 0xFF) as u8;
        f
    }

    #[test]
    fn icmp_echo_reply_parses() {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        let req = net::build_icmp_echo_request(
            &net::SLIRP_GATEWAY_MAC,
            &mac,
            [10, 0, 2, 15],
            [10, 0, 2, 2],
            7,
        );
        let rep = synth_icmp_reply(&req, 255);
        let r = net::parse_icmp_echo_reply(&rep, net::ICMP_ECHO_ID).expect("reply must parse");
        assert_eq!(r.src_ip, [10, 0, 2, 2]);
        assert_eq!(r.seq, 7);
        assert_eq!(r.ttl, 255);
    }

    #[test]
    fn icmp_echo_reply_rejects_non_reply() {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        let req = net::build_icmp_echo_request(
            &net::SLIRP_GATEWAY_MAC,
            &mac,
            [10, 0, 2, 15],
            [10, 0, 2, 2],
            1,
        );
        // The request itself is type 8 -> not a reply.
        assert!(net::parse_icmp_echo_reply(&req, net::ICMP_ECHO_ID).is_none());
        // Right shape, wrong id -> not ours.
        let rep = synth_icmp_reply(&req, 255);
        assert!(net::parse_icmp_echo_reply(&rep, net::ICMP_ECHO_ID + 1).is_none());
        // Corrupted ICMP checksum -> refuse.
        let mut bad = rep;
        bad[40] ^= 0xFF;
        assert!(net::parse_icmp_echo_reply(&bad, net::ICMP_ECHO_ID).is_none());
        // Truncated frame -> refuse.
        assert!(net::parse_icmp_echo_reply(&rep[..50], net::ICMP_ECHO_ID).is_none());
    }

    // ── Round-3: ARP reply builder + request/response parse ────────────────

    #[test]
    fn arp_parse_handles_request_and_reply() {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        // Our own who-has request parses as oper=1 toward the gateway.
        let req = net::build_arp_request(&mac, net::SLIRP_GUEST_IP, net::SLIRP_GATEWAY_IP);
        let a = net::parse_arp(&req).unwrap();
        assert_eq!(a.oper, 1);
        assert_eq!(a.sha, mac);
        assert_eq!(a.spa, net::SLIRP_GUEST_IP);
        assert_eq!(a.tpa, net::SLIRP_GATEWAY_IP);
        // SLIRP's reply: oper=2, sha=gw mac, spa=10.0.2.2, tha=our mac.
        let rep = net::build_arp_reply(
            &net::SLIRP_GATEWAY_MAC,
            net::SLIRP_GATEWAY_IP,
            &mac,
            net::SLIRP_GUEST_IP,
        );
        let a = net::parse_arp(&rep).unwrap();
        assert_eq!(a.oper, 2);
        assert_eq!(a.sha, net::SLIRP_GATEWAY_MAC);
        assert_eq!(a.spa, net::SLIRP_GATEWAY_IP);
        assert_eq!(a.tha, mac);
        assert_eq!(a.tpa, net::SLIRP_GUEST_IP);
        // Non-ARP ethertype and truncation refuse.
        let mut ip = [0u8; 42];
        ip[12] = 0x08;
        ip[13] = 0x00;
        assert!(net::parse_arp(&ip).is_none());
        assert!(net::parse_arp(&req[..30]).is_none());
    }

    #[test]
    fn arp_reply_targets_requester() {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        let f = net::build_arp_reply(
            &mac,
            [10, 0, 2, 15],
            &net::SLIRP_GATEWAY_MAC,
            [10, 0, 2, 2],
        );
        // Unicast to the requester — never broadcast.
        assert_eq!(&f[0..6], &net::SLIRP_GATEWAY_MAC);
        assert_eq!(&f[6..12], &mac);
        assert_eq!(&f[20..22], &[0x00, 0x02]);
        assert_eq!(&f[28..32], &[10, 0, 2, 15]); // spa = us
        assert_eq!(&f[32..38], &net::SLIRP_GATEWAY_MAC); // tha
        assert_eq!(&f[38..42], &[10, 0, 2, 2]); // tpa
    }

    #[test]
    fn tx_slots_fit_region() {
        // Every tx payload slot + max frame stays inside TX_FRAME_CAP.
        assert!(net::TX_SLOT_ARP_REQ + net::VIRTIO_NET_HDR_LEN + net::ARP_FRAME_LEN as u64
            <= net::TX_FRAME_CAP);
        assert!(net::TX_SLOT_ARP_REPLY + net::VIRTIO_NET_HDR_LEN + net::ARP_FRAME_LEN as u64
            <= net::TX_FRAME_CAP);
        assert!(net::TX_SLOT_DHCP + net::VIRTIO_NET_HDR_LEN + net::DHCP_FRAME_LEN as u64
            <= net::TX_FRAME_CAP);
        assert!(net::TX_SLOT_ICMP + net::VIRTIO_NET_HDR_LEN + net::ICMP_FRAME_LEN as u64
            <= net::TX_FRAME_CAP);
        assert!(net::TX_SLOT_DNS + net::VIRTIO_NET_HDR_LEN + net::DNS_FRAME_MAX as u64
            <= net::TX_FRAME_CAP);
        // Slots don't overlap each other (layout order: arp-req < dhcp
        // < arp-reply < icmp < dns; dhcp is 0x130 wide, wider than the
        // 0x100 pitch).
        assert!(net::TX_SLOT_ARP_REQ + net::VIRTIO_NET_HDR_LEN + net::ARP_FRAME_LEN as u64
            <= net::TX_SLOT_DHCP);
        assert!(net::TX_SLOT_DHCP + net::VIRTIO_NET_HDR_LEN + net::DHCP_FRAME_LEN as u64
            <= net::TX_SLOT_ARP_REPLY);
        assert!(net::TX_SLOT_ARP_REPLY + net::VIRTIO_NET_HDR_LEN + net::ARP_FRAME_LEN as u64
            <= net::TX_SLOT_ICMP);
        assert!(net::TX_SLOT_ICMP + net::VIRTIO_NET_HDR_LEN + net::ICMP_FRAME_LEN as u64
            <= net::TX_SLOT_DNS);
    }

    // ── Round-4: DNS query builder ──────────────────────────────────────

    /// Build the pinned example.com query; returns (buffer, frame_len).
    fn dns_query(name: &str) -> ([u8; net::DNS_FRAME_MAX], usize) {
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        let mut buf = [0u8; net::DNS_FRAME_MAX];
        let n = net::build_dns_query(
            &net::SLIRP_GATEWAY_MAC,
            &mac,
            [10, 0, 2, 15],
            net::DNS_TXID,
            name,
            &mut buf,
        )
        .expect("query name must encode");
        (buf, n)
    }

    #[test]
    fn dns_encode_qname_wire_form() {
        let mut out = [0u8; net::DNS_QNAME_MAX];
        let n = net::dns_encode_qname("example.com", &mut out).unwrap();
        assert_eq!(n, 13);
        assert_eq!(
            &out[..13],
            &[7, b'e', b'x', b'a', b'm', b'p', b'l', b'e', 3, b'c', b'o', b'm', 0]
        );
        // Multi-label + single label.
        let n = net::dns_encode_qname("a.bc.d", &mut out).unwrap();
        assert_eq!(&out[..n], &[1, b'a', 2, b'b', b'c', 1, b'd', 0]);
        let n = net::dns_encode_qname("gateway", &mut out).unwrap();
        assert_eq!(&out[..n], &[7, b'g', b'a', b't', b'e', b'w', b'a', b'y', 0]);
        // Trailing dot is FQDN form — same wire bytes.
        let n = net::dns_encode_qname("example.com.", &mut out).unwrap();
        assert_eq!(n, 13);
        assert_eq!(out[0], 7);
        // A 63-byte label is the maximum legal one (needs 65 B of out).
        let l63 = "l".repeat(63);
        let mut wide = [0u8; 128];
        assert_eq!(net::dns_encode_qname(&l63, &mut wide), Some(65));
    }

    #[test]
    fn dns_encode_qname_fail_closed() {
        let mut out = [0u8; net::DNS_QNAME_MAX];
        // Empty name, empty interior label, leading dot.
        assert!(net::dns_encode_qname("", &mut out).is_none());
        assert!(net::dns_encode_qname("a..b", &mut out).is_none());
        assert!(net::dns_encode_qname(".a", &mut out).is_none());
        // Label over 63 octets.
        assert!(net::dns_encode_qname(&"l".repeat(64), &mut out).is_none());
        // Wire total over 255 octets (4 x 63-char labels + terminator
        // = 4*64+1 = 257).
        let big = format!("{}.{}.{}.{}", "l".repeat(63), "l".repeat(63), "l".repeat(63), "l".repeat(63));
        let mut wide = [0u8; 512];
        assert!(net::dns_encode_qname(&big, &mut wide).is_none());
        // Non-printable bytes refuse (a UTF-8 é is 0xC3 0xA9).
        assert!(net::dns_encode_qname("exámple.com", &mut out).is_none());
        // `out` too small refuses rather than truncating.
        let mut tiny = [0u8; 4];
        assert!(net::dns_encode_qname("example.com", &mut tiny).is_none());
        // And the encoder honours DNS_QNAME_MAX through the builder:
        // a name that encodes >64 B is refused at build time.
        let long = format!("{}.{}", "l".repeat(50), "m".repeat(30));
        let mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
        let mut frame = [0u8; net::DNS_FRAME_MAX];
        assert!(net::build_dns_query(
            &net::SLIRP_GATEWAY_MAC,
            &mac,
            [10, 0, 2, 15],
            net::DNS_TXID,
            &long,
            &mut frame
        )
        .is_none());
    }

    #[test]
    fn dns_query_wire_bytes() {
        let (buf, n) = dns_query(net::DNS_QUERY_NAME);
        let f = &buf[..n];
        // 14 eth + 20 ip + 8 udp + 12 hdr + 13 qname + 4 qtype/class.
        assert_eq!(n, 71);
        assert_eq!(&f[0..6], &net::SLIRP_GATEWAY_MAC);
        assert_eq!(&f[6..12], &[0x52, 0x54, 0x00, 0x12, 0x34, 0x56]);
        assert_eq!(&f[12..14], &[0x08, 0x00]);
        // IPv4: ihl5/ver4, total 57, ttl 64, proto 17, src yiaddr, dst DNS.
        assert_eq!(f[14], 0x45);
        assert_eq!(&f[16..18], &57u16.to_be_bytes());
        assert_eq!(f[22], 64);
        assert_eq!(f[23], 17);
        assert_eq!(&f[26..30], &[10, 0, 2, 15]);
        assert_eq!(&f[30..34], &[10, 0, 2, 3]);
        assert_eq!(net::ip_checksum(&f[14..34]), 0);
        // UDP: our sport -> 53, len 37, checksum present and valid.
        assert_eq!(&f[34..36], &net::DNS_SRC_PORT.to_be_bytes());
        assert_eq!(&f[36..38], &net::DNS_SERVER_PORT.to_be_bytes());
        assert_eq!(&f[38..40], &37u16.to_be_bytes());
        let wire_csum = u16::from_be_bytes([f[40], f[41]]);
        assert_ne!(wire_csum, 0, "a real UDP checksum is emitted");
        assert_eq!(
            net::udp_checksum([10, 0, 2, 15], [10, 0, 2, 3], &f[34..34 + 37]),
            0,
            "datagram incl. checksum field must fold to zero"
        );
        // DNS header: txid, flags RD|QR=0, qd=1, an/ns/ar=0.
        assert_eq!(&f[42..44], &net::DNS_TXID.to_be_bytes());
        assert_eq!(&f[44..46], &0x0100u16.to_be_bytes());
        assert_eq!(&f[46..48], &1u16.to_be_bytes());
        assert_eq!(&f[48..54], &[0; 6]);
        // Question: QNAME + QTYPE A + QCLASS IN.
        assert_eq!(
            &f[54..67],
            &[7, b'e', b'x', b'a', b'm', b'p', b'l', b'e', 3, b'c', b'o', b'm', 0]
        );
        assert_eq!(&f[67..71], &[0, 1, 0, 1]);
    }

    #[test]
    fn udp_checksum_pseudo_header_verified() {
        // Cross-check the pseudo-header contribution: zeroing the
        // checksum field then computing must reproduce exactly the
        // wire value the builder emitted (which already folded to 0).
        let (buf, n) = dns_query(net::DNS_QUERY_NAME);
        let f = &buf[..n];
        let mut udp = [0u8; 64];
        let ulen = u16::from_be_bytes([f[38], f[39]]) as usize;
        udp[..ulen].copy_from_slice(&f[34..34 + ulen]);
        udp[6] = 0;
        udp[7] = 0;
        let raw = net::udp_checksum([10, 0, 2, 15], [10, 0, 2, 3], &udp[..ulen]);
        let wire = if raw == 0 { 0xFFFF } else { raw };
        assert_eq!(wire.to_be_bytes(), [f[40], f[41]]);
        // A datagram whose checksum field is wrong must NOT fold to 0.
        let mut bad = udp;
        bad[6] ^= 0xFF;
        assert_ne!(
            net::udp_checksum([10, 0, 2, 15], [10, 0, 2, 3], &bad[..ulen]),
            0
        );
    }

    // ── Round-4: DNS response parser ────────────────────────────────────

    /// A SLIRP-shaped DNS response frame: our-mac <- gw-mac eth, IPv4
    /// `src_ip`->`dst_ip` proto 17 (real csum), UDP `sport`->`dport`,
    /// DNS hdr (txid/flags/qd/an) + `tail` (question echo + answer RRs).
    /// `csum_mode`: 0 absent, 1 real, 2 deliberately wrong.
    fn synth_dns_response(
        our_mac: &[u8; 6],
        src_ip: [u8; 4],
        dst_ip: [u8; 4],
        sport: u16,
        dport: u16,
        txid: u16,
        flags: u16,
        qd: u16,
        an: u16,
        tail: &[u8],
        csum_mode: u8,
    ) -> ([u8; 1024], usize) {
        let mut f = [0u8; 1024];
        let dns_len = 12 + tail.len();
        let udp_len = 8 + dns_len;
        let ip_total = 20 + udp_len;
        let frame_len = 14 + ip_total;
        f[0..6].copy_from_slice(our_mac);
        f[6..12].copy_from_slice(&net::SLIRP_GATEWAY_MAC);
        f[12..14].copy_from_slice(&[0x08, 0x00]);
        let ip = 14;
        f[ip] = 0x45;
        f[ip + 2..ip + 4].copy_from_slice(&(ip_total as u16).to_be_bytes());
        f[ip + 8] = 255; // SLIRP synthetic TTL
        f[ip + 9] = 17;
        f[ip + 12..ip + 16].copy_from_slice(&src_ip);
        f[ip + 16..ip + 20].copy_from_slice(&dst_ip);
        let c = net::ip_checksum(&f[ip..ip + 20]);
        f[ip + 10..ip + 12].copy_from_slice(&c.to_be_bytes());
        let udp = ip + 20;
        f[udp..udp + 2].copy_from_slice(&sport.to_be_bytes());
        f[udp + 2..udp + 4].copy_from_slice(&dport.to_be_bytes());
        f[udp + 4..udp + 6].copy_from_slice(&(udp_len as u16).to_be_bytes());
        let d = udp + 8;
        f[d..d + 2].copy_from_slice(&txid.to_be_bytes());
        f[d + 2..d + 4].copy_from_slice(&flags.to_be_bytes());
        f[d + 4..d + 6].copy_from_slice(&qd.to_be_bytes());
        f[d + 6..d + 8].copy_from_slice(&an.to_be_bytes());
        f[d + 12..d + 12 + tail.len()].copy_from_slice(tail);
        match csum_mode {
            1 => {
                let c = net::udp_checksum(src_ip, dst_ip, &f[udp..udp + udp_len]);
                let w = if c == 0 { 0xFFFF } else { c };
                f[udp + 6..udp + 8].copy_from_slice(&w.to_be_bytes());
            }
            2 => {
                let good = net::udp_checksum(src_ip, dst_ip, &f[udp..udp + udp_len]);
                let mut bad = good ^ 0x5A5A;
                if bad == 0 || bad == 0xFFFF {
                    bad = 0x1111;
                }
                f[udp + 6..udp + 8].copy_from_slice(&bad.to_be_bytes());
            }
            _ => {}
        }
        (f, frame_len)
    }

    /// Question-section tail for example.com (QNAME + QTYPE + QCLASS) —
    /// a real server echoes it; SLIRP's relay passes it through.
    const QUESTION_EXAMPLE_COM: &[u8] = &[
        7, b'e', b'x', b'a', b'm', b'p', b'l', b'e', 3, b'c', b'o', b'm', 0, 0, 1, 0, 1,
    ];
    /// A record answer: NAME = compression ptr to the question (0xC00C),
    /// TYPE A, CLASS IN, TTL 60, RDLEN 4, RDATA 93.184.216.34.
    const ANSWER_A_PTR: &[u8] = &[
        0xC0, 0x0C, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 216, 34,
    ];
    const OUR_MAC: [u8; 6] = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];

    #[test]
    fn dns_response_noerror_a_record() {
        let mut tail = Vec::new();
        tail.extend_from_slice(QUESTION_EXAMPLE_COM);
        tail.extend_from_slice(ANSWER_A_PTR);
        let (f, n) = synth_dns_response(
            &OUR_MAC,
            net::SLIRP_DNS_IP,
            [10, 0, 2, 15],
            53,
            net::DNS_SRC_PORT,
            net::DNS_TXID,
            0x8180, // QR + RD + RA, rcode NOERROR
            1,
            1,
            &tail,
            1,
        );
        let d = net::parse_dns_response(&f[..n], net::DNS_TXID, net::DNS_SRC_PORT)
            .expect("well-formed NOERROR response must parse");
        assert_eq!(d.rcode, 0);
        assert_eq!(d.ancount, 1);
        assert_eq!(d.qdcount, 1);
        assert_eq!(d.src_ip, [10, 0, 2, 3]);
        assert_eq!(d.dst_ip, [10, 0, 2, 15]);
        let a = d.answer.expect("A record expected");
        assert_eq!(a.ip, [93, 184, 216, 34]);
        assert_eq!(&a.name[..a.name_len], b"example.com");
    }

    #[test]
    fn dns_response_nxdomain_is_a_valid_response() {
        // NXDOMAIN: QR|RD|RA rcode=3, no answers — still parses.
        let (f, n) = synth_dns_response(
            &OUR_MAC,
            net::SLIRP_DNS_IP,
            [10, 0, 2, 15],
            53,
            net::DNS_SRC_PORT,
            net::DNS_TXID,
            0x8183,
            1,
            0,
            QUESTION_EXAMPLE_COM,
            1,
        );
        let d = net::parse_dns_response(&f[..n], net::DNS_TXID, net::DNS_SRC_PORT).unwrap();
        assert_eq!(d.rcode, 3);
        assert_eq!(d.ancount, 0);
        assert!(d.answer.is_none());
    }

    #[test]
    fn dns_response_cname_chain_skips_to_a() {
        // answer[0] = CNAME (ptr name, rdata = a literal target name),
        // answer[1] = A for the canonical name.
        let mut tail = Vec::new();
        tail.extend_from_slice(QUESTION_EXAMPLE_COM);
        // CNAME RR: name ptr 0xC00C, type 5, class 1, ttl 60, rdlen 7,
        // rdata = 01 'w' 03 'com' 00 ("w.com").
        tail.extend_from_slice(&[
            0xC0, 0x0C, 0, 5, 0, 1, 0, 0, 0, 60, 0, 7, 1, b'w', 3, b'c', b'o', b'm', 0,
        ]);
        // A RR for "w.com" as a literal (uncompressed) name.
        tail.extend_from_slice(&[
            1, b'w', 3, b'c', b'o', b'm', 0, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 216, 35,
        ]);
        let (f, n) = synth_dns_response(
            &OUR_MAC,
            net::SLIRP_DNS_IP,
            [10, 0, 2, 15],
            53,
            net::DNS_SRC_PORT,
            net::DNS_TXID,
            0x8180,
            1,
            2,
            &tail,
            1,
        );
        let d = net::parse_dns_response(&f[..n], net::DNS_TXID, net::DNS_SRC_PORT).unwrap();
        assert_eq!(d.ancount, 2);
        let a = d.answer.unwrap();
        assert_eq!(a.ip, [93, 184, 216, 35]);
        assert_eq!(&a.name[..a.name_len], b"w.com");

        // CNAME-only answer: parses, no A extracted, no crash.
        let mut tail2 = Vec::new();
        tail2.extend_from_slice(QUESTION_EXAMPLE_COM);
        tail2.extend_from_slice(&[
            0xC0, 0x0C, 0, 5, 0, 1, 0, 0, 0, 60, 0, 7, 1, b'w', 3, b'c', b'o', b'm', 0,
        ]);
        let (f2, n2) = synth_dns_response(
            &OUR_MAC,
            net::SLIRP_DNS_IP,
            [10, 0, 2, 15],
            53,
            net::DNS_SRC_PORT,
            net::DNS_TXID,
            0x8180,
            1,
            1,
            &tail2,
            1,
        );
        let d2 = net::parse_dns_response(&f2[..n2], net::DNS_TXID, net::DNS_SRC_PORT).unwrap();
        assert_eq!(d2.ancount, 1);
        assert!(d2.answer.is_none());
    }

    #[test]
    fn dns_response_rejects_bad_binding() {
        let mut tail = Vec::new();
        tail.extend_from_slice(QUESTION_EXAMPLE_COM);
        tail.extend_from_slice(ANSWER_A_PTR);
        // QR=0 (a query, not a response).
        let (f, n) = synth_dns_response(
            &OUR_MAC, net::SLIRP_DNS_IP, [10, 0, 2, 15],
            53, net::DNS_SRC_PORT, net::DNS_TXID, 0x0180, 1, 1, &tail, 1,
        );
        assert!(net::parse_dns_response(&f[..n], net::DNS_TXID, net::DNS_SRC_PORT).is_none());
        // Wrong txid on the wire AND on the want side.
        let (f, n) = synth_dns_response(
            &OUR_MAC, net::SLIRP_DNS_IP, [10, 0, 2, 15],
            53, net::DNS_SRC_PORT, net::DNS_TXID + 1, 0x8180, 1, 1, &tail, 1,
        );
        assert!(net::parse_dns_response(&f[..n], net::DNS_TXID, net::DNS_SRC_PORT).is_none());
        let (f, n) = synth_dns_response(
            &OUR_MAC, net::SLIRP_DNS_IP, [10, 0, 2, 15],
            53, net::DNS_SRC_PORT, net::DNS_TXID, 0x8180, 1, 1, &tail, 1,
        );
        assert!(net::parse_dns_response(&f[..n], net::DNS_TXID + 9, net::DNS_SRC_PORT).is_none());
        // Wrong sport / dport.
        let (f, n) = synth_dns_response(
            &OUR_MAC, net::SLIRP_DNS_IP, [10, 0, 2, 15],
            5353, net::DNS_SRC_PORT, net::DNS_TXID, 0x8180, 1, 1, &tail, 1,
        );
        assert!(net::parse_dns_response(&f[..n], net::DNS_TXID, net::DNS_SRC_PORT).is_none());
        let (f, n) = synth_dns_response(
            &OUR_MAC, net::SLIRP_DNS_IP, [10, 0, 2, 15],
            53, net::DNS_SRC_PORT + 1, net::DNS_TXID, 0x8180, 1, 1, &tail, 1,
        );
        assert!(net::parse_dns_response(&f[..n], net::DNS_TXID, net::DNS_SRC_PORT).is_none());
        // Not from the SLIRP relay address.
        let (f, n) = synth_dns_response(
            &OUR_MAC, [10, 0, 2, 9], [10, 0, 2, 15],
            53, net::DNS_SRC_PORT, net::DNS_TXID, 0x8180, 1, 1, &tail, 1,
        );
        assert!(net::parse_dns_response(&f[..n], net::DNS_TXID, net::DNS_SRC_PORT).is_none());
    }

    #[test]
    fn dns_response_rejects_malformed_frames() {
        let mut tail = Vec::new();
        tail.extend_from_slice(QUESTION_EXAMPLE_COM);
        tail.extend_from_slice(ANSWER_A_PTR);
        let (f, n) = synth_dns_response(
            &OUR_MAC, net::SLIRP_DNS_IP, [10, 0, 2, 15],
            53, net::DNS_SRC_PORT, net::DNS_TXID, 0x8180, 1, 1, &tail, 1,
        );
        assert!(net::parse_dns_response(&f[..n], net::DNS_TXID, net::DNS_SRC_PORT).is_some());
        // Truncations at every 8-byte boundary into the answers refuse.
        for cut in [20usize, 34, 42, 54, 60, n - 3] {
            assert!(
                net::parse_dns_response(&f[..cut], net::DNS_TXID, net::DNS_SRC_PORT).is_none(),
                "truncated at {cut} must refuse"
            );
        }
        // Corrupt IPv4 checksum.
        let mut bad = f;
        bad[24] ^= 0xFF;
        assert!(net::parse_dns_response(&bad[..n], net::DNS_TXID, net::DNS_SRC_PORT).is_none());
        // Deliberately wrong (nonzero) UDP checksum.
        let (f2, n2) = synth_dns_response(
            &OUR_MAC, net::SLIRP_DNS_IP, [10, 0, 2, 15],
            53, net::DNS_SRC_PORT, net::DNS_TXID, 0x8180, 1, 1, &tail, 2,
        );
        assert!(net::parse_dns_response(&f2[..n2], net::DNS_TXID, net::DNS_SRC_PORT).is_none());
        // rdlen that overruns the message refuses.
        let mut tail3 = Vec::new();
        tail3.extend_from_slice(QUESTION_EXAMPLE_COM);
        tail3.extend_from_slice(&[
            0xC0, 0x0C, 0, 1, 0, 1, 0, 0, 0, 60, 0, 0x40, // rdlen 64 > room
            93, 184, 216, 34,
        ]);
        let (f3, n3) = synth_dns_response(
            &OUR_MAC, net::SLIRP_DNS_IP, [10, 0, 2, 15],
            53, net::DNS_SRC_PORT, net::DNS_TXID, 0x8180, 1, 1, &tail3, 1,
        );
        assert!(net::parse_dns_response(&f3[..n3], net::DNS_TXID, net::DNS_SRC_PORT).is_none());
        // An answer name that is a compression pointer to ITSELF (0xC0
        // at its own offset) — the hop bound must refuse, never spin.
        // tail = question + answer where the answer name sits at msg
        // offset 29 and points at 29.
        let mut tail4 = Vec::new();
        tail4.extend_from_slice(QUESTION_EXAMPLE_COM); // 17 B: name ends at msg off 29
        tail4.extend_from_slice(&[
            0xC0, 0x1D, // name = ptr to msg offset 29 = itself
            0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 216, 34,
        ]);
        let (f4, n4) = synth_dns_response(
            &OUR_MAC, net::SLIRP_DNS_IP, [10, 0, 2, 15],
            53, net::DNS_SRC_PORT, net::DNS_TXID, 0x8180, 1, 1, &tail4, 1,
        );
        assert!(net::parse_dns_response(&f4[..n4], net::DNS_TXID, net::DNS_SRC_PORT).is_none());
        // UDP checksum 0 (absent) is legal for IPv4 — must still parse.
        let (f5, n5) = synth_dns_response(
            &OUR_MAC, net::SLIRP_DNS_IP, [10, 0, 2, 15],
            53, net::DNS_SRC_PORT, net::DNS_TXID, 0x8180, 1, 1, &tail, 0,
        );
        assert!(net::parse_dns_response(&f5[..n5], net::DNS_TXID, net::DNS_SRC_PORT).is_some());
    }

    #[test]
    fn dns_name_decode_bounds() {
        // msg: qname at 0, alias "x" at 16.
        let mut msg = [0u8; 64];
        msg[..17].copy_from_slice(&[
            7, b'e', b'x', b'a', b'm', b'p', b'l', b'e', 3, b'c', b'o', b'm', 0, 0, 0, 0, 0,
        ]);
        msg[16] = 1;
        msg[17] = b'x';
        msg[18] = 0;
        // pointer at 19 -> 16.
        msg[19] = 0xC0;
        msg[20] = 16;
        let mut out = [0u8; 64];
        assert_eq!(net::dns_name_decode(&msg, 0, &mut out), Some(11));
        assert_eq!(&out[..11], b"example.com");
        let n = net::dns_name_decode(&msg, 19, &mut out).unwrap();
        assert_eq!(&out[..n], b"x");
        // Self-referential pointer at 21 -> 21 refuses (hop bound).
        msg[21] = 0xC0;
        msg[22] = 21;
        assert!(net::dns_name_decode(&msg, 21, &mut out).is_none());
        // Reserved label type 0x40 refuses.
        msg[23] = 0x40;
        assert!(net::dns_name_decode(&msg, 23, &mut out).is_none());
        // Label running past the end refuses.
        msg[24] = 63;
        assert!(net::dns_name_decode(&msg, 24, &mut out).is_none());
        // Non-printable label byte refuses.
        msg[25] = 2;
        msg[26] = 0x01;
        msg[27] = 0x7F;
        msg[28] = 0;
        assert!(net::dns_name_decode(&msg, 25, &mut out).is_none());
        // Output-bound: a 2-byte out cannot hold "example.com".
        let mut tiny = [0u8; 2];
        assert!(net::dns_name_decode(&msg, 0, &mut tiny).is_none());
        // Pointer past the end refuses.
        msg[29] = 0xC0;
        msg[30] = 200;
        assert!(net::dns_name_decode(&msg, 29, &mut out).is_none());
    }

    #[test]
    fn dns_frame_max_covers_pinned_query() {
        // The boot path stages the query in DNS_FRAME_MAX — the pinned
        // name must fit.
        let (_buf, n) = dns_query(net::DNS_QUERY_NAME);
        assert!(n <= net::DNS_FRAME_MAX);
        // Window capacity also still holds every posted rx buffer.
        assert!(
            net::RX_BUF_BASE + (net::RX_POSTED as u64) * net::RX_BUF_LEN
                <= net::NET_DMA_WINDOW_LEN
        );
    }

    // ── Ring-3 claim seam (lane-08 round-5 — the netd handoff) ──────────
    //
    // The kernel net driver stays the boot-time owner and the
    // DHCP/ICMP/DNS fallback; these tests pin the broker/handoff
    // transitions a ring-3 claimer relies on: registration in
    // VIRTIO_DEVICES, the authorized G3 window as the only DMA range the
    // claimer may map, the net-class claim feature mask, the device_cfg
    // bounds `SYS_VIRTIO_READ_CFG` enforces, the claimer's reset retiring
    // kernel-programmed state, and the owner-death sweep's release arm
    // keeping the device re-issuable to a second live owner.
    pub mod claim {
        use super::*;
        use crate::cap::capability::{
            CapRights, CapType, Capability, ObjectHandle, OWNER_ROOT_NONE,
        };
        use crate::cap::cdt::CDT;
        use crate::cap::space::{cspace_root_live, CapabilitySpace, CAP_SPACE};
        use crate::platform::broker::authority::{DmaPermissions, IntegrationError};
        use crate::test_sync::SHARED_STATE as TEST_LOCK;
        use crate::virtio::handoff::{
            authorize_range, device_reset, is_device_active, mark_queue_armed,
            mint_device_capability, record_window, register_device, reset_devices,
            sweep_dead_virtio_devices, with_entry, DmaWindow, VirtioDeviceEntry,
            VIRTIO_DEVICES,
        };
        use crate::virtio::transport::{VirtioPciCap, VirtioPciCapType};
        use crate::virtio_tests::handoff::{
            create_broker_mmio_grant, create_mock_authority, create_mock_device,
        };
        use veridian_shared::g3_contract as g3;

        /// The claimer's net BDF (distinct from the blk mock's dev 4 so a
        /// shared-table mixup would read as the wrong device class).
        const NET_BDF: Bdf = Bdf {
            segment: 0,
            bus: 0,
            device: 5,
            function: 0,
        };

        /// Mock virtio-net transport: the blk mock's cap picture plus the
        /// `device_cfg` window a net device carries (the MAC + link-status
        /// bytes `SYS_VIRTIO_READ_CFG` serves). All caps sit on BAR 4 —
        /// the single-grant model `mmio_bar` enforces.
        fn mock_net_device() -> VirtioPciDevice {
            let mut dev = create_mock_device();
            dev.bdf = NET_BDF;
            dev.device_id = net::VIRTIO_PCI_DEVICE_ID_NET;
            dev.device_cfg = Some(VirtioPciCap {
                cap_type: VirtioPciCapType::DeviceCfg,
                bar: 4,
                offset: 0x2000,
                length: 0x0100,
                notify_off_multiplier: None,
            });
            dev
        }

        /// The rights the SYS_VIRTIO_BIND arm fixes by policy (RW +
        /// GRANT + REVOKE).
        fn bind_rights() -> CapRights {
            CapRights::RW | CapRights::GRANT | CapRights::REVOKE
        }

        /// Minimal RAM picture (mirrors sec13_virtio_owner) so CSpace
        /// teardown paths that touch the PMM stay on their green arm.
        fn setup_usable_ram() {
            unsafe {
                crate::BOOT_INFO = None;
            }
            let info = Box::new(crate::BootInfo {
                memory_map: crate::MemoryMap::empty(),
                framebuffer: None,
            });
            let info: &'static mut crate::BootInfo = Box::leak(info);
            info.memory_map.add_region(crate::MemoryRegion {
                start: 0xA0_0000,
                size: 0x20_0000,
                kind: crate::boot_info::MemoryRegionKind::Usable,
            });
            unsafe {
                crate::BOOT_INFO = Some(info);
            }
        }

        /// Reset the global CAP_SPACE + handoff table, then install a
        /// fresh root CNode (radix 6, self-cap at slot 0). Returns the
        /// root id.
        fn fresh_global_space() -> u64 {
            setup_usable_ram();
            CDT.lock().init(2048);
            reset_devices();
            CapabilitySpace::test_force_draining(false);
            CapabilitySpace::test_clear_pending_reclaim();
            let mut space = CAP_SPACE.lock();
            const EMPTY: CapabilitySpace = CapabilitySpace::new();
            *space = EMPTY;
            let root = space.test_create_cnode(6).expect("root CNode");
            space
                .test_insert_cap(
                    root,
                    0,
                    Capability::new(CapType::CNode, CapRights::ALL, root),
                )
                .expect("root self cap");
            drop(space);
            root
        }

        /// A second live CSpace inside the SAME global registry — the
        /// re-issue target after a dead claimer's release sweep.
        fn second_global_space() -> u64 {
            let mut space = CAP_SPACE.lock();
            let root = space.test_create_cnode(6).expect("second root CNode");
            space
                .test_insert_cap(
                    root,
                    0,
                    Capability::new(CapType::CNode, CapRights::ALL, root),
                )
                .expect("second root self cap");
            drop(space);
            root
        }

        fn register_mock_net_device() -> u64 {
            register_device(
                mock_net_device(),
                create_mock_authority(),
                create_broker_mmio_grant(),
                NET_BDF,
            )
            .expect("register virtio-net device")
        }

        /// Mint + install the device cap into the root CNode at `slot`
        /// — the production `SYS_VIRTIO_BIND` funnel minus the Policy
        /// gate (bind stamps the generation-exact owner tag).
        fn bind_to_root(root: u64, slot: usize, handle: u64) -> Result<(), &'static str> {
            let mut space = CAP_SPACE.lock();
            space.bind_virtio_to_cnode_slot(root, 0, slot, handle, bind_rights())
        }

        /// Kill the owner WITHOUT running the drain tails — the inner
        /// destroy frees the root CNode but does not run
        /// `sweep_dead_virtio_devices`, so pre-sweep state stays
        /// observable.
        fn kill_owner_no_drain(root: u64) {
            let mut space = CAP_SPACE.lock();
            space.destroy_cspace(root).expect("destroy owner cspace");
            drop(space);
        }

        /// Live generation-exact stamp for a fixture root.
        fn live_root_handle(root: u64) -> ObjectHandle {
            CAP_SPACE
                .lock()
                .test_handle_for(CapType::CNode, root)
                .expect("live root handle")
        }

        fn entry(handle: u64) -> VirtioDeviceEntry {
            VIRTIO_DEVICES.lock()[handle as usize]
                .clone()
                .expect("entry present")
        }

        /// A registered virtio-net entry is active, names the real
        /// device class + BDF, starts unbound/unattributed, and mints a
        /// `VirtioDevice` capability keyed by its table handle.
        #[test]
        fn net_device_registers_and_mints() {
            let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            reset_devices();
            let handle = register_mock_net_device();
            assert!(is_device_active(handle));
            let e = entry(handle);
            assert!(e.active);
            assert_eq!(e.device.device_id, net::VIRTIO_PCI_DEVICE_ID_NET);
            assert_eq!(e.bdf, NET_BDF);
            assert!(
                e.device.device_cfg.is_some(),
                "net registration carries the device_cfg window"
            );
            assert!(!e.handed_off, "fresh entry is unbound");
            assert_eq!(e.owner_cspace_root, OWNER_ROOT_NONE);
            let cap = mint_device_capability(handle, CapRights::RW).expect("mint net cap");
            assert_eq!(cap.cap_type, CapType::VirtioDevice);
            assert_eq!(cap.object_ref, handle);
        }

        /// The claimer's fixed G3 window is the only range its authority
        /// gains: absent before `authorize_range`, granted after, and
        /// adjacent ranges stay refused.
        #[test]
        fn net_g3_claim_window_authorized_only_range() {
            let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            reset_devices();
            let handle = register_mock_net_device();
            let rw = DmaPermissions {
                read: true,
                write: true,
            };
            // The fixture authority carries only its blk-mock ranges —
            // the g3 claim window is not among them yet.
            let pre = with_entry(handle, |e| {
                e.authority
                    .authorize(g3::G3_DMA_VADDR_BASE, g3::G3_DMA_WINDOW_LEN, rw)
            })
            .expect("entry");
            assert!(matches!(pre, Err(IntegrationError::RangeNotAuthorized)));
            authorize_range(handle, g3::G3_DMA_VADDR_BASE, g3::G3_DMA_WINDOW_LEN)
                .expect("authorize g3 window");
            let post = with_entry(handle, |e| {
                e.authority
                    .authorize(g3::G3_DMA_VADDR_BASE, g3::G3_DMA_WINDOW_LEN, rw)
            })
            .expect("entry");
            assert!(post.is_ok(), "the g3 claim window is authorized");
            // One page above the granted window still refuses — the
            // claimer can never map outside its contract page.
            let outside = with_entry(handle, |e| {
                e.authority.authorize(
                    g3::G3_DMA_VADDR_BASE + g3::G3_DMA_WINDOW_LEN,
                    0x1000,
                    rw,
                )
            })
            .expect("entry");
            assert!(outside.is_err(), "out-of-window map stays refused");
        }

        /// The claim feature mask is device-class policy: net accepts
        /// MAC|STATUS on top of the transport pair, on both device ids.
        #[test]
        fn claim_mask_net_accepts_mac_status() {
            let dev = mock_net_device();
            let mask = net::claim_feature_mask(&dev);
            assert_eq!(mask, net::NET_DRIVER_FEATURE_MASK);
            assert_ne!(mask & net::VIRTIO_NET_F_MAC, 0);
            assert_ne!(mask & net::VIRTIO_NET_F_STATUS, 0);
            assert_ne!(mask & net::VIRTIO_F_VERSION_1, 0);
            assert_ne!(mask & net::VIRTIO_F_IOMMU_PLATFORM, 0);
            let mut transitional = mock_net_device();
            transitional.device_id = net::VIRTIO_PCI_DEVICE_ID_NET_TRANSITIONAL;
            assert_eq!(
                net::claim_feature_mask(&transitional),
                net::NET_DRIVER_FEATURE_MASK
            );
        }

        /// Every non-net device keeps the transport-only pair — the
        /// blk claimer contract the seam must not widen.
        #[test]
        fn claim_mask_non_net_keeps_transport_only() {
            let blk = create_mock_device();
            assert_eq!(
                net::claim_feature_mask(&blk),
                net::VIRTIO_F_VERSION_1 | net::VIRTIO_F_IOMMU_PLATFORM
            );
        }

        /// The claimer's first act (status 0 → `device_reset`) retires
        /// the kernel-programmed window + armed-queue records while the
        /// device itself stays live for the re-issue.
        #[test]
        fn claimer_reset_retires_kernel_programmed_state() {
            let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            reset_devices();
            let handle = register_mock_net_device();
            authorize_range(handle, g3::G3_DMA_VADDR_BASE, g3::G3_DMA_WINDOW_LEN)
                .expect("authorize g3 window");
            record_window(
                handle,
                DmaWindow {
                    iova: g3::G3_DMA_VADDR_BASE,
                    hpa: 0x0100_0000,
                    len: g3::G3_DMA_WINDOW_LEN,
                },
            )
            .expect("record kernel window");
            mark_queue_armed(handle, 0, g3::NET_CLAIM_QUEUE_SIZE, 0x1000)
                .expect("rx queue armed");
            mark_queue_armed(handle, 1, g3::NET_CLAIM_QUEUE_SIZE, 0x1002)
                .expect("tx queue armed");
            let e = entry(handle);
            assert!(e.window.is_some() && e.queues[0].is_some() && e.queues[1].is_some());

            device_reset(handle).expect("claim reset");
            let e = entry(handle);
            assert!(e.window.is_none(), "reset retires the recorded window");
            assert!(
                e.queues.iter().all(|q| q.is_none()),
                "reset clears armed-queue records"
            );
            assert!(e.active && is_device_active(handle));
        }

        /// Dead claimer, never driven: the sweep's RELEASE arm clears the
        /// latch + owner tag but keeps the device `active` — and a
        /// second LIVE owner re-binds the same handle (the future netd
        /// path). The sweep must not hold `CAP_SPACE` across
        /// `cspace_root_live` (that probe re-locks `CAP_SPACE`): the
        /// snapshotted-candidate discipline in `sweep_dead_virtio_devices`
        /// is what keeps this test off the deadlock arm.
        #[test]
        fn dead_claimer_release_keeps_net_device_reissuable() {
            let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let root_a = fresh_global_space();
            let handle = register_mock_net_device();
            bind_to_root(root_a, 4, handle).expect("bind to claimer a");
            let stamp_a = live_root_handle(root_a);
            {
                let e = entry(handle);
                assert!(e.handed_off && e.owner_cspace_root == stamp_a);
            }

            kill_owner_no_drain(root_a);
            assert!(
                !cspace_root_live(stamp_a),
                "dead claimer root must read dead before the sweep"
            );
            assert_eq!(sweep_dead_virtio_devices(), 1, "dead claimer swept");
            // Never driven -> release arm: the latch + owner die with the
            // dead owner, the device itself stays live and re-issuable.
            let e = entry(handle);
            assert!(
                e.active && !e.handed_off && e.owner_cspace_root == OWNER_ROOT_NONE,
                "released entry: unbound but still live for re-issue"
            );

            // A second live owner re-binds the released handle.
            let root_b = second_global_space();
            let stamp_b = live_root_handle(root_b);
            bind_to_root(root_b, 4, handle).expect("rebind to live claimer b");
            let e = entry(handle);
            assert!(e.handed_off && e.owner_cspace_root == stamp_b);
            assert!(cspace_root_live(stamp_b), "the re-owner is live");

            // Teardown: killing the live re-owner sweeps the same entry
            // once more, leaving the table clean for sibling suites.
            kill_owner_no_drain(root_b);
            assert_eq!(sweep_dead_virtio_devices(), 1);
            let e = entry(handle);
            assert!(e.active && !e.handed_off);
        }

        /// The device_cfg window the claimer reads must be inside the
        /// granted cap extent AND on the same BAR as `common_cfg` — the
        /// single-grant MMIO model `mmio_bar` enforces is what
        /// `SYS_VIRTIO_READ_CFG` validates before touching hardware.
        #[test]
        fn net_cfg_window_bounds_are_enforceable() {
            let dev = mock_net_device();
            let cfg = dev.device_cfg.expect("net device_cfg cap");
            assert_eq!(cfg.cap_type, VirtioPciCapType::DeviceCfg);
            assert!(cfg.length >= 8);
            // MAC at +0..6 and link status at +6..8 must sit inside the
            // granted cap extent.
            let mac_end = g3::NET_CFG_MAC_OFF + 6;
            let status_end = g3::NET_CFG_LINK_STATUS_OFF + 2;
            assert!(mac_end <= u64::from(cfg.length));
            assert!(status_end <= u64::from(cfg.length));
            assert_eq!(
                cfg.bar,
                dev.common_cfg.expect("common cfg").bar,
                "device_cfg shares the granted BAR (single-grant model)"
            );
            assert!(dev.mmio_bar().is_ok());
        }

        /// The blk fixture carries no `device_cfg` window — the
        /// `SYS_VIRTIO_READ_CFG` arm refuses it before any MMIO, so a
        /// mis-bound claimer fails closed rather than reading stray BAR
        /// bytes as a MAC.
        #[test]
        fn blk_mock_has_no_device_cfg_so_read_refuses() {
            let blk = create_mock_device();
            assert_eq!(blk.device_id, VIRTIO_PCI_DEVICE_ID_BLOCK);
            assert!(
                blk.device_cfg.is_none(),
                "blk mock carries no device_cfg — READ_CFG refuses at the cap"
            );
        }
    }
}

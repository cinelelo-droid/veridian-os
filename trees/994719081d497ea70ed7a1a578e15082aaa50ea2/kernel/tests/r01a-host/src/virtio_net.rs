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
        // Slots don't overlap each other (layout order: arp-req < dhcp
        // < arp-reply < icmp; dhcp is 0x130 wide, wider than the 0x100
        // pitch).
        assert!(net::TX_SLOT_ARP_REQ + net::VIRTIO_NET_HDR_LEN + net::ARP_FRAME_LEN as u64
            <= net::TX_SLOT_DHCP);
        assert!(net::TX_SLOT_DHCP + net::VIRTIO_NET_HDR_LEN + net::DHCP_FRAME_LEN as u64
            <= net::TX_SLOT_ARP_REPLY);
        assert!(net::TX_SLOT_ARP_REPLY + net::VIRTIO_NET_HDR_LEN + net::ARP_FRAME_LEN as u64
            <= net::TX_SLOT_ICMP);
    }
}

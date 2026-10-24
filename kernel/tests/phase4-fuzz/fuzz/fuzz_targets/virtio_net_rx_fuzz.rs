//! virtio-net receive-path fuzz target driving the REAL kernel parsers in
//! `kernel/src/virtio/net.rs` (the pure half of `net_boot.rs`'s rx loop):
//! `rx_used_buffer` (device-written used-ring id/len), `rx_frame_ethertype`,
//! `frame_ethertype`, `parse_arp`, `parse_dhcp_offer`,
//! `parse_icmp_echo_reply`, `parse_dns_response`, `dns_name_decode`.
//! Every byte here arrives from the network (SLIRP or anything bridged to
//! the guest) or from the device, so all of it is untrusted.
//!
//! Input layout:
//!   data[0..4]   used-ring element id (LE u32, device-written)
//!   data[4..8]   used-ring element len (LE u32, device-written)
//!   data[8..]    rx buffer contents: 12-byte virtio-net header + frame
//!
//! The binding values (`want_xid`, `want_id`, `want_txid`, `want_sport`) are
//! the production constants net_boot passes, so the fuzzer has to reach the
//! deep parsers through the same gates the kernel applies.
#![no_main]

use libfuzzer_sys::fuzz_target;
use phase4_fuzz::virtio::net::*;

const FRAME_CAP: usize = 1024; // net_boot's `frame` buffer

fn ipv4_ok(frame: &[u8]) -> bool {
    // Independent restatement of the header checks a successful IPv4 parse
    // implies (net.rs `ipv4_header`).
    if frame.len() < 34 || frame[12..14] != [0x08, 0x00] || frame[14] >> 4 != 4 {
        return false;
    }
    let ihl = usize::from(frame[14] & 0xF) * 4;
    let total = usize::from(u16::from_be_bytes([frame[16], frame[17]]));
    ihl >= 20 && frame.len() >= 14 + ihl && total >= ihl && frame.len() >= 14 + total
        && ip_checksum(&frame[14..14 + ihl]) == 0
}

fuzz_target!(|data: &[u8]| {
    if data.len() < 8 {
        return;
    }
    let id = u32::from_le_bytes(data[0..4].try_into().unwrap());
    let len = u32::from_le_bytes(data[4..8].try_into().unwrap());
    let buf = &data[8..];

    // ── used-ring element (device-written) ──────────────────────────────
    match rx_used_buffer(id, len, FRAME_CAP) {
        Some((b, off, flen)) => {
            assert!(u32::from(b) == id && b < RX_POSTED, "accepted id {id:#x}");
            let start = RX_BUF_BASE + u64::from(b) * RX_BUF_LEN;
            assert_eq!(off, start + VIRTIO_NET_HDR_LEN);
            assert!(off + flen as u64 <= start + RX_BUF_LEN, "frame overruns its rx buffer");
            assert!(off + flen as u64 <= NET_DMA_WINDOW_LEN, "frame overruns the DMA window");
            assert!(flen <= FRAME_CAP);
        }
        None => assert!(id >= u32::from(RX_POSTED), "refused valid id {id}"),
    }

    // ── header + frame ──────────────────────────────────────────────────
    let et = rx_frame_ethertype(buf, buf.len());
    let hdr = VIRTIO_NET_HDR_LEN as usize;
    assert_eq!(et.is_some(), buf.len() >= hdr + 14);
    // `len` from the device may exceed the buffer: still no panic.
    let _ = rx_frame_ethertype(buf, len as usize);
    let frame = buf.get(hdr..).unwrap_or(&[]);
    let frame = &frame[..frame.len().min(FRAME_CAP)];
    assert_eq!(frame_ethertype(frame), et);

    if let Some(a) = parse_arp(frame) {
        assert!(frame.len() >= ARP_FRAME_LEN && et == Some(ETHERTYPE_ARP));
        assert_eq!(a.sha, frame[22..28]);
        assert_eq!(a.tpa, frame[38..42]);
        // The reply we would send round-trips through the same parser.
        let r = build_arp_reply(&[2, 0, 0, 0, 0, 1], SLIRP_GUEST_IP, &a.sha, a.spa);
        let p = parse_arp(&r).expect("our own ARP reply parses");
        assert_eq!((p.oper, p.tha, p.tpa), (2, a.sha, a.spa));
    }
    if let Some(o) = parse_dhcp_offer(frame, DHCP_XID) {
        assert!(ipv4_ok(frame), "DHCP offer accepted from a bad IPv4 header");
        assert_ne!(o.yiaddr, [0; 4]);
    }
    if let Some(e) = parse_icmp_echo_reply(frame, ICMP_ECHO_ID) {
        assert!(ipv4_ok(frame), "ICMP reply accepted from a bad IPv4 header");
        assert_eq!(e.src_ip, frame[26..30]);
        assert_eq!(e.ttl, frame[22]);
    }
    if let Some(d) = parse_dns_response(frame, DNS_TXID, DNS_SRC_PORT) {
        assert!(ipv4_ok(frame), "DNS response accepted from a bad IPv4 header");
        assert_eq!(d.txid, DNS_TXID);
        assert_eq!(d.src_ip, SLIRP_DNS_IP);
        if let Some(ans) = d.answer {
            assert!(ans.name_len <= DNS_NAME_TEXT_MAX);
            assert!(ans.name[..ans.name_len].iter().all(|c| (0x20..=0x7E).contains(c)));
        }
    }

    // ── DNS name decoder on raw bytes, every start offset (bounded) ─────
    let mut out = [0u8; DNS_NAME_TEXT_MAX];
    for off in 0..buf.len().min(64) {
        if let Some(n) = dns_name_decode(buf, off, &mut out) {
            assert!(n <= out.len());
            assert!(out[..n].iter().all(|c| (0x20..=0x7E).contains(c)));
        }
    }
    let mut tiny = [0u8; 3];
    let _ = dns_name_decode(buf, 0, &mut tiny);
    let _ = dns_name_decode(buf, usize::MAX, &mut out);

    // ── checksum algebra: writing ip_checksum into a header makes it verify
    if buf.len() >= 20 {
        let mut h = [0u8; 20];
        h.copy_from_slice(&buf[..20]);
        h[10] = 0;
        h[11] = 0;
        let c = ip_checksum(&h);
        h[10..12].copy_from_slice(&c.to_be_bytes());
        assert_eq!(ip_checksum(&h), 0);
    }
});

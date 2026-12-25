//! Wire-contract helpers of `shared::netd_contract`.
use veridian_shared::netd_contract::*;


#[test]
fn ipv4_text_roundtrip() {
    for (text, ip, octets) in [
        (&b"10.0.2.2"[..], 0x0A00_0202u32, [10, 0, 2, 2]),
        (&b"0.0.0.0"[..], 0, [0, 0, 0, 0]),
        (&b"255.255.255.255"[..], 0xFFFF_FFFF, [255, 255, 255, 255]),
        (&b"192.168.100.1"[..], 0xC0A8_6401, [192, 168, 100, 1]),
    ] {
        assert_eq!(parse_ipv4_text(text), Some(ip));
        assert_eq!(ipv4_octets(ip), octets);
    }
}

#[test]
fn ipv4_text_rejects_malformed() {
    for text in [
        &b""[..], &b"1.2.3"[..], &b"1.2.3.4.5"[..], &b"1.2.3.256"[..],
        &b"1..3.4"[..], &b"1.2.3."[..], &b".1.2.3"[..], &b"a.b.c.d"[..],
        &b"1.2.3.-4"[..], &b"1234.1.1.1"[..],
    ] {
        assert_eq!(parse_ipv4_text(text), None, "accepted {:?}", text);
    }
}

#[test]
fn reply_label_roundtrips_and_untagged_is_transport_error() {
    let r = NetReply::new(NET_ERR_RESET, 0x1234_5678, u64::MAX);
    assert_eq!(NetReply::from_wire(r.label(), r.word), r);
    // A kernel IPC error leaves the request label (0) in place.
    assert_eq!(NetReply::from_wire(0, u64::MAX - 1).status, NET_ERR_TRANSPORT);
    assert_eq!(NetReply::from_wire(u64::MAX, 0).status, NET_ERR_TRANSPORT);
}

#[test]
fn pack_bytes_pads_and_truncates() {
    assert_eq!(pack_bytes::<2>(b"ABCDEFGHI"), [0x4847_4645_4443_4241, 0x49]);
    assert_eq!(pack_bytes::<1>(b"0123456789"), [u64::from_le_bytes(*b"01234567")]);
}

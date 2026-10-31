//! Internet checksum (RFC 1071) — the one checksum primitive shared by
//! IPv4, ICMP, UDP and TCP in this stack.
//!
//! All multi-byte wire arithmetic is explicit little-endian byte
//! assembly; nothing here dereferences unaligned typed pointers (the
//! same discipline the virtio drivers apply to DMA-visible memory).

/// Running RFC 1071 sum. `data` may be any length; the final odd byte is
/// padded with a zero high octet per the spec.
pub fn sum_bytes(mut state: u32, data: &[u8]) -> u32 {
    let mut chunks = data.chunks_exact(2);
    for pair in &mut chunks {
        state += u16::from_be_bytes([pair[0], pair[1]]) as u32;
    }
    if let [last] = chunks.remainder() {
        state += (*last as u32) << 8;
    }
    state
}

/// Fold a running sum into the 16-bit one's-complement checksum value.
pub fn fold(mut state: u32) -> u16 {
    while state >> 16 != 0 {
        state = (state & 0xFFFF) + (state >> 16);
    }
    !(state as u16)
}

/// Checksum of one contiguous buffer (convenience over `sum_bytes`+`fold`).
pub fn checksum(data: &[u8]) -> u16 {
    fold(sum_bytes(0, data))
}

/// IPv4/ICMP/UDP/TCP pseudo-header prefix sum: src IP, dst IP, zero,
/// protocol, upper-layer length (all big-endian on the wire).
pub fn pseudo_header_sum(src: [u8; 4], dst: [u8; 4], proto: u8, len: u16) -> u32 {
    let mut s = sum_bytes(0, &src);
    s = sum_bytes(s, &dst);
    s += proto as u32;
    s += len as u32;
    s
}

/// Verify a checksum over `data` whose on-wire checksum field sits at
/// `field_off` (2 bytes, included in the computed region — the field is
/// zeroed logically by subtracting the stored value, avoiding a copy).
pub fn verify_with_field(sum: u32, data: &[u8], field_off: usize) -> bool {
    debug_assert!(field_off + 2 <= data.len());
    let stored = u16::from_be_bytes([data[field_off], data[field_off + 1]]);
    // Including the stored field, a correct checksum folds to 0.
    let total = sum_bytes(sum, data);
    fold(total.wrapping_add(stored as u32)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent slow reference: byte-at-a-time one's complement with
    /// explicit end-around carry, written differently from `sum_bytes`
    /// on purpose (cross-check, not reuse).
    fn reference_checksum(data: &[u8]) -> u16 {
        let mut sum: u32 = 0;
        let padded: Vec<u8> = {
            let mut v = data.to_vec();
            if v.len() % 2 == 1 {
                v.push(0);
            }
            v
        };
        for pair in padded.chunks(2) {
            sum += ((pair[0] as u32) << 8) | pair[1] as u32;
            if sum > 0xFFFF {
                sum = (sum & 0xFFFF) + 1;
            }
        }
        (!(sum as u16)) as u16
    }

    #[test]
    fn rfc1071_reference_vector() {
        // The classic RFC 1071 worked example data (3-byte 00 01 f2 03 f4 f5 f6 f7).
        let data = [0x00u8, 0x01, 0xf2, 0x03, 0xf4, 0xf5, 0xf6, 0xf7];
        assert_eq!(checksum(&data), reference_checksum(&data));
        assert_eq!(checksum(&data), 0x220d);
    }

    #[test]
    fn odd_length_matches_reference() {
        let data = [0xAAu8, 0xBB, 0xCC];
        assert_eq!(checksum(&data), reference_checksum(&data));
    }

    #[test]
    fn zero_sum_is_all_ones() {
        assert_eq!(checksum(&[0u8; 10]), 0xFFFF);
    }

    #[test]
    fn verify_with_field_accepts_correct_and_rejects_flipped() {
        let mut pkt = [0u8; 12];
        pkt.copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
        let c = checksum(&pkt[..10]);
        pkt[10] = c.to_be_bytes()[0];
        pkt[11] = c.to_be_bytes()[1];
        assert!(verify_with_field(0, &pkt[..12], 10));
        pkt[3] ^= 0x40;
        assert!(!verify_with_field(0, &pkt[..12], 10));
    }

    #[test]
    fn pseudo_header_matches_manual() {
        let s = pseudo_header_sum([10, 0, 0, 1], [10, 0, 0, 2], 17, 100);
        // Manual: 0x0a00+0x0001+0x0a00+0x0002+0+17+100
        let manual = 0x0a00 + 0x0001 + 0x0a00 + 0x0002 + 0x0011 + 0x0064;
        assert_eq!(s, manual as u32);
    }
}

//! # veridian-netd — pure half
//!
//! Host-testable packet construction/parsing and fixed-size state for the
//! first ring-3 network driver. No syscalls, no MMIO, no `unsafe` beyond
//! slice indexing: the same byte arithmetic the device loop runs is
//! exercised by `cargo test` on the host.

#![no_std]

pub mod arp;
pub mod wire;

pub use veridian_shared::netd_contract as contract;

/// netd's locally-administered MAC. The kernel's ring-3 feature mask
/// (SYS_VIRTIO_SET_STATUS) negotiates only VERSION_1 + IOMMU_PLATFORM, so
/// `VIRTIO_NET_F_MAC` is never accepted and the device-config MAC is not
/// part of the contract — a driver-chosen address is the spec-correct
/// choice. SLIRP learns it from ARP/DHCP; the byte pattern spells VENET.
pub const MAC: [u8; 6] = [0x02, 0x56, 0x45, 0x4e, 0x45, 0x54];

/// QEMU SLIRP fabric defaults (used only when DHCP is silent).
pub const SLIRP_GUEST_IP: [u8; 4] = [10, 0, 2, 15];
pub const SLIRP_GATEWAY_IP: [u8; 4] = [10, 0, 2, 2];
pub const SLIRP_DNS_IP: [u8; 4] = [10, 0, 2, 3];

/// /24 as used by SLIRP user networking.
pub fn same_subnet(a: [u8; 4], b: [u8; 4]) -> bool {
    a[0] == b[0] && a[1] == b[1] && a[2] == b[2]
}

/// True when `dst` is this host's unicast address or a broadcast the
/// stack accepts (limited broadcast, or the /24 directed broadcast).
pub fn accepts_dst(our_ip: [u8; 4], dst: [u8; 4]) -> bool {
    dst == our_ip
        || dst == [255, 255, 255, 255]
        || (same_subnet(our_ip, dst) && dst[3] == 255)
}

/// TSC delta → microseconds via a calibrated cycles/us value.
pub fn tsc_to_us(delta: u64, cycles_per_us: u64) -> u32 {
    if cycles_per_us == 0 {
        return 0;
    }
    let us = delta / cycles_per_us;
    if us > u32::MAX as u64 {
        u32::MAX
    } else {
        us as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subnet_and_broadcast_rules() {
        assert!(same_subnet([10, 0, 2, 15], [10, 0, 2, 2]));
        assert!(!same_subnet([10, 0, 2, 15], [10, 0, 3, 2]));
        assert!(accepts_dst([10, 0, 2, 15], [10, 0, 2, 15]));
        assert!(accepts_dst([10, 0, 2, 15], [255, 255, 255, 255]));
        assert!(accepts_dst([10, 0, 2, 15], [10, 0, 2, 255]));
        assert!(!accepts_dst([10, 0, 2, 15], [10, 0, 2, 3]));
        assert!(!accepts_dst([10, 0, 2, 15], [10, 0, 3, 255]));
    }

    #[test]
    fn tsc_conversion_is_bounded() {
        assert_eq!(tsc_to_us(10_000, 1_000), 10);
        assert_eq!(tsc_to_us(999, 1_000), 0);
        assert_eq!(tsc_to_us(u64::MAX, 1), u32::MAX);
        assert_eq!(tsc_to_us(1, 0), 0);
    }
}

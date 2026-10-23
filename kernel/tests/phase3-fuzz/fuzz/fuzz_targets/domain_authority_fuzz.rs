//! libFuzzer target: fuzzed range-add/authorize sequences against the
//! PRODUCTION DMA-domain authority (`kernel/src/platform/broker/authority.rs`,
//! included by #[path] in the phase3-fuzz facade — no rewritten copy).
//!
//! The target derives a domain token + device attachment from the input bytes,
//! adds up to MAX_RANGES non-overlapping approved ranges, then authorizes
//! requests and asserts fail-closed invariants on every successful path:
//!   - an accepted range always authorizes itself at its own permissions;
//!   - a zero-length or prohibited-permission request is always rejected;
//!   - an overflowing request is always rejected.
//! Any `Err` from token/range construction is a legal fail-closed outcome; a
//! panic/assertion failure is the only thing treated as a crash.
#![no_main]

use libfuzzer_sys::fuzz_target;
use phase3_fuzz::authority::{
    DmaBufferKind, DmaDomainAuthority, DmaDomainGeneration, DmaDomainId, DmaDomainToken,
    DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
    DmaPermissions, MemoryDomainId,
};

const MAX_RANGES: usize = 8;

fn u64_at(data: &[u8], offset: usize) -> u64 {
    let mut bytes = [0u8; 8];
    if offset < data.len() {
        let n = (data.len() - offset).min(8);
        bytes[..n].copy_from_slice(&data[offset..offset + n]);
    }
    u64::from_le_bytes(bytes)
}

fn perms(byte: u8) -> DmaPermissions {
    DmaPermissions {
        read: byte & 1 != 0,
        write: byte & 2 != 0,
    }
}

fn kind(byte: u8) -> DmaBufferKind {
    if byte & 1 != 0 {
        DmaBufferKind::Bounce
    } else {
        DmaBufferKind::Pinned
    }
}

fuzz_target!(|data: &[u8]| {
    if data.len() < 2 {
        return;
    }

    // Build the authority binding (any TypeError/IntegrationError here is a
    // legal fail-closed outcome, not a crash).
    let domain_id = match DmaDomainId::new(u64_at(data, 0) | 1) {
        Ok(v) => v,
        Err(_) => return,
    };
    let domain = DmaDomainToken::new(domain_id, DmaDomainGeneration::initial());
    let attachment = DeviceAttachmentToken::new(
        match DeviceAttachmentId::new(u64_at(data, 8) | 1) {
            Ok(v) => v,
            Err(_) => return,
        },
        DeviceAttachmentGeneration::initial(),
        DeviceAttachmentGeneration::initial(),
        domain,
        match DeviceIdentity::new(u64_at(data, 16), u64_at(data, 24) | 1) {
            Ok(v) => v,
            Err(_) => return,
        },
    );
    let memory = match MemoryDomainId::allocate() {
        Ok(v) => v,
        Err(_) => return,
    };
    // 19520a4d7 (phase7 7.1/S6) made `DmaDomainAuthority::new` crate-private:
    // only the broker mints authorities in the kernel. Host callers use the
    // production host-only door `new_for_test` (cfg(not(target_os = "none"))),
    // which forwards to the same `new`, domain-mismatch check included.
    let mut authority = match DmaDomainAuthority::<MAX_RANGES>::new_for_test(memory, domain, attachment) {
        Ok(v) => v,
        Err(_) => return,
    };

    // Add ranges derived from the tail of the input, recording acceptances.
    let mut accepted: [(u64, u64, DmaPermissions, DmaBufferKind); MAX_RANGES] =
        [(0, 0, DmaPermissions::PROHIBITED, DmaBufferKind::Pinned); MAX_RANGES];
    let mut accepted_len = 0usize;

    let mut offset = 32;
    while offset + 3 <= data.len() && accepted_len < MAX_RANGES {
        let iova = u64_at(data, offset);
        // Small positive length in [1, 4096]; zero is rejected, huge values
        // exercise overflow/overlap rejection.
        let len = (u64_at(data, offset.wrapping_add(8)) & 0xFFF) + 1;
        let p = perms(data[offset.wrapping_add(16).min(data.len() - 1)]);
        let k = kind(data[offset.wrapping_add(17).min(data.len() - 1)]);
        offset = offset.wrapping_add(24);

        // Skip prohibited-permission adds (they are always rejected); they are
        // exercised separately below.
        if p == DmaPermissions::PROHIBITED {
            assert!(authority.add_range(iova, len, p, k).is_err());
            continue;
        }

        match authority.add_range(iova, len, p, k) {
            Ok(()) => {
                accepted[accepted_len] = (iova, len, p, k);
                accepted_len += 1;
            }
            Err(_) => {} // overlap / overflow / full: legal fail-closed
        }
    }

    // Fail-closed invariants on every successful add.
    for i in 0..accepted_len {
        let (iova, len, p, k) = accepted[i];
        // A just-added range authorizes itself at its own permissions.
        assert_eq!(authority.authorize(iova, len, p), Ok(k), "self-authorize");
        // A broader permission request on that range is denied, not granted.
        let broader = DmaPermissions {
            read: true,
            write: true,
        };
        if broader != p {
            assert!(authority.authorize(iova, len, broader).is_err(), "broaden");
        }
    }

    // Zero-length and overflowing requests are always rejected (fail-closed).
    assert!(authority
        .authorize(0x1000, 0, DmaPermissions::DEVICE_READ)
        .is_err());
    assert!(authority
        .authorize(u64::MAX - 1, 8, DmaPermissions::DEVICE_READ)
        .is_err());
    assert!(authority
        .add_range(u64::MAX - 1, 8, DmaPermissions::DEVICE_READ, DmaBufferKind::Pinned)
        .is_err());
});

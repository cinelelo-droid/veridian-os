//! Fuzz-facing lib for Phase 3: includes the PRODUCTION kernel DMAR/IVRS
//! ACPI parsers (`kernel/src/acpi/{sdt,dmar,ivrs}.rs`) and the DMA-domain
//! authority (`kernel/src/platform/broker/authority.rs`) by `#[path]` — no
//! copied or rewritten logic (same discipline as kernel/tests/r01a-host and
//! the sealed r02bi3ar2-fuzz harness).
//!
//! The ACPI parsers reach `crate::serial_println!` (stubbed to a no-op) and
//! `phys_slice` (shimmed to a fixed process-local byte pool — no per-iteration
//! allocation, so a multi-million-run fuzz campaign cannot leak).

// std only for the mounted kernel files' own #[cfg(test)] modules; the
// library stays no_std for the libFuzzer targets.
#![cfg_attr(not(test), no_std)]

#[macro_export]
macro_rules! serial_println {
    ($($arg:tt)*) => {{}};
}

pub mod acpi {
    // Minimal rsdp::RsdpInfo needed by sdt.rs (signature/address types only).
    pub mod rsdp {
        #[derive(Debug, Clone, Copy)]
        pub struct RsdpInfo {
            pub rsdt_address: u32,
            pub xsdt_address: Option<u64>,
        }
    }

    #[path = "../../../../src/acpi/sdt.rs"]
    pub mod sdt;
    #[path = "../../../../src/acpi/dmar.rs"]
    pub mod dmar;
    #[path = "../../../../src/acpi/ivrs.rs"]
    pub mod ivrs;

    pub const MAX_SDT_TABLES: usize = 48;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum AcpiError {
        MissingRsdp,
        InvalidRsdp,
        InvalidChecksum,
        InvalidSdt,
        InvalidMcfg,
        InvalidDmar,
        InvalidIvrs,
        InvalidHpet,
        InvalidFadt,
        MissingMcfg,
        Unsupported,
        AddressOverflow,
        TableListFull,
    }

    pub fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
        let raw = bytes.get(offset..offset + 2)?;
        Some(u16::from_le_bytes([raw[0], raw[1]]))
    }

    pub fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
        let raw = bytes.get(offset..offset + 4)?;
        Some(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
    }

    pub fn read_u64(bytes: &[u8], offset: usize) -> Option<u64> {
        let raw = bytes.get(offset..offset + 8)?;
        Some(u64::from_le_bytes([
            raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
        ]))
    }

    pub fn checksum_ok(bytes: &[u8]) -> bool {
        bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte)) == 0
    }

    /// Test-only physical map: the installed table lives at TEST_TABLE_PHYS.
    pub const TEST_TABLE_PHYS: u64 = 0xBEEF_0000;

    /// Upper bound on a fuzzed SDT body. All real DMAR/IVRS tables are far
    /// smaller; the parser bounds-checks every access against `bytes.len()`,
    /// so a truncated body is a legal fail-closed input, never a crash.
    const MAX_TABLE_LEN: usize = 8192;

    // Fixed pool (single-threaded libFuzzer process) — no `Box::leak`, so a
    // long fuzz campaign does not grow memory.
    static mut TABLE_POOL: [u8; MAX_TABLE_LEN] = [0; MAX_TABLE_LEN];
    static mut TABLE_LEN: usize = 0;

    pub fn phys_to_virt(phys: u64) -> Result<usize, AcpiError> {
        Ok(phys as usize)
    }

    pub fn phys_slice<'a>(phys: u64, len: usize) -> Result<&'a [u8], AcpiError> {
        // SAFETY: TABLE_POOL/TABLE_LEN are only mutated by set_table (called
        // once per fuzz iteration, before phys_slice); libFuzzer runs
        // single-threaded, so there is no concurrent access. Accessed via
        // raw pointers (addr_of!) to satisfy edition-2024 static_mut_refs;
        // the returned slice borrows the 'static pool, valid for any 'a.
        unsafe {
            let cur_len = core::ptr::addr_of!(TABLE_LEN).read();
            if phys != TEST_TABLE_PHYS || len > cur_len {
                return Err(AcpiError::InvalidSdt);
            }
            let ptr = core::ptr::addr_of!(TABLE_POOL).cast::<u8>();
            Ok(core::slice::from_raw_parts(ptr, len))
        }
    }

    /// Install a fuzzed table body into the pool and return its descriptor.
    pub fn set_table(bytes: &[u8], signature: sdt::Signature) -> sdt::SdtDescriptor {
        let len = bytes.len().min(MAX_TABLE_LEN);
        // SAFETY: single-threaded; len <= MAX_TABLE_LEN == TABLE_POOL.len().
        unsafe {
            let dst = core::ptr::addr_of_mut!(TABLE_POOL).cast::<u8>();
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, len);
            core::ptr::addr_of_mut!(TABLE_LEN).write(len);
        }
        sdt::SdtDescriptor {
            signature,
            phys: TEST_TABLE_PHYS,
            length: len as u32,
            revision: 1,
        }
    }
}

// Production DMA-domain authority (core-only, no unsafe). Since 4c4527a20
// (phase17 17.1, DeviceId -> BDF identity) it names
// `crate::platform::device_tree::DeviceId`, so the real core-only platform
// slice that type lives in is mounted below (directory-level #[path] so
// nested files resolve on POSIX).
#[path = "../../../src/platform/broker/authority.rs"]
pub mod authority;

#[path = "../../../src/platform"]
pub mod platform {
    pub mod attributes;
    pub mod device_tree;
    pub mod error;
    pub mod interrupt;
    pub mod topology;
}

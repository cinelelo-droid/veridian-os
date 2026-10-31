//! libFuzzer target: fuzzed ACPI table bytes -> SDT wrap -> production
//! DMAR (Intel VT-d) and IVRS (AMD-Vi) parsers.
//!
//! Exercises the PRODUCTION parsers (`kernel/src/acpi/{sdt,dmar,ivrs}.rs`,
//! included by #[path] in the phase3-fuzz facade). `phys_slice` is shimmed to
//! a fixed process-local pool; the parsers themselves are untouched.
//!
//! Each input drives both parsers (bytes are wrapped into a 36-byte SDT header
//! and fed to `dmar::parse` and `ivrs::parse` with the matching signature), so
//! one run covers the full structure/scope/block decode surface of both
//! tables. Any `Err` is a legal fail-closed outcome; a panic/UB is the only
//! thing this target treats as a crash.
#![no_main]

use libfuzzer_sys::fuzz_target;
use phase3_fuzz::acpi::sdt::Signature;
use phase3_fuzz::acpi::{dmar, ivrs, set_table};

/// Build a full SDT (36-byte header + body) into `out` and return the used
/// length. The body is clamped to 8192 (the facade pool cap); the parser
/// bounds-checks every access against the descriptor length.
fn build(out: &mut [u8], sig: &[u8; 4], body: &[u8]) -> usize {
    let body_len = body.len().min(8192);
    out[0..4].copy_from_slice(sig);
    let total = (36 + body_len) as u32;
    out[4..8].copy_from_slice(&total.to_le_bytes());
    out[8] = 1; // revision
    out[9..36].fill(0); // checksum/OEM/creator fields (not verified here)
    out[36..36 + body_len].copy_from_slice(&body[..body_len]);
    36 + body_len
}

fuzz_target!(|data: &[u8]| {
    if data.is_empty() {
        return;
    }

    // First byte selects the routing: bit0 -> DMAR, bit1 -> IVRS.
    let (selector, body) = data.split_first().unwrap();
    let mut table = [0u8; 36 + 8192];

    if selector & 1 == 0 {
        let len = build(&mut table, b"DMAR", body);
        let desc = set_table(&table[..len], Signature::DMAR);
        let _ = dmar::parse(desc);
    }

    if selector & 2 != 0 {
        let len = build(&mut table, b"IVRS", body);
        let desc = set_table(&table[..len], Signature::IVRS);
        let _ = ivrs::parse(desc);
    }
});

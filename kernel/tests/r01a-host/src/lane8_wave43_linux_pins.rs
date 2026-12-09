//! Lane 8 Wave-43 (after wave42 boot-params/cmdline pins): the
//! next unverified `linux_boot.rs` ACPI-builder edges — the
//! checksum-field census, the length-field census, and
//! reserved/unstamped-field zeroing across RSDP/RSDT/FADT/MADT/
//! XSDT/DSDT/FACS. Per-table byte equality with field-spec
//! templates already lives in `linux_boot_payload_tests` (and
//! wave33 pinned the RSDP+FADT adjuster anchors); the census
//! facts below were not pinned as wholes: (1) exactly six
//! whole-table adjuster sites (`[9] = 0u8.wrapping_sub(sum)`,
//! one per RSDT/FADT/MADT/XSDT/DSDT/FACS) plus the RSDP legacy
//! and extended pair — eight total, each the final write in its
//! builder body, and functionally sole: zeroing byte 9 and
//! re-solving reproduces the built byte, and flipping any
//! non-adjuster byte breaks the zero sum by exactly its delta;
//! (2) each builder stamps its `LINUX_GUEST_<T>_LEN` constant
//! exactly once at its length offset, the declared value equals
//! the constant equals the slice length, and the root payloads
//! divide by their entry widths (RSDT 8 % 4 == 0, XSDT
//! 16 % 8 == 0, two entries each); (3) fields no builder stamps
//! stay zero from the `[0u8; LEN]` zero-init — FADT offsets
//! 44..76, 80..91, 92..208 and 210, FACS offsets 10..36 (waking
//! vectors, global lock, reserved, flags all zero), MADT entry
//! UID/APIC-ID bytes 46/47. Test-only: no production code
//! changed. QEMU absent: TESTED only, never BOOTED.

use crate::linux_boot::{
    build_linux_guest_dsdt, build_linux_guest_facs, build_linux_guest_fadt,
    build_linux_guest_madt, build_linux_guest_rsdp, build_linux_guest_rsdt,
    build_linux_guest_xsdt, LINUX_GUEST_DSDT_LEN, LINUX_GUEST_FACS_LEN, LINUX_GUEST_FADT_LEN,
    LINUX_GUEST_MADT_LEN, LINUX_GUEST_RSDP_LEN, LINUX_GUEST_RSDT_LEN, LINUX_GUEST_XSDT_LEN,
};
use crate::source_pins;

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle).unwrap_or_else(|| panic!("anchor must exist: {needle}"))
}

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = idx(src, start_anchor);
    let end = src[start..]
        .find(end_anchor)
        .unwrap_or_else(|| panic!("anchor must exist after offset: {end_anchor}"))
        + start;
    &src[start..end]
}

fn wrapping_sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |acc, &b| acc.wrapping_add(b))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn linux_boot_src() -> String {
    source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs")
}

// (1) Checksum-field census. Body order in every whole-table
// builder: all stamps, the wrapping fold over the full slice,
// then the single `[9]` solve as the last write before the
// return. RSDP instead solves byte 8 over the first 20 bytes
// and byte 0x20 over all 36, in that order. Census: six
// `(sum)` solves + two RSDP solves = eight `wrapping_sub`
// sites in the whole file, each variable name exactly once.
#[test]
fn lane8_wave43_acpi_checksum_census_pin() {
    let src = linux_boot_src();
    assert_eq!(count(&src, "0u8.wrapping_sub(sum)"), 6, "six whole-table solves");
    assert_eq!(count(&src, "0u8.wrapping_sub(first20)"), 1, "RSDP legacy solve");
    assert_eq!(count(&src, "0u8.wrapping_sub(extended)"), 1, "RSDP extended solve");
    assert_eq!(count(&src, "wrapping_sub"), 8, "no ninth checksum site in the file");

    // Per-builder: exactly one byte-9 solve, after the fold.
    let builders: [(&str, &str, &str); 6] = [
        ("rsdt", "pub fn build_linux_guest_rsdt()", "pub fn build_linux_guest_fadt()"),
        ("fadt", "pub fn build_linux_guest_fadt()", "pub fn build_linux_guest_madt()"),
        ("madt", "pub fn build_linux_guest_madt()", "pub fn build_linux_guest_xsdt()"),
        ("xsdt", "pub fn build_linux_guest_xsdt()", "pub fn build_linux_guest_dsdt()"),
        ("dsdt", "pub fn build_linux_guest_dsdt()", "pub fn build_linux_guest_facs()"),
        ("facs", "pub fn build_linux_guest_facs()", "fn guest_range_overlaps("),
    ];
    for (var, start, end) in builders {
        let body = window(&src, start, end);
        let solve = format!("{var}[9] = 0u8.wrapping_sub(sum);");
        assert_eq!(count(body, &solve), 1, "{var} byte-9 solve census");
        assert_eq!(count(body, "[9] ="), 1, "{var} has no second byte-9 write");
        assert!(
            idx(body, ".fold(0u8") < idx(body, &solve),
            "{var} fold precedes its solve"
        );
    }
    let rsdp_body = window(&src, "pub fn build_linux_guest_rsdp()", "pub fn build_linux_guest_rsdt()");
    assert_eq!(count(rsdp_body, "rsdp[8] ="), 1, "RSDP legacy byte written once");
    assert_eq!(count(rsdp_body, "rsdp[0x20] ="), 1, "RSDP extended byte written once");
    assert!(
        idx(rsdp_body, "rsdp[8] = 0u8.wrapping_sub(first20);")
            < idx(rsdp_body, "rsdp[0x20] = 0u8.wrapping_sub(extended);"),
        "legacy solve precedes extended solve"
    );

    // Functional sole-adjuster proof per whole-table builder:
    // the built byte 9 is exactly the re-solve of the zeroed
    // table, and a +1 flip at a non-adjuster offset breaks the
    // sum by exactly 1 (so no other hidden adjuster compensates).
    let tables: [(&[u8], usize, &str); 6] = [
        (&build_linux_guest_rsdt(), 5, "RSDT"),
        (&build_linux_guest_fadt(), 50, "FADT"),
        (&build_linux_guest_madt(), 46, "MADT"),
        (&build_linux_guest_xsdt(), 5, "XSDT"),
        (&build_linux_guest_dsdt(), 11, "DSDT"),
        (&build_linux_guest_facs(), 12, "FACS"),
    ];
    for (table, probe, name) in tables {
        assert_eq!(wrapping_sum(table), 0, "{name} whole-table sum is zero");
        let mut zeroed = table.to_vec();
        let built9 = zeroed[9];
        zeroed[9] = 0;
        assert_eq!(
            0u8.wrapping_sub(wrapping_sum(&zeroed)),
            built9,
            "{name} byte 9 is the unique re-solve adjuster"
        );
        let mut flipped = table.to_vec();
        flipped[probe] = flipped[probe].wrapping_add(1);
        assert_eq!(
            wrapping_sum(&flipped),
            1,
            "{name} non-adjuster flip breaks the sum by exactly its delta"
        );
    }
    // RSDP pair: legacy cover and full cover each sum to zero,
    // and the extended byte is the unique re-solve of the full
    // table with byte 0x20 zeroed.
    let rsdp = build_linux_guest_rsdp();
    assert_eq!(wrapping_sum(&rsdp[..20]), 0, "RSDP first-20 sum is zero");
    assert_eq!(wrapping_sum(&rsdp), 0, "RSDP full-36 sum is zero");
    let mut zeroed = rsdp.to_vec();
    let built_ext = zeroed[0x20];
    zeroed[0x20] = 0;
    assert_eq!(
        0u8.wrapping_sub(wrapping_sum(&zeroed)),
        built_ext,
        "RSDP extended byte is the unique full-table re-solve"
    );
}

// (2) Length-field census. Each builder stamps its own LEN
// constant once at the length offset (RSDP at 0x14, the six
// tables at 4); declared length == constant == slice length
// for all seven. Root payloads divide by entry width with
// exactly two entries each, matching the two-entry bodies.
#[test]
fn lane8_wave43_acpi_length_census_pin() {
    let src = linux_boot_src();
    let cases: [(&str, &str, usize, usize, &str); 7] = [
        ("rsdp", "LINUX_GUEST_RSDP_LEN", LINUX_GUEST_RSDP_LEN, 0x14, "pub fn build_linux_guest_rsdp()"),
        ("rsdt", "LINUX_GUEST_RSDT_LEN", LINUX_GUEST_RSDT_LEN, 4, "pub fn build_linux_guest_rsdt()"),
        ("fadt", "LINUX_GUEST_FADT_LEN", LINUX_GUEST_FADT_LEN, 4, "pub fn build_linux_guest_fadt()"),
        ("madt", "LINUX_GUEST_MADT_LEN", LINUX_GUEST_MADT_LEN, 4, "pub fn build_linux_guest_madt()"),
        ("xsdt", "LINUX_GUEST_XSDT_LEN", LINUX_GUEST_XSDT_LEN, 4, "pub fn build_linux_guest_xsdt()"),
        ("dsdt", "LINUX_GUEST_DSDT_LEN", LINUX_GUEST_DSDT_LEN, 4, "pub fn build_linux_guest_dsdt()"),
        ("facs", "LINUX_GUEST_FACS_LEN", LINUX_GUEST_FACS_LEN, 4, "pub fn build_linux_guest_facs()"),
    ];
    let slices: [&[u8]; 7] = [
        &build_linux_guest_rsdp(),
        &build_linux_guest_rsdt(),
        &build_linux_guest_fadt(),
        &build_linux_guest_madt(),
        &build_linux_guest_xsdt(),
        &build_linux_guest_dsdt(),
        &build_linux_guest_facs(),
    ];
    for ((var, len_const, len_val, off, anchor), slice) in cases.iter().zip(slices.iter()) {
        assert_eq!(slice.len(), *len_val, "{var} slice length equals its LEN constant");
        assert_eq!(
            read_u32_le(slice, *off) as usize,
            *len_val,
            "{var} declared length field equals its LEN constant"
        );
        let stamp = format!("{var}[{off:#x}..{:#x}].copy_from_slice(&({len_const} as u32).to_le_bytes())", off + 4);
        let stamp_dec = format!("{var}[{off}..{}].copy_from_slice(&({len_const} as u32).to_le_bytes())", off + 4);
        assert!(
            count(&src, &stamp) + count(&src, &stamp_dec) == 1,
            "{var} stamps {len_const} exactly once at {off:#x}"
        );
        assert_eq!(count(&src, anchor), 1, "{var} builder anchor census");
        let _ = anchor;
    }
    // Literal lengths, independently of the constants.
    assert_eq!(LINUX_GUEST_RSDP_LEN, 36, "RSDP literal length");
    assert_eq!(LINUX_GUEST_RSDT_LEN, 44, "RSDT literal length");
    assert_eq!(LINUX_GUEST_FADT_LEN, 220, "FADT literal length");
    assert_eq!(LINUX_GUEST_MADT_LEN, 52, "MADT literal length");
    assert_eq!(LINUX_GUEST_XSDT_LEN, 52, "XSDT literal length");
    assert_eq!(LINUX_GUEST_DSDT_LEN, 65, "DSDT literal length");
    assert_eq!(LINUX_GUEST_FACS_LEN, 36, "FACS literal length");
    // Entry-width divisibility: 36-byte headers, two entries.
    assert_eq!((LINUX_GUEST_RSDT_LEN - 36) % 4, 0, "RSDT payload % 4 == 0");
    assert_eq!((LINUX_GUEST_RSDT_LEN - 36) / 4, 2, "RSDT carries two 32-bit entries");
    assert_eq!((LINUX_GUEST_XSDT_LEN - 36) % 8, 0, "XSDT payload % 8 == 0");
    assert_eq!((LINUX_GUEST_XSDT_LEN - 36) / 8, 2, "XSDT carries two 64-bit entries");
}

// (3) Reserved/unstamped zeroing. Every builder zero-inits its
// array (`[0u8; LEN]`), so any offset outside the stamped set
// reads back zero. FADT stamped set from the body: header
// 0..36 (byte 9 solved), 36..44 FIRMWARE_CTRL/DSDT, 76..80
// PM_TMR_BLK, 91 PM_TMR_LEN, 208..220 X_PM_TMR_BLK GAS — every
// other byte (PM1/GPE blocks, reserved, legacy fields) is 0.
// FACS stamped set: 0..4 sig, 4..8 length, 8 low HW-sig byte,
// 9 adjuster — offsets 10..36 (upper HW sig, waking vectors,
// global lock, reserved, flags) are all 0. MADT sole entry:
// UID/APIC-ID bytes 46/47 are 0 with flags 1 at 48..52.
#[test]
fn lane8_wave43_acpi_reserved_zeroing_pin() {
    let src = linux_boot_src();
    for (var, len_const) in [
        ("rsdp", "LINUX_GUEST_RSDP_LEN"),
        ("rsdt", "LINUX_GUEST_RSDT_LEN"),
        ("fadt", "LINUX_GUEST_FADT_LEN"),
        ("madt", "LINUX_GUEST_MADT_LEN"),
        ("xsdt", "LINUX_GUEST_XSDT_LEN"),
        ("dsdt", "LINUX_GUEST_DSDT_LEN"),
        ("facs", "LINUX_GUEST_FACS_LEN"),
    ] {
        let init = format!("let mut {var} = [0u8; {len_const}];");
        assert_eq!(count(&src, &init), 1, "{var} zero-init census");
    }

    let fadt = build_linux_guest_fadt();
    assert!(
        fadt[44..76].iter().all(|&b| b == 0),
        "FADT 44..76 unstamped (legacy fields) stay zero"
    );
    assert!(
        fadt[80..91].iter().all(|&b| b == 0),
        "FADT 80..91 unstamped stay zero"
    );
    assert_eq!(fadt[91], 4, "FADT PM_TMR_LEN is the one stamped byte in 80..92");
    assert!(
        fadt[92..208].iter().all(|&b| b == 0),
        "FADT 92..208 unstamped (PM1/GPE blocks, Flags at 112) stay zero"
    );
    assert_eq!(fadt[210], 0, "FADT GAS bit offset stays zero");

    let facs = build_linux_guest_facs();
    assert!(
        facs[10..36].iter().all(|&b| b == 0),
        "FACS 10..36 (waking vectors, lock, reserved, flags) stay zero"
    );
    assert_eq!(facs[8], 0x56, "FACS HW-signature low byte is stamped");
    assert_ne!(facs[9], 0, "FACS byte 9 is the solved adjuster, not reserved-zero");

    let madt = build_linux_guest_madt();
    assert_eq!(&madt[44..48], &[0, 8, 0, 0], "MADT entry type/len/UID/APIC-ID bytes");
    assert_eq!(read_u32_le(&madt, 48), 1, "MADT entry flags Enabled");
}

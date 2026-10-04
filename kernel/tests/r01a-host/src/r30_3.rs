//! Phase 30.3 (p30/e-boot): host pins for the guest-boot artifact
//! builders in `vmm_smoke/src/boot/*` — the bzImage setup-header*/
//! parser, the zero-page (`boot_params`) builder, the flat GDT image,
//! the ACPI-as-data emitters, and the 32-bit entry-state record —
//! exercised against the REAL checked-in payload
//! (`kernel/payloads/linux/bzImage`, Alpine linux-virt 6.6.14), never
//! a mock. Everything here is H-class; correctness against a real
//! `vmrun` entry is K-parked (P30-R3, BOOT-SPEC evidence table).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::vmm_boot as boot;
    use boot::{acpi, bzimage, entry, gdt, zeropage};

    const BZIMAGE_REL: &str = "kernel/payloads/linux/bzImage";
    const INITRD_REL: &str = "kernel/payloads/linux/initramfs.cpio";
    /// The §2 spec layout's guest RAM target.
    const RAM_SIZE: u64 = 0x0800_0000; // 128 MiB

    fn payload() -> Vec<u8> {
        std::fs::read(anchor_path(BZIMAGE_REL)).expect("checked-in bzImage must be readable")
    }

    fn initrd() -> Vec<u8> {
        std::fs::read(anchor_path(INITRD_REL)).expect("checked-in initramfs must be readable")
    }

    fn r16(d: &[u8], o: usize) -> u16 {
        u16::from_le_bytes([d[o], d[o + 1]])
    }
    fn r32(d: &[u8], o: usize) -> u32 {
        u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
    }
    fn r64(d: &[u8], o: usize) -> u64 {
        u64::from_le_bytes(d[o..o + 8].try_into().unwrap())
    }
    fn byte_sum(d: &[u8]) -> u8 {
        d.iter().fold(0u8, |a, b| a.wrapping_add(*b))
    }

    // ── bzImage parser vs the real payload ───────────────────────────

    /// Every setup-header field asserted against the verified bytes of
    /// the checked-in Alpine linux-virt 6.6.14 image (values recorded
    /// in BOOT-SPEC §1 — a payload swap fails this pin, as intended).
    #[test]
    fn bzimage_parses_checked_in_payload_field_by_field() {
        let image = payload();
        assert_eq!(image.len(), 10_342_208, "payload length drifted");
        // Raw bytes under the parser's nose — the two magics and the
        // jump-displacement byte that names the header end.
        assert_eq!(r16(&image, 0x1FE), 0xAA55, "boot_flag");
        assert_eq!(&image[0x202..0x206], b"HdrS");
        assert_eq!(image[0x201], 0x6A, "jump displacement → hdr_end 0x26C");

        let bz = bzimage::BzImage::parse(&image).expect("checked-in payload must parse");
        assert_eq!(bz.setup_sects(), 29);
        assert_eq!(bz.version(), 0x020F, "protocol 2.15");
        assert_eq!(bz.kernel_version(), 0x37E0);
        assert_eq!(bz.type_of_loader(), 0x00, "raw file — loader field unset");
        assert_eq!(bz.loadflags(), 0x01, "LOADED_HIGH only");
        assert_eq!(bz.setup_move_size(), 0x8000);
        assert_eq!(bz.code32_start(), 0x0010_0000);
        assert_eq!(bz.ramdisk_image(), 0);
        assert_eq!(bz.ramdisk_size(), 0);
        assert_eq!(bz.heap_end_ptr(), 0x50E0);
        assert_eq!(bz.cmd_line_ptr(), 0);
        assert_eq!(bz.initrd_addr_max(), 0x7FFF_FFFF);
        assert_eq!(bz.kernel_alignment(), 0x0100_0000);
        assert_eq!(bz.relocatable_kernel(), 1);
        assert_eq!(bz.min_alignment(), 0x15, "2 MiB log2");
        assert_eq!(bz.xloadflags(), 0x003B);
        assert_eq!(
            bz.xloadflags(),
            bzimage::XLF_KERNEL_64
                | bzimage::XLF_CAN_BE_LOADED_ABOVE_4G
                | bzimage::XLF_EFI_HANDOVER_64
                | bzimage::XLF_EFI_KEXEC
                | bzimage::XLF_5LEVEL
        );
        assert_eq!(bz.cmdline_size(), 2047);
        assert_eq!(bz.hardware_subarch(), 0);
        assert_eq!(bz.hardware_subarch_data(), 0);
        assert_eq!(bz.payload_offset(), 0x2B9);
        assert_eq!(bz.payload_length(), 0x009C_BC23);
        assert_eq!(bz.setup_data(), 0);
        assert_eq!(bz.pref_address(), 0x0100_0000);
        assert_eq!(bz.init_size(), 0x020D_1000);
        assert_eq!(bz.handover_offset(), 0x009D_3A0A);
        assert_eq!(bz.kernel_info_offset(), 0x009D_7F48);

        // Derived extents: the hdr copy window and the protected-mode
        // kernel start — the §3 staging contract consumes these.
        assert_eq!(
            bz.setup_header_bytes(),
            &image[0x1F1..0x26C],
            "hdr copy = file [0x1F1, 0x0202+byte@0x0201)"
        );
        assert_eq!(bz.protected_offset(), 0x3C00, "(setup_sects+1)*512");
        assert_eq!(
            bz.protected_kernel(),
            &image[0x3C00..],
            "protected kernel = file tail past setup"
        );
    }

    /// Typed refusals, never silent (EN-03): short file, bad boot_flag,
    /// bad HdrS, zImage-era protocol, setup region past EOF.
    #[test]
    fn bzimage_refusal_shapes() {
        assert!(matches!(
            bzimage::BzImage::parse(&[]),
            Err(bzimage::BzError::Truncated { .. })
        ));
        let mut image = payload();
        image[0x1FE] ^= 0xFF; // corrupt boot_flag → 0xAAAA
        assert_eq!(
            bzimage::BzImage::parse(&image).err(),
            Some(bzimage::BzError::BadBootFlag(0xAAAA))
        );
        let mut image = payload();
        image[0x202] = b'X'; // corrupt HdrS
        assert_eq!(
            bzimage::BzImage::parse(&image).err(),
            Some(bzimage::BzError::BadHeaderMagic(u32::from_le_bytes(
                *b"XdrS"
            )))
        );
        let mut image = payload();
        image[0x206] = 0x00;
        image[0x207] = 0x01; // protocol 1.00
        assert_eq!(
            bzimage::BzImage::parse(&image).err(),
            Some(bzimage::BzError::ProtocolTooOld(0x0100))
        );
        let mut image = payload();
        image.truncate(0x1000); // setup region overruns EOF
        assert!(matches!(
            bzimage::BzImage::parse(&image),
            Err(bzimage::BzError::SetupOverrunsFile { .. })
        ));
    }

    // ── zero-page builder vs zero-page.rst/boot.rst ──────────────────

    fn spec_inputs() -> zeropage::ZeroPageInputs {
        let initrd_gpa = boot::initrd_gpa(RAM_SIZE, initrd().len() as u64).unwrap();
        zeropage::ZeroPageInputs {
            ram_size: RAM_SIZE,
            cmdline_gpa: boot::CMDLINE_GPA,
            cmdline_len: b"console=hvc0".len() as u32,
            initrd_gpa,
            initrd_size: initrd().len() as u32,
            acpi_rsdp_gpa: boot::ACPI_GPA as u64,
        }
    }

    /// Field-by-field vs `zero-page.rst`: acpi_rsdp_addr, e820 shape,
    /// sentinel left for the kernel, the verbatim hdr copy with the six
    /// loader-field overrides, and zero hygiene everywhere else.
    #[test]
    fn zero_page_field_by_field() {
        let image = payload();
        let bz = bzimage::BzImage::parse(&image).unwrap();
        let cfg = spec_inputs();
        let mut page = [0xAAu8; zeropage::ZERO_PAGE_LEN]; // dirty — build must zero first
        zeropage::build(&mut page, &bz, &cfg).expect("spec inputs must build");

        // boot_params.acpi_rsdp_addr @ 0x070
        assert_eq!(r64(&page, 0x070), boot::ACPI_GPA as u64);
        // e820_entries @ 0x1E8 = 2; sentinel @ 0x1EF untouched (0)
        assert_eq!(r32(&page, 0x1E8), 2);
        assert_eq!(page[0x1EF], 0, "sentinel is kernel-written — leave 0");

        // e820[0] = [0, ram) RAM; e820[1] = the reserved ACPI band.
        assert_eq!(r64(&page, 0x2D0), 0, "e820[0].addr");
        assert_eq!(r64(&page, 0x2D0 + 8), RAM_SIZE, "e820[0].size");
        assert_eq!(r32(&page, 0x2D0 + 16), zeropage::E820_TYPE_RAM);
        assert_eq!(r64(&page, 0x2E4), 0xF0000, "e820[1].addr");
        assert_eq!(r64(&page, 0x2E4 + 8), 0x10000, "e820[1].size");
        assert_eq!(r32(&page, 0x2E4 + 16), zeropage::E820_TYPE_RESERVED);

        // hdr copy: file [0x1F1, 0x26C) verbatim except the six loader
        // overrides. Check verbatim outside the override windows.
        let overridden: &[core::ops::Range<usize>] = &[
            0x210..0x211, // type_of_loader
            0x211..0x212, // loadflags
            0x218..0x220, // ramdisk_image + ramdisk_size
            0x224..0x226, // heap_end_ptr
            0x228..0x22C, // cmd_line_ptr
        ];
        for off in 0x1F1..0x26C {
            if overridden.iter().any(|r| r.contains(&off)) {
                continue;
            }
            assert_eq!(page[off], image[off], "hdr byte 0x{off:03X} not verbatim");
        }
        assert_eq!(page[0x210], 0xFF, "type_of_loader = undefined/special");
        assert_eq!(
            page[0x211],
            0x01 | bzimage::CAN_USE_HEAP | bzimage::KEEP_SEGMENTS,
            "loadflags: LOADED_HIGH preserved + CAN_USE_HEAP|KEEP_SEGMENTS"
        );
        assert_eq!(r32(&page, 0x218), cfg.initrd_gpa, "ramdisk_image");
        assert_eq!(r32(&page, 0x21C), cfg.initrd_size, "ramdisk_size");
        assert_eq!(r16(&page, 0x224), zeropage::HEAP_END_PTR);
        assert_eq!(r32(&page, 0x228), boot::CMDLINE_GPA, "cmd_line_ptr");

        // Zero hygiene: everything the spec does not name is zero —
        // [0,0x70), [0x78,0x1E8), [hdr_end,0x2D0), e820 entries 2..128,
        // and the tail past the table.
        for (name, lo, hi) in [
            ("pre-rsdp", 0x000usize, 0x070usize),
            ("rsdp..e820cnt", 0x078, 0x1E8),
            ("e820cnt..sentinel", 0x1EC, 0x1EF),
            ("hdr..e820", 0x26C, 0x2D0),
            ("e820[2..]", 0x2F8, 0x2D0 + 128 * 20),
            ("page tail", 0x2D0 + 128 * 20, 0x1000),
        ] {
            assert!(
                page[lo..hi].iter().all(|b| *b == 0),
                "{name}: non-zero byte in unpinned region [0x{lo:X},0x{hi:X})"
            );
        }
    }

    /// Builder refusals are typed: cmdline past `cmdline_size`, initrd
    /// end past `initrd_addr_max`.
    #[test]
    fn zero_page_refusal_shapes() {
        let image = payload();
        let bz = bzimage::BzImage::parse(&image).unwrap();
        let mut page = [0u8; zeropage::ZERO_PAGE_LEN];

        let mut cfg = spec_inputs();
        cfg.cmdline_len = 2048; // one past the payload's 2047 bound
        assert_eq!(
            zeropage::build(&mut page, &bz, &cfg),
            Err(zeropage::ZeroPageError::CmdlineTooLong {
                len: 2048,
                max: 2047
            })
        );

        let mut cfg = spec_inputs();
        cfg.initrd_gpa = 0x7FFF_0000;
        cfg.initrd_size = 0x2_0000; // end 0x8001_0000 > initrd_addr_max
        assert_eq!(
            zeropage::build(&mut page, &bz, &cfg),
            Err(zeropage::ZeroPageError::InitrdOverMax {
                end: 0x8001_0000,
                max: 0x7FFF_FFFF
            })
        );
    }

    // ── flat GDT image ───────────────────────────────────────────────

    /// Decode the emitted descriptors field-by-field: null/null, then
    /// __BOOT_CS exec/read flat and __BOOT_DS read/write flat.
    #[test]
    fn gdt_descriptor_decode() {
        let mut image = [0xFFu8; gdt::BOOT_GDT_LEN];
        gdt::build(&mut image);
        assert_eq!(&image[0..16], &[0u8; 16], "null + pad descriptors");

        let decode = |i: usize| {
            let w = r64(&image, i * 8);
            (
                (w & 0xFFFF) | ((w >> 48) & 0xF) << 16,      // limit
                ((w >> 16) & 0xFF_FFFF) | ((w >> 56) << 24), // base
                (w >> 40) & 0xFF,                            // access
                (w >> 52) & 0xF,                             // flags
            )
        };
        // __BOOT_CS (index 2): limit 0xFFFFF×4K, base 0, present|S|exec-
        // read, G=1 D/B=1.
        assert_eq!(
            decode(2),
            (0xF_FFFF, 0, 0x9A, 0xC),
            "code32 flat descriptor"
        );
        // __BOOT_DS (index 3): same shape, read/write.
        assert_eq!(
            decode(3),
            (0xF_FFFF, 0, 0x92, 0xC),
            "data32 flat descriptor"
        );
        // The encode half must agree with the pinned constants.
        assert_eq!(r64(&image, 2 * 8), gdt::CODE32_FLAT);
        assert_eq!(r64(&image, 3 * 8), gdt::DATA32_FLAT);

        // lgdt pseudo-descriptor: base = GDT GPA. Re-aim
        // (w4-bzimage-consumer): a fifth descriptor joined the image —
        // sel 0x20's TSS slot for the decompressor's `ltr` — so the
        // limit is 40-byte image − 1 = 39.
        let gdtr = gdt::gdtr32(boot::GDT_GPA);
        assert_eq!(r16(&gdtr, 0), 39, "gdtr.limit = 40-byte image − 1");
        assert_eq!(r32(&gdtr, 2), boot::GDT_GPA);
    }

    // ── ACPI-as-data emitters ────────────────────────────────────────

    /// Signatures, lengths, checksums (every table sums to 0 mod 256),
    /// the HW-reduced FADT flag shape, x2APIC-only MADT records, and
    /// the in-band layout/alignment.
    #[test]
    fn acpi_tables_signatures_checksums_structure() {
        let mut image = [0x55u8; acpi::ACPI_IMAGE_LEN];
        let layout = acpi::emit_all(&mut image, boot::ACPI_GPA as u64, &[0], 0x10_0000)
            .expect("single-BSP emit must succeed");
        assert_eq!(
            layout,
            acpi::AcpiLayout {
                rsdp: 0xF0000,
                xsdt: 0xF0100,
                fadt: 0xF0200,
                madt: 0xF0400,
                dsdt: 0xF0500,
                hpet: 0xF0600,
            }
        );

        // RSDP v2 — "RSD PTR ", rev 2, no RSDT, 36-byte v2 checksums.
        let rsdp = &image[0..36];
        assert_eq!(&rsdp[0..8], b"RSD PTR ");
        assert_eq!(byte_sum(&rsdp[..20]), 0, "RSDP v1 checksum");
        assert_eq!(&rsdp[9..15], b"VERIDN", "oemid");
        assert_eq!(rsdp[15], 2, "revision 2");
        assert_eq!(r32(rsdp, 16), 0, "no RSDT — x2APIC-era tables only");
        assert_eq!(r32(rsdp, 20), 36, "RSDP length");
        assert_eq!(r64(rsdp, 24), layout.xsdt, "xsdt pointer");
        assert_eq!(byte_sum(rsdp), 0, "RSDP extended checksum");

        // XSDT — sig, len 36+24, checksum, entries {FADT, MADT, HPET}.
        let xsdt = &image[0x100..0x100 + 60];
        assert_eq!(&xsdt[0..4], b"XSDT");
        assert_eq!(r32(xsdt, 4), 60, "XSDT length = 36 + 3·8");
        assert_eq!(xsdt[8], 1, "XSDT revision");
        assert_eq!(byte_sum(xsdt), 0, "XSDT checksum");
        assert_eq!(r64(xsdt, 36), layout.fadt);
        assert_eq!(r64(xsdt, 44), layout.madt);
        assert_eq!(r64(xsdt, 52), layout.hpet);

        // FADT — sig FACP, len 276, rev 6 / minor 5, HW_REDUCED set,
        // SCI=9, VGA-not-present, Xdsdt wired, everything else zero.
        let fadt = &image[0x200..0x200 + 276];
        assert_eq!(&fadt[0..4], b"FACP");
        assert_eq!(r32(fadt, 4), 276);
        assert_eq!(fadt[8], 6, "FADT major revision");
        assert_eq!(byte_sum(fadt), 0, "FADT checksum");
        assert_eq!(r16(fadt, 46), 9, "sci_interrupt");
        assert_eq!(r16(fadt, 109) & 0b100, 0b100, "VGA not present");
        assert_eq!(
            r32(fadt, 112) & acpi::FADT_HW_REDUCED,
            acpi::FADT_HW_REDUCED,
            "HW_REDUCED_ACPI"
        );
        assert_eq!(fadt[131], 5, "minor revision → ACPI 6.5");
        assert_eq!(r64(fadt, 132), 0, "Xfacs absent (HW-reduced)");
        assert_eq!(r64(fadt, 140), layout.dsdt, "Xdsdt");
        let named: &[usize] = &[
            46, 47, 109, 110, 112, 113, 114, 115, 131, 140, 141, 142, 143, 144, 145, 146, 147,
            /* Re-aim (w25-acpi-poweroff): the lane advertises PM1a
               legacy fields (evt blk @56, cnt blk @64, lens @88/89)
               and the V5 extended-sleep GAS pair (sleep_control_reg
               @244..256 -> 0xB008, sleep_status_reg @256..268 ->
               0xB00C) -- those bytes are nonzero by design now. */
            56, 57, 58, 59, 64, 65, 66, 67, 88, 89, 244, 245, 246, 247, 248, 249, 250, 251,
            252, 253, 254, 255, 256, 257, 258, 259, 260, 261, 262, 263, 264, 265, 266, 267,
        ];
        for off in 36..276 {
            if named.contains(&off) {
                continue;
            }
            assert_eq!(fadt[off], 0, "FADT byte {off} must be zero (absent field)");
        }

        // MADT — sig APIC, rev 3, LAPIC addr conventional, flags 0
        // (PCAT_COMPAT clear), one type-9 x2APIC record per id, then
        // the w11 type-1 I/O-APIC + type-2 ISO records.
        let madt_len = acpi::MADT_FIXED_LEN
            + acpi::MADT_LAPIC_ENTRY_LEN /* Re-aim (sweep-w16-census): id 0 emits a LAPIC record (8) -- live madt_entry_len arm */
            + acpi::MADT_IOAPIC_ENTRY_LEN
            + acpi::MADT_ISO_ENTRY_LEN;
        let madt = &image[0x400..0x400 + madt_len];
        assert_eq!(&madt[0..4], b"APIC");
        assert_eq!(r32(madt, 4) as usize, madt_len);
        assert_eq!(madt[8], 3, "MADT revision");
        assert_eq!(byte_sum(madt), 0, "MADT checksum");
        assert_eq!(r32(madt, 36), 0xFEE0_0000, "lapic addr field");
        assert_eq!(
            r32(madt, 40),
            1, /* Re-aim (sweep-w13): w13-pic-8259 emulates the 8259/IOAPIC pair — acpi.rs writes flags=1 */
            "PCAT_COMPAT set — w13-pic-8259 emulates the 8259/IOAPIC pair"
        );
        let rec = &madt[44..52];
        assert_eq!(
            rec[0], 0,
            "Local APIC record" /* Re-aim (sweep-w16-census): id 0 emits a LAPIC record (type 0, len 8) -- live madt_entry_len arm */
        );
        assert_eq!(rec[1], 8, "record length");
        assert_eq!(rec[2], 0, "acpi uid 0 (BSP)");
        assert_eq!(rec[3], 0, "lapic id 0");
        assert_eq!(r32(rec, 4) & 1, 1, "enabled flag");

        // DSDT-minimal -- sig DSDT, header + \_SB_.PCI0 scope.
        let dsdt = &image[0x500..0x500 + acpi::DSDT_LEN];
        assert_eq!(&dsdt[0..4], b"DSDT");
        assert_eq!(r32(dsdt, 4) as usize, acpi::DSDT_LEN);
        assert_eq!(byte_sum(dsdt), 0, "DSDT checksum");
        /* Re-aim (corr-w19-probe-wedge): byte-equality with
           DSDT_AML is unreachable under the union (the template's
           stored _LEN 0xB0000000 is never 0x40000000-floor for any
           floor) -- bind the emitted decode semantics instead, per
           REVIEW-W19-PROBE-WEDGE F-W19PW-REV-1: the last DWordMemory
           decodes _MIN=emit arg, _LEN=0x40000000-arg, _MAX=0x3FFFFFFF
           (patched per F-W19PW-REV-4, so _MIN+_LEN-1 == _MAX). */
        let body = &dsdt[36..];
        assert_eq!(r32(body, 137), 0x10_0000, "emitted _MIN = emit arg");
        assert_eq!(r32(body, 141), 0x3FFF_FFFF, "emitted _MAX = pinned ceiling");
        assert_eq!(
            r32(body, 149),
            0x4000_0000 - 0x10_0000,
            "emitted _LEN = ceiling + 1 - floor"
        );
        assert_eq!(
            r32(body, 137) as u64 + r32(body, 149) as u64 - 1,
            r32(body, 141) as u64,
            "descriptor self-consistent: _MIN+_LEN-1 == _MAX"
        );

        // Bounds/alignment inside the e820 band: 16-byte aligned bases,
        // zero padding between tables, nothing past ACPI_IMAGE_LEN's
        // band end (0xF0000 + 0x600 < 0x100000).
        for (name, lo, hi) in [
            ("rsdp..xsdt", 36usize, 0x100usize),
            ("xsdt..fadt", 0x100 + 60, 0x200),
            ("fadt..madt", 0x200 + 276, 0x400),
            ("madt..dsdt", 0x400 + madt_len, 0x500),
            ("band tail", 0x500 + acpi::DSDT_LEN, 0x600),
        ] {
            assert!(
                image[lo..hi].iter().all(|b| *b == 0),
                "{name}: non-zero byte in padding [0x{lo:X},0x{hi:X})"
            );
        }
        assert!(boot::ACPI_GPA as usize + acpi::ACPI_IMAGE_LEN <= 0x100000);
    }

    /// Structure refusals: unaligned band base, more x2APIC records
    /// than the MADT slot holds.
    #[test]
    fn acpi_refusal_shapes() {
        let mut image = [0u8; acpi::ACPI_IMAGE_LEN];
        assert_eq!(
            acpi::emit_all(&mut image, 0xF0008, &[0], 0x10_0000),
            Err(acpi::AcpiError::BaseUnaligned(0xF0008))
        );
        let ids: Vec<u32> = (0..14).collect(); // MADT_MAX_CPUS = 13
        assert_eq!(
            acpi::emit_all(&mut image, 0xF0000, &ids, 0x10_0000),
            Err(acpi::AcpiError::TooManyCpus(14))
        );
    }

    // ── 32-bit entry-state record ────────────────────────────────────

    /// The boot.rst "32-bit Boot Protocol" contract as data: PE=1,
    /// PG=0, IF=0, flat selectors, %rsi=&boot_params, cleared
    /// rbx/rbp/rdi, GDTR over the emitted image.
    #[test]
    fn entry_state_record_matches_contract() {
        let s = entry::protected_mode_entry();
        assert_eq!(s.rip, 0x0010_0000, "rip = code32_start (verified)");
        assert_eq!(s.rsi, boot::ZPAGE_GPA as u64, "rsi = &boot_params");
        assert_eq!(s.cr0, 1, "CR0 = PE only — protected mode, no paging");
        assert_eq!(s.efer, 0, "no long mode at 32-bit entry");
        assert_eq!(s.rflags, 2, "reserved bit 1; IF=0");
        assert_eq!(s.cs, 0x10, "__BOOT_CS");
        assert_eq!(s.ds, 0x18, "__BOOT_DS");
        assert_eq!(s.es, 0x18);
        assert_eq!(s.ss, 0x18);
        assert_eq!(s.gdtr_base, boot::GDT_GPA as u64);
        // Re-aim (w4-bzimage-consumer): the GDT gained sel 0x20's TSS
        // slot — the entry record's gdtr limit is now 40 B − 1 = 39.
        assert_eq!(s.gdtr_limit, 39);
        assert_eq!((s.rbx, s.rbp, s.rdi), (0, 0, 0));
        // The selectors must name real descriptors in the emitted GDT.
        assert!((s.cs as usize) < gdt::BOOT_GDT_LEN && (s.ds as usize) < gdt::BOOT_GDT_LEN);
    }

    // ── initrd staging + spec layout ─────────────────────────────────

    /// The top-of-RAM placement rule against the real initramfs size,
    /// plus refusal edges (empty/oversized payload, >4G result).
    #[test]
    fn initrd_placement_rule() {
        let initrd_len = initrd().len() as u64;
        assert_eq!(
            initrd_len, 817_808,
            "checked-in initramfs.cpio size" /* Re-aim (w15-initramfs-console): 817_664 -> 817_808 — the cpio gains the /dev node roster (init bytes byte-identical) */
        );
        let gpa = boot::initrd_gpa(RAM_SIZE, initrd_len).unwrap();
        assert_eq!(gpa, 0x07F3_8000, "top-of-RAM 4K-aligned down");
        // Fits the payload's bound, clears the kernel image, and the
        // alignment gap to RAM top is strictly sub-page.
        let end = gpa as u64 + initrd_len;
        assert!(end <= 0x7FFF_FFFF);
        assert!(RAM_SIZE - end < 0x1000, "alignment gap < 4 KiB");
        assert!(
            gpa as u64 >= boot::KERNEL_GPA as u64 + 10_000_000,
            "initrd sits above the staged kernel image"
        );

        assert_eq!(boot::initrd_gpa(RAM_SIZE, 0), None, "empty initrd refused");
        assert_eq!(boot::initrd_gpa(0x1000, 0x2000), None, "oversized refused");
        // A top-of-RAM above 4G can't be a u32 GPA — refused (the
        // payload's initrd_addr_max is < 4G anyway).
        assert_eq!(boot::initrd_gpa(0x2_0000_0000, 0x800), None, ">4G refused");
    }

    /// §2 layout constants are the spec — pinned against the module so
    /// BOOT-SPEC's table and the code can't drift.
    #[test]
    fn spec_layout_consts() {
        assert_eq!(boot::ZPAGE_GPA, 0x0000_7000);
        assert_eq!(boot::CMDLINE_GPA, 0x0000_8000);
        assert_eq!(boot::GDT_GPA, 0x0000_9000);
        assert_eq!(boot::ACPI_GPA, 0x000F_0000);
        assert_eq!(boot::ACPI_BAND_END, 0x0010_0000);
        assert_eq!(boot::KERNEL_GPA, 0x0010_0000);
        // Ordering: zpage < cmdline < gdt < acpi band < kernel < initrd.
        assert!(boot::ZPAGE_GPA < boot::CMDLINE_GPA);
        assert!(boot::CMDLINE_GPA + 2048 <= boot::GDT_GPA);
        assert!(boot::GDT_GPA + gdt::BOOT_GDT_LEN as u32 <= boot::ACPI_GPA);
        assert!(boot::ACPI_GPA < boot::KERNEL_GPA);
    }

    // ── doc / wiring pins ────────────────────────────────────────────

    /// BOOT-SPEC.md carries the whole contract: the layout table, the
    /// field-by-field zero-page columns, the entry contract, the §3
    /// staging shape (initramfs members), the §7 LDD record, and the
    /// evidence-honesty row — no silent class promotion.
    #[test]
    fn boot_spec_doc_pin() {
        let spec = read_anchor("vmm_smoke/BOOT-SPEC.md");
        for needle in [
            "H-class",
            "K-parked",
            "0x0000_7000",
            "0x0000_8000",
            "0x0000_9000",
            "0x000F_0000",
            "0x0010_0000",
            "code32_start",
            "type_of_loader",
            "CAN_USE_HEAP",
            "KEEP_SEGMENTS",
            "e820",
            "ramdisk_image",
            "ramdisk_size",
            "initramfs.cpio",
            "RSDP",
            "XSDT",
            "HW_REDUCED",
            "x2APIC",
            "DSDT",
            "__BOOT_CS",
            "AUTHORITY_GRANT_VM_HOSTING",
            "CHILD_CSPACE_VMM_AUTHORITY_SLOT",
            "DEVICE_NS_AUTHORITY",
            "CLAIM_ACCESS_EXCLUSIVE",
            "SYS_GMEM_MAP",
        ] {
            assert!(spec.contains(needle), "BOOT-SPEC.md missing `{needle}`");
        }
    }

    /// The `mod boot;` declaration is wired into the vmm_smoke binary
    /// and stays dormant (allow(dead_code)) until the K-phase runner
    /// consumes it — the file/module wiring itself is pinned.
    #[test]
    fn module_wiring_pin() {
        let main = read_anchor("vmm_smoke/src/main.rs");
        assert!(
            main.contains("mod boot;"),
            "vmm_smoke/src/main.rs must declare `mod boot`"
        );
        let m = read_anchor("vmm_smoke/src/boot/mod.rs");
        for needle in [
            "pub mod acpi;",
            "pub mod bzimage;",
            "pub mod entry;",
            "pub mod gdt;",
            "pub mod zeropage;",
        ] {
            assert!(m.contains(needle), "boot/mod.rs missing `{needle}`");
        }
        // The LDD record the §7 template generalizes — pinned at its
        // source so a spec-shape drift is caught here.
        let loader = read_anchor("init/src/loader.rs");
        for needle in [
            "elf_name: \"vmm_smoke.elf\"",
            "AUTHORITY_GRANT_VM_HOSTING",
            "CHILD_CSPACE_VMM_AUTHORITY_SLOT",
            "CLAIM_ACCESS_EXCLUSIVE",
            "DEVICE_NS_AUTHORITY",
        ] {
            assert!(loader.contains(needle), "loader.rs missing `{needle}`");
        }
    }
}

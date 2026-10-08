//! W4 / KI-2 — the domain-side Linux bzImage consumer for vmm_smoke.
//! `target/linux-guest`'s bzImage + initramfs stop riding the tar as
//! inert members: init stages them into a radix-12 CNode payload
//! window (child slot 200) plus a grant band of 72 four-MiB untyped
//! pools (child slots 512..584 — w13-guest-oom) and drops the
//! `DomainPayloadInfo`
//! page at `0x6000_0000_0000`; `vmm_smoke`'s `linux_leg` probes that
//! contract, parses the 64-bit boot-protocol header from file page 0
//! (`BzImage::parse_prefix`), plans the guest RAM honestly
//! (`plan_layout` — max(pref_address + init_size, staged kernel end)
//! + initrd span, 4 MiB-aligned), commits zero frames + the staged
//! members + authored zero-page/cmdline/GDT(+TSS)/ACPI pages into
//! `SYS_GMEM`, authors flat-32 protected-mode vcpu state for the
//! 0x100000 entry, and consumes `SYS_VCPU_RUN` exits — COM1 out-ports
//! drain into a line buffer printed `[guest]`, `in` replies model a
//! floating bus plus an always-ready LSR, CPUID/MSR exits answer from
//! fixed tables (EFER/FS/GS writes bind through the sreg door;
//! KGS/STAR/LSTAR/SFMASK are the named unsupported wedge), EPT/NPF
//! violations are logged and bounded. The leg ends on
//! SHUTDOWN/INVALID/exit-cap and tears its cap-dense windows down so
//! the §9 destroy pass keeps its candidate bound.
//!
//! Host pins run the pure consumer surface (`crate::vmm_boot`'s
//! mounted `boot::consumer`) plus the real checked-in payload's
//! prefix parse, the init-side staging source shapes, and the
//! lane's ledger/admission bookkeeping. K-leg evidence (guest
//! serials) is out-of-band in the sidecar.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_boot::bzimage::{BzError, BzImage};
    use crate::vmm_boot::consumer as con;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const LOADER_RS: &str = "init/src/loader.rs";
    const PM_DELEG_RS: &str = "init/src/pm_delegation.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const VMM_MAIN: &str = "vmm_smoke/src/main.rs";
    const VMM_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const PAYLOAD_RS: &str = "libveridian/src/payload.rs";
    const LANE_DOC: &str = "docs/tracku/W4_BZIMAGE_CONSUMER.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w4-bzimage-consumer.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const BZIMAGE: &str = "kernel/payloads/linux/bzImage";
    const INITRD: &str = "kernel/payloads/linux/initramfs.cpio";

    /// The pinned payload pair (checked-in bytes — the pins re-derive
    /// the lengths rather than hard-coding them into the plan tests).
    const FILE_LEN: u64 = 10_342_208;
    const INITRD_LEN: u64 = 817_808; /* Re-aim (w15-initramfs-console): the cpio gains the /dev node roster (init bytes byte-identical) */
    /// Alpine linux-virt 6.6.14 header facts (read once at parse and
    /// pinned): setup_sects 29 → protected offset 0x3C00; the staged
    /// member drops exactly that prefix.
    const SETUP_END: u64 = 0x3C00;
    const KERNEL_PAGES: u64 = 2522; // ceil((FILE_LEN - SETUP_END) / 4096)
    const INITRD_PAGES: u64 = 200; // ceil(INITRD_LEN / 4096)
    const KERNEL_END_GPA: u64 = 0xADA_000; // 0x100000 + 2522 * 4096
                                           // Re-aim (w13-guest-oom): the working-set floor (256 MiB) rides
                                           // above the payload need — need 0x3199000 would still align to
                                           // 52 MiB, but GUEST_RAM_FLOOR wins; the OOM-panic class the lane
                                           // closes was the un-floored plan.
    const RAM_SIZE: u64 = 0x1000_0000; // GUEST_RAM_FLOOR > aligned need
    const INITRD_GPA: u64 = 0xFE0_0000; // RAM_SIZE - 200 * 4096, 2 MiB-leaf-aligned
    const INITRD_END_GPA: u64 = 0x1000_0000; // aligned up to ram_size; pad tail unmapped

    fn payload_prefix() -> Vec<u8> {
        let path = crate::source_pins::repo_root().join(BZIMAGE);
        let bytes = std::fs::read(&path).expect("checked-in bzImage");
        assert_eq!(
            bytes.len() as u64,
            FILE_LEN,
            "pinned bzImage length drifted"
        );
        bytes[..4096].to_vec()
    }

    fn make_info_page() -> [u8; 4096] {
        let mut page = [0u8; 4096];
        let put = |page: &mut [u8; 4096], off: usize, v: u64| {
            page[off..off + 8].copy_from_slice(&v.to_le_bytes());
        };
        put(&mut page, 0, con::PAYLOAD_MAGIC);
        put(&mut page, 8, con::PAYLOAD_VERSION);
        put(&mut page, 16, con::PAYLOAD_WINDOW_SLOT);
        put(&mut page, 24, 2);
        put(&mut page, 32, con::PAYLOAD_GRANT_BASE);
        put(&mut page, 40, con::PAYLOAD_GRANT_COUNT);
        // member 0 -- the staged protected-mode image. Re-aim
        // (w22-second-boot-bound): members stage from window index
        // `DOMAIN_PAYLOAD_WINDOW_BASE` -- index 0's cap shares the
        // containing CNode's cptr and is unresolvable.
        let off = con::MEMBER_FIRST_OFF;
        put(&mut page, off, con::PAYLOAD_WINDOW_DATA_BASE);
        put(&mut page, off + 8, KERNEL_PAGES);
        put(&mut page, off + 16, FILE_LEN - SETUP_END);
        put(&mut page, off + 24, SETUP_END);
        // member 1 — the initramfs cpio.
        let off = con::MEMBER_FIRST_OFF + con::MEMBER_REC_LEN;
        put(&mut page, off, KERNEL_PAGES + con::PAYLOAD_WINDOW_DATA_BASE);
        put(&mut page, off + 8, INITRD_PAGES);
        put(&mut page, off + 16, INITRD_LEN);
        put(&mut page, off + 24, 0);
        page
    }

    /// Contract literals: the consumer's re-declared constants match
    /// `libveridian/src/payload.rs` verbatim (the pt/mod.rs convention —
    /// mounted modules stay libveridian-free, so the pins cross-check
    /// the text instead of the types).
    #[test]
    fn w4_contract_literals_match_libveridian() {
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let payload = read_anchor(PAYLOAD_RS);
        for needle in [
            "0x5749_4E44_5041_594C",
            "DOMAIN_PAYLOAD_INFO_VERSION",
            "window_slot",
            "grant_base",
            "grant_count",
            "MAX_MEMBERS",
            "DOMAIN_PAYLOAD_WINDOW_BASE",
        ] {
            assert!(payload.contains(needle), "payload.rs lost {needle}");
        }
        assert_eq!(con::PAYLOAD_WINDOW_SLOT, 200);
        // Re-aim (w13-guest-oom): band relocated 208 -> 512, count
        // 24 -> 72 — the old base's 240+ machinery fences 33+.
        assert_eq!(con::PAYLOAD_GRANT_BASE, 512);
        assert_eq!(con::PAYLOAD_GRANT_COUNT, 72);
        assert_eq!(con::PAYLOAD_INFO_VADDR, 0x6000_0000_0000);
        assert_eq!(con::PAYLOAD_HDR_VADDR, 0x6000_0000_1000);
        assert_eq!(con::PAYLOAD_MAX_MEMBERS, 8);
        assert_eq!(con::MEMBER_REC_LEN, 56);
        assert_eq!(con::MEMBER_FIRST_OFF, 48);
        // Re-aim (w22-second-boot-bound): member frames pack from
        // window index 1 -- index 0's cap is unresolvable.
        assert_eq!(con::PAYLOAD_WINDOW_DATA_BASE, 1);
    }

    /// Info-page decode: the valid contract decodes member-for-member;
    /// every malformation refuses (bad magic, member_count bounds,
    /// zero/oversized page_count, non-contiguous first_slot, byte_len
    /// past the committed span).
    #[test]
    fn w4_info_page_decode_and_refusals() {
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let page = make_info_page();
        let info = con::parse_info_page(&page).expect("valid info page");
        assert_eq!(info.window_slot, 200);
        assert_eq!(info.grant_base, 512 /* Re-aim (w13-guest-oom) */);
        assert_eq!(info.grant_count, 72 /* Re-aim (w13-guest-oom) */);
        assert_eq!(info.member_count, 2);
        assert_eq!(info.members[0].first_slot, con::PAYLOAD_WINDOW_DATA_BASE);
        assert_eq!(info.members[0].page_count, KERNEL_PAGES);
        assert_eq!(info.members[0].byte_len, FILE_LEN - SETUP_END);
        assert_eq!(info.members[0].skip, SETUP_END);
        assert_eq!(
            info.members[1].first_slot,
            KERNEL_PAGES + con::PAYLOAD_WINDOW_DATA_BASE
        );
        assert_eq!(info.members[1].page_count, INITRD_PAGES);
        assert_eq!(info.members[1].byte_len, INITRD_LEN);
        assert_eq!(info.members[1].skip, 0);

        // Zeroed page — the absent/failed contract — refuses silently.
        assert!(con::parse_info_page(&[0u8; 4096]).is_none());

        let mut bad = page;
        bad[8] = 2; // version drift
        assert!(con::parse_info_page(&bad).is_none());
        let mut bad = page;
        bad[24] = 0; // member_count 0
        assert!(con::parse_info_page(&bad).is_none());
        let mut bad = page;
        bad[24] = 9; // member_count past MAX_MEMBERS
        assert!(con::parse_info_page(&bad).is_none());
        // member 0 page_count 0.
        let mut bad = page;
        bad[con::MEMBER_FIRST_OFF + 8..con::MEMBER_FIRST_OFF + 16]
            .copy_from_slice(&0u64.to_le_bytes());
        assert!(con::parse_info_page(&bad).is_none());
        // member 1 first_slot non-contiguous.
        let mut bad = page;
        bad[con::MEMBER_FIRST_OFF + con::MEMBER_REC_LEN
            ..con::MEMBER_FIRST_OFF + con::MEMBER_REC_LEN + 8]
            .copy_from_slice(&(KERNEL_PAGES + con::PAYLOAD_WINDOW_DATA_BASE + 1).to_le_bytes());
        assert!(con::parse_info_page(&bad).is_none());
        // byte_len past the committed span.
        let mut bad = page;
        bad[con::MEMBER_FIRST_OFF + 16..con::MEMBER_FIRST_OFF + 24]
            .copy_from_slice(&(KERNEL_PAGES * 4096 + 1).to_le_bytes());
        assert!(con::parse_info_page(&bad).is_none());
        // No grant band.
        let mut bad = page;
        bad[40..48].copy_from_slice(&0u64.to_le_bytes());
        assert!(con::parse_info_page(&bad).is_none());
    }

    /// `BzImage::parse_prefix` on the real checked-in payload's file
    /// page 0: header facts decode against the true member length, the
    /// protected kernel is absent under a 4 KiB prefix (the staged
    /// member carries it), and a file_len under `setup_end` refuses.
    #[test]
    fn w4_bzimage_prefix_parse() {
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prefix = payload_prefix();
        let bz = BzImage::parse_prefix(&prefix, FILE_LEN).expect("prefix parses");
        assert_eq!(bz.version(), 0x020F);
        assert_eq!(bz.protected_offset(), SETUP_END as usize);
        assert_eq!(bz.code32_start(), 0x10_0000);
        assert_eq!(bz.pref_address(), 0x100_0000);
        assert_eq!(bz.init_size(), 0x20D_1000);
        assert_eq!(bz.cmdline_size(), 0x7FF);
        assert_eq!(bz.initrd_addr_max(), 0x7FFF_FFFF);
        // The staged member (BzSetupSects skip) is the protected image
        // — the prefix alone never carries it.
        assert!(bz.protected_kernel().is_empty());
        // A claimed length inside the setup header refuses.
        assert!(matches!(
            BzImage::parse_prefix(&prefix, SETUP_END - 1),
            Err(BzError::SetupOverrunsFile { .. })
        ));
        // Corrupt the header magic — the refusal stays typed.
        let mut bad = prefix.clone();
        bad[0x202] = b'X';
        assert!(matches!(
            BzImage::parse_prefix(&bad, FILE_LEN),
            Err(BzError::BadHeaderMagic(_))
        ));
    }

    /// The honest RAM plan on the pinned pair: pref+init_size drives
    /// the floor (0x30D1000 + initrd span → 52 MiB), the initrd band
    /// ends exactly at the RAM top, and a starved grant band refuses.
    #[test]
    fn w4_plan_layout_on_pinned_pair() {
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prefix = payload_prefix();
        let bz = BzImage::parse_prefix(&prefix, FILE_LEN).unwrap();
        // The band's honest room — 72 pools less the staged window.
        // Re-aim (w13-guest-oom): 24 -> 72 pool slots.
        let free = 72 * 4 * 1024 * 1024 - (KERNEL_PAGES + INITRD_PAGES + 16) * 4096;
        let plan =
            con::plan_layout(&bz, KERNEL_PAGES, INITRD_LEN, INITRD_PAGES, free).expect("fits");
        assert_eq!(plan.ram_size, RAM_SIZE);
        assert_eq!(plan.kernel_end_gpa, KERNEL_END_GPA);
        assert_eq!(plan.initrd_gpa, INITRD_GPA);
        assert_eq!(plan.initrd_end_gpa, INITRD_END_GPA);
        assert_eq!(plan.kernel_pages, KERNEL_PAGES);
        assert_eq!(plan.initrd_pages, INITRD_PAGES);
        assert_eq!(
            plan.initrd_first_slot,
            KERNEL_PAGES + con::PAYLOAD_WINDOW_DATA_BASE
        );
        // The named bound — a band that can't cover the plan refuses.
        assert!(
            con::plan_layout(&bz, KERNEL_PAGES, INITRD_LEN, INITRD_PAGES, 8 * 1024 * 1024)
                .is_none()
        );
    }

    /// Zero coverage: every guest page not carrying authored content,
    /// ascending — [0,zpage) + (gdt,acpi) + (acpi,band) + (kernel_end,
    /// initrd) + (initrd_end,ram).
    #[test]
    fn w4_zero_runs_cover_non_authored_span() {
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let plan = con::GpaPlan {
            ram_size: RAM_SIZE,
            kernel_end_gpa: KERNEL_END_GPA,
            initrd_gpa: INITRD_GPA,
            initrd_end_gpa: INITRD_END_GPA,
            kernel_pages: KERNEL_PAGES,
            initrd_pages: INITRD_PAGES,
            initrd_first_slot: KERNEL_PAGES + con::PAYLOAD_WINDOW_DATA_BASE,
        };
        let (runs, n) = con::zero_runs(&plan);
        // Re-aim (w8-sparse-init-null): the trailing run resumes at the
        // STAGED initrd end (`initrd_gpa + initrd_pages * 4096`), not the
        // leaf-aligned edge — the pad is e820-usable and must be backed.
        assert_eq!(n, 5);
        assert_eq!(runs[0], con::ZeroRun { gpa: 0, pages: 7 }); // ..0x7000
        assert_eq!(
            runs[1],
            con::ZeroRun {
                gpa: 0xA000,
                pages: 230
            }
        ); // 0xA000..0xF0000
        assert_eq!(
            runs[2],
            con::ZeroRun {
                gpa: 0xF1000,
                pages: 15
            }
        ); // acpi page ..0x100000
        assert_eq!(
            runs[3],
            con::ZeroRun {
                gpa: KERNEL_END_GPA,
                pages: (INITRD_GPA - KERNEL_END_GPA) / 4096,
            }
        );
        // The initrd tail pad [staged_end, ram_size) — w8's coverage fix.
        assert_eq!(
            runs[4],
            con::ZeroRun {
                gpa: INITRD_GPA + INITRD_PAGES * 4096,
                pages: (RAM_SIZE - (INITRD_GPA + INITRD_PAGES * 4096)) / 4096,
            }
        );
        // Re-aim (w13-guest-oom): the floor grew the zero interior to
        // 62,810 pages — the bound is the WINDOW SLOT count, not the
        // page count: the commit loop mints 2 MiB leaves wherever a
        // run hands an aligned span, 4 KiB elsewhere. Re-derive the
        // cap census the leg would mint on this plan.
        let total: u64 = runs[..n].iter().map(|r| r.pages).sum();
        assert_eq!(total, 62_810);
        let mut caps = 0u64;
        for r in &runs[..n] {
            let mut gpa = r.gpa;
            let mut left = r.pages;
            while left > 0 {
                if left >= 512 && (gpa & 0x1F_FFFF) == 0 {
                    caps += 1;
                    gpa += 512 * 4096;
                    left -= 512;
                } else {
                    let boundary = (0x20_0000 - (gpa & 0x1F_FFFF)) / 4096;
                    let take = core::cmp::min(left, boundary);
                    caps += take;
                    gpa += take * 4096;
                    left -= take;
                }
            }
        }
        assert_eq!(
            caps,
            979 /* Re-aim (w13-guest-oom): 121 huge + 858 4KiB */
        );
        assert!(caps <= con::ZERO_WIN_COUNT * 4096);
    }

    /// CPUID table — the 64-bit entry contract (LM/NX/SYSCALL/RDTSCP),
    /// the max-leaf reports, and the brand string.
    #[test]
    fn w4_cpuid_table() {
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (a, b, _c, d) = con::cpuid_result(0, 0);
        assert_eq!(a, 0x16); /* Re-aim (sweep-w13): w10 cpuid leaves 0x15/0x16 (tsc crystal + proc freq) raised the max leaf */
        assert_eq!((b as u32, d as u32), (0x756E_6547, 0x4965_6E69));
        let (a, _b, ecx, edx) = con::cpuid_result(1, 0);
        assert_eq!(a, 1);
        assert_ne!(edx & (1 << 5), 0, "MSR bit absent");
        // Re-aim (ext-cpuid-msr, F-ENUM-5): PAE is bit 6; MCE is
        // suppressed because its MSR facility is only zero/drop.
        assert_ne!(edx & (1 << 6), 0, "PAE bit absent");
        assert_eq!(edx & (1 << 7), 0, "unimplemented MCE advertised");
        assert_ne!(ecx & (1 << 24), 0, "TSCD absent");
        let (_a, _b, _c, edx) = con::cpuid_result(0x8000_0001, 0);
        assert_ne!(edx & (1 << 29), 0, "LM absent");
        assert_ne!(edx & (1 << 20), 0, "NX absent");
        assert_ne!(edx & (1 << 11), 0, "SYSCALL absent");
        let (a, _b, _c, _d) = con::cpuid_result(0x8000_0000, 0);
        assert_eq!(a, 0x8000_0008);
        let (a, _b, _c, _d) = con::cpuid_result(0x8000_0008, 0);
        assert_eq!(a, 0x3028, "phys40/virt48 drift");
        let (_a, _b, _c, edx) = con::cpuid_result(0x8000_0007, 0);
        assert_eq!(edx, 1 << 8, "invariant-TSC bit drift");
        // Unknown leaf reads zeros.
        assert_eq!(con::cpuid_result(0x4000_0000, 0), (0, 0, 0, 0));
    }

    /// MSR disposition + bus replies — EFER/FS/GS bind through the
    /// door, KGS/STAR/LSTAR/SFMASK are the named wedge, the rest are
    /// swallowed; COM1 LSR always-ready, off-surface reads float.
    #[test]
    fn w4_msr_and_bus_tables() {
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use con::MsrWrite::*;
        assert_eq!(con::msr_write_kind(0xC000_0080), Efer);
        assert_eq!(con::msr_write_kind(0xC000_0100), FsBase);
        assert_eq!(con::msr_write_kind(0xC000_0101), GsBase);
        // KERNEL_GS_BASE / STAR / LSTAR / SFMASK — the wedge.
        assert_eq!(con::msr_write_kind(0xC000_0102), Unsupported);
        assert_eq!(con::msr_write_kind(0xC000_0081), Unsupported);
        assert_eq!(con::msr_write_kind(0xC000_0082), Unsupported);
        assert_eq!(con::msr_write_kind(0xC000_0083), Unsupported);
        assert_eq!(con::msr_write_kind(0x0000_0010), Swallow);
        assert_eq!(con::msr_write_kind(0x0000_01D9), Swallow);
        // Read disposition mirrors write.
        assert_eq!(con::msr_read_kind(0xC000_0102), Unsupported);
        // UART: LSR ready at +5, zero elsewhere -- through the live
        // 16550 register file the COM1 `in` route decodes (the same
        // byte surface the removed `uart_in` answered: THRE|TEMT high
        // = 0x60, RBR reads 0).
        let mut u = crate::vmm_boot::uart16550::Uart16550::new();
        assert_eq!(u.reg_read(5), 0x60); /* Re-aim (corr-w13-uart16550-rx): con::uart_in dead route removed -- LSR ready verbatim through the model */
        assert_eq!(u.reg_read(0), 0);
        assert_eq!(con::bus_in_default(1), 0xFF);
        assert_eq!(con::bus_in_default(2), 0xFFFF);
        assert_eq!(con::bus_in_default(4), 0xFFFF_FFFF);
        assert_eq!(con::bus_in_default(8), 0xFFFF_FFFF);
    }

    /// Exit-payload decoders — bit-for-bit against the kernel's
    /// `vcpu_run` reply packing.
    #[test]
    fn w4_exit_payload_decoders() {
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // IO: p0 = port | (size << 16) | (write << 24).
        let p0 = 0x3F8 | (1 << 16) | (1 << 24);
        assert_eq!(con::io_port(p0), 0x3F8);
        assert_eq!(con::io_size(p0), 1);
        assert!(con::io_is_write(p0));
        let p0 = 0x3FD | (4 << 16);
        assert_eq!(con::io_port(p0), 0x3FD);
        assert_eq!(con::io_size(p0), 4);
        assert!(!con::io_is_write(p0));
        // MSR: p0 = index | (write << 32).
        let p0 = 0xC000_0080 | (1 << 32);
        assert_eq!(con::msr_index(p0), 0xC000_0080);
        assert!(con::msr_is_write(p0));
        assert!(!con::msr_is_write(0xC000_0080));
        // CPUID: p0 = (subleaf << 32) | leaf.
        let p0 = 0x8000_0001 | (1 << 32);
        assert_eq!(con::cpuid_leaf(p0), 0x8000_0001);
        assert_eq!(con::cpuid_subleaf(p0), 1);
        assert_eq!(con::cpuid_subleaf(7), 0);
    }

    /// UART line discipline — newline flush, CR drop, full-buffer
    /// flush, sanitization.
    #[test]
    fn w4_uart_line_discipline() {
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut u = con::Uart::new();
        assert_eq!(u.feed(b'A'), None);
        assert_eq!(u.feed(b'B'), None);
        assert_eq!(u.feed(b'\r'), None); // CR dropped
        let n = u.feed(b'\n').expect("newline flushes");
        assert_eq!(u.line(n), "AB\n");
        u.clear();
        assert_eq!(u.pending(), 0);
        // Non-ascii sanitizes, pending drains without newline.
        assert_eq!(u.feed(0xFF), None);
        assert_eq!(u.pending(), 1);
        assert_eq!(u.line(u.pending()), "?");
        u.clear();
        // Entry-state consts — the flat-32 VMCS authoring set.
        assert_eq!(con::CODE_AR_32, 0xC09B);
        assert_eq!(con::DATA_AR_32, 0xC093);
        assert_eq!(con::SEG_UNUSABLE_AR, 0x1_0000);
        assert_eq!(con::TSS_SEL, 0x08);
        assert_eq!(con::TR_AR_ENTRY, 0x008B);
        assert_eq!(con::TSS_GPA, 0x9800);
        assert_eq!(con::TSS_LIMIT, 0x67);
    }

    /// Source shapes — the init-side staging machinery, the vmm spec's
    /// contract values, the consumer leg's insertion point and its
    /// non-carrier silence.
    #[test]
    fn w4_source_shapes() {
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "enum PayloadStage",
            "PayloadStage::Absent",
            "PayloadStage::Failed",
            "PayloadStage::Staged",
            "PayloadSkip::BzSetupSects",
            "window_slot: 200",
            "info_vaddr: 0x6000_0000_0000",
            "hdr_vaddr: 0x6000_0000_1000",
            "child_base: 512", // Re-aim (w13-guest-oom)
            "untyped_grants",
        ] {
            assert!(loader.contains(needle), "loader.rs lost {needle}");
        }
        // The PM spec stays payload-free — delegation spawns carry no
        // archive.
        let pm = read_anchor(PM_DELEG_RS);
        assert!(pm.contains("payload: None"));
        assert!(pm.contains("untyped_grants: None"));
        // The vmm spec is the only Some(archive) call site.
        let main = read_anchor(INIT_MAIN);
        assert!(main.contains("Some(&archive)"));

        // The leg's insertion — after the §8c window revoke, before
        // the pt_leg (8e). `linux_leg::run` appears exactly once.
        let vmm = read_anchor(VMM_MAIN);
        let run_idx = vmm.find("linux_leg::run(").expect("consumer call");
        assert_eq!(vmm.matches("linux_leg::run(").count(), 1);
        let before = &vmm[..run_idx];
        let revoke_idx = before
            .rfind("cnode_revoke(")
            .expect("window revoke precedes consumer");
        assert!(revoke_idx < run_idx);
        let after = &vmm[run_idx..];
        assert!(
            after.contains("pt_leg::run("),
            "pt_leg lost after consumer leg"
        );
        assert!(vmm.contains("mod linux_leg;"));

        // The leg honors the contract — probe, parse, plan, stage,
        // author, run, teardown.
        let leg = read_anchor(VMM_LEG);
        for needle in [
            "parse_info_page",
            "BzImage::parse_prefix",
            "plan_layout",
            "zero_runs",
            "gmem_map_range",
            "zeropage::build",
            "acpi::emit_all",
            "VCPU_REG_RIP",
            "VCPU_REG_RSI",
            "vcpu_run(vcpu_cptr",
            "VCPU_RUN_EXIT_IO",
            "VCPU_RUN_EXIT_CPUID",
            "VCPU_RUN_EXIT_MSR",
            "unsupported_msr",
            "cnode_revoke(info.window_slot)",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The contract probe is silent on absence — non-carrier
        // profiles emit nothing.
        let probe_idx = leg.find("parse_info_page").unwrap();
        let run_head = leg.find("pub fn run").unwrap();
        assert!(run_head < probe_idx);
        let consumer = read_anchor(CONSUMER_RS);
        for needle in [
            "PAYLOAD_WINDOW_SLOT: u64 = 200",
            "PAYLOAD_GRANT_BASE: u64 = 512", // Re-aim (w13-guest-oom)
            "PAYLOAD_GRANT_COUNT: u64 = 72", // Re-aim (w13-guest-oom)
            "SERIAL_PORT: u16 = 0x3F8",
            "MAX_CONSUMER_EXITS",
            "ZERO_WIN_COUNT",
        ] {
            assert!(consumer.contains(needle), "consumer.rs lost {needle}");
        }
    }

    /// Lane bookkeeping — lib.rs END decl + sorted MODS/ROWS admits,
    /// TRACK-U END row + census, doc + sidecar structure, and the
    /// re-derived census cells (kernel/src unchanged — this lane
    /// touches init/vmm_smoke, not kernel/src bytes).
    #[test]
    fn w4_lane_grammar() {
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_w4_bzimage_consumer\","));
        assert!(lib.contains("\"| w4-bzimage-consumer |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_w4_bzimage_consumer;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_w4_bzimage_consumer;"));
        assert!(successor_admits("| w4-bzimage-consumer |"));

        // TRACK-U END row + census (+1 this lane).
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|l| l.starts_with("| ")).count();
        assert!(
            rows >= 
            714, /* Re-aim (w22-second-boot-bound): +1 lane END row -- re-derived at lane tip */ /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): +2 exp-revoke chain END rows +1 corr END row */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-iommu-multi-device): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (corr-w4-bzimage-consumer): +26 merged-chain END rows +1 corr END row */ /* Re-aim (w4-bzimage-consumer): +1 lane END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_w4_bzimage_consumer::w4_lane_grammar): == 714 -> >= 714 -- rows-through-lane; later END rows appended  */);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| w4-bzimage-consumer |"))
            .expect("own ledger row");
        for needle in [
            "feat/w4-bzimage-consumer",
            "r_w4_bzimage_consumer",
            "w4-bzimage-consumer.cmd.txt",
            "wave1/integration",
        ] {
            assert!(row.contains(needle), "ledger row lost {needle}");
        }
        assert_eq!(
            ledger
                .lines()
                .filter(|l| l.starts_with("| w4-bzimage-consumer |"))
                .count(),
            1
        );

        // Lane doc + sidecar.
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "bzImage",
            "initramfs",
            "payload window",
            "gmem",
            "serial",
            "bounds",
            "KI-2",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: feat/w4-bzimage-consumer",
            "GATES:",
            "test result: ok.",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }

        // Census cells honestly re-derived on THIS branch — kernel/src
        // byte count unchanged (the lane's ring-0 bytes already rode
        // the prior recount; init/vmm_smoke carry the delta).
        let root = crate::source_pins::repo_root();
        let mut loc = 0usize;
        let mut stack = vec![root.join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for ent in std::fs::read_dir(&dir).expect("kernel/src walk") {
                let path = ent.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    loc += std::fs::read(&path)
                        .expect("source read")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count();
                }
            }
        }
        // Re-aim (w4-bzimage-consumer): the consumer's permanent
        // kernel surface (vmxrun PDPTR author, translate_gpa,
        // vmread/vmwrite_field, VPID, door work in vm.rs/space.rs)
        // nets +193 lines over the earlier calibrated head.
        assert_eq!(
            loc,
            163_741, /* Re-aim (w22-second-boot-bound): kernel/src LoC re-derived at lane tip */ /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-w9-native-halt-console): fused-tip recount */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (corr-w4-bzimage-consumer): live recount at merged head + corr legs */
            /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */
            "kernel/src LoC census drifted"
        );
        // The init-file cells the lane moved (loader/main/pm_delegation
        // staging edits).
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            5_003 /* Re-aim (w22-second-boot-bound): loader recount at lane tip (+9 window-base block) */ /* Re-aim (sweep-w16-census): loader recount -> 4_949 at sweep tip */ /* Re-aim (merge-corr-w13-virtio-rng union): live recount of merged loader.rs = 4_874 */ /* Re-aim (w13-virtio-rng): +5 loader -- rng staged-slot provenance comment */ /* Re-aim (rev-w13-uart16550-rx fuse): live recount at fused tip — uart16550+self-ipi union 4,860 (theirs' 4_751 cell ran 100 behind live 4,851; re-derived) */ /* Re-aim (sweep-w13): loader.rs 4,745 -> 4,751 — w10-guest-tick pic domain specs +6 */ /* Re-aim (merge-sweep-w12): +8 loader — w12 virtio-net staged-slot provenance at fused tip */ /* Re-aim (merge-corr-w11-virtio-blk): +3 loader — vblk staged-slot provenance */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 loader — hpet/ioapic/insn staged slots */ /* Re-aim (w9-native-halt-console): 4,725 -> 4,731 (+6 — stage_span limit 3954 + provenance comments) */ /* Re-aim (corr-w4-bzimage-consumer): +4 — F-W4BZ-REV-2 setup_sects 0->4 normalization */
        );
        assert_eq!(crate::expected_count("init/src/main.rs"), 466);
        assert_eq!(
            crate::expected_count("init/src/pm_delegation.rs"),
            784 /* Re-aim (sweep-w16-census): pm_delegation recount -> 784 at sweep tip */
        );
    }
}

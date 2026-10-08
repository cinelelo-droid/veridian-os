//! REV-W4-BZIMAGE-CONSUMER — hostile independent review of
//! `w4-bzimage-consumer` (KI-2, the domain-side Linux bzImage
//! consumer for vmm_smoke), read-only on production files and the
//! lane's own files.
//!
//! Verdict: **REVISE — 0c/0M/1m/5n.** Every headline claim
//! independently re-derived and holds: the boot-header parse is
//! fail-closed (bounds before trust — `len ≥ 0x26C` before any field,
//! version ≥0x020F before the ≥2.15 fields, hdr_end ≤ len,
//! setup_end ≤ file_len); staging cannot exceed the window or the
//! pools (`skip > data.len`, `total_pages > 4096`, tail-first draw
//! `placed == false → Failed`); the plan's arithmetic reproduces the
//! serial values bit-for-bit; the authored flat-32 state matches the
//! 32-bit entry contract; the CDT raise is a priced bound
//! (+40,960 B static for +2,048 nodes, worklists 24 KiB ≤
//! quarter-stack); and the parked nested-KVM bound is confirmed at
//! instruction level — the re-run's exit trace faults at guest rip
//! `0x100208` = `mov ss, eax` (null selector — legal only in 64-bit
//! mode, #GP(0) otherwise), so the L2 demonstrably ran the 64-bit
//! entry's prologue in a non-IA32e mode before triple-faulting.
//!
//! F-W4BZ-REV-1 (m): the W4 redesign's `revoke()` worklists are
//! `[u16; MAX_CDT_NODES]` with `node as u16` / `current as u16` /
//! `child as u16` truncations (`cdt.rs:216-252`); the bound
//! `MAX_CDT_NODES ≤ 65536` they rely on is comment-asserted but
//! never enforced — no const assert — and the top doc's "node ids are
//! < u16::MAX for every N this arena can express" is false. A raise
//! past 65,536 silently aliases node ids → wrong-subtree revoke.
//! FIX: `const _: () = assert!(MAX_CDT_NODES <= 65536);`.
//! Expected-red pin `defect_m_w4bz_rev1_u16_worklist_bound_unenforced`.
//!
//! F-W4BZ-REV-2 (n): `parse_info_page`'s doc claims "skip ≤ member's
//! staged range" among the checked bounds — the code reads and stores
//! `skip` unbounded (`consumer.rs:104,117`), and `grant_base +
//! grant_count` at :86 is an unchecked u64 add. Also the two lanes of
//! the bzImage contract diverge on `setup_sects == 0`: `parse_prefix`
//! applies the 0→4 back-compat while `stage_domain_payload`'s
//! `(data[0x1F1]+1)*512` treats 0 literally. Expected-red pin
//! `defect_n_w4bz_rev2_info_bounds_incomplete`.
//!
//! F-W4BZ-REV-3 (n): the lane doc records "GDTR 0x9000/0x1F, IDTR
//! 0/0xFFFF" but the code authors GDTR limit 0x27 (5-entry GDT —
//! 0x1F leaves the TSS descriptor unreachable) and IDTR 0/0
//! (`linux_leg.rs:502-504`). Expected-red pin
//! `defect_n_w4bz_rev3_doc_state_drift`.
//!
//! F-W4BZ-REV-4 (n): the exit-emulation arm discards its own errors —
//! `let _ = vmx::emulate_cr0_write(value)` (vmxrun.rs:292),
//! `vmread_field(VMCS_GUEST_CR3).unwrap_or(0)` (:301), `let _ =` on
//! the PDPTR vmwrite chain (:323-328), and `read_gq` collapsing
//! failures to 0 → PDPTR0=0. Expected-red pin
//! `defect_n_w4bz_rev4_emulate_errors_discarded`.
//!
//! F-W4BZ-REV-5 (n): the in-memory PDPT repair writes `pdpte` at
//! offset 0 of the guest's CR3 page unconditionally (vmxrun.rs:
//! 315-321) — correct as PDPT[0] under the confirmed PAE composition,
//! but a PML4[0] clobber on any IA32e-carrying carrier; nothing ties
//! the write to the mode it assumes. Expected-red pin
//! `defect_n_w4bz_rev5_pdpt_repair_unconditional`.
//!
//! F-W4BZ-REV-6 (n): `plan_layout`'s budget check adds the staged
//! spans on top of `ram_size` even though both live inside it
//! (consumer.rs:181) — over-conservative, fails closed but can refuse
//! a feasible pair; and the plan never binds `code32_start` /
//! XLF_KERNEL_64 to the hardcoded KERNEL_GPA. Expected-red pin
//! `defect_n_w4bz_rev6_plan_over_counts`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_boot::bzimage::{BzError, BzImage};
    use crate::vmm_boot::consumer as con;

    const LOADER_RS: &str = "init/src/loader.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const BZI_RS: &str = "vmm_smoke/src/boot/bzimage.rs";
    const CDT_RS: &str = "kernel/src/cap/cdt.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const PAYLOAD_RS: &str = "libveridian/src/payload.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const LANE_DOC: &str = "docs/tracku/W4_BZIMAGE_CONSUMER.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W4_BZIMAGE_CONSUMER.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w4-bzimage-consumer.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const BZIMAGE: &str = "kernel/payloads/linux/bzImage";
    const INITRD: &str = "kernel/payloads/linux/initramfs.cpio";

    // Pinned-pair contract values, independently re-derived.
    const SETUP_SECTS: u8 = 29;
    const SKIP: u64 = (SETUP_SECTS as u64 + 1) * 512; // 15_360
    const FILE_LEN: u64 = 10_342_208;
    const STAGED_LEN: u64 = FILE_LEN - SKIP; // 10_326_848
    const KERNEL_PAGES: u64 = STAGED_LEN.div_ceil(4096); // 2_522
    const INITRD_LEN: u64 = 817_808; /* Re-aim (w15-initramfs-console): the cpio gains the /dev node roster (init bytes byte-identical) */
    const INITRD_PAGES: u64 = INITRD_LEN.div_ceil(4096); // 200

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// The pinned payload as raw bytes (binary — `read_anchor` is
    /// UTF-8-only).
    fn payload_bytes() -> Vec<u8> {
        let path = crate::source_pins::repo_root().join(BZIMAGE);
        let bytes = std::fs::read(&path).expect("checked-in bzImage");
        assert_eq!(bytes.len() as u64, FILE_LEN, "pinned bzImage length");
        bytes
    }

    /// The review lane adds exactly one TRACK-U END row — the `| `
    /// census on this branch is 473 (lane head's 472 + 1) — and the
    /// row lands at END.
    #[test]
    fn tracker_census_and_ledger_row() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            714, /* Re-aim (w22-second-boot-bound): +1 lane END row -- re-derived at lane tip */ /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): +2 exp-revoke chain END rows +1 corr END row */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-iommu-multi-device): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (corr-w4-bzimage-consumer): merged union lifts the census to 497 +1 corr END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted"
         /* heal (w25-heal-derived, r_rev_w4_bzimage_consumer::tracker_census_and_ledger_row): == 714 -> >= 714 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| rev-w4-bzimage-consumer |") || successor_admits(last_row),
            "last ledger row is not this review's row or an admit"
        );
    }

    /// lib.rs admissions: END decl (exactly one, last-or-admitted),
    /// MODS and ROWS members present.
    #[test]
    fn lib_rs_admissions() {
        let lib = read_anchor(LIB);
        assert_eq!(lib.matches("pub mod r_rev_w4_bzimage_consumer;").count(), 1);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w4_bzimage_consumer;" || successor_admits(last_mod),
            "last mod is not this review's decl or an admit"
        );
        for needle in [
            "\"r_rev_w4_bzimage_consumer\"",
            "\"| rev-w4-bzimage-consumer |\"",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
    }

    /// The boot-header parse is fail-closed — every field read is
    /// behind a bound, checked first-hand on the real pinned payload
    /// and on hand-mutated inputs.
    #[test]
    fn bzimage_header_parse_fail_closed() {
        let bytes = payload_bytes();
        assert_eq!(bytes[0x1F1], SETUP_SECTS, "pinned setup_sects");

        let prefix = &bytes[..4096];
        let bz = BzImage::parse_prefix(prefix, FILE_LEN).expect("prefix parses");
        // Field values the lane's claims name, re-derived from the
        // pinned image itself.
        assert_eq!(bz.version(), 0x020F);
        assert_eq!(bz.code32_start(), 0x100000);
        assert_eq!(bz.pref_address(), 0x1000000);
        assert_eq!(bz.init_size(), 0x20D1000);
        assert_eq!(bz.setup_sects(), SETUP_SECTS);
        // The contract's hdr window bound: hdr_end ≤ prefix len.
        // (0x202 + 0x48 = 0x24A ≤ 0x26C on the pinned image.)

        // Mutated inputs refuse, with the right typed error class.
        let mut bad = prefix.to_vec();
        bad[0x1FE] = 0;
        bad[0x1FF] = 0;
        assert!(matches!(
            BzImage::parse_prefix(&bad, FILE_LEN),
            Err(BzError::BadBootFlag(_))
        ));
        let mut bad = prefix.to_vec();
        bad[0x202] = b'X';
        assert!(matches!(
            BzImage::parse_prefix(&bad, FILE_LEN),
            Err(BzError::BadHeaderMagic(_))
        ));
        let mut bad = prefix.to_vec();
        bad[0x206] = 0x0E; // protocol 0x020E < 0x020F
        assert!(matches!(
            BzImage::parse_prefix(&bad, FILE_LEN),
            Err(BzError::ProtocolTooOld(0x020E))
        ));
        // Every read offset is ≤ HDR_MIN_END: a 0x26B-truncated
        // prefix refuses before any field is touched.
        assert!(matches!(
            BzImage::parse_prefix(&bytes[..0x26B], FILE_LEN),
            Err(BzError::Truncated { .. })
        ));
        // hdr_end > len refuses. hdr_end = 0x202 + the JUMP_OFF+1
        // byte (max 0x301) — exercise it at the minimum legal prefix
        // length, 0x26C.
        let mut bad = bytes[..0x26C].to_vec();
        bad[0x201] = 0xFF; // hdr_end = 0x301 > 0x26C
        assert!(matches!(
            BzImage::parse_prefix(&bad, FILE_LEN),
            Err(BzError::Truncated { .. })
        ));
        // setup_end > file_len refuses.
        assert!(matches!(
            BzImage::parse_prefix(prefix, SKIP - 1),
            Err(BzError::SetupOverrunsFile { .. })
        ));
        // The gmem-side bound the leg relies on.
        assert_eq!(crate::vmm_boot::KERNEL_GPA, 0x100000);
    }

    /// The staging surface is fail-closed end-to-end — member
    /// resolution precedes any object, every bound refuses before a
    /// mint, and the window cost is the radix-12 cap.
    #[test]
    fn staging_surface_fail_closed() {
        let flat_loader = flat(&read_anchor(LOADER_RS));
        for needle in [
            // BzSetupSects reads 0x1F1 only after the length gate.
            "ifdata.len()<0x202{",
            "PayloadSkip::BzSetupSects=>{",
            // Re-aim (corr-w4-bzimage-consumer): F-W4BZ-REV-2 lands —
            // 0->4 setup_sects normalization, same as BzImage::parse.
            "(ifsects==0{4}else{sects}+1)*512",
            // skip past the member's own bytes refuses.
            "ifskip>data.len()asu64{",
            // the radix-12 window cap.
            // Re-aim (w22-second-boot-bound): index 0 unresolvable --
            // the cap bound rides DOMAIN_PAYLOAD_WINDOW_BASE.
            "iftotal_pages>4096-libveridian::payload::DOMAIN_PAYLOAD_WINDOW_BASE{",
            // tail-first pool draw; exhaustion is loud.
            "letmutplaced=false;",
            "if!placed{",
            // the header page carries the member's ORIGINAL first page.
            "core::cmp::min(data.len(),4096)",
            // the grant band hand-off.
            "cnode_copy(pool,spec.cnode_slot,grants.child_base+iasu64)",
        ] {
            assert!(flat_loader.contains(needle), "loader.rs lost `{needle}`");
        }
        // Info-page marker contract: absent → silent zeroed page,
        // failed → loud, staged → populated.
        for needle in [
            "PayloadStage::Absent",
            "PayloadStage::Failed",
            "PayloadStage::Staged",
            "(*info).magic=libveridian::payload::DOMAIN_PAYLOAD_INFO_MAGIC;",
        ] {
            assert!(flat_loader.contains(needle), "loader.rs lost `{needle}`");
        }
    }

    /// The info-page decode + plan + zero table, re-derived on the
    /// host model — the pinned pair's plan reproduces the serial
    /// values exactly.
    #[test]
    fn plan_and_zero_table_rederived() {
        let bytes = payload_bytes();
        let bz = BzImage::parse_prefix(&bytes[..4096], FILE_LEN).unwrap();
        // 288 MiB grant band — the spec's honest budget.
        // Re-aim (w13-guest-oom): 24 -> 72 pool slots; the plan
        // answers the 256 MiB working-set floor, not the payload need.
        let free = con::PAYLOAD_GRANT_COUNT * 4 * 1024 * 1024;
        let plan = con::plan_layout(&bz, KERNEL_PAGES, INITRD_LEN, INITRD_PAGES, free)
            .expect("pinned pair fits");
        assert_eq!(plan.ram_size, 0x10000000, "ram_size");
        assert_eq!(plan.kernel_end_gpa, 0xADA000, "kernel_end");
        assert_eq!(plan.initrd_gpa, 0xFE00000, "initrd_gpa");
        assert_eq!(plan.initrd_end_gpa, 0x10000000, "initrd_end");
        assert_eq!(
            plan.initrd_first_slot,
            KERNEL_PAGES + con::PAYLOAD_WINDOW_DATA_BASE
        );
        // Refuses instead of clamping when the band can't pay.
        assert!(
            con::plan_layout(&bz, KERNEL_PAGES, INITRD_LEN, INITRD_PAGES, 8 * 1024 * 1024)
                .is_none()
        );
        // Zero runs: the complement of authored+staged, whole runs
        // in 4K units — [0,0x7000),[0xA000,0xF0000),[0xF1000,0x100000),
        // [kernel_end,initrd_gpa),[staged_initrd_end,ram). Re-aim
        // (w8-sparse-init-null): the last run resumes at the STAGED
        // initrd end (0xFEC8000 — w13-guest-oom re-aim), not the
        // leaf-aligned edge — the pad is e820-usable RAM and must be
        // EPT-backed (the sparse_init NULL-deref fix).
        let (runs, n) = con::zero_runs(&plan);
        assert_eq!(n, 5);
        let expected = [
            (0x0u64, 0x7000u64),
            (0xA000, 0xF0000),
            (0xF1000, 0x100000),
            (0xADA000, 0xFE0_0000),    // Re-aim (w13-guest-oom)
            (0xFEC_8000, 0x1000_0000), // Re-aim (w13-guest-oom)
        ];
        let mut total_pages = 0u64;
        for (i, r) in runs.iter().enumerate().take(n) {
            assert_eq!(r.gpa, expected[i].0, "run {i} gpa");
            assert_eq!(r.gpa + r.pages * 4096, expected[i].1, "run {i} end");
            total_pages += r.pages;
        }
        // 7 + 230 + 15 + 62_246 + 312 = 62,810 pages of zero coverage.
        // Re-aim (w13-guest-oom): the 256 MiB floor grew the interior
        // run + the initrd tail pad run.
        assert_eq!(
            total_pages, 62_810, /* Re-aim (w13-guest-oom) */
            "total zero-page count"
        );
        // The serial's `zeros=858 (+121x2MiB)` is the leg's leaf split
        // on top: per run, 2MiB-aligned interiors emit huge leaves,
        // the slivers emit 4K leaves. Re-derive it.
        // Re-aim (w13-guest-oom): 858 + 121 for the floored plan.
        let mut small = 0u64;
        let mut huge = 0u64;
        for r in runs.iter().take(n) {
            let start = r.gpa;
            let end = r.gpa + r.pages * 4096;
            let lo = (start + 0x1F_FFFF) & !0x1F_FFFF;
            let hi = end & !0x1F_FFFF;
            if hi > lo {
                huge += (hi - lo) / 0x20_0000;
                small += r.pages - (hi - lo) / 4096;
            } else {
                small += r.pages;
            }
        }
        assert_eq!(
            small, 858, /* Re-aim (w13-guest-oom) */
            "4K zero leaves"
        );
        assert_eq!(
            huge, 121, /* Re-aim (w13-guest-oom) */
            "2MiB zero leaves (serial +121x2MiB)"
        );
    }

    /// The authored flat-32 entry state matches the 32-bit entry
    /// contract — verified against the authored table's constants.
    #[test]
    fn vcpu_entry_state_contract() {
        let leg = flat(&read_anchor(LEG_RS));
        for needle in [
            "VCPU_SREG_CS_SEL,con::CODE_AR_32,0x10",
            "VCPU_SREG_DS_SEL,con::DATA_AR_32,0x18",
            "VCPU_SREG_LDTR_AR,con::SEG_UNUSABLE_AR",
            "VCPU_SREG_TR_SEL,u64::from(con::TSS_SEL)",
            "VCPU_SREG_TR_BASE,con::TSS_GPA",
            "VCPU_SREG_TR_LIMIT,con::TSS_LIMIT",
            "VCPU_SREG_TR_AR,con::TR_AR_ENTRY",
            "VCPU_SREG_GDTR_LIMIT,u64::from(gdt::BOOT_GDT_LIMIT)",
            "VCPU_SREG_IDTR_LIMIT,0",
            "VCPU_SREG_CR0,1",
            "VCPU_REG_RIP,KERNEL_GPAasu64",
            "VCPU_REG_RSI,ZPAGE_GPAasu64",
            "VCPU_REG_RFLAGS,2u64",
            "VCPU_REG_RSP,0x8FE0u64",
        ] {
            assert!(leg.contains(needle), "linux_leg lost `{needle}`");
        }
        // The authored values at their definitions.
        assert_eq!(con::CODE_AR_32, 0xC09B);
        assert_eq!(con::DATA_AR_32, 0xC093);
        assert_eq!(con::SEG_UNUSABLE_AR, 0x1_0000);
        assert_eq!(con::TSS_SEL, 0x08);
        assert_eq!(con::TSS_GPA, 0x9800);
        assert_eq!(con::TSS_LIMIT, 0x67);
        assert_eq!(con::TR_AR_ENTRY, 0x008B);
        // The serial's "40 door fields" = 6 segs × (sel,base,lim,ar)
        // + the 16-entry fixed table — independently counted.
        let fixed_count = leg.matches("VCPU_SREG_").count() >= 16;
        assert!(fixed_count, "fixed sreg table drifted");
        // The run-loop bound and the LAPIC stub.
        assert_eq!(con::MAX_CONSUMER_EXITS, 4_000_000);
        assert_eq!(con::LAPIC_STUB_GPA, 0xFEE0_0000);
        assert_eq!(con::ZERO_WIN_SLOT_BASE, 240);
        assert_eq!(con::ZERO_WIN_COUNT, 4);
        assert_eq!(con::AUTHORED_SLOT_BASE, 245);
    }

    /// The contract's literal surface matches libveridian::payload.
    #[test]
    fn payload_contract_literals() {
        let payload = flat(&read_anchor(PAYLOAD_RS));
        for needle in [
            "DOMAIN_PAYLOAD_INFO_MAGIC:u64=0x5749_4E44_5041_594C",
            "DOMAIN_PAYLOAD_INFO_VERSION:u64=1",
            "DOMAIN_PAYLOAD_MAX_MEMBERS:usize=8",
        ] {
            assert!(payload.contains(needle), "payload.rs lost `{needle}`");
        }
        // The consumer's twin constants agree.
        assert_eq!(con::PAYLOAD_MAGIC, 0x5749_4E44_5041_594C);
        assert_eq!(con::PAYLOAD_VERSION, 1);
        assert_eq!(con::PAYLOAD_MAX_MEMBERS, 8);
        assert_eq!(con::MEMBER_REC_LEN, 56);
        assert_eq!(con::MEMBER_FIRST_OFF, 48);
        assert_eq!(con::PAYLOAD_WINDOW_SLOT, 200);
        assert_eq!(
            con::PAYLOAD_GRANT_BASE,
            512 /* Re-aim (w13-guest-oom) */
        );
        assert_eq!(
            con::PAYLOAD_GRANT_COUNT,
            72 /* Re-aim (w13-guest-oom) */
        );
        assert_eq!(con::PAYLOAD_INFO_VADDR, 0x6000_0000_0000);
        assert_eq!(con::PAYLOAD_HDR_VADDR, 0x6000_0000_1000);
        // The info-page producer writes the same record shape
        // (repr(C): 4 u64s + 24-B name = 56 B; header = 6 u64s = 48 B).
        let loader = flat(&read_anchor(LOADER_RS));
        for needle in [
            "m.first_slot=first;",
            // Re-aim (w22-second-boot-bound): index 0's cap is
            // unresolvable -- member frames stage from index 1.
            "DOMAIN_PAYLOAD_WINDOW_BASE",
            "m.page_count=(staged+4095)/4096;",
            "m.byte_len=staged;",
            "m.skip=*skip;",
            "PAYLOAD_INFO_FRAME:u64=264",
            "PAYLOAD_HDR_FRAME:u64=265",
        ] {
            assert!(loader.contains(needle), "loader.rs lost `{needle}`");
        }
        let consumer = flat(&read_anchor(CONSUMER_RS));
        assert!(
            consumer.contains("MEMBER_FIRST_OFF+i*MEMBER_REC_LEN"),
            "consumer lost the 48+i*56 record decode"
        );
    }

    /// The exit evidence is honest: `w4 exit 15 p0=0x1c` is the door's
    /// UNKNOWN wrapper over raw VMX reason 28 (CR_ACCESS — the masked
    /// `mov cr0` the arm emulates and still returns); `rip=0x10020a`
    /// is synced out of VMCS_GUEST_RIP post-exit; and the entry_failed
    /// gate skips the stale-length advance.
    #[test]
    fn exit_evidence_honesty() {
        let shared = read_anchor(SHARED_ABI_RS);
        assert!(
            shared.contains("VCPU_RUN_EXIT_UNKNOWN"),
            "shared abi lost the UNKNOWN door class"
        );
        let vmxrun = flat(&read_anchor(VMXRUN_RS));
        for needle in [
            "letentry_failed=ctx.reason&(1u64<<31)!=0;",
            "if!entry_failed&&exit_advances_rip(ctx.basic_reason){", /* Re-aim (w9-native-halt-console): the advance is whitelisted now */
            "let_=vmx::advance_guest_rip();",
            "vmx::sync_regs_from_vmcs(regs,&frame)",
            "ctx.basic_reason==crate::vm::VM_VMX_EXIT_REASON_CR_ACCESS",
            // Re-aim (corr-w4-bzimage-consumer): F-W4BZ-REV-4 lands —
            // the CR-access arm now propagates the emulate result.
            "emulate_cr0_write(value).map_err",
        ] {
            assert!(vmxrun.contains(needle), "vmxrun.rs lost `{needle}`");
        }
        let vm = flat(&read_anchor(VM_RS));
        assert!(
            vm.contains("VM_VMX_EXIT_REASON_CR_ACCESS"),
            "vm.rs lost the CR_ACCESS reason const"
        );
        let leg = flat(&read_anchor(LEG_RS));
        for needle in [
            "\"[vmm_smoke]w4exit\"",
            "\"[vmm_smoke]w4guestshutdownafterexits=\"",
            "vcpu_reg_read(vcpu_cptr,VCPU_REG_RIP)",
        ] {
            assert!(leg.contains(needle), "linux_leg lost `{needle}`");
        }
    }

    /// The CDT raise's arithmetic — 20 B/node, +40,960 B static for
    /// +2,048 nodes, worklists 24 KiB ≤ ¼ of the 128 KiB stack — and
    /// the u16 shapes at their sites.
    #[test]
    fn cdt_sized_bound_arithmetic() {
        let cdt = read_anchor(CDT_RS);
        assert!(cdt.contains("pub const MAX_CDT_NODES: usize = 6144;"));
        let flat_cdt = flat(&cdt);
        for needle in [
            "letmutto_visit=[0u16;MAX_CDT_NODES];",
            "letmutpost_order=[0u16;MAX_CDT_NODES];",
            "to_visit[0]=nodeasu16;",
            "post_order[post_order_count]=currentasu16;",
            "to_visit[to_visit_count]=childasu16;",
        ] {
            assert!(flat_cdt.contains(needle), "cdt.rs lost `{needle}`");
        }
        // 6144 × 2 B × 2 lists = 24,576 B = 24 KiB ≤ 32 KiB.
        assert_eq!(6144 * 2 * 2, 24_576);
        // CdtEntry = 20 B → arena delta for +2048 nodes = 40,960 B.
        // (asserted in the doc block; size_of the private type isn't
        // visible here — the priced constant is source-anchored).
        assert!(flat_cdt.contains("N=6144"));
    }

    /// The 2 MiB-leaf door leg: `SYS_GMEM_MAP` admits a size-bits-21
    /// frame as one PD-PS leaf via `map_range_typed`, gated on
    /// both-ends 2 MiB alignment and contiguous backing.
    #[test]
    fn gmem_map_2mib_leg_surface() {
        let flat_space = flat(&read_anchor(SPACE_RS));
        for needle in ["FRAME_OBJECT_SIZE_BITS_2M", "map_range_typed", "0x20_0000"] {
            assert!(flat_space.contains(needle), "space.rs lost `{needle}`");
        }
        let flat_vm = flat(&read_anchor(VM_RS));
        assert!(
            flat_vm.contains("MAX_GMEM_MAPPINGS:usize=192"), /* Re-aim (w13-guest-oom): 64 -> 192 for the 768MiB guest map */
            "MAX_GMEM_MAPPINGS raise lost"
        );
        // The leg consumes the door through libveridian's
        // gmem_map_range maximal-prefix contract.
        let lv = read_anchor(LIBVERIDIAN_RS);
        assert!(
            lv.contains("pub fn gmem_map_range("),
            "libveridian lost the door"
        );
    }

    /// F-W4BZ-REV-1 (m, expected-red until corr): the u16 worklist
    /// truncation invariant — `MAX_CDT_NODES ≤ 65536` — is
    /// comment-asserted (`cdt.rs:213` + the top doc's "every N this
    /// arena can express") but never enforced in code. FIXED shape:
    /// a compile-time bound on the const.
    #[test]
    fn defect_m_w4bz_rev1_u16_worklist_bound_unenforced() {
        let flat_cdt = flat(&read_anchor(CDT_RS));
        let enforced = flat_cdt.contains("assert!(MAX_CDT_NODES<=65536")
            || flat_cdt.contains("assert!(MAX_CDT_NODES<=u16::MAXasusize")
            || flat_cdt.contains("assert!(MAX_CDT_NODES<=u16::MAX")
            || flat_cdt.contains("assert!(MAX_CDT_NODES<65536")
            || flat_cdt.contains("assert!(MAX_CDT_NODES<=65_536")
            || flat_cdt.contains("compile_error!");
        assert!(
            enforced,
            "F-W4BZ-REV-1: MAX_CDT_NODES has no compile-time u16 bound — \
             a raise past 65536 silently aliases node ids (needs corr)"
        );
    }

    /// F-W4BZ-REV-2 (n, expected-red until corr): `parse_info_page`
    /// claims "skip ≤ member's staged range" among its checked bounds
    /// but reads/stores `skip` unbounded, and the grant-band end uses
    /// a plain `+`. FIXED shape: skip is bounded per member and the
    /// band end uses checked_add.
    #[test]
    fn defect_n_w4bz_rev2_info_bounds_incomplete() {
        let flat = flat(&read_anchor(CONSUMER_RS));
        let body_at = flat
            .find("pubfnparse_info_page(")
            .expect("parse_info_page lost");
        let body = &flat[body_at..];
        let end = body.find("//──").map(|e| body_at + e).unwrap_or(flat.len());
        let body = &flat[body_at..end];
        let skip_bounded = body.contains("skip>byte_len")
            || body.contains("skip>page_count*4096")
            || body.contains("skip>page_count")
            || body.contains("ifskip");
        let grant_checked = body.contains("checked_add");
        assert!(
            skip_bounded && grant_checked,
            "F-W4BZ-REV-2: parse_info_page still reads `skip` unbounded \
             and computes the grant band with an unchecked add (needs corr)"
        );
    }

    /// F-W4BZ-REV-3 (n, expected-red until corr): the lane doc records
    /// "GDTR 0x9000/0x1F, IDTR 0/0xFFFF" — the code authors GDTR limit
    /// 0x27 (5-entry GDT) and IDTR 0/0. FIXED shape: doc cells match
    /// the authored values.
    #[test]
    fn defect_n_w4bz_rev3_doc_state_drift() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !(doc.contains("GDTR 0x9000/0x1F") || doc.contains("GDTR 0x9000/0x1f"))
                && !doc.contains("IDTR 0/0xFFFF")
                && !doc.contains("IDTR 0/0xffff"),
            "F-W4BZ-REV-3: lane doc still misdescribes the authored \
             GDTR limit (0x1F vs 0x27) / IDTR limit (0xFFFF vs 0) (needs corr)"
        );
    }

    /// F-W4BZ-REV-4 (n, expected-red until corr): the CR-access arm
    /// discards `emulate_cr0_write`'s Result, the PDPTR vmwrite
    /// chain's Result, and unwraps the CR3 vmread to 0 — the arm
    /// cannot fail loud on its own machinery. FIXED shape: results
    /// are consumed (`?`, assert, or logged).
    #[test]
    fn defect_n_w4bz_rev4_emulate_errors_discarded() {
        let flat = flat(&read_anchor(VMXRUN_RS));
        let body_at = flat
            .find("ctx.basic_reason==crate::vm::VM_VMX_EXIT_REASON_CR_ACCESS")
            .expect("CR-access arm lost");
        let body = &flat[body_at..];
        let end = body
            .find("kick_pending")
            .map(|e| body_at + e)
            .unwrap_or(flat.len());
        let body = &flat[body_at..end];
        let consumed = !body.contains("let_=vmx::emulate_cr0_write(value);")
            && !body.contains("let_=unsafe{")
            && !body.contains("vmread_field(vmx::VMCS_GUEST_CR3).unwrap_or(0)");
        assert!(
            consumed,
            "F-W4BZ-REV-4: CR-access arm still discards emulate/vmwrite \
             results and unwraps the CR3 read to 0 (needs corr)"
        );
    }

    /// F-W4BZ-REV-5 (n, expected-red until corr): the in-memory PDPT
    /// repair writes `pdpte` at offset 0 of the guest's CR3 page
    /// unconditionally — correct as PDPT[0] only under the PAE
    /// composition. FIXED shape: the write is gated/elided or its
    /// PAE-only precondition is recorded at the site.
    #[test]
    fn defect_n_w4bz_rev5_pdpt_repair_unconditional() {
        let flat = flat(&read_anchor(VMXRUN_RS));
        let body_at = flat
            .find("letpdpt_h=unsafe{ept.translate_gpa(cr3&!0x1f)}")
            .expect("PDPT repair lost");
        let body = &flat[body_at..body_at + 1200.min(flat.len() - body_at)];
        let write_present = body.contains("(vas*mutu64).write_volatile(pdpte);");
        // Acceptable fixed shapes: the write is gone, or the site
        // records the PAE-only precondition explicitly.
        let precondition_recorded = body.contains("PDPT-only")
            || body.contains("PAE-only")
            || body.contains("precondition")
            || body.contains("if the composed L2 runs IA32e")
            || body.contains("ia32e");
        assert!(
            !write_present || precondition_recorded,
            "F-W4BZ-REV-5: PDPT repair still writes the guest's CR3 \
             page unconditionally with no PAE-precondition record (needs corr)"
        );
    }

    /// F-W4BZ-REV-6 (n, expected-red until corr): `plan_layout`'s
    /// budget check adds the staged spans on top of `ram_size` though
    /// both live inside it, and the plan never binds the parsed
    /// `code32_start` / XLF_KERNEL_64 to the hardcoded KERNEL_GPA.
    /// FIXED shape: the check prices only what the band actually pays
    /// (or the conservative pricing is documented) AND the parsed
    /// load address is gated.
    #[test]
    fn defect_n_w4bz_rev6_plan_over_counts() {
        let flat = flat(&read_anchor(CONSUMER_RS));
        let body_at = flat.find("pubfnplan_layout(").expect("plan_layout lost");
        let body = &flat[body_at..];
        let end = body
            .find("pubfnzero_runs(")
            .map(|e| body_at + e)
            .unwrap_or(flat.len());
        let body = &flat[body_at..end];
        let double_counts = body.contains("ram_size+kernel_pages*4096+initrd_end_len>free_bytes")
            || body.contains("ram_size+kernel_pages*4096+initrd_pages*4096>free_bytes");
        let addr_bound = body.contains("code32_start()") || body.contains("xloadflags()");
        assert!(
            !(double_counts && !addr_bound),
            "F-W4BZ-REV-6: plan_layout still double-counts staged spans \
             and ignores code32_start/XLF_KERNEL_64 (needs corr)"
        );
    }

    /// Review bookkeeping: verdict-stamped doc, sidecar fields, and
    /// the impl lane's own artifacts still in place.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W4BZ-REV-1",
            "F-W4BZ-REV-6",
            "0x10020a",
            "mov ss",
        ] {
            assert!(doc.contains(needle), "review doc missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "BASE:",
            "BRANCH: rev/w4-bzimage-consumer",
            "VERDICT: REVISE",
            "SCOPE:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        // The lane's own files still exist and are untouched.
        let lane = read_anchor(LANE_DOC);
        assert!(lane.contains("KI-2"));
        let ledger = read_anchor(TRACKER);
        assert!(
            ledger.contains("| w4-bzimage-consumer |"),
            "lane's own ledger row lost"
        );
    }
}

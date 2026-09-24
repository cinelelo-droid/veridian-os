//! Lane `audit/iommu-1` (audit-iommu-1): the twenty-first external
//! adversarial audit cycle — the IOMMU/DMAR boundary, never dedicated-
//! audited: `kernel/src/iommu/` whole (the manager + door-adjacent
//! arms in `mod.rs`, the VT-d SLPT walks + context/IRTE programming +
//! QI + fault drain in `intel_vtd.rs`, the AMD-Vi blocked-DTE twin in
//! `amd_vi.rs`, the encoders, caps/IR/invscope, domain/fault/scope/
//! tables/bounds/selftest), plus the parse surfaces `acpi/dmar.rs` +
//! `acpi/ivrs.rs`, the authority kernel `platform/broker/authority.rs`,
//! the claim-side `cap/space.rs` DMA arms, the hardware-ledger door
//! arms in `syscall/mod.rs`, `virtio/handoff.rs`'s armed/disarm/window
//! records, `device_tree.rs`'s IommuIrState, `platform/interrupt.rs`'s
//! PciBdf, `mm/vmm.rs`'s map_page_no_flush, `platform/wiring.rs`'s RMRR
//! wiring, and `virtio/boot_selftest.rs`'s PHASE4 arm. Conventions
//! replicated verbatim. The pins are the structural cells the report's
//! `findings-filed` verdict stands on. Audit lanes fix nothing outside
//! their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-IOMMU-1.md`,
//!     names the audited tree `bb834424`, covers all eight commissioned
//!     surfaces with verdicts, and carries every required section;
//!   * all sixteen F-IOMMU-1-N entries carry the entry fields and
//!     `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-IOMMU-1-1's mid-range `?` propagation with the
//!     `!recorded` unwind asymmetric to the error arm (and itself
//!     `let _ =`), F-IOMMU-1-2's hardcoded `encode_invalidate_iommu_pages(0)`
//!     against the encoder's `domain_id` param, F-IOMMU-1-3's
//!     bookkeeping-only `dma_domain_map` (no `SMOKE_MANAGER`/`map_iova`
//!     reach), F-IOMMU-1-4's unconditional leaf write + first-match
//!     unmap, F-IOMMU-1-5's in-loop `PreparedTablePage` push abandoning
//!     the buddy tail, F-IOMMU-1-6's `cap_nfr` `as u8` wrap,
//!     F-IOMMU-1-7's allocating walk on unmap, F-IOMMU-1-8's
//!     IRTE-before-attach ordering + the bare boot-selftest caller,
//!     F-IOMMU-1-9's two-hold `queue_armed` read, F-IOMMU-1-10's dead
//!     `hardware_programmed`, F-IOMMU-1-11's `debug_assert!` QI bound,
//!     F-IOMMU-1-12's fixed 4-byte IVHD stride, F-IOMMU-1-13's
//!     authority gate on unmap, F-IOMMU-1-14's DRHD-vs-RMRR flag
//!     asymmetry + unchecked `register_base`, F-IOMMU-1-15's
//!     `map_page_no_flush` register windows, F-IOMMU-1-16's unbounded
//!     `irte_index` volatile write;
//!   * post-state assertions: per-file LoC, the unsafe census (41
//!     strict sites: intel_vtd 22, amd_vi 17, mod 2), the bounds
//!     constants, the conformant anchors (scope rank lattice,
//!     repoint lattice, `did_supported`-before-CE-write, hi-then-lo
//!     ordering, `note_sid` before writes, `armed_notify_for_bdf`
//!     single-hold, `attach_verdict`, `drain_order`/`fsts_ack_mask`,
//!     `authorize` containment, fence-before-flush, detach ordering);
//!   * the `| audit-iommu-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-IOMMU-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-iommu-1.cmd.txt";
    const README_MD: &str = "docs/audits/README.md";
    const MODRS: &str = "kernel/src/iommu/mod.rs";
    const INTEL_VTD: &str = "kernel/src/iommu/intel_vtd.rs";
    const AMD_VI: &str = "kernel/src/iommu/amd_vi.rs";
    const INTEL_ENC: &str = "kernel/src/iommu/intel_encoding.rs";
    const AMD_ENC: &str = "kernel/src/iommu/amd_encoding.rs";
    const INTEL_CAPS: &str = "kernel/src/iommu/intel_caps.rs";
    const INTEL_IR: &str = "kernel/src/iommu/intel_ir.rs";
    const INVSCOPE: &str = "kernel/src/iommu/intel_invscope.rs";
    const DOMAIN: &str = "kernel/src/iommu/domain.rs";
    const FAULT: &str = "kernel/src/iommu/fault.rs";
    const SCOPE: &str = "kernel/src/iommu/scope.rs";
    const TABLES: &str = "kernel/src/iommu/tables.rs";
    const BOUNDS: &str = "kernel/src/iommu/bounds.rs";
    const SELFTEST: &str = "kernel/src/iommu/selftest.rs";
    const DMAR: &str = "kernel/src/acpi/dmar.rs";
    const IVRS: &str = "kernel/src/acpi/ivrs.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const HANDOFF: &str = "kernel/src/virtio/handoff.rs";
    const BOOT_SELFTEST: &str = "kernel/src/virtio/boot_selftest.rs";
    const AUTHORITY: &str = "kernel/src/platform/broker/authority.rs";
    const DEVTREE: &str = "kernel/src/platform/device_tree.rs";
    const ABI: &str = "kernel/src/syscall/abi.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// Count occurrences of a needle in a source string.
    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// Slice a function body by signature needle -> the next `fn `.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = tail[1..]
            .find("\n    fn ")
            .map(|i| 1 + i)
            .unwrap_or(tail.len());
        &tail[..end]
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        assert!(report.contains("AUDIT-REPORT-IOMMU-1"));
        assert!(report.contains("bb834424"));
        assert!(report.contains("findings-filed"));
        // One verdict row: the tally is present exactly once.
        assert!(report.contains("0c/1M/7m/8n"));
        // Eight commissioned surfaces in §A.
        for marker in [
            "DMAR/IVRS parse",
            "SLPT walks",
            "attach+detach",
            "Invalidation/IOTLB",
            "DMA authority",
            "Fault drain",
            "Table allocation",
            "unsafe census",
        ] {
            assert!(
                report.contains(marker),
                "missing surface row: {}",
                marker
            );
        }
        // Mandated sections.
        for section in [
            "## A. Surfaces table",
            "## B. Surface dispositions",
            "## Findings",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict command summary",
        ] {
            assert!(report.contains(section), "missing section {}", section);
        }
    }

    /// Every F-IOMMU-1-N id appears with its severity tag and the
    /// audit lane's "does not fix" discipline marker; every A-IOMMU-1-N
    /// note id lands.
    #[test]
    fn finding_field_blocks_and_ids() {
        let report = read_anchor(REPORT_MD);
        for n in 1..=16 {
            let id = format!("F-IOMMU-1-{}", n);
            assert!(report.contains(&id), "missing finding {}", id);
        }
        assert!(report.contains("F-IOMMU-1-1 (major)"));
        for n in 2..=8 {
            let tag = format!("F-IOMMU-1-{} (minor)", n);
            assert!(report.contains(&tag), "missing minor tag {}", tag);
        }
        for n in 9..=16 {
            let tag = format!("F-IOMMU-1-{} (nit)", n);
            assert!(report.contains(&tag), "missing nit tag {}", tag);
        }
        for n in 1..=9 {
            let id = format!("A-IOMMU-1-{}", n);
            assert!(report.contains(&id), "missing note {}", id);
        }
        assert!(report.contains("Audit lane does not fix"));
    }

    /// Census pins — file LoC, the bounds constants, and the unsafe
    /// census the report's numbers stand on.
    #[test]
    fn census_counts_and_constants() {
        // File LoC census (the 14 in-scope files).
        for (path, loc) in [
            (AMD_ENC, 204usize),
            (AMD_VI, 494),
            (BOUNDS, 91),
            (DOMAIN, 116),
            (FAULT, 250),
            (INTEL_CAPS, 128),
            (INTEL_ENC, 1299),
            (INVSCOPE, 175),
            (INTEL_IR, 361),
            (INTEL_VTD, 1843),
            (MODRS, 2444),
            (SCOPE, 187),
            (SELFTEST, 230),
            (TABLES, 126),
        ] {
            assert_eq!(
                read_anchor(path).lines().count(),
                loc,
                "{} LoC drift",
                path
            );
        }
        // Parse-surface LoC.
        assert_eq!(read_anchor(DMAR).lines().count(), 326);
        assert_eq!(read_anchor(IVRS).lines().count(), 251);

        // Bounds constants.
        let modrs = read_anchor(MODRS);
        let bounds = read_anchor(BOUNDS);
        let domain = read_anchor(DOMAIN);
        let devtree = read_anchor(DEVTREE);
        let intel_ir = read_anchor(INTEL_IR);
        let intel_enc = read_anchor(INTEL_ENC);
        let amd_vi = read_anchor(AMD_VI);
        let fault = read_anchor(FAULT);
        let flat_mod = flat(&modrs);
        for needle in [
            "MAX_IOMMU_UNITS",
            "MAX_IOMMU_UNIT_SCOPES",
            "MAX_DMA_DOMAINS",
            "MAX_DEVICE_ASSIGNMENTS",
            "MAX_TABLE_PAGES",
        ] {
            assert!(
                flat_mod.contains(needle) || bounds.contains(needle),
                "bound {} missing",
                needle
            );
        }
        assert!(flat_mod.contains("MAX_TABLE_PAGES") || bounds.contains("MAX_TABLE_PAGES"));
        assert!(domain.contains("MAX_DMA_MAPPINGS"));
        assert!(domain.contains("MAX_AUTHORITY_RANGES"));
        assert!(devtree.contains("MAX_UNIT_IR_SIDS"));
        assert!(intel_ir.contains("IR_TABLE_MAX_SIZE_SEL"));
        assert!(intel_enc.contains("QI_QUEUE_ENTRIES") || intel_enc.contains("256"));
        assert!(amd_vi.contains("AMD_DEVICE_TABLE_ENTRIES"));
        assert!(fault.contains("FAULT_DRAIN_PASS_BUDGET"));

        // unsafe census (strict: `unsafe {`/`unsafe fn`/`unsafe impl`).
        let unsafe_of = |path: &str| -> usize {
            let src = read_anchor(path);
            ["unsafe {", "unsafe fn", "unsafe impl"]
                .iter()
                .map(|n| count_occurrences(&src, n))
                .sum()
        };
        assert_eq!(unsafe_of(INTEL_VTD), 22, "intel_vtd unsafe census drifted");
        assert_eq!(unsafe_of(AMD_VI), 17, "amd_vi unsafe census drifted");
        assert_eq!(unsafe_of(MODRS), 2, "mod.rs unsafe census drifted");
        for path in [
            AMD_ENC, BOUNDS, DOMAIN, FAULT, INTEL_CAPS, INTEL_ENC, INVSCOPE, INTEL_IR, SCOPE,
            SELFTEST, TABLES,
        ] {
            assert_eq!(
                unsafe_of(path),
                0,
                "{} gained an unsafe site",
                path
            );
        }
    }

    /// F-IOMMU-1-1 — `map_domain_range` propagates mid-range errors with
    /// no unwind; the `!recorded` arm in `map_iova` covers only the
    /// record-push failure and is itself `let _ =`-best-effort.
    /// Pin the shape, not the fix — audit lane does not fix.
    #[test]
    fn f_iommu_1_1_mid_range_no_unwind() {
        let intel_vtd = read_anchor(INTEL_VTD);
        let amd_vi = read_anchor(AMD_VI);
        let modrs = read_anchor(MODRS);
        // Both twins iterate `map_domain_page(...)?` per page — no
        // per-page error handling between the loop arms.
        let intel_map = fn_body(&intel_vtd, "pub fn map_domain_range(");
        assert!(intel_map.contains("for page in 0..pages"));
        assert!(intel_map.contains("map_domain_page("));
        assert!(!intel_map.contains("let _ ="), "intel map gained an unwind");
        let amd_map = fn_body(&amd_vi, "pub fn map_domain_range(");
        assert!(amd_map.contains("for page in 0..pages"));
        assert!(amd_map.contains("map_domain_page("));
        assert!(!amd_map.contains("let _ ="), "amd map gained an unwind");
        // The manager's unwind arm exists but keys on `!recorded` — the
        // record push that runs only after the whole range succeeds.
        let map_iova = fn_body(&modrs, "pub fn map_iova(");
        assert!(map_iova.contains("if !recorded"));
        let range_pos = map_iova
            .find("map_domain_range")
            .expect("map_iova lost the range call");
        let recorded_pos = map_iova
            .find("if !recorded")
            .expect("map_iova lost the unwind arm");
        assert!(
            range_pos < recorded_pos,
            "the record arm no longer follows the range call"
        );
        // The unwind's own unmap is best-effort.
        let unwind_tail = &map_iova[recorded_pos..];
        assert!(
            unwind_tail.contains("let _ ="),
            "the unwind arm's best-effort shape changed"
        );
    }

    /// F-IOMMU-1-2 — `amd_vi::flush_domain` encodes the invalidate for
    /// domain 0 unconditionally while the encoder names a `domain_id`
    /// parameter no caller can reach.
    #[test]
    fn f_iommu_1_2_amd_flush_hardcodes_domain0() {
        let amd_vi = read_anchor(AMD_VI);
        let amd_enc = read_anchor(AMD_ENC);
        let flush = fn_body(&amd_vi, "pub fn flush_domain(");
        assert!(
            flush.contains("encode_invalidate_iommu_pages(0)"),
            "the hardcoded did-0 encode moved"
        );
        assert!(amd_enc.contains("encode_invalidate_iommu_pages(domain_id: u16)"));
        // Every caller site still invokes the domain-less shape.
        let modrs = read_anchor(MODRS);
        assert!(modrs.contains("amd_vi::flush_domain(self)?"));
    }

    /// F-IOMMU-1-3 — `dma_domain_map`/`dma_domain_unmap` never reach
    /// the manager: the cap-space ledger is written and success returns
    /// without a hardware leg.
    #[test]
    fn f_iommu_1_3_dma_map_is_bookkeeping_only() {
        let space = read_anchor(CAPSPACE);
        let map = fn_body(&space, "pub(crate) fn dma_domain_map(");
        assert!(map.contains("mappings"), "cap-side ledger moved");
        assert!(map.contains("dma_ref_count"));
        assert!(
            !map.contains("SMOKE_MANAGER") && !map.contains("map_iova"),
            "dma_domain_map gained a hardware leg"
        );
        let unmap = fn_body(&space, "pub(crate) fn dma_domain_unmap(");
        assert!(unmap.contains("mappings"));
        assert!(
            !unmap.contains("SMOKE_MANAGER") && !unmap.contains("unmap_iova"),
            "dma_domain_unmap gained a hardware leg"
        );
        // The hardware ledger is the OTHER arm — SYS_VIRTIO_DMA_MAP
        // routes through dma_map_and_record -> map_domain_iova.
        let syscall = read_anchor(SYSCALL);
        assert!(syscall.contains("dma_map_and_record"));
        assert!(syscall.contains("unmap_domain_iova"));
    }

    /// F-IOMMU-1-4 — the leaf write is unconditional and unmap removes
    /// the FIRST exact-match record: no same-IOVA consult on the map side.
    #[test]
    fn f_iommu_1_4_no_same_iova_dedup() {
        let intel_vtd = read_anchor(INTEL_VTD);
        let amd_vi = read_anchor(AMD_VI);
        let modrs = read_anchor(MODRS);
        let page = fn_body(&intel_vtd, "fn map_domain_page(");
        assert!(page.contains("write_volatile(leaf, entry)"));
        let amd_page = fn_body(&amd_vi, "fn map_domain_page(");
        assert!(amd_page.contains("write_volatile(leaf, encoded)"));
        // The record side: push without a same-IOVA consult; unmap
        // removes the first exact-match record.
        let map_iova = fn_body(&modrs, "pub fn map_iova(");
        assert!(map_iova.contains("DmaMapping {"));
        assert!(
            !map_iova.contains("read_leaf_pte"),
            "map_iova gained a leaf consult"
        );
        let unmap_iova = fn_body(&modrs, "pub fn unmap_iova(");
        assert!(unmap_iova.contains("position(|mapping|"));
    }

    /// F-IOMMU-1-5 — `allocate_table_block` pushes records inside the
    /// alloc loop: a mid-loop CapacityFull orphans the unrecorded tail
    /// of the buddy block.
    #[test]
    fn f_iommu_1_5_alloc_block_mid_loop_leak() {
        let modrs = read_anchor(MODRS);
        let block = fn_body(&modrs, "pub(crate) fn allocate_table_block(");
        assert!(block.contains("pmm.allocate(order)"));
        assert!(block.contains("for offset in 0..pages"));
        assert!(block.contains("push(PreparedTablePage {"));
        assert!(block.contains("map_err(|_| IommuError::CapacityFull)"));
        // No free path on the error arm — the leak shape.
        assert!(
            !block.contains(".free("),
            "allocate_table_block gained a free arm"
        );
    }

    /// F-IOMMU-1-6 — `cap_nfr`'s `as u8` cast wraps NFR=0xFF to 0.
    #[test]
    fn f_iommu_1_6_cap_nfr_u8_wrap() {
        let intel_enc = read_anchor(INTEL_ENC);
        assert!(intel_enc.contains("(((cap >> 40) & 0xff) + 1) as u8"));
        let caps = read_anchor(INTEL_CAPS);
        assert!(caps.contains("cap_nfr"));
    }

    /// F-IOMMU-1-7 — unmap reuses the allocating leaf walk.
    #[test]
    fn f_iommu_1_7_unmap_allocates_pages() {
        let intel_vtd = read_anchor(INTEL_VTD);
        let amd_vi = read_anchor(AMD_VI);
        let unmap = fn_body(&intel_vtd, "pub fn unmap_domain_range(");
        assert!(
            unmap.contains("slpt_leaf(manager"),
            "intel unmap no longer walks the allocating leaf"
        );
        let amd_unmap = fn_body(&amd_vi, "pub fn unmap_domain_range(");
        assert!(
            amd_unmap.contains("page_table_leaf(manager"),
            "amd unmap no longer walks the allocating leaf"
        );
        // The contrast: the read walk is non-allocating.
        let read = fn_body(&intel_vtd, "pub fn read_leaf_pte(");
        assert!(
            !read.contains("allocate_table_page"),
            "read_leaf_pte gained an allocation"
        );
        let slpt_leaf = fn_body(&intel_vtd, "unsafe fn slpt_leaf(");
        assert!(slpt_leaf.contains("allocate_table_page"));
    }

    /// F-IOMMU-1-8 — `attach_and_program_device` programs the IRTE
    /// before `attach_device` with no internal unwind; the boot
    /// selftest calls it bare.
    #[test]
    fn f_iommu_1_8_irte_before_attach_no_unwind() {
        let modrs = read_anchor(MODRS);
        let attach = fn_body(&modrs, "pub fn attach_and_program_device(");
        let irte_pos = attach
            .find("program_device_irte")
            .expect("attach lost the IRTE leg");
        let dev_pos = attach
            .find("attach_device")
            .expect("attach lost the assign leg");
        assert!(irte_pos < dev_pos, "IRTE-before-attach ordering moved");
        // No internal unwind of the programmed IRTE between the IRTE
        // program and the attach legs (the window the error edge leaves
        // live).
        assert!(
            !attach[irte_pos..dev_pos].contains("unprogram"),
            "attach_and_program_device gained an internal unwind"
        );
        // The covered contract exists only at the gate fn.
        let gate = fn_body(&modrs, "pub fn attach_gate_program_irte(");
        assert!(gate.contains("GateIrteLease::capture"));
        // The bare caller fails soft with no unwind.
        let boot = read_anchor(BOOT_SELFTEST);
        assert!(boot.contains("attach_and_program_device(domain, dev.bdf)"));
        assert!(
            !boot.contains("unprogram_irte_for_attach") && !boot.contains("GateIrteLease"),
            "boot_selftest gained an unwind"
        );
    }

    /// F-IOMMU-1-9 — `held_binding_queue_armed` splits the index→entry
    /// read across two VIRTIO_DEVICES holds; the drain arm's
    /// `armed_notify_for_bdf` is the single-hold sibling.
    #[test]
    fn f_iommu_1_9_two_hold_armed_read() {
        let modrs = read_anchor(MODRS);
        let handoff = read_anchor(HANDOFF);
        let armed = fn_body(&modrs, "fn held_binding_queue_armed(");
        assert!(armed.contains("entry_index_for_bdf"));
        assert!(armed.contains("with_entry"));
        // The single-hold sibling exists and is what the drain uses:
        // `armed_notify_for_bdf` takes the table lock once and reads
        // index+entry under it.
        let notify = fn_body(&handoff, "pub fn armed_notify_for_bdf(");
        assert!(notify.contains("let table = VIRTIO_DEVICES.lock()"));
        assert!(notify.contains("queue_armed"));
        assert!(notify.contains("bar_phys"));
        assert!(notify.contains("armed_queue_idx"));
        let drain = fn_body(&modrs, "pub(crate) fn drain_held_binding(");
        assert!(drain.contains("armed_notify_for_bdf"));
        let release = fn_body(&modrs, "pub fn release_held_binding(");
        assert!(release.contains("held_binding_queue_armed"));
    }

    /// F-IOMMU-1-10 — `hardware_programmed` is write-false-only and
    /// never read: three sites total (decl + two stamps), no `true`.
    #[test]
    fn f_iommu_1_10_dead_hardware_programmed() {
        let modrs = read_anchor(MODRS);
        assert_eq!(
            count_occurrences(&modrs, "hardware_programmed"),
            3,
            "hardware_programmed census drifted"
        );
        assert!(!modrs.contains("hardware_programmed: true"));
        assert!(!modrs.contains("hardware_programmed = true"));
        // The reads that should exist for the field to matter.
        assert!(!modrs.contains(".hardware_programmed &&")
            && !modrs.contains(".hardware_programmed)"));
    }

    /// F-IOMMU-1-11 — `qi_submit_sync`'s descriptor bound is
    /// `debug_assert!`-only.
    #[test]
    fn f_iommu_1_11_qi_submit_bound_debug_only() {
        let intel_vtd = read_anchor(INTEL_VTD);
        let qi = fn_body(&intel_vtd, "fn qi_submit_sync(");
        assert!(qi.contains("debug_assert!(descs.len() + 1 < QI_QUEUE_ENTRIES)"));
        // No production refusal on the bound.
        assert!(
            !qi.contains("return Err(IommuError::CapacityFull)"),
            "qi_submit_sync gained a release-mode bound"
        );
    }

    /// F-IOMMU-1-12 — the IVHD device-entry walk advances a fixed
    /// 4-byte stride with no entry-size dispatch.
    #[test]
    fn f_iommu_1_12_ivhd_fixed_stride() {
        let ivrs = read_anchor(IVRS);
        let entries = fn_body(&ivrs, "fn parse_ivhd_device_entries(");
        assert!(entries.contains("offset += 4"));
        // No 8-byte entry-class dispatch.
        for needle in ["0x42", "0x46", "0xF0", "0xf0"] {
            assert!(
                !entries.contains(needle),
                "ivhd walk gained a type dispatch for {}",
                needle
            );
        }
    }

    /// F-IOMMU-1-13 — `unmap_iova` refuses on `authority.is_none()`,
    /// reachable from `revoke_domain_mappings`'s drain loop.
    #[test]
    fn f_iommu_1_13_unmap_authority_gate_wedge() {
        let modrs = read_anchor(MODRS);
        let unmap = fn_body(&modrs, "pub fn unmap_iova(");
        assert!(unmap.contains("authority.is_none()"));
        assert!(unmap.contains("PermissionDenied"));
        let revoke = fn_body(&modrs, "pub(crate) fn revoke_domain_mappings(");
        assert!(revoke.contains("unmap_iova("), "revoke lost the drain call");
    }

    /// F-IOMMU-1-14 — DRHD refuses reserved flag bits; RMRR never reads
    /// its flags byte; `register_base` sees only an alignment check.
    #[test]
    fn f_iommu_1_14_dmar_reserved_asymmetry() {
        let dmar = read_anchor(DMAR);
        let drhd = fn_body(&dmar, "fn parse_drhd(");
        assert!(drhd.contains("flags & 0xFE"), "drhd lost the flag refusal");
        assert!(drhd.contains("register_base"));
        let rmrr = fn_body(&dmar, "fn parse_rmrr(");
        assert!(rmrr.contains("base > limit"), "rmrr lost the base>limit check");
        assert!(
            !rmrr.contains("flags & 0xFE") && !rmrr.contains("flags"),
            "rmrr gained flag validation"
        );
        // register_base's only downstream check is page alignment.
        let intel_vtd = read_anchor(INTEL_VTD);
        let map = fn_body(&intel_vtd, "fn map(base: u64) -> Result<Self, IommuError>");
        assert!(map.contains("base & (PAGE_SIZE - 1) != 0"));
        assert!(
            !map.contains("is_address_in_usable_ram")
                && !map.contains("managed"),
            "VtdRegs::map gained a memory-map sanity check"
        );
    }

    /// F-IOMMU-1-15 — the register-window maps use `map_page_no_flush`
    /// with no TLB flush after the leaf write.
    #[test]
    fn f_iommu_1_15_register_window_no_flush() {
        let intel_vtd = read_anchor(INTEL_VTD);
        let amd_vi = read_anchor(AMD_VI);
        let extend = fn_body(&intel_vtd, "fn extend_window(");
        assert!(extend.contains("map_page_no_flush"));
        assert!(
            !extend.contains("map_page("),
            "extend_window switched to the flushing variant"
        );
        let amd_map = fn_body(&amd_vi, "fn map(base: u64) -> Result<Self, IommuError>");
        assert!(amd_map.contains("map_page_no_flush"));
        assert!(!amd_map.contains("map_page("));
    }

    /// F-IOMMU-1-16 — `quiesce_msi_route` writes the IRTE slot with no
    /// bound vs the table's entry count.
    #[test]
    fn f_iommu_1_16_quiesce_unbounded_index() {
        let modrs = read_anchor(MODRS);
        let quiesce = fn_body(&modrs, "pub fn quiesce_msi_route(");
        assert!(quiesce.contains("slots.add(route.irte_index as usize * 2)"));
        assert!(
            !quiesce.contains("entries"),
            "quiesce_msi_route gained an index bound"
        );
        // The sibling shape: program_msi_irte validates.
        let intel_vtd = read_anchor(INTEL_VTD);
        let program = fn_body(&intel_vtd, "pub fn program_msi_irte(");
        assert!(program.contains("index >= entries"));
    }

    /// Conformant anchors — the load-bearing shapes the clean verdicts
    /// stand on.
    #[test]
    fn conformant_anchors_hold() {
        let modrs = read_anchor(MODRS);
        let intel_vtd = read_anchor(INTEL_VTD);
        let scope = read_anchor(SCOPE);
        let fault = read_anchor(FAULT);
        let devtree = read_anchor(DEVTREE);
        let handoff = read_anchor(HANDOFF);
        let authority = read_anchor(AUTHORITY);

        // Scope lattice: tie at best rank refuses Conflicting.
        let resolve = fn_body(&scope, "pub fn resolve_covering(");
        assert!(resolve.contains("Conflicting"));
        assert!(resolve.contains("Uncovered"));

        // Repoint lattice (F-18): attached→attached between distinct
        // domains refuses.
        let assign = fn_body(&modrs, "fn assign_device(");
        assert!(assign.contains("legal_repoint"));
        assert!(assign.contains("UnsafeToEnable"));
        assert!(assign.contains("Some(domain) == blocked"));

        // did_supported BEFORE the context-entry writes.
        let prog_ctx = fn_body(&intel_vtd, "pub fn program_device_context(");
        let did_pos = prog_ctx
            .find("did_supported")
            .expect("did_supported moved");
        let ce_pos = prog_ctx
            .find("write_volatile(ce_base")
            .expect("CE write moved");
        assert!(did_pos < ce_pos, "did_supported no longer precedes CE write");
        // hi-then-lo ordering on the CE write pair.
        let hi_pos = prog_ctx.find("ce_offset + 1").expect("hi write moved");
        let lo_pos = prog_ctx.find("ce_offset)").expect("lo write moved");
        assert!(hi_pos < lo_pos, "CE write order no longer hi-then-lo");

        // note_sid BEFORE the IRTE volatile writes (m-1).
        let prog_irte = fn_body(&intel_vtd, "pub fn program_device_irte(");
        let note_pos = prog_irte.find("note_sid").expect("note_sid moved");
        let write_pos = prog_irte
            .find("write_volatile")
            .expect("IRTE write moved");
        assert!(note_pos < write_pos, "note_sid no longer precedes writes");

        // attach_verdict = enabled && sid_programmed.
        let verdict = fn_body(&devtree, "pub fn attach_verdict(");
        assert!(verdict.contains("self.enabled"));
        assert!(verdict.contains("sid_programmed"));

        // Fault drain bounds: FRI-anchored, capped, PPF conditional.
        let order = fn_body(&fault, "pub fn drain_order(");
        assert!(order.contains("FAULT_DRAIN_PASS_BUDGET") || fault.contains("FAULT_DRAIN_PASS_BUDGET"));
        assert!(order.contains("nfr == 0"));
        let ack = fn_body(&fault, "pub const fn fsts_ack_mask(");
        assert!(ack.contains("pending_remain"));
        assert!(ack.contains("FSTS_PPF"));

        // msi band guards.
        let msi = fn_body(&intel_vtd, "pub fn program_msi_irte(");
        assert!(msi.contains("index == sid as u32"));

        // map_iova gates before any hardware leg.
        let map_iova = fn_body(&modrs, "pub fn map_iova(");
        assert!(map_iova.contains("validate_map_range"));
        assert!(map_iova.contains("authorize_mapping"));
        assert!(map_iova.contains("mappings.is_full()"));

        // detach tail: unprogram before the blocked re-point.
        let detach = fn_body(&modrs, "fn detach_and_deprogram(");
        let unprog_pos = detach
            .find("unprogram_device_context")
            .expect("detach lost the hardware leg");
        let repoint_pos = detach
            .find("set_blocked_domain")
            .expect("detach lost the re-point");
        assert!(unprog_pos < repoint_pos, "hardware-before-bookkeeping moved");

        // disarm cuts queue_armed + iommu_domain under one table hold.
        let disarm = fn_body(&handoff, "pub fn disarm_queue_for_bdf(");
        assert!(disarm.contains("let mut table = VIRTIO_DEVICES.lock()"));
        assert!(disarm.contains("queue_armed"));
        assert!(disarm.contains("iommu_domain"));

        // The authority kernel refuses overlap + insufficient perms.
        let add = fn_body(&authority, "pub fn add_range(");
        assert!(add.contains("overlaps"));
        assert!(add.contains("PROHIBITED"));
        let authorize = fn_body(&authority, "pub fn authorize(");
        assert!(authorize.contains("contained") || authorize.contains("contains"));

        // The unmap arm's flush is domain-scoped.
        let unmap_iova = fn_body(&modrs, "pub fn unmap_iova(");
        assert!(unmap_iova.contains("flush_domain(self, domain, Some((iova, len)))"));
    }

    /// The `| audit-iommu-1 |` row is the LAST row of `## U-ledger`
    /// (only whitelisted families may follow) and carries the lane's
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .find("| audit-iommu-1 |")
            .expect("audit-iommu-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "audit/iommu-1",
            "AUDIT-REPORT-IOMMU-1.md",
            "bb834424",
            "findings-filed",
            "F-IOMMU-1-1",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Only whitelisted lane prefixes may follow the row.
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    t.starts_with("| audit-")
                        || t.starts_with("| a-")
                        || t.starts_with("| cap-")
                        || t.starts_with("| i")
                        || t.starts_with("| u")
                        || t.starts_with("| U")
                        || t.starts_with("| contrib")
                        || t.starts_with("| sch")
                        || t.starts_with("| corr")
                        || t.starts_with("| mem-")
                        || t.starts_with("| virt-")
                        || t.starts_with("| arch-")
                        || t.starts_with("| boot-")
                        || t.starts_with("| comp-")
                        || t.starts_with("| sys")
                    || t.starts_with("| vmm-")
                        || t.starts_with("| cnode-")
                        || t.starts_with("| tcb-")
                        || t.starts_with("| G"),
                    "ledger row after audit-iommu-1 not whitelisted: {t}"
                );
            }
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP", "RUNNER", "BASE", "BRANCH", "COMMITS", "SCOPE",
            "METHOD", "PINS", "GATES", "VERDICT", "audit/iommu-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// README tally counts twenty-one cycles with this report's row.
    #[test]
    fn readme_tally_counts_twentyone() {
        let readme = read_anchor(README_MD);
        assert!(readme.contains("AUDIT-REPORT-IOMMU-1.md"));
        // findings-filed tally counts reports on disk: 20 in this
        // tree before this row.
        let idx = readme
            .find("findings-filed")
            .expect("README tally line missing");
        let tail = &readme[idx..];
        let num_start = tail
            .find(char::is_numeric)
            .expect("tally count missing");
        let num_end = tail[num_start..]
            .find(|c: char| !c.is_numeric())
            .map(|i| num_start + i)
            .unwrap();
        let n: u32 = tail[num_start..num_end].parse().unwrap();
        assert!(n >= 20, "README findings-filed tally {n} < 20");
        // Row | 21 | must name this report.
        assert!(readme.contains("| 21 |"), "README row 21 missing");
        let row_pos = readme.find("| 21 |").unwrap();
        let row_end = readme[row_pos..]
            .find('\n')
            .map(|i| row_pos + i)
            .unwrap();
        let row = &readme[row_pos..row_end];
        assert!(row.contains("AUDIT-REPORT-IOMMU-1.md"));
    }

    /// Recount cell — kernel/src census at the audited tree.
    #[test]
    fn kernel_src_recount_cell() {
        let root = repo_root().join("kernel/src");
        let mut files = 0usize;
        let mut loc = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    loc += std::fs::read(&p)
                        .expect("rs unreadable")
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count();
                }
            }
        }
        // Re-aimed (architect merge): lane-cut 145,088 + a-tcb-corr
        // +492 + a-cnode-corr +248 = merged truth 145,828.
        // Re-aim (cnode-r1-corr): +19 comment lines on the F-CNODE-1-5
        // registry twins (cap/space) -> 145,847.
        assert_eq!((files, loc), (248, 145_847), "kernel/src recount drifted");
        // Re-aim (tcb-r1-corr): +86 sched/scheduler → 145,914.
        assert_eq!((files, loc), (248, 145_914), "kernel/src recount drifted");
    }
}

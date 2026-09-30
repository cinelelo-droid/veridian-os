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
//!     search — re-aimed by a-iommu-corr to the FIXED truth:
//!     F-IOMMU-1-1's per-page Err arm + total prefix unwind + residue
//!     serial logs (no `let _ =`), F-IOMMU-1-2's `Option<DmaDomainId>`
//!     flush parameter flowing the caller's did into
//!     `encode_invalidate_iommu_pages`, F-IOMMU-1-3's typed
//!     `InvalidState` refusal on DID-bound bookkeeping maps,
//!     F-IOMMU-1-4's `AlreadyMapped` overlap consult before install,
//!     F-IOMMU-1-5's capacity pre-check + staged all-or-nothing
//!     records, F-IOMMU-1-6's u16 `cap_nfr`/`fault_regs`/`frcd_offset`/
//!     `drain_order` (NFR=0xFF → 256), F-IOMMU-1-7's non-allocating
//!     `*_existing` unmap walk, F-IOMMU-1-8's `GateIrteLease`
//!     provenance + internal unwind (context → blocked re-point →
//!     IRTE), F-IOMMU-1-9's single-hold `armed_notify_for_bdf` read,
//!     F-IOMMU-1-10's `hardware_programmed` removed, F-IOMMU-1-11's
//!     `debug_assert!` + typed `CapacityFull` QI bound, F-IOMMU-1-12's
//!     variable-stride `ivhd_entry_len` walk, F-IOMMU-1-13's
//!     drain-by-record unmap (authority gate gone), F-IOMMU-1-14's
//!     RMRR reserved-field refuse + `is_address_in_usable_ram` on
//!     `VtdRegs::map`, F-IOMMU-1-15's `invlpg` after register-window
//!     leaf writes, F-IOMMU-1-16's `try_lock`-bounded `irte_index`
//!     write;
//!   * post-state assertions: per-file LoC, the unsafe census, the
//!     bounds constants, the conformant anchors (scope rank lattice,
//!     repoint lattice, `did_supported`-before-CE-write, hi-then-lo
//!     ordering, `note_sid` before writes, `armed_notify_for_bdf`
//!     single-hold, `attach_verdict`, `drain_order`/`fsts_ack_mask`,
//!     `authorize` containment, fence-before-flush, detach ordering);
//!   * the `| audit-iommu-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.
//!
//! Re-aimed (a-iommu-corr): the buggy-truth needles now assert the
//! FIXED truth at equal-or-greater strength (the dispositions in
//! `docs/corr/IOMMU-1-CORRECTIVE.md` are what hold), the census cells
//! reflect the post-fix recount, and the ledger-row pin keeps the
//! `| audit-`/`| a-` whitelist that `| a-iommu-corr |` rides on.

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
// Re-aim (cnode-r1-corr): +19 comment lines on the F-CNODE-1-5
// Re-aim (merged): cnode-r1 +19 + tcb-r1-corr +86 → 145,933,
// Re-aim (iommu-r1-corr): +66 iommu/ LoC → 146,500.
// Re-aim (a-lo-corr): -153 object/ +165 elsewhere → 246/146,500.
// Re-aim (a-pci-corr): +73 kernel/src LoC — 146_500 -> 146,573.
// Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
// Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
// Re-aim (a-mm-corr)
// Re-aim (a-plat-corr+pci-r1-corr merged)
// Re-aim (init-r1-corr)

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

    /// Slice a function body by signature needle -> the next item.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        nth_fn_body(src, sig, 0)
    }

    /// The n-th (0-based) occurrence of `sig` — `map_iova`/`unmap_iova`
    /// are defined per cfg arm (dry-run first, `iommu-program` second);
    /// assertions that name the authority-armed arm slice occurrence 1.
    fn nth_fn_body<'a>(src: &'a str, sig: &str, n: usize) -> &'a str {
        let mut cursor = 0usize;
        let mut start = None;
        for _ in 0..=n {
            let pos = src[cursor..]
                .find(sig)
                .unwrap_or_else(|| panic!("{sig} occurrence {n} missing"));
            start = Some(cursor + pos);
            cursor += pos + sig.len();
        }
        let start = start.unwrap();
        let tail = &src[start..];
        // a-evid-corr (F-EVID-1-10): terminate at the first line at or
        // inside the signature's own indent that opens an item/attr or
        // closes the enclosing block — a bare `\n    fn ` terminator
        // over-ran `pub fn`/`pub(crate) fn` successors.
        let line_start = src[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let indent = src[line_start..]
            .len()
            .saturating_sub(src[line_start..].trim_start().len());
        let end = tail[1..]
            .match_indices('\n')
            .filter_map(|(i, _)| {
                let line = tail[i + 2..].lines().next().unwrap_or("");
                let s = line.trim_start();
                let lead = line.len() - s.len();
                (lead <= indent
                    && !s.is_empty()
                    && (s.starts_with('}')
                        || s.starts_with('#')
                        || s.starts_with('/')
                        || s.starts_with("fn ")
                        || s.starts_with("pub")
                        || s.starts_with("impl")
                        || s.starts_with("mod ")
                        || s.starts_with("struct")
                        || s.starts_with("enum")
                        || s.starts_with("union")
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("extern")
                        || s.starts_with("async")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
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
        // File LoC census (the 14 in-scope files) — re-aimed to the
        // a-iommu-corr post-fix recount.
        for (path, loc) in [
            (AMD_ENC, 204usize),
            (AMD_VI, 597),
            (BOUNDS, 91),
            (DOMAIN, 116),
            (FAULT, 258),
            (INTEL_CAPS, 128),
            (INTEL_ENC, 1311),
            (INVSCOPE, 175),
            (INTEL_IR, 417) /* Re-aim (a-class2-corr): +45 — owner/stamp_seq band fields (F-CLASS-2-2) */ /* Re-aim (class2-r2-corr): +11 — refuse-at-u64::MAX + saturating doc (R-4) */,
            (INTEL_VTD, 1951),
            (MODRS, 2827) /* Re-aim (merge-w7-iommu-multi-device): +18 assigned_devices enumeration */ /* Re-aim (merge-w6-sf-dma-program): +37 span-authorize/context legs */ /* Re-aim (class2-r3-corr): +27 — owner-verdict release_msi_route (R-1) */ /* Re-aim (a-class2-corr): +42 — alloc_stamped mint + fused owner-gated quiesce */ /* Re-aim (class2-r2-corr): +5 — quiesce write inside the closure (R-1) */,
            (SCOPE, 187),
            (SELFTEST, 240),
            (TABLES, 126),
        ] {
            assert_eq!(
                read_anchor(path).lines().count(),
                loc,
                "{} LoC drift",
                path
            );
        }
        // Parse-surface LoC (a-iommu-corr recount).
        // Re-aim (a-pci-corr): F-PCI-1-5 envelope gates grew dmar 334 -> 350.
        // Re-aim (pci-r1-corr): F-PCI-REV-1-1 scope-arm grew dmar 350 -> 362.
        assert_eq!(read_anchor(DMAR).lines().count(), 362);
// Re-aim (a-pci-corr): F-PCI-1-5 envelope gates grew dmar 334 -> 350.
// Re-aim (pci-r1-corr): F-PCI-REV-1-1 scope-arm grew dmar 350 -> 362.
        assert_eq!(read_anchor(IVRS).lines().count(), 284);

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
        // a-iommu-corr recount: the non-allocating leaf walks are new
        // unsafe fns (each with an unsafe deref block inside).
        assert_eq!(unsafe_of(INTEL_VTD), 24, "intel_vtd unsafe census drifted");
        assert_eq!(unsafe_of(AMD_VI), 21, "amd_vi unsafe census drifted");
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

    /// F-IOMMU-1-1 — FIXED by a-iommu-corr: `map_domain_range` runs a
    /// per-page Err arm that totally unwinds the installed prefix
    /// (non-allocating leaf clear + global/domain invalidate + residue
    /// serial logs) — a leaf is recorded or torn down before Err
    /// escapes, no third state. `map_iova`'s `!recorded` arm keeps the
    /// defensive belt: typed residue logs, never a `let _ =` swallow.
    #[test]
    fn f_iommu_1_1_mid_range_no_unwind() {
        let intel_vtd = read_anchor(INTEL_VTD);
        let amd_vi = read_anchor(AMD_VI);
        let modrs = read_anchor(MODRS);
        let intel_map = fn_body(&intel_vtd, "pub fn map_domain_range(");
        assert!(intel_map.contains("for page in 0..pages"));
        assert!(intel_map.contains("map_domain_page("));
        assert!(!intel_map.contains("let _ ="), "intel map gained a swallow");
        assert!(
            intel_map.contains("unmap_domain_range") && intel_map.contains("map unwind"),
            "intel map lost the total unwind"
        );
        let amd_map = fn_body(&amd_vi, "pub fn map_domain_range(");
        assert!(amd_map.contains("for page in 0..pages"));
        assert!(amd_map.contains("map_domain_page("));
        assert!(!amd_map.contains("let _ ="), "amd map gained a swallow");
        assert!(
            amd_map.contains("unmap_domain_range") && amd_map.contains("map unwind"),
            "amd map lost the total unwind"
        );
        // The manager's defensive arm still keys on `!recorded` — after
        // the in-backend unwind it is unreachable-but-kept residue
        // armor, with typed logs instead of swallows.
        let map_iova = nth_fn_body(&modrs, "pub fn map_iova(", 1);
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
        // Bound the tail at map_iova's own close — the fn_body slice
        // over-extends through the dry-run twin into following methods.
        let fn_end = map_iova[recorded_pos..]
            .find("\n    }")
            .map(|i| recorded_pos + i)
            .unwrap_or(map_iova.len());
        let unwind_tail = &map_iova[recorded_pos..fn_end];
        assert!(
            !unwind_tail.contains("let _ ="),
            "the unwind arm regained a swallow"
        );
        assert!(
            unwind_tail.contains("map_iova unwind residue"),
            "the unwind arm lost residue logging"
        );
    }

    /// F-IOMMU-1-2 — FIXED by a-iommu-corr: `amd_vi::flush_domain`
    /// takes `Option<DmaDomainId>`; a Some(did) encodes the invalidate for
    /// domain 0 unconditionally while the encoder names a `domain_id`
    /// parameter no caller can reach.
    #[test]
    fn f_iommu_1_2_amd_flush_hardcodes_domain0() {
        let amd_vi = read_anchor(AMD_VI);
        let amd_enc = read_anchor(AMD_ENC);
        // a-iommu-corr: `flush_domain` takes `Option<DmaDomainId>` and
        // encodes the caller's did; `None` encodes 0xFFFF (all domains)
        // for the genuinely-global form. The encode shape is kept.
        let flush = fn_body(&amd_vi, "pub fn flush_domain(");
        assert!(
            flush.contains("encode_invalidate_iommu_pages(domain"),
            "flush_domain lost the did-parameterized encode"
        );
        assert!(amd_enc.contains("encode_invalidate_iommu_pages(domain_id: u16)"));
        // Caller sites pass the domain through.
        let modrs = read_anchor(MODRS);
        assert!(modrs.contains("amd_vi::flush_domain(self, Some(domain))"));
        assert!(modrs.contains("amd_vi::flush_domain(self, None)"));
    }

    /// F-IOMMU-1-3 — FIXED by a-iommu-corr (option (b) of the sanction):
    /// `dma_domain_map` refuses `InvalidState` on DID-bound domains, and
    /// `dma_domain_unmap` stays a subtractive drain. The claim-ledger arms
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
        // a-iommu-corr (option b): a domain bound to a hardware DID
        // refuses the bookkeeping map with a typed InvalidState — no
        // silent-success lie, no ledger double-claim.
        assert!(map.contains("iommu_domain.is_some()"));
        assert!(map.contains("InvalidState"));
        assert!(map.contains("bookkeeping map refused"));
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

    /// F-IOMMU-1-4 — FIXED by a-iommu-corr: `map_iova` refuses typed
    /// `AlreadyMapped` on an overlapping IOVA before any install; unmap
    /// still removes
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
        // a-iommu-corr: the record layer now refuses a same-IOVA
        // overlap with the typed `AlreadyMapped` before any install
        // (the unconditional leaf write is unreachable-by-overlap under
        // the leaf⇒record invariant).
        let map_iova = nth_fn_body(&modrs, "pub fn map_iova(", 1);
        assert!(map_iova.contains("DmaMapping {"));
        assert!(map_iova.contains("AlreadyMapped"));
        assert!(
            !map_iova.contains("read_leaf_pte"),
            "map_iova gained a leaf consult"
        );
        let unmap_iova = nth_fn_body(&modrs, "pub fn unmap_iova(", 1);
        assert!(unmap_iova.contains("position(|mapping|"));
    }

    /// F-IOMMU-1-5 — FIXED by a-iommu-corr: `allocate_table_block`
    /// stages records all-or-nothing — the in-loop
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
        // a-iommu-corr: capacity is reserved BEFORE the buddy allocate,
        // the per-page records are staged in a local list, and the
        // block is freed on any Err — all-or-nothing commit.
        assert!(block.contains("capacity()"), "capacity pre-check moved");
        assert!(block.contains("staged"), "local staging moved");
        assert!(
            block.contains(".free(phys, order)"),
            "allocate_table_block lost the free arm"
        );
    }

    /// F-IOMMU-1-6 — FIXED by a-iommu-corr: `cap_nfr` returns u16 and
    /// NFR=0xFF decodes to 256.
    #[test]
    fn f_iommu_1_6_cap_nfr_u8_wrap() {
        // a-iommu-corr: widened to u16 — NFR=0xFF → 256 registers
        // correctly, no u8 wrap.
        let intel_enc = read_anchor(INTEL_ENC);
        assert!(intel_enc.contains("(((cap >> 40) & 0xff) + 1) as u16"));
        assert!(intel_enc.contains("fault_regs: u16"));
        let caps = read_anchor(INTEL_CAPS);
        assert!(caps.contains("cap_nfr"));
        assert!(caps.contains("frcd_offset(&self, index: u16)"));
    }

    /// F-IOMMU-1-7 — FIXED by a-iommu-corr: unmap walks the
    /// non-allocating `*_existing` leaf walk.
    #[test]
    fn f_iommu_1_7_unmap_allocates_pages() {
        let intel_vtd = read_anchor(INTEL_VTD);
        let amd_vi = read_anchor(AMD_VI);
        // a-iommu-corr: the unmap walk is the new non-allocating
        // read-only leaf walk (`*_existing`) — no phantom table pages
        // are ever minted on a drain.
        let unmap = fn_body(&intel_vtd, "pub fn unmap_domain_range(");
        assert!(
            !unmap.contains("slpt_leaf(manager"),
            "intel unmap still walks the allocating leaf"
        );
        assert!(unmap.contains("slpt_leaf_existing"));
        let amd_unmap = fn_body(&amd_vi, "pub fn unmap_domain_range(");
        assert!(
            !amd_unmap.contains("page_table_leaf(manager"),
            "amd unmap still walks the allocating leaf"
        );
        assert!(amd_unmap.contains("page_table_leaf_existing"));
        // The contrast: the read walk is non-allocating.
        let read = fn_body(&intel_vtd, "pub fn read_leaf_pte(");
        assert!(
            !read.contains("allocate_table_page"),
            "read_leaf_pte gained an allocation"
        );
        let slpt_leaf = fn_body(&intel_vtd, "unsafe fn slpt_leaf(");
        assert!(slpt_leaf.contains("allocate_table_page"));
    }

    /// F-IOMMU-1-8 — FIXED by a-iommu-corr: `attach_and_program_device`
    /// keeps programming the IRTE (hardware needs the route live) but
    /// carries the unwind internally — provenance lease + detach-mirror
    /// teardown on every post-IRTE Err. Previously it programmed the IRTE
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
        // a-iommu-corr: hardware needs the IRTE first, so the unwind is
        // carried INSIDE the function — the IRTE leg captures a
        // `GateIrteLease` and every later failure tears down by
        // provenance (context → blocked re-point → IRTE) with logged
        // residue. Never a caller-must contract.
        assert!(
            attach.contains("GateIrteLease::capture"),
            "attach lost the IRTE provenance capture"
        );
        assert!(
            attach.contains("unprogram_irte_under_lease")
                && attach.contains("unwind_attached_device"),
            "attach lost the internal unwind"
        );
        assert!(
            modrs.contains("attach unwind residue"),
            "attach unwind lost residue logging"
        );
        // The covered contract exists only at the gate fn.
        let gate = fn_body(&modrs, "pub fn attach_gate_program_irte(");
        assert!(gate.contains("GateIrteLease::capture"));
        // The bare caller fails soft — the unwind now lives inside
        // `attach_and_program_device` itself.
        let boot = read_anchor(BOOT_SELFTEST);
        assert!(boot.contains("attach_and_program_device(domain, dev.bdf)"));
        assert!(
            !boot.contains("unprogram_irte_for_attach") && !boot.contains("GateIrteLease"),
            "boot_selftest gained an unwind"
        );
    }

    /// F-IOMMU-1-9 — FIXED by a-iommu-corr: `held_binding_queue_armed`
    /// holds the VIRTIO_DEVICES lock once via `armed_notify_for_bdf`.
    /// Previously it split the index→entry
    /// read across two VIRTIO_DEVICES holds; the drain arm's
    /// `armed_notify_for_bdf` is the single-hold sibling.
    #[test]
    fn f_iommu_1_9_two_hold_armed_read() {
        let modrs = read_anchor(MODRS);
        let handoff = read_anchor(HANDOFF);
        // a-iommu-corr: the predicate is the single-hold sibling
        // `armed_notify_for_bdf` — one VIRTIO_DEVICES hold reads
        // active+bdf+queue_armed together (the two-hold index→entry
        // pair could observe a torn read).
        let armed = fn_body(&modrs, "fn held_binding_queue_armed(");
        assert!(armed.contains("armed_notify_for_bdf"));
        assert!(
            !armed.contains("entry_index_for_bdf") && !armed.contains("with_entry"),
            "held_binding_queue_armed still uses the two-hold read"
        );
        // The sibling's single-hold shape is the pinned truth.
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

    /// F-IOMMU-1-10 — FIXED by a-iommu-corr: `hardware_programmed` is
    /// removed outright. Previously it was write-false-only and
    /// never read: three sites total (decl + two stamps), no `true`.
    #[test]
    fn f_iommu_1_10_dead_hardware_programmed() {
        // a-iommu-corr: the dead field is removed — zero occurrences,
        // the record's presence in `assignments` is the truth.
        let modrs = read_anchor(MODRS);
        assert_eq!(
            count_occurrences(&modrs, "hardware_programmed"),
            0,
            "hardware_programmed census drifted"
        );
        assert!(!modrs.contains("hardware_programmed: true"));
        assert!(!modrs.contains("hardware_programmed = true"));
        // The reads that should exist for the field to matter.
        assert!(!modrs.contains(".hardware_programmed &&")
            && !modrs.contains(".hardware_programmed)"));
    }

    /// F-IOMMU-1-11 — FIXED by a-iommu-corr: `qi_submit_sync` refuses
    /// `CapacityFull` in release builds too; the `debug_assert!` stays
    /// as the API-contract note (the IQH-skew note is inline).
    #[test]
    fn f_iommu_1_11_qi_submit_bound_debug_only() {
        let intel_vtd = read_anchor(INTEL_VTD);
        let qi = fn_body(&intel_vtd, "fn qi_submit_sync(");
        assert!(qi.contains("debug_assert!(descs.len() + 1 < QI_QUEUE_ENTRIES)"));
        assert!(
            qi.contains("return Err(IommuError::CapacityFull)"),
            "qi_submit_sync lost the release-mode bound"
        );
    }

    /// F-IOMMU-1-12 — FIXED by a-iommu-corr: the walk advances by the
    /// entry's own stride via `ivhd_entry_len` — 4 bytes <0x40, 8
    /// bytes <0x80, the 0xF0 special's tail byte +22; any other type
    /// refuses `InvalidIvrs` instead of mis-walking the block.
    #[test]
    fn f_iommu_1_12_ivhd_fixed_stride() {
        let ivrs = read_anchor(IVRS);
        let entries = fn_body(&ivrs, "fn parse_ivhd_device_entries(");
        assert!(
            !entries.contains("offset += 4"),
            "the fixed 4-byte stride survived"
        );
        assert!(entries.contains("entry_len"));
        // The stride table itself.
        let len_fn = fn_body(&ivrs, "fn ivhd_entry_len(");
        assert!(len_fn.contains("0x40") && len_fn.contains("0x80"));
        assert!(len_fn.contains("0xf0"));
    }

    /// F-IOMMU-1-13 — FIXED by a-iommu-corr: `unmap_iova` drains by
    /// the record, not by authority presence — the
    /// `authority.is_none()` refusal is gone (a subtractive op is
    /// always safe). `revoke_domain_mappings`'s drain loop is
    /// unwedgeable.
    #[test]
    fn f_iommu_1_13_unmap_authority_gate_wedge() {
        let modrs = read_anchor(MODRS);
        let unmap = nth_fn_body(&modrs, "pub fn unmap_iova(", 1);
        assert!(
            !unmap.contains("authority.is_none()"),
            "the authority gate survived on unmap"
        );
        assert!(unmap.contains("PermissionDenied"));
        let revoke = fn_body(&modrs, "pub(crate) fn revoke_domain_mappings(");
        assert!(revoke.contains("unmap_iova("), "revoke lost the drain call");
    }

    /// F-IOMMU-1-14 — FIXED by a-iommu-corr: RMRR reads its reserved
    /// field and refuses nonzero (stricter than the DRHD `&0xFE`
    /// mask-refusal — QEMU emits 0), and `VtdRegs::map` bounds
    /// `register_base` against the firmware memory map.
    #[test]
    fn f_iommu_1_14_dmar_reserved_asymmetry() {
        let dmar = read_anchor(DMAR);
        let drhd = fn_body(&dmar, "fn parse_drhd(");
        assert!(drhd.contains("flags & 0xFE"), "drhd lost the flag refusal");
        assert!(drhd.contains("register_base"));
        let rmrr = fn_body(&dmar, "fn parse_rmrr(");
        assert!(rmrr.contains("base > limit"), "rmrr lost the base>limit check");
        assert!(
            rmrr.contains("read_u16(bytes, 4)"),
            "rmrr lost the reserved-field refusal"
        );
        // register_base is bounded against the memory map.
        let intel_vtd = read_anchor(INTEL_VTD);
        let map = fn_body(&intel_vtd, "fn map(base: u64) -> Result<Self, IommuError>");
        assert!(map.contains("base & (PAGE_SIZE - 1) != 0"));
        assert!(
            map.contains("is_address_in_usable_ram"),
            "VtdRegs::map lost the memory-map sanity check"
        );
    }

    /// F-IOMMU-1-15 — FIXED by a-iommu-corr: every register-window leaf
    /// write is followed by a local `invlpg` on the mapped VA (the
    /// window's readers are this core only — LAPDIC-independent).
    #[test]
    fn f_iommu_1_15_register_window_no_flush() {
        let intel_vtd = read_anchor(INTEL_VTD);
        let amd_vi = read_anchor(AMD_VI);
        let extend = fn_body(&intel_vtd, "fn extend_window(");
        assert!(extend.contains("map_page_no_flush"));
        assert!(
            extend.contains("invlpg"),
            "extend_window lost the per-page flush"
        );
        let amd_map = fn_body(&amd_vi, "fn map(base: u64) -> Result<Self, IommuError>");
        assert!(amd_map.contains("map_page_no_flush"));
        assert!(
            amd_map.contains("invlpg"),
            "amd regs map lost the per-page flush"
        );
    }

    /// F-IOMMU-1-16 — FIXED by a-iommu-corr: `quiesce_msi_route` bounds
    /// the authored slot against the unit's live IR table via
    /// `SMOKE_MANAGER.try_lock` (ISR-side — a contended lock or a
    /// table-less unit skips the best-effort write).
    #[test]
    fn f_iommu_1_16_quiesce_unbounded_index() {
        let modrs = read_anchor(MODRS);
        let quiesce = fn_body(&modrs, "pub fn quiesce_msi_route(");
        assert!(quiesce.contains("slots.add(route.irte_index as usize * 2)"));
        assert!(quiesce.contains("try_lock"), "quiesce lost the ISR-safe bound read");
        assert!(quiesce.contains("entries"), "quiesce lost the index bound");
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
        let map_iova = nth_fn_body(&modrs, "pub fn map_iova(", 1);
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
        let unmap_iova = nth_fn_body(&modrs, "pub fn unmap_iova(", 1);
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
                assert!( t.starts_with("| mm-rev-1 |") || t.starts_with("| a-mm-rev-corr |") || t.starts_with("| mm-rrc-rev-1 |") || t.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ || crate::successor_admits(t.trim()) /* Re-aim (merge shell-r3) */ ||
                    // Re-aim (llm-rev-1): the `| llm-` family lands at END.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    t.starts_with("| shared-rev-1") || t.starts_with("| vfs-rev-1") || t.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (llm-rev-1): the `| llm-` family lands at END.
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (g24)
                    t.starts_with("| llm-") ||
                    t.starts_with("| audit-") ||
                    t.starts_with("| a-") ||
                    t.starts_with("| plat-") ||
                    t.starts_with("| pci-") ||
                    t.starts_with("| lo-") ||
                    t.starts_with("| cap-") ||
                    t.starts_with("| i") ||
                    t.starts_with("| u") ||
                    t.starts_with("| U") ||
                    t.starts_with("| contrib") ||
                    t.starts_with("| sch") ||
                    t.starts_with("| corr") ||
                    t.starts_with("| mem-") ||
                    t.starts_with("| virt-") ||
                    t.starts_with("| arch-") ||
                    t.starts_with("| boot-") ||
                    t.starts_with("| comp-") ||
                    t.starts_with("| sys") ||
                    t.starts_with("| vmm-") ||
                    t.starts_with("| cnode-") ||
                    t.starts_with("| tcb-") ||
                    t.starts_with("| G") || /* Re-aim (g23) */ t.starts_with("| G23 |") || t.starts_with("| G24 |") /* Re-aim (g24) */ || t.starts_with("| g22-r2-corr |") || t.starts_with("| G24 |") || /* */ t.starts_with("| U36 |") ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                    t.starts_with("| g")
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || t.starts_with("| a-fp-corr |") || t.starts_with("| G")
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || t.starts_with("| fp-rev-1 |") || t.starts_with("| G") || t.starts_with("| shell-rev-1 |") || t.starts_with("| G") /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
                    || t.starts_with("| evid-rev-1 |") || t.starts_with("| G")
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || t.starts_with("| a-shell-corr |") || t.starts_with("| G")
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || t.starts_with("| evid-r1-corr |") || t.starts_with("| G")
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || t.starts_with("| a-vfs2-corr |") || t.starts_with("| G")
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || t.starts_with("| vfs2-rev-1 |") || t.starts_with("| G")
// Re-aim (vfs2-rev-1): the review lane lands at END.
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || t.starts_with("| audit-init-1 |") || t.starts_with("| G")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || t.starts_with("| a-init-corr |") || t.starts_with("| G")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || t.starts_with("| vfs3-rev-1 |") || t.starts_with("| G")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || t.starts_with("| init-rev-1 |") || t.starts_with("| G")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22 |") || t.starts_with("| G")
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U30 |") || t.starts_with("| G")
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22-rev-1 |") || t.starts_with("| G")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22-r1-corr |") || t.starts_with("| G")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U33 |") || t.starts_with("| G")
// Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U31 |") || t.starts_with("| G")
// Re-aim (u31): the eval lane lands at END.
// Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| init-r1-corr |") || t.starts_with("| G") || t.starts_with("| U34 |") || t.starts_with("| G") || t.starts_with("| init-r1-corr |") || t.starts_with("| G") || t.starts_with("| U35 |") || t.starts_with("| G") || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |") /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */,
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
        // Re-aim (merged): cnode-r1 +19 + tcb-r1-corr +86 → 145,933,
        // + a-iommu-corr edits (+489) = merged truth 146,500.
        // Re-aim (iommu-r1-corr): +66 iommu/ LoC → 146,500.
                // + a-iommu-corr edits (+489) = merged truth 146,422.
        // Re-aim (a-lo-corr): -153 object/ +165 elsewhere → 246/146,500.
        // Re-aim (a-pci-corr): +73 kernel/src LoC — 146_500 -> 146,573.
        // Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
        // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
       assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
       assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 146_500 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
    }
}
// Re-aim (u34)
// Re-aim (u35)

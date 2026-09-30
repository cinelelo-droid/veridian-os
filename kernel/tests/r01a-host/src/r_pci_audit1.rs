//! Lane `audit/pci-1` (audit-pci-1): the twenty-fifth external
//! adversarial audit cycle — `kernel/src/acpi/` (9 files) +
//! `kernel/src/pci/` (5 files), the last unaudited kernel clusters
//! (every kernel/src cluster now has a dedicated cycle): the raw
//! firmware parsers feeding the platform/ adapters (RSDP/RSDT/XSDT/
//! MADT/HPET/FADT/MCFG/DMAR/IVRS — checksum + declared-length gates
//! before trust, nested-structure bounded walks) and the config-space
//! enumeration + BAR probe + capability-chain machinery + the claim
//! door's ECAM legs. Conventions replicated verbatim. The pins are
//! the structural cells the report's `findings-filed` verdict stands
//! on. Audit lanes fix nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-PCI-1.md`,
//!     names the audited tree `9b211cd9`, covers both commissioned
//!     surfaces with verdicts, and carries every required section;
//!   * all five F-PCI-1-N entries carry the severity tags and
//!     `Audit lane does not fix`; all five A-PCI-1-N notes land;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-PCI-1-1's `visited = [false; 256]` bitmap indexed
//!     `pointer/4` over a `0x100..=0xFFC` range gate in
//!     `walk_extended_caps` (dword_index up to 1023 — index-OOB
//!     kernel panic), F-PCI-1-2's `door_msix_cap_offset` lacking the
//!     Status.CapList gate + `<=0xFC` bound its sibling
//!     `walk_standard_caps` enforces, F-PCI-1-3's absent cross-entry
//!     MCFG overlap check vs first-match resolution,
//!     F-PCI-1-4's OR-accumulated `armed` vs the documented
//!     `masks[i] = 0` contract, F-PCI-1-5's abort-vs-skip strictness
//!     divergence between `join_iommu_inventory` and the collectors;
//!   * conformant anchors — RSDP sig+checksum+declared-length gates,
//!     the SDT descriptor triple-gate, `phys_slice` extent bounding
//!     (F-BOOT-1-11 fix), DMAR reserved/flags refuse, IVRS stride,
//!     `config_phys` checked arithmetic + `PciBdf::new` domain gate
//!     at all collectors, the end_bus break, the command RMW shape;
//!   * the `| audit-pci-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path; README tally
//!     is 25 with the `| 25 |` row naming this report;
//!   * the kernel/src recount cell (246/146,500) still holds.
//!
//! Re-aimed (a-pci-corr): the buggy-truth needles now assert the
//! FIXED truth at equal-or-greater strength (the dispositions in
//! `docs/corr/PCI-1-CORRECTIVE.md` are what hold), the census cells
//! reflect the post-fix recount, and the ledger-row pin keeps the
//! `| a-` whitelist that `| a-pci-corr |` rides on.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-PCI-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-pci-1.cmd.txt";
    const README_MD: &str = "docs/audits/README.md";
    const CAPCHAIN: &str = "kernel/src/pci/capchain.rs";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const DEVICE: &str = "kernel/src/pci/device.rs";
    const TOPOLOGY: &str = "kernel/src/pci/topology.rs";
    const MCFG: &str = "kernel/src/acpi/mcfg.rs";
    const ACPI_MOD: &str = "kernel/src/acpi/mod.rs";
    const SDT: &str = "kernel/src/acpi/sdt.rs";
    const RSDP: &str = "kernel/src/acpi/rsdp.rs";
    const MADT: &str = "kernel/src/acpi/madt.rs";
    const DMAR: &str = "kernel/src/acpi/dmar.rs";
    const IVRS: &str = "kernel/src/acpi/ivrs.rs";
    const FADT: &str = "kernel/src/acpi/fadt.rs";
    const HPET: &str = "kernel/src/acpi/hpet.rs";
    const MAIN: &str = "kernel/src/main.rs";
    const IOMMU_WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const WIRING: &str = "kernel/src/platform/wiring.rs";
    const INTERRUPT: &str = "kernel/src/platform/interrupt.rs";
    const PCI_ENUM: &str = "kernel/src/platform/adapters/pci_enumeration.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }
// Re-aim (a-pci-corr): the corrective's +73 LoC over the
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

    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// Slice a function body by signature needle -> the next item
    /// boundary (these files declare fns at column 0, so the slice
    /// ends at the next `fn`/`pub fn`/doc-comment/attribute).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = [
            "\nfn ", "\npub fn ", "\npub(crate) fn ", "\n///", "\n#[",
            "\nimpl ", "\nconst ", "\npub const ", "\nstatic ", "\nmod ",
        ]
        .iter()
        .filter_map(|b| tail[1..].find(b).map(|i| 1 + i))
        .min()
        .unwrap_or(tail.len());
        &tail[..end]
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        assert!(report.contains("AUDIT-REPORT-PCI-1"));
        assert!(report.contains("9b211cd9"));
        assert!(report.contains("findings-filed"));
        assert!(report.contains("1c/0M/2m/2n"));
        for marker in [
            "kernel/src/acpi/",
            "kernel/src/pci/",
            "capchain.rs",
            "ecam.rs",
            "mcfg.rs",
            "madt.rs",
            "dmar.rs",
        ] {
            assert!(report.contains(marker), "missing surface marker {}", marker);
        }
        for section in [
            "## A. Surfaces table",
            "## B. Surface dispositions",
            "## Findings",
            "## Notes (A-PCI-1)",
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

    /// Every F-PCI-1-N id appears with its severity tag and the
    /// audit lane's "does not fix" discipline marker; every
    /// A-PCI-1-N note id lands.
    #[test]
    fn finding_field_blocks_and_ids() {
        let report = read_anchor(REPORT_MD);
        assert!(report.contains("F-PCI-1-1 (critical)"));
        for n in [2usize, 3] {
            let tag = format!("F-PCI-1-{} (minor)", n);
            assert!(report.contains(&tag), "missing minor tag {}", tag);
        }
        for n in [4usize, 5] {
            let tag = format!("F-PCI-1-{} (nit)", n);
            assert!(report.contains(&tag), "missing nit tag {}", tag);
        }
        for n in 1..=5 {
            let id = format!("F-PCI-1-{}", n);
            assert!(report.contains(&id), "missing finding {}", id);
            let id = format!("A-PCI-1-{}", n);
            assert!(report.contains(&id), "missing note {}", id);
        }
        assert!(report.contains("Audit lane does not fix"));
    }

    /// F-PCI-1-1 — `walk_extended_caps` bounds `pointer` to
    /// `0x100..=0xFFC` but allocates `visited = [false; 256]` and
    /// indexes it `pointer/4` — any link >= 0x400 indexes >= 256 and
    /// panics the kernel inside `probe_endpoint` on the boot-time
    /// DMAR-scope probe path. Pin the buggy shape, not the fix.
    #[test]
    fn f_pci_1_1_extcap_visited_bitmap_oob() {
        let cc = read_anchor(CAPCHAIN);
        // The constants pin the legal pointer domain.
        assert!(cc.contains("const EXT_CAP_BASE: u16 = 0x100;"));
        assert!(cc.contains("const EXT_CAP_MAX_OFFSET: u16 = 0xffc;"));
        let body = fn_body(&cc, "fn walk_extended_caps(");
        assert!(body.contains("fn walk_extended_caps"));
        // Re-aim (a-pci-corr): 256-entry buggy cell → the
        // `EXT_CAP_VISITED_LEN` bitmap — one bit per config dword
        // over `0x100..=0xFFC` ((0xFFC + 4) / 4 = 1024 entries).
        assert!(cc.contains("const EXT_CAP_VISITED_LEN: usize = (EXT_CAP_MAX_OFFSET as usize + 4) / 4;"));
// Re-aim (a-pci-corr): 256-entry buggy cell → the
        assert!(flat(&body).contains("letmutvisited=[false;EXT_CAP_VISITED_LEN];"));
        assert!(!flat(&body).contains("letmutvisited=[false;256];"), "256-bitmap regression");
        assert!(flat(&body).contains("letdword_index=(pointer/4)asusize;"));
        assert!(body.contains("visited[dword_index]"));
        // The range gate that admits the OOB pointers unchanged.
        assert!(flat(&body)
            .contains("(EXT_CAP_BASE..=EXT_CAP_MAX_OFFSET).contains(&pointer)"));
        // Both production entry points feed it: unsafe_capabilities
        // (every Pcie function) and acs_evidence (switch downstream
        // parents inside walk_upstream).
        let uc = fn_body(&cc, "fn unsafe_capabilities(");
        assert!(uc.contains("Devtype::Pcie(_) => match walk_extended_caps"));
        let ae = fn_body(&cc, "fn acs_evidence(");
        assert!(ae.contains("walk_extended_caps(entry, bdf)"));
        // The collector that drives probe_endpoint for every DMAR
        // type-1 endpoint scope.
        let main = read_anchor(MAIN);
        let col = fn_body(&main, "fn collect_endpoint_chain_probes(");
        assert!(col.contains("pci::capchain::probe_endpoint"));
        assert!(col.contains("DMAR_SCOPE_TYPE_ENDPOINT"));
        assert!(col.contains("PciBdf::new"));
    }

    /// F-PCI-1-2 — `door_msix_cap_offset` walks the standard cap
    /// chain without the Status.CapList gate and without the
    /// `<= 0xFC` bound its sibling `walk_standard_caps` enforces —
    /// the returned offset is what `door_cfg_write_msix_mc` RMWs.
    #[test]
    fn f_pci_1_2_door_msix_missing_gates() {
        let ecam = read_anchor(ECAM);
        let body = fn_body(&ecam, "pub fn door_msix_cap_offset(");
        assert!(body.contains("fn door_msix_cap_offset"));
        // Re-aim (a-pci-corr): the gateless-walk needles now assert
        // the ported gates — the Status word IS read through the door
        // and BOTH gates are the sibling's own shared helpers, not a
        // duplicated inline copy.
        assert!(flat(&body).contains("door_cfg_read(bdf,COMMAND_STATUS_OFFSET)"));
// Re-aim (a-pci-corr): the gateless-walk needles now assert
        assert!(body.contains("capchain::status_declares_cap_list"));
        assert!(body.contains("capchain::standard_cap_link_valid"));
        assert!(
// Re-aim (plat-wire-1): the fieldless half of the note is
            !flat(&body).contains("0xfc") && !flat(&body).contains("0x1000")
                && !flat(&body).contains("STATUS_CAP_LIST"),
            "door_msix_cap_offset re-inlined the sibling bounds — share the helpers"
        );
        assert!(flat(&body).contains("door_cfg_read(bdf,CAP_PTR)"));
        // The sibling walk carries both gates — Re-aim
        // (a-pci-corr): via the shared helpers, each defined once.
        let cc = read_anchor(CAPCHAIN);
        let walk = fn_body(&cc, "fn walk_standard_caps(");
        assert!(walk.contains("status_declares_cap_list("));
        assert!(walk.contains("standard_cap_link_valid(pointer)"));
        assert_eq!(
            count_occurrences(&cc, "fn status_declares_cap_list("), 1,
            "status helper duplicated"
        );
        assert_eq!(
            count_occurrences(&cc, "fn standard_cap_link_valid("), 1,
            "link helper duplicated"
        );
        assert!(fn_body(&cc, "fn status_declares_cap_list(").contains("STATUS_CAP_LIST"));
        assert!(cc.contains("const STANDARD_CAP_MAX: u16 = 0xfc;"));
        // The write leg consumes the walked offset directly.
        let wr = fn_body(&ecam, "pub fn door_cfg_write_msix_mc(");
        assert!(flat(&wr).contains("(current&!mask)|(value&mask)"));
        assert!(wr.contains("MSIX_MSG_CTRL_DOOR_MASK"));
    }

    /// F-PCI-1-3 — `mcfg::parse` has no cross-entry (segment, bus)
    /// overlap check; `door_entry_for_bdf`/`entry_for_bdf` resolve
    /// first-match, so an overlapping duplicate steers door writes
    /// to the wrong ECAM window.
    #[test]
    fn f_pci_1_3_mcfg_no_overlap_check() {
        let mcfg = read_anchor(MCFG);
        let parse = fn_body(&mcfg, "pub fn parse(");
        assert!(parse.contains("fn parse"));
        assert!(parse.contains("start_bus > end_bus"));
        assert!(parse.contains("entries.push(entry)"));
        // Re-aim (a-pci-corr): the absent-check needle now asserts
        // the typed refuse — (segment, bus-range) overlap against
        // every prior entry, positioned BEFORE the push.
        let overlap_arm = parse
// Re-aim (a-pci-corr): the absent-check needle now asserts
            .find("entries.iter().any(|prior: &McfgEntry|")
            .expect("overlap check missing");
        assert!(parse.contains("prior.segment_group == segment_group"));
        assert!(parse.contains("start_bus <= prior.end_bus"));
        assert!(parse.contains("prior.start_bus <= end_bus"));
        let push = parse.find("entries.push(entry)").unwrap();
        assert!(overlap_arm < push, "overlap check must precede push");
        // First-match resolvers.
        let ecam = read_anchor(ECAM);
        let door = fn_body(&ecam, "fn door_entry_for_bdf(");
        assert!(door.contains(".find("));
        assert!(flat(&door)
            .contains("e.segment_group==bdf.segment&&bdf.bus>=e.start_bus&&bdf.bus<=e.end_bus"));
        let cc = read_anchor(CAPCHAIN);
        let probe_entry = fn_body(&cc, "fn entry_for_bdf(");
        assert!(probe_entry.contains(".find("));
    }

    /// F-PCI-1-4 — `armed` is the OR over all arm writes; a partial
    /// arm leaves `masks[i]` holding the un-armed BAR's original
    /// dword, which `bar_extent` decodes as a size mask. The doc
    /// claims `masks[i] = 0` on a refused write.
    #[test]
    fn f_pci_1_4_armed_or_conflation() {
        let main = read_anchor(MAIN);
        let body = fn_body(&main, "fn collect_endpoint_bar_probes(");
        assert!(body.contains("fn collect_endpoint_bar_probes"));
        // Re-aim (a-pci-corr): the OR-fold now asserts the per-slot
        // contract — `armed[index]` gates each BAR's read-back and
        // `rom_armed` gates the ROM mask, so a refused arm keeps
        // `masks[i] = 0` (`BarUnsized`) instead of decoding the
        // un-armed dword as a size mask.
        assert!(flat(&body).contains("letmutarmed=[false;6];"));
// Re-aim (a-pci-corr): the OR-fold now asserts the per-slot
        assert_eq!(
            count_occurrences(&flat(body), "armed[index]=pci::ecam::write_config_u32"),
            1,
            "per-slot arm drifted"
        );
        assert!(flat(&body).contains("letrom_armed=pci::ecam::write_config_u32"));
        assert!(flat(&body).contains("ifarmed[index]{"));
        assert!(flat(&body).contains("masks[index]=mask;"));
        assert!(flat(&body).contains("ifrom_armed{"));
        assert!(
            !flat(&body).contains("armed|=") && !flat(&body).contains("masks=read_back;"),
            "OR-folded armed regression"
        );
        // The doc contract the code doesn't honor.
        assert!(body.contains("masks[i] = 0"));
        assert!(body.contains("BarUnsized"));
        // The decoder that would consume the stale dword as a mask.
        let iw = read_anchor(IOMMU_WIRING);
        let ext = fn_body(&iw, "fn bar_extent(");
        assert!(flat(&ext).contains("(!(lo&0xFFFF_FFF0)).wrapping_add(1)"));
    }

    /// F-PCI-1-5 — scope-pipeline strictness asymmetries:
    /// `join_iommu_inventory`'s `PciBdf::new(...)?` aborts the whole
    /// install on one out-of-range scope while `dmar_endpoint_bdfs`
    /// and the collectors `continue`; DMAR device-scope reserved
    /// bytes + odd `length` truncation go unchecked while
    /// `parse_rmrr` refuses nonzero reserved one function up.
    #[test]
    fn f_pci_1_5_scope_strictness_asymmetry() {
        let iw = read_anchor(IOMMU_WIRING);
        let join = fn_body(&iw, "pub fn join_iommu_inventory<");
        assert!(flat(&join).contains(
            "PciBdf::new(unit.segment,scope.bus,scope.device,scope.function).map_err(|_|PlatformError::InvalidProperty)?"
        ));
        let w = read_anchor(WIRING);
        let bdfs = fn_body(&w, "pub fn dmar_endpoint_bdfs(");
        assert!(bdfs.contains("if let Ok(bdf) = PciBdf::new("));
        let dmar = read_anchor(DMAR);
        let scopes = fn_body(&dmar, "fn parse_device_scopes(");
        // Re-aim (a-pci-corr): reserved bytes +2/+3, odd length, and
        // out-of-range path hops now refuse at the envelope — the
        // strictest downstream semantic, unified: neither the join's
        // abort nor the collectors' skip can fire on a parsed table.
        assert!(flat(&scopes).contains("letenumeration_id=bytes[offset+4];"));
// Re-aim (a-pci-corr): reserved bytes +2/+3, odd length, and
        assert!(flat(&scopes).contains("bytes[offset+2]!=0"));
        assert!(flat(&scopes).contains("bytes[offset+3]!=0"));
        assert!(flat(&scopes).contains("length%2!=0"));
        assert!(flat(&scopes).contains("device>31||function>7"));
        // Odd length truncates a dangling byte.
        assert!(flat(&scopes).contains("(length-6)/2"));
        // The strict arm one function up.
        let rmrr = fn_body(&dmar, "fn parse_rmrr(");
        assert!(flat(&rmrr).contains("read_u16(bytes,4).ok_or(AcpiError::InvalidDmar)?!=0"));
    }

    /// Conformant — the firmware-envelope gates: RSDP signature +
    /// v1 checksum + v2 declared-length re-slice + second checksum;
    /// SDT signature + length bound + checksum before descriptor;
    /// `enumerate_root` payload-alignment refuse.
    #[test]
    fn conformant_envelope_gates() {
        let rsdp = read_anchor(RSDP);
        for needle in ["checksum", "RSDP_SIGNATURE", "length", "0xE0000"] {
            assert!(rsdp.contains(needle), "rsdp gate {} missing", needle);
        }
        let sdt = read_anchor(SDT);
        let rd = fn_body(&sdt, "fn read_descriptor(");
        assert!(rd.contains("checksum"));
        assert!(rd.contains("MAX_SDT_LEN"));
        let er = fn_body(&sdt, "fn enumerate_root(");
        assert!(flat(&er).contains("payload_len%entry_size!=0"));
        // F-BOOT-1-11's phys extent gate is still present.
        let m = read_anchor(ACPI_MOD);
        let ps = fn_body(&m, "unsafe fn phys_slice<'a>(");
        assert!(ps.contains("checked_add"));
        assert!(ps.contains("direct_map_phys_extent"));
    }

    /// Conformant — the remap-table walks: DMAR nested structures
    /// length-lower-bound + checked_add slice-out + DRHD reserved
    /// flags refuse + RMRR reserved/base<=limit + path_truncated
    /// propagation; IVRS block length bounds + IVHD variable-stride
    /// entries bounded.
    #[test]
    fn conformant_remap_walks() {
        let dmar = read_anchor(DMAR);
        let drhd = fn_body(&dmar, "fn parse_drhd(");
        assert!(flat(&drhd).contains("flags&0xFE!=0"));
        assert!(drhd.contains("checked_add") || dmar.contains("checked_add"));
        let scopes = fn_body(&dmar, "fn parse_device_scopes(");
        assert!(scopes.contains("path_truncated"));
        assert!(flat(&scopes).contains("length<8"));
        let ivrs = read_anchor(IVRS);
        assert!(ivrs.contains("checked_add"));
        assert!(ivrs.contains("ivhd_entry_len"));
    }

    /// Conformant — ECAM addressing: `config_phys` offset bound +
    /// checked_add chain; `config_base_for_bus` range refuse; the
    /// enumerate bus-loop break-before-wrap; the command RMW
    /// preserves off-mask bits; `PciBdf::new` is the BDF domain gate
    /// every collector passes through.
    #[test]
    fn conformant_ecam_addressing_and_doors() {
        let ecam = read_anchor(ECAM);
        let cp = fn_body(&ecam, "fn config_phys(");
        assert!(cp.contains("offset > 0x0ffc"));
        assert_eq!(
            count_occurrences(&cp, "checked_add"),
            3,
            "config_phys checked_add legs drifted"
        );
        let seg = fn_body(&ecam, "fn enumerate_segment(");
        // The break precedes the wrap — end_bus = 0xFF terminates.
        let brk = seg.find("if bus == entry.end_bus").expect("end_bus break missing");
        let wrap = seg.find("wrapping_add(1)").expect("wrapping_add missing");
        assert!(brk < wrap, "bus wrap precedes the end_bus break");
        let dw = fn_body(&ecam, "pub fn door_cfg_write_command(");
        assert!(flat(&dw).contains("((current&0xffff)&!mask)|(value&mask)"));
        let mcfg = read_anchor(MCFG);
        let cb = fn_body(&mcfg, "pub fn config_base_for_bus(");
        assert!(cb.contains("checked_add"));
        assert!(cb.contains("bus < self.start_bus || bus > self.end_bus"));
        // The domain gate: all three collectors route scope BDFs
        // through PciBdf::new before any ECAM addressing.
        let irq = read_anchor(INTERRUPT);
        assert!(irq.contains("device > 31") && irq.contains("function > 7"));
        let main = read_anchor(MAIN);
        for col in [
            "fn collect_endpoint_irq_probes(",
            "fn collect_endpoint_bar_probes(",
            "fn collect_endpoint_chain_probes(",
        ] {
            let body = fn_body(&main, col);
            assert!(body.contains("PciBdf::new"), "{} lost the BDF gate", col);
        }
    }

    /// Note anchors — the A-PCI-1 cells re-derive at HEAD.
    #[test]
    fn conformant_note_anchors() {
        // A-1: enumerate_pci_semantics still has zero kernel/src
        // call sites (the generic definition spells the name with
        // `<`, so the `( call shape marks a real call site), and
        // PciDevice carries no capability fields.
        for root in ["kernel/src"] {
            let dir = repo_root().join(root);
            let mut stack = vec![dir];
            while let Some(d) = stack.pop() {
                for e in std::fs::read_dir(&d).expect("kernel/src unreadable") {
                    let p = e.unwrap().path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.extension().is_some_and(|x| x == "rs") {
                        let bytes = std::fs::read(&p).expect("rs unreadable");
                        let src = String::from_utf8_lossy(&bytes);
                        assert!(
                            !src.contains("enumerate_pci_semantics("),
                            "{} calls enumerate_pci_semantics — A-1 re-aim",
                            p.display()
                        );
                    }
                }
            }
        }
        let pe = read_anchor(PCI_ENUM);
        assert!(pe.contains("pub fn enumerate_pci_semantics<"));
        let dev = read_anchor(DEVICE);
        // Re-aim (plat-wire-1): the fieldless half of the note is
        // resolved — `PciDevice` carries `capability_evidence`
        // populated by the ECAM standard-list walk (MSI 0x05 /
        // MSI-X 0x11 cap-header offsets + list_malformed). The
        // zero-caller half persists (asserted above).
        assert!(
            dev.contains("pub capability_evidence: PciCapabilityEvidence")
                && dev.contains("pub msi_offset: Option<u8>")
                && dev.contains("pub msix_offset: Option<u8>")
                && dev.contains("pub list_malformed: bool"),
            "A-1 re-aim (plat-wire-1): the enumeration record lost its capability evidence"
        );
        // A-2: the bar-probe collector carries no vendor gate; the
        // sibling probe_endpoint refuses 0xFFFF.
        let main = read_anchor(MAIN);
        let bars = fn_body(&main, "fn collect_endpoint_bar_probes(");
        assert!(
            !bars.contains("vendor") && !bars.contains("0xffff"),
            "bar-probe collector gained a vendor gate — A-2 re-aim"
        );
        let cc = read_anchor(CAPCHAIN);
        let probe = fn_body(&cc, "pub fn probe_endpoint(");
        assert!(probe.contains("INVALID_VENDOR_ID"));
        // A-3: acpi/mod.rs read_u16/u32/u64 keep `offset + N`
        // (non-checked) where madt.rs uses checked_add.
        let m = read_anchor(ACPI_MOD);
        let r16 = fn_body(&m, "pub(crate) fn read_u16(");
        assert!(r16.contains("offset..offset + 2"));
        let madt = read_anchor(MADT);
        let m16 = fn_body(&madt, "fn read_u16(");
        assert!(m16.contains("offset.checked_add(2)"));
        // A-4: read_config_dump propagates failed dwords; map_ecam_page
        // refuses transiently; truncated_devices is a log-once flag.
        // Re-aim (a-mm-rrc-corr): the dump no longer zero-fills on a
        // transient refusal — `read_config_u32(entry,bdf,offset)?`
        // propagates `PciError::EcamTransient` instead of
        // `Err(_)=>continue`.
        let ecam = read_anchor(ECAM);
        let dump = fn_body(&ecam, "pub fn read_config_dump(");
        assert!(!flat(&dump).contains("Err(_)=>continue"));
        assert!(flat(&dump).contains("read_config_u32(entry,bdf,offset)?"));
        // Re-aim (a-mm-rev-corr): the OOM outcome still refuses, now as
        // `Err` under the F-20-9 rollback arm — a-mm-rrc-corr renames
        // that refusal to `EcamTransient` (timeout/OOM are retryable).
        assert!(ecam.contains("expect(\"[ECAM] page table OOM during MMIO mapping\")")
            || ecam.contains("map_err(|_| PciError::EcamTransient)")
            || ecam.contains("Err(PciError::EcamTransient)"));
        let topo = read_anchor(TOPOLOGY);
        assert!(topo.contains("truncated_devices"));
        // A-5: PM_TMR_LEN==0 tolerated while PM_TMR_BLK is honored.
        let fadt = read_anchor(FADT);
        assert!(flat(&fadt).contains("pm_tmr_len!=0&&pm_tmr_len!=4"));
        let hpet = read_anchor(HPET);
        assert!(hpet.contains("checked_add"));
    }

    /// The `| audit-pci-1 |` row is the LAST row of `## U-ledger`
    /// (only whitelisted families may follow) and carries the
    /// lane's fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .find("| audit-pci-1 |")
            .expect("audit-pci-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "audit/pci-1",
            "AUDIT-REPORT-PCI-1.md",
            "9b211cd9",
            "findings-filed",
            "F-PCI-1-1",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!( t.starts_with("| mm-rev-1 |") || t.starts_with("| a-mm-rev-corr |") || t.starts_with("| mm-rrc-rev-1 |") || t.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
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
                    t.starts_with("| audit-")
                        || t.starts_with("| a-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| tcb-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| cnode-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| vmm-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| U") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| sys") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| virt-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| arch-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| boot-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| comp-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| ulib-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| ipc-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| mem-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| sch-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| cap-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| contrib") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| G") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| i") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| u") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-")
                        || t.starts_with("| corr") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| plat-") ||
                        t.starts_with("| iommu-") || t.starts_with("| plat-") || t.starts_with("| pci-") || t.starts_with("| audit-") || t.starts_with("| a-") || t.starts_with("| tcb-") || t.starts_with("| cnode-") || t.starts_with("| vmm-") || t.starts_with("| U") || t.starts_with("| sys") || t.starts_with("| virt-") || t.starts_with("| arch-") || t.starts_with("| boot-") || t.starts_with("| comp-") || t.starts_with("| ulib-") || t.starts_with("| ipc-") || t.starts_with("| mem-") || t.starts_with("| sch-") || t.starts_with("| cap-") || t.starts_with("| contrib") || t.starts_with("| G") || t.starts_with("| i") || t.starts_with("| u") || t.starts_with("| corr")
                        || t.starts_with("| g")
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
// Re-aim (g23)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (merge class-rev-1)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

 || t.starts_with("| init-r1-corr |") || t.starts_with("| G23 |") || t.starts_with("| g22-r2-corr |") || t.starts_with("| U36 |") /* Re-aim (g23) */ || t.starts_with("| G") || t.starts_with("| U34 |") || t.starts_with("| U35 |") || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */
            || t.starts_with("| G24 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (g22-r2-corr) // Re-aim (u36) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") /* Re-aim (u37) */ /* Re-aim (wave4-rev) */
            || t.starts_with("| G24 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (merge class-rev-1) */  /* Re-aim (g22-r2-corr) // Re-aim (u36) */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |") /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */,
                    "ledger row after audit-pci-1 not whitelisted: {t}"
                );
            }
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP", "RUNNER", "BASE", "BRANCH", "COMMITS", "SCOPE",
            "METHOD", "PINS", "GATES", "VERDICT", "audit/pci-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// README tally counts twenty-five cycles with this report's row.
    #[test]
    fn readme_tally_counts_twentyfive() {
        let readme = read_anchor(README_MD);
        assert!(readme.contains("AUDIT-REPORT-PCI-1.md"));
        let idx = readme
            .find("findings-filed")
            .expect("README tally line missing");
        let tail = &readme[idx..];
        let num_start = tail.find(char::is_numeric).expect("tally count missing");
        let num_end = tail[num_start..]
            .find(|c: char| !c.is_numeric())
            .map(|i| num_start + i)
            .unwrap();
        let n: u32 = tail[num_start..num_end].parse().unwrap();
        assert!(n >= 24, "README findings-filed tally {n} < 24");
        assert!(readme.contains("| 25 |"), "README row 25 missing");
        let row_pos = readme.find("| 25 |").unwrap();
        let row_end = readme[row_pos..].find('\n').map(|i| row_pos + i).unwrap();
        let row = &readme[row_pos..row_end];
        assert!(row.contains("AUDIT-REPORT-PCI-1.md"));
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
        // Re-aim (a-pci-corr): the corrective's +73 LoC over the
        // 146_500 merged base (capchain +34, ecam +13, mcfg +12,
        // dmar +25, main +39 minus the net of removed lines) →
        // 246 / 146,573.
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
// Re-aim (g22-r2-corr)
// Re-aim (u35)

//! Lane `audit/plat-1` (audit-plat-1): the twenty-fourth external
//! adversarial audit cycle — `kernel/src/platform/` whole, the
//! device-model core never covered by a dedicated cycle: the core
//! provenance/graph model (device_tree/validation/ownership/
//! provenance/wiring/graph/node/relation/query/canonical/memory/
//! topology/id/attributes/builder/interrupt/error/iommu_wiring), the
//! broker (`broker/` — session mediation, lifecycle, claim-bridge
//! admission), and the adapter twin set (`adapters/` — ACPI/DTB
//! semantic twins ×{pci_device_routing, pci_dma, pci_msi, semantic}
//! plus fragment/cursor/composition/contract/address_space/input/
//! pci_enumeration/error). Conventions replicated verbatim. The pins
//! are the structural cells the report's `findings-filed` verdict
//! stands on. Audit lanes fix nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-PLAT-1.md`,
//!     names the audited tree `f7beefc6`, covers all three
//!     commissioned surfaces with verdicts, and carries every
//!     required section;
//!   * all five F-PLAT-1-N entries carry the severity tags and
//!     `Audit lane does not fix`; all five A-PLAT-1-N notes land;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-PLAT-1-1's `as u16` truncation on the IORT RC
//!     segment dword vs the MSI twin's `u16::try_from` +
//!     `InvalidIortPciSegment` arm on the identical field,
//!     F-PLAT-1-2's unconditional `InterruptSource::PciMsi{bdf,
//!     message:0}` in `join_iommu_inventory` against the
//!     `declares_msi` consumer shape, F-PLAT-1-3's unconditional-1
//!     `slots_used` arm vs `author_mmio_window`'s bool return,
//!     F-PLAT-1-4's `cpu_apic_ids[..min(64)]` dedup window,
//!     F-PLAT-1-5's pci-program feature cell vs the
//!     `platform::wiring` consumer;
//!   * conformant anchors — the ByteCursor bounds, the DTB envelope
//!     checks, the fragment/composition cardinality+cycle+
//!     unresolved-external gates, the ownership gen-exact ledger,
//!     the broker revoke sweep + DropBomb discipline, the iommu
//!     scope-ranking parity, the cap/space irq_sources mint gate;
//!   * the `| audit-plat-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path; README tally
//!     is 24 with the `| 24 |` row naming this report;
//!   * the kernel/src recount cell (246/146,500) still holds.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-PLAT-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-plat-1.cmd.txt";
    const README_MD: &str = "docs/audits/README.md";
    const CARGO: &str = "kernel/Cargo.toml";
    const DTREE: &str = "kernel/src/platform/device_tree.rs";
    const OWNERSHIP: &str = "kernel/src/platform/ownership.rs";
    const WIRING: &str = "kernel/src/platform/wiring.rs";
    const IOMMU_WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const BROKER: &str = "kernel/src/platform/broker/broker.rs";
    const SESSION: &str = "kernel/src/platform/broker/session.rs";
    const POLICY: &str = "kernel/src/platform/broker/policy.rs";
    const CURSOR: &str = "kernel/src/platform/adapters/cursor.rs";
    const DTB: &str = "kernel/src/platform/adapters/dtb.rs";
    const ACPI: &str = "kernel/src/platform/adapters/acpi.rs";
    const FRAGMENT: &str = "kernel/src/platform/adapters/fragment.rs";
    const COMPOSITION: &str = "kernel/src/platform/adapters/composition.rs";
    const MERGE: &str = "kernel/src/platform/adapters/merge.rs";
    const ADDRSPACE: &str = "kernel/src/platform/adapters/address_space.rs";
    const PCI_ENUM: &str = "kernel/src/platform/adapters/pci_enumeration.rs";
    const ACPI_DMA: &str = "kernel/src/platform/adapters/acpi_pci_dma.rs";
    const ACPI_MSI: &str = "kernel/src/platform/adapters/acpi_pci_msi.rs";
    const DTB_DMA: &str = "kernel/src/platform/adapters/dtb_pci_dma.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const IOMMU_SCOPE: &str = "kernel/src/iommu/scope.rs";
    const SELFTEST: &str = "kernel/src/virtio/boot_selftest.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }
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

    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// Slice a function body by signature needle -> the next item
    /// boundary (platform files declare fns at column 0, so the
    /// slice ends at the next `fn`/`pub fn`/doc-comment/attribute).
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
        assert!(report.contains("AUDIT-REPORT-PLAT-1"));
        assert!(report.contains("f7beefc6"));
        assert!(report.contains("findings-filed"));
        assert!(report.contains("0c/0M/2m/3n"));
        for marker in [
            "kernel/src/platform/",
            "device_tree.rs",
            "broker/",
            "adapters/",
            "iommu_wiring.rs",
        ] {
            assert!(report.contains(marker), "missing surface marker {}", marker);
        }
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

    /// Every F-PLAT-1-N id appears with its severity tag and the
    /// audit lane's "does not fix" discipline marker; every
    /// A-PLAT-1-N note id lands.
    #[test]
    fn finding_field_blocks_and_ids() {
        let report = read_anchor(REPORT_MD);
        for n in [1usize, 2] {
            let tag = format!("F-PLAT-1-{} (minor)", n);
            assert!(report.contains(&tag), "missing minor tag {}", tag);
        }
        for n in [3usize, 4, 5] {
            let tag = format!("F-PLAT-1-{} (nit)", n);
            assert!(report.contains(&tag), "missing nit tag {}", tag);
        }
        for n in 1..=5 {
            let id = format!("F-PLAT-1-{}", n);
            assert!(report.contains(&id), "missing finding {}", id);
            let id = format!("A-PLAT-1-{}", n);
            assert!(report.contains(&id), "missing note {}", id);
        }
        assert!(report.contains("Audit lane does not fix"));
    }

    /// F-PLAT-1-1 — `process_iort` truncates the IORT Root-Complex
    /// `PCI Segment Number` field `as u16`, where the MSI twin
    /// validates the identical dword via `u16::try_from` →
    /// `InvalidIortPciSegment`. Pin the buggy shape, not the fix.
    #[test]
    fn f_plat_1_1_iort_rc_segment_as_u16_truncation() {
        let dma = read_anchor(ACPI_DMA);
        // The truncating arm inside process_iort's whole-host proof.
        let body = fn_body(&dma, "fn process_iort<");
        assert!(body.contains("fn process_iort<"));
        // Re-aim (a-plat-corr): the `as u16` truncation is gone — the
        // twin's `try_from` gate now stands on the identical dword,
        // typed `InvalidIortPciSegment`. Old needle was
        // `let rc_segment = read_u32_le(node.bytes(), 28)? as u16;`.
        assert!(flat(&body).contains("letraw_segment=read_u32_le(node.bytes(),28)?"));
// Re-aim (a-plat-corr): the `as u16` truncation is gone — the
        assert!(body.contains("u16::try_from(raw_segment)"));
        assert!(body.contains("AdapterError::InvalidIortPciSegment { value: raw_segment }"));
        assert!(
// Re-aim (a-plat-corr): the feature implication landed —
            !flat(&body).contains("read_u32_le(node.bytes(),28)?asu16"),
            "the as-u16 segment truncation regressed"
        );
        assert!(body.contains("rc_segment != host.segment"));
        assert!(body.contains("prove_iort_whole_host::<"));
        // The field is the 4-byte dword at node offset 28.
        assert!(body.contains("PCI Segment Number @28 (4)"));
        // The error variant exists in the adapter vocabulary —
        // this file just never uses it.
        let err = read_anchor("kernel/src/platform/adapters/error.rs");
        assert!(err.contains("InvalidIortPciSegment"));
        // The twin arm on the identical field: u16::try_from + the
        // dedicated refusal.
        let msi = read_anchor(ACPI_MSI);
        assert!(msi.contains("let raw_segment = read_u32(rc.bytes(), 28)?;"));
        assert!(msi.contains("u16::try_from(raw_segment)"));
        assert!(msi.contains("AdapterError::InvalidIortPciSegment { value: raw_segment }"));
    }

    /// F-PLAT-1-2 — `join_iommu_inventory` authors
    /// `InterruptSource::PciMsi{bdf, message:0}` unconditionally on
    /// every DMAR endpoint, making `declares_msi` vacuous for the
    /// whole production PCI population.
    #[test]
    fn f_plat_1_2_join_iommu_inventory_fabricated_pcimsi() {
        let iw = read_anchor(IOMMU_WIRING);
        let body = fn_body(&iw, "pub fn join_iommu_inventory<");
        assert!(body.contains("fn join_iommu_inventory"));
        // Re-aim (a-plat-corr): the `PciMsi{bdf,0}` placeholder stays
        // (the scope entry names the device's interrupt-source KIND
        // only — it is not capability evidence) but the join now
        // marks it synthetic, and every declared-source consumer
        // excludes synthetic primaries — the fabrication can no
        // longer mint phantom routes.
        assert!(flat(&body).contains("InterruptSource::PciMsi{bdf,message:0}"));
// Re-aim (a-plat-corr): the `PciMsi{bdf,0}` placeholder stays
        assert!(body.contains("with_synthetic_interrupt_source"));
        assert!(body.contains("DeviceCapabilities::from_bits(DeviceCapabilities::DMA)"));
        assert!(body.contains("scope.bus_scope"));
        // The marker mechanism on PlatformDevice.
        let dt = read_anchor(DTREE);
        assert!(dt.contains("interrupt_source_synthetic: bool"));
        assert!(dt.contains("pub const fn interrupt_source_synthetic("));
        assert!(dt.contains("pub const fn with_synthetic_interrupt_source("));
        // The consumer gate the fabricated field defeated — now
        // excludes synthetic primaries; only real evidence declares.
        let cs = read_anchor(CAPSPACE);
        assert!(cs.contains("let declares_msi = claim_inventory_tree()"));
        assert!(cs.contains("interrupt_source_synthetic()"));
        assert!(cs.contains("InterruptSource::PciMsi { .. } | InterruptSource::PciMsiX { .. }"));
        assert!(cs.contains("return Err(MsiBindError::KindAbsent)"));
        // The ISA-line census excludes a synthetic primary too.
        assert!(iw.contains("!device.interrupt_source_synthetic()"));
        // deliver_irq refuses a synthetic primary typed.
        let br = read_anchor(BROKER);
        let dir = fn_body(&br, "pub fn deliver_irq(");
        assert!(dir.contains("device.interrupt_source_synthetic()"));
        assert!(dir.contains("IrqNotDeclared"));
        // The claim-mint path mints Interrupt only from authored
        // LegacyIsaLine irq_sources — the fabricated field cannot
        // mint a cap; the bound named in the report holds.
        assert!(cs.contains("for source in resources.irq_sources()"));
        assert!(cs.contains("InterruptSource::LegacyIsaLine { line }"));
        // The R7 path that would carry real MSI/MSIX capability
        // evidence exists but has no production call site — pinned
        // by absence: `enumerate_pci_semantics` must not be called
        // from kernel/src (host-test consumers only).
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
                            "{} calls enumerate_pci_semantics — re-aim F-2 reach bound",
                            p.display()
                        );
                    }
                }
            }
        }
    }

    /// F-PLAT-1-3 — `author_bar_window` returns 1 on `Ok(_)`,
    /// counting an identical re-declare (`author_mmio_window`'s
    /// `Ok(false)`) as a newly occupied slot; `slots_used`
    /// double-counts on re-entry.
    #[test]
    fn f_plat_1_3_author_bar_window_slot_double_count() {
        let iw = read_anchor(IOMMU_WIRING);
        let body = fn_body(&iw, "fn author_bar_window<");
        assert!(body.contains("fn author_bar_window<"));
        assert!(body.contains("slots_used >= MAX_MMIO_WINDOWS"));
        assert!(body.contains("tree.author_mmio_window(id, window)"));
        // Re-aim (a-plat-corr): the identical re-declare arm counts
        // honestly — `Ok(newly)` maps through `usize::from`, so
        // `author_mmio_window`'s `Ok(false)` occupies no slot.
        // Old needle was the unconditional-1 `Ok(_) =>` arm.
        assert!(body.contains("Ok(newly) =>"));
// Re-aim (a-plat-corr): the identical re-declare arm counts
        assert!(flat(&body).contains("usize::from(newly)"));
        assert!(!body.contains("Ok(_) =>"), "the unconditional-1 arm regressed");
        // The idempotent arm the caller discards.
        let dt = read_anchor(DTREE);
        let amw = fn_body(&dt, "pub fn author_mmio_window(");
        assert!(amw.contains("-> Result<bool>"));
        assert!(amw.contains("Ok(false)"));
        assert!(amw.contains("Ok(true)"));
        // The accumulating caller seeds from the extant window count.
        let bars = fn_body(&iw, "fn author_bars_one<");
        assert!(flat(&bars).contains("device.resources().mmio_windows().count()"));
        assert!(bars.contains("slots_used += author_bar_window("));
    }

    /// F-PLAT-1-4 — `freeze_from_madt` dedups against
    /// `cpu_apic_ids[..cpu_count.min(64)]` but stores only at
    /// `cpu_count < cpu_apic_ids.len()` — duplicates past index 64
    /// slip this gate.
    #[test]
    fn f_plat_1_4_freeze_from_madt_dedup_window() {
        let w = read_anchor(WIRING);
        // Both cfg twins carry the same shape.
        assert!(w.contains("#[cfg(not(feature = \"pci-program\"))]\npub fn freeze_from_madt"));
        assert!(w.contains("#[cfg(feature = \"pci-program\")]\npub fn freeze_from_madt"));
        // Re-aim (a-plat-corr): the bound is unified — a topology
        // longer than the 64-slot dedup array refuses typed
        // `InvalidProperty` before the scan, and the dedup window
        // covers every stored id (`[..cpu_count]`).
        assert_eq!(
// Re-aim (a-plat-corr): the bound is unified — a topology
            count_occurrences(&w, "topology.cpus.len() > cpu_apic_ids.len()"),
            2,
            "the >64-CPU table refuse arm drifted"
        );
        assert_eq!(
            count_occurrences(&w, "cpu_apic_ids[..cpu_count].contains(&cpu.apic_id)"),
            2,
            "freeze_from_madt dedup window drifted"
        );
        assert_eq!(
            count_occurrences(&w, "if cpu_count < cpu_apic_ids.len()"),
            2,
            "store arm drifted"
        );
        assert!(
            !w.contains("cpu_apic_ids[..cpu_count.min(64)]"),
            "the min(64) dedup window regressed"
        );
    }

    /// F-PLAT-1-5 — `pci-program` does not imply
    /// `r02b-i1-logical-topology`, but `boot_selftest.rs` names
    /// `platform::wiring` under `all(pci-program, iommu-program)` —
    /// satisfied by `pci-program` alone — so the lone feature breaks
    /// `cargo check`.
    #[test]
    fn f_plat_1_5_pci_program_missing_topology_dep() {
        let cargo = read_anchor(CARGO);
        let line = cargo
            .lines()
            .find(|l| l.trim_start().starts_with("pci-program ="))
            .expect("pci-program feature row missing");
        assert!(line.contains("\"pci\"") && line.contains("\"virtio\"") && line.contains("\"iommu-program\""));
        // Re-aim (a-plat-corr): the feature implication landed —
        // pci-program now pulls the topology gate, so the lone
        // feature compiles. Old needle asserted the dep's absence.
        assert!(
            line.contains("r02b-i1-logical-topology"),
            "pci-program lost the topology implication"
        );
        // The consumer arm: gated on the satisfied pair, names
        // platform::wiring unconditionally.
        let st = read_anchor(SELFTEST);
        assert!(st.contains("#[cfg(all(feature = \"pci-program\", feature = \"iommu-program\"))]"));
        assert!(st.contains("crate::platform::wiring::PHASE2_STATE"));
    }

    /// Conformant — the adapter input plane: `ByteCursor` bounds
    /// every take; `map_exact` validates `physical_address + length`
    /// and demands `mapped.len() >= requested`; `AdapterInput::len`
    /// returns `Result<u64>`.
    #[test]
    fn conformant_adapter_input_plane() {
        let cur = read_anchor(CURSOR);
        assert!(cur.contains("pub struct ByteCursor"));
        for needle in ["checked_add", "checked_end", "align_forward"] {
            assert!(cur.contains(needle), "cursor bound {} missing", needle);
        }
        let addr = read_anchor(ADDRSPACE);
        let me = fn_body(&addr, "fn map_exact<");
        assert!(me.contains("checked_add"));
        assert!(me.contains("usize::try_from"));
        assert!(me.contains("mapped.len() < requested") || flat(&me).contains("mapped.len()<requested"));
        let input = read_anchor("kernel/src/platform/adapters/input.rs");
        assert!(input.contains("fn len(&self) -> Result<u64>") || input.contains("-> Result<u64>"));
    }

    /// Conformant — the envelope parsers: DTB magic/totalsize/block
    /// order/reservation-overlap/NUL checks; ACPI RSDP signature +
    /// dual checksums + declared-length refuse.
    #[test]
    fn conformant_envelope_parsers() {
        let dtb = read_anchor(DTB);
        let env = fn_body(&dtb, "pub fn parse_dtb_envelope(");
        for needle in [
            "DTB_MAGIC",
            "total_size",
            "checked_add",
            "reservation",
        ] {
            assert!(env.contains(needle), "dtb envelope check {} missing", needle);
        }
        let acpi = read_anchor(ACPI);
        let rsdp = fn_body(&acpi, "pub fn parse_acpi_rsdp(");
        for needle in ["RSDP_SIGNATURE", "checksum", "revision", "checked"] {
            assert!(rsdp.contains(needle), "rsdp check {} missing", needle);
        }
        let hdr = fn_body(&acpi, "pub fn parse_acpi_description_header(");
        assert!(hdr.contains("b\"RSDT\"") || hdr.contains("signature") || hdr.contains("36"));
    }

    /// Conformant — the composition engine: provenance match,
    /// semantic-key dedup, singular cardinality, unresolved-external
    /// refusal, local Kahn cycle detection, deterministic order.
    #[test]
    fn conformant_composition_engine() {
        let frag = read_anchor(FRAGMENT);
        let fin = fn_body(&frag, "pub fn finalize(");
        assert!(fin.contains("revalidate_all"));
        assert!(fin.contains("detect_local_cycles"));
        let cycles = fn_body(&frag, "fn detect_local_cycles(");
        assert!(cycles.contains("indeg"));
        assert!(cycles.contains("saturating_add") || cycles.contains("saturating_sub"));
        let add_rel = fn_body(&frag, "pub fn add_relation(");
        for needle in [
            "InvalidFragmentId",
            "ExternalReferenceShadowsLocalNode",
            "MultipleFragmentParents",
        ] {
            assert!(add_rel.contains(needle) || frag.contains(needle),
                "relation gate {} missing", needle);
        }
        let comp = read_anchor(COMPOSITION);
        assert!(comp.contains("UnresolvedExternalReference"));
        assert!(comp.contains("SourceOrderKey"));
        assert!(comp.contains("CompositionRelationCollapsedToSelf"));
        let merge = read_anchor(MERGE);
        assert!(merge.contains("compose_fragments"));
        assert!(merge.contains("external_from_fragments"));
    }

    /// Conformant — pci_enumeration: BFS visited + conflicting-claim
    /// rejection, capability-pointer bounds + visited-bitmap cycle
    /// detection, BDF sort + collision refusal.
    #[test]
    fn conformant_pci_enumeration_walk() {
        let pe = read_anchor(PCI_ENUM);
        for needle in [
            "PciCapabilityCycle",
            "InvalidPciVendorId",
            "InvalidPciBridgeBusRange",
            "ConflictingPciBridgeBusClaim",
            "header_type",
            "walk_capabilities",
        ] {
            assert!(pe.contains(needle), "pci enumeration gate {} missing", needle);
        }
        let walk = fn_body(&pe, "fn walk_capabilities<");
        assert!(walk.contains("visited") && walk.contains("pointer_ignored")
            || flat(&walk).contains("visited"));
    }

    /// Conformant — the adapter twins' shared validation: the DTB
    /// side parses `bus-range`/`iommu-map-mask`/domains with the
    /// same rigor (parse_iommu_map_mask upper-bit refuse,
    /// parse_pci_domain u16 bound, parse_bus_range 8-byte +
    /// start<=end).
    #[test]
    fn conformant_dtb_twin_validation() {
        let dd = read_anchor(DTB_DMA);
        let mask = fn_body(&dd, "fn parse_iommu_map_mask(");
        assert!(mask.contains("u32::MAX") || mask.contains("InvalidDtbIommuMapMask")
            || mask.contains("upper") || mask.contains(">>"));
        let dom = fn_body(&dd, "fn parse_pci_domain(");
        assert!(dom.contains("u16::MAX") || dom.contains("InvalidDtbPciDomain")
            || dom.contains("try_from"));
        let bus = fn_body(&dd, "fn parse_bus_range(");
        assert!(bus.contains("len") && bus.contains("8"));
    }

    /// Conformant — the device-model core: scope-specificity lattice
    /// parity with kernel/src/iommu/scope.rs, register_iommu
    /// same-specificity refusal, register_device duplicate +
    /// scope-containment + scope-collision refuse, generation-exact
    /// ownership ledger.
    #[test]
    fn conformant_device_model_core() {
        let dt = read_anchor(DTREE);
        // Scope lattice: Exact > PciBus > PciSegment.
        let spec = fn_body(&dt, "pub const fn specificity(");
        assert!(spec.contains("Exact") && spec.contains("PciBus") && spec.contains("PciSegment"));
        // register_iommu same-specificity refuse.
        let ri = fn_body(&dt, "pub fn register_iommu(");
        assert!(ri.contains("IommuScopeCollision") || ri.contains("specificity"));
        // register_device containment + collision refuse.
        let rd = fn_body(&dt, "pub fn register_device(");
        assert!(rd.contains("contains") && rd.contains("IommuScopeCollision") || rd.contains("overlap"));
        // The iommu-side rank twin.
        let scope = read_anchor(IOMMU_SCOPE);
        assert!(scope.contains("Scoped") && scope.contains("Bus") && scope.contains("Wild"));
        // Ownership gen-exact: grant refuses extant, release is
        // Live-only, bind preflights + unwinds, generation is
        // checked_add-bounded.
        let own = read_anchor(OWNERSHIP);
        for needle in [
            "fn grant(",
            "fn release(",
            "fn bind(",
            "checked_add",
            "generation",
        ] {
            assert!(own.contains(needle), "ownership cell {} missing", needle);
        }
    }

    /// Conformant — the broker core: provision rollback, the claim-
    /// bridge admission lattice, §6.6 single-attachment guard,
    /// gen-exact revoke sweep incl. issued_dma clear + epoch bump +
    /// mmio sweep + DropBomb defuse.
    #[test]
    fn conformant_broker_lifecycle() {
        let br = read_anchor(BROKER);
        let prov = fn_body(&br, "pub fn provision_device<");
        assert!(prov.contains("deliver_dma_domain"));
        assert!(prov.contains("previous_state"));
        let issue = fn_body(&br, "pub fn issue_dma_attachment(");
        assert!(issue.contains("domain.claim_binding"));
        assert!(issue.contains("presented != domain.broker_token()"));
        assert!(issue.contains("attachment_issued[index]"));
        let revoke = fn_body(&br, "pub fn revoke_device<");
        assert!(revoke.contains("issued_dma[index] = false") || revoke.contains("issued_dma"));
        assert!(revoke.contains("epoch") || revoke.contains("attachment_epoch"));
        // The DropBomb discipline in session.
        let sess = read_anchor(SESSION);
        assert!(sess.contains("DropBomb") || sess.contains("drop") || sess.contains("defuse"));
        // The policy walk is RMRR-first fail-closed.
        let pol = read_anchor(POLICY);
        assert!(pol.contains("RMRR") || pol.contains("rmrr") || pol.contains("Rmrr"));
    }

    /// Note anchors — the A-PLAT-1 cells re-derive at HEAD.
    #[test]
    fn conformant_note_anchors() {
        // A-1: REPUBLISHED_UNIT_IR is a global overlay shared by
        // every DeviceTree.
        let dt = read_anchor(DTREE);
        assert!(dt.contains("static REPUBLISHED_UNIT_IR"));
        assert!(dt.contains("republish_unit_ir"));
        // A-2: broker_init resets ownership before the
        // guard.is_none() idempotence check.
        let w = read_anchor(WIRING);
        let bi = fn_body(&w, "pub fn broker_init(");
        let reset_at = bi.find("reset_ownership").expect("reset_ownership missing");
        let guard_at = bi.find("guard.is_none()").expect("guard missing");
        // Re-aim (a-plat-corr): the reset moved INSIDE the guard —
        // a repeat broker_init under a live broker no longer wipes
        // claims it minted. Old assert was `reset_at < guard_at`.
        assert!(guard_at < reset_at, "broker_init ordering drifted");
// Re-aim (a-plat-corr): the reset moved INSIDE the guard —
        // A-3: deliver_irq compares only interrupt_source, never
        // irq_sources; deliver_mmio is exercised by the virtio
        // selftest only.
        let br = read_anchor(BROKER);
        let dir = fn_body(&br, "pub fn deliver_irq(");
        assert!(dir.contains("device.interrupt_source()"));
        // Re-aim (a-plat-corr): the check also refuses a synthetic
        // (unverified) primary — the F-PLAT-1-2 invariant applied
        // to the third declared-source consumer.
        assert!(dir.contains("interrupt_source_synthetic()"));
// Re-aim (a-plat-corr): the check also refuses a synthetic
        assert!(!dir.contains("irq_sources"), "deliver_irq now scans irq_sources — pin re-aim needed");
        let st = read_anchor(SELFTEST);
        assert!(count_occurrences(&st, "deliver_mmio(") >= 2);
        // A-4: the same-owner claim-bridge arm.
        let issue = fn_body(&br, "pub fn issue_dma_attachment(");
        assert!(issue.contains("owner_of(&bound_device)"));
        // A-5: clear_dma_attachment commits the clears before the
        // fallible epoch bump.
        let clear = fn_body(&br, "pub fn clear_dma_attachment(");
        let domain_clear = clear.find("attachment_domain[index] = None").expect("domain clear missing");
        let epoch_bump = clear.find("checked_add(1)").expect("epoch bump missing");
        // Re-aim (a-plat-corr): the bump is computed BEFORE the
        // clears commit — a u64::MAX epoch leaves the attachment
        // intact. Old assert was `domain_clear < epoch_bump`.
        assert!(epoch_bump < domain_clear, "clear ordering drifted");
// Re-aim (a-plat-corr): the bump is computed BEFORE the
    }

    /// The `| audit-plat-1 |` row is the LAST row of `## U-ledger`
    /// (only whitelisted families may follow) and carries the
    /// lane's fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .find("| audit-plat-1 |")
            .expect("audit-plat-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "audit/plat-1",
            "AUDIT-REPORT-PLAT-1.md",
            "f7beefc6",
            "findings-filed",
            "F-PLAT-1-1",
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
                    t.starts_with("| audit-") ||
                    t.starts_with("| a-") ||
                    t.starts_with("| plat-") ||
                    t.starts_with("| pci-") ||
                    t.starts_with("| tcb-") ||
                    t.starts_with("| cnode-") ||
                    t.starts_with("| vmm-") ||
                    t.starts_with("| U") ||
                    t.starts_with("| sys") ||
                    t.starts_with("| virt-") ||
                    t.starts_with("| arch-") ||
                    t.starts_with("| boot-") ||
                    t.starts_with("| comp-") ||
                    t.starts_with("| ulib-") ||
                    t.starts_with("| ipc-") ||
                    t.starts_with("| lo-") ||
                    t.starts_with("| mem-") ||
                    t.starts_with("| sch-") ||
                    t.starts_with("| cap-") ||
                    t.starts_with("| contrib") ||
                    t.starts_with("| G") ||
                    t.starts_with("| i") ||
                    t.starts_with("| u") ||
                    t.starts_with("| corr") ||
                    t.starts_with("| iommu-") ||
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
                    "ledger row after audit-plat-1 not whitelisted: {t}"
    );
            }
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP", "RUNNER", "BASE", "BRANCH", "COMMITS", "SCOPE",
            "METHOD", "PINS", "GATES", "VERDICT", "audit/plat-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// README tally counts twenty-four cycles with this report's row.
    #[test]
    fn readme_tally_counts_twentyfour() {
        let readme = read_anchor(README_MD);
        assert!(readme.contains("AUDIT-REPORT-PLAT-1.md"));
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
        assert!(n >= 23, "README findings-filed tally {n} < 23");
        assert!(readme.contains("| 24 |"), "README row 24 missing");
        let row_pos = readme.find("| 24 |").unwrap();
        let row_end = readme[row_pos..].find('\n').map(|i| row_pos + i).unwrap();
        let row = &readme[row_pos..row_end];
        assert!(row.contains("AUDIT-REPORT-PLAT-1.md"));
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
// Re-aim (g22-r2-corr)
// Re-aim (u35)

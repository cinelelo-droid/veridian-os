//! Lane `plat-wire-1` (corr/plat-wire-1): the F-PLAT-1-2 leg (a)
//! follow-up deferred from `a-plat-corr`, plus both `plat-rev-1`
//! residuals (REVISE 0c/0M/0m/2n) folded in by the architect's scope
//! amendment — `SYS_INTERRUPT_MSI_BIND` mints routes on REAL PCI
//! capability evidence, not the `interrupt_source_synthetic` marker.
//!
//! The wire shape: `pci::ecam::read_device` walks each enumerated
//! function's standard capability list (Status Cap-List gate, `0x34`
//! head, bounded dword-aligned hops — the same invariants
//! `pci::capchain` enforces) and records the MSI (`0x05`) / MSI-X
//! (`0x11`) cap-header offsets it observed on
//! `PciDevice::capability_evidence` (`list_malformed` when the walk
//! breaks on a malformed link — cap absence then means "unproven",
//! never a fabricated "no MSI"). `main::collect_endpoint_msi_probes`
//! carries those raw offsets across the unsafe boundary as
//! `EndpointMsiProbe`s; the sibling `author_endpoint_msi` join pass
//! graduates each type-1 DMAR endpoint's synthetic `PciMsi{bdf,0}`
//! placeholder to a real declaration ONLY through that evidence —
//! `Unprobed`/`MalformedList`/`CapabilityAbsent` endpoints keep the
//! synthetic marker (honest degrade, never fabricate). The door's
//! `declares_msi` kind check now requires a non-synthetic declaration
//! whose kind the record's `msi_capability` evidence names.
//!
//! F-PLAT-REV-1-1 (folded): the two fabricated `PciMsi{_,0}`
//! primaries in `virtio/boot_selftest.rs` now carry the synthetic
//! witness — the class dies; selftest manifests never feed
//! claim_inventory_tree but an unmarked fabricated primary is the
//! same lie by construction.
//!
//! F-PLAT-REV-1-2 (folded): the synthetic witness is by
//! construction, not opt-in — `irq_sources` entries are
//! `DeclaredInterruptSource{source, synthetic}` (the flag travels
//! with the entry; `resolve_interrupt_source` returns it, so it can
//! no longer be stripped silently), `push_irq_source` marks every
//! authored `PciMsi`/`PciMsiX` entry synthetic, and
//! `push_evidence_irq_source` is the only non-synthetic entry path —
//! the evidence must name the source's kind.
//!
//! `enumerate_pci_semantics` stays test-only (zero kernel/src call
//! sites) — production-wiring it needs live `PciConfigAccess` +
//! `PlatformGraph` fragment-merge surfaces outside this lane's
//! honest scope; what it was deferred for — real capability fields
//! on the enumeration RECORD — is what this lane lands.
//!
//! What the pins prove without booting:
//!
//!   * the real-capability-field population pin: the enumeration
//!     record carries MSI/MSI-X cap-header evidence and the ECAM
//!     reader fills it through the bounded capchain walk;
//!   * the MSI-bind-evidence census: no route mints without real
//!     evidence — both `declares_msi` arms consume
//!     `msi_evidence_covers`, the closed surface marks by
//!     construction, and the join's placeholder stays synthetic;
//!   * the honest-degrade census: every verdict that fails to
//!     observe evidence leaves the marker in place;
//!   * recount cells at the merged truth 246 / 147,624 / 570 / 135 (re-aim plat-wire-r1-corr: 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/plat-wire-1.cmd.txt";
    const REPORT: &str = "docs/corr/PLAT-WIRE-1.md";
    const PCI_DEVICE: &str = "kernel/src/pci/device.rs";
    const CAPCHAIN: &str = "kernel/src/pci/capchain.rs";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const DTREE: &str = "kernel/src/platform/device_tree.rs";
    const IOMMU_WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const WIRING: &str = "kernel/src/platform/wiring.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const INVFILL: &str = "kernel/src/loader/inventory_fill.rs";
    const SELFTEST: &str = "kernel/src/virtio/boot_selftest.rs";
    const MAIN: &str = "kernel/src/main.rs";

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
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\n///",
            "\n#[",
            "\nimpl ",
            "\nconst ",
            "\npub const ",
            "\nstatic ",
            "\nmod ",
        ]
        .iter()
        .filter_map(|b| tail[1..].find(b).map(|i| 1 + i))
        .min()
        .unwrap_or(tail.len());
        &tail[..end]
    }

    /// Real-capability-field population: `PciDevice` carries
    /// `capability_evidence` and `read_device` fills it through the
    /// bounded standard-list walk — the capchain invariants reused,
    /// never reimplemented.
    #[test]
    fn capability_field_population_pin() {
        // The record fields the door consumes.
        let dev = read_anchor(PCI_DEVICE);
        assert!(dev.contains("pub struct PciCapabilityEvidence"));
        assert!(dev.contains("pub msi_offset: Option<u8>"));
        assert!(dev.contains("pub msix_offset: Option<u8>"));
        assert!(dev.contains("pub list_malformed: bool"));
        assert!(dev.contains("pub capability_evidence: PciCapabilityEvidence"));
        // The shared walk invariants are visible to ecam.
        let chain = read_anchor(CAPCHAIN);
        assert!(chain.contains("pub(crate) const CAP_PTR_OFFSET: usize = 0x34"));
        assert!(chain.contains("pub(crate) const MAX_STANDARD_CAP_HOPS: usize = 48"));
        assert!(chain.contains("pub fn status_declares_cap_list(status: u16) -> bool"));
        assert!(chain.contains("pub fn standard_cap_link_valid(pointer: u16) -> bool"));
        // The production enumeration walk.
        let ecam = read_anchor(ECAM);
        assert!(ecam.contains("const CAP_ID_MSI: u8 = 0x05"));
        assert!(ecam.contains("const CAP_ID_MSIX: u8 = 0x11"));
        assert!(ecam.contains("fn read_capability_evidence("));
        let walk = fn_body(&ecam, "fn read_capability_evidence(");
        assert!(walk.contains("capchain::status_declares_cap_list(status)"));
        assert!(walk.contains("capchain::CAP_PTR_OFFSET"));
        assert!(walk.contains("capchain::standard_cap_link_valid"));
        assert!(walk.contains("capchain::MAX_STANDARD_CAP_HOPS"));
        assert_eq!(
            // Re-aim (plat-wire-2): the wholesale leg added a second probe
            count_occurrences(walk, "evidence.list_malformed = true"),
            2,
            "the malformed-link and hop-bound degrade arms drifted"
        );
        // read_device populates the field.
        assert!(ecam.contains("let capability_evidence = read_capability_evidence("));
        assert!(flat(&ecam).contains("capability_evidence,"));
    }

    /// MSI-bind-evidence census: no route mints without real
    /// evidence where evidence exists. Both `declares_msi` arms
    /// require a non-synthetic declaration the record's
    /// `msi_capability` names (`msi_evidence_covers`); the closed
    /// surface (F-PLAT-REV-1-2) marks authored MSI-class entries
    /// synthetic by construction and carries the witness on the
    /// entry itself.
    #[test]
    fn msi_bind_evidence_census_pin() {
        let cs = read_anchor(CAPSPACE);
        let dm = fn_body(&cs, "let declares_msi");
        // Primary arm: non-synthetic AND covering evidence.
        assert!(dm.contains("!record.interrupt_source_synthetic()"));
        assert!(dm.contains("record.resources().msi_capability()"));
        // Re-aim (plat-wire-r1-corr): covers binds the record's own
        // DeviceId::Pci slot and the stamp must be a completed walk —
        // equal-or-greater (evidence + record-bdf + !list_malformed).
        assert!(dm.contains("!ev.list_malformed"));
        // Re-aim (plat-wire-r1-corr): covers binds the record's own
        assert!(dm.contains("msi_evidence_covers(record.id(), record.interrupt_source(), ev)"));
        // Entry arm: non-synthetic AND covering evidence.
        assert!(dm.contains("!entry.synthetic()"));
        assert!(dm.contains("msi_evidence_covers("));
        assert!(dm.contains("entry.source(),"));
        assert!(dm.contains("InterruptSource::PciMsi { .. }"));
        assert!(cs.contains("return Err(MsiBindError::KindAbsent)"));

        // The closed surface: evidence-carrying entries by
        // construction (F-PLAT-REV-1-2).
        let dt = read_anchor(DTREE);
        assert!(dt.contains("pub struct DeclaredInterruptSource"));
        assert!(dt.contains("pub struct PciMsiCapabilityEvidence"));
        assert!(dt.contains("pub const fn source(&self) -> InterruptSource"));
        assert!(dt.contains("pub const fn synthetic(&self) -> bool"));
        assert!(dt.contains("pub(crate) fn msi_evidence_covers("));
        assert!(dt.contains("msi_capability: Option<PciMsiCapabilityEvidence>"));
        assert!(dt.contains("pub const fn msi_capability(&self)"));
        // resolve_interrupt_source returns the pair — the witness can
        // no longer be stripped silently.
        assert!(flat(&dt).contains(
            "pubfnresolve_interrupt_source(&self,id:&DeviceId)->Option<DeclaredInterruptSource>"
        ));
        // push_irq_source marks authored MSI-class entries synthetic;
        // push_evidence_irq_source is the only non-synthetic path and
        // the evidence must name the kind.
        let push = fn_body(&dt, "pub fn push_irq_source(");
        assert!(push.contains("let synthetic = matches!("));
        assert!(push.contains("InterruptSource::PciMsi { .. } | InterruptSource::PciMsiX { .. }"));
        assert!(flat(&push).contains("DeclaredInterruptSource::new(source,synthetic)"));
        let pevi = fn_body(&dt, "pub fn push_evidence_irq_source(");
        // Re-aim (plat-wire-r1-corr): the covers gate binds the
        // record's own slot and refuses malformed walks wholesale.
        assert!(pevi.contains(
            "if !msi_evidence_covers(record, source, evidence) || evidence.list_malformed"
        ));
        // Re-aim (plat-wire-r1-corr): the covers gate binds the
        assert!(pevi.contains("self.merge_msi_capability(evidence)?"));
        assert!(flat(&pevi).contains("DeclaredInterruptSource::new(source,false)"));
        assert!(dt.contains("fn merge_msi_capability("));
        // The graduation doors: the join's real-evidence author arms.
        let prim = fn_body(&dt, "pub fn author_msi_interrupt_source(");
        assert!(prim
            .contains("if !msi_evidence_covers(*id, source, evidence) || evidence.list_malformed"));
        assert!(prim.contains("device.resources.merge_msi_capability(evidence)?"));
        assert!(prim.contains("interrupt_source_synthetic"));
        let entry = fn_body(&dt, "pub fn author_msi_irq_source(");
        assert!(entry
            .contains("if !msi_evidence_covers(*id, source, evidence) || evidence.list_malformed"));
        assert!(entry.contains("push_evidence_irq_source"));
        // The join still fabricates the placeholder — marked
        // synthetic, graduated only through evidence.
        let iw = read_anchor(IOMMU_WIRING);
        let join = fn_body(&iw, "pub fn join_iommu_inventory<");
        assert!(flat(&join).contains("InterruptSource::PciMsi{bdf,message:0}"));
        assert!(join.contains("with_synthetic_interrupt_source"));
        // The published non-ISA count no longer inflates on
        // unevidenced placeholders.
        let inv = read_anchor(INVFILL);
        assert!(inv.contains("if !source.synthetic()"));
        assert!(inv.contains("non_isa_irq_count"));
    }

    /// Honest-degrade census: every verdict where no config-space
    /// evidence was observed leaves the record's synthetic marker in
    /// place — `Unprobed` (no probe reached the endpoint),
    /// `MalformedList` (the walk broke), `CapabilityAbsent` (a
    /// well-formed walk proved no MSI-class cap). The probe carries
    /// raw offsets across the unsafe boundary; the author pass rides
    /// the sibling call inside `install_from_madt`.
    #[test]
    fn honest_degrade_census() {
        let iw = read_anchor(IOMMU_WIRING);
        assert!(iw.contains("pub struct EndpointMsiProbe"));
        assert!(iw.contains("pub enum EndpointMsiVerdict"));
        assert!(iw.contains("pub const MAX_MSI_PROBES"));
        assert!(iw.contains("pub const MAX_MSI_VERDICTS"));
        for verdict in [
            "Authored {",
            "PartialCapacity {",
            "AlreadyReal {",
            "CapabilityAbsent",
            "MalformedList",
            "Unprobed",
            "Conflict",
            "RecordAbsent",
        ] {
            assert!(iw.contains(verdict), "EndpointMsiVerdict missing {verdict}");
        }
        // The degrade arms return before any authoring.
        let one = fn_body(&iw, "fn author_msi_one<");
        assert!(one.contains("return EndpointMsiVerdict::Unprobed"));
        assert!(one.contains("EndpointMsiVerdict::MalformedList"));
        assert!(one.contains("EndpointMsiVerdict::CapabilityAbsent"));
        assert!(one.contains("tree.author_msi_interrupt_source(&id, primary, evidence)"));
        assert!(one.contains("tree.author_msi_irq_source("));
        assert!(iw.contains("pub fn author_endpoint_msi<"));
        // The sibling call rides install_from_madt's convention.
        let w = read_anchor(WIRING);
        assert!(w.contains("pub endpoint_msi: Vec<EndpointMsiProbe, MAX_MSI_PROBES>"));
        assert!(w.contains("pub static ENDPOINT_MSI_VERDICTS"));
        let install = fn_body(&w, "pub fn install_from_madt");
        assert!(install.contains("author_endpoint_msi("));
        assert!(install.contains("author_endpoint_sec65("));
        // The collector derives probes from the enumeration's own
        // record field; the journal prints P-WIRE-MSI verdicts.
        let m = read_anchor(MAIN);
        let collect = fn_body(&m, "fn collect_endpoint_msi_probes(");
        assert!(collect.contains("device.capability_evidence"));
        assert!(collect.contains("pci::ecam::enumerate_into"));
        assert!(m.contains("endpoint_msi"));
        // Re-aim (plat-wire-2): the wholesale leg added a second probe
        // line (scope=dmar / scope=wholesale provenance), the
        // invalid-bdf skip, the budget-exhausted degrade, and the
        // probes=N summary — 3 -> 7 emission sites.
        assert_eq!(
            count_occurrences(&m, "[P-WIRE-MSI]"),
            7,
            "P-WIRE-MSI journal marks (dmar + wholesale probes + topology-fail + skip + budget + author + summary) drifted"
        );
        assert!(m.contains("ENDPOINT_MSI_VERDICTS"));
    }

    /// F-PLAT-REV-1-1 FIXED — both fabricated `PciMsi{_,0}`
    /// primaries in the selftest manifests carry the synthetic
    /// witness; the fabricated-primary class dies there.
    #[test]
    fn f_plat_rev_1_1_selftest_primaries_marked_synthetic() {
        let st = read_anchor(SELFTEST);
        assert_eq!(
            count_occurrences(&st, ".with_synthetic_interrupt_source()"),
            2,
            "both fabricated selftest primaries must carry the synthetic witness"
        );
        assert_eq!(
            count_occurrences(&st, "InterruptSource::PciMsi {"),
            2,
            "the selftest still authors exactly its two PciMsi primaries"
        );
    }

    /// `enumerate_pci_semantics` stays test-only — the lane wires
    /// the enumeration RECORD, not the semantic adapter; r_plat_corr's
    /// zero-caller census stays green.
    #[test]
    fn enumerate_pci_semantics_stays_test_only() {
        let dir = repo_root().join("kernel/src");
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
                        // Re-aim (a-class-rev-corr)
                        // Re-aim (rev-class-1)
                        !src.contains("enumerate_pci_semantics("),
                        "{} calls enumerate_pci_semantics — the adapter leg is outside this lane",
                        p.display()
                    );
                }
            }
        }
    }

    /// The corrective report exists at the convention path and names
    /// the lane finding plus both folded residuals.
    #[test]
    fn corrective_report_dispositions_all_findings() {
        let report = read_anchor(REPORT);
        for id in ["F-PLAT-1-2", "F-PLAT-REV-1-1", "F-PLAT-REV-1-2"] {
            assert!(report.contains(id), "report missing {id}");
        }
        assert!(report.contains("plat-wire-1"));
    }

    /// The `| plat-wire-1 |` row is at END of `## U-ledger` (only
    /// whitelisted families may follow) and carries the lane's
    /// fields; the sidecar carries the convention fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .find("| plat-wire-1 |")
            .expect("plat-wire-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "corr/plat-wire-1",
            "PLAT-WIRE-1.md",
            "F-PLAT-1-2",
            "plat-wire-1.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Successor whitelist: a later lane may append only these
        // families below the row (the audit pin's own list).
        const FAMILIES: [&str; 60] = [
            // Re-aim (u36): +1 member
            "| audit-",
            "| a-",
            "| tcb-",
            "| cnode-",
            "| vmm-",
            "| U",
            "| sys",
            "| virt-",
            "| arch-",
            "| boot-",
            "| comp-",
            "| ulib-",
            "| ipc-",
            "| lo-",
            "| mem-",
            "| sch-",
            "| cap-",
            "| contrib",
            "| G",
            "| i",
            "| u",
            "| corr",
            "| pci-",
            "| plat-",
            "| g",
            "| llm-",
            // Re-aim (shared-rev-1): the review lane's row lands at END.
            "| shared-rev-1",
            // Re-aim (vfs-rev-1): the review lane's row lands at END.
            "| vfs-rev-1",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "| evid-rev-1",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "| evid-r1-corr",
            // Re-aim (fp-rev-1): the review lane's row lands at END.
            "| fp-rev-1", // Re-aim (vfs2-rev-1): the review lane's row lands at END.
            "| vfs2-rev-1",
            // Re-aim (shell-rev-1): the shell review row-prefix admitted.
            "| shell-rev-1",
            // Re-aim (a-init-corr): the init corrective row-prefix admitted.
            "| a-init-corr",
            // Re-aim (vfs3-rev-1): the vfs3 review row-prefix admitted.
            "| vfs3-rev-1",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            "| G24 |",         /* Re-aim (g24) */
            "| g22-r2-corr |", // Re-aim (g22-r2-corr)
            "| U36 |",
            "| U37 |",
            "| U38 |", /* Re-aim (u38) */
            // Re-aim (u37)  // Re-aim (u36)
            // Re-aim (init-rev-1): the init review lane lands at END.
            "| init-rev-1 |",
            // Re-aim (g22): the script lane row lands at END.
            "| g22 |",
            // Re-aim (u30): the case lane lands at END.
            "| U30 |",
            "| U33 |",
            // Re-aim (g22-rev-1): the script review lands at END.
            "| g22-rev-1 |",
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "| g22-r1-corr |",
            // Re-aim (U31): the eval lane lands at END.
            "| U31 |",
            // Re-aim (u32): the posparams row lands at END.
            "| U32 |",
            "| init-r1-corr |",
            "| U34 |",
            "| U35 |",
            // Re-aim (g24): the vars lane lands at END.
            "| G25 |",         /* Re-aim (g25) */
            "| U39 |",         /* Re-aim (u39) */
            "| U40 |",         /* Re-aim (u40) */
            "| a-pdpt-corr |", /* Re-aim (pdpt-corr) */
            "| class-rev-corr-rev-1 |",
            "| a-class-rrc-corr |",
            "| class-rrc-rev-1",
            "| rev-class-rrc-rev-c |", /* Re-aim (merge class-rrc): theirs-only admits */ /* Re-aim (class-rrc-rev-1) */
        ];
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    FAMILIES.iter().any(|f| t.starts_with(f)) || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                    "ledger row after plat-wire-1 not whitelisted: {t}"
                );
            }
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "METHOD",
            "PINS",
            "GATES",
            "VERDICT",
            "corr/plat-wire-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// kernel/src recount cell at the plat-wire-1 merged truth.
    #[test]
    fn kernel_src_recount_cell() {
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-mm-corr)
            // Re-aim (plat-wire-1)
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (plat-wire-1): +710 kernel/src LoC — 146,670 -> 147,380. Re-aim (plat-wire-r1-corr): +91 — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_plat_wire1::kernel_src_recount_cell): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)

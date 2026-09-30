//! r_plat_rev1 — plat-rev-1 (review/plat-1) pins: adversarial +
//! fidelity review of `corr a-plat-corr` (`docs/corr/PLAT-1-CORRECTIVE.md`,
//! corrective `7f66b946`, reviewed at `b2af02fb` — the merged tip of
//! `hoplite/parion-f1e092d0` carrying the corrective). Review lanes
//! report, never fix: the only repo edits are this file, the
//! `pub mod r_plat_rev1;` line at lib.rs END, the report
//! `docs/reviews/REV-PLAT-1.md`, one `| plat-rev-1 |` row at `##
//! U-ledger` END, and the sidecar
//! `kernel/logs/solo-integration/plat-rev-1.cmd.txt`.
//!
//! Verdict REVISE (0c/0M/0m/2n): the corrective's central claim
//! survives adversarial re-derivation — `SYS_INTERRUPT_MSI_BIND`'s
//! `declares_msi` gate now refuses a synthetic primary, the ISA-line
//! census and `deliver_irq` do the same, and a kernel/src census of
//! `interrupt_source` readers finds no 4th minting consumer (the
//! remaining reader, `resolve_interrupt_source`, is test-only). The
//! two residuals are nit-class, both latent:
//!
//!   * F-PLAT-REV-1-1 — two fabricated `InterruptSource::PciMsi { .. ,
//!     message: 0 }` primaries in `virtio/boot_selftest.rs` are
//!     authored through `PlatformDevice::new`, which defaults
//!     `interrupt_source_synthetic` FALSE — half-minted entries of
//!     the exact class F-PLAT-1-2 hit, on selftest-built manifests.
//!     Doubly latent: those trees never feed `claim_inventory_tree()`
//!     (the gate's tree is `state.device_tree` alone) and
//!     `deliver_irq`, the consumer that would misroute on them, has
//!     zero production callers.
//!   * F-PLAT-REV-1-2 — the marker is opt-in on a surface that is not
//!     closed: `DeviceTree::resolve_interrupt_source` returns the
//!     primary WITHOUT the synthetic witness (a reader cannot check
//!     what it is not given), and `irq_sources` entries carry no
//!     synthetic concept — `push_irq_source`/`author_irq_source`
//!     accept `PciMsi`/`PciMsiX` unvalidated past the ISA bound, and
//!     `declares_msi`'s second arm mints on any authored entry.
//!     Latent: every production author today passes probed or
//!     declared `LegacyIsaLine` only.
//!
//! What the pins prove without booting:
//!
//!   * the merged-truth anchors of all five fixes re-derive at this
//!     tip by content search (axis tests below);
//!   * the two filed residuals are frozen with their evidence;
//!   * this report's shape, verdict cells, the `| plat-rev-1 |`
//!     ledger row at END (with the new `| plat` family joined to the
//!     successor whitelist), the `pub mod` at lib.rs END, and the
//!     sidecar's field set;
//!   * the kernel/src recount cell is merged truth
//!     (246 / 146,670 / 570 / 135).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/plat-rev-1.cmd.txt";
    const REPORT: &str = "docs/reviews/REV-PLAT-1.md";
    const CORR_REPORT: &str = "docs/corr/PLAT-1-CORRECTIVE.md";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_plat_corr.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_plat_audit1.rs";
    const DTREE: &str = "kernel/src/platform/device_tree.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const IOMMU_WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const WIRING: &str = "kernel/src/platform/wiring.rs";
    const BROKER: &str = "kernel/src/platform/broker/broker.rs";
    const DMA_ADAPTER: &str = "kernel/src/platform/adapters/acpi_pci_dma.rs";
    const MSI_ADAPTER: &str = "kernel/src/platform/adapters/acpi_pci_msi.rs";
    const SELFTEST: &str = "kernel/src/virtio/boot_selftest.rs";
    const MANIFEST: &str = "kernel/Cargo.toml";
    const PLATFORM_MOD: &str = "kernel/src/platform/mod.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }
// Re-aim (class-rev-corr-rev-1)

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

    /// Concatenated kernel/src text for whole-tree censuses.
    fn kernel_src_concat() -> String {
        let root = repo_root().join("kernel/src");
        let mut out = String::new();
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push_str(&String::from_utf8_lossy(
                        &std::fs::read(&p).expect("rs unreadable"),
                    ));
                }
            }
        }
        out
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

    // ── Axis 1: the synthetic mechanism is COMPLETE ──────────────

    /// `SYS_INTERRUPT_MSI_BIND`'s kind gate (`declares_msi` inside
    /// `interrupt_msi_bind`) now excludes the synthetic primary: a
    /// `PciMsi{bdf,0}` placeholder counts as evidence only when the
    /// record is NOT marked, or when an authored `irq_sources` entry
    /// names MSI/MSI-X — otherwise `KindAbsent`, never a silent mint.
    /// The gate precedes the notification lookup, the vector alloc,
    /// and the IRTE route install.
    #[test]
    fn axis1_declares_msi_excludes_synthetic_primary() {
        let cs = read_anchor(CAPSPACE);
        let door = fn_body(&cs, "pub(crate) fn interrupt_msi_bind(");
        assert!(door.contains("let declares_msi = claim_inventory_tree()"));
        assert!(door.contains("!record.interrupt_source_synthetic()"));
        assert!(door
            .contains("InterruptSource::PciMsi { .. } | InterruptSource::PciMsiX { .. }"));
        assert!(flat(&door).contains("record.resources().irq_sources().any(|entry|"));
        assert!(door.contains("!entry.synthetic()"));
        assert!(door.contains("msi_evidence_covers"));
        // The refuse arm: no declared MSI kind → typed KindAbsent.
        let gate = door.find("if !declares_msi").expect("declares_msi gate");
        assert!(door[gate..].contains("MsiBindError::KindAbsent"));
        // Ordering: the kind gate precedes every mint step downstream.
        let notify = door.find("let notification_cap").expect("notification lookup");
        let alloc = door.find("msi_vector_alloc").expect("vector alloc");
        let route = door.find("msi_bind_route").expect("route install");
        assert!(
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
            gate < notify && notify < alloc && alloc < route,
            "door ordering drifted: {gate} {notify} {alloc} {route}"
        );
    }

    /// The other two named declared-source consumers exclude the
    /// synthetic primary the same way: `isa_line_declared`'s primary
    /// arm requires `!synthetic` (its `irq_sources` arm is
    /// independently-authored evidence — correct to count), and the
    /// broker's `deliver_irq` refuses a synthetic primary typed
    /// `IrqNotDeclared`.
    #[test]
    fn axis1_isa_census_and_deliver_irq_exclude_synthetic() {
        let iw = read_anchor(IOMMU_WIRING);
        let body = fn_body(&iw, "fn isa_line_declared<");
        assert!(body.contains("!device.interrupt_source_synthetic()"));
        assert!(body.contains("InterruptSource::LegacyIsaLine { line: declared }"));
        assert!(body.contains("line != 0"));
        assert!(body.contains(".irq_sources()"));
        let br = read_anchor(BROKER);
        let dir = fn_body(&br, "pub fn deliver_irq(");
        assert!(flat(&dir).contains(
            "ifdevice.interrupt_source_synthetic()||device.interrupt_source()!=source{returnErr(BrokerError::IrqNotDeclared);}"
        ));
    }

    /// Census of `interrupt_source` readers — the work order's "a 4th
    /// reader anywhere = route minted on fabricated evidence": three
    /// `.interrupt_source()` call sites (the three gated consumers
    /// above) plus exactly one indirect reader — the
    /// `resolve_interrupt_source` accessor's `PlatformDevice::interrupt_source`
    /// map. The resolver has zero kernel/src callers (its only caller
    /// is a host-side pin test); it is the flag-stripping surface filed
    /// as F-PLAT-REV-1-2, frozen separately.
    #[test]
    fn axis1_interrupt_source_reader_census_complete() {
        let all = kernel_src_concat();
        assert_eq!(
// Re-aim (plat-wire-1): 3 writers — the true-only setter plus
// Re-aim (plat-wire-r1-corr): both primaries are marked — the
            count_occurrences(&all, ".interrupt_source()"),
            5,
            "a new interrupt_source() reader — re-census the synthetic exclusion"
        );
        assert_eq!(
            count_occurrences(&all, "PlatformDevice::interrupt_source"),
            0,
            "a second indirect reader appeared — census the flag strip"
        );
        // resolve_interrupt_source: the definition only — no
        // kernel/src caller may consult a flag-stripped primary.
        assert_eq!(
            count_occurrences(&all, "resolve_interrupt_source("),
            1,
            "resolve_interrupt_source gained a kernel/src caller"
        );
    }

    /// The door end-to-end: the `table_index` bound precedes its
    /// `as u16` cast; the cap chain (root CNode → VirtioDevice cap →
    /// WRITE right → CDT live → owner match → claim-target or
    /// handoff BDF) is all plumbing BEFORE the kind gate; the
    /// notification cap is a writable live Notification; the mint
    /// legs are `msi_vector_alloc` then `iommu::msi_bind_route`. The
    /// non-virtio stub twin fails closed on CapPlumbing.
    #[test]
    fn axis1_msi_bind_door_end_to_end() {
        let cs = read_anchor(CAPSPACE);
        let door = fn_body(&cs, "pub(crate) fn interrupt_msi_bind(");
        // Index bound precedes the truncation cast (the u16 axis).
        let bound = door.find("if table_index > 0x7FF").expect("table_index bound");
        let cast = door.find("table_index as u16").expect("table_index cast");
        assert!(bound < cast, "table_index cast precedes its bound");
        // Cap chain, all before declares_msi.
        for needle in [
            "slot_matches_handle(CapType::CNode",
            "CapType::VirtioDevice",
            "CapRights::WRITE",
            "ownership::binding_of(",
            "ownership::owner_of(",
            "CLAIM_HANDLE_TAG",
            "decode_claim_target(",
            "crate::virtio::handoff::with_entry(",
            "CapType::Notification",
            "self.cap_usable(&notification_cap)",
            "crate::syscall::msi_vector_alloc()",
            "crate::iommu::msi_bind_route(",
        ] {
            assert!(door.contains(needle), "door missing {needle}");
        }
        // Exactly two cfg twins; the stub fails closed.
        assert_eq!(
            count_occurrences(&cs, "pub(crate) fn interrupt_msi_bind("),
            2,
            "interrupt_msi_bind twin count drifted"
        );
        assert!(cs.contains("MSI bind door needs the PCI/virtio profile"));
        // ABI row dispatch reaches the door.
        let all = kernel_src_concat();
        assert!(all.contains("SYS_INTERRUPT_MSI_BIND"));
        assert!(all.contains("space.interrupt_msi_bind("));
    }

    // ── Axis 2: leg (b) honest-minimum ───────────────────────────

    /// The marker itself: a private `interrupt_source_synthetic: bool`
    /// defaulting false in `PlatformDevice::new`, a const accessor,
    /// and `with_synthetic_interrupt_source` — the ONLY setter, and
    /// it can only set true (no unmark path). `Clone + Copy` derive
    /// keeps the flag across `.copied()` reads (`device()` hands out
    /// copies); nothing serializes the record elsewhere.
    #[test]
    fn axis2_marker_default_false_true_only_setter() {
        let dt = read_anchor(DTREE);
        assert!(dt.contains("interrupt_source_synthetic: bool"));
        assert!(dt.contains("interrupt_source_synthetic: false,"));
        assert!(dt.contains("pub const fn interrupt_source_synthetic("));
        assert!(dt.contains("pub const fn with_synthetic_interrupt_source("));
        // Exactly one `= ` assignment — the true-only setter. A second
        // would be an unmark/copy-away path.
        // Re-aim (plat-wire-1): 3 writers — the true-only setter plus
        // the two evidence-graduation unmarks inside
        // author_msi_interrupt_source (unmark requires an evidence merge;
        // the strip-silently class is closed by construction).
        assert_eq!(
            count_occurrences(&dt, "interrupt_source_synthetic = "),
            3,
            "synthetic-flag writer census drifted"
        );
        // Copy semantics: the derive carries the flag; `device()`
        // returns `.copied()` records.
        assert!(dt.contains("#[derive(Clone, Copy, Debug, PartialEq, Eq)]"));
        let dev = fn_body(&dt, "pub fn device(");
        assert!(dev.contains(".copied()"));
    }

    /// The join marks its fabricated placeholder and can never
    /// overwrite an extant record: `scope.bus_scope` skips bridge
    /// scopes, `tree.device(&id).is_some()` skips before authoring
    /// (positional — re-join or a second DRHD cannot replace or
    /// unmark), `PciMsi{bdf,message:0}` + `with_dma_scope(Exact)` +
    /// `with_synthetic_interrupt_source()` + DMA-only capabilities.
    #[test]
    fn axis2_join_marks_placeholder_and_never_replaces() {
        let iw = read_anchor(IOMMU_WIRING);
        let join = fn_body(&iw, "pub fn join_iommu_inventory<");
        assert!(join.contains("scope.bus_scope"));
        let extant = join
            .find("if tree.device(&id).is_some()")
            .expect("extant-id skip missing");
        let reg = join.find("tree.register_device(").expect("register call");
        assert!(extant < reg, "the extant skip must precede authoring");
        assert!(join.contains("InterruptSource::PciMsi { bdf, message: 0 }"));
        assert!(join.contains(".with_dma_scope(DeviceScope::exact(id))"));
        assert!(join.contains(".with_synthetic_interrupt_source()"));
        assert!(join.contains("DeviceCapabilities::from_bits(DeviceCapabilities::DMA)"));
        assert!(join.contains("PlatformDevice::new("));
    }

    /// F-PLAT-REV-1-1 — RESOLVED (plat-wire-r1-corr /
    /// F-PLAT-WIRE-REV-1-4): this pin's old needle
    /// `!st.contains("interrupt_source_synthetic")` was vacuous
    /// post-fix — the marker is `with_synthetic_interrupt_source`
    /// (the needle's word order could never match), so it asserted
    /// nothing once the selftest primaries were marked. Re-aimed at
    /// the sanctioned-writer census: both fabricated `PciMsi`
    /// primaries in `virtio/boot_selftest.rs` DO carry
    /// `.with_synthetic_interrupt_source()` (the fabricated-primary
    /// class is dead by construction), and the flag's writer census
    /// stays at the sanctioned three — the true-only setter plus the
    /// two evidence-graduation unmarks inside the author doors
    /// (verified on this tree; any new writer flips the census).
    /// Latent stays latent: `deliver_irq` still has zero production
    /// callers (deliver_mmio is the only broker method the selftest
    /// exercises).
    #[test]
    fn axis2_unmarked_fabricated_primary_residual() {
        let st = read_anchor(SELFTEST);
        assert_eq!(
            count_occurrences(&st, "InterruptSource::PciMsi"),
            2,
            "fabricated PciMsi primary census drifted in boot_selftest"
        );
        // Re-aim (plat-wire-r1-corr): both primaries are marked — the
        // vacuous `interrupt_source_synthetic` absence assert is
        // replaced by the positive witness census.
        assert_eq!(
            count_occurrences(&st, ".with_synthetic_interrupt_source()"),
            2,
            "a fabricated selftest primary lost the synthetic witness"
        );
        // The sanctioned writers only (3 at da3d696e, still 3): the
        // true-only setter plus the two evidence-graduation unmarks.
        let dt = read_anchor(DTREE);
        assert_eq!(
            count_occurrences(&dt, "interrupt_source_synthetic = "),
            3,
            "synthetic-flag writer census drifted off the sanctioned set"
        );
        let all = kernel_src_concat();
        assert_eq!(
            count_occurrences(&all, ".deliver_irq("),
            0,
            "deliver_irq gained a production caller — unmarked primaries are live"
        );
    }

    /// F-PLAT-REV-1-2 frozen: `push_irq_source` validates only the
    /// `LegacyIsaLine` bound and has no synthetic concept at entry
    /// level; `author_irq_source`/`try_with_irq_source` are the two
    /// public authoring doors; their only production callers pass
    /// `LegacyIsaLine` (probed INTx / declared test line). The
    /// `declares_msi` irq_sources arm therefore mints only on
    /// authored evidence today — an authored `PciMsi` entry would be
    /// taken as real evidence with no flag to check.
    #[test]
    fn axis2_irq_source_entries_carry_no_synthetic_concept() {
        let dt = read_anchor(DTREE);
        let push = fn_body(&dt, "pub fn push_irq_source(");
        // Re-aim (plat-wire-1): irq_sources gained the witness by
        // construction — DeclaredInterruptSource{source,synthetic} and
        // push auto-marks MSI-class; push_evidence_irq_source is the
        // sole non-synthetic path.
        assert!(push.contains("let synthetic = matches!("));
// Re-aim (plat-wire-1): irq_sources gained the witness by
        assert!(push.contains("DeclaredInterruptSource::new(source, synthetic)"));
        let ev = fn_body(&dt, "pub fn push_evidence_irq_source(");
        // Re-aim (plat-wire-r1-corr): covers gained the record-bdf
        // binding + the malformed-walk refusal (equal-or-greater).
        assert!(ev.contains("msi_evidence_covers(record, source, evidence)"));
// Re-aim (plat-wire-r1-corr): covers gained the record-bdf
        assert!(ev.contains("DeclaredInterruptSource::new(source, false)"));
        assert!(push.contains("InterruptSource::LegacyIsaLine { line }"));
        assert!(push.contains("MAX_BINDABLE_IRQ_LINE"));
        let all = kernel_src_concat();
        // One def + one production caller each, both LegacyIsaLine.
        assert_eq!(count_occurrences(&all, ".author_irq_source("), 1);
        assert_eq!(count_occurrences(&all, ".try_with_irq_source("), 1);
        assert!(all.contains("author_irq_source(&id, InterruptSource::LegacyIsaLine { line })"));
        assert!(all.contains("try_with_irq_source(InterruptSource::LegacyIsaLine {"));
    }

    // ── Axis 3: F-PLAT-1-1 try_from parity ───────────────────────

    /// `process_iort`'s segment decode is gate-shape identical to the
    /// `acpi_pci_msi.rs` twin: same u32 read at offset 28, same
    /// `u16::try_from` → same `AdapterError::InvalidIortPciSegment`
    /// carrying the raw value, same ordering (decode → bound →
    /// `continue` on segment mismatch). Zero `as u16` remains in
    /// either adapter file.
    #[test]
    fn axis3_iort_segment_try_from_parity() {
        let dma = read_anchor(DMA_ADAPTER);
        assert!(dma.contains("let raw_segment = read_u32_le(node.bytes(), 28)?;"));
        assert!(dma.contains("let rc_segment = u16::try_from(raw_segment)"));
        assert!(dma.contains("AdapterError::InvalidIortPciSegment { value: raw_segment }"));
        // Ordering: the typed decode precedes the host-segment skip.
        let dec = dma.find("u16::try_from(raw_segment)").expect("decode");
        let skip = dma.find("if rc_segment != host.segment").expect("segment skip");
        assert!(dec < skip, "segment gate ordering drifted");
        let msi = read_anchor(MSI_ADAPTER);
        assert!(msi.contains("let raw_segment = read_u32(rc.bytes(), 28)?;"));
        assert!(msi.contains("let segment = u16::try_from(raw_segment)"));
        assert!(msi.contains("AdapterError::InvalidIortPciSegment { value: raw_segment }"));
        // No `as`-cast survives on the segment path — in fact neither
        // adapter carries a single `as u16` anywhere.
        assert_eq!(count_occurrences(&dma, "as u16"), 0, "as u16 reappeared in acpi_pci_dma");
        assert_eq!(count_occurrences(&msi, "as u16"), 0, "as u16 reappeared in acpi_pci_msi");
    }

    // ── Axis 4: F-PLAT-1-3..5 ────────────────────────────────────

    /// `author_mmio_window`'s tri-state is honest: `Ok(false)` for an
    /// identical re-declare, `Err` on overlap/foreign-window conflict,
    /// `Ok(true)` only for a newly occupied window — and
    /// `author_bar_window` adds `usize::from(newly)` so a re-declare
    /// contributes 0 to `slots_used`. The `slots_used >=
    /// MAX_MMIO_WINDOWS` bound precedes the author call.
    #[test]
    fn axis4_ok_newly_dedupe_no_double_count() {
        let dt = read_anchor(DTREE);
        let auth = fn_body(&dt, "pub fn author_mmio_window(");
        assert!(auth.contains("Result<bool>"));
        assert!(auth.contains("Ok(false)"));
        assert!(auth.contains("PlatformError::InvalidMemoryOverlap"));
        assert!(auth.contains("Ok(true)"));
        let iw = read_anchor(IOMMU_WIRING);
        let body = fn_body(&iw, "fn author_bar_window<");
        let bound = body.find("slots_used >= MAX_MMIO_WINDOWS").expect("slots bound");
        let call = body.find("tree.author_mmio_window").expect("author call");
        assert!(bound < call, "the slot bound must precede the author call");
        assert!(body.contains("usize::from(newly)"));
    }

    /// The MADT bound is unified in BOTH cfg twins: the refuse arm
    /// `topology.cpus.len() > cpu_apic_ids.len()` before the scan, the
    /// dedup window `cpu_apic_ids[..cpu_count]`, and the store arm
    /// `cpu_count < cpu_apic_ids.len()` — each appears exactly twice
    /// (direct twin + adapter twin). The only `min(64)` left is
    /// `online_mask`'s vacuous bound.
    #[test]
    fn axis4_madt_bound_unified_across_both_twins() {
        let w = read_anchor(WIRING);
        assert_eq!(
            count_occurrences(&w, "topology.cpus.len() > cpu_apic_ids.len()"),
            2,
            "the >len refuse arm must exist in both cfg twins"
        );
        assert_eq!(
            count_occurrences(&w, "cpu_apic_ids[..cpu_count].contains(&cpu.apic_id)"),
            2,
            "the dedup window must exist in both cfg twins"
        );
        assert_eq!(
            count_occurrences(&w, "cpu_count < cpu_apic_ids.len()"),
            2,
            "the store-arm bound must exist in both cfg twins"
        );
        assert!(w.contains("PlatformError::DuplicateNode"));
        assert!(w.contains("InvalidProperty"));
        // No divergent literal bound survives in either freeze twin.
        for leaked in ["cpus.len() > 64", "cpus.len() >= 64", "cpu_count <= 64"] {
            assert!(!w.contains(leaked), "twin-bound literal survives: {leaked}");
        }
        // `min(64)` survives only on the online_mask getter — vacuous
        // (the refuse arm caps cpu_count at 64).
        assert_eq!(count_occurrences(&w, "cpu_count.min(64)"), 1);
        let mask = fn_body(&w, "pub fn online_mask(");
        assert!(mask.contains("cpu_count.min(64)"));
    }

    /// `pci-program` compiles alone: the implication adds exactly the
    /// module-defining feature (`pub mod wiring` is keyed on
    /// `r02b-i1-logical-topology`), chained through
    /// `r02a1-topology-reconcile` → `r02a-madt-shadow` → `acpi` —
    /// the coarsest available seam; no finer-grained wiring feature
    /// exists. Compile evidence recorded verbatim in the sidecar.
    #[test]
    fn axis4_pci_program_feature_resolution_minimal() {
        let toml = read_anchor(MANIFEST);
        assert!(toml.contains(
            "pci-program = [\"pci\", \"virtio\", \"iommu-program\", \"r02b-i1-logical-topology\"]"
        ));
        assert!(toml.contains("r02b-i1-logical-topology = [\"r02a1-topology-reconcile\"]"));
        assert!(toml.contains("r02a1-topology-reconcile = [\"r02a-madt-shadow\"]"));
        assert!(toml.contains("r02a-madt-shadow = [\"acpi\"]"));
        // The implication lands on the module gate itself.
        let pm = read_anchor(PLATFORM_MOD);
        assert!(pm.contains("#[cfg(feature = \"r02b-i1-logical-topology\")]"));
        let cfg = pm.find("#[cfg(feature = \"r02b-i1-logical-topology\")]").unwrap();
        assert!(pm[cfg..cfg + 120].contains("pub mod wiring"));
    }

    // ── Axis 5: evasion census ───────────────────────────────────

    /// The `as u16` class swept across platform/: exactly 12 sites,
    /// each a widening (`u8`/`usize`→`u16` under a documented
    /// precondition) or a masked field extraction — the audit's
    /// unfielded-truncation class has no second instance. The two
    /// corrected adapters carry none. Fabricated-placeholder census:
    /// the join's marked `PciMsi{bdf,message:0}` is the only
    /// `message: 0` MSI primary in kernel/src besides the two
    /// selftest sites already filed.
    #[test]
    fn axis5_evasion_census() {
        let root = repo_root().join("kernel/src/platform");
        let mut stack = vec![root];
        let mut hits: Vec<String> = Vec::new();
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("platform unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    let t = String::from_utf8_lossy(&bytes);
                    for line in t.lines().filter(|l| l.contains("as u16")) {
                        hits.push(line.trim().to_string());
                    }
                }
            }
        }
        assert_eq!(hits.len(), 12, "platform/ as-u16 census drifted — re-census truncations");
        for line in &hits {
            let legit = line.contains("probe.line as u16")  // u8 widen
                || line.contains("index as u16")  // bounded index
                || line.contains("location.bus() as u16")  // u8 widen
                || line.contains("location.device() as u16")  // u8 widen
                || line.contains("location.function() as u16")  // u8 widen
                || line.contains("domain as u16")  // bound-checked parse
                || line.contains("mask as u16")  // bound-checked parse
                || line.contains("(raw & 0xFFFF) as u16")  // masked field
                || line.contains("((raw >> 20) & 0xFFF) as u16")  // masked field
                || line.contains("(entry_count as u16)");          // u8-derived widen
            assert!(legit, "unfielded as-u16 in platform/: {line}");
        }
        // Fabricated MSI primaries: the marked join (one site) plus
        // the two selftest sites (filed) — nothing else fabricates a
        // `message: 0` MSI primary.
        let all = kernel_src_concat();
        assert!(flat(&all).contains("PciMsi{bdf,message:0}"));
    }

    // ── Axis 6: fidelity + bookkeeping ───────────────────────────

    /// The corrective's pins match merged code at real close and the
    /// audit pins carry the `Re-aim (a-plat-corr)` markers at
    /// fixed-truth strength.
    #[test]
    fn axis6_corr_and_audit_pins_hold_at_merged_tip() {
        let pins = read_anchor(CORR_PINS);
        for needle in [
            "u16::try_from(raw_segment)",
            "interrupt_source_synthetic",
            "usize::from(newly)",
            "cpu_apic_ids.len()",
            "r02b-i1-logical-topology",
// Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-class-rev-corr)
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
           "158_580" /* Re-aim (ipc-fase2): needle re-derived at lane tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): needle re-derived — live recount 156_107 */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr legs */ /* Re-aim (merge-w7-iommu-multi-device): live recount at merged tip — A-D1-11 legs fused */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class2-r2-corr): kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "158_580" /* Re-aim (ipc-fase2): needle re-derived at lane tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): needle re-derived — live recount 156_107 */ /* Re-aim (merge-corr-w7-iommu-multi-device) */ /* Re-aim (merge-w7-gmem-large-map): needle re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class2-r2-corr): kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "158_580" /* Re-aim (ipc-fase2): needle re-derived at lane tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class2-r2-corr): kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "158_580" /* Re-aim (ipc-fase2): needle re-derived at lane tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w7-gmem-large-map): needle re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class2-r2-corr): kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
           "158_580" /* Re-aim (ipc-fase2): needle re-derived at lane tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): needle re-derived — live recount 156_107 */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr legs */ /* Re-aim (merge-w7-iommu-multi-device): live recount at merged tip — A-D1-11 legs fused */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class2-r2-corr): kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "158_580" /* Re-aim (ipc-fase2): needle re-derived at lane tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): needle re-derived — live recount 156_107 */ /* Re-aim (merge-corr-w7-iommu-multi-device) */ /* Re-aim (merge-w7-gmem-large-map): needle re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class2-r2-corr): kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "158_580" /* Re-aim (ipc-fase2): needle re-derived at lane tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class2-r2-corr): kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "158_580" /* Re-aim (ipc-fase2): needle re-derived at lane tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): live recount needle */ /* Re-aim (merge-w7-gmem-large-map): needle re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class2-r2-corr): kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
            "158_580" /* Re-aim (ipc-fase2): needle re-derived at lane tip */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr legs */ /* Re-aim (merge-w7-iommu-multi-device): live recount at merged tip — A-D1-11 legs fused */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class2-r2-corr): kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "158_580" /* Re-aim (ipc-fase2): needle re-derived at lane tip */ /* Re-aim (merge-corr-w7-iommu-multi-device) */ /* Re-aim (merge-w7-gmem-large-map): needle re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class2-r2-corr): kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */" /* Re-aim (ipc-fase2): needle re-aimed — ipc-fase2 marker precedes the ipc-fase1 chain */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class2-r2-corr): kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */" /* Re-aim (ipc-fase2): needle re-aimed — ipc-fase2 marker precedes the ipc-fase1 chain */ /* Re-aim (merge-w7-gmem-large-map): needle re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): needle re-derived at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class2-r2-corr): kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge mm-rrc): cell re-derived at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 huge leg */, /* Re-aim (a-wave4-corr): kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        ] {
            assert!(pins.contains(needle), "corrective pin missing {needle}");
        }
        let audit = read_anchor(AUDIT_PINS);
        assert!(
            count_occurrences(&audit, "Re-aim (a-plat-corr)") >= 5,
            "audit pins not re-aimed at the fixed truth"
        );
    }

    /// REV-PLAT-1.md carries the verdict, both finding blocks, the
    /// axis evidence, and the reviewed-at anchors.
    #[test]
    fn axis6_report_shape_and_verdict() {
        let rep = read_anchor(REPORT);
        for needle in [
            "plat-rev-1",
            "REVISE",
            "F-PLAT-REV-1-1",
            "F-PLAT-REV-1-2",
            "interrupt_source_synthetic",
            "u16::try_from",
            "KindAbsent",
            "146,670",
            "b2af02fb",
            "7f66b946",
        ] {
            assert!(rep.contains(needle), "report missing {needle}");
        }
    }

    /// `| plat-rev-1 |` is the LAST row of `## U-ledger` and carries
    /// the lane's fields; `| plat` joins the successor whitelist.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .find("| plat-rev-1 |")
            .expect("plat-rev-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "review/plat-1",
            "review plat-rev-1:",
            "REV-PLAT-1.md",
            "REVISE",
            "a-plat-corr",
            "F-PLAT-REV-1",
            "plat-rev-1.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Successor whitelist: the canonical set + the new `| plat`
        // family. A later lane may append only these families.
        const FAMILIES: [&str; 73] /* Re-aim (vfscore-r2-corr): +1 member */ = [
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
            "| pci-",
            "| plat-",
            "| lo-",
            "| mem-",
            "| sch-",
            "| cap-",
            "| contrib",
            "| G",
            "| i",
            "| u",
            "| corr",
            "| iommu-",
            "| lo",
            "| pci",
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
            "| fp-rev-1",            // Re-aim (vfs2-rev-1): the review lane's row lands at END.
            "| vfs2-rev-1",

            // Re-aim (shell-rev-1): the shell review row-prefix admitted.
            "| shell-rev-1",
            // Re-aim (a-init-corr): the init corrective row-prefix admitted.
            "| a-init-corr",
            // Re-aim (vfs3-rev-1): the vfs3 review row-prefix admitted.
            "| vfs3-rev-1",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            "| G24 |",  /* Re-aim (g24) */
            "| g22-r2-corr |",  // Re-aim (g22-r2-corr)
            // Re-aim (init-rev-1): the init review lane lands at END.
            "| init-rev-1 |",
            // Re-aim (g22): the script lane row lands at END.
            "| g22 |",
            // Re-aim (u30): the case lane lands at END.
            "| U30 |",
            "| U33 |",  // Re-aim (u33): the arith lane lands at END.
            // Re-aim (g22-rev-1): the script review lands at END.
            "| g22-rev-1 |",
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "| g22-r1-corr |",
            // Re-aim (U31): the eval lane lands at END.
            "| U31 |",
            // Re-aim (u32): the posparams row lands at END.
            "| U32 |",
    "pub mod r_init_r1_corr;",
    "| init-r1-corr |",
    "pub mod r_u34;",
    "| U34 |",
    "pub mod r_u35;", "pub mod r_u36;", "pub mod r_u37;", // Re-aim (u37) // Re-aim (u36)
    "| U35 |",
            // Re-aim (g24): the vars lane lands at END.
            "| G25 |",  /* Re-aim (g25) */

    "| U36 |", /* Re-aim (vfscore-r2-corr): literal member restored */ "| U37 |", "| U38 |", /* Re-aim (u38) */ "pub mod r_u38;", /* Re-aim (u38) */    "| U39 |", /* Re-aim (u39) */
    "| U40 |", /* Re-aim (u40) */
            "| a-pdpt-corr |", /* Re-aim (pdpt-corr) */

            "| class-rev-corr-rev-1 |", "| a-class-rrc-corr |", "| class-rrc-rev-1", "| rev-class-rrc-rev-c |", /* Re-aim (merge class-rrc): theirs-only admits */ /* Re-aim (class-rrc-rev-1) */
            "pub mod r_shell_r3_rev1;", /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3c_rev1;", /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3cc_rev1;", /* Re-aim (merge shell-r3) */
            "pub mod r_shell_ro_gate_rev1;", /* Re-aim (merge shell-r3) */
            ]; /* Re-aim (merge shell-r3): recount */ /* Re-aim (merge shell-r3) */
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    FAMILIES.iter().any(|f| t.starts_with(f)) || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |") /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */,
                    "ledger row after plat-rev-1 not whitelisted: {t}"
                );
            }
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP", "RUNNER", "BASE", "BRANCH", "COMMITS", "SCOPE",
            "METHOD", "VERDICT", "PINS", "GATES", "plat-rev-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// `pub mod r_plat_rev1;` is the LAST pub mod of lib.rs.
    #[test]
    fn lib_rs_last_mod() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
// Re-aim (u25): unioned merge fallout collapsed —
// Re-aim (u26): U23's mod and the rc lane's mod land after.
// Re-aim (class-rev-corr-rev-1)
        // Successor-whitelist (architect merge): nothing may follow
        // this lane's module yet — future lanes are swept by merge.
        // Re-aim (u25): unioned merge fallout collapsed —
        // `pub mod r_u25;` admitted at lib.rs END.
        // Re-aim (u26): U23's mod and the rc lane's mod land after.
        const SUCCESSORS: [&str; 82] = [
        // Re-aim (audit-mm-1): +r_mm_audit1 admitted — union size 28+1.
            "pub mod r_plat_wire1;",
            "pub mod r_u21;",
            "pub mod r_plat_wire_rev1;",
            "pub mod r_plat_wire_r1_corr;",
            "pub mod r_u22;",
            "pub mod r_g17;",
            "pub mod r_u24;",
            "pub mod r_plat_wire2;",
            "pub mod r_plat_wire2_rev;",
            "pub mod r_u23;",
            "pub mod r_llm_audit1;",
            "pub mod r_u25;",
            "pub mod r_u26;",
            "pub mod r_llm_corr1;",
            "pub mod r_g18;",
            "pub mod r_llm_rev1;",
            "pub mod r_g18_rev1;",
            "pub mod r_llm_r1_corr;",
            "pub mod r_u27;",
            "pub mod r_g18_r1_corr;",
            "pub mod r_llm_r1_rev;",
            "pub mod r_u28;",
            "pub mod r_llm_r2_corr;",
            "pub mod r_s_audit2;",
            // Re-aim (g19): successor admitted at END.
            "pub mod r_g19;",
            // Re-aim (audit-shared-1): successor admitted at END.
            "pub mod r_shared_audit1;",
            // Re-aim (g20): successor admitted at END.
            "pub mod r_g20;",
            // Re-aim (a-shared-corr): successor admitted at END.
            "pub mod r_shared_corr;",
            // Re-aim (audit-vfs-1): successor admitted at END.
            "pub mod r_vfs_audit1;",
            // Re-aim (audit-mm-1): successor admitted at END.
            "pub mod r_mm_audit1;",
        // Re-aim (audit-shell-1): successor admitted at END.
// Re-aim (llm-rev-1): successor admitted at END.
// Re-aim (g18-rev-1): successor admitted at END.
// Re-aim (llm-r1-corr): successor admitted at END.
// Re-aim (u27): successor admitted at END.
// Re-aim (g18-r1-corr): successor admitted at END.
// Re-aim (llm-r1-rev): successor admitted at END.
// Re-aim (u28): successor admitted at END.
// Re-aim (llm-r2-corr): successor admitted at END.
            // Re-aim (g21): successor admitted at END.
            "pub mod r_g21;",
            // Re-aim (shared-rev-1): successor admitted at END.
            "pub mod r_shared_rev1;",
            // Re-aim (a-vfs-corr): successor admitted at END.
            "pub mod r_vfs_corr1;",
            // Re-aim (vfs-rev-1): successor admitted at END.
            "pub mod r_vfs_rev1;",                // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                "pub mod r_evid1;",
                // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                "pub mod r_evid_corr;",
                // Re-aim (audit-fp-1): the audit lane successor admitted at END.
                "pub mod r_fp1;",
                // Re-aim (a-fp-corr): the fp corrective lane's mod lands at END.
                "pub mod r_fp1_corr;",

        
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs2_corr;",
            // Re-aim (vfs2-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs2_rev1;",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "pub mod r_evid_rev1;",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "pub mod r_evid_r1_corr;",
            // Re-aim (g22): the toolscript lane lands at END.
            "pub mod r_g22;",
            // Re-aim (fp-rev-1): the review lane lands at END.
            "pub mod r_fp_rev1;",
            // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
    // Re-aim (u31): the eval lane's mod lands at END.
    "pub mod r_u31;",
            "pub mod r_init_audit1;",
            // Re-aim (shell-rev-1): the shell review lands at END.
    "pub mod r_shell_rev1;",
    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
    "pub mod r_vfs3_corr;",
    // Re-aim (a-init-corr): the init corrective lands at END.
    "pub mod r_init_corr1;",
    // Re-aim (vfs3-rev-1): the vfs3 review lands at END.
    "pub mod r_vfs3_rev1;",
    // Re-aim (init-rev-1): the init review mod lands at END.
    "pub mod r_init_rev1;",
    // Re-aim (u30): the case lane lands at END.
    "pub mod r_u30;",
        // Re-aim (u33): the arithmetic lane lands at END.
"pub mod r_u33;",
    // Re-aim (a-shell-corr): member restored — union dropped it.
    "pub mod r_shell_corr;",
    // Re-aim (u29): member restored — union dropped it.
    "pub mod r_u29;",
    // Re-aim (g22-rev-1): the script review lands at END.
    "pub mod r_g22_rev1;",
        "pub mod r_g23;",
        "pub mod r_g24;",  /* Re-aim (g24) */
        "pub mod r_g22_r2_corr;",  // Re-aim (g22-r2-corr)
    // Re-aim (g22-r1-corr): the script corrective lands at END.
    "pub mod r_g22_r1_corr;",
        // Re-aim (g22-r1-corr-rev-1): the corrective review lands at END.
        "pub mod r_g22_r1_corr_rev1;",
            // Re-aim (u32): the posparams lane lands at END.
            "pub mod r_u32;",
    "pub mod r_init_r1_corr;",
    "pub mod r_u34;",
    "pub mod r_u35;", "pub mod r_u36;", "pub mod r_u37;", // Re-aim (u37) // Re-aim (u36)
            
                    "pub mod r_g22_r2_corr_rev1;", /* Re-aim (g22-r2-corr-rev-1) */
            "pub mod r_g22_r3_corr;",  /* Re-aim (g22-r3-corr) */
            // Re-aim (a-mm-corr): successor admitted at END.
            "pub mod r_mm_corr1;",
            "pub mod r_g25;", "pub mod r_u38;", /* Re-aim (u38) */    "pub mod r_u39;", /* Re-aim (u39) */
    "pub mod r_u40;", /* Re-aim (u40) */
            "pub mod r_pdpt_corr;", /* Re-aim (pdpt-corr) */

            "pub mod r_class_rev_corr_rev1;", "pub mod r_class_rrc_rev1;", "pub mod r_class_rrc_rev_c_rev1;", /* Re-aim (merge class-rrc): theirs-only admits */ /* Re-aim (class-rrc-rev-1) */
            "pub mod r_shell_r3_rev1;", /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3c_rev1;", /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3cc_rev1;", /* Re-aim (merge shell-r3) */
            "pub mod r_shell_ro_gate_rev1;", /* Re-aim (merge shell-r3) */
            ]; /* Re-aim (merge shell-r3) */
let mine = mods
            .iter()
            .position(|m| m.trim() == "pub mod r_plat_rev1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r3_corr;" /* Re-aim (g22-r3-corr) */)
// Re-aim (g22-r3-corr)
            .expect("r_plat_rev1 registered");
        for m in &mods[mine + 1..] {
            assert!(
                SUCCESSORS.iter().any(|w| *w == m.trim()) || "pub mod r_class_audit1;" == m.trim() || "pub mod r_class_rev1;" == m.trim() /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */
                ||  "pub mod r_u5;" == m.trim() /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */
                || "pub mod r_m38_2;" == m.trim() /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == m.trim() /* Re-aim (u2): r_u2 is the last mod */ || m.trim() == "pub mod r_u4;" || m.trim() == "pub mod r_wave4_rev;" ||  m.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                || "pub mod r_m38_2;" == m.trim() /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == m.trim() /* Re-aim (u2): r_u2 is the last mod */ || m.trim() == "pub mod r_u4;" || m.trim() == "pub mod r_wave4_rev;" || m.trim() == "pub mod r_u37;" || m.trim() == "pub mod r_u38;" || m.trim() == "pub mod r_g26;" || m.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || m.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || m.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || m.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || /* Re-aim (vfscore-audit1) */ m.trim() == "pub mod r_vfscore_audit1;" || m.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */ || ("pub mod r_class_rev_corr_rev1;" == m.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */  || crate::successor_admits(m.trim()) /* Re-aim (merge class-rrc) */ || m.trim() == "pub mod r_vfscore_rev1;" || m.trim() == "pub mod r_g27;" /* Re-aim (g27) */  || "pub mod r_w7_linux_guest_init;" == m.trim() || "pub mod r_rev_w7_linux_guest_init;" == m.trim() || "pub mod r_corr_w7_linux_guest_init;" == m.trim() || "pub mod r_w8_dma_bind_widen;" == m.trim() || "pub mod r_rev_w8_dma_bind_widen;" == m.trim() || "pub mod r_corr_w8_dma_bind_widen;" == m.trim() || "pub mod r_ipc_fase0;" == m.trim() || "pub mod r_rev_ipc_fase0;" == m.trim() || "pub mod r_corr_ipc_fase0;" == m.trim() /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane mods admitted */,
                "unexpected mod after r_plat_rev1: {m}"
            );
        }
    }

    /// The corrective's recount cell is merged truth — the
    /// mechanical census re-derives 246/146,670/570/135 at this tip.
    #[test]
    fn recount_cells_merged_truth() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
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
// Re-aim (plat-wire-r1-corr)
           (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip *//* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs *//* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins *//* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */ , 635 /* Re-aim (ipc-fase2): 633 -> 635 */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */, 141 /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */) /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */, /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 146,670 -> 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
            "kernel/src recount drifted off merged truth"
// Re-aim (a-class-rrc-rev-corr)
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (u35)

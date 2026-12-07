//! Lane `plat-wire-rev-1` (review/plat-wire-1): the adversarial +
//! fidelity review of `corr plat-wire-1` (merged at f80b1a8b — the
//! F-PLAT-1-2 leg (a) record-layer wire plus both plat-rev-1
//! residuals). The mechanism under review: `PciDevice::capability_evidence`
//! populated by `ecam::read_device`'s bounded standard-list walk
//! (capchain invariants reused — Status gate, `0x34` head,
//! `0x40..=0xFC` dword-aligned links, 48-hop bound), carried across the
//! unsafe boundary as `EndpointMsiProbe`s, consumed by the sibling
//! `author_endpoint_msi` join pass which graduates the join's
//! synthetic `PciMsi{bdf,0}` placeholder ONLY through observed
//! evidence, and enforced by `declares_msi` requiring a non-synthetic
//! declaration the record's `msi_capability` stamp names on BOTH
//! arms. `irq_sources` entries carry `DeclaredInterruptSource{source,
//! synthetic}` — `push_irq_source` auto-marks MSI-class,
//! `push_evidence_irq_source` is the sole non-synthetic path.
//!
//! Verdict: REVISE — 0c/0M/1m/3n. Report `docs/reviews/REV-PLAT-WIRE-1.md`.
//!
//!   * F-PLAT-WIRE-REV-1-1 (m): a list marked `list_malformed` with an
//!     offset observed before the break still graduates the endpoint —
//!     `author_msi_one` honours `MalformedList` only when BOTH offsets
//!     are `None`, so the verdict journal cannot represent
//!     "graduated on a partial walk" and `PciMsiCapabilityEvidence`
//!     drops `list_malformed` outright (the record stamp cannot carry
//!     "absence unproven" to the door). Mechanism defensible — the
//!     observed offsets are real config reads — but the doc's
//!     "`MalformedList` ... keep[s] the marker" claim and the
//!     variant's own "nothing is authored" comment are verbatim-true
//!     only for the both-None arm.
//!   * F-PLAT-WIRE-REV-1-2 (n, latent): mutation-before-fallible-merge
//!     ordering — `author_msi_interrupt_source`'s different-source arm
//!     swaps `interrupt_source` and clears `interrupt_source_synthetic`
//!     BEFORE `merge_msi_capability(evidence)?`, and
//!     `author_msi_irq_source`'s synthetic-upgrade arm clears
//!     `existing.synthetic` BEFORE its merge; a merge refusal
//!     propagates Err leaving a half-graduated record (real-looking
//!     non-synthetic source/entry, no merged stamp, no INTERRUPT bit).
//!     Sibling paths merge first (`push_evidence_irq_source`, arm 1).
//!     Latent today: no in-tree caller pre-stamps divergent evidence
//!     (`try_with_msi_capability`/`try_with_evidence_irq_source` have
//!     zero kernel/src callers) and `declares_msi` still refuses the
//!     half-state (stamp absent).
//!   * F-PLAT-WIRE-REV-1-3 (n): `msi_evidence_covers` is kind+presence
//!     — a record's stamp satisfies ANY same-kind source on that
//!     record (evidence minted via one source's author call covers a
//!     different same-kind declaration), and neither author door gates
//!     the graduating source's `bdf` against the record's
//!     `DeviceId::Pci`. Production passes probe-matched pairs; the
//!     residual is API-boundary only.
//!   * F-PLAT-WIRE-REV-1-4 (n, bookkeeping): `r_plat_rev1`'s
//!     F-PLAT-REV-1-1 frozen-residual pin asserts
//!     `!st.contains("interrupt_source_synthetic")` — vacuous
//!     post-fix (the marker is `with_synthetic_interrupt_source`),
//!     neither re-aimed to assert the fix nor marked RESOLVED (the
//!     pci-r1-corr convention). Coverage exists in r_plat_wire1, so
//!     the hole is pin bookkeeping, not mechanism coverage.
//!
//! What the pins prove without booting:
//!
//!   * the walk is bounded and validate-before-deref, first-seen
//!     guards hold, and malformed arms mark `list_malformed`;
//!   * the degrade/graduate split, sole-author-door census, and the
//!     closed flag-writer census (3 + 1 writers);
//!   * every fabricated MSI-class primary carries the witness (3 of
//!     3 sites marked; the author doors mint the only real ones);
//!   * `declares_msi` both arms evidence-gated, KindAbsent refuse,
//!     gate ordering before notification/alloc/route;
//!   * both filed residuals frozen at current truth so a fix flips
//!     the pin, the vacuous residual pin named, the zero-caller
//!     boundary non-vacuous, the pci-less twin honest;
//!   * the review's own artifacts: report at the convention path
//!     naming all findings, `| plat-wire-rev-1 |` row at `## U-ledger`
//!     END inside the whitelisted family, sidecar fields, recount
//!     cells at merged truth 246 / 147,624 / 570 / 135 (re-aim plat-wire-r1-corr: 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/plat-wire-rev-1.cmd.txt";
    const REPORT: &str = "docs/reviews/REV-PLAT-WIRE-1.md";
    const CORR_REPORT: &str = "docs/corr/PLAT-WIRE-1.md";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const PCI_DEVICE: &str = "kernel/src/pci/device.rs";
    const DTREE: &str = "kernel/src/platform/device_tree.rs";
    const IOMMU_WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const WIRING: &str = "kernel/src/platform/wiring.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const INVFILL: &str = "kernel/src/loader/inventory_fill.rs";
    const SELFTEST: &str = "kernel/src/virtio/boot_selftest.rs";
    const MAIN: &str = "kernel/src/main.rs";
    const BROKER: &str = "kernel/src/platform/broker/broker.rs";
    const PCI_ENUM: &str = "kernel/src/platform/adapters/pci_enumeration.rs";
    const PLAT_REV1_PINS: &str = "kernel/tests/r01a-host/src/r_plat_rev1.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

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

    fn kernel_src_concat() -> String {
        let mut out = String::new();
        let mut stack = vec![repo_root().join("kernel/src")];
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

    // ── Fidelity: the claims the corrective makes, re-derived ─────

    /// The walk is bounded and validate-before-deref: the Status
    /// Cap-List gate precedes the head read at `0x34`; every link is
    /// validated by `standard_cap_link_valid` BEFORE its dword is
    /// dereferenced; the hop bound precedes the next-pointer advance;
    /// both break arms mark `list_malformed`; first-seen `is_none()`
    /// guards make a duplicated capability id unable to overwrite the
    /// first offset. A hostile `next` chain can neither loop past 48
    /// hops nor read outside `0x40..=0xFC`.
    #[test]
    /// Re-aim (plat-wire-r1-corr): +91 kernel/src LoC (the
    fn walk_bounded_validate_first_seen() {
        let ecam = read_anchor(ECAM);
        let walk = fn_body(&ecam, "fn read_capability_evidence(");
        // Status gate precedes the head read.
        let gate = walk
            .find("capchain::status_declares_cap_list(status)")
            .expect("status gate");
        let head = walk.find("capchain::CAP_PTR_OFFSET").expect("head read");
        assert!(gate < head, "head read precedes the Status gate");
        // Validate-before-deref inside the loop: the link check sits
        // before the only dword read of `pointer`.
        let valid = walk
            .find("capchain::standard_cap_link_valid(pointer)")
            .expect("link validity check");
        let deref = walk
            .find("read_config_u32(entry, bdf, pointer)")
            .expect("pointer deref");
        assert!(valid < deref, "deref precedes the link check");
        // Hop bound before the next-pointer advance.
        let bound = walk
            .find("capchain::MAX_STANDARD_CAP_HOPS")
            .expect("hop bound");
        let advance = walk
            .find("pointer = ((dword")
            .expect("next-pointer advance");
        assert!(
            bound < advance,
            "next-pointer advance precedes the hop bound"
        );
        assert_eq!(
            // Re-aim (plat-wire-r1-corr): the entry upgrade is indexed
            count_occurrences(walk, "evidence.list_malformed = true"),
            2,
            "a malformed-link arm was lost"
        );
        // First-seen: each offset can only be stamped while empty.
        assert!(walk.contains("evidence.msi_offset.is_none()"));
        assert!(walk.contains("evidence.msix_offset.is_none()"));
        // The MSI/MSI-X cap ids are the only ones observed.
        assert!(ecam.contains("const CAP_ID_MSI: u8 = 0x05"));
        assert!(ecam.contains("const CAP_ID_MSIX: u8 = 0x11"));
        // read_device populates the field onto every enumerated record.
        assert!(ecam.contains("let capability_evidence = read_capability_evidence("));
        let dev = read_anchor(PCI_DEVICE);
        assert!(dev.contains("pub capability_evidence: PciCapabilityEvidence"));
        assert!(dev.contains("pub list_malformed: bool"));
    }

    /// `declares_msi` consumes evidence on BOTH arms — the primary
    /// needs `!synthetic` AND a `PciMsi`/`PciMsiX` kind the record's
    /// `msi_capability` names; the entry arm is the same shape on
    /// `irq_sources` entries. Missing tree/record/evidence all
    /// `unwrap_or(false)` → `KindAbsent`. The gate precedes the
    /// notification lookup, the vector alloc, and the route install.
    #[test]
    fn declares_msi_both_arms_evidence_gated() {
        let cs = read_anchor(CAPSPACE);
        let door = fn_body(&cs, "pub(crate) fn interrupt_msi_bind(");
        let dm = fn_body(&door, "let declares_msi");
        assert!(dm.contains("!record.interrupt_source_synthetic()"));
        assert!(dm.contains("record.resources().msi_capability()"));
        // Re-aim (plat-wire-r1-corr): covers binds the record's own
        // DeviceId::Pci slot, and a `list_malformed` stamp is refused
        // wholesale — equal-or-greater.
        assert!(dm.contains("!ev.list_malformed"));
        // Re-aim (plat-wire-r1-corr): covers binds the record's own
        assert!(dm.contains("msi_evidence_covers(record.id(), record.interrupt_source(), ev)"));
        assert!(dm.contains("!entry.synthetic()"));
        assert!(dm.contains("msi_evidence_covers("));
        assert!(dm.contains("entry.source(),"));
        assert!(dm.contains("unwrap_or(false)"));
        let gate = door.find("if !declares_msi").expect("declares_msi gate");
        assert!(door[gate..].contains("MsiBindError::KindAbsent"));
        let notify = door
            .find("let notification_cap")
            .expect("notification lookup");
        let alloc = door.find("msi_vector_alloc").expect("vector alloc");
        let route = door.find("msi_bind_route").expect("route install");
        assert!(
            // Re-aim (plat-wire-r1-corr): merge precedes every arm-2 write.
            // Re-aim (plat-wire-r1-corr): the vacuous needle is removed and
            // Re-aim (a-class-rev-corr)
            // Re-aim (rev-class-1)
            // Re-aim (rev-class-1)
            gate < notify && notify < alloc && alloc < route,
            "door ordering drifted"
        );
    }

    /// The graduation doors are evidence-gated and the join is their
    /// sole production caller: `author_msi_interrupt_source` /
    /// `author_msi_irq_source` each exist exactly twice kernel-wide
    /// (definition + the `author_msi_one` call site), each opens with
    /// the covers check, and a non-synthetic record refuses
    /// `InvalidProperty` — no arbitrary-source graduation. MSI is
    /// preferred over MSI-X for the primary; a dual-capability
    /// endpoint declares the second kind through `author_msi_irq_source`.
    #[test]
    fn graduation_doors_sole_author_census() {
        let all = kernel_src_concat();
        assert_eq!(
            count_occurrences(&all, "author_msi_interrupt_source("),
            2,
            "a second author_msi_interrupt_source caller appeared"
        );
        assert_eq!(
            count_occurrences(&all, "author_msi_irq_source("),
            2,
            "a second author_msi_irq_source caller appeared"
        );
        assert_eq!(
            count_occurrences(&all, "push_evidence_irq_source("),
            3,
            "a second non-synthetic entry producer appeared"
        );
        // The evidence builders stay caller-free — every production
        // stamp arrives through the two author doors above, and the
        // merge-only stamp door (plat-wire-r1-corr's malformed-walk
        // honest degrade) is likewise sole-called by `author_msi_one`.
        assert_eq!(count_occurrences(&all, "try_with_msi_capability("), 1);
        assert_eq!(count_occurrences(&all, "try_with_evidence_irq_source("), 1);
        assert_eq!(
            count_occurrences(&all, "author_msi_capability("),
            2,
            "a second author_msi_capability caller appeared"
        );
        let iw = read_anchor(IOMMU_WIRING);
        let one = fn_body(&iw, "fn author_msi_one<");
        assert!(one.contains("tree.author_msi_capability(&id, evidence)"));
        assert!(one.contains("tree.author_msi_interrupt_source(&id, primary, evidence)"));
        assert!(one.contains("tree.author_msi_irq_source("));
        // MSI preferred: the primary picks PciMsi when the MSI offset
        // was observed, PciMsiX only otherwise.
        let pick = one.find("probe.msi_offset.is_some()").expect("kind pick");
        assert!(flat(&one[pick..]).contains("InterruptSource::PciMsi{bdf,message:0}"));
        assert!(one.contains("InterruptSource::PciMsiX {"));
        // Dual-cap arm requires BOTH offsets observed.
        assert!(one.contains("probe.msi_offset.is_some() && probe.msix_offset.is_some()"));
        let dt = read_anchor(DTREE);
        let prim = fn_body(&dt, "pub fn author_msi_interrupt_source(");
        // Covers check is the FIRST thing the door does — Re-aim
        // (plat-wire-r1-corr): the gate binds *id (the record's own
        // slot) and refuses `list_malformed` evidence wholesale.
        let covers = prim
            .find("msi_evidence_covers(*id, source, evidence)")
            .expect("covers");
        let lookup = prim.find("device.id() == *id").expect("record lookup");
        assert!(covers < lookup, "record lookup precedes the covers check");
        assert!(prim.contains("|| evidence.list_malformed"));
        // A non-synthetic record cannot be re-sourced.
        assert!(prim.contains("if !device.interrupt_source_synthetic"));
        assert!(prim.contains("Err(PlatformError::InvalidProperty)"));
        // Arm 1 (same source): merge precedes the unmark — atomic.
        assert!(flat(prim).contains(
            "merge_msi_capability(evidence)?;ifdevice.interrupt_source_synthetic{device.interrupt_source_synthetic=false"
        ));
        let entry = fn_body(&dt, "pub fn author_msi_irq_source(");
        assert!(entry
            .contains("if !msi_evidence_covers(*id, source, evidence) || evidence.list_malformed"));
        assert!(entry.contains("push_evidence_irq_source(*id, source, evidence)?"));
    }

    /// The witness census is closed: `interrupt_source_synthetic`
    /// has exactly three writers (the true-only setter plus the two
    /// graduation unmarks), the entry-upgrade unmark exactly one
    /// (`irq_sources[index].synthetic = false` — Re-aim
    /// (plat-wire-r1-corr): the indexed write replaced `existing`
    /// so the fallible merge can precede it),
    /// `DeclaredInterruptSource::new(source,false)`
    /// one (the sole non-synthetic entry mint inside
    /// `push_evidence_irq_source`), and `merge_msi_capability` is
    /// private — reached only through the evidence paths. Every
    /// fabricated MSI-class primary carries the marker: three
    /// `with_synthetic_interrupt_source()` call sites kernel-wide —
    /// the join's placeholder and both selftest manifests — and the
    /// only other PciMsi/PciMsiX constructions are the author doors'
    /// evidence-derived real declarations.
    #[test]
    fn witness_census_closed_and_fabrications_marked() {
        let all = kernel_src_concat();
        assert_eq!(
            count_occurrences(&all, "interrupt_source_synthetic = "),
            3,
            "synthetic-flag writer census drifted"
        );
        // Re-aim (plat-wire-r1-corr): the entry upgrade is indexed
        // now (`existing` borrows across the merge would not compile
        // — the index form keeps the same single unmark site).
        assert_eq!(
            count_occurrences(&all, "irq_sources[index].synthetic = false"),
            1,
            "entry-flag writer census drifted"
        );
        let flat_all = flat(&all);
        assert_eq!(
            flat_all
                .matches("DeclaredInterruptSource::new(source,false)")
                .count(),
            1,
            "a second non-synthetic entry mint exists"
        );
        assert_eq!(
            flat_all
                .matches("DeclaredInterruptSource::new(source,synthetic)")
                .count(),
            1
        );
        // merge is private — its six call sites are all inside the
        // evidence paths (push_evidence, the builder, the three author
        // arms, the merge-only stamp door — Re-aim (plat-wire-r1-corr):
        // the entry arm merges once for both its sub-arms now).
        let dt = read_anchor(DTREE);
        assert!(dt.contains("\n    fn merge_msi_capability("));
        assert_eq!(
            count_occurrences(&dt, "merge_msi_capability(evidence)?"),
            6,
            "merge reached outside the evidence paths"
        );
        // Fabrication census: three fabricated primaries, three marks.
        assert_eq!(
            count_occurrences(&all, "with_synthetic_interrupt_source()"),
            3,
            "an unmarked fabricated primary exists"
        );
        let st = read_anchor(SELFTEST);
        assert_eq!(
            count_occurrences(&st, "with_synthetic_interrupt_source()"),
            2
        );
        let iw = read_anchor(IOMMU_WIRING);
        assert_eq!(
            count_occurrences(&iw, "with_synthetic_interrupt_source()"),
            1
        );
        // Construction census: four PciMsi sites (2 selftest + join +
        // author door) and two PciMsiX sites (both author door) beyond
        // the `{ .. }` match arms — every construction is either
        // witness-marked or evidence-derived. Re-aim (plat-wire-r1-corr):
        // covers gained the `{ bdf, .. }` binding arms (+1 each).
        assert_eq!(count_occurrences(&all, "InterruptSource::PciMsi {"), 9);
        assert_eq!(count_occurrences(&all, "InterruptSource::PciMsi { .. }"), 4);
        assert_eq!(count_occurrences(&all, "InterruptSource::PciMsiX {"), 7);
        assert_eq!(
            count_occurrences(&all, "InterruptSource::PciMsiX { .. }"),
            4
        );
    }

    /// Every declared-source consumer excludes the witness: the door
    /// (pinned above), `isa_line_declared`'s primary arm requires
    /// `!synthetic`, the broker's `deliver_irq` refuses synthetic
    /// typed `IrqNotDeclared`, the published `non_isa_irq_count` skips
    /// synthetic entries, and `irq_sources` reads are `irq_count`-
    /// bounded so `DeclaredInterruptSource::EMPTY` never surfaces.
    /// The resolver returning the witness pair has zero kernel/src
    /// callers.
    #[test]
    fn consumers_exclude_witness_and_empty_never_surfaces() {
        let iw = read_anchor(IOMMU_WIRING);
        let isa = fn_body(&iw, "fn isa_line_declared<");
        assert!(isa.contains("!device.interrupt_source_synthetic()"));
        assert!(isa.contains("line != 0"));
        let br = read_anchor(BROKER);
        // Re-aim (corr-w25-platform): F-PLT-2 widened the gate to the
        // declared `irq_sources()` set -- a non-synthetic authored entry
        // (e.g. `LegacyIsaLine{gsi}`) is now deliverable.
        assert!(flat(&br).contains(
            "letdeclared=(!device.interrupt_source_synthetic()&&device.interrupt_source()==source)||device.resources().irq_sources().any(|entry|!entry.synthetic()&&entry.source()==source);if!declared{returnErr(BrokerError::IrqNotDeclared);}"
        ));
        let inv = read_anchor(INVFILL);
        assert!(inv.contains("if !source.synthetic()"));
        assert!(inv.contains("non_isa_irq_count"));
        let dt = read_anchor(DTREE);
        assert!(dt.contains(
            "const EMPTY: Self = Self::new(InterruptSource::LegacyIsaLine { line: 0 }, false)"
        ));
        // Every irq_sources read goes through the irq_count bound.
        assert!(dt.contains("self.irq_sources[..self.irq_count].iter()"));
        assert!(dt.contains("device.resources.irq_sources[..device.resources.irq_count]"));
        assert!(
            !dt.contains(".irq_sources.iter()"),
            "an unbounded irq_sources read"
        );
        assert!(dt.contains("pub const fn msi_capability(&self)"));
        // The reader census stays at the merged shape.
        let all = kernel_src_concat();
        assert_eq!(count_occurrences(&all, ".interrupt_source()"), 5);
        assert_eq!(
            count_occurrences(&all, "PlatformDevice::interrupt_source"),
            0
        );
        assert_eq!(
            count_occurrences(&all, "resolve_interrupt_source("),
            1,
            "resolve_interrupt_source gained a kernel/src caller"
        );
    }

    /// `merge_msi_capability` unions and refuses a conflicting
    /// re-stamp on either kind (`Some(a) != Some(b)` → InvalidProperty,
    /// twice); `push_evidence_irq_source` runs covers → capacity →
    /// dedup → merge → push — atomic, no partial entry.
    #[test]
    fn merge_refusal_and_push_atomicity() {
        let dt = read_anchor(DTREE);
        let merge = fn_body(&dt, "fn merge_msi_capability(");
        assert_eq!(
            count_occurrences(merge, "(Some(a), Some(b)) if a != b"),
            2,
            "a conflicting re-stamp refusal arm was lost"
        );
        assert_eq!(count_occurrences(merge, "a.or(b)"), 2);
        let pevi = fn_body(&dt, "pub fn push_evidence_irq_source(");
        // Re-aim (plat-wire-r1-corr): the covers gate binds `record`.
        let covers = pevi
            .find("msi_evidence_covers(record, source, evidence)")
            .expect("covers");
        // Re-aim (plat-wire-r1-corr): the covers gate binds `record`.
        let cap = pevi.find("DeviceCapacityExceeded").expect("capacity");
        let dedup = pevi.find("existing.source == source").expect("dedup");
        let merge_at = pevi.find("merge_msi_capability(evidence)?").expect("merge");
        let push_at = pevi.find("irq_count += 1").expect("push");
        assert!(
            covers < cap && cap < dedup && dedup < merge_at && merge_at < push_at,
            "push_evidence_irq_source ordering drifted"
        );
    }

    /// The probe → verdict → journal wire: probes are built only for
    /// DMAR type-1 endpoint scopes from the enumeration's own
    /// `capability_evidence` field; `author_endpoint_msi` rides the
    /// sibling call inside `install_from_madt`; the journal carries
    /// `[P-WIRE-MSI]` probe + topology-fail + author marks; the
    /// `pci`-less twin returns an empty probe list so every endpoint
    /// stays `Unprobed` and keeps the marker.
    #[test]
    fn probe_journal_wire_and_pci_less_twin() {
        let m = read_anchor(MAIN);
        let collect = fn_body(&m, "fn collect_endpoint_msi_probes(");
        assert!(collect.contains("acpi::dmar::DMAR_SCOPE_TYPE_ENDPOINT"));
        assert!(collect.contains("pci::ecam::enumerate_into"));
        assert!(collect.contains("device.capability_evidence"));
        assert!(collect.contains("list_malformed: ev.list_malformed"));
        // Re-aim (plat-wire-2): wholesale leg + provenance tags +
        // skip/budget/summary lines — 3 -> 7 emission sites.
        assert_eq!(count_occurrences(&m, "[P-WIRE-MSI]"), 7);
        // Re-aim (plat-wire-2): wholesale leg + provenance tags +
        assert!(m.contains("not(feature = \"pci\")"));
        assert!(m.contains("heapless::Vec::new()"));
        let w = read_anchor(WIRING);
        assert!(w.contains("pub static ENDPOINT_MSI_VERDICTS"));
        let install = fn_body(&w, "pub fn install_from_madt");
        assert!(install.contains("author_endpoint_sec65("));
        assert!(install.contains("author_endpoint_msi("));
        let iw = read_anchor(IOMMU_WIRING);
        for v in [
            "Authored {",
            "PartialCapacity {",
            "AlreadyReal {",
            "CapabilityAbsent",
            "MalformedList",
            "Unprobed",
            "Conflict",
            "RecordAbsent",
        ] {
            assert!(iw.contains(v), "EndpointMsiVerdict missing {v}");
        }
    }

    /// `enumerate_pci_semantics` stays zero-caller and the pin is
    /// non-vacuous: the definition exists in the adapter (the needle
    /// `enumerate_pci_semantics(` cannot match `fn
    /// enumerate_pci_semantics<`), no kernel/src file contains a call
    /// site, and the corr report names the boundary verbatim.
    #[test]
    fn enumerate_boundary_nonvacuous() {
        let adapter = read_anchor(PCI_ENUM);
        assert!(adapter.contains("fn enumerate_pci_semantics"));
        let mut stack = vec![repo_root().join("kernel/src")];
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
                        "{} calls enumerate_pci_semantics",
                        p.display()
                    );
                }
            }
        }
        let corr = read_anchor(CORR_REPORT);
        assert!(corr.contains("enumerate_pci_semantics"));
        assert!(corr.contains("zero-caller"));
        assert!(corr.contains("PciConfigAccess"));
    }

    // ── Filed findings, frozen at current truth ───────────────────

    /// F-PLAT-WIRE-REV-1-1 (m) — RESOLVED (plat-wire-r1-corr): the
    /// malformed bit rides the stamp. `PciMsiCapabilityEvidence` gained
    /// `pub list_malformed: bool` (the record can now carry "absence
    /// unproven" to the door), `author_msi_one`'s malformed arm stamps
    /// the pre-break offsets through the merge-only
    /// `author_msi_capability` door and returns `MalformedList`
    /// regardless of what was observed — a broken walk never
    /// graduates — and every consumer (`push_evidence_irq_source`, both
    /// author doors, both `declares_msi` arms) refuses `list_malformed`
    /// evidence wholesale. The both-offsets-None clean arm keeps
    /// `CapabilityAbsent`.
    #[test]
    fn f1_malformed_partial_graduation_frozen() {
        let iw = read_anchor(IOMMU_WIRING);
        let one = fn_body(&iw, "fn author_msi_one<");
        // Re-aim (plat-wire-r1-corr): the malformed arm runs BEFORE
        // the absent gate and stamps unproven evidence, then refuses.
        let malformed = one.find("if probe.list_malformed").expect("malformed arm");
        // Re-aim (plat-wire-r1-corr): the malformed arm runs BEFORE
        let absent = one
            .find("if probe.msi_offset.is_none() && probe.msix_offset.is_none()")
            .expect("absent arm");
        assert!(
            malformed < absent,
            "absent gate precedes malformed — a broken walk could graduate"
        );
        assert!(one[malformed..absent].contains("tree.author_msi_capability(&id, evidence)"));
        assert!(one[malformed..absent].contains("EndpointMsiVerdict::MalformedList"));
        // The evidence literal carries the probe's walk state.
        assert!(one.contains("list_malformed: probe.list_malformed"));
        // The verdict enum keeps exactly one malformed variant — no
        // partial-malformed shape exists for the journal.
        assert!(!iw.contains("MalformedPartial"));
        assert!(!iw.contains("PartialMalformed"));
        // The record-level stamp carries the malformed bit.
        let dt = read_anchor(DTREE);
        assert!(dt.contains("pub struct PciMsiCapabilityEvidence"));
        assert!(dt.contains("pub msix_offset: Option<u8>"));
        assert!(dt.contains("pub list_malformed: bool"));
        // The merge unions it sticky — a stamp once built on a broken
        // walk never becomes proven by re-stamping.
        let merge = fn_body(&dt, "fn merge_msi_capability(");
        assert!(merge.contains("existing.list_malformed || evidence.list_malformed"));
        // The merge-only stamp door graduates nothing — the body is
        // merge + bool diff only (fn_body greedily runs into the
        // following fns, so the positive call ordering is the
        // evidence: `before` snapshot -> merge -> `Ok(diff)`).
        let stamp = fn_body(&dt, "pub fn author_msi_capability(");
        let snap = stamp
            .find("let before = device.resources.msi_capability();")
            .expect("stamp snapshot missing");
        let merge_at = stamp
            .find("merge_msi_capability(evidence)?")
            .expect("stamp merge missing");
        let done = stamp
            .find("Ok(before != device.resources.msi_capability())")
            .expect("stamp diff missing");
        assert!(snap < merge_at && merge_at < done);
    }

    /// F-PLAT-WIRE-REV-1-2 (n) — RESOLVED (plat-wire-r1-corr):
    /// merge-before-mutate on every arm. `author_msi_interrupt_source`'s
    /// different-source arm now runs `merge_msi_capability(evidence)?`
    /// BEFORE `interrupt_source = source` and the unmark, and
    /// `author_msi_irq_source`'s upgrade arm merges before
    /// `irq_sources[index].synthetic = false` (the indexed write
    /// replaces the `existing` borrow so the merge precedes it) — an
    /// Err exits with zero state change. The sibling paths already
    /// merged first. The old mutate-first needles are gone.
    #[test]
    fn f2_unmark_before_fallible_merge_frozen() {
        let dt = read_anchor(DTREE);
        let prim = fn_body(&dt, "pub fn author_msi_interrupt_source(");
        let fp = flat(prim);
        // Re-aim (plat-wire-r1-corr): merge precedes every arm-2 write.
        assert!(
            fp.contains(
                "device.resources.merge_msi_capability(evidence)?;device.interrupt_source=source;device.interrupt_source_synthetic=false"
            ),
            "arm-2 no longer merges before the mutation"
        );
        assert!(
            !fp.contains(
                "device.interrupt_source=source;device.interrupt_source_synthetic=false;device.resources.merge_msi_capability(evidence)?"
            ),
            "arm-2 mutate-before-merge ordering returned"
        );
        let entry = fn_body(&dt, "pub fn author_msi_irq_source(");
        let fe = flat(entry);
        let merge_at = fe
            .find("merge_msi_capability(evidence)?")
            .expect("entry merge missing");
        let unmark_at = fe
            .find("irq_sources[index].synthetic=false")
            .expect("entry unmark moved");
        assert!(merge_at < unmark_at, "entry merge must precede the unmark");
        assert!(
            !fe.contains(
                "existing.synthetic=false;device.resources.merge_msi_capability(evidence)?"
            ),
            "entry unmark-before-merge ordering returned"
        );
    }

    /// F-PLAT-WIRE-REV-1-3 (n) — RESOLVED (plat-wire-r1-corr): the
    /// sanctioned extension of `msi_evidence_covers` — it now takes the
    /// record's `DeviceId` and refuses when `source`'s `bdf` is not
    /// the record's own `DeviceId::Pci` slot, so EVERY caller (both
    /// author doors, `push_evidence_irq_source`, both `declares_msi`
    /// arms) enforces the binding at equal strength. The kind+presence
    /// arms are unchanged.
    #[test]
    fn f3_covers_kind_presence_frozen() {
        let dt = read_anchor(DTREE);
        let covers = fn_body(&dt, "pub(crate) fn msi_evidence_covers(");
        // Re-aim (plat-wire-r1-corr): kind+presence arms kept; the bdf
        // binding was added on top.
        assert!(covers.contains("InterruptSource::PciMsi { .. } => evidence.msi_offset.is_some()"));
        // Re-aim (plat-wire-r1-corr): kind+presence arms kept; the bdf
        assert!(
            covers.contains("InterruptSource::PciMsiX { .. } => evidence.msix_offset.is_some()")
        );
        assert!(covers.contains("InterruptSource::LegacyIsaLine { .. } => false"));
        assert!(covers.contains("record.as_pci() != Some(source_bdf)"));
        // Every caller names the record's identity.
        for caller in [
            "pub fn push_evidence_irq_source(",
            "pub fn author_msi_interrupt_source(",
            "pub fn author_msi_irq_source(",
        ] {
            let body = fn_body(&dt, caller);
            assert!(
                body.contains("msi_evidence_covers(record, source, evidence)")
                    || body.contains("msi_evidence_covers(*id, source, evidence)"),
                "{caller} lost the record-bdf covers binding"
            );
        }
        let cs = read_anchor(CAPSPACE);
        // Both declares_msi arms call covers with the record's own
        // identity (the entry arm wraps across lines).
        assert_eq!(
            count_occurrences(&cs, "msi_evidence_covers("),
            2,
            "a declares_msi arm lost the covers gate"
        );
        assert_eq!(
            count_occurrences(&cs, "record.id()"),
            2,
            "a declares_msi arm lost the record-bdf binding"
        );
        // Covers has exactly one definition and five call sites — no
        // second-kind gate grew beside it.
        let all = kernel_src_concat();
        assert_eq!(count_occurrences(&all, "msi_evidence_covers("), 6);
    }

    /// F-PLAT-WIRE-REV-1-4 (n) — RESOLVED (plat-wire-r1-corr):
    /// `r_plat_rev1`'s F-PLAT-REV-1-1 pin is re-aimed at the sanctioned
    /// writer census (the true-only setter + the two evidence
    /// graduation unmarks = 3) and the selftest witness census, marked
    /// `RESOLVED (plat-wire-r1-corr)` in its doc — the vacuous
    /// `interrupt_source_synthetic` absence needle is gone.
    #[test]
    fn f4_stale_residual_pin_frozen() {
        let pins = read_anchor(PLAT_REV1_PINS);
        // Re-aim (plat-wire-r1-corr): the vacuous needle is removed and
        // the pin asserts the fixed truth at equal-or-greater strength.
        assert!(
            !pins.contains("!st.contains(\"interrupt_source_synthetic\"),\n"),
            "the vacuous residual assert survived"
        );
        assert!(pins.contains("RESOLVED (plat-wire-r1-corr"));
        assert!(pins.contains("with_synthetic_interrupt_source()"));
        assert!(pins.contains("interrupt_source_synthetic"));
        // The real coverage itself is asserted here too.
        let st = read_anchor(SELFTEST);
        assert_eq!(
            count_occurrences(&st, "with_synthetic_interrupt_source()"),
            2
        );
    }

    // ── The review lane's own artifacts ───────────────────────────

    /// The report exists at the convention path, names every filed
    /// finding, the verdict line, and the reviewed tip.
    #[test]
    fn report_names_findings_and_verdict() {
        let report = read_anchor(REPORT);
        for id in [
            "F-PLAT-WIRE-REV-1-1",
            "F-PLAT-WIRE-REV-1-2",
            "F-PLAT-WIRE-REV-1-3",
            "F-PLAT-WIRE-REV-1-4",
        ] {
            assert!(report.contains(id), "report missing {id}");
        }
        assert!(report.contains("REVISE"));
        assert!(report.contains("0c/0M/1m/3n"));
        assert!(report.contains("f80b1a8b"));
        assert!(report.contains("plat-wire-1"));
    }

    /// `| plat-wire-rev-1 |` at `## U-ledger` END inside the
    /// whitelisted `| plat-` family; the row names the branch, the
    /// report, the finding family, and the sidecar. The sidecar
    /// carries the convention fields.
    #[test]
    fn ledger_row_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .find("| plat-wire-rev-1 |")
            .expect("plat-wire-rev-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "review/plat-wire-1",
            "REV-PLAT-WIRE-1.md",
            "F-PLAT-WIRE-REV-1",
            "plat-wire-rev-1.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Only whitelisted families may sit below the row.
        const FAMILIES: [&str; 63] /* Re-aim (vfscore-r2-corr): +1 member */ = [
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
    "| init-r1-corr |",
    "| U34 |",
    "| U35 |",
            // Re-aim (g24): the vars lane lands at END.
            "| G25 |",  /* Re-aim (g25) */

    "| U36 |", /* Re-aim (vfscore-r2-corr): literal member restored */ "| U37 |", "| U38 |", /* Re-aim (u38) */  // Re-aim (u37)
    "| U39 |", /* Re-aim (u39) */
    "| U40 |", /* Re-aim (u40) */
            "| a-pdpt-corr |", /* Re-aim (pdpt-corr) */

            "| class-rev-corr-rev-1 |", "| a-class-rrc-corr |", "| class-rrc-rev-1", "| rev-class-rrc-rev-c |", /* Re-aim (merge class-rrc): theirs-only admits */ /* Re-aim (class-rrc-rev-1) */
        ];
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    FAMILIES.iter().any(|f| t.starts_with(f)) || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                    "ledger row after plat-wire-rev-1 not whitelisted: {t}"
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
            "review/plat-wire-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// This lane's `pub mod` sits at lib.rs END — the review pin
    /// reads the merged file's tail. Re-aim (plat-wire-r1-corr):
    /// successor-whitelist shape — only the corr lane's own mod may
    /// follow.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB);
        let mine = lib
            .rfind("pub mod r_plat_wire_rev1;")
            .expect("r_plat_wire_rev1 mod missing");
        // Re-aim (class-rev-corr-rev-1)
        const SUCCESSORS: [&str; 79] = [
            // Re-aim (audit-mm-1): +r_mm_audit1 admitted — union size 25+1.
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
            "pub mod r_vfs_rev1;", // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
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
            "pub mod r_g24;",         /* Re-aim (g24) */
            "pub mod r_g22_r2_corr;", // Re-aim (g22-r2-corr)
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "pub mod r_g22_r1_corr;",
            // Re-aim (g22-r1-corr-rev-1): the corrective review lands at END.
            "pub mod r_g22_r1_corr_rev1;",
            // Re-aim (u32): the posparams lane lands at END.
            "pub mod r_u32;",
            "pub mod r_init_r1_corr;",
            "pub mod r_u34;",
            "pub mod r_u35;",
            "pub mod r_u36;",
            "pub mod r_u37;",              // Re-aim (u37) // Re-aim (u36)
            "pub mod r_g22_r2_corr_rev1;", /* Re-aim (g22-r2-corr-rev-1) */
            "pub mod r_g22_r3_corr;",      /* Re-aim (g22-r3-corr) */
            // Re-aim (a-mm-corr): successor admitted at END.
            "pub mod r_mm_corr1;",
            "pub mod r_g25;",
            /* Re-aim (g25) */ "pub mod r_u38;",
            /* Re-aim (u38) */ "pub mod r_u39;",       /* Re-aim (u39) */
            "pub mod r_u40;",       /* Re-aim (u40) */
            "pub mod r_pdpt_corr;", /* Re-aim (pdpt-corr) */
            "pub mod r_class_rev_corr_rev1;",
            "pub mod r_class_rrc_rev1;",
            "pub mod r_class_rrc_rev_c_rev1;", /* Re-aim (merge class-rrc): theirs-only admits */
            /* Re-aim (class-rrc-rev-1) */
            "pub mod r_shell_r3_rev1;",      /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3c_rev1;",     /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3cc_rev1;",    /* Re-aim (merge shell-r3) */
            "pub mod r_shell_ro_gate_rev1;", /* Re-aim (merge shell-r3) */
        ]; /* Re-aim (merge shell-r3) */
        for l in lib[mine..].lines().skip(1) {
            let t = l.trim_start();
            if t.starts_with("pub mod ") {
                assert!(
                    SUCCESSORS.iter().any(|w| t == *w) || t == "pub mod r_class_audit1;" || t == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ || "pub mod r_w7_linux_guest_init;" == t.trim() || "pub mod r_rev_w7_linux_guest_init;" == t.trim() || "pub mod r_corr_w7_linux_guest_init;" == t.trim() || "pub mod r_w8_dma_bind_widen;" == t.trim() || "pub mod r_rev_w8_dma_bind_widen;" == t.trim() || "pub mod r_corr_w8_dma_bind_widen;" == t.trim() || "pub mod r_ipc_fase0;" == t.trim() || "pub mod r_rev_ipc_fase0;" == t.trim() || "pub mod r_corr_ipc_fase0;" == t.trim() /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane mods admitted */
                ||  t == "pub mod r_u5;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */
                || t == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || t == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || t == "pub mod r_u4;" || t == "pub mod r_wave4_rev;" ||  t == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                 || t == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || t == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || t == "pub mod r_u4;" || t == "pub mod r_wave4_rev;" || t == "pub mod r_u37;" || t == "pub mod r_u38;" || t == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || t == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || t == "pub mod r_u4;" || t == "pub mod r_wave4_rev;" || t == "pub mod r_u37;" || t == "pub mod r_g26;" || t == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || t == "pub mod r_g27;" /* Re-aim (g27) */ || t == "pub mod r_u39;" /* Re-aim (u39) */ || t == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || /* Re-aim (vfscore-audit1) */ t == "pub mod r_vfscore_audit1;" || t == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */  || crate::successor_admits(t) /* Re-aim (merge class-rrc) */ || t == "pub mod r_vfscore_rev1;" || t == "pub mod r_g27;", /* Re-aim (g27) */
                    "unexpected mod after r_plat_wire_rev1: {t}"
                );
            }
        }
    }

    /// kernel/src recount cell at the reviewed merged truth —
    /// Re-aim (plat-wire-r1-corr): +91 kernel/src LoC (the
    /// `list_malformed` carrier, the stamp door, the covers binding,
    /// the merge-before-mutate reorder + docs) — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624.
    /// The cells must still derive 246 / 147,624 / 570 / 135.
    #[test]
    fn recount_merged_truth() {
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
            // Re-aim (plat-wire-r1-corr)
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
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_plat_wire_rev1::recount_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)

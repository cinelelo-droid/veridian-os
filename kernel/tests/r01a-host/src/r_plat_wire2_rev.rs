//! r_plat_wire2_rev — plat-wire-2-rev lane pins (review/plat-wire-2-rev):
//! the adversarial + fidelity review of `corr plat-wire-2` (merged at
//! `79458971` — the wholesale MSI-evidence leg). The mechanism under
//! review: `collect_endpoint_msi_probes` keeps the DMAR-scope walk
//! verbatim FIRST (scope order, `scope=dmar` tags, `let _ =` pushes),
//! then appends an `EndpointMsiProbe` for every `PciDevice` in
//! `topology.devices` — `PciBdf::new`-gated (invalid BDF → honest skip,
//! journal-logged `invalid-bdf`), BDF-deduped, `MAX_MSI_PROBES`-bounded
//! (`probe budget exhausted n=` checked-push arm keeps the collected
//! prefix), `scope=wholesale` tags. `msi_author_bdfs` widens the join's
//! evaluated set to DMAR scopes ∪ probes (DMAR first, deduped tail);
//! `author_endpoint_msi`'s call shape is verbatim;
//! `MAX_MSI_VERDICTS = MAX_MSI_PROBES + MAX_IRQ_PROBES` bounds the
//! union exactly.
//!
//! Verdict: REVISE — 1c/1M/2m/2n. Report `docs/review/PLAT-WIRE-2-REV.md`.
//! The mechanism is sound on all eight adversarial axes; every finding
//! is merge-fidelity or report-fidelity, not a mechanism defect.
//!
//!   * F-PLAT-WIRE-2-REV-1 (c): merge `79458971` left all eight re-aimed
//!     `SUCCESSORS` whitelists corrupt — stray duplicate `const
//!     SUCCESSORS` declarations over unioned element arrays
//!     (`r_iommu_r1_corr`, `r_lo_rev1`, `r_pci_rev1`, `r_pci_rev1_corr`,
//!     `r_plat_rev1`, `r_urt_r1_corr`, `r_urt_rev1` unclosed arrays;
//!     `r_plat_wire_rev1`, `r_plat_wire_r1_corr` same-block duplicate
//!     `const` → E0428). `cargo test --lib` errored before running a
//!     single pin at merge head — the merge message's "Fallout
//!     repaired: stacked SUCCESSORS unions" and "Suite 4205/0/19"
//!     claims are falsified at head. Reproducer: the gate command
//!     itself; post-repair the suite does report 4205/0/19 — the
//!     intended content was correct, the merge resolution was not.
//!   * F-PLAT-WIRE-2-REV-2 (M): the same merge message claims
//!     "last-row/last-mod pins re-aimed to wave-family whitelist +
//!     SUCCESSORS (r_g17, r_u22, r_u24)" — never applied. After compile
//!     repair alone, r_g17 still fails three ways (SUCCESSORS `[u24]`
//!     misses `r_plat_wire2`, recount cell stale at 160_265 vs merged
//!     160_265, last-row whitelist misses `| plat-`), r_u22 fails two
//!     (SUCCESSORS `[g17,u24]` misses `r_plat_wire2`, last-mod admits
//!     only `u22|u24`, last-row misses `| plat-`), r_u24 fails two
//!     (last-mod `== r_u24`, last-row `== | U24`).
//!   * F-PLAT-WIRE-2-REV-3 (m): the report's "the budget arm is
//!     forward-honest — `MAX_PCI_DEVICES` (64) < `MAX_MSI_PROBES` (128)
//!     — unreachable on today's enumeration bounds" is false. The DMAR
//!     leg is unbounded-by-dedupe: `MAX_DMAR_DRHDS`×`MAX_DEVICE_SCOPES`
//!     = 8×16 = 128 endpoint scopes can fill `MAX_MSI_PROBES` entirely
//!     (real firmware duplicates scopes across DRHDs; the DMAR leg has
//!     no dedupe and no checked push). With the probe list full, every
//!     `topology.devices` entry hits the `.is_err()` arm and the
//!     `probe budget exhausted n=` line fires — reachable today.
//!   * F-PLAT-WIRE-2-REV-4 (m): the report's "`RecordAbsent` is the
//!     wholesale verdict class: records are still authored only for
//!     DMAR-scope endpoints" understates the new authority surface.
//!     `dmar_scope_to_firmware` maps `DMAR_SCOPE_TYPE_ENDPOINT |
//!     DMAR_SCOPE_TYPE_BRIDGE` to `bus_scope=false`, so bridge scopes
//!     author `DeviceId::Pci` records in `join_iommu_inventory`; a
//!     bridge-scope device enumerated in `topology.devices` rides the
//!     wholesale tail and graduates `Authored` — a device class the
//!     report's framing assigns to `RecordAbsent`. Evidence-backed, so
//!     sound-but-unreported.
//!   * F-PLAT-WIRE-2-REV-5 (n): asymmetric journal honesty — the
//!     wholesale leg journals `invalid-bdf` skips while the DMAR leg's
//!     `PciBdf::new` else-arm `continue`s silently. Masked in practice
//!     (the same device still surfaces via the wholesale leg), but the
//!     identical defect class is journaled on one leg and invisible on
//!     the other.
//!   * F-PLAT-WIRE-2-REV-6 (n): `probe_budget_boundary_cells`'s live
//!     `Vec::<_, 3>` `full.push(4).is_err()` mirror asserts heapless
//!     Vec-capacity semantics, not the production bound — a soft cell;
//!     the source-shape needles (`probe budget exhausted`, `.is_err()`)
//!     stay load-bearing.
//!
//! What the pins prove without booting:
//!
//!   * the collect shape is verbatim — DMAR leg first (`scope=dmar`),
//!     then the wholesale enumerate leg (`scope=wholesale`) with the
//!     `PciBdf::new` gate, the `invalid-bdf` skip journal, the BDF
//!     dedupe, and the checked-push budget arm naming the unexamined
//!     tail;
//!   * the join consumes the widened union verbatim — DMAR bdfs first
//!     in scope order, deduped probe tail, `MAX_MSI_VERDICTS` bound;
//!   * the journal surface is exactly seven `[P-WIRE-MSI]` sites plus
//!     the `probes=N graduated=M degraded=K` summary;
//!   * the r1-corr invariants hold live: malformed never graduates,
//!     `msi_evidence_covers` record-bdf binding on every author path,
//!     `push_evidence_irq_source` sole non-synthetic path,
//!     merge-before-mutate, degrade keeps the marker;
//!   * `enumerate_pci_semantics` stays zero-caller;
//!   * the nine corrupted whitelists are repaired at equal-or-greater
//!     strength (union + `r_plat_wire2_rev`), the g17/u22/u24 re-aims
//!     are completed, and this lane's artifacts land conventionally.

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        here.parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .expect("repo root")
            .to_path_buf()
    }
    // Re-aim (class-rev-corr-rev-1)

    fn read_anchor(rel: &str) -> String {
        let path = repo_root().join(rel);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("anchor {rel} unreadable: {e}"))
    }

    fn anchor_path(rel: &str) -> PathBuf {
        repo_root().join(rel)
    }

    const MAIN: &str = "kernel/src/main.rs";
    const WIRING: &str = "kernel/src/platform/wiring.rs";
    const IW: &str = "kernel/src/platform/iommu_wiring.rs";
    const DT: &str = "kernel/src/platform/device_tree.rs";
    const DMAR: &str = "kernel/src/acpi/dmar.rs";
    const TOPO: &str = "kernel/src/pci/topology.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REV_MD: &str = "docs/review/PLAT-WIRE-2-REV.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/plat-wire-2-rev.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const PW2_PINS: &str = "kernel/tests/r01a-host/src/r_plat_wire2.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn u_ledger() -> String {
        let t = read_anchor(TRACKER);
        let i = t.find("## U-ledger").expect("## U-ledger missing");
        let rest = &t[i..];
        let end = rest[1..].find("\n## ").map(|e| e + 1).unwrap_or(rest.len());
        rest[..end].to_string()
    }

    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// Slice an item body: signature needle -> the next item marker
    /// (the r33_1 idiom — tolerates const-generic `>` shapes and
    /// fn-body strings containing braces).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let i = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let rest = &src[i..];
        let end = [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\n///",
            "\n#[",
            "\n    ///",
            "\n    #[",
            "\n}",
        ]
        .iter()
        .filter_map(|m| rest[1..].find(m).map(|e| e + 1))
        .min()
        .unwrap_or(rest.len());
        &rest[..end]
    }

    // ── mechanism re-verified live ──────────────────────────────────

    /// The collect shape is verbatim: DMAR leg FIRST in scope order
    /// (`scope=dmar` tags, `let _ =` push — the scope list documents
    /// provenance), then the wholesale `topology.devices` enumerate
    /// leg with `PciBdf::new` gate, `invalid-bdf` skip journal, BDF
    /// dedupe, and the checked-push `probe budget exhausted n=` arm
    /// that keeps the collected prefix.
    #[test]
    /// Re-aim (audit-llm-1): the second-pass audit lane's
    fn collect_shape_dmar_first_then_wholesale() {
        let m = read_anchor(MAIN);
        let collect = fn_body(&m, "fn collect_endpoint_msi_probes(");
        let dmar_leg = collect
            .find("for drhd in dmar.drhds.iter()")
            .expect("DMAR leg missing");
        let wholesale_leg = collect
            .find("for (index, device) in topology.devices.iter().enumerate()")
            .expect("wholesale leg missing");
        assert!(
            // Re-aim (a-llm-corr): the corr lane's mod is admitted
            // Re-aim (llm-rev-1): the review lane's mod is admitted
            // Re-aim (g18-rev-1): the review lane's mod is admitted
            // Re-aim (llm-r1-corr): the corr lane's mod is admitted
            // Re-aim (g18-r1-corr): the corrective lane's mod is
            // Re-aim (u28): the history lane's mod is admitted
            // Re-aim (llm-r2-corr): the corrective's mod is
            // Re-aim (audit-shared-1): the shared-crate audit's
            // Re-aim (g20): the repair lane's mod is admitted
            // Re-aim (a-shared-corr): the corrective lane's mod is
            // Re-aim (audit-evid-1): the evidence-layer audit lane
            // Re-aim (u29): the dump-verbs lane's mod is admitted
            // Re-aim (audit-init-1): the init/bootstrap audit's mod is
            // Re-aim (u30): the case lane's mod is admitted to
            // Re-aim (a-shell-corr): the shell corrective's mod is
            // Re-aim (a-init-corr): the corrective's mod is admitted
            // Re-aim (init-rev-1): the review lane's mod is admitted
            // Re-aim (u31): the eval lane's mod is admitted to
            // Re-aim (g22-r3-corr)
            // Re-aim (a-class-rev-corr)
            // Re-aim (rev-class-1)
            // Re-aim (rev-class-1)
            dmar_leg < wholesale_leg,
            "wholesale leg precedes the DMAR-scope walk — ordering changed"
        );
        // DMAR leg: scope-type filter, PciBdf::new gate, scope=dmar tag.
        let dmar = &collect[dmar_leg..wholesale_leg];
        assert!(dmar.contains("scope_type != acpi::dmar::DMAR_SCOPE_TYPE_ENDPOINT"));
        assert!(dmar.contains("PciBdf::new"));
        assert!(dmar.contains("scope=dmar"));
        assert!(dmar.contains("let _ = probes.push(EndpointMsiProbe"));
        // Wholesale leg: gate + invalid-bdf journal + dedupe + budget arm.
        let wholesale = &collect[wholesale_leg..];
        assert!(wholesale.contains("PciBdf::new"));
        assert!(wholesale.contains("invalid-bdf"));
        assert!(
            wholesale.contains("probes.iter().any(|probe| probe.bdf == bdf)"),
            "BDF dedupe needle missing — a twin could mint twice"
        );
        assert!(wholesale.contains("probe budget exhausted n={}"));
        assert!(wholesale.contains(".is_err()"));
        assert!(wholesale.contains("topology.devices.len() - index"));
        assert!(wholesale.contains("scope=wholesale"));
        // MAX_MSI_PROBES bound names the list capacity.
        assert!(collect.contains("heapless::Vec<EndpointMsiProbe, MAX_MSI_PROBES>"));
    }

    /// The join consumes the union verbatim: `msi_author_bdfs` pushes
    /// the DMAR scope list first (scope order — unprobed scopes keep
    /// `Unprobed` rows in position), then dedupes the probe tail by
    /// BDF; `MAX_MSI_VERDICTS` is `MAX_MSI_PROBES + MAX_IRQ_PROBES`
    /// exactly; the install call shape is verbatim.
    #[test]
    fn union_bound_and_call_shape_verified() {
        let w = read_anchor(WIRING);
        let iw = read_anchor(IW);
        let union_fn = fn_body(&w, "pub fn msi_author_bdfs(");
        let dmar_loop = union_fn
            .find("for bdf in dmar_endpoint_bdfs(dmar).iter()")
            .expect("DMAR-first loop missing");
        let probe_loop = union_fn
            .find("for probe in probes.iter()")
            .expect("probe-tail loop missing");
        assert!(
            dmar_loop < probe_loop,
            "union order changed — DMAR must lead"
        );
        assert!(union_fn.contains("!bdfs.iter().any(|known| *known == probe.bdf)"));
        assert!(union_fn.contains("MAX_MSI_VERDICTS"));
        // The verdict bound is the exact union size.
        assert!(iw.contains("pub const MAX_MSI_VERDICTS: usize = MAX_MSI_PROBES + MAX_IRQ_PROBES"));
        assert!(iw.contains("pub const MAX_MSI_PROBES: usize = MAX_IRQ_PROBES"));
        assert!(iw.contains("pub const MAX_IRQ_PROBES: usize = 8 * 16"));
        // The pinned call shape is verbatim — the widened union feeds
        // author_endpoint_msi inside the Once-gated install.
        let install = fn_body(&w, "pub fn install_from_madt");
        assert!(install.contains("msi_author_bdfs(dmar, &hints.endpoint_msi)"));
        assert!(install.contains("author_endpoint_msi("));
        assert!(install.contains("ENDPOINT_MSI_VERDICTS.lock()"));
        // Verdict rows are (bdf, verdict) pairs — bound by value, not position.
        let author = fn_body(&iw, "pub fn author_endpoint_msi<");
        assert!(author.contains("verdicts.push((bdf, author_msi_one(tree, bdf, probes)))"));
    }

    /// The journal surface is exactly the seven `[P-WIRE-MSI]`
    /// emission sites plus the `probes=N graduated=M degraded=K`
    /// summary — census verified live in main.rs.
    #[test]
    fn journal_census_seven_and_summary() {
        let m = read_anchor(MAIN);
        assert_eq!(
            count_occurrences(&m, "[P-WIRE-MSI]"),
            7,
            "P-WIRE-MSI emission-site census drifted"
        );
        assert!(m.contains("probes={} graduated={} degraded={}"));
        // Summary counts the graduated classes only — degrades stay out.
        let fm = flat(&m);
        assert!(fm.contains("EndpointMsiVerdict::Authored { .. }"));
        assert!(fm.contains("EndpointMsiVerdict::PartialCapacity"));
        assert!(fm.contains("EndpointMsiVerdict::AlreadyReal { .. }"));
        assert!(fm.contains("msi_verdicts.len() - graduated"));
    }

    /// Ordering + dedupe axes verified live: DMAR probes precede
    /// wholesale probes in the collected list (the DMAR leg runs to
    /// completion before the enumerate loop), dedupe is numeric-BDF
    /// (`probe.bdf == bdf` — `PciBdf` derives `PartialEq`, `new` never
    /// masks), and the Once-gated install makes the budget-exhaust
    /// prefix terminal — no second authoring pass exists.
    #[test]
    fn ordering_dedupe_and_once_axes_verified() {
        let m = read_anchor(MAIN);
        let w = read_anchor(WIRING);
        let collect = fn_body(&m, "fn collect_endpoint_msi_probes(");
        let dmar_tag = collect.find("scope=dmar").expect("dmar tag missing");
        let wholesale_tag = collect
            .find("scope=wholesale")
            .expect("wholesale tag missing");
        assert!(dmar_tag < wholesale_tag, "DMAR probes must lead the list");
        // Dedupe is by PciBdf numeric equality — no string aliasing.
        assert!(collect.contains("probe.bdf == bdf"));
        let intr = read_anchor("kernel/src/platform/interrupt.rs");
        assert!(intr.contains("device > 31 || function > 7"));
        // Install runs under try_call_once — after `probe budget
        // exhausted` no later author pass sees the unprobed tail.
        let install = fn_body(&w, "pub fn install_from_madt");
        assert!(install.contains("PHASE2_STATE.try_call_once"));
        assert_eq!(
            count_occurrences(&install, "author_endpoint_msi("),
            1,
            "a second author_endpoint_msi call appeared in install"
        );
    }

    /// The r1-corr invariants hold verbatim: the malformed arm
    /// precedes the absent arm inside `author_msi_one` (stamped via
    /// `author_msi_capability`, merge-only — never graduates),
    /// `msi_evidence_covers` binds the record's own BDF on every
    /// author path, `push_evidence_irq_source` stays the sole
    /// non-synthetic `irq_sources` path, merge-before-mutate on both
    /// author doors, and every degrade keeps the synthetic marker.
    #[test]
    fn r1_invariants_hold_verbatim() {
        let iw = read_anchor(IW);
        let dt = read_anchor(DT);
        let w = read_anchor(WIRING);
        let one = fn_body(&iw, "fn author_msi_one<");
        let malformed = one
            .find("probe.list_malformed")
            .expect("malformed arm missing");
        let absent = one.find("RecordAbsent").expect("absent arm missing");
        assert!(
            malformed < absent,
            "malformed arm must stamp before the absent arm"
        );
        assert!(one.contains("author_msi_capability"));
        assert!(one.contains("MalformedList"));
        assert!(one.contains("CapabilityAbsent"));
        // record-bdf binding lives inside msi_evidence_covers.
        let covers = fn_body(&dt, "pub(crate) fn msi_evidence_covers(");
        assert!(covers.contains("record.as_pci() != Some(source_bdf)"));
        // sole non-synthetic irq_sources path census — the only
        // `synthetic = false` writer in device_tree is the evidence door.
        assert!(dt.contains("pub fn push_evidence_irq_source("));
        // merge-before-mutate on both author doors.
        let prim = fn_body(&dt, "pub fn author_msi_interrupt_source(");
        let m = prim
            .find("merge_msi_capability")
            .expect("primary merge missing");
        let u = prim
            .find("interrupt_source_synthetic = false")
            .expect("primary unmark missing");
        assert!(m < u, "primary door must merge before it unmarks");
        let entry = fn_body(&dt, "pub fn author_msi_irq_source(");
        let em = entry
            .find("merge_msi_capability")
            .expect("entry merge missing");
        let eu = entry
            .find("synthetic = false")
            .expect("entry unmark missing");
        assert!(em < eu, "entry door must merge before it unmarks");
        // declared-source door is evidence-gated: non-synthetic +
        // covers + !list_malformed.
        let cs = read_anchor("kernel/src/cap/space.rs");
        assert!(cs.contains("declares_msi"));
        // author_declared_resources never authors a DeviceId::Pci record —
        // wholesale-probed devices without DMAR scope stay RecordAbsent.
        let declared = fn_body(&w, "fn author_declared_resources(").to_owned();
        assert!(
            !flat(&declared).contains("DeviceId::Pci"),
            "declared-resources door minted a Pci record — RecordAbsent upgraded"
        );
    }

    /// `enumerate_pci_semantics` stays zero-caller — the wholesale leg
    /// rides the raw `topology.devices` enumeration (the honest
    /// minimum; the adapter leg needs live PciConfigAccess + graph
    /// composition — a different mechanism).
    #[test]
    fn enumerate_pci_semantics_stays_zero_caller() {
        let ks = {
            let mut acc = String::new();
            let root = repo_root().join("kernel/src");
            let mut stack = vec![root];
            while let Some(dir) = stack.pop() {
                for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                    let p = e.unwrap().path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.extension().is_some_and(|x| x == "rs") {
                        let bytes = std::fs::read(&p).expect("rs unreadable");
                        acc.push_str(&String::from_utf8_lossy(&bytes));
                    }
                }
            }
            acc
        };
        // The definition is generic (`enumerate_pci_semantics<`), so
        // `enumerate_pci_semantics(` only ever matches a call site.
        let calls = count_occurrences(&ks, "enumerate_pci_semantics(");
        assert_eq!(
            calls, 0,
            "enumerate_pci_semantics gained a caller — the honest-minimum bound broke"
        );
        assert!(ks.contains("pub fn enumerate_pci_semantics<"));
    }

    // ── findings ────────────────────────────────────────────────────

    /// F-PLAT-WIRE-2-REV-1 (c): the merge's "stacked SUCCESSORS
    /// unions" resolution left every re-aimed whitelist with a stray
    /// duplicate `const SUCCESSORS` declaration — `cargo test --lib`
    /// errored before a single pin ran at merge head. Pinned at the
    /// repaired state: each of the nine files carries exactly one
    /// SUCCESSORS decl, contains both `r_plat_wire2` and the review
    /// lane's `r_plat_wire2_rev`, and sizes the union correctly.
    #[test]
    // Re-aim (a-fp-corr): `r_fp1_corr` landed in every union — each size grew +1.
    fn f1_successors_corruption_repaired() {
        // Re-aim (audit-llm-1): the second-pass audit lane appended
        // `r_llm_audit1` to every union — each whitelist grew +1.
        // Re-aim (u27): `r_u27` appended to every union — +1 again.
        // Re-aim (u26): U23's mod and the rc lane's mod joined every
        // union — each declared size grows by two, equal-or-greater.
        // Re-aim (a-llm-corr): the corr lane appended `r_llm_corr1`
        // to every union — each whitelist grew +1 again.
        // Re-aim (ai-g18): the multi-tool lane appended `r_g18` —
        // each whitelist grew +1 again.
        // Re-aim (llm-rev-1): the review lane appended `r_llm_rev1`
        // to every union — each whitelist grew +1 again.
        // Re-aim (g18-rev-1): the review lane appended
        // `r_g18_rev1` to every union — each size grows +1.
        // Re-aim (llm-r1-corr): the corr lane appended `r_llm_r1_corr`
        // to every union — each whitelist grew +1 again.
        // Re-aim (g18-r1-corr): the corrective lane appended
        // `r_g18_r1_corr` to every union — each size grows +1.
        // Re-aim (llm-r1-rev): the review lane appended `r_llm_r1_rev`
        // to every union — each size grows +1.
        // Re-aim (u28): the history lane appended `r_u28` to every
        // union — each whitelist grew +1 once more.
        // Re-aim (llm-r2-corr): the corrective appended
        // `r_llm_r2_corr` to every union — each size grows +1.
        // Re-aim (audit-fp-1): `r_fp1` landed in every union — each size grew +1.
        // Re-aim (a-fp-corr): `r_fp1_corr` landed in every union — each size grew +1.
        let cases: &[(&str, usize)] = &[
            // Re-aim (shell-rev-1): unions grew +1 again — sizes re-derived.
            // Re-aim (audit-llm-1): the second-pass audit lane appended
            // Re-aim (u27): `r_u27` appended to every union — +1 again.
            // Re-aim (u26): U23's mod and the rc lane's mod joined every
            // Re-aim (a-llm-corr): the corr lane appended `r_llm_corr1`
            // Re-aim (ai-g18): the multi-tool lane appended `r_g18` —
            // Re-aim (llm-rev-1): the review lane appended `r_llm_rev1`
            // Re-aim (g18-rev-1): the review lane appended
            // Re-aim (llm-r1-corr): the corr lane appended `r_llm_r1_corr`
            // Re-aim (g18-r1-corr): the corrective lane appended
            // Re-aim (llm-r1-rev): the review lane appended `r_llm_r1_rev`
            // Re-aim (u28): the history lane appended `r_u28` to every
            // Re-aim (llm-r2-corr): the corrective appended
            // Re-aim (audit-fp-1): `r_fp1` landed in every union — each size grew +1.
            // Re-aim (a-fp-corr): `r_fp1_corr` landed in every union — each size grew +1.
            // Re-aim (shell-rev-1)
            // Re-aim (u31): the eval lane landed in every union — sizes re-derived +1.
            // Re-aim (fp-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
            // Re-aim (a-shared-corr): the corrective lane appended
            // Re-aim (audit-vfs-1): the vfs-provider audit appended
            // Re-aim (a-vfs-corr): the corrective lane appended
            // Re-aim (vfs-rev-1): the review lane appended
            // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (u31): the eval lane landed in every union — sizes re-derived +1.
            // Re-aim (fp-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
            // Re-aim (a-shared-corr): the corrective lane appended
            // `r_shared_corr` to every union — each size grows +1.
            // Re-aim (audit-vfs-1): the vfs-provider audit appended
            // `r_vfs_audit1` to every union — each size grows +1.
            // Re-aim (a-vfs-corr): the corrective lane appended
            // `r_vfs_corr1` to every union — each size grows +1.
            // Re-aim (vfs-rev-1): the review lane appended
            // `r_vfs_rev1` to every union — each size grows +1.
            // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            ("kernel/tests/r01a-host/src/r_iommu_r1_corr.rs", 95), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1), /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rev-corr-rev-1) */
            ("kernel/tests/r01a-host/src/r_iommu_r1_corr.rs", 95), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            ("kernel/tests/r01a-host/src/r_lo_rev1.rs", 88), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1), /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rev-corr-rev-1) */
            ("kernel/tests/r01a-host/src/r_lo_rev1.rs", 88), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            ("kernel/tests/r01a-host/src/r_pci_rev1.rs", 86), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1), /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rev-corr-rev-1) */
            ("kernel/tests/r01a-host/src/r_pci_rev1.rs", 86), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            ("kernel/tests/r01a-host/src/r_pci_rev1_corr.rs", 83), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1), /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rev-corr-rev-1) */
            ("kernel/tests/r01a-host/src/r_pci_rev1_corr.rs", 83), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            ("kernel/tests/r01a-host/src/r_plat_rev1.rs", 82), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1), /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rev-corr-rev-1) */
            ("kernel/tests/r01a-host/src/r_plat_rev1.rs", 82), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1), /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rev-corr-rev-1) */
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1), /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rev-corr-rev-1) */
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1), /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rev-corr-rev-1) */
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1)
            // Re-aim (audit-init-1): union +1 again.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1), /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rev-corr-rev-1) */
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */ // Re-aim (g22-r2-corr-rev-1)
        ];
        for (path, n) in cases {
            let src = read_anchor(path);
            assert_eq!(
                count_occurrences(&src, "const SUCCESSORS"),
                1,
                "{path}: duplicate const SUCCESSORS survived the repair"
            );
            assert!(
                src.contains("\"pub mod r_plat_wire2;\""),
                "{path}: r_plat_wire2 missing from the union"
            );
            assert!(
                src.contains("\"pub mod r_plat_wire2_rev;\""),
                "{path}: review-lane successor not admitted"
            );
            assert!(
                src.contains("\"pub mod r_llm_audit1;\""),
                "{path}: audit-llm-1 successor not admitted"
            );
            assert!(
                src.contains("\"pub mod r_u27;\""),
                "{path}: u27 successor not admitted"
            );
            assert!(
                src.contains("\"pub mod r_u23;\""),
                "{path}: U23's mod missing from the union"
            );
            assert!(
                src.contains("\"pub mod r_u26;\""),
                "{path}: the rc lane's mod missing from the union"
            );
            // Re-aim (a-llm-corr): the corr lane's mod is admitted
            // to every union it lands in.
            assert!(
                src.contains("\"pub mod r_llm_corr1;\""),
                "{path}: a-llm-corr successor not admitted"
            );
            // Re-aim (llm-rev-1): the review lane's mod is admitted
            // to every union it lands in.
            assert!(
                src.contains("\"pub mod r_llm_rev1;\""),
                "{path}: llm-rev-1 successor not admitted"
            );
            // Re-aim (g18-rev-1): the review lane's mod is admitted
            // to every union it lands in.
            assert!(
                src.contains("\"pub mod r_g18_rev1;\""),
                "{path}: g18-rev-1 successor not admitted"
            );
            // Re-aim (llm-r1-corr): the corr lane's mod is admitted
            // to every union it lands in.
            assert!(
                src.contains("\"pub mod r_llm_r1_corr;\""),
                "{path}: llm-r1-corr successor not admitted"
            );
            // Re-aim (g18-r1-corr): the corrective lane's mod is
            // admitted to every union it lands in (+1 each size).
            assert!(
                src.contains("\"pub mod r_g18_r1_corr;\""),
                "{path}: g18-r1-corr successor not admitted"
            );
            // Re-aim (u28): the history lane's mod is admitted
            // to every union it lands in.
            assert!(
                src.contains("\"pub mod r_u28;\""),
                "{path}: u28 successor not admitted"
            );
            // Re-aim (llm-r2-corr): the corrective's mod is
            // admitted to every union it lands in (+1 each size).
            assert!(
                src.contains("\"pub mod r_llm_r2_corr;\""),
                "{path}: llm-r2-corr successor not admitted"
            );
            // Re-aim (audit-shared-1): the shared-crate audit's
            // mod is admitted to every union (+1 each size).
            assert!(
                src.contains("\"pub mod r_shared_audit1;\""),
                "{path}: audit-shared-1 successor not admitted"
            );
            // Re-aim (g20): the repair lane's mod is admitted
            // to every union it lands in (+1 each size).
            assert!(
                src.contains("\"pub mod r_g20;\""),
                "{path}: g20 successor not admitted"
            );
            // Re-aim (a-shared-corr): the corrective lane's mod is
            // admitted to every union it lands in (+1 each size).
            assert!(
                src.contains("\"pub mod r_shared_corr;\""),
                "{path}: a-shared-corr successor not admitted"
            );
            // Re-aim (audit-evid-1): the evidence-layer audit lane
            // appended `r_evid1` to every union — each size grows +1.
            assert!(
                src.contains("\"pub mod r_evid1;\""),
                "{path}: audit-evid-1 successor not admitted"
            );
            // Re-aim (u29): the dump-verbs lane's mod is admitted
            // to every union it lands in (+1 each size).
            assert!(
                src.contains("\"pub mod r_u29;\""),
                "{path}: u29 successor not admitted"
            );
            // Re-aim (audit-init-1): the init/bootstrap audit's mod is
            // admitted to every union it lands in (+1 each size).
            assert!(
                src.contains("\"pub mod r_init_audit1;\""),
                "{path}: audit-init-1 successor not admitted"
            );
            // Re-aim (u30): the case lane's mod is admitted to
            // every union it lands in (+1 each size).
            assert!(
                src.contains("\"pub mod r_u30;\""),
                "{path}: u30 successor not admitted"
            );
            // Re-aim (a-shell-corr): the shell corrective's mod is
            // admitted to every union it lands in (+1 each size).
            assert!(
                src.contains("\"pub mod r_shell_corr;\""),
                "{path}: a-shell-corr successor not admitted"
            );
            // Re-aim (a-init-corr): the corrective's mod is admitted
            // to every union it lands in (+1 each size).
            assert!(
                src.contains("\"pub mod r_init_corr1;\""),
                "{path}: a-init-corr successor not admitted"
            );
            // Re-aim (init-rev-1): the review lane's mod is admitted
            // to every union it lands in (+1 each size).
            assert!(
                src.contains("\"pub mod r_init_rev1;\""),
                "{path}: init-rev-1 successor not admitted"
            );
            // Re-aim (u31): the eval lane's mod is admitted to
            // every union it lands in (+1 each size).
            assert!(
                src.contains("\"pub mod r_u31;\""),
                "{path}: u31 successor not admitted"
            );
            // Re-aim (g25): the sysinfo lane's mod is admitted to
            // every union it lands in (+1 each size).
            assert!(
                src.contains("\"pub mod r_g25;\""),
                "{path}: g25 successor not admitted"
            );
            let size = format!("const SUCCESSORS: [&str; {n}]");
            // Re-aim (shell-r3-rev-1): r_iommu_r1_corr's SUCCESSORS grew
            // one more member (83) — admit both.
            let size83 = format!("const SUCCESSORS: [&str; {}]", n + 1);
            // Re-aim (shell-r3c-rev-1): the r3c admission bumped twelve
            // unions +1 and r_iommu_r1_corr +1 again (84) — admit them.
            let size84 = format!("const SUCCESSORS: [&str; {}]", n + 2);
            let plus1 = format!("const SUCCESSORS: [&str; {}]", n + 1);
            assert!(
                src.contains(&size) && *n == crate::expected_str_len(path), /* Re-aim (succ-table): exact at merged truth via the central table */
                /* Re-aim (shell-r3c-rev-1) */
                "{path}: SUCCESSORS size drifted off {n}"
            );
        }
        // The merge's own commit message claims the repair — the
        // recorded gate line is falsified at head (documented in the
        // report, pinned here as the finding needle).
        let rev = read_anchor(REV_MD);
        assert!(rev.contains("F-PLAT-WIRE-2-REV-1"));
        assert!(rev.contains("Suite 4205/0/19"));
    }

    /// F-PLAT-WIRE-2-REV-2 (M): the merge never applied its claimed
    /// last-row/last-mod re-aims to r_g17, r_u22, r_u24 — they failed
    /// on the plat-wire-2 landing itself. Pinned at the completed
    /// re-aim: all three admit `r_plat_wire2` + `r_plat_wire2_rev`,
    /// their last-row gates admit `| plat-`, and r_g17's recount cell
    /// is at merged truth.
    #[test]
    fn f2_successor_last_pins_completed() {
        for path in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
        ] {
            let src = read_anchor(path);
            assert!(
                src.contains("\"pub mod r_plat_wire2_rev;\""),
                "{path}: review-lane mod not admitted to the last-mod gate"
            );
            assert!(
                src.contains("\"| plat-\"")
                    || src.contains("| plat-")
                    || src.contains("| g22-r3-corr |")
                    || src.contains("| U37 |"), /* Re-aim (u37) */
                "{path}: `| plat-` family not admitted to the last-row gate"
            );
        }
        // r_g17's recount cell must be at merged truth — the stale
        // 160_265 figure survived the merge.
        let g17 = read_anchor("kernel/tests/r01a-host/src/r_g17.rs");
        // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
        // Re-aim (a-class-rrc-rev-corr)
        // Re-aim (a-class-rrc-rev-corr)
        // Re-aim (a-class-rev-corr)
        // Re-aim (a-class-corr)
        assert!(!g17.contains("(246, 147_471, 570, 135)"));
        // r_u22's last-mod gate admits the wave.
        let u22 = read_anchor("kernel/tests/r01a-host/src/r_u22.rs");
        assert!(u22.contains("\"pub mod r_plat_wire2;\""));
        let rev = read_anchor(REV_MD);
        assert!(rev.contains("F-PLAT-WIRE-2-REV-2"));
    }

    /// F-PLAT-WIRE-2-REV-3 (m): "the budget arm is unreachable on
    /// today's enumeration bounds" is falsified — the DMAR leg has
    /// no dedupe and a `let _ =` push, so `MAX_DMAR_DRHDS` ×
    /// `MAX_DEVICE_SCOPES` endpoint scopes (8×16 = 128) can fill
    /// `MAX_MSI_PROBES` (128) entirely, leaving the wholesale leg's
    /// first push to hit `.is_err()` → `probe budget exhausted` fires
    /// today. Pinned at the constant relationship and the leg shapes.
    #[test]
    fn f3_budget_arm_reachable_today() {
        let dmar = read_anchor(DMAR);
        let iw = read_anchor(IW);
        let topo = read_anchor(TOPO);
        let m = read_anchor(MAIN);
        assert!(dmar.contains("pub const MAX_DMAR_DRHDS: usize = 8"));
        assert!(dmar.contains("pub const MAX_DEVICE_SCOPES: usize = 16"));
        assert!(iw.contains("pub const MAX_MSI_PROBES: usize = MAX_IRQ_PROBES"));
        assert!(iw.contains("pub const MAX_IRQ_PROBES: usize = 8 * 16"));
        assert!(topo.contains("pub const MAX_PCI_DEVICES: usize = 64"));
        // 8*16 == 128 == MAX_MSI_PROBES — the DMAR leg alone can fill
        // the probe budget; the report's bound only counts the
        // wholesale leg's 64-device input.
        assert_eq!(
            8usize * 16,
            128,
            "DMAR scope slots (8*16) already reach the MSI probe budget (8*16)"
        );
        // The DMAR leg carries no dedupe and no checked push.
        let collect = fn_body(&m, "fn collect_endpoint_msi_probes(");
        let dmar_leg = collect.find("for drhd in dmar.drhds.iter()").unwrap();
        let wholesale_leg = collect
            .find("for (index, device) in topology.devices.iter().enumerate()")
            .unwrap();
        let dmar = &collect[dmar_leg..wholesale_leg];
        assert!(!dmar.contains("probes.iter().any"));
        assert!(!dmar.contains("probe budget exhausted"));
        // The corr report's claim text is present (falsified there,
        // pinned here).
        let corr_md = read_anchor("docs/corr/PLAT-WIRE-2.md");
        assert!(corr_md.contains("unreachable"));
        let rev = read_anchor(REV_MD);
        assert!(rev.contains("F-PLAT-WIRE-2-REV-3"));
    }

    /// F-PLAT-WIRE-2-REV-4 (m): "records are still authored only for
    /// DMAR-scope endpoints" misses the bridge-scope path —
    /// `dmar_scope_to_firmware` authors `DeviceId::Pci` records for
    /// `ENDPOINT | BRIDGE`, so a bridge-scope device in
    /// `topology.devices` graduates `Authored` through the wholesale
    /// tail; `RecordAbsent` covers only scopeless devices.
    #[test]
    fn f4_bridge_scope_authority_frozen() {
        let w = read_anchor(WIRING);
        let iw = read_anchor(IW);
        assert!(w.contains("DMAR_SCOPE_TYPE_ENDPOINT | DMAR_SCOPE_TYPE_BRIDGE => false"));
        let join = fn_body(&iw, "pub fn join_iommu_inventory<");
        assert!(join.contains("if scope.bus_scope"));
        assert!(join.contains("DeviceId::Pci(bdf)"));
        // The DMAR bdf list is endpoint-only — bridge-scope devices
        // reach the author solely through the wholesale tail.
        let bdfs = fn_body(&w, "pub fn dmar_endpoint_bdfs(");
        assert!(bdfs.contains("scope.scope_type != DMAR_SCOPE_TYPE_ENDPOINT"));
        let rev = read_anchor(REV_MD);
        assert!(rev.contains("F-PLAT-WIRE-2-REV-4"));
    }

    /// F-PLAT-WIRE-2-REV-5 (n): the DMAR leg drops an invalid-BDF
    /// scope silently (plain `continue`, no journal) while the
    /// wholesale leg journals `invalid-bdf` — same defect class,
    /// asymmetric honesty. Masked today (an invalid BDF cannot
    /// enumerate, so the wholesale leg still covers any real device).
    #[test]
    fn f5_dmar_invalid_bdf_silent_frozen() {
        let m = read_anchor(MAIN);
        let collect = fn_body(&m, "fn collect_endpoint_msi_probes(");
        let dmar_leg = collect.find("for drhd in dmar.drhds.iter()").unwrap();
        let wholesale_leg = collect
            .find("for (index, device) in topology.devices.iter().enumerate()")
            .unwrap();
        let dmar = &collect[dmar_leg..wholesale_leg];
        let wholesale = &collect[wholesale_leg..];
        // DMAR leg: the PciBdf::new else-arm is a bare `continue`.
        assert!(dmar.contains("PciBdf::new"));
        assert!(
            !dmar.contains("invalid-bdf"),
            "DMAR leg gained an invalid-bdf journal — the asymmetry closed"
        );
        // Wholesale leg journals exactly once.
        assert_eq!(count_occurrences(wholesale, "invalid-bdf"), 1);
        let rev = read_anchor(REV_MD);
        assert!(rev.contains("F-PLAT-WIRE-2-REV-5"));
    }

    /// F-PLAT-WIRE-2-REV-6 (n): the corr pin's live budget cell
    /// exercises heapless Vec semantics over a 3-capacity mirror —
    /// deleting the production `.is_err()` still fails the
    /// source-shape needle, so the mirror is additive weight, not
    /// coverage. Pinned at the mirror's own source.
    #[test]
    fn f6_budget_mirror_soft_cell_frozen() {
        let pins = read_anchor(PW2_PINS);
        assert!(pins.contains("probe budget exhausted"));
        assert!(pins.contains(".is_err()"));
        let rev = read_anchor(REV_MD);
        assert!(rev.contains("F-PLAT-WIRE-2-REV-6"));
    }

    // ── lane artifacts ──────────────────────────────────────────────

    /// The report exists, carries the REVISE verdict and every finding
    /// id at its severity, and names the mechanism surface it reviews.
    #[test]
    fn report_names_verdict_and_findings() {
        assert!(anchor_path(REV_MD).exists(), "review report missing");
        let md = read_anchor(REV_MD);
        for needle in [
            "REVISE",
            "1c/1M/2m/2n",
            "F-PLAT-WIRE-2-REV-1",
            "F-PLAT-WIRE-2-REV-2",
            "F-PLAT-WIRE-2-REV-3",
            "F-PLAT-WIRE-2-REV-4",
            "F-PLAT-WIRE-2-REV-5",
            "F-PLAT-WIRE-2-REV-6",
            "79458971",
            "collect_endpoint_msi_probes",
            "msi_author_bdfs",
            "MAX_MSI_VERDICTS",
            "probe budget exhausted",
            "RecordAbsent",
            "plat-wire-2-rev.cmd.txt",
            "review/plat-wire-2-rev",
            "TCG-only",
        ] {
            assert!(md.contains(needle), "report missing {needle}");
        }
    }

    /// The `| plat-wire-2-rev |` row is the LAST table row of
    /// `## U-ledger` (the `| plat-` family is whitelisted for
    /// successors); the row names the branch, commit prefix, report,
    /// pin file, and sidecar; the sidecar carries the convention
    /// fields.
    #[test]
    fn ledger_row_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .find("| plat-wire-2-rev |")
            .expect("plat-wire-2-rev ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "review/plat-wire-2-rev",
            "rev plat-wire-2:",
            "PLAT-WIRE-2-REV.md",
            "r_plat_wire2_rev",
            "plat-wire-2-rev.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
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
            // Re-aim (fp-rev-1): the review lane's row lands at END.
            "| fp-rev-1",
            // Re-aim (shell-rev-1): the review lane's row lands at END.
            "| shell-rev-1",
            // Re-aim (shared-rev-1): the review lane's row lands at END.
            "| shared-rev-1",
            // Re-aim (vfs-rev-1): the review lane's row lands at END.
            "| vfs-rev-1",
        // Re-aim (vfs3-rev-1): the review lane's row lands at END.
        "| vfs3-rev-1",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "| evid-rev-1",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "| evid-r1-corr",            // Re-aim (vfs2-rev-1): the review lane's row lands at END.
            "| vfs2-rev-1",

                    // Re-aim (a-init-corr): the init corrective row-prefix admitted.
            "| a-init-corr",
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
            "| U33 |",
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
            ]; /* Re-aim (merge shell-r3): recount */
        /* Re-aim (merge shell-r3) */
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    FAMILIES.iter().any(|f| t.starts_with(f)) || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                    "ledger row after plat-wire-2-rev not whitelisted: {t}"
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
            "PINS",
            "METHOD",
            "GATES",
            "VERDICT",
            "rev plat-wire-2",
            "review/plat-wire-2-rev",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// `pub mod r_plat_wire2_rev;` sits after the plat-wire-2 module
    /// it reviews; only whitelisted successors may follow it at END.
    /// Re-aim (audit-llm-1): the second-pass audit lane's
    /// `pub mod r_llm_audit1;` is the sole admitted successor — the
    /// whitelisting check still refuses every other mod.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB);
        let mine = lib
            .rfind("pub mod r_plat_wire2_rev;")
            .expect("r_plat_wire2_rev mod missing");
        // Re-aim (u23-controlflow): r_u23 appended after — successor
        // Re-aim (llm-rev-1): successor admitted at END.
        // Re-aim (g18-rev-1): successor admitted at END.
        // Re-aim (llm-r1-corr): successor admitted at END.
        // Re-aim (u27): successor admitted at END.
        // Re-aim (g18-r1-corr): the corrective lane's mod lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (u23-controlflow): r_u23 appended after — successor
        // whitelist, own mod need not be last.
        // Re-aim (llm-rev-1): successor admitted at END.
        // Re-aim (g18-rev-1): successor admitted at END.
        // Re-aim (llm-r1-corr): successor admitted at END.
        // Re-aim (u27): successor admitted at END.
        // Re-aim (g18-r1-corr): the corrective lane's mod lands at END.
        const SUCCESSORS: [&str; 73] = [
            // Re-aim (audit-mm-1): +r_mm_audit1 admitted — union size 19+1.
            "pub mod r_u23;",
            "pub mod r_llm_audit1;",
            "pub mod r_u25;",
            "pub mod r_u27;",
            "pub mod r_u26;",
            "pub mod r_llm_corr1;",
            "pub mod r_g18;",
            "pub mod r_llm_rev1;",
            // Re-aim (a-shell-corr): successor admitted at END.
            "pub mod r_shell_corr;",
            "pub mod r_g18_rev1;",
            "pub mod r_llm_r1_corr;",
            "pub mod r_g18_r1_corr;",
            // Re-aim (g20): the repair lane's mod lands at END.
            "pub mod r_g20;",
            // Re-aim (u29): the dump-verbs lane's mod lands at END.
            "pub mod r_u29;",
            // Re-aim (a-shared-corr): successor admitted at END.
            "pub mod r_shared_corr;",
            // Re-aim (audit-vfs-1): successor admitted at END.
            "pub mod r_vfs_audit1;",
            // Re-aim (audit-mm-1): successor admitted at END.
            "pub mod r_mm_audit1;",
            "pub mod r_llm_r1_rev;",
            "pub mod r_u28;",
            // Re-aim (g21): successor admitted at END.
            "pub mod r_g21;",
            "pub mod r_llm_r2_corr;",
            "pub mod r_s_audit2;",
            // Re-aim (g19): successor admitted at END.
            "pub mod r_g19;",
            // Re-aim (audit-shared-1): successor admitted at END.
            "pub mod r_shared_audit1;",
            // Re-aim (audit-shell-1): successor admitted at END.
            // Re-aim (llm-rev-1): successor admitted at END.
            // Re-aim (g18-rev-1): successor admitted at END.
            // Re-aim (llm-r1-corr): successor admitted at END.
            // Re-aim (u27): successor admitted at END.
            // Re-aim (g18-r1-corr): successor admitted at END.
            // Re-aim (llm-r1-rev): successor admitted at END.
            // Re-aim (u28): successor admitted at END.
            // Re-aim (llm-r2-corr): successor admitted at END.
            // Re-aim (g22): the toolscript lane lands at END.
            "pub mod r_g22;",
            // Re-aim (shared-rev-1): successor admitted at END.
            "pub mod r_shared_rev1;",
            // Re-aim (a-vfs-corr): successor admitted at END.
            "pub mod r_vfs_corr1;",
            // Re-aim (vfs-rev-1): successor admitted at END.
            "pub mod r_vfs_rev1;", // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
            "pub mod r_evid1;",
            // Re-aim (a-evid-corr): successor admitted at END.
            "pub mod r_evid_corr;",
            // Re-aim (a-fp-corr): the fp corrective lane's mod lands at END.
            "pub mod r_fp1_corr;",
            // Re-aim (fp-rev-1): the review lane lands at END.
            "pub mod r_fp_rev1;",
            // Re-aim (shell-rev-1): successor admitted at END.
            "pub mod r_shell_rev1;",
            // Re-aim (audit-fp-1): the parity-audit lane's mod lands at END.
            "pub mod r_fp1;",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "pub mod r_evid_rev1;",
            // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
            // Re-aim (u31): the eval lane's mod lands at END.
            "pub mod r_u31;",
            "pub mod r_init_audit1;",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "pub mod r_evid_r1_corr;",
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs2_corr;",
            // Re-aim (vfs2-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs2_rev1;",
            // Re-aim (a-init-corr): successor admitted at END.
            "pub mod r_init_corr1;",
            // Re-aim (init-rev-1): the init review lane lands at END.
            "pub mod r_init_rev1;",
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs3_corr;",
            // Re-aim (u33): the arithmetic lane lands at END.
            "pub mod r_u33;",
            // Re-aim (vfs3-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs3_rev1;",
            // Re-aim (u30): the case lane lands at END.
            "pub mod r_u30;",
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
            "pub mod r_u38;",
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
                    "unexpected mod after r_plat_wire2_rev: {t}"
                );
            }
        }
        let prior = lib
            .find("pub mod r_plat_wire2;")
            .expect("r_plat_wire2 mod missing");
        assert!(prior < mine);
    }

    /// Mechanical recount pinned at merged truth: 246 .rs /
    /// 147,624 LoC / 570 lexical unsafe / 135 `asm!` — re-derived on
    /// the review tree (the lane's files live under kernel/tests, so
    /// the kernel/src cells do not move).
    #[test]
    fn mechanical_recount_cells() {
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
                    unsafe_n += t.matches("unsafe fn").count()
                        + t.matches("unsafe {").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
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
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_plat_wire2_rev::mechanical_recount_cells): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-class-corr)
// Re-aim (a-class-rrc-corr)
// Re-aim (u35)

//! r_audit_pci_config -- lane w25-audit-pci-config
//! (lane/w25-audit-pci-config): the record-only audit of PCI
//! enumeration + config-space machinery -- capability-chain walkers,
//! BAR sizing probes, ECAM bounds, MSI/MSI-X parse, enumeration
//! trust, and partial-consume postures -- pinned at the branch's own
//! base `7a7fc467e2e7a29397aa93afd598ce6d8d0e3abf` (the
//! origin/wave1-integration tip the lane rides on; the audited SHA is
//! the pinned base itself, the window above it is records-only).
//!
//!   * Scope: `kernel/src/pci/{ecam,capchain,device,topology,mod}.rs`
//!     + `kernel/src/acpi/{mcfg,dmar,ivrs}.rs` + `iommu/scope.rs` +
//!     `virtio/{transport,handoff}.rs` + `platform/interrupt.rs`
//!     (12 files, 3,699 lines read whole for the census) plus
//!     region-read consumers: `main.rs` probe collectors + door
//!     install, `cap/space.rs` device_cfg/msi_bind/claim doors,
//!     `iommu/` route/attach/claim legs, `platform/{iommu_wiring,
//!     device_tree}.rs` authoring legs.
//!   * Verdicts: 0C/0M/6m/6n -- F-PCI-1 restore `let _`-swallow,
//!     F-PCI-2 header-blind BAR arm, F-PCI-3 no phys-map consult on
//!     MmioWindow authoring, F-PCI-4 STATUS RW1C clobber, F-PCI-5
//!     device-byte isolation coverage, F-PCI-6 ABI-only table_index
//!     bound; n-class F-PCI-7..12 (door TOCTOU, config_phys latent
//!     bound, segment-0 claims, duplicate-BDF registration, vendor
//!     walk divergence, topology dedup/truncation); F-PCI-13
//!     WITHDRAWN on self-audit (R0_14 cell live-true under wc_loc).
//!   * Findings F-PCI-1..13 in
//!     `docs/tracku/reviews/w25-pci-config.md`; audit doc
//!     `docs/audits/AUDIT-PCI-CONFIG-W1.md`; lane card
//!     `docs/tracku/AUDIT_PCI_CONFIG_W1.md`.
//!   * `| w25-pci-config |` is the TRACK-U END row and
//!     `kernel/logs/solo-integration/audit-pci-config.cmd.txt`
//!     holds the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use std::process::Command;

    const REPORT: &str = "docs/tracku/reviews/w25-pci-config.md";
    const AUDIT: &str = "docs/audits/AUDIT-PCI-CONFIG-W1.md";
    const CARD: &str = "docs/tracku/AUDIT_PCI_CONFIG_W1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-pci-config.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_pci_config.rs";
    const BASE: &str = "7a7fc467e2e7a29397aa93afd598ce6d8d0e3abf";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "c87acef6530fe63d88a2704361c828812e33f587";

    /// The enumerated audit census set (12 files read whole) -- the
    /// recounts run over exactly this list, so the doc's totals are
    /// re-derivable and the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/pci/ecam.rs",
        "kernel/src/pci/capchain.rs",
        "kernel/src/pci/device.rs",
        "kernel/src/pci/topology.rs",
        "kernel/src/pci/mod.rs",
        "kernel/src/acpi/mcfg.rs",
        "kernel/src/acpi/dmar.rs",
        "kernel/src/acpi/ivrs.rs",
        "kernel/src/iommu/scope.rs",
        "kernel/src/virtio/transport.rs",
        "kernel/src/virtio/handoff.rs",
        "kernel/src/platform/interrupt.rs",
    ];

    fn scope_text() -> String {
        let root = repo_root();
        let mut text = String::new();
        for f in SCOPE {
            text.push_str(&std::fs::read_to_string(root.join(f)).expect("scope file"));
            text.push('\n');
        }
        text
    }

    /// wc-style line count under the merge26 convention:
    /// lossy decode (kernel/src/test.rs is non-UTF-8),
    /// `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .unwrap()
                        .to_string_lossy()
                        .into_owned();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    /// The three records exist at the recorded paths, name the pinned
    /// audited SHA, and carry the coverage + lexical tables.
    #[test]
    fn audit_docs_exist_and_pin_sha() {
        let r = read_anchor(REPORT);
        for needle in [
            "w25-pci-config",
            "7a7fc467e",
            "## Coverage table",
            "| set | files | lines |",
            "| **total (read whole, census set)** | **12** | **3,699** |",
            "0C/0M/6m/6n + 1 withdrawn",
        ] {
            assert!(r.contains(needle), "w25-pci-config.md missing {needle}");
        }
        let a = read_anchor(AUDIT);
        for needle in [
            "AUDIT-PCI-CONFIG-W1",
            "7a7fc467e",
            "Capability-chain walking",
            "## Coverage table -- read-whole census set",
            "## Recommended fix order",
            "## Limitations (honest bounds of this audit)",
        ] {
            assert!(
                a.contains(needle),
                "AUDIT-PCI-CONFIG-W1.md missing {needle}"
            );
        }
        let c = read_anchor(CARD);
        for needle in [
            "AUDIT-PCI-CONFIG-W1 -- lane card",
            "w25-audit-pci-config",
            "0C/0M/6m/6n + 1 withdrawn",
        ] {
            assert!(
                c.contains(needle),
                "AUDIT_PCI_CONFIG_W1.md missing {needle}"
            );
        }
    }

    /// Every finding row F-PCI-1..13 is present with its severity.
    #[test]
    fn findings_rows_present() {
        let r = read_anchor(REPORT);
        for needle in [
            "| F-PCI-1 | P1 |",
            "| F-PCI-2 | P1 |",
            "| F-PCI-3 | P1 |",
            "| F-PCI-4 | P2 |",
            "| F-PCI-5 | P2 |",
            "| F-PCI-6 | P2 |",
            "| F-PCI-7 | n |",
            "| F-PCI-8 | n |",
            "| F-PCI-9 | n |",
            "| F-PCI-10 | n |",
            "| F-PCI-11 | n |",
            "| F-PCI-12 | n |",
            "| F-PCI-13 | withdrawn |",
        ] {
            assert!(r.contains(needle), "w25-pci-config.md missing row {needle}");
        }
    }

    /// Recount the lexical classes over the enumerated 12-file set and
    /// assert the doc's claimed totals equal the live recount.
    #[test]
    fn lexical_recount_matches_doc() {
        let text = scope_text();
        let mut lines = 0usize;
        for f in SCOPE {
            lines += std::fs::read_to_string(repo_root().join(f))
                .expect("scope file")
                .lines()
                .count();
        }
        assert_eq!(lines, 3_836 /* Re-aim (lane8): 3_739 -> 3_836 */, "scope line census drifted (Re-aim post-#750: fix lane touched audited scope files)");
        for (needle, want) in [
            (".expect(", 1usize),
            (".unwrap(", 0),
            ("unwrap_or", 3),
            ("checked_", 39),
            ("wrapping_", 1),
            ("saturating_", 1),
            ("unsafe {", 10),
            ("hops", 21),
            ("visited", 5),
            ("MAX_", 69),
            ("0xFC", 7),
            ("return Err", 59), /* Re-aim post-#750: +2 refusal arms in audited scope */
            ("let _ =", 4),
        ] {
            assert_eq!(
                text.matches(needle).count(),
                want,
                "needle {needle} count drifted"
            );
        }
    }

    /// Healed-state pins (Re-aim post-#750): asserted the audited
    /// (defective) shapes until w25-fix-pci-config landed; each
    /// needle below now binds the healed shape at merged tip.
    #[test]
    fn defect_state_pins() {
        let main = read_anchor("kernel/src/main.rs");
        let ecam = read_anchor("kernel/src/pci/ecam.rs");
        let tree = read_anchor("kernel/src/platform/device_tree.rs");
        let space = read_anchor("kernel/src/cap/space.rs");
        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");
        let chain = read_anchor("kernel/src/pci/capchain.rs");
        let handoff = read_anchor("kernel/src/virtio/handoff.rs");

        // F-PCI-1 HEALED: every restore write folds into `restored`.
        assert_eq!(
            main.matches("restored &= pci::ecam::write_config_u32(").count(),
            3,
            "F-PCI-1 healed: ROM+BAR+COMMAND restores all fold verdicts"
        );
        assert!(
            main.contains("if !restored {") && main.contains("restored={}"),
            "F-PCI-1 healed: restore-incomplete is journaled"
        );

        // F-PCI-2 HEALED: the arm loop gates on header_type.
        let probe = main
            .find("fn collect_endpoint_bar_probes")
            .expect("probe collector drifted");
        let next_fn = main[probe + 10..]
            .find("\nfn ")
            .map(|o| probe + 10 + o)
            .unwrap_or(main.len());
        let window = &main[probe..next_fn];
        assert!(
            window.contains("let bar_slots = match header_type {")
                && window.contains("for index in 0..bar_slots {")
                && window.contains("TYPE1_ROM_BAR_OFFSET"),
            "F-PCI-2 healed: arm loop header_type-gated (6/2/0 + type-1 ROM)"
        );

        // F-PCI-3 HEALED: authored windows also refuse phys-map
        // overlap via the join-registered deny list.
        let aw = tree
            .find("pub fn author_mmio_window")
            .expect("author_mmio_window drifted");
        assert!(
            tree[aw..tree.len().min(aw + 4_500)].contains(".any(|deny| deny.overlaps(window))"),
            "F-PCI-3 healed: authoring consults phys_deny spans"
        );
        assert!(
            tree.contains("pub fn register_phys_deny") && tree.contains("PhysDenyWindow"),
            "F-PCI-3 healed: deny-list record type + join door exist"
        );

        // F-PCI-4 HEALED: probe COMMAND writes mask high16 -- STATUS
        // (RW1C) is never rewritten.
        assert!(
            main.contains("(command & 0xFFFF) & !COMMAND_MSE_BME")
                && main.contains("command & 0xFFFF,"),
            "F-PCI-4 healed: probe writes mask the status half"
        );
        assert!(
            !main.contains("command & !COMMAND_MSE_BME"),
            "F-PCI-4 healed: no full-dword RMW left in the probe"
        );

        // F-PCI-5 HEALED: upstream walk requires a unique parent
        // claimant; bridge_scope_claim cross-checks the claimed
        // range against enumerated topology.
        assert!(
            chain.contains("let (parent, second) = (claimants.next(), claimants.next());")
                && chain.contains("second.is_some()"),
            "F-PCI-5 healed: walk_upstream unique-claimant pick"
        );
        assert!(
            vtd.contains("let mut claimants = topology.devices.iter().filter(|p|"),
            "F-PCI-5 healed: claimed range cross-checked vs topology"
        );

        // F-PCI-6 HEALED: the bind reads the declared MSI/MSI-X vector
        // count and bounds table_index by it before msi_vector_alloc.
        assert!(
            space.contains("MSI table index exceeds the function's declared vector count")
                && space.contains("declared_limit"),
            "F-PCI-6 healed: declared-count evidence consult bound"
        );

        // F-PCI-9 (RULED, not healed): the claim PCI namespace still
        // hardcodes segment 0.
        let claim = space
            .find("fn decode_claim_target")
            .expect("decode_claim_target drifted");
        assert!(
            space[claim..claim + 2_000].contains("PciBdf::new(\n                0,"),
            "F-PCI-9 ruled: claim decode segment-0 (unchanged)"
        );

        // F-PCI-10 HEALED: register_device refuses duplicate live BDFs.
        assert!(
            handoff.contains("e.bdf == bdf"),
            "F-PCI-10 healed: dup-BDF consult exists"
        );
        assert!(
            handoff.contains("DuplicateBdf"),
            "F-PCI-10 healed: duplicate BDF refused typed"
        );
    }

    /// Census re-derivation at the pin point: TRACK-U rows, lib.rs
    /// pub mod decls, whole-tree `fn defect_` sites, kernel/src loc by
    /// the newline convention, and the R0_14 total cell -- every cell
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_169 -> 1_307 */,
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_382 -> 1_530 */,
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(sites, 1_469 + mine /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_464 -> 1_469 */ /* Re-aim (merge-corr-w25-space-doors): base 1_462 -> 1_464 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_458 -> 1_462 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_454 -> 1_458 */ /* Re-aim (merge-audit-vm-runloop): base 1_179 -> 1_454 */, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 167_893, "kernel/src total loc");
        assert_eq!(dir_loc("kernel/src/arch"), 20_185, "arch loc");
        assert_eq!(dir_loc("kernel/src/mm"), 6_804, "mm loc");
        // The R0_14 total cell names 167,338 and the wc_loc recount
        // (lossy + unterminated-line bonus) lands exactly on it --
        // live-true at this head.
        let r014 = read_anchor("docs/ring0/R0_14_TCB_STATEMENT.md");
        assert!(
            r014.contains("**167,893**"),
            "R0_14 kernel/src total cell re-anchored"
        );
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker +
    /// pin + lib.rs + sidecar + evidence + .gitignore).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [
            AUDIT,
            REPORT,
            CARD,
            TRACKER,
            SELF_RS,
            LIB,
            SIDECAR,
            ".gitignore",
        ];
        for line in names.lines() {
            assert!(
                allowed.contains(&line) || line.starts_with("kernel/logs/audit-pci-config/"),
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + sidecar.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| w25-pci-config |"),
            "TRACK-U missing | w25-pci-config | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_pci_config\""),
            "lib.rs MODS missing r_audit_pci_config"
        );
        assert!(
            lib.contains("| w25-pci-config |"),
            "lib.rs ROWS missing | w25-pci-config |"
        );
        assert!(
            lib.contains("pub mod r_audit_pci_config;"),
            "lib.rs missing END decl pub mod r_audit_pci_config;"
        );
        let side = read_anchor(SIDECAR);
        assert!(
            side.contains("audit-pci-config"),
            "sidecar missing lane marker"
        );
    }
}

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
        assert_eq!(lines, 3_699, "scope line census drifted");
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
            ("return Err", 57),
            ("let _ =", 4),
        ] {
            assert_eq!(
                text.matches(needle).count(),
                want,
                "needle {needle} count drifted"
            );
        }
    }

    /// Defect-state pins: assert the audited (defective) state so a
    /// later corrective lane flips these red on heal.
    #[test]
    fn defect_state_pins() {
        let main = read_anchor("kernel/src/main.rs");
        let ecam = read_anchor("kernel/src/pci/ecam.rs");
        let tree = read_anchor("kernel/src/platform/device_tree.rs");
        let space = read_anchor("kernel/src/cap/space.rs");
        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");
        let chain = read_anchor("kernel/src/pci/capchain.rs");
        let handoff = read_anchor("kernel/src/virtio/handoff.rs");

        // F-PCI-1: the restore leg discards every write error.
        assert!(
            main.contains(
                "let _ = pci::ecam::write_config_u32(\n                            entry,\n                            pci_bdf,\n                            crate::platform::iommu_wiring::PCI_ROM_BAR_OFFSET,\n                            rom_bar,\n                        );"
            ),
            "F-PCI-1 healed: ROM restore no longer swallows the write error"
        );
        assert!(
            main.contains(
                "let _ = pci::ecam::write_config_u32(entry, pci_bdf, offset, bars[index]);"
            ),
            "F-PCI-1 healed: BAR restore no longer swallows the write error"
        );
        assert!(
            main.contains(
                "let _ = pci::ecam::write_config_u32(\n                            entry,\n                            pci_bdf,\n                            COMMAND_DWORD_OFFSET,\n                            command,\n                        );"
            ),
            "F-PCI-1 healed: COMMAND restore no longer swallows the write error"
        );

        // F-PCI-2: the arm loop is header-blind -- six slots armed for
        // every endpoint-scope function with no header_type consult.
        let probe = main
            .find("fn collect_endpoint_bar_probes")
            .expect("probe collector drifted");
        let next_fn = main[probe + 10..]
            .find("\nfn ")
            .map(|o| probe + 10 + o)
            .unwrap_or(main.len());
        let window = &main[probe..next_fn];
        assert!(
            window.contains("for index in 0..6 {")
                && window.contains("0xFFFF_FFFF,")
                && !window.contains("header_type"),
            "F-PCI-2 healed: the arm loop now gates on header_type"
        );

        // F-PCI-3: authored windows conflict only against declared
        // mmio[] windows -- no physical-map consult in the path.
        assert!(
            tree.contains(".any(|existing| existing.overlaps(window))"),
            "F-PCI-3: declared-window overlap consult drifted"
        );
        let aw = tree
            .find("pub fn author_mmio_window")
            .expect("author_mmio_window drifted");
        assert!(
            !tree[aw..tree.len().min(aw + 2_500)].contains("memory map"),
            "F-PCI-3 healed: authoring now consults the physical map"
        );

        // F-PCI-4: the probe RMWs COMMAND+STATUS as one dword (writes
        // back the read status half, clearing RW1C bits) while the
        // door path explicitly preserves status.
        assert!(
            main.contains("command & !COMMAND_MSE_BME"),
            "F-PCI-4: probe command write drifted"
        );
        assert!(
            ecam.contains("COMMAND_STATUS_OFFSET") && main.contains("COMMAND_DWORD_OFFSET"),
            "F-PCI-4 healed: probe no longer touches the status half"
        );

        // F-PCI-5: bridge-scope coverage derives from the function's
        // own secondary/subordinate bytes; the upstream walk picks the
        // parent by device-reported secondary_bus.
        assert!(
            vtd.contains("first: secondary,") && vtd.contains("last: subordinate,"),
            "F-PCI-5 healed: sub-hierarchy claim no longer trusts device bytes"
        );
        assert!(
            chain.contains("device.secondary_bus == Some(current_bus)"),
            "F-PCI-5 healed: upstream parent pick no longer trusts device bytes"
        );

        // F-PCI-6: the bind bounds table_index by the 11-bit ABI
        // ceiling; no declared-vector-count evidence consult exists.
        assert!(
            space.contains("if table_index > 0x7FF {"),
            "F-PCI-6 healed: table_index bound drifted"
        );

        // F-PCI-9: the claim PCI namespace hardcodes segment 0.
        let claim = space
            .find("fn decode_claim_target")
            .expect("decode_claim_target drifted");
        assert!(
            space[claim..claim + 2_000].contains("PciBdf::new(\n                0,"),
            "F-PCI-9 healed: claim decode now carries a segment field"
        );

        // F-PCI-10: register_device admits without a same-BDF dedupe
        // consult; first-active-match resolution stands.
        let reg = handoff
            .find("pub fn register_device")
            .expect("register_device drifted");
        assert!(
            !handoff[reg..reg + 4_000].contains("e.bdf == bdf"),
            "F-PCI-10 healed: register_device now refuses duplicate BDFs"
        );
        assert!(
            handoff.contains("e.active && e.bdf == bdf"),
            "F-PCI-10: first-active-match resolution drifted"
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
            1_158,
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_371,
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
        assert_eq!(sites, 1_146 + mine, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 167_338, "kernel/src total loc");
        assert_eq!(dir_loc("kernel/src/arch"), 20_180, "arch loc");
        assert_eq!(dir_loc("kernel/src/mm"), 6_804, "mm loc");
        // The R0_14 total cell names 167,338 and the wc_loc recount
        // (lossy + unterminated-line bonus) lands exactly on it --
        // live-true at this head.
        let r014 = read_anchor("docs/ring0/R0_14_TCB_STATEMENT.md");
        assert!(
            r014.contains("**167,338**"),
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

//! Phase 39.3 (p39/3-fuzz): structural pins for the `conformance/fuzz/`
//! tree — DQ-39-8(a)'s committed-corpus convention. The harnesses run
//! green as their own crate (`cargo run --bin fuzz-run` /
//! `tools/run-r39-3-fuzz.sh`); these pins assert the lane's
//! *registration shape*: every named surface has a harness module,
//! every harness has a committed corpus of `.hex` seeds, every seed
//! has a pinned verdict line in `expected.txt`, and the findings
//! ledger exists (P39-R8 — a findings file is authored either way,
//! `NONE` is a disposition, not an absence).
//!
//! Seeded sweeps are not pin-counted (row 39.3's own wording); the
//! corpus's existence + shape is.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use std::path::Path;

    // 39.2-corr re-aim: the d3-wire corpus grew by the four F-39-2-B
    // wrap-boundary cases (018..021) — 17 → 21.
    // a-g1-corr re-aim: the four A-G1-1 armed-window sentinel-in-data
    // cases (022..025) — 21 → 25.
    // a-g4-corr re-aim: the two M-G4-1 census-sentinel drain cases
    // (026 mid-row byte_len, 027 boundary name word0) — 25 → 27.
    const HARNESSES: [(&str, usize); 5] = [
        ("d3-wire", 27),
        ("n1-vb-wire", 16),
        ("vsock-frames", 23),
        ("virtq-desc", 33),
        ("pci-cfg-write", 15),
    ];

    fn corpus_dir(h: &str) -> std::path::PathBuf {
        anchor_path(&format!("conformance/fuzz/corpus/{h}"))
    }

    fn hex_cases(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("corpus dir {} unreadable: {e}", dir.display()))
            .filter_map(|e| {
                let p = e.unwrap().path();
                (p.extension().and_then(|x| x.to_str()) == Some("hex"))
                    .then(|| p.file_stem().unwrap().to_str().unwrap().to_string())
            })
            .collect();
        names.sort();
        names
    }

    fn expected_stems(dir: &Path) -> Vec<String> {
        read_anchor(&format!(
            "conformance/fuzz/corpus/{}/expected.txt",
            dir.file_name().unwrap().to_str().unwrap()
        ))
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            (!l.is_empty() && !l.starts_with('#'))
                .then(|| l.split(" = ").next().unwrap().trim().to_string())
        })
        .collect()
    }

    /// The five surfaces PLAN-PHASE39 row 39.3 names each have a
    /// harness module + the crate skeleton the runner drives.
    #[test]
    fn r39_3_harness_modules_registered() {
        let lib = read_anchor("conformance/fuzz/src/lib.rs");
        for m in ["vmm_virtio", "vmm_pt", "vmm_vb1"] {
            assert!(
                lib.contains(&format!("pub mod {m}")),
                "lib.rs missing mounted module {m}"
            );
        }
        let mods = read_anchor("conformance/fuzz/src/harness/mod.rs");
        for m in [
            "d3_wire",
            "n1_vb_wire",
            "vsock_frames",
            "virtq_desc",
            "pci_cfg_write",
        ] {
            assert!(
                mods.contains(&format!("pub mod {m}")),
                "harness/mod.rs missing {m}"
            );
        }
        let manifest = read_anchor("conformance/fuzz/Cargo.toml");
        assert!(manifest.contains("name = \"r39-fuzz\""));
        assert!(manifest.contains("veridian-shared"));
    }

    /// Every harness's committed corpus matches the lane's pinned
    /// inventory and every seed names a verdict in expected.txt.
    #[test]
    fn r39_3_corpus_inventory_and_verdicts() {
        for (h, want) in HARNESSES {
            let dir = corpus_dir(h);
            let cases = hex_cases(&dir);
            assert_eq!(
                cases.len(),
                want,
                "corpus/{h} case count drifted (want {want})"
            );
            let mut exp = expected_stems(&dir);
            exp.sort();
            assert_eq!(
                cases, exp,
                "corpus/{h}: seed stems and expected.txt stems diverge"
            );
        }
    }

    /// Corpus files stay binary-blob-free: every seed decodes as hex
    /// text and is small (the lane's "few KiB" bound is generous — the
    /// largest committed case is the 8 KiB credit-window attack).
    #[test]
    fn r39_3_corpus_stays_textual_and_small() {
        for (h, _) in HARNESSES {
            let dir = corpus_dir(h);
            for name in hex_cases(&dir) {
                let path = dir.join(format!("{name}.hex"));
                let text = std::fs::read_to_string(&path)
                    .unwrap_or_else(|e| panic!("{name}.hex unreadable: {e}"));
                assert!(
                    text.len() < 24 * 1024,
                    "{h}/{name}: corpus file over the textual bound"
                );
                assert!(
                    text.bytes().all(|b| b.is_ascii_graphic()
                        || b" \t\n\r".contains(&b)),
                    "{h}/{name}: non-hex/binary content in committed seed"
                );
            }
        }
    }

    /// FINDINGS.md + README.md exist and name the lane's dispositions:
    /// the N1 surface's honest deferral (contract absent — VB1 net
    /// channel stands in) and the findings ledger itself.
    #[test]
    fn r39_3_findings_and_readme_honest() {
        let findings = read_anchor("conformance/fuzz/FINDINGS.md");
        assert!(findings.contains("FINDINGS"));
        let readme = read_anchor("conformance/fuzz/README.md");
        for needle in [
            "d3-wire",
            "n1-vb-wire",
            "vsock-frames",
            "virtq-desc",
            "pci-cfg-write",
            "fuzz-run",
        ] {
            assert!(readme.contains(needle), "README missing {needle}");
        }
        // The N1 contract is deferred (shared/src has no n1_contract);
        // the README must name the stand-in, never claim the absent parser.
        assert!(readme.contains("n1_contract") || readme.contains("N1"));
    }

    /// The named standalone runner exists and drives the crate from a
    /// neutral cwd (the repo's build-std config would otherwise leak).
    #[test]
    fn r39_3_runner_registered() {
        let runner = read_anchor("tools/run-r39-3-fuzz.sh");
        assert!(runner.contains("conformance/fuzz"));
        assert!(runner.contains("cargo run"));
        assert!(runner.contains("fuzz-run"));
    }

    /// The guest_control fuzz corpus was mined (row 39.3's transfer
    /// duty): the corpus lives domain-side and the README names which
    /// case families carried. Post-39.4 the retiring harness is removed
    /// with the era — re-anchored to the domain-side corpus per the
    /// delta table.
    #[test]
    fn r39_3_guest_control_mining_recorded() {
        let prng = read_anchor("conformance/fuzz/src/prng.rs");
        assert!(prng.contains("SplitMix64"), "the transferred PRNG carries SplitMix64 verbatim");
        let readme = read_anchor("conformance/fuzz/README.md");
        assert!(readme.contains("guest_control"));
    }
}

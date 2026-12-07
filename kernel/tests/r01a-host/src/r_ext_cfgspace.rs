//! EXT-CFGSPACE: production cfg/BAR/cap/table composition on the shared BFS.
//! Re-aim (w25-cfg8-fixes): F-CFG-8 is fixed in kernel/src (branch
//! fix/w25-cfg8-fixes) -- `read_capability_evidence` reads the terminal
//! next byte before the hop bound decides, so a legal 48-cap chain
//! ending next=0 is well-formed and the product proves the corrected
//! state (5 states, 4 transitions, 0 violations, no WITNESS edge). The
//! expected-red corrected-state pin goes live; fixed-state detail
//! lives in r_w25_cfg8_fixes.rs.
#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, process::Command, sync::OnceLock};
    const BASE: &str = "1b4ec7f35c6766dd73931165eafdc6d20f50fe41";
    const SOURCE_HEAD: &str = "7c8de464f4bb777361f5a97f7bd683ebb5415b83";
    fn root() -> PathBuf {
        std::env::var_os("R01A_HOST_REPO_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
    }
    fn source(path: &str) -> String {
        fs::read_to_string(root().join(path)).unwrap()
    }
    fn identity() {
        for (path, compiled) in [
            /* Direct production modules, never local register or routing copies. */
            (
                "vmm_smoke/src/virtio/pci.rs",
                include_str!("../../../../vmm_smoke/src/virtio/pci.rs"),
            ),
            (
                "vmm_smoke/src/virtio/guestmem.rs",
                include_str!("../../../../vmm_smoke/src/virtio/guestmem.rs"),
            ),
            (
                "vmm_smoke/src/pt/cfgshadow.rs",
                include_str!("../../../../vmm_smoke/src/pt/cfgshadow.rs"),
            ),
            (
                "vmm_smoke/src/pt/barmirror.rs",
                include_str!("../../../../vmm_smoke/src/pt/barmirror.rs"),
            ),
            (
                "vmm_smoke/src/boot/pcihost.rs",
                include_str!("../../../../vmm_smoke/src/boot/pcihost.rs"),
            ),
            /* Extracted carrier/native bodies are also compiled-source pinned. */
            (
                "vmm_smoke/src/linux_leg.rs",
                include_str!("../../../../vmm_smoke/src/linux_leg.rs"),
            ),
            (
                "kernel/src/pci/ecam.rs",
                include_str!("../../../src/pci/ecam.rs"),
            ),
            (
                "kernel/src/pci/capchain.rs",
                include_str!("../../../src/pci/capchain.rs"),
            ),
        ] {
            assert_eq!(compiled, source(path), "production source identity: {path}");
        }
    }
    fn body(text: &str, needle: &str) -> String {
        let start = text.find(needle).unwrap();
        let brace = start + text[start..].find('{').unwrap();
        let mut depth = 0;
        for (i, c) in text[brace..].char_indices() {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    return text[start..brace + i + 1].into();
                }
            }
        }
        panic!("unclosed production body")
    }
    fn report() -> &'static str {
        static REPORT: OnceLock<String> = OnceLock::new();
        REPORT.get_or_init(|| {
            identity();
            let repo = root();
            let out = repo.join("target/ext-cfgspace-products");
            let _generator_turn = crate::source_pins::generator_turn();
            let result = Command::new("python3")
                .arg(repo.join("docs/verification/cfgspace_projection.py"))
                .arg("--repo")
                .arg(&repo)
                .arg("--harness")
                .arg(&repo)
                .arg("--out")
                .arg(&out)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "production execution: {}",
                String::from_utf8_lossy(&result.stderr)
            );
            let compiler = fs::read_to_string(out.join("production-executed.rs")).unwrap();
            for needle in [
                /* Exact live carrier cfg path; no kick or VM-entry extraction. */
                "fn w11_cfg_decode(",
                "enum W12PciDev<'a, 'b> {",
                "impl W12PciDev<'_, '_> {",
                "fn w11_bar3_span(",
                "fn w12_cfg_write(",
                "fn w12_cfg_read(",
            ] {
                assert!(
                    compiler.contains(&body(&source("vmm_smoke/src/linux_leg.rs"), needle)),
                    "carrier body changed: {needle}"
                );
            }
            assert!(compiler.contains(&body(
                &source("kernel/src/pci/ecam.rs"),
                "fn read_capability_evidence("
            )));
            for name in [
                /* Native constants share the exact-body provenance fence. */
                "STATUS_CAP_LIST",
                "STANDARD_CAP_MIN",
                "STANDARD_CAP_MAX",
                "CAP_PTR_OFFSET",
                "MAX_STANDARD_CAP_HOPS",
            ] {
                let src = source("kernel/src/pci/capchain.rs");
                let line = src
                    .lines()
                    .find(|l| {
                        l.starts_with(&format!("const {name}:"))
                            || l.starts_with(&format!("pub(crate) const {name}:"))
                    })
                    .unwrap();
                assert!(compiler.contains(line), "native constant modified: {name}");
            }
            for needle in [
                /* Existing exact-prefix driver and shared production-product BFS. */
                "pub(crate) struct Trace {",
                "pub(crate) fn prefixes(",
            ] {
                assert!(compiler.contains(&body(
                    &source("kernel/tests/r01a-host/src/interrupt_products.rs"),
                    needle
                )));
            }
            for needle in [
                /* Path mounts plus lossless input/slice provenance. */
                "pm_tests/virtq_graph_products.rs",
                "cfgspace_products.rs",
                "vmm_smoke/src/virtio/mod.rs",
            ] {
                assert!(compiler.contains(needle));
            }
            assert!(
                source("docs/verification/cfgspace_projection.py").contains("assert body in code")
            );
            let stdout = String::from_utf8(result.stdout).unwrap();
            print!("{stdout}");
            stdout
        })
    }
    fn counts(name: &str) -> (u64, u64, u64) {
        let line = report()
            .lines()
            .find(|l| l.starts_with(&format!("{name}: ")) && l.contains(" states;"))
            .unwrap();
        let n: Vec<u64> = line
            .split_once(": ")
            .unwrap()
            .1
            .split(';')
            .take(3)
            .map(|s| s.split_whitespace().next().unwrap().parse().unwrap())
            .collect();
        (n[0], n[1], n[2])
    }
    fn green() {
        for (name, expected) in [
            /* Measured prefix states, transitions and violations; not guest marks. */
            ("CFG header capability integrity", (6221, 6220, 0)),
            ("CFG BAR per-dword lifecycle", (93621, 93620, 0)),
            ("CFG canonical sizing composition", (49, 48, 0)),
            ("CFG MSI-X table PBA indexing", (9363, 9362, 0)),
            ("CFG passthrough mirror composition", (13996, 13995, 0)),
            ("CFG passthrough hostile capabilities", (9, 8, 0)),
            ("CFG passthrough register readback", (4682, 4681, 0)),
            ("CFG BDF latch lane isolation", (1453, 1452, 0)),
            ("CFG declared claimed extent integrity", (3, 2, 0)),
            ("CFG two-device carrier routing", (22223, 22222, 0)),
        ] {
            assert_eq!(counts(name), expected, "re-derived product {name}");
            assert!(report().contains(&format!(
                "{name}: 0 states cannot reach a terminal via safe edges"
            )));
        }
    }
    fn fixed(names: &[&str]) {
        green();
        for name in names {
            assert_eq!(counts(name).2, 0, "fixed state {name}");
            assert!(!report().contains(&format!("WITNESS {name}:")));
        }
    }
    #[test]
    fn i1_sizing_soundness_and_declared_claimed_geometry() {
        green();
    }
    #[test]
    fn i2_restore_readback_constants_and_reserved_fields() {
        green();
        assert_eq!(counts("SPEC I2 active sizing read"), (2, 2, 1));
        assert!(source("docs/tracku/EXT_CFGSPACE_CORRECTNESS.md").contains("Corrected I2"));
    }
    #[test]
    fn i3_authored_caps_terminate_with_claimed_birs() {
        green();
        assert_eq!(counts("SPEC I3 passthrough curated BIR"), (1, 1, 1));
        assert!(source("docs/tracku/EXT_CFGSPACE_CORRECTNESS.md").contains("Corrected I3"));
    }
    #[test]
    fn i4_table_index_mask_function_mask_and_pba() {
        green();
    }
    #[test]
    fn i5_two_device_cfg_and_live_mapping_isolation() {
        green();
    }
    #[test]
    fn i6_full_prefix_state_and_outcome_determinism() {
        green();
        assert!(source("kernel/tests/r01a-host/src/interrupt_products.rs")
            .contains("(first != second).then("));
    }
    #[test]
    fn defect_m_cfg_1_partial_bar_type_and_probe_retirement() {
        fixed(&["F-CFG-1 partial BAR type and latch"]);
    }
    #[test]
    fn defect_m_cfg_2_independent_64bit_probe_dwords() {
        fixed(&["F-CFG-2 64-bit independent probe halves"]);
    }
    #[test]
    fn defect_m_cfg_3_top_aligned_page_commits() {
        fixed(&["F-CFG-3 legal top page commit"]);
    }
    #[test]
    fn defect_m_cfg_4_representable_exact_claimed_extent() {
        fixed(&[
            "F-CFG-4 nonrepresentable extent",
            "F-CFG-4 claimed extent mismatch",
        ]);
    }
    #[test]
    fn defect_m_cfg_5_guest_chain_has_no_cycle_or_overrun() {
        fixed(&[
            "F-CFG-5 cyclic guest capability chain",
            "F-CFG-5 truncated MSI-X capability",
        ]);
    }
    #[test]
    fn defect_m_cfg_6_carrier_commit_and_region_ownership() {
        fixed(&[
            /* Refusal is checked against retained register and actual map state. */
            "F-CFG-6 carrier reserved readback",
            "F-CFG-6 cross-device window overlap",
            "F-CFG-6 unassign maps RAM0",
            "F-CFG-6 map refusal stale claim",
            "F-CFG-6 unmap refusal stale route",
            "F-CFG-6 notify rewrite stale route",
        ]);
    }
    #[test]
    fn defect_m_cfg_7_unassigned_delivery_and_bad_index_refused() {
        fixed(&[
            "F-CFG-7 unassigned MSI-X delivery",
            "F-CFG-7 direct table index alias",
        ]);
    }
    /// Re-aim (w25-cfg8-fixes): F-CFG-8 is fixed -- the product now
    /// proves a legal 48-cap chain ending next=0 is well-formed, so
    /// the former shortest-witness is gone, not retained.
    #[test]
    fn f_cfg_8_fixed_terminal_chain_never_malformed() {
        assert_eq!(
            counts("F-CFG-8 native capability terminal bound"),
            (5, 4, 0)
        );
        assert!(
            !report().contains("WITNESS F-CFG-8"),
            "corrected state still emits a terminal-bound witness"
        );
    }
    /// Re-aim (w25-cfg8-fixes): the EXPECTED-RED corrected-state pin
    /// is now live -- the walker reads the terminal next byte before
    /// the bound decides, and the corrected product reports zero
    /// violations.
    #[test]
    fn defect_m_cfg_8_valid_terminal_capability_chain_never_malformed() {
        assert_eq!(counts("F-CFG-8 native capability terminal bound").2, 0);
    }
    #[test]
    fn literal_scope_and_added_ascii() {
        let r = Command::new("git")
            .args([
                "diff",
                "--name-only",
                BASE,
                SOURCE_HEAD,
                "--",
                "kernel/src",
                "shared",
                "libveridian",
            ])
            .current_dir(root())
            .output()
            .unwrap();
        assert!(r.status.success() && r.stdout.is_empty());
        for path in [
            /* New artifacts only; inherited production comments are not ASCII. */
            "docs/verification/cfgspace_projection.py",
            "kernel/tests/r01a-host/src/cfgspace_products.rs",
            "kernel/tests/r01a-host/src/r_ext_cfgspace.rs",
            "docs/tracku/EXT_CFGSPACE_CORRECTNESS.md",
            "kernel/logs/ext-cfgspace/cmd.txt",
            "kernel/logs/solo-integration/ext-cfgspace.cmd.txt",
        ] {
            assert!(source(path).is_ascii(), "US-ASCII: {path}");
        }
    }
    #[test]
    fn sibling_vm_entry_and_kick_bodies_untouched() {
        let r = Command::new("git")
            .args(["show", &format!("{BASE}:vmm_smoke/src/linux_leg.rs")])
            .current_dir(root())
            .output()
            .unwrap();
        assert!(r.status.success());
        let base = String::from_utf8(r.stdout).unwrap();
        let head = source("vmm_smoke/src/linux_leg.rs");
        for needle in [
            /* Explicit disjoint service/entry/injection/kick protection. */
            "fn author_vcpu_entry(",
            "fn w24_reirq(",
            "fn w11_service(",
            "fn w22_service_tx(",
            "fn w22_service_rx(",
        ] {
            assert_eq!(
                body(&base, needle),
                body(&head, needle),
                "sibling surface {needle}"
            );
        }
    }
    #[test]
    fn featured_union_stage_span_contains_measured_demand() {
        let loader = source("init/src/loader.rs");
        let mega = loader
            .lines()
            .find(|l| l.contains("limit:") && l.contains("FEATURED re-measure"))
            .unwrap();
        let armed: u64 = mega
            .trim()
            .strip_prefix("limit: ")
            .unwrap()
            .split(',')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        let evidence = source("kernel/logs/ext-cfgspace/elf-final-span.log");
        let field = |name: &str| {
            evidence
                .lines()
                .find_map(|l| l.strip_prefix(&format!("{name}=")))
                .unwrap()
        };
        let demand: u64 = field("demand").parse().unwrap();
        let pages: u64 = field("PT_LOAD_pages").parse().unwrap();
        assert_eq!(demand, pages + 16 + 1);
        assert!(armed >= 3888 + demand && armed <= 4096);
        assert!(mega.contains("ext-cfgspace union"));
        assert!(mega.contains("ext-cfgspace final union"));
        assert!(mega.contains(field("union_merge")));
    }
    #[test]
    fn bookkeeping_successor_prefix_and_honest_carrier_bound() {
        let lib = source("kernel/tests/r01a-host/src/lib.rs");
        assert!(lib.contains("\"r_ext_cfgspace\","));
        assert!(lib.contains("\"| ext-cfgspace |\","));
        let last = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap();
        assert!(last == "pub mod r_ext_cfgspace;" || crate::successor_admits(last));
        let tracker = source("TRACK-U-NATIVE-USERLAND.md");
        let last = tracker.lines().rev().find(|l| l.starts_with('|')).unwrap();
        assert!(last.starts_with("| ext-cfgspace |") || crate::successor_admits(last));
        for n in [
            /* Both evidence suffixes admitted, exactly two ignore additions. */
            "!kernel/logs/ext-cfgspace/**/*.log",
            "!kernel/logs/ext-cfgspace/**/*.txt",
        ] {
            assert!(source(".gitignore").contains(n));
        }
        let sidecar = source("kernel/logs/ext-cfgspace/cmd.txt");
        assert!(sidecar.contains("carrier unavailable: no /dev/kvm"));
        assert!(sidecar.contains("guest-mark coverage: not-run"));
        assert!(report()
            .ends_with("EMIT-AFTER-CHECK: CFGSPACE products completed; guest marks not-run\n"));
    }
}
